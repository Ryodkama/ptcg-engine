//! 句の型ごと、つなぎの規則ごとのテスト（docs/design-cards.md 10.4）。効果文ごとには書かない。

mod borrowing;
mod groups;
mod mechanisms;
mod more;
mod phrases;
mod special_energy;
mod usage;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use ptcg_cards::TextKind;
use ptcg_cards::parts::{Params, Template, generated_attacks, generated_wholes, normalize};
use ptcg_engine::{
    AttackDef, AttackIndex, CardFilter, CardId, CardSource, CardZone, Cmp, Cond, ContinuousEffect,
    CustomId, Damage, DamageCondition, DamageMark, DamageSpec, Destination, Duration, Effect,
    EnergyType, Expr, Flips, PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup, Recipients,
    Selection, SpecialCondition, Stage, Target, TrainerKind, Var, WeaknessRule, Whose,
};

use crate::code::Writer;
use crate::phrase::usage::ATTACK_NAMED;
use crate::phrase::{CONDITIONS, LEADS, PHRASES, indicator};
use crate::whole;
use crate::{Assembler, Assembly, CardContext, Rejection, Rule, Scope, Step};
use ptcg_cards::AttackTextError;

const YOU: PlayerSpec = PlayerSpec::You;
const OPP: PlayerSpec = PlayerSpec::Opponent;
const ATTACKS: [&str; 2] = ["ジャブ", "かそくづき"];
/// 名前で指すカード。
const FLAMIGO: CardId = CardId(70);
const LUNATONE: CardId = CardId(71);
/// [`card_of`] で引けるカード。名前を 6 つ並べる効果文にも足りる数にする。
const NAMED_CARDS: [(&str, CardId); 6] = [
    ("カラミンゴ", FLAMIGO),
    ("ルナトーン", LUNATONE),
    ("ソルロック", CardId(72)),
    ("ポッポ", CardId(73)),
    ("ヤドン", CardId(74)),
    ("イーブイ", CardId(75)),
];

/// 句の型の表の展開は重いので、1 回だけ行って使い回す。
fn assembler() -> &'static Assembler {
    static ASSEMBLER: LazyLock<Assembler> = LazyLock::new(|| Assembler::new().unwrap());
    &ASSEMBLER
}

fn card_of(name: &str) -> Option<CardId> {
    let mut cards = NAMED_CARDS.into_iter();
    cards.find_map(|(named, card)| (named == name).then_some(card))
}

fn attack_names() -> Vec<String> {
    ATTACKS.iter().map(|&a| a.to_owned()).collect()
}

fn context(attacks: &[String]) -> CardContext<'_> {
    CardContext {
        card_of: &card_of,
        attacks,
    }
}

fn try_assemble(text: &str) -> Result<Assembly, Rejection> {
    let attacks = attack_names();
    assembler().attack(text, context(&attacks))
}

fn try_def(text: &str, printed: Option<Damage>) -> Result<AttackDef, Rejection> {
    try_assemble(text)?.into_def(printed)
}

