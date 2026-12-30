//! XY 期のカードの、トレーナーズの効果文の全体の型（[`super`]、#329）。

use ptcg_cards::parts::{TrainerText, stadium_use};
use ptcg_engine::{
    CardFilter, CardSource, CardTag, CardZone, Cmp, Cond, ContinuousEffect, DamageCondition,
    Destination, Duration, Effect, EvolveTiming, Expr, FieldFilter, Flips, KnockOutCondition,
    Passive, PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup, PokemonTraits, Position,
    Recipients, RetreatCost, SpecialCondition, Stage, Target, Trigger, TriggerPokemon, TriggerWhen,
    UseEffect, Whose,
};

use super::black_white::{collect, has_bench};
use super::decks::search;
use super::pool_attacks::{choose, choose_by, move_to, when_heads};
use super::pool_trainers::{move_one, one_of, when_damaged};
use super::{Whole, draw_up_to, either, other_cards_in_hand, switch_out};
use crate::phrase::cards::{draw_by_coin, put_on_top};
use crate::phrase::field::{own_discard, place};
use crate::phrase::usage::draw;
use crate::phrase::{
    Bound, BuildError, Vars, all_cards, at_least_one, choose_pokemon, discard_all, exactly,
    move_chosen, own_deck, up_to,
};
use crate::slot::{special_energy, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;
const BOTH: [PlayerSpec; 2] = [YOU, OPPONENT];

fn discard_of(player: PlayerSpec) -> CardSource {
    CardSource::Zone {
        player,
        zone: CardZone::Discard,
    }
}

fn deck_of(player: PlayerSpec) -> CardSource {
    CardSource::Zone {
        player,
        zone: CardZone::Deck,
    }
}

/// どちらかのプレイヤーの `source` に、`filter` のカードがある。
fn either_has(source: fn(PlayerSpec) -> CardSource, filter: &CardFilter) -> Cond {
    let has = |player| {
        at_least_one(Expr::CardsMatching {
            from: source(player),
            filter: filter.clone(),
        })
    };
    Cond::Or(BOTH.map(has).to_vec())
}

fn owned_by(team: &str) -> Result<CardTag, BuildError> {
    let owner = ptcg_cards::owner_id(team).ok_or(BuildError::Unsupported("知らない持ち主"))?;
    Ok(CardTag::OwnedBy(owner))
}

fn heal(target: Target, amount: u16) -> Effect {
    Effect::Heal {
        target,
        amount: Expr::Const(amount),
    }
}

/// おたがいのトラッシュの `filter` のカードを、すべて山札にもどして切る。もどすカードが無いプレイヤーも切る
/// （公式 Q&A のカリン、フラダリの奥の手）。
fn both_recycle(filter: &CardFilter, v: &mut Vars) -> Result<TrainerText, BuildError> {
    let mut steps = Vec::new();
    for player in BOTH {
        let cards = v.fresh()?;
        steps.push(collect(discard_of(player), filter.clone(), cards));
        steps.push(move_to(cards, Destination::DeckTop));
        steps.push(Effect::ShuffleDeck { player });
    }
    let usage = UseEffect::new(Effect::seq(steps));
    Ok(usage.when(either_has(discard_of, filter)).into())
}

/// 手札を 1 枚トラッシュして引き、それが `team` のポケモンなら多く引く。
fn grunt(team: &str, p: &Bound, v: &mut Vars) -> Result<TrainerText, BuildError> {
    let discarded = v.fresh()?;
    let discard = Effect::seq([
        choose(
            crate::phrase::hand_of(YOU),
            CardFilter::Any,
            exactly(1),
            discarded,
        ),
        move_to(discarded, Destination::Discard),
    ]);
    let member = CardFilter::PokemonWithTag(owned_by(team)?);
    let more = Effect::when(
        at_least_one(Expr::CountOf(discarded, member)),
        draw(YOU, Expr::Const(p.n(2)?)),
    );
    let redraw = Effect::seq([draw(YOU, Expr::Const(p.n(1)?)), more]);
    if p.n(0)? != 1 {
        return Err(BuildError::Unsupported("トラッシュする枚数が 1 でない"));
    }
    Ok(UseEffect::new(discard.and_then(redraw))
        .when(other_cards_in_hand(1))
        .into())
}

/// 「時のパズル」。
fn puzzle_of_time(p: &Bound, v: &mut Vars) -> Result<TrainerText, BuildError> {
    let numbers = [p.n(0)?, p.n(1)?, p.n(3)?, p.n(5)?];
    if numbers != [2, 1, 2, 2] {
        return Err(BuildError::Unsupported("使う枚数が違う"));
    }
    let (looked, ordered) = (v.fresh()?, v.fresh()?);
    let look = Effect::seq([
        Effect::LookAtDeckTop {
            player: YOU,
            count: Expr::Const(p.n(2)?),
            store: looked,
        },
        put_on_top(looked, ordered),
    ]);
    let take = Effect::take_cards(
        CardZone::Discard,
        CardFilter::Any,
        exactly(p.n(4)?),
        Destination::Hand,
        v.fresh()?,
    );
    let one = UseEffect::new(look).when(at_least_one(all_cards(own_deck())));
    let two = UseEffect::new(take).when(at_least_one(all_cards(own_discard())));
    Ok(one.or_together(two.played_together(2)).into())
}

/// 「サカキの計画」。手札がこのカードを除いて `n` 枚以上なら、引くほうは選べない（公式 Q&A）。
fn giovannis_scheme(p: &Bound) -> Result<TrainerText, BuildError> {
    let full = p.n(0)?;
    let more = Effect::ApplyContinuousToPlayer {
        player: YOU,
        recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
        effect: ContinuousEffect::DamageToOpponentsActive(p.params.signed(1)?),
        duration: Duration::ThisTurn,
        per: None,
    };
    let few = Cond::And(vec![
        Cond::Compare(crate::phrase::hand(YOU), Cmp::Lt, Expr::Const(full)),
        at_least_one(all_cards(own_deck())),
    ]);
    Ok(either(few, draw_up_to(full), more).into())
}

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // --- グッズ ---
    Whole {
        key: "「{card_name}」は同時に{n}枚まで使え、使った枚数によって効果が変わる。\
              ◆{n}枚使ったなら、自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。\
              ◆{n}枚使ったなら、自分のトラッシュから好きなカードを{n}枚選び、相手に見せてから、手札に加える。\
              （この効果は、{n}枚で1回はたらく。）",
        build: puzzle_of_time,
    },
    Whole {
        key: "「{card_name}」は同時に{n}枚まで使え、使った枚数によって効果が変わる。\
              ・{n}枚使ったなら、自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。\
              ・{n}枚使ったなら、自分のトラッシュから好きなカードを{n}枚選び、相手に見せてから、手札に加える。\
              （この効果は、{n}枚で1回はたらく。）",
        build: puzzle_of_time,
    },
    // 特殊状態にはなる。きぜつしても、相手はサイドをとれない。
    Whole {
        key: "このカードは、HP{n}の{type}タイプのたねポケモンとして、場に出すことができる。\
              自分の番の中でなら、場に出ているこのカードをトラッシュしてよい。\
              このカードは、にげられない。このカードがきぜつしても、相手はサイドをとれない。",
        build: |_, _| {
            let this = |effect| Passive::new(Recipients::This, effect);
            Ok(TrainerText::Fossil(vec![
                this(ContinuousEffect::Cannot(PokemonAction::Retreat)),
                this(ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any)),
            ]))
        },
    },
    // 進化の時期の制限は、手札からの進化と同じ。
    Whole {
        key: "自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、\
              そのポケモンにのせて進化させる。そして山札を切る。\
              （最初の自分の番と、この番出したばかりのポケモンには使えない。）",
        build: |_, v| {
            let (card, pokemon) = (v.fresh()?, v.fresh()?);
            let (field, by_rule) = (PokemonGroup::Field(YOU), EvolveTiming::ByRule);
            let evolutions = CardFilter::EvolvesFrom(Target::Field(YOU), by_rule);
            let evolve = Effect::seq([
                choose(own_deck(), evolutions, exactly(1), card),
                choose_pokemon(field, PokemonFilter::EvolvesInto(card, by_rule), 1, pokemon),
                Effect::Evolve { card, pokemon },
                Effect::ShuffleDeck { player: YOU },
            ]);
            let evolvable =
                |stage| Cond::has_pokemon(field, PokemonFilter::EvolvableOfStage(stage));
            let any = Cond::Or([Stage::Basic, Stage::Stage1].map(evolvable).to_vec());
            Ok(UseEffect::new(evolve).when(any).into())
        },
    },
    Whole {
        key: "自分の山札から、にげるために必要なエネルギーの数が「{n}」以上のポケモンを1枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |p, v| {
            let less = (0..p.n(0)?).map(|cost| {
                let cost =
                    u8::try_from(cost).map_err(|_| BuildError::Unsupported("数が大きすぎる"))?;
                Ok(CardFilter::RetreatCostIs(RetreatCost(cost)))
            });
            let less = CardFilter::AnyOf(less.collect::<Result<_, BuildError>>()?);
            let heavy = CardFilter::Pokemon.except(less);
            Ok(search(heavy, exactly(1), v)?.into())
        },
    },
    Whole {
        key: "自分の手札を{n}枚選び、山札にもどす。そして山札を切る。その後、自分の山札を{n}枚引く。\
              （自分の手札を{n}枚もどせないなら、このカードは使えない。）",
        build: |p, v| {
            let count = p.n(0)?;
            if p.n(2)? != count {
                return Err(BuildError::Unsupported("もどす枚数が違う"));
            }
            let hand = crate::phrase::hand_of(YOU);
            let put = move_chosen(
                hand,
                CardFilter::Any,
                exactly(count),
                Destination::DeckTop,
                v,
            )?;
            let redraw = Effect::seq([
                put,
                Effect::ShuffleDeck { player: YOU },
                draw(YOU, Expr::Const(p.n(1)?)),
            ]);
            Ok(UseEffect::new(redraw)
                .when(other_cards_in_hand(count))
                .into())
        },
    },
    Whole {
        key: "このカードは、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に使う。\
              コインを1回投げオモテなら、さらにサイドを1枚とる。",
        build: |_, v| {
            let more = Effect::TakePrizes {
                player: YOU,
                count: 1,
            };
            let coin = when_heads(Flips::Times(Expr::Const(1)), v.fresh()?, more);
            Ok(TrainerText::WhenTakenAsPrize(Box::new(UseEffect::new(
                coin,
            ))))
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、自分のトラッシュからポケモンを1枚選び、\
              相手に見せてから、手札に加える。（選ぶのは相手から行う。）",
        build: |_, v| {
            let mut steps = Vec::new();
            for player in [OPPONENT, YOU] {
                let card = v.fresh()?;
                let from = discard_of(player);
                steps.push(choose_by(
                    player,
                    from,
                    CardFilter::Pokemon,
                    exactly(1),
                    card,
                ));
                steps.push(Effect::MoveCardsRevealed {
                    cards: card,
                    to: Destination::Hand,
                });
            }
            let usage = UseEffect::new(Effect::seq(steps));
            let any = either_has(discard_of, &CardFilter::Pokemon);
            Ok(usage.when(any).into())
        },
    },
    // ウラのサイドが無いか、入れ替える山札が無くても見られる。前者だけ使えない（公式 Q&A）。
    Whole {
        key: "ウラになっている自分のサイドを1枚選び、そのサイドのオモテを見て、もとにもどす。\
              のぞむなら、そのサイドを、自分の山札の一番上のカードと入れ替えてよい。",
        build: |_, v| {
            let prize = v.fresh()?;
            let swap = Effect::Optional {
                chooser: YOU,
                effect: Box::new(Effect::SwapPrizeWithDeckTop { prize }),
            };
            let look = Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: YOU,
                    store: prize,
                },
                Effect::ShowPrize {
                    prize,
                    face_up: false,
                },
                Effect::when(at_least_one(all_cards(own_deck())), swap),
            ]);
            Ok(UseEffect::new(look)
                .when(at_least_one(Expr::FaceDownPrizes(YOU)))
                .into())
        },
    },
    Whole {
        key: "自分のトラッシュから「{card_name}」「{card_name}」「{card_name}」を合計{n}枚選び、\
              相手に見せてから、手札に加える。",
        build: |p, v| {
            let named = |index| Ok(CardFilter::SameName(p.params.card(index)?));
            let any = (0..3).map(named).collect::<Result<_, BuildError>>()?;
            Ok(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyOf(any),
                exactly(p.n(0)?),
                Destination::Hand,
                v.fresh()?,
            )
            .into())
        },
    },
    Whole {
        key: "自分のポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、山札にもどす。\
              そして山札を切る。",
        build: |_, v| {
            let chosen = v.fresh()?;
            let field = PokemonGroup::Field(YOU);
            Ok(Effect::seq([
                choose_pokemon(field, PokemonFilter::Any, 1, chosen),
                move_to(chosen, Destination::DeckTop),
                Effect::ShuffleDeck { player: YOU },
            ])
            .into())
        },
    },
    Whole {
        key: "自分の山札から、自分の場のポケモンと同じ名前のポケモンを1枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_, v| {
            let same = CardFilter::SameNameAsField(YOU);
            let usage = UseEffect::new(search(same, exactly(1), v)?);
            Ok(usage.when(Cond::SameNameMayRemain(YOU)).into())
        },
    },
    Whole {
        key: "自分または相手の山札を上から1枚見て、もとにもどす。\
              のぞむなら、そのカードをトラッシュしてよい。",
        build: |_, v| {
            let mut options = Vec::new();
            for player in BOTH {
                let looked = v.fresh()?;
                let look = Effect::seq([
                    Effect::LookAtDeckTop {
                        player,
                        count: Expr::Const(1),
                        store: looked,
                    },
                    Effect::Optional {
                        chooser: YOU,
                        effect: Box::new(move_to(looked, Destination::Discard)),
                    },
                ]);
                options.push((at_least_one(all_cards(deck_of(player))), look));
            }
            let usage = UseEffect::new(one_of(&options, &[]));
            Ok(usage.when(either_has(deck_of, &CardFilter::Any)).into())
        },
    },
    // --- サポート ---
    Whole {
        key: "自分の手札が、相手の手札と同じ枚数になるように、自分の山札を引く。",
        build: |_, _| {
            let short = Expr::Sub(
                Box::new(crate::phrase::hand(OPPONENT)),
                Box::new(crate::phrase::hand(YOU)),
            );
            Ok(draw(YOU, short).into())
        },
    },
    Whole {
        key: "おたがいの場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」のうち1枚を選び、\
              トラッシュする。",
        build: |_, v| {
            let (tools, attached) = (
                CardSource::Tools(Target::BothFields),
                CardSource::Attached(Target::BothFields),
            );
            let options = [
                move_one(tools, CardFilter::Any, Destination::Discard, v)?,
                move_one(attached, special_energy(), Destination::Discard, v)?,
            ];
            let any = Cond::Or(options.iter().map(|(any, _)| any.clone()).collect());
            Ok(UseEffect::new(one_of(&options, &[])).when(any).into())
        },
    },
    // 「ポケモンEX」1枚と、ほかのたねポケモンの両方は選べない（公式 Q&A）。
    Whole {
        key: "自分の山札から、たねポケモンの「ポケモンEX」を1枚、\
              またはたねポケモン（「ポケモンEX」をのぞく）を{n}枚まで選び、ベンチに出す。そして山札を切る。",
        build: |p, v| {
            let (ex, others) = (v.fresh()?, v.fresh()?);
            let is_ex = || CardFilter::PokemonWithTag(CardTag::OldEx);
            let basic = CardFilter::BasicPokemon.and(CardFilter::CanBeBenched);
            let room = || Expr::BenchRoom(YOU);
            let most = up_to(p.n(0)?).at_most(room());
            let none = crate::phrase::not(at_least_one(Expr::Count(ex)));
            let call = Effect::seq([
                choose(own_deck(), basic.clone().and(is_ex()), up_to(1), ex),
                move_to(ex, Destination::Bench),
                Effect::when(
                    none,
                    Effect::seq([
                        choose(own_deck(), basic.except(is_ex()), most, others),
                        move_to(others, Destination::Bench),
                    ]),
                ),
                Effect::ShuffleDeck { player: YOU },
            ]);
            let possible = Cond::And(vec![
                at_least_one(room()),
                at_least_one(all_cards(own_deck())),
            ]);
            Ok(UseEffect::new(call).when(possible).into())
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、自分のトラッシュにあるポケモンをすべて山札にもどす。\
              そして山札を切る。",
        build: |_, v| both_recycle(&CardFilter::Pokemon, v),
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、自分のトラッシュにあるすべてのカード\
              （「{card_name}」をのぞく）を山札にもどす。そして山札を切る。",
        build: |p, v| {
            let this = CardFilter::SameName(p.params.card(0)?);
            both_recycle(&CardFilter::Any.except(this), v)
        },
    },
    // 山札から場に出せないポケモンは選べない（公式 Q&A のヌケニン）。
    Whole {
        key: "自分の場のたねポケモンを1匹選ぶ。その後、自分の山札からたねポケモンを1枚選び、\
              そのポケモンと入れ替える\
              （ついているカード・ダメカン・特殊状態・かかっている効果などは、すべて引きつぐ）。\
              そして、入れ替えたポケモンを山札にもどし、山札を切る。",
        build: |_, v| {
            let (card, pokemon) = (v.fresh()?, v.fresh()?);
            let (field, basic) = (
                PokemonGroup::Field(YOU),
                PokemonFilter::OfStage(Stage::Basic),
            );
            let playable = CardFilter::BasicPokemon.and(CardFilter::CanBeBenched);
            let swap = Effect::seq([
                choose_pokemon(field, basic, 1, pokemon),
                choose(own_deck(), playable, exactly(1), card),
                Effect::ReplaceCard {
                    card,
                    pokemon: Target::Chosen(pokemon),
                },
                Effect::ShuffleDeck { player: YOU },
            ]);
            let possible = Cond::And(vec![
                Cond::has_pokemon(field, basic),
                at_least_one(all_cards(own_deck())),
            ]);
            Ok(UseEffect::new(swap).when(possible).into())
        },
    },
    Whole {
        key: "自分の手札をすべて山札にもどし、山札を切る。\
              コインを1回投げ、オモテなら{n}枚、ウラなら{n}枚、自分の山札を引く。",
        build: |p, v| {
            let back = Effect::ShuffleHandIntoDeck { player: YOU };
            let coin = draw_by_coin(YOU, [p.n(0)?, p.n(1)?], v)?;
            Ok(Effect::seq([back, coin]).into())
        },
    },
    Whole {
        key: "このカードは、2つの効果から1つを選んで使う。\
              ◆自分の手札が{n}枚になるように、山札を引く。\
              ◆この番、自分のポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| giovannis_scheme(p),
    },
    Whole {
        key: "このカードは、2つの効果から1つを選んで使う。\
              ・自分の手札が{n}枚になるように、山札を引く。\
              ・この番、自分のポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| giovannis_scheme(p),
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、手札をすべて山札にもどし、山札を切る。\
              その後、それぞれの山札を{n}枚引く。",
        build: |p, _| {
            let count = p.n(0)?;
            let back = BOTH.map(|player| Effect::ShuffleHandIntoDeck { player });
            let draws = BOTH.map(|player| draw(player, Expr::Const(count)));
            Ok(Effect::seq(back.into_iter().chain(draws)).into())
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、自分のサイドをすべてオモテにする。\
              （対戦が終わるまで、そのサイドはオモテのまま。）",
        build: |_, v| {
            let mut steps = Vec::new();
            for player in BOTH {
                let prize = v.fresh()?;
                steps.push(Effect::Repeat {
                    times: Expr::FaceDownPrizes(player),
                    body: Box::new(Effect::seq([
                        Effect::ChooseFaceDownPrize {
                            player,
                            store: prize,
                        },
                        Effect::ShowPrize {
                            prize,
                            face_up: true,
                        },
                    ])),
                });
            }
            let hidden = |player| at_least_one(Expr::FaceDownPrizes(player));
            let usage = UseEffect::new(Effect::seq(steps));
            Ok(usage.when(Cond::Or(BOTH.map(hidden).to_vec())).into())
        },
    },
    Whole {
        key: "自分の手札を{n}枚選び、トラッシュする。その後、自分の山札を{n}枚引く。\
              トラッシュしたカードが「アクア団」のポケモンなら、さらに{n}枚引く。",
        build: |p, v| grunt("アクア団", p, v),
    },
    Whole {
        key: "自分の手札を{n}枚選び、トラッシュする。その後、自分の山札を{n}枚引く。\
              トラッシュしたカードが「マグマ団」のポケモンなら、さらに{n}枚引く。",
        build: |p, v| grunt("マグマ団", p, v),
    },
    Whole {
        key: "自分のトラッシュから基本エネルギーを1枚選び、\
              自分のバトル場にいる「アクア団」のポケモンにつける。",
        build: |_, v| {
            let energy = v.fresh()?;
            let team = PokemonFilter::WithTag(owned_by("アクア団")?);
            let attach = Effect::seq([
                choose(own_discard(), CardFilter::BasicEnergy, exactly(1), energy),
                super::pool_attacks::attach(energy, Target::Active(YOU)),
            ]);
            let possible = Cond::And(vec![
                Cond::Matches(Target::Active(YOU), team),
                at_least_one(Expr::CardsMatching {
                    from: own_discard(),
                    filter: CardFilter::BasicEnergy,
                }),
            ]);
            Ok(UseEffect::new(attach).when(possible).into())
        },
    },
    Whole {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。\
              その後、ベンチに入れ替えたポケモンのHPを「{n}」回復する。",
        build: |p, v| {
            let amount = p.n(0)?;
            let switch = switch_out(v, |out, _| Ok(heal(Target::Chosen(out), amount)))?;
            Ok(UseEffect::new(switch).when(has_bench(YOU)).into())
        },
    },
    // --- スタジアム ---
    // 山札が無くても、トラッシュできる（公式 Q&A）。
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の手札から{type}エネルギーまたは{type}エネルギーを1枚選び、トラッシュしてよい。\
              トラッシュした場合、自分の山札を{n}枚引く。",
        build: |p, v| {
            let of = |index| Ok(CardFilter::EnergyOf(p.params.energy_type(index)?));
            let either = [0, 1]
                .map(of)
                .into_iter()
                .collect::<Result<_, BuildError>>()?;
            let energies = CardFilter::AnyOf(either);
            let hand = crate::phrase::hand_of(YOU);
            let usable = at_least_one(Expr::CardsMatching {
                from: hand,
                filter: energies.clone(),
            });
            // コストにすると、引く山札が無いときに使えなくなる。
            let discard = move_chosen(hand, energies, exactly(1), Destination::Discard, v)?;
            let more = draw(YOU, Expr::Const(p.n(0)?));
            Ok(stadium_use(
                UseEffect::new(discard.and_then(more)).when(usable),
            ))
        },
    },
    // M進化ポケモンは、1進化でも2進化でもない。
    Whole {
        key: "おたがいの1進化と2進化ポケモン全員の最大HPは、それぞれ「{n}」大きくなる。",
        build: |p, _| {
            let more = ContinuousEffect::MaxHp(p.params.signed(0)?);
            let of = |stage| {
                let field = FieldFilter::new(Whose::Both, Position::Any).of_stage(stage);
                Passive::new(Recipients::Field(field), more)
            };
            Ok(TrainerText::Passives(
                [Stage::Stage1, Stage::Stage2].map(of).to_vec(),
            ))
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、手札からたねポケモン（「マグマ団」をのぞく）を\
              ベンチに出すたび、そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            let others = traits(PokemonTraits {
                except_tag: Some(owned_by("マグマ団")?),
                ..PokemonTraits::default()
            });
            let counters = place(Target::EventPokemon, Expr::Const(p.n(0)?));
            Ok(TrainerText::from(Trigger {
                when: TriggerWhen::BasicPlayedToBench,
                effect: Effect::when(Cond::Matches(Target::EventPokemon, others), counters),
            }))
        },
    },
    // HP がまんたんでも、ねむりを回復できる（公式 Q&A）。
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分のバトルポケモンのねむりを回復してよい。\
              その場合、回復したポケモンのHPを「{n}」回復する。",
        build: |p, _| {
            let (active, asleep) = (Target::Active(YOU), Some(SpecialCondition::Asleep));
            let wake = Effect::RecoverCondition {
                target: active,
                condition: asleep,
            };
            let usage = UseEffect::new(Effect::seq([wake, heal(active, p.n(0)?)]));
            Ok(stadium_use(usage.when(Cond::InCondition(active, asleep))))
        },
    },
    Whole {
        key: "おたがいの場の進化しているポケモンは、進化前に持っていたすべてのワザを使える。\
              （ワザを使うためのエネルギーは必要。）",
        build: |_, _| {
            let lender = ptcg_engine::AttackLender::EvolvedFrom;
            let field = FieldFilter::new(Whose::Both, Position::Any);
            let borrow = ContinuousEffect::UseAttacksOf(lender);
            Ok(TrainerText::Passives(vec![Passive::new(
                Recipients::Field(field),
                borrow,
            )]))
        },
    },
    // --- ポケモンのどうぐ ---
    Whole {
        key: "ポケモンについているこのカードは、相手の番の終わりにトラッシュする。\
              このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを{n}個のせる。",
        build: |p, v| {
            let counters = place(Target::AttackUser, Expr::Const(p.n(0)?));
            let discard = discard_all(CardSource::ThisCard, CardFilter::Any, v.fresh()?);
            Ok(TrainerText::Triggers(vec![
                Trigger {
                    when: TriggerWhen::EndOfTurn(Whose::Opponent),
                    effect: discard,
                },
                Trigger {
                    when: TriggerWhen::DamagedInActiveByOpponent,
                    effect: counters,
                },
            ]))
        },
    },
    Whole {
        key: "このカードをつけているポケモンが、バトル場で相手のワザのダメージを受けるたび、\
              自分の山札を{n}枚引く。",
        build: |p, _| {
            let always = Cond::And(Vec::new());
            Ok(when_damaged(always, draw(YOU, Expr::Const(p.n(0)?))))
        },
    },
    Whole {
        key: "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              そのポケモンについていたすべての基本エネルギーを、トラッシュせずに手札にもどす。",
        build: |_, v| {
            let energies = v.fresh()?;
            let from = CardSource::Attached(Target::EventPokemon);
            let by_attack = KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon);
            Ok(TrainerText::from(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: by_attack,
                },
                effect: Effect::seq([
                    collect(from, CardFilter::BasicEnergy, energies),
                    move_to(energies, Destination::Hand),
                ]),
            }))
        },
    },
    Whole {
        key: "このカードをつけているポケモンに、手札からエネルギーをつけるたび、\
              そのポケモンのHPを「{n}」回復する。",
        build: |p, _| {
            Ok(TrainerText::from(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                effect: heal(Target::This, p.n(0)?),
            }))
        },
    },
    Whole {
        key: "このカードをつけているポケモンは、相手のポケモンが使うワザの効果を受けない。\
              （すでに受けている効果は、なくならない。）",
        build: |_, _| {
            let immune = ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon);
            Ok(TrainerText::Passives(vec![Passive::new(
                Recipients::This,
                immune,
            )]))
        },
    },
    Whole {
        key: "相手の番の終わりに、このカードをつけているたねポケモンのHPを「{n}」回復する。",
        build: |p, _| {
            let basic = Cond::Matches(Target::This, PokemonFilter::OfStage(Stage::Basic));
            Ok(TrainerText::from(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Opponent),
                effect: Effect::when(basic, heal(Target::This, p.n(0)?)),
            }))
        },
    },
    Whole {
        key: "このカードをつけている{type}ポケモンのHPがまんたんの状態で、\
              相手のワザのダメージを受けてきぜつする場合、\
              そのポケモンはきぜつせず、残りHPが「10」の状態で場に残る。その後、このカードをトラッシュする。",
        build: |p, _| {
            let typed =
                FieldFilter::new(Whose::Own, Position::Any).of_type(p.params.energy_type(0)?);
            let survive =
                Passive::new(Recipients::This, ContinuousEffect::SurviveAttackThenDiscard);
            let holder = ptcg_engine::PassiveCondition::Holder(typed);
            Ok(TrainerText::Passives(vec![survive.only_while(holder)]))
        },
    },
];
