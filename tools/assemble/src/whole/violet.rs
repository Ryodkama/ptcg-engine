//! スカーレット＆バイオレットの初めのカード（SV1〜SV2）の、効果文の全体の型（[`super`]）。

use ptcg_cards::parts::{
    AttackText, TrainerText, activated_as_prize, activated_when, alternate_cost, before_damage,
    bonus_damage, declared, effects, passives, stadium_use, times_damage, triggered,
    usable_from_bench,
};
use ptcg_engine::{
    Ability, AbilityLimit, CardFilter, CardSource, CardZone, Cmp, Cond, ContinuousEffect,
    DamageCondition, Declared, DeclaredWhen, Destination, Duration, Effect, EnergyType, Expr,
    FieldFilter, Flips, KnockOutCondition, Passive, PassiveCondition, PlayerSpec, PokemonFilter,
    PokemonGroup, PokemonTraits, Position, PrizeChange, Recipients, RetreatCost, Selection, Stage,
    SwitchReceiver, Target, TrainerKind, Trigger, TriggerPokemon, TriggerWhen, UseEffect, Var,
    Whose,
};

use super::Whole;
use super::decks::{discard_from_hand, draw, place, search, small};
use super::pool_attacks::{attach, choose, move_to, when_heads};
use crate::phrase::cards::put_on_top;
use crate::phrase::field::own_discard;
use crate::phrase::{
    BuildError, Vars, all_cards, at_least_one, attach_chosen_among, choose_pokemon, exactly, hand,
    hand_of, indicator, mul, own_deck, return_and_shuffle, units, up_to,
};
use crate::slot::{any_energy, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;
/// 相手のポケモンからのワザのダメージできぜつした。
const BY_OPPONENTS_ATTACK: KnockOutCondition =
    KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon);

fn both(position: Position) -> FieldFilter {
    FieldFilter::new(Whose::Both, position)
}

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

fn collect(target: Target, store: Var) -> Effect {
    Effect::CollectPokemon { target, store }
}

fn once() -> Flips {
    Flips::Times(Expr::Const(1))
}

fn add(count: Expr, more: u16) -> Expr {
    Expr::Add(Box::new(count), Box::new(Expr::Const(more)))
}

/// `player` の場の `target` と、ついているすべてのカードを、山札にもどして切る。
fn shuffle_away(player: PlayerSpec, target: Target, v: &mut Vars) -> Result<Effect, BuildError> {
    let pokemon = v.fresh()?;
    Ok(Effect::seq([
        collect(target, pokemon),
        return_and_shuffle(player, pokemon),
    ]))
}

/// `from` に `filter` のポケモンがいなければ、このワザは失敗する。
fn fail_without(from: PokemonGroup, filter: PokemonFilter) -> Effect {
    let missing = Cond::Not(Box::new(Cond::has_pokemon(from, filter)));
    Effect::when(missing, Effect::FailAttack)
}

/// 自分のトラッシュから `filter` のカードを選び、相手に見せて、手札に加える。
fn recover(filter: CardFilter, selection: Selection, v: &mut Vars) -> Result<Effect, BuildError> {
    let cards = v.fresh()?;
    Ok(Effect::seq([
        choose(own_discard(), filter, selection, cards),
        Effect::MoveCardsRevealed {
            cards,
            to: Destination::Hand,
        },
    ]))
}

/// 自分の `pokemon` が、相手のポケモンからワザのダメージを受けてきぜつするたび、そのポケモンについている `energy` を
/// 1 枚選び、このポケモンにつけ替えてよい。このポケモン自身がきぜつしたときは働かない。
fn inherit_energy(
    pokemon: TriggerPokemon,
    energy: CardFilter,
    v: &mut Vars,
) -> Result<Trigger, BuildError> {
    let (this, chosen) = (v.fresh()?, v.fresh()?);
    let from = CardSource::Attached(Target::EventPokemon);
    let attached = Expr::CardsMatching {
        from,
        filter: energy.clone(),
    };
    let take = Effect::Optional {
        chooser: YOU,
        effect: Box::new(Effect::seq([
            choose(from, energy, exactly(1), chosen),
            attach(chosen, Target::This),
        ])),
    };
    let possible = Cond::And(vec![
        Cond::Matches(Target::EventPokemon, PokemonFilter::Other(this)),
        at_least_one(attached),
    ]);
    Ok(Trigger {
        when: TriggerWhen::KnockedOut {
            pokemon,
            when: BY_OPPONENTS_ATTACK,
        },
        effect: Effect::seq([collect(Target::This, this), Effect::when(possible, take)]),
    })
}

