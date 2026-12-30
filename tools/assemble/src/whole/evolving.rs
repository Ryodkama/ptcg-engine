//! 進化のしかたと退化のしかたを決める効果文の全体の型（#344）。

use ptcg_cards::parts::{AttackText, TrainerText, declared, effects, passives};
use ptcg_engine::{
    Ability, CardFilter, CardSource, CardTag, CardZone, Cmp, Cond, ContinuousEffect, Declared,
    DeclaredWhen, Destination, Effect, EvolveTiming, Expr, FieldFilter, Flips, Passive,
    PassiveCondition, PlayerSpec, PokemonFilter, PokemonGroup, Position, Recipients, Selection,
    Stage, TagFilter, Target, Trigger, TriggerPokemon, TriggerWhen, UseEffect, Var, Whose,
};

use super::Whole;
use super::decks::place;
use super::pool_attacks::{choose, when_heads};
use super::sword_shield::{
    collect, extra_cost, if_else, matching, move_to, named, once_a_turn, optional, paid, pick,
};
use crate::phrase::{
    BuildError, all_cards, at_least_one, choose_pokemon, evolve_this, exactly, hand_of, own_deck,
    shuffled, up_to,
};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

fn once() -> Flips {
    Flips::Times(Expr::Const(1))
}

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

/// `target` の「進化カード」を 1 枚はがす。
fn devolve(target: Target, to: Destination) -> Effect {
    Effect::Devolve { target, to }
}

/// `target` の「進化カード」を、1 枚以上好きなだけはがす。
fn devolve_freely(target: Target, to: Destination) -> Effect {
    let evolved = || Cond::HasPreEvolution(target);
    let last = Effect::when(evolved(), optional(YOU, devolve(target, to)));
    let second = Effect::seq([devolve(target, to), last]);
    let more = Effect::when(evolved(), optional(YOU, second));
    Effect::seq([devolve(target, to), more])
}

/// 変数 `card` に入っているカードがあれば、変数 `pokemon` のポケモンにのせて進化させる。
fn evolve(card: Var, pokemon: Var) -> Effect {
    Effect::when(paid(card), Effect::Evolve { card, pokemon })
}

pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    Whole {
        key: "コインを1回投げオモテなら、このポケモンから進化するカードを、\
              自分のトラッシュから1枚選び、このポケモンにのせて進化させる。",
        build: |_, v| {
            let evolve = evolve_this(CardZone::Discard, v)?;
            Ok(effects(when_heads(once(), v.fresh()?, evolve)))
        },
    },
    // このワザを写したほかのポケモンは進化しない（公式 Q&A のゾロアークGX「トリックスターGX」）。
    Whole {
        key: "コインを1回投げオモテなら、自分の山札にある「{card_name}」を1枚、\
              この「{card_name}」にのせて進化させる。そして山札を切る。",
        build: |p, v| {
            let (card, pokemon) = (v.fresh()?, v.fresh()?);
            let user = Cond::Matches(Target::This, PokemonFilter::SameName(p.params.card(1)?));
            let evolve = Effect::seq([
                collect(Target::This, pokemon),
                choose(own_deck(), named(p, 0)?, exactly(1), card),
                evolve(card, pokemon),
            ]);
            let evolve = shuffled(Effect::when(user, evolve));
            Ok(effects(when_heads(once(), v.fresh()?, evolve)))
        },
    },
    // BREAK進化まで重なっていても、すべてはがす。
    Whole {
        key: "相手の進化しているバトルポケモンから、「進化カード」をすべてはがして退化させる。\
              はがしたカードは、相手の手札にもどす。",
        build: |_, _| {
            let active = Target::Active(OPPONENT);
            Ok(effects(Effect::Repeat {
                times: Expr::Const(3),
                body: Box::new(Effect::when(
                    Cond::HasPreEvolution(active),
                    devolve(active, Destination::Hand),
                )),
            }))
        },
    },
    Whole {
        key: "相手の進化しているポケモン1匹から、「進化カード」を1枚はがして退化させる。\
              はがしたカードは、相手の山札にもどして切る。",
        build: |_, v| {
            let chosen = v.fresh()?;
            let field = PokemonGroup::Field(OPPONENT);
            let devolve = devolve(Target::Chosen(chosen), Destination::DeckTop);
            let shuffle = Effect::ShuffleDeck { player: OPPONENT };
            Ok(effects(Effect::seq([
                choose_pokemon(field, PokemonFilter::Evolved, 1, chosen),
                devolve.and_then(shuffle),
            ])))
        },
    },
    // 何匹進化させるかは選べる（公式 Q&A のアローラナッシー）。
    Whole {
        key: "自分のベンチの「{card_name}」の数ぶん、\
              自分の山札にある「{card_name}」または「{card_name}」を選び、\
              ベンチの「{card_name}」それぞれにのせて進化させる。そして山札を切る。",
        build: |p, v| {
            let base = p.params.card(0)?;
            if p.params.card(3)? != base {
                return Err(BuildError::Unsupported("2 つのポケモンの名前が違う"));
            }
            let (all, each, card) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let named = CardFilter::AnyOf(vec![named(p, 1)?, named(p, 2)?]);
            let from = CardFilter::EvolvesFrom(Target::Chosen(each), EvolveTiming::AnyTime);
            Ok(effects(shuffled(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Bench(YOU),
                    filter: PokemonFilter::SameName(base),
                    store: all,
                },
                Effect::ForEachPokemon {
                    pokemon: all,
                    each,
                    body: Box::new(Effect::seq([
                        choose(own_deck(), named.and(from), up_to(1), card),
                        evolve(card, each),
                    ])),
                },
            ]))))
        },
    },
    Whole {
        key: "自分のベンチの進化しているポケモンを好きなだけ選ぶ。\
              その後、選んだポケモン全員の上から、それぞれ「進化カード」を好きなだけはがして退化させる。\
              はがしたカードは、手札にもどす。",
        build: |_, v| {
            let (chosen, each) = (v.fresh()?, v.fresh()?);
            let bench = PokemonGroup::Bench(YOU);
            Ok(effects(Effect::seq([
                pick(bench, PokemonFilter::Evolved, Selection::AnyNumber, chosen),
                Effect::ForEachPokemon {
                    pokemon: chosen,
                    each,
                    body: Box::new(devolve_freely(Target::Chosen(each), Destination::Hand)),
                },
            ])))
        },
    },
];

pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "自分の番に、自分の手札から基本エネルギーをこのポケモンにつけたとき、1回使える。\
              つけたエネルギーと同じタイプの、このポケモンから進化するカードを、\
              自分の山札から1枚選び、このポケモンにのせて進化させる。そして山札を切る。",
        build: |_, v| {
            let (energy, card, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let next = CardFilter::EvolvesFrom(Target::This, EvolveTiming::AnyTime)
                .and(CardFilter::PokemonOfTypeAmong(energy));
            let effect = shuffled(Effect::seq([
                choose(own_deck(), next, exactly(1), card),
                collect(Target::This, pokemon),
                evolve(card, pokemon),
            ]));
            let when = DeclaredWhen::BasicEnergyAttached(energy);
            Ok(declared(Declared::new(when, effect)))
        },
    },
    Whole {
        key: "このポケモンは、自分の番に、「{card_name}」から進化するカードを手札から出して、\
              このポケモンに重ねて進化できる\
              （最初の自分の番と、このポケモンを場に出した番はのぞく）。\
              進化する前に、このポケモンのHPを、すべて回復する。",
        build: |p, _| {
            let evolves = ContinuousEffect::EvolvesFromHandHealingAs(p.params.card(0)?);
            Ok(passives(vec![this(evolves)]))
        },
    },
    Whole {
        key: "このポケモンは、自分の番に、1進化ポケモンを手札から出して、\
              このポケモンに重ねて進化できる。\
              （最初の自分の番と、このポケモンを場に出した番はのぞく。）",
        build: |_, _| {
            let evolves = ContinuousEffect::EvolvesFromHandInto(Stage::Stage1);
            Ok(passives(vec![this(evolves)]))
        },
    },
    // 山札に無ければ、このポケモンは場に残る。4 枚とも見えていれば使えない（公式 Q&A のポポッコ）。
    Whole {
        key: "自分の番に1回使える。自分の山札から「{card_name}」を1枚選ぶ。\
              その後、このポケモンと、ついているすべてのカードを、ロストゾーンに置き、\
              このポケモンがいた場所に、選んだ「{card_name}」を出す。そして山札を切る。",
        build: |p, v| {
            if p.params.card(0)? != p.params.card(1)? {
                return Err(BuildError::Unsupported("2 つのポケモンの名前が違う"));
            }
            let next = named(p, 0)?;
            let (card, old, was_active) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let active = Expr::Holds(Box::new(Cond::IsActive(Target::This)));
            let put = if_else(
                at_least_one(Expr::Count(was_active)),
                Effect::PutInActive { card },
                move_to(card, Destination::Bench),
            );
            let replace = Effect::seq([
                Effect::SetNumber {
                    value: active,
                    store: was_active,
                },
                collect(Target::This, old),
                move_to(old, Destination::LostZone),
                put,
            ]);
            let seen = [CardZone::Discard, CardZone::LostZone].map(|zone| {
                let from = CardSource::Zone { player: YOU, zone };
                Box::new(matching(from, next.clone()))
            });
            let [discarded, lost] = seen;
            let on_field = Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: PokemonFilter::SameName(p.params.card(0)?),
            };
            let gone = Expr::Add(Box::new(Expr::Add(discarded, lost)), Box::new(on_field));
            let may_remain = Cond::Compare(gone, Cmp::Lt, Expr::Const(4));
            let effect = shuffled(Effect::seq([
                choose(own_deck(), next, exactly(1), card),
                Effect::when(paid(card), replace),
            ]));
            Ok(once_a_turn(UseEffect::new(effect).when(Cond::And(vec![
                may_remain,
                at_least_one(all_cards(own_deck())),
            ]))))
        },
    },
    Whole {
        key: "自分の番に1回使える。自分の手札にある「{card_name}」を1枚、このカードと入れ替える\
              （ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。",
        build: |p, v| {
            let card = v.fresh()?;
            let swap = Effect::seq([
                choose(hand_of(YOU), named(p, 0)?, exactly(1), card),
                Effect::ReplaceCard {
                    card,
                    pokemon: Target::This,
                },
            ]);
            Ok(once_a_turn(UseEffect::new(swap)))
        },
    },
    // 最初の自分の番の制限は残る。山札からの進化には働かない（公式 Q&A のジャランゴとレッド&グリーン）。
    Whole {
        key: "このポケモンは、相手のバトル場に「ポケモンGX・EX」がいるなら、\
              出したばかりでも進化できる。",
        build: |_, _| {
            let facing = FieldFilter::new(Whose::Opponent, Position::Active)
                .tagged(TagFilter::With(CardTag::GxOrOldEx));
            let evolves = this(ContinuousEffect::EvolveOnEnteredTurnToAny);
            Ok(passives(vec![evolves.only_while(
                PassiveCondition::AtLeast {
                    filter: facing,
                    count: 1,
                },
            )]))
        },
    },
    // 出したばかりのたねポケモンも進化できる（公式 Q&A のメガニウム）。
    Whole {
        key: "自分の番に1回使える。自分の手札にある2進化ポケモンを1枚、\
              そのポケモンへと進化する自分の場のたねポケモンにのせて進化させる。",
        build: |_, v| {
            let (card, pokemon) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let base = PokemonFilter::SkipsStage1AnyTimeInto(card);
            let effect = Effect::seq([
                choose(
                    hand_of(YOU),
                    CardFilter::SkipsStage1AnyTime,
                    exactly(1),
                    card,
                ),
                choose_pokemon(field, base, 1, pokemon),
                Effect::Evolve { card, pokemon },
            ]);
            Ok(once_a_turn(UseEffect::new(effect)))
        },
    },
];

pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // 進化先があるかは、ポケモンブリーダーの育成と同じく、使う前には確かめない。
    Whole {
        key: "自分の場のポケモン1匹から進化する{kind}を、自分の山札から1枚選び、\
              そのポケモンにのせて進化させる。そして山札を切る。\
              （最初の自分の番や、出したばかりのポケモンには使えない。）\
              追加で、このカードを使うときに、自分の手札を{n}枚トラッシュしてよい。\
              その場合、進化させたポケモンに、自分の山札にある基本エネルギーを{n}枚までつける。",
        build: |p, v| {
            let (cost, card, pokemon, energies) = (v.fresh()?, v.fresh()?, v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let evolution = CardFilter::PokemonWithTag(p.tag(0)?).and(CardFilter::EvolvesFrom(
                Target::Field(YOU),
                EvolveTiming::ByRule,
            ));
            let base = PokemonFilter::EvolvesInto(card, EvolveTiming::ByRule);
            let energize = Effect::seq([
                choose(
                    own_deck(),
                    CardFilter::BasicEnergy,
                    up_to(p.n(1)?),
                    energies,
                ),
                Effect::AttachEnergy {
                    cards: energies,
                    to: Target::Chosen(pokemon),
                },
            ]);
            let evolve = Effect::when(
                paid(card),
                Effect::seq([
                    choose_pokemon(field, base, 1, pokemon),
                    Effect::Evolve { card, pokemon },
                    Effect::when(paid(cost), energize),
                ]),
            );
            let deck = at_least_one(all_cards(own_deck()));
            let of = |stage| Cond::has_pokemon(field, PokemonFilter::EvolvableOfStage(stage));
            let possible = Cond::And(vec![
                deck.clone(),
                Cond::Or(vec![of(Stage::Basic), of(Stage::Stage1)]),
            ]);
            Ok(UseEffect::new(Effect::seq([
                extra_cost(p.n(0)?, deck, cost),
                shuffled(Effect::seq([
                    choose(own_deck(), evolution, exactly(1), card),
                    evolve,
                ])),
            ]))
            .when(possible)
            .into())
        },
    },
    // 山札から進化させたときは働かない（公式 Q&A のポータウンとシンカソーダ）。
    Whole {
        key: "おたがいのプレイヤーが、それぞれ手札からポケモンを出して進化させるたび、\
              そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            Ok(TrainerText::Triggers(vec![Trigger {
                when: TriggerWhen::EvolvedFromHand(TriggerPokemon::Field(Whose::Both)),
                effect: place(Target::EventPokemon, Expr::Const(p.n(0)?)),
            }]))
        },
    },
    // 退化したばかりのポケモンも進化できる（公式 Q&A の巨大植物の森と退化スプレー）。
    Whole {
        key: "おたがいの{type}ポケモンは、最初の自分の番や出したばかりの番でも進化できる。",
        build: |p, _| {
            let of_type =
                FieldFilter::new(Whose::Both, Position::Any).of_type(p.params.energy_type(0)?);
            Ok(TrainerText::Passives(vec![Passive::new(
                Recipients::Field(of_type),
                ContinuousEffect::EvolveAnyTurn,
            )]))
        },
    },
    // 「GXをふくむ」は、「」のポケモンに進化できるポケモンから進化する「ポケモンGX」と読む。
    Whole {
        key: "自分の場に「{card_name}」「{card_name}」「{card_name}」「{card_name}」（GXをふくむ）に\
              進化できるポケモンがいるなら、その進化カードを、自分の山札から1枚選び、\
              そのポケモンにのせて進化させる。そして山札を切る。\
              （最初の自分の番や、出したばかりのポケモンにも使える。）",
        build: |p, v| {
            let (card, pokemon) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let (mut bases, mut steps, mut kinds) = (Vec::new(), Vec::new(), Vec::new());
            for index in 0..4 {
                let base = v.fresh()?;
                let filter = PokemonFilter::EvolvesIntoCard(p.params.card(index)?);
                bases.push(Cond::has_pokemon(field, filter));
                steps.push(Effect::CollectPokemonMatching {
                    from: field,
                    filter,
                    store: base,
                });
                let printed = named(p, index)?.or(CardFilter::PokemonWithTag(CardTag::Gx));
                let from = CardFilter::EvolvesFrom(Target::Chosen(base), EvolveTiming::AnyTime);
                kinds.push(printed.and(from));
            }
            let into = PokemonFilter::EvolvesInto(card, EvolveTiming::AnyTime);
            steps.push(choose(
                own_deck(),
                CardFilter::AnyOf(kinds),
                exactly(1),
                card,
            ));
            steps.push(Effect::when(
                paid(card),
                Effect::seq([
                    choose_pokemon(field, into, 1, pokemon),
                    Effect::Evolve { card, pokemon },
                ]),
            ));
            let possible = Cond::And(vec![Cond::Or(bases), at_least_one(all_cards(own_deck()))]);
            Ok(UseEffect::new(shuffled(Effect::seq(steps)))
                .when(possible)
                .into())
        },
    },
    Whole {
        key: "自分の進化しているポケモンを1匹選び、\
              そのポケモンの上から「進化カード」を好きなだけはがして退化させる。\
              はがしたカードは、山札にもどして切る。［退化したポケモンは、その番に進化できない。］",
        build: |_, v| {
            let chosen = v.fresh()?;
            let field = PokemonGroup::Field(YOU);
            let devolve = devolve_freely(Target::Chosen(chosen), Destination::DeckTop);
            Ok(UseEffect::new(Effect::seq([
                choose_pokemon(field, PokemonFilter::Evolved, 1, chosen),
                shuffled(devolve),
            ]))
            .when(Cond::has_pokemon(field, PokemonFilter::Evolved))
            .into())
        },
    },
];
