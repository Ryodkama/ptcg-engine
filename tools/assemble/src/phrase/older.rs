//! 剣盾期のカードで足した句の型（#194）。部品は、ほかの句の型と同じものを使う。

use ptcg_cards::parts::{bonus_damage, times_damage};
use ptcg_engine::{
    AttackLender, CardFilter, CardSource, CardTag, CardZone, Cmp, Cond, ConditionImmunity,
    ContinuousEffect, CounterChange, CounterCondition, DamageCondition, DeckEnd, Destination,
    Duration, Effect, Expr, FieldFilter, Hp, KnockOutCondition, Passive, PassiveCondition,
    PassiveCount, PlayerSpec, PokemonFilter, PokemonGroup, PokemonTraits, Position, Recipients,
    Selection, Stage, SwitchReceiver, TagFilter, Target, TrainerKind, Var, Whose,
};

use super::field::{attach_one_to_up_to, own_discard, place};
use super::passive::{NO_CONDITIONS, PassivePhrase, While, attacker_at, energies, holder};
use super::usage::{
    any_of, attach_one_to_each, both, draw, heal_all, kinds, look, own_field, recycle, single_kind,
    to,
};
use super::{
    BENCH_NOTE, Bound, BuildError, Condition, Follow, Phrase, Piece, Vars, at_least_one,
    attach_chosen_among, attach_to_one_of, by_heads, choose_pokemon, condition, damage,
    discard_all, effect, energy_filter, exactly, hand, hand_of, hit_chosen, lasting, look_at_hand,
    move_chosen, mul, not, only_one, own_deck, shuffle_if_any, shuffled, shuffled_if_attached,
    times, units, up_to, without_printed,
};
use crate::slot::{Held, SlotValue, TYPES, any_energy, name_part, special_energy, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;
const FROM_OPPONENT: DamageCondition = DamageCondition::OpponentsPokemon;

fn zone(player: PlayerSpec, zone: CardZone) -> CardSource {
    CardSource::Zone { player, zone }
}

/// 見える領域から、種類ごとに `(条件, 枚数)` の枚数までを選ぶ。合わせて 1 枚は選ぶ。選んだカードの変数を返す。
fn choose_kinds(
    from: CardSource,
    kinds: Vec<(CardFilter, u16)>,
    vars: &mut Vars,
) -> Result<(Vec<Effect>, Vec<Var>), BuildError> {
    let stores = kinds
        .iter()
        .map(|_| vars.fresh())
        .collect::<Result<Vec<_>, _>>()?;
    let each = kinds.iter().zip(&stores).enumerate();
    let choose = each.map(|(index, ((filter, most), &store))| {
        // 先の種類を選ばず、あとの種類も無いなら、この種類から選ぶ
        let chosen = stores.iter().take(index).map(|&store| Expr::Count(store));
        let left = kinds
            .iter()
            .skip(index + 1)
            .map(|(filter, _)| Expr::CardsMatching {
                from,
                filter: filter.clone(),
            });
        let none = chosen.chain(left).map(|count| not(at_least_one(count)));
        let least = Expr::Holds(Box::new(Cond::And(none.collect())));
        Effect::ChooseCards {
            chooser: YOU,
            from,
            filter: filter.clone(),
            selection: Selection::Between(least, Expr::Const(*most)),
            store,
        }
    });
    Ok((choose.collect(), stores))
}

/// 選んだカードをすべて山札にもどし、1 枚でもあれば切る。
fn return_all(stores: &[Var]) -> Vec<Effect> {
    let back = |&cards| Effect::MoveCards {
        cards,
        to: Destination::DeckTop,
    };
    let any = stores
        .iter()
        .map(|&store| at_least_one(Expr::Count(store)))
        .collect();
    let shuffle = Effect::when(Cond::Or(any), Effect::ShuffleDeck { player: YOU });
    stores.iter().map(back).chain([shuffle]).collect()
}

/// 自分のトラッシュから、種類ごとに選んで手札に加える。
fn take_kinds(kinds: Vec<(CardFilter, u16)>, vars: &mut Vars) -> Result<Piece, BuildError> {
    let (choose, stores) = choose_kinds(own_discard(), kinds, vars)?;
    let take = stores.into_iter().map(|cards| Effect::MoveCards {
        cards,
        to: Destination::Hand,
    });
    effect(Effect::seq(choose.into_iter().chain(take)))
}

/// 「ポケモンを{n}枚までと、基本エネルギーを{n}枚まで」
fn two_kinds(p: &Bound) -> Result<Vec<(CardFilter, u16)>, BuildError> {
    Ok(vec![(p.cards(0)?, p.n(0)?), (p.cards(1)?, p.n(1)?)])
}

/// 自分の山札を上から `count` 枚トラッシュし、その中のエネルギーを集める。
fn mill_for_energies(count: u16, vars: &mut Vars) -> Result<(Effect, Var), BuildError> {
    let (discarded, found) = (vars.fresh()?, vars.fresh()?);
    let discard = Effect::DiscardDeckTop {
        player: YOU,
        count: Expr::Const(count),
        store: discarded,
    };
    let collect = Effect::CollectCards {
        from: CardSource::Chosen(discarded),
        filter: any_energy(),
        store: found,
    };
    Ok((Effect::seq([discard, collect]), found))
}

/// 自分の手札をすべてトラッシュする。
fn discard_hand(vars: &mut Vars) -> Result<Effect, BuildError> {
    Ok(discard_all(hand_of(YOU), CardFilter::Any, vars.fresh()?))
}

/// ポケモンを 1 匹選び、のっているダメカンを `count` 個取り除いて、選んだ別のポケモンにのせる。
fn move_counters(
    from: (PokemonGroup, PokemonFilter),
    count: u16,
    to: (PokemonGroup, Option<PokemonFilter>),
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let (source, removed, receiver) = (vars.fresh()?, vars.fresh()?, vars.fresh()?);
    // 絞らなければ、選んだポケモンのほか
    let filter = to.1.unwrap_or(PokemonFilter::Other(source));
    effect(Effect::seq([
        choose_pokemon(from.0, from.1, 1, source),
        Effect::RemoveDamageCounters {
            target: Target::Chosen(source),
            count: Expr::Const(count),
            store: removed,
        },
        choose_pokemon(to.0, filter, 1, receiver),
        place(Target::Chosen(receiver), Expr::Count(removed)),
    ]))
}

/// 相手のバトルポケモンか、相手のポケモンへ、数で決まるダメカンをのせる。
fn counters(p: &Bound, unit: u16) -> Result<Expr, BuildError> {
    Ok(mul(p.count(0)?.expr(&p.params)?, unit))
}

/// コインのオモテの数まで山札から選ぶ。オモテが出なければ、山札は見ず、切らない（好きなカードを選ぶ同じ形の
/// ワザの公式 Q&A）。
fn search_by_heads(
    p: &Bound,
    filter: CardFilter,
    to: Destination,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    by_heads(p, vars, |heads, vars| {
        let most = Selection::UpTo(heads.clone());
        let search = Effect::search_deck(filter, most, to, vars.fresh()?);
        Ok(Effect::when(at_least_one(heads), search))
    })
}

/// 相手のバトルポケモンと、ついているすべてのカードを、相手の手札か山札へもどす。
fn return_active(to: Destination, vars: &mut Vars) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    let collect = Effect::CollectPokemon {
        target: Target::Active(OPPONENT),
        store,
    };
    let back = Effect::MoveCards { cards: store, to };
    effect(if to == Destination::Hand {
        Effect::seq([collect, back])
    } else {
        Effect::seq([collect, back, shuffle_if_any(OPPONENT, store)])
    })
}

/// 自分の別のポケモンについている `filter` のエネルギーを `count` 個選び、このポケモンにつけ替える。
fn gather(filter: CardFilter, count: u16, vars: &mut Vars) -> Result<Piece, BuildError> {
    let energy = vars.fresh()?;
    effect(Effect::seq([
        Effect::ChooseCards {
            chooser: YOU,
            from: CardSource::Attached(Target::FieldExceptThis(YOU)),
            filter,
            selection: units(count),
            store: energy,
        },
        Effect::AttachEnergy {
            cards: energy,
            to: Target::This,
        },
    ]))
}

