//! ワザの割合を増やすために足した句の型、条件、つなぎの規則のテスト（#157）。

use ptcg_engine::{AttackerKind, CardTag};

use super::*;

const fn printed(base: u16, mark: Option<DamageMark>) -> Option<Damage> {
    Some(Damage { base, mark })
}

const PLAIN: Option<Damage> = printed(30, None);
const PLUS: Option<Damage> = printed(30, Some(DamageMark::Plus));
const TIMES: Option<Damage> = printed(30, Some(DamageMark::Times));
const MINUS: Option<Damage> = printed(90, Some(DamageMark::Minus));

/// 足した句の型、条件、「〜し、」の型のすべてを使う効果文とダメージの表記。
pub(super) const EXAMPLES: &[(&str, Option<Damage>)] = &[
    (
        "コインを3回投げ、オモテの数ぶん、自分のトラッシュから基本エネルギーを選び、ベンチの「ポケモンEX」に好きなようにつける。",
        None,
    ),
    (
        "次の相手の番、相手は手札から特殊エネルギーを出してつけられず、スタジアムも出せない。",
        None,
    ),
    // ポケモンのまとまり、名前に含まれる言葉（#173、#168）
    (
        "相手のベンチの「ポケモンex・V」1匹に、60ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        None,
    ),
    (
        "相手の「ポケモンex・V」全員に、それぞれ100ダメージ。このワザのダメージは弱点・抵抗力を計算しない。",
        None,
    ),
    (
        "自分のベンチの「シロナのポケモン」全員にのっているダメカンの数×30ダメージ。",
        TIMES,
    ),
    (
        "自分の「ナンジャモのポケモン」全員についている雷エネルギーの数×20ダメージ追加。",
        PLUS,
    ),
    (
        "自分の山札を上から7枚トラッシュし、その中にある「カスミのポケモン」の枚数×30ダメージ。",
        TIMES,
    ),
    (
        "自分のベンチの「古代」のポケモン1匹のHPを「100」回復する。",
        None,
    ),
    (
        "自分のベンチの「古代」のポケモンを1匹選び、選んだポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。",
        None,
    ),
    (
        "自分の山札から、名前に「ロトム」とつくポケモンを好きなだけ選び、ベンチに出す。そして山札を切る。",
        None,
    ),
    (
        "自分の山札から基本エネルギーを2枚まで選び、自分の「未来」のポケモンに好きなようにつける。そして山札を切る。",
        None,
    ),
    (
        "相手の場に「未来」のポケモンがいるなら、120ダメージ追加。",
        PLUS,
    ),
    (
        "名前に「伝説」とつくスタジアムが場に出ているなら、170ダメージ追加。",
        PLUS,
    ),
    (
        "自分のトラッシュにある「カラミンゴ」の枚数×60ダメージ追加。",
        PLUS,
    ),
    (
        "自分の山札を上から5枚オモテにして、その中にある「未来」のカードの枚数×30ダメージ。オモテにした「未来」のカードはトラッシュし、残りのカードは山札にもどして切る。",
        TIMES,
    ),
    (
        "相手のポケモンを1匹選び、自分の場の、名前に「ケンタロス」とつくポケモンの数ぶんコインを投げる。選んだポケモンに、オモテの数×50ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        None,
    ),
    // スカーレット＆バイオレットの残り（#265）
    (
        "コインを3回投げ、ウラの数ぶん、このポケモンについているエネルギーを選び、トラッシュする。",
        PLAIN,
    ),
    (
        "自分の山札を上から4枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        None,
    ),
    (
        "自分の山札を上から3枚トラッシュし、その中にあるエネルギーの枚数×30ダメージ。",
        TIMES,
    ),
    (
        "ダメカンがのっている相手のポケモン全員に、それぞれダメカンを2個のせる。",
        None,
    ),
    (
        "次の自分の番、自分のポケモン全員は、ワザが使えない。（新しく場に出したポケモンもふくむ。）",
        PLAIN,
    ),
    (
        "相手のバトルポケモンをこんらんにする。このこんらんでのせるダメカンの数は8個になる。",
        None,
    ),
    ("自分の山札を下から3枚引く。", None),
    // ダメージ
    (
        "相手のポケモン1匹に、このポケモンについているエネルギーの数×30ダメージ。",
        None,
    ),
    (
        "相手のベンチポケモン1匹に、相手がすでにとったサイドの枚数×60ダメージ。",
        None,
    ),
    (
        "相手のポケモン1匹に、そのポケモンにのっているダメカンの数×30ダメージ。",
        None,
    ),
    (
        "相手のベンチポケモン1匹に、そのポケモンにのっているダメカンの数×20ダメージ。",
        None,
    ),
    ("相手のベンチポケモン1匹に、50ダメージ。", None),
    (
        "ダメカンがのっている相手のポケモン3匹に、それぞれ50ダメージ。",
        None,
    ),
    (
        "相手のベンチポケモン全員にも、それぞれ、相手がすでにとったサイドの枚数×10ダメージ。",
        PLAIN,
    ),
    (
        "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンに30ダメージ。",
        None,
    ),
    (
        "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンをねむりにする。",
        None,
    ),
    (
        "このポケモンについている炎エネルギーの数ぶんコインを投げ、オモテの数×30ダメージ。",
        TIMES,
    ),
    (
        "このポケモンについている鋼エネルギーを5枚までトラッシュし、その枚数×30ダメージ。",
        TIMES,
    ),
    (
        "自分の場のポケモンについている水エネルギーを好きなだけトラッシュし、その枚数×30ダメージ。",
        TIMES,
    ),
    (
        "このポケモンについている雷エネルギーをすべてトラッシュし、その枚数×30ダメージ。",
        TIMES,
    ),
    (
        "自分の場のポケモンについている闘エネルギーを好きなだけトラッシュし、トラッシュした闘エネルギーの数×30ダメージ。",
        TIMES,
    ),
    (
        "このポケモンについている鋼エネルギーを好きなだけトラッシュし、トラッシュした鋼エネルギーの数×20ダメージ追加。",
        PLUS,
    ),
    (
        "このポケモンについている基本炎エネルギーを好きなだけトラッシュし、トラッシュした基本炎エネルギーの数×40ダメージ追加。",
        PLUS,
    ),
    (
        "自分のベンチポケモンについているエネルギーを2枚までトラッシュし、その枚数×60ダメージ追加。",
        PLUS,
    ),
    (
        "相手の手札を見て、その中にあるトレーナーズの枚数×30ダメージ。",
        TIMES,
    ),
    (
        "自分の山札を上から6枚トラッシュし、その中にある「基本水エネルギー」の枚数×30ダメージ。",
        TIMES,
    ),
    (
        "自分のトラッシュにある「基本水エネルギー」をすべて相手に見せ、その枚数×30ダメージ。その後、見せたエネルギーを山札にもどして切る。",
        TIMES,
    ),
    (
        "自分のベンチに「ルナトーン」がいないなら、このワザは失敗。このワザのダメージは弱点・抵抗力を計算しない。",
        PLAIN,
    ),
    (
        "このポケモンにのっているダメカンの数×10ダメージぶん、このワザのダメージは小さくなる。",
        MINUS,
    ),
    ("このワザのダメージは弱点を計算しない。", PLAIN),
    ("このワザのダメージは抵抗力を計算しない。", PLAIN),
    (
        "相手のポケモン1匹に、50ダメージ。このワザのダメージは、弱点・抵抗力と、ダメージを受けるポケモンにかかっている効果を計算しない。",
        None,
    ),
    // 特殊状態
    (
        "相手のバトルポケモンをどくにする。このどくでのせるダメカンの数は8個になる。",
        None,
    ),
    ("このポケモンの特殊状態を、すべて回復する。", None),
    // 次の番の効果
    (
        "次の相手の番、このポケモンはたねポケモンからワザのダメージを受けない。",
        None,
    ),
    (
        "次の相手の番、このポケモンはたねポケモン（無色ポケモンをのぞく）からワザのダメージを受けない。",
        None,
    ),
    (
        "次の相手の番、このポケモンは進化ポケモンからワザのダメージを受けない。",
        None,
    ),
    (
        "次の相手の番、このポケモンは相手のポケモンが使うワザの効果を受けない。",
        None,
    ),
    ("次の相手の番、このポケモンの弱点は、すべてなくなる。", None),
    ("次の自分の番、このポケモンはにげられない。", None),
    (
        "次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+120」される。",
        None,
    ),
    (
        "次の自分の番、このワザを受けたポケモンが受けるワザのダメージは「+50」される。",
        None,
    ),
    (
        "次の相手の番、このワザを受けたポケモンは、ワザを使うためのエネルギーが、無色エネルギー1個ぶん多くなる。",
        None,
    ),
    (
        "次の相手の番、このワザを受けた進化ポケモンは、ワザが使えない。",
        None,
    ),
    (
        "次の相手の番、このワザを受けたポケモンがワザを使うとき、相手はコインを1回投げる。ウラならそのワザは失敗。",
        None,
    ),
    // 山札、手札、トラッシュ
    (
        "自分の山札から基本エネルギーを2枚まで選び、ベンチポケモンに好きなようにつける。そして山札を切る。",
        None,
    ),
    (
        "自分の山札から「基本水エネルギー」を1枚選び、自分のポケモンにつける。そして山札を切る。",
        None,
    ),
    (
        "自分の山札から基本エネルギーを2枚まで選び、自分のポケモン1匹につける。そして山札を切る。",
        None,
    ),
    (
        "自分の手札から基本エネルギーを1枚選び、ベンチポケモンにつける。",
        None,
    ),
    (
        "自分のトラッシュから基本エネルギーを2枚まで選び、ベンチポケモン1匹につける。",
        None,
    ),
    (
        "自分のトラッシュから「基本闘エネルギー」を2枚まで選び、このポケモンにつける。",
        None,
    ),
    (
        "自分の手札から基本エネルギーを1枚選び、このポケモンにつける。",
        None,
    ),
    (
        "自分の手札から基本エネルギーを好きなだけ選び、自分のポケモンに好きなようにつける。",
        None,
    ),
    (
        "自分の手札を1枚トラッシュする。その後、自分の山札を2枚引く。",
        None,
    ),
    ("自分の手札をすべてトラッシュし、山札を6枚引く。", None),
    ("相手の手札を見る。", None),
    (
        "相手の手札を見て、その中からカードを1枚選び、トラッシュする。",
        None,
    ),
    (
        "相手の手札からオモテを見ないで1枚選び、トラッシュする。",
        None,
    ),
    (
        "相手の手札からオモテを見ないで1枚選び、そのカードのオモテを見て、相手の山札にもどして切る。",
        None,
    ),
    (
        "コインを3回投げ、オモテの数ぶん、相手の手札からオモテを見ないで選び、トラッシュする。",
        None,
    ),
    (
        "ウラが出るまでコインを投げ、オモテの数ぶん、相手の手札からオモテを見ないで選び、そのカードのオモテを見て、相手の山札にもどして切る。",
        None,
    ),
    (
        "ウラが出るまでコインを投げ、オモテの数ぶん、自分の山札を引く。",
        None,
    ),
    (
        "コインを2回投げ、オモテの数ぶん、相手の山札を上からトラッシュする。",
        None,
    ),
    (
        "コインを3回投げ、オモテの数×2枚ぶん、相手の山札を上からトラッシュする。",
        None,
    ),
    (
        "コインを2回投げ、オモテの数ぶん、相手のバトルポケモンについているエネルギーを選び、トラッシュする。",
        None,
    ),
    (
        "コインを3回投げ、オモテの数ぶんまで、自分のトラッシュから好きなカードを選び、相手に見せて、手札に加える。",
        None,
    ),
    // どうぐ、スタジアム、エネルギー、場のポケモン
    (
        "相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。",
        None,
    ),
    ("場に出ているスタジアムをトラッシュする。", None),
    (
        "このポケモンについている炎エネルギーを1個選び、トラッシュする。",
        None,
    ),
    (
        "このポケモンについているエネルギーを1個選び、ベンチポケモンにつけ替える。",
        None,
    ),
    (
        "このポケモンについている悪エネルギーを2個選び、ベンチポケモン1匹につけ替える。",
        None,
    ),
    (
        "このポケモンについているエネルギーをすべて、ベンチポケモン1匹につけ替える。",
        None,
    ),
    (
        "このポケモンについているエネルギーを2個選び、山札にもどして切る。",
        None,
    ),
    (
        "相手のバトルポケモンについているエネルギーを1個選び、相手の手札にもどす。",
        None,
    ),
    (
        "このポケモンをベンチポケモンと入れ替える。その後、相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。",
        None,
    ),
    (
        "このポケモンと、ついているすべてのカードを、山札にもどして切る。",
        None,
    ),
    (
        "このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。",
        None,
    ),
    // 「〜し、」
    (
        "このポケモンについているエネルギーを2個トラッシュし、相手のポケモン1匹に、120ダメージ。",
        None,
    ),
    (
        "このポケモンについているエネルギーをすべてトラッシュし、相手のバトルポケモンをマヒにする。",
        None,
    ),
    // 条件
    (
        "この番に、このポケモンがベンチからバトル場に出ていたなら、30ダメージ追加。",
        PLUS,
    ),
    (
        "この番、このポケモンがベンチからバトル場に出ていたなら、30ダメージ追加。",
        PLUS,
    ),
    (
        "この番、このポケモンがベンチからバトル場に出ていないなら、このワザは失敗。",
        PLAIN,
    ),
    (
        "この番に、このポケモンのHPを回復していたなら、30ダメージ追加。",
        PLUS,
    ),
    (
        "このポケモンにダメカンが2個以上のっているなら、30ダメージ追加。",
        PLUS,
    ),
    ("相手のバトルポケモンが特殊状態なら、30ダメージ追加。", PLUS),
    ("相手のバトルポケモンがどくなら、30ダメージ追加。", PLUS),
    (
        "相手のバトルポケモンがやけどでないなら、このワザは失敗。",
        PLAIN,
    ),
    (
        "相手のバトルポケモンが「ポケモンex」なら、30ダメージ追加。",
        PLUS,
    ),
    (
        "相手のバトルポケモンが「ポケモンex」でないなら、このワザは失敗。",
        PLAIN,
    ),
    ("自分のベンチに鋼ポケモンがいるなら、30ダメージ追加。", PLUS),
    (
        "このポケモンに「ポケモンのどうぐ」がついているなら、30ダメージ追加。",
        PLUS,
    ),
    (
        "このポケモンに特殊エネルギーがついているなら、30ダメージ追加。",
        PLUS,
    ),
    ("場にスタジアムが出ているなら、30ダメージ追加。", PLUS),
    ("場にスタジアムが出ていないなら、このワザは失敗。", PLAIN),
    ("自分の手札が6枚でないなら、このワザは失敗。", PLAIN),
    (
        "自分の手札と相手の手札が同じ枚数でないなら、このワザは失敗。",
        PLAIN,
    ),
    ("相手のサイドの残り枚数が1枚なら、30ダメージ追加。", PLUS),
    (
        "相手のサイドの残り枚数が3枚・4枚でないなら、このワザは失敗。",
        PLAIN,
    ),
];

