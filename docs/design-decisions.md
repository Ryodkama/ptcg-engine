# 判断の受け渡しと見えない情報

> 元の `design-decisions.md` は写真に無く、失われています。この文書は、docs/design.md の 4 章と 12 章に残った要点と、ほかの設計書からの参照（7 章、10.4、11 章）をもとに、新しく書き起こしたものです。元の文書の再現ではありません（Issue #9）。
>
> 挙動はできるだけ公式ルールに合わせ、ルールで決まらないところは C++ 版を参考にします。API は、C++ 版でできることが同じようにできればよく、形は同じでなくてかまいません。

エンジンがプレイヤーに何を選ばせ、どう答えを受け取るか（判断の受け渡し）と、プレイヤーごとに何を見せるか（見えない情報）を決めます。

## 1. C++ 版の方式と問題点

- 判断待ちは、`State` の約 15 個のばらばらのフィールド（`selectType`、`selectMax`、選択肢の一覧、型の無い `param0`〜`param4` など）で表します。エージェントは選択肢の添字の列を `Select` に渡します（分析 1、3）。
- `selectMax == 0` の判断は、呼び出し側が自動で飛ばします（Api.h:134-137）。
- 入力の検証（`checkPlayerSelect`）には、60 個を超えて選ぶと重複の確認を飛ばす、といった抜けがあります（分析 1）。
- 見えない情報は、JSON にするときに、その場ごとに公開範囲のコードを見て隠します（ApiJson.h:183-230）。隠す側を列挙する方式なので、消し漏れが起きやすい作りです（分析 1、3）。
- 乱数が状態の外にあり、探索で状態を複製しても乱数は含まれません（分析 2）。

## 2. 判断の型

```rust
impl GameState {
    fn step(&mut self) -> StepResult;
    fn apply(&mut self, choice: Choice) -> Result<(), ChoiceError>;
    fn observe(&self, player: PlayerId) -> Observation;
}

enum StepResult {
    Decision(PendingDecision),
    Chance(ChanceNode),          // 偶然を外から与えるモードのときだけ（6 章）
    Finished(Outcome),
}

struct PendingDecision {
    player: PlayerId,            // 答えるプレイヤー
    kind: DecisionKind,          // 何を決めるのか（文脈を含む）
    choices: Vec<Choice>,        // 選べるもの。空にはならない
    picks: Picks,                // 1 つずつ選ぶ判断の進み具合（3 章）
}

struct Picks { picked: u8, min: u8, max: u8 }
```

- 判断は、`choices` から 1 つを選ぶ形だけにします。`choices` が 1 つしか無い判断も、エンジンは飛ばさずに返します。飛ばすかどうかは呼び出す側が決めます（探索では、飛ばすと分岐が減る）。
- `apply` は、`choices` に含まれる値だけを受け付けます。含まれなければ `ChoiceError` を返し、状態は変えません。
- 選べるものの一覧と `apply` の検証は、同じ関数から作ります（「一覧には出るが `apply` で拒まれる」を作らない）。

### 2.1 M1 で使う判断の種類

```rust
enum DecisionKind {
    // 対戦の準備（上級ガイド、howtoplay「対戦の準備」）
    ChooseTurnOrder,                         // コインに勝った側が、先攻か後攻かを選ぶ
    MulliganExtraDraw { max: u8 },           // 相手の引き直しの回数まで、追加で引く枚数を選ぶ
    SetupActive,                             // バトル場に出すたねポケモン
    SetupBench,                              // ベンチに出すたねポケモン（1 つずつ、「終わり」まで）
    // 番の中
    MainAction,                              // 番の中の行動（下の Choice の行動）
    RetreatEnergy { cost: u8 },              // にげるためにトラッシュするエネルギー（1 つずつ）
    NewActive { reason: NewActiveReason },   // ベンチからバトル場に出すポケモン（にげる、きぜつ）
    TakePrize { count: u8 },                 // とるサイド（1 つずつ、count 枚）
}

enum NewActiveReason { Retreat, KnockedOut }
```

M2 以降で、効果の中の選択（`EffectChoice { source, prompt }`）、トリガーの順番（8 章）などを足します。

### 2.2 選択肢