fn def(text: &str, printed: Option<Damage>) -> AttackDef {
    try_def(text, printed).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn rejected(text: &str) -> Rejection {
    try_def(text, None).expect_err(text)
}

fn rejected_with(text: &str, printed: Option<Damage>) -> Rejection {
    try_def(text, printed).expect_err(text)
}

fn plain(base: u16) -> Option<Damage> {
    Some(Damage { base, mark: None })
}

fn plus(base: u16) -> Option<Damage> {
    Some(Damage {
        base,
        mark: Some(DamageMark::Plus),
    })
}

fn times(base: u16) -> Option<Damage> {
    Some(Damage {
        base,
        mark: Some(DamageMark::Times),
    })
}

fn c(n: u16) -> Expr {
    Expr::Const(n)
}

fn b(e: Expr) -> Box<Expr> {
    Box::new(e)
}

fn opp_active(base: Expr) -> DamageSpec {
    DamageSpec::new(Target::Active(OPP), base)
}

fn only_effects(e: Effect) -> AttackDef {
    AttackDef {
        effects: Some(e),
        ..AttackDef::default()
    }
}

fn choose(from: PokemonGroup, filter: PokemonFilter, n: u16, store: Var) -> Effect {
    Effect::ChoosePokemon {
        chooser: YOU,
        from,
        filter,
        selection: Selection::Exactly(c(n)),
        store,
    }
}

fn continuous(target: Target, effect: ContinuousEffect, duration: Duration) -> Effect {
    Effect::ApplyContinuous {
        target,
        effect,
        duration,
    }
}

fn is_unsupported(r: &Rejection) -> bool {
    matches!(r, Rejection::Unsupported { .. })
}

fn is_rule(r: &Rejection) -> bool {
    matches!(r, Rejection::Rule { .. })
}

/// 句の型、条件の句の型、効果文の全体の型の、すべてを使う効果文とダメージの表記。
const EXAMPLES: &[(&str, Option<Damage>)] = &[
    (
        "このポケモンにも10ダメージ。",
        Some(Damage {
            base: 30,
            mark: None,
        }),
    ),
    (
        "相手のベンチポケモン1匹にも、10ダメージ。",
        Some(Damage {
            base: 30,
            mark: None,
        }),
    ),
    (
        "相手のベンチポケモン2匹にも、それぞれ10ダメージ。",
        Some(Damage {
            base: 30,
            mark: None,
        }),
    ),
    (
        "ダメカンがのっている相手のベンチポケモン1匹にも、30ダメージ。",
        Some(Damage {
            base: 30,
            mark: None,
        }),
    ),
    (
        "自分のベンチポケモン1匹にも、10ダメージ。",
        Some(Damage {
            base: 30,
            mark: None,
        }),
    ),
    ("相手のポケモン1匹に、30ダメージ。", None),
    ("相手のポケモン2匹に、それぞれ20ダメージ。", None),
    (
        "相手のベンチポケモン全員にも、それぞれ10ダメージ。",
        Some(Damage {
            base: 30,
            mark: None,
        }),
    ),
    ("相手のポケモン全員に、それぞれ10ダメージ。", None),
    (
        "コインを3回投げ、オモテの数×20ダメージ。",
        Some(Damage {
            base: 20,
            mark: Some(DamageMark::Times),
        }),
    ),
    (
        "ウラが出るまでコインを投げ、オモテの数×30ダメージ。",
        Some(Damage {
            base: 30,
            mark: Some(DamageMark::Times),
        }),
    ),
    (
        "コインを2回投げ、オモテの数×20ダメージ追加。",
        Some(Damage {
            base: 10,
            mark: Some(DamageMark::Plus),
        }),
    ),
    (
        "ウラが出るまでコインを投げ、オモテの数×20ダメージ追加。",
        Some(Damage {
            base: 10,
            mark: Some(DamageMark::Plus),
        }),
    ),
    (
        "このポケモンにのっているダメカンの数×10ダメージ追加。",
        Some(Damage {
            base: 10,
            mark: Some(DamageMark::Plus),
        }),
    ),
    (
        "自分のベンチポケモンの数×20ダメージ。",
        Some(Damage {
            base: 20,
            mark: Some(DamageMark::Times),
        }),
    ),
    (
        "このワザのダメージは弱点・抵抗力を計算しない。",
        Some(Damage {
            base: 30,
            mark: None,
        }),
    ),
    (
        "このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。",
        Some(Damage {
            base: 30,
            mark: None,
        }),
    ),
    (
        "このワザのダメージは、弱点・抵抗力と、相手のバトルポケモンにかかっている効果を計算しない。",
        Some(Damage {
            base: 30,
            mark: None,
        }),
    ),
    ("相手のバトルポケモンをマヒにする。", None),
    ("相手のバトルポケモンをどくとやけどにする。", None),
    ("このポケモンのHPを「30」回復する。", None),
    ("自分のポケモン全員のHPを、それぞれ「20」回復する。", None),
    ("相手のポケモン1匹に、ダメカンを2個のせる。", None),
    (
        "ダメカン3個を、相手のベンチポケモンに好きなようにのせる。",
        None,
    ),
    ("ダメカン3個を、相手のポケモンに好きなようにのせる。", None),
    ("次の自分の番、このポケモンはワザが使えない。", None),
    (
        "次の自分の番、このポケモンは「かそくづき」が使えない。",
        None,
    ),
    (
        "次の相手の番、このポケモンが受けるワザのダメージは「-30」される。",
        None,
    ),
    (
        "次の相手の番、このポケモンはワザのダメージを受けない。",
        None,
    ),
    (
        "次の相手の番、このポケモンはワザのダメージや効果を受けない。",
        None,
    ),
    (
        "次の相手の番、このワザを受けたポケモンは、にげられない。",
        None,
    ),
    (
        "次の相手の番、このワザを受けたポケモンは、ワザが使えない。",
        None,
    ),
    (
        "次の相手の番、このワザを受けたポケモンが使うワザのダメージは「-20」される。",
        None,
    ),
    ("次の相手の番、相手は手札からグッズを出して使えない。", None),
    ("自分の山札を2枚引く。", None),
    (
        "自分の手札をすべて山札にもどして切る。その後、山札を3枚引く。",
        None,
    ),
    ("自分の手札が6枚になるように、山札を引く。", None),
    ("自分の山札を上から2枚トラッシュする。", None),
    ("相手の山札を上から2枚トラッシュする。", None),
    (
        "自分の山札からグッズを1枚選び、手札に加える。そして山札を切る。",
        None,
    ),
    (
        "自分の山札から好きなカードを2枚まで選び、手札に加える。そして山札を切る。",
        None,
    ),
    (
        "自分の山札からサポートを1枚選び、相手に見せて、手札に加える。そして山札を切る。",
        None,
    ),
    (
        "自分の山札から基本エネルギーを2枚まで選び、相手に見せて、手札に加える。そして山札を切る。",
        None,
    ),
    (
        "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。",
        None,
    ),
    (
        "自分の山札からたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。",
        None,
    ),
    (
        "自分の山札から「基本雷エネルギー」を2枚選び、このポケモンにつける。そして山札を切る。",
        None,
    ),
    (
        "自分の山札から基本エネルギーを2枚まで選び、このポケモンにつける。そして山札を切る。",
        None,
    ),
    (
        "自分の山札から基本エネルギーを2枚まで選び、自分のポケモンに好きなようにつける。そして山札を切る。",
        None,
    ),
    (
        "自分のトラッシュからポケモンを1枚選び、手札に加える。",
        None,
    ),
    (
        "自分のトラッシュからポケモンを2枚まで選び、手札に加える。",
        None,
    ),
    (
        "自分のトラッシュからグッズを1枚選び、相手に見せて、手札に加える。",
        None,
    ),
    (
        "自分のトラッシュから基本エネルギーを2枚まで選び、相手に見せて、手札に加える。",
        None,
    ),
    (
        "自分のトラッシュから基本エネルギーを1枚選び、このポケモンにつける。",
        None,
    ),
    (
        "自分のトラッシュから「基本闘エネルギー」を3枚まで選び、ベンチポケモンに好きなようにつける。",
        None,
    ),
    (
        "自分のトラッシュから基本エネルギーを2枚まで選び、自分のポケモンに好きなようにつける。",
        None,
    ),
    ("相手は相手自身の手札を2枚選び、トラッシュする。", None),
    (
        "相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。",
        None,
    ),
    (
        "このポケモンについているエネルギーを、すべてトラッシュする。",
        None,
    ),
    (
        "このポケモンについているエネルギーを1個選び、手札にもどす。",
        None,
    ),
    ("このポケモンをベンチポケモンと入れ替える。", None),
    (
        "相手のバトルポケモンをベンチポケモンと入れ替える。［バトル場に出すポケモンは相手が選ぶ。］",
        None,
    ),
    (
        "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        None,
    ),
    (
        "このポケモンと、ついているすべてのカードを、手札にもどす。",
        None,
    ),
    // 条件の句の型
    (
        "相手のバトルポケモンにダメカンがのっているなら、30ダメージ追加。",
        Some(Damage {
            base: 10,
            mark: Some(DamageMark::Plus),
        }),
    ),
    (
        "このポケモンにダメカンがのっていないなら、30ダメージ追加。",
        Some(Damage {
            base: 10,
            mark: Some(DamageMark::Plus),
        }),
    ),
    (
        "自分のベンチポケモンにダメカンがのっているなら、30ダメージ追加。",
        Some(Damage {
            base: 10,
            mark: Some(DamageMark::Plus),
        }),
    ),
    (
        "このポケモンに水エネルギーがついているなら、30ダメージ追加。",
        Some(Damage {
            base: 10,
            mark: Some(DamageMark::Plus),
        }),
    ),
    (
        "相手のサイドの残り枚数が2枚以下なら、30ダメージ追加。",
        Some(Damage {
            base: 10,
            mark: Some(DamageMark::Plus),
        }),
    ),
    (
        "自分のサイドの残り枚数が3枚以下なら、30ダメージ追加。",
        Some(Damage {
            base: 10,
            mark: Some(DamageMark::Plus),
        }),
    ),
    (
        "自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、30ダメージ追加。",
        Some(Damage {
            base: 10,
            mark: Some(DamageMark::Plus),
        }),
    ),
    (
        "相手の手札が3枚以下なら、30ダメージ追加。",
        Some(Damage {
            base: 10,
            mark: Some(DamageMark::Plus),
        }),
    ),
    (
        "自分の手札と相手の手札が同じ枚数なら、30ダメージ追加。",
        Some(Damage {
            base: 10,
            mark: Some(DamageMark::Plus),
        }),
    ),
    (
        "自分のベンチポケモンが1匹以下なら、このワザは失敗。",
        Some(Damage {
            base: 30,
            mark: None,
        }),
    ),
    (
        "この番に、このポケモンがベンチからバトル場に出ていたなら、このワザは失敗。",
        Some(Damage {
            base: 30,
            mark: None,
        }),
    ),
];

fn examples() -> impl Iterator<Item = &'static (&'static str, Option<Damage>)> {
    EXAMPLES
        .iter()
        .chain(phrases::EXAMPLES)
        .chain(mechanisms::EXAMPLES)
        .chain(borrowing::EXAMPLES)
}

