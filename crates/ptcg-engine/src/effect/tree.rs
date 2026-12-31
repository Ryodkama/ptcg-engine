//! 効果の木（docs/design.md 5 章、docs/design-cards.md 9.2 の候補 B）。
//!
//! 効果文の構造どおりに組み立てる値で、状態と同じく複製・保存できる。途中の結果（選んだカード、
//! コインの結果）は変数（[`Var`]）に入れて、あとの命令が使う。

use serde::{Deserialize, Serialize};

use crate::applied::Duration;
use crate::catalog::{
    CardTag, ContinuousEffect, EnergyFilter, EnergyType, Hp, KnockOutCondition, Passive,
    PassiveCount, Recipients, RetreatCost, Stage, TrainerKind, Trigger,
};
use crate::condition::SpecialCondition;
use crate::damage::DamageSpec;
use crate::ids::{CardId, NamePartId, Skill};
use crate::zones::DeckEnd;

/// 効果の木。命令と、命令を組み合わせるもの。
///
/// 命令は、行える部分だけを行う（上級ガイド p.17）。対象や枚数が足りなければ、あるぶんだけ行う。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    /// 順に行う。
    Seq(Vec<Effect>),
    /// 条件を満たせば `then`、満たさなければ `otherwise` を行う。
    If {
        /// 条件。行う時点の盤面で判定する。
        cond: Cond,
        /// 満たしたときの効果。
        then: Box<Effect>,
        /// 満たさなかったときの効果。
        otherwise: Option<Box<Effect>>,
    },
    /// `chooser` が `options` から 1 つを選んで行う。
    ChooseOne {
        /// 選ぶプレイヤー。
        chooser: PlayerSpec,
        /// 選べる効果。
        options: Vec<Effect>,
    },
    /// 「のぞむなら」。`chooser` が行うと決めたときだけ `effect` を行う。
    Optional {
        /// 決めるプレイヤー。
        chooser: PlayerSpec,
        /// 行うかを決める効果。
        effect: Box<Effect>,
    },
    /// 「その後」「その場合」。`first` で 1 つでも行えたときだけ `then` を行う（上級ガイド p.55、61）。
    /// `then` を行えなくても、`first` で行ったことは残る。
    AndThen {
        /// 前の文の効果。
        first: Box<Effect>,
        /// 後の文の効果。
        then: Box<Effect>,
    },
    /// `body` を `times` 回行う。回数は始める時点で決める。
    Repeat {
        /// 回数。
        times: Expr,
        /// 繰り返す効果。
        body: Box<Effect>,
    },
    /// `pokemon` のポケモンそれぞれについて、並びの順に、その 1 匹を `each` に入れて `body` を行う
    /// （「ベンチポケモン全員からそれぞれ進化するカードを〜1枚ずつ選び」）。もう場にいないポケモンの
    /// ぶんは飛ばす。
    ForEachPokemon {
        /// 順に行うポケモン。
        pokemon: Var,
        /// 今行っている 1 匹を入れる変数。
        each: Var,
        /// 1 匹ごとに行う効果。
        body: Box<Effect>,
    },
    /// `player` がコインを投げ、結果を `store` に入れる。
    FlipCoins {
        /// 投げるプレイヤー。
        player: PlayerSpec,
        /// 投げ方。
        flips: Flips,
        /// 結果を入れる変数。
        store: Var,
    },
    /// `pokemon` のポケモンそれぞれに、並びの順に 1 回ずつコインを投げ、オモテが出たポケモンを
    /// `heads` に入れる。もう場にいないポケモンには投げない。
    FlipCoinForEach {
        /// 投げる対象のポケモン。投げる順に並べる。
        pokemon: Var,
        /// オモテが出たポケモンを入れる変数。
        heads: Var,
    },
    /// `player` の山札を上から `count` 枚見る。見るのは効果を使ったプレイヤーで、見たカードを
    /// 上から順に `store` に入れる。山札の並びは変えない。
    LookAtDeckTop {
        /// 山札の持ち主。
        player: PlayerSpec,
        /// 見る枚数。山札が足りなければ、あるだけ見る。
        count: Expr,
        /// 見たカードを入れる変数。
        store: Var,
    },
    /// [`Effect::LookAtDeckTop`] と同じく、`player` の山札を下から `count` 枚見る。見たカードを
    /// 下から順に `store` に入れる。
    LookAtDeckBottom {
        /// 山札の持ち主。
        player: PlayerSpec,
        /// 見る枚数。山札が足りなければ、あるだけ見る。
        count: Expr,
        /// 見たカードを入れる変数。
        store: Var,
    },
    /// `chooser` がカードを 1 枚ずつ選び、選んだ順に `store` に入れる。
    ///
    /// 見えないカード（山札、相手の手札）から選ぶときは、選ぶ前に `chooser` に見せる。
    ChooseCards {
        /// 選ぶプレイヤー。
        chooser: PlayerSpec,
        /// 選ぶ元。
        from: CardSource,
        /// 選べるカード。
        filter: CardFilter,
        /// 選ぶ数。
        selection: Selection,
        /// 選んだカードを入れる変数。
        store: Var,
    },
    /// `from` の `filter` のカードをすべて、選ばずに `store` に入れる（「〜をすべて」）。
    /// 選ばないので、見えないカードを誰にも見せない。
    CollectCards {
        /// 集める元。
        from: CardSource,
        /// 集めるカード。
        filter: CardFilter,
        /// 集めたカードを入れる変数。
        store: Var,
    },
    /// `chooser` が `from` のポケモン全員を、1 匹ずつコインを投げる順に並べ、その順に `store` に入れる。
    /// 互換モードでは選ばせず、場の並び（バトル場、ベンチの順）にする（docs/design.md 7 章
    /// 「メガジガルデex『ムニキスゼロ』」）。
    OrderForCoins {
        /// 順番を決めるプレイヤー。
        chooser: PlayerSpec,
        /// 並べるポケモン。
        from: PokemonGroup,
        /// 並べたポケモンを入れる変数。
        store: Var,
    },
    /// `chooser` が場のポケモンを 1 匹ずつ選び、選んだ順に `store` に入れる。
    ChoosePokemon {
        /// 選ぶプレイヤー。
        chooser: PlayerSpec,
        /// 選ぶ元。
        from: PokemonGroup,
        /// 選べるポケモン。
        filter: PokemonFilter,
        /// 選ぶ数。
        selection: Selection,
        /// 選んだポケモンを入れる変数。
        store: Var,
    },
    /// `cards` のカードを、並びの順に 1 枚ずつ、それぞれの持ち主の `to` へ動かす。
    /// 変数にポケモンを入れていれば、そのポケモンを動かす。
    /// 場のポケモンのいちばん上のカードなら、付いているカードごと動かす。
    /// 動かせないカード（もう `to` にある、ベンチに空きが無い、など）は飛ばす。
    MoveCards {
        /// 動かすカード。
        cards: Var,
        /// 動かす先。
        to: Destination,
    },
    /// [`Effect::MoveCards`] と同じく動かし、動かすカードを全員に見せる（「相手に見せて、手札に加える」）。
    /// 見せたカードは、手札や山札に入っても全員が知っている（docs/design-decisions.md 7.1）。
    MoveCardsRevealed {
        /// 動かすカード。
        cards: Var,
        /// 動かす先。
        to: Destination,
    },
    /// `cards` のカードを、動かさずに全員に見せる（「相手に見せて、どちらか1枚を手札に加え」で、
    /// 動かす前に選んだカードをすべて見せる）。
    Reveal {
        /// 見せるカード。
        cards: Var,
    },
    /// 変数のポケモンの名前だけを相手に伝える（「そのポケモンの名前を相手に伝えて」）。どのカードかは伝えない。
    TellName {
        /// 名前を伝えるカード。1 枚だけを入れておく。
        card: Var,
    },
    /// [`Effect::TellName`] で名前を伝えたポケモンの HP を、`chooser` が答える（「相手はそのポケモンのHPを
    /// 答える」）。カードに書かれている HP なら `store` を 1 に、違えば 0 にする。カードは見せない。
    AnswerHp {
        /// 答えるプレイヤー。
        chooser: PlayerSpec,
        /// 名前を伝えたカード。
        card: Var,
        /// 正解かを入れる変数。
        store: Var,
    },
    /// ウラにして置いたポケモンのタイプを、`chooser` が答える（「相手はそのポケモンのタイプを答える」）。カードに
    /// 書かれているタイプのどれかなら `store` を 1 に、違えば 0 にする。カードは見せない。
    AnswerType {
        /// 答えるプレイヤー。
        chooser: PlayerSpec,
        /// ウラにして置いたカード。1 枚だけを入れておく。
        card: Var,
        /// 正解かを入れる変数。
        store: Var,
    },
    /// 勝敗が決まるまで、相手プレイヤーとジャンケンをする。自分が勝ったなら `store` を 1 に、負けたなら 0 にする。
    PlayRockPaperScissors {
        /// 勝ったかを入れる変数。
        store: Var,
    },
    /// `player` が山札を `count` 枚引く。山札が足りなければ、あるだけ引く。山札が無くても負けない。
    Draw {
        /// 引くプレイヤー。
        player: PlayerSpec,
        /// 引く枚数。
        count: Expr,
    },
    /// `player` が山札を下から `count` 枚引く。山札が足りなければ、あるだけ引く。
    DrawFromBottom {
        /// 引くプレイヤー。
        player: PlayerSpec,
        /// 引く枚数。
        count: Expr,
    },
    /// `player` の山札を上から `count` 枚トラッシュし、トラッシュしたカードを上から順に `store` に
    /// 入れる（「山札を上から{n}枚トラッシュし」）。山札が足りなければ、あるだけトラッシュする。
    DiscardDeckTop {
        /// 山札の持ち主。
        player: PlayerSpec,
        /// トラッシュする枚数。
        count: Expr,
        /// トラッシュしたカードを入れる変数。
        store: Var,
    },
    /// `player` の山札を上から `count` 枚、オモテにしてロストゾーンに置き、`store` に入れる（公式 Q&A の
    /// イシヘンジン「ロストシュート」）。足りなければ、あるだけ置く。
    LoseDeckTop {
        /// 山札の持ち主。
        player: PlayerSpec,
        /// 枚数。
        count: Expr,
        /// 結果を入れる変数。
        store: Var,
    },
    /// `player` の山札を切る。
    ShuffleDeck {
        /// 山札の持ち主。
        player: PlayerSpec,
    },
    /// `player` の手札をすべて、見せずに山札にもどして切る（「手札をすべて山札にもどして切る」）。
    /// 山札が 1 枚以上になれば、手札が 0 枚でも行えたとする（公式 Q&A のリーリエの決心、ジャッジマン：
    /// 手札がそのカードだけでも、山札があれば使えて引く）。
    ShuffleHandIntoDeck {
        /// 手札と山札の持ち主。
        player: PlayerSpec,
    },
    /// `cards` の手札か山札のカードを、ウラにして切り、持ち主の山札の下にもどす（「手札をすべてウラに
    /// して切り、山札の下にもどす」）。切るので、もどした順は誰にも分からない。ほかの場所のカードは
    /// 飛ばす。1 枚ももどさなければ行えていない（公式 Q&A のナンジャモ：おたがいの手札が 0 枚なら
    /// 使えない）。
    ShuffleToDeckBottom {
        /// もどすカード。
        cards: Var,
    },
    /// `chooser` が、`from` のカードに書かれているワザを 1 つ選び、`store` に入れる（「〜が持つワザを1つ
    /// 選び」）。効果で使えるようになっているワザは、持っているワザではないので選べない（公式 Q&A の
    /// カラマネロ「スキルコントロール」）。
    ChooseAttack {
        /// 選ぶプレイヤー。
        chooser: PlayerSpec,
        /// 選ぶ元。
        from: AttackSource,
        /// 選ばなくてもよいか（「のぞむなら」）。
        optional: bool,
        /// 選んだワザを入れる変数。
        store: Var,
    },
    /// 変数に入れたワザを、解決しているワザとして使う（「このワザとして使う」）。ここから先の手順は、選んだ
    /// ワザの定義で行い、この命令のあとの命令は行わない。「このポケモン」は、ワザを使っているポケモンのまま。
    /// 選んだワザに必要なエネルギーはいらない（公式 Q&A のピッピ「ゆびをふる」）。
    UseAttack(Var),
    /// 1 つ前の番に `player` のポケモンが使ったワザを、[`Effect::UseAttack`] と同じように、このワザとして使う。
    /// ほかのワザを使うワザなら、そのワザ自身を使う（公式 Q&A のミミッキュ「まねっこ」）。使っていなければ、
    /// 何もしない。
    UseRecordedAttack {
        /// ワザを使ったプレイヤー。
        player: PlayerSpec,
        /// GX ワザを除くか。
        except_gx: bool,
        /// その番に何番目に使ったワザか。0 から数える。`None` なら、2 つあれば使うプレイヤーが選ぶ
        /// （公式 Q&A の「まねっこ」と「Ω連打」）。
        order: Option<u8>,
    },
    /// `pokemon` のいちばん上のカードを `card` の手札か山札かトラッシュのカードと入れ替え、もとのカードを `card` が
    /// あった領域に置く（山札なら上）。手札にもどせないポケモンは、手札のカードとは入れ替わらない（公式 Q&A のヨワシ
    /// 「ぎょぐん」とバリヤード「かいしゅうふうじ」）。
    /// 付いているカード、ダメカン、特殊状態、受けている効果、場に出た番は、そのまま引きつぐ。
    ReplaceCard {
        /// 新しいカード。
        card: Var,
        /// 入れ替えるポケモン。
        pokemon: Target,
    },
    /// 手札の `card` を `pokemon` の上にかさねて、そのポケモンにする。進化ではなく、もとのカードは下に残る。
    /// 付いているカード、ダメカン、特殊状態、受けている効果、場に出た番は、そのまま引きつぐ。
    Cover {
        /// 上にかさねるカード。
        card: Var,
        /// かさねられるポケモン。
        pokemon: Target,
    },
    /// `target` のポケモンそれぞれから、いちばん上の「進化カード」を 1 枚はがして退化させ、はがしたカードを
    /// 持ち主の `to`（手札か山札の上）に動かす。進化前のカードの無いポケモンは退化しない（公式 Q&A の
    /// 「デヴォリューション」と、特性で直接場に出たレントラー）。「ふしぎなアメ」で進化した 2 進化ポケモンは、
    /// たねポケモンになる（公式 Q&A のクエスパトラ「ミスティックアイ」）。付いているカードとダメカンは残り、
    /// 特殊状態と受けている効果はなくなる。その番には進化できない。
    Devolve {
        /// 退化させるポケモン。
        target: Target,
        /// はがしたカードの行き先。
        to: Destination,
    },
    /// `target` のポケモンそれぞれを、持ち主の手札にもどす。もどすのはポケモンのカードだけで、進化前の
    /// カードももどし、ほかのカードはすべてトラッシュする（公式 Q&A のフトゥー博士のシナリオ）。
    ReturnToHand {
        /// もどすポケモン。
        target: Target,
    },
    /// `target` のポケモンそれぞれを、進化前のカードもふくめてロストゾーンに置き、ほかのカードはすべて
    /// トラッシュする（公式 Q&A のジュペッタ「にんぎょうくよう」）。ついているカードもロストゾーンに置くなら、
    /// [`Effect::MoveCards`] を使う。
    LosePokemon {
        /// 置くポケモン。
        target: Target,
        /// 置くのが、いちばん上のカードだけか（「このカードを」。公式 Q&A のカプ・コケコ◇「せんじんのまい」と
        /// 「へんしん」）。下のカードもトラッシュする。
        card_only: bool,
    },
    /// バトル場が空いていれば、`card` の山札か手札かベンチのポケモン（最初の 1 枚）を、持ち主のバトル場に出す（「このポケモンが
    /// いた場所に、選んだポケモンを出す」）。
    PutInActive {
        /// 出すカード。
        card: Var,
    },
    /// `pokemon` のポケモンと、ついているカードをすべてトラッシュし、いた場所（バトル場かベンチ）に、`card` の
    /// トラッシュのポケモン（最初の 1 枚）を出す。出すポケモンは新しいポケモンで、何も引きつがない。場に出せない
    /// カードなら、何もしない（公式 Q&A のゾロアーク「げんえいへんげ」とイルカマンex）。
    PutInPlaceOf {
        /// 出すカード。
        card: Var,
        /// トラッシュするポケモン。
        pokemon: Target,
    },
    /// `player` の場の `pokemon` のポケモンを、ついているカードごとトラッシュする（「相手は相手自身のベンチ
    /// ポケモンが3匹になるまで、ポケモンをトラッシュする」）。[`Effect::MoveCards`] と違い、`player` が受ける効果
    /// なので、ポケモンを守る効果では防げない（上級ガイド p.37）。
    DiscardPokemon {
        /// 場の持ち主。
        player: PlayerSpec,
        /// トラッシュするポケモン。
        pokemon: Var,
    },
    /// 変数を空にする。前の結果が残らないようにする。
    Clear(Var),
    /// 「自分」が、`energy` のカードをつけるポケモンを 1 匹選び、`store` に入れる。つけられないポケモンも選べる
    /// （[`Effect::AttachEnergy`]）。互換モードでは、付いていないカードなら、つけられるポケモンだけを選べる（#234）。
    /// 選べるポケモンがいなければ、`store` は空になる。
    ChooseReceiver {
        /// つけるカードを入れた変数。
        energy: Var,
        /// 選ぶ元。
        from: PokemonGroup,
        /// 条件。
        filter: PokemonFilter,
        /// 選んだポケモンを入れる変数。
        store: Var,
    },
    /// 変数 `from` に入れたカードかポケモンから、`cards` のものを除く。カードは動かさない。
    Exclude {
        /// 除くカードかポケモンを入れた変数。
        cards: Var,
        /// 除かれる変数。
        from: Var,
    },
    /// `cards` のカードかポケモンのうち、続く [`Effect::MoveCards`] で `to` に動かせるものだけを残す。`to` が `None`
    /// なら、[`Effect::AttachEnergy`] でつけ替えられるもの。カードは動かさない。ダメージを与えたあとに動かすカードの数を、先に数えるときに使う（「トラッシュした枚数×50ダメージ」）。
    KeepMovable {
        /// 動かすカードかポケモンを入れた変数。
        cards: Var,
        /// 動かす先。ポケモンにつけ替えるなら `None`。
        to: Option<Destination>,
    },
    /// `player` の手札から、オモテを見ないで `count` 枚を選び、`store` に入れる（「相手の手札から
    /// オモテを見ないで1枚選び」）。どのカードかは選ぶ側に分からないので、状態の乱数で選ぶ。
    PickUnseen {
        /// 手札の持ち主。
        player: PlayerSpec,
        /// 選ぶ枚数。手札が足りなければ、あるだけ選ぶ。
        count: Expr,
        /// 選んだカードを入れる変数。
        store: Var,
    },
    /// 対象のポケモンを、選ばずに `store` に入れる（「このポケモンと、ついているすべてのカードを」）。
    /// 場のポケモンを動かす命令に渡すのに使う。
    CollectPokemon {
        /// 入れるポケモン。
        target: Target,
        /// 入れる変数。
        store: Var,
    },
    /// `from` の `filter` を満たすポケモンを、選ばずに `store` に入れる（「自分のベンチの「シロナの
    /// ポケモン」全員」）。[`Target::Chosen`] で、その全員を対象にするのに使う。
    CollectPokemonMatching {
        /// 集める元。
        from: PokemonGroup,
        /// 集めるポケモン。
        filter: PokemonFilter,
        /// 入れる変数。
        store: Var,
    },
    /// `target` のポケモンそれぞれに、ダメカンを `count` 個のせる。ダメージではないので、
    /// 弱点・抵抗力などは計算しない（上級ガイド p.27）。
    PlaceDamageCounters {
        /// のせる先。
        target: Target,
        /// のせる数。
        count: Expr,
    },
    /// `target` のポケモンそれぞれから、ダメカンを `count` 個まで取り除き、取り除いた数の合計を
    /// `store` に入れる（[`Expr::Count`] で読む）。ダメカンをのせ替える効果の前半で、後半は
    /// [`Effect::PlaceDamageCounters`]（`count` を [`Expr::Count`] だけにすると、
    /// [`Event::DamageCountersMoved`](crate::event::Event::DamageCountersMoved) が出る）。効果を受けないポケモンからは取り除かない（公式 Q&A のソーナンスV
    /// 「ふんばりがえし」）。のせる先が受けなければ、取り除いたダメカンはなくなる（上級ガイド p.28）。
    /// 回復ではない。
    RemoveDamageCounters {
        /// 取り除くポケモン。
        target: Target,
        /// 1 匹から取り除く数の上限。
        count: Expr,
        /// 取り除いた数を入れる変数。
        store: Var,
    },
    /// `target` のポケモンそれぞれをきぜつさせる。ダメージもダメカンも使わないので、「ワザのダメージを
    /// 受けてきぜつしたとき」の効果は働かず、「きぜつせず、残りHPが「10」の状態で場に残る」でも残らない
    /// （公式 Q&A のトドロクツキex「くるいえぐる」、メガアブソルex「デスピリオド」）。サイドはとられる。
    /// きぜつの処理は、効果を解決し終えたあとの確認で行う（公式 Q&A のレアコイル「かじょうほうでん」）。
    KnockOut {
        /// きぜつさせるポケモン。
        target: Target,
    },
    /// きぜつしたポケモン `target` の、相手がとるサイドの枚数を変える。きぜつしたときの効果だけが使う。
    ChangePrizes {
        /// きぜつしたポケモン。
        target: Target,
        /// 変え方。
        change: PrizeChange,
    },
    /// きぜつのあとで次にバトル場に出す `player` のポケモンを、`player` の相手が選ぶ（「次にバトル場に出す相手の
    /// ベンチポケモンは、このポケモンの持ち主が選ぶ」）。プレイヤーが受ける効果なので、ポケモンは防げない（公式 Q&A の
    /// スリーパー）。
    ChooseNextActive {
        /// ポケモンを出すプレイヤー。
        player: PlayerSpec,
    },
    /// `player` が、自分のサイドを `count` 枚とる。残りより多くはとらない。最後の 1 枚をとれば勝つ。
    TakePrizes {
        /// とるプレイヤー。
        player: PlayerSpec,
        /// とる枚数。
        count: u8,
    },
    /// `target` のポケモンそれぞれの HP を `amount` 回復する。のっているダメカンより多くは取り除かない。
    Heal {
        /// 回復するポケモン。
        target: Target,
        /// 回復する量。10 につきダメカン 1 個を取り除く。
        amount: Expr,
    },
    /// `player` のバトルポケモンを、`with` に入れたベンチポケモン（最初の 1 匹）と入れ替える。
    /// にげるではないので、にげられないときでも行え、エネルギーをトラッシュしない（上級ガイド p.25、33）。
    Switch {
        /// 入れ替える場の持ち主。
        player: PlayerSpec,
        /// バトル場に出すベンチポケモン。
        with: Var,
        /// 効果を受けるポケモン（上級ガイド p.25〜26）。
        receiver: SwitchReceiver,
    },
    /// ワザのダメージを与える。ダメージ計算（上級ガイド p.5〜6）を通し、対象が 2 匹以上なら同時に与える。
    /// ワザを使ったポケモンが与えるので、ワザの効果でないか、そのポケモンが場にいなければ何もしない。
    Damage(DamageSpec),
    /// 「このワザは失敗」。残りの効果を行わない。ワザ自身の条件による失敗なので、ワザを使ったことになり、
    /// ダメージを与える前なら、ダメージも与えない（上級ガイド p.39）。
    FailAttack,
    /// `cards` のエネルギーを、`to` のポケモン（最初の 1 匹）に 1 枚ずつつける。手札・山札・
    /// トラッシュのカードはつけ、場のポケモンに付いているカードはつけ替える。手札からつけるとき
    /// も、番に 1 回の手札からつける行動とは別に数える（上級ガイド p.29）。
    /// エネルギーでないカードは飛ばす。つける先につけられない特殊エネルギーは、いったんつけ、きぜつを
    /// 確かめるときにトラッシュする（公式 Q&A のブルンゲル「おせっかい」とストロングエネルギー、
    /// セキタンザンVMAX「ふんかだん」とダブルドラゴンエネルギー）。つけたことに変わりはない（つけ替えの
    /// 公式 Q&A のニンフィアEX「プレシャスリボン」から類推）。互換モードでは飛ばす（#238）。
    /// つけ替える先につけられない特殊エネルギーは、すぐトラッシュする（上級ガイド p.30）。
    /// つける先がこの効果を受けないなら、つけずにトラッシュする（公式 Q&A のシンボラー、スイクンと、
    /// テラキオンEX「パンプスマッシュ」、ビクティニEX「エナジーターボ」、メガライボルトEX「ターボボルト」）。
    /// つけたことにならないので、「その後」は行わない（公式 Q&A のアリアドス「トラップスレッド」と溶接工、
    /// リグレー「ちょっとずらす」とミストエネルギー）。手札からつけられないポケモンも同じ（類推）。
    /// 互換モードでは、場の外のカードは動かさない（#263）。
    /// 相手のポケモンには、自分のカードをつけない。
    /// 「エネルギーをつけるたび」の効果は、効果を解決し終えてから、つけた枚数ぶん働く（上級ガイド p.29、54）。
    AttachEnergy {
        /// つけるエネルギー。
        cards: Var,
        /// つける先のポケモン。
        to: Target,
    },
    /// `cards` のエネルギーを、変数 `to` のポケモンに、並びの順に 1 枚ずつつける（「それぞれに1枚ずつ
    /// つける」）。1 枚目を 1 匹目に、2 枚目を 2 匹目につけ、余ったカードはつけない。つけられないカードの
    /// 扱いは [`Effect::AttachEnergy`] と同じ。
    AttachEnergyToEach {
        /// つけるエネルギー。
        cards: Var,
        /// つける先のポケモン。
        to: Var,
    },
    /// `target` のポケモンそれぞれに、`duration` の間働くリスナー `trigger` をかける
    /// （「次の相手の番、このポケモンがワザのダメージを受けたとき」など）。
    /// 受けた効果なので、にげる・入れ替え・進化で消える（docs/design-effects.md 9.3）。
    Listen {
        /// かける先。リスナーの「このポケモン」になる。
        target: Target,
        /// 働く出来事と効果。効果の出どころは、この効果の出どころ。
        trigger: Box<Trigger>,
        /// 働く期間。
        duration: Duration,
    },
    /// 効果を使ったプレイヤーが、`duration` の間働くリスナー `trigger` を持つ（「このカードを使った番の終わりに、
    /// 〜する」）。どのポケモンも受けないので、「このポケモン」を含む出来事と効果は使えず、ポケモンが場を離れても
    /// 消えない。場にいるかぎり働く期間は受け付けない。
    ListenForYou {
        /// 働く出来事と効果。「自分」は効果を使ったプレイヤー。
        trigger: Box<Trigger>,
        /// 働く期間。
        duration: Duration,
    },
    /// 変数の最初のカードがグッズかサポートで、今使えるなら、その効果をこの効果として使う（「そのカードがサポートなら、
    /// その効果を、このワザの効果として使う」）。使える条件とコストは、手札から使うときと同じ。使ったカードは動かず、
    /// 手札から使ったことにもならない。それまでの変数はすべて捨てる。
    UseTrainerEffect(Var),
    /// 相手が、変数の最初のカードのサポートを手札から使う。効果で選ぶのは、このワザを使ったプレイヤー。
    /// 番に使える枚数には数えない。
    LetOpponentUse(Var),
    /// `target` のポケモンそれぞれに、`duration` の間働く継続効果 `effect` をかける
    /// （「次の相手の番、このポケモンが受けるワザのダメージは「-30」される」など）。
    /// 受けた効果なので、にげる・入れ替え・進化で消える（docs/design-effects.md 9.3）。
    ApplyContinuous {
        /// かける先。
        target: Target,
        /// かける継続効果。
        effect: ContinuousEffect,
        /// 働く期間。
        duration: Duration,
    },
    /// `target` のポケモンそれぞれに、場をはなれるまで、特性 `ability` を持たせる（「このポケモンは、場をはなれるまで
    /// 「〜」という効果の特性を持つ」）。ベンチにもどっても残り、進化か退化をすると消える
    /// （docs/design-effects.md 9.3）。
    GrantAbility {
        /// 特性を持つポケモン。
        target: Target,
        /// 特性の効果。「自分」は、特性を持つポケモンの持ち主。
        ability: Box<Passive>,
    },
    /// `player` に、`duration` の間働く継続効果 `effect` をかける（「次の相手の番、相手は手札から
    /// グッズを出して使えない」「この番、自分の闘ポケモンが使うワザの〜」）。ポケモンではなく
    /// プレイヤーが受けるので、ポケモンを守る効果では防げず、にげる・入れ替えでも消えない
    /// （上級ガイド p.37）。
    ApplyContinuousToPlayer {
        /// かける先。
        player: PlayerSpec,
        /// 効果を受けるもの。「自分」は `player`。[`ContinuousEffect::CannotPlay`] は
        /// [`Recipients::Players`] で、ポケモンにかかる効果は [`Recipients::Field`] で受ける。
        /// その時々の場のポケモンが受けるので、あとから場に出たポケモンも受ける。
        recipients: Recipients,
        /// 働く効果。
        effect: ContinuousEffect,
        /// 働く期間。
        duration: Duration,
        /// 「〜1枚につき」。あれば、効果の量に、この数を掛ける。数は、使ったときではなく、効果が働くときの
        /// もの（公式 Q&A の「コルニの本気」）。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        per: Option<PassiveCount>,
    },
    /// `player` と、その場のポケモンにかかっているワザの効果を、すべてなくす。特殊状態、ワザの効果で持った特性、
    /// 前の番に使ったワザの記録で決まる制限は残る（公式 Q&A の「ポケモンレンジャー」）。
    EndAttackEffects {
        /// 効果を受けているプレイヤー。
        player: PlayerSpec,
    },
    /// `target` のバトルポケモンを特殊状態 `condition` にする。ベンチのポケモンはならない
    /// （あそびかた「特殊状態」）。
    ApplyCondition {
        /// 特殊状態にするポケモン。
        target: Target,
        /// なる特殊状態。
        condition: SpecialCondition,
        /// どく・やけど・こんらんでのせるダメカンの数を効果文が決めるとき（「このワザのどくでは、ダメカンを
        /// 8 個のせる」）の数。ねむりなら、回復を確かめるコインの数（「このねむりで投げるコインは2回になり、
        /// すべてオモテが出ないと回復しない」）。`None` なら通常の数。ほかの特殊状態では使わない。
        counters: Option<u8>,
    },
    /// `target` のポケモンそれぞれの特殊状態を、すべて回復する。
    RecoverConditions {
        /// 回復するポケモン。
        target: Target,
    },
    /// `target` のポケモンの特殊状態を 1 つ回復する。値が無ければ、2 つ以上あるときは自分が選ぶ（「特殊状態も
    /// 1つ回復する」）。
    RecoverCondition {
        /// 回復するポケモン。
        target: Target,
        /// 回復する特殊状態。
        condition: Option<SpecialCondition>,
    },
    /// 「ポケモンのどうぐ」`cards` を、持ち主の場の `to`（最初の 1 匹）につける。もうどうぐがついて
    /// いるか、つけられなければ、つけない。場のポケモンについているどうぐは、同じ側の場の `to` につけ替える。
    AttachTool {
        /// つけるカードを入れた変数。
        cards: Var,
        /// つけるポケモン。
        to: Target,
    },
    /// このカードを、[`Ability::attached`](crate::Ability::attached) の種類で、持ち主の場の `to`（最初の 1 匹）に
    /// つける。このカードが場のポケモンなら、ついているカードと下に重なっているカードは、すべてトラッシュする。
    /// [`Effect::KnockOut`] できぜつさせていれば、きぜつしてトラッシュするときに、トラッシュする代わりにつける。
    AttachThisCard {
        /// つけるポケモン。
        to: Target,
    },
    /// `value` を数えて `store` に入れる。あとの文が、このあと変わる数の、今の値を使うときのもの。
    /// [`Expr::Count`] で読む。
    SetNumber {
        /// 数える式。
        value: Expr,
        /// 数を入れる変数。
        store: Var,
    },
    /// `player` がこの対戦に勝つ（「この対戦は自分の勝ちになる」）。残りの処理は行わない。
    WinGame {
        /// 勝つプレイヤー。
        player: PlayerSpec,
    },
    /// 手札か山札かトラッシュの `card`（最初の 1 枚）を、`pokemon`（最初の 1 匹）にのせて進化させる。そのまま進化
    /// できるか、1 進化をとばして進化できるときだけ行う。手札からなら、手札から出して進化させたことに
    /// なり（上級ガイド p.53）、「進化させたとき」の特性を使える。山札からなら使えない（公式 Q&A の
    /// ハハコモリ「こそだて」とモロバレル）。進化の時期の制限は、効果文に書かれていれば選ぶ元の条件で
    /// 表す（上級ガイド p.31）。
    Evolve {
        /// 進化先のカード。効果を使ったプレイヤーの手札か山札かトラッシュにあるもの。
        card: Var,
        /// 進化させる、効果を使ったプレイヤーの場のポケモン。
        pokemon: Var,
    },
    /// この番を終える（「使ったなら、番は終わる」）。効果を解決し、きぜつを確かめたあと、ほかの行動をせずに
    /// 番の終わりに進む。ワザを使っている途中の効果では何もしない。
    EndTurn,
    /// この番が終わったら、手番のプレイヤーがもう 1 回番を行う。間のポケモンチェックは行わない。
    ExtraTurn,
    /// `player` のサイドをすべて、ウラにして切り、山札の下にもどす。その後、もどした枚数ぶん、山札の上から、
    /// ウラのままサイドに置く。
    ReplacePrizes {
        /// サイドの持ち主。
        player: PlayerSpec,
    },
    /// `player` の、ウラになっているサイドを 1 枚選び、変数に入れる。まだオモテは見ない。無ければ空。
    ChooseFaceDownPrize {
        /// サイドの持ち主。
        player: PlayerSpec,
        /// 入れる変数。
        store: Var,
    },
    /// 自分のサイドを 1 枚以上 `up_to` 枚まで、位置で選び、選んだ順に変数に入れる。まだオモテは見ない。オモテに
    /// なっているサイドも選べる。無ければ空。
    ChoosePrizes {
        /// 選ぶ枚数の最大。
        up_to: u8,
        /// 入れる変数。
        store: Var,
    },
    /// 変数に入れた手札かトラッシュのカードを、入れた順に、ウラにして、持ち主のサイドの後ろに置く。サイドは 7 枚以上に
    /// なってもよい（公式 Q&A のウツロイドGX「パラサイトGX」）。
    PutInPrizes {
        /// 置くカード。
        cards: Var,
    },
    /// `player` のサイドを、選ばず、オモテも見ずに、すべて `store` に入れる（「サイドをすべて」）。
    CollectPrizes {
        /// サイドの持ち主。
        player: PlayerSpec,
        /// 入れる変数。
        store: Var,
    },
    /// `player` の山札を上から `count` 枚、誰も見ずに、ウラのままサイドの後ろに置く。足りなければ、あるだけ置く。
    PutDeckTopInPrizes {
        /// 山札とサイドの持ち主。
        player: PlayerSpec,
        /// 置く枚数。
        count: Expr,
    },
    /// `player` の山札のいちばん上のカードを、誰も見ずに、山札の下にもどす。
    PutDeckTopOnBottom {
        /// 山札の持ち主。
        player: PlayerSpec,
    },
    /// `player` の、ウラになっているサイドのオモテを、効果を使ったプレイヤーがすべて見る。見たカードを、並びの順に
    /// `store` に入れる。サイドの並びは変えない。
    LookAtPrizes {
        /// サイドの持ち主。
        player: PlayerSpec,
        /// 見たカードを入れる変数。
        store: Var,
    },
    /// `player` の、ウラになっているサイドを、ウラのまま切って置き直す。オモテのサイドは動かさない。
    ShufflePrizes {
        /// サイドの持ち主。
        player: PlayerSpec,
    },
    /// 変数に入れたサイドのオモテを、効果を使ったプレイヤーが見る。`face_up` なら、対戦が終わるまでオモテにする。
    ShowPrize {
        /// 見るサイド。
        prize: Var,
        /// 両者に見えるように、オモテのままにするか。
        face_up: bool,
    },
    /// 変数に入れたサイドを持ち主の手札に加え、変数に入れた手札か使用中のカードを、代わりにサイドに置く。オモテに
    /// なっていたサイドは、オモテのまま。
    SwapPrize {
        /// サイド。
        prize: Var,
        /// 同じ持ち主の、手札か使用中のカード。
        card: Var,
    },
    /// 変数に入れた、ウラになっているサイドを、持ち主の山札のいちばん上のカードと、ウラのまま入れ替える。
    SwapPrizeWithDeckTop {
        /// サイド。
        prize: Var,
    },
    /// `target` のポケモンそれぞれが、`duration` の間、変数に入れたワザを使えないようにする（「選ばれたワザが
    /// 使えない」）。
    ForbidAttack {
        /// かける先。
        target: Target,
        /// 使えないワザ。
        attack: Var,
        /// 変数のワザの代わりに、ほかのワザを使えなくするか（「選ばれたワザしか使えない」）。
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        others: bool,
        /// 働く期間。
        duration: Duration,
    },
    /// 変数に入れたスタジアムを、持ち主の場に出す。場にスタジアムがあれば、先にトラッシュする。手札から出したことには
    /// ならず、番に 1 枚の決まりとも別（公式 Q&A のフーディンEX「テレポートルーム」）。
    PutStadiumInPlay {
        /// 出すスタジアム。
        card: Var,
        /// 上側の効果を相手に向けるか。上下の向きを選んで出すスタジアムで `None` なら、自分が選ぶ。
        turned: Option<bool>,
    },
    /// `target` のポケモンがどくなら、そのどくでのせるダメカンを、`count` 個多くする。どくが回復するまで続き、重なる。
    MorePoisonCounters {
        /// どくのポケモン。
        target: Target,
        /// 多くする個数。
        count: u8,
    },
    /// カード固有の処理。カードの定義（[`CardCatalog::custom_effect`](crate::CardCatalog::custom_effect)）から引く。
    Custom(CustomId),
}

