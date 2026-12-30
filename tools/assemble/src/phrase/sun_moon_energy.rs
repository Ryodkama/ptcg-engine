//! サン＆ムーン期の特殊エネルギーの句の型（#344）。

use ptcg_engine::{
    CardTag, Effect, EnergyType, Expr, PlayerSpec, PokemonFilter, PokemonGroup, Provides,
    ProvidesWhen, Provision, SwitchReceiver, Target,
};

use super::energy::{EnergyParts, EnergyPhrase, every_type, units};
use super::{Bound, BuildError, Follow, Phrase, choose_pokemon, effect};

/// 並べたタイプのどれか `{n}` 個ぶん。
fn any_of(p: &Bound, types: [Option<EnergyType>; 4]) -> Result<EnergyParts, BuildError> {
    Ok(Provision::new(Provides::OfAnyType(types), units(p, 0)?).into())
}

pub(crate) const ENERGIES: &[EnergyPhrase] = &[
    // 続けて並ぶタイプは型の変数にできないので、今ある組だけを書く。
    EnergyPhrase {
        key: "このカードは、ポケモンについているかぎり、草炎水の3つのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| any_of(p, [Some(Grass), Some(Fire), Some(Water), None]),
    },
    EnergyPhrase {
        key: "このカードは、ポケモンについているかぎり、雷超鋼の3つのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| any_of(p, [Some(Lightning), Some(Psychic), Some(Metal), None]),
    },
    EnergyPhrase {
        key: "このカードは、ポケモンについているかぎり、闘悪フェアリーの3つのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| any_of(p, [Some(Fighting), Some(Darkness), Some(Fairy), None]),
    },
    EnergyPhrase {
        key: "このカードは、ポケモンについているかぎり、水雷闘鋼の4つのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| any_of(p, [Water, Lightning, Fighting, Metal].map(Some)),
    },
    EnergyPhrase {
        key: "このカードは、ポケモンについているかぎり、草炎超悪の4つのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| any_of(p, [Grass, Fire, Psychic, Darkness].map(Some)),
    },
    EnergyPhrase {
        key: "このカードは、自分のポケモン（「ポケモンGX・EX」をのぞく）についているとき、\
              自分のサイドの残り枚数が相手のサイドの残り枚数より多いなら、\
              すべてのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| {
            let when = [
                ProvidesWhen::MorePrizesRemaining,
                ProvidesWhen::OnPokemonWithout(CardTag::GxOrOldEx),
            ];
            Ok(every_type(p, 0)?.only_when(when).into())
        },
    },
    EnergyPhrase {
        key: "このカードは、2進化ポケモンについているかぎり、\
              すべてのタイプのエネルギー{n}個ぶんとしてはたらき、\
              自分の場に2進化ポケモンが{n}匹以上いるなら、\
              すべてのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| {
            let crowd = ProvidesWhen::Stage2InPlay(units(p, 1)?);
            Ok(EnergyParts {
                provisions: vec![
                    every_type(p, 0)?.only_when([ProvidesWhen::OnStage2]),
                    every_type(p, 2)?.only_when([ProvidesWhen::OnStage2, crowd]),
                ],
                ..EnergyParts::default()
            })
        },
    },
    EnergyPhrase {
        key: "このカードは、場からトラッシュされるとき、トラッシュせず、手札にもどす。",
        build: |_| {
            Ok(EnergyParts {
                returned_when_discarded: true,
                ..EnergyParts::default()
            })
        },
    },
];

use EnergyType::{Darkness, Fairy, Fighting, Fire, Grass, Lightning, Metal, Psychic, Water};

/// 特殊エネルギーの出来事だけが使う句の型。
pub(crate) const ENERGY_PHRASES: &[Phrase] = &[
    Phrase {
        key: "そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            effect(Effect::PlaceDamageCounters {
                target: Target::This,
                count: Expr::Const(p.n(0)?),
            })
        },
        follow: Follow::Nothing,
    },
    // 必ず入れ替える（公式 Q&A のワープエネルギー）。
    Phrase {
        key: "このカードをつけたポケモンをベンチポケモンと入れ替える。",
        build: |_, v| {
            let with = v.fresh()?;
            let bench = PokemonGroup::Bench(PlayerSpec::You);
            effect(Effect::seq([
                choose_pokemon(bench, PokemonFilter::Any, 1, with),
                Effect::Switch {
                    player: PlayerSpec::You,
                    with,
                    receiver: SwitchReceiver::Active,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
];
