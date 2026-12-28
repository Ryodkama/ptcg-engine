//! SV3 から SV4 のカードの、効果文の全体の型（[`super`]）。

use ptcg_cards::parts::{
    AttackText, TrainerText, activated_when, also_damage_by, alternate_cost, before_damage,
    bonus_damage, declared, effects, passives, triggered, unprinted,
};
use ptcg_engine::{
    Ability, AbilityLimit, AttackerKind, CardFilter, CardSource, CardZone, Cmp, Cond,
    ConditionImmunity, ContinuousEffect, DamageCondition, DamageSpec, Declared, DeclaredWhen,
    Destination, Duration, Effect, EnergyFilter, Expr, FieldFilter, FieldState, Flips, Hp,
    KnockOutCondition, Passive, PassiveCondition, PlayerSpec, PokemonAction, PokemonFilter,
    PokemonGroup, PokemonTraits, Position, PrizeChange, Recipients, Selection, SpecialCondition,
    Target, TrainerKind, Trigger, TriggerPokemon, TriggerWhen, UseEffect, Var, Whose,
};

use super::decks::{discard_from_hand, draw, place, small};
use super::pool_attacks::{attach, attach_freely, choose, choose_by, move_to, when_heads};
use super::{Whole, draw_up_to};
use crate::phrase::field::own_discard;
use crate::phrase::usage::attach_one_to_each;
use crate::phrase::{
    Bound, BuildError, Vars, all_cards, at_least_one, choose_pokemon, discard_all, exactly, hand,
    hand_of, indicator, look_at_hand, mul, own_deck, return_and_shuffle, units, up_to,
};
use crate::slot::{any_energy, evolved, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;
/// ねむりの効果文が決める、ポケモンチェックで投げるコインの数。
const TWO_COINS: Option<u8> = Some(2);

fn is_active() -> PassiveCondition {
    PassiveCondition::Holder(FieldFilter::new(Whose::Own, Position::Active))
}

fn at_least(count: Expr, n: u16) -> Cond {
    Cond::Compare(count, Cmp::Ge, Expr::Const(n))
}

fn sub(a: Expr, b: Expr) -> Expr {
    Expr::Sub(Box::new(a), Box::new(b))
}

fn look_at_top(count: u16, store: Var) -> Effect {
    Effect::LookAtDeckTop {
        player: YOU,
        count: Expr::Const(count),
        store,
    }
}

fn flip_once(store: Var) -> Effect {
    Effect::FlipCoins {
        player: YOU,
        flips: Flips::Times(Expr::Const(1)),
        store,
    }
}

fn optional(effect: Effect) -> Effect {
    Effect::Optional {
        chooser: YOU,
        effect: Box::new(effect),
    }
}

/// `target` をねむりにし、コインを 2 回投げてすべてオモテでなければ回復しないようにする。
fn deep_sleep(p: &Bound, target: Target) -> Result<AttackText, BuildError> {
    let condition = p.params.condition(0)?;
    if condition != SpecialCondition::Asleep || p.params.condition(1)? != condition {
        return Err(BuildError::Unsupported(
            "コインの数が変わるのは、ねむりだけ",
        ));
    }
    Ok(effects(Effect::ApplyCondition {
        target,
        condition,
        counters: TWO_COINS,
    }))
}

/// 自分の山札の上の `looks` 枚を見て、手札に加えるか、トラッシュして `draws` 枚引く。引けなくても、トラッシュを
/// 選べる（公式 Q&A のヨクバリスex）。
fn take_or_redraw(looks: u16, draws: u16, v: &mut Vars) -> Result<Effect, BuildError> {
    let top = v.fresh()?;
    let options = vec![
        move_to(top, Destination::Hand),
        Effect::seq([move_to(top, Destination::Discard), draw(draws)]),
    ];
    let pick = Effect::ChooseOne {
        chooser: YOU,
        options,
    };
    Ok(Effect::seq([
        look_at_top(looks, top),
        Effect::when(at_least_one(Expr::Count(top)), pick),
    ]))
}

/// コインを 1 回投げ、オモテなら `heads`、ウラなら `tails` のカードを山札から手札に加える。
fn search_by_coin(
    heads: (CardFilter, Selection),
    tails: (CardFilter, Selection),
    v: &mut Vars,
) -> Result<TrainerText, BuildError> {
    let (coin, chosen) = (v.fresh()?, v.fresh()?);
    let search = |(filter, selection)| {
        let to = Destination::Hand;
        Box::new(Effect::search_deck_revealed(filter, selection, to, chosen))
    };
    let by_coin = Effect::If {
        cond: Cond::heads(coin),
        then: search(heads),
        otherwise: Some(search(tails)),
    };
    Ok(Effect::seq([flip_once(coin), by_coin]).into())
}

/// `player` が、自身のトラッシュのたねポケモンを 1 枚選び、自身のベンチに出す。
fn revive_own_basic(player: PlayerSpec, v: &mut Vars) -> Result<Effect, BuildError> {
    let chosen = v.fresh()?;
    let from = CardSource::Zone {
        player,
        zone: CardZone::Discard,
    };
    let basics = CardFilter::BasicPokemon.and(CardFilter::CanBeBenched);
    Ok(Effect::when(
        at_least_one(Expr::BenchRoom(player)),
        Effect::seq([
            choose_by(player, from, basics, exactly(1), chosen),
            move_to(chosen, Destination::Bench),
        ]),
    ))
}

/// このポケモンに、「」の名前の「ポケモンのどうぐ」がついている。
fn holds_tool(p: &Bound) -> Result<Cond, BuildError> {
    let tool = traits(PokemonTraits {
        tool: Some(p.params.card(0)?),
        ..PokemonTraits::default()
    });
    Ok(Cond::Matches(Target::This, tool))
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // ダメージを先に与え、コインはあとで投げる（公式 Q&A のシビルドン）。ベンチポケモンがいなければ、ダメージも無い。
    Whole {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンに{n}ダメージ。\
              コインを1回投げオモテなら、そのポケモンを{condition}にする。",
        build: |p, v| {
            let (with, coin) = (v.fresh()?, v.fresh()?);
            let new = Target::Active(OPPONENT);
            let inflict = Effect::apply_condition(new, p.params.condition(0)?);
            let hit = Effect::Damage(DamageSpec::new(new, Expr::Const(p.n(0)?)));
            let then = Effect::seq([hit, when_heads(Flips::Times(Expr::Const(1)), coin, inflict)]);
            Ok(effects(Effect::gust_opponent(with).and_then(then)).and(unprinted()))
        },
    },
    // 2 つのタイプのポケモンは 2 つと数える（公式 Q&A のストリンダー）。
    Whole {
        key: "自分のベンチポケモンのタイプの数×{n}ダメージ追加。",
        build: |p, _| {
            Ok(bonus_damage(mul(
                Expr::TypesOn(Target::Bench(YOU)),
                p.n(0)?,
            )))
        },
    },
    Whole {
        key: "ダメカンがのっている相手のベンチポケモン全員に、それぞれダメカンを{n}個のせる。",
        build: |p, v| {
            let hurt = v.fresh()?;
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Bench(OPPONENT),
                    filter: PokemonFilter::Damaged,
                    store: hurt,
                },
                place(Target::Chosen(hurt), Expr::Const(p.n(0)?)),
            ])))
        },
    },
    Whole {
        key: "相手のサイドの残り枚数が{n}枚・{n}枚なら、{n}ダメージ追加。",
        build: |p, _| {
            let left = |index| {
                let count = Expr::Const(p.n(index)?);
                let prizes = Expr::PrizesRemaining(OPPONENT);
                Ok::<_, BuildError>(Cond::Compare(prizes, Cmp::Eq, count))
            };
            let either = Cond::Or(vec![left(0)?, left(1)?]);
            Ok(bonus_damage(mul(indicator(&either), p.n(2)?)))
        },
    },
    Whole {
        key: "自分のベンチの「{card_name}」全員に、山札から「基本{type}エネルギー」を1枚ずつつける。\
              そして山札を切る。",
        build: |p, v| {
            let bench = PokemonGroup::Bench(YOU);
            let named = PokemonFilter::SameName(p.params.card(0)?);
            let basics = CardFilter::BasicEnergyOf(p.params.energy_type(0)?);
            let attach = attach_one_to_each(own_deck(), basics, bench, named, v)?;
            let shuffle = Effect::ShuffleDeck { player: YOU };
            Ok(effects(Effect::when(
                Cond::has_pokemon(bench, named),
                Effect::seq([attach, shuffle]),
            )))
        },
    },
    Whole {
        key: "相手のバトルポケモンを{condition}にする。\
              この{condition}で投げるコインは2回になり、すべてオモテが出ないと回復しない。",
        build: |p, _| deep_sleep(p, Target::Active(OPPONENT)),
    },
    Whole {
        key: "このポケモンを{condition}にする。\
              この{condition}で投げるコインは2回になり、すべてオモテが出ないと回復しない。",
        build: |p, _| deep_sleep(p, Target::This),
    },
    Whole {
        key: "自分の山札を上から{n}枚見て、その中から基本エネルギーを好きなだけ選び、このポケモンにつける。\
              残りのカードは山札にもどして切る。",
        build: |p, v| {
            let (looked, chosen) = (v.fresh()?, v.fresh()?);
            let from = CardSource::Looked(looked);
            Ok(effects(Effect::seq([
                look_at_top(p.n(0)?, looked),
                choose(from, CardFilter::BasicEnergy, Selection::AnyNumber, chosen),
                attach(chosen, Target::This),
                Effect::ShuffleDeck { player: YOU },
            ])))
        },
    },
    Whole {
        key: "自分の山札を上から1枚見て、もとにもどす。のぞむなら、そのカードを山札の下にもどす。",
        build: |_, v| {
            let top = v.fresh()?;
            let bottom = optional(move_to(top, Destination::DeckBottom));
            Ok(effects(Effect::seq([
                look_at_top(1, top),
                Effect::when(at_least_one(Expr::Count(top)), bottom),
            ])))
        },
    },
    Whole {
        key: "次の相手の番、このポケモンは特性を持つポケモン（「{card_name}」をのぞく）から\
              ワザのダメージを受けない。",
        build: |p, _| {
            let from = AttackerKind::WithAbilityExcept(p.params.card(0)?);
            Ok(effects(Effect::ApplyContinuous {
                target: Target::This,
                effect: ContinuousEffect::NoAttackDamageFrom(from),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 山札をオモテにしてから、ダメージを与えるポケモンを選ぶ。
    Whole {
        key: "自分の山札を上から{n}枚オモテにして、その中にあるエネルギーの枚数×{n}ダメージを、\
              相手のポケモン1匹に与える。\
              オモテにしたエネルギーはトラッシュし、残りのカードは山札にもどして切る。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let (shown, target, energies) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let show = Effect::seq([
                look_at_top(p.n(0)?, shown),
                Effect::Reveal { cards: shown },
                choose_pokemon(PokemonGroup::Field(OPPONENT), PokemonFilter::Any, 1, target),
            ]);
            let amount = mul(Expr::CountOf(shown, any_energy()), p.n(1)?);
            let put_away = Effect::seq([
                discard_all(CardSource::Looked(shown), any_energy(), energies),
                Effect::ShuffleDeck { player: YOU },
            ]);
            Ok(before_damage(show)
                .and(also_damage_by(Target::Chosen(target), amount))
                .and(unprinted())
                .and(effects(put_away)))
        },
    },
    Whole {
        key: "自分はグッズまたはサポートのどちらかを選ぶ。\
              次の相手の番、相手は選ばれたトレーナーズを手札から出して使えない。",
        build: |_, _| {
            let forbid = |kind| Effect::ApplyContinuousToPlayer {
                player: OPPONENT,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotPlay(kind),
                duration: Duration::OpponentsNextTurn,
                per: None,
            };
            Ok(effects(Effect::ChooseOne {
                chooser: YOU,
                options: vec![forbid(TrainerKind::Item), forbid(TrainerKind::Supporter)],
            }))
        },
    },
    Whole {
        key: "ウラが出るまでコインを投げ、オモテの数ぶん、相手のバトルポケモンについているエネルギーを選び、\
              相手の山札にもどして切る。",
        build: |_, v| {
            let (coins, chosen) = (v.fresh()?, v.fresh()?);
            let from = CardSource::Attached(Target::Active(OPPONENT));
            let heads = Selection::Units(Expr::Heads(coins));
            let put_back = Effect::seq([
                choose(from, CardFilter::Any, heads, chosen),
                return_and_shuffle(OPPONENT, chosen),
            ]);
            Ok(effects(when_heads(Flips::UntilTails, coins, put_back)))
        },
    },
    Whole {
        key: "相手がすでにとったサイドの枚数ぶんまで、自分のトラッシュから「基本{type}エネルギー」を選び、\
              自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let taken = sub(Expr::Const(6), Expr::PrizesRemaining(OPPONENT));
            let basics = CardFilter::BasicEnergyOf(p.params.energy_type(0)?);
            let to = (PokemonGroup::Field(YOU), PokemonFilter::Any);
            let most = Selection::UpTo(taken);
            Ok(effects(attach_freely(own_discard(), basics, most, to, v)?))
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚見る。そのカードを手札に加える。\
              または、そのカードをトラッシュし、自分の山札を{n}枚引く。",
        build: |p, v| Ok(effects(take_or_redraw(p.n(0)?, p.n(1)?, v)?)),
    },
    Whole {
        key: "自分の場のポケモンについている{type}エネルギーを{n}個選び、トラッシュする。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let from = CardSource::Attached(Target::Field(YOU));
            let energies = CardFilter::EnergyOf(p.params.energy_type(0)?);
            Ok(effects(Effect::seq([
                choose(from, energies, units(p.n(0)?), chosen),
                move_to(chosen, Destination::Discard),
            ])))
        },
    },
    Whole {
        key: "このワザは、このポケモンに「{card_name}」がついているなら、\
              {type}エネルギー{n}個で使える。",
        build: |p, _| {
            let cost = vec![p.params.energy_type(0)?; usize::from(p.n(0)?)];
            Ok(alternate_cost(holds_tool(p)?, cost))
        },
    },
    // ダメージを与えられなければ、トラッシュできない。
    Whole {
        key: "のぞむなら、ダメージを与えたあとに、このポケモンについている「{card_name}」をトラッシュする。\
              その場合、次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。",
        build: |p, v| {
            let named = CardFilter::SameName(p.params.card(0)?);
            let discard = discard_all(CardSource::Tools(Target::This), named, v.fresh()?);
            let less = Effect::ApplyContinuous {
                target: Target::This,
                effect: ContinuousEffect::DamageTaken {
                    amount: -p.params.signed(0)?,
                    when: DamageCondition::Always,
                },
                duration: Duration::OpponentsNextTurn,
            };
            let possible = Cond::And(vec![at_least_one(Expr::DamageDealt), holds_tool(p)?]);
            let wish = optional(discard.and_then(less));
            Ok(effects(Effect::when(possible, wish)))
        },
    },
    // 山札が無ければトラッシュできず、トラッシュするなら、引けるようになるまでトラッシュする（公式 Q&A の
    // アブソル）。
    Whole {
        key: "自分の手札が{n}枚になるように、山札を引く。\
              のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。",
        build: |p, v| {
            let full = p.n(0)?;
            let least = sub(hand(YOU), Expr::Const(full.saturating_sub(1)));
            let selection = Selection::Between(least, hand(YOU));
            let discard = discard_from_hand(YOU, selection, v)?;
            let discard = Effect::If {
                cond: at_least(hand(YOU), full),
                then: Box::new(optional(discard.clone())),
                otherwise: Some(Box::new(discard)),
            };
            Ok(effects(Effect::when(
                at_least_one(all_cards(own_deck())),
                Effect::seq([discard, draw_up_to(full)]),
            )))
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "自分の番の終わりに1回使える。自分の手札が{n}枚になるように、山札を引く。",
        build: |p, _| {
            let full = p.n(0)?;
            let possible = Cond::And(vec![
                Cond::Compare(hand(YOU), Cmp::Lt, Expr::Const(full)),
                at_least_one(all_cards(own_deck())),
            ]);
            Ok(triggered(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Own),
                effect: Effect::when(possible, optional(draw_up_to(full))),
            }))
        },
    },
    // ベンチに出せる数を変える効果も受けない（公式 Q&A のルナトーン）。
    Whole {
        key: "自分の場に「{card_name}」がいるなら、はたらく。\
              このポケモンがいるかぎり、自分のポケモン全員は、スタジアムの効果を受けない。",
        build: |p, _| {
            let own = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any));
            let partner = PassiveCondition::AllInPlay([Some(p.params.card(0)?), None, None, None]);
            let free = Passive::new(own, ContinuousEffect::NoStadiumEffects);
            Ok(passives(vec![free.only_while(partner)]))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、相手がベンチに出せるポケモンの数は{n}匹になる。\
              相手のベンチに{n}匹以上いるなら、相手はベンチが{n}匹になるまでポケモンをトラッシュする。\
              ［ベンチの数を変更する効果は、少ない数が優先される。］",
        build: |p, _| {
            let capacity = small(p.n(0)?)?;
            if p.n(1)? != p.n(0)?.saturating_add(1) || p.n(2)? != p.n(0)? {
                return Err(BuildError::Unsupported("ベンチの数が合わない"));
            }
            let theirs = Recipients::Players(Whose::Opponent);
            let bench = Passive::new(theirs, ContinuousEffect::BenchCapacity(capacity));
            Ok(passives(vec![bench.only_while(is_active())]))
        },
    },
    Whole {
        key: "このポケモンは、「ポケモンのどうぐ」を{n}枚までつけられる。\
              （この特性がなくなったとき、自分は「ポケモンのどうぐ」を1枚になるようにトラッシュする。）",
        build: |p, _| {
            let capacity = ContinuousEffect::ToolCapacity(small(p.n(0)?)?);
            Ok(passives(vec![Passive::new(Recipients::This, capacity)]))
        },
    },
    Whole {
        key: "このポケモンが、バトル場できぜつしたとき、自分はコインを1回投げる。\
              オモテなら、とられるサイドは{n}枚少なくなる。",
        build: |p, v| {
            let fewer = Effect::ChangePrizes {
                target: Target::EventPokemon,
                change: PrizeChange::Fewer(small(p.n(0)?)?),
            };
            let coin = when_heads(Flips::Times(Expr::Const(1)), v.fresh()?, fewer);
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::Any,
                },
                effect: Effect::when(Cond::IsActive(Target::This), coin),
            }))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手の手札を見て、その中からエネルギーを{n}枚選び、相手の山札にもどして切る。",
        build: |p, v| {
            let (seen, chosen) = (v.fresh()?, v.fresh()?);
            let steal = Effect::seq([
                look_at_hand(seen),
                choose(hand_of(OPPONENT), any_energy(), exactly(p.n(0)?), chosen),
                return_and_shuffle(OPPONENT, chosen),
            ]);
            Ok(declared(Declared::new(DeclaredWhen::Evolved, steal)))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分のベンチポケモン全員は、\
              相手のたねポケモンが使うワザの効果で、ダメカンがのらない。",
        build: |_, _| {
            let bench = Recipients::Field(FieldFilter::new(Whose::Own, Position::Bench));
            let guard = ContinuousEffect::NoCountersFromOpponentsAttacks(AttackerKind::Basic);
            Ok(passives(vec![Passive::new(bench, guard)]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、相手のトラッシュにあるカードは、\
              相手の特性またはトレーナーズの効果で、手札に加えられない。",
        build: |_, _| {
            let theirs = Recipients::Players(Whose::Opponent);
            let guard = Passive::new(theirs, ContinuousEffect::CannotTakeFromDiscard);
            Ok(passives(vec![guard]))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              おたがいのプレイヤーは、それぞれ自分のトラッシュからたねポケモンを1枚選び、自分のベンチに出す。\
              （ベンチに出すのは相手から行う。）",
        build: |_, v| {
            let both = Effect::seq([revive_own_basic(OPPONENT, v)?, revive_own_basic(YOU, v)?]);
            Ok(declared(Declared::new(DeclaredWhen::Evolved, both)))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、残りHPが「{n}」以下の相手のポケモンは、ワザが使えない。",
        build: |p, _| {
            let theirs = FieldFilter::new(Whose::Opponent, Position::Any);
            let weak = theirs.in_state(FieldState::RemainingHpAtMost(Hp(p.n(0)?)));
            let forbid = ContinuousEffect::Cannot(PokemonAction::Attack);
            Ok(passives(vec![Passive::new(
                Recipients::Field(weak),
                forbid,
            )]))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              次の相手の番の終わりまで、このポケモンは、相手のポケモンからワザのダメージや効果を受けない。",
        build: |_, _| {
            let guard = |effect| Effect::ApplyContinuous {
                target: Target::This,
                effect,
                duration: Duration::UntilEndOfOpponentsNextTurn,
            };
            let theirs = DamageCondition::OpponentsPokemon;
            let both = Effect::seq([
                guard(ContinuousEffect::NoAttackDamage(theirs)),
                guard(ContinuousEffect::NoAttackEffects(theirs)),
            ]);
            Ok(declared(Declared::new(DeclaredWhen::Evolved, both)))
        },
    },
    // トラッシュに基本エネルギーがあるか、このポケモンにエネルギーがついていれば使える（公式 Q&A のポリゴンZ）。
    Whole {
        key: "自分の番に1回使える。コインを1回投げオモテなら、自分のトラッシュから基本エネルギーを{n}枚まで選び、\
              このポケモンにつける。ウラなら、このポケモンについているエネルギーを{n}個選び、トラッシュする。",
        build: |p, v| {
            let (coin, charged, lost) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let basics = CardFilter::BasicEnergy;
            let most = Selection::Between(Expr::Const(1), Expr::Const(p.n(0)?));
            let attached = CardSource::Attached(Target::This);
            let charge = Effect::seq([
                choose(own_discard(), basics.clone(), most, charged),
                attach(charged, Target::This),
            ]);
            let lose = Effect::seq([
                choose(attached, CardFilter::Any, units(p.n(1)?), lost),
                move_to(lost, Destination::Discard),
            ]);
            let by_coin = Effect::If {
                cond: Cond::heads(coin),
                then: Box::new(charge),
                otherwise: Some(Box::new(lose)),
            };
            let in_discard = Expr::CardsMatching {
                from: own_discard(),
                filter: basics,
            };
            let possible = Cond::Or(vec![
                at_least_one(in_discard),
                at_least_one(all_cards(attached)),
            ]);
            let usage = UseEffect::new(Effect::seq([flip_once(coin), by_coin]));
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                usage.when(possible),
            ))
        },
    },
    Whole {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              自分の場の「{card_name}」と「{card_name}（『ポケモンex』をふくむ）」の数×{n}個ぶんの\
              ダメカンを、ワザを使ったポケモンにのせる。",
        build: |p, _| {
            let count = |filter| Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter,
            };
            let with_ex = traits(PokemonTraits {
                name: Some(p.params.card(1)?),
                or_name: Some(p.params.ex_card(1)?),
                ..PokemonTraits::default()
            });
            let family = Expr::Add(
                Box::new(count(PokemonFilter::SameName(p.params.card(0)?))),
                Box::new(count(with_ex)),
            );
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: place(Target::AttackUser, mul(family, p.n(0)?)),
            }))
        },
    },
    Whole {
        key: "自分の番の終わりに、このポケモンがバトル場にいるなら、必ず1回使う。\
              自分の山札を上から{n}枚トラッシュする。",
        build: |p, v| {
            let mill = Effect::DiscardDeckTop {
                player: YOU,
                count: Expr::Const(p.n(0)?),
                store: v.fresh()?,
            };
            Ok(triggered(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Own),
                effect: Effect::when(Cond::IsActive(Target::This), mill),
            }))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // 自分の番にトラッシュできることは、化石と同じくエンジンが持つ。
    Whole {
        key: "対戦準備でポケモンを場に出すとき、このカードが手札にあるなら、\
              このカードをHP{n}の{type}タイプのたねポケモンとして、ウラにして場に出してよい。\
              （このカードは、対戦準備以外では場に出せない。）\
              自分の番の中でなら、場に出ているこのカードをトラッシュできる。\
              このカードは、特殊状態にならず、にげられない。\
              このカードがきぜつしても、相手はサイドをとれない。",
        build: |_, _| {
            let this = |effect| Passive::new(Recipients::This, effect);
            Ok(TrainerText::Fossil(vec![
                this(ContinuousEffect::NoCondition(ConditionImmunity::All)),
                this(ContinuousEffect::Cannot(PokemonAction::Retreat)),
                this(ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any)),
                this(ContinuousEffect::OnlyInSetup),
            ]))
        },
    },
    Whole {
        key: "このカードをつけているポケモンがバトル場にいるかぎり、自分の山札は、\
              相手のワザ・特性・グッズ・ポケモンのどうぐ・サポートによる、\
              山札をトラッシュするカードの効果を受けない。",
        build: |_, _| {
            let own = Recipients::Players(Whose::Own);
            let guard = Passive::new(own, ContinuousEffect::KeepsDeck);
            Ok(TrainerText::Passives(vec![guard.only_while(is_active())]))
        },
    },
    // 1 枚で 2 個ぶんのエネルギーでも 2 枚まで選べる（公式 Q&A のポピー）ので、枚数で数える。
    Whole {
        key: "自分の場のポケモン1匹についているエネルギーを{n}個まで選び、\
              自分の別のポケモン1匹につけ替える。",
        build: |p, v| {
            let (from, energies, to) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let charged = traits(PokemonTraits {
                energy: Some(EnergyFilter::Attached),
                ..PokemonTraits::default()
            });
            let one_or_more = Selection::Between(Expr::Const(1), Expr::Const(p.n(0)?));
            let attached = CardSource::Attached(Target::Chosen(from));
            let give = Effect::seq([
                choose_pokemon(field, charged, 1, from),
                choose(attached, CardFilter::Any, one_or_more, energies),
                choose_pokemon(field, PokemonFilter::Other(from), 1, to),
                attach(energies, Target::Chosen(to)),
            ]);
            let possible = Cond::And(vec![
                at_least(Expr::PokemonCount(Target::Field(YOU)), 2),
                Cond::has_pokemon(field, charged),
            ]);
            Ok(UseEffect::new(give).when(possible).into())
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、自分のバトルポケモンをベンチポケモンと入れ替える。\
              （入れ替えは相手から行う。ベンチがいないプレイヤーは入れ替えをしない。）",
        build: |_, v| {
            Ok(Effect::seq([
                Effect::switch_opponent_active(v.fresh()?),
                Effect::switch_own_active(v.fresh()?),
            ])
            .into())
        },
    },
    Whole {
        key: "この番の終わりまで、相手のバトルポケモンの特性は、すべてなくなる。\
              （新しくバトル場に出したポケモンもふくむ。）",
        build: |_, _| {
            let active = FieldFilter::new(Whose::Own, Position::Active);
            Ok(Effect::ApplyContinuousToPlayer {
                player: OPPONENT,
                recipients: Recipients::Field(active),
                effect: ContinuousEffect::NegateAbilities,
                duration: Duration::ThisTurn,
                per: None,
            }
            .into())
        },
    },
    Whole {
        key: "自分の山札を上から1枚見て、そのカードを手札に加える。\
              または、そのカードをトラッシュし、自分の山札を1枚引く。",
        build: |_, v| Ok(take_or_redraw(1, 1, v)?.into()),
    },
    Whole {
        key: "自分の山札を{n}枚引く。\
              その後、相手は相手自身のベンチポケモンが{n}匹になるまで、ポケモンをトラッシュする。",
        build: |p, v| {
            let leaving = v.fresh()?;
            let bench = Expr::PokemonCount(Target::Bench(OPPONENT));
            let trim = Effect::seq([
                Effect::ChoosePokemon {
                    chooser: OPPONENT,
                    from: PokemonGroup::Bench(OPPONENT),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(sub(bench, Expr::Const(p.n(1)?))),
                    store: leaving,
                },
                Effect::DiscardPokemon {
                    player: OPPONENT,
                    pokemon: leaving,
                },
            ]);
            Ok(draw(p.n(0)?).and_then(trim).into())
        },
    },
    Whole {
        key: "コインを1回投げる。オモテならポケモンを{n}枚まで、ウラならたねポケモンを{n}枚、\
              自分の山札から選び、相手に見せて、手札に加える。そして山札を切る。",
        build: |p, v| {
            let any = (CardFilter::Pokemon, up_to(p.n(0)?));
            search_by_coin(any, (CardFilter::BasicPokemon, exactly(p.n(1)?)), v)
        },
    },
    Whole {
        key: "コインを1回投げる。オモテなら進化ポケモン、ウラならたねポケモンを自分の山札から{n}枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |p, v| {
            let one = exactly(p.n(0)?);
            search_by_coin((evolved(), one.clone()), (CardFilter::BasicPokemon, one), v)
        },
    },
];