pub(super) fn zone(player: PlayerSpec, zone: CardZone) -> CardSource {
    CardSource::Zone { player, zone }
}

pub(super) fn cards(
    from: CardSource,
    filter: CardFilter,
    selection: Selection,
    store: u8,
) -> Effect {
    Effect::ChooseCards {
        chooser: YOU,
        from,
        filter,
        selection,
        store: Var(store),
    }
}

pub(super) fn collect(from: CardSource, filter: CardFilter, store: u8) -> Effect {
    Effect::CollectCards {
        from,
        filter,
        store: Var(store),
    }
}

pub(super) fn move_to(store: u8, to: Destination) -> Effect {
    Effect::MoveCards {
        cards: Var(store),
        to,
    }
}

/// もどすカードがあれば山札を切る（上級ガイド p.71）。
pub(super) fn shuffle_if_any(player: PlayerSpec, store: u8) -> Effect {
    Effect::when(
        Cond::Compare(Expr::Count(Var(store)), Cmp::Ge, c(1)),
        Effect::ShuffleDeck { player },
    )
}

pub(super) fn exactly(n: u16) -> Selection {
    Selection::Exactly(c(n))
}

/// ついているエネルギーの「{n}個」。
pub(super) fn units(n: u16) -> Selection {
    Selection::Units(c(n))
}