/// [`Effect::ChangePrizes`] での、とられるサイドの枚数の変え方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrizeChange {
    /// 多くとる。サイドをとれないポケモンからは、とれない。
    More(u8),
    /// 少なくなる。
    Fewer(u8),
    /// サイドをとれない。
    NoPrizes,
}

/// 効果で得たものを入れておく変数の番号。1 つの効果の解決の中だけで使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Var(pub u8);

/// カード固有の処理の番号。番号の振り方はカードの定義が決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CustomId(pub u32);

/// プレイヤーの指し方。効果を使ったプレイヤー（出どころのカードの持ち主）から見る。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerSpec {
    /// 自分。
    You,
    /// 相手。
    Opponent,
}

/// 効果の対象の場のポケモン。行う時点の盤面で決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    /// 効果の出どころのポケモン（「このポケモン」）。
    This,
    /// バトルポケモン。
    Active(PlayerSpec),
    /// ベンチポケモン全員。
    Bench(PlayerSpec),
    /// 場のポケモン全員。バトル場、ベンチの順。
    Field(PlayerSpec),
    /// おたがいの場のポケモン全員。自分、相手の順。
    BothFields,
    /// このポケモンを除く、場のポケモン全員。
    FieldExceptThis(PlayerSpec),
    /// 変数に入れたポケモンか、変数に入れて場に出したカードのポケモン。もう場にいないポケモンは除く。
    Chosen(Var),
    /// 「ワザを使ったポケモン」。この番に最後にワザを使った、番のプレイヤーのポケモン。ワザのあとに
    /// ベンチにもどっていても指す（公式 Q&A のロズレイド「どくのトゲ」、ノクタス「はんげきばり」）。
    /// 場を離れたか、ワザの効果で進化していれば誰も指さない（同じくゴツゴツメット）。
    AttackUser,
    /// 効果が働いた出来事のポケモン（「きぜつしたポケモン」「そのポケモン」）。出来事に合わせて働く効果
    /// だけが使う。
    EventPokemon,
}