#[test]
fn every_phrase_type_has_an_example() {
    let mut used = BTreeSet::new();
    for &(text, printed) in examples() {
        let assembly = try_assemble(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        for step in &assembly.steps {
            used.extend(step.phrase.iter().map(|p| p.key));
            for rule in &step.rules {
                if let Rule::If(phrase) | Rule::Lead(phrase) = rule {
                    used.insert(phrase.key);
                }
            }
        }
        assembly
            .into_def(printed)
            .unwrap_or_else(|e| panic!("{text}: {e}"));
    }
    // 生成した登録が使う型は、`committed_registrations_match_the_phrases` が確かめる。
    let more = more::attack_phrases();
    used.extend(more);
    for key in PHRASES
        .iter()
        .map(|p| p.key)
        .chain(CONDITIONS.iter().map(|c| c.key))
        .chain(LEADS.iter().map(|l| l.key))
        .chain(whole::ATTACKS.iter().map(|w| w.key))
        .chain(whole::decks::ATTACKS.iter().map(|w| w.key))
        .chain(whole::shown::ATTACKS.iter().map(|w| w.key))
        .chain(whole::sv::ATTACKS.iter().map(|w| w.key))
        .chain(whole::older::ATTACKS.iter().map(|w| w.key))
        .chain(whole::sun_moon::ATTACKS.iter().map(|w| w.key))
        .chain(whole::prizes::ATTACKS.iter().map(|w| w.key))
        .chain(whole::evolving::ATTACKS.iter().map(|w| w.key))
        .chain(whole::sun_moon_rest::ATTACKS.iter().map(|w| w.key))
        .chain(whole::promo::ATTACKS.iter().map(|w| w.key))
        .chain(whole::obsidian::ATTACKS.iter().map(|w| w.key))
        .chain(whole::violet::ATTACKS.iter().map(|w| w.key))
        .chain(whole::reprints::ATTACKS.iter().map(|w| w.key))
        .chain(whole::vstar::ATTACKS.iter().map(|w| w.key))
        .chain(whole::sword_shield::ATTACKS.iter().map(|w| w.key))
        .chain(whole::sword_shield::small::ATTACKS.iter().map(|w| w.key))
        .chain(whole::pool_attacks::ATTACKS.iter().map(|w| w.key))
        .chain(ATTACK_NAMED.iter().map(|p| p.key))
    {
        assert!(used.contains(key), "例の無い型：{key}");
    }
}

// --- ダメージの句 ---

#[test]
fn damage_to_this_pokemon_too() {
    assert_eq!(
        def("このポケモンにも10ダメージ。", plain(30)).damage,
        [opp_active(c(30)), DamageSpec::new(Target::This, c(10))]
    );
}

#[test]
fn damage_to_chosen_bench_pokemon_too() {
    let cases = [
        (
            "相手のベンチポケモン2匹にも、10ダメージ。",
            PokemonGroup::Bench(OPP),
            PokemonFilter::Any,
            2,
        ),
        (
            "相手のベンチポケモン2匹にも、それぞれ10ダメージ。",
            PokemonGroup::Bench(OPP),
            PokemonFilter::Any,
            2,
        ),
        (
            "ダメカンがのっている相手のベンチポケモン1匹にも、10ダメージ。",
            PokemonGroup::Bench(OPP),
            PokemonFilter::Damaged,
            1,
        ),
        (
            "自分のベンチポケモン1匹にも、10ダメージ。",
            PokemonGroup::Bench(YOU),
            PokemonFilter::Any,
            1,
        ),
    ];
    for (text, group, filter, n) in cases {
        assert_eq!(
            def(text, plain(30)),
            AttackDef {
                before_damage: Some(choose(group, filter, n, Var(0))),
                damage: vec![
                    opp_active(c(30)),
                    DamageSpec::new(Target::Chosen(Var(0)), c(10))
                ],
                ..AttackDef::default()
            },
            "{text}"
        );
    }
}

#[test]
fn damage_to_chosen_opponents_pokemon_needs_no_printed_damage() {
    for text in [
        "相手のポケモン2匹に、30ダメージ。",
        "相手のポケモン2匹に、それぞれ30ダメージ。",
    ] {
        assert_eq!(
            def(text, None),
            AttackDef {
                before_damage: Some(choose(
                    PokemonGroup::Field(OPP),
                    PokemonFilter::Any,
                    2,
                    Var(0)
                )),
                damage: vec![DamageSpec::new(Target::Chosen(Var(0)), c(30))],
                ..AttackDef::default()
            }
        );
        // 表記のダメージと二重にしない
        assert_eq!(
            rejected_with(text, plain(30)),
            Rejection::Damage(AttackTextError::Printed)
        );
    }
}

#[test]
fn damage_to_each_of_a_group() {
    assert_eq!(
        def(
            "相手のベンチポケモン全員にも、それぞれ10ダメージ。",
            plain(30)
        )
        .damage,
        [
            opp_active(c(30)),
            DamageSpec::new(Target::Bench(OPP), c(10))
        ]
    );
    assert_eq!(
        def("相手のポケモン全員に、それぞれ10ダメージ。", None).damage,
        [DamageSpec::new(Target::Field(OPP), c(10))]
    );
    // 「にも」はベンチだけ、「それぞれ」は全員だけ
    assert!(is_unsupported(&rejected(
        "相手のポケモン全員にも、それぞれ10ダメージ。"
    )));
    assert!(is_unsupported(&rejected(
        "このポケモンに、それぞれ10ダメージ。"
    )));
}

#[test]
fn coin_damage() {
    let flip = |flips| Effect::FlipCoins {
        player: YOU,
        flips,
        store: Var(0),
    };
    assert_eq!(
        def("コインを3回投げ、オモテの数×20ダメージ。", times(20)),
        AttackDef {
            before_damage: Some(flip(Flips::Times(c(3)))),
            damage: vec![opp_active(Expr::Mul(b(c(20)), b(Expr::Heads(Var(0)))))],
            ..AttackDef::default()
        }
    );
    assert_eq!(
        def(
            "ウラが出るまでコインを投げ、オモテの数×30ダメージ。",
            times(30)
        )
        .before_damage,
        Some(flip(Flips::UntilTails))
    );
    // ×の数は表記の数と同じ
    assert_eq!(
        rejected_with("コインを3回投げ、オモテの数×20ダメージ。", times(30)),
        Rejection::Damage(AttackTextError::TimesUnit {
            printed: 30,
            text: 20
        })
    );
    let bonus = Expr::Add(b(c(10)), b(Expr::Mul(b(Expr::Heads(Var(0))), b(c(20)))));
    assert_eq!(
        def("コインを2回投げ、オモテの数×20ダメージ追加。", plus(10)),
        AttackDef {
            before_damage: Some(flip(Flips::Times(c(2)))),
            damage: vec![opp_active(bonus.clone())],
            ..AttackDef::default()
        }
    );
    assert_eq!(
        def(
            "ウラが出るまでコインを投げ、オモテの数×20ダメージ追加。",
            plus(10)
        ),
        AttackDef {
            before_damage: Some(flip(Flips::UntilTails)),
            damage: vec![opp_active(bonus)],
            ..AttackDef::default()
        }
    );
}

#[test]
fn counted_damage() {
    assert_eq!(
        def(
            "このポケモンにのっているダメカンの数×10ダメージ追加。",
            plus(20)
        )
        .damage,
        [opp_active(Expr::Add(
            b(c(20)),
            b(Expr::Mul(b(Expr::DamageCounters(Target::This)), b(c(10))))
        ))]
    );
    assert_eq!(
        def(
            "このポケモンについている炎エネルギーの数×20ダメージ追加。",
            plus(20)
        )
        .damage,
        [opp_active(Expr::Add(
            b(c(20)),
            b(Expr::Mul(
                b(Expr::EnergiesOf(Target::This, EnergyType::Fire)),
                b(c(20))
            ))
        ))]
    );
    assert_eq!(
        def("おたがいのベンチポケモンの数×20ダメージ。", times(20)).damage,
        [opp_active(Expr::Mul(
            b(c(20)),
            b(Expr::Add(
                b(Expr::PokemonCount(Target::Bench(YOU))),
                b(Expr::PokemonCount(Target::Bench(OPP)))
            ))
        ))]
    );
    assert_eq!(
        def("相手の手札の枚数×20ダメージ。", times(20)).damage,
        [opp_active(Expr::Mul(
            b(c(20)),
            b(Expr::CardsIn {
                player: OPP,
                zone: CardZone::Hand
            })
        ))]
    );
    assert!(matches!(
        rejected_with("自分のベンチポケモンの数×20ダメージ。", plain(20)),
        Rejection::Damage(_)
    ));
}

#[test]
fn damage_rules() {
    let main = |text| def(text, plain(30)).damage.remove(0);
    assert_eq!(
        main("このワザのダメージは弱点・抵抗力を計算しない。").weakness,
        WeaknessRule::Never
    );
    let ignoring =
        main("このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。");
    assert!(ignoring.ignores_effects);
    assert_eq!(ignoring.weakness, WeaknessRule::ActiveOnly);
    let both = main(
        "このワザのダメージは、弱点・抵抗力と、相手のバトルポケモンにかかっている効果を計算しない。",
    );
    assert!(both.ignores_effects);
    assert_eq!(both.weakness, WeaknessRule::Never);
}

// --- 効果の句 ---

#[test]
fn special_conditions() {
    assert_eq!(
        def("相手のバトルポケモンをマヒにする。", None),
        only_effects(Effect::apply_condition(
            Target::Active(OPP),
            SpecialCondition::Paralyzed
        ))
    );
    assert_eq!(
        def("このポケモンをねむりにする。", None),
        only_effects(Effect::apply_condition(
            Target::This,
            SpecialCondition::Asleep
        ))
    );
    assert_eq!(
        def("相手のバトルポケモンをどくとやけどにする。", None),
        only_effects(Effect::seq([
            Effect::apply_condition(Target::Active(OPP), SpecialCondition::Poisoned),
            Effect::apply_condition(Target::Active(OPP), SpecialCondition::Burned),
        ]))
    );
    assert!(is_unsupported(&rejected(
        "相手のベンチポケモン全員をどくにする。"
    )));
}

#[test]
fn healing() {
    assert_eq!(
        def("このポケモンのHPを「30」回復する。", None),
        only_effects(Effect::Heal {
            target: Target::This,
            amount: c(30)
        })
    );
    // 回復する効果では、ダメカンののっていないポケモンを選ばせない
    assert_eq!(
        def("自分のポケモン1匹のHPを「30」回復する。", None),
        only_effects(Effect::seq([
            choose(PokemonGroup::Field(YOU), PokemonFilter::Damaged, 1, Var(0)),
            Effect::Heal {
                target: Target::Chosen(Var(0)),
                amount: c(30)
            },
        ]))
    );
    assert_eq!(
        def("自分のポケモン全員のHPを、それぞれ「20」回復する。", None),
        only_effects(Effect::Heal {
            target: Target::Field(YOU),
            amount: c(20)
        })
    );
    // 古い言い回し
    assert_eq!(
        def("自分のポケモン全員のHPを「20」回復する。", None),
        def("自分のポケモン全員のHPを、それぞれ「20」回復する。", None)
    );
    assert!(is_unsupported(&rejected(
        "このポケモンのHPを、それぞれ「20」回復する。"
    )));
}

#[test]
fn damage_counters() {
    assert_eq!(
        def("相手のポケモン1匹に、ダメカンを2個のせる。", None),
        only_effects(Effect::seq([
            choose(PokemonGroup::Field(OPP), PokemonFilter::Any, 1, Var(0)),
            Effect::PlaceDamageCounters {
                target: Target::Chosen(Var(0)),
                count: c(2)
            },
        ]))
    );
    assert_eq!(
        def("相手のバトルポケモンに、ダメカンを2個のせる。", None),
        only_effects(Effect::PlaceDamageCounters {
            target: Target::Active(OPP),
            count: c(2)
        })
    );
    for (text, group) in [
        (
            "ダメカン3個を、相手のベンチポケモンに好きなようにのせる。",
            PokemonGroup::Bench(OPP),
        ),
        (
            "ダメカン3個を、相手のポケモンに好きなようにのせる。",
            PokemonGroup::Field(OPP),
        ),
    ] {
        assert_eq!(
            def(text, None),
            only_effects(Effect::distribute_damage_counters(group, c(3), Var(0)))
        );
    }
}

#[test]
fn next_turn_effects() {
    let cases = [
        (
            "次の自分の番、このポケモンはワザが使えない。",
            continuous(
                Target::This,
                ContinuousEffect::Cannot(PokemonAction::Attack),
                Duration::OwnNextTurn,
            ),
        ),
        (
            "次の自分の番、このポケモンは「かそくづき」が使えない。",
            continuous(
                Target::This,
                ContinuousEffect::CannotUseAttack(AttackIndex(1)),
                Duration::OwnNextTurn,
            ),
        ),
        (
            "次の相手の番、このポケモンが受けるワザのダメージは「-30」される。",
            continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: -30,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            ),
        ),
        (
            "次の相手の番、このポケモンはワザのダメージを受けない。",
            continuous(
                Target::This,
                ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                Duration::OpponentsNextTurn,
            ),
        ),
        (
            "次の相手の番、このポケモンはワザのダメージや効果を受けない。",
            Effect::seq([
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackEffects(DamageCondition::Always),
                    Duration::OpponentsNextTurn,
                ),
            ]),
        ),
        (
            "次の相手の番、このワザを受けたポケモンは、にげられない。",
            continuous(
                Target::Active(OPP),
                ContinuousEffect::Cannot(PokemonAction::Retreat),
                Duration::OpponentsNextTurn,
            ),
        ),
        (
            "次の相手の番、このワザを受けたポケモンは、ワザが使えない。",
            continuous(
                Target::Active(OPP),
                ContinuousEffect::Cannot(PokemonAction::Attack),
                Duration::OpponentsNextTurn,
            ),
        ),
        (
            "次の相手の番、このワザを受けたポケモンが使うワザのダメージは「-20」される。",
            continuous(
                Target::Active(OPP),
                ContinuousEffect::DamageDealt {
                    amount: -20,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            ),
        ),
        (
            "次の相手の番、相手は手札からグッズを出して使えない。",
            Effect::ApplyContinuousToPlayer {
                player: OPP,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
                duration: Duration::OpponentsNextTurn,
                per: None,
            },
        ),
    ];
    for (text, expected) in cases {
        assert_eq!(def(text, plain(30)).effects, Some(expected), "{text}");
    }
    // 「」の名前のワザがこのポケモンに無ければ組み立てない
    assert!(is_unsupported(&rejected(
        "次の自分の番、このポケモンは「メガブレイブ」が使えない。"
    )));
}