pub(super) fn up_to(n: u16) -> Selection {
    Selection::UpTo(c(n))
}

pub(super) fn flip(flips: Flips, store: u8) -> Effect {
    Effect::FlipCoins {
        player: YOU,
        flips,
        store: Var(store),
    }
}

pub(super) fn mul(a: Expr, n: u16) -> Expr {
    Expr::Mul(b(a), b(c(n)))
}

fn taken(player: PlayerSpec) -> Expr {
    Expr::Sub(b(c(6)), b(Expr::PrizesRemaining(player)))
}

pub(super) fn energy() -> CardFilter {
    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
        CardFilter::Pokemon,
        CardFilter::AnyTrainer,
    ])))
}

pub(super) fn special_energy() -> CardFilter {
    CardFilter::AllOf(vec![
        energy(),
        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
    ])
}

/// `store` のエネルギーを、`to` から選んだ 1 匹につける。
fn attach_to_one(store: u8, to: PokemonGroup) -> Effect {
    Effect::when(
        Cond::Compare(Expr::Count(Var(store)), Cmp::Ge, c(1)),
        Effect::seq([
            choose(to, PokemonFilter::Any, 1, Var(store + 1)),
            Effect::AttachEnergy {
                cards: Var(store),
                to: Target::Chosen(Var(store + 1)),
            },
        ]),
    )
}

/// `from` から選んだエネルギーを、`to` の 1 匹につける。
pub(super) fn attach_chosen(
    from: CardSource,
    filter: CardFilter,
    selection: Selection,
    to: PokemonGroup,
) -> Effect {
    Effect::when(
        Cond::has_pokemon(to, PokemonFilter::Any),
        Effect::seq([cards(from, filter, selection, 0), attach_to_one(0, to)]),
    )
}

/// 「〜につける。そして山札を切る。」：つける先がいるときだけ行う `attach` の中で、山札も切る。
pub(super) fn attach_then_shuffle(attach: Effect) -> Effect {
    let Effect::If { cond, then, .. } = attach else {
        panic!("つける先の条件が無い：{attach:?}");
    };
    Effect::when(
        cond,
        Effect::seq([*then, Effect::ShuffleDeck { player: YOU }]),
    )
}