/// 選ぶ元の場のポケモン。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PokemonGroup {
    /// バトルポケモン。
    Active(PlayerSpec),
    /// ベンチポケモン。
    Bench(PlayerSpec),
    /// 場のポケモン全員。
    Field(PlayerSpec),
    /// おたがいの場のポケモン全員。自分、相手の順。
    BothFields,
    /// おたがいのベンチポケモン全員。自分、相手の順。
    BothBenches,
}

/// ワザを選ぶ元（[`Effect::ChooseAttack`]）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackSource {
    /// 場のポケモン。いちばん上のカードのワザと、BREAK進化ポケモンが引きついだワザ。
    Pokemon(PokemonGroup, PokemonFilter),
    /// 変数に入れたカードのうち、条件に合うもの。
    Cards(Var, CardFilter),
    /// 対象のポケモンに重なっている、進化前のカード（「進化前に持っていたワザ」）。
    EvolvedFrom(Target),
    /// GX ワザを除いたもの（「ワザ（GXワザをのぞく）」）。
    ExceptGx(Box<AttackSource>),
}

impl AttackSource {
    /// GX ワザを除かない、もとの元。
    pub(crate) fn any_attack(&self) -> &AttackSource {
        let mut from = self;
        while let AttackSource::ExceptGx(inner) = from {
            from = inner;
        }
        from
    }
}

/// 進化の時期の制限（上級ガイド p.8）を守るか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvolveTiming {
    /// 効果での進化は、書かれていなければ守らない（上級ガイド p.31）。
    AnyTime,
    /// おたがいの最初の番と、この番に場に出たか進化したポケモンは除く。
    ByRule,
}

