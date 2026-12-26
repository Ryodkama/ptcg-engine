//! ほかのポケモンのワザを使う、2 回続けて使う、場の出入りで使える特性の句のテスト（#215）。

use ptcg_engine::{
    AttackLender, AttackSource, CardTag, Declared, DeclaredWhen, FieldFilter, MovedPokemon,
    Passive, PassiveCondition, Position,
};

use super::usage::ability;
use super::*;

const PLUS: Option<Damage> = Some(Damage {
    base: 50,
    mark: Some(DamageMark::Plus),
});

/// ワザの句の型と条件の句の型の例。
pub(super) const EXAMPLES: &[(&str, Option<Damage>)] = &[
    (
        "相手のバトルポケモンが持っているワザを1つ選び、このワザとして使う。",
        None,
    ),
    (
        "コインを1回投げオモテなら、相手のバトルポケモンが持つワザを1つ選び、このワザとして使う。",
        None,
    ),
    (
        "相手のバトル場の「メガシンカex」が持つワザを1つ選び、このワザとして使う。",
        None,
    ),
    (
        "コインを1回投げオモテなら、相手の場のポケモンが持っているワザを1つ選び、このワザとして使う。",
        None,
    ),
    (
        "自分の手札が1枚もないなら、相手の場のポケモンが持つワザを1つ選び、このワザとして使う。",
        None,
    ),
    (
        "自分のベンチの「Nのポケモン」が持つワザを1つ選び、このワザとして使う。",
        None,
    ),
    (LET_CHOOSE, None),
    (FROM_THEIR_DECK, None),
    (FROM_OWN_DECK, None),
    ("自分の手札が1枚もないなら、160ダメージ追加。", PLUS),
];

const LET_CHOOSE: &str =
    "相手は相手自身の場のポケモンが持っているワザを1つ選ぶ。選ばれたワザをこのワザとして使う。";
const FROM_THEIR_DECK: &str = "相手の山札を上から10枚オモテにする。のぞむなら、その中にあるポケモンが持つワザを1つ選び、このワザとして使う。オモテにしたカードは山札にもどして切る。";
const FROM_OWN_DECK: &str = "自分の山札を上から1枚トラッシュし、そのカードがポケモン（「ルールを持つポケモン」をのぞく）なら、そのポケモンが持っているワザを1つ選び、このワザとして使う。";

fn choose(chooser: PlayerSpec, from: AttackSource, optional: bool, store: Var) -> Effect {
    Effect::ChooseAttack {
        chooser,
        from,
        optional,
        store,
    }
}

fn copy(from: PokemonGroup, filter: PokemonFilter) -> Effect {
    Effect::seq([
        choose(YOU, AttackSource::Pokemon(from, filter), false, Var(0)),
        Effect::UseAttack(Var(0)),
    ])
}

/// どのポケモンのワザを選ぶか。
#[test]
fn an_attack_of_another_pokemon_becomes_this_attack() {
    let owner = ptcg_cards::owner_id("N").unwrap();
    for (from, group, filter) in [
        (
            "相手のバトルポケモンが持っている",
            PokemonGroup::Active(OPP),
            PokemonFilter::Any,
        ),
        (
            "相手のバトルポケモンが持つ",
            PokemonGroup::Active(OPP),
            PokemonFilter::Any,
        ),
        (
            "相手のバトル場の「テラスタル」のポケモンが持つ",
            PokemonGroup::Active(OPP),
            PokemonFilter::WithTag(CardTag::Terastal),
        ),
        (
            "相手の場のポケモンが持つ",
            PokemonGroup::Field(OPP),
            PokemonFilter::Any,
        ),
        (
            "自分のベンチの「Nのポケモン」が持つ",
            PokemonGroup::Bench(YOU),
            PokemonFilter::WithTag(CardTag::OwnedBy(owner)),
        ),
    ] {
        let text = format!("{from}ワザを1つ選び、このワザとして使う。");
        assert_eq!(
            def(&text, None),
            only_effects(copy(group, filter)),
            "{text}"
        );
    }
    let field = AttackSource::Pokemon(PokemonGroup::Field(OPP), PokemonFilter::Any);
    let expected = Effect::seq([choose(OPP, field, false, Var(0)), Effect::UseAttack(Var(0))]);
    assert_eq!(def(LET_CHOOSE, None), only_effects(expected));
}