/// 効果だけの句の部品を確かめる。
fn assert_effects(cases: impl IntoIterator<Item = (&'static str, Effect)>) {
    for (text, expected) in cases {
        assert_eq!(def(text, None), only_effects(expected), "{text}");
    }
}

// --- ダメージ ---

#[test]
fn damage_amounts_can_be_counted_for_chosen_pokemon() {
    let field = PokemonGroup::Field(OPP);
    let bench = PokemonGroup::Bench(OPP);
    let chosen = Target::Chosen(Var(0));
    for (text, group, filter, n, amount) in [
        (
            "相手のポケモン1匹に、このポケモンについているエネルギーの数×30ダメージ。",
            field,
            PokemonFilter::Any,
            1,
            mul(Expr::Energies(Target::This), 30),
        ),
        (
            "相手のベンチポケモン1匹に、相手がすでにとったサイドの枚数×60ダメージ。",
            bench,
            PokemonFilter::Any,
            1,
            mul(taken(OPP), 60),
        ),
        (
            "相手のポケモン1匹に、そのポケモンにのっているダメカンの数×30ダメージ。",
            field,
            PokemonFilter::Any,
            1,
            mul(Expr::DamageCounters(chosen), 30),
        ),
        (
            "相手のベンチポケモン1匹に、そのポケモンにのっているダメカンの数×20ダメージ。",
            bench,
            PokemonFilter::Any,
            1,
            mul(Expr::DamageCounters(chosen), 20),
        ),
        (
            "相手のベンチポケモン1匹に、50ダメージ。",
            bench,
            PokemonFilter::Any,
            1,
            c(50),
        ),
        (
            "ダメカンがのっている相手のポケモン3匹に、それぞれ50ダメージ。",
            field,
            PokemonFilter::Damaged,
            3,
            c(50),
        ),
    ] {
        assert_eq!(
            def(text, None),
            AttackDef {
                before_damage: Some(choose(group, filter, n, Var(0))),
                damage: vec![DamageSpec::new(chosen, amount)],
                ..AttackDef::default()
            },
            "{text}"
        );
        // 表記のあるワザの句ではない
        assert_eq!(
            rejected_with(text, PLAIN),
            Rejection::Damage(AttackTextError::Printed)
        );
    }
    // 2 匹以上に「そのポケモン」は使えない
    assert!(is_unsupported(&rejected(
        "相手のポケモン2匹に、そのポケモンにのっているダメカンの数×30ダメージ。"
    )));
    assert_eq!(
        def(
            "相手のベンチポケモン全員にも、それぞれ、相手がすでにとったサイドの枚数×10ダメージ。",
            PLAIN
        )
        .damage,
        [
            opp_active(c(30)),
            DamageSpec::new(Target::Bench(OPP), mul(taken(OPP), 10))
        ]
    );
}

#[test]
fn counts_read_cards_pokemon_and_prizes() {
    let kind = |from, filter| Expr::PokemonMatching { from, filter };
    let discarded = |player, filter| Expr::CardsMatching {
        from: zone(player, CardZone::Discard),
        filter,
    };
    let stage = PokemonFilter::OfStage;
    for (label, expected) in [
        ("自分がすでにとったサイドの枚数", taken(YOU)),
        (
            "相手のバトルポケモンのにげるためのエネルギーの数",
            Expr::RetreatCost(Target::Active(OPP)),
        ),
        (
            "自分のポケモン全員についている「ポケモンのどうぐ」の数",
            Expr::CardsMatching {
                from: CardSource::Tools(Target::Field(YOU)),
                filter: CardFilter::Any,
            },
        ),
        (
            "相手のポケモン全員にのっているダメカンの数",
            Expr::DamageCounters(Target::Field(OPP)),
        ),
        (
            "自分のベンチの雷ポケモンの数",
            kind(
                PokemonGroup::Bench(YOU),
                PokemonFilter::OfType(EnergyType::Lightning),
            ),
        ),
        (
            "相手の場の「ポケモンex」の数",
            kind(
                PokemonGroup::Field(OPP),
                PokemonFilter::WithTag(CardTag::Ex),
            ),
        ),
        (
            "自分の場の進化ポケモンの数",
            Stage::EVOLVED
                .map(|evolved| kind(PokemonGroup::Field(YOU), stage(evolved)))
                .into_iter()
                .reduce(|sum, more| Expr::Add(b(sum), b(more)))
                .unwrap(),
        ),
        (
            "自分のトラッシュにある超ポケモンの枚数",
            discarded(YOU, CardFilter::PokemonOfType(EnergyType::Psychic)),
        ),
        (
            "相手のトラッシュにある基本エネルギーの枚数",
            discarded(OPP, CardFilter::BasicEnergy),
        ),
        (
            "自分のトラッシュにあるエネルギーの枚数",
            discarded(YOU, energy()),
        ),
    ] {
        let text = format!("{label}×30ダメージ。");
        assert_eq!(
            def(&text, TIMES).damage,
            [opp_active(Expr::Mul(b(c(30)), b(expected)))],
            "{text}"
        );
    }
}

#[test]
fn counted_coins_decide_the_damage() {
    let energies = Expr::EnergiesOf(Target::This, EnergyType::Fire);
    assert_eq!(
        def(
            "このポケモンについている炎エネルギーの数ぶんコインを投げ、オモテの数×30ダメージ。",
            TIMES
        ),
        AttackDef {
            before_damage: Some(flip(Flips::Times(energies), 0)),
            damage: vec![opp_active(Expr::Mul(b(c(30)), b(Expr::Heads(Var(0)))))],
            ..AttackDef::default()
        }
    );
}

fn keep_discardable(cards: u8) -> Effect {
    Effect::KeepMovable {
        cards: Var(cards),
        to: Some(Destination::Discard),
    }
}

#[test]
fn discarded_cards_decide_the_damage() {
    let attached = |target| CardSource::Attached(target);
    let of = CardFilter::EnergyOf;
    let hand = zone(YOU, CardZone::Hand);
    for (held, how, from, filter, selection) in [
        (
            "このポケモンについている鋼エネルギー",
            "5枚まで",
            attached(Target::This),
            of(EnergyType::Metal),
            up_to(5),
        ),
        (
            "自分の場のポケモンについている水エネルギー",
            "好きなだけ",
            attached(Target::Field(YOU)),
            of(EnergyType::Water),
            Selection::AnyNumber,
        ),
        (
            "自分の場のポケモンについているエネルギー",
            "4枚まで",
            attached(Target::Field(YOU)),
            CardFilter::Any,
            up_to(4),
        ),
        (
            "自分の手札から基本エネルギー",
            "好きなだけ",
            hand,
            CardFilter::BasicEnergy,
            Selection::AnyNumber,
        ),
    ] {
        let text = format!("{held}を{how}トラッシュし、その枚数×30ダメージ。");
        // ついているエネルギーは、ダメージのあとにトラッシュする。
        let then = matches!(from, CardSource::Attached(_));
        // ほかのポケモンは、ワザの効果を受けないことがある。
        let others = matches!(from, CardSource::Attached(target) if target != Target::This);
        let mut choose = cards(from, filter, selection, 0);
        if others {
            choose = Effect::seq([choose, keep_discardable(0)]);
        }
        let discard = move_to(0, Destination::Discard);
        let (first, then) = if then {
            (choose, Some(discard))
        } else {
            (Effect::seq([choose, discard]), None)
        };
        assert_eq!(
            def(&text, TIMES),
            AttackDef {
                before_damage: Some(first),
                damage: vec![opp_active(Expr::Mul(b(c(30)), b(Expr::Count(Var(0)))))],
                effects: then,
                ..AttackDef::default()
            },
            "{text}"
        );
    }
    let all = def(
        "このポケモンについている雷エネルギーをすべてトラッシュし、その枚数×30ダメージ。",
        TIMES,
    );
    let lightning = of(EnergyType::Lightning);
    assert_eq!(
        all.before_damage,
        Some(collect(attached(Target::This), lightning, 0))
    );
    assert_eq!(all.effects, Some(move_to(0, Destination::Discard)));
}

/// 「{n}枚まで」は 0 枚を選べるので、「のぞむなら」があってもなくても同じ。C++ 版も、行うかを別に聞かない。
#[test]
fn wishing_to_discard_up_to_some_cards_is_choosing_none() {
    let text = "自分のベンチポケモンについているエネルギーを2枚までトラッシュし、その枚数×60ダメージ追加。";
    let expected = AttackDef {
        before_damage: Some(Effect::seq([
            cards(
                CardSource::Attached(Target::Bench(YOU)),
                CardFilter::Any,
                up_to(2),
                0,
            ),
            keep_discardable(0),
        ])),
        damage: vec![opp_active(Expr::Add(
            b(c(30)),
            b(mul(Expr::Count(Var(0)), 60)),
        ))],
        effects: Some(move_to(0, Destination::Discard)),
        ..AttackDef::default()
    };
    assert_eq!(def(text, PLUS), expected);
    let wished = format!("のぞむなら、{text}");
    assert_eq!(def(&wished, PLUS), expected);
    assert_eq!(try_assemble(&wished).unwrap().steps[0].rules, [Rule::Wish]);
    // 「好きなだけ」の「×」の句には、「のぞむなら」を付けない
    assert!(is_rule(&rejected_with(
        "のぞむなら、自分の手札から基本エネルギーを好きなだけトラッシュし、その枚数×30ダメージ。",
        TIMES
    )));
}

#[test]
fn the_opponents_hand_is_revealed_before_counting() {
    assert_eq!(
        def(
            "相手の手札を見て、その中にあるトレーナーズの枚数×30ダメージ。",
            TIMES
        ),
        AttackDef {
            before_damage: Some(Effect::seq([
                collect(zone(OPP, CardZone::Hand), CardFilter::Any, 0),
                Effect::Reveal { cards: Var(0) },
            ])),
            damage: vec![opp_active(Expr::Mul(
                b(c(30)),
                b(Expr::CountOf(Var(0), CardFilter::AnyTrainer))
            ))],
            ..AttackDef::default()
        }
    );
}

#[test]
fn discarded_deck_top_is_counted() {
    assert_eq!(
        def(
            "自分の山札を上から6枚トラッシュし、その中にある「基本水エネルギー」の枚数×30ダメージ。",
            TIMES
        ),
        AttackDef {
            before_damage: Some(Effect::DiscardDeckTop {
                player: YOU,
                count: c(6),
                store: Var(0),
            }),
            damage: vec![opp_active(Expr::Mul(
                b(c(30)),
                b(Expr::CountOf(
                    Var(0),
                    CardFilter::BasicEnergyOf(EnergyType::Water)
                ))
            ))],
            ..AttackDef::default()
        }
    );
}

#[test]
fn an_attack_can_need_a_named_pokemon_on_the_bench() {
    let missing = Cond::Not(Box::new(Cond::has_pokemon(
        PokemonGroup::Bench(YOU),
        PokemonFilter::SameName(LUNATONE),
    )));
    assert_eq!(
        def(
            "自分のベンチに「ルナトーン」がいないなら、このワザは失敗。",
            PLAIN
        )
        .before_damage,
        Some(Effect::when(missing, Effect::FailAttack))
    );
    // 名前の決まらないカード
    assert!(is_unsupported(&rejected_with(
        "自分のベンチに「知らない名前」がいないなら、このワザは失敗。",
        PLAIN
    )));
}

#[test]
fn damage_can_get_smaller() {
    let text =
        "このポケモンにのっているダメカンの数×10ダメージぶん、このワザのダメージは小さくなる。";
    assert_eq!(
        def(text, MINUS).damage,
        [opp_active(Expr::Sub(
            b(c(90)),
            b(mul(Expr::DamageCounters(Target::This), 10))
        ))]
    );
    assert!(matches!(rejected_with(text, PLAIN), Rejection::Damage(_)));
}

#[test]
fn weakness_and_resistance_can_be_skipped_separately() {
    for (text, rule) in [
        (
            "このワザのダメージは弱点を計算しない。",
            WeaknessRule::NoWeakness,
        ),
        (
            "このワザのダメージは抵抗力を計算しない。",
            WeaknessRule::NoResistance,
        ),
    ] {
        assert_eq!(
            def(text, PLAIN).damage,
            [opp_active(c(30)).weakness(rule)],
            "{text}"
        );
    }
}

/// 表記の無いワザでは、「このワザのダメージ」は効果文のダメージを指す。
#[test]
fn damage_rules_apply_to_the_texts_damage_without_a_printed_one() {
    let target = Target::Chosen(Var(0));
    let hit = |amount| DamageSpec::new(target, c(amount)).weakness(WeaknessRule::Never);
    assert_eq!(
        def(
            "相手のポケモン2匹に、それぞれ50ダメージ。このワザのダメージは、弱点・抵抗力と、ダメージを受けるポケモンにかかっている効果を計算しない。",
            None
        )
        .damage,
        [hit(50).ignoring_effects()]
    );
    assert_eq!(
        def(
            "相手のポケモン1匹に、70ダメージ。このワザのダメージは弱点・抵抗力を計算しない。",
            None
        )
        .damage,
        [hit(70)]
    );
}

#[test]
fn new_active_pokemon_is_hit_only_after_the_switch() {
    let gust = "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";
    let damage = "その後、新しく出てきたポケモンに30ダメージ。";
    assert_effects([
        (
            "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンに30ダメージ。",
            Effect::gust_opponent(Var(0)).and_then(Effect::Damage(opp_active(c(30)))),
        ),
        (
            "相手のバトルポケモンをベンチポケモンと入れ替える。［バトル場に出すポケモンは相手が選ぶ。］その後、新しく出てきたポケモンをねむりにする。",
            Effect::switch_opponent_active(Var(0)).and_then(Effect::apply_condition(
                Target::Active(OPP),
                SpecialCondition::Asleep,
            )),
        ),
    ]);
    // 表記のダメージのあとに、もう 1 度与えるワザではない
    assert_eq!(
        rejected_with(&format!("{gust}{damage}"), PLAIN),
        Rejection::Damage(AttackTextError::Printed)
    );
    // 「新しく出てきたポケモン」は、相手のポケモンを入れ替えた文のあとだけ
    assert!(is_rule(&rejected(&format!(
        "このポケモンをベンチポケモンと入れ替える。{damage}"
    ))));
    assert!(is_rule(&rejected(&format!(
        "{gust}新しく出てきたポケモンに30ダメージ。"
    ))));
}

// --- 効果 ---

#[test]
fn poison_can_place_more_counters() {
    let poison = Effect::ApplyCondition {
        target: Target::Active(OPP),
        condition: SpecialCondition::Poisoned,
        counters: Some(8),
    };
    assert_effects([
        (
            "相手のバトルポケモンをどくにする。このどくでのせるダメカンの数は8個になる。",
            poison,
        ),
        (
            "このポケモンの特殊状態を、すべて回復する。",
            Effect::RecoverConditions {
                target: Target::This,
            },
        ),
    ]);
    for before in [
        "",
        "相手のバトルポケモンをマヒにする。",
        "相手のバトルポケモンをどくにする。自分の山札を1枚引く。",
    ] {
        let text = format!("{before}このどくでのせるダメカンの数は8個になる。");
        assert!(is_rule(&rejected(&text)), "{text}");
    }
}

#[test]
fn more_next_turn_effects() {
    let (yours, theirs) = (Duration::OwnNextTurn, Duration::OpponentsNextTurn);
    let this = Target::This;
    let hit = Target::Active(OPP);
    let evolved =
        |stage| Cond::has_pokemon(PokemonGroup::Active(OPP), PokemonFilter::OfStage(stage));
    let cannot_attack = ContinuousEffect::Cannot(PokemonAction::Attack);
    let from = ContinuousEffect::NoAttackDamageFrom;
    assert_effects([
        (
            "次の相手の番、このポケモンはたねポケモンからワザのダメージを受けない。",
            continuous(this, from(AttackerKind::Basic), theirs),
        ),
        (
            "次の相手の番、このポケモンはたねポケモン（無色ポケモンをのぞく）からワザのダメージを受けない。",
            continuous(this, from(AttackerKind::BasicExceptColorless), theirs),
        ),
        (
            "次の相手の番、このポケモンは進化ポケモンからワザのダメージを受けない。",
            continuous(this, from(AttackerKind::Evolved), theirs),
        ),
        (
            "次の相手の番、このポケモンは相手のポケモンが使うワザの効果を受けない。",
            continuous(
                this,
                ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
                theirs,
            ),
        ),
        (
            "次の相手の番、このポケモンの弱点は、すべてなくなる。",
            continuous(this, ContinuousEffect::NoWeakness, theirs),
        ),
        (
            "次の自分の番、このポケモンはにげられない。",
            continuous(
                this,
                ContinuousEffect::Cannot(PokemonAction::Retreat),
                yours,
            ),
        ),
        (
            "次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+120」される。",
            continuous(this, ContinuousEffect::DamageToOpponentsActive(120), yours),
        ),
        (
            "次の自分の番、このワザを受けたポケモンが受けるワザのダメージは「+50」される。",
            continuous(
                hit,
                ContinuousEffect::DamageTaken {
                    amount: 50,
                    when: DamageCondition::Always,
                },
                yours,
            ),
        ),
        (
            "次の相手の番、このワザを受けたポケモンは、ワザを使うためのエネルギーが、無色エネルギー2個ぶん多くなる。",
            continuous(hit, ContinuousEffect::AttackCost(2), theirs),
        ),
        (
            "次の相手の番、このワザを受けた進化ポケモンは、ワザが使えない。",
            Effect::when(
                Cond::Or(Stage::EVOLVED.map(evolved).to_vec()),
                continuous(hit, cannot_attack, theirs),
            ),
        ),
        (
            "次の相手の番、このワザを受けたポケモンがワザを使うとき、相手はコインを1回投げる。ウラならそのワザは失敗。",
            continuous(hit, ContinuousEffect::AttackNeedsHeads, theirs),
        ),
    ]);
    // 失敗の文が無ければ、コインを投げる意味が決まらない
    assert!(is_rule(&rejected(
        "次の相手の番、このワザを受けたポケモンがワザを使うとき、相手はコインを1回投げる。"
    )));
}

#[test]
fn energy_can_be_attached_to_one_pokemon() {
    let (bench, field) = (PokemonGroup::Bench(YOU), PokemonGroup::Field(YOU));
    let [deck, hand, discard] =
        [CardZone::Deck, CardZone::Hand, CardZone::Discard].map(|z| zone(YOU, z));
    let basic = CardFilter::BasicEnergy;
    let to_this = |from, filter, selection| {
        Effect::seq([
            cards(from, filter, selection, 0),
            Effect::AttachEnergy {
                cards: Var(0),
                to: Target::This,
            },
        ])
    };
    let freely = |from, selection, to| {
        Effect::when(
            Cond::has_pokemon(to, PokemonFilter::Any),
            Effect::seq([
                cards(from, CardFilter::BasicEnergy, selection, 0),
                Effect::attach_freely(Var(0), to, Var(1), Var(2)),
            ]),
        )
    };
    let water = CardFilter::BasicEnergyOf(EnergyType::Water);
    assert_effects([
        (
            "自分の山札から基本エネルギーを2枚まで選び、ベンチポケモンに好きなようにつける。そして山札を切る。",
            attach_then_shuffle(freely(deck, up_to(2), bench)),
        ),
        (
            "自分の山札から「基本水エネルギー」を1枚選び、自分のポケモンにつける。そして山札を切る。",
            attach_then_shuffle(attach_chosen(deck, water, exactly(1), field)),
        ),
        (
            "自分の山札から基本エネルギーを2枚まで選び、自分のポケモン1匹につける。そして山札を切る。",
            attach_then_shuffle(attach_chosen(deck, basic.clone(), up_to(2), field)),
        ),
        (
            "自分の手札から基本エネルギーを1枚選び、ベンチポケモンにつける。",
            attach_chosen(hand, basic.clone(), exactly(1), bench),
        ),
        (
            "自分のトラッシュから基本エネルギーを2枚まで選び、ベンチポケモン1匹につける。",
            attach_chosen(discard, basic.clone(), up_to(2), bench),
        ),
        (
            "自分のトラッシュから基本エネルギーを2枚まで選び、このポケモンにつける。",
            to_this(discard, basic, up_to(2)),
        ),
        (
            "自分の手札からエネルギーを1枚選び、このポケモンにつける。",
            to_this(
                hand,
                energy().and(CardFilter::AttachableFromHand),
                exactly(1),
            ),
        ),
        (
            "自分の手札から基本エネルギーを好きなだけ選び、自分のポケモンに好きなようにつける。",
            freely(hand, Selection::AnyNumber, field),
        ),
    ]);
    // つけられるのはエネルギーだけ。2 枚以上の分け方が書かれていなければ読まない
    for text in [
        "自分の手札からサポートを1枚選び、ベンチポケモンにつける。",
        "自分の手札から基本エネルギーを2枚選び、ベンチポケモンにつける。",
        "自分のトラッシュから基本エネルギーを2枚まで選び、ベンチポケモン2匹につける。",
    ] {
        assert!(is_unsupported(&rejected(text)), "{text}");
    }
}

#[test]
fn hands_can_be_looked_at_and_discarded() {
    let theirs = || zone(OPP, CardZone::Hand);
    let mine = || zone(YOU, CardZone::Hand);
    let pick = Effect::PickUnseen {
        player: OPP,
        count: c(1),
        store: Var(0),
    };
    let draw = |count| Effect::Draw {
        player: YOU,
        count: c(count),
    };
    assert_effects([
        (
            "自分の手札を1枚トラッシュする。その後、自分の山札を2枚引く。",
            Effect::seq([
                cards(mine(), CardFilter::Any, exactly(1), 0),
                move_to(0, Destination::Discard),
            ])
            .and_then(draw(2)),
        ),
        (
            "自分の手札をすべてトラッシュし、山札を6枚引く。",
            Effect::seq([
                Effect::seq([
                    collect(mine(), CardFilter::Any, 0),
                    move_to(0, Destination::Discard),
                ]),
                draw(6),
            ]),
        ),
        (
            "相手の手札を見る。",
            Effect::seq([
                collect(theirs(), CardFilter::Any, 0),
                Effect::Reveal { cards: Var(0) },
            ]),
        ),
        (
            "相手の手札を見て、その中からカードを1枚選び、トラッシュする。",
            Effect::seq([
                cards(theirs(), CardFilter::Any, exactly(1), 0),
                move_to(0, Destination::Discard),
            ]),
        ),
        (
            "相手の手札からオモテを見ないで1枚選び、トラッシュする。",
            Effect::seq([pick.clone(), move_to(0, Destination::Discard)]),
        ),
        (
            "相手の手札からオモテを見ないで1枚選び、そのカードのオモテを見て、相手の山札にもどして切る。",
            Effect::seq([
                pick,
                Effect::Reveal { cards: Var(0) },
                move_to(0, Destination::DeckTop),
                shuffle_if_any(OPP, 0),
            ]),
        ),
    ]);
}

#[test]
fn heads_decide_how_much_is_done() {
    let heads = || Expr::Heads(Var(0));
    let times = |n| flip(Flips::Times(c(n)), 0);
    let until_tails = || flip(Flips::UntilTails, 0);
    let pick = || Effect::PickUnseen {
        player: OPP,
        count: heads(),
        store: Var(1),
    };
    let mill = |count| Effect::DiscardDeckTop {
        player: OPP,
        count,
        store: Var(1),
    };
    assert_effects([
        (
            "コインを3回投げ、オモテの数ぶん、相手の手札からオモテを見ないで選び、トラッシュする。",
            Effect::seq([
                times(3),
                Effect::seq([pick(), move_to(1, Destination::Discard)]),
            ]),
        ),
        (
            "ウラが出るまでコインを投げ、オモテの数ぶん、相手の手札からオモテを見ないで選び、そのカードのオモテを見て、相手の山札にもどして切る。",
            Effect::seq([
                until_tails(),
                Effect::seq([
                    pick(),
                    Effect::Reveal { cards: Var(1) },
                    move_to(1, Destination::DeckTop),
                    shuffle_if_any(OPP, 1),
                ]),
            ]),
        ),
        (
            "ウラが出るまでコインを投げ、オモテの数ぶん、自分の山札を引く。",
            Effect::seq([
                until_tails(),
                Effect::Draw {
                    player: YOU,
                    count: heads(),
                },
            ]),
        ),
        (
            "コインを2回投げ、オモテの数ぶん、相手の山札を上からトラッシュする。",
            Effect::seq([times(2), mill(heads())]),
        ),
        (
            "コインを3回投げ、オモテの数×2枚ぶん、相手の山札を上からトラッシュする。",
            Effect::seq([times(3), mill(mul(heads(), 2))]),
        ),
        (
            "コインを2回投げ、オモテの数ぶん、相手のバトルポケモンについているエネルギーを選び、トラッシュする。",
            Effect::seq([
                times(2),
                Effect::discard_energy(Target::Active(OPP), Selection::Units(heads()), Var(1)),
            ]),
        ),
        (
            "コインを3回投げ、オモテの数ぶんまで、自分のトラッシュから好きなカードを選び、相手に見せて、手札に加える。",
            Effect::seq([
                times(3),
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Any,
                    Selection::UpTo(heads()),
                    Destination::Hand,
                    Var(1),
                ),
            ]),
        ),
    ]);
}

