//! XY 期のカードの、効果文の全体の型（[`super`]、#329）。

use ptcg_cards::parts::{
    AttackText, activated_when, also_damage, also_damage_by, before_damage, bonus_damage,
    damage_weakness, declared, effects, passives, times_damage, unprinted,
};
use ptcg_engine::{
    Ability, AbilityLimit, AttackerKind, CardFilter, CardSource, CardTag, CardZone, Cond,
    ContinuousEffect, DamageCondition, Declared, DeclaredWhen, Destination, Duration, Effect,
    EnergyType, Expr, FieldFilter, Flips, Hp, KnockOutCondition, Passive, PassiveCondition,
    PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup, PokemonTraits, Position, Recipients,
    Selection, SpecialCondition, Stage, TagFilter, Target, TrainerKind, Trigger, TriggerPokemon,
    TriggerWhen, UseCost, UseEffect, Var, WeaknessRule, Whose,
};

use super::Whole;
use super::black_white::{collect, flip, hand_to, has_bench, reveal_until};
use super::pool_attacks::{attach, choose, choose_by, move_to, strike_back, when_heads};
use super::sword_shield::{charge_and_heal, immune_next_turn};
use crate::phrase::field::{own_discard, place};
use crate::phrase::usage::draw;
use crate::phrase::{
    Bound, BuildError, Vars, all_cards, at_least_one, attachable, choose_pokemon, continuous,
    discard_all, energy_filter, exactly, hand_of, indicator, look_at_hand, move_chosen, mul,
    only_one, own_deck, return_and_shuffle, units, up_to,
};
use crate::slot::{any_energy, special_energy, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

fn optional(effect: Effect) -> Effect {
    Effect::Optional {
        chooser: YOU,
        effect: Box::new(effect),
    }
}

/// 「のぞむなら、」を選んだかどうかだけを決める効果と、選んだときに成り立つ条件。
fn wish(v: &mut Vars) -> Result<(Effect, Cond), BuildError> {
    let this = v.fresh()?;
    let collect = Effect::CollectPokemon {
        target: Target::This,
        store: this,
    };
    Ok((optional(collect), at_least_one(Expr::Count(this))))
}

fn bonus_when(cond: &Cond, amount: u16) -> AttackText {
    bonus_damage(mul(indicator(cond), amount))
}

fn add(a: Expr, b: Expr) -> Expr {
    Expr::Add(Box::new(a), Box::new(b))
}

/// `player` の山札を上から `count` 枚トラッシュする。
fn mill(player: PlayerSpec, count: Expr, store: Var) -> Effect {
    Effect::DiscardDeckTop {
        player,
        count,
        store,
    }
}

fn stadium_of(from: CardSource) -> Cond {
    at_least_one(Expr::CardsMatching {
        from,
        filter: CardFilter::Any,
    })
}

/// `amount` 個のエネルギー `filter` を、自分の山札から 1 枚選んでこのポケモンにつけ、つけたなら `then` を行う。
fn charge_then(p: &Bound, then: Effect, v: &mut Vars) -> Result<AttackText, BuildError> {
    let chosen = v.fresh()?;
    Ok(effects(Effect::seq([
        choose(own_deck(), energy_filter(p, 0)?, exactly(1), chosen),
        attach(chosen, Target::This),
        Effect::ShuffleDeck { player: YOU },
        Effect::when(at_least_one(Expr::Count(chosen)), then),
    ])))
}

/// 自分のウラのサイドを 1 枚選んで見る。`face_up` なら、オモテのままにする。
fn show_own_prize(prize: Var, face_up: bool) -> Effect {
    Effect::seq([
        Effect::ChooseFaceDownPrize {
            player: YOU,
            store: prize,
        },
        Effect::ShowPrize { prize, face_up },
    ])
}

/// 起動の特性。
fn activated(usage: UseEffect) -> Ability {
    activated_when(AbilityLimit::OncePerTurn, usage)
}

fn on_field(filter: FieldFilter, effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::Field(filter), effect)
}

fn small(n: u16) -> Result<u8, BuildError> {
    u8::try_from(n).map_err(|_| BuildError::Unsupported("数が大きすぎる"))
}

