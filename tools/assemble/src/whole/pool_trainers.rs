//! C++ 版にあるカードの、トレーナーズの効果文の全体の型（[`super`]）。

use ptcg_cards::parts::{TrainerText, stadium_use};
use ptcg_engine::{
    AttackerKind, CardFilter, CardSource, CardTag, Cmp, Cond, ContinuousEffect, CounterChange,
    CounterCondition, Destination, Duration, Effect, EnergyType, Expr, FieldFilter, FieldState,
    Passive, PassiveCondition, PassiveCount, PlayerSpec, PokemonFilter, PokemonGroup,
    PokemonTraits, Position, Recipients, ReflipLimit, Selection, SpecialCondition, Stage,
    TagFilter, Target, TrainerKind, Trigger, TriggerWhen, UseCost, UseEffect, Var, Whose,
};

use super::Whole;
use super::decks::{both_fields, draw, place, small};
use crate::phrase::cards::put_on_top;
use crate::phrase::field::{own_discard, strip};
use crate::phrase::usage::hide_rest;
use crate::phrase::{
    BuildError, Vars, at_least_one, choose_pokemon, discard_all, exactly, hand, hand_of, up_to,
};
use crate::slot::{name_part, special_energy, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

fn choose(from: CardSource, filter: CardFilter, selection: Selection, store: Var) -> Effect {
    Effect::ChooseCards {
        chooser: YOU,
        from,
        filter,
        selection,
        store,
    }
}

fn move_to(cards: Var, to: Destination) -> Effect {
    Effect::MoveCards { cards, to }
}

fn both(position: Position) -> FieldFilter {
    FieldFilter::new(Whose::Both, position)
}

/// つけているポケモンが `holder` に合うかぎり、つけているポケモンが受ける。
fn holder(holder: FieldFilter, effect: ContinuousEffect) -> TrainerText {
    let passive = Passive::new(Recipients::This, effect);
    TrainerText::Passives(vec![passive.only_while(PassiveCondition::Holder(holder))])
}

/// つけているポケモンが `holder` に合い、バトル場で相手のポケモンからワザのダメージを受けたとき、`effect` を
/// 行う。
pub(super) fn when_damaged(holder: Cond, effect: Effect) -> TrainerText {
    TrainerText::from(Trigger {
        when: TriggerWhen::DamagedInActiveByOpponent,
        effect: Effect::when(holder, effect),
    })
}

/// このカードをつけているポケモンが、相手の `from` のポケモンからワザのダメージを受けるとき、そのダメージを減らし、
/// このカードをトラッシュする。
fn berry(from: AttackerKind, amount: i16) -> TrainerText {
    let less = ContinuousEffect::DamageTakenThenDiscard {
        amount: -amount,
        from,
    };
    TrainerText::Passives(vec![Passive::new(Recipients::This, less)])
}

/// 行える（条件を満たす）ものの中から 1 つを、自分が選んで行う。
pub(super) fn one_of(options: &[(Cond, Effect)], offered: &[Effect]) -> Effect {
    let Some(((possible, effect), rest)) = options.split_first() else {
        return match offered {
            [only] => only.clone(),
            offered => Effect::ChooseOne {
                chooser: YOU,
                options: offered.to_vec(),
            },
        };
    };
    let with: Vec<Effect> = offered.iter().chain([effect]).cloned().collect();
    Effect::If {
        cond: possible.clone(),
        then: Box::new(one_of(rest, &with)),
        otherwise: Some(Box::new(one_of(rest, offered))),
    }
}

/// `from` から 1 枚選んでトラッシュする。
fn discard_one(
    from: CardSource,
    filter: CardFilter,
    v: &mut Vars,
) -> Result<(Cond, Effect), BuildError> {
    move_one(from, filter, Destination::Discard, v)
}

/// `from` から 1 枚選んで `to` へ動かす。それができる条件も返す。
pub(super) fn move_one(
    from: CardSource,
    filter: CardFilter,
    to: Destination,
    v: &mut Vars,
) -> Result<(Cond, Effect), BuildError> {
    let store = v.fresh()?;
    let any = at_least_one(Expr::CardsMatching {
        from,
        filter: filter.clone(),
    });
    let choose_and_move =
        Effect::seq([choose(from, filter, exactly(1), store), move_to(store, to)]);
    Ok((any, choose_and_move))
}

/// 相手の山札を上から `count` 枚オモテにし、その中のたねポケモンを好きなだけ相手のベンチに出して、山札を切る。
pub(super) fn call_opponents_basics(count: u16, v: &mut Vars) -> Result<Effect, BuildError> {
    let (shown, chosen) = (v.fresh()?, v.fresh()?);
    let basics = CardFilter::BasicPokemon.and(CardFilter::CanBeBenched);
    let most = Selection::UpTo(Expr::BenchRoom(OPPONENT));
    Ok(Effect::seq([
        Effect::LookAtDeckTop {
            player: OPPONENT,
            count: Expr::Const(count),
            store: shown,
        },
        Effect::Reveal { cards: shown },
        choose(CardSource::Looked(shown), basics, most, chosen),
        move_to(chosen, Destination::Bench),
        Effect::ShuffleDeck { player: OPPONENT },
    ]))
}

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    Whole {
        key: "このカードは、場に出ている「{card_name}」をトラッシュしなければ場に出せず、\
              「{card_name}」を出した番でも場に出せる。\
              おたがいの場の「{card_name}」全員は、それぞれ最大HPが「+{n}」される。",
        build: |p, _| {
            let replaces = p.params.card(0)?;
            if replaces != p.params.card(1)? {
                return Err(BuildError::Unsupported(
                    "トラッシュするスタジアムの名前が違う",
                ));
            }
            let named = both(Position::Any).named(p.params.card(2)?);
            let more = ContinuousEffect::MaxHp(p.params.signed(0)?);
            let more = Passive::new(Recipients::Field(named), more);
            Ok(TrainerText::ReplacingStadium {
                replaces,
                passives: vec![more],
            })
        },
    },
    Whole {
        key: "自分の山札を{n}枚引く。このカードを使った番の終わりに、自分の手札が{n}枚以上あるなら、\
              自分の手札をすべてトラッシュする。",
        build: |p, v| {
            let many = Cond::Compare(hand(YOU), Cmp::Ge, Expr::Const(p.n(1)?));
            let all = discard_all(hand_of(YOU), CardFilter::Any, v.fresh()?);
            let trigger = Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Own),
                effect: Effect::when(many, all),
            };
            Ok(Effect::seq([
                draw(p.n(0)?),
                Effect::ListenForYou {
                    trigger: Box::new(trigger),
                    duration: Duration::ThisTurn,
                },
            ])
            .into())
        },
    },
    Whole {
        key: "自分のトラッシュから、名前に「オーガポン」とつく「ポケモンex」を1枚選び、\
              自分の場の、名前に「オーガポン」とつく「ポケモンex」1匹と入れ替える\
              （ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。\
              入れ替えたポケモンはトラッシュする。",
        build: |_, v| {
            let (card, pokemon) = (v.fresh()?, v.fresh()?);
            let part = name_part("オーガポン")?;
            let masks = CardFilter::PokemonWithTag(CardTag::Ex).and(CardFilter::NameContains(part));
            let wanted = traits(PokemonTraits {
                tag: Some(CardTag::Ex),
                name_part: Some(part),
                ..PokemonTraits::default()
            });
            let field = PokemonGroup::Field(YOU);
            let swap = Effect::seq([
                choose(own_discard(), masks.clone(), exactly(1), card),
                choose_pokemon(field, wanted, 1, pokemon),
                Effect::ReplaceCard {
                    card,
                    pokemon: Target::Chosen(pokemon),
                },
            ]);
            let possible = Cond::And(vec![
                Cond::has_pokemon(field, wanted),
                at_least_one(Expr::CardsMatching {
                    from: own_discard(),
                    filter: masks,
                }),
            ]);
            Ok(UseEffect::new(swap).when(possible).into())
        },
    },
    Whole {
        key: "「変化の書」は、{n}枚同時にしか使えない。（効果は、{n}枚で{n}回はたらく。）\
              自分のトラッシュからたねポケモンを1枚選び、自分の場のたねポケモン1匹と入れ替える\
              （ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。\
              入れ替えたポケモンはトラッシュする。",
        build: |p, v| {
            let (card, pokemon) = (v.fresh()?, v.fresh()?);
            let basic = traits(PokemonTraits {
                stage: Some(Stage::Basic),
                ..PokemonTraits::default()
            });
            let field = PokemonGroup::Field(YOU);
            let swap = Effect::seq([
                choose(own_discard(), CardFilter::BasicPokemon, exactly(1), card),
                choose_pokemon(field, basic, 1, pokemon),
                Effect::ReplaceCard {
                    card,
                    pokemon: Target::Chosen(pokemon),
                },
            ]);
            let possible = Cond::And(vec![
                Cond::has_pokemon(field, basic),
                at_least_one(Expr::CardsMatching {
                    from: own_discard(),
                    filter: CardFilter::BasicPokemon,
                }),
            ]);
            if p.n(2)? != 1 {
                return Err(BuildError::Unsupported("効果が2回以上はたらく"));
            }
            Ok(UseEffect::new(swap)
                .when(possible)
                .played_together(small(p.n(0)?)?)
                .into())
        },
    },
    Whole {
        key: "自分の番ごとに1回、このカードをつけている{type}ポケモンのワザで自分がコインを投げたとき、\
              そのコインの結果をすべてなくし、はじめからコインを投げなおしてよい。",
        build: |p, _| {
            let typed = FieldFilter::new(Whose::Own, Position::Any);
            let typed = typed.of_type(p.params.energy_type(0)?);
            let again = ContinuousEffect::ReflipAttackCoins {
                limit: ReflipLimit::EachCard,
                any_player: false,
            };
            Ok(holder(typed, again))
        },
    },
    // 3 枚より少なければ、あるだけ見る（公式 Q&A）。
    Whole {
        key: "自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。\
              または、そのカードをすべてウラにして切り、山札の下にもどす。",
        build: |p, v| {
            let (looked, ordered) = (v.fresh()?, v.fresh()?);
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: YOU,
                    count: Expr::Const(p.n(0)?),
                    store: looked,
                },
                Effect::ChooseOne {
                    chooser: YOU,
                    options: vec![
                        put_on_top(looked, ordered),
                        Effect::ShuffleToDeckBottom { cards: looked },
                    ],
                },
            ]))
            .into())
        },
    },
    Whole {
        key: "自分のポケモン1匹のHPを「{n}」回復する。\
              このカードは、トラッシュにあるかぎり、手札に加えられず、山札にもどせない。",
        build: |p, v| {
            let healed = v.fresh()?;
            let field = PokemonGroup::Field(YOU);
            let heal = Effect::seq([
                choose_pokemon(field, PokemonFilter::Damaged, 1, healed),
                Effect::Heal {
                    target: Target::Chosen(healed),
                    amount: Expr::Const(p.n(0)?),
                },
            ]);
            let stays = Passive::new(Recipients::This, ContinuousEffect::StaysInDiscard);
            let usage = Box::new(UseEffect::new(heal));
            Ok(TrainerText::UseWithPassives(usage, vec![stays]))
        },
    },
    // もうダメージが無ければ、トラッシュしない（公式 Q&A のウタンのみ）。
    Whole {
        key: "このカードをつけているポケモンが、相手の{type}ポケモンからワザのダメージを受けるとき、\
              そのダメージは「-{n}」され、このカードをトラッシュする。",
        build: |p, _| {
            let from = AttackerKind::OfType(p.params.energy_type(0)?);
            Ok(berry(from, p.params.signed(0)?))
        },
    },
    Whole {
        key: "自分の手札からポケモンを{n}枚まで選び、相手に見せて、山札にもどす。\
              その後、もどした枚数ぶんまで、自分の山札からポケモンを選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |p, v| {
            let (returned, found) = (v.fresh()?, v.fresh()?);
            let put_back = Effect::seq([
                choose(hand_of(YOU), CardFilter::Pokemon, up_to(p.n(0)?), returned),
                Effect::MoveCardsRevealed {
                    cards: returned,
                    to: Destination::DeckTop,
                },
            ]);
            let most = Selection::UpTo(Expr::Count(returned));
            let to = Destination::Hand;
            let search = Effect::search_deck_revealed(CardFilter::Pokemon, most, to, found);
            Ok(UseEffect::new(put_back.and_then(search)).into())
        },
    },
    Whole {
        key: "「おたがいのプレイヤーは、それぞれサイドを{n}枚とる。」をのぞむか、相手にたずねる。\
              相手がのぞむなら、おたがいのプレイヤーは、それぞれサイドを{n}枚とる。\
              のぞまないなら、自分は山札を{n}枚引く。",
        build: |p, _| {
            if p.n(0)? != p.n(1)? {
                return Err(BuildError::Unsupported("とる枚数が違う"));
            }
            let count = small(p.n(0)?)?;
            let take = |player| Effect::TakePrizes { player, count };
            Ok(UseEffect::new(Effect::ChooseOne {
                chooser: OPPONENT,
                options: vec![Effect::seq([take(YOU), take(OPPONENT)]), draw(p.n(2)?)],
            })
            .into())
        },
    },
    Whole {
        key: "自分のバトルポケモンのHPを「{n}」回復し、特殊状態も1つ回復する。",
        build: |p, _| {
            let active = Target::Active(YOU);
            Ok(UseEffect::new(Effect::seq([
                Effect::Heal {
                    target: active,
                    amount: Expr::Const(p.n(0)?),
                },
                Effect::RecoverCondition {
                    target: active,
                    condition: None,
                },
            ]))
            .into())
        },
    },
    Whole {
        key: "自分のトラッシュから{type}ポケモンと「基本{type}エネルギー」をそれぞれ{n}枚まで選び、\
              相手に見せて、山札にもどして切る。",
        build: |p, v| {
            let (pokemon, energies) = (v.fresh()?, v.fresh()?);
            let of_type = CardFilter::PokemonOfType(p.params.energy_type(0)?);
            let basics = CardFilter::BasicEnergyOf(p.params.energy_type(1)?);
            let most = || p.n(0).map(up_to);
            let any = Expr::Add(
                Box::new(Expr::Count(pokemon)),
                Box::new(Expr::Count(energies)),
            );
            Ok(UseEffect::new(Effect::seq([
                choose(own_discard(), of_type, most()?, pokemon),
                choose(own_discard(), basics, most()?, energies),
                move_to(pokemon, Destination::DeckTop),
                move_to(energies, Destination::DeckTop),
                Effect::when(at_least_one(any), Effect::ShuffleDeck { player: YOU }),
            ]))
            .into())
        },
    },
    // どちらかをこんらんにできれば使える（公式 Q&A）。
    Whole {
        key: "おたがいのバトルポケモン（{type}ポケモンをのぞく）を、それぞれ{condition}にする。",
        build: |p, _| {
            let except = PokemonFilter::OfType(p.params.energy_type(0)?);
            let condition = p.params.condition(0)?;
            let confuse = |player| {
                let active = Target::Active(player);
                let other = Cond::Not(Box::new(Cond::Matches(active, except)));
                Effect::when(other, Effect::apply_condition(active, condition))
            };
            Ok(UseEffect::new(Effect::seq([confuse(YOU), confuse(OPPONENT)])).into())
        },
    },
    Whole {
        key: "このカードをつけているポケモン（「メガシンカex」をのぞく）が、\
              バトル場で相手の「メガシンカex」から「{n}」以上のワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを{n}個のせる。その後、このカードをトラッシュする。",
        build: |p, v| {
            let least = p.n(0)?;
            if !least.is_multiple_of(10) {
                return Err(BuildError::Unsupported("ダメージが 10 の倍数でない"));
            }
            let mega = PokemonFilter::WithTag(CardTag::MegaEx);
            let great = Expr::Const(least / 10);
            let possible = Cond::And(vec![
                Cond::Compare(Expr::CountersReceived, Cmp::Ge, great),
                Cond::Matches(Target::AttackUser, mega),
                Cond::Not(Box::new(Cond::Matches(Target::This, mega))),
            ]);
            let counters = place(Target::AttackUser, Expr::Const(p.n(1)?));
            let discard = discard_all(CardSource::ThisCard, CardFilter::Any, v.fresh()?);
            Ok(when_damaged(possible, counters.and_then(discard)))
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札から、名前に「古びた」とつくグッズを\
              {n}枚まで選び、ベンチに出してよい。そして山札を切る。",
        build: |p, v| {
            let part = CardFilter::NameContains(name_part("古びた")?);
            let fossils = CardFilter::Trainer(TrainerKind::Item).and(part);
            let to = Destination::Bench;
            let search = Effect::search_deck(fossils, up_to(p.n(0)?), to, v.fresh()?);
            let room = at_least_one(Expr::BenchRoom(YOU));
            Ok(stadium_use(UseEffect::new(search).when(room)))
        },
    },
    Whole {
        key: "おたがいのどくのポケモン（{type}ポケモンをのぞく）全員は、\
              どくでのせるダメカンの数がそれぞれ{n}個多くなる。",
        build: |p, _| {
            let poisoned = both(Position::Any)
                .in_state(FieldState::InCondition(SpecialCondition::Poisoned))
                .except_type(p.params.energy_type(0)?);
            let more = ContinuousEffect::ConditionCounters {
                condition: CounterCondition::Poisoned,
                change: CounterChange::More(small(p.n(0)?)?),
            };
            Ok(TrainerText::Passives(vec![both_fields(poisoned, more)]))
        },
    },
    // 相手のベンチに空きが無ければ使えず、1 枚も選ばなくてもよい（公式 Q&A）。
    Whole {
        key: "相手の山札を上から{n}枚オモテにして、その中からたねポケモンを好きなだけ選び、\
              相手のベンチに出す。残りのカードは山札にもどして切る。",
        build: |p, v| {
            let room = at_least_one(Expr::BenchRoom(OPPONENT));
            let usage = UseEffect::new(call_opponents_basics(p.n(0)?, v)?);
            Ok(usage.when(room).into())
        },
    },
    Whole {
        key: "このカードをつけているポケモンがバトル場にいるかぎり、おたがいのバトルポケモンの\
              にげるためのエネルギーは、それぞれ{n}個ぶん多くなる。",
        build: |p, _| {
            let more = i8::try_from(p.n(0)?);
            let more = more.map_err(|_| BuildError::Unsupported("エネルギーの数が多すぎる"))?;
            let cost = both_fields(both(Position::Active), ContinuousEffect::RetreatCost(more));
            let in_active = FieldFilter::new(Whose::Own, Position::Active);
            Ok(TrainerText::Passives(vec![
                cost.only_while(PassiveCondition::Holder(in_active)),
            ]))
        },
    },
    // 相手の手札が無ければ使えない（公式 Q&A）。
    Whole {
        key: "相手は相手自身の手札を数えたあと、すべてウラにして切り、山札の下にもどす。\
              その後、相手はもどした枚数ぶん、山札を引く。",
        build: |_, v| {
            let cards = v.fresh()?;
            let hide = Effect::seq([
                Effect::CollectCards {
                    from: hand_of(OPPONENT),
                    filter: CardFilter::Any,
                    store: cards,
                },
                Effect::ShuffleToDeckBottom { cards },
            ]);
            let draw = Effect::Draw {
                player: OPPONENT,
                count: Expr::Count(cards),
            };
            Ok(UseEffect::new(hide.and_then(draw)).into())
        },
    },
    // 必ず、すべてトラッシュする（公式 Q&A）。
    Whole {
        key: "相手のポケモン全員についている「ポケモンのどうぐ」と「特殊エネルギー」と、\
              場に出ている「スタジアム」を、すべてトラッシュする。",
        build: |_, v| {
            Ok(UseEffect::new(Effect::seq([
                strip(Target::Field(OPPONENT), v)?,
                discard_all(CardSource::Stadium, CardFilter::Any, v.fresh()?),
            ]))
            .into())
        },
    },
    // どちらかだけがついているポケモンも選べ、両方ついていれば両方をトラッシュする（公式 Q&A）。
    Whole {
        key: "相手のポケモンを1匹選び、そのポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」を\
              {n}枚ずつトラッシュする。",
        build: |p, v| {
            let (chosen, tool, energy) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let filter = PokemonFilter::WithToolOrSpecialEnergy;
            let field = PokemonGroup::Field(OPPONENT);
            let target = Target::Chosen(chosen);
            let each = exactly(p.n(0)?);
            let from = [
                (CardSource::Tools(target), CardFilter::Any, tool),
                (CardSource::Attached(target), special_energy(), energy),
            ];
            let choose_each =
                from.map(|(from, filter, store)| choose(from, filter, each.clone(), store));
            let discard = [tool, energy].map(|cards| move_to(cards, Destination::Discard));
            let steps = [choose_pokemon(field, filter, 1, chosen)];
            Ok(UseEffect::new(Effect::seq(
                steps.into_iter().chain(choose_each).chain(discard),
            ))
            .into())
        },
    },
    Whole {
        key: "このカードをつけている{kind}が、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンを{condition}にする。",
        build: |p, _| {
            let [holder] = *p.kind(0)? else {
                return Err(BuildError::Unsupported("種類は 1 つだけ"));
            };
            let condition = Effect::apply_condition(Target::AttackUser, p.params.condition(0)?);
            Ok(when_damaged(Cond::Matches(Target::This, holder), condition))
        },
    },
    Whole {
        key: "このカードをつけている{type}ポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            let typed = PokemonFilter::OfType(p.params.energy_type(0)?);
            let counters = place(Target::AttackUser, Expr::Const(p.n(0)?));
            Ok(when_damaged(Cond::Matches(Target::This, typed), counters))
        },
    },
    Whole {
        key: "このカードは、自分の手札から「基本{type}エネルギー」を{n}枚トラッシュしなければ使えない。\
              相手の場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」と場に出ている「スタジアム」の\
              中から1枚選び、トラッシュする。",
        build: |p, v| {
            let field = Target::Field(OPPONENT);
            let options = [
                discard_one(CardSource::Tools(field), CardFilter::Any, v)?,
                discard_one(CardSource::Attached(field), special_energy(), v)?,
                discard_one(CardSource::Stadium, CardFilter::Any, v)?,
            ];
            let possible = Cond::Or(options.iter().map(|(cond, _)| cond.clone()).collect());
            let cost = UseCost::DiscardFromHand {
                filter: CardFilter::BasicEnergyOf(p.params.energy_type(0)?),
                count: small(p.n(0)?)?,
            };
            let usage = UseEffect::new(one_of(&options, &[]));
            Ok(usage.when(possible).cost(cost).into())
        },
    },
    // 手札がこのカードだけなら使えない（公式 Q&A のロストスイーパー）。
    Whole {
        key: "このカードは、自分の手札を{n}枚、ロストゾーンに置かなければ使えない。\
              おたがいの場のポケモンについている「ポケモンのどうぐ」と場に出ている「スタジアム」の中から1枚選び、\
              ロストゾーンに置く。",
        build: |p, v| {
            let lost = Destination::LostZone;
            let options = [
                move_one(
                    CardSource::Tools(Target::BothFields),
                    CardFilter::Any,
                    lost,
                    v,
                )?,
                move_one(CardSource::Stadium, CardFilter::Any, lost, v)?,
            ];
            let possible = Cond::Or(options.iter().map(|(cond, _)| cond.clone()).collect());
            let cost = UseCost::LoseFromHand {
                count: small(p.n(0)?)?,
            };
            let usage = UseEffect::new(one_of(&options, &[]));
            Ok(usage.when(possible).cost(cost).into())
        },
    },
    // 進化前のカードもロストゾーンに置き、手札にもどる効果とは持ち主が選ぶ（公式 Q&A のロストシティ）。
    Whole {
        key: "おたがいのポケモンがきぜつするたび、そのポケモンはトラッシュせずに、ロストゾーンに置く。\
              （ポケモン以外のカードは、すべてトラッシュする。）",
        build: |_, _| {
            let lost = ContinuousEffect::KnockedOutToLostZone;
            Ok(TrainerText::Passives(vec![both_fields(
                both(Position::Any),
                lost,
            )]))
        },
    },
    // 進化ポケモンも出せる（公式 Q&A）。
    Whole {
        key: "自分の山札を上から{n}枚見て、その中から{type}ポケモンを1枚選び、ベンチに出す。\
              残りのカードはすべてウラにして切り、山札の下にもどす。（最初の自分の番には使えない。）",
        build: |p, v| {
            let (looked, chosen) = (v.fresh()?, v.fresh()?);
            let typed = CardFilter::PokemonOfType(p.params.energy_type(0)?);
            let look = [
                Effect::LookAtDeckTop {
                    player: YOU,
                    count: Expr::Const(p.n(0)?),
                    store: looked,
                },
                choose(
                    CardSource::Looked(looked),
                    typed.and(CardFilter::CanBeBenched),
                    exactly(1),
                    chosen,
                ),
                move_to(chosen, Destination::Bench),
            ];
            let hide = hide_rest(looked, chosen, v)?;
            let possible = Cond::And(vec![
                at_least_one(Expr::BenchRoom(YOU)),
                Cond::Not(Box::new(Cond::FirstTurnOf(YOU))),
            ]);
            let usage = UseEffect::new(Effect::seq(look.into_iter().chain(hide)));
            Ok(usage.when(possible).into())
        },
    },
    Whole {
        key: "おたがいの{condition}のポケモンは、進化・退化しても{condition}が回復しない。",
        build: |p, _| {
            let condition = p.params.condition(0)?;
            if condition != p.params.condition(1)? {
                return Err(BuildError::Unsupported("残る特殊状態が違う"));
            }
            let affected = both(Position::Any).in_state(FieldState::InCondition(condition));
            let keeps = ContinuousEffect::KeepsCondition(condition);
            Ok(TrainerText::Passives(vec![both_fields(affected, keeps)]))
        },
    },
    Whole {
        key: "このカードをつけている「{card_name}」が使うワザの、相手のバトル場の「ポケモンex」への\
              ダメージは「+{n}」される。",
        build: |p, _| {
            let named = FieldFilter::new(Whose::Own, Position::Any).named(p.params.card(0)?);
            let more = ContinuousEffect::DamageToOpponentsActiveWithTag {
                amount: p.params.signed(0)?,
                tag: CardTag::Ex,
            };
            Ok(holder(named, more))
        },
    },
    Whole {
        key: "このカードをつけている{type}ポケモンが、相手の草炎水雷ポケモンから受けるワザのダメージは\
              「-{n}」される。",
        build: |p, _| {
            let typed = FieldFilter::new(Whose::Own, Position::Any);
            let four = [
                EnergyType::Grass,
                EnergyType::Fire,
                EnergyType::Water,
                EnergyType::Lightning,
            ];
            let less = ContinuousEffect::DamageTakenFromOpponents {
                amount: -p.params.signed(0)?,
                from: AttackerKind::OfAnyType(four.map(Some)),
            };
            Ok(holder(typed.of_type(p.params.energy_type(0)?), less))
        },
    },
    // --- 上の型と同じしくみで書ける、一覧の外のカード ---
    Whole {
        key: "自分の場のポケモンを1匹選び、手札にもどす。\
              （ポケモン以外のカードは、すべてトラッシュする。）",
        build: |_, v| {
            let chosen = v.fresh()?;
            let field = PokemonGroup::Field(YOU);
            Ok(UseEffect::new(Effect::seq([
                choose_pokemon(field, PokemonFilter::Any, 1, chosen),
                Effect::ReturnToHand {
                    target: Target::Chosen(chosen),
                },
            ]))
            .into())
        },
    },
    Whole {
        key: "自分の場の{type}ポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、\
              山札にもどして切る。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let typed = PokemonFilter::OfType(p.params.energy_type(0)?);
            Ok(UseEffect::new(Effect::seq([
                choose_pokemon(PokemonGroup::Field(YOU), typed, 1, chosen),
                move_to(chosen, Destination::DeckTop),
                Effect::ShuffleDeck { player: YOU },
            ]))
            .when(Cond::has_pokemon(PokemonGroup::Field(YOU), typed))
            .into())
        },
    },
    Whole {
        key: "この番、自分の「メガシンカex」が使うワザの、相手のバトルポケモンへのダメージは、\
              相手がすでにとったサイド1枚につき「+{n}」される。",
        build: |p, _| {
            let mega = TagFilter::With(CardTag::MegaEx);
            let recipients = FieldFilter {
                tag: Some(mega),
                ..FieldFilter::new(Whose::Own, Position::Any)
            };
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: Recipients::Field(recipients),
                effect: ContinuousEffect::DamageToOpponentsActive(p.params.signed(0)?),
                duration: Duration::ThisTurn,
                per: Some(PassiveCount::PrizesTaken(Whose::Opponent)),
            })
            .into())
        },
    },
    // 相手の手札が無くてもサイドはオモテにできる。サイドがすべてオモテなら、手札を見るだけ（公式 Q&A）。
    Whole {
        key: "ウラになっている相手のサイド1枚と、相手の手札からオモテを見ないで1枚選び、\
              それぞれオモテを見る。のぞむなら、選んだカードを相手に入れ替えさせる。\
              （対戦が終わるまで、そのサイドはオモテのまま。）",
        build: |_, v| {
            let (prize, card) = (v.fresh()?, v.fresh()?);
            let hidden = at_least_one(Expr::FaceDownPrizes(OPPONENT));
            let has_hand = at_least_one(hand(OPPONENT));
            let both = [prize, card].map(|var| at_least_one(Expr::Count(var)));
            let swap = Effect::Optional {
                chooser: YOU,
                effect: Box::new(Effect::SwapPrize { prize, card }),
            };
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: OPPONENT,
                    store: prize,
                },
                Effect::ShowPrize {
                    prize,
                    face_up: true,
                },
                Effect::PickUnseen {
                    player: OPPONENT,
                    count: Expr::Const(1),
                    store: card,
                },
                Effect::Reveal { cards: card },
                Effect::when(Cond::And(both.into()), swap),
            ]))
            .when(Cond::Or(vec![hidden, has_hand]))
            .into())
        },
    },
];
