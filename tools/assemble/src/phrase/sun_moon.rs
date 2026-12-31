//! サン＆ムーン期のカードで足した句の型（#327）。部品は、ほかの句の型と同じものを使う。

use ptcg_cards::parts::{bonus_damage, effects, times_damage};
use ptcg_engine::{
    CardFilter, CardSource, CardTag, CardZone, Cmp, Cond, ContinuousEffect, DamageCondition,
    DeckEnd, Destination, Duration, Effect, EnergyFilter, EnergyType, Expr, FieldFilter, Flips,
    KnockOutCondition, PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup, PokemonTraits,
    Position, Recipients, Selection, SpecialCondition, Stage, TagFilter, Target, TrainerKind, Var,
    Whose,
};

use super::field::{damaged, for_each, own_discard, place};
use super::usage::{any_of, single_kind, to};
use super::{
    BENCH_NOTE, Bound, BuildError, Condition, Follow, Phrase, Piece, Vars, at_least_one, at_most,
    attach_chosen_among, attach_from_pile, attach_to_this, attachable, by_heads, choose_pokemon,
    damage, discard_all, effect, energy_filter, exactly, first_movable, hand, hand_of, hit_chosen,
    hit_chosen_by, lasting, look_at_hand, move_chosen, mul, not, only_one, return_and_shuffle,
    times, units, up_to, usable, without_printed,
};
use crate::slot::{count_kind, has_kind, special_energy, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

fn zone(player: PlayerSpec, zone: CardZone) -> CardSource {
    CardSource::Zone { player, zone }
}

fn sum_of(of: impl Fn(PlayerSpec) -> Expr) -> Expr {
    Expr::Add(Box::new(of(YOU)), Box::new(of(OPPONENT)))
}

fn prizes_left() -> Expr {
    sum_of(Expr::PrizesRemaining)
}

fn pokemon_on(player: PlayerSpec) -> Expr {
    Expr::PokemonCount(Target::Field(player))
}

/// 次の相手の番、相手にかかる効果。
fn forbid(effects: impl IntoIterator<Item = ContinuousEffect>) -> Result<Piece, BuildError> {
    let forbid = |e| Effect::ApplyContinuousToPlayer {
        player: OPPONENT,
        recipients: Recipients::Players(Whose::Own),
        effect: e,
        duration: Duration::OpponentsNextTurn,
        per: None,
    };
    effect(Effect::seq(effects.into_iter().map(forbid)))
}

/// `target` のポケモンと、ついているすべてのカードを、`to` に動かす。
fn remove(target: Target, to: Destination, vars: &mut Vars) -> Result<Effect, BuildError> {
    let store = vars.fresh()?;
    let collect = Effect::CollectPokemon { target, store };
    let go = if to == Destination::DeckTop {
        return_and_shuffle(OPPONENT, store)
    } else {
        Effect::MoveCards { cards: store, to }
    };
    Ok(Effect::seq([collect, go]))
}

/// `group` の `filter` のポケモンを `count` 匹選び、ついているすべてのカードと、`to` に動かす。
fn remove_chosen(
    group: PokemonGroup,
    filter: PokemonFilter,
    count: u16,
    to: Destination,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let chosen = vars.fresh()?;
    effect(Effect::seq([
        choose_pokemon(group, filter, count, chosen),
        remove(Target::Chosen(chosen), to, vars)?,
    ]))
}

/// `target` についている `filter` のエネルギーをすべてトラッシュする。
fn strip_energies(
    target: impl Fn(PlayerSpec) -> Target,
    filter: &CardFilter,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let stores = [(YOU, vars.fresh()?), (OPPONENT, vars.fresh()?)];
    effect(Effect::seq(stores.map(|(player, store)| {
        discard_all(CardSource::Attached(target(player)), filter.clone(), store)
    })))
}

/// 相手の `target` についているエネルギーを、すべて相手の山札にもどして切る。
fn return_energies(target: Target, vars: &mut Vars) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    effect(Effect::seq([
        Effect::CollectCards {
            from: CardSource::Attached(target),
            filter: CardFilter::Any,
            store,
        },
        return_and_shuffle(OPPONENT, store),
    ]))
}

/// 相手の手札を見て、`filter` のカードを選び、`to` に動かす。
fn from_opponents_hand(
    filter: CardFilter,
    count: u16,
    to: Destination,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let (seen, store) = (vars.fresh()?, vars.fresh()?);
    let choose = Effect::ChooseCards {
        chooser: YOU,
        from: hand_of(OPPONENT),
        filter,
        selection: exactly(count),
        store,
    };
    let go = if to == Destination::DeckTop {
        return_and_shuffle(OPPONENT, store)
    } else {
        Effect::MoveCards { cards: store, to }
    };
    effect(Effect::seq([look_at_hand(seen), choose, go]))
}

/// 自分のトラッシュから、合わせて `count` 枚選ぶ。
fn choose_discarded(filter: CardFilter, selection: Selection, store: Var) -> Effect {
    Effect::ChooseCards {
        chooser: YOU,
        from: own_discard(),
        filter,
        selection,
        store,
    }
}

/// 自分の `group` の `filter` のポケモンを 1 匹選び、HP を回復する。
fn heal_chosen(
    filter: PokemonFilter,
    amount: u16,
    conditions: bool,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    let target = Target::Chosen(store);
    let mut steps = vec![
        choose_pokemon(PokemonGroup::Field(YOU), filter, 1, store),
        Effect::Heal {
            target,
            amount: Expr::Const(amount),
        },
    ];
    if conditions {
        steps.push(Effect::RecoverConditions { target });
    }
    effect(Effect::seq(steps))
}

fn holding(energy: EnergyFilter) -> Result<PokemonFilter, BuildError> {
    damaged(traits(PokemonTraits {
        energy: Some(energy),
        ..PokemonTraits::default()
    }))
}

/// `from` のポケモンから、のっているダメカンを `each` 個まで取り除き、`to` にのせる。
fn shift_counters(
    from: Target,
    each: Expr,
    to: Target,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    effect(Effect::seq([
        Effect::RemoveDamageCounters {
            target: from,
            count: each,
            store,
        },
        place(to, Expr::Count(store)),
    ]))
}

fn flip_coins(count: u16, store: Var) -> Effect {
    Effect::FlipCoins {
        player: YOU,
        flips: Flips::Times(Expr::Const(count)),
        store,
    }
}

/// 自分の山札を上から `count` 枚トラッシュし、その中の `filter` を集める。
fn mill_for(filter: CardFilter, count: u16, vars: &mut Vars) -> Result<(Effect, Var), BuildError> {
    let (discarded, found) = (vars.fresh()?, vars.fresh()?);
    let mill = Effect::seq([
        Effect::DiscardDeckTop {
            player: YOU,
            count: Expr::Const(count),
            store: discarded,
        },
        Effect::CollectCards {
            from: CardSource::Chosen(discarded),
            filter,
            store: found,
        },
    ]);
    Ok((mill, found))
}

