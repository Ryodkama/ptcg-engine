//! サン＆ムーン期のカードの、残りの 1 枚ずつの文の全体の型（#344）。

use ptcg_cards::parts::{
    AttackText, TrainerText, also_damage_by, before_damage, bonus_damage, declared, effects,
    passives, times_damage, triggered, unprinted,
};
use ptcg_cards::skill_name_id;
use ptcg_engine::{
    Ability, CardFilter, CardSource, CardTag, Cmp, Cond, ContinuousEffect, Declared, DeclaredWhen,
    Destination, Effect, EnergyFilter, Expr, FieldFilter, FieldState, Flips, LastAttacker, Passive,
    PlayerSpec, PokemonFilter, PokemonGroup, PokemonTraits, Position, Recipients, Selection, Skill,
    SpecialCondition, Stage, Target, TrainerKind, Trigger, TriggerPokemon, TriggerWhen, UseEffect,
    Var, Whose,
};

use super::Whole;
use super::decks::{place, small};
use super::pool_attacks::{choose, when_heads};
use super::sun_moon::{KNOCKED_OUT_IN_ACTIVE, all_of, anything, grown, remove_from_play};
use super::sword_shield::{
    attach_freely, collect, compare, either, look_top, matching, mill, move_to, named, once_a_turn,
    optional, paid, pick, remove_up_to, reveal_to, show_top, sub, times, two_on,
};
use super::violet::inherit_energy;
use crate::phrase::cards::put_on_top;
use crate::phrase::field::own_discard;
use crate::phrase::usage::{attach_one_to_each, draw};
use crate::phrase::{
    Bound, BuildError, Vars, at_least_one, attach_to_one_of, choose_pokemon, discard_all, exactly,
    hand, hand_of, indicator, look_at_hand, move_chosen, mul, not, own_deck, return_and_shuffle,
    shuffled, units, up_to,
};
use crate::slot::{any_energy, name_part, special_energy, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;
const OPPONENTS_ACTIVE: Target = Target::Active(OPPONENT);

/// ワザ「●●」を持つこと。
fn having_attack(p: &Bound, index: usize) -> Result<Skill, BuildError> {
    let name = skill_name_id(p.params.card_name(index)?);
    Ok(Skill::Attack(
        name.ok_or(BuildError::Unsupported("一覧に無いワザ"))?,
    ))
}

/// 相手の手札から、オモテを見ないで選ぶ。
fn pick_unseen(count: Expr, store: Var) -> Effect {
    Effect::PickUnseen {
        player: OPPONENT,
        count,
        store,
    }
}

/// 変数 `energies` のエネルギーを、変数 `to` のポケモンにつける。
fn attach(energies: Var, to: Var) -> Effect {
    Effect::AttachEnergy {
        cards: energies,
        to: Target::Chosen(to),
    }
}

/// 相手の場の `filter` のエネルギーを 1 個選び、相手の別のポケモン `to` につけ替える。
fn move_opponents_energy(
    filter: CardFilter,
    to: Var,
    v: &mut Vars,
) -> Result<(Cond, Effect), BuildError> {
    let energy = v.fresh()?;
    let from = CardSource::Attached(Target::Field(OPPONENT));
    let possible = Cond::And(vec![
        two_on(OPPONENT),
        at_least_one(matching(from, filter.clone())),
    ]);
    let field = PokemonGroup::Field(OPPONENT);
    let effect = Effect::seq([
        choose(from, filter, units(1), energy),
        choose_pokemon(field, PokemonFilter::Other(energy), 1, to),
        attach(energy, to),
    ]);
    Ok((possible, effect))
}

/// 相手のバトルポケモンを特殊状態にする。どくは `counters` 個のダメカンをのせる。
fn afflict(condition: SpecialCondition, counters: Option<u8>) -> Effect {
    Effect::ApplyCondition {
        target: OPPONENTS_ACTIVE,
        condition,
        counters,
    }
}

/// 自分の山札から、「」のカードを 1 枚ずつ選び、相手に見せて手札に加える。
fn search_each(p: &Bound, count: usize, v: &mut Vars) -> Result<Effect, BuildError> {
    let kinds = (0..count).map(|index| Ok((named(p, index)?, v.fresh()?)));
    let kinds = kinds.collect::<Result<_, BuildError>>()?;
    Ok(Effect::search_deck_one_of_each_revealed(kinds))
}

pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // --- 条件つきのダメージ ---
    Whole {
        key: "この番、自分の{type}ポケモンのHPを回復していたなら、{n}ダメージ追加。",
        build: |p, v| {
            let own = v.fresh()?;
            let gather = Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: PokemonFilter::OfType(p.params.energy_type(0)?),
                store: own,
            };
            let healed = Cond::Healed(Target::Chosen(own));
            Ok(before_damage(gather).and(bonus_damage(mul(indicator(&healed), p.n(0)?))))
        },
    },
    Whole {
        key: "このポケモンが{condition}なら、{n}ダメージ追加。\
              その後、このポケモンの{condition}を回復する。",
        build: |p, _| {
            let condition = p.params.condition(0)?;
            if p.params.condition(1)? != condition {
                return Err(BuildError::Unsupported("2 つの特殊状態が違う"));
            }
            let sick = Cond::InCondition(Target::This, Some(condition));
            let recover = Effect::RecoverCondition {
                target: Target::This,
                condition: Some(condition),
            };
            Ok(bonus_damage(mul(indicator(&sick), p.n(0)?)).and(effects(recover)))
        },
    },
    Whole {
        key: "このポケモンに、名前に「フェアリーチャーム」とつく「ポケモンのどうぐ」がついているなら、\
              {n}ダメージ追加。",
        build: |p, _| {
            let charm = CardFilter::NameContains(name_part("フェアリーチャーム")?);
            let attached = at_least_one(matching(CardSource::Tools(Target::This), charm));
            Ok(bonus_damage(mul(indicator(&attached), p.n(0)?)))
        },
    },
    // こんらんのウラや、別の名前のワザから写したときは、使ったことにならない（公式 Q&A のオニシズクモ）。
    Whole {
        key: "前の自分の番、自分のポケモンが「{card_name}」を使っていたなら、{n}ダメージ追加。",
        build: |p, _| {
            let used = Cond::AttackedLastTurn {
                player: YOU,
                user: LastAttacker::Any,
                attack: Some(p.params.card_name(0)?.to_owned()),
            };
            Ok(bonus_damage(mul(indicator(&used), p.n(0)?)))
        },
    },
    Whole {
        key: "自分の場のポケモンの数が、相手より少ないなら、その少ない数×{n}ダメージ追加。",
        build: |p, _| {
            let [own, theirs] =
                [YOU, OPPONENT].map(|player| Expr::PokemonCount(Target::Field(player)));
            Ok(bonus_damage(mul(sub(theirs, own), p.n(0)?)))
        },
    },
    Whole {
        key: "相手プレイヤーとジャンケンをし、自分が勝ったなら{n}ダメージ追加。",
        build: |p, v| {
            let won = v.fresh()?;
            let play = Effect::PlayRockPaperScissors { store: won };
            Ok(before_damage(play).and(bonus_damage(mul(Expr::Count(won), p.n(0)?))))
        },
    },
    Whole {
        key: "コインを{n}回投げ、オモテの数×{n}ダメージ。\
              このポケモンに「ポケモンのどうぐ」がついているなら、\
              このワザで投げるコインの数は{n}回になる。",
        build: |p, v| {
            let coins = v.fresh()?;
            let tools = CardSource::Tools(Target::This);
            let flip = Effect::FlipCoins {
                player: YOU,
                flips: Flips::Times(grown(p.n(0)?, p.n(2)?, &anything(tools))?),
                store: coins,
            };
            Ok(before_damage(flip).and(times_damage(Expr::Heads(coins), p.n(1)?)))
        },
    },
    // --- ダメカンと特殊状態 ---
    Whole {
        key: "ダメカン{n}個を、相手のポケモンに好きなようにのせる。\
              相手のサイドの残り枚数が{n}枚なら、のせるダメカンの数は{n}個になる。",
        build: |p, v| {
            let left = compare(Expr::PrizesRemaining(OPPONENT), Cmp::Eq, p.n(1)?);
            let count = grown(p.n(0)?, p.n(2)?, &left)?;
            let field = PokemonGroup::Field(OPPONENT);
            Ok(effects(Effect::distribute_damage_counters(
                field,
                count,
                v.fresh()?,
            )))
        },
    },
    Whole {
        key: "相手のバトルポケモンがどくなら、そのどくでのせるダメカンの数は{n}個になる。",
        build: |p, _| {
            let poisoned = SpecialCondition::Poisoned;
            let stronger = afflict(poisoned, Some(small(p.n(0)?)?));
            let sick = Cond::InCondition(OPPONENTS_ACTIVE, Some(poisoned));
            Ok(effects(Effect::when(sick, stronger)))
        },
    },
    Whole {
        key: "相手のバトルポケモンを{condition}と{condition}にする。\
              のぞむなら、効果を与える前に、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              （新しく出てきたポケモンを{condition}と{condition}にする。）",
        build: |p, v| {
            let conditions = [p.params.condition(0)?, p.params.condition(1)?];
            if conditions != [p.params.condition(2)?, p.params.condition(3)?] {
                return Err(BuildError::Unsupported("前後の特殊状態が違う"));
            }
            let bench = Cond::has_pokemon(PokemonGroup::Bench(OPPONENT), PokemonFilter::Any);
            let call = optional(YOU, Effect::gust_opponent(v.fresh()?));
            let mut steps = vec![Effect::when(bench, call)];
            steps.extend(conditions.map(|condition| afflict(condition, None)));
            Ok(effects(Effect::seq(steps)))
        },
    },
    // つけ替えたエネルギーがトラッシュされても、ダメカンはのせる（公式 Q&A のドククラゲとストロングエネルギー）。
    Whole {
        key: "相手の場のポケモンについているエネルギーを1個、相手の別のポケモンにつけ替える。\
              その後、つけ替えたポケモンにダメカンを{n}個のせる。",
        build: |p, v| {
            let to = v.fresh()?;
            let (possible, moved) = move_opponents_energy(CardFilter::Any, to, v)?;
            let hurt = place(Target::Chosen(to), Expr::Const(p.n(0)?));
            Ok(effects(Effect::when(possible, moved.and_then(hurt))))
        },
    },
    // --- エネルギー ---
    // つける先がいなければ、山札は見ない（公式 Q&A のパチリスとミュウ）。
    Whole {
        key: "自分のベンチにいるワザ「{card_name}」を持つポケモン全員に、\
              山札にある{type}エネルギーを1枚ずつつける。そして山札を切る。",
        build: |p, v| {
            let among = PokemonFilter::WithSkill(having_attack(p, 0)?);
            let bench = PokemonGroup::Bench(YOU);
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let attach = attach_one_to_each(own_deck(), energy, bench, among, v)?;
            Ok(effects(Effect::when(
                Cond::has_pokemon(bench, among),
                shuffled(attach),
            )))
        },
    },
    // 複数個ぶんのエネルギーは、その個数で数える（公式 Q&A のファイヤーとカウンターエネルギー）。
    Whole {
        key: "このポケモンについている{type}エネルギーをすべてトラッシュし、\
              そのエネルギーの数ぶん、相手の山札をトラッシュする。",
        build: |p, v| {
            let energy_type = p.params.energy_type(0)?;
            let (count, energies, top) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let from = CardSource::Attached(Target::This);
            Ok(effects(Effect::seq([
                Effect::SetNumber {
                    value: Expr::EnergiesOf(Target::This, energy_type),
                    store: count,
                },
                discard_all(from, CardFilter::EnergyOf(energy_type), energies),
                mill(OPPONENT, Expr::Count(count), top),
            ])))
        },
    },
    Whole {
        key: "コインを{n}回投げ、オモテの数ぶんまで、自分の山札にある{type}エネルギーを、\
              自分の{kind}1匹につける。そして山札を切る。",
        build: |p, v| {
            let (coins, energies) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let kind = PokemonFilter::WithTag(p.tag(0)?);
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let most = Selection::UpTo(Expr::Heads(coins));
            let attach = Effect::when(paid(energies), attach_to_one_of(energies, field, kind, v)?);
            let search = shuffled(Effect::seq([
                choose(own_deck(), energy, most, energies),
                attach,
            ]));
            let search = Effect::when(Cond::has_pokemon(field, kind), search);
            Ok(effects(when_heads(times(p.n(0)?), coins, search)))
        },
    },
    // --- 手札 ---
    Whole {
        key: "コインを{n}回投げる。1回でもオモテなら、相手の手札を見て、\
              オモテの数ぶんのカードを、相手の山札にもどして切る。",
        build: |p, v| {
            let (coins, seen, returned) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let count = Selection::Exactly(Expr::Heads(coins));
            let back = Effect::seq([
                look_at_hand(seen),
                choose(hand_of(OPPONENT), CardFilter::Any, count, returned),
                return_and_shuffle(OPPONENT, returned),
            ]);
            Ok(effects(when_heads(times(p.n(0)?), coins, back)))
        },
    },
    // 手札と山札とエネルギーは、どれかが無くても、残りをトラッシュする（公式 Q&A のベロベルト）。
    Whole {
        key: "相手の手札からオモテを見ないで1枚トラッシュし、相手の山札を上から1枚トラッシュし、\
              相手のバトルポケモンについているエネルギーを、1個トラッシュする。",
        build: |_, v| {
            let (unseen, top, energy) = (v.fresh()?, v.fresh()?, v.fresh()?);
            Ok(effects(Effect::seq([
                pick_unseen(Expr::Const(1), unseen),
                move_to(unseen, Destination::Discard),
                mill(OPPONENT, Expr::Const(1), top),
                Effect::discard_energy(OPPONENTS_ACTIVE, units(1), energy),
            ])))
        },
    },
    Whole {
        key: "相手の手札からオモテを見ないで、1枚トラッシュする。\
              この番、このポケモンが「{card_name}」から進化していたなら、さらに1枚トラッシュする。",
        build: |p, v| {
            let unseen = v.fresh()?;
            let evolved = Cond::EvolvedFrom(Target::This, p.params.card(0)?);
            Ok(effects(Effect::seq([
                pick_unseen(grown(1, 2, &evolved)?, unseen),
                move_to(unseen, Destination::Discard),
            ])))
        },
    },
    Whole {
        key: "自分の手札にある「{card_name}」を好きなだけトラッシュし、その枚数×{n}ダメージ。",
        build: |p, v| {
            let cards = v.fresh()?;
            let discard = Effect::seq([
                choose(hand_of(YOU), named(p, 0)?, Selection::AnyNumber, cards),
                move_to(cards, Destination::Discard),
            ]);
            Ok(before_damage(discard).and(times_damage(Expr::Count(cards), p.n(0)?)))
        },
    },
    // 見せる枚数は選べる（公式 Q&A のミルタンク）。
    Whole {
        key: "自分の手札にある「{card_name}」を好きなだけ相手に見せて、その枚数×{n}ダメージ。",
        build: |p, v| {
            let cards = v.fresh()?;
            let show = Effect::seq([
                choose(hand_of(YOU), named(p, 0)?, Selection::AnyNumber, cards),
                Effect::Reveal { cards },
            ]);
            Ok(before_damage(show).and(times_damage(Expr::Count(cards), p.n(0)?)))
        },
    },
    Whole {
        key: "自分の手札にある「ポケモンのどうぐ」を、1枚トラッシュする。\
              トラッシュできないなら、このワザは失敗。",
        build: |_, v| {
            let tool = v.fresh()?;
            let kind = CardFilter::Trainer(TrainerKind::Tool);
            Ok(before_damage(Effect::seq([
                choose(hand_of(YOU), kind, exactly(1), tool),
                Effect::when(not(paid(tool)), Effect::FailAttack),
                move_to(tool, Destination::Discard),
            ])))
        },
    },
    // --- 山札とトラッシュ ---
    // 見たカードは相手に見せない（公式 Q&A のシロデスナGX）。
    Whole {
        key: "相手の山札を上から{n}枚見て、その中にあるポケモンを好きなだけトラッシュし、\
              その枚数×{n}ダメージ。残りのカードは山札にもどして切る。",
        build: |p, v| {
            let (looked, pokemon) = (v.fresh()?, v.fresh()?);
            let from = CardSource::Looked(looked);
            Ok(before_damage(Effect::seq([
                look_top(OPPONENT, p.n(0)?, looked),
                choose(from, CardFilter::Pokemon, Selection::AnyNumber, pokemon),
                move_to(pokemon, Destination::Discard),
                Effect::ShuffleDeck { player: OPPONENT },
            ]))
            .and(times_damage(Expr::Count(pokemon), p.n(1)?)))
        },
    },
    // 水エネルギーが無くても山札は切る（公式 Q&A のギャラドス）。
    Whole {
        key: "自分の山札を上から{n}枚オモテにする。その中にある{type}エネルギーの数×{n}ダメージ追加し、\
              その{type}エネルギーを山札にもどして切る。残りのカードはトラッシュする。",
        build: |p, v| {
            let energy_type = p.params.energy_type(0)?;
            if p.params.energy_type(1)? != energy_type {
                return Err(BuildError::Unsupported("2 つのタイプが違う"));
            }
            let energy = CardFilter::EnergyOf(energy_type);
            let (shown, rest) = (v.fresh()?, v.fresh()?);
            let count = Expr::CountOf(shown, energy.clone());
            let finish = Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Looked(shown),
                    filter: CardFilter::Any.except(energy),
                    store: rest,
                },
                move_to(rest, Destination::Discard),
                Effect::ShuffleDeck { player: YOU },
            ]);
            Ok(before_damage(show_top(YOU, p.n(0)?, shown))
                .and(bonus_damage(mul(count, p.n(1)?)))
                .and(effects(finish)))
        },
    },
    Whole {
        key: "自分のトラッシュにある「{card_name}」から進化するポケモンを好きなだけ、ベンチに出す。",
        build: |p, v| {
            let evolutions = CardFilter::EvolvesFromCard(p.params.card(0)?);
            let kind = evolutions.and(CardFilter::CanBeBenched);
            let most = Selection::AnyNumber.at_most(Expr::BenchRoom(YOU));
            let to = Destination::Bench;
            Ok(effects(move_chosen(own_discard(), kind, most, to, v)?))
        },
    },
    // 2 枚以上あれば、必ず 2 枚選ぶ（公式 Q&A のチラチーノ）。
    Whole {
        key: "自分のトラッシュにある好きなカードを{n}枚選び、相手に見せてから、\
              手札に加えて良いかを相手にたずねる。相手が良いなら、選んだカードを手札に加える。\
              良くないなら、選んだカードをトラッシュにもどし、相手のバトルポケモンに{n}ダメージ。",
        build: |p, v| {
            let (chosen, refused) = (v.fresh()?, v.fresh()?);
            let refuse = Effect::SetNumber {
                value: Expr::Const(1),
                store: refused,
            };
            let ask = Effect::ChooseOne {
                chooser: OPPONENT,
                options: vec![move_to(chosen, Destination::Hand), refuse],
            };
            let amount = mul(Expr::Count(refused), p.n(1)?);
            let ask = Effect::seq([
                choose(own_discard(), CardFilter::Any, exactly(p.n(0)?), chosen),
                Effect::when(paid(chosen), ask),
            ]);
            Ok(before_damage(ask)
                .and(also_damage_by(OPPONENTS_ACTIVE, amount))
                .and(unprinted()))
        },
    },
    Whole {
        key: "自分の山札にある「{card_name}」「{card_name}」「{card_name}」を1枚ずつ、ベンチに出す。\
              そして山札を切る。",
        build: |p, v| {
            let one = Expr::Min(Box::new(Expr::Const(1)), Box::new(Expr::BenchRoom(YOU)));
            let mut steps = Vec::new();
            for index in 0..3 {
                let (kind, count) = (named(p, index)?, Selection::Exactly(one.clone()));
                steps.push(move_chosen(own_deck(), kind, count, Destination::Bench, v)?);
            }
            Ok(effects(shuffled(Effect::seq(steps))))
        },
    },
    // 1 種類だけを選んでもよい（公式 Q&A のミニリュウ）。
    Whole {
        key: "自分の山札にある「{card_name}」「{card_name}」「{card_name}」を1枚ずつ、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |p, v| Ok(effects(search_each(p, 3, v)?)),
    },
];

pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    // --- 決まった行動のあとに使う ---
    Whole {
        key: "自分の番に、このポケモンがバトル場にいるなら、\
              自分の手札から{type}エネルギーをこのポケモンにつけるたび、1回使える。\
              相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |p, v| {
            let when = DeclaredWhen::EnergyOfAttached(p.params.energy_type(0)?);
            let call = Declared::new(when, Effect::gust_opponent(v.fresh()?));
            Ok(declared(call.when(Cond::IsActive(Target::This))))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のバトルポケモンをどくとマヒにする。このどくでのせるダメカンの数は{n}個になる。",
        build: |p, _| {
            let poison = afflict(SpecialCondition::Poisoned, Some(small(p.n(0)?)?));
            let paralyze = afflict(SpecialCondition::Paralyzed, None);
            let both = Effect::seq([poison, paralyze]);
            Ok(declared(Declared::new(DeclaredWhen::Evolved, both)))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の場のポケモンについている{type}エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつけ替える。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let from = CardSource::Attached(Target::Field(YOU));
            let pick = choose(from, energy, Selection::AnyNumber, chosen);
            let own = (PokemonGroup::Field(YOU), PokemonFilter::Any);
            let moved = attach_freely(pick, chosen, own, v)?;
            Ok(declared(Declared::new(DeclaredWhen::Evolved, moved)))
        },
    },
    // --- エネルギー ---
    // 選べるポケモンが足りなくても使える（公式 Q&A のカプ・コケコ◇）。
    Whole {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。\
              自分のベンチポケモン{n}匹に、トラッシュにある{type}エネルギーを1枚ずつつける。\
              その後、このカードをロストゾーンに置く。（ついているカードは、すべてトラッシュする。）",
        build: |p, v| {
            let (energies, pokemon) = (v.fresh()?, v.fresh()?);
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let bench = PokemonGroup::Bench(YOU);
            let count = Expr::Min(
                Box::new(Expr::Const(p.n(0)?)),
                Box::new(Expr::PokemonCount(Target::Bench(YOU))),
            );
            let each = Selection::Exactly(Expr::Count(energies));
            let attach = Effect::seq([
                choose(
                    own_discard(),
                    energy.clone(),
                    Selection::Exactly(count),
                    energies,
                ),
                pick(bench, PokemonFilter::Any, each, pokemon),
                Effect::AttachEnergyToEach {
                    cards: energies,
                    to: pokemon,
                },
            ]);
            let gone = Effect::LosePokemon {
                target: Target::This,
                card_only: true,
            };
            let possible = Cond::And(vec![
                not(Cond::IsActive(Target::This)),
                at_least_one(matching(own_discard(), energy)),
            ]);
            Ok(once_a_turn(
                UseEffect::new(attach.and_then(gone)).when(possible),
            ))
        },
    },
    Whole {
        key: "このポケモンが、バトル場で相手のワザのダメージを受けてきぜつしたとき、\
              このポケモンについている基本エネルギーを{n}枚まで、\
              自分のベンチポケモンに好きなようにつけ替える。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let from = CardSource::Attached(Target::This);
            let pick = choose(from, CardFilter::BasicEnergy, up_to(p.n(0)?), chosen);
            let bench = (PokemonGroup::Bench(YOU), PokemonFilter::Any);
            Ok(triggered(Trigger {
                when: KNOCKED_OUT_IN_ACTIVE,
                effect: attach_freely(pick, chosen, bench, v)?,
            }))
        },
    },
    // ベンチのポケモンがきぜつしたときも、同時にきぜつした 1 匹ごとにも使える（公式 Q&A のランターン）。
    Whole {
        key: "自分のポケモンが、相手のワザのダメージを受けてきぜつするたび、1回使える。\
              きぜつしたポケモンについていた基本エネルギーを1枚、このポケモンにつけ替える。",
        build: |_, v| {
            let own = TriggerPokemon::Field(Whose::Own);
            Ok(triggered(inherit_energy(own, CardFilter::BasicEnergy, v)?))
        },
    },
    Whole {
        key: "自分の場に「{card_name}」がいるなら、自分の番に1回使える。\
              自分の山札にあるエネルギーを{n}枚まで、\
              自分の場の「{card_name}」または「{card_name}」に好きなようにつける。そして山札を切る。",
        build: |p, v| {
            let energies = v.fresh()?;
            let field = PokemonGroup::Field(YOU);
            let partner = PokemonFilter::SameName(p.params.card(0)?);
            let among = traits(PokemonTraits {
                name: Some(p.params.card(1)?),
                or_name: Some(p.params.card(2)?),
                ..PokemonTraits::default()
            });
            let search = choose(own_deck(), any_energy(), up_to(p.n(0)?), energies);
            let attach = attach_freely(search, energies, (field, among), v)?;
            let possible = Cond::And(vec![
                Cond::has_pokemon(field, partner),
                anything(own_deck()),
            ]);
            Ok(once_a_turn(UseEffect::new(shuffled(attach)).when(possible)))
        },
    },
    // つける先を先に選び、そのポケモンについているエネルギーは選ばせない。
    Whole {
        key: "自分の番に1回使える。自分のポケモンについているエネルギーを1個、\
              自分の場の「{card_name}」につけ替える。",
        build: |p, v| {
            let (to, pool, own, energy) = (v.fresh()?, v.fresh()?, v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let named = PokemonFilter::SameName(p.params.card(0)?);
            let gather = |target, store| Effect::CollectCards {
                from: CardSource::Attached(target),
                filter: CardFilter::Any,
                store,
            };
            let effect = Effect::seq([
                choose_pokemon(field, named, 1, to),
                gather(Target::Field(YOU), pool),
                gather(Target::Chosen(to), own),
                Effect::Exclude {
                    cards: own,
                    from: pool,
                },
                choose(
                    CardSource::Chosen(pool),
                    CardFilter::Any,
                    exactly(1),
                    energy,
                ),
                attach(energy, to),
            ]);
            let several = Expr::PokemonMatching {
                from: field,
                filter: named,
            };
            let possible = Cond::Or(vec![
                at_least_one(Expr::Energies(Target::FieldExceptThis(YOU))),
                Cond::And(vec![
                    compare(several, Cmp::Ge, 2),
                    at_least_one(Expr::Energies(Target::This)),
                ]),
            ]);
            Ok(once_a_turn(UseEffect::new(effect).when(possible)))
        },
    },
    // --- 山札と手札 ---
    Whole {
        key: "後攻プレイヤーの最初の自分の番にだけ1回使える。\
              自分の山札にある「{card_name}」「{card_name}」を1枚ずつ、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |p, v| {
            let search = UseEffect::new(search_each(p, 2, v)?);
            Ok(once_a_turn(search.when(Cond::SecondPlayersFirstTurn)))
        },
    },
    Whole {
        key: "自分の番に1回使える。自分の山札にあるワザ「{card_name}」を持つポケモンを1枚、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |p, v| {
            let kind = CardFilter::Pokemon.and(CardFilter::WithSkill(having_attack(p, 0)?));
            let to = Destination::Hand;
            let search = Effect::search_deck_revealed(kind, exactly(1), to, v.fresh()?);
            Ok(once_a_turn(
                UseEffect::new(search).when(anything(own_deck())),
            ))
        },
    },
    // 必ず 1 枚出す。相手のベンチに空きか手札が無ければ、使えず、手札も見られない（公式 Q&A のヨノワール）。
    Whole {
        key: "自分の番に1回使える。相手の手札を見て、その中にあるたねポケモンを1枚、相手のベンチに出す。\
              その後、そのポケモンにダメカンを{n}個のせる。",
        build: |p, v| {
            let (seen, card) = (v.fresh()?, v.fresh()?);
            let basic = CardFilter::BasicPokemon.and(CardFilter::CanBeBenched);
            let bench = Effect::seq([
                look_at_hand(seen),
                choose(hand_of(OPPONENT), basic, exactly(1), card),
                move_to(card, Destination::Bench),
            ]);
            let hurt = place(Target::Chosen(card), Expr::Const(p.n(0)?));
            let effect = bench.and_then(Effect::when(paid(card), hurt));
            let possible = Cond::And(vec![
                at_least_one(Expr::BenchRoom(OPPONENT)),
                at_least_one(hand(OPPONENT)),
            ]);
            Ok(once_a_turn(UseEffect::new(effect).when(possible)))
        },
    },
    // --- このポケモンをもどす ---
    // 入れ替えられなければ、このポケモンももどさない（公式 Q&A のフィオネと隠密フード）。
    Whole {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。\
              相手のバトルポケモンをベンチポケモンと入れ替える（バトル場に出すポケモンは相手が選ぶ）。\
              その後、このポケモンについているカードをすべてトラッシュし、\
              このポケモンを山札の下にもどす。",
        build: |_, v| {
            let (tools, energies, this) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let strip = |from, store| discard_all(from, CardFilter::Any, store);
            let back = Effect::seq([
                strip(CardSource::Tools(Target::This), tools),
                strip(CardSource::Attached(Target::This), energies),
                collect(Target::This, this),
                move_to(this, Destination::DeckBottom),
            ]);
            let switch = Effect::switch_opponent_active(v.fresh()?);
            let bench = PokemonGroup::Bench(OPPONENT);
            let possible = Cond::And(vec![
                not(Cond::IsActive(Target::This)),
                Cond::has_pokemon(bench, PokemonFilter::Any),
            ]);
            Ok(once_a_turn(
                UseEffect::new(switch.and_then(back)).when(possible),
            ))
        },
    },
    // 使えない番は、たねポケモンが進化できない番と同じ。ほかにポケモンがいなくても使える（公式 Q&A のヨワシ）。
    Whole {
        key: "自分の番に1回使える（最初の自分の番と、このポケモンを場に出した番はのぞく）。\
              このポケモンについているカードをすべてトラッシュし、このポケモンを手札にもどす。",
        build: |_, _| {
            let back = Effect::ReturnToHand {
                target: Target::This,
            };
            let in_time = PokemonFilter::EvolvableOfStage(Stage::Basic);
            Ok(once_a_turn(
                UseEffect::new(back).when(Cond::Matches(Target::This, in_time)),
            ))
        },
    },
    // --- いるかぎり働く ---
    Whole {
        key: "このポケモンがいるかぎり、ダメカンがのっている相手のポケモンと、\
              そのポケモンについているすべてのカードは、手札にもどせない。",
        build: |_, _| {
            let damaged = FieldFilter {
                state: Some(FieldState::CountersAtLeast(1)),
                ..FieldFilter::new(Whose::Opponent, Position::Any)
            };
            let stays = ContinuousEffect::CannotReturnToHand;
            Ok(passives(vec![Passive::new(
                Recipients::Field(damaged),
                stays,
            )]))
        },
    },
    Whole {
        key: "このポケモンがねむりのとき、ポケモンチェックで、\
              このポケモンがねむりから回復しなかったなら、\
              相手のバトルポケモンに、ダメカンを{n}個のせる。",
        build: |p, _| {
            Ok(triggered(Trigger {
                when: TriggerWhen::StayedAsleep,
                effect: place(OPPONENTS_ACTIVE, Expr::Const(p.n(0)?)),
            }))
        },
    },
];

pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // 効果を受けないポケモンも、のせ替える先に選べる（公式 Q&A のギーマとキバゴ）。
    Whole {
        key: "相手の場のポケモン1匹にのっているダメカンを{n}個まで、\
              相手の別のポケモン1匹にのせ替える。",
        build: |p, v| {
            let (from, to) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(OPPONENT);
            let (removed, amount) = remove_up_to(from, p.n(0)?, v)?;
            let possible = Cond::And(vec![
                two_on(OPPONENT),
                Cond::has_pokemon(field, PokemonFilter::Damaged),
            ]);
            Ok(UseEffect::new(Effect::seq([
                choose_pokemon(field, PokemonFilter::Damaged, 1, from),
                choose_pokemon(field, PokemonFilter::Other(from), 1, to),
                amount,
                place(Target::Chosen(to), Expr::Count(removed)),
            ]))
            .when(possible)
            .into())
        },
    },
    Whole {
        key: "このカードは、自分の手札にある{type}ポケモンを1枚トラッシュしなければ使えない。\
              相手の場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」と\
              場に出ている「スタジアム」の中から、1枚トラッシュする。",
        build: |p, v| {
            let kind = CardFilter::PokemonOfType(p.params.energy_type(0)?);
            let held = at_least_one(matching(hand_of(YOU), kind.clone()));
            let discard = Destination::Discard;
            let pay = move_chosen(hand_of(YOU), kind, all_of(1), discard, v)?;
            let remove = remove_from_play(discard, v)?;
            Ok(UseEffect::new(Effect::seq([pay, remove.effect]))
                .when(Cond::And(vec![held, remove.condition]))
                .into())
        },
    },
    Whole {
        key: "相手の場のポケモンについている特殊エネルギーを1個、相手の別のポケモンにつけ替える。",
        build: |_, v| {
            let to = v.fresh()?;
            let (possible, moved) = move_opponents_energy(special_energy(), to, v)?;
            Ok(UseEffect::new(moved).when(possible).into())
        },
    },
    Whole {
        key: "自分の場のTAGTEAMのポケモン1匹についているエネルギーを{n}個まで、\
              自分の別のポケモン1匹につけ替える。",
        build: |p, v| {
            let (from, to, energies) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let team = traits(PokemonTraits {
                tag: Some(CardTag::TagTeam),
                energy: Some(EnergyFilter::Attached),
                ..PokemonTraits::default()
            });
            let attached = CardSource::Attached(Target::Chosen(from));
            let most = Selection::UpToUnits(Expr::Const(p.n(0)?));
            let possible = Cond::And(vec![two_on(YOU), Cond::has_pokemon(field, team)]);
            Ok(UseEffect::new(Effect::seq([
                choose_pokemon(field, team, 1, from),
                choose_pokemon(field, PokemonFilter::Other(from), 1, to),
                choose(attached, CardFilter::Any, most, energies),
                attach(energies, to),
            ]))
            .when(possible)
            .into())
        },
    },
    Whole {
        key: "自分の山札にある基本エネルギーを1枚、\
              自分の場のポケモンについているエネルギー1枚とつけ替え、\
              ついていたエネルギーを山札にもどして切る。",
        build: |_, v| {
            let (pokemon, old, new) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let energized = traits(PokemonTraits {
                energy: Some(EnergyFilter::Attached),
                ..PokemonTraits::default()
            });
            let attached = CardSource::Attached(Target::Chosen(pokemon));
            let swap = Effect::seq([move_to(old, Destination::DeckTop), attach(new, pokemon)]);
            let effect = shuffled(Effect::seq([
                choose_pokemon(field, energized, 1, pokemon),
                choose(attached, CardFilter::Any, exactly(1), old),
                choose(own_deck(), CardFilter::BasicEnergy, exactly(1), new),
                Effect::when(paid(new), swap),
            ]));
            let possible = Cond::And(vec![
                Cond::has_pokemon(field, energized),
                anything(own_deck()),
            ]);
            Ok(UseEffect::new(effect).when(possible).into())
        },
    },
    // 山札を選んだら、無くてもトラッシュからは選べない（公式 Q&A の化石発掘マップ）。
    Whole {
        key: "自分の山札またはトラッシュのどちらかを選ぶ。\
              その中にある「{card_name}」を1枚、相手に見せてから、手札に加える。\
              山札を見たなら、山札を切る。",
        build: |p, v| {
            let card = named(p, 0)?;
            let to = Destination::Hand;
            let search = Effect::search_deck_revealed(card.clone(), exactly(1), to, v.fresh()?);
            let in_discard = at_least_one(matching(own_discard(), card.clone()));
            let taken = v.fresh()?;
            let take = Effect::seq([
                choose(own_discard(), card, exactly(1), taken),
                reveal_to(taken, to),
            ]);
            let deck = anything(own_deck());
            let possible = Cond::Or(vec![deck.clone(), in_discard.clone()]);
            Ok(UseEffect::new(either((deck, search), (in_discard, take)))
                .when(possible)
                .into())
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚見る。その中にある{cards}を1枚、相手に見せてから、\
              手札に加えてよい。残りのカードは、好きな順番に入れ替えて、山札の上にもどす。",
        build: |p, v| {
            let (looked, taken, ordered) = (v.fresh()?, v.fresh()?, v.fresh()?);
            Ok(UseEffect::new(Effect::seq([
                look_top(YOU, p.n(0)?, looked),
                choose(CardSource::Looked(looked), p.cards(0)?, up_to(1), taken),
                reveal_to(taken, Destination::Hand),
                put_on_top(looked, ordered),
            ]))
            .when(anything(own_deck()))
            .into())
        },
    },
    // --- 相手の手札 ---
    // 見たカードは相手の手札にあるので、相手にも見えるとしてよい。
    Whole {
        key: "相手の手札からオモテを見ないで1枚選び、オモテを見る。\
              そのカードがサポートなら、トラッシュする。サポートでないなら、もとの手札にもどす。",
        build: |_, v| {
            let card = v.fresh()?;
            let supporter = CardFilter::Trainer(TrainerKind::Supporter);
            let discard = Effect::when(
                at_least_one(Expr::CountOf(card, supporter)),
                move_to(card, Destination::Discard),
            );
            Ok(UseEffect::new(Effect::seq([
                pick_unseen(Expr::Const(1), card),
                Effect::Reveal { cards: card },
                discard,
            ]))
            .when(at_least_one(hand(OPPONENT)))
            .into())
        },
    },
    // 相手の手札が無くても使え、山札を切る（公式 Q&A ののぞきみレッドカード）。
    Whole {
        key: "相手の手札を見る。のぞむなら、相手に相手自身の手札を数えさせたあと、\
              すべて山札にもどして切らせる。その場合、相手はもどした枚数ぶん山札を引く。",
        build: |_, v| {
            let (seen, count) = (v.fresh()?, v.fresh()?);
            let redraw = Effect::seq([
                Effect::SetNumber {
                    value: hand(OPPONENT),
                    store: count,
                },
                Effect::ShuffleHandIntoDeck { player: OPPONENT },
                draw(OPPONENT, Expr::Count(count)),
            ]);
            Ok(Effect::seq([look_at_hand(seen), optional(YOU, redraw)]).into())
        },
    },
];