/// 選べる場のポケモン。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PokemonFilter {
    /// どれでも。
    Any,
    /// ダメカンがのっているポケモン。
    Damaged,
    /// 「別のポケモン」。変数に入れたポケモンと、変数に入れたカードが付いているポケモンを除く。
    Other(Var),
    /// このカードと同じ名前のポケモン（「『●●』がいる」）。名前は場のポケモンのいちばん上の
    /// カードで比べる。名前の ID はデータベースごとに違うので、カード ID で持つ。
    SameName(CardId),
    /// ダメカンがのっている、このタグを持つポケモン（「自分の『メガシンカex』1匹のHPを回復する」）。
    /// 回復する効果では、ダメカンののっていないポケモンを選べない（上級ガイド p.27）。
    /// タグはいちばん上のカードで判定する。
    DamagedWithTag(CardTag),
    /// このタグを持つポケモン（「相手の場の『ポケモンex』」）。いちばん上のカードで判定する。
    WithTag(CardTag),
    /// この進化段階のポケモン（「2進化ポケモン」）。いちばん上のカードで判定する。
    OfStage(Stage),
    /// このタイプのポケモン（「水ポケモン」）。タイプを足す効果を反映したタイプで比べる。
    OfType(EnergyType),
    /// 名前にこの言葉がつくポケモン（「名前に「ロトム」とつくポケモン」）。いちばん上のカードで判定する。
    NameContains(NamePartId),
    /// このタグを持つ、変数に入れたポケモンとは別のポケモン（「「古代」のポケモンを2匹まで」の 2 匹目）。
    OtherWithTag(Var, CardTag),
    /// このタイプの、変数に入れたポケモンとは別のポケモン（「自分の別の超ポケモン」）。
    OtherOfType(Var, EnergyType),
    /// 変数に入れたカード（最初の 1 枚）へ、1 進化をとばして進化できるたねポケモン。最初の番と、
    /// この番に場に出たポケモンは除く（「ふしぎなアメ」の括弧書き）。
    SkipsStage1Into(Var),
    /// [`PokemonFilter::SkipsStage1Into`] と同じで、進化の時期の制限を守らない。
    SkipsStage1AnyTimeInto(Var),
    /// 変数に入れたカード（最初の 1 枚）へ、そのまま進化できるポケモン。
    EvolvesInto(Var, EvolveTiming),
    /// 今、進化の時期の制限（[`EvolveTiming::ByRule`]）にかからない、この進化段階のポケモン。進化先が
    /// あるかは見ない。
    EvolvableOfStage(Stage),
    /// 今、進化の時期の制限にかからず、その名前から進化するカードがカードの一覧にあるポケモン（公式 Q&A の
    /// シンカソーダ、ポケモンブリーダーの育成）。進化先が山札やデッキにあるかは見ない。
    Evolvable,
    /// [`PokemonFilter::Evolvable`] のうち、このタグを持つカードに進化できるポケモン（公式 Q&A のレッド&グリーンと
    /// イーブイGX）。
    EvolvableIntoTag(CardTag),
    /// たねポケモンのうち、[`PokemonFilter::Evolvable`] で、1 進化ポケモンのカードに進化できるもの（偉大な大樹）。
    BasicEvolvableIntoStage1,
    /// このカードと同じ名前のポケモンに、そのまま進化できるポケモン（「「●●」に進化できるポケモン」）。進化の時期の
    /// 制限は見ない。
    EvolvesIntoCard(CardId),
    /// ダメカンがちょうどこの数のっているポケモン（「ダメカンが6個のっている相手のポケモン」。
    /// 公式 Q&A のグレイシアex「ユークレース」）。
    WithDamageCounters(u16),
    /// 進化しているポケモン（「相手の進化しているポケモン」）。進化前のカードの上にのっているものだけ。
    Evolved,
    /// 進化している、このタイプのポケモン（「自分の進化している超ポケモン」）。
    EvolvedOfType(EnergyType),
    /// 残り HP がこの値以下のポケモン（「残りHPが「50」以下の相手のポケモン」）。
    RemainingHpAtMost(Hp),
    /// 最大 HP がちょうどこの値のポケモン（「最大HPが「30」の自分のベンチポケモン」）。増減する効果を反映し、のっている
    /// ダメカンは見ない（公式 Q&A のププリン「ぷにぷにサークル」とエキサイトスタジアム）。
    MaxHpIs(Hp),
    /// ダメカンがのっているか、特殊状態のポケモン（「HPを「60」回復し、特殊状態もすべて回復する」）。HP がまんたんでも、
    /// 特殊状態なら選べる（公式 Q&A のポケモンセンターのお姉さん）。
    DamagedOrInCondition,
    /// 選ぶ元から「このポケモン」を除いた中で、残り HP が一番少ないポケモン。同じ値なら、どれも選べる
    /// （公式 Q&A のインテレオン「しとめる」）。
    LeastRemainingHpExceptThis,
    /// 書かれた条件をすべて満たすポケモン（「ベンチの炎タイプの「メガシンカex」」）。
    AllOf(PokemonTraits),
    /// このワザか特性を持つポケモン（「ワザ「りんしょう」を持つポケモン」）。特性がなくなっているポケモンは、
    /// 特性を持たない（上級ガイド p.47）。
    WithSkill(Skill),
    /// `PlayerSpec` の場のポケモンのどれかと、同じタイプのポケモン（「相手の場のポケモンと同じタイプの
    /// ポケモン」）。タイプを足す効果を反映したタイプで比べる。
    SharesTypeWithField(PlayerSpec),
    /// `PlayerSpec` のバトルポケモンと、タイプを 1 つでも共にするポケモン（「相手のバトルポケモンと同じタイプの」。
    /// 公式 Q&A のオーベム「シンクロノイズ」）。
    SharesTypeWithActive(PlayerSpec),
    /// 「ポケモンのどうぐ」か特殊エネルギーがついているポケモン。
    WithToolOrSpecialEnergy,
    /// 変数に入れた、場のポケモンについているどうぐ（最初の 1 枚）を、つけ替えられる、同じ側の別のポケモン。
    TakesTool(Var),
}

/// [`PokemonFilter::AllOf`] の条件。`None` と `false` の条件は見ない。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PokemonTraits {
    /// このタイプ。タイプを足す効果を反映したタイプで比べる。
    pub energy_type: Option<EnergyType>,
    /// [`PokemonTraits::energy_type`] の代わりに、このタイプでもよい（「超または鋼ポケモン」）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub or_type: Option<EnergyType>,
    /// さらに、このタイプでもよい（「草または炎または水タイプ」）。[`PokemonTraits::or_type`] と一緒に使う。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub third_type: Option<EnergyType>,
    /// 「（悪ポケモンをのぞく）」。このタイプのポケモンを除く。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub except_type: Option<EnergyType>,
    /// 名前につく言葉。いちばん上のカードで判定する。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_part: Option<NamePartId>,
    /// この進化段階。いちばん上のカードで判定する。
    pub stage: Option<Stage>,
    /// 進化ポケモン（1 進化か 2 進化）。いちばん上のカードで判定する。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub evolved: bool,
    /// このタグ。いちばん上のカードで判定する。
    pub tag: Option<CardTag>,
    /// 「（「ルールを持つポケモン」をのぞく）」。このタグのポケモンを除く。いちばん上のカードで判定する。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub except_tag: Option<CardTag>,
    /// このカードと同じ名前。
    pub name: Option<CardId>,
    /// [`PokemonTraits::name`] の代わりに、このカードと同じ名前でもよい（「「●●」または「▲▲」」）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub or_name: Option<CardId>,
    /// 「（「●●」をのぞく）」。このカードと同じ名前のポケモンを除く。
    pub except_name: Option<CardId>,
    /// 「別のポケモン」。このポケモンを除く。
    pub except_this: bool,
    /// 「ポケモンのどうぐ」がついている。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub with_tool: bool,
    /// 「ポケモンのどうぐ」を、もう 1 枚つけられる。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tool_room: bool,
    /// 「ポケモンのどうぐ」がついていない。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub without_tool: bool,
    /// 特性を持つ。特性がなくなっているポケモンは含まない（上級ガイド p.47）。
    pub with_ability: bool,
    /// ついているエネルギー。
    pub energy: Option<EnergyFilter>,
    /// このカードと同じ名前の「ポケモンのどうぐ」がついている。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<CardId>,
    /// ダメカンがのっている。
    pub damaged: bool,
    /// 残り HP。
    pub remaining_hp: Option<(Cmp, Hp)>,
    /// 最大 HP がこの値以上。増減する効果を反映する。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_hp_at_least: Option<Hp>,
    /// にげるためのエネルギーが、ちょうどこの個数。増減する効果を反映する。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retreat_cost: Option<RetreatCost>,
    /// `PlayerSpec` の場のポケモンのどれかと、同じ名前。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_name_as_field: Option<PlayerSpec>,
    /// ダメカンがのっているか、特殊状態（[`PokemonFilter::DamagedOrInCondition`]）。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub damaged_or_in_condition: bool,
}

/// カードを選ぶ元。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardSource {
    /// `player` の領域。
    Zone {
        /// 領域の持ち主。
        player: PlayerSpec,
        /// 領域。
        zone: CardZone,
    },
    /// `PlayerSpec` のトラッシュ。手札にも山札にももどせないカード
    /// （[`ContinuousEffect::StaysInDiscard`](crate::ContinuousEffect::StaysInDiscard)）も入る。
    WholeDiscard(PlayerSpec),
    /// [`Effect::LookAtDeckTop`] か [`Effect::LookAtDeckBottom`] で見たカードのうち、まだ山札にあるもの。
    Looked(Var),
    /// `target` のポケモンに付いているエネルギー。
    Attached(Target),
    /// `target` のポケモンに付いている「ポケモンのどうぐ」。
    Tools(Target),
    /// この効果を持つ、付いているか、トラッシュにあるカード（特殊エネルギーとどうぐの「このカード」）。
    #[serde(alias = "ThisEnergy")]
    ThisCard,
    /// 手札から使っている途中の、この効果を持つトレーナーズ（「この「●●」はトラッシュせず、」）。使い終わるまで
    /// トラッシュに無い（公式 Q&A のダークトリニティ）。ワザの効果として使ったときは、手札から使っていないので空。
    Playing,
    /// 場に出ているスタジアム。どちらのプレイヤーが出したものでもよい。
    Stadium,
    /// `PlayerSpec` が出した、場のスタジアム。
    StadiumOf(PlayerSpec),
    /// 変数に入れたカード。選んだカードを 1 枚ずつ動かすとき（「好きなようにつける」）に、動かした
    /// カードを [`Effect::Exclude`] で除きながら使う。
    Chosen(Var),
}

/// カードを選ぶ領域。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardZone {
    /// 山札。
    Deck,
    /// 手札。
    Hand,
    /// トラッシュ。
    Discard,
    /// ロストゾーン。枚数を数えるために使う。
    LostZone,
}

