//! XY 期のカードで足した句の型（#329）。部品は、ほかの句の型と同じものを使う。

use ptcg_cards::parts::{bonus_damage, times_damage};
use ptcg_engine::{
    AttackerKind, CardFilter, CardSource, CardTag, CardZone, ConditionImmunity, ContinuousEffect,
    DamageCondition, Destination, Duration, Effect, EnergyFilter, Expr, FieldFilter, Flips,
    KnockOutCondition, Passive, PassiveCondition, PlayerSpec, PokemonFilter, PokemonGroup,
    PokemonTraits, Position, Recipients, Selection, TagFilter, Target, TrainerKind, Whose,
};

use super::field::{attach_one_to_chosen, on_all, own_discard, place, place_until};
use super::older::search_by_heads;
use super::passive::{PassivePhrase, While, attacker_at, holder};
use super::usage::draw;
use super::{
    BENCH_NOTE, Bound, BuildError, Condition, Follow, Hit, Phrase, Piece, at_least_one, by_heads,
    choose_pokemon, continuous, damage, effect, energy_filter, exactly, flip, hand_of,
    hit_chosen_by, lasting, look_at_hand, move_chosen, mul, not, only_one, own_deck,
    shuffled_if_attached, without_printed,
};
use crate::slot::{SlotValue, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// `from` のカードを、選んだベンチポケモン `{n}` 匹に 1 枚ずつつける。
fn charge_benched(
    p: &Bound,
    from: CardSource,
    vars: &mut super::Vars,
) -> Result<Effect, BuildError> {
    attach_one_to_chosen(
        from,
        energy_filter(p, 0)?,
        PokemonGroup::Bench(YOU),
        PokemonFilter::Any,
        exactly(p.n(0)?),
        vars,
    )
}

/// 相手に、`duration` の間 `forbidden` をかける。
fn on_opponent(forbidden: ContinuousEffect, duration: Duration) -> Effect {
    Effect::ApplyContinuousToPlayer {
        player: OPPONENT,
        recipients: Recipients::Players(Whose::Own),
        effect: forbidden,
        duration,
        per: None,
    }
}

/// 句の型。
pub(crate) const PHRASES: &[Phrase] = &[
    // --- ダメージ ---
    Phrase {
        key: "自分のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。",
        build: |p, v| {
            let group = PokemonGroup::Bench(YOU);
            let amount = p.n(1)?;
            hit_chosen_by(group, PokemonFilter::Any, p.n(0)?, v, |_| {
                Ok(Expr::Const(amount))
            })
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "コインを{n}回投げ、オモテの数×{n}ダメージを、相手のポケモン1匹に与える。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::Times(Expr::Const(p.n(0)?)), v)?;
            let target = v.fresh()?;
            let choose =
                choose_pokemon(PokemonGroup::Field(OPPONENT), PokemonFilter::Any, 1, target);
            Ok(Piece::Hit(Hit {
                choose: Some(Effect::seq([flip, choose])),
                target: Target::Chosen(target),
                amount: mul(Expr::Heads(coins), p.n(1)?),
                without_printed: true,
            }))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のポケモン{n}匹に、そのポケモンのにげるためのエネルギーの数×{n}ダメージ。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let unit = p.n(1)?;
            let group = PokemonGroup::Field(OPPONENT);
            without_printed(hit_chosen_by(group, PokemonFilter::Any, 1, v, |target| {
                Ok(mul(Expr::RetreatCost(target), unit))
            }))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    // 両方のタイプを持つポケモンも 1 匹と数える。
    Phrase {
        key: "自分の場の{type}ポケモンと{type}ポケモンの数×{n}ダメージ。",
        build: |p, _| {
            let either = traits(PokemonTraits {
                energy_type: Some(p.params.energy_type(0)?),
                or_type: Some(p.params.energy_type(1)?),
                ..PokemonTraits::default()
            });
            let count = Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: either,
            };
            damage(None, times_damage(count, p.n(0)?))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の山札を上から{n}枚トラッシュし、そのカードが{cards}なら、{n}ダメージ追加。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let store = v.fresh()?;
            let discard = Effect::DiscardDeckTop {
                player: OPPONENT,
                count: Expr::Const(1),
                store,
            };
            let bonus = mul(Expr::CountOf(store, p.cards(0)?), p.n(1)?);
            damage(Some(discard), bonus_damage(bonus))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見て、その中にある{cards}の枚数×{n}ダメージ追加。",
        build: |p, v| {
            let store = v.fresh()?;
            let bonus = mul(Expr::CountOf(store, p.cards(0)?), p.n(0)?);
            damage(Some(look_at_hand(store)), bonus_damage(bonus))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚トラッシュし、その中にある{cards}の枚数×{n}ダメージ追加。",
        build: |p, v| {
            let store = v.fresh()?;
            let discard = Effect::DiscardDeckTop {
                player: YOU,
                count: Expr::Const(p.n(0)?),
                store,
            };
            let bonus = mul(Expr::CountOf(store, p.cards(0)?), p.n(1)?);
            damage(Some(discard), bonus_damage(bonus))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザのダメージで、相手のM進化ポケモンがきぜつしたなら、サイドを{n}枚多くとる。",
        build: |p, _| {
            let mega = FieldFilter::new(Whose::Opponent, Position::Any)
                .tagged(TagFilter::With(CardTag::MegaEvolution));
            effect(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: Recipients::Field(mega),
                effect: ContinuousEffect::PrizesTaken {
                    amount: super::more_prizes(p)?,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                duration: Duration::ThisTurn,
                per: None,
            })
        },
        follow: Follow::Nothing,
    },
    // --- ダメカン ---
    Phrase {
        key: "おたがいのバトルポケモンの残りHPが、それぞれ「{n}」になるように、ダメカンをのせる。",
        build: |p, _| {
            let hp = p.n(0)?;
            effect(Effect::seq([
                place_until(Target::Active(OPPONENT), hp)?,
                place_until(Target::Active(YOU), hp)?,
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "エネルギーがついている相手のポケモン全員に、それぞれダメカンを{n}個のせる。",
        build: |p, v| {
            let count = p.n(0)?;
            let holding = traits(PokemonTraits {
                energy: Some(EnergyFilter::Attached),
                ..PokemonTraits::default()
            });
            effect(on_all(PokemonGroup::Field(OPPONENT), holding, v, |all| {
                place(all, Expr::Const(count))
            })?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のポケモンを{n}匹選び、このポケモンにのっているダメカンと同じ数のダメカンをのせる。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let target = v.fresh()?;
            effect(Effect::seq([
                choose_pokemon(PokemonGroup::Field(OPPONENT), PokemonFilter::Any, 1, target),
                place(Target::Chosen(target), Expr::DamageCounters(Target::This)),
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- 次の番 ---
    Phrase {
        key: "次の相手の番、このポケモンは{attacker}からワザのダメージや効果を受けない。",
        build: |p, _| {
            let from = attacker_at(p, 0)?;
            let last = |e| continuous(Target::This, e, Duration::OpponentsNextTurn);
            effect(Effect::seq([
                last(ContinuousEffect::NoAttackDamageFromOpponents(from)),
                last(ContinuousEffect::NoAttackEffectsFromOpponents(from)),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このポケモンは特殊状態にならない。",
        build: |_, _| {
            let immune = ContinuousEffect::NoCondition(ConditionImmunity::All);
            lasting(Target::This, immune, Duration::OpponentsNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の自分の番の終わりまで、このワザを受けたポケモンが持つ特性はなくなる。",
        build: |_, _| {
            lasting(
                Target::Active(OPPONENT),
                ContinuousEffect::NegateAbilities,
                Duration::UntilEndOfOwnNextTurn,
            )
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の自分の番の終わりまで、おたがいのプレイヤーは、手札からサポートを出して使えずスタジアムも出せない。",
        build: |_, _| {
            let forbid = |player, kind| Effect::ApplyContinuousToPlayer {
                player,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotPlay(kind),
                duration: Duration::UntilEndOfOwnNextTurn,
                per: None,
            };
            effect(Effect::seq([
                forbid(OPPONENT, TrainerKind::Supporter),
                forbid(OPPONENT, TrainerKind::Stadium),
                forbid(YOU, TrainerKind::Supporter),
                forbid(YOU, TrainerKind::Stadium),
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- エネルギーをつける ---
    Phrase {
        key: "自分のベンチポケモンを{n}匹選び、山札から{cards}を1枚ずつつける。",
        build: |p, v| effect(shuffled_if_attached(charge_benched(p, own_deck(), v)?)),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分のベンチポケモンを{n}匹選び、トラッシュから{cards}を1枚ずつつける。",
        build: |p, v| effect(charge_benched(p, own_discard(), v)?),
        follow: Follow::Nothing,
    },
    // すべてウラなら、山札は見ず、切らない（好きなカードを選ぶ同じ形のワザの公式 Q&A）。
    Phrase {
        key: "{coins}オモテの数ぶんまで、自分の山札から{cards}を選び、このポケモンにつける。",
        build: |p, v| {
            let filter = energy_filter(p, 1)?;
            by_heads(p, v, |heads, v| {
                let store = v.fresh()?;
                let search = Effect::seq([
                    Effect::ChooseCards {
                        chooser: YOU,
                        from: own_deck(),
                        filter,
                        selection: Selection::UpTo(heads.clone()),
                        store,
                    },
                    Effect::AttachEnergy {
                        cards: store,
                        to: Target::This,
                    },
                    Effect::ShuffleDeck { player: YOU },
                ]);
                Ok(Effect::when(at_least_one(heads), search))
            })
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "相手のトラッシュからエネルギーを{n}枚選び、相手のポケモンに好きなようにつける。",
        build: |p, v| {
            let (cards, one, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Zone {
                        player: OPPONENT,
                        zone: CardZone::Discard,
                    },
                    filter: crate::slot::any_energy(),
                    selection: exactly(p.n(0)?),
                    store: cards,
                },
                Effect::attach_freely(cards, PokemonGroup::Field(OPPONENT), one, pokemon),
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- 手札、山札 ---
    Phrase {
        key: "{count}ぶん、相手の山札を上からトラッシュする。",
        build: |p, v| {
            effect(Effect::DiscardDeckTop {
                player: OPPONENT,
                count: p.count(0)?.expr(&p.params)?,
                store: v.fresh()?,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{count}ぶんコインを投げ、オモテの数ぶん、山札を引く。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::Times(p.count(0)?.expr(&p.params)?), v)?;
            effect(Effect::seq([flip, draw(YOU, Expr::Heads(coins))]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手は相手自身の手札を{n}枚選び、山札の下にもどす。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: OPPONENT,
                    from: hand_of(OPPONENT),
                    filter: CardFilter::Any,
                    selection: exactly(1),
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::DeckBottom,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札を好きなだけトラッシュし、その枚数ぶん、自分の山札を引く。",
        build: |_, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(YOU),
                    filter: CardFilter::Any,
                    selection: Selection::AnyNumber,
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::Discard,
                },
                draw(YOU, Expr::Count(store)),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札を好きなだけトラッシュし、その枚数×{n}ダメージぶん、このポケモンのHPを回復する。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(YOU),
                    filter: CardFilter::Any,
                    selection: Selection::AnyNumber,
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::Discard,
                },
                Effect::Heal {
                    target: Target::This,
                    amount: mul(Expr::Count(store), p.n(0)?),
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- 特殊状態 ---
    Phrase {
        key: "{condition}または{condition}のどちらかを選び、相手のバトルポケモンをその特殊状態にする。",
        build: |p, _| {
            let apply = |index| -> Result<Effect, BuildError> {
                let condition = p.params.condition(index)?;
                Ok(Effect::apply_condition(Target::Active(OPPONENT), condition))
            };
            effect(Effect::ChooseOne {
                chooser: YOU,
                options: vec![apply(0)?, apply(1)?],
            })
        },
        follow: Follow::Nothing,
    },
    // --- 手札からの使用 ---
    Phrase {
        key: "次の相手の番、相手は手札からトレーナーズを出して使うとき、コインを1回投げる。",
        build: |_, _| {
            effect(on_opponent(
                ContinuousEffect::TrainersNeedHeads,
                Duration::OpponentsNextTurn,
            ))
        },
        follow: Follow::Note("ウラなら、そのカードの効果は使えず、そのカードをトラッシュする。"),
    },
    Phrase {
        key: "自分の場のポケモンについているエネルギーを好きなだけ選び、自分の手札にもどす。",
        build: |_, v| {
            effect(move_chosen(
                CardSource::Attached(Target::Field(YOU)),
                CardFilter::Any,
                Selection::AnyNumber,
                Destination::Hand,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
];

/// 「」の名前のカードを指す句の型。
pub(crate) const NAMED: &[Phrase] = &[
    Phrase {
        key: "{coins}オモテの数ぶんまで、自分の山札から「{card_name}」を選び、ベンチに出す。",
        build: |p, v| {
            let named = CardFilter::SameName(p.params.card(0)?);
            search_by_heads(p, named, Destination::Bench, v)
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の「{card_name}」についているエネルギーの数×{n}ダメージ追加。",
        build: |p, v| {
            let named = v.fresh()?;
            let collect = Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: PokemonFilter::SameName(p.params.card(0)?),
                store: named,
            };
            let energies = Expr::Energies(Target::Chosen(named));
            damage(Some(collect), bonus_damage(mul(energies, p.n(0)?)))
        },
        follow: Follow::Nothing,
    },
];

/// 条件の句の型。
pub(crate) const CONDITIONS: &[Condition] = &[Condition {
    key: "相手のバトルポケモンにエネルギーがついていない",
    build: |_| Ok(not(at_least_one(Expr::Energies(Target::Active(OPPONENT))))),
}];

fn field(filter: FieldFilter, e: ContinuousEffect) -> Vec<Passive> {
    vec![Passive::new(Recipients::Field(filter), e)]
}

fn field_of(p: &Bound) -> Result<FieldFilter, BuildError> {
    let SlotValue::Field(filter) = p.slot(0)? else {
        return Err(BuildError::Unsupported("{field} ではない変数を引いた"));
    };
    Ok(*filter)
}

fn small(n: u16) -> Result<i8, BuildError> {
    i8::try_from(n).map_err(|_| BuildError::Unsupported("数が大きすぎる"))
}

/// おたがいのプレイヤーが、`kind` のトレーナーズを手札から出して使えない。
fn nobody_plays(kind: TrainerKind) -> Vec<Passive> {
    let players = Recipients::Players(Whose::Both);
    vec![Passive::new(players, ContinuousEffect::CannotPlay(kind))]
}

/// 相手の `from` のポケモンから、ワザのダメージを受けない。
fn undamaged_by(from: AttackerKind) -> Vec<Passive> {
    vec![Passive::new(
        Recipients::This,
        ContinuousEffect::NoAttackDamageFromOpponents(from),
    )]
}

/// 「〜なら、」の「〜」。
pub(crate) const WHILES: &[While] = &[
    While {
        key: "場にスタジアムが出ている",
        build: |_| Ok(PassiveCondition::AnyStadiumInPlay(Whose::Both)),
    },
    While {
        key: "場に自分のスタジアムが出ている",
        build: |_| Ok(PassiveCondition::AnyStadiumInPlay(Whose::Own)),
    },
];

/// 継続効果の句の型。
pub(crate) const PASSIVES: &[PassivePhrase] = &[
    PassivePhrase {
        key: "{field}は、もとのタイプに加え{type}タイプも持つ。",
        build: |p| {
            let add = ContinuousEffect::AddType(p.params.energy_type(0)?);
            Ok(field(field_of(p)?, add))
        },
    },
    PassivePhrase {
        key: "{field}がワザを使うためのエネルギーは、それぞれ無色エネルギー{n}個ぶん少なくなる。",
        build: |p| {
            let less = ContinuousEffect::AttackCost(-small(p.n(0)?)?);
            Ok(field(field_of(p)?, less))
        },
    },
    PassivePhrase {
        key: "おたがいのプレイヤーは、手札からグッズを出して使えない。",
        build: |_| Ok(nobody_plays(TrainerKind::Item)),
    },
    PassivePhrase {
        key: "おたがいのプレイヤーは、手札から「ポケモンのどうぐ」を出してつけられない。",
        build: |_| Ok(nobody_plays(TrainerKind::Tool)),
    },
    PassivePhrase {
        key: "おたがいのプレイヤーは、手札からスタジアムを出せない。",
        build: |_| Ok(nobody_plays(TrainerKind::Stadium)),
    },
    PassivePhrase {
        key: "このポケモンは、相手のたねポケモンからワザのダメージを受けない。",
        build: |_| Ok(undamaged_by(AttackerKind::Basic)),
    },
    PassivePhrase {
        key: "このポケモンは、相手のどくのポケモンから、ワザのダメージを受けない。",
        build: |_| {
            Ok(undamaged_by(AttackerKind::InCondition(
                ptcg_engine::SpecialCondition::Poisoned,
            )))
        },
    },
    PassivePhrase {
        key: "このポケモンは、相手の進化ポケモンからワザのダメージや効果を受けない。",
        build: |_| {
            let mut immune = undamaged_by(AttackerKind::Evolved);
            immune.push(Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::Evolved),
            ));
            Ok(immune)
        },
    },
    PassivePhrase {
        key: "相手のどくのポケモンは、にげられない。",
        build: |_| {
            let poisoned = FieldFilter::new(Whose::Opponent, Position::Any).in_state(
                ptcg_engine::FieldState::InCondition(ptcg_engine::SpecialCondition::Poisoned),
            );
            let stay = ContinuousEffect::Cannot(ptcg_engine::PokemonAction::Retreat);
            Ok(field(poisoned, stay))
        },
    },
    PassivePhrase {
        key: "おたがいの{type}ポケモンは、最初の自分の番や、出したばかりの番でも進化できる。",
        build: |p| {
            let both = FieldFilter::new(Whose::Both, Position::Any);
            let typed = both.of_type(p.params.energy_type(0)?);
            Ok(field(typed, ContinuousEffect::EvolveAnyTurn))
        },
    },
    PassivePhrase {
        key: "おたがいの{type}ポケモンが使うワザの、相手のバトル場の「ポケモンEX」へのダメージは「+{n}」される。",
        build: |p| {
            let both = FieldFilter::new(Whose::Both, Position::Any);
            let typed = both.of_type(p.params.energy_type(0)?);
            let more = ContinuousEffect::DamageToOpponentsActiveWithTag {
                amount: p.params.signed(0)?,
                tag: CardTag::OldEx,
            };
            Ok(field(typed, more))
        },
    },
    PassivePhrase {
        key: "{type}エネルギーがついているおたがいのポケモン全員のにげるためのエネルギーは、すべてなくなる。",
        build: |p| Ok(field(both_with_energy(p)?, ContinuousEffect::NoRetreatCost)),
    },
    PassivePhrase {
        key: "{type}エネルギーがついているおたがいのポケモン全員の弱点は、すべてなくなる。",
        build: |p| Ok(field(both_with_energy(p)?, ContinuousEffect::NoWeakness)),
    },
    PassivePhrase {
        key: "おたがいのベンチポケモン全員は、ワザのダメージを受けない。",
        build: |_| {
            let bench = FieldFilter::new(Whose::Both, Position::Bench);
            let immune = ContinuousEffect::NoAttackDamage(DamageCondition::Always);
            Ok(field(bench, immune))
        },
    },
];

/// `{type}` のエネルギーがついている、おたがいのポケモン。
fn both_with_energy(p: &Bound) -> Result<FieldFilter, BuildError> {
    let energy = EnergyFilter::AtLeast {
        energy_type: p.params.energy_type(0)?,
        count: 1,
    };
    Ok(FieldFilter::new(Whose::Both, Position::Any).with_energy(energy))
}

/// どうぐの継続効果の句の型。
pub(crate) const TOOL_PASSIVES: &[PassivePhrase] = &[
    // ソウルリンク。進化したあとのポケモンについているカードの効果で決まる（公式 Q&A のドータクン「はがねのようさい」と
    // ハガネールソウルリンク）。
    PassivePhrase {
        key: "このカードをつけているポケモンが「{card_name}」になっても、自分の番は終わらない。",
        build: |p| {
            let mega = p.params.card(0)?;
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::TurnContinuesOnEvolvingInto(mega),
            )])
        },
    },
    // フレア団ハイパーギア。はがれたときのトラッシュは、エンジンがタグで行う。
    PassivePhrase {
        key: "このカードをつけている{holder}がワザを使うためのエネルギーは、無色エネルギー{n}個ぶん多くなる。",
        build: |p| holder(p, ContinuousEffect::AttackCost(small(p.n(0)?)?)),
    },
    PassivePhrase {
        key: "このカードをつけているポケモンが、特殊エネルギーがついている相手のポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p| {
            let less = ContinuousEffect::DamageTakenFromOpponents {
                amount: -p.params.signed(0)?,
                from: AttackerKind::WithSpecialEnergy,
            };
            Ok(vec![Passive::new(Recipients::This, less)])
        },
    },
];

/// フレア団ハイパーギアの注記。はがれたギアは、エンジンがタグを見て持ち主のトラッシュに置く。
pub(crate) const GEAR_NOTE: &str =
    "このカードがポケモンからはがれたら、このカードを持ち主のトラッシュにおく。";