/// 「」の名前の自分のポケモン。
fn named_target(p: &Bound, index: usize) -> Result<PokemonFilter, BuildError> {
    Ok(PokemonFilter::SameName(p.params.card(index)?))
}

/// `group` の `filter` のポケモン全員にダメージを与える。
fn hit_all(
    group: PokemonGroup,
    filter: PokemonFilter,
    amount: u16,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    Ok(Piece::Hit(super::Hit {
        choose: Some(Effect::CollectPokemonMatching {
            from: group,
            filter,
            store,
        }),
        target: Target::Chosen(store),
        amount: Expr::Const(amount),
        without_printed: false,
    }))
}

/// 場のポケモンについている基本エネルギーのタイプの数を、`make` のダメージにする。
fn basic_types(
    from: CardSource,
    vars: &mut Vars,
    make: impl FnOnce(Expr) -> Result<ptcg_cards::parts::AttackText, BuildError>,
) -> Result<Piece, BuildError> {
    let store = vars.fresh()?;
    let collect = Effect::CollectCards {
        from,
        filter: CardFilter::BasicEnergy,
        store,
    };
    damage(Some(collect), make(Expr::TypesOf(store))?)
}

/// 句の型。
pub(crate) const PHRASES: &[Phrase] = &[
    // --- 山札 ---
    Phrase {
        key: "自分の山札からたねポケモンを{n}枚まで、または基本エネルギーを{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let mut one = |filter, most| -> Result<Effect, BuildError> {
                Ok(Effect::search_deck_revealed(
                    filter,
                    up_to(most),
                    Destination::Hand,
                    v.fresh()?,
                ))
            };
            effect(Effect::ChooseOne {
                chooser: YOU,
                options: vec![
                    one(CardFilter::BasicPokemon, p.n(0)?)?,
                    one(CardFilter::BasicEnergy, p.n(1)?)?,
                ],
            })
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の手札をすべてトラッシュし、自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let discard = discard_hand(v)?;
            let search = Effect::search_deck_revealed(
                p.cards(0)?,
                up_to(p.n(0)?),
                Destination::Hand,
                v.fresh()?,
            );
            effect(Effect::seq([discard, search]))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{cards}を{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| look(DeckEnd::Top, p.n(0)?, p.cards(0)?, up_to(p.n(1)?), v)?.into_hand(true),
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{sum}を好きなだけ選び、相手に見せて、手札に加える。",
        build: |p, v| {
            look(
                DeckEnd::Top,
                p.n(0)?,
                any_of(p, 0)?,
                Selection::AnyNumber,
                v,
            )?
            .into_hand(true)
        },
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中からカードを好きなだけ選び、トラッシュする。",
        build: |p, v| {
            let looked = look(
                DeckEnd::Top,
                p.n(0)?,
                CardFilter::Any,
                Selection::AnyNumber,
                v,
            )?;
            let cards = looked.chosen();
            looked.then(Effect::MoveCards {
                cards,
                to: Destination::Discard,
            })
        },
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、このポケモンにつける。",
        build: |p, v| {
            let filter = energy_filter(p, 0)?;
            let looked = look(DeckEnd::Top, p.n(0)?, filter, Selection::AnyNumber, v)?;
            let cards = looked.chosen();
            looked.then(Effect::AttachEnergy {
                cards,
                to: Target::This,
            })
        },
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモン{n}匹につける。",
        build: |p, v| {
            only_one(p.n(1)?)?;
            let filter = energy_filter(p, 0)?;
            let looked = look(DeckEnd::Top, p.n(0)?, filter, Selection::AnyNumber, v)?;
            let (group, any) = (PokemonGroup::Field(YOU), PokemonFilter::Any);
            let attach = attach_to_one_of(looked.chosen(), group, any, v)?;
            looked.then(attach)
        },
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札を下から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |p, v| {
            let (looked, all) = (v.fresh()?, v.fresh()?);
            effect(Effect::seq([
                Effect::LookAtDeckBottom {
                    player: YOU,
                    count: Expr::Const(p.n(0)?),
                    store: looked,
                },
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Looked(looked),
                    filter: CardFilter::Any,
                    selection: Selection::All,
                    store: all,
                },
                Effect::MoveCards {
                    cards: all,
                    to: Destination::DeckTop,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚トラッシュし、その中にあるエネルギーをすべて、このポケモンにつける。",
        build: |p, v| {
            let (mill, cards) = mill_for_energies(p.n(0)?, v)?;
            let to = Target::This;
            effect(Effect::seq([mill, Effect::AttachEnergy { cards, to }]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚トラッシュし、その中にあるエネルギーをすべて、{to}に好きなようにつける。",
        build: |p, v| {
            let (group, among) = to(p, 0)?;
            let (mill, cards) = mill_for_energies(p.n(0)?, v)?;
            let (card, pokemon) = (v.fresh()?, v.fresh()?);
            effect(Effect::seq([
                mill,
                Effect::attach_freely_among(cards, group, among, card, pokemon),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいのプレイヤーは、それぞれ自分の山札を上から{n}枚オモテにして、相手に見せて、手札に加える。",
        build: |p, v| {
            let count = p.n(0)?;
            let stores = [(YOU, v.fresh()?), (OPPONENT, v.fresh()?)];
            effect(Effect::seq(stores.into_iter().flat_map(
                |(player, store)| {
                    [
                        Effect::LookAtDeckTop {
                            player,
                            count: Expr::Const(count),
                            store,
                        },
                        Effect::MoveCardsRevealed {
                            cards: store,
                            to: Destination::Hand,
                        },
                    ]
                },
            )))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいの山札を上から{n}枚ずつトラッシュする。",
        build: |p, v| {
            let count = p.n(0)?;
            let stores = [(YOU, v.fresh()?), (OPPONENT, v.fresh()?)];
            effect(Effect::seq(stores.map(|(player, store)| {
                Effect::DiscardDeckTop {
                    player,
                    count: Expr::Const(count),
                    store,
                }
            })))
        },
        follow: Follow::Nothing,
    },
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
        key: "{coins}オモテの数ぶんまで、自分の山札から{cards}を選び、手札に加える。",
        build: |p, v| {
            let filter = p.cards(1)?;
            search_by_heads(p, filter, Destination::Hand, v)
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "{coins}オモテの数ぶんまで、自分の山札から{cards}を選び、ベンチに出す。",
        build: |p, v| {
            let filter = p.cards(1)?;
            search_by_heads(p, filter, Destination::Bench, v)
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "{count}ぶんまで、自分の山札から{cards}を選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let most = Selection::UpTo(p.count(0)?.expr(&p.params)?);
            search_with(p.cards(1)?, most, Destination::Hand, v)
        },
        follow: Follow::Shuffle,
    },
    // --- 手札 ---
    Phrase {
        key: "自分の手札を{n}枚まで選び、トラッシュする。",
        build: |p, v| {
            let selection = Selection::Between(Expr::Const(1), Expr::Const(p.n(0)?));
            let discard = Destination::Discard;
            effect(move_chosen(
                hand_of(YOU),
                CardFilter::Any,
                selection,
                discard,
                v,
            )?)
        },
        follow: Follow::RequiredNote("（必ず1枚はトラッシュする。）"),
    },
    Phrase {
        key: "自分の手札から{cards}を{n}枚トラッシュする。",
        build: |p, v| {
            let selection = exactly(p.n(0)?);
            let discard = Destination::Discard;
            effect(move_chosen(
                hand_of(YOU),
                p.cards(0)?,
                selection,
                discard,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいのプレイヤーは、それぞれ自分の手札を{n}枚選び、トラッシュする。",
        build: |p, v| {
            let count = p.n(0)?;
            let stores = [(OPPONENT, v.fresh()?), (YOU, v.fresh()?)];
            effect(Effect::seq(stores.into_iter().flat_map(
                |(player, store)| {
                    [
                        Effect::ChooseCards {
                            chooser: player,
                            from: hand_of(player),
                            filter: CardFilter::Any,
                            selection: exactly(count),
                            store,
                        },
                        Effect::MoveCards {
                            cards: store,
                            to: Destination::Discard,
                        },
                    ]
                },
            )))
        },
        follow: Follow::RequiredNote(
            "（トラッシュは相手から行う。手札がないプレイヤーはトラッシュしない。）",
        ),
    },
    Phrase {
        key: "おたがいのプレイヤーは、それぞれ、自分の手札をオモテにして、おたがいに見せ合う。",
        build: |_, v| {
            let stores = [(YOU, v.fresh()?), (OPPONENT, v.fresh()?)];
            effect(Effect::seq(stores.into_iter().flat_map(
                |(player, store)| {
                    [
                        Effect::CollectCards {
                            from: hand_of(player),
                            filter: CardFilter::Any,
                            store,
                        },
                        Effect::Reveal { cards: store },
                    ]
                },
            )))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見て、その中から{cards}を{n}枚選び、トラッシュする。",
        build: |p, v| {
            let hand = v.fresh()?;
            let discard = Destination::Discard;
            let choose = move_chosen(hand_of(OPPONENT), p.cards(0)?, exactly(p.n(0)?), discard, v)?;
            effect(Effect::seq([look_at_hand(hand), choose]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の手札を見て、その中から{cards}を{n}枚選び、相手の山札にもどして切る。",
        build: |p, v| {
            let (hand, store) = (v.fresh()?, v.fresh()?);
            effect(Effect::seq([
                look_at_hand(hand),
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(OPPONENT),
                    filter: p.cards(0)?,
                    selection: exactly(p.n(0)?),
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::DeckTop,
                },
                shuffle_if_any(OPPONENT, store),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手は相手自身のサイドの残り枚数ぶん、山札を引く。",
        build: |_, _| effect(draw(OPPONENT, Expr::PrizesRemaining(OPPONENT))),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札が、相手の手札の枚数より{n}枚多くなるように、山札を引く。",
        build: |p, _| {
            let goal = Expr::Add(Box::new(hand(OPPONENT)), Box::new(Expr::Const(p.n(0)?)));
            let short = Expr::Sub(Box::new(goal), Box::new(hand(YOU)));
            effect(draw(YOU, short))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札が、相手の手札と同じ枚数になるように、山札を引く。",
        build: |_, _| {
            let short = Expr::Sub(Box::new(hand(OPPONENT)), Box::new(hand(YOU)));
            effect(draw(YOU, short))
        },
        follow: Follow::Nothing,
    },
    // --- トラッシュ ---
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚までと、{cards}を{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| take_kinds(two_kinds(p)?, v),
        follow: Follow::RequiredNote("（ポケモンまたは基本エネルギーのどちらかだけでもよい。）"),
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚までと、{cards}を{n}枚まで選び、相手に見せて、山札にもどして切る。",
        build: |p, v| {
            let (choose, stores) = choose_kinds(own_discard(), two_kinds(p)?, v)?;
            effect(Effect::seq(choose.into_iter().chain(return_all(&stores))))
        },
        follow: Follow::RequiredNote("（ポケモンまたは基本エネルギーのどちらかだけでもよい。）"),
    },
    Phrase {
        key: "自分のトラッシュからHPが「{n}」以下のポケモンを{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let small = CardFilter::Pokemon.and(CardFilter::HpAtMost(Hp(p.n(0)?)));
            take(small, up_to(p.n(1)?), v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: own_discard(),
                    filter: p.cards(0)?,
                    selection: exactly(p.n(0)?),
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::DeckTop,
                },
                shuffle_if_any(YOU, store),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のトラッシュからたねポケモンを{n}枚選び、相手のベンチに出す。",
        build: |p, v| {
            let room = Expr::BenchRoom(OPPONENT);
            let basics = CardFilter::BasicPokemon.and(CardFilter::CanBeBenched);
            let from = zone(OPPONENT, CardZone::Discard);
            let most = exactly(p.n(0)?).at_most(room.clone());
            effect(Effect::when(
                at_least_one(room),
                move_chosen(from, basics, most, Destination::Bench, v)?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のトラッシュから{cards}を{n}枚選び、相手の手札にもどす。",
        build: |p, v| {
            let from = zone(OPPONENT, CardZone::Discard);
            let hand = Destination::Hand;
            effect(move_chosen(from, p.cards(0)?, exactly(p.n(0)?), hand, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のトラッシュにある{cards}をすべて、相手の山札にもどして切る。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectCards {
                    from: zone(OPPONENT, CardZone::Discard),
                    filter: p.cards(0)?,
                    store,
                },
                Effect::MoveCards {
                    cards: store,
                    to: Destination::DeckTop,
                },
                shuffle_if_any(OPPONENT, store),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{each}を、それぞれ{n}枚まで選び、相手に見せて、山札にもどして切る。",
        build: |p, v| {
            let most = p.n(0)?;
            let kinds = kinds(p, 0)?.iter().map(|kind| (kind.clone(), most));
            let (choose, stores) = choose_kinds(own_discard(), kinds.collect(), v)?;
            effect(Effect::seq(choose.into_iter().chain(return_all(&stores))))
        },
        follow: Follow::Nothing,
    },
    // オモテが出なければ、何もしない。
    Phrase {
        key: "{coins}オモテの数ぶんまで、自分のトラッシュから好きなカードを選び、相手に見せて、好きな順番に入れ替えて、山札の上にもどす。",
        build: |p, v| {
            by_heads(p, v, |heads, v| {
                let least = Expr::Holds(Box::new(at_least_one(heads.clone())));
                move_chosen(
                    own_discard(),
                    CardFilter::Any,
                    Selection::Between(least, heads),
                    Destination::DeckTop,
                    v,
                )
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札から{cards}を1枚選び、相手に見せる。",
        build: |p, v| {
            let chosen = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: own_deck(),
                    filter: p.cards(0)?,
                    selection: exactly(1),
                    store: chosen,
                },
                Effect::Reveal { cards: chosen },
                Effect::ShuffleDeck { player: YOU },
                Effect::MoveCards {
                    cards: chosen,
                    to: Destination::DeckTop,
                },
            ]))
        },
        follow: Follow::RequiredNote("残りの山札を切り、選んだカードを山札の上にもどす。"),
    },
    // --- 場のカードをトラッシュする ---
    Phrase {
        key: "場に出ている相手のスタジアムをトラッシュする。",
        build: |_, v| {
            effect(discard_all(
                CardSource::StadiumOf(OPPONENT),
                CardFilter::Any,
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の場のポケモンについている「特殊エネルギー」と場に出ているスタジアムを1枚ずつ選び、トラッシュする。",
        build: |_, v| {
            let field = CardSource::Attached(Target::Field(OPPONENT));
            let discard = Destination::Discard;
            effect(Effect::seq([
                move_chosen(field, special_energy(), exactly(1), discard, v)?,
                discard_all(CardSource::Stadium, CardFilter::Any, v.fresh()?),
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」を1枚ずつ選び、トラッシュする。",
        build: |_, v| {
            let active = Target::Active(OPPONENT);
            let discard = Destination::Discard;
            effect(Effect::seq([
                move_chosen(
                    CardSource::Tools(active),
                    CardFilter::Any,
                    exactly(1),
                    discard,
                    v,
                )?,
                move_chosen(
                    CardSource::Attached(active),
                    special_energy(),
                    exactly(1),
                    discard,
                    v,
                )?,
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいの場のポケモンについている「ポケモンのどうぐ」を{n}枚選び、トラッシュする。",
        build: |p, v| {
            let from = CardSource::Tools(Target::BothFields);
            let discard = Destination::Discard;
            effect(move_chosen(
                from,
                CardFilter::Any,
                exactly(p.n(0)?),
                discard,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の場のポケモンについている「ポケモンのどうぐ」を、すべてトラッシュする。",
        build: |_, v| {
            let tools = CardSource::Tools(Target::Field(OPPONENT));
            effect(discard_all(tools, CardFilter::Any, v.fresh()?))
        },
        follow: Follow::Nothing,
    },
    // --- エネルギー ---
    Phrase {
        key: "{who}についている{energy_kind}を、すべてトラッシュする。",
        build: |p, v| {
            let Some(target @ (Target::This | Target::Active(_))) = p.who(0)?.fixed() else {
                return Err(BuildError::Unsupported("1 匹に決まるポケモンだけ"));
            };
            let attached = CardSource::Attached(target);
            effect(discard_all(attached, p.cards(1)?, v.fresh()?))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンについているエネルギーを、すべて手札にもどす。",
        build: |_, v| {
            effect(Effect::seq(super::collect_energies(
                v.fresh()?,
                Destination::Hand,
            )))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場のポケモンについている{energy}を{n}個選び、トラッシュする。",
        build: |p, v| {
            let field = CardSource::Attached(Target::Field(YOU));
            let discard = Destination::Discard;
            effect(move_chosen(field, p.cards(0)?, units(p.n(0)?), discard, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の場のポケモンについている特殊エネルギーを{n}枚まで選び、トラッシュする。",
        build: |p, v| {
            let field = CardSource::Attached(Target::Field(OPPONENT));
            let discard = Destination::Discard;
            effect(move_chosen(
                field,
                special_energy(),
                up_to(p.n(0)?),
                discard,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手の場のポケモンについている特殊エネルギーを{n}個選び、相手の山札の下にもどす。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let field = CardSource::Attached(Target::Field(OPPONENT));
            let bottom = Destination::DeckBottom;
            effect(move_chosen(field, special_energy(), exactly(1), bottom, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のベンチポケモンについているエネルギーを{n}個選び、相手のバトルポケモンにつけ替える。",
        build: |p, v| {
            let energy = v.fresh()?;
            effect(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Attached(Target::Bench(OPPONENT)),
                    filter: CardFilter::Any,
                    selection: units(p.n(0)?),
                    store: energy,
                },
                Effect::AttachEnergy {
                    cards: energy,
                    to: Target::Active(OPPONENT),
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場のポケモンについている{energy}を{n}個選び、このポケモンにつけ替える。",
        build: |p, v| gather(p.cards(0)?, p.n(0)?, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから{each}をそれぞれ{n}枚まで選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let most = p.n(0)?;
            let kinds = kinds(p, 0)?.iter().map(|kind| (kind.clone(), most));
            let (choose, stores) = choose_kinds(own_discard(), kinds.collect(), v)?;
            let (card, pokemon) = (v.fresh()?, v.fresh()?);
            let own = PokemonGroup::Field(YOU);
            let attach = stores
                .into_iter()
                .map(|store| Effect::attach_freely(store, own, card, pokemon));
            effect(Effect::seq(choose.into_iter().chain(attach)))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let zone = CardZone::Hand;
            let own = PokemonGroup::Field(YOU);
            effect(super::attach_freely_from(zone, p, up_to(p.n(0)?), own, v)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチポケモンを{n}匹まで選び、トラッシュから{cards}を1枚ずつつける。",
        build: |p, v| {
            let (bench, any) = (PokemonGroup::Bench(YOU), PokemonFilter::Any);
            let energy = energy_filter(p, 0)?;
            effect(attach_one_to_up_to(
                own_discard(),
                energy,
                bench,
                any,
                p.n(0)?,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    // つけ替えるエネルギーがついていて、別のポケモンがいるときだけ行える。
    Phrase {
        key: "自分の場のポケモン1匹についているエネルギーを{n}個まで選び、自分の別のポケモン1匹につけ替える。",
        build: |p, v| {
            let (from, energy) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let attached = traits(PokemonTraits {
                energy: Some(ptcg_engine::EnergyFilter::Attached),
                ..PokemonTraits::default()
            });
            let another = Cond::Compare(
                Expr::PokemonCount(Target::Field(YOU)),
                Cmp::Ge,
                Expr::Const(2),
            );
            effect(Effect::when(
                another,
                Effect::seq([
                    choose_pokemon(field, attached, 1, from),
                    Effect::ChooseCards {
                        chooser: YOU,
                        from: CardSource::Attached(Target::Chosen(from)),
                        filter: CardFilter::Any,
                        selection: Selection::Between(Expr::Const(1), Expr::Const(p.n(0)?)),
                        store: energy,
                    },
                    attach_to_one_of(energy, field, PokemonFilter::Other(from), v)?,
                ]),
            ))
        },
        follow: Follow::Nothing,
    },
    // --- 回復 ---
    Phrase {
        key: "自分のバトルポケモンの特殊状態を、すべて回復する。",
        build: |_, _| {
            let target = Target::Active(YOU);
            effect(Effect::RecoverConditions { target })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンの特殊状態を、すべて回復する。",
        build: |_, _| {
            let target = Target::Active(OPPONENT);
            effect(Effect::RecoverConditions { target })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のポケモンを{n}匹選び、そのポケモンのHPを「{n}」回復し、特殊状態もすべて回復する。",
        build: |p, v| {
            let store = v.fresh()?;
            let target = Target::Chosen(store);
            let field = PokemonGroup::Field(YOU);
            effect(Effect::seq([
                choose_pokemon(field, PokemonFilter::DamagedOrInCondition, p.n(0)?, store),
                Effect::Heal {
                    target,
                    amount: Expr::Const(p.n(1)?),
                },
                Effect::RecoverConditions { target },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "おたがいのバトルポケモンのHPを、それぞれ「{n}」回復する。",
        build: |p, _| {
            let amount = p.n(0)?;
            both(|player| Effect::Heal {
                target: Target::Active(player),
                amount: Expr::Const(amount),
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の{kind}を{n}匹まで選び、HPをそれぞれ「{n}」回復する。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: YOU,
                    from: PokemonGroup::Field(YOU),
                    filter: super::field::damaged(single_kind(p, 0)?)?,
                    selection: up_to(p.n(0)?),
                    store,
                },
                Effect::Heal {
                    target: Target::Chosen(store),
                    amount: Expr::Const(p.n(1)?),
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチポケモンを{n}匹選び、HPをすべて回復する。",
        build: |p, v| {
            let store = v.fresh()?;
            let bench = PokemonGroup::Bench(YOU);
            effect(Effect::seq([
                choose_pokemon(bench, PokemonFilter::Damaged, p.n(0)?, store),
                heal_all(Target::Chosen(store)),
            ]))
        },
        follow: Follow::Nothing,
    },
    // --- ダメカン ---
    Phrase {
        key: "{count}ぶんのダメカンを、相手のバトルポケモンにのせる。",
        build: |p, _| effect(place(Target::Active(OPPONENT), counters(p, 1)?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{count}×{n}個ぶんのダメカンを、相手のバトルポケモンにのせる。",
        build: |p, _| effect(place(Target::Active(OPPONENT), counters(p, p.n(0)?)?)),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{count}ぶんのダメカンを、相手のポケモンに好きなようにのせる。",
        build: |p, v| {
            effect(Effect::distribute_damage_counters(
                PokemonGroup::Field(OPPONENT),
                counters(p, 1)?,
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{count}×{n}個ぶんのダメカンを、相手のポケモンに好きなようにのせる。",
        build: |p, v| {
            effect(Effect::distribute_damage_counters(
                PokemonGroup::Field(OPPONENT),
                counters(p, p.n(0)?)?,
                v.fresh()?,
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ダメカンがのっている相手のベンチポケモン全員に、それぞれダメカンを{n}個のせる。",
        build: |p, v| {
            let count = p.n(0)?;
            super::field::on_all(
                PokemonGroup::Bench(OPPONENT),
                PokemonFilter::Damaged,
                v,
                |all| place(all, Expr::Const(count)),
            )
            .and_then(effect)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のバトルポケモンにのっているダメカンを{n}個まで選び、相手のバトルポケモンにのせ替える。",
        build: |p, v| {
            let most = u8::try_from(p.n(0)?)
                .map_err(|_| BuildError::Unsupported("ダメカンの数が多すぎる"))?;
            effect(Effect::move_damage_counters(
                PokemonGroup::Active(YOU),
                PokemonGroup::Active(OPPONENT),
                most,
                [v.fresh()?, v.fresh()?, v.fresh()?],
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場のポケモンにのっているダメカンを{n}個選び、相手の場のポケモンにのせ替える。",
        build: |p, v| {
            let own = (PokemonGroup::Field(YOU), PokemonFilter::Damaged);
            let theirs = (PokemonGroup::Field(OPPONENT), Some(PokemonFilter::Any));
            move_counters(own, p.n(0)?, theirs, v)
        },
        follow: Follow::Nothing,
    },
    // --- 特殊状態 ---
    Phrase {
        key: "おたがいのバトルポケモンを、それぞれ{condition}と{condition}にする。",
        build: |p, _| {
            let conditions = [p.params.condition(0)?, p.params.condition(1)?];
            both(|player| {
                Effect::seq(
                    conditions.map(|condition| {
                        Effect::apply_condition(Target::Active(player), condition)
                    }),
                )
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "新しく出てきたポケモンを{condition}と{condition}にする。",
        build: |p, _| {
            let conditions = [p.params.condition(0)?, p.params.condition(1)?];
            let active = Target::Active(OPPONENT);
            effect(Effect::seq(
                conditions.map(|condition| Effect::apply_condition(active, condition)),
            ))
        },
        follow: Follow::Nothing,
    },
    // --- 入れ替え、手札や山札にもどす ---
    Phrase {
        key: "おたがいのプレイヤーは、それぞれ、自分のバトルポケモンをベンチポケモンと入れ替える。",
        build: |_, v| {
            let choices = [(OPPONENT, v.fresh()?), (YOU, v.fresh()?)];
            effect(Effect::seq(choices.into_iter().flat_map(
                |(player, with)| {
                    [
                        Effect::ChoosePokemon {
                            chooser: player,
                            from: PokemonGroup::Bench(player),
                            filter: PokemonFilter::Any,
                            selection: exactly(1),
                            store: with,
                        },
                        Effect::Switch {
                            player,
                            with,
                            receiver: SwitchReceiver::Active,
                        },
                    ]
                },
            )))
        },
        follow: Follow::RequiredNote(
            "（入れ替えは相手から行う。ベンチがいないプレイヤーは入れ替えをしない。）",
        ),
    },
    Phrase {
        key: "相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。",
        build: |_, v| return_active(Destination::Hand, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。",
        build: |_, v| return_active(Destination::DeckTop, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "ダメカンがのっている自分の{type}ポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。",
        build: |p, v| {
            let of_type = PokemonFilter::OfType(p.params.energy_type(0)?);
            let store = v.fresh()?;
            effect(Effect::seq([
                choose_pokemon(
                    PokemonGroup::Field(YOU),
                    super::field::damaged(of_type)?,
                    p.n(0)?,
                    store,
                ),
                Effect::MoveCards {
                    cards: store,
                    to: Destination::Hand,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチの{kind}を{n}匹選び、そのポケモンと、ついているすべてのカードを、トラッシュする。",
        build: |p, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                choose_pokemon(PokemonGroup::Bench(YOU), single_kind(p, 0)?, p.n(0)?, store),
                Effect::MoveCards {
                    cards: store,
                    to: Destination::Discard,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のポケモン（「ポケモンV・GX」をのぞく）を{n}匹選び、手札にもどす。",
        build: |p, v| {
            let store = v.fresh()?;
            let others = traits(PokemonTraits {
                except_tag: Some(CardTag::VOrGx),
                ..PokemonTraits::default()
            });
            effect(Effect::seq([
                choose_pokemon(PokemonGroup::Field(YOU), others, p.n(0)?, store),
                Effect::ReturnToHand {
                    target: Target::Chosen(store),
                },
            ]))
        },
        follow: Follow::RequiredNote("（ポケモン以外のカードは、すべてトラッシュする。）"),
    },
    Phrase {
        key: "相手は相手自身のベンチポケモンが{n}匹になるまで、ポケモンをトラッシュする。",
        build: |p, v| {
            let store = v.fresh()?;
            let bench = Expr::PokemonCount(Target::Bench(OPPONENT));
            let over = Expr::Sub(Box::new(bench), Box::new(Expr::Const(p.n(0)?)));
            effect(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: OPPONENT,
                    from: PokemonGroup::Bench(OPPONENT),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(over),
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
    // --- ダメージ ---
    Phrase {
        key: "相手の{kind}{n}匹に、{n}ダメージ。",
        build: |p, v| {
            let field = PokemonGroup::Field(OPPONENT);
            without_printed(hit_chosen(field, single_kind(p, 0)?, p.n(0)?, p.n(1)?, v))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "自分のポケモン{n}匹にも、{n}ダメージ。",
        build: |p, v| {
            let own = PokemonGroup::Field(YOU);
            hit_chosen(own, PokemonFilter::Any, p.n(0)?, p.n(1)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "ダメカンがのっている相手のベンチポケモン全員にも、それぞれ{n}ダメージ。",
        build: |p, v| {
            let bench = PokemonGroup::Bench(OPPONENT);
            hit_all(bench, PokemonFilter::Damaged, p.n(0)?, v)
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "おたがいの場の{kind}全員に、それぞれ{n}ダメージ。",
        build: |p, v| {
            let both = PokemonGroup::BothFields;
            without_printed(hit_all(both, single_kind(p, 0)?, p.n(0)?, v))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "{held}を好きなだけトラッシュし、トラッシュした基本エネルギーのタイプの数×{n}ダメージ。",
        build: |p, v| {
            let unit = p.n(0)?;
            let Held { from, filter } = p.held(0)?;
            let store = v.fresh()?;
            let choose = Effect::ChooseCards {
                chooser: YOU,
                from,
                filter,
                selection: Selection::AnyNumber,
                store,
            };
            let discarded = super::Discarded::new(from, choose, store);
            Ok(discarded.piece(|_| times_damage(Expr::TypesOf(store), unit), false))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンについている{energy}をすべてトラッシュし、その枚数×{n}ダメージ追加。",
        build: |p, v| {
            let store = v.fresh()?;
            let unit = p.n(0)?;
            let from = CardSource::Attached(Target::This);
            let collect = Effect::CollectCards {
                from,
                filter: p.cards(0)?,
                store,
            };
            let discarded = super::Discarded::new(from, collect, store);
            Ok(discarded.piece(|count| bonus_damage(mul(count, unit)), false))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このポケモンについている基本エネルギーのタイプの数×{n}ダメージ追加。",
        build: |p, v| {
            let unit = p.n(0)?;
            let from = CardSource::Attached(Target::This);
            basic_types(from, v, |types| Ok(bonus_damage(mul(types, unit))))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のポケモン全員についている基本エネルギーのタイプの数×{n}ダメージ追加。",
        build: |p, v| {
            let unit = p.n(0)?;
            let from = CardSource::Attached(Target::Field(YOU));
            basic_types(from, v, |types| Ok(bonus_damage(mul(types, unit))))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚トラッシュし、その中にある{cards}の枚数×{n}ダメージ。",
        build: |p, v| {
            let store = v.fresh()?;
            let discard = Effect::DiscardDeckTop {
                player: YOU,
                count: Expr::Const(p.n(0)?),
                store,
            };
            times(Some(discard), Expr::CountOf(store, p.cards(0)?), p.n(1)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザのダメージで、相手のたねポケモンがきぜつしたなら、サイドを{n}枚多くとる。",
        build: |p, _| {
            let basics = FieldFilter::new(Whose::Opponent, Position::Any).of_stage(Stage::Basic);
            effect(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: Recipients::Field(basics),
                effect: ContinuousEffect::PrizesTaken {
                    amount: super::more_prizes(p)?,
                    when: KnockOutCondition::AttackDamage(FROM_OPPONENT),
                },
                duration: Duration::ThisTurn,
                per: None,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチポケモンのタイプの数×{n}ダメージ追加。",
        build: |p, _| {
            // そのタイプのポケモンがいるタイプの数。2 つのタイプを持つポケモンは、どちらにも数える
            let is_there = |(_, of_type)| {
                let filter = PokemonFilter::OfType(of_type);
                Expr::Holds(Box::new(Cond::has_pokemon(
                    PokemonGroup::Bench(YOU),
                    filter,
                )))
            };
            let types = TYPES.map(is_there).into_iter();
            let types = types.reduce(|a, b| Expr::Add(Box::new(a), Box::new(b)));
            let types = types.unwrap_or(Expr::Const(0));
            damage(None, bonus_damage(mul(types, p.n(0)?)))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚トラッシュし、そのカードが{cards}なら、{n}ダメージ追加。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let store = v.fresh()?;
            let discard = Effect::DiscardDeckTop {
                player: YOU,
                count: Expr::Const(1),
                store,
            };
            let bonus = mul(Expr::CountOf(store, p.cards(0)?), p.n(1)?);
            damage(Some(discard), bonus_damage(bonus))
        },
        follow: Follow::Nothing,
    },
    // --- つぎの番まで、この番のあいだの効果 ---
    Phrase {
        key: "次の相手の番、このワザを受けたポケモンは、にげるためのエネルギーが、{n}個ぶん多くなる。",
        build: |p, _| {
            let more = ContinuousEffect::RetreatCost(energies(p.n(0)?)?);
            lasting(Target::Active(OPPONENT), more, Duration::OpponentsNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番の終わりまで、このポケモンは、相手のポケモンからワザのダメージを受けない。",
        build: |_, _| {
            let none = ContinuousEffect::NoAttackDamage(FROM_OPPONENT);
            lasting(Target::This, none, Duration::UntilEndOfOpponentsNextTurn)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "次の相手の番の終わりまで、このポケモンは、相手のポケモンからワザのダメージや効果を受けない。",
        build: |_, _| {
            let until = Duration::UntilEndOfOpponentsNextTurn;
            let none = [
                ContinuousEffect::NoAttackDamage(FROM_OPPONENT),
                ContinuousEffect::NoAttackEffects(FROM_OPPONENT),
            ];
            effect(Effect::seq(
                none.map(|none| super::continuous(Target::This, none, until)),
            ))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "この番、{field}が使うワザの、相手のバトルポケモンへのダメージは、相手がすでにとったサイド1枚につき「+{n}」される。",
        build: |p, _| {
            effect(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: own_field(p, 0)?,
                effect: ContinuousEffect::DamageToOpponentsActive(p.params.signed(0)?),
                duration: Duration::ThisTurn,
                per: Some(PassiveCount::PrizesTaken(Whose::Opponent)),
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "この番、{field}が使うワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。",
        build: |p, _| {
            effect(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: own_field(p, 0)?,
                effect: ContinuousEffect::IgnoresOpponentsActiveEffects,
                duration: Duration::ThisTurn,
                per: None,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "この番の終わりまで、相手のバトルポケモンの特性は、すべてなくなる。",
        build: |_, _| {
            let active = FieldFilter::new(Whose::Opponent, Position::Active);
            effect(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: Recipients::Field(active),
                effect: ContinuousEffect::NegateAbilities,
                duration: Duration::ThisTurn,
                per: None,
            })
        },
        follow: Follow::RequiredNote("（新しくバトル場に出したポケモンもふくむ。）"),
    },
];

fn take(filter: CardFilter, selection: Selection, vars: &mut Vars) -> Result<Piece, BuildError> {
    effect(Effect::take_cards(
        CardZone::Discard,
        filter,
        selection,
        Destination::Hand,
        vars.fresh()?,
    ))
}

fn search_with(
    filter: CardFilter,
    selection: Selection,
    to: Destination,
    vars: &mut Vars,
) -> Result<Piece, BuildError> {
    effect(Effect::search_deck_revealed(
        filter,
        selection,
        to,
        vars.fresh()?,
    ))
}

/// 「」の名前のカードを指す句の型。
pub(crate) const NAMED: &[Phrase] = &[
    Phrase {
        key: "自分の手札から「{card_name}」を好きなだけ相手に見せて、その枚数×{n}ダメージ。",
        build: |p, v| {
            let shown = v.fresh()?;
            let show = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(YOU),
                    filter: CardFilter::SameName(p.params.card(0)?),
                    selection: Selection::AnyNumber,
                    store: shown,
                },
                Effect::Reveal { cards: shown },
            ]);
            times(Some(show), Expr::Count(shown), p.n(0)?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の場の「{card_name}」の数ぶんのダメカンを、相手のポケモン全員に、それぞれのせる。",
        build: |p, _| {
            let count = Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: named_target(p, 0)?,
            };
            effect(place(Target::Field(OPPONENT), count))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の山札を上から{n}枚見て、その中から{cards}（「{card_name}」をのぞく）を{n}枚選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let other = CardFilter::SameName(p.params.card(0)?);
            let filter = p.cards(0)?.except(other);
            look(DeckEnd::Top, p.n(0)?, filter, exactly(p.n(1)?), v)?.into_hand(true)
        },
        follow: Follow::Rest,
    },
    Phrase {
        key: "自分の山札から「{card_name}」を{n}枚選び、ベンチに出す。",
        build: |p, v| {
            let named = CardFilter::SameName(p.params.card(0)?);
            effect(Effect::search_deck(
                named,
                exactly(p.n(0)?),
                Destination::Bench,
                v.fresh()?,
            ))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の山札から「{card_name}」を{n}枚選び、{to}につける。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let (group, among) = to(p, 0)?;
            let named = CardFilter::SameName(p.params.card(0)?);
            effect(shuffled_if_attached(attach_chosen_among(
                own_deck(),
                named,
                exactly(1),
                group,
                among,
                v,
            )?))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分の{kind}を{n}匹まで選び、山札から「{card_name}」を1枚ずつつける。",
        build: |p, v| {
            let named = CardFilter::SameName(p.params.card(0)?);
            effect(shuffled_if_attached(attach_one_to_up_to(
                own_deck(),
                named,
                PokemonGroup::Field(YOU),
                single_kind(p, 0)?,
                p.n(0)?,
                v,
            )?))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "自分のトラッシュから「{card_name}」を{n}枚まで選び、相手に見せて、山札にもどして切る。",
        build: |p, v| recycle(CardFilter::SameName(p.params.card(0)?), p.n(0)?, v),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュから「{card_name}」と「{card_name}」をそれぞれ{n}枚まで選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let most = p.n(0)?;
            let one = |index| -> Result<_, BuildError> {
                Ok((CardFilter::SameName(p.params.card(index)?), most))
            };
            take_kinds(vec![one(0)?, one(1)?], v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュからポケモンとサポート（「{card_name}」をのぞく）を合計{n}枚まで選び、相手に見せて、山札にもどして切る。",
        build: |p, v| {
            let other = CardFilter::SameName(p.params.card(0)?);
            let supporter = CardFilter::Trainer(TrainerKind::Supporter).except(other);
            recycle(CardFilter::Pokemon.or(supporter), p.n(0)?, v)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "{pile}から{cards}を{n}枚選び、自分の「{card_name}」につける。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let from = zone(YOU, p.pile(0)?);
            effect(attach_chosen_among(
                from,
                energy_filter(p, 1)?,
                exactly(1),
                PokemonGroup::Field(YOU),
                named_target(p, 0)?,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分の手札から「{card_name}」を{n}枚選び、自分のポケモンにつける。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            effect(attach_chosen_among(
                hand_of(YOU),
                CardFilter::SameName(p.params.card(0)?).and(CardFilter::AttachableFromHand),
                exactly(1),
                PokemonGroup::Field(YOU),
                PokemonFilter::Any,
                v,
            )?)
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のベンチの「{card_name}」全員に、山札から{cards}を1枚ずつつける。",
        build: |p, v| {
            let (bench, named) = (PokemonGroup::Bench(YOU), named_target(p, 0)?);
            let attach = attach_one_to_each(own_deck(), energy_filter(p, 0)?, bench, named, v)?;
            effect(Effect::when(
                Cond::has_pokemon(bench, named),
                shuffled(attach),
            ))
        },
        follow: Follow::Shuffle,
    },
    Phrase {
        key: "このポケモンをベンチの「{card_name}」と入れ替える。",
        build: |p, v| {
            let with = v.fresh()?;
            effect(Effect::seq([
                choose_pokemon(PokemonGroup::Bench(YOU), named_target(p, 0)?, 1, with),
                Effect::Switch {
                    player: YOU,
                    with,
                    receiver: SwitchReceiver::Active,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のポケモン{n}匹に、自分の場の「{card_name}」の数×{n}ダメージ。",
        build: |p, v| {
            let count = Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: named_target(p, 0)?,
            };
            let amount = mul(count, p.n(1)?);
            let (field, any) = (PokemonGroup::Field(OPPONENT), PokemonFilter::Any);
            without_printed(super::hit_chosen_by(field, any, p.n(0)?, v, |_| Ok(amount)))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "自分の場の「{card_name}」の数ぶん、相手の山札を上からトラッシュする。",
        build: |p, v| {
            effect(Effect::DiscardDeckTop {
                player: OPPONENT,
                count: Expr::PokemonMatching {
                    from: PokemonGroup::Field(YOU),
                    filter: named_target(p, 0)?,
                },
                store: v.fresh()?,
            })
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "自分のトラッシュにある「{card_name}」と「{card_name}」の枚数×{n}ダメージ追加。",
        build: |p, _| {
            let either =
                CardFilter::SameName(p.params.card(0)?).or(CardFilter::SameName(p.params.card(1)?));
            let count = Expr::CardsMatching {
                from: own_discard(),
                filter: either,
            };
            damage(None, bonus_damage(mul(count, p.n(0)?)))
        },
        follow: Follow::Nothing,
    },
];

fn prizes_are_any(player: PlayerSpec, counts: &[u16]) -> Cond {
    Cond::Or(
        counts
            .iter()
            .map(|&n| Cond::Compare(Expr::PrizesRemaining(player), Cmp::Eq, Expr::Const(n)))
            .collect(),
    )
}

/// 条件の句の型。
pub(crate) const CONDITIONS: &[Condition] = &[
    Condition {
        key: "相手のサイドの残り枚数が{n}枚・{n}枚・{n}枚",
        build: |p| Ok(prizes_are_any(OPPONENT, &[p.n(0)?, p.n(1)?, p.n(2)?])),
    },
    Condition {
        key: "自分のサイドの残り枚数が{n}枚・{n}枚・{n}枚",
        build: |p| Ok(prizes_are_any(YOU, &[p.n(0)?, p.n(1)?, p.n(2)?])),
    },
    Condition {
        key: "相手のサイドの残り枚数が{n}枚・{n}枚",
        build: |p| Ok(prizes_are_any(OPPONENT, &[p.n(0)?, p.n(1)?])),
    },
    Condition {
        key: "自分のバトルポケモンが名前に「ヒスイ」とつくポケモン",
        build: |_| {
            let hisui = PokemonFilter::NameContains(name_part("ヒスイ")?);
            Ok(Cond::has_pokemon(PokemonGroup::Active(YOU), hisui))
        },
    },
    Condition {
        key: "自分の場のポケモンがバトルポケモンだけ",
        build: |_| Ok(not(at_least_one(Expr::PokemonCount(Target::Bench(YOU))))),
    },
    Condition {
        key: "自分の場にエネルギーが{n}個以上ある",
        build: |p| {
            Ok(Cond::Compare(
                Expr::Energies(Target::Field(YOU)),
                Cmp::Ge,
                Expr::Const(p.n(0)?),
            ))
        },
    },
    Condition {
        key: "自分の手札の枚数が、相手の手札の枚数より多い",
        build: |_| Ok(Cond::Compare(hand(YOU), Cmp::Gt, hand(OPPONENT))),
    },
    Condition {
        key: "自分のトラッシュに{cards}が1枚もない",
        build: |p| {
            Ok(not(at_least_one(Expr::CardsMatching {
                from: own_discard(),
                filter: p.cards(0)?,
            })))
        },
    },
    Condition {
        key: "自分のベンチポケモンと相手のベンチポケモンの数が同じ",
        build: |_| {
            Ok(Cond::Compare(
                Expr::PokemonCount(Target::Bench(YOU)),
                Cmp::Eq,
                Expr::PokemonCount(Target::Bench(OPPONENT)),
            ))
        },
    },
    Condition {
        key: "自分のベンチポケモンの数が{n}匹以下",
        build: |p| {
            Ok(Cond::Compare(
                Expr::PokemonCount(Target::Bench(YOU)),
                Cmp::Le,
                Expr::Const(p.n(0)?),
            ))
        },
    },
    Condition {
        key: "自分のベンチの{type}ポケモンにダメカンがのっている",
        build: |p| {
            let of_type = PokemonFilter::OfType(p.params.energy_type(0)?);
            let hurt = super::field::damaged(of_type)?;
            Ok(Cond::has_pokemon(PokemonGroup::Bench(YOU), hurt))
        },
    },
    Condition {
        key: "相手のバトルポケモンの残りHPが「{n}」以下",
        build: |p| {
            let weak = PokemonFilter::RemainingHpAtMost(Hp(p.n(0)?));
            Ok(Cond::Matches(Target::Active(OPPONENT), weak))
        },
    },
];

/// 「」の名前のカードを指す条件の句の型。
pub(crate) const NAMED_CONDITIONS: &[Condition] = &[
    // 「」には、特殊エネルギーか「ポケモンのどうぐ」の名前が書かれる。
    Condition {
        key: "このポケモンに「{card_name}」がついている",
        build: |p| {
            let named = CardFilter::SameName(p.params.card(0)?);
            let on = |from| {
                at_least_one(Expr::CardsMatching {
                    from,
                    filter: named.clone(),
                })
            };
            Ok(Cond::Or(vec![
                on(CardSource::Attached(Target::This)),
                on(CardSource::Tools(Target::This)),
            ]))
        },
    },
    Condition {
        key: "場に「{card_name}」が出ている",
        build: |p| {
            Ok(at_least_one(Expr::CardsMatching {
                from: CardSource::Stadium,
                filter: CardFilter::SameName(p.params.card(0)?),
            }))
        },
    },
];

fn field_at(p: &Bound, index: usize) -> Result<FieldFilter, BuildError> {
    let SlotValue::Field(filter) = p.slot(index)? else {
        return Err(BuildError::Unsupported("{field} ではない変数を引いた"));
    };
    Ok(*filter)
}

fn on(filter: FieldFilter, effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::Field(filter), effect)
}

fn this(effect: ContinuousEffect) -> Vec<Passive> {
    vec![Passive::new(Recipients::This, effect)]
}

fn small(n: u16) -> Result<u8, BuildError> {
    u8::try_from(n).map_err(|_| BuildError::Unsupported("数が大きすぎる"))
}

/// 自分の場の、「」の名前のものをのぞいたポケモン。
fn own_except(p: &Bound) -> Result<FieldFilter, BuildError> {
    Ok(FieldFilter::new(Whose::Own, Position::Any).except_named(p.params.card(0)?))
}

/// 特性とスタジアムの継続効果の句の型。
pub(crate) const PASSIVES: &[PassivePhrase] = &[
    PassivePhrase {
        key: "相手の場の{kind}の数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。",
        build: |p| {
            let kind =
                FieldFilter::new(Whose::Opponent, Position::Any).tagged(TagFilter::With(p.tag(0)?));
            let cheaper = Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1));
            Ok(vec![cheaper.per(PassiveCount::Pokemon(kind))])
        },
    },
    // 1 匹のポケモンは、バトルスタイルを 1 つだけ持つ。
    PassivePhrase {
        key: "相手の場の「いちげき」「れんげき」「フュージョン」のポケモンの数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。",
        build: |_| {
            let styles = [
                CardTag::SingleStrike,
                CardTag::RapidStrike,
                CardTag::FusionStrike,
            ];
            Ok(styles
                .map(|style| {
                    let cheaper = Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1));
                    let theirs = FieldFilter::new(Whose::Opponent, Position::Any)
                        .tagged(TagFilter::With(style));
                    cheaper.per(PassiveCount::Pokemon(theirs))
                })
                .to_vec())
        },
    },
    PassivePhrase {
        key: "このポケモンがワザを使うためのエネルギーは、無色エネルギー{n}個ぶん少なくなる。",
        build: |p| Ok(this(ContinuousEffect::AttackCost(-energies(p.n(0)?)?))),
    },
    PassivePhrase {
        key: "このポケモンが、相手の{kind}からワザのダメージを受けてきぜつしても、相手はサイドをとれない。",
        build: |p| {
            let when = KnockOutCondition::AttackDamageFromOpponentsWithTag(p.tag(0)?);
            Ok(this(ContinuousEffect::NoPrizesTaken(when)))
        },
    },
    PassivePhrase {
        key: "このポケモンが相手の{attacker}から受けるワザのダメージは「-{n}」される。",
        build: |p| {
            Ok(this(ContinuousEffect::DamageTakenFromOpponents {
                amount: -p.params.signed(0)?,
                from: attacker_at(p, 0)?,
            }))
        },
    },
    PassivePhrase {
        key: "{field}が、相手の{attacker}から受けるワザのダメージは「-{n}」される。",
        build: |p| {
            let less = ContinuousEffect::DamageTakenFromOpponents {
                amount: -p.params.signed(0)?,
                from: attacker_at(p, 1)?,
            };
            Ok(vec![on(field_at(p, 0)?, less)])
        },
    },
    PassivePhrase {
        key: "{field}が使うワザの、相手のバトル場の「ポケモンVMAX」へのダメージは「+{n}」される。",
        build: |p| {
            let more = ContinuousEffect::DamageToOpponentsActiveWithTag {
                amount: p.params.signed(0)?,
                tag: CardTag::VMax,
            };
            Ok(vec![on(field_at(p, 0)?, more)])
        },
    },
    PassivePhrase {
        key: "{field}が使うワザのダメージは、相手のバトルポケモンの抵抗力を計算しない。",
        build: |p| {
            Ok(vec![on(
                field_at(p, 0)?,
                ContinuousEffect::IgnoresResistance,
            )])
        },
    },
    PassivePhrase {
        key: "{field}は、特殊状態にならず、受けている特殊状態は、すべて回復する。",
        build: |p| {
            let field = field_at(p, 0)?;
            Ok(NO_CONDITIONS.map(|effect| on(field, effect)).to_vec())
        },
    },
    PassivePhrase {
        key: "{field}は、{condition}にならず、受けている{condition}は、すべて回復する。",
        build: |p| {
            let (field, only) = (field_at(p, 0)?, same_condition(p)?);
            Ok(vec![
                on(field, ContinuousEffect::NoCondition(only)),
                on(field, ContinuousEffect::RecoversFrom(only)),
            ])
        },
    },
    PassivePhrase {
        key: "{type}エネルギーがついている自分のたねポケモン全員は、相手の{attacker}からワザのダメージを受けない。",
        build: |p| {
            let basics = FieldFilter::new(Whose::Own, Position::Any)
                .of_stage(Stage::Basic)
                .with_energy(ptcg_engine::EnergyFilter::AtLeast {
                    energy_type: p.params.energy_type(0)?,
                    count: 1,
                });
            let none = ContinuousEffect::NoAttackDamageFromOpponents(attacker_at(p, 0)?);
            Ok(vec![on(basics, none)])
        },
    },
    PassivePhrase {
        key: "{type}エネルギーがついている自分のポケモン（「{card_name}」をのぞく）全員は、相手のポケモンから特性の効果を受けない。",
        build: |p| {
            let others = own_except(p)?.with_energy(ptcg_engine::EnergyFilter::AtLeast {
                energy_type: p.params.energy_type(0)?,
                count: 1,
            });
            Ok(vec![on(
                others,
                ContinuousEffect::NoOpponentsAbilityEffects,
            )])
        },
    },
    PassivePhrase {
        key: "相手の場のポケモンの特性（「{card_name}」をのぞく）は、すべてなくなる。",
        build: |p| super::ability::negate(p, FieldFilter::new(Whose::Opponent, Position::Any)),
    },
    PassivePhrase {
        key: "相手は手札からポケモンを出して進化させられない。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Players(Whose::Opponent),
                ContinuousEffect::CannotEvolveFromHand,
            )])
        },
    },
    PassivePhrase {
        key: "相手のバトルポケモンは、どくでのせるダメカンの数が{n}個多くなる。",
        build: |p| {
            let change = CounterChange::More(small(p.n(0)?)?);
            Ok(vec![active_counters(CounterCondition::Poisoned, change)])
        },
    },
    PassivePhrase {
        key: "相手のバトルポケモンは、やけどでのせるダメカンの数が{n}個になる。",
        build: |p| {
            let change = CounterChange::Become(small(p.n(0)?)?);
            Ok(vec![active_counters(CounterCondition::Burned, change)])
        },
    },
    PassivePhrase {
        key: "{field}の抵抗力は、すべてなくなる。",
        build: |p| Ok(vec![on(field_at(p, 0)?, ContinuousEffect::NoResistance)]),
    },
    PassivePhrase {
        key: "{field}のにげるためのエネルギーは、それぞれ{n}個ぶん多くなる。",
        build: |p| {
            let more = ContinuousEffect::RetreatCost(energies(p.n(0)?)?);
            Ok(vec![on(field_at(p, 0)?, more)])
        },
    },
];

/// 相手のバトルポケモンの、特殊状態でのせるダメカンの数を変える。
fn active_counters(condition: CounterCondition, change: CounterChange) -> Passive {
    on(
        FieldFilter::new(Whose::Opponent, Position::Active),
        ContinuousEffect::ConditionCounters { condition, change },
    )
}

/// 「{condition}にならず、受けている{condition}は」の、同じ特殊状態。
fn same_condition(p: &Bound) -> Result<ConditionImmunity, BuildError> {
    let condition = condition(p)?;
    if p.params.condition(1)? != condition {
        return Err(BuildError::Unsupported("2 つの特殊状態が違う"));
    }
    Ok(ConditionImmunity::Only(condition))
}

/// 「ポケモンのどうぐ」の継続効果の句の型。
pub(crate) const TOOL_PASSIVES: &[PassivePhrase] = &[
    PassivePhrase {
        key: "このカードをつけているポケモンは、進化前に持っていたワザを、すべて使える。",
        build: |_| {
            Ok(this(ContinuousEffect::UseAttacksOf(
                AttackLender::EvolvedFrom,
            )))
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、このカードに書かれているワザを使える。",
        build: |p| match p.slot(0)? {
            // 種類を絞らないものは、番の終わりのトラッシュまで含めて全体の型で読む
            SlotValue::Holder(None) => Err(BuildError::Unsupported("種類を絞ったものだけ")),
            SlotValue::Holder(Some(_))
            | SlotValue::Who(_)
            | SlotValue::Cards(_)
            | SlotValue::Count(_)
            | SlotValue::Held(_)
            | SlotValue::Kind(_)
            | SlotValue::Coins(_)
            | SlotValue::Mine(_)
            | SlotValue::Pile(_)
            | SlotValue::To(..)
            | SlotValue::Kinds(_)
            | SlotValue::Field(_)
            | SlotValue::Attacker(_) => {
                holder(p, ContinuousEffect::UseAttacksOf(AttackLender::ThisTool))
            }
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、相手のポケモンから特性の効果を受けない。",
        build: |p| holder(p, ContinuousEffect::NoOpponentsAbilityEffects),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は{condition}にならず、受けている{condition}は、すべて回復する。",
        build: |p| {
            let only = same_condition(p)?;
            let mut passives = holder(p, ContinuousEffect::NoCondition(only))?;
            passives.extend(holder(p, ContinuousEffect::RecoversFrom(only))?);
            Ok(passives)
        },
    },
];

/// 継続効果が働く条件の句の型。
pub(crate) const WHILES: &[While] = &[
    While {
        key: "このポケモンに「{card_name}」がついている",
        build: |p| Ok(PassiveCondition::ToolAttached(p.params.card(0)?)),
    },
    While {
        key: "このポケモンにダメカンがのっている",
        build: |_| {
            let hurt = ptcg_engine::FieldState::CountersAtLeast(1);
            let own = FieldFilter::new(Whose::Own, Position::Any);
            Ok(PassiveCondition::Holder(own.in_state(hurt)))
        },
    },
];