/// 選べるカード。
///
/// 効果文の言い回しの単位（「草ポケモン」「メガシンカex」「サポート」）を、[`CardFilter::and`]、
/// [`CardFilter::or`]、[`CardFilter::except`] で組み合わせる。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardFilter {
    /// どれでも（「好きなカード」）。
    Any,
    /// ポケモン。
    Pokemon,
    /// たねポケモン。
    BasicPokemon,
    /// この進化段階のポケモン（「1進化ポケモン」）。
    PokemonOfStage(Stage),
    /// 最大 HP がこの値以下のポケモン（「HPが「70」以下のたねポケモン」）。カードに書かれた HP で比べる。
    HpAtMost(Hp),
    /// にげるためのエネルギーがこの個数のポケモン。カードに書かれた個数で比べる。
    RetreatCostIs(RetreatCost),
    /// このタイプのポケモン（「草ポケモン」「闘タイプのたねポケモン」のタイプ）。
    PokemonOfType(EnergyType),
    /// このタグを持つポケモン（「メガシンカex」「ルールを持つポケモン」）。
    PokemonWithTag(CardTag),
    /// このタグを持つカード（「「古代」のカード」「「れんげき」のカード」）。ポケモンに限らない。
    WithTag(CardTag),
    /// 名前にこの言葉がつくカード（「名前に「ロケット団」とつくサポート」）。
    NameContains(NamePartId),
    /// このカードと同じ名前のカード（「『●●』を1枚選び」）。[`PokemonFilter::SameName`] と同じく、
    /// 名前の ID ではなくカード ID で持つ。
    SameName(CardId),
    /// 基本エネルギー。
    BasicEnergy,
    /// このタイプの基本エネルギー。
    BasicEnergyOf(EnergyType),
    /// このタイプのエネルギー（「炎エネルギー」）。ポケモンについているなら、すべてのタイプとして働くものも
    /// 含む（上級ガイド p.43）。場の外にある特殊エネルギーは、どのタイプでもない（「ポケモンについている
    /// かぎり」。公式 Q&A のビリジオンEX「エメラルドスラッシュ」とプリズムエネルギー）。
    EnergyOf(EnergyType),
    /// 手札から出せるカード。「手札から「ACE SPEC」のカードを出して使えない」などの効果を
    /// 受けていると、選べない（公式 Q&A のポリゴンZ「クレイジーコード」とレガシーエネルギー）。
    AttachableFromHand,
    /// ベンチに出せるポケモン。「〜の効果によってしか場に出せない」ポケモンは、選べない（公式 Q&A の
    /// イルカマンex）。
    CanBeBenched,
    /// この種類のトレーナーズ（「サポート」「グッズ」）。
    Trainer(TrainerKind),
    /// トレーナーズ（「トレーナーズを1枚選び」）。
    AnyTrainer,
    /// 同じ選択ですでに選んだカードのどれとも、タイプが違うカード（「それぞれちがうタイプの
    /// 基本エネルギー」）。タイプはポケモンのタイプか、基本エネルギーのタイプ。タイプの無いカードは
    /// どのカードとも違うとする。選んでいる途中でなければ、どのカードも満たす。
    DifferentTypeFromPicked,
    /// 特性を持つポケモン（「（特性を持つポケモンをのぞく）」）。
    PokemonWithAbility,
    /// このワザか特性が書かれたポケモン（「ワザ「だんけつのつばさ」を持つポケモン」）。
    WithSkill(Skill),
    /// `PlayerSpec` の場のポケモンのどれかと、同じ名前のポケモン（「相手の場のポケモンと同じ名前の
    /// ポケモン」）。
    SameNameAsField(PlayerSpec),
    /// `PlayerSpec` の場のポケモンのどれかと、同じタイプのポケモン。場のポケモンのタイプは、タイプを足す効果を
    /// 反映する。
    SharesTypeWithField(PlayerSpec),
    /// 変数に入れたカードではないカード（「（このカードの効果でトラッシュしたエネルギーは選べない。）」）。
    NotChosen(Var),
    /// 対象のポケモンのどれかから、そのまま進化するカード（「このポケモンから進化するカード」）。
    EvolvesFrom(Target, EvolveTiming),
    /// すべてを満たす。
    AllOf(Vec<CardFilter>),
    /// どれかを満たす（「ポケモンまたは基本エネルギー」）。
    AnyOf(Vec<CardFilter>),
    /// 満たさない。
    Not(Box<CardFilter>),
    /// 持ち主の場のたねポケモンのどれかへ、1 進化をとばして進化できる 2 進化ポケモン。
    /// 進化させるたねポケモンの条件は [`PokemonFilter::SkipsStage1Into`] と同じ。
    SkipsStage1,
    /// [`CardFilter::SkipsStage1`] と同じで、進化の時期の制限を守らない（公式 Q&A のメガニウム「そうじゅくハーブ」）。
    SkipsStage1AnyTime,
    /// 変数に入れた基本エネルギーのどれかと、同じタイプのポケモン（「つけたエネルギーと同じタイプの」）。ポケモンのタイプは
    /// カードのタイプで比べる。
    PokemonOfTypeAmong(Var),
    /// 変数に入れたカードのどれとも、タイプが違うカード（「別のタイプの基本エネルギー」）。比べるタイプは
    /// [`CardFilter::DifferentTypeFromPicked`] と同じ。
    DifferentTypeFrom(Var),
    /// 抵抗力がこのタイプのポケモン。
    ResistsType(EnergyType),
    /// 対象のポケモンのどれかについている基本エネルギーと、同じタイプのポケモン。ポケモンのタイプはカードの
    /// タイプで比べる（公式 Q&A のマホイップとスコヴィラン）。
    PokemonOfBasicEnergyOn(Target),
    /// このカードと同じ名前のポケモンから、そのまま進化するポケモン（「「●●」から進化するカード」）。
    EvolvesFromCard(CardId),
    /// 進化元の名前にこの言葉がつくポケモン（「名前に「化石」とつくグッズから進化するポケモン」）。
    EvolvesFromNameContains(NamePartId),
    /// 同じ選択ですでに選んだカードのどれとも、名前が違うカード（「それぞれちがう名前の」）。選んでいる途中で
    /// なければ、どのカードも満たす。
    DifferentNameFromPicked,
    /// `PlayerSpec` のトラッシュにあるポケモンのどれかと、同じ名前のポケモン。
    SameNameAsDiscarded(PlayerSpec),
    /// 1 枚で場に出せる、変数に入れたカードとは別の名前のスタジアム。
    OtherStadium(Var),
    /// 手札のサポートで、持ち主が今使える。番に使える枚数は見ない。
    UsableSupporter,
}

/// 選ぶ数。
///
/// 対象が足りなければ、指定に一番近い数を選ぶ（上級ガイド p.17、40）。トレーナーズと特性では、
/// カードを 1 枚も選ばないと何も変わらないなら、どれも 1 枚以上を選ぶ（p.40〜41）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Selection {
    /// ちょうどこの数。ただし、山札や自分の手札から条件つきで選ぶときは、ほかのプレイヤーが
    /// 確かめられないので、少なくても 0 枚でもよい（上級ガイド p.16、68〜69）。
    Exactly(Expr),
    /// この数まで。0 でもよいが、山札や見たカードから種類を問わずに選ぶときは 1 枚以上（上級ガイド
    /// p.16、40〜41）。
    UpTo(Expr),
    /// 好きなだけ。0 でもよい。
    AnyNumber,
    /// 1 つ目の数以上、2 つ目の数以下。
    Between(Expr, Expr),
    /// 同じポケモンを何度選んでもよく、合わせてちょうどこの回数（「1匹を2回以上選べる」）。ポケモンを選ぶ
    /// ときだけ使い、変数には選んだ回数だけ入る。
    Repeated(Expr),
    /// すべてを、1 つずつ選んだ順に。並べる順番を決めるのに使う。
    All,
    /// ついているエネルギーを、合わせてこの個数（「エネルギーを2個選び」）。1 枚で複数個ぶんのエネルギーは
    /// 個数で数える（上級ガイド p.24、30）。2 個ぶんの 1 枚を、1 個ぶんとして選んでも、2 個ぶんとして選んでも
    /// よい（公式 Q&A のフライゴン「デザートウインド」とメガニウム）。足りなければ、すべてを選ぶ。
    Units(Expr),
    /// ついているエネルギーを、合わせてこの個数まで（「エネルギーを2個まで選び」）。数え方は
    /// [`Selection::Units`] と同じで、途中でやめてよい。
    UpToUnits(Expr),
    /// ついているエネルギーを、これらのタイプについて 1 個ずつ（「炎水雷エネルギーを1個ずつ選び」）。複数のタイプとして
    /// 働くエネルギーは、どれか 1 つのぶんとして選ぶ。複数個ぶんの 1 枚は、その個数のタイプのぶんとしても選べる。できるだけ多くのタイプのぶんを選ぶ（公式 Q&A の
    /// ルギア「エレメンタルブラスト」とプリズムエネルギー）。[`CardSource::Attached`] から選ぶときに使う。
    OneOfEach(Vec<EnergyType>),
}

/// 動かす先。どのカードも、そのカードの持ち主の領域へ動く。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Destination {
    /// 手札。
    Hand,
    /// トラッシュ。
    Discard,
    /// ロストゾーン。トラッシュしたことにはならない（公式 Q&A のブーメランエネルギー）。
    LostZone,
    /// 山札の上。複数のカードは 1 枚ずつ置くので、最後のカードがいちばん上になる。
    DeckTop,
    /// 山札の下。複数のカードは 1 枚ずつ置くので、最後のカードがいちばん下になる。
    DeckBottom,
    /// ベンチ。ポケモンを、空きがあるぶんだけ出す。効果で出すので、進化ポケモンも進化前のカード無しで
    /// 出せ、進化したことにはならない（公式 Q&A のロトム「ロトコール」とロトムVSTAR）。たねポケモンに
    /// 限るかは、選ぶ条件で決める。
    Bench,
}

/// コインの投げ方。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Flips {
    /// この回数投げる。
    Times(Expr),
    /// ウラが出るまで投げる。
    UntilTails,
}

/// 入れ替えで効果を受けるポケモン（上級ガイド p.25〜26）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SwitchReceiver {
    /// バトルポケモン（「バトルポケモンをベンチポケモンと入れ替える」）。
    Active,
    /// 選んだベンチポケモン（「ベンチポケモンを選び、バトルポケモンと入れ替える」）。
    Benched,
}

/// 数の式。行う時点の盤面で求める。結果は 0 以上で、あふれるときは上限で止める。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Expr {
    /// 定数。
    Const(u16),
    /// 変数に入れたコインの結果のうち、オモテの数。
    Heads(Var),
    /// 変数に入れたコインの結果のうち、ウラの数。
    Tails(Var),
    /// 変数に入れたものの数（カード、ポケモン、投げたコイン）。
    Count(Var),
    /// 変数に入れたカードのうち、`filter` のカードの枚数（「その中にある基本水エネルギーの枚数」）。
    CountOf(Var, CardFilter),
    /// 変数に入れたポケモンと基本エネルギーのタイプの数（「見せたポケモンのタイプの数」）。同じタイプは 1 つと数える。
    TypesOf(Var),
    /// 変数に入れたポケモンのカードに書かれている HP の合計。ポケモンでないカードは 0。
    PrintedHpOf(Var),
    /// 変数に入れた、場のポケモンについているカードが、このタイプのエネルギーの何個ぶんとして働くか（「トラッシュした
    /// 闘エネルギーの数」。公式 Q&A のボスゴドラ「ロックスタンプ」とダブルマグマエネルギー）。ついている間に数える。
    EnergiesAmong(Var, EnergyType),
    /// 対象のポケモンのタイプの数（「自分のベンチポケモンのタイプの数」）。タイプを足す効果を反映し、2 つのタイプを
    /// 持つポケモンは両方を数える。同じタイプは 1 つと数える。
    TypesOn(Target),
    /// `player` の領域のカードの枚数。
    CardsIn {
        /// 領域の持ち主。
        player: PlayerSpec,
        /// 領域。
        zone: CardZone,
    },
    /// 選ぶ元のカードのうち、`filter` のカードの枚数（「自分のトラッシュにある超ポケモンの枚数」
    /// 「ついている『ポケモンのどうぐ』の数」）。
    CardsMatching {
        /// 数える元。
        from: CardSource,
        /// 数えるカード。
        filter: CardFilter,
    },
    /// 選ぶ元のカードのうち、`filter` のカードを、あと何枚選べるか。[`Expr::CardsMatching`] と違い、トラッシュから
    /// 動かせないカードは数えない。
    SelectableCards {
        /// 選ぶ元。
        from: CardSource,
        /// 選ぶカード。
        filter: CardFilter,
    },
    /// 対象のポケモンの数。
    PokemonCount(Target),
    /// 選ぶ元の場のポケモンのうち、`filter` を満たすものの数。
    PokemonMatching {
        /// 数える場のポケモン。
        from: PokemonGroup,
        /// 数えるポケモン。
        filter: PokemonFilter,
    },
    /// `player` のベンチの空き。
    BenchRoom(PlayerSpec),
    /// `player` のサイドの残り枚数。
    PrizesRemaining(PlayerSpec),
    /// `player` の、ウラになっているサイドの枚数。
    FaceDownPrizes(PlayerSpec),
    /// 前の番に `player` がとったサイドの枚数。番のあとのポケモンチェックでとったものは数えない。
    PrizesTakenLastTurn(PlayerSpec),
    /// 対象のポケモンにのっているダメカンの合計。
    DamageCounters(Target),
    /// 効果が働いた出来事で受けたワザのダメージぶんの、ダメカンの数。残り HP より多くても、受けたダメージの
    /// ぶん（公式 Q&A のマフィティフ「ほうふく」）。
    CountersReceived,
    /// 最後の相手の番に、対象のポケモンが相手のワザで受けたダメージぶんの、ダメカンの数の合計。回復していても、
    /// ベンチにもどっていても変わらない（公式 Q&A のメガヘラクロスex「パンツァーホーン」）。
    AttackDamageTaken(Target),
    /// 変数 `picked` に入れたポケモンのうち、`pokemon` に入れたポケモンの回数（[`Selection::Repeated`]）。
    TimesPicked {
        /// 選んだポケモン。
        picked: Var,
        /// 数えるポケモン。
        pokemon: Var,
    },
    /// 対象のポケモンに付いているエネルギーの個数の合計（「エネルギーの数」）。1 枚で複数個ぶんの
    /// エネルギーは個数で数える（公式 Q&A のスナノケガワ「じばさくれつ」、クエスパトラ「サイコキネシス」）。
    Energies(Target),
    /// 対象のポケモンに付いている、このタイプとして働くエネルギーの個数の合計（「悪エネルギーが
    /// ついているなら」）。すべてのタイプとして働くものも数える（上級ガイド p.43）。
    EnergiesOf(Target, EnergyType),
    /// 対象のポケモンに付いている、2 つのタイプのどちらかとして働くエネルギーの個数の合計（「炎と雷エネルギーの
    /// 数」）。両方のタイプとして働くものも 1 個と数える（公式 Q&A のメガレックウザex「ストームエメラルダ」）。
    EnergiesOfEither(Target, EnergyType, EnergyType),
    /// 宣言したワザを使うためのエネルギーより多くついている、このタイプのエネルギーの数（「このワザを使うための
    /// エネルギーより、多くついている悪エネルギーの数」）。どのワザと比べるかは [`Cond::EnergiesOverCost`] と同じ。
    EnergiesOverCostOf(EnergyType),
    /// 対象のポケモンの、にげるためのエネルギーの数の合計。増減する効果を反映する。
    RetreatCost(Target),
    /// 対象のポケモンの残り HP の合計を、ダメカンの数に直したもの（10 につき 1）。
    RemainingCounters(Target),
    /// 解決しているワザが、相手のバトルポケモンに与えたダメージの合計（「相手のバトルポケモンに与えたダメージ
    /// ぶん、このポケモンのHPを回復する」）。
    DamageDealt,
    /// 条件を満たせば 1、満たさなければ 0（「〜なら、30ダメージ追加」の量に掛ける）。
    Holds(Box<Cond>),
    /// 和。
    Add(Box<Expr>, Box<Expr>),
    /// 差。0 より小さくはならない。
    Sub(Box<Expr>, Box<Expr>),
    /// 積。
    Mul(Box<Expr>, Box<Expr>),
    /// 小さいほう。
    Min(Box<Expr>, Box<Expr>),
}

/// 比べ方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cmp {
    /// 等しい。
    Eq,
    /// 等しくない。
    Ne,
    /// 小さい。
    Lt,
    /// 以下。
    Le,
    /// 大きい。
    Gt,
    /// 以上。
    Ge,
}