#[test]
fn tools_stadiums_and_energies_leave_the_field() {
    let discard = || move_to(0, Destination::Discard);
    let this = CardSource::Attached(Target::This);
    let theirs = CardSource::Attached(Target::Active(OPP));
    let bench = PokemonGroup::Bench(YOU);
    let to_deck = || {
        Effect::seq([
            Effect::CollectPokemon {
                target: Target::This,
                store: Var(0),
            },
            move_to(0, Destination::DeckTop),
            Effect::ShuffleDeck { player: YOU },
        ])
    };
    assert_effects([
        (
            "相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。",
            Effect::seq([
                collect(CardSource::Tools(Target::Active(OPP)), CardFilter::Any, 0),
                discard(),
            ]),
        ),
        (
            "場に出ているスタジアムをトラッシュする。",
            Effect::seq([collect(CardSource::Stadium, CardFilter::Any, 0), discard()]),
        ),
        (
            "このポケモンについている炎エネルギーを2個選び、トラッシュする。",
            Effect::seq([
                cards(this, CardFilter::EnergyOf(EnergyType::Fire), units(2), 0),
                discard(),
            ]),
        ),
        (
            "相手のバトルポケモンについている特殊エネルギーを1個選び、トラッシュする。",
            Effect::seq([cards(theirs, special_energy(), units(1), 0), discard()]),
        ),
        (
            "このポケモンについているエネルギーを1個選び、ベンチポケモンにつけ替える。",
            attach_chosen(this, CardFilter::Any, units(1), bench),
        ),
        (
            "このポケモンについている悪エネルギーを2個選び、ベンチポケモン1匹につけ替える。",
            attach_chosen(
                this,
                CardFilter::EnergyOf(EnergyType::Darkness),
                units(2),
                bench,
            ),
        ),
        (
            "このポケモンについているエネルギーをすべて、ベンチポケモン1匹につけ替える。",
            Effect::seq([collect(this, CardFilter::Any, 0), attach_to_one(0, bench)]),
        ),
        (
            "このポケモンについているエネルギーを2個選び、山札にもどして切る。",
            Effect::seq([
                cards(this, CardFilter::Any, units(2), 0),
                move_to(0, Destination::DeckTop),
                shuffle_if_any(YOU, 0),
            ]),
        ),
        (
            "相手のバトルポケモンについているエネルギーを1個選び、相手の手札にもどす。",
            Effect::seq([
                cards(theirs, CardFilter::Any, units(1), 0),
                move_to(0, Destination::Hand),
            ]),
        ),
        (
            "このポケモンをベンチポケモンと入れ替える。その後、相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。",
            Effect::switch_own_active(Var(0)).and_then(Effect::switch_opponent_active(Var(1))),
        ),
        (
            "このポケモンと、ついているすべてのカードを、山札にもどして切る。",
            to_deck(),
        ),
        (
            "このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。",
            to_deck(),
        ),
    ]);
    // 2 個を「ベンチポケモンに」つけ替えるときの分け方は書かれていない
    assert!(is_unsupported(&rejected(
        "このポケモンについているエネルギーを2個選び、ベンチポケモンにつけ替える。"
    )));
    assert!(is_unsupported(&rejected(
        "相手のポケモン全員についている炎エネルギーを1個選び、トラッシュする。"
    )));
}