const TYPES: [EnergyType; 10] = [
    EnergyType::Grass,
    EnergyType::Fire,
    EnergyType::Water,
    EnergyType::Lightning,
    EnergyType::Psychic,
    EnergyType::Fighting,
    EnergyType::Darkness,
    EnergyType::Metal,
    EnergyType::Fairy,
    EnergyType::Dragon,
];

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    Whole {
        key: "次の相手の番、このポケモンが、相手のポケモンからワザのダメージできぜつしたなら、\
              ワザを使ったポケモンについているエネルギーを{n}個選び、トラッシュする。",
        build: |p, v| {
            let energy = v.fresh()?;
            let attached = CardSource::Attached(Target::AttackUser);
            let discard = Effect::seq([
                choose(attached, any_energy(), units(p.n(0)?), energy),
                move_to(energy, Destination::Discard),
            ]);
            let by_attack = KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon);
            Ok(effects(Effect::Listen {
                target: Target::This,
                trigger: Box::new(Trigger {
                    when: TriggerWhen::KnockedOut {
                        pokemon: TriggerPokemon::This,
                        when: by_attack,
                    },
                    effect: discard,
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    Whole {
        key: "おたがいのポケモン全員についているすべてのカードを、持ち主の山札にもどす。\
              そして、それぞれ山札を切る。",
        build: |_, v| {
            let mut steps = Vec::new();
            for player in [YOU, OPPONENT] {
                let field = Target::Field(player);
                for from in [CardSource::Attached(field), CardSource::Tools(field)] {
                    let cards = v.fresh()?;
                    steps.push(collect(from, CardFilter::Any, cards));
                    steps.push(move_to(cards, Destination::DeckTop));
                }
            }
            steps.extend([YOU, OPPONENT].map(|player| Effect::ShuffleDeck { player }));
            Ok(effects(Effect::seq(steps)))
        },
    },
    Whole {
        key: "相手のバトルポケモンについている特殊エネルギーを{n}個選び、トラッシュする。\
              トラッシュした場合、次の相手の番、このポケモンはワザのダメージや効果を受けない。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let discard = move_chosen(
                CardSource::Attached(Target::Active(OPPONENT)),
                special_energy(),
                exactly(1),
                Destination::Discard,
                v,
            )?;
            Ok(effects(discard.and_then(immune_next_turn())))
        },
    },
    Whole {
        key: "このポケモンが特殊状態なら、{n}ダメージを追加。その後、このポケモンの特殊状態をすべて回復する。",
        build: |p, _| {
            let afflicted = Cond::InCondition(Target::This, None);
            let recover = Effect::RecoverConditions {
                target: Target::This,
            };
            Ok(bonus_when(&afflicted, p.n(0)?).and(effects(recover)))
        },
    },
    Whole {
        key: "場にスタジアムが出ているなら、{n}ダメージを追加。その場合、このワザのダメージは、\
              相手のバトルポケモンの抵抗力とかかっている効果の計算をしない。",
        build: |p, _| {
            let stadium = stadium_of(CardSource::Stadium);
            let ignore = |effect| continuous(Target::This, effect, Duration::ThisTurn);
            let ignore = Effect::seq([
                ignore(ContinuousEffect::IgnoresResistance),
                ignore(ContinuousEffect::IgnoresOpponentsActiveEffects),
            ]);
            Ok(bonus_when(&stadium, p.n(0)?).and(before_damage(Effect::when(stadium, ignore))))
        },
    },
    Whole {
        key: "のぞむなら、自分の手札から{type}エネルギーを{n}枚まで選び、\
              ベンチポケモンに好きなようにつけてよい。その後、つけたポケモンのHPをすべて回復する。",
        build: |p, v| {
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            charge_and_heal(attachable(CardZone::Hand, energy), p.n(0)?, v)
        },
    },
    // ベンチへのダメージは、表記のダメージと同時に与える。エネルギーは、そのあとにつけ替える。
    Whole {
        key: "このポケモンについているエネルギーを{n}個選び、自分のベンチポケモン1匹につけ替える。\
              相手のベンチの「ポケモンEX」全員にも、それぞれ{n}ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |p, v| {
            let (hit, energy, to) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let bench = PokemonGroup::Bench(YOU);
            let collect = Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(OPPONENT),
                filter: PokemonFilter::WithTag(CardTag::OldEx),
                store: hit,
            };
            let attached = CardSource::Attached(Target::This);
            let give = Effect::seq([
                choose(attached, any_energy(), units(p.n(0)?), energy),
                choose_pokemon(bench, PokemonFilter::Any, 1, to),
                attach(energy, Target::Chosen(to)),
            ]);
            Ok(before_damage(collect)
                .and(also_damage(Target::Chosen(hit), p.n(1)?))
                .and(effects(Effect::when(has_bench(YOU), give))))
        },
    },
    Whole {
        key: "相手のベンチポケモンを{n}匹選び、それぞれに{n}ダメージ。\
              このワザのダメージは、ベンチポケモンに与えても、弱点・抵抗力の計算をする。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let bench = PokemonGroup::Bench(OPPONENT);
            let choose = choose_pokemon(bench, PokemonFilter::Any, p.n(0)?, chosen);
            Ok(before_damage(choose)
                .and(also_damage(Target::Chosen(chosen), p.n(1)?))
                .and(unprinted())
                .and(damage_weakness(WeaknessRule::Always)))
        },
    },
    Whole {
        key: "このポケモンについている{type}エネルギーを{n}個選び、ベンチポケモンにつけ替える。\
              その後、つけ替えたポケモンのHPを「{n}」回復する。",
        build: |p, v| {
            let (energy, pokemon) = (v.fresh()?, v.fresh()?);
            let filter = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let attached = CardSource::Attached(Target::This);
            let heal = Effect::Heal {
                target: Target::Chosen(pokemon),
                amount: Expr::Const(p.n(1)?),
            };
            Ok(effects(Effect::when(
                has_bench(YOU),
                Effect::seq([
                    choose(attached, filter, units(p.n(0)?), energy),
                    Effect::when(
                        at_least_one(Expr::Count(energy)),
                        Effect::seq([
                            choose_pokemon(
                                PokemonGroup::Bench(YOU),
                                PokemonFilter::Any,
                                1,
                                pokemon,
                            ),
                            attach(energy, Target::Chosen(pokemon)),
                            heal,
                        ]),
                    ),
                ]),
            )))
        },
    },
    Whole {
        key: "のぞむなら、{n}ダメージを追加し、相手のバトルポケモンを{condition}にしてよい。\
              その場合、このポケモンにも{n}ダメージ。",
        build: |p, v| {
            let this = v.fresh()?;
            let wish = optional(Effect::CollectPokemon {
                target: Target::This,
                store: this,
            });
            let wished = at_least_one(Expr::Count(this));
            let condition =
                Effect::apply_condition(Target::Active(OPPONENT), p.params.condition(0)?);
            Ok(before_damage(wish)
                .and(bonus_when(&wished, p.n(0)?))
                .and(also_damage(Target::Chosen(this), p.n(1)?))
                .and(effects(Effect::when(wished, condition))))
        },
    },
    Whole {
        key: "のぞむなら、おたがいの山札を上から{n}枚ずつトラッシュしてよい。\
              その場合、そのトラッシュした中にあるエネルギーの枚数×{n}ダメージを追加。",
        build: |p, v| {
            let (mine, theirs) = (v.fresh()?, v.fresh()?);
            let count = Expr::Const(p.n(0)?);
            let discard = Effect::seq([
                mill(YOU, count.clone(), mine),
                mill(OPPONENT, count, theirs),
            ]);
            let energies = |store| Expr::CountOf(store, any_energy());
            let both = add(energies(mine), energies(theirs));
            Ok(before_damage(optional(discard)).and(bonus_damage(mul(both, p.n(1)?))))
        },
    },
    Whole {
        key: "のぞむなら、{n}ダメージを追加してよい。\
              その場合、おたがいの山札を上からそれぞれ{n}枚ずつトラッシュする。",
        build: |p, v| {
            let (wish, wished) = wish(v)?;
            let count = Expr::Const(p.n(1)?);
            let discard = Effect::seq([
                mill(YOU, count.clone(), v.fresh()?),
                mill(OPPONENT, count, v.fresh()?),
            ]);
            Ok(before_damage(wish)
                .and(bonus_when(&wished, p.n(0)?))
                .and(effects(Effect::when(wished, discard))))
        },
    },
    Whole {
        key: "のぞむなら、このポケモンについている{type}エネルギーの数×{n}ダメージを追加してよい。\
              その場合、自分の山札を上から{n}枚トラッシュする。",
        build: |p, v| {
            let (wish, wished) = wish(v)?;
            let energies = Expr::EnergiesOf(Target::This, p.params.energy_type(0)?);
            let count = Expr::Mul(Box::new(indicator(&wished)), Box::new(energies));
            let discard = mill(YOU, Expr::Const(p.n(1)?), v.fresh()?);
            Ok(before_damage(wish)
                .and(bonus_damage(mul(count, p.n(0)?)))
                .and(effects(Effect::when(wished, discard))))
        },
    },
    Whole {
        key: "のぞむなら、このポケモンについている{energy}をすべてトラッシュしてよい。\
              その場合、{n}ダメージを追加。",
        build: |p, v| {
            let store = v.fresh()?;
            let attached = CardSource::Attached(Target::This);
            let discard = discard_all(attached, p.cards(0)?, store);
            let discarded = at_least_one(Expr::Count(store));
            Ok(before_damage(optional(discard)).and(bonus_when(&discarded, p.n(0)?)))
        },
    },
    Whole {
        key: "のぞむなら、このポケモンについている{type}エネルギーを{n}個選び、手札にもどしてよい。\
              その場合、{n}ダメージを追加。",
        build: |p, v| {
            let store = v.fresh()?;
            let attached = CardSource::Attached(Target::This);
            let filter = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let back = Effect::seq([
                choose(attached, filter, units(p.n(0)?), store),
                move_to(store, Destination::Hand),
            ]);
            let returned = at_least_one(Expr::Count(store));
            Ok(before_damage(optional(back)).and(bonus_when(&returned, p.n(1)?)))
        },
    },
    Whole {
        key: "のぞむなら、コインを1回投げてよい。オモテなら、{n}ダメージを追加。\
              ウラなら、自分のベンチポケモン全員にも、それぞれ{n}ダメージ。\
              ［ベンチは弱点・抵抗力の計算をしない。］",
        build: |p, v| {
            let coin = v.fresh()?;
            Ok(before_damage(optional(flip(1, coin)))
                .and(bonus_damage(mul(Expr::Heads(coin), p.n(0)?)))
                .and(also_damage_by(
                    Target::Bench(YOU),
                    mul(Expr::Tails(coin), p.n(1)?),
                )))
        },
    },
    // 片方しか無ければ、ある方だけを選べる。
    Whole {
        key: "のぞむなら、相手のバトルポケモンについている特殊エネルギーを1個、\
              または場に出ているスタジアムのどちらかを選び、トラッシュしてよい。",
        build: |_, v| {
            let attached = CardSource::Attached(Target::Active(OPPONENT));
            let energy = at_least_one(Expr::CardsMatching {
                from: attached,
                filter: special_energy(),
            });
            let discard = Destination::Discard;
            let energies = move_chosen(attached, special_energy(), exactly(1), discard, v)?;
            let stadium = discard_all(CardSource::Stadium, CardFilter::Any, v.fresh()?);
            let either = Effect::ChooseOne {
                chooser: YOU,
                options: vec![energies.clone(), stadium.clone()],
            };
            let with_energy = Effect::If {
                cond: stadium_of(CardSource::Stadium),
                then: Box::new(either),
                otherwise: Some(Box::new(energies)),
            };
            Ok(effects(optional(Effect::If {
                cond: energy,
                then: Box::new(with_energy),
                otherwise: Some(Box::new(stadium)),
            })))
        },
    },
    Whole {
        key: "のぞむなら、自分の山札を上から1枚トラッシュしてよい。\
              その場合、トラッシュしたカードが{energy}なら、{n}ダメージを追加。",
        build: |p, v| {
            let store = v.fresh()?;
            let discard = optional(mill(YOU, Expr::Const(1), store));
            let hits = Expr::CountOf(store, energy_filter(p, 0)?);
            Ok(before_damage(discard).and(bonus_damage(mul(hits, p.n(0)?))))
        },
    },
    Whole {
        key: "コインを1回投げオモテなら、相手のバトルポケモンに{n}ダメージ。\
              ウラなら、このポケモンに{n}ダメージ。",
        build: |p, v| {
            let coin = v.fresh()?;
            let to = |target, count, amount| also_damage_by(target, mul(count, amount));
            Ok(before_damage(flip(1, coin))
                .and(to(Target::Active(OPPONENT), Expr::Heads(coin), p.n(0)?))
                .and(to(Target::This, Expr::Tails(coin), p.n(1)?))
                .and(unprinted()))
        },
    },
    Whole {
        key: "自分のポケモンを{n}匹選ぶ。その後、選んだ数ぶんまでの、ちがうタイプの基本エネルギーを\
              自分の山札から選び、選んだポケモンにそれぞれ1枚ずつつける。そして山札を切る。",
        build: |p, v| {
            let (pokemon, cards) = (v.fresh()?, v.fresh()?);
            let different = CardFilter::BasicEnergy.and(CardFilter::DifferentTypeFromPicked);
            let most = Selection::UpTo(Expr::Count(pokemon));
            Ok(effects(Effect::seq([
                choose_pokemon(
                    PokemonGroup::Field(YOU),
                    PokemonFilter::Any,
                    p.n(0)?,
                    pokemon,
                ),
                choose(own_deck(), different, most, cards),
                Effect::AttachEnergyToEach { cards, to: pokemon },
                Effect::ShuffleDeck { player: YOU },
            ])))
        },
    },
    Whole {
        key: "自分の山札から{energy}を1枚選び、このポケモンにつける。そして山札を切る。\
              つけた場合、このポケモンのHPを「{n}」回復する。",
        build: |p, v| {
            let heal = Effect::Heal {
                target: Target::This,
                amount: Expr::Const(p.n(0)?),
            };
            charge_then(p, heal, v)
        },
    },
    Whole {
        key: "自分の山札から{energy}を1枚選び、このポケモンにつける。そして山札を切る。\
              つけた場合、このポケモンをベンチポケモンと入れ替える。",
        build: |p, v| {
            let switch = Effect::switch_own_active(v.fresh()?);
            charge_then(p, switch, v)
        },
    },
    Whole {
        key: "自分の山札を上から1枚トラッシュし、そのカードが{type}エネルギーなら、このポケモンにつける。",
        build: |p, v| {
            let (top, energy) = (v.fresh()?, v.fresh()?);
            let filter = CardFilter::EnergyOf(p.params.energy_type(0)?);
            Ok(effects(Effect::seq([
                mill(YOU, Expr::Const(1), top),
                collect(CardSource::Chosen(top), filter, energy),
                Effect::when(
                    at_least_one(Expr::Count(energy)),
                    attach(energy, Target::This),
                ),
            ])))
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、自分の手札を{n}枚にする。\
              （多いなら手札をトラッシュし、少ないなら山札を引く。{n}枚にするのは相手から。）",
        build: |p, v| {
            let count = p.n(0)?;
            let both = Effect::seq([hand_to(OPPONENT, count, v)?, hand_to(YOU, count, v)?]);
            Ok(effects(both))
        },
    },
    Whole {
        key: "おたがいの手札を見せ合い、その中にあるグッズの枚数×{n}ダメージ。",
        build: |p, v| {
            let mut show = |player| {
                let cards = v.fresh()?;
                let show = Effect::seq([
                    collect(hand_of(player), CardFilter::Any, cards),
                    Effect::Reveal { cards },
                ]);
                let items = Expr::CountOf(cards, CardFilter::Trainer(TrainerKind::Item));
                Ok::<_, BuildError>((show, items))
            };
            let ((own, mine), (other, theirs)) = (show(YOU)?, show(OPPONENT)?);
            let both = Effect::seq([own, other]);
            Ok(before_damage(both).and(times_damage(add(mine, theirs), p.n(0)?)))
        },
    },
    Whole {
        key: "このポケモンについているエネルギーをすべてトラッシュし、相手のバトルポケモンをどくとマヒにする。\
              ポケモンチェックのとき、このどくでのせるダメカンの数は{n}個になる。",
        build: |p, v| {
            let attached = CardSource::Attached(Target::This);
            let active = Target::Active(OPPONENT);
            Ok(effects(Effect::seq([
                discard_all(attached, any_energy(), v.fresh()?),
                Effect::ApplyCondition {
                    target: active,
                    condition: SpecialCondition::Poisoned,
                    counters: Some(small(p.n(0)?)?),
                },
                Effect::apply_condition(active, SpecialCondition::Paralyzed),
            ])))
        },
    },
    // このワザで、このポケモンのダメカンの数は変わらない。
    Whole {
        key: "このポケモンにダメカンがのっているなら、相手の山札を上から{n}枚トラッシュする。",
        build: |p, v| {
            let damaged = at_least_one(Expr::DamageCounters(Target::This));
            let discard = mill(OPPONENT, Expr::Const(p.n(0)?), v.fresh()?);
            Ok(effects(Effect::when(damaged, discard)))
        },
    },
    Whole {
        key: "このワザのダメージで、相手のバトルポケモンの残りHPが「{n}」以下になったなら、\
              そのポケモンをきぜつさせる。",
        build: |p, _| {
            let active = Target::Active(OPPONENT);
            let low = Cond::Matches(active, PokemonFilter::RemainingHpAtMost(Hp(p.n(0)?)));
            let cond = Cond::And(vec![at_least_one(Expr::DamageDealt), low]);
            let knock_out = Effect::KnockOut { target: active };
            Ok(effects(Effect::when(cond, knock_out)))
        },
    },
    Whole {
        key: "ウラになっている自分のサイドを1枚選び、そのサイドのオモテを見て、もとにもどす。",
        build: |_, v| Ok(effects(show_own_prize(v.fresh()?, false))),
    },
    Whole {
        key: "ウラになっている自分のサイドを1枚選び、そのサイドをオモテにする。\
              そのカードがポケモンなら、{n}ダメージを追加。\
              （対戦が終わるまで、そのサイドはオモテのまま。）",
        build: |p, v| {
            let prize = v.fresh()?;
            let pokemon = Expr::CountOf(prize, CardFilter::Pokemon);
            Ok(before_damage(show_own_prize(prize, true)).and(bonus_damage(mul(pokemon, p.n(0)?))))
        },
    },
    Whole {
        key: "コインを{n}回投げ、1回でもオモテなら、相手の手札を見る。\
              その後、その中のカードをオモテの数ぶん選び、トラッシュする。",
        build: |p, v| {
            let (coins, seen, chosen) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let count = Selection::Exactly(Expr::Heads(coins));
            let discard = Effect::seq([
                look_at_hand(seen),
                choose(CardSource::Chosen(seen), CardFilter::Any, count, chosen),
                move_to(chosen, Destination::Discard),
            ]);
            let flips = Flips::Times(Expr::Const(p.n(0)?));
            Ok(effects(when_heads(flips, coins, discard)))
        },
    },
    Whole {
        key: "コインを{n}回投げ、オモテの数ぶん、相手の手札からオモテを見ないでカードを選ぶ。\
              その後、そのカードを見てから相手の山札にもどし、山札を切る。",
        build: |p, v| {
            let (coins, cards) = (v.fresh()?, v.fresh()?);
            let back = Effect::seq([
                Effect::PickUnseen {
                    player: OPPONENT,
                    count: Expr::Heads(coins),
                    store: cards,
                },
                Effect::Reveal { cards },
                return_and_shuffle(OPPONENT, cards),
            ]);
            let flips = Flips::Times(Expr::Const(p.n(0)?));
            Ok(effects(when_heads(flips, coins, back)))
        },
    },
    Whole {
        key: "場に自分のスタジアムが出ているなら、{n}ダメージを追加。\
              相手のスタジアムが出ているなら、このポケモンのHPを「{n}」回復する。",
        build: |p, _| {
            let mine = stadium_of(CardSource::StadiumOf(YOU));
            let theirs = stadium_of(CardSource::StadiumOf(OPPONENT));
            let heal = Effect::Heal {
                target: Target::This,
                amount: Expr::Const(p.n(1)?),
            };
            Ok(bonus_when(&mine, p.n(0)?).and(effects(Effect::when(theirs, heal))))
        },
    },
    Whole {
        key: "次の相手の番、自分のポケモン全員は、相手の「ポケモンEX」からワザのダメージを受けない。\
              このポケモンがバトル場をはなれたら、この効果はなくなる。",
        build: |_, _| {
            let from = AttackerKind::WithTag(CardTag::OldEx);
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                effect: ContinuousEffect::NoAttackDamageFromOpponents(from),
                duration: Duration::OpponentsNextTurnWhileUserActive,
                per: None,
            }))
        },
    },
    Whole {
        key: "相手のトラッシュからたねポケモンを1枚選び、相手のベンチに出す。\
              その後、そのポケモンにダメカンを{n}個のせる。",
        build: |p, v| {
            let card = v.fresh()?;
            let discard = CardSource::Zone {
                player: OPPONENT,
                zone: ptcg_engine::CardZone::Discard,
            };
            let put = Effect::seq([
                choose(
                    discard,
                    CardFilter::BasicPokemon.and(CardFilter::CanBeBenched),
                    exactly(1),
                    card,
                ),
                move_to(card, Destination::Bench),
            ]);
            let counters = place(Target::Chosen(card), Expr::Const(p.n(0)?));
            let room = at_least_one(Expr::BenchRoom(OPPONENT));
            Ok(effects(Effect::when(room, put.and_then(counters))))
        },
    },
    Whole {
        key: "相手のトラッシュにあるサポートを1枚選び、このワザの効果として使う。",
        build: |_, v| {
            let supporter = v.fresh()?;
            let discard = CardSource::Zone {
                player: OPPONENT,
                zone: ptcg_engine::CardZone::Discard,
            };
            let filter = CardFilter::Trainer(TrainerKind::Supporter);
            Ok(effects(Effect::seq([
                choose(discard, filter, exactly(1), supporter),
                Effect::UseTrainerEffect(supporter),
            ])))
        },
    },
    Whole {
        key: "相手の手札を見て、その中のポケモンを1枚選び、相手の山札の下にもどす。\
              もどした場合、{n}ダメージを追加。",
        build: |p, v| {
            let (seen, chosen) = (v.fresh()?, v.fresh()?);
            let back = Effect::seq([
                look_at_hand(seen),
                choose(
                    CardSource::Chosen(seen),
                    CardFilter::Pokemon,
                    exactly(1),
                    chosen,
                ),
                move_to(chosen, Destination::DeckBottom),
            ]);
            Ok(before_damage(back).and(bonus_damage(mul(Expr::Count(chosen), p.n(0)?))))
        },
    },
    Whole {
        key: "相手はコインを{n}回投げ、ウラの数ぶん、相手は相手自身の手札を選び、トラッシュする。",
        build: |p, v| {
            let (coins, chosen) = (v.fresh()?, v.fresh()?);
            let count = Selection::Exactly(Expr::Tails(coins));
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: OPPONENT,
                    flips: Flips::Times(Expr::Const(p.n(0)?)),
                    store: coins,
                },
                choose_by(OPPONENT, hand_of(OPPONENT), CardFilter::Any, count, chosen),
                move_to(chosen, Destination::Discard),
            ])))
        },
    },
    Whole {
        key: "自分のベンチに「{card_name}」がいるなら、山札を{n}枚引く。",
        build: |p, _| {
            let friend = PokemonFilter::SameName(p.params.card(0)?);
            let here = Cond::has_pokemon(PokemonGroup::Bench(YOU), friend);
            Ok(effects(Effect::when(here, draw(YOU, Expr::Const(p.n(0)?)))))
        },
    },
    Whole {
        key: "自分のベンチにそれぞれ、「{card_name}」がいるなら{n}ダメージを追加、\
              「{card_name}」がいるなら{n}ダメージを追加。",
        build: |p, _| {
            let bonus = |index| {
                let friend = PokemonFilter::SameName(p.params.card(index)?);
                let here = Cond::has_pokemon(PokemonGroup::Bench(YOU), friend);
                Ok::<_, BuildError>(mul(indicator(&here), p.n(index)?))
            };
            Ok(bonus_damage(add(bonus(0)?, bonus(1)?)))
        },
    },
    Whole {
        key: "自分の場のポケモンの数が、相手の場のポケモンの数より少ないなら、\
              その少ない数×{n}ダメージを追加。",
        build: |p, _| {
            let count = |player| Box::new(Expr::PokemonCount(Target::Field(player)));
            let fewer = Expr::Sub(count(OPPONENT), count(YOU));
            Ok(bonus_damage(mul(fewer, p.n(0)?)))
        },
    },
    Whole {
        key: "自分の山札を上から1枚ずつオモテにして、最初に出た「グッズ」を、相手に見せてから手札に加える。\
              その後、オモテにしたカードをすべて山札にもどし、山札を切る。",
        build: |_, v| {
            let items = CardFilter::Trainer(TrainerKind::Item);
            Ok(effects(reveal_until(&items, v)?))
        },
    },
    Whole {
        key: "自分の山札を上から1枚見て、もとにもどす。のぞむなら、その山札を切ってよい。",
        build: |_, v| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: YOU,
                    count: Expr::Const(1),
                    store: v.fresh()?,
                },
                optional(Effect::ShuffleDeck { player: YOU }),
            ])))
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚トラッシュし、その中の{type}エネルギーの枚数×{n}枚ぶん、\
              相手の山札を上からトラッシュする。",
        build: |p, v| {
            let (mine, theirs) = (v.fresh()?, v.fresh()?);
            let energies = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let count = mul(Expr::CountOf(mine, energies), p.n(1)?);
            Ok(effects(Effect::seq([
                mill(YOU, Expr::Const(p.n(0)?), mine),
                mill(OPPONENT, count, theirs),
            ])))
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚オモテにして、その中の{type}エネルギーの数×{n}ダメージを追加。\
              その後、オモテにしたカードをすべて山札にもどし、山札を切る。",
        build: |p, v| {
            let cards = v.fresh()?;
            let show = Effect::seq([
                Effect::LookAtDeckTop {
                    player: YOU,
                    count: Expr::Const(p.n(0)?),
                    store: cards,
                },
                Effect::Reveal { cards },
            ]);
            let energies = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let bonus = mul(Expr::CountOf(cards, energies), p.n(1)?);
            Ok(before_damage(show)
                .and(bonus_damage(bonus))
                .and(effects(Effect::ShuffleDeck { player: YOU })))
        },
    },
    Whole {
        key: "自分の山札を見る。そして山札を切る。",
        build: |_, v| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: YOU,
                    count: all_cards(own_deck()),
                    store: v.fresh()?,
                },
                Effect::ShuffleDeck { player: YOU },
            ])))
        },
    },
    Whole {
        key: "自分の山札からたねポケモンを1枚選び、ベンチに出す。\
              その後、山札から基本エネルギーを{n}枚まで選び、出したポケモンにつける。そして山札を切る。",
        build: |p, v| {
            let (pokemon, energies) = (v.fresh()?, v.fresh()?);
            let basic = CardFilter::BasicPokemon.and(CardFilter::CanBeBenched);
            let charge = Effect::seq([
                choose(
                    own_deck(),
                    CardFilter::BasicEnergy,
                    up_to(p.n(0)?),
                    energies,
                ),
                attach(energies, Target::Chosen(pokemon)),
            ]);
            Ok(effects(Effect::when(
                at_least_one(Expr::BenchRoom(YOU)),
                Effect::seq([
                    choose(own_deck(), basic, exactly(1), pokemon),
                    move_to(pokemon, Destination::Bench),
                    Effect::when(at_least_one(Expr::Count(pokemon)), charge),
                    Effect::ShuffleDeck { player: YOU },
                ]),
            )))
        },
    },
    Whole {
        key: "草炎水雷超闘悪鋼フェアリードラゴンの中からタイプを1つ選ぶ。次の自分の番の終わりまで、\
              このワザを受けたポケモンの弱点は選ばれたタイプになる。\
              ［弱点は「×2」でダメージ計算をする。］",
        build: |_, _| {
            let become_weak = |to| Effect::ApplyContinuous {
                target: Target::Active(OPPONENT),
                effect: ContinuousEffect::WeaknessType(to),
                duration: Duration::UntilEndOfOwnNextTurn,
            };
            Ok(effects(Effect::ChooseOne {
                chooser: YOU,
                options: TYPES.map(become_weak).to_vec(),
            }))
        },
    },
    // --- BREAK進化ポケモン（#331） ---
    // マヒにできなくても、山札にもどせる（公式 Q&A のクロバットBREAKと輝くガウン）。
    Whole {
        key: "のぞむなら、相手のバトルポケモンを{condition}にしてよい。\
              その場合、このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。",
        build: |p, v| {
            let this = v.fresh()?;
            let condition =
                Effect::apply_condition(Target::Active(OPPONENT), p.params.condition(0)?);
            Ok(effects(optional(Effect::seq([
                condition,
                Effect::CollectPokemon {
                    target: Target::This,
                    store: this,
                },
                return_and_shuffle(YOU, this),
            ]))))
        },
    },
    Whole {
        key: "相手のポケモン全員に、弱点・抵抗力の計算をせず、それぞれ{n}ダメージ。\
              相手の場のポケモンについている「ポケモンのどうぐ」を、すべてトラッシュする。",
        build: |p, v| {
            let tools = CardSource::Tools(Target::Field(OPPONENT));
            Ok(also_damage(Target::Field(OPPONENT), p.n(0)?)
                .and(damage_weakness(WeaknessRule::Never))
                .and(unprinted())
                .and(effects(discard_all(tools, CardFilter::Any, v.fresh()?))))
        },
    },
    Whole {
        key: "このポケモンについているエネルギーを、すべてトラッシュする。\
              次の相手の番、このポケモンがワザのダメージを受けたとき、\
              受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。",
        build: |_, v| {
            let energies = CardSource::Attached(Target::This);
            let discard = effects(discard_all(energies, CardFilter::Any, v.fresh()?));
            Ok(discard.and(strike_back(Expr::CountersReceived)))
        },
    },
];