#[test]
fn deck_hand_and_discard() {
    let draw = |count| Effect::Draw { player: YOU, count };
    assert_eq!(def("自分の山札を2枚引く。", None), only_effects(draw(c(2))));
    // 「山札を{n}枚引く。」は、どの山札かを前の文から読むので「その後、」のあとにだけ置ける
    assert!(is_rule(&rejected("山札を2枚引く。")));
    assert_eq!(
        def("自分の手札が6枚になるように、山札を引く。", None),
        only_effects(draw(Expr::Sub(
            b(c(6)),
            b(Expr::CardsIn {
                player: YOU,
                zone: CardZone::Hand
            })
        )))
    );
    assert_eq!(
        def("自分の手札をすべて山札にもどして切る。", None),
        only_effects(Effect::ShuffleHandIntoDeck { player: YOU })
    );
    for (text, player) in [
        ("自分の山札を上から2枚トラッシュする。", YOU),
        ("相手の山札を上から2枚トラッシュする。", OPP),
    ] {
        assert_eq!(
            def(text, None),
            only_effects(Effect::DiscardDeckTop {
                player,
                count: c(2),
                store: Var(0)
            })
        );
    }
    assert_eq!(
        def("相手は相手自身の手札を2枚選び、トラッシュする。", None),
        only_effects(Effect::seq([
            Effect::ChooseCards {
                chooser: OPP,
                from: CardSource::Zone {
                    player: OPP,
                    zone: CardZone::Hand
                },
                filter: CardFilter::Any,
                selection: Selection::Exactly(c(2)),
                store: Var(0),
            },
            Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard
            },
        ]))
    );
}