/// 自分のポケモンについている `filter` のエネルギーを選び、枚数でダメージを決めて、ダメージのあとに `to` に
/// 動かすか、`None` ならこのポケモンにつけ替える。
/// あとに行う理由は [`super::Discarded`] と同じ。
fn spend(
    from: Target,
    filter: CardFilter,
    selection: Selection,
    unit: u16,
    to: Option<Destination>,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    let choose = Effect::ChooseCards {
        chooser: YOU,
        from: CardSource::Attached(from),
        filter,
        selection,
        store,
    };
    let spent = match to {
        Some(to) => Effect::MoveCards { cards: store, to },
        None => Effect::AttachEnergy {
            cards: store,
            to: Target::This,
        },
    };
    let parts = times_damage(Expr::Count(store), unit).and(effects(spent));
    Ok(Piece::Damage {
        first: Some(first_movable(choose, store, to)),
        parts: Box::new(parts),
        may_choose_none: true,
    })
}

/// 自分の場のポケモンについている、どちらかのタイプの基本エネルギー。
fn either_basic(p: &Bound) -> Result<CardFilter, BuildError> {
    let first = CardFilter::BasicEnergyOf(p.params.energy_type(0)?);
    Ok(first.or(CardFilter::BasicEnergyOf(p.params.energy_type(1)?)))
}

/// 山札から `count` 枚まで選び、`to` に動かす。
fn search_up_to(
    filter: CardFilter,
    count: Expr,
    to: Destination,
    shown: bool,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let (most, store) = (Selection::UpTo(count.clone()), vars.fresh()?);
    let search = if shown {
        Effect::search_deck_revealed(filter, most, to, store)
    } else {
        Effect::search_deck(filter, most, to, store)
    };
    effect(Effect::when(at_least_one(count), search))
}

/// `from` のポケモン 1 匹から、のっているダメカンを `count` 個、`from` の別の 1 匹にのせ替える。
fn shift_to_another(from: PokemonGroup, count: u16, vars: &mut Vars) -> Result<Piece, BuildError> {
    let (source, removed, to) = (vars.fresh()?, vars.fresh()?, vars.fresh()?);
    let another = Expr::PokemonMatching {
        from,
        filter: PokemonFilter::Any,
    };
    effect(Effect::when(
        Cond::Compare(another, Cmp::Ge, Expr::Const(2)),
        Effect::seq([
            choose_pokemon(from, PokemonFilter::Damaged, 1, source),
            Effect::RemoveDamageCounters {
                target: Target::Chosen(source),
                count: Expr::Const(count),
                store: removed,
            },
            choose_pokemon(from, PokemonFilter::Other(source), 1, to),
            place(Target::Chosen(to), Expr::Count(removed)),
        ]),
    ))
}

/// 相手のトラッシュから、好きなカードを `count` 枚選び、`to` に動かす。
fn from_opponents_discard(
    count: Expr,
    to: Destination,
    shown: bool,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let cards = vars.fresh()?;
    let go = if shown {
        Effect::MoveCardsRevealed { cards, to }
    } else {
        Effect::MoveCards { cards, to }
    };
    effect(Effect::seq([
        Effect::ChooseCards {
            chooser: YOU,
            from: zone(OPPONENT, CardZone::Discard),
            filter: CardFilter::Any,
            selection: Selection::Exactly(count),
            store: cards,
        },
        go,
    ]))
}

fn extra_count(p: &Bound) -> Result<u8, BuildError> {
    u8::try_from(p.n(0)?).map_err(|_| BuildError::Unsupported("エネルギーが多すぎる"))
}

/// 追加で、`count` 種類のタイプのエネルギーが 1 個ずつついている。
fn each_extra(p: &Bound, count: usize) -> Result<Cond, BuildError> {
    let types: Result<Vec<_>, _> = (0..count).map(|i| p.params.energy_type(i)).collect();
    Ok(Cond::EnergiesOverCostOfEach(types?))
}