/// オモテにしたカードを山札にもどして切ってから、選んだワザを使う（公式 Q&A のロケット団のペルシアンex
/// 「こうまんしれい」）。
#[test]
fn an_attack_can_come_from_a_deck() {
    let theirs = Effect::seq([
        Effect::LookAtDeckTop {
            player: OPP,
            count: c(10),
            store: Var(0),
        },
        Effect::Reveal { cards: Var(0) },
        choose(
            YOU,
            AttackSource::Cards(Var(0), CardFilter::Pokemon),
            true,
            Var(1),
        ),
        Effect::ShuffleDeck { player: OPP },
        Effect::UseAttack(Var(1)),
    ]);
    assert_eq!(def(FROM_THEIR_DECK, None), only_effects(theirs));
    let without_rule = CardFilter::AllOf(vec![
        CardFilter::Pokemon,
        CardFilter::Not(Box::new(CardFilter::WithTag(CardTag::RuleBox))),
    ]);
    let own = Effect::seq([
        Effect::DiscardDeckTop {
            player: YOU,
            count: c(1),
            store: Var(0),
        },
        choose(
            YOU,
            AttackSource::Cards(Var(0), without_rule),
            false,
            Var(1),
        ),
        Effect::UseAttack(Var(1)),
    ]);
    assert_eq!(def(FROM_OWN_DECK, None), only_effects(own));
}

/// 使えるワザが増える特性と、2 回続けて使える特性。注記で部品は変わらない。
#[test]
fn more_attacks_can_be_used() {
    use ContinuousEffect as E;
    let this = |effect| Passive::new(Recipients::This, effect);
    let own = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any));
    let note = "（1回目のワザで相手のバトルポケモンがきぜつしたなら、次のバトルポケモンが出たあと、2回目のワザを使う。）";
    for (text, passive) in [
        (
            "このポケモンがいるかぎり、自分の進化しているポケモン全員は、進化前に持っていたワザを、すべて使える。［ワザを使うためのエネルギーは必要。］".to_owned(),
            Passive::new(own, E::UseAttacksOf(AttackLender::EvolvedFrom)),
        ),
        (
            "このポケモンは、自分のベンチポケモンが持つワザを、すべて使える。［ワザを使うためのエネルギーは必要。］".to_owned(),
            this(E::UseAttacksOf(AttackLender::OwnBench)),
        ),
        (
            format!("このポケモンは、ワザを2回連続で使える。{note}"),
            this(E::AttackTwice { own_only: false }),
        ),
        (
            format!("場に「ルナトーン」が出ているなら、このポケモンは、持っているワザを2回連続で使える。{note}"),
            this(E::AttackTwice { own_only: true })
                .only_while(PassiveCondition::StadiumInPlay(LUNATONE)),
        ),
    ] {
        assert_eq!(ability(&text).passives, [passive], "{text}");
    }
}

/// 出入りしたポケモンと、つけ替えるエネルギーの元。このポケモンについているエネルギーは選べない。
#[test]
fn abilities_can_be_used_after_a_move() {
    let entered = |pokemon| DeclaredWhen::MovedToActive(pokemon);
    let move_energies = |from, filter, to| {
        Effect::seq([
            Effect::ChooseCards {
                chooser: YOU,
                from: CardSource::Attached(from),
                filter,
                selection: Selection::AnyNumber,
                store: Var(0),
            },
            Effect::AttachEnergy { cards: Var(0), to },
        ])
    };
    let fire = CardFilter::EnergyOf(EnergyType::Fire);
    for (text, when, effect) in [
        (
            "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。自分の場のポケモンについている炎エネルギーを好きなだけ選び、このポケモンにつけ替える。",
            entered(MovedPokemon::This),
            move_energies(Target::FieldExceptThis(YOU), fire, Target::This),
        ),
        (
            "自分の番に、自分の「ルナトーン」がベンチからバトル場に出たとき、1回使える。自分のベンチポケモンについているエネルギーを好きなだけ選び、バトルポケモンにつけ替える。",
            entered(MovedPokemon::OwnNamed(LUNATONE)),
            move_energies(Target::Bench(YOU), CardFilter::Any, Target::Active(YOU)),
        ),
        (
            "自分の番に、このポケモンがバトル場からベンチにもどったとき、1回使える。自分の山札から「ルナトーン」を1枚選び、このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたなら、このカードは山札にもどす。そして山札を切る。",
            DeclaredWhen::MovedToBench,
            Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: phrases::zone(YOU, CardZone::Deck),
                    filter: CardFilter::SameName(LUNATONE),
                    selection: Selection::Exactly(c(1)),
                    store: Var(0),
                },
                Effect::ReplaceCard {
                    card: Var(0),
                    pokemon: Target::This,
                },
                Effect::ShuffleDeck { player: YOU },
            ]),
        ),
    ] {
        let expected = Declared::new(when, effect);
        assert_eq!(ability(text).declared, Some(expected), "{text}");
    }
    let only =
        "このカードは、「ルナトーン」の特性「マイティチェンジ」の効果によってしか場に出せない。";
    assert!(ability(only).enters_only_by_replacing);
}