// --- 条件 ---

#[test]
fn more_conditions() {
    let count = |from, filter| Expr::CardsMatching { from, filter };
    let ge = |e, n| Cond::Compare(e, Cmp::Ge, c(n));
    let not = |cond| Cond::Not(Box::new(cond));
    let hand = |player| Expr::CardsIn {
        player,
        zone: CardZone::Hand,
    };
    let active = |filter| Cond::has_pokemon(PokemonGroup::Active(OPP), filter);
    let ex = || active(PokemonFilter::WithTag(CardTag::Ex));
    let stage = |s| active(PokemonFilter::OfStage(s));
    let stadium = || ge(count(CardSource::Stadium, CardFilter::Any), 1);
    let prizes = |n| Cond::Compare(Expr::PrizesRemaining(OPP), Cmp::Eq, c(n));
    let moved = || Cond::MovedFromBench(Target::This);
    let is = |target, condition| Cond::InCondition(target, condition);
    for (condition, cond) in [
        (
            "この番に、このポケモンがベンチからバトル場に出ていた",
            moved(),
        ),
        (
            "この番、このポケモンがベンチからバトル場に出ていた",
            moved(),
        ),
        (
            "この番、このポケモンがベンチからバトル場に出ていない",
            not(moved()),
        ),
        (
            "この番に、このポケモンのHPを回復していた",
            Cond::Healed(Target::This),
        ),
        (
            "このポケモンにダメカンが2個以上のっている",
            ge(Expr::DamageCounters(Target::This), 2),
        ),
        (
            "相手のバトルポケモンが特殊状態",
            is(Target::Active(OPP), None),
        ),
        (
            "このポケモンがどく",
            is(Target::This, Some(SpecialCondition::Poisoned)),
        ),
        (
            "相手のバトルポケモンがやけどでない",
            not(is(Target::Active(OPP), Some(SpecialCondition::Burned))),
        ),
        ("相手のバトルポケモンが「ポケモンex」", ex()),
        ("相手のバトルポケモンが「ポケモンex」でない", not(ex())),
        ("相手のバトルポケモンがたねポケモン", stage(Stage::Basic)),
        ("相手のバトルポケモンが2進化ポケモン", stage(Stage::Stage2)),
        (
            "相手のバトルポケモンが進化ポケモン",
            Cond::Or(Stage::EVOLVED.map(stage).to_vec()),
        ),
        (
            "相手のバトルポケモンがドラゴンポケモン",
            active(PokemonFilter::OfType(EnergyType::Dragon)),
        ),
        (
            "自分のベンチに鋼ポケモンがいる",
            Cond::has_pokemon(
                PokemonGroup::Bench(YOU),
                PokemonFilter::OfType(EnergyType::Metal),
            ),
        ),
        (
            "このポケモンに「ポケモンのどうぐ」がついている",
            ge(count(CardSource::Tools(Target::This), CardFilter::Any), 1),
        ),
        (
            "このポケモンに特殊エネルギーがついている",
            ge(
                count(CardSource::Attached(Target::This), special_energy()),
                1,
            ),
        ),
        ("場にスタジアムが出ている", stadium()),
        ("場にスタジアムが出ていない", not(stadium())),
        (
            "自分の手札が6枚でない",
            Cond::Compare(hand(YOU), Cmp::Ne, c(6)),
        ),
        (
            "自分の手札と相手の手札が同じ枚数でない",
            Cond::Compare(hand(YOU), Cmp::Ne, hand(OPP)),
        ),
        ("相手のサイドの残り枚数が1枚", prizes(1)),
        (
            "相手のサイドの残り枚数が3枚・4枚でない",
            not(Cond::Or(vec![prizes(3), prizes(4)])),
        ),
    ] {
        let text = format!("{condition}なら、このワザは失敗。");
        assert_eq!(
            def(&text, PLAIN).before_damage,
            Some(Effect::when(cond.clone(), Effect::FailAttack)),
            "{text}"
        );
        let text = format!("{condition}なら、50ダメージ追加。");
        assert_eq!(
            def(&text, PLUS).damage,
            [opp_active(Expr::Add(
                b(c(30)),
                b(mul(indicator(&cond), 50))
            ))],
            "{text}"
        );
    }
}