```rust
enum Choice {
    // 対戦の準備
    GoFirst,
    GoSecond,
    Count(u8),                               // 0..=max の数（追加で引く枚数）
    // 1 枚のカードを選ぶ（バトル場・ベンチに出す、トラッシュするエネルギー、など）
    Card(CardIdx),
    // サイドの何番目か（裏向きなので位置で選ぶ）
    PrizeSlot(u8),
    // 番の中の行動
    PlayBasic { card: CardIdx },             // たねポケモンをベンチに出す
    Evolve { card: CardIdx, target: CardIdx },
    Attach { energy: CardIdx, to: CardIdx },
    Retreat,                                 // にげる（このあと RetreatEnergy、NewActive が続く）
    Attack { attack: AttackIndex },          // バトル場のポケモンのワザの並び順
    EndTurn,
    // 1 つずつ選ぶ判断を終える
    Done,
}
```

- カードは `CardIdx`（状態の中の 1 枚）で指します。選ぶプレイヤーに見えているカードだけが選択肢に出るので、見えないカードの添字は漏れません（7 章）。
- サイドは裏向きなので、`CardIdx` ではなく位置（`PrizeSlot`）で選びます。`CardIdx` はデッキを組んだ順に振られるので、見えないカードを添字で指すと中身が推測できてしまいます。
- `Attack` はワザの並び順で指します。`AttackId`（カードの ID と並び順から決まる。design.md 3 章）は M2 で効果と結ぶときに使います。
- グッズ、サポート、スタジアム、特性は M2 で足します（`PlayTrainer { card }`、`UseAbility { pokemon, ability }` など）。

### 2.3 不正な選択

```rust
enum ChoiceError {
    NotWaiting,          // 判断待ちではない（step を先に呼ぶ）
    NotOffered(Choice),  // 今の選択肢に無い
}
```

選択肢に無いものを細かく分類しません。正しいものは `choices` にすべて出ているので、無いものは理由を問わず不正です。

### 2.4 型の置き場所と対戦の結果

- この章の型は `step` と `apply` が直接使うので `ptcg-engine` に定義し、`ptcg-api` はそれを公開し直します。`ptcg-api` に定義すると、`ptcg-engine` が上の段に依存することになるためです（rust-guidelines.md 1 章）。
- 状態には判断待ちのフレームだけを持ち、`PendingDecision` は保存しません。`step` と `apply` のたびに、フレームと盤面から作り直します。復元した状態でも、選択肢がいつも盤面に合います。判断待ちのフレームが選択肢を作れない保存データは、復元のときに拒みます。
- `step` は判断待ちの間は同じ判断を返し、状態を変えません。
- `PendingDecision`、`Picks`、`ChanceNode` は、復元のときにも作るときと同じ条件（選択肢が空でない、`min <= max`、`picked <= max`、コインの結果は表と裏が 1 つずつ）を確かめます。

```rust
enum Outcome { Win(PlayerId), Draw, Aborted(AbortReason) }
enum AbortReason {
    NoFrame,     // 勝敗が決まらないまま処理のスタックが空になった（ルールの処理の不具合）
    NoChoices,   // 判断待ちのフレームが選択肢を作れない（ルールの処理の不具合）
}
```

勝ちの理由や、上限による打ち切り（design-runtime.md）は、それを作る Issue で足します。

## 3. 1 つずつ選ぶ形と「終わり」

複数を選ぶ判断（ベンチに出すたねポケモン、トラッシュするエネルギー）は、1 つずつ選びます。

- 1 つ選ぶたびに、同じ種類の判断がもう一度来ます。`picks.picked` が 1 つ増え、選んだものは `choices` から消えます。
- `picked >= min` になると、`choices` に `Done` が入ります。`picked == max` になるか、選べるものが無くなると、判断は自動で終わります。
- 例：にげるのコストが 2 なら、`RetreatEnergy { cost: 2 }` で `min = max = 2`。2 つ選ぶと終わり、`Done` は出ません。
- 例：準備のベンチは `min = 0`、`max = ベンチの空き`。最初から `Done` を選べます。

利点は、探索で 1 つの判断の分岐が「選択肢の数」で済むこと（組み合わせの数にならない）と、選択肢の形が 1 種類で済むことです。

## 4. 組でまとめて渡す入口

UI やルールベースの AI は、まとめて答えたいことがあります。

```rust
fn apply_many(&mut self, choices: &[Choice]) -> Result<(), (usize, ChoiceError)>;
```

- 先頭から順に `step` と `apply` を繰り返します。間で `step` が `Decision` を返すたびに、次の要素を当てます。
- 途中で不正な選択があれば、**全部を取り消して**元の状態に戻し、何番目で失敗したかを返します。複製の上で進め、最後まで通ったら入れ替えます。
- 途中で `Chance` や `Finished` に来たら、そこで止めて、残りを不正として扱います。

