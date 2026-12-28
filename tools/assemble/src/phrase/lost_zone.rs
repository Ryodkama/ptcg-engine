//! ロストゾーンのカードで足した句の型（#283）。ロストゾーンに置くのは、トラッシュではない。

use ptcg_cards::parts::{before_damage, bonus_damage};
use ptcg_engine::{
    AttackerKind, CardFilter, CardSource, CardZone, Cmp, Cond, ContinuousEffect, Destination,
    Duration, Effect, Expr, Passive, PlayerSpec, Recipients, Selection, Target, TrainerKind, Whose,
};

use super::field::own_discard;
use super::passive::PassivePhrase;
use super::usage::own_field;
use super::{
    Bound, BuildError, Condition, Follow, Phrase, Piece, Vars, damage, effect, exactly,
    move_chosen, mul, times, units, usable,
};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;
const TOOL: CardFilter = CardFilter::Trainer(TrainerKind::Tool);

fn lost(player: PlayerSpec) -> CardSource {
    CardSource::Zone {
        player,
        zone: CardZone::LostZone,
    }
}

fn at_least_lost(p: &Bound) -> Result<Cond, BuildError> {
    Ok(Cond::Compare(
        Expr::CardsIn {
            player: YOU,
            zone: CardZone::LostZone,
        },
        Cmp::Ge,
        Expr::Const(p.n(0)?),
    ))
}

/// `target` についている `filter` のエネルギーを `count` 個選び、ロストゾーンに置く。
fn lose_energy(
    target: Target,
    filter: CardFilter,
    count: u16,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let from = CardSource::Attached(target);
    move_chosen(from, filter, units(count), Destination::LostZone, vars)
}

/// 「このポケモンについているエネルギーを{n}個、ロストゾーンに置き、」。
pub(super) fn lose_own_energy(p: &Bound, vars: &mut Vars) -> Result<Effect, BuildError> {
    lose_energy(Target::This, CardFilter::Any, p.n(0)?, vars)
}

fn lose_deck_top(player: PlayerSpec, p: &Bound, vars: &mut Vars) -> Result<Piece, BuildError> {
    effect(Effect::LoseDeckTop {
        player,
        count: Expr::Const(p.n(0)?),
        store: vars.fresh()?,
    })
}

/// 条件の句の型。
pub(crate) const CONDITIONS: &[Condition] = &[Condition {
    key: "自分のロストゾーンにカードが{n}枚以上ある",
    build: at_least_lost,
}];

/// 句の型。
pub(crate) const PHRASES: &[Phrase] = &[
    Phrase {
        key: "このワザは、自分のロストゾーンにカードが{n}枚以上あるときにしか使えない。",
        build: |p, _| usable(at_least_lost(p)?),
        follow: Follow::Nothing,
    },
    // --- ダメージ ---
    Phrase {
        key: "自分のトラッシュにある「ポケモンのどうぐ」を好きなだけロストゾーンに置き、その枚数×{n}ダメージ追加。",
        build: |p, v| {
            let store = v.fresh()?;
            let lose = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: own_discard(),
                    filter: TOOL,
                    selection: Selection::AnyNumber,
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::LostZone,
                },
            ]);
            let more = bonus_damage(mul(Expr::Count(store), p.n(0)?));
            damage(None, before_damage(lose).and(more))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいのロストゾーンにある「ポケモンのどうぐ」の枚数×{n}ダメージ。",
        build: |p, _| {
            let of = |player| {
                Box::new(Expr::CardsMatching {
                    from: lost(player),
                    filter: TOOL,
                })
            };
            times(None, Expr::Add(of(YOU), of(OPPONENT)), p.n(0)?)
        },
        follow: Follow::Nothing,
    },
    // --- ポケモンとエネルギー ---
    Phrase {
        key: "このポケモンと、ついているすべてのカードを、ロストゾーンに置く。",
        build: |_, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::LostZone,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    // 進化前のカードもロストゾーンに置く（公式 Q&A のジュペッタ「にんぎょうくよう」）。
    Phrase {
        key: "このポケモンをロストゾーンに置く。",
        build: |_, _| {
            effect(Effect::LosePokemon {
                target: Target::This,
            })
        },
        follow: Follow::RequiredNote("（ポケモン以外のカードは、すべてトラッシュする。）"),
    },
    Phrase {
        key: "このポケモンについているエネルギーをすべて、ロストゾーンに置く。",
        build: |_, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::LostZone,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンについているエネルギーを{n}個選び、ロストゾーンに置く。",
        build: |p, v| {
            let active = Target::Active(OPPONENT);
            effect(lose_energy(active, CardFilter::Any, p.n(0)?, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の場のポケモンについている{energy}を{n}個選び、ロストゾーンに置く。",
        build: |p, v| {
            let field = Target::Field(OPPONENT);
            effect(lose_energy(field, p.cards(0)?, p.n(0)?, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場のポケモンについている{energy}を{n}個選び、ロストゾーンに置く。",
        build: |p, v| {
            let field = Target::Field(YOU);
            effect(lose_energy(field, p.cards(0)?, p.n(0)?, v)?)
        },
        follow: Follow::Nothing,
    },
    // --- 山札、手札、トラッシュ ---
    Phrase {
        key: "相手の山札を上から{n}枚、ロストゾーンに置く。",
        build: |p, v| lose_deck_top(OPPONENT, p, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚、ロストゾーンに置く。",
        build: |p, v| lose_deck_top(YOU, p, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のトラッシュにある好きなカードを{n}枚、ロストゾーンに置く。",
        build: |p, v| {
            let discard = CardSource::Zone {
                player: OPPONENT,
                zone: CardZone::Discard,
            };
            let selection = exactly(p.n(0)?);
            let to = Destination::LostZone;
            effect(move_chosen(discard, CardFilter::Any, selection, to, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札からオモテを見ないで{n}枚選び、ロストゾーンに置く。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::PickUnseen {
                    player: OPPONENT,
                    count: Expr::Const(p.n(0)?),
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::LostZone,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- 期間つきの効果 ---
    Phrase {
        key: "次の相手の番、{field}が、相手の{kind}から受けるワザのダメージは「-{n}」される。",
        build: |p, _| {
            effect(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: own_field(p, 0)?,
                effect: ContinuousEffect::DamageTakenFromOpponents {
                    amount: -p.params.signed(0)?,
                    from: AttackerKind::WithTag(p.tag(1)?),
                },
                duration: Duration::OpponentsNextTurn,
                per: None,
            })
        },
        follow: Follow::RequiredNote("（新しく場に出したポケモンもふくむ。）"),
    },
];

/// 継続効果の句の型。
pub(crate) const PASSIVES: &[PassivePhrase] = &[
    // このポケモンがきぜつしたときのサイドは、手札に加える（公式 Q&A のガメノデス「ロストブロック」）。
    PassivePhrase {
        key: "このポケモンがいるかぎり、相手がとるサイドは、手札には加えず、ロストゾーンに置く。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Players(Whose::Opponent),
                ContinuousEffect::PrizesToLostZone,
            )])
        },
    },
];