// --- つなぎの規則 ---

#[test]
fn all_coins_must_land_on_the_same_face() {
    let landed = |count, n| Cond::Compare(count, Cmp::Ge, c(n));
    let heads = landed(Expr::Heads(Var(0)), 2);
    assert_eq!(
        def("コインを2回投げ、すべてオモテなら、100ダメージ追加。", PLUS),
        AttackDef {
            before_damage: Some(flip(Flips::Times(c(2)), 0)),
            damage: vec![opp_active(Expr::Add(
                b(c(30)),
                b(mul(indicator(&heads), 100))
            ))],
            ..AttackDef::default()
        }
    );
    // 効果だけなら、段階 5 で投げる
    let paralyze = Effect::apply_condition(Target::Active(OPP), SpecialCondition::Paralyzed);
    let text = "コインを2回投げ、すべてオモテなら、相手のバトルポケモンをマヒにする。";
    assert_eq!(
        def(text, PLAIN).effects,
        Some(Effect::seq([
            flip(Flips::Times(c(2)), 0),
            Effect::when(heads, paralyze)
        ]))
    );
    assert_eq!(
        try_assemble(text).unwrap().steps[0].rules,
        [Rule::AllCoins(2, crate::Face::Heads)]
    );
    // コインが 2 枚以上あるので、「ウラなら」はどれを指すか決まらない
    assert!(is_rule(&rejected(&format!(
        "{text}ウラなら、このポケモンをねむりにする。"
    ))));
}

#[test]
fn damage_to_a_pokemon_can_have_a_condition() {
    let tails = |n| {
        let cond = Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, c(n));
        DamageSpec::new(Target::This, mul(indicator(&cond), 60))
    };
    assert_eq!(
        def(
            "コインを2回投げ、すべてウラなら、このポケモンにも60ダメージ。",
            PLAIN
        )
        .damage,
        [opp_active(c(30)), tails(2)]
    );
    // 1 回のコインは、ウラの数をそのまま掛ける
    assert_eq!(
        def(
            "コインを1回投げウラなら、このポケモンにも60ダメージ。",
            PLAIN
        ),
        AttackDef {
            before_damage: Some(flip(Flips::Times(c(1)), 0)),
            damage: vec![
                opp_active(c(30)),
                DamageSpec::new(Target::This, mul(Expr::Tails(Var(0)), 60))
            ],
            ..AttackDef::default()
        }
    );
    // 条件を満たしたときだけ選ぶ。選ばなければ、与える先が無い
    let chosen = "コインを1回投げオモテなら、相手のポケモン1匹に、10ダメージ。";
    assert_eq!(
        def(chosen, None),
        AttackDef {
            before_damage: Some(Effect::seq([
                flip(Flips::Times(c(1)), 1),
                Effect::when(
                    Cond::heads(Var(1)),
                    choose(PokemonGroup::Field(OPP), PokemonFilter::Any, 1, Var(0))
                ),
            ])),
            damage: vec![DamageSpec::new(Target::Chosen(Var(0)), c(10))],
            ..AttackDef::default()
        }
    );
    assert_eq!(
        rejected_with(chosen, PLAIN),
        Rejection::Damage(AttackTextError::Printed)
    );
}