## 5. 同じカードを 1 つの選択肢にまとめる

手札に同じカードが 3 枚あるとき、どれを出しても結果は同じです。選択肢を 3 つにすると、探索の分岐が無駄に増えます。

- 手札、山札など、カードが「付属物の無い 1 枚」として置かれている領域では、`CardId` が同じカードを 1 つの選択肢にまとめます。選択肢には、そのうち `CardIdx` の最も小さい 1 枚を使います。
- 場のポケモンは、付いているカード、ダメカン、特殊状態、効果が違いうるので、まとめません。
- サイドの位置もまとめません。選ぶ側には区別が無くても、公式ルールどおり選ばせます。探索でまとめたいときは、呼び出す側で 1 つにしぼります。
- 行動の選択肢も同じ考えでまとめます。例：同じ基本エネルギー 2 枚を同じポケモンにつける `Attach` は 1 つにします。
- まとめるかどうかの判定は、選択肢を作る関数の中だけで行います（2 章：一覧と検証を同じコードで作る）。

## 6. 偶然の扱い

```rust
enum ChanceMode { Internal, External }
struct ChanceNode { kind: ChanceKind, outcomes: Vec<ChanceOutcome> }
enum ChanceKind { Coin }
enum ChanceOutcome { Heads, Tails }

fn apply_chance(&mut self, outcome: ChanceOutcome) -> Result<(), ChoiceError>;
```

- 既定（`Internal`）では、エンジンが状態の中の乱数（`GameRng`）でコインを投げ、`step` は `Chance` を返しません。
- 探索用の `External` では、コインを投げる所で `step` が `Chance(ChanceNode)` を返し、呼び出す側が `apply_chance` で結果を与えます。探索は、表と裏の両方の分岐を作れます。
- **山札を切る、無作為に選ぶ**は、どちらのモードでも状態の中の乱数で行い、`Chance` にしません。結果の数が多すぎて分岐にできないためです。探索では、見えない並びを `determinize`（7 章）で仮定し直して扱います。
- 再生の記録には、`External` で与えた結果も選択の列に入れます（design-runtime.md の `ReplayStep::Chance`）。

## 7. 見えない情報

### 7.1 知識の記録

カードごとに、各プレイヤーがそのカードを知っているかを記録します。

```rust
struct CardInstance { id: CardId, owner: PlayerId, known: [bool; 2] }  // known[p]：プレイヤー p が知っている
```

| 出来事 | 知識の変化 |
| --- | --- |
| 公開の領域（バトル場、ベンチ、トラッシュ）に置かれる | 両者が知る |
| 自分の手札に入る | 持ち主が知る |
| 公開される（「相手に見せる」効果、など） | 見せられた側も知る |
| 山札を見る効果で見る | 見たプレイヤーが知る |
| 非公開の領域（手札、山札、サイド）へ、公開のまま移る（例：場から手札に戻る） | 変わらない（見ていた側は、そのカードがそこにあると知っている） |
| 山札を切る | その山札のカードについて、持ち主以外の知識を消す。持ち主も、手札などで見ていたもの以外は知らない状態になる |
| サイドに置く（準備のとき） | だれも知らない |

- 「どこにあるかを知っている」だけを記録し、山札の中の位置（上から何枚目）は M1 では記録しません。山札の上を見る効果（M2 以降）で、位置の知識が要るかを決めます。

### 7.2 観測

`observe` は「見せるものを列挙する」方式で、プレイヤーごとの観測を一から組み立てます。状態から見えないものを消すのではありません（design.md 4 章）。

```rust
struct Observation {
    me: PlayerId,
    turn: TurnInfo,                     // 番の数、手番のプレイヤー、先攻、この番にしたこと
    players: [PlayerView; 2],
    decision: Option<PendingDecision>,  // 自分が答える判断（相手の判断は出さない）
}

struct PlayerView {
    active: Option<PokemonView>,        // 公開
    bench: Vec<PokemonView>,            // 公開
    discard: Vec<CardView>,             // 公開
    hand: HiddenZone,                   // 自分なら全部、相手なら枚数と知っているカード
    deck: HiddenZone,
    prizes: HiddenZone,
}

struct HiddenZone { count: u16, known: Vec<CardView> }
struct CardView { idx: CardIdx, id: CardId }
```