#[test]
fn searching_the_deck() {
    let exactly = |n| Selection::Exactly(c(n));
    let up_to = |n| Selection::UpTo(c(n));
    let cases = [
        (
            "自分の山札からグッズを1枚選び、手札に加える。そして山札を切る。",
            Effect::search_deck(
                CardFilter::Trainer(TrainerKind::Item),
                exactly(1),
                Destination::Hand,
                Var(0),
            ),
        ),
        (
            "自分の山札から好きなカードを2枚まで選び、手札に加える。そして山札を切る。",
            Effect::search_deck(CardFilter::Any, up_to(2), Destination::Hand, Var(0)),
        ),
        (
            "自分の山札から2進化ポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。",
            Effect::search_deck_revealed(
                CardFilter::PokemonOfStage(Stage::Stage2),
                exactly(1),
                Destination::Hand,
                Var(0),
            ),
        ),
        (
            "自分の山札から水ポケモンを2枚まで選び、相手に見せて、手札に加える。そして山札を切る。",
            Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Water),
                up_to(2),
                Destination::Hand,
                Var(0),
            ),
        ),
        (
            "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。",
            Effect::search_deck(
                CardFilter::BasicPokemon,
                exactly(1),
                Destination::Bench,
                Var(0),
            ),
        ),
        (
            "自分の山札からたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。",
            Effect::search_deck(
                CardFilter::BasicPokemon,
                up_to(2),
                Destination::Bench,
                Var(0),
            ),
        ),
    ];
    for (text, expected) in cases {
        assert_eq!(def(text, None), only_effects(expected), "{text}");
    }
    // ベンチに出せるのはポケモンだけ
    for cards in [
        "好きなカード",
        "基本エネルギー",
        "ポケモンまたは基本エネルギー",
    ] {
        let text = format!("自分の山札から{cards}を1枚選び、ベンチに出す。そして山札を切る。");
        assert!(is_unsupported(&rejected(&text)), "{text}");
    }
}

#[test]
fn attaching_energy() {
    let from = |zone| CardSource::Zone { player: YOU, zone };
    let water = CardFilter::BasicEnergyOf(EnergyType::Lightning);
    let to_this = |zone, filter, selection| {
        Effect::seq([
            Effect::ChooseCards {
                chooser: YOU,
                from: from(zone),
                filter,
                selection,
                store: Var(0),
            },
            Effect::AttachEnergy {
                cards: Var(0),
                to: Target::This,
            },
        ])
    };
    let shuffle = Effect::ShuffleDeck { player: YOU };
    assert_eq!(
        def(
            "自分の山札から「基本雷エネルギー」を2枚選び、このポケモンにつける。そして山札を切る。",
            None
        ),
        only_effects(Effect::seq([
            to_this(CardZone::Deck, water.clone(), Selection::Exactly(c(2))),
            shuffle.clone(),
        ]))
    );
    assert_eq!(
        def(
            "自分の山札から基本エネルギーを2枚まで選び、このポケモンにつける。そして山札を切る。",
            None
        ),
        only_effects(Effect::seq([
            to_this(
                CardZone::Deck,
                CardFilter::BasicEnergy,
                Selection::UpTo(c(2))
            ),
            shuffle,
        ]))
    );
    assert_eq!(
        def(
            "自分のトラッシュから基本エネルギーを1枚選び、このポケモンにつける。",
            None
        ),
        only_effects(to_this(
            CardZone::Discard,
            CardFilter::BasicEnergy,
            Selection::Exactly(c(1))
        ))
    );
    let freely = |zone, to| {
        Effect::when(
            Cond::has_pokemon(to, PokemonFilter::Any),
            Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: from(zone),
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::UpTo(c(2)),
                    store: Var(0),
                },
                Effect::attach_freely(Var(0), to, Var(1), Var(2)),
            ]),
        )
    };
    assert_eq!(
        def(
            "自分の山札から基本エネルギーを2枚まで選び、自分のポケモンに好きなようにつける。そして山札を切る。",
            None
        ),
        only_effects(phrases::attach_then_shuffle(freely(
            CardZone::Deck,
            PokemonGroup::Field(YOU)
        )))
    );
    assert_eq!(
        def(
            "自分のトラッシュから基本エネルギーを2枚まで選び、ベンチポケモンに好きなようにつける。",
            None
        ),
        only_effects(freely(CardZone::Discard, PokemonGroup::Bench(YOU)))
    );
    assert_eq!(
        def(
            "自分のトラッシュから基本エネルギーを2枚まで選び、自分のポケモンに好きなようにつける。",
            None
        ),
        only_effects(freely(CardZone::Discard, PokemonGroup::Field(YOU)))
    );
    // つけられるのはエネルギーだけ
    assert!(is_unsupported(&rejected(
        "自分のトラッシュからグッズを1枚選び、このポケモンにつける。"
    )));
}

#[test]
fn taking_from_discard() {
    // トラッシュは誰にも見えるので、「相手に見せて」も同じ部品
    for (text, selection) in [
        (
            "自分のトラッシュからポケモンを1枚選び、手札に加える。",
            Selection::Exactly(c(1)),
        ),
        (
            "自分のトラッシュからポケモンを2枚まで選び、手札に加える。",
            Selection::UpTo(c(2)),
        ),
        (
            "自分のトラッシュからポケモンを1枚選び、相手に見せて、手札に加える。",
            Selection::Exactly(c(1)),
        ),
        (
            "自分のトラッシュからポケモンを2枚まで選び、相手に見せて、手札に加える。",
            Selection::UpTo(c(2)),
        ),
    ] {
        assert_eq!(
            def(text, None),
            only_effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Pokemon,
                selection,
                Destination::Hand,
                Var(0)
            )),
            "{text}"
        );
    }
}

#[test]
fn energy_removal() {
    assert_eq!(
        def(
            "相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。",
            None
        ),
        only_effects(Effect::discard_energy(
            Target::Active(OPP),
            Selection::Units(c(1)),
            Var(0)
        ))
    );
    assert_eq!(
        def(
            "このポケモンについているエネルギーを、すべてトラッシュする。",
            None
        ),
        only_effects(Effect::seq([
            Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::Any,
                store: Var(0),
            },
            Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard
            },
        ]))
    );
    assert_eq!(
        def(
            "このポケモンについているエネルギーを1個選び、手札にもどす。",
            None
        ),
        only_effects(Effect::seq([
            Effect::ChooseCards {
                chooser: YOU,
                from: CardSource::Attached(Target::This),
                filter: CardFilter::Any,
                selection: Selection::Units(c(1)),
                store: Var(0),
            },
            Effect::MoveCards {
                cards: Var(0),
                to: Destination::Hand
            },
        ]))
    );
    assert!(is_unsupported(&rejected(
        "相手のポケモン全員についているエネルギーを1個選び、トラッシュする。"
    )));
}

#[test]
fn switching_and_returning() {
    assert_eq!(
        def("このポケモンをベンチポケモンと入れ替える。", None),
        only_effects(Effect::switch_own_active(Var(0)))
    );
    assert_eq!(
        def(
            "相手のバトルポケモンをベンチポケモンと入れ替える。［バトル場に出すポケモンは相手が選ぶ。］",
            None
        ),
        only_effects(Effect::switch_opponent_active(Var(0)))
    );
    assert_eq!(
        def(
            "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
            None
        ),
        only_effects(Effect::gust_opponent(Var(0)))
    );
    assert!(is_unsupported(&rejected(
        "相手のベンチポケモンを2匹選び、バトルポケモンと入れ替える。"
    )));
    assert_eq!(
        def(
            "このポケモンと、ついているすべてのカードを、手札にもどす。",
            None
        ),
        only_effects(Effect::seq([
            Effect::CollectPokemon {
                target: Target::This,
                store: Var(0)
            },
            Effect::MoveCards {
                cards: Var(0),
                to: Destination::Hand
            },
        ]))
    );
}

// --- 条件の句 ---