/// 「〜トラッシュし、」のあとの句は、トラッシュできなくても行う（上級ガイド p.17、37）。ダメージは
/// 段階 5 で、エネルギーを選んだあと、トラッシュする前に与える（公式 Q&A のゲッコウガex）。
#[test]
fn a_lead_runs_before_the_rest_of_the_sentence() {
    let this = CardSource::Attached(Target::This);
    let discard_all = Effect::seq([
        collect(this, CardFilter::Any, 0),
        move_to(0, Destination::Discard),
    ]);
    let hit = |group, n, amount| {
        Effect::seq([
            choose(group, PokemonFilter::Any, n, Var(1)),
            Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), c(amount))),
        ])
    };
    let paralyze = Effect::apply_condition(Target::Active(OPP), SpecialCondition::Paralyzed);
    let discard_lightning = Effect::seq([
        cards(
            this,
            CardFilter::EnergyOf(EnergyType::Lightning),
            units(2),
            0,
        ),
        move_to(0, Destination::Discard),
    ]);
    assert_effects([
        (
            "このポケモンについているエネルギーを2個トラッシュし、相手のポケモン2匹に、それぞれ90ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
            Effect::seq([
                cards(this, CardFilter::Any, units(2), 0),
                hit(PokemonGroup::Field(OPP), 2, 90),
                move_to(0, Destination::Discard),
            ]),
        ),
        (
            "このポケモンについているエネルギーをすべてトラッシュし、相手のバトルポケモンをマヒにする。",
            Effect::seq([discard_all.clone(), paralyze.clone()]),
        ),
        (
            "のぞむなら、このポケモンについている雷エネルギーを2個トラッシュし、相手のバトルポケモンをマヒにする。",
            Effect::Optional {
                chooser: YOU,
                effect: Box::new(Effect::seq([discard_lightning, paralyze])),
            },
        ),
    ]);
    // 「にも」は、表記のダメージとベンチへのダメージを与えてから、トラッシュする
    let text = "このポケモンについているエネルギーをすべてトラッシュし、相手のベンチポケモン1匹にも、90ダメージ。";
    assert_eq!(
        def(text, PLAIN),
        AttackDef {
            damage: vec![opp_active(c(30))],
            effects: Some(Effect::seq([
                collect(this, CardFilter::Any, 0),
                hit(PokemonGroup::Bench(OPP), 1, 90),
                move_to(0, Destination::Discard),
            ])),
            ..AttackDef::default()
        }
    );
    assert!(matches!(
        try_assemble(text).unwrap().steps[0].rules[..],
        [Rule::Lead(_)]
    ));
    assert_eq!(
        rejected_with(
            "このポケモンについているエネルギーを2個トラッシュし、相手のポケモン1匹に、120ダメージ。",
            PLAIN
        ),
        Rejection::Damage(AttackTextError::Printed)
    );
    // 表記のダメージの量は、段階 5 のトラッシュでは決められない
    assert!(is_rule(&rejected_with(
        "このポケモンについているエネルギーを2個トラッシュし、100ダメージ追加。",
        PLUS
    )));
}

/// 上級ガイド p.55：「のぞむなら」を行えたときだけ、「その場合」を行う。
#[test]
fn if_done_follows_only_a_wish() {
    let wish = "のぞむなら、このポケモンについている水エネルギーを1個選び、トラッシュする。";
    let text = format!("{wish}その場合、相手のベンチポケモン全員にも、それぞれ40ダメージ。");
    let water = CardFilter::EnergyOf(EnergyType::Water);
    // エネルギーは、ダメージのあとにトラッシュする（公式 Q&A のオーガポン いどのめんex）
    let expected = Effect::Optional {
        chooser: YOU,
        effect: Box::new(Effect::seq([
            cards(CardSource::Attached(Target::This), water, units(1), 0),
            Effect::when(
                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, c(1)),
                Effect::Damage(DamageSpec::new(Target::Bench(OPP), c(40))),
            ),
            move_to(0, Destination::Discard),
        ])),
    };
    assert_eq!(def(&text, PLAIN).effects, Some(expected));
    assert_eq!(try_assemble(&text).unwrap().steps[1].rules, [Rule::IfDone]);
    for text in [
        "その場合、自分の山札を1枚引く。".to_owned(),
        "自分の手札を1枚トラッシュする。その場合、自分の山札を1枚引く。".to_owned(),
        format!("{wish}自分の山札を1枚引く。その場合、自分の山札を1枚引く。"),
    ] {
        assert!(is_rule(&rejected_with(&text, PLAIN)), "{text}");
    }
}

/// 「このワザを受けたポケモン」は、ダメージを受けるのが相手のバトルポケモンだけで、今もバトル場に
/// いるときだけ読める。
#[test]
fn the_receiver_must_be_the_active_that_took_the_damage() {
    let cannot_retreat = "次の相手の番、このワザを受けたポケモンは、にげられない。";
    for before in [
        "相手のポケモン1匹に、30ダメージ。",
        "相手のポケモン2匹に、それぞれ30ダメージ。",
        "相手のベンチポケモン1匹にも、30ダメージ。",
        "相手のバトルポケモンをベンチポケモンと入れ替える。［バトル場に出すポケモンは相手が選ぶ。］",
        "のぞむなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        "このポケモンについているエネルギーを2個トラッシュし、相手のポケモン1匹に、30ダメージ。",
        "このポケモンについているエネルギーを2個トラッシュし、相手のベンチポケモン1匹にも、30ダメージ。",
    ] {
        for text in [
            format!("{before}{cannot_retreat}"),
            // 前に書かれていても同じ。入れ替えるのがあとなら、ワザを受けたポケモンにかかる。
            format!("{cannot_retreat}{before}"),
        ] {
            if text.starts_with(cannot_retreat) && before.contains("入れ替える") {
                continue;
            }
            let rejection = rejected_with(&text, None);
            assert!(
                matches!(rejection, Rejection::Rule { .. }),
                "{text}：{rejection}"
            );
        }
    }
    // 自分のポケモンだけが動くか、ダメージを受けるなら、対象は変わらない。
    for before in [
        "相手のバトルポケモンをどくにする。",
        "このポケモンにも10ダメージ。",
        "このポケモンをベンチポケモンと入れ替える。",
    ] {
        def(&format!("{before}{cannot_retreat}"), PLAIN);
    }
}

/// 効果の条件に、ワザ自身のダメージを含めるかは決まっていない。ダメージを変える条件は、ダメージの前に
/// 判定する（公式 Q&A のヤミラミV「マッドネイル」、スリーパー「ヨガのポーズ」）。
#[test]
fn conditions_on_damage_counters_only_change_the_damage() {
    let condition = "相手のバトルポケモンにダメカンがのっているなら、";
    for rest in [
        "相手のバトルポケモンをマヒにする。",
        "このポケモンにも30ダメージ。",
        "相手のベンチポケモン全員にも、それぞれ30ダメージ。",
    ] {
        let rejection = rejected_with(&format!("{condition}{rest}"), PLAIN);
        assert!(matches!(rejection, Rejection::Rule { .. }), "{rejection}");
    }
    def(&format!("{condition}30ダメージ追加。"), plus(10));
    def(&format!("{condition}このワザは失敗。"), PLAIN);
}
