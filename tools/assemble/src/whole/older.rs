//! 剣盾期のカードの、効果文の全体の型（[`super`]、#194）。

use ptcg_cards::parts::{
    AttackText, TrainerText, before_damage, bonus_damage, effects, passives, stadium_use,
    times_damage,
};
use ptcg_engine::{
    Ability, CardFilter, CardSource, CardTag, CardZone, Cond, ConditionImmunity, ContinuousEffect,
    Destination, Effect, Expr, Flips, Passive, PlayerSpec, PokemonAction, PokemonFilter,
    PokemonGroup, Position, Recipients, Selection, SwitchReceiver, Target, TrainerKind, UseEffect,
    Whose,
};

use super::{Whole, attached_to_one};
use crate::phrase::field::own_discard;
use crate::phrase::passive::at;
use crate::phrase::usage::draw;
use crate::phrase::{
    Bound, BuildError, Vars, at_least_one, attach_to_one_of, condition, exactly, hand_of,
    indicator, look_at_hand, mul, return_and_shuffle, up_to,
};
use crate::slot::{any_energy, evolved};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

fn optional(chooser: PlayerSpec, effect: Effect) -> Effect {
    Effect::Optional {
        chooser,
        effect: Box::new(effect),
    }
}

fn small(n: u16) -> Result<u8, BuildError> {
    u8::try_from(n).map_err(|_| BuildError::Unsupported("数が大きすぎる"))
}

/// 自分の山札を上から見て、すべて手札に加えるか、すべてトラッシュして同じ枚数を引く。
fn keep_or_replace(p: &Bound, v: &mut Vars) -> Result<Effect, BuildError> {
    let count = p.n(0)?;
    if p.n(1)? != count {
        return Err(BuildError::Unsupported("引く枚数が、見た枚数と違う"));
    }
    let looked = v.fresh()?;
    let put = |to| Effect::MoveCards { cards: looked, to };
    Ok(Effect::seq([
        Effect::LookAtDeckTop {
            player: YOU,
            count: Expr::Const(count),
            store: looked,
        },
        Effect::ChooseOne {
            chooser: YOU,
            options: vec![
                put(Destination::Hand),
                Effect::seq([put(Destination::Discard), draw(YOU, Expr::Const(count))]),
            ],
        },
    ]))
}

/// 後攻プレイヤーの最初の番だけ、行うことを変える。
fn on_second_players_first_turn(then: Effect, otherwise: Effect) -> Effect {
    Effect::If {
        cond: Cond::SecondPlayersFirstTurn,
        then: Box::new(then),
        otherwise: Some(Box::new(otherwise)),
    }
}

/// コインを 1 回投げ、オモテとウラで別のことを行う。
fn by_flip(heads: Effect, tails: Effect, v: &mut Vars) -> Result<Effect, BuildError> {
    let coins = v.fresh()?;
    Ok(Effect::seq([
        Effect::FlipCoins {
            flips: Flips::Times(Expr::Const(1)),
            store: coins,
        },
        Effect::If {
            cond: at_least_one(Expr::Heads(coins)),
            then: Box::new(heads),
            otherwise: Some(Box::new(tails)),
        },
    ]))
}

fn search(filter: CardFilter, selection: Selection, v: &mut Vars) -> Result<Effect, BuildError> {
    let to = Destination::Hand;
    Ok(Effect::search_deck_revealed(
        filter,
        selection,
        to,
        v.fresh()?,
    ))
}

/// 自分のトラッシュの基本エネルギーをすべて相手に見せ、枚数でダメージを決めてから、山札にもどして切る。
fn show_basic_energies(
    v: &mut Vars,
    amount: impl FnOnce(Expr) -> AttackText,
) -> Result<AttackText, BuildError> {
    let shown = v.fresh()?;
    let collect = Effect::CollectCards {
        from: own_discard(),
        filter: CardFilter::BasicEnergy,
        store: shown,
    };
    Ok(before_damage(collect)
        .and(amount(Expr::Count(shown)))
        .and(effects(return_and_shuffle(YOU, shown))))
}