/// 句の型。
pub(crate) const PHRASES: &[Phrase] = &[
    Phrase {
        key: "相手の場のポケモンについている「ポケモンのどうぐ」を{n}枚選び、トラッシュする。",
        build: |p, v| {
            let tools = CardSource::Tools(Target::Field(OPPONENT));
            let to = Destination::Discard;
            effect(move_chosen(
                tools,
                CardFilter::Any,
                exactly(p.n(0)?),
                to,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のポケモン全員のHPを、それぞれすべて回復する。",
        build: |_, _| effect(super::usage::heal_all(Target::Field(YOU))),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュにあるカードをすべて山札にもどして切る。",
        build: |_, v| {
            let all = v.fresh()?;
            let gather = Effect::CollectCards {
                from: own_discard(),
                filter: CardFilter::Any,
                store: all,
            };
            effect(Effect::seq([gather, return_and_shuffle(YOU, all)]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のベンチポケモン全員と、そのポケモンについているすべてのカードを、相手の山札にもどして切る。",
        build: |_, v| {
            let bench = Target::Bench(OPPONENT);
            effect(remove(bench, Destination::DeckTop, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "新しく出てきたポケモンを{condition}と{condition}と{condition}にする。",
        build: |p, _| {
            let target = Target::Active(OPPONENT);
            let apply =
                |i| Ok::<_, BuildError>(Effect::apply_condition(target, p.params.condition(i)?));
            effect(Effect::seq([apply(0)?, apply(1)?, apply(2)?]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから好きなカードを{n}枚選び、相手に見せて、好きな順番に入れ替えて、山札の下にもどす。",
        build: |p, v| {
            let (chosen, ordered) = (v.fresh()?, v.fresh()?);
            effect(Effect::seq([
                choose_discarded(CardFilter::Any, exactly(p.n(0)?), chosen),
                Effect::Reveal { cards: chosen },
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Chosen(chosen),
                    filter: CardFilter::Any,
                    selection: Selection::All,
                    store: ordered,
                },
                Effect::MoveCards {
                    cards: ordered,
                    to: Destination::DeckBottom,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチのドラゴンタイプのたねポケモン全員に、トラッシュにある基本エネルギーを{n}枚ずつつける。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let dragons = traits(PokemonTraits {
                energy_type: Some(EnergyType::Dragon),
                stage: Some(Stage::Basic),
                ..PokemonTraits::default()
            });
            let bench = PokemonGroup::Bench(YOU);
            effect(super::usage::attach_one_to_each(
                own_discard(),
                CardFilter::BasicEnergy,
                bench,
                dragons,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の山札を上から{n}枚見て、どちらか1枚をトラッシュし、残りのカードは山札の上にもどす。",
        build: |p, v| {
            let (looked, chosen) = (v.fresh()?, v.fresh()?);
            effect(Effect::seq([
                Effect::LookAtDeckTop {
                    player: OPPONENT,
                    count: Expr::Const(p.n(0)?),
                    store: looked,
                },
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Looked(looked),
                    filter: CardFilter::Any,
                    selection: exactly(1),
                    store: chosen,
                },
                Effect::MoveCards {
                    cards: chosen,
                    to: Destination::Discard,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいのトラッシュにあるたねポケモンをそれぞれ{n}枚選び、持ち主のベンチに出す。",
        build: |p, v| {
            let mut steps = Vec::new();
            for player in [YOU, OPPONENT] {
                let store = v.fresh()?;
                let choose = Effect::ChooseCards {
                    chooser: YOU,
                    from: zone(player, CardZone::Discard),
                    filter: CardFilter::BasicPokemon.and(CardFilter::CanBeBenched),
                    selection: exactly(p.n(0)?),
                    store,
                };
                let put = Effect::MoveCards {
                    cards: store,
                    to: Destination::Bench,
                };
                steps.push(Effect::when(
                    at_least_one(Expr::BenchRoom(player)),
                    Effect::seq([choose, put]),
                ));
            }
            effect(Effect::seq(steps))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいのバトルポケモンについているカードを、すべてトラッシュする。",
        build: |_, v| {
            let mut steps = Vec::new();
            for player in [YOU, OPPONENT] {
                let active = Target::Active(player);
                for from in [CardSource::Tools(active), CardSource::Attached(active)] {
                    steps.push(discard_all(from, CardFilter::Any, v.fresh()?));
                }
            }
            effect(Effect::seq(steps))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュにある{type}エネルギーをすべて、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let energy = attachable(CardZone::Discard, energy);
            let (cards, one, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            effect(Effect::seq([
                choose_discarded(energy, Selection::All, cards),
                Effect::attach_freely_among(cards, field, PokemonFilter::Any, one, pokemon),
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- ダメカン（続き） ---
    Phrase {
        key: "おたがいの場のポケモンにのっているダメカンを{n}個、おたがいの場の別のポケモンにのせ替える。",
        build: |p, v| shift_to_another(PokemonGroup::BothFields, p.n(0)?, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場のポケモンにのっているダメカンを{n}個選び、自分の別のポケモンにのせ替える。",
        build: |p, v| shift_to_another(PokemonGroup::Field(YOU), p.n(0)?, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場のポケモン1匹にのっているダメカンを{n}個、自分の別のポケモン1匹にのせ替える。",
        build: |p, v| shift_to_another(PokemonGroup::Field(YOU), p.n(0)?, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ダメカン{n}個を、相手の「ポケモンGX・EX」に好きなようにのせる。",
        build: |p, v| {
            let one = v.fresh()?;
            let from = PokemonGroup::Field(OPPONENT);
            let tagged = PokemonFilter::WithTag(CardTag::GxOrOldEx);
            effect(Effect::when(
                Cond::has_pokemon(from, tagged),
                Effect::Repeat {
                    times: Expr::Const(p.n(0)?),
                    body: Box::new(Effect::seq([
                        choose_pokemon(from, tagged, 1, one),
                        place(Target::Chosen(one), Expr::Const(1)),
                    ])),
                },
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "「ポケモンのどうぐ」がついている相手のポケモン全員に、それぞれダメカンを{n}個のせる。",
        build: |p, v| {
            let store = v.fresh()?;
            let with_tool = traits(PokemonTraits {
                with_tool: true,
                ..PokemonTraits::default()
            });
            effect(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(OPPONENT),
                    filter: with_tool,
                    store,
                },
                place(Target::Chosen(store), Expr::Const(p.n(0)?)),
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- 相手の手札とトラッシュ（続き） ---
    Phrase {
        key: "相手の手札を見て、その中から{cards}を{n}枚選び、相手のベンチに出す。",
        build: |p, v| {
            let filter = p.cards(0)?;
            effect(super::cards::invite(filter, exactly(p.n(0)?), v.fresh()?))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見て、その枚数が{n}枚になるまでトラッシュする。",
        build: |p, v| {
            let (seen, store) = (v.fresh()?, v.fresh()?);
            let more = Expr::Sub(Box::new(hand(OPPONENT)), Box::new(Expr::Const(p.n(0)?)));
            effect(Effect::seq([
                look_at_hand(seen),
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(OPPONENT),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(more),
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::Discard,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のトラッシュにある好きなカードを{n}枚、相手に見せて、相手の山札の下にもどす。",
        build: |p, v| {
            let count = Expr::Const(p.n(0)?);
            from_opponents_discard(count, Destination::DeckBottom, true, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のトラッシュにある好きなカードを{n}枚、相手の手札にもどす。",
        build: |p, v| {
            let count = Expr::Const(p.n(0)?);
            from_opponents_discard(count, Destination::Hand, false, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{count}ぶん、相手のトラッシュにある好きなカードを、ロストゾーンに置く。",
        build: |p, v| {
            let count = p.count(0)?.expr(&p.params)?;
            from_opponents_discard(count, Destination::LostZone, false, v)
        },
        follow: Follow::Nothing,
    },
    // --- 手札と山札（続き） ---
    Phrase {
        key: "自分の場の{kind}の数×{n}枚ぶん、山札を引く。",
        build: |p, _| {
            let count = count_kind(PokemonGroup::Field(YOU), p.kind(0)?);
            effect(super::usage::draw(YOU, mul(count, p.n(0)?)))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札から{cards}を{n}枚までトラッシュし、その枚数×{n}枚、自分の山札を引く。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(YOU),
                    filter: p.cards(0)?,
                    selection: Selection::Between(Expr::Const(1), Expr::Const(p.n(0)?)),
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::Discard,
                },
                super::usage::draw(YOU, mul(Expr::Count(store), p.n(1)?)),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚トラッシュし、その中にある{cards}をすべて、相手に見せて、手札に加える。",
        build: |p, v| {
            let (mill, cards) = mill_for(p.cards(0)?, p.n(0)?, v)?;
            let to = Destination::Hand;
            effect(Effect::seq([mill, Effect::MoveCardsRevealed { cards, to }]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を下から{n}枚見て、その中からカードを{n}枚選び、手札に加える。",
        build: |p, v| {
            let selection = exactly(p.n(1)?);
            super::usage::look(DeckEnd::Bottom, p.n(0)?, CardFilter::Any, selection, v)?
                .into_hand(false)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュにあるポケモンと「ポケモンのどうぐ」を{n}枚ずつ、相手に見せて、山札にもどして切る。",
        build: |p, v| {
            let (pokemon, tools) = (v.fresh()?, v.fresh()?);
            let count = exactly(p.n(0)?);
            effect(Effect::seq([
                choose_discarded(CardFilter::Pokemon, count.clone(), pokemon),
                choose_discarded(CardFilter::Trainer(TrainerKind::Tool), count, tools),
                Effect::Reveal { cards: pokemon },
                Effect::Reveal { cards: tools },
                Effect::MoveCards {
                    cards: pokemon,
                    to: Destination::DeckTop,
                },
                Effect::MoveCards {
                    cards: tools,
                    to: Destination::DeckTop,
                },
                Effect::when(
                    at_least_one(Expr::Add(
                        Box::new(Expr::Count(pokemon)),
                        Box::new(Expr::Count(tools)),
                    )),
                    Effect::ShuffleDeck { player: YOU },
                ),
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- 場のカード（続き） ---
    Phrase {
        key: "自分の場のポケモンについている「ポケモンのどうぐ」を{n}枚、手札にもどす。",
        build: |p, v| {
            effect(move_chosen(
                CardSource::Tools(Target::Field(YOU)),
                CardFilter::Any,
                exactly(p.n(0)?),
                Destination::Hand,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のバトル場の{kind}をベンチポケモンと入れ替える。",
        build: |p, v| {
            let matches = Cond::Matches(Target::Active(YOU), single_kind(p, 0)?);
            effect(Effect::when(matches, Effect::switch_own_active(v.fresh()?)))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "残りHPが「{n}」以下の自分のポケモン{n}匹のHPを「{n}」回復する。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            let weak = traits(PokemonTraits {
                damaged: true,
                remaining_hp: Some((Cmp::Le, ptcg_engine::Hp(p.n(0)?))),
                ..PokemonTraits::default()
            });
            heal_chosen(weak, p.n(2)?, false, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、{field}は、相手のポケモンからワザのダメージを受けない。",
        build: |p, _| {
            let from = DamageCondition::OpponentsPokemon;
            effect(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: super::usage::own_field(p, 0)?,
                effect: ContinuousEffect::NoAttackDamage(from),
                duration: Duration::OpponentsNextTurn,
                per: None,
            })
        },
        follow: Follow::Nothing,
    },
    // --- 特殊状態と勝敗（続き） ---
    Phrase {
        key: "どく・やけど・ねむり・こんらんの中から{n}つを選び、相手のバトルポケモンをその特殊状態にする。",
        build: |p, _| {
            only_one(p.n(0)?)?;
            effect(crate::whole::sword_shield::one_condition(&[
                SpecialCondition::Poisoned,
                SpecialCondition::Burned,
                SpecialCondition::Asleep,
                SpecialCondition::Confused,
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札が{n}枚なら、相手のバトルポケモンを{condition}にする。",
        build: |p, _| {
            let exact = Cond::Compare(hand(YOU), Cmp::Eq, Expr::Const(p.n(0)?));
            let apply = Effect::apply_condition(Target::Active(OPPONENT), p.params.condition(0)?);
            effect(Effect::when(exact, apply))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "この対戦は自分の勝ちになる。",
        build: |_, _| effect(Effect::WinGame { player: YOU }),
        follow: Follow::Nothing,
    },
    // --- ワザを使える条件 ---
    Phrase {
        key: "このワザは、自分のサイドの残り枚数が、相手のサイドの残り枚数より多いときにしか使えない。",
        build: |_, _| {
            let more = Expr::PrizesRemaining(YOU);
            usable(Cond::Compare(
                more,
                Cmp::Gt,
                Expr::PrizesRemaining(OPPONENT),
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザは、自分のサイドの残り枚数が、相手より{n}枚以上多いときにしか使えない。",
        build: |p, _| {
            let least = Expr::Add(
                Box::new(Expr::PrizesRemaining(OPPONENT)),
                Box::new(Expr::Const(p.n(0)?)),
            );
            usable(Cond::Compare(Expr::PrizesRemaining(YOU), Cmp::Ge, least))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザは、おたがいのサイドの残り枚数の合計が、{n}枚以下のときにしか使えない。",
        build: |p, _| usable(at_most(prizes_left(), p.n(0)?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザは、このポケモンにダメカンがのっているときにしか使えない。",
        build: |_, _| usable(at_least_one(Expr::DamageCounters(Target::This))),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザは、自分のベンチに{type}と{type}と{type}ポケモンがいるときにしか使えない。",
        build: |p, _| {
            let on = |index| -> Result<Cond, BuildError> {
                let of_type = PokemonFilter::OfType(p.params.energy_type(index)?);
                Ok(Cond::has_pokemon(PokemonGroup::Bench(YOU), of_type))
            };
            usable(Cond::And(vec![on(0)?, on(1)?, on(2)?]))
        },
        follow: Follow::Nothing,
    },
    // --- エネルギーをつける、つけ替える ---
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let sel = exactly(p.n(0)?);
            let own = PokemonGroup::Field(YOU);
            effect(super::attach_freely_from(
                CardZone::Discard,
                p,
                sel,
                own,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚選び、ベンチポケモンに好きなようにつける。",
        build: |p, v| {
            let sel = exactly(p.n(0)?);
            let bench = PokemonGroup::Bench(YOU);
            effect(super::attach_freely_from(
                CardZone::Discard,
                p,
                sel,
                bench,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚選び、{to}に好きなようにつける。",
        build: |p, v| {
            let (group, among) = to(p, 1)?;
            let sel = exactly(p.n(0)?);
            let discard = CardZone::Discard;
            effect(super::attach_freely_among(
                discard, p, sel, group, among, v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を、{count}ぶん選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let sel = Selection::Exactly(p.count(1)?.expr(&p.params)?);
            let own = PokemonGroup::Field(YOU);
            effect(super::attach_freely_from(
                CardZone::Discard,
                p,
                sel,
                own,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を好きなだけ選び、このポケモンにつける。",
        build: |p, v| {
            let any = Selection::AnyNumber;
            effect(attach_to_this(CardZone::Discard, p, any, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{pile}から{cards}を{n}枚選び、{mine}{n}匹につける。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            effect(attach_from_pile(p, exactly(p.n(0)?), v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚選び、バトルポケモンにつける。",
        build: |p, v| {
            let filter = attachable(CardZone::Discard, energy_filter(p, 0)?);
            effect(attach_chosen_among(
                own_discard(),
                filter,
                exactly(p.n(0)?),
                PokemonGroup::Active(YOU),
                PokemonFilter::Any,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチポケモンについている{energy}を好きなだけ選び、このポケモンにつけ替える。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Attached(Target::Bench(YOU)),
                    filter: p.cards(0)?,
                    selection: Selection::AnyNumber,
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
    Phrase {
        key: "自分のベンチポケモンについている{energy}を好きなだけ選び、このポケモンにつけ替え、その枚数×{n}ダメージ。",
        build: |p, v| {
            let (bench, any) = (Target::Bench(YOU), Selection::AnyNumber);
            spend(bench, p.cards(0)?, any, p.n(0)?, None, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚トラッシュし、その中にある{energy_kind}をすべて、このポケモンにつける。",
        build: |p, v| {
            let (mill, cards) = mill_for(p.cards(0)?, p.n(0)?, v)?;
            let to = Target::This;
            effect(Effect::seq([mill, Effect::AttachEnergy { cards, to }]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚トラッシュし、その中にある{energy_kind}をすべて、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let (mill, cards) = mill_for(p.cards(0)?, p.n(0)?, v)?;
            let (card, pokemon) = (v.fresh()?, v.fresh()?);
            let (own, any) = (PokemonGroup::Field(YOU), PokemonFilter::Any);
            effect(Effect::seq([
                mill,
                Effect::attach_freely_among(cards, own, any, card, pokemon),
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- トラッシュと手札 ---
    Phrase {
        key: "自分のトラッシュから{sum}を合計{n}枚選び、相手に見せて、手札に加える。",
        build: |p, v| {
            effect(Effect::take_cards(
                CardZone::Discard,
                any_of(p, 0)?,
                exactly(p.n(0)?),
                Destination::Hand,
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{sum}を合計{n}枚選び、相手に見せて、山札にもどして切る。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                choose_discarded(any_of(p, 0)?, exactly(p.n(0)?), store),
                return_and_shuffle(YOU, store),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札の上にもどす。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            effect(move_chosen(
                own_discard(),
                p.cards(0)?,
                exactly(1),
                Destination::DeckTop,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "コインを{n}回投げ、オモテの数ぶん、自分のトラッシュから{cards}を選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let coins = v.fresh()?;
            effect(Effect::seq([
                flip_coins(p.n(0)?, coins),
                Effect::take_cards(
                    CardZone::Discard,
                    p.cards(0)?,
                    Selection::Exactly(Expr::Heads(coins)),
                    Destination::Hand,
                    v.fresh()?,
                ),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札を{n}枚、ロストゾーンに置く。",
        build: |p, v| {
            effect(move_chosen(
                hand_of(YOU),
                CardFilter::Any,
                exactly(p.n(0)?),
                Destination::LostZone,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札から{cards}を{n}枚選び、ロストゾーンに置く。",
        build: |p, v| {
            effect(move_chosen(
                hand_of(YOU),
                p.cards(0)?,
                exactly(p.n(0)?),
                Destination::LostZone,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    // --- 山札 ---
    Phrase {
        key: "{count}ぶんまで、自分の山札から{cards}を選び、手札に加える。",
        build: |p, v| {
            let most = p.count(0)?.expr(&p.params)?;
            search_up_to(p.cards(1)?, most, Destination::Hand, false, v)
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "{count}ぶんまで、自分の山札から{cards}を選び、ベンチに出す。",
        build: |p, v| {
            let most = p.count(0)?.expr(&p.params)?;
            search_up_to(p.cards(1)?, most, Destination::Bench, false, v)
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "{coins}オモテの数ぶんまで、自分の山札から{cards}を選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let filter = p.cards(1)?;
            by_heads(p, v, |heads, v| {
                let most = Selection::UpTo(heads.clone());
                let hand = Destination::Hand;
                let search = Effect::search_deck_revealed(filter, most, hand, v.fresh()?);
                Ok(Effect::when(at_least_one(heads), search))
            })
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "{coins}オモテの数ぶん、自分の山札から{cards}を選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let filter = p.cards(1)?;
            by_heads(p, v, |heads, v| {
                let all = Selection::Exactly(heads.clone());
                let hand = Destination::Hand;
                let search = Effect::search_deck_revealed(filter, all, hand, v.fresh()?);
                Ok(Effect::when(at_least_one(heads), search))
            })
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "相手に相手自身の山札を切らせる。",
        build: |_, _| effect(Effect::ShuffleDeck { player: OPPONENT }),
        follow: Follow::Nothing,
    },
    // --- 進化 ---
    Phrase {
        key: "自分のベンチのたねポケモン全員からそれぞれ進化するカードを、自分の山札から{n}枚ずつ選び、それぞれにのせて進化させる。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let basics = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Bench(YOU),
                    filter: PokemonFilter::OfStage(ptcg_engine::Stage::Basic),
                    store: basics,
                },
                super::evolve_each(basics, v)?,
            ]))
        },
        follow: Follow::Shuffle,
    },
    // --- 相手の番 ---
    Phrase {
        key: "次の相手の番、相手は手札からトレーナーズを出して使えない。",
        build: |_, _| {
            forbid(
                [
                    TrainerKind::Item,
                    TrainerKind::Tool,
                    TrainerKind::Supporter,
                    TrainerKind::Stadium,
                ]
                .map(ContinuousEffect::CannotPlay),
            )
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、相手は手札から特殊エネルギーを出してつけられない。",
        build: |_, _| forbid([ContinuousEffect::CannotAttachSpecialEnergy]),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、相手は手札からスタジアムを出せない。",
        build: |_, _| forbid([ContinuousEffect::CannotPlay(TrainerKind::Stadium)]),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、相手は手札から、「ポケモンのどうぐ」「特殊エネルギー」を出してつけられず「スタジアム」も出せない。",
        build: |_, _| {
            forbid([
                ContinuousEffect::CannotPlay(TrainerKind::Tool),
                ContinuousEffect::CannotAttachSpecialEnergy,
                ContinuousEffect::CannotPlay(TrainerKind::Stadium),
            ])
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、相手のポケモン全員は、ワザが使えない。",
        build: |_, _| {
            effect(Effect::ApplyContinuousToPlayer {
                player: OPPONENT,
                recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                effect: ContinuousEffect::Cannot(PokemonAction::Attack),
                duration: Duration::OpponentsNextTurn,
                per: None,
            })
        },
        follow: Follow::RequiredNote("（新しく出したポケモンも含む。）"),
    },
    Phrase {
        key: "次の相手の番、このポケモンがきぜつしても、相手はサイドをとれない。",
        build: |_, _| {
            let none = ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any);
            lasting(Target::This, none, Duration::OpponentsNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このワザを受けたポケモンのHPは、回復しない。",
        build: |_, _| {
            let duration = Duration::OpponentsNextTurn;
            lasting(Target::Active(OPPONENT), ContinuousEffect::NoHeal, duration)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「+{n}」される。",
        build: |p, _| {
            let more = ContinuousEffect::DamageTaken {
                amount: p.params.signed(0)?,
                when: ptcg_engine::DamageCondition::Always,
            };
            lasting(Target::This, more, Duration::OpponentsNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このワザを受けたポケモンが使うワザのダメージは「+{n}」される。",
        build: |p, _| {
            let more = ContinuousEffect::DamageDealt {
                amount: p.params.signed(0)?,
                when: ptcg_engine::DamageCondition::Always,
            };
            lasting(Target::Active(OPPONENT), more, Duration::OpponentsNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の自分の番、このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_, _| {
            let free = ContinuousEffect::NoRetreatCost;
            lasting(Target::This, free, Duration::OwnNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このポケモンがワザのダメージを受けてきぜつするとき、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。",
        build: |_, _| survive(false),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番、このポケモンのHPがまんたんの状態で、このポケモンがワザのダメージを受けてきぜつするとき、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。",
        build: |_, _| survive(true),
        follow: Follow::Nothing,
    },
    // --- 場のポケモンとカードを動かす ---
    Phrase {
        key: "相手のポケモン{n}匹と、ついているすべてのカードを、相手の山札にもどして切る。",
        build: |p, v| {
            let (field, any) = (PokemonGroup::Field(OPPONENT), PokemonFilter::Any);
            remove_chosen(field, any, p.n(0)?, Destination::DeckTop, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ダメカンがのっている相手のベンチポケモン{n}匹と、ついているすべてのカードを、山札にもどして切る。",
        build: |p, v| {
            let (bench, hurt) = (PokemonGroup::Bench(OPPONENT), PokemonFilter::Damaged);
            remove_chosen(bench, hurt, p.n(0)?, Destination::DeckTop, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のベンチポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、相手の手札にもどす。",
        build: |p, v| {
            let (bench, any) = (PokemonGroup::Bench(OPPONENT), PokemonFilter::Any);
            remove_chosen(bench, any, p.n(0)?, Destination::Hand, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンと、ついているすべてのカードを、ロストゾーンに置く。",
        build: |_, v| {
            let lost = Destination::LostZone;
            effect(remove(Target::Active(OPPONENT), lost, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の場のポケモンについているエネルギーを、すべて山札にもどして切る。",
        build: |_, v| return_energies(Target::Field(OPPONENT), v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンについているエネルギーを、すべて山札にもどして切る。",
        build: |_, v| return_energies(Target::Active(OPPONENT), v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいのバトルポケモンについているエネルギーを、すべてトラッシュする。",
        build: |_, v| strip_energies(Target::Active, &CardFilter::Any, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいの場のポケモンについている特殊エネルギーを、すべてトラッシュする。",
        build: |_, v| strip_energies(Target::Field, &special_energy(), v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の場のポケモンについている特殊エネルギーを、すべてトラッシュする。",
        build: |_, v| {
            let from = CardSource::Attached(Target::Field(OPPONENT));
            effect(discard_all(from, special_energy(), v.fresh()?))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のポケモン全員についているエネルギーをそれぞれ{n}個ずつ選び、トラッシュする。",
        build: |p, v| {
            let (field, any) = (PokemonGroup::Field(OPPONENT), PokemonFilter::Any);
            let count = p.n(0)?;
            effect(for_each(field, any, v, |each, v| {
                let from = CardSource::Attached(each);
                let discard = Destination::Discard;
                move_chosen(from, CardFilter::Any, units(count), discard, v)
            })?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンについている「ポケモンのどうぐ」を、トラッシュする。",
        build: |_, v| {
            let tools = CardSource::Tools(Target::This);
            effect(discard_all(tools, CardFilter::Any, v.fresh()?))
        },
        follow: Follow::Nothing,
    },
    // 1 枚で両方のタイプとして働くエネルギーは、どちらか 1 個として選ぶ。
    Phrase {
        key: "このポケモンについている{type}エネルギーと{type}エネルギーを、{n}個ずつトラッシュする。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let types = vec![p.params.energy_type(0)?, p.params.energy_type(1)?];
            effect(move_chosen(
                CardSource::Attached(Target::This),
                CardFilter::Any,
                Selection::OneOfEach(types),
                Destination::Discard,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のベンチポケモンについているエネルギーを{n}個選び、相手の別のポケモンにつけ替える。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let field = PokemonGroup::Field(OPPONENT);
            let from = Target::Bench(OPPONENT);
            effect(super::field::move_opponents_energy(from, field, v)?)
        },
        follow: Follow::Nothing,
    },
    // --- 相手の手札 ---
    Phrase {
        key: "相手の手札を見て、その中にある{cards}を、すべてトラッシュする。",
        build: |p, v| {
            let (seen, store) = (v.fresh()?, v.fresh()?);
            effect(Effect::seq([
                look_at_hand(seen),
                discard_all(hand_of(OPPONENT), p.cards(0)?, store),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見て、その中にある{cards}を{n}枚、相手の山札にもどして切る。",
        build: |p, v| from_opponents_hand(p.cards(0)?, p.n(0)?, Destination::DeckTop, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見て、その中にあるカードを{n}枚、相手の山札にもどして切る。",
        build: |p, v| from_opponents_hand(CardFilter::Any, p.n(0)?, Destination::DeckTop, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見て、その中にあるカードを{n}枚、ロストゾーンに置く。",
        build: |p, v| from_opponents_hand(CardFilter::Any, p.n(0)?, Destination::LostZone, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を、オモテを見ないで{n}枚になるまで、トラッシュする。",
        build: |p, v| {
            let extra = Expr::Sub(Box::new(hand(OPPONENT)), Box::new(Expr::Const(p.n(0)?)));
            effect(super::discard_unseen(extra, v)?)
        },
        follow: Follow::Nothing,
    },
    // --- ダメカンと HP ---
    Phrase {
        key: "このポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。",
        build: |_, v| {
            let all = Expr::DamageCounters(Target::This);
            shift_counters(Target::This, all, Target::Active(OPPONENT), v)
        },
        follow: Follow::Nothing,
    },
    // 1 匹から取り除く上限なので、全員の合計なら、どのポケモンからもすべて取り除く。
    Phrase {
        key: "自分のポケモン全員にのっているダメカンをすべて、相手のバトルポケモンにのせ替える。",
        build: |_, v| {
            let own = Target::Field(YOU);
            shift_counters(own, Expr::DamageCounters(own), Target::Active(OPPONENT), v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場のポケモン全員にのっているダメカンをそれぞれ{n}個、相手のバトルポケモンにのせ替える。",
        build: |p, v| {
            let each = Expr::Const(p.n(0)?);
            shift_counters(Target::Field(YOU), each, Target::Active(OPPONENT), v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{coins}オモテの数×{n}ダメージぶん、このポケモンのHPを回復する。",
        build: |p, v| {
            let unit = p.n(0)?;
            by_heads(p, v, |heads, _| {
                Ok(Effect::Heal {
                    target: Target::This,
                    amount: mul(heads, unit),
                })
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{coins}オモテの数×{n}ダメージぶん、自分のポケモン1匹のHPを回復する。",
        build: |p, v| {
            let unit = p.n(0)?;
            by_heads(p, v, |heads, v| {
                let store = v.fresh()?;
                let own = PokemonGroup::Field(YOU);
                Ok(Effect::seq([
                    choose_pokemon(own, PokemonFilter::Damaged, 1, store),
                    Effect::Heal {
                        target: Target::Chosen(store),
                        amount: mul(heads, unit),
                    },
                ]))
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{count}×{n}ダメージぶん、このポケモンのHPを回復する。",
        build: |p, _| {
            effect(Effect::Heal {
                target: Target::This,
                amount: mul(p.count(0)?.expr(&p.params)?, p.n(0)?),
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "エネルギーがついている自分のポケモン1匹のHPを「{n}」回復する。",
        build: |p, v| heal_chosen(holding(EnergyFilter::Attached)?, p.n(0)?, false, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{type}エネルギーがついている自分のポケモン1匹のHPを「{n}」回復する。",
        build: |p, v| {
            let energy = EnergyFilter::AtLeast {
                energy_type: p.params.energy_type(0)?,
                count: 1,
            };
            heal_chosen(holding(energy)?, p.n(0)?, false, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のバトルポケモンの特殊状態を{n}つ回復する。",
        build: |p, _| {
            only_one(p.n(0)?)?;
            effect(Effect::RecoverCondition {
                target: Target::Active(YOU),
                condition: None,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンをきぜつさせる。",
        build: |_, _| {
            effect(Effect::KnockOut {
                target: Target::This,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の{kind}を{n}匹選び、きぜつさせる。",
        build: |p, v| {
            let field = PokemonGroup::Field(OPPONENT);
            let store = v.fresh()?;
            effect(super::knock_out_chosen(
                field,
                single_kind(p, 0)?,
                p.n(0)?,
                store,
            ))
        },
        follow: Follow::Nothing,
    },
    // --- サイド ---
    Phrase {
        key: "自分のサイドを{n}枚とる。",
        build: |p, _| {
            let count = u8::try_from(p.n(0)?)
                .map_err(|_| BuildError::Unsupported("サイドの枚数が多すぎる"))?;
            effect(Effect::TakePrizes { player: YOU, count })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザのダメージで、相手の「ポケモンGX・EX」がきぜつしたなら、サイドを{n}枚多くとる。",
        build: |p, _| {
            let kind = FieldFilter::new(Whose::Opponent, Position::Any);
            effect(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: Recipients::Field(kind.tagged(TagFilter::With(CardTag::GxOrOldEx))),
                effect: ContinuousEffect::PrizesTaken {
                    amount: super::more_prizes(p)?,
                    when: KnockOutCondition::AttackDamage(
                        ptcg_engine::DamageCondition::OpponentsPokemon,
                    ),
                },
                duration: Duration::ThisTurn,
                per: None,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ウラになっている自分のサイドを{n}枚選び、そのカードのオモテを見て、もとにもどす。",
        build: |p, v| show_prize(p, false, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "この番が終わったら、もう{n}回自分の番を始める。",
        build: |p, _| {
            only_one(p.n(0)?)?;
            effect(Effect::ExtraTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "この対戦は自分の負けになる。",
        build: |_, _| effect(Effect::WinGame { player: OPPONENT }),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場のポケモンについている{energy}を好きなだけロストゾーンに置き、その枚数×{n}ダメージ。",
        build: |p, v| {
            let (field, any) = (Target::Field(YOU), Selection::AnyNumber);
            spend(
                field,
                p.cards(0)?,
                any,
                p.n(0)?,
                Some(Destination::LostZone),
                v,
            )
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチポケモンについている{type}と{type}タイプの基本エネルギーを{n}枚までトラッシュし、その枚数×{n}ダメージ。",
        build: |p, v| {
            let (bench, most) = (Target::Bench(YOU), up_to(p.n(0)?));
            let filter = either_basic(p)?;
            spend(bench, filter, most, p.n(1)?, Some(Destination::Discard), v)
        },
        follow: Follow::Nothing,
    },
    // 基本エネルギーは、どれも 1 個ぶん
    Phrase {
        key: "自分のポケモン全員についている{type}と{type}タイプの基本エネルギーの数×{n}ダメージ。",
        build: |p, _| {
            let count = Expr::CardsMatching {
                from: CardSource::Attached(Target::Field(YOU)),
                filter: either_basic(p)?,
            };
            times(None, count, p.n(0)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のロストゾーンにあるポケモン（（プリズムスター）をのぞく）の枚数×{n}ダメージ。",
        build: |p, _| {
            let count = Expr::CardsMatching {
                from: zone(YOU, CardZone::LostZone),
                filter: CardFilter::Pokemon.except(CardFilter::WithTag(CardTag::PrismStar)),
            };
            times(None, count, p.n(0)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチポケモンのタイプの数×{n}ダメージ。",
        build: |p, _| times(None, Expr::TypesOn(Target::Bench(YOU)), p.n(0)?),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のサイドの枚数×{n}ダメージ追加。",
        build: |p, _| {
            let bonus = mul(Expr::PrizesRemaining(YOU), p.n(0)?);
            damage(None, bonus_damage(bonus))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモン以外の、おたがいの場のポケモンの数×{n}ダメージ追加。",
        build: |p, _| {
            let all = Expr::PokemonCount(Target::BothFields);
            let others = Expr::Sub(Box::new(all), Box::new(Expr::Const(1)));
            damage(None, bonus_damage(mul(others, p.n(0)?)))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚トラッシュし、その中の{cards}の枚数×{n}ダメージ。",
        build: |p, v| {
            let (mill, found) = mill_for(p.cards(0)?, p.n(0)?, v)?;
            times(Some(mill), Expr::Count(found), p.n(1)?)
        },
        follow: Follow::Nothing,
    },
    // --- ベンチへのダメージ ---
    Phrase {
        key: "相手のベンチの{kind}{n}匹にも、{n}ダメージ。",
        build: |p, v| {
            let bench = PokemonGroup::Bench(OPPONENT);
            hit_chosen(bench, single_kind(p, 0)?, p.n(0)?, p.n(1)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のベンチの{kind}{n}匹にも、それぞれ{n}ダメージ。",
        build: |p, v| {
            let bench = PokemonGroup::Bench(OPPONENT);
            hit_chosen(bench, single_kind(p, 0)?, p.n(0)?, p.n(1)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のベンチの{kind}全員にも、それぞれ{n}ダメージ。",
        build: |p, v| {
            let bench = PokemonGroup::Bench(OPPONENT);
            super::older::hit_all(bench, single_kind(p, 0)?, p.n(0)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "ダメカンがのっている相手のベンチポケモン{n}匹に、{n}ダメージ。",
        build: |p, v| {
            let (bench, hurt) = (PokemonGroup::Bench(OPPONENT), PokemonFilter::Damaged);
            without_printed(hit_chosen(bench, hurt, p.n(0)?, p.n(1)?, v))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "ダメカンがのっている相手のポケモン全員に、それぞれ{n}ダメージ。",
        build: |p, v| {
            let (field, hurt) = (PokemonGroup::Field(OPPONENT), PokemonFilter::Damaged);
            without_printed(super::older::hit_all(field, hurt, p.n(0)?, v))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
];

/// 次の相手の番、このポケモンは、ワザのダメージできぜつせず、残り HP が 10 になる。
fn survive(full_hp: bool) -> Result<Piece, BuildError> {
    let survive = ContinuousEffect::SurviveAttack {
        full_hp,
        when: ptcg_engine::DamageCondition::Always,
    };
    lasting(Target::This, survive, Duration::OpponentsNextTurn)
}

/// 自分のウラのサイドを 1 枚選び、オモテを見る。`face_up` なら、オモテのままにする。
fn show_prize(p: &Bound, face_up: bool, vars: &mut Vars) -> Result<Piece, BuildError> {
    only_one(p.n(0)?)?;
    let prize = vars.fresh()?;
    effect(Effect::seq([
        Effect::ChooseFaceDownPrize {
            player: YOU,
            store: prize,
        },
        Effect::ShowPrize { prize, face_up },
    ]))
}

/// 「」の名前のカードを指す句の型。
pub(crate) const NAMED: &[Phrase] = &[
    Phrase {
        key: "{coins}オモテの数ぶん、自分のトラッシュから「{card_name}」を選び、相手に見せて、山札にもどして切る。",
        build: |p, v| {
            let filter = CardFilter::SameName(p.params.card(0)?);
            by_heads(p, v, |heads, v| {
                let store = v.fresh()?;
                Ok(Effect::seq([
                    choose_discarded(filter, Selection::Exactly(heads), store),
                    Effect::Reveal { cards: store },
                    return_and_shuffle(YOU, store),
                ]))
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札から「{card_name}」を{n}枚トラッシュする。",
        build: |p, v| {
            effect(move_chosen(
                hand_of(YOU),
                CardFilter::SameName(p.params.card(0)?),
                exactly(p.n(0)?),
                Destination::Discard,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから「{card_name}」を{n}枚選び、相手に見せて、手札に加える。",
        build: |p, v| {
            effect(Effect::take_cards(
                CardZone::Discard,
                CardFilter::SameName(p.params.card(0)?),
                exactly(p.n(0)?),
                Destination::Hand,
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュにある「{card_name}」をすべて、相手に見せて、手札に加える。",
        build: |p, v| {
            effect(Effect::take_cards(
                CardZone::Discard,
                CardFilter::SameName(p.params.card(0)?),
                Selection::All,
                Destination::Hand,
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから「{card_name}」を{n}枚選び、ベンチに出す。",
        build: |p, v| {
            let named = CardFilter::SameName(p.params.card(0)?);
            effect(move_chosen(
                own_discard(),
                named.and(CardFilter::CanBeBenched),
                exactly(p.n(0)?),
                Destination::Bench,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のベンチポケモン{n}匹に、自分の場の「{card_name}」の数×{n}ダメージ。",
        build: |p, v| {
            let count = Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: PokemonFilter::SameName(p.params.card(0)?),
            };
            let amount = mul(count, p.n(1)?);
            let (bench, any) = (PokemonGroup::Bench(OPPONENT), PokemonFilter::Any);
            without_printed(hit_chosen_by(bench, any, p.n(0)?, v, |_| Ok(amount)))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "自分の場の「{card_name}」の数ぶん、自分の山札を引く。",
        build: |p, _| {
            let count = Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: PokemonFilter::SameName(p.params.card(0)?),
            };
            effect(super::usage::draw(YOU, count))
        },
        follow: Follow::Nothing,
    },
];

/// 条件の句の型。
pub(crate) const CONDITIONS: &[Condition] = &[
    // GX ワザの「＋」。ワザを使うためのエネルギーより、多くついている数を見る。
    Condition {
        key: "追加でエネルギーが{n}個ついている",
        build: |p| Ok(Cond::EnergiesOverCost(extra_count(p)?)),
    },
    Condition {
        key: "追加で{type}エネルギーが{n}個ついている",
        build: |p| {
            let over = Expr::EnergiesOverCostOf(p.params.energy_type(0)?);
            Ok(Cond::Compare(over, Cmp::Ge, Expr::Const(p.n(0)?)))
        },
    },
    Condition {
        key: "追加で{type}と{type}と{type}エネルギーが1個ずつついている",
        build: |p| each_extra(p, 3),
    },
    Condition {
        key: "前の相手の番に、このポケモンがバトル場でワザのダメージを受けていた",
        build: |_| Ok(Cond::DamagedInActive(Target::This)),
    },
    Condition {
        key: "このポケモンに{type}エネルギーが{n}個ついている",
        build: |p| {
            let energies = Expr::EnergiesOf(Target::This, p.params.energy_type(0)?);
            Ok(Cond::Compare(energies, Cmp::Ge, Expr::Const(p.n(0)?)))
        },
    },
    Condition {
        key: "場に自分のスタジアムが出ていない",
        build: |_| {
            let own = Expr::CardsMatching {
                from: CardSource::StadiumOf(YOU),
                filter: CardFilter::Any,
            };
            Ok(not(at_least_one(own)))
        },
    },
    Condition {
        key: "自分のベンチに{kind}がいない",
        build: |p| Ok(not(has_kind(PokemonGroup::Bench(YOU), p.kind(0)?))),
    },
    Condition {
        key: "自分がすでにGXワザを使っていた",
        build: |_| Ok(Cond::GxAttackUsed(YOU)),
    },
    Condition {
        key: "相手がすでにGXワザを使っていた",
        build: |_| Ok(Cond::GxAttackUsed(OPPONENT)),
    },
    Condition {
        key: "最初の自分の番",
        build: |_| Ok(Cond::FirstTurnOf(YOU)),
    },
    Condition {
        key: "相手の手札が{n}枚以上",
        build: |p| Ok(Cond::Compare(hand(OPPONENT), Cmp::Ge, Expr::Const(p.n(0)?))),
    },
    Condition {
        key: "自分の手札の枚数が{n}枚以上",
        build: |p| Ok(Cond::Compare(hand(YOU), Cmp::Ge, Expr::Const(p.n(0)?))),
    },
    Condition {
        key: "自分の手札の枚数が、相手より多い",
        build: |_| Ok(Cond::Compare(hand(YOU), Cmp::Gt, hand(OPPONENT))),
    },
    Condition {
        key: "相手のバトルポケモンに{type}エネルギーがついている",
        build: |p| {
            let energy_type = p.params.energy_type(0)?;
            Ok(at_least_one(Expr::EnergiesOf(
                Target::Active(OPPONENT),
                energy_type,
            )))
        },
    },
    Condition {
        key: "相手の場のポケモンに{type}エネルギーがついている",
        build: |p| {
            let energy_type = p.params.energy_type(0)?;
            Ok(at_least_one(Expr::EnergiesOf(
                Target::Field(OPPONENT),
                energy_type,
            )))
        },
    },
    Condition {
        key: "自分のバトルポケモンが{kind}",
        build: |p| Ok(has_kind(PokemonGroup::Active(YOU), p.kind(0)?)),
    },
    Condition {
        key: "自分のベンチに{kind}が{n}匹いない",
        build: |p| {
            let count = count_kind(PokemonGroup::Bench(YOU), p.kind(0)?);
            Ok(Cond::Compare(count, Cmp::Lt, Expr::Const(p.n(0)?)))
        },
    },
    Condition {
        key: "自分のトラッシュに{cards}がある",
        build: |p| {
            Ok(at_least_one(Expr::CardsMatching {
                from: own_discard(),
                filter: p.cards(0)?,
            }))
        },
    },
    Condition {
        key: "自分のロストゾーンに{cards}がある",
        build: |p| {
            Ok(at_least_one(Expr::CardsMatching {
                from: zone(YOU, CardZone::LostZone),
                filter: p.cards(0)?,
            }))
        },
    },
    Condition {
        key: "相手のロストゾーンにある{cards}の枚数が{n}枚以上",
        build: |p| {
            let count = Expr::CardsMatching {
                from: zone(OPPONENT, CardZone::LostZone),
                filter: p.cards(0)?,
            };
            Ok(Cond::Compare(count, Cmp::Ge, Expr::Const(p.n(0)?)))
        },
    },
    Condition {
        key: "おたがいのサイドの残り枚数が、それぞれ{n}枚",
        build: |p| {
            let n = p.n(0)?;
            let left =
                |player| Cond::Compare(Expr::PrizesRemaining(player), Cmp::Eq, Expr::Const(n));
            Ok(Cond::And(vec![left(YOU), left(OPPONENT)]))
        },
    },
    Condition {
        key: "自分の場のポケモンの数が、相手より少ない",
        build: |_| {
            Ok(Cond::Compare(
                pokemon_on(YOU),
                Cmp::Lt,
                pokemon_on(OPPONENT),
            ))
        },
    },
    Condition {
        key: "自分の場のポケモンの数が{n}匹以下",
        build: |p| Ok(at_most(pokemon_on(YOU), p.n(0)?)),
    },
    Condition {
        key: "自分のベンチポケモン全員にのっているダメカンの数が{n}個以上",
        build: |p| {
            let counters = Expr::DamageCounters(Target::Bench(YOU));
            Ok(Cond::Compare(counters, Cmp::Ge, Expr::Const(p.n(0)?)))
        },
    },
    Condition {
        key: "このポケモンについているエネルギーが{n}個以下",
        build: |p| Ok(at_most(Expr::Energies(Target::This), p.n(0)?)),
    },
    Condition {
        key: "相手のバトルポケモンの抵抗力が{type}",
        build: |p| {
            Ok(Cond::Resists(
                Target::Active(OPPONENT),
                p.params.energy_type(0)?,
            ))
        },
    },
    Condition {
        key: "相手のバトルポケモンの残りHPが、このポケモンの残りHPより多い",
        build: |_| Ok(compare_hp(Cmp::Gt)),
    },
    Condition {
        key: "相手のバトルポケモンの残りHPが、このポケモンの残りHPより少ない",
        build: |_| Ok(compare_hp(Cmp::Lt)),
    },
    Condition {
        key: "前の相手の番に、自分の{kind}がきぜつしていた",
        build: |p| {
            Ok(Cond::KnockedOutLastTurnWhere {
                player: YOU,
                pokemon: single_kind(p, 0)?,
                when: KnockOutCondition::Any,
            })
        },
    },
];

fn compare_hp(cmp: Cmp) -> Cond {
    Cond::Compare(
        Expr::RemainingCounters(Target::Active(OPPONENT)),
        cmp,
        Expr::RemainingCounters(Target::This),
    )
}