/// 条件の式。行う時点の盤面で判定する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cond {
    /// すべて満たす。空なら満たす。
    And(Vec<Cond>),
    /// どれかを満たす。空なら満たさない。
    Or(Vec<Cond>),
    /// 満たさない。
    Not(Box<Cond>),
    /// 2 つの数を比べる。
    Compare(Expr, Cmp, Expr),
    /// 前の番に、`player` のポケモンがきぜつしていた（「前の相手の番に、自分のポケモンが
    /// きぜつしていたなら」）。何匹きぜつしても 1 度だけ働く（上級ガイド p.55〜56）。
    KnockedOutLastTurn(PlayerSpec),
    /// 前の番に、`player` の `pokemon` を満たすポケモンが、`when` のとおりにきぜつしていた（「前の相手の
    /// 番に、ワザのダメージで、自分の闘ポケモンがきぜつしていたなら」）。ポケモンは、きぜつしたときの
    /// カードとタイプで判定する。ポケモンチェックでのきぜつは数えない（公式 Q&A のルカリオ
    /// 「アベンジナックル」、テラキオン「かたきうち」）。
    KnockedOutLastTurnWhere {
        /// きぜつしたポケモンの持ち主。
        player: PlayerSpec,
        /// きぜつしたポケモン。今の盤面で決まる条件（のっているダメカンなど）は満たさない。
        pokemon: PokemonFilter,
        /// きぜつのしかた。
        when: KnockOutCondition,
    },
    /// 解決しているワザのダメージで、`player` のポケモンがきぜつする（「このワザのダメージで、相手の
    /// ポケモンがきぜつしたなら」）。ワザの効果できぜつしたポケモンは数えない。
    KnockedOutByThisAttack(PlayerSpec),
    /// `player` の最初の番の中（「最初の自分の番にだけ1回使える」）。
    FirstTurnOf(PlayerSpec),
    /// 後攻プレイヤーの最初の番の中。
    SecondPlayersFirstTurn,
    /// この番に、`player` が手札からこのトレーナーズを出して使っていた（「この番、手札からサポートを出して
    /// 使っていたなら」）。
    PlayedThisTurn(PlayerSpec, CardFilter),
    /// 前の `player` の番に、`user` のポケモンがワザを使っていた。こんらんなどで使ったことにならなかった
    /// ワザは数えない（上級ガイド p.39、公式 Q&A のコライドン「はじょうもうこう」）。
    AttackedLastTurn {
        /// ワザを使ったプレイヤー。
        player: PlayerSpec,
        /// ワザを使ったポケモン。
        user: LastAttacker,
        /// ワザの名前。`None` ならどのワザでもよい。
        attack: Option<String>,
    },
    /// この番に、対象のどれかが進化していた（上級ガイド p.64）。
    Evolved(Target),
    /// 対象のどれかに、進化前のカードが重なっている。特性などで直接場に出た進化ポケモンは満たさない。
    HasPreEvolution(Target),
    /// この番に、対象のどれかが、このカードと同じ名前のポケモンから進化していた（「この番、このポケモンが
    /// 「●●」から進化していたなら」）。
    EvolvedFrom(Target, CardId),
    /// この番に、対象のどれかに、手札から「ポケモンのどうぐ」をつけていた。もう付いていなくてもよい
    /// （公式 Q&A のコジョンド「たつじんのムチ」）。
    ToolAttachedFromHand(Target),
    /// この番に、対象のどれかがベンチからバトル場に出ていた（上級ガイド p.63〜64）。
    MovedFromBench(Target),
    /// 前の番に、対象のどれかがベンチからバトル場に出ていた（「前の相手の番に、相手のバトルポケモンが、ベンチから
    /// バトル場に出ていたなら」）。進化か退化をしたポケモンには数えない（公式 Q&A のデカグース）。
    MovedFromBenchLastTurn(Target),
    /// 前の番に、対象のどれかがバトル場からにげていた（「前の相手の番に、そのポケモンがバトル場からにげていた
    /// なら」）。進化か退化をしたポケモンには数えない（公式 Q&A のスカタンクV）。
    RetreatedLastTurn(Target),
    /// 最後の相手の番に、対象のどれかが、バトル場で相手のワザのダメージを受けていた。受けたときの場所で決まり、
    /// そのあとベンチにもどっていてもよい（公式 Q&A のウソッキー「つよめにかえす」）。
    DamagedInActive(Target),
    /// この番に、対象のどれかが HP を回復していた。10 以上の回復だけを数える（上級ガイド p.65）。
    Healed(Target),
    /// この番に、対象のどれかが使ったワザのダメージや効果で、持ち主が投げたコインにウラが出ていた（「ワザのダメージや
    /// 効果で自分がコインを投げてウラが出たなら」）。投げなおしたら、あとの結果で決める（公式 Q&A のからぶりほけんと
    /// ルミナスメイズの森）。
    AttackCoinTails(Target),
    /// 対象のどれかが、この特殊状態になっている（「相手のバトルポケモンがどくなら」）。`None` なら、
    /// どの特殊状態でもよい（「特殊状態なら」）。
    InCondition(Target, Option<SpecialCondition>),
    /// 宣言したワザに必要なエネルギーより、この個数以上多く、このポケモンにエネルギーがついている（「この
    /// ワザを使うためのエネルギーより、2個多くエネルギーがついているなら」）。「このワザとして使う」で選んだ
    /// ワザなら、もとのワザに必要なエネルギーと比べる（公式 Q&A のカラマネロ「スキルコントロール」）。
    EnergiesOverCost(u8),
    /// 宣言したワザに必要なエネルギーのほかに、挙げたタイプのエネルギーが 1 個ずつ、このポケモンについている
    /// （「追加で炎水雷エネルギーが1個ずつついているなら」）。同じタイプを 2 つ挙げれば、2 個。どのワザと比べるかは
    /// [`Cond::EnergiesOverCost`] と同じ。
    EnergiesOverCostOfEach(Vec<EnergyType>),
    /// 変数に入れたワザに必要なエネルギーが、このポケモンについている。カードに書かれたエネルギーで比べ、減らす効果は
    /// 働かない（公式 Q&A のメタモン「どこでもコピー」とカウンターゲイン）。ワザの効果文の条件でエネルギーが要らない
    /// なら、ついているとみなす（同じくヤドキング「まるごし」）。
    HasEnergyFor(Var),
    /// 対象のどれかがバトル場にいる（「このカードをつけているポケモンがバトル場にいるなら」）。
    IsActive(Target),
    /// 対象のどれかの抵抗力が、このタイプ。抵抗力をなくす効果を反映する（公式 Q&A のガントル「うちおとす」）。
    Resists(Target, EnergyType),
    /// 1 つ目の対象のどれかの弱点が、2 つ目の対象のどれかのタイプ（「弱点のタイプと、相手のバトルポケモンのタイプが
    /// 同じなら」）。弱点をなくす効果や、タイプを足す効果を反映する。
    WeakToTypeOf(Target, Target),
    /// 対象のどれかが、この条件を満たす。
    Matches(Target, PokemonFilter),
    /// この番に、`player` が名前にこの文字列を含む特性を使っていた（「この番、名前に『おくのて』と
    /// つく特性を使っていたなら」）。宣言して使う特性も数え、使ったポケモンが場を離れても数える。
    UsedAbilityNamed(PlayerSpec, String),
    /// この対戦で、`player` が VSTAR パワーを使っていた（「自分がすでにVSTARパワーを使っていたなら」）。
    VstarPowerUsed(PlayerSpec),
    /// この対戦で、`player` が GX ワザを使っていた（「自分がすでにGXワザを使っていたなら」）。
    GxAttackUsed(PlayerSpec),
    /// `player` の `recipients` が、この番の終わりまで続く `effect` を、もう受けている。同じ効果をもう一度かけても
    /// 変わらない（公式 Q&A のカスミ&カンナとマチスの作戦）。
    UnderEffectThisTurn {
        /// 効果を受けているプレイヤー。
        player: PlayerSpec,
        /// 効果を受けるもの。
        recipients: Box<Recipients>,
        /// 効果。
        effect: Box<ContinuousEffect>,
    },
    /// 前の `player` の番に、`player` のポケモンが GX ワザを使っていた。
    GxAttackedLastTurn(PlayerSpec),
    /// `player` の場のポケモンのどれかと同じ名前のポケモンが、効果を使うプレイヤーの山札に残っているかも
    /// しれない。デッキに入れられる枚数が、すべて自分の場とトラッシュに見えている名前は、残っていない
    /// （公式 Q&A のラブラブボール）。
    SameNameMayRemain(PlayerSpec),
    /// おたがいの手札に、同じ名前のカードがある。
    HandsShareName,
    /// 相手プレイヤーが、この効果を受ける（「相手は相手自身の〜を選び」など、相手が行う文の条件。ガラガラ
    /// 「ようじんぼう」）。
    OpponentIsAffected,
}

/// [`Cond::AttackedLastTurn`] の、ワザを使ったポケモン。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LastAttacker {
    /// どのポケモンでも。
    Any,
    /// このポケモン。ベンチにもどっていても同じポケモン（公式 Q&A のバチンウニ「ついげきバリバリ」）。
    This,
    /// このポケモン以外の、このタグを持つポケモン。使ったときのいちばん上のカードで判定する。
    OtherWithTag(CardTag),
    /// このカードと同じ名前のポケモン。使ったときのいちばん上のカードで判定する。
    Named(CardId),
}

/// 効果を受ける側（docs/design-effects.md 4.1）。防ぐ効果は、受ける側について判定する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Recipient {
    /// 受ける側がいない。コイン、見る、選ぶ、ほかの効果をまとめるもの。
    Nobody,
    /// 場のポケモンが受ける。
    Pokemon(Target),
    /// プレイヤーが受ける。ポケモンを守る効果では防げない（上級ガイド p.37）。
    Player(PlayerSpec),
    /// 動かすカードがあるところが受ける。場のポケモンかそれに付いているカードならそのポケモン、
    /// 手札などのカードならその持ち主。
    HoldersOf(Var),
}

impl Effect {
    /// 続けて行う効果の中に、このカードをつけるもの（[`Effect::AttachThisCard`]）があるか。
    #[must_use]
    pub fn attaches_this_card(&self) -> bool {
        if let Effect::Seq(steps) = self {
            return steps.iter().any(Effect::attaches_this_card);
        }
        matches!(self, Effect::AttachThisCard { .. })
    }

    /// 続けて行う効果の中に、このポケモンに手札のカードをかさねるもの（[`Effect::Cover`]）があるか。
    pub(crate) fn covers_this_pokemon(&self) -> bool {
        if let Effect::Seq(steps) = self {
            return steps.iter().any(Effect::covers_this_pokemon);
        }
        let this = Target::This;
        matches!(self, Effect::Cover { pokemon, .. } if *pokemon == this)
    }

    /// この命令の効果を受ける側。命令を組み合わせるものは、中の命令がそれぞれ受ける側を持つので
    /// [`Recipient::Nobody`] を返す。
    #[must_use]
    pub fn recipient(&self) -> Recipient {
        match self {
            Effect::Seq(_)
            | Effect::If { .. }
            | Effect::ChooseOne { .. }
            | Effect::Optional { .. }
            | Effect::AndThen { .. }
            | Effect::Repeat { .. }
            | Effect::ForEachPokemon { .. }
            | Effect::Custom(_)
            | Effect::FailAttack
            | Effect::EndTurn
            | Effect::ExtraTurn
            | Effect::Clear(_)
            | Effect::Exclude { .. }
            | Effect::KeepMovable { .. }
            | Effect::CollectPokemon { .. }
            | Effect::CollectPokemonMatching { .. }
            | Effect::FlipCoins { .. }
            | Effect::FlipCoinForEach { .. }
            | Effect::LookAtDeckTop { .. }
            | Effect::LookAtDeckBottom { .. }
            | Effect::ChooseCards { .. }
            | Effect::CollectCards { .. }
            | Effect::Reveal { .. }
            | Effect::TellName { .. }
            | Effect::AnswerHp { .. }
            | Effect::AnswerType { .. }
            | Effect::PlayRockPaperScissors { .. }
            | Effect::ChoosePokemon { .. }
            | Effect::ChooseReceiver { .. }
            | Effect::OrderForCoins { .. }
            | Effect::ChooseAttack { .. }
            | Effect::UseAttack(_)
            | Effect::UseRecordedAttack { .. }
            | Effect::UseTrainerEffect(_)
            | Effect::LetOpponentUse(_)
            | Effect::PickUnseen { .. }
            | Effect::ChooseFaceDownPrize { .. }
            | Effect::ChoosePrizes { .. }
            | Effect::CollectPrizes { .. }
            | Effect::LookAtPrizes { .. }
            | Effect::SetNumber { .. }
            | Effect::ChooseNextActive { .. }
            | Effect::ChangePrizes { .. } => Recipient::Nobody,
            Effect::MoveCards { cards, .. }
            | Effect::PutInActive { card: cards }
            | Effect::MoveCardsRevealed { cards, .. }
            | Effect::ShowPrize { prize: cards, .. }
            | Effect::SwapPrize { prize: cards, .. }
            | Effect::PutInPrizes { cards }
            | Effect::SwapPrizeWithDeckTop { prize: cards }
            | Effect::PutStadiumInPlay { card: cards, .. }
            | Effect::ShuffleToDeckBottom { cards } => Recipient::HoldersOf(*cards),
            Effect::Draw { player, .. }
            | Effect::DrawFromBottom { player, .. }
            | Effect::TakePrizes { player, .. }
            | Effect::DiscardDeckTop { player, .. }
            | Effect::LoseDeckTop { player, .. }
            | Effect::DiscardPokemon { player, .. }
            | Effect::ShuffleDeck { player }
            | Effect::ShuffleHandIntoDeck { player }
            | Effect::ReplacePrizes { player }
            | Effect::ShufflePrizes { player }
            | Effect::PutDeckTopInPrizes { player, .. }
            | Effect::PutDeckTopOnBottom { player }
            | Effect::WinGame { player }
            | Effect::EndAttackEffects { player }
            | Effect::ApplyContinuousToPlayer { player, .. } => Recipient::Player(*player),
            Effect::ListenForYou { .. } => Recipient::Player(PlayerSpec::You),
            Effect::PlaceDamageCounters { target, .. }
            | Effect::RemoveDamageCounters { target, .. }
            | Effect::KnockOut { target }
            | Effect::Heal { target, .. }
            | Effect::AttachEnergy { to: target, .. }
            | Effect::Listen { target, .. }
            | Effect::ApplyContinuous { target, .. }
            | Effect::GrantAbility { target, .. }
            | Effect::ForbidAttack { target, .. }
            | Effect::MorePoisonCounters { target, .. }
            | Effect::RecoverConditions { target }
            | Effect::RecoverCondition { target, .. }
            | Effect::AttachTool { to: target, .. }
            | Effect::AttachThisCard { to: target }
            | Effect::PutInPlaceOf {
                pokemon: target, ..
            }
            | Effect::ReplaceCard {
                pokemon: target, ..
            }
            | Effect::Cover {
                pokemon: target, ..
            }
            | Effect::Devolve { target, .. }
            | Effect::ReturnToHand { target }
            | Effect::LosePokemon { target, .. }
            | Effect::ApplyCondition { target, .. } => Recipient::Pokemon(*target),
            Effect::Evolve { pokemon, .. } | Effect::AttachEnergyToEach { to: pokemon, .. } => {
                Recipient::Pokemon(Target::Chosen(*pokemon))
            }
            Effect::Damage(spec) => Recipient::Pokemon(spec.target),
            Effect::Switch {
                player,
                with,
                receiver,
            } => match receiver {
                SwitchReceiver::Active => Recipient::Pokemon(Target::Active(*player)),
                SwitchReceiver::Benched => Recipient::Pokemon(Target::Chosen(*with)),
            },
        }
    }