/// 化石の効果文。自分の番にトラッシュできることは、エンジンが持つ。
fn fossil(immune: bool) -> TrainerText {
    let immunity = ConditionImmunity::All;
    let immune = immune.then_some(this(ContinuousEffect::NoCondition(immunity)));
    let stays = this(ContinuousEffect::Cannot(PokemonAction::Retreat));
    TrainerText::Fossil(immune.into_iter().chain([stays]).collect())
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    Whole {
        key: "自分の山札から{type}エネルギーを{n}枚選び、自分のポケモンにつける。そして山札を切る。\
              後攻プレイヤーの最初の番なら、つけられる枚数は{n}枚までになり、自分のポケモン1匹につける。",
        build: |p, v| {
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let one = attached_to_one(energy.clone(), exactly(p.n(0)?), v)?;
            let more = attached_to_one(energy, up_to(p.n(1)?), v)?;
            Ok(effects(on_second_players_first_turn(more, one)))
        },
    },
    Whole {
        key: "自分の山札から{type}ポケモンを{n}枚選び、相手に見せて、手札に加える。そして山札を切る。\
              後攻プレイヤーの最初の番なら、手札に加えられる{type}ポケモンの枚数は{n}枚までになる。",
        build: |p, v| {
            let of_type = p.params.energy_type(0)?;
            if p.params.energy_type(1)? != of_type {
                return Err(BuildError::Unsupported("2 つのタイプが違う"));
            }
            let pokemon = CardFilter::PokemonOfType(of_type);
            let one = search(pokemon.clone(), exactly(p.n(0)?), v)?;
            let more = search(pokemon, up_to(p.n(1)?), v)?;
            Ok(effects(on_second_players_first_turn(more, one)))
        },
    },
    Whole {
        key: "自分のトラッシュにある基本エネルギーをすべて相手に見せ、その枚数×{n}ダメージ追加。\
              その後、見せたエネルギーを山札にもどして切る。",
        build: |p, v| {
            let unit = p.n(0)?;
            show_basic_energies(v, |count| bonus_damage(mul(count, unit)))
        },
    },
    Whole {
        key: "自分のトラッシュにある基本エネルギーをすべて相手に見せ、その枚数×{n}ダメージ。\
              その後、見せたエネルギーを山札にもどして切る。",
        build: |p, v| {
            let unit = p.n(0)?;
            show_basic_energies(v, |count| times_damage(count, unit))
        },
    },
    // 見せなければ、山札も切らない（上級ガイド p.61）。
    Whole {
        key: "自分の手札から「れんげき」のカードを好きなだけ相手に見せて、その枚数×{n}ダメージ。\
              その後、見せた「れんげき」のカードを山札にもどして切る。",
        build: |p, v| {
            let shown = v.fresh()?;
            let show = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(YOU),
                    filter: CardFilter::WithTag(CardTag::RapidStrike),
                    selection: Selection::AnyNumber,
                    store: shown,
                },
                Effect::Reveal { cards: shown },
            ]);
            let back = Effect::when(
                at_least_one(Expr::Count(shown)),
                return_and_shuffle(YOU, shown),
            );
            Ok(before_damage(show)
                .and(times_damage(Expr::Count(shown), p.n(0)?))
                .and(effects(back)))
        },
    },
    Whole {
        key: "相手の手札を見て、その中にエネルギーがあるなら、{n}ダメージ追加。",
        build: |p, v| {
            let any = at_least_one(Expr::CardsMatching {
                from: hand_of(OPPONENT),
                filter: any_energy(),
            });
            let bonus = bonus_damage(mul(indicator(&any), p.n(0)?));
            Ok(before_damage(look_at_hand(v.fresh()?)).and(bonus))
        },
    },
    Whole {
        key: "相手の手札を見て、その中にエネルギーがあるなら、相手のバトルポケモンを{condition}にする。",
        build: |p, v| {
            let any = at_least_one(Expr::CardsMatching {
                from: hand_of(OPPONENT),
                filter: any_energy(),
            });
            let apply = Effect::apply_condition(Target::Active(OPPONENT), condition(p)?);
            Ok(effects(Effect::seq([
                look_at_hand(v.fresh()?),
                Effect::when(any, apply),
            ])))
        },
    },
    Whole {
        key: "自分のベンチポケモンを好きなだけトラッシュし、トラッシュしたベンチポケモンの数×{n}ダメージ追加。",
        build: |p, v| {
            let chosen = v.fresh()?;
            // ポケモンの数は、ついているカードと一緒にトラッシュする前に数える
            let count = v.fresh()?;
            let discard = Effect::seq([
                Effect::ChoosePokemon {
                    chooser: YOU,
                    from: PokemonGroup::Bench(YOU),
                    filter: PokemonFilter::Any,
                    selection: Selection::AnyNumber,
                    store: chosen,
                },
                Effect::SetNumber {
                    value: Expr::Count(chosen),
                    store: count,
                },
                Effect::MoveCards {
                    cards: chosen,
                    to: Destination::Discard,
                },
            ]);
            Ok(before_damage(discard).and(bonus_damage(mul(Expr::Count(count), p.n(0)?))))
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚見て、そのカードを手札に加える。\
              または、そのカードをトラッシュし、自分の山札を{n}枚引く。",
        build: |p, v| Ok(effects(keep_or_replace(p, v)?)),
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "このポケモンは、「ポケモンのどうぐ」を{n}枚までつけられる。\
              （この特性がなくなったとき、自分は「ポケモンのどうぐ」を1枚になるようにトラッシュする。）",
        build: |p, _| {
            let capacity = ContinuousEffect::ToolCapacity(small(p.n(0)?)?);
            Ok(passives(vec![this(capacity)]))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、相手がベンチに出せるポケモンの数は{n}匹になる。\
              相手のベンチに{n}匹以上いるなら、相手はベンチが{n}匹になるまでポケモンをトラッシュする。\
              ［ベンチの数を変更する効果は、少ない数が優先される。］",
        build: |p, _| {
            let capacity = p.n(0)?;
            if p.n(1)? != capacity.saturating_add(1) || p.n(2)? != capacity {
                return Err(BuildError::Unsupported("ベンチの数が合わない"));
            }
            let limit = ContinuousEffect::BenchCapacity(small(capacity)?);
            let limit = Passive::new(Recipients::Players(Whose::Opponent), limit);
            Ok(passives(vec![limit.only_while(at(Position::Active))]))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    Whole {
        key: "自分の山札を上から{n}枚見て、そのカードを手札に加える。\
              または、そのカードをトラッシュし、自分の山札を{n}枚引く。",
        build: |p, v| Ok(UseEffect::new(keep_or_replace(p, v)?).into()),
    },
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札をすべて山札にもどして切ってよい。\
              その場合、自分の山札を{n}枚引く。この効果を使ったなら、自分の番は終わる。",
        build: |p, v| {
            let hand = v.fresh()?;
            Ok(stadium_use(UseEffect::new(Effect::seq([
                Effect::CollectCards {
                    from: hand_of(YOU),
                    filter: CardFilter::Any,
                    store: hand,
                },
                return_and_shuffle(YOU, hand),
                draw(YOU, Expr::Const(p.n(0)?)),
                Effect::EndTurn,
            ]))))
        },
    },
    // ベンチにポケモンがいないときと、山札が無いときは使えない。オモテにしたカードは相手に見せ、基本闘エネルギーなら
    // 必ずつける。「ストーン闘エネルギー」は手札に加える（公式 Q&A のガッツのつるはし）。
    Whole {
        key: "自分の山札を上から{n}枚オモテにして、そのカードが{type}エネルギーなら、自分のベンチポケモンにつける。\
              {type}エネルギーでないなら、相手に見せて、手札に加える。",
        build: |p, v| {
            let energy_type = p.params.energy_type(0)?;
            if p.n(0)? != 1 || p.params.energy_type(1)? != energy_type {
                return Err(BuildError::Unsupported(
                    "1 枚でないか、エネルギーのタイプが違う",
                ));
            }
            let (looked, bench) = (v.fresh()?, PokemonGroup::Bench(YOU));
            let is_energy = at_least_one(Expr::CardsMatching {
                from: CardSource::Chosen(looked),
                filter: CardFilter::EnergyOf(energy_type),
            });
            let show = Effect::seq([
                Effect::LookAtDeckTop {
                    player: YOU,
                    count: Expr::Const(1),
                    store: looked,
                },
                Effect::Reveal { cards: looked },
                Effect::If {
                    cond: is_energy,
                    then: Box::new(attach_to_one_of(looked, bench, PokemonFilter::Any, v)?),
                    otherwise: Some(Box::new(Effect::MoveCards {
                        cards: looked,
                        to: Destination::Hand,
                    })),
                },
            ]);
            let benched = Cond::has_pokemon(bench, PokemonFilter::Any);
            Ok(UseEffect::new(Effect::when(benched, show)).into())
        },
    },
    // 山札を上から見て、選んだグッズをトラッシュする。残りが無くても切る（公式 Q&A のマサキの転送）。
    Whole {
        key: "相手の山札を上から{n}枚見て、その中からグッズを好きなだけ選び、トラッシュする。\
              残りのカードは山札にもどして切る。",
        build: |p, v| {
            let (looked, items) = (v.fresh()?, v.fresh()?);
            let discard = Effect::seq([
                Effect::LookAtDeckTop {
                    player: OPPONENT,
                    count: Expr::Const(p.n(0)?),
                    store: looked,
                },
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Looked(looked),
                    filter: CardFilter::Trainer(TrainerKind::Item),
                    selection: Selection::AnyNumber,
                    store: items,
                },
                Effect::MoveCards {
                    cards: items,
                    to: Destination::Discard,
                },
                Effect::ShuffleDeck { player: OPPONENT },
            ]);
            Ok(UseEffect::new(discard).into())
        },
    },
    Whole {
        key: "自分の山札からたねポケモンを{n}枚選び、ベンチに出す。そして山札を切る。\
              のぞむなら、出したポケモンとバトルポケモンを入れ替える。",
        build: |p, v| {
            let (basic, before, called) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let selection = exactly(p.n(0)?);
            let bench = Destination::Bench;
            let call = Effect::search_deck(CardFilter::BasicPokemon, selection, bench, basic);
            // 出したポケモンは、出す前のベンチにいなかったポケモン
            let collect = |filter, store| Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(YOU),
                filter,
                store,
            };
            let switch = Effect::seq([
                collect(PokemonFilter::Other(before), called),
                Effect::Switch {
                    player: YOU,
                    with: called,
                    receiver: SwitchReceiver::Active,
                },
            ]);
            let wish = Effect::when(at_least_one(Expr::Count(basic)), optional(YOU, switch));
            let room = at_least_one(Expr::BenchRoom(YOU));
            let first = collect(PokemonFilter::Any, before);
            Ok(UseEffect::new(Effect::seq([first, call, wish]))
                .when(room)
                .into())
        },
    },
    Whole {
        key: "自分の山札を{n}枚引く。相手は、のぞむなら、山札を{n}枚引く。\
              その場合、自分は、さらに山札を{n}枚引く。",
        build: |p, _| {
            let [first, theirs, more] = [p.n(0)?, p.n(1)?, p.n(2)?].map(Expr::Const);
            let accept = Effect::seq([draw(OPPONENT, theirs), draw(YOU, more)]);
            let effect = Effect::seq([draw(YOU, first), optional(OPPONENT, accept)]);
            Ok(UseEffect::new(effect).into())
        },
    },
    Whole {
        key: "自分の手札を1枚選び、残りの手札をすべてトラッシュする。その後、山札を{n}枚引く。\
              （自分の手札がこのカード1枚だけなら、このカードは使えない。）",
        build: |p, v| {
            let (kept, rest) = (v.fresh()?, v.fresh()?);
            let hand = Expr::CardsIn {
                player: YOU,
                zone: CardZone::Hand,
            };
            let effect = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(YOU),
                    filter: CardFilter::Any,
                    selection: exactly(1),
                    store: kept,
                },
                crate::phrase::discard_all(hand_of(YOU), CardFilter::NotChosen(kept), rest),
                draw(YOU, Expr::Const(p.n(0)?)),
            ]);
            Ok(UseEffect::new(effect).when(at_least_one(hand)).into())
        },
    },
    Whole {
        key: "コインを1回投げる。オモテなら進化ポケモン、ウラならたねポケモンを自分の山札から{n}枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |p, v| {
            let count = p.n(0)?;
            let heads = search(evolved(), exactly(count), v)?;
            let tails = search(CardFilter::BasicPokemon, exactly(count), v)?;
            Ok(UseEffect::new(by_flip(heads, tails, v)?).into())
        },
    },
    Whole {
        key: "コインを1回投げる。オモテならポケモンを{n}枚まで、ウラならたねポケモンを{n}枚、\
              自分の山札から選び、相手に見せて、手札に加える。そして山札を切る。",
        build: |p, v| {
            let heads = search(CardFilter::Pokemon, up_to(p.n(0)?), v)?;
            let tails = search(CardFilter::BasicPokemon, exactly(p.n(1)?), v)?;
            Ok(UseEffect::new(by_flip(heads, tails, v)?).into())
        },
    },
    Whole {
        key: "このカードは、HP{n}の{type}タイプのたねポケモンとして、場に出せる。\
              自分の番の中でなら、場に出ているこのカードをトラッシュできる。\
              このカードは、特殊状態にならず、にげられない。",
        build: |_, _| Ok(fossil(true)),
    },
    Whole {
        key: "このカードは、HP{n}の{type}タイプのたねポケモンとして、場に出せる。\
              自分の番の中でなら、場に出ているこのカードをトラッシュできる。\
              このカードは、にげられない。",
        build: |_, _| Ok(fossil(false)),
    },
    // ベンチが多いときのトラッシュは、カードの持ち主から行うことも含めて、エンジンが持つ。
    Whole {
        key: "おたがいのプレイヤーがベンチに出せるポケモンの数は、{n}匹になる。\
              ［ベンチの数を変更する効果は、少ない数が優先される。］\
              （このカードが場に出たとき、ベンチが{n}匹以上いるプレイヤーは、{n}匹になるまでトラッシュする。\
              トラッシュするのは、このカードの持ち主から。）",
        build: |p, _| {
            let capacity = p.n(0)?;
            if p.n(1)? != capacity.saturating_add(1) || p.n(2)? != capacity {
                return Err(BuildError::Unsupported("ベンチの数が合わない"));
            }
            bench_stadium(capacity)
        },
    },
    Whole {
        key: "おたがいのプレイヤーがベンチに出せるポケモンの数は、{n}匹になる。\
              （このカードがトラッシュされたとき、ベンチに6匹以上いるプレイヤーは、ベンチが5匹になるまで\
              ポケモンをトラッシュする。トラッシュするのは、このカードの持ち主から。）",
        build: |p, _| bench_stadium(p.n(0)?),
    },
    // 手札は使ったこのカードを数えない。
    Whole {
        key: "自分の手札を好きなだけ選び、好きな順番に入れ替えて、山札の下にもどす。\
              その後、もどした枚数ぶん、山札を引く。",
        build: |_, v| {
            let chosen = v.fresh()?;
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(YOU),
                    filter: CardFilter::Any,
                    selection: Selection::AnyNumber,
                    store: chosen,
                },
                Effect::MoveCards {
                    cards: chosen,
                    to: Destination::DeckBottom,
                },
                draw(YOU, Expr::Count(chosen)),
            ]))
            .into())
        },
    },
    Whole {
        key: "自分の手札を1枚選び、山札の上のカードと入れ替える。",
        build: |_, v| {
            let (chosen, top) = (v.fresh()?, v.fresh()?);
            let deck = Expr::CardsIn {
                player: YOU,
                zone: CardZone::Deck,
            };
            let swap = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(YOU),
                    filter: CardFilter::Any,
                    selection: exactly(1),
                    store: chosen,
                },
                Effect::LookAtDeckTop {
                    player: YOU,
                    count: Expr::Const(1),
                    store: top,
                },
                Effect::MoveCards {
                    cards: top,
                    to: Destination::Hand,
                },
                Effect::MoveCards {
                    cards: chosen,
                    to: Destination::DeckTop,
                },
            ]);
            Ok(UseEffect::new(swap).when(at_least_one(deck)).into())
        },
    },
];

fn bench_stadium(capacity: u16) -> Result<TrainerText, BuildError> {
    let capacity = ContinuousEffect::BenchCapacity(small(capacity)?);
    let players = Recipients::Players(Whose::Both);
    Ok(TrainerText::Passives(vec![Passive::new(players, capacity)]))
}
