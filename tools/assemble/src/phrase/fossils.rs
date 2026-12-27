//! 化石とその進化ポケモン、ワザが書かれている「ポケモンのどうぐ」の句の型（#227）。

use ptcg_engine::{
    AttackerKind, Cond, ContinuousEffect, DamageCondition, Destination, Effect, FieldFilter,
    Passive, PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup, PokemonTraits, Position,
    Recipients, Target, TrainerKind, Whose,
};

use super::passive::{PassivePhrase, this_on_bench};
use super::usage::attach_one_to_each;
use super::{
    BENCH_NOTE, BuildError, Follow, Phrase, Vars, choose_pokemon, effect, energy_filter,
    evolve_each, hit_chosen, only_one, own_deck, prizes_are, shuffled, up_to, usable,
    without_printed,
};
use crate::slot::traits;

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

fn field(whose: Whose, position: Position, effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::Field(FieldFilter::new(whose, position)), effect)
}

fn small(n: u16) -> Result<u8, BuildError> {
    u8::try_from(n).map_err(|_| BuildError::Unsupported("数が大きすぎる"))
}

/// 継続効果の句の型。
pub(crate) const PASSIVES: &[PassivePhrase] = &[
    PassivePhrase {
        key: "相手は手札からスタジアムを出せない。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Players(Whose::Opponent),
                ContinuousEffect::CannotPlay(TrainerKind::Stadium),
            )])
        },
    },
    PassivePhrase {
        key: "相手のバトルポケモンは、にげられない。",
        build: |_| {
            let stay = ContinuousEffect::Cannot(PokemonAction::Retreat);
            Ok(vec![field(Whose::Opponent, Position::Active, stay)])
        },
    },
    PassivePhrase {
        key: "相手のバトルポケモンの弱点は「×{n}」としてダメージ計算をする。",
        build: |p| {
            let times = ContinuousEffect::WeaknessTimes(p.n(0)?);
            Ok(vec![field(Whose::Opponent, Position::Active, times)])
        },
    },
    PassivePhrase {
        key: "このポケモンは、ベンチにいるかぎり、相手のポケモンからワザのダメージを受けない。",
        build: |_| {
            let block = ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon);
            Ok(vec![this_on_bench(block)])
        },
    },
    PassivePhrase {
        key: "このポケモンは、相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |_| {
            Ok(vec![this(ContinuousEffect::NoTrainerEffects(
                TrainerKind::Supporter,
            ))])
        },
    },
    PassivePhrase {
        key: "このポケモンは、相手のポケモンから特性の効果を受けない。",
        build: |_| Ok(vec![this(ContinuousEffect::NoOpponentsAbilityEffects)]),
    },
    PassivePhrase {
        key: "このポケモンは、特殊エネルギーがついている相手のポケモンから、ワザのダメージや効果を受けない。",
        build: |_| {
            let from = AttackerKind::WithSpecialEnergy;
            Ok(vec![
                this(ContinuousEffect::NoAttackDamageFromOpponents(from)),
                this(ContinuousEffect::NoAttackEffectsFromOpponents(from)),
            ])
        },
    },
    PassivePhrase {
        key: "自分のポケモン全員は、ついているエネルギーが{n}個以下の相手のポケモンからワザのダメージを受けない。",
        build: |p| {
            let from = AttackerKind::EnergiesAtMost(small(p.n(0)?)?);
            let block = ContinuousEffect::NoAttackDamageFromOpponents(from);
            Ok(vec![field(Whose::Own, Position::Any, block)])
        },
    },
    PassivePhrase {
        key: "自分のポケモンが使うワザの、相手のバトル場の進化ポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let more = ContinuousEffect::DamageToOpponentsActiveEvolved(p.params.signed(0)?);
            Ok(vec![field(Whose::Own, Position::Any, more)])
        },
    },
];

/// 「退化させる」に続く文。
const DEVOLVED_NOTE: &str = "はがしたカードは、相手の手札にもどす。";

fn devolve(target: Target, to: Destination) -> Effect {
    Effect::Devolve { target, to }
}

/// 相手の進化しているポケモン全員から、1 枚ずつはがす。
pub(crate) fn devolve_all(to: Destination, v: &mut Vars) -> Result<Effect, BuildError> {
    let evolved = v.fresh()?;
    Ok(Effect::seq([
        Effect::CollectPokemonMatching {
            from: PokemonGroup::Field(OPPONENT),
            filter: PokemonFilter::Evolved,
            store: evolved,
        },
        devolve(Target::Chosen(evolved), to),
    ]))
}

/// ワザの句の型。
pub(crate) const PHRASES: &[Phrase] = &[
    // 進化できる時期は問わない（公式 Q&A のワザマシン エヴォリューション）。
    Phrase {
        key: "自分のベンチポケモンを{n}匹まで選び、そのポケモンから進化するカードを、自分の山札から{n}枚ずつ選び、それぞれにのせて進化させる。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            let chosen = v.fresh()?;
            effect(shuffled(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: YOU,
                    from: PokemonGroup::Bench(YOU),
                    filter: PokemonFilter::Any,
                    selection: up_to(p.n(0)?),
                    store: chosen,
                },
                evolve_each(chosen, v)?,
            ])))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "ダメカンがのっている相手のポケモン{n}匹に、{n}ダメージ。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let (group, damaged) = (PokemonGroup::Field(OPPONENT), PokemonFilter::Damaged);
            without_printed(hit_chosen(group, damaged, 1, p.n(1)?, v))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手の進化しているバトルポケモンから、「進化カード」を{n}枚はがして退化させる。",
        build: |p, _| {
            only_one(p.n(0)?)?;
            effect(devolve(Target::Active(OPPONENT), Destination::Hand))
        },
        follow: Follow::RequiredNote(DEVOLVED_NOTE),
    },
    Phrase {
        key: "相手の進化しているポケモンを{n}匹選び、「進化カード」を{n}枚はがして退化させる。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            let chosen = v.fresh()?;
            let field = PokemonGroup::Field(OPPONENT);
            effect(Effect::seq([
                choose_pokemon(field, PokemonFilter::Evolved, p.n(0)?, chosen),
                devolve(Target::Chosen(chosen), Destination::Hand),
            ]))
        },
        follow: Follow::RequiredNote(DEVOLVED_NOTE),
    },
    Phrase {
        key: "相手の進化しているポケモン全員の上から、それぞれ「進化カード」を{n}枚ずつはがして退化させる。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            effect(devolve_all(Destination::Hand, v)?)
        },
        follow: Follow::RequiredNote(DEVOLVED_NOTE),
    },
    Phrase {
        key: "このワザは、相手のサイドの残り枚数が{n}枚のときにしか使えない。",
        build: |p, _| usable(prizes_are(p.n(0)?)),
        follow: Follow::Nothing,
    },
];

/// 「」の名前のカードを指す句の型。
pub(crate) const NAMED: &[Phrase] = &[Phrase {
    key: "「{card_name}」がついている自分のポケモン全員に、山札から{cards}を1枚ずつつける。",
    build: |p, v| {
        let group = PokemonGroup::Field(YOU);
        let holders = traits(PokemonTraits {
            tool: Some(p.params.card(0)?),
            ..PokemonTraits::default()
        });
        let attach = attach_one_to_each(own_deck(), energy_filter(p, 0)?, group, holders, v)?;
        effect(Effect::when(
            Cond::has_pokemon(group, holders),
            shuffled(attach),
        ))
    },
    follow: Follow::Shuffle,
}];