    /// 順に行う。
    #[must_use]
    pub fn seq(effects: impl IntoIterator<Item = Effect>) -> Effect {
        Effect::Seq(effects.into_iter().collect())
    }

    /// `target` のバトルポケモンを、通常のダメカンの数の `condition` にする。
    #[must_use]
    pub fn apply_condition(target: Target, condition: SpecialCondition) -> Effect {
        Effect::ApplyCondition {
            target,
            condition,
            counters: None,
        }
    }

    /// 「その後」。`self` で 1 つでも行えたときだけ `then` を行う。
    #[must_use]
    pub fn and_then(self, then: Effect) -> Effect {
        Effect::AndThen {
            first: Box::new(self),
            then: Box::new(then),
        }
    }

    /// 条件を満たしたときだけ `then` を行う。
    #[must_use]
    pub fn when(cond: Cond, then: Effect) -> Effect {
        Effect::If {
            cond,
            then: Box::new(then),
            otherwise: None,
        }
    }

    /// 自分の山札から `filter` のカードを `selection` の数だけ選んで `to` へ動かし、山札を切る。
    /// 何も選ばなくても、山札を見たので切る（上級ガイド p.16、61）。
    /// ベンチに出すときは、空きが無ければ山札を見ずに終える（上級ガイド p.31）。
    /// 選んだカードは `store` に入れる。
    #[must_use]
    pub fn search_deck(
        filter: CardFilter,
        selection: Selection,
        to: Destination,
        store: Var,
    ) -> Effect {
        Self::search_deck_with(filter, selection, to, store, false)
    }

    /// [`Effect::search_deck`] と同じだが、選んだカードを相手に見せてから動かす
    /// （「相手に見せて、手札に加える」）。
    #[must_use]
    pub fn search_deck_revealed(
        filter: CardFilter,
        selection: Selection,
        to: Destination,
        store: Var,
    ) -> Effect {
        Self::search_deck_with(filter, selection, to, store, true)
    }

    fn search_deck_with(
        filter: CardFilter,
        selection: Selection,
        to: Destination,
        store: Var,
        reveal: bool,
    ) -> Effect {
        let movement = if reveal {
            Effect::MoveCardsRevealed { cards: store, to }
        } else {
            Effect::MoveCards { cards: store, to }
        };
        let search = Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Deck,
                },
                filter: only_benchable(filter, to),
                selection: limit_to_bench_room(selection, to),
                store,
            },
            movement,
            Effect::ShuffleDeck {
                player: PlayerSpec::You,
            },
        ]);
        only_with_bench_room(search, to, &[store])
    }

    /// 自分の山札から、`kinds` の条件のカードを 1 枚ずつ選び、相手に見せて、手札に加える。そして
    /// 山札を切る（「「たねポケモン」「1進化ポケモン」「2進化ポケモン」を1枚ずつ選び」）。条件ごとに
    /// 選び、選んだカードを組の変数に入れる。山札に無い種類は選ばない（上級ガイド p.16）。
    /// 条件は重ならないものにする。
    #[must_use]
    pub fn search_deck_one_of_each_revealed(kinds: Vec<(CardFilter, Var)>) -> Effect {
        let stores: Vec<Var> = kinds.iter().map(|&(_, store)| store).collect();
        let choose = kinds
            .into_iter()
            .map(|(filter, store)| Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Deck,
                },
                filter,
                selection: Selection::Exactly(Expr::Const(1)),
                store,
            });
        let movement = stores.into_iter().map(|cards| Effect::MoveCardsRevealed {
            cards,
            to: Destination::Hand,
        });
        let shuffle = Effect::ShuffleDeck {
            player: PlayerSpec::You,
        };
        Effect::seq(choose.chain(movement).chain([shuffle]))
    }

    /// 自分の `from` から `filter` のカードを `selection` の数だけ選び、`to` へ動かす（「自分のトラッシュ
    /// から〜を1枚選び、手札に加える」）。選んだカードは `store` に入れる。山札から選ぶときは、切る
    /// [`Effect::search_deck`] を使う。トラッシュは誰にも見えているので、「相手に見せて」は命令にしない。
    #[must_use]
    pub fn take_cards(
        from: CardZone,
        filter: CardFilter,
        selection: Selection,
        to: Destination,
        store: Var,
    ) -> Effect {
        let take = Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: from,
                },
                filter: only_benchable(filter, to),
                selection: limit_to_bench_room(selection, to),
                store,
            },
            Effect::MoveCards { cards: store, to },
        ]);
        only_with_bench_room(take, to, &[store])
    }

    /// 自分の山札を上から `count` 枚見て、その中から `filter` のカードを `selection` の数だけ選んで
    /// `to` へ動かし、残りを山札にもどして切る。もどすカードが無くても切る（公式 Q&A のマサキの転送）。
    /// ベンチに出すときは、空きが無ければ山札を見ずに終え、空きより多くは選ばせない（上級ガイド p.31）。
    /// 見たカードは `looked` に、選んだカードは `chosen` に入れる。2 つは別の変数にする。
    #[must_use]
    pub fn look_and_take(
        count: Expr,
        filter: CardFilter,
        selection: Selection,
        to: Destination,
        looked: Var,
        chosen: Var,
    ) -> Effect {
        Self::look_and_take_with(
            DeckEnd::Top,
            count,
            filter,
            selection,
            to,
            [looked, chosen],
            false,
        )
    }

    /// [`Effect::look_and_take`] と同じだが、山札の `end` から見て、選んだカードを相手に見せてから
    /// 動かす（「山札を下から7枚見て、その中から〜を1枚選び、相手に見せて、手札に加える」）。
    #[must_use]
    pub fn look_and_take_revealed(
        end: DeckEnd,
        count: Expr,
        filter: CardFilter,
        selection: Selection,
        to: Destination,
        looked: Var,
        chosen: Var,
    ) -> Effect {
        Self::look_and_take_with(end, count, filter, selection, to, [looked, chosen], true)
    }

    fn look_and_take_with(
        end: DeckEnd,
        count: Expr,
        filter: CardFilter,
        selection: Selection,
        to: Destination,
        [looked, chosen]: [Var; 2],
        reveal: bool,
    ) -> Effect {
        debug_assert_ne!(looked, chosen, "見たカードと選んだカードは別の変数にする");
        let player = PlayerSpec::You;
        let look = match end {
            DeckEnd::Top => Effect::LookAtDeckTop {
                player,
                count,
                store: looked,
            },
            DeckEnd::Bottom => Effect::LookAtDeckBottom {
                player,
                count,
                store: looked,
            },
        };
        let movement = if reveal {
            Effect::MoveCardsRevealed { cards: chosen, to }
        } else {
            Effect::MoveCards { cards: chosen, to }
        };
        let look = Effect::seq([
            look,
            Effect::ChooseCards {
                chooser: player,
                from: CardSource::Looked(looked),
                filter: only_benchable(filter, to),
                selection: limit_to_bench_room(selection, to),
                store: chosen,
            },
            movement,
            Effect::ShuffleDeck { player },
        ]);
        only_with_bench_room(look, to, &[looked, chosen])
    }

    /// [`Effect::LookAtDeckTop`] で `looked` に入れたカードのうち、まだ山札にあるものを、自分が決めた
    /// 順に山札の下にもどす（「残りのカードは、山札の下にもどす」）。もどしたカードは `store` に入れる。
    #[must_use]
    pub fn put_looked_on_bottom(looked: Var, store: Var) -> Effect {
        Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Looked(looked),
                filter: CardFilter::Any,
                selection: Selection::All,
                store,
            },
            Effect::MoveCards {
                cards: store,
                to: Destination::DeckBottom,
            },
        ])
    }

    /// ダメカンを `count` 個、`from` のポケモンに好きなようにのせる（「ダメカン6個を、相手のベンチ
    /// ポケモンに好きなようにのせる」）。1 個ずつ、のせる先を自分が選ぶ。選んだポケモンは `store` に入れる。
    #[must_use]
    pub fn distribute_damage_counters(from: PokemonGroup, count: Expr, store: Var) -> Effect {
        Effect::Repeat {
            times: count,
            body: Box::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from,
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store,
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(store),
                    count: Expr::Const(1),
                },
            ])),
        }
    }

    /// `player` の山札を上から、`up_to` 枚と山札の枚数の小さいほうまでの好きな枚数トラッシュし、`store` に入れる。
    /// 0 枚も選べ、[`Choice::Option`](crate::Choice::Option) の番号が枚数になる。
    #[must_use]
    pub fn discard_deck_top_up_to(player: PlayerSpec, up_to: u8, store: Var) -> Effect {
        let discard = |count: u8| Effect::DiscardDeckTop {
            player,
            count: Expr::Const(count.into()),
            store,
        };
        // 山札より多い数は選ばせない。山札が多いほうから順に確かめる。
        let deck = Expr::CardsIn {
            player,
            zone: CardZone::Deck,
        };
        let mut amounts = discard(0);
        for most in 1..=up_to {
            amounts = Effect::If {
                cond: Cond::Compare(deck.clone(), Cmp::Ge, Expr::Const(most.into())),
                then: Box::new(Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: (0..=most).map(discard).collect(),
                }),
                otherwise: Some(Box::new(amounts)),
            };
        }
        amounts
    }

    /// `from` のポケモン 1 匹にのっているダメカンを `up_to` 個まで選び、`to` のポケモン 1 匹に
    /// のせ替える。数は 1 から、`up_to` とのっている数の小さいほうまでを自分が選ぶ。`vars` は、取り除くポケモン、取り除いた数、
    /// のせるポケモンを入れる変数。取り除けたぶんだけのせる（上級ガイド p.28）。
    #[must_use]
    pub fn move_damage_counters(
        from: PokemonGroup,
        to: PokemonGroup,
        up_to: u8,
        vars: [Var; 3],
    ) -> Effect {
        let [source, removed, destination] = vars;
        let choose = |from, filter, store| Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from,
            filter,
            selection: Selection::Exactly(Expr::Const(1)),
            store,
        };
        let remove = |count: u8| Effect::RemoveDamageCounters {
            target: Target::Chosen(source),
            count: Expr::Const(count.into()),
            store: removed,
        };
        // のっている数より多い数は選ばせない。のっている数が多いほうから順に確かめる。
        let mut amounts = remove(1);
        for most in 2..=up_to {
            amounts = Effect::If {
                cond: Cond::Compare(
                    Expr::DamageCounters(Target::Chosen(source)),
                    Cmp::Ge,
                    Expr::Const(most.into()),
                ),
                then: Box::new(Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: (1..=most).map(remove).collect(),
                }),
                otherwise: Some(Box::new(amounts)),
            };
        }
        Effect::seq([
            choose(from, PokemonFilter::Damaged, source),
            amounts,
            choose(to, PokemonFilter::Any, destination),
            Effect::PlaceDamageCounters {
                target: Target::Chosen(destination),
                count: Expr::Count(removed),
            },
        ])
    }

    /// `chooser` が `from` のポケモン全員の順番を決め、その順に 1 匹ずつコインを投げる。決めた順番は
    /// `order` に、オモテが出たポケモンは `heads` に入れる。メガジガルデex「ムニキスゼロ」では、
    /// ワザを使うプレイヤーが順番を決める（docs/design.md 7 章）。
    #[must_use]
    pub fn flip_coin_for_each(
        chooser: PlayerSpec,
        from: PokemonGroup,
        order: Var,
        heads: Var,
    ) -> Effect {
        Effect::seq([
            Effect::OrderForCoins {
                chooser,
                from,
                store: order,
            },
            Effect::FlipCoinForEach {
                pokemon: order,
                heads,
            },
        ])
    }

    /// 自分の場のポケモンに付いている `filter` のエネルギーを 1 枚選び、自分の別のポケモン
    /// 1 匹につけ替える。選んだエネルギーは `energy` に、つけ替える先は `to` に入れる。2 つは別の
    /// 変数にする。場のポケモンが 1 匹だけか、選べるエネルギーが無ければ、つけ替える先を選ばせず、
    /// 選ばなかった変数を空にする。2 枚以上を選ぶと、付いていたポケモンをすべて除いてつけ替える先が
    /// 無くなることがあるので、1 枚ずつにする。
    #[must_use]
    pub fn move_energy(filter: CardFilter, energy: Var, to: Var) -> Effect {
        // 同じ変数だと、つけ替える先を選んだときに選んだエネルギーが消える。
        debug_assert_ne!(energy, to, "エネルギーとつけ替える先は別の変数にする");
        let field = Target::Field(PlayerSpec::You);
        let attach = Effect::seq([
            Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::Other(energy),
                selection: Selection::Exactly(Expr::Const(1)),
                store: to,
            },
            Effect::AttachEnergy {
                cards: energy,
                to: Target::Chosen(to),
            },
        ]);
        Effect::If {
            cond: Cond::Compare(Expr::PokemonCount(field), Cmp::Ge, Expr::Const(2)),
            then: Box::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(field),
                    filter,
                    selection: Selection::Units(Expr::Const(1)),
                    store: energy,
                },
                Effect::If {
                    cond: Cond::Compare(Expr::Count(energy), Cmp::Ge, Expr::Const(1)),
                    then: Box::new(attach),
                    otherwise: Some(Box::new(Effect::Clear(to))),
                },
            ])),
            otherwise: Some(Box::new(Effect::seq([
                Effect::Clear(energy),
                Effect::Clear(to),
            ]))),
        }
    }

    /// `target` のポケモンに付いているエネルギーを自分が `selection` の数だけ選び、トラッシュする。
    /// 選んだカードは `store` に入れる。
    #[must_use]
    pub fn discard_energy(target: Target, selection: Selection, store: Var) -> Effect {
        Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(target),
                filter: CardFilter::Any,
                selection,
                store,
            },
            Effect::MoveCards {
                cards: store,
                to: Destination::Discard,
            },
        ])
    }

    /// 自分のバトルポケモンを、自分が選んだベンチポケモンと入れ替える。効果を受けるのは
    /// 自分のバトルポケモン（上級ガイド p.25〜26）。選んだポケモンは `store` に入れる。
    #[must_use]
    pub fn switch_own_active(store: Var) -> Effect {
        Effect::seq([
            Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(Expr::Const(1)),
                store,
            },
            Effect::Switch {
                player: PlayerSpec::You,
                with: store,
                receiver: SwitchReceiver::Active,
            },
        ])
    }

    /// 相手のベンチポケモンを 1 匹選び、相手のバトルポケモンと入れ替える。効果を受けるのは
    /// 選んだベンチポケモン（上級ガイド p.25〜26）。選んだポケモンは `store` に入れる。
    #[must_use]
    pub fn gust_opponent(store: Var) -> Effect {
        Effect::seq([
            Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(Expr::Const(1)),
                store,
            },
            Effect::Switch {
                player: PlayerSpec::Opponent,
                with: store,
                receiver: SwitchReceiver::Benched,
            },
        ])
    }

    /// 相手のバトルポケモンを、相手が選んだベンチポケモンと入れ替える。効果を受けるのは
    /// 相手のバトルポケモン（上級ガイド p.25〜26）。選んだポケモンは `store` に入れる。
    #[must_use]
    pub fn switch_opponent_active(store: Var) -> Effect {
        Effect::seq([
            Effect::ChoosePokemon {
                chooser: PlayerSpec::Opponent,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(Expr::Const(1)),
                store,
            },
            Effect::Switch {
                player: PlayerSpec::Opponent,
                with: store,
                receiver: SwitchReceiver::Active,
            },
        ])
    }

    /// `chosen` のエネルギーを 1 枚ずつ、`to` から選んだポケモンにつける（「好きなようにつける」）。
    /// 1 枚ごとに、つけるカードを `card` に、つける先を `pokemon` に入れる。3 つは別の変数にする。
    #[must_use]
    pub fn attach_freely(chosen: Var, to: PokemonGroup, card: Var, pokemon: Var) -> Effect {
        Self::attach_freely_among(chosen, to, PokemonFilter::Any, card, pokemon)
    }

    /// [`Effect::attach_freely`] と同じだが、つける先を `filter` のポケモンに限る（「自分の鋼ポケモンに
    /// 好きなようにつける」）。
    #[must_use]
    pub fn attach_freely_among(
        chosen: Var,
        to: PokemonGroup,
        filter: PokemonFilter,
        card: Var,
        pokemon: Var,
    ) -> Effect {
        debug_assert!(
            chosen != card && chosen != pokemon && card != pokemon,
            "選んだカード、1 枚、つける先は別の変数にする"
        );
        Effect::Repeat {
            times: Expr::Count(chosen),
            body: Box::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Chosen(chosen),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: card,
                },
                Effect::ChooseReceiver {
                    energy: card,
                    from: to,
                    filter,
                    store: pokemon,
                },
                Effect::AttachEnergy {
                    cards: card,
                    to: Target::Chosen(pokemon),
                },
                // つける先が 1 匹もいないカードも、もう一度は選ばせない。
                Effect::Exclude {
                    cards: card,
                    from: chosen,
                },
            ])),
        }
    }
}

