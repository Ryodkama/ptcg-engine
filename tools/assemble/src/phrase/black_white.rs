//! BW 期のカードで足した句の型（#328）。部品は、ほかの句の型と同じものを使う。

use ptcg_cards::parts::bonus_damage;
use ptcg_engine::{
    AttackerKind, CardFilter, CardSource, CardTag, CardZone, Cmp, Cond, ContinuousEffect,
    CounterChange, CounterCondition, DamageCondition, DeckEnd, Destination, Duration, Effect,
    EnergyFilter, Expr, FieldFilter, FieldState, Flips, KnockOutCondition, Passive,
    PassiveCondition, PassiveCount, PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup,
    PokemonTraits, Position, PrizeCondition, Recipients, Selection, Stage, Target, TrainerKind,
    Whose,
};

use super::field::{own_discard, place};
use super::older::hit_all;
use super::passive::{PassivePhrase, While, attacker_at, energies, holder, own_kind};
use super::usage::{both, draw, look, own_field};
use super::{
    BENCH_NOTE, Bound, BuildError, Condition, Follow, Hit, Phrase, Piece, Vars, at_least_one,
    attach_chosen, attach_freely_from, attachable, by_heads, choose_pokemon, copy_attack, damage,
    effect, energy_filter, exactly, flip, knocked_out_by_attack, lasting, mul, not, only_one,
    own_deck, shuffled_if_attached, units,
};
use crate::slot::{SlotValue, TYPES, special_energy, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// 「」の名前のカード。
fn named(p: &Bound) -> Result<CardFilter, BuildError> {
    Ok(CardFilter::SameName(p.params.card(0)?))
}

/// 「」の名前のポケモン。
fn named_pokemon(p: &Bound) -> Result<PokemonFilter, BuildError> {
    Ok(PokemonFilter::SameName(p.params.card(0)?))
}

fn more_to_active(p: &Bound) -> Result<ContinuousEffect, BuildError> {
    Ok(ContinuousEffect::DamageToActive(p.params.signed(0)?))
}

/// この番、`{field}` が使うワザの、バトルポケモンへのダメージを増やす。
fn more_to_active_this_turn(p: &Bound, per: Option<PassiveCount>) -> Result<Piece, BuildError> {
    effect(Effect::ApplyContinuousToPlayer {
        player: YOU,
        recipients: own_field(p, 0)?,
        effect: more_to_active(p)?,
        duration: Duration::ThisTurn,
        per,
    })
}

/// `target` のポケモンについている、`filter` のエネルギーの枚数。
fn attached(target: Target, filter: CardFilter) -> Expr {
    Expr::CardsMatching {
        from: CardSource::Attached(target),
        filter,
    }
}

/// `player` の場のポケモンについている `filter` のエネルギーを好きなだけ選び、そのプレイヤーのポケモンに好きなように
/// つけ替える。
fn redistribute(
    player: PlayerSpec,
    filter: CardFilter,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    effect(redistribute_among(
        player,
        filter,
        PokemonFilter::Any,
        vars,
    )?)
}

/// `player` の場のポケモンについている `filter` のエネルギーを好きなだけ選び、`among` のポケモンに好きなようにつけ替える。
pub(crate) fn redistribute_among(
    player: PlayerSpec,
    filter: CardFilter,
    among: PokemonFilter,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let (cards, one, pokemon) = (vars.fresh()?, vars.fresh()?, vars.fresh()?);
    Ok(Effect::seq([
        Effect::ChooseCards {
            chooser: YOU,
            from: CardSource::Attached(Target::Field(player)),
            filter,
            selection: Selection::AnyNumber,
            store: cards,
        },
        Effect::attach_freely_among(cards, PokemonGroup::Field(player), among, one, pokemon),
    ]))
}

/// 自分の山札から `{cards}` を `{n}` 枚選び、`to` のポケモンに好きなようにつける。
fn attach_from_deck(p: &Bound, to: PokemonGroup, vars: &mut Vars) -> Result<Piece, BuildError> {
    let attach = attach_freely_from(CardZone::Deck, p, exactly(p.n(0)?), to, vars)?;
    effect(shuffled_if_attached(attach))
}

/// 句の型。
pub(crate) const PHRASES: &[Phrase] = &[
    // 「バトルポケモン」には、ワザを使ったポケモン自身も含む（公式 Q&A のプラスパワー）。
    Phrase {
        key: "相手のバトルポケモンと同じタイプの、相手のベンチポケモン全員にも、それぞれ{n}ダメージ。",
        build: |p, v| {
            let same = PokemonFilter::SharesTypeWithActive(OPPONENT);
            hit_all(PokemonGroup::Bench(OPPONENT), same, p.n(0)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "この番、{field}が使うワザの、バトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| more_to_active_this_turn(p, None),
        follow: Follow::Nothing,
    },
    // 枚数は、ダメージを与えるときに数える（公式 Q&A のアイリスとマルマイン）。
    Phrase {
        key: "この番、{field}が使うワザの、バトルポケモンへのダメージは、相手がすでにとったサイド1枚につき「+{n}」される。",
        build: |p, _| more_to_active_this_turn(p, Some(PassiveCount::PrizesTaken(Whose::Opponent))),
        follow: Follow::Nothing,
    },
    // --- ダメージ ---
    Phrase {
        key: "次の自分の番、このポケモンが使うワザのダメージは「+{n}」される。",
        build: |p, _| {
            let more = ContinuousEffect::DamageDealt {
                amount: p.params.signed(0)?,
                when: DamageCondition::Always,
            };
            lasting(Target::This, more, Duration::OwnNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{count}ぶんコインを投げ、オモテの数×{n}ダメージ追加。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::Times(p.count(0)?.expr(&p.params)?), v)?;
            damage(Some(flip), bonus_damage(mul(Expr::Heads(coins), p.n(0)?)))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "コインを{n}回投げ、オモテの数×{n}ダメージを、相手のポケモン全員に、それぞれ与える。",
        build: |p, v| {
            let (flip, coins) = flip(Flips::Times(Expr::Const(p.n(0)?)), v)?;
            Ok(Piece::Hit(Hit {
                choose: Some(flip),
                target: Target::Field(OPPONENT),
                amount: mul(Expr::Heads(coins), p.n(1)?),
                without_printed: true,
            }))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "自分のベンチポケモンが持っているワザを{n}つ選び、このワザとして使う。",
        build: |p, v| copy_attack(p, PokemonGroup::Bench(YOU), PokemonFilter::Any, v),
        follow: Follow::Nothing,
    },
    // --- ついているエネルギー ---
    Phrase {
        key: "自分のベンチポケモンについている{energy}を{n}個選び、このポケモンにつけ替える。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Attached(Target::Bench(YOU)),
                    filter: p.cards(0)?,
                    selection: units(p.n(0)?),
                    store,
                },
                Effect::AttachEnergy {
                    cards: store,
                    to: Target::This,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    // 1 個ぶんのエネルギーは、両方のタイプとして働いても片方のぶん。2 個ぶんなら、1 枚で両方のぶんになる
    // （公式 Q&A のカイリュー「ドラゴンウェーブ」）。
    Phrase {
        key: "このポケモンについている{type}エネルギーと{type}エネルギーを、それぞれ{n}個ずつ選び、トラッシュする。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let types = vec![p.params.energy_type(0)?, p.params.energy_type(1)?];
            effect(Effect::discard_energy(
                Target::This,
                Selection::OneOfEach(types),
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のポケモンについている{energy}を好きなだけ選び、自分のポケモンに好きなようにつけ替える。",
        build: |p, v| redistribute(YOU, p.cards(0)?, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の場のポケモンについている特殊エネルギーを好きなだけ選び、相手の場のポケモンに好きなようにつけ替える。",
        build: |_, v| redistribute(OPPONENT, special_energy(), v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "エネルギーがついている自分のポケモン全員のHPを、それぞれ「{n}」回復する。",
        build: |p, v| {
            let store = v.fresh()?;
            let holding = traits(PokemonTraits {
                energy: Some(ptcg_engine::EnergyFilter::Attached),
                ..PokemonTraits::default()
            });
            effect(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(YOU),
                    filter: holding,
                    store,
                },
                Effect::Heal {
                    target: Target::Chosen(store),
                    amount: Expr::Const(p.n(0)?),
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- エネルギーをつける ---
    Phrase {
        key: "自分の山札から{cards}を{n}枚選び、ベンチポケモンに好きなようにつける。",
        build: |p, v| attach_from_deck(p, PokemonGroup::Bench(YOU), v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚選び、自分のポケモンに好きなようにつける。",
        build: |p, v| attach_from_deck(p, PokemonGroup::Field(YOU), v),
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から{cards}を{n}枚選び、{mine}{n}匹につける。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            let (filter, to) = (energy_filter(p, 0)?, p.mine(1)?);
            let selection = exactly(p.n(0)?);
            effect(shuffled_if_attached(attach_chosen(
                own_deck(),
                filter,
                selection,
                to,
                v,
            )?))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の手札から{cards}を{n}枚選び、ベンチポケモンに好きなようにつける。",
        build: |p, v| {
            let (selection, bench) = (exactly(p.n(0)?), PokemonGroup::Bench(YOU));
            effect(attach_freely_from(CardZone::Hand, p, selection, bench, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{coins}オモテの数ぶん、自分のトラッシュから{cards}を選び、ベンチポケモンに好きなようにつける。",
        build: |p, v| {
            let filter = attachable(CardZone::Discard, energy_filter(p, 1)?);
            by_heads(p, v, |heads, v| {
                let (cards, one, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
                let bench = PokemonGroup::Bench(YOU);
                Ok(Effect::when(
                    Cond::has_pokemon(bench, PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: YOU,
                            from: own_discard(),
                            filter,
                            selection: Selection::Exactly(heads),
                            store: cards,
                        },
                        Effect::attach_freely_among(cards, bench, PokemonFilter::Any, one, pokemon),
                    ]),
                ))
            })
        },
        follow: Follow::Nothing,
    },
    // --- 手札、山札、トラッシュ ---
    Phrase {
        key: "おたがいのプレイヤーは、それぞれ自分の山札を{n}枚引く。",
        build: |p, _| {
            let count = Expr::Const(p.n(0)?);
            both(|player| draw(player, count.clone()))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{coins}オモテの数×{n}枚ぶん、自分の山札を引く。",
        build: |p, v| {
            // 「コインを{n}回投げ、」の回数は、先に現れる
            let each = p.n(usize::from(p.n(1).is_ok()))?;
            by_heads(p, v, |heads, _| Ok(draw(YOU, mul(heads, each))))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}と、{cards}と、{cards}を、それぞれ{n}枚ずつ選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let count = p.n(0)?;
            let mut take = |index| -> Result<Effect, BuildError> {
                Ok(Effect::take_cards(
                    CardZone::Discard,
                    p.cards(index)?,
                    exactly(count),
                    Destination::Hand,
                    v.fresh()?,
                ))
            };
            effect(Effect::seq([take(0)?, take(1)?, take(2)?]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中の{cards}をすべて、相手に見せて、手札に加える。",
        build: |p, v| look(DeckEnd::Top, p.n(0)?, p.cards(0)?, Selection::All, v)?.into_hand(true),
        follow: Follow::Rest,
    },
    Phrase {
        key: "{count}ぶん、自分の山札から{cards}を選び、ベンチに出す。",
        build: |p, v| {
            let count = p.count(0)?.expr(&p.params)?;
            let filter = p.cards(1)?;
            if !super::only_pokemon(&filter) {
                return Err(BuildError::Unsupported("ベンチに出せるのはポケモンだけ"));
            }
            let search = Effect::search_deck(
                filter,
                Selection::Exactly(count.clone()),
                Destination::Bench,
                v.fresh()?,
            );
            effect(Effect::when(at_least_one(count), search))
        },
        follow: Follow::Shuffle,
    },
    // --- 場のポケモン ---
    Phrase {
        key: "自分の場のポケモンにのっているダメカンを{n}個選び、相手のバトルポケモンにのせ替える。",
        build: |p, v| {
            let (source, removed) = (v.fresh()?, v.fresh()?);
            effect(Effect::Repeat {
                times: Expr::Const(p.n(0)?),
                body: Box::new(Effect::seq([
                    choose_pokemon(PokemonGroup::Field(YOU), PokemonFilter::Damaged, 1, source),
                    Effect::RemoveDamageCounters {
                        target: Target::Chosen(source),
                        count: Expr::Const(1),
                        store: removed,
                    },
                    place(Target::Active(OPPONENT), Expr::Count(removed)),
                ])),
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のポケモンにのっているダメカンを{n}個選び、相手の別のポケモンにのせ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let (source, removed, to) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(OPPONENT);
            let two = Expr::PokemonMatching {
                from: field,
                filter: PokemonFilter::Any,
            };
            effect(Effect::when(
                Cond::Compare(two, Cmp::Ge, Expr::Const(2)),
                Effect::seq([
                    choose_pokemon(field, PokemonFilter::Damaged, 1, source),
                    Effect::RemoveDamageCounters {
                        target: Target::Chosen(source),
                        count: Expr::Const(1),
                        store: removed,
                    },
                    choose_pokemon(field, PokemonFilter::Other(source), 1, to),
                    place(Target::Chosen(to), Expr::Count(removed)),
                ]),
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンについているエネルギーをすべて相手の手札にもどす。",
        build: |_, v| {
            let energies = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::Active(OPPONENT)),
                    filter: CardFilter::Any,
                    store: energies,
                },
                Effect::MoveCards {
                    cards: energies,
                    to: Destination::Hand,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ワザを使ったポケモンを{condition}と{condition}にする。",
        build: |p, _| {
            let apply = |index| -> Result<Effect, BuildError> {
                let condition = p.params.condition(index)?;
                Ok(Effect::apply_condition(Target::AttackUser, condition))
            };
            effect(Effect::seq([apply(0)?, apply(1)?]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場のポケモン{n}匹から進化するカードを、自分の山札から{n}枚選び、そのポケモンにのせて進化させる（この番、出したばかりのポケモンでも進化できる）。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            only_one(p.n(1)?)?;
            effect(super::evolve_own_field(|from| from, v)?)
        },
        follow: Follow::Shuffle,
    },
];

/// 「」の名前のカードを指す句の型。
pub(crate) const NAMED: &[Phrase] = &[
    Phrase {
        key: "このポケモンについている「{card_name}」を{n}個選び、トラッシュする。",
        build: |p, v| {
            effect(super::move_chosen(
                CardSource::Attached(Target::This),
                named(p)?,
                units(p.n(0)?),
                Destination::Discard,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンについている「{card_name}」の数×{n}ダメージ追加。",
        build: |p, _| {
            let count = attached(Target::This, named(p)?);
            damage(None, bonus_damage(mul(count, p.n(0)?)))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンについている「{card_name}」の数×{n}ダメージぶん、このポケモンのHPを回復する。",
        build: |p, _| {
            effect(Effect::Heal {
                target: Target::This,
                amount: mul(attached(Target::This, named(p)?), p.n(0)?),
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンについている「{card_name}」の数ぶん、相手の山札を上からトラッシュする。",
        build: |p, v| {
            effect(Effect::DiscardDeckTop {
                player: OPPONENT,
                count: attached(Target::This, named(p)?),
                store: v.fresh()?,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場のポケモンについている「{card_name}」を{n}個選び、自分の別のポケモンにつけ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            effect(Effect::move_energy(named(p)?, v.fresh()?, v.fresh()?))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札から「{card_name}」を好きなだけ選び、ベンチに出す。",
        build: |p, v| {
            let selection = Selection::AnyNumber.at_most(Expr::BenchRoom(YOU));
            let bench = Destination::Bench;
            effect(Effect::search_deck(named(p)?, selection, bench, v.fresh()?))
        },
        follow: Follow::Shuffle,
    },
    // 復元ポケモンは、化石の名前のグッズの効果でベンチに出す。
    Phrase {
        key: "自分の山札を下から{n}枚見て、その中から「{card_name}」を{n}枚選び、ベンチに出す。",
        build: |p, v| {
            let selection = exactly(p.n(1)?);
            look(DeckEnd::Bottom, p.n(0)?, named(p)?, selection, v)?.onto_bench()
        },
        follow: Follow::Rest,
    },
];

/// 相手のバトルポケモンが `filter` を満たす。
fn opponents_active(filter: PokemonFilter) -> Cond {
    Cond::Matches(Target::Active(OPPONENT), filter)
}

/// 条件の句の型。
pub(crate) const CONDITIONS: &[Condition] = &[
    // 相手が 2 つのタイプを持つなら、どちらかと同じならよい（公式 Q&A のキュウコンとルカリオ「デュアルアーマー」）。
    Condition {
        key: "相手のバトルポケモンのタイプと同じタイプの基本エネルギーが、このポケモンについている",
        build: |_| {
            let each = TYPES.map(|(_, t)| {
                let basics = attached(Target::This, CardFilter::BasicEnergyOf(t));
                let same = opponents_active(PokemonFilter::OfType(t));
                Cond::And(vec![same, at_least_one(basics)])
            });
            Ok(Cond::Or(each.to_vec()))
        },
    },
    Condition {
        key: "相手のバトルポケモンが抵抗力を持っている",
        build: |_| {
            let active = Target::Active(OPPONENT);
            let resists = TYPES.map(|(_, t)| Cond::Resists(active, t));
            Ok(Cond::Or(resists.to_vec()))
        },
    },
    Condition {
        key: "相手のバトルポケモンに「ポケモンのどうぐ」がついていない",
        build: |_| {
            Ok(not(opponents_active(traits(PokemonTraits {
                with_tool: true,
                ..PokemonTraits::default()
            }))))
        },
    },
    Condition {
        key: "相手のバトルポケモンに、にげるためのエネルギーがない",
        build: |_| {
            let cost = Expr::RetreatCost(Target::Active(OPPONENT));
            Ok(not(at_least_one(cost)))
        },
    },
    Condition {
        key: "このポケモンのHPがまんたんの状態",
        build: |_| Ok(not(at_least_one(Expr::DamageCounters(Target::This)))),
    },
    Condition {
        key: "このポケモンの残りHPが「{n}」",
        build: |p| {
            let left = traits(PokemonTraits {
                remaining_hp: Some((Cmp::Eq, ptcg_engine::Hp(p.n(0)?))),
                ..PokemonTraits::default()
            });
            Ok(Cond::Matches(Target::This, left))
        },
    },
    Condition {
        key: "自分のベンチポケモンが{n}匹いない",
        build: |p| {
            let bench = Expr::PokemonCount(Target::Bench(YOU));
            Ok(not(Cond::Compare(bench, Cmp::Ge, Expr::Const(p.n(0)?))))
        },
    },
];

/// 「」の名前のカードを指す条件の句の型。
pub(crate) const NAMED_CONDITIONS: &[Condition] = &[
    Condition {
        key: "相手のバトルポケモンが「{card_name}」",
        build: |p| Ok(opponents_active(named_pokemon(p)?)),
    },
    Condition {
        key: "自分または相手の場に「{card_name}」がいる",
        build: |p| {
            Ok(Cond::has_pokemon(
                PokemonGroup::BothFields,
                named_pokemon(p)?,
            ))
        },
    },
    Condition {
        key: "前の相手の番に、ワザのダメージで、自分の場の「{card_name}」がきぜつしていた",
        build: |p| Ok(knocked_out_by_attack(named_pokemon(p)?)),
    },
];

fn this(e: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, e)
}

fn on_field(whose: Whose, position: Position, e: ContinuousEffect) -> Passive {
    Passive::new(Recipients::Field(FieldFilter::new(whose, position)), e)
}

fn small(n: u16) -> Result<u8, BuildError> {
    u8::try_from(n).map_err(|_| BuildError::Unsupported("数が大きすぎる"))
}

/// 「〜なら、」の「〜」。
pub(crate) const WHILES: &[While] = &[
    While {
        key: "相手のバトル場にたねポケモンがいる",
        build: |_| {
            let active = FieldFilter::new(Whose::Opponent, Position::Active);
            Ok(PassiveCondition::AtLeast {
                filter: active.of_stage(Stage::Basic),
                count: 1,
            })
        },
    },
    While {
        key: "このポケモンが特殊状態",
        build: |_| {
            let own = FieldFilter::new(Whose::Own, Position::Any);
            Ok(PassiveCondition::Holder(
                own.in_state(FieldState::InAnyCondition),
            ))
        },
    },
];

/// 継続効果の句の型。
pub(crate) const PASSIVES: &[PassivePhrase] = &[
    // 「相手の」と書いていないので、自分の「ポケモンEX」のワザも受けない（公式 Q&A のスイクンとライボルトEX）。
    PassivePhrase {
        key: "このポケモンが使うワザのダメージは「+{n}」される。",
        build: |p| {
            let more = ContinuousEffect::DamageDealt {
                amount: p.params.signed(0)?,
                when: DamageCondition::Always,
            };
            Ok(vec![this(more)])
        },
    },
    PassivePhrase {
        key: "このポケモンは、「ポケモンEX」からワザのダメージや効果を受けない。",
        build: |_| {
            let from = AttackerKind::WithTag(CardTag::OldEx);
            Ok(vec![
                this(ContinuousEffect::NoAttackDamageFrom(from)),
                this(ContinuousEffect::NoAttackEffectsFrom(from)),
            ])
        },
    },
    PassivePhrase {
        key: "自分のサイドの残り枚数が{n}枚・{n}枚・{n}枚のとき、このポケモンはワザが使えない。",
        build: |p| {
            let idle = |index| -> Result<Passive, BuildError> {
                let left = PrizeCondition::OwnExactly(small(p.n(index)?)?);
                Ok(this(ContinuousEffect::Cannot(PokemonAction::Attack))
                    .only_while(PassiveCondition::Prizes(left)))
            };
            Ok(vec![idle(0)?, idle(1)?, idle(2)?])
        },
    },
    PassivePhrase {
        key: "{field}が使うワザの、バトルポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let SlotValue::Field(filter) = p.slot(0)? else {
                return Err(BuildError::Unsupported("{field} ではない変数を引いた"));
            };
            let more = more_to_active(p)?;
            Ok(vec![Passive::new(Recipients::Field(*filter), more)])
        },
    },
    PassivePhrase {
        key: "自分の{kind}（「{card_name}」はのぞく）が使うワザの、バトルポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let others = Recipients::Field(own_kind(p)?.except_named(p.params.card(0)?));
            Ok(vec![Passive::new(others, more_to_active(p)?)])
        },
    },
    PassivePhrase {
        key: "このポケモンが使うワザの、{type}ポケモンへのダメージは「+{n}」される。",
        build: |p| {
            Ok(vec![this(ContinuousEffect::DamageToType {
                amount: p.params.signed(0)?,
                energy_type: p.params.energy_type(0)?,
            })])
        },
    },
    PassivePhrase {
        key: "「{card_name}」がついているおたがいのポケモン全員の弱点は、すべてなくなる。",
        build: |p| {
            let named = EnergyFilter::Named(p.params.card(0)?);
            let both = FieldFilter::new(Whose::Both, Position::Any).with_energy(named);
            Ok(vec![Passive::new(
                Recipients::Field(both),
                ContinuousEffect::NoWeakness,
            )])
        },
    },
    PassivePhrase {
        key: "このポケモンのタイプは、{type}と{type}の2つになる。",
        build: |p| {
            let add = |index| -> Result<Passive, BuildError> {
                Ok(this(ContinuousEffect::AddType(
                    p.params.energy_type(index)?,
                )))
            };
            Ok(vec![add(0)?, add(1)?])
        },
    },
    PassivePhrase {
        key: "相手の場の「プラズマ団」のポケモンの数ぶん、このポケモンが使うワザに必要な無色エネルギーは少なくなる。",
        build: |_| {
            let theirs = FieldFilter::new(Whose::Opponent, Position::Any)
                .tagged(ptcg_engine::TagFilter::With(CardTag::TeamPlasma));
            let less = this(ContinuousEffect::AttackCost(-1));
            Ok(vec![less.per(PassiveCount::Pokemon(theirs))])
        },
    },
    PassivePhrase {
        key: "自分のベンチポケモン全員は、ワザのダメージを受けない。",
        build: |_| {
            let immune = ContinuousEffect::NoAttackDamage(DamageCondition::Always);
            Ok(vec![on_field(Whose::Own, Position::Bench, immune)])
        },
    },
    PassivePhrase {
        key: "{field}が使うワザのダメージは、抵抗力を計算しない。",
        build: |p| {
            let SlotValue::Field(filter) = p.slot(0)? else {
                return Err(BuildError::Unsupported("{field} ではない変数を引いた"));
            };
            let ignores = ContinuousEffect::IgnoresResistance;
            Ok(vec![Passive::new(Recipients::Field(*filter), ignores)])
        },
    },
    PassivePhrase {
        key: "おたがいのポケモン全員の弱点は、すべて「×{n}」としてダメージ計算をする。",
        build: |p| {
            let times = ContinuousEffect::WeaknessTimes(p.n(0)?);
            Ok(vec![on_field(Whose::Both, Position::Any, times)])
        },
    },
    PassivePhrase {
        key: "自分の{type}ポケモンについている「基本{type}エネルギー」は、それぞれ{type}エネルギー{n}個ぶんとしてはたらく。",
        build: |p| {
            let energy_type = p.params.energy_type(1)?;
            if energy_type != p.params.energy_type(2)? {
                return Err(BuildError::Unsupported("働くタイプが違う"));
            }
            let own = FieldFilter::new(Whose::Own, Position::Any);
            let units = ContinuousEffect::BasicEnergyUnits {
                energy_type,
                units: small(p.n(0)?)?,
            };
            let typed = own.of_type(p.params.energy_type(0)?);
            Ok(vec![Passive::new(Recipients::Field(typed), units)])
        },
    },
    // --- ポケモンチェック ---
    PassivePhrase {
        key: "相手のやけどのポケモンは、ポケモンチェックのときにのせるやけどのダメカンの数が{n}個になる。",
        build: |p| {
            let burn = ContinuousEffect::ConditionCounters {
                condition: CounterCondition::Burned,
                change: CounterChange::Become(small(p.n(0)?)?),
            };
            Ok(vec![on_field(Whose::Opponent, Position::Any, burn)])
        },
    },
    PassivePhrase {
        key: "おたがいのどくのポケモン全員は、ポケモンチェックのときにのせるどくのダメカンの数が、それぞれ{n}個ずつ多くなる。",
        build: |p| {
            let poison = ContinuousEffect::ConditionCounters {
                condition: CounterCondition::Poisoned,
                change: CounterChange::More(small(p.n(0)?)?),
            };
            Ok(vec![on_field(Whose::Both, Position::Any, poison)])
        },
    },
    // --- プレイヤー ---
    PassivePhrase {
        key: "おたがいのプレイヤーは、手札から「ACE SPEC」のカードを出して使えない。",
        build: |_| {
            let forbidden = ContinuousEffect::CannotPlayWithTag(CardTag::AceSpec);
            Ok(vec![Passive::new(
                Recipients::Players(Whose::Both),
                forbidden,
            )])
        },
    },
    PassivePhrase {
        key: "相手は手札から特殊エネルギーを出してつけられない。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Players(Whose::Opponent),
                ContinuousEffect::CannotAttachSpecialEnergy,
            )])
        },
    },
    PassivePhrase {
        key: "おたがいのプレイヤーは、手札からポケモンを出して、進化させられない。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Players(Whose::Both),
                ContinuousEffect::CannotEvolveFromHand,
            )])
        },
    },
    PassivePhrase {
        key: "自分の番に、自分が使える「サポート」の枚数は{n}枚になる。",
        build: |p| {
            let limit = ContinuousEffect::SupporterLimit(small(p.n(0)?)?);
            Ok(vec![Passive::new(Recipients::Players(Whose::Own), limit)])
        },
    },
    PassivePhrase {
        key: "相手が手札から「グッズ」を出して使ったとき、自分のポケモン全員は、その効果を受けない。",
        build: |_| {
            let immune = ContinuousEffect::NoTrainerEffects(TrainerKind::Item);
            Ok(vec![on_field(Whose::Own, Position::Any, immune)])
        },
    },
];

/// どうぐの継続効果の句の型。
pub(crate) const TOOL_PASSIVES: &[PassivePhrase] = &[
    PassivePhrase {
        key: "このカードをつけているポケモンは、「プラズマ団」のポケモンになる。",
        build: |_| Ok(vec![this(ContinuousEffect::AddTag(CardTag::TeamPlasma))]),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}が使うワザの、バトルポケモンへのダメージは「+{n}」される。",
        build: |p| holder(p, more_to_active(p)?),
    },
    PassivePhrase {
        key: "このカードをつけている「{card_name}」が使うワザの、バトルポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let named = FieldFilter::new(Whose::Own, Position::Any).named(p.params.card(0)?);
            let more = this(more_to_active(p)?);
            Ok(vec![more.only_while(PassiveCondition::Holder(named))])
        },
    },
    // ワザを使うのはバトルポケモンなので、つけているポケモンが「ポケモンEX」でなければ、効果を受けるのは相手だけ。
    PassivePhrase {
        key: "このカードをつけている{holder}が使うワザの、バトル場の「ポケモンEX」へのダメージは「+{n}」される。",
        build: |p| {
            let more = ContinuousEffect::DamageToOpponentsActiveWithTag {
                amount: p.params.signed(0)?,
                tag: CardTag::OldEx,
            };
            holder(p, more)
        },
    },
    PassivePhrase {
        key: "このカードをつけている「{card_name}」は、エネルギーがついていなくても、ワザを使える。",
        build: |p| {
            let named = FieldFilter::new(Whose::Own, Position::Any).named(p.params.card(0)?);
            let free = this(ContinuousEffect::NoAttackCost);
            Ok(vec![free.only_while(PassiveCondition::Holder(named))])
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}が受けるワザのダメージは「-{n}」される。",
        build: |p| {
            holder(
                p,
                ContinuousEffect::DamageTaken {
                    amount: -p.params.signed(0)?,
                    when: DamageCondition::Always,
                },
            )
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、相手の{attacker}からワザのダメージや効果を受けない。",
        build: |p| {
            let from: AttackerKind = attacker_at(p, 1)?;
            let mut immune = holder(p, ContinuousEffect::NoAttackDamageFromOpponents(from))?;
            immune.extend(holder(
                p,
                ContinuousEffect::NoAttackEffectsFromOpponents(from),
            )?);
            Ok(immune)
        },
    },
    PassivePhrase {
        key: "このカードをつけているポケモンがきぜつしたとき、相手がとるサイドは{n}枚少なくなる。",
        build: |p| {
            Ok(vec![this(ContinuousEffect::PrizesTaken {
                amount: -energies(p.n(0)?)?,
                when: KnockOutCondition::Any,
            })])
        },
    },
];