#[test]
fn conditions_become_bonus_amounts() {
    let dc = |t| Expr::DamageCounters(t);
    let hand = |player| Expr::CardsIn {
        player,
        zone: CardZone::Hand,
    };
    let ge1 = |e| Cond::Compare(e, Cmp::Ge, c(1));
    let le = |e, n| Cond::Compare(e, Cmp::Le, c(n));
    let cases = [
        (
            "相手のバトルポケモンにダメカンがのっている",
            ge1(dc(Target::Active(OPP))),
        ),
        (
            "このポケモンにダメカンがのっていない",
            Cond::Not(Box::new(ge1(dc(Target::This)))),
        ),
        (
            "自分のベンチポケモンにダメカンがのっている",
            ge1(dc(Target::Bench(YOU))),
        ),
        (
            "このポケモンに水エネルギーがついている",
            ge1(Expr::EnergiesOf(Target::This, EnergyType::Water)),
        ),
        (
            "相手のサイドの残り枚数が2枚以下",
            le(Expr::PrizesRemaining(OPP), 2),
        ),
        (
            "自分のサイドの残り枚数が3枚以下",
            le(Expr::PrizesRemaining(YOU), 3),
        ),
        (
            "自分のサイドの残り枚数が、相手のサイドの残り枚数より多い",
            Cond::Compare(
                Expr::PrizesRemaining(YOU),
                Cmp::Gt,
                Expr::PrizesRemaining(OPP),
            ),
        ),
        ("相手の手札が3枚以下", le(hand(OPP), 3)),
        (
            "自分の手札と相手の手札が同じ枚数",
            Cond::Compare(hand(YOU), Cmp::Eq, hand(OPP)),
        ),
        (
            "自分のベンチポケモンが1匹以下",
            le(Expr::PokemonCount(Target::Bench(YOU)), 1),
        ),
    ];
    for (condition, cond) in cases {
        let text = format!("{condition}なら、30ダメージ追加。");
        let amount = Expr::Mul(b(indicator(&cond)), b(c(30)));
        assert_eq!(
            def(&text, plus(10)).damage,
            [opp_active(Expr::Add(b(c(10)), b(amount)))],
            "{text}"
        );
        // 効果にもつけられる。ワザ自身のダメージで変わるダメカンの条件は、判定の時点が決まらない。
        let text = format!("{condition}なら、自分の山札を1枚引く。");
        if condition.contains("ダメカン") {
            assert!(matches!(rejected(&text), Rejection::Rule { .. }), "{text}");
            continue;
        }
        assert_eq!(
            def(&text, None),
            only_effects(Effect::when(
                cond,
                Effect::Draw {
                    player: YOU,
                    count: c(1)
                }
            )),
            "{text}"
        );
    }
    // 選ぶポケモンには条件を付けられない
    assert!(is_unsupported(&rejected(
        "相手のポケモン1匹にダメカンがのっているなら、30ダメージ追加。"
    )));
}

/// 0 以上で、引き算が 0 で止まる式の値（Expr の決まり）。
fn eval(e: &Expr) -> u16 {
    match e {
        Expr::Const(n) => *n,
        Expr::Add(a, b) => eval(a).saturating_add(eval(b)),
        Expr::Sub(a, b) => eval(a).saturating_sub(eval(b)),
        Expr::Mul(a, b) => eval(a).saturating_mul(eval(b)),
        Expr::Min(a, b) => eval(a).min(eval(b)),
        other @ (Expr::Heads(_)
        | Expr::Tails(_)
        | Expr::Count(_)
        | Expr::CountOf(..)
        | Expr::TypesOf(_)
        | Expr::EnergiesAmong(..)
        | Expr::CardsIn { .. }
        | Expr::CardsMatching { .. }
        | Expr::SelectableCards { .. }
        | Expr::RetreatCost(_)
        | Expr::TypesOn(_)
        | Expr::RemainingCounters(_)
        | Expr::DamageDealt
        | Expr::CountersReceived
        | Expr::AttackDamageTaken(_)
        | Expr::TimesPicked { .. }
        | Expr::Holds(_)
        | Expr::PokemonCount(_)
        | Expr::PokemonMatching { .. }
        | Expr::BenchRoom(_)
        | Expr::PrizesRemaining(_)
        | Expr::FaceDownPrizes(_)
        | Expr::PrizesTakenLastTurn(_)
        | Expr::DamageCounters(_)
        | Expr::Energies(_)
        | Expr::EnergiesOf(..)
        | Expr::EnergiesOfEither(..)
        | Expr::EnergiesOverCostOf(_)
        | Expr::PrintedHpOf(_)) => panic!("数えない式：{other:?}"),
    }
}

#[test]
fn indicator_is_one_exactly_when_the_condition_holds() {
    for x in 0..5 {
        for y in 0..5 {
            for (cmp, holds) in [
                (Cmp::Eq, x == y),
                (Cmp::Ne, x != y),
                (Cmp::Lt, x < y),
                (Cmp::Le, x <= y),
                (Cmp::Gt, x > y),
                (Cmp::Ge, x >= y),
            ] {
                let cond = Cond::Compare(c(x), cmp, c(y));
                assert_eq!(eval(&indicator(&cond)), u16::from(holds), "{x} {cmp:?} {y}");
                let not = Cond::Not(Box::new(cond));
                assert_eq!(eval(&indicator(&not)), u16::from(!holds));
            }
        }
    }
    // 数を比べる形でない条件は、条件の式にする
    let moved = Cond::MovedFromBench(Target::This);
    assert_eq!(indicator(&moved), Expr::Holds(Box::new(moved)));
}

// --- つなぎの規則 ---

#[test]
fn full_stop_runs_in_order() {
    assert_eq!(
        def(
            "相手のバトルポケモンをマヒにする。自分の山札を1枚引く。",
            None
        ),
        only_effects(Effect::seq([
            Effect::apply_condition(Target::Active(OPP), SpecialCondition::Paralyzed),
            Effect::Draw {
                player: YOU,
                count: c(1)
            },
        ]))
    );
}

#[test]
fn then_runs_after_the_previous_effect() {
    assert_eq!(
        def(
            "自分の手札をすべて山札にもどして切る。その後、山札を3枚引く。",
            None
        ),
        only_effects(
            Effect::ShuffleHandIntoDeck { player: YOU }.and_then(Effect::Draw {
                player: YOU,
                count: c(3)
            })
        )
    );
    assert!(is_rule(&rejected("その後、山札を3枚引く。")));
    assert!(is_rule(&rejected(
        "このポケモンにも10ダメージ。その後、山札を3枚引く。"
    )));
    // コインの効果と、重ねた「その後」にはつなげない
    assert!(is_rule(&rejected(
        "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。その後、山札を3枚引く。"
    )));
    assert!(is_rule(&rejected(
        "自分の手札をすべて山札にもどして切る。その後、山札を3枚引く。その後、山札を1枚引く。"
    )));
}

#[test]
fn wish_is_optional() {
    assert_eq!(
        def(
            "のぞむなら、このポケモンをベンチポケモンと入れ替える。",
            None
        ),
        only_effects(Effect::Optional {
            chooser: YOU,
            effect: Box::new(Effect::switch_own_active(Var(0))),
        })
    );
}

#[test]
fn before_damage_goes_to_stage_3() {
    assert_eq!(
        def(
            "ダメージを与える前に、相手のバトルポケモンをマヒにする。",
            plain(30)
        ),
        AttackDef {
            before_damage: Some(Effect::apply_condition(
                Target::Active(OPP),
                SpecialCondition::Paralyzed
            )),
            damage: vec![opp_active(c(30))],
            ..AttackDef::default()
        }
    );
}

#[test]
fn coin_heads_conditions_an_effect() {
    assert_eq!(
        def(
            "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。",
            plain(20)
        ),
        AttackDef {
            damage: vec![opp_active(c(20))],
            effects: Some(Effect::seq([
                Effect::FlipCoins {
                    player: YOU,
                    flips: Flips::Times(c(1)),
                    store: Var(0)
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::apply_condition(Target::Active(OPP), SpecialCondition::Paralyzed)
                ),
            ])),
            ..AttackDef::default()
        }
    );
}