/// 特性「ラッキーボーナス」の型の、このカードをベンチに出したあとの効果。
fn one_more_prize(v: &mut Vars) -> Result<Effect, BuildError> {
    let more = Effect::TakePrizes {
        player: YOU,
        count: 1,
    };
    Ok(when_heads(once(), v.fresh()?, more))
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // スタジアムで増減していても、カードの表記で数える。
    Whole {
        key: "自分の山札を上から{n}枚トラッシュし、\
              その中にあるにげるためのエネルギーが{n}個のポケモンの枚数×{n}ダメージ。",
        build: |p, v| {
            let discarded = v.fresh()?;
            let discard = Effect::DiscardDeckTop {
                player: YOU,
                count: Expr::Const(p.n(0)?),
                store: discarded,
            };
            let heavy = CardFilter::RetreatCostIs(RetreatCost(small(p.n(1)?)?));
            let count = Expr::CountOf(discarded, heavy);
            Ok(before_damage(discard).and(times_damage(count, p.n(2)?)))
        },
    },
    // エネルギーが 1 個でもトラッシュできれば、山札にもどす（公式 Q&A のサダイジャとスリーパー）。
    Whole {
        key: "このポケモンについているエネルギーを{n}個選び、トラッシュする。\
              その後、相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。",
        build: |p, v| {
            let discard = Effect::discard_energy(Target::This, units(p.n(0)?), v.fresh()?);
            let away = shuffle_away(OPPONENT, Target::Active(OPPONENT), v)?;
            Ok(effects(discard.and_then(away)))
        },
    },
    Whole {
        key: "相手は相手自身のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンを{condition}にする。",
        build: |p, v| {
            let condition = p.params.condition(0)?;
            let affect = Effect::apply_condition(Target::Active(OPPONENT), condition);
            let switch = Effect::switch_opponent_active(v.fresh()?);
            Ok(effects(switch.and_then(affect)))
        },
    },
    Whole {
        key: "コインを1回投げオモテなら、相手のバトルポケモンと、ついているすべてのカードを、\
              相手の手札にもどす。",
        build: |_, v| {
            let (coin, pokemon) = (v.fresh()?, v.fresh()?);
            let back = Effect::seq([
                collect(Target::Active(OPPONENT), pokemon),
                move_to(pokemon, Destination::Hand),
            ]);
            Ok(effects(when_heads(once(), coin, back)))
        },
    },
    // 相手は、ワザのあとの、ふつうの手順で次のポケモンを出す。
    Whole {
        key: "おたがいのバトルポケモンと、ついているすべてのカードを、それぞれの山札にもどして切る。\
              ［バトル場に次のポケモンを出すのは自分から。］",
        build: |_, v| {
            let own = shuffle_away(YOU, Target::Active(YOU), v)?;
            let theirs = shuffle_away(OPPONENT, Target::Active(OPPONENT), v)?;
            let next = v.fresh()?;
            Ok(effects(Effect::seq([
                own,
                theirs,
                choose_pokemon(PokemonGroup::Bench(YOU), PokemonFilter::Any, 1, next),
                Effect::PutInActive { card: next },
            ])))
        },
    },
    Whole {
        key: "このポケモンについている{type}エネルギーの数ぶん、相手の山札を上からトラッシュする。",
        build: |p, v| {
            Ok(effects(Effect::DiscardDeckTop {
                player: OPPONENT,
                count: Expr::EnergiesOf(Target::This, p.params.energy_type(0)?),
                store: v.fresh()?,
            }))
        },
    },
    Whole {
        key: "自分の手札から基本エネルギーを好きなだけトラッシュし、\
              トラッシュした基本エネルギーのタイプの数×{n}ダメージ。",
        build: |p, v| {
            let cards = v.fresh()?;
            let discard = Effect::seq([
                choose(
                    hand_of(YOU),
                    CardFilter::BasicEnergy,
                    Selection::AnyNumber,
                    cards,
                ),
                move_to(cards, Destination::Discard),
            ]);
            Ok(before_damage(discard).and(times_damage(Expr::TypesOf(cards), p.n(0)?)))
        },
    },
    Whole {
        key: "自分または相手のどちらかを選び、選ばれたプレイヤーは、手札をすべて山札にもどして切る。\
              その後、選ばれたプレイヤーは山札を{n}枚引く。",
        build: |p, _| {
            let count = Expr::Const(p.n(0)?);
            let renew = |player| {
                Effect::ShuffleHandIntoDeck { player }.and_then(Effect::Draw {
                    player,
                    count: count.clone(),
                })
            };
            Ok(effects(Effect::ChooseOne {
                chooser: YOU,
                options: vec![renew(YOU), renew(OPPONENT)],
            }))
        },
    },
    Whole {
        key: "自分の場の「{card_name}」の数ぶんのダメカンを、相手のポケモン全員に、それぞれのせる。",
        build: |p, _| {
            let count = Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: PokemonFilter::SameName(p.params.card(0)?),
            };
            Ok(effects(place(Target::Field(OPPONENT), count)))
        },
    },
    Whole {
        key: "自分のベンチの「{card_name}」を1匹選び、そのポケモンと、ついているすべてのカードを、\
              山札にもどして切る。山札にもどせないなら、このワザは失敗。",
        build: |p, v| {
            let bench = PokemonGroup::Bench(YOU);
            let named = PokemonFilter::SameName(p.params.card(0)?);
            let chosen = v.fresh()?;
            Ok(before_damage(Effect::seq([
                fail_without(bench, named),
                choose_pokemon(bench, named, 1, chosen),
                return_and_shuffle(YOU, chosen),
            ])))
        },
    },
    // バトルポケモンが入れ替わると、効果はなくなる。山札からは進化できる（公式 Q&A のアマージョ）。
    Whole {
        key: "次の相手の番、このワザを受けたポケモンは、手札から出すポケモンに進化できない。",
        build: |_, _| {
            Ok(effects(Effect::ApplyContinuous {
                target: Target::Active(OPPONENT),
                effect: ContinuousEffect::CannotEvolveByHand,
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    Whole {
        key: "このワザは、自分の手札が1枚もないなら、{type}エネルギー{n}個で使える。",
        build: |p, _| {
            let empty = Cond::Compare(hand(YOU), Cmp::Eq, Expr::Const(0));
            let cost = vec![p.params.energy_type(0)?; usize::from(p.n(0)?)];
            Ok(alternate_cost(empty, cost))
        },
    },
    // 手札や山札が無くても使え、できないほうが出たら何もしない（公式 Q&A のヤドン）。
    Whole {
        key: "コインを1回投げオモテなら、自分の山札から好きなカードを1枚選び、手札に加える。\
              そして山札を切る。ウラなら、自分の手札を1枚選び、トラッシュする。",
        build: |_, v| {
            let (coin, chosen) = (v.fresh()?, v.fresh()?);
            let any = Effect::search_deck(CardFilter::Any, exactly(1), Destination::Hand, chosen);
            let discard = discard_from_hand(YOU, exactly(1), v)?;
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: YOU,
                    flips: once(),
                    store: coin,
                },
                Effect::If {
                    cond: Cond::heads(coin),
                    then: Box::new(any),
                    otherwise: Some(Box::new(discard)),
                },
            ])))
        },
    },
    Whole {
        key: "自分のトラッシュから「グッズ」と「ポケモンのどうぐ」を合計{n}枚まで選び、\
              相手に見せて、手札に加える。",
        build: |p, v| {
            let tool = CardFilter::Trainer(TrainerKind::Tool);
            let wanted = CardFilter::Trainer(TrainerKind::Item).or(tool);
            Ok(effects(recover(wanted, up_to(p.n(0)?), v)?))
        },
    },
    Whole {
        key: "自分の手札を{n}枚トラッシュする。トラッシュできないなら、このワザは失敗。",
        build: |p, v| {
            let count = p.n(0)?;
            let fewer = Cond::Compare(hand(YOU), Cmp::Lt, Expr::Const(count));
            Ok(before_damage(Effect::seq([
                Effect::when(fewer, Effect::FailAttack),
                discard_from_hand(YOU, exactly(count), v)?,
            ])))
        },
    },
    Whole {
        key: "自分の手札が、相手の手札と同じ枚数になるように、山札を引く。",
        build: |_, _| {
            let missing = Expr::Sub(Box::new(hand(OPPONENT)), Box::new(hand(YOU)));
            Ok(effects(Effect::Draw {
                player: YOU,
                count: missing,
            }))
        },
    },
    Whole {
        key: "このポケモンと、相手のベンチポケモンを1匹選び、それぞれのポケモンと、ついているすべてのカードを、\
              山札にもどして切る。相手のベンチポケモンがいないなら、このワザは失敗。",
        build: |_, v| {
            let bench = PokemonGroup::Bench(OPPONENT);
            let chosen = v.fresh()?;
            Ok(effects(Effect::seq([
                fail_without(bench, PokemonFilter::Any),
                choose_pokemon(bench, PokemonFilter::Any, 1, chosen),
                shuffle_away(YOU, Target::This, v)?,
                return_and_shuffle(OPPONENT, chosen),
            ])))
        },
    },
    // 進化ポケモンも、「ポケモンVSTAR」も出せる（公式 Q&A のパラセクト）。
    Whole {
        key: "コインを{n}回投げ、オモテの数ぶんまで、自分の山札から{type}ポケモンを選び、ベンチに出す。\
              そして山札を切る。",
        build: |p, v| {
            let (coins, chosen) = (v.fresh()?, v.fresh()?);
            let grass = CardFilter::PokemonOfType(p.params.energy_type(0)?);
            let most = Selection::UpTo(Expr::Heads(coins));
            let call = Effect::search_deck(grass, most, Destination::Bench, chosen);
            let flips = Flips::Times(Expr::Const(p.n(0)?));
            Ok(effects(when_heads(flips, coins, call)))
        },
    },
    Whole {
        key: "次の相手の番、相手が投げるコインは、すべてウラとしてあつかう。",
        build: |_, _| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: OPPONENT,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CoinsAreTails,
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
    Whole {
        key: "このワザは、このポケモンがベンチにいても使える。",
        build: |_, _| Ok(usable_from_bench()),
    },
    Whole {
        key: "次の相手の番、このワザを受けたポケモンは、にげるためのエネルギーが、{n}個ぶん多くなる。",
        build: |p, _| {
            let more = i8::try_from(p.params.signed(0)?);
            let more = more.map_err(|_| BuildError::Unsupported("数が大きすぎる"))?;
            Ok(effects(Effect::ApplyContinuous {
                target: Target::Active(OPPONENT),
                effect: ContinuousEffect::RetreatCost(more),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // もとの弱点の計算のしかたが「+30」なら、「+30」のまま（公式 Q&A のポリゴン）。
    Whole {
        key: "草炎水雷超闘悪鋼ドラゴンの中からタイプを1つ選ぶ。このワザを受けたポケモンの弱点は、\
              選んだタイプになる。この効果は、このワザを受けたポケモンがバトル場をはなれるまで続く。\
              ［弱点は「×2」でダメージ計算をする。］",
        build: |_, _| {
            let types = [
                EnergyType::Grass,
                EnergyType::Fire,
                EnergyType::Water,
                EnergyType::Lightning,
                EnergyType::Psychic,
                EnergyType::Fighting,
                EnergyType::Darkness,
                EnergyType::Metal,
                EnergyType::Dragon,
            ];
            let become_weak = |to| Effect::ApplyContinuous {
                target: Target::Active(OPPONENT),
                effect: ContinuousEffect::WeaknessType(to),
                duration: Duration::WhileInPlay,
            };
            Ok(effects(Effect::ChooseOne {
                chooser: YOU,
                options: types.map(become_weak).to_vec(),
            }))
        },
    },
    Whole {
        key: "自分の手札の枚数が、相手の手札の枚数より多いなら、{n}ダメージ追加。",
        build: |p, _| {
            let more = Cond::Compare(hand(YOU), Cmp::Gt, hand(OPPONENT));
            Ok(bonus_damage(mul(indicator(&more), p.n(0)?)))
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "ポケモンチェックのとき、このポケモンのねむりで投げるコインは{n}回になり、\
              すべてオモテが出ないと回復しない。",
        build: |p, _| {
            let coins = ContinuousEffect::SleepCoins(small(p.n(0)?)?);
            Ok(passives(vec![this(coins)]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、相手のトラッシュにあるトレーナーズは、\
              相手のグッズまたはサポートの効果で、山札にもどせない。",
        build: |_, _| {
            let theirs = Recipients::Players(Whose::Opponent);
            let guard = Passive::new(theirs, ContinuousEffect::KeepsTrainersInDiscard);
            Ok(passives(vec![guard]))
        },
    },
    Whole {
        key: "自分の番に1回使える。自分のバトルポケモンの特殊状態を、すべて回復する。",
        build: |_, _| {
            let recover = Effect::RecoverConditions {
                target: Target::Active(YOU),
            };
            let usage = UseEffect::new(recover);
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    Whole {
        key: "自分の番に1回使える。自分の手札から「{card_name}」を1枚選び、自分のポケモンにつける。",
        build: |p, v| {
            let named = CardFilter::SameName(p.params.card(0)?).and(any_energy());
            let (to, any) = (PokemonGroup::Field(YOU), PokemonFilter::Any);
            let give = attach_chosen_among(hand_of(YOU), named, exactly(1), to, any, v)?;
            let usage = UseEffect::new(give);
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    // 山札が 1 枚なら、その 1 枚を見て、もとにもどす（公式 Q&A のゴチルゼル）。
    Whole {
        key: "自分の番に1回使える。相手の山札を上から{n}枚見て、どちらか1枚を選び、山札の上にもどす。\
              残りのカードは、山札の下にもどす。",
        build: |p, v| {
            let (looked, top, rest) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let from = CardSource::Looked(looked);
            let collect_rest = Effect::CollectCards {
                from,
                filter: CardFilter::NotChosen(top),
                store: rest,
            };
            let divine = Effect::seq([
                Effect::LookAtDeckTop {
                    player: OPPONENT,
                    count: Expr::Const(p.n(0)?),
                    store: looked,
                },
                choose(from, CardFilter::Any, exactly(1), top),
                move_to(top, Destination::DeckTop),
                collect_rest,
                move_to(rest, Destination::DeckBottom),
            ]);
            let usage = UseEffect::new(divine);
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    // ベンチできぜつしたときや、ワザのほかできぜつしたときも投げる（公式 Q&A のキラフロル）。
    Whole {
        key: "このポケモンがきぜつしたとき、自分はコインを1回投げる。オモテなら、相手はサイドをとれない。",
        build: |_, v| {
            let none = Effect::ChangePrizes {
                target: Target::EventPokemon,
                change: PrizeChange::NoPrizes,
            };
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::Any,
                },
                effect: when_heads(once(), v.fresh()?, none),
            }))
        },
    },
    // 山札を見たあとで、トラッシュを選びなおすことはできない（公式 Q&A のペリッパー）。
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札またはトラッシュのどちらかを選ぶ。その中からサポートを1枚選び、\
              相手に見せて、手札に加える。山札を見たなら、山札を切る。",
        build: |_, v| {
            let supporter = CardFilter::Trainer(TrainerKind::Supporter);
            let discarded = at_least_one(Expr::CardsMatching {
                from: own_discard(),
                filter: supporter.clone(),
            });
            let from_deck = search(supporter.clone(), exactly(1), v)?;
            let from_discard = recover(supporter, exactly(1), v)?;
            let either = Effect::ChooseOne {
                chooser: YOU,
                options: vec![from_deck.clone(), from_discard.clone()],
            };
            let has_deck = at_least_one(all_cards(own_deck()));
            let pick = Effect::If {
                cond: discarded,
                then: Box::new(Effect::If {
                    cond: has_deck,
                    then: Box::new(either),
                    otherwise: Some(Box::new(from_discard)),
                }),
                otherwise: Some(Box::new(from_deck)),
            };
            Ok(declared(Declared::new(DeclaredWhen::Evolved, pick)))
        },
    },
    // 特性は 1 匹ごとに働くので、2 匹いれば、それぞれ 1 枚ずつつけ替えられる（公式 Q&A のライチュウ）。
    Whole {
        key: "自分のポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。\
              きぜつしたポケモンについている{type}エネルギーを1枚選び、このポケモンにつけ替える。",
        build: |p, v| {
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let any = TriggerPokemon::Field(Whose::Own);
            Ok(triggered(inherit_energy(any, energy, v)?))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のトラッシュからサポートを1枚選び、相手の手札にもどす。",
        build: |_, v| {
            let chosen = v.fresh()?;
            let from = CardSource::Zone {
                player: OPPONENT,
                zone: CardZone::Discard,
            };
            let supporter = CardFilter::Trainer(TrainerKind::Supporter);
            let back = Effect::seq([
                choose(from, supporter, exactly(1), chosen),
                move_to(chosen, Destination::Hand),
            ]);
            Ok(declared(Declared::new(DeclaredWhen::Evolved, back)))
        },
    },
    Whole {
        key: "自分の番に、ウラになっている自分のサイドからこのカードをとったとき、\
              自分のベンチに空きがあるなら、手札に加える前に使える。このポケモンを自分のベンチに出す。\
              その後、コインを1回投げオモテなら、さらにサイドを1枚とる。",
        build: |_, v| {
            let card = v.fresh()?;
            let bench = Effect::seq([
                Effect::CollectCards {
                    from: CardSource::ThisCard,
                    filter: CardFilter::Any,
                    store: card,
                },
                move_to(card, Destination::Bench),
            ]);
            let usage = UseEffect::new(bench.and_then(one_more_prize(v)?));
            let room = at_least_one(Expr::BenchRoom(YOU));
            Ok(activated_as_prize(usage.when(room)))
        },
    },
    Whole {
        key: "このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、\
              このポケモンは、相手のポケモンからワザのダメージを受けない。",
        build: |_, _| {
            let guard = ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon);
            let same = PassiveCondition::EnergiesMatchOpponentsActive;
            Ok(passives(vec![this(guard).only_while(same)]))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、必ず1回使う。\
              自分の山札を上から{n}枚トラッシュする。",
        build: |p, v| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EvolvedFromHand(TriggerPokemon::This),
                effect: Effect::DiscardDeckTop {
                    player: YOU,
                    count: Expr::Const(p.n(0)?),
                    store: v.fresh()?,
                },
            }))
        },
    },
    // 選ばなければ、このポケモンは場に残る。化石は選べない（公式 Q&A のメタモン）。
    Whole {
        key: "このポケモンがバトル場にいるなら、最初の自分の番にだけ1回使える。\
              自分の山札からたねポケモン（「{card_name}」をのぞく）を1枚選ぶ。\
              その後、このポケモンと、ついているすべてのカードをトラッシュし、\
              このポケモンがいた場所に、選んだポケモンを出す。そして山札を切る。",
        build: |p, v| {
            let (chosen, pokemon) = (v.fresh()?, v.fresh()?);
            let other = CardFilter::Not(Box::new(CardFilter::SameName(p.params.card(0)?)));
            let basic = CardFilter::BasicPokemon.and(CardFilter::CanBeBenched);
            let replace = Effect::seq([
                collect(Target::This, pokemon),
                move_to(pokemon, Destination::Discard),
                Effect::PutInActive { card: chosen },
            ]);
            let transform = Effect::seq([
                choose(own_deck(), basic.and(other), exactly(1), chosen),
                Effect::when(at_least_one(Expr::Count(chosen)), replace),
                Effect::ShuffleDeck { player: YOU },
            ]);
            let possible = Cond::And(vec![Cond::IsActive(Target::This), Cond::FirstTurnOf(YOU)]);
            let usage = UseEffect::new(transform).when(possible);
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    Whole {
        key: "自分の番に1回使える。ベンチにいるこのポケモンを、バトルポケモンと入れ替える。\
              または、バトル場にいるこのポケモンを、ベンチポケモンと入れ替える。",
        build: |_, v| {
            let (own, benched) = (v.fresh()?, v.fresh()?);
            let come_out = Effect::seq([
                collect(Target::This, own),
                Effect::Switch {
                    player: YOU,
                    with: own,
                    receiver: SwitchReceiver::Benched,
                },
            ]);
            let switch = Effect::If {
                cond: Cond::IsActive(Target::This),
                then: Box::new(Effect::switch_own_active(benched)),
                otherwise: Some(Box::new(come_out)),
            };
            let anyone = Cond::has_pokemon(PokemonGroup::Bench(YOU), PokemonFilter::Any);
            let usage = UseEffect::new(switch).when(anyone);
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    Whole {
        key: "自分のバトルポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、\
              そのポケモンについている基本エネルギーを1枚選び、\
              このカードをつけているポケモンにつけ替えてよい。",
        build: |_, v| {
            let active = TriggerPokemon::Active(Whose::Own);
            Ok(inherit_energy(active, CardFilter::BasicEnergy, v)?.into())
        },
    },
    // 山札が 1 枚も無ければ使えない（公式 Q&A のテーブルシティ）。
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、コインを1回投げてよい。\
              オモテなら、自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。",
        build: |_, v| {
            let coin = v.fresh()?;
            let look = search(CardFilter::Pokemon, exactly(1), v)?;
            let has_deck = at_least_one(all_cards(own_deck()));
            let usage = UseEffect::new(when_heads(once(), coin, look)).when(has_deck);
            Ok(stadium_use(usage))
        },
    },
    // ベンチポケモンがいなければ使えない（公式 Q&A のガッツのつるはし）。
    Whole {
        key: "自分の山札を上から1枚オモテにして、そのカードが{type}エネルギーなら、\
              自分のベンチポケモンにつける。{type}エネルギーでないなら、相手に見せて、手札に加える。",
        build: |p, v| {
            let wanted = p.params.energy_type(0)?;
            if wanted != p.params.energy_type(1)? {
                return Err(BuildError::Unsupported("エネルギーのタイプが違う"));
            }
            let (top, pokemon) = (v.fresh()?, v.fresh()?);
            let bench = PokemonGroup::Bench(YOU);
            let found = Expr::CountOf(top, CardFilter::EnergyOf(wanted));
            let dig = Effect::seq([
                Effect::LookAtDeckTop {
                    player: YOU,
                    count: Expr::Const(1),
                    store: top,
                },
                Effect::Reveal { cards: top },
                Effect::If {
                    cond: at_least_one(found),
                    then: Box::new(Effect::seq([
                        choose_pokemon(bench, PokemonFilter::Any, 1, pokemon),
                        attach(top, Target::Chosen(pokemon)),
                    ])),
                    otherwise: Some(Box::new(move_to(top, Destination::Hand))),
                },
            ]);
            let possible = Cond::has_pokemon(bench, PokemonFilter::Any);
            Ok(UseEffect::new(dig).when(possible).into())
        },
    },
    // 選ばなければ、見たサイドを切って置きなおし、このカードはトラッシュする（公式 Q&A のヒスイのヘビーボール）。
    Whole {
        key: "ウラになっている自分のサイドのオモテをすべて見る。その中からたねポケモンを1枚選び、\
              相手に見せて、この「{card_name}」と入れ替えて、手札に加える。\
              見たサイドや入れ替えたカードはすべてウラにして切り、サイドとして置く。",
        build: |_, v| {
            let (seen, chosen, this) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let among = CardSource::Chosen(seen);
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
                choose(among, CardFilter::BasicPokemon, up_to(1), chosen),
                Effect::when(at_least_one(Expr::Count(chosen)), swap),
                Effect::ShufflePrizes { player: YOU },
            ]);
            let any = at_least_one(Expr::FaceDownPrizes(YOU));
            Ok(UseEffect::new(look).when(any).into())
        },
    },
    // どちらか一方だけを 1 枚でもよい（公式 Q&A のクララ）。
    Whole {
        key: "自分のトラッシュからポケモンを{n}枚までと、基本エネルギーを{n}枚まで選び、\
              相手に見せて、手札に加える。（ポケモンまたは基本エネルギーのどちらかだけでもよい。）",
        build: |p, v| {
            let (pokemon, energies) = (v.fresh()?, v.fresh()?);
            let to = Destination::Hand;
            Ok(Effect::seq([
                choose(own_discard(), CardFilter::Pokemon, up_to(p.n(0)?), pokemon),
                choose(
                    own_discard(),
                    CardFilter::BasicEnergy,
                    up_to(p.n(1)?),
                    energies,
                ),
                Effect::MoveCardsRevealed { cards: pokemon, to },
                Effect::MoveCardsRevealed {
                    cards: energies,
                    to,
                },
            ])
            .into())
        },
    },
    Whole {
        key: "自分の手札を数えたあと、すべて山札にもどして切る。\
              その後、もどした枚数より{n}枚多くなるように、山札を引く。",
        build: |p, v| {
            let counted = v.fresh()?;
            let redraw = Effect::Draw {
                player: YOU,
                count: add(Expr::Count(counted), p.n(0)?),
            };
            Ok(Effect::seq([
                Effect::SetNumber {
                    value: hand(YOU),
                    store: counted,
                },
                Effect::ShuffleHandIntoDeck { player: YOU }.and_then(redraw),
            ])
            .into())
        },
    },
    Whole {
        key: "おたがいのたねポケモン（{type}ポケモンをのぞく）全員のにげるためのエネルギーは、\
              それぞれ{n}個ぶん多くなる。",
        build: |p, _| {
            let more = i8::try_from(p.params.signed(0)?);
            let more = more.map_err(|_| BuildError::Unsupported("数が大きすぎる"))?;
            let basics = both(Position::Any).of_stage(Stage::Basic);
            let basics = Recipients::Field(basics.except_type(p.params.energy_type(0)?));
            let cost = ContinuousEffect::RetreatCost(more);
            Ok(vec![Passive::new(basics, cost)].into())
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、自分の手札からエネルギーをたねポケモン\
              （{type}ポケモンをのぞく）につけるたび、そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            let basic = traits(PokemonTraits {
                stage: Some(Stage::Basic),
                except_type: Some(p.params.energy_type(0)?),
                ..PokemonTraits::default()
            });
            let counters = place(Target::This, Expr::Const(p.n(0)?));
            Ok(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::Field(Whose::Both)),
                effect: Effect::when(Cond::Matches(Target::This, basic), counters),
            }
            .into())
        },
    },
    // 山札が無くても使え、サイドを見られる（公式 Q&A のナナミの手助け）。
    Whole {
        key: "自分の山札を{n}枚引く。ウラになっている自分のサイドのオモテをすべて見てから、もとにもどす。",
        build: |p, v| {
            Ok(Effect::seq([
                draw(p.n(0)?),
                Effect::LookAtPrizes {
                    player: YOU,
                    store: v.fresh()?,
                },
            ])
            .into())
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚見て、その中からカードを好きなだけ選び、トラッシュする。\
              残りのカードは好きな順番に入れ替えて、山札の上にもどす。",
        build: |p, v| {
            let (looked, chosen, ordered) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let from = CardSource::Looked(looked);
            Ok(Effect::seq([
                Effect::LookAtDeckTop {
                    player: YOU,
                    count: Expr::Const(p.n(0)?),
                    store: looked,
                },
                choose(from, CardFilter::Any, Selection::AnyNumber, chosen),
                move_to(chosen, Destination::Discard),
                put_on_top(looked, ordered),
            ])
            .into())
        },
    },
];
