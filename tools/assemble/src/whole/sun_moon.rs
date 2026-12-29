//! サン＆ムーン期のカードの、効果文の全体の型（[`super`]、#327）。

use ptcg_cards::parts::{
    AttackText, TrainerText, activated_as_prize, activated_in_discard, also_damage, before_damage,
    bonus_damage, declared, declared_and_triggered, effects, passives, times_damage, triggered,
    unprinted,
};
use ptcg_engine::{
    Ability, CardFilter, CardSource, CardTag, CardZone, Cmp, Cond, ContinuousEffect,
    DamageCondition, Declared, DeclaredWhen, Destination, Duration, Effect, EvolveTiming, Expr,
    FieldFilter, Flips, KnockOutCondition, Passive, PlayerSpec, PokemonFilter, PokemonGroup,
    PokemonTraits, Position, Recipients, Selection, SpecialCondition, Stage, SwitchReceiver,
    Target, TrainerKind, Trigger, TriggerPokemon, TriggerWhen, UseEffect, Var, Whose,
};

use super::Whole;
use super::decks::{place, small, spread_counters};
use super::pool_attacks::{choose, when_heads};
use super::sword_shield::{
    BY_OPPONENTS_ATTACK, attach_freely, collect, compare, discard_stadium, either, extra_cost,
    if_else, look_top, matching, mill, move_to, named, once_a_turn, optional, paid, pick,
    replace_from_discard, reveal_to, sub, swap_counters, times,
};
use super::sword_shield_large::bench_this;
use super::violet::{inherit_energy, one_more_prize};
use crate::phrase::cards::rearrange;
use crate::phrase::field::own_discard;
use crate::phrase::usage::{draw, heal_all};
use crate::phrase::{
    Bound, BuildError, Vars, all_cards, at_least_one, attach_to_one_of, choose_pokemon,
    discard_all, exactly, hand, hand_of, indicator, look_at_hand, move_chosen, mul, not, only_one,
    own_deck, return_and_shuffle, shuffled, units, up_to,
};
use crate::slot::{any_energy, special_energy, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// バトル場で、相手のポケモンからワザのダメージを受けてきぜつしたとき。
const KNOCKED_OUT_IN_ACTIVE: TriggerWhen = TriggerWhen::KnockedOut {
    pokemon: TriggerPokemon::This,
    when: KnockOutCondition::AttackDamageInActive(DamageCondition::OpponentsPokemon),
};

fn deck_of(player: PlayerSpec) -> CardSource {
    CardSource::Zone {
        player,
        zone: CardZone::Deck,
    }
}

fn anything(from: CardSource) -> Cond {
    at_least_one(all_cards(from))
}

/// この番の終わりに `effect` を行う。
fn at_end_of_this_turn(effect: Effect) -> Effect {
    Effect::ListenForYou {
        trigger: Box::new(Trigger {
            when: TriggerWhen::EndOfTurn(Whose::Own),
            effect,
        }),
        duration: Duration::ThisTurn,
    }
}

/// 自分の手札を `count` 枚選び、`to` に動かす。
fn put_from_hand(count: u16, to: Destination, v: &mut Vars) -> Result<Effect, BuildError> {
    let store = v.fresh()?;
    let go = if to == Destination::DeckTop {
        return_and_shuffle(YOU, store)
    } else {
        move_to(store, to)
    };
    Ok(Effect::seq([
        choose(hand_of(YOU), CardFilter::Any, exactly(count), store),
        go,
    ]))
}

/// 使うために払う `count` 枚。手札に無いことにして減らせない。
fn all_of(count: u16) -> Selection {
    Selection::Between(Expr::Const(count), Expr::Const(count))
}

/// `player` の山札を上から `count` 枚見て 1 枚選び、残りを切ってから、選んだカードを上に置く。
fn stack_one(player: PlayerSpec, count: u16, v: &mut Vars) -> Result<Effect, BuildError> {
    let (looked, chosen) = (v.fresh()?, v.fresh()?);
    Ok(Effect::seq([
        look_top(player, count, looked),
        choose(
            CardSource::Looked(looked),
            CardFilter::Any,
            exactly(1),
            chosen,
        ),
        Effect::ShuffleDeck { player },
        move_to(chosen, Destination::DeckTop),
    ]))
}

/// トラッシュの `filter` を、`one` 枚手札に加えるか、`many` 枚山札にもどす。
fn rescue(filter: CardFilter, one: u16, many: u16, v: &mut Vars) -> Result<UseEffect, BuildError> {
    let (taken, returned) = (v.fresh()?, v.fresh()?);
    let from = own_discard();
    let any = at_least_one(matching(from, filter.clone()));
    let take = Effect::seq([
        choose(from, filter.clone(), exactly(one), taken),
        reveal_to(taken, Destination::Hand),
    ]);
    let give_back = Effect::seq([
        choose(from, filter, exactly(many), returned),
        Effect::Reveal { cards: returned },
        return_and_shuffle(YOU, returned),
    ]);
    let choice = Effect::ChooseOne {
        chooser: YOU,
        options: vec![take, give_back],
    };
    Ok(UseEffect::new(choice).when(any))
}

/// つけ替えたなら、このポケモンをバトルポケモンと入れ替える。
fn move_energies_and_switch(
    from: Target,
    filter: CardFilter,
    selection: Selection,
    v: &mut Vars,
) -> Result<Effect, BuildError> {
    let (energies, this) = (v.fresh()?, v.fresh()?);
    let switch = Effect::seq([
        collect(Target::This, this),
        Effect::Switch {
            player: YOU,
            with: this,
            receiver: SwitchReceiver::Benched,
        },
    ]);
    Ok(Effect::seq([
        choose(CardSource::Attached(from), filter, selection, energies),
        Effect::when(
            at_least_one(Expr::Count(energies)),
            Effect::seq([
                Effect::AttachEnergy {
                    cards: energies,
                    to: Target::This,
                },
                switch,
            ]),
        ),
    ]))
}

/// 相手の場のどうぐと特殊エネルギー、場のスタジアムから 1 枚を選び、`to` に動かす。
fn remove_from_play(to: Destination, v: &mut Vars) -> Result<UseEffect, BuildError> {
    let field = Target::Field(OPPONENT);
    let (tools, energies) = (CardSource::Tools(field), CardSource::Attached(field));
    let mut options = Vec::new();
    let mut possible = Vec::new();
    for (from, filter) in [
        (tools, CardFilter::Any),
        (energies, special_energy()),
        (CardSource::Stadium, CardFilter::Any),
    ] {
        possible.push(at_least_one(matching(from, filter.clone())));
        options.push(move_chosen(from, filter, exactly(1), to, v)?);
    }
    let [tool, energy, stadium]: [Cond; 3] = possible
        .clone()
        .try_into()
        .map_err(|_| BuildError::Unsupported("選べる場所の数が違う"))?;
    let [take_tool, take_energy, take_stadium]: [Effect; 3] = options
        .try_into()
        .map_err(|_| BuildError::Unsupported("選べる場所の数が違う"))?;
    let attached = either((tool.clone(), take_tool), (energy.clone(), take_energy));
    let choice = either(
        (Cond::Or(vec![tool, energy]), attached),
        (stadium, take_stadium),
    );
    Ok(UseEffect::new(choice).when(Cond::Or(possible)))
}

/// `player` の、自分の手札を選んでトラッシュする。
fn discard_own_hand(player: PlayerSpec, count: u16, v: &mut Vars) -> Result<Effect, BuildError> {
    let store = v.fresh()?;
    Ok(Effect::seq([
        Effect::ChooseCards {
            chooser: player,
            from: hand_of(player),
            filter: CardFilter::Any,
            selection: exactly(count),
            store,
        },
        move_to(store, Destination::Discard),
    ]))
}

/// `player` が、自分のベンチポケモンが `left` 匹になるまで選ぶ。
fn choose_until(player: PlayerSpec, left: u16, store: Var) -> Effect {
    let more = sub(Expr::PokemonCount(Target::Bench(player)), Expr::Const(left));
    Effect::ChoosePokemon {
        chooser: player,
        from: PokemonGroup::Bench(player),
        filter: PokemonFilter::Any,
        selection: Selection::Exactly(more),
        store,
    }
}

/// 山札の上のカードを見て、もとにもどす。
fn peek(count: u16, v: &mut Vars) -> Result<Effect, BuildError> {
    Ok(look_top(YOU, count, v.fresh()?))
}

/// 名前が同じか。同じ文の中の「●●」は、同じカードを指す。
fn same_kind(p: &Bound) -> Result<CardFilter, BuildError> {
    let filter = p.cards(0)?;
    if p.cards(1)? != filter {
        return Err(BuildError::Unsupported("2 つのカードの種類が違う"));
    }
    Ok(filter)
}

/// 自分のトラッシュの、`filter` の枚数。`most` 枚までを数える。
fn discarded_up_to(filter: CardFilter, most: u16) -> Expr {
    let count = matching(own_discard(), filter);
    Expr::Min(Box::new(count), Box::new(Expr::Const(most)))
}

/// GX ワザの「＋」の「追加でエネルギーが●個ついているなら」。数は、`p` の `index` 番目。
fn extra_energies(p: &Bound, index: usize) -> Result<Cond, BuildError> {
    Ok(Cond::EnergiesOverCost(small(p.n(index)?)?))
}

/// GX ワザの「＋」の「追加で●エネルギーが●個ついているなら」。数は、`p` の `index` 番目。
fn extra_of_type(p: &Bound, index: usize) -> Result<Cond, BuildError> {
    let over = Expr::EnergiesOverCostOf(p.params.energy_type(0)?);
    Ok(compare(over, Cmp::Ge, p.n(index)?))
}

/// `least`。`cond` を満たせば `most`。
fn grown(least: u16, most: u16, cond: &Cond) -> Result<Expr, BuildError> {
    let more = most.checked_sub(least);
    let more = more.ok_or(BuildError::Unsupported("数が減る"))?;
    let more = mul(indicator(cond), more);
    Ok(Expr::Add(Box::new(Expr::Const(least)), Box::new(more)))
}

/// ダメージの前に、相手のバトルポケモンのどうぐをトラッシュする効果と、トラッシュできたか。
/// 効果を受けないポケモンのどうぐは、トラッシュされずに残る。
fn discard_tool(v: &mut Vars) -> Result<(Effect, Cond), BuildError> {
    let discarded = v.fresh()?;
    let tools = CardSource::Tools(Target::Active(OPPONENT));
    let gone = Cond::And(vec![
        at_least_one(Expr::Count(discarded)),
        not(at_least_one(all_cards(tools))),
    ]);
    Ok((discard_all(tools, CardFilter::Any, discarded), gone))
}

/// `when` のたび、このポケモンの HP を `amount` 回復する。
fn heal_this(when: TriggerWhen, amount: u16) -> Trigger {
    Trigger {
        when,
        effect: Effect::Heal {
            target: Target::This,
            amount: Expr::Const(amount),
        },
    }
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    Whole {
        key: "相手は山札を{n}枚引く。",
        build: |p, _| Ok(effects(draw(OPPONENT, Expr::Const(p.n(0)?)))),
    },
    // --- 失敗する条件 ---
    Whole {
        key: "コインを{n}回投げ、オモテの数ぶん、相手のバトルポケモンについているエネルギーを選び、トラッシュする。\
              すべてウラなら、このワザは失敗。",
        build: |p, v| {
            let (coins, energies) = (v.fresh()?, v.fresh()?);
            let flip = Effect::FlipCoins {
                player: YOU,
                flips: times(p.n(0)?),
                store: coins,
            };
            let fail = Effect::when(not(Cond::heads(coins)), Effect::FailAttack);
            let from = CardSource::Attached(Target::Active(OPPONENT));
            let count = Selection::Units(Expr::Heads(coins));
            let discard = Effect::seq([
                choose(from, CardFilter::Any, count, energies),
                move_to(energies, Destination::Discard),
            ]);
            Ok(before_damage(Effect::seq([flip, fail])).and(effects(discard)))
        },
    },
    Whole {
        key: "相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。\
              相手のベンチポケモンがいないなら、このワザは失敗。",
        build: |_, v| {
            let returned = v.fresh()?;
            let bench = Expr::PokemonCount(Target::Bench(OPPONENT));
            let fail = Effect::when(not(at_least_one(bench)), Effect::FailAttack);
            Ok(before_damage(fail).and(effects(Effect::seq([
                collect(Target::Active(OPPONENT), returned),
                return_and_shuffle(OPPONENT, returned),
            ]))))
        },
    },
    // --- 山札とトラッシュから場に出す ---
    Whole {
        key: "自分の山札からたねポケモンを{n}枚まで選び、ベンチに出す。そして山札を切る。\
              ベンチに出した場合、のぞむなら、このポケモンをベンチポケモンと入れ替える。",
        build: |p, v| {
            let (called, with) = (v.fresh()?, v.fresh()?);
            let basics = CardFilter::BasicPokemon.and(CardFilter::CanBeBenched);
            let to = Destination::Bench;
            let search = Effect::search_deck(basics, up_to(p.n(0)?), to, called);
            let switch = optional(YOU, Effect::switch_own_active(with));
            Ok(effects(Effect::seq([
                search,
                Effect::when(at_least_one(Expr::Count(called)), switch),
            ])))
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚トラッシュし、その中のポケモンの枚数×{n}ダメージ追加。\
              その後、トラッシュされた{type}ポケモンを、好きなだけベンチに出す。",
        build: |p, v| {
            let (discarded, called) = (v.fresh()?, v.fresh()?);
            let typed = CardFilter::PokemonOfType(p.params.energy_type(0)?);
            let count = Expr::CountOf(discarded, CardFilter::Pokemon);
            let most = Selection::AnyNumber.at_most(Expr::BenchRoom(YOU));
            let call = Effect::seq([
                choose(
                    CardSource::Chosen(discarded),
                    typed.and(CardFilter::CanBeBenched),
                    most,
                    called,
                ),
                move_to(called, Destination::Bench),
            ]);
            Ok(before_damage(mill(YOU, Expr::Const(p.n(0)?), discarded))
                .and(bonus_damage(mul(count, p.n(1)?)))
                .and(effects(call)))
        },
    },
    // 1進化に進化させたときだけ、続けて 2進化に進化させる。
    Whole {
        key: "自分の場の{type}ポケモン1匹から進化するカードを、自分の山札から1枚選び、\
              そのポケモンにのせて進化させる。\
              進化後が1進化なら、続けて2進化を1枚選び進化させる。そして山札を切る。",
        build: |p, v| {
            let pokemon = v.fresh()?;
            let field = PokemonGroup::Field(YOU);
            let typed = PokemonFilter::OfType(p.params.energy_type(0)?);
            let mut evolve = |selection| {
                let card = v.fresh()?;
                let next = CardFilter::EvolvesFrom(Target::Chosen(pokemon), EvolveTiming::AnyTime);
                Ok::<_, BuildError>(Effect::seq([
                    choose(own_deck(), next, selection, card),
                    Effect::when(
                        at_least_one(Expr::Count(card)),
                        Effect::Evolve { card, pokemon },
                    ),
                ]))
            };
            let (first, second) = (evolve(exactly(1))?, evolve(exactly(1))?);
            let stage1 = PokemonFilter::OfStage(Stage::Stage1);
            let evolved = Cond::And(vec![
                Cond::Evolved(Target::Chosen(pokemon)),
                Cond::Matches(Target::Chosen(pokemon), stage1),
            ]);
            Ok(effects(shuffled(Effect::seq([
                choose_pokemon(field, typed, 1, pokemon),
                first,
                Effect::when(evolved, second),
            ]))))
        },
    },
    // --- 手札とエネルギー ---
    Whole {
        key: "自分の手札からサポートを{n}枚トラッシュする。\
              その後、そのサポートの効果を、このワザの効果として使う。",
        build: |p, v| {
            let supporter = v.fresh()?;
            let filter = CardFilter::Trainer(TrainerKind::Supporter);
            let discard = Effect::seq([
                choose(hand_of(YOU), filter, exactly(p.n(0)?), supporter),
                move_to(supporter, Destination::Discard),
            ]);
            let go = Effect::when(
                at_least_one(Expr::Count(supporter)),
                Effect::UseTrainerEffect(supporter),
            );
            Ok(effects(Effect::seq([discard, go])))
        },
    },
    Whole {
        key: "自分の山札から{type}エネルギーを1枚選び、自分のポケモンにつける。そして山札を切る。\
              後攻プレイヤーの最初の番なら、つけられる枚数は{n}枚までになり、\
              自分のポケモンに好きなようにつけられる。",
        build: |p, v| {
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let (one, several) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let single = Effect::seq([
                choose(own_deck(), energy.clone(), exactly(1), one),
                attach_to_one_of(one, field, PokemonFilter::Any, v)?,
            ]);
            let many = choose(own_deck(), energy, up_to(p.n(0)?), several);
            let many = attach_freely(many, several, (field, PokemonFilter::Any), v)?;
            let attach = if_else(Cond::SecondPlayersFirstTurn, many, single);
            Ok(effects(shuffled(attach)))
        },
    },
    // つけるたびに回復しても、つけた枚数ぶんをまとめて回復しても、同じ結果になる。
    Whole {
        key: "のぞむなら、自分の手札から{type}エネルギーを{n}枚まで選び、\
              自分のポケモンに好きなようにつける。\
              その後、つけたポケモンのHPを、それぞれつけた枚数×{n}ダメージぶん回復する。",
        build: |p, v| {
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let (chosen, one, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let attach_one = Effect::seq([
                choose(CardSource::Chosen(chosen), CardFilter::Any, exactly(1), one),
                choose_pokemon(PokemonGroup::Field(YOU), PokemonFilter::Any, 1, pokemon),
                Effect::AttachEnergy {
                    cards: one,
                    to: Target::Chosen(pokemon),
                },
                Effect::Heal {
                    target: Target::Chosen(pokemon),
                    amount: Expr::Const(p.n(1)?),
                },
                Effect::Exclude {
                    cards: one,
                    from: chosen,
                },
            ]);
            Ok(effects(Effect::seq([
                choose(hand_of(YOU), energy, up_to(p.n(0)?), chosen),
                Effect::Repeat {
                    times: Expr::Count(chosen),
                    body: Box::new(attach_one),
                },
            ])))
        },
    },
    Whole {
        key: "次の相手の番、このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。\
              オモテなら、このポケモンはそのダメージを受けない。",
        build: |_, _| {
            Ok(effects(Effect::ApplyContinuous {
                target: Target::This,
                effect: ContinuousEffect::AvoidAttackDamageOnHeads,
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    Whole {
        key: "自分の場のポケモンを好きなだけ選び、選んだポケモンと、ついているすべてのカードを、手札にもどす。",
        build: |_, v| {
            let chosen = v.fresh()?;
            let field = PokemonGroup::Field(YOU);
            Ok(effects(Effect::seq([
                pick(field, PokemonFilter::Any, Selection::AnyNumber, chosen),
                move_to(chosen, Destination::Hand),
            ])))
        },
    },
    Whole {
        key: "このポケモンに{n}種類以上のタイプの基本エネルギーがついているなら、{n}ダメージ追加。",
        build: |p, v| {
            let basics = v.fresh()?;
            let gather = Effect::CollectCards {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::BasicEnergy,
                store: basics,
            };
            let many = compare(Expr::TypesOf(basics), Cmp::Ge, p.n(0)?);
            Ok(before_damage(gather).and(bonus_damage(mul(indicator(&many), p.n(1)?))))
        },
    },
    Whole {
        key: "相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。",
        build: |_, v| {
            let returned = v.fresh()?;
            Ok(effects(Effect::seq([
                collect(Target::Active(OPPONENT), returned),
                move_to(returned, Destination::Hand),
            ])))
        },
    },
    Whole {
        key: "自分の手札をすべてトラッシュする。",
        build: |_, v| {
            let all = v.fresh()?;
            let gather = Effect::CollectCards {
                from: hand_of(YOU),
                filter: CardFilter::Any,
                store: all,
            };
            Ok(effects(Effect::seq([
                gather,
                move_to(all, Destination::Discard),
            ])))
        },
    },
    Whole {
        key: "相手のベンチポケモン1匹に、{n}ダメージ。\
              追加でこの番、手札から「{card_name}」を出して使っていたなら、\
              相手の別のベンチポケモン1匹にも、{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let damage = p.n(0)?;
            if p.n(1)? != damage {
                return Err(BuildError::Unsupported("2 匹へのダメージが違う"));
            }
            let chosen = v.fresh()?;
            let played = Cond::PlayedThisTurn(YOU, named(p, 0)?);
            let selection = Selection::Exactly(grown(1, 2, &played)?);
            let bench = PokemonGroup::Bench(OPPONENT);
            let pick = pick(bench, PokemonFilter::Any, selection, chosen);
            let hit = also_damage(Target::Chosen(chosen), damage);
            Ok(before_damage(pick).and(hit).and(unprinted()))
        },
    },
    // このワザの条件は、使う前に決まっている。
    Whole {
        key: "自分のサイドの残り枚数が{n}枚なら、このポケモンにのっているダメカンの数×{n}ダメージ追加。",
        build: |p, _| {
            let left = compare(Expr::PrizesRemaining(YOU), Cmp::Eq, p.n(0)?);
            let counters = mul(Expr::DamageCounters(Target::This), p.n(1)?);
            let bonus = Expr::Mul(Box::new(indicator(&left)), Box::new(counters));
            Ok(bonus_damage(bonus))
        },
    },
    Whole {
        key: "自分の山札から「{card_name}」または「{card_name}」を{n}枚まで選び、ベンチに出す。そして山札を切る。",
        build: |p, v| {
            let either = CardFilter::AnyOf(vec![named(p, 0)?, named(p, 1)?]);
            let kind = either.and(CardFilter::CanBeBenched);
            let to = Destination::Bench;
            let search = Effect::search_deck(kind, up_to(p.n(0)?), to, v.fresh()?);
            Ok(effects(search))
        },
    },
    Whole {
        key: "ウラになっている自分のサイドのオモテをすべて見てから、もとにもどす。",
        build: |_, v| {
            let look = Effect::LookAtPrizes {
                player: YOU,
                store: v.fresh()?,
            };
            Ok(effects(look).and(unprinted()))
        },
    },
    // ダメージの表記が無いので、条件をいつ判定しても同じ。
    Whole {
        key: "相手のバトルポケモンにダメカンが{n}個のっているなら、そのポケモンをきぜつさせる。",
        build: |p, _| {
            let active = Target::Active(OPPONENT);
            let counters = Expr::DamageCounters(active);
            let knock_out = Effect::KnockOut { target: active };
            let cond = compare(counters, Cmp::Eq, p.n(0)?);
            Ok(effects(Effect::when(cond, knock_out)).and(unprinted()))
        },
    },
    // --- 数に上限のあるダメージ ---
    Whole {
        key: "自分のトラッシュにある基本エネルギーのタイプの数×{n}ダメージ追加。\
              追加できるダメージはタイプ{n}種類ぶんまで。",
        build: |p, v| {
            let basics = v.fresh()?;
            let gather = Effect::CollectCards {
                from: own_discard(),
                filter: CardFilter::BasicEnergy,
                store: basics,
            };
            let most = Box::new(Expr::Const(p.n(1)?));
            let types = Expr::Min(Box::new(Expr::TypesOf(basics)), most);
            Ok(before_damage(gather).and(bonus_damage(mul(types, p.n(0)?))))
        },
    },
    Whole {
        key: "自分のトラッシュにある{cards}の枚数×{n}ダメージ。\
              与えられるダメージは{cards}{n}枚ぶんまで。",
        build: |p, _| {
            let count = discarded_up_to(same_kind(p)?, p.n(1)?);
            Ok(times_damage(count, p.n(0)?))
        },
    },
    Whole {
        key: "自分のトラッシュにある{cards}の枚数×{n}ダメージ追加。\
              追加できるダメージは{cards}{n}枚ぶんまで。",
        build: |p, _| {
            let count = discarded_up_to(same_kind(p)?, p.n(1)?);
            Ok(bonus_damage(mul(count, p.n(0)?)))
        },
    },
    // --- GX ワザの「＋」 ---
    Whole {
        key: "ダメカン{n}個を、相手のポケモンに好きなようにのせる。\
              追加でエネルギーが{n}個ついているなら、のせるダメカンの数は{n}個になる。",
        build: |p, v| {
            let count = grown(p.n(0)?, p.n(2)?, &extra_energies(p, 1)?)?;
            let field = PokemonGroup::Field(OPPONENT);
            let place = Effect::distribute_damage_counters(field, count, v.fresh()?);
            Ok(effects(place))
        },
    },
    Whole {
        key: "相手のバトルポケモンをどくとマヒにする。\
              追加でエネルギーが{n}個ついているなら、このどくでのせるダメカンの数は{n}個になる。",
        build: |p, _| {
            let poison = |counters| Effect::ApplyCondition {
                target: Target::Active(OPPONENT),
                condition: SpecialCondition::Poisoned,
                counters,
            };
            let strong = poison(Some(small(p.n(1)?)?));
            let paralyze =
                Effect::apply_condition(Target::Active(OPPONENT), SpecialCondition::Paralyzed);
            Ok(effects(Effect::seq([
                if_else(extra_energies(p, 0)?, strong, poison(None)),
                paralyze,
            ])))
        },
    },
    // 投げる回数を変えるだけなので、コインを投げる命令は 1 つ。
    Whole {
        key: "コインを1回投げオモテなら、{n}ダメージ追加。\
              追加で{type}エネルギーが{n}個ついているなら、このワザで投げるコインの数は{n}回になり、\
              オモテの数×{n}ダメージ追加。",
        build: |p, v| {
            let coins = v.fresh()?;
            let unit = p.n(0)?;
            if p.n(3)? != unit {
                return Err(BuildError::Unsupported("オモテ 1 回ぶんのダメージが違う"));
            }
            let flip = Effect::FlipCoins {
                player: YOU,
                flips: Flips::Times(grown(1, p.n(2)?, &extra_of_type(p, 1)?)?),
                store: coins,
            };
            Ok(before_damage(flip).and(bonus_damage(mul(Expr::Heads(coins), unit))))
        },
    },
    Whole {
        key: "相手のポケモン{n}匹と、ついているすべてのカードを、トラッシュする。\
              追加で{type}エネルギーが{n}個ついているなら、トラッシュするポケモンの数は{n}匹になる。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let count = grown(p.n(0)?, p.n(2)?, &extra_of_type(p, 1)?)?;
            let field = PokemonGroup::Field(OPPONENT);
            let selection = Selection::Exactly(count);
            Ok(effects(Effect::seq([
                pick(field, PokemonFilter::Any, selection, chosen),
                move_to(chosen, Destination::Discard),
            ])))
        },
    },
    Whole {
        key: "このワザのダメージで、相手のポケモンがきぜつしたなら、サイドを{n}枚多くとる。\
              追加でエネルギーが{n}個ついているなら、多くとる枚数は{n}枚になる。",
        build: |p, _| {
            let more = |count: u16| {
                let amount = i8::try_from(count)
                    .map_err(|_| BuildError::Unsupported("サイドの枚数が多すぎる"))?;
                let theirs = FieldFilter::new(Whose::Opponent, Position::Any);
                Ok::<_, BuildError>(Effect::ApplyContinuousToPlayer {
                    player: YOU,
                    recipients: Recipients::Field(theirs),
                    effect: ContinuousEffect::PrizesTaken {
                        amount,
                        when: BY_OPPONENTS_ATTACK,
                    },
                    duration: Duration::ThisTurn,
                    per: None,
                })
            };
            let (one, many) = (more(p.n(0)?)?, more(p.n(2)?)?);
            Ok(effects(if_else(extra_energies(p, 1)?, many, one)))
        },
    },
    // エネルギーが足りなければ、選んだ順に、先のポケモンからつける。
    Whole {
        key: "自分のトラッシュから{type}タイプの「ポケモンGX・EX」を{n}枚選び、ベンチに出す。\
              追加でエネルギーが{n}個ついているなら、新しく出したポケモンに、\
              トラッシュにあるエネルギーを2枚ずつつける。",
        build: |p, v| {
            let called = v.fresh()?;
            let typed = CardFilter::PokemonOfType(p.params.energy_type(0)?);
            let kind = typed
                .and(CardFilter::PokemonWithTag(CardTag::GxOrOldEx))
                .and(CardFilter::CanBeBenched);
            let mut attach = || {
                let energies = v.fresh()?;
                Ok::<_, BuildError>(Effect::seq([
                    choose(
                        own_discard(),
                        any_energy(),
                        Selection::Exactly(Expr::Count(called)),
                        energies,
                    ),
                    Effect::AttachEnergyToEach {
                        cards: energies,
                        to: called,
                    },
                ]))
            };
            let twice = Effect::seq([attach()?, attach()?]);
            Ok(effects(Effect::seq([
                choose(own_discard(), kind, exactly(p.n(0)?), called),
                move_to(called, Destination::Bench),
                Effect::when(extra_energies(p, 1)?, twice),
            ])))
        },
    },
    Whole {
        key: "追加で{type}エネルギーが{n}個ついているなら、{n}ダメージ追加。\
              その場合、このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。",
        build: |p, _| {
            let extra = extra_of_type(p, 0)?;
            let bonus = bonus_damage(mul(indicator(&extra), p.n(1)?));
            let ignore = Effect::ApplyContinuous {
                target: Target::This,
                effect: ContinuousEffect::IgnoresOpponentsActiveEffects,
                duration: Duration::ThisTurn,
            };
            Ok(before_damage(Effect::when(extra, ignore)).and(bonus))
        },
    },
    // --- ダメカン ---
    // ダメカンを 1 個ずつ、選ぶのをやめるまでのせ替える。
    Whole {
        key: "相手の場のポケモンにのっているダメカンを好きなだけ選び、相手の場のポケモンに好きなようにのせ替える。",
        build: |_, v| Ok(effects(Effect::seq(spread_counters(v)?))),
    },
    // --- 残りの、1 枚ずつの文 ---
    Whole {
        key: "このポケモンについているエネルギーを、{n}個トラッシュする。\
              その後、おたがいのバトルポケモンにのっているダメカンを、すべてのせ替える。",
        build: |p, v| {
            let discard = Effect::discard_energy(Target::This, units(p.n(0)?), v.fresh()?);
            Ok(effects(Effect::seq([discard, swap_counters(v)?])))
        },
    },
    Whole {
        key: "場に出ている相手のスタジアムをトラッシュする。\
              トラッシュした場合、相手のバトルポケモンを{condition}にする。",
        build: |p, v| {
            let active = Target::Active(OPPONENT);
            let condition = Effect::apply_condition(active, p.params.condition(0)?);
            Ok(effects(discard_stadium(v)?.and_then(condition)))
        },
    },
    Whole {
        key: "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。\
              トラッシュした場合、{n}ダメージ追加し、相手のバトルポケモンを{condition}にする。",
        build: |p, v| {
            let active = Target::Active(OPPONENT);
            let (discard, gone) = discard_tool(v)?;
            let condition = Effect::apply_condition(active, p.params.condition(0)?);
            Ok(before_damage(discard)
                .and(bonus_damage(mul(indicator(&gone), p.n(0)?)))
                .and(effects(Effect::when(gone, condition))))
        },
    },
    Whole {
        key: "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。\
              トラッシュした場合、このポケモンのHPを、すべて回復する。",
        build: |_, v| {
            let (discard, gone) = discard_tool(v)?;
            let heal = Effect::when(gone, heal_all(Target::This));
            Ok(before_damage(Effect::seq([discard, heal])))
        },
    },
    Whole {
        key: "相手のバトルポケモンを{condition}にする。\
              相手のベンチポケモン全員にも、それぞれ{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, _| {
            let active = Target::Active(OPPONENT);
            let condition = Effect::apply_condition(active, p.params.condition(0)?);
            Ok(also_damage(Target::Bench(OPPONENT), p.n(0)?).and(effects(condition)))
        },
    },
    Whole {
        key: "相手のバトルポケモンが{condition}なら、\
              相手のバトルポケモンにのっているダメカンの数×{n}ダメージ。",
        build: |p, _| {
            let active = Target::Active(OPPONENT);
            let sick = Cond::InCondition(active, Some(p.params.condition(0)?));
            let counters = Expr::DamageCounters(active);
            let count = Expr::Mul(Box::new(indicator(&sick)), Box::new(counters));
            Ok(times_damage(count, p.n(0)?))
        },
    },
    Whole {
        key: "コインを1回投げオモテなら、\
              相手のバトルポケモンについているエネルギーの数×{n}ダメージ追加。",
        build: |p, v| {
            let coins = v.fresh()?;
            let flip = Effect::FlipCoins {
                player: YOU,
                flips: times(1),
                store: coins,
            };
            let energies = mul(Expr::Energies(Target::Active(OPPONENT)), p.n(0)?);
            let bonus = Expr::Mul(Box::new(Expr::Heads(coins)), Box::new(energies));
            Ok(before_damage(flip).and(bonus_damage(bonus)))
        },
    },
    Whole {
        key: "コインを1回投げオモテなら、相手のバトルポケモンを{condition}にする。\
              さらに、相手のバトルポケモンについているエネルギーを、{n}個トラッシュする。",
        build: |p, v| {
            let active = Target::Active(OPPONENT);
            let condition = Effect::apply_condition(active, p.params.condition(0)?);
            let discard = Effect::discard_energy(active, units(p.n(0)?), v.fresh()?);
            let both = Effect::seq([condition, discard]);
            Ok(effects(when_heads(times(1), v.fresh()?, both)))
        },
    },
    Whole {
        key: "相手の手札を見て、その中にポケモンがあるなら、{n}ダメージ追加。",
        build: |p, v| {
            let seen = v.fresh()?;
            let any = at_least_one(Expr::CountOf(seen, CardFilter::Pokemon));
            let bonus = mul(indicator(&any), p.n(0)?);
            Ok(before_damage(look_at_hand(seen)).and(bonus_damage(bonus)))
        },
    },
    Whole {
        key: "自分のトラッシュにある{type}エネルギーをすべて相手に見せ、その枚数×{n}ダメージ追加。\
              その後、見せたエネルギーを山札にもどして切る。",
        build: |p, v| {
            let shown = v.fresh()?;
            let gather = Effect::CollectCards {
                from: own_discard(),
                filter: CardFilter::EnergyOf(p.params.energy_type(0)?),
                store: shown,
            };
            Ok(before_damage(gather)
                .and(bonus_damage(mul(Expr::Count(shown), p.n(0)?)))
                .and(effects(return_and_shuffle(YOU, shown))))
        },
    },
    // とるサイドは、エネルギーをトラッシュしたあとに減る。
    Whole {
        key: "おたがいのサイドの残り枚数の合計が{n}枚以下なら、\
              このポケモンについているエネルギーをすべてトラッシュし、{n}ダメージ追加。",
        build: |p, v| {
            let [yours, theirs] =
                [YOU, OPPONENT].map(|player| Box::new(Expr::PrizesRemaining(player)));
            let few = compare(Expr::Add(yours, theirs), Cmp::Le, p.n(0)?);
            let own = CardSource::Attached(Target::This);
            let discard = discard_all(own, CardFilter::Any, v.fresh()?);
            Ok(
                bonus_damage(mul(indicator(&few), p.n(1)?))
                    .and(effects(Effect::when(few, discard))),
            )
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "自分の番に1回使える。自分の山札にある{type}エネルギーと{type}エネルギーを1枚ずつ、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |p, v| {
            let to = (PokemonGroup::Field(YOU), PokemonFilter::Any);
            let mut search = |index| {
                let chosen = v.fresh()?;
                let energy = CardFilter::EnergyOf(p.params.energy_type(index)?);
                let pick = choose(own_deck(), energy, exactly(1), chosen);
                attach_freely(pick, chosen, to, v)
            };
            let both = Effect::seq([search(0)?, search(1)?]);
            Ok(once_a_turn(UseEffect::new(shuffled(both))))
        },
    },
    // --- トラッシュとサイドから使う ---
    Whole {
        key: "このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。\
              その後、自分のトラッシュから{type}エネルギーを{n}枚選び、このカードにつける。",
        build: |p, v| {
            let (card, energies) = (v.fresh()?, v.fresh()?);
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let attach = [
                choose(own_discard(), energy, exactly(p.n(0)?), energies),
                Effect::AttachEnergy {
                    cards: energies,
                    to: Target::Chosen(card),
                },
            ];
            Ok(activated_in_discard(bench_this(card, attach)))
        },
    },
    Whole {
        key: "このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。\
              その後、相手のベンチポケモン{n}匹に、それぞれダメカンを{n}個のせる。",
        build: |p, v| {
            let (card, chosen) = (v.fresh()?, v.fresh()?);
            let bench = PokemonGroup::Bench(OPPONENT);
            let then = [
                choose_pokemon(bench, PokemonFilter::Any, p.n(0)?, chosen),
                place(Target::Chosen(chosen), Expr::Const(p.n(1)?)),
            ];
            Ok(activated_in_discard(bench_this(card, then)))
        },
    },
    Whole {
        key: "自分の番に、ウラになっている自分のサイドからこのカードをとったとき、\
              自分のベンチに空きがあるなら、手札に加える前に使える。\
              このポケモンを自分のベンチに出し、さらにサイドを1枚とる。",
        build: |_, v| {
            let usage = bench_this(v.fresh()?, [one_more_prize(v)?]);
            Ok(activated_as_prize(usage))
        },
    },
    Whole {
        key: "このポケモンにダメカンがのっているなら、相手の番の終わりに、コインを1回投げる。\
              ウラなら、このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。",
        build: |_, v| {
            let (coins, returned) = (v.fresh()?, v.fresh()?);
            let flip = Effect::FlipCoins {
                player: YOU,
                flips: times(1),
                store: coins,
            };
            let back = Effect::seq([
                collect(Target::This, returned),
                return_and_shuffle(YOU, returned),
            ]);
            let go = Effect::seq([flip, Effect::when(not(Cond::heads(coins)), back)]);
            let damaged = at_least_one(Expr::DamageCounters(Target::This));
            Ok(triggered(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Opponent),
                effect: Effect::when(damaged, go),
            }))
        },
    },
    // 5 匹以上いるときに減らすことは、ベンチの数を変える効果が行う。
    Whole {
        key: "このポケモンがいるかぎり、相手がベンチに出せるポケモンの数は、{n}匹になる。\
              相手のベンチに{n}匹以上いる場合は、相手はベンチが{n}匹になるまでポケモンをトラッシュする。\
              ［ベンチの数を変更する効果は、少ない数が優先される。］",
        build: |p, _| {
            let most = p.n(0)?;
            if p.n(1)? != most + 1 || p.n(2)? != most {
                return Err(BuildError::Unsupported("ベンチの数が合わない"));
            }
            let capacity = ContinuousEffect::BenchCapacity(small(most)?);
            let opponent = Recipients::Players(Whose::Opponent);
            Ok(passives(vec![Passive::new(opponent, capacity)]))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の場のポケモンについている{type}エネルギーを好きなだけ、このポケモンにつけ替える。\
              つけ替えた場合、このポケモンをバトルポケモンと入れ替える。",
        build: |p, v| {
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let others = Target::FieldExceptThis(YOU);
            let go = move_energies_and_switch(others, energy, Selection::AnyNumber, v)?;
            Ok(declared(Declared::new(DeclaredWhen::PlayedToBench, go)))
        },
    },
    Whole {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。\
              自分のバトルポケモンについているエネルギーをすべて、このポケモンにつけ替える。\
              つけ替えた場合、このポケモンをバトルポケモンと入れ替える。",
        build: |_, v| {
            let active = Target::Active(YOU);
            let go = move_energies_and_switch(active, CardFilter::Any, Selection::All, v)?;
            let possible = Cond::And(vec![
                not(Cond::IsActive(Target::This)),
                at_least_one(Expr::Energies(active)),
            ]);
            Ok(once_a_turn(UseEffect::new(go).when(possible)))
        },
    },
    Whole {
        key: "自分の番に1回使える。自分のベンチポケモンを{n}匹選ぶ。\
              その後、選んでいない自分のベンチポケモン全員と、ついているすべてのカードを、トラッシュする。",
        build: |p, v| {
            let (kept, rest) = (v.fresh()?, v.fresh()?);
            let keep = p.n(0)?;
            let bench = PokemonGroup::Bench(YOU);
            let effect = Effect::seq([
                choose_pokemon(bench, PokemonFilter::Any, keep, kept),
                collect(Target::Bench(YOU), rest),
                Effect::Exclude {
                    cards: kept,
                    from: rest,
                },
                move_to(rest, Destination::Discard),
            ]);
            let many = compare(Expr::PokemonCount(Target::Bench(YOU)), Cmp::Gt, keep);
            Ok(once_a_turn(UseEffect::new(effect).when(many)))
        },
    },
    Whole {
        key: "自分の番に1回使える。自分の山札を上から1枚トラッシュし、そのカードが基本エネルギーなら、\
              自分のポケモンにつける。",
        build: |_, v| {
            let (top, energy) = (v.fresh()?, v.fresh()?);
            let attach = attach_to_one_of(energy, PokemonGroup::Field(YOU), PokemonFilter::Any, v)?;
            let effect = Effect::seq([
                mill(YOU, Expr::Const(1), top),
                Effect::CollectCards {
                    from: CardSource::Chosen(top),
                    filter: CardFilter::BasicEnergy,
                    store: energy,
                },
                Effect::when(at_least_one(Expr::Count(energy)), attach),
            ]);
            Ok(once_a_turn(
                UseEffect::new(effect).when(anything(own_deck())),
            ))
        },
    },
    Whole {
        key: "このポケモンが、バトル場で相手の{kind}からワザのダメージを受けたとき、\
              受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。",
        build: |p, _| {
            let attacker =
                Cond::Matches(Target::AttackUser, crate::phrase::usage::single_kind(p, 0)?);
            let back = place(Target::AttackUser, Expr::CountersReceived);
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::when(attacker, back),
            }))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたときと、\
              このポケモンがバトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              それぞれ1回使える。\
              相手のバトルポケモンについているエネルギーを{n}個選び、トラッシュする。",
        build: |p, v| {
            let mut discard = || {
                let energies = CardSource::Attached(Target::Active(OPPONENT));
                let one = units(p.n(0)?);
                move_chosen(energies, CardFilter::Any, one, Destination::Discard, v)
            };
            let (evolving, knocked_out) = (discard()?, discard()?);
            Ok(declared_and_triggered(
                Declared::new(DeclaredWhen::Evolved, evolving),
                Trigger {
                    when: KNOCKED_OUT_IN_ACTIVE,
                    effect: optional(YOU, knocked_out),
                },
            ))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、ポケモンチェックのたび、\
              相手のこんらんのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            let active = Target::Active(OPPONENT);
            let confused = SpecialCondition::Confused;
            let hurt = place(active, Expr::Const(p.n(0)?));
            Ok(triggered(Trigger {
                when: TriggerWhen::Checkup,
                effect: Effect::when(Cond::InCondition(active, Some(confused)), hurt),
            }))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、手札からこのポケモンにエネルギーをつけるたび、\
              このポケモンをねむりにする。",
        build: |_, _| {
            let sleep = Effect::apply_condition(Target::This, SpecialCondition::Asleep);
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                effect: Effect::when(Cond::IsActive(Target::This), sleep),
            }))
        },
    },
    Whole {
        key: "手札からこのポケモンにエネルギーをつけるたび、このポケモンの特殊状態を、すべて回復する。",
        build: |_, _| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                effect: Effect::RecoverConditions {
                    target: Target::This,
                },
            }))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、手札から自分のポケモンにエネルギーをつけるたび、\
              そのポケモンのHPを「{n}」回復する。",
        build: |p, _| {
            let heal = Effect::Heal {
                target: Target::EventPokemon,
                amount: Expr::Const(p.n(0)?),
            };
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::Field(Whose::Own)),
                effect: Effect::when(Cond::IsActive(Target::This), heal),
            }))
        },
    },
    // --- 残りの、1 枚ずつの文 ---
    Whole {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              コインを1回投げオモテなら、自分の手札をすべて山札にもどして切る。その後、山札を{n}枚引く。",
        build: |p, v| {
            let returned = v.fresh()?;
            let refresh = Effect::seq([
                Effect::CollectCards {
                    from: hand_of(YOU),
                    filter: CardFilter::Any,
                    store: returned,
                },
                return_and_shuffle(YOU, returned),
                draw(YOU, Expr::Const(p.n(0)?)),
            ]);
            let flip = when_heads(times(1), v.fresh()?, refresh);
            Ok(once_a_turn(UseEffect::new(Effect::seq([
                flip,
                Effect::EndTurn,
            ]))))
        },
    },
    Whole {
        key: "ポケモンチェックのたび、このポケモンのHPを「{n}」回復する。",
        build: |p, _| Ok(triggered(heal_this(TriggerWhen::Checkup, p.n(0)?))),
    },
    Whole {
        key: "手札からこのポケモンに{type}エネルギーをつけるたび、このポケモンのHPを「{n}」回復する。",
        build: |p, _| {
            let when = TriggerWhen::EnergyOfAttachedFromHand(p.params.energy_type(0)?);
            Ok(triggered(heal_this(when, p.n(0)?)))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手の山札を上から{n}枚見て、その中にあるグッズを、好きなだけトラッシュする。\
              残りのカードは山札にもどして切る。",
        build: |p, v| {
            let (looked, items) = (v.fresh()?, v.fresh()?);
            let item = CardFilter::Trainer(TrainerKind::Item);
            let from = CardSource::Looked(looked);
            let effect = Effect::seq([
                look_top(OPPONENT, p.n(0)?, looked),
                choose(from, item, Selection::AnyNumber, items),
                move_to(items, Destination::Discard),
                Effect::ShuffleDeck { player: OPPONENT },
            ]);
            Ok(declared(Declared::new(DeclaredWhen::Evolved, effect)))
        },
    },
    Whole {
        key: "自分の番に1回使える。自分の手札から{type}エネルギーと{type}エネルギーを\
              それぞれ1枚まで選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let to = (PokemonGroup::Field(YOU), PokemonFilter::Any);
            let mut attach = |index| {
                let chosen = v.fresh()?;
                let energy = CardFilter::EnergyOf(p.params.energy_type(index)?);
                let any = at_least_one(matching(hand_of(YOU), energy.clone()));
                let pick = choose(hand_of(YOU), energy, up_to(1), chosen);
                Ok::<_, BuildError>((any, attach_freely(pick, chosen, to, v)?))
            };
            let ((first, one), (second, other)) = (attach(0)?, attach(1)?);
            let both = UseEffect::new(Effect::seq([one, other]));
            Ok(once_a_turn(both.when(Cond::Or(vec![first, second]))))
        },
    },
    Whole {
        key: "このポケモンがきぜつしたとき、自分の山札にある「{card_name}」を{n}枚まで、ベンチに出す。\
              そして山札を切る。",
        build: |p, v| {
            let to = Destination::Bench;
            let search = Effect::search_deck(named(p, 0)?, up_to(p.n(0)?), to, v.fresh()?);
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::Any,
                },
                effect: search,
            }))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を1枚引く。\
              相手は、のぞむなら、山札を1枚引く。",
        build: |_, _| {
            let one = || Expr::Const(1);
            let effect = Effect::seq([draw(YOU, one()), optional(OPPONENT, draw(OPPONENT, one()))]);
            let active = Cond::IsActive(Target::This);
            Ok(once_a_turn(UseEffect::new(effect).when(active)))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // --- 2 つの効果から選ぶ ---
    Whole {
        key: "自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。\
              または、自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。",
        build: |p, v| Ok(rescue(same_kind(p)?, p.n(0)?, p.n(1)?, v)?.into()),
    },
    Whole {
        key: "このカードは、2つの効果から1つを選んで使う。\
              ◆自分の手札をすべて山札にもどして切る。その後、山札を{n}枚引く。\
              ◆自分のバトルポケモンをベンチポケモンと入れ替える。",
        build: |p, v| {
            let redraw = Effect::ShuffleHandIntoDeck { player: YOU }
                .and_then(draw(YOU, Expr::Const(p.n(0)?)));
            let cards = Cond::Or(vec![anything(hand_of(YOU)), anything(own_deck())]);
            let bench = Cond::has_pokemon(PokemonGroup::Bench(YOU), PokemonFilter::Any);
            let switch = Effect::switch_own_active(v.fresh()?);
            let usable = Cond::Or(vec![cards.clone(), bench.clone()]);
            Ok(UseEffect::new(either((cards, redraw), (bench, switch)))
                .when(usable)
                .into())
        },
    },
    Whole {
        key: "このカードは、2つの効果から1つを選んで使う。◆自分の山札を{n}枚引く。\
              ◆自分のトラッシュから「{card_name}」を{n}枚選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let taken = v.fresh()?;
            let from = own_discard();
            let filter = named(p, 0)?;
            let in_discard = at_least_one(matching(from, filter.clone()));
            let take = Effect::seq([
                choose(from, filter, exactly(p.n(1)?), taken),
                reveal_to(taken, Destination::Hand),
            ]);
            let deck = anything(own_deck());
            let usable = Cond::Or(vec![deck.clone(), in_discard.clone()]);
            let choice = either((deck, draw(YOU, Expr::Const(p.n(0)?))), (in_discard, take));
            Ok(UseEffect::new(choice).when(usable).into())
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚見て、もとにもどす。その後、2つの効果から1つを選んで使う。\
              ◆自分の手札をすべてトラッシュし、山札を{n}枚引く。\
              ◆自分の手札をすべてトラッシュし、山札を下から{n}枚引く。",
        build: |p, v| {
            let discard = discard_all(hand_of(YOU), CardFilter::Any, v.fresh()?);
            let from_bottom = Effect::DrawFromBottom {
                player: YOU,
                count: Expr::Const(p.n(2)?),
            };
            let choice = Effect::ChooseOne {
                chooser: YOU,
                options: vec![
                    Effect::seq([discard.clone(), draw(YOU, Expr::Const(p.n(1)?))]),
                    Effect::seq([discard, from_bottom]),
                ],
            };
            Ok(UseEffect::new(Effect::seq([peek(p.n(0)?, v)?, choice]))
                .when(anything(own_deck()))
                .into())
        },
    },
    // --- サイド ---
    // このカードもサイドになるので、もどしたサイドの枚数は変わらない。
    Whole {
        key: "ウラになっている自分のサイドのオモテをすべて見て、その中にあるカードを1枚、\
              この「{card_name}」と入れ替えて、手札に加える。\
              その後、この「{card_name}」と残りのサイドをすべてウラにして切り、サイドとして置く。",
        build: |p, v| {
            if p.params.card(0)? != p.params.card(1)? {
                return Err(BuildError::Unsupported("2 つのカードの名前が違う"));
            }
            let (seen, chosen, this) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let look = Effect::seq([
                Effect::LookAtPrizes {
                    player: YOU,
                    store: seen,
                },
                choose(
                    CardSource::Chosen(seen),
                    CardFilter::Any,
                    exactly(1),
                    chosen,
                ),
                Effect::CollectCards {
                    from: CardSource::Playing,
                    filter: CardFilter::Any,
                    store: this,
                },
                Effect::SwapPrize {
                    prize: chosen,
                    card: this,
                },
                Effect::ShufflePrizes { player: YOU },
            ]);
            let any = at_least_one(Expr::FaceDownPrizes(YOU));
            Ok(UseEffect::new(look).when(any).into())
        },
    },
    Whole {
        key: "ウラになっている自分のサイドのオモテをすべて見て、その中にある{kind}を1枚、\
              相手に見せて、この「{card_name}」と入れ替えて、手札に加えてよい。\
              見たサイドや入れ替えたカードはすべてウラにして切り、サイドとして置く。",
        build: |p, v| {
            let (seen, chosen, this) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let filter = CardFilter::PokemonWithTag(p.tag(0)?);
            let swap = Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Playing,
                    filter: CardFilter::Any,
                    store: this,
                },
                Effect::Reveal { cards: chosen },
                Effect::SwapPrize {
                    prize: chosen,
                    card: this,
                },
            ]);
            let look = Effect::seq([
                Effect::LookAtPrizes {
                    player: YOU,
                    store: seen,
                },
                choose(CardSource::Chosen(seen), filter, up_to(1), chosen),
                Effect::when(at_least_one(Expr::Count(chosen)), swap),
                Effect::ShufflePrizes { player: YOU },
            ]);
            let any = at_least_one(Expr::FaceDownPrizes(YOU));
            Ok(UseEffect::new(look).when(any).into())
        },
    },
    // --- 手札と山札 ---
    Whole {
        key: "おたがいのプレイヤーは、それぞれ自分の手札を数えたあと、すべて山札にもどして切る。\
              その後、おたがいのプレイヤーは、それぞれもどした枚数ぶん山札を引く。",
        build: |_, v| {
            let counted = [(YOU, v.fresh()?), (OPPONENT, v.fresh()?)];
            let count = counted.map(|(player, store)| Effect::SetNumber {
                value: hand(player),
                store,
            });
            let back = counted.map(|(player, _)| Effect::ShuffleHandIntoDeck { player });
            let redraw = counted.map(|(player, store)| draw(player, Expr::Count(store)));
            let returned = Effect::seq(count.into_iter().chain(back));
            Ok(returned.and_then(Effect::seq(redraw)).into())
        },
    },
    Whole {
        key: "このカードを使った番の終わりに、自分の手札が{n}枚になるように、山札を引く。",
        build: |p, _| {
            let missing = sub(Expr::Const(p.n(0)?), hand(YOU));
            Ok(at_end_of_this_turn(draw(YOU, missing)).into())
        },
    },
    Whole {
        key: "自分の山札を{n}枚引く。このカードを使った番の終わりに、自分の手札が{n}枚以上あるなら、\
              その手札が{n}枚になるように、山札にもどして切る。",
        build: |p, v| {
            let store = v.fresh()?;
            let left = p.n(2)?;
            if p.n(1)? != left + 1 {
                return Err(BuildError::Unsupported("手札の枚数が合わない"));
            }
            let extra = Selection::Exactly(sub(hand(YOU), Expr::Const(left)));
            let back = Effect::seq([
                choose(hand_of(YOU), CardFilter::Any, extra, store),
                return_and_shuffle(YOU, store),
            ]);
            let many = compare(hand(YOU), Cmp::Gt, left);
            Ok(Effect::seq([
                draw(YOU, Expr::Const(p.n(0)?)),
                at_end_of_this_turn(Effect::when(many, back)),
            ])
            .into())
        },
    },
    Whole {
        key: "自分の手札を{n}枚、山札にもどして切る。その後、自分の山札を{n}枚引く。\
              （自分の手札をもどせないなら、このカードは使えない。）",
        build: |p, v| {
            let count = p.n(0)?;
            let back = put_from_hand(count, Destination::DeckTop, v)?;
            Ok(
                UseEffect::new(back.and_then(draw(YOU, Expr::Const(p.n(1)?))))
                    .when(compare(hand(YOU), Cmp::Ge, count))
                    .into(),
            )
        },
    },
    Whole {
        key: "自分の手札を{n}枚、ロストゾーンに置く。その後、自分の山札を{n}枚引く。\
              （自分の手札を{n}枚、ロストゾーンに置けないなら、このカードは使えない。）",
        build: |p, v| {
            let count = p.n(0)?;
            if p.n(2)? != count {
                return Err(BuildError::Unsupported("置く枚数が違う"));
            }
            let lose = put_from_hand(count, Destination::LostZone, v)?;
            Ok(
                UseEffect::new(lose.and_then(draw(YOU, Expr::Const(p.n(1)?))))
                    .when(compare(hand(YOU), Cmp::Ge, count))
                    .into(),
            )
        },
    },
    // 使っているこのカードは、まだトラッシュに無い。
    Whole {
        key: "自分の山札を{n}枚引く。\
              自分のトラッシュに「{card_name}」（このカードをのぞく）があるなら、その枚数×{n}枚ぶん、\
              さらに山札を引く。",
        build: |p, _| {
            let same = matching(own_discard(), named(p, 0)?);
            Ok(Effect::seq([
                draw(YOU, Expr::Const(p.n(0)?)),
                draw(YOU, mul(same, p.n(1)?)),
            ])
            .into())
        },
    },
    Whole {
        key: "自分の山札から{cards}を1枚選び、相手に見せて、手札に加える。そして山札を切る。\
              後攻プレイヤーの最初の番なら、手札に加えられる{cards}の枚数は{n}枚までになる。",
        build: |p, v| {
            let filter = same_kind(p)?;
            let (one, more) = (v.fresh()?, v.fresh()?);
            let to = Destination::Hand;
            let several = Effect::search_deck_revealed(filter.clone(), up_to(p.n(0)?), to, more);
            let single = Effect::search_deck_revealed(filter, exactly(1), to, one);
            let search = if_else(Cond::SecondPlayersFirstTurn, several, single);
            Ok(UseEffect::new(search).when(anything(own_deck())).into())
        },
    },
    Whole {
        key: "自分または相手の山札を上から{n}枚見て、その中から好きなカードを1枚選ぶ。\
              残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。",
        build: |p, v| {
            let count = p.n(0)?;
            let (own, others) = (stack_one(YOU, count, v)?, stack_one(OPPONENT, count, v)?);
            let (mine, theirs) = (anything(own_deck()), anything(deck_of(OPPONENT)));
            let usable = Cond::Or(vec![mine.clone(), theirs.clone()]);
            Ok(UseEffect::new(either((mine, own), (theirs, others)))
                .when(usable)
                .into())
        },
    },
    Whole {
        key: "相手の山札を上から{n}枚見て、その中から好きなカードを1枚選ぶ。\
              残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。",
        build: |p, v| {
            Ok(UseEffect::new(stack_one(OPPONENT, p.n(0)?, v)?)
                .when(anything(deck_of(OPPONENT)))
                .into())
        },
    },
    // トラッシュは相手から行う。
    Whole {
        key: "おたがいのプレイヤーは、それぞれ自分の手札を、{n}枚トラッシュする。\
              （トラッシュは相手から行う。手札がないプレイヤーはトラッシュしない。）",
        build: |p, v| {
            let count = p.n(0)?;
            let (theirs, own) = (
                discard_own_hand(OPPONENT, count, v)?,
                discard_own_hand(YOU, count, v)?,
            );
            let any = Cond::Or(vec![anything(hand_of(OPPONENT)), anything(hand_of(YOU))]);
            Ok(UseEffect::new(Effect::seq([theirs, own])).when(any).into())
        },
    },
    // --- 場のポケモン ---
    Whole {
        key: "自分のポケモン1匹のHPを、すべて回復する。\
              その後、回復したポケモンについているエネルギーを、すべてトラッシュする。",
        build: |_, v| {
            let (chosen, energies) = (v.fresh()?, v.fresh()?);
            let target = Target::Chosen(chosen);
            let field = PokemonGroup::Field(YOU);
            let discard = discard_all(CardSource::Attached(target), CardFilter::Any, energies);
            Ok(UseEffect::new(Effect::seq([
                choose_pokemon(field, PokemonFilter::Damaged, 1, chosen),
                heal_all(target).and_then(discard),
            ]))
            .into())
        },
    },
    // 回復するポケモンは、コインを投げる前に選ぶ。
    Whole {
        key: "自分のポケモンを1匹選ぶ。コインを{n}回投げ、オモテの数×{n}ダメージぶん、\
              そのポケモンのHPを回復する。",
        build: |p, v| {
            let (chosen, coins) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            Ok(UseEffect::new(Effect::seq([
                choose_pokemon(field, PokemonFilter::Damaged, 1, chosen),
                Effect::FlipCoins {
                    player: YOU,
                    flips: times(p.n(0)?),
                    store: coins,
                },
                Effect::Heal {
                    target: Target::Chosen(chosen),
                    amount: mul(Expr::Heads(coins), p.n(1)?),
                },
            ]))
            .into())
        },
    },
    Whole {
        key: "ダメカンがのっていない自分のベンチポケモンを{n}匹まで選び、\
              選んだポケモンと、ついているすべてのカードを、トラッシュする。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let unhurt = PokemonFilter::WithDamageCounters(0);
            let bench = PokemonGroup::Bench(YOU);
            Ok(UseEffect::new(Effect::seq([
                pick(bench, unhurt, up_to(p.n(0)?), chosen),
                move_to(chosen, Destination::Discard),
            ]))
            .when(Cond::has_pokemon(bench, unhurt))
            .into())
        },
    },
    Whole {
        key: "自分のトラッシュにある{type}タイプのたねポケモン1枚を、自分の場のポケモン1匹と入れ替える\
              （ついているカード・ダメカン・特殊状態・かかっている効果などは、すべて引きつぐ）。\
              入れ替えたポケモンはトラッシュする。",
        build: |p, v| {
            let (card, pokemon) = (v.fresh()?, v.fresh()?);
            let typed = CardFilter::PokemonOfType(p.params.energy_type(0)?);
            let basic = CardFilter::BasicPokemon.and(typed);
            let any = at_least_one(matching(own_discard(), basic.clone()));
            let field = PokemonGroup::Field(YOU);
            Ok(UseEffect::new(Effect::seq([
                choose_pokemon(field, PokemonFilter::Any, 1, pokemon),
                replace_from_discard(basic, card, Target::Chosen(pokemon)),
            ]))
            .when(any)
            .into())
        },
    },
    Whole {
        key: "このカードは、自分のバトル場に{type}または{type}ポケモンがいなければ使えない。\
              相手は相手自身のベンチポケモンが{n}匹になるまで、ポケモンとついているすべてのカードを、\
              山札にもどして切る。",
        build: |p, v| {
            let returned = v.fresh()?;
            let left = p.n(0)?;
            let either_type = traits(PokemonTraits {
                energy_type: Some(p.params.energy_type(0)?),
                or_type: Some(p.params.energy_type(1)?),
                ..PokemonTraits::default()
            });
            let bench = Expr::PokemonCount(Target::Bench(OPPONENT));
            let usable = Cond::And(vec![
                Cond::Matches(Target::Active(YOU), either_type),
                compare(bench, Cmp::Gt, left),
            ]);
            Ok(UseEffect::new(Effect::seq([
                choose_until(OPPONENT, left, returned),
                return_and_shuffle(OPPONENT, returned),
            ]))
            .when(usable)
            .into())
        },
    },
    Whole {
        key: "おたがいの山札を上から{n}枚ずつトラッシュする。\
              追加で、このカードを使うときに、自分の手札を{n}枚トラッシュしてよい。\
              その場合、おたがいのプレイヤーは、それぞれ自分のベンチポケモンが{n}匹になるまで\
              ポケモンをトラッシュする。（トラッシュは相手から行う。）",
        build: |p, v| {
            let (cost, left) = (v.fresh()?, p.n(2)?);
            let many = |player| {
                let bench = Expr::PokemonCount(Target::Bench(player));
                compare(bench, Cmp::Gt, left)
            };
            let mut shrink = Vec::new();
            for player in [OPPONENT, YOU] {
                let chosen = v.fresh()?;
                shrink.push(Effect::when(
                    many(player),
                    Effect::seq([
                        choose_until(player, left, chosen),
                        move_to(chosen, Destination::Discard),
                    ]),
                ));
            }
            let mut steps = vec![extra_cost(
                p.n(1)?,
                Cond::Or(vec![many(OPPONENT), many(YOU)]),
                cost,
            )];
            for player in [YOU, OPPONENT] {
                steps.push(mill(player, Expr::Const(p.n(0)?), v.fresh()?));
            }
            steps.push(Effect::when(paid(cost), Effect::seq(shrink)));
            Ok(Effect::seq(steps).into())
        },
    },
    // --- 場のカード ---
    Whole {
        key: "相手の場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」と\
              場に出ている「スタジアム」の中から1枚、ロストゾーンに置く。",
        build: |_, v| Ok(remove_from_play(Destination::LostZone, v)?.into()),
    },
    // --- エネルギー ---
    Whole {
        key: "自分の山札を上から{n}枚トラッシュし、その中にある基本エネルギーをすべて、\
              自分のベンチの{type}ポケモン1匹につける。",
        build: |p, v| {
            let (discarded, energies) = (v.fresh()?, v.fresh()?);
            let bench = PokemonGroup::Bench(YOU);
            let typed = PokemonFilter::OfType(p.params.energy_type(0)?);
            let attach = attach_to_one_of(energies, bench, typed, v)?;
            Ok(UseEffect::new(Effect::seq([
                mill(YOU, Expr::Const(p.n(0)?), discarded),
                Effect::CollectCards {
                    from: CardSource::Chosen(discarded),
                    filter: CardFilter::BasicEnergy,
                    store: energies,
                },
                Effect::when(
                    Cond::And(vec![
                        at_least_one(Expr::Count(energies)),
                        Cond::has_pokemon(bench, typed),
                    ]),
                    attach,
                ),
            ]))
            .when(anything(own_deck()))
            .into())
        },
    },
    // 3 種類とも手札に無ければ使えない。
    Whole {
        key: "このカードは、自分の手札にある「{card_name}」「{card_name}」「{card_name}」を\
              1枚ずつトラッシュしなければ使えない。\
              自分の山札を上から{n}枚見て、その中にあるエネルギーを好きなだけ、\
              自分のポケモンに好きなようにつける。残りのカードは、山札にもどして切る。",
        build: |p, v| {
            let (mut needed, mut costs) = (vec![anything(own_deck())], Vec::new());
            for index in 0..3 {
                let card = named(p, index)?;
                needed.push(at_least_one(matching(hand_of(YOU), card.clone())));
                costs.push(move_chosen(
                    hand_of(YOU),
                    card,
                    all_of(1),
                    Destination::Discard,
                    v,
                )?);
            }
            let (looked, energies) = (v.fresh()?, v.fresh()?);
            let from = CardSource::Looked(looked);
            let take = choose(from, any_energy(), Selection::AnyNumber, energies);
            let own = (PokemonGroup::Field(YOU), PokemonFilter::Any);
            costs.push(look_top(YOU, p.n(0)?, looked));
            costs.push(shuffled(attach_freely(take, energies, own, v)?));
            Ok(UseEffect::new(Effect::seq(costs))
                .when(Cond::And(needed))
                .into())
        },
    },
    // --- ポケモンのどうぐ ---
    Whole {
        key: "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けて\
              きぜつしたとき、そのポケモンについている基本エネルギーを{n}枚まで、\
              自分のベンチポケモン1匹につけ替える。",
        build: |p, v| {
            let energies = v.fresh()?;
            let bench = PokemonGroup::Bench(YOU);
            let attach = attach_to_one_of(energies, bench, PokemonFilter::Any, v)?;
            let from = CardSource::Attached(Target::This);
            let moved = Effect::seq([
                choose(from, CardFilter::BasicEnergy, up_to(p.n(0)?), energies),
                Effect::when(at_least_one(Expr::Count(energies)), attach),
            ]);
            Ok(TrainerText::Triggers(vec![Trigger {
                when: KNOCKED_OUT_IN_ACTIVE,
                effect: Effect::when(Cond::has_pokemon(bench, PokemonFilter::Any), moved),
            }]))
        },
    },
    // 新しい文と、読み方だけが違う。
    Whole {
        key: "自分のバトルポケモンが、相手のワザのダメージを受けてきぜつするたび、\
              そのポケモンについていた基本エネルギーを1枚、このカードをつけているポケモンにつけ替えてよい。",
        build: |_, v| {
            let active = TriggerPokemon::Active(Whose::Own);
            Ok(inherit_energy(active, CardFilter::BasicEnergy, v)?.into())
        },
    },
    // --- 残りの、1 枚ずつの文 ---
    Whole {
        key: "このカードは、相手のサイドの残り枚数が、{n}枚または{n}枚でなければ使えない。\
              自分の山札にある基本エネルギーを{n}枚まで、自分の{kind}{n}匹につける。そして山札を切る。",
        build: |p, v| {
            only_one(p.n(3)?)?;
            let left = |n| compare(Expr::PrizesRemaining(OPPONENT), Cmp::Eq, n);
            let field = PokemonGroup::Field(YOU);
            let kind = PokemonFilter::WithTag(p.tag(0)?);
            let energies = v.fresh()?;
            let pick = choose(
                own_deck(),
                CardFilter::BasicEnergy,
                up_to(p.n(2)?),
                energies,
            );
            let attach = attach_to_one_of(energies, field, kind, v)?;
            let possible = Cond::And(vec![
                Cond::Or(vec![left(p.n(0)?), left(p.n(1)?)]),
                Cond::has_pokemon(field, kind),
                anything(own_deck()),
            ]);
            let effect = shuffled(Effect::seq([pick, attach]));
            Ok(UseEffect::new(effect).when(possible).into())
        },
    },
    Whole {
        key: "このカードは、自分の手札にある{type}エネルギーを{n}枚トラッシュしなければ使えない。\
              自分のトラッシュにあるトレーナーズを1枚、相手に見せてから、山札にもどして切る。",
        build: |p, v| {
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let count = p.n(0)?;
            let trainers = matching(own_discard(), CardFilter::AnyTrainer);
            let possible = Cond::And(vec![
                compare(matching(hand_of(YOU), energy.clone()), Cmp::Ge, count),
                at_least_one(trainers),
            ]);
            let to = Destination::Discard;
            let pay = move_chosen(hand_of(YOU), energy, all_of(count), to, v)?;
            let returned = v.fresh()?;
            let effect = Effect::seq([
                pay,
                choose(own_discard(), CardFilter::AnyTrainer, exactly(1), returned),
                Effect::Reveal { cards: returned },
                return_and_shuffle(YOU, returned),
            ]);
            Ok(UseEffect::new(effect).when(possible).into())
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚見る。そのカードを好きな順番に入れ替えて、山札の上にもどす。\
              または、そのカードを山札にもどして切る。",
        build: |p, v| {
            let arrange = rearrange(YOU, p.n(0)?, v)?;
            let seen = v.fresh()?;
            let choice = Effect::ChooseOne {
                chooser: YOU,
                options: vec![arrange, Effect::ShuffleDeck { player: YOU }],
            };
            let effect = Effect::seq([look_top(YOU, p.n(0)?, seen), choice]);
            Ok(UseEffect::new(effect).when(anything(own_deck())).into())
        },
    },
];