#[test]
fn coin_heads_adds_damage_before_damage() {
    assert_eq!(
        def("コインを1回投げオモテなら、20ダメージ追加。", plus(10)),
        AttackDef {
            before_damage: Some(Effect::FlipCoins {
                player: YOU,
                flips: Flips::Times(c(1)),
                store: Var(0)
            }),
            damage: vec![opp_active(Expr::Add(
                b(c(10)),
                b(Expr::Mul(b(Expr::Heads(Var(0))), b(c(20))))
            ))],
            ..AttackDef::default()
        }
    );
}

#[test]
fn coin_tails_fails_and_the_same_coin_is_reused() {
    let tails = Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, c(1));
    let protect = continuous(
        Target::This,
        ContinuousEffect::NoAttackDamage(DamageCondition::Always),
        Duration::OpponentsNextTurn,
    );
    assert_eq!(
        def(
            "コインを1回投げウラなら、このワザは失敗。オモテなら、次の相手の番、このポケモンはワザのダメージを受けない。",
            plain(30)
        ),
        AttackDef {
            before_damage: Some(Effect::seq([
                Effect::FlipCoins {
                    player: YOU,
                    flips: Flips::Times(c(1)),
                    store: Var(0)
                },
                Effect::when(tails, Effect::FailAttack),
            ])),
            damage: vec![opp_active(c(30))],
            effects: Some(Effect::when(Cond::heads(Var(0)), protect)),
            ..AttackDef::default()
        }
    );
    assert!(is_rule(&rejected(
        "オモテなら、相手のバトルポケモンをマヒにする。"
    )));
    // 段階 5 で投げたコインでは、ダメージを決められない
    assert!(is_rule(&rejected_with(
        "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。ウラなら、20ダメージ追加。",
        plus(10)
    )));
}

#[test]
fn conditions_fail_the_attack_before_damage() {
    assert_eq!(
        def(
            "この番に、このポケモンがベンチからバトル場に出ていたなら、このワザは失敗。",
            plain(30)
        )
        .before_damage,
        Some(Effect::when(
            Cond::MovedFromBench(Target::This),
            Effect::FailAttack
        ))
    );
    assert!(is_rule(&rejected_with("このワザは失敗。", plain(30))));
    assert!(is_rule(&rejected_with("30ダメージ追加。", plus(10))));
    // ダメージの量を決める部品には条件を付けられない
    assert!(is_rule(&rejected_with(
        "コインを1回投げウラなら、自分のベンチポケモンの数×30ダメージ追加。",
        plus(30)
    )));
}

#[test]
fn shuffle_follows_deck_search() {
    let text = "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。";
    let steps = try_assemble(text).unwrap().steps;
    assert_eq!(steps[1].rules, [Rule::Shuffle]);
    assert!(is_rule(&rejected(
        "自分の山札からたねポケモンを1枚選び、ベンチに出す。"
    )));
    assert!(is_rule(&rejected(
        "自分の山札を2枚引く。そして山札を切る。"
    )));
}

#[test]
fn notes_attach_to_the_previous_phrase() {
    let bracketed = def(
        "相手のベンチポケモン1匹にも、20ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        plain(30),
    );
    let unbracketed = def(
        "相手のベンチポケモン1匹にも、20ダメージ。ベンチは弱点・抵抗力を計算しない。",
        plain(30),
    );
    assert_eq!(bracketed, unbracketed);
    assert_eq!(
        bracketed,
        def("相手のベンチポケモン1匹にも、20ダメージ。", plain(30))
    );
    // 注記を付けられない句と、なければならない注記の無い句
    assert!(is_rule(&rejected(
        "自分の山札を2枚引く。［ベンチは弱点・抵抗力を計算しない。］"
    )));
    assert!(is_rule(&rejected(
        "相手のバトルポケモンをベンチポケモンと入れ替える。"
    )));
}

#[test]
fn damage_written_after_an_effect_is_not_assembled() {
    assert!(is_rule(&rejected_with(
        "相手のバトルポケモンをマヒにする。このポケモンにも10ダメージ。",
        plain(30)
    )));
}

#[test]
fn texts_that_do_not_match_completely_are_rejected() {
    assert_eq!(rejected("自分の山札を2枚引く"), Rejection::Malformed);
    assert_eq!(
        rejected("自分の山札を2枚引く。自分の手札を見る。"),
        Rejection::NoPhrase("自分の手札を見る。".to_owned())
    );
    // 一部だけ当てはまる文は採用しない
    assert_eq!(
        rejected("自分の山札を2枚引いて、相手に見せる。"),
        Rejection::NoPhrase("自分の山札を2枚引いて、相手に見せる。".to_owned())
    );
    assert_eq!(
        rejected("場に相手のスタジアムが出ているなら、30ダメージ追加。"),
        Rejection::NoPhrase("場に相手のスタジアムが出ているなら、".to_owned())
    );
}

#[test]
fn group_conditions_and_group_counters_are_not_assembled() {
    // 「全員に〜なら」を「どれかに」と読まない。全員を見る条件は、自分のベンチだけ
    assert!(is_unsupported(&rejected_with(
        "相手のベンチポケモン全員にダメカンがのっているなら、120ダメージ追加。",
        plus(10)
    )));
    // 「それぞれ」が無いと、全員にのせる数が決まらない
    assert!(is_unsupported(&rejected(
        "相手のベンチポケモン全員に、ダメカンを2個のせる。"
    )));
}

#[test]
fn same_coin_refers_only_to_the_previous_sentence() {
    assert!(is_rule(&rejected(
        "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。自分の山札を1枚引く。ウラなら、このポケモンをねむりにする。"
    )));
}

#[test]
fn stage_3_parts_written_after_an_effect_are_not_assembled() {
    assert!(is_rule(&rejected_with(
        "自分の山札を1枚引く。コインを1回投げウラなら、このワザは失敗。",
        plain(30)
    )));
    assert!(is_rule(&rejected_with(
        "相手のバトルポケモンをマヒにする。このポケモンにダメカンがのっているなら、30ダメージ追加。",
        plus(10)
    )));
}

/// コミットした登録が、今の句の型とつなぎの規則で組み立てた結果と同じであること。効果文ごとの
/// `#[effect_test]` の代わりに、生成した登録を句の型ごとのテストに結び付ける（10.4）。
#[test]
fn committed_registrations_match_the_phrases() {
    let assembler = assembler();
    let attacks = attack_names();
    // 「」に書かれる、カードの名前でない言葉。BW 期の効果文は、トレーナーズの種類にも「」を付ける
    let kinds = ["サポート", "グッズ", "TAGTEAM"];
    let any_card = |name: &str| (!kinds.contains(&name)).then_some(FLAMIGO);
    let mut count = 0;
    let mut wholes = Vec::new();
    for registered in generated_attacks() {
        count += 1;
        let key = registered.key();
        // 名前は、2 つ目のワザの名前にして、並び順が名前から引かれることも確かめる。カードの名前と
        // しても引けるようにする
        let text = more::attack_text(key);
        let card = CardContext {
            card_of: &any_card,
            attacks: &attacks,
        };
        let expected = assembler
            .attack(&text, card)
            .unwrap_or_else(|e| panic!("{key}: {e}"));
        let mut params = match Template::parse(&normalize(key)).unwrap() {
            Some(template) => template.matches(&text).unwrap(),
            None => Params::default(),
        };
        params.locate(any_card, ATTACKS);
        assert_eq!(
            &registered.build(&params).unwrap(),
            expected.parts(),
            "{key}: 型と生成した登録が違う。generate で生成し直す"
        );
        wholes.extend(whole_of(&expected.steps).map(|whole| (whole, key)));
    }
    assert!(count > 0);
    let types = whole::ATTACKS
        .iter()
        .chain(whole::decks::ATTACKS)
        .chain(whole::shown::ATTACKS)
        .chain(whole::sv::ATTACKS)
        .chain(whole::older::ATTACKS)
        .chain(whole::sun_moon::ATTACKS)
        .chain(whole::prizes::ATTACKS)
        .chain(whole::evolving::ATTACKS)
        .chain(whole::sun_moon_rest::ATTACKS)
        .chain(whole::promo::ATTACKS)
        .chain(whole::obsidian::ATTACKS)
        .chain(whole::violet::ATTACKS)
        .chain(whole::reprints::ATTACKS)
        .chain(whole::vstar::ATTACKS)
        .chain(whole::sword_shield::ATTACKS)
        .chain(whole::sword_shield::small::ATTACKS)
        .chain(whole::pool_attacks::ATTACKS)
        .chain(whole::bw_xy_rest::ATTACKS);
    let types = types.map(|whole| whole.key);
    assert_wholes_are_listed(TextKind::Attack, types, &wholes);
}

