//! ソード＆シールド期の残りのカードの、効果文の全体の型（[`super`]、#289）。

use ptcg_cards::parts::{
    AttackText, TrainerText, activated_when, also_damage, also_damage_by, before_damage,
    bonus_damage, damage_weakness, declared, declared_and_triggered, effects, ignoring_effects,
    minus_damage, passives, stadium_use, times_damage, triggered, unprinted, usable_when,
};
use ptcg_cards::{owner_id, skill_name_id};
use ptcg_engine::{
    Ability, AbilityLimit, CardFilter, CardId, CardSource, CardTag, CardZone, Cmp, Cond,
    ContinuousEffect, DamageCondition, DamageSpec, Declared, DeclaredWhen, Destination, Duration,
    Effect, EnergyFilter, EnergyType, EvolveTiming, Expr, FieldFilter, FieldState, Flips,
    HandCondition, Hp, KnockOutCondition, Passive, PassiveCondition, PlayerSpec, PokemonFilter,
    PokemonGroup, PokemonTraits, Position, Recipients, Selection, Skill, SpecialCondition, Stage,
    SwitchReceiver, TagFilter, Target, TrainerKind, Trigger, TriggerPokemon, TriggerWhen, UseCost,
    UseEffect, Var, WeaknessRule, Whose,
};

use super::Whole;
use super::decks::{place, small};
use super::pool_attacks::{attach, choose, when_heads};
use crate::phrase::field::{own_discard, place_until};
use crate::phrase::passive::at;
use crate::phrase::usage::{draw, heal_all};
use crate::phrase::{
    Bound, BuildError, Vars, all_cards, at_least_one, choose_pokemon, discard_all,
    evolve_own_field, exactly, hand, hand_of, indicator, look_at_hand, move_chosen, mul, not,
    own_deck, return_and_shuffle, shuffled, units, up_to,
};
use crate::slot::{any_energy, name_part, special_energy, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;
/// このポケモンについているエネルギー。
const THIS_ENERGIES: CardSource = CardSource::Attached(Target::This);
/// 相手のポケモンからのワザのダメージできぜつした。
const BY_OPPONENTS_ATTACK: KnockOutCondition =
    KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon);

/// すべてのタイプ。
const TYPES: [EnergyType; 11] = [
    EnergyType::Grass,
    EnergyType::Fire,
    EnergyType::Water,
    EnergyType::Lightning,
    EnergyType::Psychic,
    EnergyType::Fighting,
    EnergyType::Darkness,
    EnergyType::Metal,
    EnergyType::Dragon,
    EnergyType::Fairy,
    EnergyType::Colorless,
];

fn own() -> FieldFilter {
    FieldFilter::new(Whose::Own, Position::Any)
}

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

fn optional(chooser: PlayerSpec, effect: Effect) -> Effect {
    Effect::Optional {
        chooser,
        effect: Box::new(effect),
    }
}

fn if_else(cond: Cond, then: Effect, otherwise: Effect) -> Effect {
    Effect::If {
        cond,
        then: Box::new(then),
        otherwise: Some(Box::new(otherwise)),
    }
}

fn move_to(cards: Var, to: Destination) -> Effect {
    Effect::MoveCards { cards, to }
}

fn reveal_to(cards: Var, to: Destination) -> Effect {
    Effect::MoveCardsRevealed { cards, to }
}

fn collect(target: Target, store: Var) -> Effect {
    Effect::CollectPokemon { target, store }
}

fn flip(flips: Flips, store: Var) -> Effect {
    Effect::FlipCoins {
        player: YOU,
        flips,
        store,
    }
}

fn times(n: u16) -> Flips {
    Flips::Times(Expr::Const(n))
}

fn matching(from: CardSource, filter: CardFilter) -> Expr {
    Expr::CardsMatching { from, filter }
}

/// 選べるカードの枚数。
fn selectable(from: CardSource, filter: CardFilter) -> Expr {
    Expr::SelectableCards { from, filter }
}

fn sub(a: Expr, b: Expr) -> Expr {
    Expr::Sub(Box::new(a), Box::new(b))
}

fn least(a: Expr, b: Expr) -> Expr {
    Expr::Min(Box::new(a), Box::new(b))
}

fn compare(count: Expr, cmp: Cmp, n: u16) -> Cond {
    Cond::Compare(count, cmp, Expr::Const(n))
}

fn heal(target: Target, amount: u16) -> Effect {
    Effect::Heal {
        target,
        amount: Expr::Const(amount),
    }
}

fn pick(from: PokemonGroup, filter: PokemonFilter, selection: Selection, store: Var) -> Effect {
    Effect::ChoosePokemon {
        chooser: YOU,
        from,
        filter,
        selection,
        store,
    }
}

fn look_top(player: PlayerSpec, count: u16, store: Var) -> Effect {
    Effect::LookAtDeckTop {
        player,
        count: Expr::Const(count),
        store,
    }
}

/// 山札を上から見て、全員に見せる。
fn show_top(player: PlayerSpec, count: u16, store: Var) -> Effect {
    Effect::seq([
        look_top(player, count, store),
        Effect::Reveal { cards: store },
    ])
}

fn mill(player: PlayerSpec, count: Expr, store: Var) -> Effect {
    Effect::DiscardDeckTop {
        player,
        count,
        store,
    }
}

fn lasting(target: Target, effect: ContinuousEffect, duration: Duration) -> Effect {
    Effect::ApplyContinuous {
        target,
        effect,
        duration,
    }
}

/// 次の相手の番、このポケモンはワザのダメージや効果を受けない。
fn immune_next_turn() -> Effect {
    let always = DamageCondition::Always;
    let next = Duration::OpponentsNextTurn;
    Effect::seq([
        lasting(Target::This, ContinuousEffect::NoAttackDamage(always), next),
        lasting(
            Target::This,
            ContinuousEffect::NoAttackEffects(always),
            next,
        ),
    ])
}

/// このワザを受けたポケモンに、`duration` の間働くリスナーをかける。
fn listen(when: TriggerWhen, effect: Effect, duration: Duration) -> AttackText {
    effects(Effect::Listen {
        target: Target::Active(OPPONENT),
        trigger: Box::new(Trigger { when, effect }),
        duration,
    })
}

/// 次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、`effect` を行う。
fn when_attached_next_turn(effect: Effect) -> AttackText {
    let when = TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This);
    listen(when, effect, Duration::OpponentsNextTurn)
}

/// 相手のポケモン 1 匹を選び、`amount` のダメージを与える。
fn snipe(amount: Expr, v: &mut Vars) -> Result<AttackText, BuildError> {
    let chosen = v.fresh()?;
    let choose = choose_pokemon(PokemonGroup::Field(OPPONENT), PokemonFilter::Any, 1, chosen);
    Ok(before_damage(choose)
        .and(also_damage_by(Target::Chosen(chosen), amount))
        .and(unprinted()))
}

fn named(p: &Bound, index: usize) -> Result<CardFilter, BuildError> {
    Ok(CardFilter::SameName(p.params.card(index)?))
}

fn is_named(p: &Bound, index: usize) -> Result<PokemonFilter, BuildError> {
    Ok(PokemonFilter::SameName(p.params.card(index)?))
}

/// 自分の `group` に、`names` 番目の「」の名前のポケモンがすべている。
fn all_here(
    p: &Bound,
    group: PokemonGroup,
    names: std::ops::Range<usize>,
) -> Result<Cond, BuildError> {
    let here = names.map(|index| Ok(Cond::has_pokemon(group, is_named(p, index)?)));
    Ok(Cond::And(here.collect::<Result<_, BuildError>>()?))
}

fn bonus_when(cond: &Cond, amount: u16) -> AttackText {
    bonus_damage(mul(indicator(cond), amount))
}

/// `chosen` のエネルギーを、`to` の `among` に好きなようにつける。
fn attach_freely(
    choose: Effect,
    chosen: Var,
    (to, among): (PokemonGroup, PokemonFilter),
    v: &mut Vars,
) -> Result<Effect, BuildError> {
    let (one, pokemon) = (v.fresh()?, v.fresh()?);
    Ok(Effect::when(
        Cond::has_pokemon(to, among),
        Effect::seq([
            choose,
            Effect::attach_freely_among(chosen, to, among, one, pokemon),
        ]),
    ))
}

/// 「追加で、〜トラッシュしてよい」。手札を `count` 枚選んでトラッシュする。選ばなければ `store` は空。
fn extra_cost(count: u16, possible: Cond, store: Var) -> Effect {
    let enough = compare(hand(YOU), Cmp::Ge, count);
    let possible = Cond::And(vec![enough, possible]);
    Effect::when(possible, optional(YOU, pay_from_hand(count, store)))
}

/// 自分の手札を `count` 枚選んでトラッシュする。
fn pay_from_hand(count: u16, store: Var) -> Effect {
    Effect::seq([
        choose(hand_of(YOU), CardFilter::Any, exactly(count), store),
        move_to(store, Destination::Discard),
    ])
}

fn paid(store: Var) -> Cond {
    at_least_one(Expr::Count(store))
}

/// 自分の山札から、`kinds` のカードをそれぞれの数だけ選び、相手に見せて手札に加える。切るのは呼ぶ側。
fn take_from_deck(kinds: Vec<(CardFilter, Selection)>, v: &mut Vars) -> Result<Effect, BuildError> {
    let (mut choices, mut moves) = (Vec::new(), Vec::new());
    for (filter, selection) in kinds {
        let store = v.fresh()?;
        choices.push(choose(own_deck(), filter, selection, store));
        moves.push(reveal_to(store, Destination::Hand));
    }
    Ok(Effect::seq(choices.into_iter().chain(moves)))
}

fn basic_v() -> CardFilter {
    CardFilter::BasicPokemon
        .and(CardFilter::PokemonWithTag(CardTag::V))
        .and(CardFilter::CanBeBenched)
}

/// 自分のトラッシュから `card` を選び、`target` と入れ替える。
fn replace_from_discard(filter: CardFilter, card: Var, target: Target) -> Effect {
    Effect::seq([
        choose(own_discard(), filter, exactly(1), card),
        Effect::ReplaceCard {
            card,
            pokemon: target,
        },
    ])
}

/// `pokemon` と、ついているすべてのカードを、`to` に動かす。
fn send_away(target: Target, to: Destination, v: &mut Vars) -> Result<Effect, BuildError> {
    let pokemon = v.fresh()?;
    Ok(Effect::seq([
        collect(target, pokemon),
        move_to(pokemon, to),
    ]))
}

/// 相手の手札を見て、その中から `filter` のカードをオモテの数ぶん選び、`to` に動かす。
fn take_opponents_hand(
    flips: u16,
    filter: CardFilter,
    to: Destination,
    v: &mut Vars,
) -> Result<AttackText, BuildError> {
    let (coins, seen) = (v.fresh()?, v.fresh()?);
    let count = Selection::Exactly(Expr::Heads(coins));
    let take = move_chosen(hand_of(OPPONENT), filter, count, to, v)?;
    let look = Effect::seq([look_at_hand(seen), take]);
    Ok(effects(when_heads(times(flips), coins, look)))
}