/// 手札にもどるので、もとのカードは手札に加わる。
fn swap_with_hand(p: &Bound, v: &mut Vars) -> Result<Ability, BuildError> {
    let card = v.fresh()?;
    let other = CardFilter::SameName(p.params.card(0)?);
    let holds = at_least_one(Expr::CardsMatching {
        from: hand_of(YOU),
        filter: other.clone(),
    });
    let swap = Effect::seq([
        choose(hand_of(YOU), other, exactly(1), card),
        Effect::ReplaceCard {
            card,
            pokemon: Target::This,
        },
    ]);
    Ok(activated(UseEffect::new(swap).when(holds)))
}

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "おたがいのバトルポケモン（{type}ポケモンはのぞく）を、それぞれどくにする。\
              この特性は、自分の番に1回使える。",
        build: |p, _| {
            let except = p.params.energy_type(0)?;
            let others = traits(PokemonTraits {
                except_type: Some(except),
                ..PokemonTraits::default()
            });
            let poisoned = [YOU, OPPONENT].map(|player| {
                let active = Target::Active(player);
                Effect::when(
                    Cond::Matches(active, others),
                    Effect::apply_condition(active, SpecialCondition::Poisoned),
                )
            });
            Ok(activated(UseEffect::new(Effect::seq(poisoned))))
        },
    },
    // 手札が無ければ使えない。
    Whole {
        key: "自分の手札を1枚選び、トラッシュする。\
              その後、自分のトラッシュから基本エネルギーを{n}枚選び、相手に見せてから、手札に加える。\
              （このカードの効果でトラッシュしたエネルギーは選べない。）\
              この特性は、自分の番に1回使える。",
        build: |p, v| {
            let (paid, taken) = (v.fresh()?, v.fresh()?);
            let others = CardFilter::BasicEnergy.and(CardFilter::NotChosen(paid));
            let trade = Effect::seq([
                choose(hand_of(YOU), CardFilter::Any, exactly(1), paid),
                move_to(paid, Destination::Discard),
                choose(own_discard(), others, exactly(p.n(0)?), taken),
                move_to(taken, Destination::Hand),
            ]);
            let possible = at_least_one(crate::phrase::hand(YOU));
            Ok(activated(UseEffect::new(trade).when(possible)))
        },
    },
    Whole {
        key: "この特性は、このカードを手札から出して進化させたとき、1回使える。\
              相手は相手自身の手札をすべて山札にもどし、山札を切る。\
              その後、相手は相手自身のサイドの残り枚数ぶん、山札を引く。",
        build: |_, _| {
            let refresh = Effect::seq([
                Effect::ShuffleHandIntoDeck { player: OPPONENT },
                draw(OPPONENT, Expr::PrizesRemaining(OPPONENT)),
            ]);
            Ok(declared(Declared::new(DeclaredWhen::Evolved, refresh)))
        },
    },
    Whole {
        key: "この特性は、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札から「ポケモンEX」（「{card_name}」をのぞく）を{n}枚まで選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |p, v| {
            let cards = v.fresh()?;
            let named = CardFilter::SameName(p.params.card(0)?);
            let old_ex = CardFilter::PokemonWithTag(CardTag::OldEx).except(named);
            let search = Effect::seq([
                choose(own_deck(), old_ex, up_to(p.n(0)?), cards),
                Effect::MoveCardsRevealed {
                    cards,
                    to: Destination::Hand,
                },
                Effect::ShuffleDeck { player: YOU },
            ]);
            Ok(declared(Declared::new(DeclaredWhen::PlayedToBench, search)))
        },
    },
    Whole {
        key: "この特性は、自分の番に1回、このポケモンがベンチにいるなら使えて、使ったなら、\
              このポケモンと、ついているカードをすべてトラッシュする（きぜつにはならない）。\
              自分の山札を{n}枚引く。",
        build: |p, v| {
            let this = v.fresh()?;
            let benched = Cond::Not(Box::new(Cond::IsActive(Target::This)));
            let usage = UseEffect::new(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: this,
                },
                Effect::DiscardPokemon {
                    player: YOU,
                    pokemon: this,
                },
                draw(YOU, Expr::Const(p.n(0)?)),
            ]));
            Ok(activated(usage.when(benched)))
        },
    },
    Whole {
        key: "この特性は、このカードを手札からベンチに出したとき、1回使える。\
              自分の場のポケモンについている基本エネルギーを好きなだけ選び、このポケモンにつけ替える。\
              つけ替えた場合、このポケモンをバトルポケモンと入れ替える。",
        build: |_, v| {
            let (cards, this) = (v.fresh()?, v.fresh()?);
            let from = CardSource::Attached(Target::FieldExceptThis(YOU));
            let switch = Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: this,
                },
                Effect::Switch {
                    player: YOU,
                    with: this,
                    receiver: ptcg_engine::SwitchReceiver::Active,
                },
            ]);
            let gather = Effect::seq([
                choose(from, CardFilter::BasicEnergy, Selection::AnyNumber, cards),
                attach(cards, Target::This),
                Effect::when(at_least_one(Expr::Count(cards)), switch),
            ]);
            Ok(declared(Declared::new(DeclaredWhen::PlayedToBench, gather)))
        },
    },
    Whole {
        key: "この特性は、このカードを手札から出して進化させたとき、1回使える。\
              自分のトラッシュから、相手がすでにとったサイドの枚数ぶんの{type}エネルギーを選び、\
              このポケモンにつける。",
        build: |p, v| {
            let cards = v.fresh()?;
            let taken = Expr::Sub(
                Box::new(Expr::Const(6)),
                Box::new(Expr::PrizesRemaining(OPPONENT)),
            );
            let filter = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let charge = Effect::seq([
                choose(own_discard(), filter, Selection::Exactly(taken), cards),
                attach(cards, Target::This),
            ]);
            Ok(declared(Declared::new(DeclaredWhen::Evolved, charge)))
        },
    },
    Whole {
        key: "自分の手札から「{card_name}」を1枚選び、このカードと入れ替える\
              （ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。\
              この特性は、自分の番に1回使える。",
        build: swap_with_hand,
    },
    // 効果はこの番のあいだ続き、あとから場に出したポケモンにも働く。
    Whole {
        key: "自分の手札から{type}エネルギーを{n}枚選び、トラッシュする。その場合、\
              この番、自分の{type}タイプのたねポケモンが使うワザの、相手のバトルポケモンへのダメージは、\
              「+{n}」される。この特性は、自分の番に1回使える。",
        build: |p, _| {
            let own = FieldFilter::new(Whose::Own, Position::Any);
            let basics = own.of_stage(Stage::Basic).of_type(p.params.energy_type(1)?);
            let stronger = Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: Recipients::Field(basics),
                effect: ContinuousEffect::DamageToOpponentsActive(p.params.signed(1)?),
                duration: Duration::ThisTurn,
                per: None,
            };
            let cost = UseCost::DiscardFromHand {
                filter: CardFilter::EnergyOf(p.params.energy_type(0)?),
                count: small(p.n(0)?)?,
            };
            Ok(activated(UseEffect::new(stronger).cost(cost)))
        },
    },
    // 手札や相手の山札が無くても使える（公式 Q&A のテッカニン「ウイングバズ」）ので、コストにしない。
    Whole {
        key: "自分の手札を1枚トラッシュし、相手の山札を上から{n}枚トラッシュする。\
              この特性は、このポケモンがバトル場にいるなら、自分の番に1回使える。",
        build: |p, v| {
            let (card, discarded) = (v.fresh()?, v.fresh()?);
            let discard = Effect::seq([
                choose(hand_of(YOU), CardFilter::Any, exactly(1), card),
                move_to(card, Destination::Discard),
                mill(OPPONENT, Expr::Const(p.n(0)?), discarded),
            ]);
            let usage = UseEffect::new(discard).when(Cond::IsActive(Target::This));
            Ok(activated(usage))
        },
    },
    Whole {
        key: "自分または相手のどちらかを選び、選ばれたプレイヤーは、手札をすべて山札にもどし、山札を切る。\
              その後、選ばれたプレイヤーは山札を{n}枚引く。この特性は、自分の番に1回使える。",
        build: |p, _| {
            let count = p.n(0)?;
            let refresh = |player| {
                Effect::seq([
                    Effect::ShuffleHandIntoDeck { player },
                    draw(player, Expr::Const(count)),
                ])
            };
            let either = Effect::ChooseOne {
                chooser: YOU,
                options: vec![refresh(YOU), refresh(OPPONENT)],
            };
            Ok(activated(UseEffect::new(either)))
        },
    },
    Whole {
        key: "おたがいの場にいる{kind}の合計が{n}匹以下なら、このポケモンはワザが使えない。",
        build: |p, _| {
            let team = TagFilter::With(p.tag(0)?);
            let filter = FieldFilter::new(Whose::Both, Position::Any).tagged(team);
            let count = small(p.n(0)?.saturating_add(1))?;
            let cannot = ContinuousEffect::Cannot(PokemonAction::Attack);
            let few = PassiveCondition::FewerThan { filter, count };
            Ok(passives(vec![
                Passive::new(Recipients::This, cannot).only_while(few),
            ]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の「{card_name}」「{card_name}」「{card_name}」の、\
              ワザに必要な無色エネルギーは、すべてなくなる。",
        build: |p, _| {
            let free = |index| {
                let named =
                    FieldFilter::new(Whose::Own, Position::Any).named(p.params.card(index)?);
                Ok(on_field(named, ContinuousEffect::NoColorlessAttackCost))
            };
            let all = (0..3).map(free);
            Ok(passives(all.collect::<Result<_, BuildError>>()?))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の復元ポケモン全員の弱点は、すべてなくなる。",
        build: |_, _| {
            let restored = FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Restored);
            Ok(passives(vec![on_field(
                restored,
                ContinuousEffect::NoWeakness,
            )]))
        },
    },
    // HPが減っていなくても、特殊状態だけを回復できる（公式 Q&A のフラージェスBREAK）。
    Whole {
        key: "自分のバトルポケモンのHPを「{n}」回復し、特殊状態も1つ回復する。\
              この特性は、自分の番に1回使える。",
        build: |p, _| {
            let active = Target::Active(YOU);
            Ok(activated(UseEffect::new(Effect::seq([
                Effect::Heal {
                    target: active,
                    amount: Expr::Const(p.n(0)?),
                },
                Effect::RecoverCondition {
                    target: active,
                    condition: None,
                },
            ]))))
        },
    },
];