/// 効果文の全体の型で読んだなら、その鍵。
fn whole_of(steps: &[Step]) -> Option<&'static str> {
    let mut phrases = steps.iter().filter_map(|step| step.phrase.as_ref());
    let whole = phrases.find(|phrase| phrase.scope == Scope::Whole)?;
    Some(whole.key)
}

/// `generated/wholes.rs` の一覧が、`kind` の全体の型 `types` と、それで読んだ登録の鍵 `used` に合うこと。
/// `ptcg-cards` は、一覧で型ごとの対戦のテストの有無を確かめる。
fn assert_wholes_are_listed(
    kind: TextKind,
    types: impl Iterator<Item = &'static str>,
    used: &[(&'static str, &'static str)],
) {
    let mut wholes: BTreeMap<&str, BTreeSet<&str>> =
        types.map(|whole| (whole, BTreeSet::new())).collect();
    for (whole, key) in used {
        wholes.entry(whole).or_default().insert(key);
    }
    for (whole, keys) in &wholes {
        assert!(
            !keys.is_empty(),
            "登録の無い全体の型。文が基本データに無いか、generate で生成し直していない：{whole}"
        );
    }
    let listed: BTreeMap<&str, BTreeSet<&str>> = generated_wholes()
        .iter()
        .filter(|(listed, _, _)| *listed == kind)
        .map(|(_, whole, keys)| (*whole, keys.iter().copied().collect()))
        .collect();
    assert_eq!(
        listed, wholes,
        "generated/wholes.rs が今の全体の型と違う。generate で生成し直す"
    );
}

/// すべての句の型の部品を、コードにできること。
#[test]
fn every_phrase_can_be_written_as_code() {
    let attacks = attack_names();
    for (text, _) in examples() {
        let assembly = try_assemble(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        let names: Vec<String> = assembly
            .steps
            .iter()
            .flat_map(|step| step.card_names().map(str::to_owned))
            .collect();
        let cards: Vec<_> = names.iter().map(|name| card_of(name)).collect();
        Writer::new(&names, &cards, &attacks)
            .attack_text(assembly.parts())
            .unwrap_or_else(|e| panic!("{text}: {e}"));
    }
}

/// 効果文の全体の型は、文ごとには読めない。
#[test]
fn shown_energy_is_counted_then_shuffled_back() {
    let text = "自分のトラッシュにある「基本水エネルギー」をすべて相手に見せ、その枚数×20ダメージ。その後、見せたエネルギーを山札にもどして切る。";
    let assembly = try_assemble(text).unwrap();
    assert_eq!(
        assembly.steps[0].phrase.as_ref().unwrap().scope,
        Scope::Whole
    );
    assert_eq!(
        assembly.into_def(times(20)).unwrap(),
        AttackDef {
            before_damage: Some(Effect::CollectCards {
                from: CardSource::Zone {
                    player: YOU,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                store: Var(0),
            }),
            damage: vec![opp_active(Expr::Mul(b(c(20)), b(Expr::Count(Var(0)))))],
            effects: Some(
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck { player: YOU })
            ),
            ..AttackDef::default()
        }
    );
}

/// 効果の木で表せない処理は、番号で指す。
#[test]
fn custom_effects_are_written_by_id() {
    let mut writer = Writer::new(&[], &[], &[]);
    assert_eq!(
        writer
            .attack_text(&Effect::Custom(CustomId(7)).into())
            .unwrap(),
        "effects(Effect::Custom(CustomId(7)))"
    );
    assert!(writer.into_uses().engine.contains("CustomId"));
}

/// 古い言い回しの効果文は、今の言い回しの効果文と同じ定義になる。
#[test]
fn old_wordings_are_read_as_current_ones() {
    for (old, current) in [
        (
            "自分の山札にある炎ポケモンを2枚まで、相手に見せてから、手札に加える。そして山札を切る。",
            "自分の山札から炎ポケモンを2枚まで選び、相手に見せて、手札に加える。そして山札を切る。",
        ),
        (
            "自分の山札を上から5枚見る。その中からポケモンを1枚選び、相手に見せてから、手札に加える。残りのカードは山札にもどし、山札を切る。",
            "自分の山札を上から5枚見て、その中からポケモンを1枚選び、相手に見せて、手札に加える。残りのカードは山札にもどして切る。",
        ),
        (
            "自分の手札を2枚選び、トラッシュする。",
            "自分の手札を2枚トラッシュする。",
        ),
    ] {
        assert_eq!(def(old, None), def(current, None), "{old}");
    }
}

/// スカーレット＆バイオレットより前のカードの、ダメージカウンターや控えポケモンという言い回し（#273）。
#[test]
fn wordings_of_reprinted_cards_are_read_as_current_ones() {
    for (old, current, damage) in [
        (
            "コインを投げて「うら」なら、自分にも10ダメージ。",
            "コインを1回投げウラなら、このポケモンにも10ダメージ。",
            plain(30),
        ),
        (
            "自分の場にいるポケモンの数ぶんコインを投げ、「おもて」の数×20のダメージ。",
            "自分の場のポケモンの数ぶんコインを投げ、オモテの数×20ダメージ。",
            times(20),
        ),
        (
            "お互いの場にいるポケモン全員から、それぞれダメージカウンターを1つずつ、とりのぞく。",
            "おたがいのポケモン全員のHPを、それぞれ「10」回復する。",
            None,
        ),
        (
            "相手のベンチポケモンを1匹選び、そのポケモンにも20ダメージ。［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
            "相手のベンチポケモン1匹にも、20ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
            plain(100),
        ),
    ] {
        assert_eq!(def(old, damage), def(current, damage), "{old}");
    }
}

/// GX ワザの注記は、本文と分けて読む。VSTAR パワーとは別に数える。
#[test]
fn the_gx_note_limits_the_attack_to_once_per_game() {
    const NOTE: &str = "［対戦中、自分はGXワザを1回しか使えない。］";
    for (body, current, damage) in [
        (
            "自分のベンチポケモン2匹のHPを、すべて回復する。",
            "自分のベンチポケモンを2匹選び、HPをすべて回復する。",
            None,
        ),
        (
            "自分のサイドの枚数×40ダメージ。",
            "自分のサイドの枚数×40ダメージ。",
            times(40),
        ),
    ] {
        let limited = def(&format!("{body}{NOTE}"), damage);
        assert!(limited.gx_attack && !limited.vstar_power);
        let mut expected = def(current, damage);
        expected.gx_attack = true;
        assert_eq!(limited, expected, "{body}");
    }
    assert!(def(NOTE, plain(150)).gx_attack);
}