/// 名前に `parts` のどれかがつくポケモンがつけているあいだ、つけているポケモンが `given` を受ける。
fn name_holders(
    parts: &[&'static str],
    given: &[ContinuousEffect],
) -> Result<TrainerText, BuildError> {
    let mut list = Vec::new();
    for part in parts {
        let holder = PassiveCondition::Holder(own().name_contains(name_part(part)?));
        list.extend(given.iter().map(|&effect| this(effect).only_while(holder)));
    }
    Ok(TrainerText::Passives(list))
}

/// おたがいの番の終わりに、つけているポケモンが `needed` を満たすなら、`effect` を行い、このカードをトラッシュする。
fn at_end_of_turn(needed: Cond, effect: Effect, v: &mut Vars) -> Result<TrainerText, BuildError> {
    let discard = discard_all(CardSource::ThisCard, CardFilter::Any, v.fresh()?);
    Ok(TrainerText::Triggers(vec![Trigger {
        when: TriggerWhen::EndOfTurn(Whose::Both),
        effect: Effect::when(needed, effect.and_then(discard)),
    }]))
}

fn once_a_turn(usage: UseEffect) -> Ability {
    activated_when(AbilityLimit::OncePerTurn, usage)
}

/// 宣言して使う、進化させたときの特性。
fn on_evolving(effect: Effect) -> Ability {
    declared(Declared::new(DeclaredWhen::Evolved, effect))
}

/// 相手の手札から、オモテを見ないで選び、`to` に動かす。どのカードかは、動かすときに全員が知る。
fn take_unseen(count: u16, to: Destination, v: &mut Vars) -> Result<Effect, BuildError> {
    let taken = v.fresh()?;
    Ok(Effect::seq([
        Effect::PickUnseen {
            player: OPPONENT,
            count: Expr::Const(count),
            store: taken,
        },
        reveal_to(taken, to),
    ]))
}

/// 相手のベンチポケモンを 1 匹選び、バトルポケモンと入れ替える。
fn call_up(v: &mut Vars) -> Result<Effect, BuildError> {
    let chosen = v.fresh()?;
    Ok(Effect::seq([
        choose_pokemon(PokemonGroup::Bench(OPPONENT), PokemonFilter::Any, 1, chosen),
        Effect::Switch {
            player: OPPONENT,
            with: chosen,
            receiver: SwitchReceiver::Benched,
        },
    ]))
}

/// 自分のバトルポケモンをベンチポケモンと入れ替え、ベンチに入れ替えたポケモンを `store` に入れる。
fn switch_and_remember(store: Var, v: &mut Vars) -> Result<Effect, BuildError> {
    Ok(Effect::seq([
        collect(Target::Active(YOU), store),
        Effect::switch_own_active(v.fresh()?),
    ]))
}

/// このカードを使ったあと、トラッシュせずに `to` に動かす。
fn keep_playing(to: Destination, v: &mut Vars) -> Result<Effect, BuildError> {
    let playing = v.fresh()?;
    Ok(Effect::seq([
        Effect::CollectCards {
            from: CardSource::Playing,
            filter: CardFilter::Any,
            store: playing,
        },
        move_to(playing, to),
    ]))
}

/// 選んだポケモンから進化するカードを、自分の山札から 1 枚ずつ選び、それぞれにのせて進化させる。
fn evolve_each(pokemon: Var, timing: EvolveTiming, v: &mut Vars) -> Result<Effect, BuildError> {
    let (each, card) = (v.fresh()?, v.fresh()?);
    let next = CardFilter::EvolvesFrom(Target::Chosen(each), timing);
    Ok(Effect::ForEachPokemon {
        pokemon,
        each,
        body: Box::new(Effect::seq([
            choose(own_deck(), next, exactly(1), card),
            Effect::Evolve {
                card,
                pokemon: each,
            },
        ])),
    })
}

/// `card` の名前のポケモンが受ける、自分のバトル場でのダメージ。
fn named_in_active(card: CardId) -> TriggerWhen {
    TriggerWhen::OwnNamedDamagedInActiveByOpponent([card, card])
}

fn discard_of(player: PlayerSpec) -> CardSource {
    CardSource::Zone {
        player,
        zone: CardZone::Discard,
    }
}

/// `options` の特殊状態から 1 つを選び、相手のバトルポケモンをその状態にする。
fn one_condition(options: &[SpecialCondition]) -> Effect {
    let apply = |&condition| Effect::apply_condition(Target::Active(OPPONENT), condition);
    Effect::ChooseOne {
        chooser: YOU,
        options: options.iter().map(apply).collect(),
    }
}

/// 行える（条件を満たす）ほうを行う。両方行えるなら、自分が選ぶ。
fn either((first, one): (Cond, Effect), (second, other): (Cond, Effect)) -> Effect {
    let choice = Effect::ChooseOne {
        chooser: YOU,
        options: vec![one.clone(), other.clone()],
    };
    if_else(
        Cond::And(vec![first.clone(), second.clone()]),
        choice,
        if_else(first, one, Effect::when(second, other)),
    )
}

/// 自分の場のポケモンについている「」のカードの枚数。
fn attached_on_field(p: &Bound) -> Result<Expr, BuildError> {
    let from = CardSource::Attached(Target::Field(YOU));
    Ok(matching(from, named(p, 0)?))
}

fn discard_stadium(v: &mut Vars) -> Result<Effect, BuildError> {
    let from = CardSource::StadiumOf(OPPONENT);
    Ok(discard_all(from, CardFilter::Any, v.fresh()?))
}

/// 相手のバトルポケモンをどくにする。`counters` は、のせるダメカンの数。
fn poison(counters: Option<u8>) -> Effect {
    Effect::ApplyCondition {
        target: Target::Active(OPPONENT),
        condition: SpecialCondition::Poisoned,
        counters,
    }
}

fn survive_full_hp() -> ContinuousEffect {
    ContinuousEffect::SurviveAttack {
        full_hp: true,
        when: DamageCondition::Always,
    }
}

/// `player` の場に、ポケモンが 2 匹以上いる。
fn two_on(player: PlayerSpec) -> Cond {
    compare(Expr::PokemonCount(Target::Field(player)), Cmp::Ge, 2)
}

/// `from` のポケモンから、ダメカンを 1 から `most` 個まで、自分が選んだ数だけ取り除く。取り除いた数の変数と効果。
fn remove_up_to(from: Var, most: u16, v: &mut Vars) -> Result<(Var, Effect), BuildError> {
    let removed = v.fresh()?;
    let remove = |count| Effect::RemoveDamageCounters {
        target: Target::Chosen(from),
        count: Expr::Const(count),
        store: removed,
    };
    // のっている数より多い数は選ばせない
    let mut amounts = remove(1);
    for most in 2..=most {
        let counters = Expr::DamageCounters(Target::Chosen(from));
        let choice = Effect::ChooseOne {
            chooser: YOU,
            options: (1..=most).map(remove).collect(),
        };
        amounts = if_else(compare(counters, Cmp::Ge, most), choice, amounts);
    }
    Ok((removed, amounts))
}

/// `field` のポケモンについている基本エネルギーが、1 枚で複数個ぶんとして働く。
fn double_energies(p: &Bound, field: FieldFilter) -> Result<Ability, BuildError> {
    let energy_type = p.params.energy_type(0)?;
    if p.params.energy_type(1)? != energy_type {
        return Err(BuildError::Unsupported("2 つのタイプが違う"));
    }
    let units = ContinuousEffect::BasicEnergyUnits {
        energy_type,
        units: small(p.n(0)?)?,
    };
    let more = Passive::new(Recipients::Field(field), units);
    Ok(passives(vec![more.once()]))
}

/// `holder` のポケモンがつけているあいだ、つけているポケモンが `given` を受ける。
fn held_by(holder: FieldFilter, given: &[ContinuousEffect]) -> TrainerText {
    let while_held = |&effect| this(effect).only_while(PassiveCondition::Holder(holder));
    TrainerText::Passives(given.iter().map(while_held).collect())
}

/// 同じ名前のカードを何枚か同時に使い、効果は 1 回だけ働く。
fn together(p: &Bound, effect: Effect) -> Result<TrainerText, BuildError> {
    if p.n(0)? != p.n(1)? {
        return Err(BuildError::Unsupported("使う枚数が違う"));
    }
    let usage = UseEffect::new(effect).played_together(small(p.n(0)?)?);
    Ok(usage.into())
}

/// 自分の山札から `always` を選ぶ。使うときに手札を `cost` 枚トラッシュしていれば、`more` も選ぶ。
fn search_with_extra_cost(
    always: (CardFilter, Selection),
    cost: u16,
    more: Vec<(CardFilter, Selection)>,
    v: &mut Vars,
) -> Result<TrainerText, BuildError> {
    let store = v.fresh()?;
    let deck = at_least_one(all_cards(own_deck()));
    let all = [vec![always.clone()], more].concat();
    let paid_search = take_from_deck(all, v)?;
    let search = take_from_deck(vec![always], v)?;
    let effect = Effect::seq([
        extra_cost(cost, deck.clone(), store),
        shuffled(if_else(paid(store), paid_search, search)),
    ]);
    Ok(UseEffect::new(effect).when(deck).into())
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // --- 山札 ---
    // 上から見た中に超ポケモンが 1 枚も無くても、残りはトラッシュする。
    Whole {
        key: "自分の山札を上から{n}枚オモテにする。その中にある{type}ポケモンの数×{n}ダメージ。\
              オモテにした{type}ポケモンは山札にもどして切る。残りのカードはトラッシュする。",
        build: |p, v| {
            let shown = v.fresh()?;
            let pokemon = CardFilter::PokemonOfType(p.params.energy_type(0)?);
            if p.params.energy_type(0)? != p.params.energy_type(1)? {
                return Err(BuildError::Unsupported("2 つのタイプが違う"));
            }
            let rest = CardFilter::Not(Box::new(pokemon.clone()));
            let discard = discard_all(CardSource::Looked(shown), rest, v.fresh()?);
            let count = Expr::CountOf(shown, pokemon);
            Ok(before_damage(show_top(YOU, p.n(0)?, shown))
                .and(times_damage(count, p.n(1)?))
                .and(effects(shuffled(discard))))
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚オモテにする。その中にあるエネルギーの枚数×{n}ダメージ。\
              オモテにしたエネルギーはトラッシュし、残りのカードは山札にもどして切る。",
        build: |p, v| {
            let shown = v.fresh()?;
            let discard = discard_all(CardSource::Looked(shown), any_energy(), v.fresh()?);
            Ok(before_damage(show_top(YOU, p.n(0)?, shown))
                .and(times_damage(Expr::CountOf(shown, any_energy()), p.n(1)?))
                .and(effects(shuffled(discard))))
        },
    },
    Whole {
        key: "このポケモンについているエネルギーの数ぶんまで、自分の山札から2進化ポケモン\
              （「{card_name}」をのぞく）を選び、ベンチに出す。そして山札を切る。",
        build: |p, v| {
            let filter = CardFilter::PokemonOfStage(Stage::Stage2).except(named(p, 0)?);
            let most = Selection::UpTo(Expr::Energies(Target::This));
            let to = Destination::Bench;
            Ok(effects(Effect::search_deck(filter, most, to, v.fresh()?)))
        },
    },
    Whole {
        key: "コインを1回投げオモテなら、自分の山札から「{card_name}」を1枚選び、\
              この「{card_name}」にのせて進化させる。そして山札を切る。",
        build: |p, v| {
            let (coins, card, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let evolve = Effect::seq([
                choose(own_deck(), named(p, 0)?, exactly(1), card),
                collect(Target::This, pokemon),
                Effect::Evolve { card, pokemon },
            ]);
            Ok(effects(when_heads(times(1), coins, shuffled(evolve))))
        },
    },
    Whole {
        key: "コインを{n}回投げ、オモテの数ぶんまで自分のポケモンを選ぶ。\
              その後、選んだポケモンから進化するカードを、自分の山札から1枚ずつ選び、\
              それぞれにのせて進化させる。そして山札を切る。",
        build: |p, v| {
            let (coins, chosen) = (v.fresh()?, v.fresh()?);
            let most = Selection::UpTo(Expr::Heads(coins));
            let any = PokemonFilter::Any;
            let choose = pick(PokemonGroup::Field(YOU), any, most, chosen);
            let evolve = shuffled(evolve_each(chosen, EvolveTiming::AnyTime, v)?);
            let evolve = Effect::when(at_least_one(Expr::Count(chosen)), evolve);
            let then = Effect::seq([choose, evolve]);
            Ok(effects(when_heads(times(p.n(0)?), coins, then)))
        },
    },
    Whole {
        key: "このポケモンと、ついているすべてのカードを、自分の山札にもどす。\
              その後、自分の山札から好きなカードを{n}枚選び、手札に加える。そして山札を切る。",
        build: |p, v| {
            let back = send_away(Target::This, Destination::DeckTop, v)?;
            let (any, to) = (CardFilter::Any, Destination::Hand);
            let search = Effect::search_deck(any, exactly(p.n(0)?), to, v.fresh()?);
            Ok(effects(back.and_then(search)))
        },
    },
    Whole {
        key: "自分の場のポケモンのタイプの数ぶんまで、自分の山札から好きなカードを選び、手札に加える。\
              そして山札を切る。",
        build: |_, v| {
            // 2 つのタイプを持つポケモンは、どちらのタイプも数える
            let has = |energy_type| {
                let typed = PokemonFilter::OfType(energy_type);
                indicator(&Cond::has_pokemon(PokemonGroup::Field(YOU), typed))
            };
            let types = TYPES.into_iter().map(has);
            let count = types.reduce(|a, b| Expr::Add(Box::new(a), Box::new(b)));
            let count = count.ok_or(BuildError::Unsupported("タイプが無い"))?;
            let (any, to) = (CardFilter::Any, Destination::Hand);
            let most = Selection::UpTo(count);
            Ok(effects(Effect::search_deck(any, most, to, v.fresh()?)))
        },
    },
    Whole {
        key: "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。\
              相手のバトルポケモンが「ポケモンV」なら、ベンチに出せるたねポケモンの数は{n}枚までになる。",
        build: |p, v| {
            let to = Destination::Bench;
            let mut search = |selection| {
                let store = v.fresh()?;
                let basics = CardFilter::BasicPokemon;
                Ok::<_, BuildError>(Effect::search_deck(basics, selection, to, store))
            };
            let (one, more) = (search(exactly(1))?, search(up_to(p.n(0)?))?);
            let is_v = PokemonFilter::WithTag(CardTag::V);
            let against_v = Cond::Matches(Target::Active(OPPONENT), is_v);
            Ok(effects(if_else(against_v, more, one)))
        },
    },
    Whole {
        key: "自分の山札の残り枚数が1枚になるように上からトラッシュし、\
              その中にあるエネルギーの枚数×{n}ダメージ追加。",
        build: |p, v| {
            let discarded = v.fresh()?;
            let count = sub(all_cards(own_deck()), Expr::Const(1));
            let energies = Expr::CountOf(discarded, any_energy());
            Ok(
                before_damage(mill(YOU, count, discarded))
                    .and(bonus_damage(mul(energies, p.n(0)?))),
            )
        },
    },
    Whole {
        key: "おたがいの山札を上から{n}枚ずつトラッシュし、その中のエネルギーの枚数×{n}ダメージ追加。",
        build: |p, v| {
            let (ours, theirs) = (v.fresh()?, v.fresh()?);
            let count = Expr::Const(p.n(0)?);
            let energies = |store| Box::new(Expr::CountOf(store, any_energy()));
            let both = Expr::Add(energies(ours), energies(theirs));
            Ok(before_damage(Effect::seq([
                mill(YOU, count.clone(), ours),
                mill(OPPONENT, count, theirs),
            ]))
            .and(bonus_damage(mul(both, p.n(1)?))))
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚トラッシュし、その中にあるエネルギーの枚数×{n}ダメージを、\
              相手のベンチポケモン{n}匹にそれぞれ与える。［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let (discarded, chosen) = (v.fresh()?, v.fresh()?);
            let energies = Expr::CountOf(discarded, any_energy());
            let bench = PokemonGroup::Bench(OPPONENT);
            Ok(before_damage(Effect::seq([
                mill(YOU, Expr::Const(p.n(0)?), discarded),
                choose_pokemon(bench, PokemonFilter::Any, p.n(2)?, chosen),
            ]))
            .and(also_damage_by(
                Target::Chosen(chosen),
                mul(energies, p.n(1)?),
            )))
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚までトラッシュする。その後、トラッシュした枚数×{n}ダメージ。",
        build: |p, v| {
            let discarded = v.fresh()?;
            let choose = Effect::discard_deck_top_up_to(YOU, small(p.n(0)?)?, discarded);
            Ok(before_damage(choose).and(times_damage(Expr::Count(discarded), p.n(1)?)))
        },
    },
    Whole {
        key: "ウラが出るまでコインを投げ、オモテの数×{n}枚ぶん、相手の山札を上からトラッシュする。",
        build: |p, v| {
            let (coins, discarded) = (v.fresh()?, v.fresh()?);
            let count = mul(Expr::Heads(coins), p.n(0)?);
            let discard = mill(OPPONENT, count, discarded);
            Ok(effects(when_heads(Flips::UntilTails, coins, discard)))
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれの山札からカードを{n}枚、オモテを見せ合いながら引く。",
        build: |p, v| {
            let mut draw_shown = |player| {
                let cards = v.fresh()?;
                let show = look_top(player, p.n(0)?, cards);
                let take = reveal_to(cards, Destination::Hand);
                Ok::<_, BuildError>(Effect::seq([show, take]))
            };
            Ok(effects(Effect::seq([
                draw_shown(YOU)?,
                draw_shown(OPPONENT)?,
            ])))
        },
    },
    // どちらを行うかは相手が選ぶ。手札が無ければ、手札をトラッシュするほうは選べない（公式 Q&A のベロベルト
    // 「ベロリンチョイス」）。
    Whole {
        key: "相手は、相手自身の山札を上から{n}枚トラッシュする。\
              または、相手は相手自身の手札を{n}枚選び、トラッシュする。",
        build: |p, v| {
            let (from_deck, from_hand) = (v.fresh()?, v.fresh()?);
            let deck = mill(OPPONENT, Expr::Const(p.n(0)?), from_deck);
            let discard = Effect::seq([
                Effect::ChooseCards {
                    chooser: OPPONENT,
                    from: hand_of(OPPONENT),
                    filter: CardFilter::Any,
                    selection: exactly(p.n(1)?),
                    store: from_hand,
                },
                move_to(from_hand, Destination::Discard),
            ]);
            // 1 つしか選べないときも、相手が選んだことにする。
            let either = |options| Effect::ChooseOne {
                chooser: OPPONENT,
                options,
            };
            let only = either(vec![deck.clone()]);
            let both = either(vec![deck, discard]);
            Ok(effects(if_else(at_least_one(hand(OPPONENT)), both, only)))
        },
    },
    // --- 手札 ---
    // 1 枚つけるごとに、つけたポケモンを回復する。
    Whole {
        key: "のぞむなら、自分の手札から基本エネルギーを{n}枚まで選び、\
              ベンチポケモンに好きなようにつける。その後、つけたポケモンのHPをすべて回復する。",
        build: |p, v| {
            let (chosen, one, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let bench = PokemonGroup::Bench(YOU);
            let any = PokemonFilter::Any;
            let attach_and_heal = Effect::seq([
                choose(CardSource::Chosen(chosen), CardFilter::Any, exactly(1), one),
                Effect::ChooseReceiver {
                    energy: one,
                    from: bench,
                    filter: any,
                    store: pokemon,
                },
                attach(one, Target::Chosen(pokemon)),
                heal_all(Target::Chosen(pokemon)),
                Effect::Exclude {
                    cards: one,
                    from: chosen,
                },
            ]);
            let basics = CardFilter::BasicEnergy;
            Ok(effects(Effect::when(
                Cond::has_pokemon(bench, any),
                Effect::seq([
                    choose(hand_of(YOU), basics, up_to(p.n(0)?), chosen),
                    Effect::Repeat {
                        times: Expr::Count(chosen),
                        body: Box::new(attach_and_heal),
                    },
                ]),
            )))
        },
    },
    Whole {
        key: "のぞむなら、自分の手札から「{card_name}」を1枚選び、トラッシュする。\
              その場合、{n}ダメージ追加。",
        build: |p, v| {
            let chosen = v.fresh()?;
            Ok(before_damage(Effect::seq([
                choose(hand_of(YOU), named(p, 0)?, up_to(1), chosen),
                move_to(chosen, Destination::Discard),
            ]))
            .and(bonus_damage(mul(Expr::Count(chosen), p.n(0)?))))
        },
    },
    Whole {
        key: "自分の手札から基本エネルギーを好きなだけ相手に見せて、\
              見せた基本エネルギーのタイプの数×{n}ダメージ追加。",
        build: |p, v| {
            let shown = v.fresh()?;
            let (basics, any) = (CardFilter::BasicEnergy, Selection::AnyNumber);
            Ok(before_damage(Effect::seq([
                choose(hand_of(YOU), basics, any, shown),
                Effect::Reveal { cards: shown },
            ]))
            .and(bonus_damage(mul(Expr::TypesOf(shown), p.n(0)?))))
        },
    },
    Whole {
        key: "自分の手札から{type}エネルギーを1枚選び、トラッシュする。その後、自分の山札を{n}枚引く。",
        build: |p, v| {
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let to = Destination::Discard;
            let discard = move_chosen(hand_of(YOU), energy, exactly(1), to, v)?;
            Ok(effects(discard.and_then(draw(YOU, Expr::Const(p.n(0)?)))))
        },
    },
    Whole {
        key: "自分の手札をすべてトラッシュし、トラッシュした枚数が{n}枚以上なら、{n}ダメージ追加。",
        build: |p, v| {
            let discarded = v.fresh()?;
            let discard = discard_all(hand_of(YOU), CardFilter::Any, discarded);
            let many = compare(Expr::Count(discarded), Cmp::Ge, p.n(0)?);
            Ok(before_damage(discard).and(bonus_when(&many, p.n(1)?)))
        },
    },
    // 手札が 3 枚以下でも、手札を見ることはできる（公式 Q&A のムウマージ「ふきつなことだま」）。
    Whole {
        key: "相手の手札を見る。相手の手札が{n}枚以上あるなら、その枚数が{n}枚になるまでカードを選び、\
              選んだカードを相手の山札にもどして切る。",
        build: |p, v| {
            let (seen, chosen) = (v.fresh()?, v.fresh()?);
            let many = compare(hand(OPPONENT), Cmp::Ge, p.n(0)?);
            let extra = Selection::Exactly(sub(hand(OPPONENT), Expr::Const(p.n(1)?)));
            let put_back = Effect::seq([
                choose(hand_of(OPPONENT), CardFilter::Any, extra, chosen),
                return_and_shuffle(OPPONENT, chosen),
            ]);
            Ok(effects(Effect::seq([
                look_at_hand(seen),
                Effect::when(many, put_back),
            ])))
        },
    },
    // もどす順番は相手に見せない（公式 Q&A のマニューラ「ひっかきまわす」）。選んだ順に下にもどす。
    Whole {
        key: "コインを{n}回投げる。オモテが出たなら、相手の手札を見て、その中からカードをオモテの数ぶん選び、\
              選んだカードを好きな順番に入れ替えて、相手の山札の下にもどす。",
        build: |p, v| take_opponents_hand(p.n(0)?, CardFilter::Any, Destination::DeckBottom, v),
    },
    Whole {
        key: "コインを{n}回投げる。オモテが出たなら、相手の手札を見て、\
              その中からトレーナーズをオモテの数ぶん選び、トラッシュする。",
        build: |p, v| take_opponents_hand(p.n(0)?, CardFilter::AnyTrainer, Destination::Discard, v),
    },
    Whole {
        key: "のぞむなら、相手に相手自身の手札をすべて山札にもどして切らせる。\
              その場合、相手は山札を{n}枚引く。",
        build: |p, _| {
            let back = Effect::ShuffleHandIntoDeck { player: OPPONENT };
            let redraw = back.and_then(draw(OPPONENT, Expr::Const(p.n(0)?)));
            Ok(effects(optional(YOU, redraw)))
        },
    },
    // --- トラッシュ ---
    Whole {
        key: "自分の場のポケモンについているエネルギーの数が、\
              相手の場のポケモンについているエネルギーの数と同じになるまで、\
              自分のトラッシュから{type}エネルギーを選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let short = sub(
                Expr::Energies(Target::Field(OPPONENT)),
                Expr::Energies(Target::Field(YOU)),
            );
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let count = Selection::Exactly(short);
            let choose = choose(own_discard(), energy, count, chosen);
            let to = (PokemonGroup::Field(YOU), PokemonFilter::Any);
            Ok(effects(attach_freely(choose, chosen, to, v)?))
        },
    },
    Whole {
        key: "相手のトラッシュからたねポケモンの「ポケモンV」を1枚選び、相手のベンチに出す。\
              その後、そのポケモンの残りHPが「{n}」になるように、ダメカンをのせる。",
        build: |p, v| {
            let card = v.fresh()?;
            let put = Effect::seq([
                choose(discard_of(OPPONENT), basic_v(), exactly(1), card),
                move_to(card, Destination::Bench),
            ]);
            let counters = place_until(Target::Chosen(card), p.n(0)?)?;
            let room = at_least_one(Expr::BenchRoom(OPPONENT));
            Ok(effects(Effect::when(room, put.and_then(counters))))
        },
    },
    Whole {
        key: "相手のトラッシュにあるサポートを1枚選び、その効果を、このワザの効果として使う。",
        build: |_, v| {
            let card = v.fresh()?;
            let supporter = CardFilter::Trainer(TrainerKind::Supporter);
            Ok(effects(Effect::seq([
                choose(discard_of(OPPONENT), supporter, exactly(1), card),
                Effect::UseTrainerEffect(card),
            ])))
        },
    },
    Whole {
        key: "自分のトラッシュから「{card_name}」と「{card_name}」を合計{n}枚まで選び、\
              相手に見せて、山札にもどして切る。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let either = named(p, 0)?.or(named(p, 1)?);
            Ok(effects(Effect::seq([
                choose(own_discard(), either, up_to(p.n(0)?), chosen),
                return_and_shuffle(YOU, chosen),
            ])))
        },
    },
    Whole {
        key: "自分のトラッシュにある「ポケモンのどうぐ」をすべて相手に見せて、その枚数×{n}ダメージ。\
              その後、見せた「ポケモンのどうぐ」を山札にもどして切る。",
        build: |p, v| {
            let shown = v.fresh()?;
            let collect = Effect::CollectCards {
                from: own_discard(),
                filter: CardFilter::Trainer(TrainerKind::Tool),
                store: shown,
            };
            Ok(before_damage(collect)
                .and(times_damage(Expr::Count(shown), p.n(0)?))
                .and(effects(return_and_shuffle(YOU, shown))))
        },
    },
    Whole {
        key: "自分または相手のトラッシュからたねポケモンを1枚選び、持ち主のベンチに出す。",
        build: |_, v| {
            let basics = CardFilter::BasicPokemon.and(CardFilter::CanBeBenched);
            let mut put = |player| {
                let card = v.fresh()?;
                let possible = Cond::And(vec![
                    at_least_one(Expr::BenchRoom(player)),
                    at_least_one(selectable(discard_of(player), basics.clone())),
                ]);
                let put = Effect::seq([
                    choose(discard_of(player), basics.clone(), exactly(1), card),
                    move_to(card, Destination::Bench),
                ]);
                Ok::<_, BuildError>((possible, put))
            };
            let (ours, theirs) = (put(YOU)?, put(OPPONENT)?);
            Ok(effects(either(ours, theirs)))
        },
    },
    // --- コイン ---
    Whole {
        key: "コインを{n}回投げ、オモテの数×{n}ダメージ。すべてオモテなら、次の相手の番、\
              このポケモンはワザのダメージや効果を受けない。",
        build: |p, v| {
            let coins = v.fresh()?;
            let all = compare(Expr::Heads(coins), Cmp::Eq, p.n(0)?);
            Ok(before_damage(flip(times(p.n(0)?), coins))
                .and(times_damage(Expr::Heads(coins), p.n(1)?))
                .and(effects(Effect::when(all, immune_next_turn()))))
        },
    },
    Whole {
        key: "コインを{n}回投げ、1回でもウラなら、このワザは失敗。",
        build: |p, v| {
            let coins = v.fresh()?;
            let tails = at_least_one(Expr::Tails(coins));
            Ok(before_damage(Effect::seq([
                flip(times(p.n(0)?), coins),
                Effect::when(tails, Effect::FailAttack),
            ])))
        },
    },
    Whole {
        key: "コインを1回投げオモテなら、次の相手の番、このポケモンがきぜつしても、相手はサイドをとれない。",
        build: |_, v| {
            let none = ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any);
            let none = lasting(Target::This, none, Duration::OpponentsNextTurn);
            Ok(effects(when_heads(times(1), v.fresh()?, none)))
        },
    },
    Whole {
        key: "コインを1回投げオモテなら、特殊状態の中から1つを選び、相手のバトルポケモンをその状態にする。",
        build: |_, v| {
            let all = [
                SpecialCondition::Asleep,
                SpecialCondition::Paralyzed,
                SpecialCondition::Confused,
                SpecialCondition::Poisoned,
                SpecialCondition::Burned,
            ];
            Ok(effects(when_heads(
                times(1),
                v.fresh()?,
                one_condition(&all),
            )))
        },
    },
    // 山札の上にのせてから、のせた枚数だけ切って下にもどす。
    Whole {
        key: "コインを1回投げオモテなら、相手のバトルポケモンと、ついているすべてのカードを、\
              すべてウラにして切り、相手の山札の下にもどす。",
        build: |_, v| {
            let (coins, before, cards) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let deck = || Expr::CardsIn {
                player: OPPONENT,
                zone: CardZone::Deck,
            };
            let back = Effect::seq([
                Effect::SetNumber {
                    value: deck(),
                    store: before,
                },
                send_away(Target::Active(OPPONENT), Destination::DeckTop, v)?,
                Effect::LookAtDeckTop {
                    player: OPPONENT,
                    count: sub(deck(), Expr::Count(before)),
                    store: cards,
                },
                Effect::ShuffleToDeckBottom { cards },
            ]);
            Ok(effects(when_heads(times(1), coins, back)))
        },
    },
    Whole {
        key: "コインを投げて「うら」なら、自分にも{n}ダメージ。",
        build: |p, v| {
            let coins = v.fresh()?;
            let recoil = mul(Expr::Tails(coins), p.n(0)?);
            Ok(before_damage(flip(times(1), coins)).and(also_damage_by(Target::This, recoil)))
        },
    },
    Whole {
        key: "自分の場にいるポケモンの数ぶんコインを投げ、「おもて」の数×{n}のダメージ。",
        build: |p, v| {
            let coins = v.fresh()?;
            let count = Flips::Times(Expr::PokemonCount(Target::Field(YOU)));
            Ok(before_damage(flip(count, coins)).and(times_damage(Expr::Heads(coins), p.n(0)?)))
        },
    },
    Whole {
        key: "［相手］についている「エネルギー」の数ぶんコインを投げる。1枚でも「おもて」なら、\
              「どく・ねむり・こんらん」の中から1つを選び、相手をその状態にする。",
        build: |_, v| {
            let options = [
                SpecialCondition::Poisoned,
                SpecialCondition::Asleep,
                SpecialCondition::Confused,
            ];
            let count = Flips::Times(Expr::Energies(Target::Active(OPPONENT)));
            Ok(effects(when_heads(
                count,
                v.fresh()?,
                one_condition(&options),
            )))
        },
    },
    // --- ついているカード ---
    Whole {
        key: "このポケモンについている基本エネルギーをすべてトラッシュし、\
              トラッシュした基本エネルギーのタイプの数×{n}ダメージ。",
        build: |p, v| {
            let discarded = v.fresh()?;
            let discard = discard_all(THIS_ENERGIES, CardFilter::BasicEnergy, discarded);
            Ok(before_damage(discard).and(times_damage(Expr::TypesOf(discarded), p.n(0)?)))
        },
    },
    Whole {
        key: "このポケモンについている{type}または{type}の基本エネルギーをすべてトラッシュし、\
              トラッシュしたエネルギーの枚数×{n}ダメージ。",
        build: |p, v| {
            let discarded = v.fresh()?;
            let basics = |index| {
                let energy_type = p.params.energy_type(index)?;
                Ok::<_, BuildError>(CardFilter::BasicEnergyOf(energy_type))
            };
            let discard = discard_all(THIS_ENERGIES, basics(0)?.or(basics(1)?), discarded);
            Ok(before_damage(discard).and(times_damage(Expr::Count(discarded), p.n(0)?)))
        },
    },
    // 選んだ回数で決まるダメージが素点で、修正はそのあと（公式 Q&A のスターミー「れんだんスター」）。
    Whole {
        key: "このポケモンについている{type}エネルギーを好きなだけトラッシュし、その枚数ぶん、\
              相手のポケモンを選ぶ（1匹を2回以上選べる）。その後、選んだポケモン全員に、\
              弱点・抵抗力を計算せず、選んだ回数×{n}ダメージ。",
        build: |p, v| {
            let (discarded, picked) = (v.fresh()?, v.fresh()?);
            let (field, each) = (v.fresh()?, v.fresh()?);
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let count = Expr::TimesPicked {
                picked,
                pokemon: each,
            };
            let hit = DamageSpec {
                weakness: WeaknessRule::Never,
                ..DamageSpec::new(Target::Chosen(each), mul(count, p.n(0)?))
            };
            Ok(effects(Effect::seq([
                choose(THIS_ENERGIES, energy, Selection::AnyNumber, discarded),
                move_to(discarded, Destination::Discard),
                pick(
                    PokemonGroup::Field(OPPONENT),
                    PokemonFilter::Any,
                    Selection::Repeated(Expr::Count(discarded)),
                    picked,
                ),
                collect(Target::Chosen(picked), field),
                Effect::ForEachPokemon {
                    pokemon: field,
                    each,
                    body: Box::new(Effect::Damage(hit)),
                },
            ])))
        },
    },
    // 2 個以上多くついていてもよい。
    Whole {
        key: "このワザを使うためのエネルギーより、1個多く{type}エネルギーがついているなら、{n}ダメージ追加。",
        build: |p, _| {
            let over = Expr::EnergiesOverCostOf(p.params.energy_type(0)?);
            Ok(bonus_when(&at_least_one(over), p.n(0)?))
        },
    },
    Whole {
        key: "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。\
              トラッシュした場合、{n}ダメージ追加。",
        build: |p, v| {
            let discarded = v.fresh()?;
            let tools = CardSource::Tools(Target::Active(OPPONENT));
            // 効果を受けないポケモンのどうぐは、トラッシュされずに残る
            let gone = Cond::And(vec![
                at_least_one(Expr::Count(discarded)),
                not(at_least_one(all_cards(tools))),
            ]);
            Ok(
                before_damage(discard_all(tools, CardFilter::Any, discarded))
                    .and(bonus_when(&gone, p.n(0)?)),
            )
        },
    },
    Whole {
        key: "自分の場のポケモンについている「{card_name}」の数×{n}ダメージ。",
        build: |p, _| Ok(times_damage(attached_on_field(p)?, p.n(0)?)),
    },
    Whole {
        key: "相手のポケモン1匹に、自分の場のポケモンについている「{card_name}」の数×{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| snipe(mul(attached_on_field(p)?, p.n(0)?), v),
    },
    Whole {
        key: "自分の場のポケモンについている{type}エネルギーを好きなだけ山札にもどし、\
              その枚数×{n}ダメージ。その場合、山札を切る。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let from = CardSource::Attached(Target::Field(YOU));
            Ok(before_damage(Effect::seq([
                choose(from, energy, Selection::AnyNumber, chosen),
                return_and_shuffle(YOU, chosen),
            ]))
            .and(times_damage(Expr::Count(chosen), p.n(0)?)))
        },
    },
    Whole {
        key: "場に出ている相手のスタジアムをトラッシュする。トラッシュした場合、次の相手の番、\
              このポケモンはワザのダメージや効果を受けない。",
        build: |_, v| Ok(effects(discard_stadium(v)?.and_then(immune_next_turn()))),
    },
    Whole {
        key: "場に出ている相手のスタジアムをトラッシュする。\
              トラッシュした場合、相手のバトルポケモンについているエネルギーを{n}個選び、トラッシュする。",
        build: |p, v| {
            let active = Target::Active(OPPONENT);
            let discard = Effect::discard_energy(active, units(p.n(0)?), v.fresh()?);
            Ok(effects(discard_stadium(v)?.and_then(discard)))
        },
    },
    // --- ダメカンと回復 ---
    // 相手のポケモンがワザの効果を受けないなら、のせる分だけがなくなる（公式 Q&A のソーナンスV
    // 「ふんばりがえし」）。
    Whole {
        key: "おたがいのバトルポケモンにのっているダメカンを、すべてのせ替える。",
        build: |_, v| {
            let (ours, theirs) = (v.fresh()?, v.fresh()?);
            let take = |player, store| Effect::RemoveDamageCounters {
                target: Target::Active(player),
                count: Expr::DamageCounters(Target::Active(player)),
                store,
            };
            Ok(effects(Effect::seq([
                take(YOU, ours),
                take(OPPONENT, theirs),
                place(Target::Active(OPPONENT), Expr::Count(ours)),
                place(Target::Active(YOU), Expr::Count(theirs)),
            ])))
        },
    },
    // のせられなくても、取り除いたダメカンはもどらない（公式 Q&A のクレセリア「ムーンライトリバース」）。
    Whole {
        key: "自分のポケモン全員にのっているダメカンをそれぞれ{n}個ずつ選び、相手のポケモン1匹にのせ替える。",
        build: |p, v| {
            let (chosen, removed) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(OPPONENT);
            Ok(effects(Effect::seq([
                choose_pokemon(field, PokemonFilter::Any, 1, chosen),
                Effect::RemoveDamageCounters {
                    target: Target::Field(YOU),
                    count: Expr::Const(p.n(0)?),
                    store: removed,
                },
                place(Target::Chosen(chosen), Expr::Count(removed)),
            ])))
        },
    },
    Whole {
        key: "自分のベンチポケモンを1匹選び、選んだポケモンにのっているダメカンと同じ数のダメカンを、\
              相手のバトルポケモンにのせる。",
        build: |_, v| {
            let chosen = v.fresh()?;
            let counters = Expr::DamageCounters(Target::Chosen(chosen));
            Ok(effects(Effect::seq([
                choose_pokemon(PokemonGroup::Bench(YOU), PokemonFilter::Any, 1, chosen),
                place(Target::Active(OPPONENT), counters),
            ])))
        },
    },
    Whole {
        key: "自分のベンチポケモン全員にのっているダメカンの数×{n}ダメージ。",
        build: |p, _| {
            let counters = Expr::DamageCounters(Target::Bench(YOU));
            Ok(times_damage(counters, p.n(0)?))
        },
    },
    Whole {
        key: "自分のベンチの「{card_name}」全員にのっているダメカンの数×{n}ダメージ追加。",
        build: |p, v| {
            let hurt = v.fresh()?;
            let collect = Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(YOU),
                filter: is_named(p, 0)?,
                store: hurt,
            };
            let counters = Expr::DamageCounters(Target::Chosen(hurt));
            Ok(before_damage(collect).and(bonus_damage(mul(counters, p.n(0)?))))
        },
    },
    Whole {
        key: "自分のベンチポケモン全員のHPを、すべて回復する。\
              その後、このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。",
        build: |_, v| {
            let back = send_away(Target::This, Destination::DeckTop, v)?;
            Ok(effects(
                heal_all(Target::Bench(YOU)).and_then(shuffled(back)),
            ))
        },
    },
    Whole {
        key: "お互いの場にいるポケモン全員から、それぞれダメージカウンターを1つずつ、とりのぞく。",
        build: |_, _| Ok(effects(heal(Target::BothFields, 10))),
    },
    Whole {
        key: "相手にダメージカウンターがのっている時、このワザのダメージは「-{n}」される。",
        build: |p, _| {
            let hurt = Cond::Matches(Target::Active(OPPONENT), PokemonFilter::Damaged);
            let less = p.params.signed(0)?.unsigned_abs();
            Ok(minus_damage(mul(indicator(&hurt), less)))
        },
    },
    Whole {
        key: "自分の控えポケモンを1匹選ぶ。その後、自分についている「{type}」エネルギーの数ぶんの\
              ダメージカウンターを、選んだポケモンからとりのぞく。\
              （自分に控えがいないとき、このワザは失敗する。）",
        build: |p, v| {
            let chosen = v.fresh()?;
            let bench = PokemonGroup::Bench(YOU);
            let energies = Expr::EnergiesOf(Target::This, p.params.energy_type(0)?);
            Ok(effects(Effect::seq([
                choose_pokemon(bench, PokemonFilter::Any, 1, chosen),
                Effect::Heal {
                    target: Target::Chosen(chosen),
                    amount: mul(energies, 10),
                },
            ])))
        },
    },
    // --- 特殊状態と次の番 ---
    Whole {
        key: "相手のバトルポケモンをどくとこんらんにする。このどくでのせるダメカンの数は{n}個になる。",
        build: |p, _| {
            let confuse =
                Effect::apply_condition(Target::Active(OPPONENT), SpecialCondition::Confused);
            Ok(effects(Effect::seq([
                poison(Some(small(p.n(0)?)?)),
                confuse,
            ])))
        },
    },
    Whole {
        key: "相手のバトルポケモンをどくにする。この番、このポケモンが「{card_name}」から進化していたなら、\
              このどくでのせるダメカンの数は{n}個になる。",
        build: |p, _| {
            let evolved = Cond::EvolvedFrom(Target::This, p.params.card(0)?);
            let strong = poison(Some(small(p.n(0)?)?));
            Ok(effects(if_else(evolved, strong, poison(None))))
        },
    },
    Whole {
        key: "相手のバトルポケモンをどくにする。コインを1回投げオモテなら、さらに{condition}にする。",
        build: |p, v| {
            let more = Effect::apply_condition(Target::Active(OPPONENT), p.params.condition(0)?);
            Ok(effects(Effect::seq([
                poison(None),
                when_heads(times(1), v.fresh()?, more),
            ])))
        },
    },
    Whole {
        key: "次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、\
              そのポケモンを{condition}にする。",
        build: |p, _| {
            let condition = p.params.condition(0)?;
            Ok(when_attached_next_turn(Effect::apply_condition(
                Target::This,
                condition,
            )))
        },
    },
    Whole {
        key: "次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、\
              そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            let counters = place(Target::This, Expr::Const(p.n(0)?));
            Ok(when_attached_next_turn(counters))
        },
    },
    // 残りHPが「10」で残ったあとでもきぜつし、とるサイドの枚数を変える効果は働く（公式 Q&A のマニューラ
    // 「にげきひっさつ」）。
    Whole {
        key: "次の自分の番、このワザを受けたポケモンは、「れんげき」のポケモンからワザのダメージを受けたら\
              きぜつする。",
        build: |_, _| {
            let rapid = PokemonFilter::WithTag(CardTag::RapidStrike);
            let by_rapid = Cond::Matches(Target::AttackUser, rapid);
            let knock_out = Effect::KnockOut {
                target: Target::This,
            };
            Ok(listen(
                TriggerWhen::Damaged,
                Effect::when(by_rapid, knock_out),
                Duration::OwnNextTurn,
            ))
        },
    },
    Whole {
        key: "次の相手の番、このポケモンのHPがまんたんの状態で、\
              このポケモンがワザのダメージを受けてきぜつするとき、\
              このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。",
        build: |_, _| {
            let duration = Duration::OpponentsNextTurn;
            Ok(effects(lasting(Target::This, survive_full_hp(), duration)))
        },
    },
    // --- ダメージ ---
    Whole {
        key: "このワザは、相手のサイドの残り枚数が{n}枚のときにしか使えない。自分のサイドを{n}枚とる。",
        build: |p, _| {
            let left = compare(Expr::PrizesRemaining(OPPONENT), Cmp::Eq, p.n(0)?);
            let take = Effect::TakePrizes {
                player: YOU,
                count: small(p.n(1)?)?,
            };
            Ok(usable_when(left).and(effects(take)))
        },
    },
    Whole {
        key: "このワザは、自分のトラッシュにサポートが1枚もないときにしか使えない。\
              相手のポケモン1匹に、{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let supporters = CardFilter::Trainer(TrainerKind::Supporter);
            let none = not(at_least_one(matching(own_discard(), supporters)));
            Ok(usable_when(none).and(snipe(Expr::Const(p.n(0)?), v)?))
        },
    },
    Whole {
        key: "相手のポケモン1匹に、{n}ダメージ。このワザのダメージで、相手のポケモンがきぜつしたなら、\
              サイドを{n}枚多くとる。［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let amount = i8::try_from(p.n(1)?)
                .map_err(|_| BuildError::Unsupported("サイドの枚数が多すぎる"))?;
            let theirs = FieldFilter::new(Whose::Opponent, Position::Any);
            let more = Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: Recipients::Field(theirs),
                effect: ContinuousEffect::PrizesTaken {
                    amount,
                    when: BY_OPPONENTS_ATTACK,
                },
                duration: Duration::ThisTurn,
                per: None,
            };
            let knocked_out = Cond::KnockedOutByThisAttack(OPPONENT);
            Ok(snipe(Expr::Const(p.n(0)?), v)?.and(effects(Effect::when(knocked_out, more))))
        },
    },
    Whole {
        key: "相手のポケモン1匹に、{n}ダメージ。このワザのダメージは、ベンチでも弱点・抵抗力を計算する。",
        build: |p, v| Ok(snipe(Expr::Const(p.n(0)?), v)?.and(damage_weakness(WeaknessRule::Always))),
    },
    Whole {
        key: "相手のポケモン全員に、それぞれ{n}ダメージ。\
              自分の手札が1枚でもあるなら、このワザは失敗。［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, _| {
            let fail = Effect::when(at_least_one(hand(YOU)), Effect::FailAttack);
            Ok(before_damage(fail)
                .and(also_damage(Target::Field(OPPONENT), p.n(0)?))
                .and(unprinted()))
        },
    },
    Whole {
        key: "自分のベンチポケモンの数×{n}ダメージ追加。\
              このワザのダメージは、弱点と、相手のバトルポケモンにかかっている効果を計算しない。",
        build: |p, _| {
            let bench = Expr::PokemonCount(Target::Bench(YOU));
            Ok(bonus_damage(mul(bench, p.n(0)?))
                .and(damage_weakness(WeaknessRule::NoWeakness))
                .and(ignoring_effects()))
        },
    },
    Whole {
        key: "自分のベンチに「{card_name}」「{card_name}」「{card_name}」がいるなら、{n}ダメージ追加。",
        build: |p, _| {
            let all = all_here(p, PokemonGroup::Bench(YOU), 0..3)?;
            Ok(bonus_when(&all, p.n(0)?))
        },
    },
    Whole {
        key: "自分のベンチにそれぞれ、「{card_name}」がいるなら{n}ダメージ追加、\
              「{card_name}」がいるなら{n}ダメージ追加、「{card_name}」がいるなら{n}ダメージ追加。",
        build: |p, _| {
            let bonus = |index| {
                let here = all_here(p, PokemonGroup::Bench(YOU), index..index + 1)?;
                Ok::<_, BuildError>(mul(indicator(&here), p.n(index)?))
            };
            let add = |a, b| Expr::Add(Box::new(a), Box::new(b));
            Ok(bonus_damage(add(add(bonus(0)?, bonus(1)?), bonus(2)?)))
        },
    },
    // --- 場のポケモン ---
    Whole {
        key: "自分のベンチの「{card_name}」を好きなだけトラッシュし、その枚数×{n}ダメージ。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let any = Selection::AnyNumber;
            Ok(before_damage(Effect::seq([
                pick(PokemonGroup::Bench(YOU), is_named(p, 0)?, any, chosen),
                move_to(chosen, Destination::Discard),
            ]))
            .and(times_damage(Expr::Count(chosen), p.n(0)?)))
        },
    },
    Whole {
        key: "自分のベンチの「{card_name}」を、相手の場のポケモンの数ぶんまでトラッシュし、\
              トラッシュした数ぶん、相手のポケモンを選ぶ。\
              その後、選んだポケモン全員に、弱点・抵抗力を計算せず、それぞれ{n}ダメージ。",
        build: |p, v| {
            let (discarded, chosen) = (v.fresh()?, v.fresh()?);
            let most = Selection::UpTo(Expr::PokemonCount(Target::Field(OPPONENT)));
            let count = Selection::Exactly(Expr::Count(discarded));
            let field = PokemonGroup::Field(OPPONENT);
            Ok(before_damage(Effect::seq([
                pick(PokemonGroup::Bench(YOU), is_named(p, 0)?, most, discarded),
                move_to(discarded, Destination::Discard),
                pick(field, PokemonFilter::Any, count, chosen),
            ]))
            .and(also_damage(Target::Chosen(chosen), p.n(0)?))
            .and(damage_weakness(WeaknessRule::Never))
            .and(unprinted()))
        },
    },
    Whole {
        key: "ダメカンがのっている相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。",
        build: |_, v| {
            let active = Target::Active(OPPONENT);
            let hurt = Cond::Matches(active, PokemonFilter::Damaged);
            let back = send_away(active, Destination::Hand, v)?;
            Ok(effects(Effect::when(hurt, back)))
        },
    },
    Whole {
        key: "相手の場の「かがやくポケモン」を1匹選び、きぜつさせる。",
        build: |_, v| {
            let chosen = v.fresh()?;
            let radiant = PokemonFilter::WithTag(CardTag::Radiant);
            Ok(effects(Effect::seq([
                choose_pokemon(PokemonGroup::Field(OPPONENT), radiant, 1, chosen),
                Effect::KnockOut {
                    target: Target::Chosen(chosen),
                },
            ])))
        },
    },
    // 1 枚ずつ、やめるまではがす。
    Whole {
        key: "相手の進化しているポケモンを1匹選び、「進化カード」を好きなだけはがして退化させる。\
              はがしたカードは、相手の山札にもどして切る。",
        build: |_, v| {
            let chosen = v.fresh()?;
            let target = Target::Chosen(chosen);
            let devolve = || Effect::Devolve {
                target,
                to: Destination::DeckTop,
            };
            let more = Effect::when(Cond::HasPreEvolution(target), optional(YOU, devolve()));
            let field = PokemonGroup::Field(OPPONENT);
            let shuffle = Effect::ShuffleDeck { player: OPPONENT };
            Ok(effects(Effect::seq([
                choose_pokemon(field, PokemonFilter::Evolved, 1, chosen),
                devolve().and_then(Effect::seq([more, shuffle])),
            ])))
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "自分の手札からこのポケモンにエネルギーをつけるたび、このポケモンの特殊状態をすべて回復する。",
        build: |_, _| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                effect: Effect::RecoverConditions {
                    target: Target::This,
                },
            }))
        },
    },
    // 相手の「ポケモンのどうぐ」の効果は防がないが、相手の山札をトラッシュする「ポケモンのどうぐ」は無い。
    Whole {
        key: "このポケモンがベンチにいるかぎり、自分の山札は、\
              相手のワザ・特性・グッズ・サポートによる、山札をトラッシュするカードの効果を受けない。",
        build: |_, _| {
            let own = Recipients::Players(Whose::Own);
            let guard = Passive::new(own, ContinuousEffect::KeepsDeck);
            let benched = PassiveCondition::Holder(FieldFilter::new(Whose::Own, Position::Bench));
            Ok(passives(vec![guard.only_while(benched)]))
        },
    },
    // 2 匹いれば、それぞれが使える（公式 Q&A のキングドラ「かいていのぬし」）。
    Whole {
        key: "自分のバトルポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。\
              きぜつしたポケモンについている{type}エネルギーを好きなだけ選び、このポケモンにつけ替える。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let from = CardSource::Attached(Target::EventPokemon);
            let take = Effect::seq([
                choose(from, energy, Selection::AnyNumber, chosen),
                attach(chosen, Target::This),
            ]);
            // このポケモン自身がきぜつしたなら、つけ替えられない
            let benched = not(Cond::IsActive(Target::This));
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::Active(Whose::Own),
                    when: BY_OPPONENTS_ATTACK,
                },
                effect: Effect::when(benched, take),
            }))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分のバトル場の「{card_name}」が、\
              相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            Ok(triggered(Trigger {
                when: named_in_active(p.params.card(0)?),
                effect: place(Target::AttackUser, Expr::Const(p.n(0)?)),
            }))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、\
              そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            let counters = place(Target::EventPokemon, Expr::Const(p.n(0)?));
            let theirs = TriggerPokemon::Field(Whose::Opponent);
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(theirs),
                effect: Effect::when(Cond::IsActive(Target::This), counters),
            }))
        },
    },
    Whole {
        key: "自分の場に「{card_name}」「{card_name}」「{card_name}」「{card_name}」「{card_name}」がいるなら、\
              自分の番に1回使える。\
              自分のトラッシュからエネルギーを{n}枚まで選び、自分のポケモン1匹につける。",
        build: |p, v| {
            let (chosen, pokemon) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let give = Effect::seq([
                Effect::ChooseReceiver {
                    energy: chosen,
                    from: field,
                    filter: PokemonFilter::Any,
                    store: pokemon,
                },
                attach(chosen, Target::Chosen(pokemon)),
            ]);
            let effect = Effect::seq([
                choose(own_discard(), any_energy(), up_to(p.n(0)?), chosen),
                Effect::when(at_least_one(Expr::Count(chosen)), give),
            ]);
            let usage = UseEffect::new(effect).when(all_here(p, field, 0..5)?);
            Ok(once_a_turn(usage))
        },
    },
    // 数は、1 から {n} までを選ぶ。別のポケモンがいなければ使えない。
    Whole {
        key: "自分の番に1回使える。相手の場のポケモン1匹にのっているダメカンを{n}個まで選び、\
              相手の別のポケモン1匹にのせ替える。",
        build: |p, v| {
            let (from, to) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(OPPONENT);
            let (removed, amount) = remove_up_to(from, p.n(0)?, v)?;
            let effect = Effect::seq([
                choose_pokemon(field, PokemonFilter::Damaged, 1, from),
                choose_pokemon(field, PokemonFilter::Other(from), 1, to),
                amount,
                place(Target::Chosen(to), Expr::Count(removed)),
            ]);
            Ok(once_a_turn(UseEffect::new(effect).when(two_on(OPPONENT))))
        },
    },
    // 使った回数は、入れ替えたポケモンが引きつぐ（公式 Q&A のネジキ）。
    Whole {
        key: "自分の番に1回使える。自分のトラッシュからたねポケモンの「ポケモンV」を1枚選び、\
              このポケモンと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。\
              このポケモンは、トラッシュする。",
        build: |_, v| {
            let swap = replace_from_discard(basic_v(), v.fresh()?, Target::This);
            Ok(once_a_turn(UseEffect::new(swap)))
        },
    },
    Whole {
        key: "自分の番に1回使える。自分のポケモンを1匹選び、コインを1回投げる。\
              オモテなら、そのポケモンのHPを「{n}」回復する。ウラなら、そのポケモンにダメカンを{n}個のせる。",
        build: |p, v| {
            let (chosen, coins) = (v.fresh()?, v.fresh()?);
            let target = Target::Chosen(chosen);
            let counters = place(target, Expr::Const(p.n(1)?));
            let any = PokemonFilter::Any;
            Ok(once_a_turn(UseEffect::new(Effect::seq([
                choose_pokemon(PokemonGroup::Field(YOU), any, 1, chosen),
                flip(times(1), coins),
                if_else(Cond::heads(coins), heal(target, p.n(0)?), counters),
            ]))))
        },
    },
    Whole {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              相手の手札からオモテを見ないで1枚選び、そのカードのオモテを見てから、相手の山札の下にもどす。",
        build: |_, v| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: take_unseen(1, Destination::DeckBottom, v)?,
            }))
        },
    },
    Whole {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              自分はコインを{n}回投げ、オモテの数×{n}個のダメカンを、ワザを使ったポケモンにのせる。",
        build: |p, v| {
            let coins = v.fresh()?;
            let count = mul(Expr::Heads(coins), p.n(1)?);
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: when_heads(times(p.n(0)?), coins, place(Target::AttackUser, count)),
            }))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の場の、名前に「マタドガス」とつくポケモンについている\
              基本{type}エネルギーは、それぞれ{type}エネルギー{n}個ぶんとしてはたらく。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |p, _| double_energies(p, own().name_contains(name_part("マタドガス")?)),
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の場のポケモンについている基本{type}エネルギーは、\
              それぞれ{type}エネルギー{n}個ぶんとしてはたらく。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |p, _| double_energies(p, own()),
    },
    Whole {
        key: "このポケモンが{condition}なら、相手のポケモンからワザのダメージを受けてきぜつしても、\
              相手はサイドをとれない。",
        build: |p, _| {
            let state = FieldState::InCondition(p.params.condition(0)?);
            let holder = PassiveCondition::Holder(own().in_state(state));
            let none = this(ContinuousEffect::NoPrizesTaken(BY_OPPONENTS_ATTACK));
            Ok(passives(vec![none.only_while(holder)]))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、相手のバトルポケモンが使うワザのダメージは、\
              すべて「-{n}」される。",
        build: |p, _| {
            let active = FieldFilter::new(Whose::Opponent, Position::Active);
            let less = ContinuousEffect::DamageDealt {
                amount: -p.params.signed(0)?,
                when: DamageCondition::Always,
            };
            let less = Passive::new(Recipients::Field(active), less);
            Ok(passives(vec![less.only_while(at(Position::Active))]))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を上から{n}枚見て、\
              どちらか1枚を選び、手札に加える。残りのカードは、山札の上にもどす。",
        build: |p, v| {
            let (looked, chosen) = (v.fresh()?, v.fresh()?);
            if p.n(0)? != 2 {
                return Err(BuildError::Unsupported(
                    "残りが 2 枚以上あると、順番が決まらない",
                ));
            }
            let take = Effect::seq([
                look_top(YOU, p.n(0)?, looked),
                choose(
                    CardSource::Looked(looked),
                    CardFilter::Any,
                    exactly(1),
                    chosen,
                ),
                move_to(chosen, Destination::Hand),
            ]);
            let usage = UseEffect::new(take).when(Cond::IsActive(Target::This));
            Ok(once_a_turn(usage))
        },
    },
    Whole {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。\
              このポケモンを自分のバトルポケモンと入れ替える。",
        build: |_, v| {
            let store = v.fresh()?;
            let switch = Effect::seq([
                collect(Target::This, store),
                Effect::Switch {
                    player: YOU,
                    with: store,
                    receiver: SwitchReceiver::Benched,
                },
            ]);
            let usage = UseEffect::new(switch).when(not(Cond::IsActive(Target::This)));
            Ok(once_a_turn(usage))
        },
    },
    Whole {
        key: "このポケモンのHPがまんたんの状態で、このポケモンがワザのダメージを受けてきぜつするとき、\
              このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。",
        build: |_, _| Ok(passives(vec![this(survive_full_hp())])),
    },
    Whole {
        key: "このポケモンは、ワザを2回連続で使える。\
              （1回目のワザで相手のバトルポケモンがきぜつしたなら、\
              次のポケモンがバトル場に出たあと、2回目のワザを使う。）",
        build: |_, _| {
            let twice = ContinuousEffect::AttackTwice { own_only: false };
            Ok(passives(vec![this(twice)]))
        },
    },
    Whole {
        key: "この特性は、このカードを手札からベンチに出したとき、1回使える。\
              自分のトラッシュからポケモン（「{card_name}」をのぞく）を{n}枚選び、\
              相手に見せてから、手札に加える。",
        build: |p, v| {
            let filter = CardFilter::Pokemon.except(named(p, 0)?);
            let count = exactly(p.n(0)?);
            let take = move_chosen(own_discard(), filter, count, Destination::Hand, v)?;
            let when = DeclaredWhen::PlayedToBench;
            Ok(declared(Declared::new(when, take)))
        },
    },
    Whole {
        key: "自分の場に「{card_name}」「{card_name}」がいるなら、\
              自分のポケモン全員の弱点は、すべてなくなる。",
        build: |p, _| {
            let names = [Some(p.params.card(0)?), Some(p.params.card(1)?), None, None];
            let none = Passive::new(Recipients::Field(own()), ContinuousEffect::NoWeakness);
            Ok(passives(vec![
                none.only_while(PassiveCondition::AllInPlay(names)),
            ]))
        },
    },
    Whole {
        key: "自分の手札の枚数が{n}枚なら、このポケモンがワザを使うためのエネルギーは、\
              無色エネルギー{n}個ぶん少なくなる。",
        build: |p, _| {
            let less = i8::try_from(p.n(1)?)
                .map_err(|_| BuildError::Unsupported("エネルギーの数が多すぎる"))?;
            let hand = PassiveCondition::Hand(HandCondition::OwnExactly(small(p.n(0)?)?));
            Ok(passives(vec![
                this(ContinuousEffect::AttackCost(-less)).only_while(hand),
            ]))
        },
    },
    Whole {
        key: "自分の番に1回使える。コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、\
              バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンを{condition}と{condition}にする。",
        build: |p, v| {
            let coins = v.fresh()?;
            let apply = |index| {
                let condition = p.params.condition(index)?;
                let active = Target::Active(OPPONENT);
                Ok::<_, BuildError>(Effect::apply_condition(active, condition))
            };
            let both = Effect::seq([apply(0)?, apply(1)?]);
            let effect = when_heads(times(1), coins, call_up(v)?.and_then(both));
            let bench = Cond::has_pokemon(PokemonGroup::Bench(OPPONENT), PokemonFilter::Any);
            Ok(once_a_turn(UseEffect::new(effect).when(bench)))
        },
    },
    // 手札の無いプレイヤーは選べない（公式 Q&A のキングドラ「さかまくかいりゅう」）。
    Whole {
        key: "自分の番に1回使える。自分または相手のどちらかを選び、\
              選ばれたプレイヤーは、手札をすべてウラにして切り、山札の下にもどす。\
              その後、選ばれたプレイヤーは山札を{n}枚引く。",
        build: |p, v| {
            let mut renew = |player| {
                let cards = v.fresh()?;
                let hide = Effect::seq([
                    Effect::CollectCards {
                        from: hand_of(player),
                        filter: CardFilter::Any,
                        store: cards,
                    },
                    Effect::ShuffleToDeckBottom { cards },
                ]);
                let effect = hide.and_then(draw(player, Expr::Const(p.n(0)?)));
                Ok::<_, BuildError>((at_least_one(hand(player)), effect))
            };
            let (ours, theirs) = (renew(YOU)?, renew(OPPONENT)?);
            let any = Cond::Or(vec![ours.0.clone(), theirs.0.clone()]);
            Ok(once_a_turn(UseEffect::new(either(ours, theirs)).when(any)))
        },
    },
    Whole {
        key: "自分の番に1回使える。{type}エネルギーがついている自分のバトルポケモンのHPを「{n}」回復し、\
              特殊状態も1つ回復する。",
        build: |p, _| {
            let active = Target::Active(YOU);
            let energy = Expr::EnergiesOf(active, p.params.energy_type(0)?);
            let effect = Effect::seq([
                heal(active, p.n(0)?),
                Effect::RecoverCondition {
                    target: active,
                    condition: None,
                },
            ]);
            let usage = UseEffect::new(effect).when(at_least_one(energy));
            Ok(once_a_turn(usage))
        },
    },
    // つけられない特殊エネルギーも選べ、つけたあとにトラッシュする（公式 Q&A のイオルブ「ジャミングアタッチ」）。
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のトラッシュからエネルギーを{n}枚まで選び、相手のポケモンに好きなようにつける。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let choose = choose(discard_of(OPPONENT), any_energy(), up_to(p.n(0)?), chosen);
            let to = (PokemonGroup::Field(OPPONENT), PokemonFilter::Any);
            Ok(on_evolving(attach_freely(choose, chosen, to, v)?))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手の進化しているベンチポケモンを1匹選び、「進化カード」を1枚はがして退化させる。\
              はがしたカードは、相手の手札にもどす。",
        build: |_, v| {
            let chosen = v.fresh()?;
            let bench = PokemonGroup::Bench(OPPONENT);
            Ok(on_evolving(Effect::seq([
                choose_pokemon(bench, PokemonFilter::Evolved, 1, chosen),
                Effect::Devolve {
                    target: Target::Chosen(chosen),
                    to: Destination::Hand,
                },
            ])))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のポケモン（「{card_name}」をのぞく）を1匹選び、\
              そのポケモンと、ついているすべてのカードを、手札にもどす。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let other = traits(PokemonTraits {
                except_name: Some(p.params.card(0)?),
                ..PokemonTraits::default()
            });
            Ok(on_evolving(Effect::seq([
                choose_pokemon(PokemonGroup::Field(YOU), other, 1, chosen),
                move_to(chosen, Destination::Hand),
            ])))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたときと、\
              このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、それぞれ1回使える。\
              相手の手札からオモテを見ないで1枚選び、トラッシュする。",
        build: |_, v| {
            let evolving = take_unseen(1, Destination::Discard, v)?;
            let knocked_out = take_unseen(1, Destination::Discard, v)?;
            let when = TriggerWhen::KnockedOut {
                pokemon: TriggerPokemon::This,
                when: KnockOutCondition::AttackDamageInActive(DamageCondition::OpponentsPokemon),
            };
            Ok(declared_and_triggered(
                Declared::new(DeclaredWhen::Evolved, evolving),
                Trigger {
                    when,
                    effect: optional(YOU, knocked_out),
                },
            ))
        },
    },
    Whole {
        key: "自分の番に何回でも使える。自分の場のポケモンについているエネルギーを1個選び、\
              自分の別の「れんげき」のポケモンにつけ替える。",
        build: |_, v| {
            let (holders, energy, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let from = CardSource::Attached(Target::Chosen(holders));
            let other = PokemonFilter::OtherWithTag(energy, CardTag::RapidStrike);
            let rapid = PokemonFilter::WithTag(CardTag::RapidStrike);
            let field = PokemonGroup::Field(YOU);
            // 「れんげき」のポケモンが 1 匹だけなら、そのポケモンのエネルギーは、つけ替える先が無い。
            let rapids = Expr::PokemonMatching {
                from: field,
                filter: rapid,
            };
            let several = compare(rapids, Cmp::Ge, 2);
            let holding = |except_tag| {
                traits(PokemonTraits {
                    except_tag,
                    energy: Some(EnergyFilter::Attached),
                    ..PokemonTraits::default()
                })
            };
            let (any, rest) = (holding(None), holding(Some(CardTag::RapidStrike)));
            let collect = |filter| Effect::CollectPokemonMatching {
                from: field,
                filter,
                store: holders,
            };
            let give = Effect::seq([
                if_else(several.clone(), collect(any), collect(rest)),
                choose(from, CardFilter::Any, units(1), energy),
                Effect::ChooseReceiver {
                    energy,
                    from: field,
                    filter: other,
                    store: pokemon,
                },
                attach(energy, Target::Chosen(pokemon)),
            ]);
            let possible = Cond::Or(vec![
                Cond::And(vec![several, Cond::has_pokemon(field, any)]),
                Cond::And(vec![
                    Cond::has_pokemon(field, rapid),
                    Cond::has_pokemon(field, rest),
                ]),
            ]);
            let usage = UseEffect::new(give).when(possible);
            Ok(activated_when(AbilityLimit::Unlimited, usage))
        },
    },
    Whole {
        key: "自分の番に何回でも使える。自分の手札から{type}エネルギーを1枚選び、\
              自分の場にいるワザ「きままにおよぐ」を持つポケモンにつける。",
        build: |p, v| {
            let (energy, pokemon) = (v.fresh()?, v.fresh()?);
            let skill = skill_name_id("きままにおよぐ");
            let skill = skill.ok_or(BuildError::Unsupported("ワザの名前が無い"))?;
            let swims = PokemonFilter::WithSkill(Skill::Attack(skill));
            let field = PokemonGroup::Field(YOU);
            let of_type = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let of_type = of_type.and(CardFilter::AttachableFromHand);
            let give = Effect::seq([
                choose(hand_of(YOU), of_type, exactly(1), energy),
                Effect::ChooseReceiver {
                    energy,
                    from: field,
                    filter: swims,
                    store: pokemon,
                },
                attach(energy, Target::Chosen(pokemon)),
            ]);
            let usage = UseEffect::new(give).when(Cond::has_pokemon(field, swims));
            Ok(activated_when(AbilityLimit::Unlimited, usage))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // --- グッズとサポート ---
    // 「〜の効果によってしか場に出せない」ポケモンは選べない（公式 Q&A のネジキ）。
    Whole {
        key: "自分のトラッシュからたねポケモンを1枚選び、自分の場のたねポケモン1匹と入れ替える\
              （ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。\
              入れ替えたポケモンはトラッシュする。",
        build: |_, v| {
            let (card, pokemon) = (v.fresh()?, v.fresh()?);
            let basic = PokemonFilter::OfStage(Stage::Basic);
            let field = PokemonGroup::Field(YOU);
            let cards = CardFilter::BasicPokemon.and(CardFilter::CanBeBenched);
            let swap = Effect::seq([
                choose(own_discard(), cards.clone(), exactly(1), card),
                choose_pokemon(field, basic, 1, pokemon),
                Effect::ReplaceCard {
                    card,
                    pokemon: Target::Chosen(pokemon),
                },
            ]);
            let possible = Cond::And(vec![
                Cond::has_pokemon(field, basic),
                at_least_one(selectable(own_discard(), cards)),
            ]);
            Ok(UseEffect::new(swap).when(possible).into())
        },
    },
    // のせ替える数を決めてから、1 個ずつのせる先を選ぶ。
    Whole {
        key: "自分の場のポケモン1匹にのっているダメカンを{n}個まで選び、\
              自分の別のポケモンに好きなようにのせ替える。",
        build: |p, v| {
            let (from, to) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let (removed, amount) = remove_up_to(from, p.n(0)?, v)?;
            let put = Effect::seq([
                choose_pokemon(field, PokemonFilter::Other(from), 1, to),
                place(Target::Chosen(to), Expr::Const(1)),
            ]);
            let effect = Effect::seq([
                choose_pokemon(field, PokemonFilter::Damaged, 1, from),
                amount,
                Effect::Repeat {
                    times: Expr::Count(removed),
                    body: Box::new(put),
                },
            ]);
            Ok(UseEffect::new(effect).when(two_on(YOU)).into())
        },
    },
    // 1 枚は必ず選ぶ（公式 Q&A のスマホロトム）。
    Whole {
        key: "自分の山札を上から{n}枚見て、その中からカードを1枚選ぶ。\
              残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。",
        build: |p, v| {
            let (looked, chosen) = (v.fresh()?, v.fresh()?);
            Ok(Effect::seq([
                look_top(YOU, p.n(0)?, looked),
                choose(
                    CardSource::Looked(looked),
                    CardFilter::Any,
                    exactly(1),
                    chosen,
                ),
                Effect::ShuffleDeck { player: YOU },
                move_to(chosen, Destination::DeckTop),
            ])
            .into())
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ自分の山札を上から{n}枚オモテにして、\
              その中にあるポケモンをすべて、相手に見せて、手札に加える。残りのカードは山札にもどして切る。",
        build: |p, v| {
            let mut take = |player| {
                let (shown, pokemon) = (v.fresh()?, v.fresh()?);
                Ok::<_, BuildError>(Effect::seq([
                    show_top(player, p.n(0)?, shown),
                    Effect::CollectCards {
                        from: CardSource::Looked(shown),
                        filter: CardFilter::Pokemon,
                        store: pokemon,
                    },
                    reveal_to(pokemon, Destination::Hand),
                    Effect::ShuffleDeck { player },
                ]))
            };
            Ok(Effect::seq([take(YOU)?, take(OPPONENT)?]).into())
        },
    },
    Whole {
        key: "コインを1回投げオモテなら、自分の山札からたねポケモンを{n}枚選び、ベンチに出す。\
              そして山札を切る。\
              ウラなら、この「{card_name}」はトラッシュせずに、山札の下にもどす。",
        build: |p, v| {
            let coins = v.fresh()?;
            let (basics, to) = (CardFilter::BasicPokemon, Destination::Bench);
            let search = Effect::search_deck(basics, exactly(p.n(0)?), to, v.fresh()?);
            let keep = keep_playing(Destination::DeckBottom, v)?;
            let then = if_else(Cond::heads(coins), search, keep);
            Ok(Effect::seq([flip(times(1), coins), then]).into())
        },
    },
    Whole {
        key: "自分のトラッシュからトレーナーズを1枚選び、相手に見せて、\
              手札に加えて良いかを相手にたずねる。相手が良いなら、選んだカードを手札に加える。\
              良くないなら、選んだカードをトラッシュにもどし、自分の山札を{n}枚引く。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let ask = Effect::ChooseOne {
                chooser: OPPONENT,
                options: vec![
                    move_to(chosen, Destination::Hand),
                    draw(YOU, Expr::Const(p.n(0)?)),
                ],
            };
            Ok(Effect::seq([
                choose(own_discard(), CardFilter::AnyTrainer, exactly(1), chosen),
                Effect::when(paid(chosen), ask),
            ])
            .into())
        },
    },
    Whole {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。\
              追加で、このカードを使うときに、自分の手札を{n}枚トラッシュしてよい。\
              その場合、ベンチに入れ替えたポケモンのHPを「{n}」回復する。",
        build: |p, v| {
            let (cost, benched) = (v.fresh()?, v.fresh()?);
            let bench = Cond::has_pokemon(PokemonGroup::Bench(YOU), PokemonFilter::Any);
            let healed = heal(Target::Chosen(benched), p.n(1)?);
            let switch = switch_and_remember(benched, v)?;
            // 回復できない効果を受けていても、ダメカンがのっていれば払える。
            let damaged = Cond::Matches(Target::Active(YOU), PokemonFilter::Damaged);
            let effect = Effect::seq([
                extra_cost(p.n(0)?, damaged, cost),
                switch.and_then(Effect::when(paid(cost), healed)),
            ]);
            Ok(UseEffect::new(effect).when(bench).into())
        },
    },
    // ダメカンがのっていない水ポケモンでも使える（公式 Q&A のいれかえフロート）。
    Whole {
        key: "自分のバトル場の{type}ポケモンをベンチポケモンと入れ替える。\
              その後、ベンチに入れ替えたポケモンのHPを「{n}」回復する。",
        build: |p, v| {
            let benched = v.fresh()?;
            let typed = PokemonFilter::OfType(p.params.energy_type(0)?);
            let possible = Cond::And(vec![
                Cond::Matches(Target::Active(YOU), typed),
                Cond::has_pokemon(PokemonGroup::Bench(YOU), PokemonFilter::Any),
            ]);
            let switch = switch_and_remember(benched, v)?;
            let healed = heal(Target::Chosen(benched), p.n(0)?);
            Ok(UseEffect::new(switch.and_then(healed))
                .when(possible)
                .into())
        },
    },
    Whole {
        key: "自分のポケモンを1匹選び、HPを「{n}」回復する。\
              その後、そのポケモンについている{type}エネルギーを{n}個選び、トラッシュする。\
              （{type}エネルギーがついていないポケモンには使えない。）",
        build: |p, v| {
            let (chosen, discarded) = (v.fresh()?, v.fresh()?);
            let energy_type = p.params.energy_type(0)?;
            if p.params.energy_type(1)? != energy_type {
                return Err(BuildError::Unsupported("2 つのタイプが違う"));
            }
            let with_energy = traits(PokemonTraits {
                damaged: true,
                energy: Some(EnergyFilter::AtLeast {
                    energy_type,
                    count: 1,
                }),
                ..PokemonTraits::default()
            });
            let discard = Effect::seq([
                choose(
                    CardSource::Attached(Target::Chosen(chosen)),
                    CardFilter::EnergyOf(energy_type),
                    units(p.n(1)?),
                    discarded,
                ),
                move_to(discarded, Destination::Discard),
            ]);
            Ok(Effect::seq([
                choose_pokemon(PokemonGroup::Field(YOU), with_energy, 1, chosen),
                heal(Target::Chosen(chosen), p.n(0)?).and_then(discard),
            ])
            .into())
        },
    },
    Whole {
        key: "自分のポケモンを1匹選ぶ。ウラが出るまでコインを投げ、オモテの数×{n}ダメージぶん、\
              そのポケモンのHPを回復する。",
        build: |p, v| {
            let (chosen, coins) = (v.fresh()?, v.fresh()?);
            Ok(Effect::seq([
                choose_pokemon(PokemonGroup::Field(YOU), PokemonFilter::Damaged, 1, chosen),
                flip(Flips::UntilTails, coins),
                Effect::Heal {
                    target: Target::Chosen(chosen),
                    amount: mul(Expr::Heads(coins), p.n(0)?),
                },
            ])
            .into())
        },
    },
    // 進化させるポケモンは、山札を見る前に決める（公式 Q&A のポケモンブリーダーの育成）。
    Whole {
        key: "自分の場のポケモンを2匹まで選び、そのポケモンから進化するカードを、\
              自分の山札からそれぞれ1枚選び、それぞれにのせて進化させる。そして山札を切る。\
              （最初の自分の番や、出したばかりのポケモンには使えない。）",
        build: |_, v| {
            let (basics, others) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let of = PokemonFilter::EvolvableOfStage;
            let count = |stage| Expr::PokemonMatching {
                from: field,
                filter: of(stage),
            };
            let no_other = Expr::Holds(Box::new(not(at_least_one(count(Stage::Stage1)))));
            let first = Selection::Between(no_other, Expr::Const(2));
            let left = sub(Expr::Const(2), Expr::Count(basics));
            let needed = Expr::Holds(Box::new(not(paid(basics))));
            let effect = Effect::seq([
                pick(field, of(Stage::Basic), first, basics),
                pick(
                    field,
                    of(Stage::Stage1),
                    Selection::Between(needed, left),
                    others,
                ),
                evolve_each(basics, EvolveTiming::ByRule, v)?,
                evolve_each(others, EvolveTiming::ByRule, v)?,
                Effect::ShuffleDeck { player: YOU },
            ]);
            let any = Expr::Add(
                Box::new(count(Stage::Basic)),
                Box::new(count(Stage::Stage1)),
            );
            Ok(UseEffect::new(effect).when(at_least_one(any)).into())
        },
    },
    Whole {
        key: "自分の手札にあるポケモンを{n}枚、相手に見せてから、山札にもどす。\
              その後、自分の山札にあるポケモンを{n}枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |p, v| {
            let returned = v.fresh()?;
            let put_back = Effect::seq([
                choose(
                    hand_of(YOU),
                    CardFilter::Pokemon,
                    exactly(p.n(0)?),
                    returned,
                ),
                reveal_to(returned, Destination::DeckTop),
            ]);
            let search = Effect::search_deck_revealed(
                CardFilter::Pokemon,
                exactly(p.n(1)?),
                Destination::Hand,
                v.fresh()?,
            );
            Ok(put_back.and_then(search).into())
        },
    },
    Whole {
        key: "「クロスシーバー」は、{n}枚同時にしか使えない。（効果は、{n}枚で1回はたらく。）\
              自分のトラッシュからポケモンまたはサポートを{n}枚選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let either = CardFilter::Pokemon.or(CardFilter::Trainer(TrainerKind::Supporter));
            let count = exactly(p.n(2)?);
            let take = move_chosen(own_discard(), either, count, Destination::Hand, v)?;
            together(p, take)
        },
    },
    Whole {
        key: "「クロススイッチャー」は、{n}枚同時にしか使えない。（効果は、{n}枚で1回はたらく。）\
              相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、自分のバトルポケモンをベンチポケモンと入れ替える。",
        build: |p, v| {
            let call = call_up(v)?;
            together(p, call.and_then(Effect::switch_own_active(v.fresh()?)))
        },
    },
    Whole {
        key: "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。\
              自分の山札にあるポケモン・トレーナーズ・基本エネルギーを1枚ずつ、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_, v| {
            let kinds = vec![
                (CardFilter::Pokemon, v.fresh()?),
                (CardFilter::AnyTrainer, v.fresh()?),
                (CardFilter::BasicEnergy, v.fresh()?),
            ];
            let search = Effect::search_deck_one_of_each_revealed(kinds);
            let knocked_out = Cond::KnockedOutLastTurn(YOU);
            Ok(UseEffect::new(search).when(knocked_out).into())
        },
    },
    Whole {
        key: "このカードは、自分の手札を{n}枚トラッシュしなければ使えない。\
              相手の場のポケモンについているエネルギーを、{n}個トラッシュする。",
        build: |p, v| {
            let field = Target::Field(OPPONENT);
            let discard = Effect::discard_energy(field, units(p.n(1)?), v.fresh()?);
            let cost = UseCost::discard_from_hand(small(p.n(0)?)?);
            let any = at_least_one(Expr::Energies(field));
            Ok(UseEffect::new(discard).cost(cost).when(any).into())
        },
    },
    Whole {
        key: "このカードを使ったら、自分の番は終わる。\
              自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、\
              そのポケモンにのせて進化させる。そして山札を切る。\
              （最初の自分の番や、出したばかりのポケモンにも使える。）",
        build: |_, v| {
            let evolve = shuffled(evolve_own_field(|next| next, v)?);
            Ok(Effect::seq([evolve, Effect::EndTurn]).into())
        },
    },
    Whole {
        key: "自分の場のポケモン1匹（「ポケモンEX」をのぞく）から進化するカードを、\
              自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。\
              （最初の自分の番や、出したばかりのポケモンにも使える。）",
        build: |_, v| {
            let (bases, card, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let without = traits(PokemonTraits {
                except_tag: Some(CardTag::OldEx),
                ..PokemonTraits::default()
            });
            let timing = EvolveTiming::AnyTime;
            let next = CardFilter::EvolvesFrom(Target::Chosen(bases), timing);
            // 「ポケモンEX」は名前が違うので、選んだカードへは進化しない
            let into = PokemonFilter::EvolvesInto(card, timing);
            let evolve = Effect::seq([
                Effect::CollectPokemonMatching {
                    from: field,
                    filter: without,
                    store: bases,
                },
                choose(own_deck(), next, exactly(1), card),
                choose_pokemon(field, into, 1, pokemon),
                Effect::Evolve { card, pokemon },
            ]);
            Ok(shuffled(evolve).into())
        },
    },
    Whole {
        key: "エネルギーがついている自分のポケモンを{n}匹まで選び、HPをそれぞれ「{n}」回復する。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let with_energy = traits(PokemonTraits {
                damaged: true,
                energy: Some(EnergyFilter::Attached),
                ..PokemonTraits::default()
            });
            let field = PokemonGroup::Field(YOU);
            Ok(Effect::seq([
                pick(field, with_energy, up_to(p.n(0)?), chosen),
                heal(Target::Chosen(chosen), p.n(1)?),
            ])
            .into())
        },
    },
    Whole {
        key: "コインを1回投げる。オモテなら{n}枚、ウラなら{n}枚、自分の山札を下から見て、\
              その中からカードを1枚選び、手札に加える。残りのカードは山札にもどして切る。",
        build: |p, v| {
            let (coins, looked) = (v.fresh()?, v.fresh()?);
            let count = Expr::Add(
                Box::new(mul(Expr::Heads(coins), p.n(0)?)),
                Box::new(mul(Expr::Tails(coins), p.n(1)?)),
            );
            let from = CardSource::Looked(looked);
            let take = move_chosen(from, CardFilter::Any, exactly(1), Destination::Hand, v)?;
            Ok(UseEffect::new(Effect::seq([
                flip(times(1), coins),
                Effect::LookAtDeckBottom {
                    player: YOU,
                    count,
                    store: looked,
                },
                shuffled(take),
            ]))
            .when(at_least_one(all_cards(own_deck())))
            .into())
        },
    },
    // どうぐを選ばなければ、スタジアムを必ずトラッシュする。
    Whole {
        key: "場にある「ポケモンのどうぐ」または「スタジアム」を、{n}枚までトラッシュする。",
        build: |p, v| {
            let (tools, stadium) = (v.fresh()?, v.fresh()?);
            let attached = CardSource::Tools(Target::BothFields);
            let field = CardSource::Stadium;
            let any = CardFilter::Any;
            let no_stadium = Expr::Holds(Box::new(not(at_least_one(all_cards(field)))));
            let most = Expr::Const(p.n(0)?);
            let none = Expr::Holds(Box::new(not(paid(tools))));
            let left = least(Expr::Const(1), sub(most.clone(), Expr::Count(tools)));
            let possible = Cond::Or(vec![
                at_least_one(all_cards(attached)),
                at_least_one(all_cards(field)),
            ]);
            Ok(UseEffect::new(Effect::seq([
                choose(
                    attached,
                    any.clone(),
                    Selection::Between(no_stadium, most),
                    tools,
                ),
                choose(field, any, Selection::Between(none, left), stadium),
                move_to(tools, Destination::Discard),
                move_to(stadium, Destination::Discard),
            ]))
            .when(possible)
            .into())
        },
    },
    // 歌と「はくしゅ」は、対戦の状態を変えない。
    Whole {
        key: "好きな歌を歌いながら、自分の山札を{n}枚引く。\
              相手は、その歌が上手だと思ったら、はくしゅをしてもよい。",
        build: |p, _| Ok(draw(YOU, Expr::Const(p.n(0)?)).into()),
    },
    Whole {
        key: "手札からカードを{n}枚選んでトラッシュしなければ、このカードは使えない。\
              「カスミのポケモン」が使うワザが対戦ポケモンにダメージを与える時、この番だけ、\
              そのダメージは「+{n}」される。（控えポケモンへのダメージは、そのまま）",
        build: |p, _| {
            let owner = owner_id("カスミ").ok_or(BuildError::Unsupported("持ち主が無い"))?;
            let hers = own().tagged(TagFilter::With(CardTag::OwnedBy(owner)));
            let more = Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: Recipients::Field(hers),
                effect: ContinuousEffect::DamageToOpponentsActive(p.params.signed(1)?),
                duration: Duration::ThisTurn,
                per: None,
            };
            let cost = UseCost::discard_from_hand(small(p.n(0)?)?);
            Ok(UseEffect::new(more).cost(cost).into())
        },
    },
    Whole {
        key: "相手の手札を見る。のぞむなら、その中からサポートを1枚選び、\
              そのサポートの効果を、このカードの効果として使う。",
        build: |_, v| {
            let (seen, card) = (v.fresh()?, v.fresh()?);
            let supporter = CardFilter::Trainer(TrainerKind::Supporter);
            Ok(Effect::seq([
                look_at_hand(seen),
                choose(hand_of(OPPONENT), supporter, up_to(1), card),
                Effect::UseTrainerEffect(card),
            ])
            .into())
        },
    },
    // 追加のコストは、山札が 0 枚なら払えない。トラッシュにサポートが無ければ、追加のコストを払うときだけ使える
    // （公式 Q&A のシロナ&カトレア）。
    Whole {
        key: "自分のトラッシュにあるサポート（「{card_name}」とこのカードの効果でトラッシュされたカードを\
              のぞく）を1枚、相手に見せてから、手札に加える。\
              追加で、このカードを使うときに、自分の手札を{n}枚トラッシュしてよい。\
              その場合、自分の山札を{n}枚引く。",
        build: |p, v| {
            let (cost, chosen) = (v.fresh()?, v.fresh()?);
            let others = CardFilter::Trainer(TrainerKind::Supporter).except(named(p, 0)?);
            let deck = || at_least_one(all_cards(own_deck()));
            let has_supporter = at_least_one(selectable(own_discard(), others.clone()));
            let possible = Cond::Or(vec![
                has_supporter.clone(),
                Cond::And(vec![deck(), compare(hand(YOU), Cmp::Ge, p.n(0)?)]),
            ]);
            let left = others.and(CardFilter::NotChosen(cost));
            let must_pay = pay_from_hand(p.n(0)?, cost);
            Ok(UseEffect::new(Effect::seq([
                if_else(has_supporter, extra_cost(p.n(0)?, deck(), cost), must_pay),
                choose(own_discard(), left, exactly(1), chosen),
                move_to(chosen, Destination::Hand),
                Effect::when(paid(cost), draw(YOU, Expr::Const(p.n(1)?))),
            ]))
            .when(possible)
            .into())
        },
    },
    Whole {
        key: "自分のバトルポケモンのHPを「{n}」回復する。その後、コインを1回投げオモテなら、\
              この「{card_name}」はトラッシュせずに、手札にもどす。",
        build: |p, v| {
            let coins = v.fresh()?;
            let keep = keep_playing(Destination::Hand, v)?;
            let healed = heal(Target::Active(YOU), p.n(0)?);
            Ok(healed.and_then(when_heads(times(1), coins, keep)).into())
        },
    },
    Whole {
        key: "自分の山札から基本エネルギーを{n}枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。\
              追加で、このカードを使うときに、自分の手札を{n}枚トラッシュしてよい。\
              その場合、それぞれちがうタイプのポケモンも{n}枚まで選び、手札に加えられる。",
        build: |p, v| {
            let different = CardFilter::Pokemon.and(CardFilter::DifferentTypeFromPicked);
            let basics = (CardFilter::BasicEnergy, up_to(p.n(0)?));
            let more = vec![(different, up_to(p.n(2)?))];
            search_with_extra_cost(basics, p.n(1)?, more, v)
        },
    },
    Whole {
        key: "自分の山札にある「スタジアム」を{n}枚、相手に見せてから、手札に加える。\
              そして山札を切る。\
              追加で、このカードを使うときに、自分の手札を{n}枚トラッシュしてよい。\
              その場合、「ポケモンのどうぐ」と「特殊エネルギー」も1枚ずつ手札に加えられる。",
        build: |p, v| {
            let stadium = CardFilter::Trainer(TrainerKind::Stadium);
            let more = vec![
                (CardFilter::Trainer(TrainerKind::Tool), exactly(1)),
                (special_energy(), exactly(1)),
            ];
            search_with_extra_cost((stadium, exactly(p.n(0)?)), p.n(1)?, more, v)
        },
    },
    Whole {
        key: "自分の山札にある「ポケモンGX」を{n}枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |p, v| {
            let gx = CardFilter::PokemonWithTag(CardTag::Gx);
            let to = Destination::Hand;
            Ok(Effect::search_deck_revealed(gx, exactly(p.n(0)?), to, v.fresh()?).into())
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚オモテにして、相手にその中からカードを{n}枚選んでもらう。\
              自分は選ばれたカードをトラッシュし、残りのカードは手札に加える。",
        build: |p, v| {
            let (shown, chosen, rest) = (v.fresh()?, v.fresh()?, v.fresh()?);
            Ok(Effect::seq([
                show_top(YOU, p.n(0)?, shown),
                Effect::ChooseCards {
                    chooser: OPPONENT,
                    from: CardSource::Looked(shown),
                    filter: CardFilter::Any,
                    selection: exactly(p.n(1)?),
                    store: chosen,
                },
                move_to(chosen, Destination::Discard),
                Effect::CollectCards {
                    from: CardSource::Looked(shown),
                    filter: CardFilter::Any,
                    store: rest,
                },
                move_to(rest, Destination::Hand),
            ])
            .into())
        },
    },
    // 山札が無くても、手札をトラッシュできる（公式 Q&A のローラースケーター）。
    Whole {
        key: "自分の手札を1枚トラッシュする。その後、山札を{n}枚引く。\
              トラッシュしたカードがエネルギーなら、さらに{n}枚引く。",
        build: |p, v| {
            let discarded = v.fresh()?;
            let discard = Effect::seq([
                choose(hand_of(YOU), CardFilter::Any, exactly(1), discarded),
                move_to(discarded, Destination::Discard),
            ]);
            let energy = at_least_one(Expr::CountOf(discarded, any_energy()));
            let more = Effect::when(energy, draw(YOU, Expr::Const(p.n(1)?)));
            let redraw = Effect::seq([draw(YOU, Expr::Const(p.n(0)?)), more]);
            Ok(discard.and_then(redraw).into())
        },
    },
    // --- スタジアム ---
    // 投げなおせるのは、ワザの効果で投げたコインだけで、同じコインは 1 回だけ（公式 Q&A のルミナスメイズの森）。
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分のポケモンのワザでコインを投げたとき、\
              そのコインの結果をすべてなくし、はじめからコインを投げなおしてよい。",
        build: |_, _| {
            let everyone = FieldFilter::new(Whose::Both, Position::Any);
            Ok(TrainerText::Passives(vec![Passive::new(
                Recipients::Field(everyone),
                ContinuousEffect::ReflipAttackCoins,
            )]))
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の場のポケモンについている「ポケモンのどうぐ」を{n}枚選び、手札にもどしてよい。",
        build: |p, v| {
            let from = CardSource::Tools(Target::Field(YOU));
            let (any, to) = (CardFilter::Any, Destination::Hand);
            let take = move_chosen(from, any, exactly(p.n(0)?), to, v)?;
            Ok(stadium_use(UseEffect::new(take)))
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札を上から{n}枚トラッシュしてよい。\
              その場合、その中にあるグッズをすべて、相手に見せて、手札に加える。",
        build: |p, v| {
            let (discarded, items) = (v.fresh()?, v.fresh()?);
            Ok(stadium_use(UseEffect::new(Effect::seq([
                mill(YOU, Expr::Const(p.n(0)?), discarded),
                Effect::CollectCards {
                    from: CardSource::Chosen(discarded),
                    filter: CardFilter::Trainer(TrainerKind::Item),
                    store: items,
                },
                reveal_to(items, Destination::Hand),
            ]))))
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分の{type}ポケモンと{type}ポケモン全員のHPを、\
              それぞれ「{n}」回復してよい。",
        build: |p, v| {
            let either = v.fresh()?;
            let typed = traits(PokemonTraits {
                energy_type: Some(p.params.energy_type(0)?),
                or_type: Some(p.params.energy_type(1)?),
                ..PokemonTraits::default()
            });
            Ok(stadium_use(UseEffect::new(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(YOU),
                    filter: typed,
                    store: either,
                },
                heal(Target::Chosen(either), p.n(0)?),
            ]))))
        },
    },
    Whole {
        key: "自分の場にポケモンが{n}匹いるプレイヤーは、自分の番ごとに1回、\
              自分のポケモン全員のHPを、それぞれ「{n}」回復してよい。",
        build: |p, _| {
            let field = Target::Field(YOU);
            let full = compare(Expr::PokemonCount(field), Cmp::Eq, p.n(0)?);
            Ok(stadium_use(UseEffect::new(heal(field, p.n(1)?)).when(full)))
        },
    },
    // --- ポケモンのどうぐ ---
    Whole {
        key: "おたがいの番の終わりに、このカードをつけているポケモンにダメカンが{n}個以上のっているなら、\
              そのポケモンのHPを「{n}」回復する。その後、このカードをトラッシュする。",
        build: |p, v| {
            let counters = Expr::DamageCounters(Target::This);
            let hurt = compare(counters, Cmp::Ge, p.n(0)?);
            at_end_of_turn(hurt, heal(Target::This, p.n(1)?), v)
        },
    },
    Whole {
        key: "おたがいの番の終わりに、このカードをつけているポケモンの残りHPが「{n}」以下で\
              ダメカンがのっているなら、そのポケモンのHPを「{n}」回復する。\
              その後、このカードをトラッシュする。",
        build: |p, v| {
            let low = traits(PokemonTraits {
                damaged: true,
                remaining_hp: Some((Cmp::Le, Hp(p.n(0)?))),
                ..PokemonTraits::default()
            });
            let low = Cond::Matches(Target::This, low);
            at_end_of_turn(low, heal(Target::This, p.n(1)?), v)
        },
    },
    Whole {
        key: "おたがいの番の終わりに、このカードをつけているポケモンが特殊状態なら、\
              そのポケモンの特殊状態をすべて回復する。その後、このカードをトラッシュする。",
        build: |_, v| {
            let recover = Effect::RecoverConditions {
                target: Target::This,
            };
            at_end_of_turn(Cond::InCondition(Target::This, None), recover, v)
        },
    },
    Whole {
        key: "このカードをつけている、名前に「エーフィV」または「ブラッキーV」とつくポケモンは、\
              相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |_, _| {
            let none = ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter);
            name_holders(&["エーフィV", "ブラッキーV"], &[none])
        },
    },
    Whole {
        key: "このカードをつけている、名前に「シャワーズV」または「サンダースV」または「ブースターV」\
              とつくポケモンがワザを使うためのエネルギーは、無色エネルギー1個ぶん少なくなる。",
        build: |_, _| {
            let names = ["シャワーズV", "サンダースV", "ブースターV"];
            name_holders(&names, &[ContinuousEffect::AttackCost(-1)])
        },
    },
    Whole {
        key: "このカードをつけている、名前に「リーフィアV」または「グレイシアV」とつくポケモンの\
              にげるためのエネルギーと弱点は、すべてなくなる。",
        build: |_, _| {
            let both = [
                ContinuousEffect::NoRetreatCost,
                ContinuousEffect::NoWeakness,
            ];
            name_holders(&["リーフィアV", "グレイシアV"], &both)
        },
    },
    Whole {
        key: "このカードをつけている「{card_name}」が使うワザの、\
              相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let more = ContinuousEffect::DamageToOpponentsActive(p.params.signed(0)?);
            Ok(held_by(own().named(p.params.card(0)?), &[more]))
        },
    },
    Whole {
        key: "このカードをつけている「{card_name}」の最大HPは「＋{n}」される。",
        build: |p, _| {
            let more = ContinuousEffect::MaxHp(p.params.signed(0)?);
            Ok(held_by(own().named(p.params.card(0)?), &[more]))
        },
    },
    Whole {
        key: "このカードをつけている{type}ポケモンは、\
              相手のポケモンから受けるワザのダメージが「-{n}」され、弱点もなくなる。",
        build: |p, _| {
            let less = ContinuousEffect::DamageTaken {
                amount: -p.params.signed(0)?,
                when: DamageCondition::OpponentsPokemon,
            };
            let typed = own().of_type(p.params.energy_type(0)?);
            Ok(held_by(typed, &[less, ContinuousEffect::NoWeakness]))
        },
    },
    // 受けている効果は残る（上級ガイド p.36）ので、注記で部品は変わらない。
    Whole {
        key: "このカードをつけているポケモンがバトル場にいるかぎり、自分のポケモン全員は、\
              相手のポケモンが使うワザの効果を受けない。（すでに受けている効果は、なくならない。）",
        build: |_, _| {
            let none = ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon);
            let none = Passive::new(Recipients::Field(own()), none);
            Ok(TrainerText::Passives(vec![
                none.only_while(at(Position::Active)),
            ]))
        },
    },
    // ワザを使うのはバトルポケモンなので、つけているポケモンがバトル場にいるあいだ、相手のバトルポケモンが受ける。
    Whole {
        key: "このカードをつけているポケモンが使うワザのダメージで、相手のバトルポケモンの弱点を計算するとき、\
              弱点は「×{n}」としてダメージ計算をする。",
        build: |p, _| {
            let active = FieldFilter::new(Whose::Opponent, Position::Active);
            let rule = ContinuousEffect::WeaknessTimes(p.n(0)?);
            let more = Passive::new(Recipients::Field(active), rule);
            Ok(TrainerText::Passives(vec![
                more.only_while(at(Position::Active)),
            ]))
        },
    },
];