- 見えないカードは、枚数と「知っているカード」（7.1 の `known`）だけで表します。知らないカードは、添字も ID も出しません。
- 自分の手札は `known` に全部が入ります（自分の手札は必ず知っている）。
- 判断の `choices` も、答えるプレイヤーに見えるカードだけで作られます（2.2）。
- テストでは、両プレイヤーの観測を JSON にして、相手の手札・山札・サイドの、知らないはずのカードの ID が含まれないことを確かめます（#13）。

### 7.3 探索用の状態の作り直し（`determinize`）

```rust
fn determinize(obs: &Observation, opponent_deck: &[CardId], rng: &mut GameRng) -> Result<GameState, DeterminizeError>;
```

- 観測から、知らないカードを仮定で埋めた状態を作ります。自分のデッキは分かっているので、自分の山札とサイドは「デッキから、見えている分を引いた残り」を無作為に並べます。
- 相手のデッキは分からないので、呼び出す側が仮定（`opponent_deck`）を渡します。
- 作るのは M1 ではなく、探索をする段階（M6 の前後）にします。M1 では、観測に必要な情報が足りていることだけを確かめます。

## 8. 順番を選ぶ判断

同時に起きる効果の順番などは、「残りから次に行うものを 1 つ選ぶ」の繰り返しにします（design-effects.md 6.1）。順番を決めるのは、時期ごとに上級ガイドが定める 1 人です。M1 では、両者のポケモンが同時にきぜつしたときの、新しいバトルポケモンを出す順番だけが該当します。

## 9. 探索の使い方

- 探索は、状態を `clone` して、それぞれに `apply`（と `apply_chance`）を当てて進めます。`GameState` は `Clone + Send + Sync` で、判断待ちのどの時点でも複製できます（design.md 3 章）。
- 自分の知らない情報を使わない探索では、`determinize` した状態から始めます。
- 同じ状態から同じ選択の列を当てると、同じ結果になります（乱数は状態の中にあるため）。

## 10. 出来事の列

UI の演出と記録のために、状態の変化を出来事（`Event`）の列として出します（design.md 5 章の `Event`）。

### 10.1 内容

カードが動いた、ダメージを受けた、きぜつした、コインの結果、など。

### 10.2 プレイヤーごとの伏せ方

観測と同じく、プレイヤーごとに組み立てます。相手が山札から引いたカードは「1 枚引いた」とだけ出し、カードを出しません。

### 10.3 置き場所

出来事の列は状態の外（または `Arc` で共有）に置き、状態を複製するときに複製しません（design-runtime.md 4.2）。

### 10.4 作らない設定

強化学習と探索では、出来事の列を作らない設定にできます。作らないときも、状態の変化と結果は同じです。

## 11. 決めたこと

### 11.1 決めたこと（design.md 4 章・12 章から）

- 判断は 1 つずつ選ぶ形を中心にし、組でまとめて渡す入口も用意する。
- 同じカードは 1 つの選択肢にまとめる。選択肢の一覧と `apply` の検証を同じコードで作る。
- コインは、探索用のモードで偶然の分岐として出す。
- カードごとに各プレイヤーの知識を記録し、エージェントは観測から状態を作り直して探索する。

### 11.2 この文書で新しく決めたこと

1. **選択肢が 1 つの判断も返す**（2 章）。飛ばすのは呼び出す側。C++ 版は呼び出す側で自動で飛ばしています。
2. **組でまとめて渡す入口は、途中で失敗したら全部を取り消す**（4 章）。
3. **山札を切る、無作為に選ぶは、探索用のモードでも偶然の分岐にしない**（6 章）。コインだけを分岐にする。
4. **サイドは選んでとる**（2.1、2.2）。`TakePrize` で 1 枚ずつ位置を選びます。おたがいのポケモンが同時にきぜつしたときは、公式ルールどおり、次に番をむかえるプレイヤーが選んでとり、そのあと相手が選んでとります。
5. **知識は「どこにあるか」だけを記録し、山札の中の位置は M1 では記録しない**（7.1）。
6. **`determinize` は相手のデッキの仮定を引数で受け取る**（7.3）。作るのは M1 の後。
7. **選択肢のカードは `CardIdx` で指す。** 見えないカードは選択肢に出ないので、添字から情報は漏れない、という考えです（2.2、7.2）。
8. **文書の名前は `docs/design-decisions.md` のままにする。** ほかの設計書からの参照（7 章、10.4、11 章）を生かすためです。