/// ベンチに出すなら、出せるポケモンだけを選ばせる。
fn only_benchable(filter: CardFilter, to: Destination) -> CardFilter {
    match to {
        Destination::Bench => filter.and(CardFilter::CanBeBenched),
        Destination::Hand
        | Destination::Discard
        | Destination::LostZone
        | Destination::DeckTop
        | Destination::DeckBottom => filter,
    }
}

/// ベンチに出すなら、空きより多くは選ばせない。
fn limit_to_bench_room(selection: Selection, to: Destination) -> Selection {
    match to {
        Destination::Bench => selection.at_most(Expr::BenchRoom(PlayerSpec::You)),
        Destination::Hand
        | Destination::Discard
        | Destination::LostZone
        | Destination::DeckTop
        | Destination::DeckBottom => selection,
    }
}

/// ベンチに出すなら、空きが無いときは `results` を空にするだけにする（上級ガイド p.31）。
fn only_with_bench_room(effect: Effect, to: Destination, results: &[Var]) -> Effect {
    match to {
        Destination::Bench => Effect::If {
            cond: Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Gt, Expr::Const(0)),
            then: Box::new(effect),
            otherwise: Some(Box::new(Effect::seq(
                results.iter().copied().map(Effect::Clear),
            ))),
        },
        Destination::Hand
        | Destination::Discard
        | Destination::LostZone
        | Destination::DeckTop
        | Destination::DeckBottom => effect,
    }
}

impl Selection {
    /// 多くても `limit` にした選ぶ数。
    #[must_use]
    pub fn at_most(self, limit: Expr) -> Selection {
        let min = |count: Expr| Expr::Min(Box::new(count), Box::new(limit.clone()));
        match self {
            Selection::Exactly(count) => Selection::Exactly(min(count)),
            Selection::UpTo(count) => Selection::UpTo(min(count)),
            Selection::AnyNumber => Selection::UpTo(limit),
            // 順番は決めず、上限までを選ぶ。
            Selection::All => Selection::Exactly(limit),
            Selection::Units(count) => Selection::Units(min(count)),
            Selection::UpToUnits(count) => Selection::UpToUnits(min(count)),
            Selection::Between(low, high) => Selection::Between(min(low), min(high)),
            Selection::Repeated(count) => Selection::Repeated(min(count)),
            // 数はタイプで決まる。
            Selection::OneOfEach(types) => Selection::OneOfEach(types),
        }
    }
}

impl CardSource {
    /// 1 つの領域なら、その持ち主と領域。
    pub(crate) fn zone(self) -> Option<(PlayerSpec, CardZone)> {
        match self {
            CardSource::Zone { player, zone } => Some((player, zone)),
            CardSource::WholeDiscard(player) => Some((player, CardZone::Discard)),
            CardSource::Looked(_)
            | CardSource::Attached(_)
            | CardSource::Tools(_)
            | CardSource::ThisCard
            | CardSource::Playing
            | CardSource::Stadium
            | CardSource::StadiumOf(_)
            | CardSource::Chosen(_) => None,
        }
    }

    /// カードを数えるときの、数える元。トラッシュから動かせないカードも、トラッシュにあるので数える。
    pub(crate) fn counted(self) -> Self {
        match self {
            CardSource::Zone {
                player,
                zone: CardZone::Discard,
            } => CardSource::WholeDiscard(player),
            CardSource::Zone { .. }
            | CardSource::WholeDiscard(_)
            | CardSource::Looked(_)
            | CardSource::Attached(_)
            | CardSource::Tools(_)
            | CardSource::ThisCard
            | CardSource::Playing
            | CardSource::Stadium
            | CardSource::StadiumOf(_)
            | CardSource::Chosen(_) => self,
        }
    }

    /// どのカードがあるかも、どれを選んだかも、両者に見えるか。
    pub(crate) fn is_public(self) -> bool {
        match self {
            CardSource::Zone { zone, .. } => match zone {
                CardZone::Discard | CardZone::LostZone => true,
                CardZone::Deck | CardZone::Hand => false,
            },
            CardSource::Attached(_)
            | CardSource::Tools(_)
            | CardSource::WholeDiscard(_)
            | CardSource::ThisCard
            | CardSource::Playing
            | CardSource::Stadium
            | CardSource::StadiumOf(_) => true,
            CardSource::Looked(_) | CardSource::Chosen(_) => false,
        }
    }
}

impl CardFilter {
    /// `self` と `other` の両方を満たす（「闘タイプのたねポケモン」）。
    #[must_use]
    pub fn and(self, other: CardFilter) -> CardFilter {
        CardFilter::AllOf(vec![self, other])
    }

    /// `self` か `other` を満たす（「〇〇または△△」「〇〇と△△を合計{n}枚」）。
    #[must_use]
    pub fn or(self, other: CardFilter) -> CardFilter {
        CardFilter::AnyOf(vec![self, other])
    }

    /// どのカードも満たす条件か（「好きなカード」）。組み合わせも、形から分かるものは数える。
    /// 条件の無い選び方は、ほかのプレイヤーが確かめられるので指定の数を選ぶ（上級ガイド p.16）。
    #[must_use]
    pub fn is_any(&self) -> bool {
        match self {
            CardFilter::Any => true,
            CardFilter::AllOf(filters) => filters.iter().all(CardFilter::is_any),
            CardFilter::AnyOf(filters) => filters.iter().any(CardFilter::is_any),
            CardFilter::Not(filter) => filter.is_none(),
            CardFilter::Pokemon
            | CardFilter::BasicPokemon
            | CardFilter::PokemonOfStage(_)
            | CardFilter::HpAtMost(_)
            | CardFilter::RetreatCostIs(_)
            | CardFilter::SameName(_)
            | CardFilter::PokemonOfType(_)
            | CardFilter::PokemonWithTag(_)
            | CardFilter::WithTag(_)
            | CardFilter::NameContains(_)
            | CardFilter::BasicEnergy
            | CardFilter::BasicEnergyOf(_)
            | CardFilter::EnergyOf(_)
            | CardFilter::AttachableFromHand
            | CardFilter::CanBeBenched
            | CardFilter::Trainer(_)
            | CardFilter::AnyTrainer
            | CardFilter::DifferentTypeFromPicked
            | CardFilter::PokemonWithAbility
            | CardFilter::WithSkill(_)
            | CardFilter::NotChosen(_)
            | CardFilter::SameNameAsField(_)
            | CardFilter::SharesTypeWithField(_)
            | CardFilter::EvolvesFromCard(_)
            | CardFilter::EvolvesFromNameContains(_)
            | CardFilter::DifferentNameFromPicked
            | CardFilter::SameNameAsDiscarded(_)
            | CardFilter::OtherStadium(_)
            | CardFilter::UsableSupporter
            | CardFilter::EvolvesFrom(..)
            | CardFilter::ResistsType(_)
            | CardFilter::PokemonOfBasicEnergyOn(_)
            | CardFilter::SkipsStage1
            | CardFilter::SkipsStage1AnyTime
            | CardFilter::PokemonOfTypeAmong(_)
            | CardFilter::DifferentTypeFrom(_) => false,
        }
    }

    /// どのカードも満たさないと形から分かる条件か。
    fn is_none(&self) -> bool {
        match self {
            CardFilter::AllOf(filters) => filters.iter().any(CardFilter::is_none),
            CardFilter::AnyOf(filters) => filters.iter().all(CardFilter::is_none),
            CardFilter::Not(filter) => filter.is_any(),
            CardFilter::Any
            | CardFilter::Pokemon
            | CardFilter::BasicPokemon
            | CardFilter::PokemonOfStage(_)
            | CardFilter::HpAtMost(_)
            | CardFilter::RetreatCostIs(_)
            | CardFilter::SameName(_)
            | CardFilter::PokemonOfType(_)
            | CardFilter::PokemonWithTag(_)
            | CardFilter::WithTag(_)
            | CardFilter::NameContains(_)
            | CardFilter::BasicEnergy
            | CardFilter::BasicEnergyOf(_)
            | CardFilter::EnergyOf(_)
            | CardFilter::AttachableFromHand
            | CardFilter::CanBeBenched
            | CardFilter::Trainer(_)
            | CardFilter::AnyTrainer
            | CardFilter::DifferentTypeFromPicked
            | CardFilter::PokemonWithAbility
            | CardFilter::WithSkill(_)
            | CardFilter::NotChosen(_)
            | CardFilter::SameNameAsField(_)
            | CardFilter::SharesTypeWithField(_)
            | CardFilter::EvolvesFromCard(_)
            | CardFilter::EvolvesFromNameContains(_)
            | CardFilter::DifferentNameFromPicked
            | CardFilter::SameNameAsDiscarded(_)
            | CardFilter::OtherStadium(_)
            | CardFilter::UsableSupporter
            | CardFilter::EvolvesFrom(..)
            | CardFilter::ResistsType(_)
            | CardFilter::PokemonOfBasicEnergyOn(_)
            | CardFilter::SkipsStage1
            | CardFilter::SkipsStage1AnyTime
            | CardFilter::PokemonOfTypeAmong(_)
            | CardFilter::DifferentTypeFrom(_) => false,
        }
    }

    /// `self` のうち、`other` を満たさないもの（「（〇〇をのぞく）」）。
    #[must_use]
    pub fn except(self, other: CardFilter) -> CardFilter {
        self.and(CardFilter::Not(Box::new(other)))
    }
}

impl Cond {
    /// 変数に入れたコインの結果に、オモテが 1 つ以上ある。
    #[must_use]
    pub fn heads(coins: Var) -> Cond {
        Cond::Compare(Expr::Heads(coins), Cmp::Ge, Expr::Const(1))
    }

    /// `from` に `filter` を満たすポケモンがいる。
    #[must_use]
    pub fn has_pokemon(from: PokemonGroup, filter: PokemonFilter) -> Cond {
        Cond::Compare(
            Expr::PokemonMatching { from, filter },
            Cmp::Ge,
            Expr::Const(1),
        )
    }
}
