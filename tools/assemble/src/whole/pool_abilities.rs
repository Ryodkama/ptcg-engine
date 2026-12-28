//! C++ 版にあるカードの、特性の効果文の全体の型（[`super`]）。

use ptcg_cards::parts::{
    activated_when, benched_from_hand, declared, declared_and_triggered, passives, triggered,
    triggered_once,
};
use ptcg_engine::{
    Ability, AbilityLimit, AttackerKind, CardFilter, CardSource, CardTag, Cmp, Cond,
    ContinuousEffect, DamageCondition, DamageSize, Declared, DeclaredWhen, Destination, Duration,
    Effect, EnergyFilter, Expr, FieldFilter, FieldState, KnockOutCondition, Passive,
    PassiveCondition, PlayerSpec, PokemonFilter, PokemonGroup, PokemonTraits, Position, Recipients,
    Stage, SwitchReceiver, TagFilter, Target, TrainerKind, Trigger, TriggerPokemon, TriggerWhen,
    UseCost, UseEffect, Whose,
};

use super::Whole;
use super::decks::{place, small};
use crate::phrase::field::own_discard;
use crate::phrase::{
    Bound, BuildError, all_cards, at_least_one, choose_pokemon, discard_all, exactly, hand,
    hand_of, mul, own_deck, units, up_to,
};
use crate::slot::{name_part, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;
/// 相手のポケモンからのワザのダメージできぜつした。
const BY_OPPONENTS_ATTACK: KnockOutCondition =
    KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon);
/// 相手の「ポケモンex」からのワザのダメージできぜつした。
const BY_OPPONENTS_EX: KnockOutCondition =
    KnockOutCondition::AttackDamageFromOpponentsWithTag(CardTag::Ex);

fn own(position: Position) -> FieldFilter {
    FieldFilter::new(Whose::Own, position)
}

/// このポケモンがバトル場かベンチにいるかぎり。
fn this_at(position: Position) -> PassiveCondition {
    PassiveCondition::Holder(own(position))
}

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

/// ワザを使ったポケモンに、このポケモンについている `{type}` エネルギーの数×`{n}` 個のダメカンをのせる。
fn counters_for_each_energy(p: &Bound, when: TriggerWhen) -> Result<Ability, BuildError> {
    let energies = Expr::EnergiesOf(Target::This, p.params.energy_type(0)?);
    let effect = place(Target::AttackUser, mul(energies, p.n(0)?));
    Ok(triggered(Trigger { when, effect }))
}

/// 自分のトラッシュか山札から「」のカードを選ぶ。
fn named(p: &Bound, index: usize) -> Result<CardFilter, BuildError> {
    Ok(CardFilter::SameName(p.params.card(index)?))
}

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "このポケモンがいるかぎり、名前に「ロトム」とつく自分のポケモン全員は、それぞれ\
              「ポケモンのどうぐ」を{n}枚までつけられる。\
              （この特性がなくなったとき、多くついている「ポケモンのどうぐ」をトラッシュする。）",
        build: |p, _| {
            let own = FieldFilter::new(Whose::Own, Position::Any);
            let named = Recipients::Field(own.name_contains(name_part("ロトム")?));
            let capacity = ContinuousEffect::ToolCapacity(small(p.n(0)?)?);
            Ok(passives(vec![Passive::new(named, capacity)]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分のバトル場の{type}ポケモンが、\
              相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            Ok(triggered(Trigger {
                when: TriggerWhen::OwnDamagedInActiveByOpponent(p.params.energy_type(0)?),
                effect: place(Target::AttackUser, Expr::Const(p.n(0)?)),
            }))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、自分の手札からエネルギーをポケモンにつけるたび、\
              そのポケモンのHPを「{n}」回復する。",
        build: |p, _| {
            let heal = Effect::Heal {
                target: Target::EventPokemon,
                amount: Expr::Const(p.n(0)?),
            };
            let own = TriggerPokemon::Field(Whose::Own);
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(own),
                effect: Effect::when(Cond::IsActive(Target::This), heal),
            }))
        },
    },
    Whole {
        key: "このポケモンが、相手のポケモンからワザのダメージを受けたとき、\
              このポケモンについている{type}エネルギーの数×{n}個ぶんのダメカンを、\
              ワザを使ったポケモンにのせる。",
        build: |p, _| counters_for_each_energy(p, TriggerWhen::DamagedByOpponent),
    },
    Whole {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              このポケモンについている{type}エネルギーの数×{n}個ぶんのダメカンを、\
              ワザを使ったポケモンにのせる。",
        build: |p, _| counters_for_each_energy(p, TriggerWhen::DamagedInActiveByOpponent),
    },
    Whole {
        key: "このポケモンは、「{card_name}」から進化する「ポケモンex」を手札から出して、\
              このポケモンにのせて進化できる。（最初の自分の番や、出したばかりの番には進化できない。）",
        build: |p, _| {
            Ok(passives(vec![this(ContinuousEffect::EvolvesFromHandAs {
                name: p.params.card(0)?,
                into: CardTag::Ex,
            })]))
        },
    },
    Whole {
        key: "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              トラッシュせず、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）",
        build: |_, _| {
            let back = ContinuousEffect::KnockedOutToHand(BY_OPPONENTS_ATTACK);
            Ok(passives(vec![this(back)]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、「ポケモンのどうぐ」がついている相手のバトルポケモンが使うワザの\
              ダメージは「-{n}」される。",
        build: |p, _| {
            let with_tool = FieldFilter::new(Whose::Opponent, Position::Active).with_tool();
            let less = ContinuousEffect::DamageDealt {
                amount: -p.params.signed(0)?,
                when: DamageCondition::Always,
            };
            Ok(passives(vec![Passive::new(
                Recipients::Field(with_tool),
                less,
            )]))
        },
    },
    // 自分のワザのダメージと、ベンチで受けるダメージでも投げる（公式 Q&A のチラチーノex）。
    Whole {
        key: "このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。\
              オモテなら、このポケモンはそのダメージを受けない。",
        build: |_, _| {
            Ok(passives(vec![this(
                ContinuousEffect::AvoidAttackDamageOnHeads,
            )]))
        },
    },
    Whole {
        key: "このポケモンに{type}エネルギーがついているなら、このポケモンがワザのダメージを受けるとき、\
              自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。",
        build: |p, _| {
            let energy = EnergyFilter::AtLeast {
                energy_type: p.params.energy_type(0)?,
                count: 1,
            };
            let holder = PassiveCondition::Holder(own(Position::Any).with_energy(energy));
            let avoid = this(ContinuousEffect::AvoidAttackDamageOnHeads);
            Ok(passives(vec![avoid.only_while(holder)]))
        },
    },
    Whole {
        key: "このポケモンが、ワザのダメージを受けてきぜつするとき、自分はコインを1回投げる。\
              オモテなら、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。",
        build: |_, _| Ok(passives(vec![this(ContinuousEffect::SurviveAttackOnHeads)])),
    },
    Whole {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              このポケモンについている「基本{type}エネルギー」を{n}枚まで選び、\
              ベンチポケモン1匹につけ替える。",
        build: |p, v| {
            let (chosen, to) = (v.fresh()?, v.fresh()?);
            let from = CardSource::Attached(Target::This);
            let basics = CardFilter::BasicEnergyOf(p.params.energy_type(0)?);
            let bench = PokemonGroup::Bench(YOU);
            let give = Effect::seq([
                choose_pokemon(bench, PokemonFilter::Any, 1, to),
                Effect::AttachEnergy {
                    cards: chosen,
                    to: Target::Chosen(to),
                },
            ]);
            let choose = Effect::ChooseCards {
                chooser: YOU,
                from,
                filter: basics,
                selection: up_to(p.n(0)?),
                store: chosen,
            };
            let chose = at_least_one(Expr::Count(chosen));
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageInActive(
                        DamageCondition::OpponentsPokemon,
                    ),
                },
                effect: Effect::when(
                    Cond::has_pokemon(bench, PokemonFilter::Any),
                    Effect::seq([choose, Effect::when(chose, give)]),
                ),
            }))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札から「ポケモンのどうぐ」を1枚選び、このポケモンにつける。そして山札を切る。",
        build: |_, v| {
            let tool = v.fresh()?;
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: YOU,
                        from: own_deck(),
                        filter: CardFilter::Trainer(TrainerKind::Tool),
                        selection: exactly(1),
                        store: tool,
                    },
                    Effect::AttachTool {
                        cards: tool,
                        to: Target::This,
                    },
                    Effect::ShuffleDeck { player: YOU },
                ]),
            )))
        },
    },
    // 弱点・抵抗力と、ダメージを変える効果を計算したあとのダメージで比べ、ベンチでも働く（公式 Q&A の
    // カジリガメ）。
    Whole {
        key: "このポケモンは、相手のポケモンから「{n}」以上のワザのダメージを受けない。",
        build: |p, _| {
            Ok(passives(vec![this(ContinuousEffect::NoAttackDamageOf {
                size: DamageSize::AtLeast(p.n(0)?),
                when: DamageCondition::OpponentsPokemon,
            })]))
        },
    },
    Whole {
        key: "自分の場に「テラスタル」のポケモンがいるなら、このポケモンが「{card_name}」を使うための\
              エネルギーは、{type}エネルギー{n}個になる。",
        build: |p, _| {
            let becomes = ContinuousEffect::AttackCostBecomes {
                attack: p.params.attack(0)?,
                energy_type: p.params.energy_type(0)?,
                count: small(p.n(0)?)?,
            };
            let tera = own(Position::Any).tagged(TagFilter::With(CardTag::Terastal));
            let with_tera = PassiveCondition::AtLeast {
                filter: tera,
                count: 1,
            };
            Ok(passives(vec![this(becomes).only_while(with_tera)]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の{type}タイプの進化ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let more = ContinuousEffect::DamageToOpponentsActive(p.params.signed(0)?);
            let typed = own(Position::Any).of_type(p.params.energy_type(0)?);
            let of = |stage| Passive::new(Recipients::Field(typed.of_stage(stage)), more);
            Ok(passives(vec![of(Stage::Stage1), of(Stage::Stage2)]))
        },
    },
    Whole {
        key: "このポケモンがベンチにいるかぎり、おたがいのベンチの2進化ポケモンの特性は、すべてなくなる。",
        build: |_, _| {
            let bench = FieldFilter::new(Whose::Both, Position::Bench).of_stage(Stage::Stage2);
            let negate = Passive::new(Recipients::Field(bench), ContinuousEffect::NegateAbilities);
            Ok(passives(vec![negate.only_while(this_at(Position::Bench))]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の{type}または{type}ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let (first, second) = (p.params.energy_type(0)?, p.params.energy_type(1)?);
            let either = own(Position::Any).of_either_type(first, second);
            let more = ContinuousEffect::DamageToOpponentsActive(p.params.signed(0)?);
            Ok(passives(vec![Passive::new(
                Recipients::Field(either),
                more,
            )]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、相手の場のポケモンと、そのポケモンについているすべてのカードは、\
              手札にもどせない。",
        build: |_, _| {
            let theirs = FieldFilter::new(Whose::Opponent, Position::Any);
            Ok(passives(vec![Passive::new(
                Recipients::Field(theirs),
                ContinuousEffect::CannotReturnToHand,
            )]))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のトラッシュから「{card_name}」を{n}枚まで選び、このポケモンにつける。",
        build: |p, v| {
            let chosen = v.fresh()?;
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: YOU,
                        from: own_discard(),
                        filter: named(p, 0)?,
                        selection: up_to(p.n(0)?),
                        store: chosen,
                    },
                    Effect::AttachEnergy {
                        cards: chosen,
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    Whole {
        key: "自分の番に1回使える。自分の山札から「基本{type}エネルギー」と「基本{type}エネルギー」を\
              それぞれ{n}枚まで選び、自分の{type}または{type}ポケモンに好きなようにつける。\
              そして山札を切る。",
        build: |p, v| {
            let energy = |index| Ok::<_, BuildError>(p.params.energy_type(index)?);
            let (one, to) = (v.fresh()?, v.fresh()?);
            let among = traits(PokemonTraits {
                energy_type: Some(energy(2)?),
                or_type: Some(energy(3)?),
                ..PokemonTraits::default()
            });
            let field = PokemonGroup::Field(YOU);
            let (mut choose, mut attach) = (Vec::new(), Vec::new());
            for index in 0..2 {
                let store = v.fresh()?;
                choose.push(Effect::ChooseCards {
                    chooser: YOU,
                    from: own_deck(),
                    filter: CardFilter::BasicEnergyOf(energy(index)?),
                    selection: up_to(p.n(0)?),
                    store,
                });
                attach.push(Effect::attach_freely_among(store, field, among, one, to));
            }
            choose.extend(attach);
            choose.push(Effect::ShuffleDeck { player: YOU });
            let usage = UseEffect::new(Effect::Seq(choose)).when(Cond::has_pokemon(field, among));
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    // 山札が無ければ使えない（公式 Q&A のカスミのコダック）。
    Whole {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。自分の山札を下から{n}枚トラッシュする。\
              その後、このポケモンについているカードをすべてトラッシュし、このポケモンを山札の上にもどす。",
        build: |p, v| {
            let (bottom, this) = (v.fresh()?, v.fresh()?);
            let mill = Effect::seq([
                Effect::LookAtDeckBottom {
                    player: YOU,
                    count: Expr::Const(p.n(0)?),
                    store: bottom,
                },
                Effect::MoveCards {
                    cards: bottom,
                    to: Destination::Discard,
                },
            ]);
            let mut strip =
                |from| Ok::<_, BuildError>(discard_all(from, CardFilter::Any, v.fresh()?));
            let leave = Effect::seq([
                strip(CardSource::Tools(Target::This))?,
                strip(CardSource::Attached(Target::This))?,
                Effect::CollectPokemon {
                    target: Target::This,
                    store: this,
                },
                Effect::MoveCards {
                    cards: this,
                    to: Destination::DeckTop,
                },
            ]);
            let benched = Cond::Not(Box::new(Cond::IsActive(Target::This)));
            let possible = Cond::And(vec![benched, at_least_one(all_cards(own_deck()))]);
            let usage = UseEffect::new(mill.and_then(leave)).when(possible);
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    Whole {
        key: "自分の{type}ポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。\
              きぜつしたポケモンについている「基本{type}エネルギー」はトラッシュせず、すべて手札にもどす。",
        build: |p, v| {
            let energies = v.fresh()?;
            let from = CardSource::Attached(Target::EventPokemon);
            let filter = CardFilter::BasicEnergyOf(p.params.energy_type(1)?);
            let attached = Expr::CardsMatching {
                from,
                filter: filter.clone(),
            };
            let back = Effect::seq([
                Effect::CollectCards {
                    from,
                    filter,
                    store: energies,
                },
                Effect::MoveCards {
                    cards: energies,
                    to: Destination::Hand,
                },
            ]);
            let wish = Effect::Optional {
                chooser: YOU,
                effect: Box::new(back),
            };
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::OfType(Whose::Own, p.params.energy_type(0)?),
                    when: BY_OPPONENTS_ATTACK,
                },
                effect: Effect::when(at_least_one(attached), wish),
            }))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、相手が手札からポケモンを出して進化させるたび、\
              そのポケモンにダメカンを{n}個のせる。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |p, _| {
            let theirs = TriggerPokemon::Field(Whose::Opponent);
            Ok(triggered_once(Trigger {
                when: TriggerWhen::EvolvedFromHand(theirs),
                effect: place(Target::EventPokemon, Expr::Const(p.n(0)?)),
            }))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、相手のたねポケモン全員に、\
              それぞれダメカンを{n}個のせる。",
        build: |p, v| {
            let basics = v.fresh()?;
            let counters = Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(OPPONENT),
                    filter: PokemonFilter::OfStage(Stage::Basic),
                    store: basics,
                },
                place(Target::Chosen(basics), Expr::Const(p.n(0)?)),
            ]);
            Ok(triggered(Trigger {
                when: TriggerWhen::Checkup,
                effect: Effect::when(Cond::IsActive(Target::This), counters),
            }))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、相手は手札から特性を持つポケモン（{kind}をのぞく）を\
              場に出せない。",
        build: |p, _| {
            let forbid = ContinuousEffect::CannotPlayPokemonWithAbility {
                except: Some(p.tag(0)?),
            };
            let players = Recipients::Players(Whose::Opponent);
            let passive = Passive::new(players, forbid);
            Ok(passives(vec![
                passive.only_while(this_at(Position::Active)),
            ]))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、相手は手札から「グッズ」を出して使えず、\
              「ポケモンのどうぐ」も出してつけられない。",
        build: |_, _| {
            let forbid = |kind| {
                let players = Recipients::Players(Whose::Opponent);
                let passive = Passive::new(players, ContinuousEffect::CannotPlay(kind));
                passive.only_while(this_at(Position::Active))
            };
            Ok(passives(vec![
                forbid(TrainerKind::Item),
                forbid(TrainerKind::Tool),
            ]))
        },
    },
    // 山札の上のカードは、入れ替える手札を選ぶまえには見られない（公式 Q&A のデカグース）。
    Whole {
        key: "自分の番に1回使える。自分の手札を1枚選び、山札の上のカードと入れ替える。",
        build: |_, v| {
            let (chosen, top) = (v.fresh()?, v.fresh()?);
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
            let possible = Cond::And(vec![
                at_least_one(hand(YOU)),
                at_least_one(all_cards(own_deck())),
            ]);
            let usage = UseEffect::new(swap).when(possible);
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札から「{card_name}」を{n}枚選び、ベンチに出す。そして山札を切る。",
        build: |p, v| {
            let to = Destination::Bench;
            let call = Effect::search_deck(named(p, 0)?, exactly(p.n(0)?), to, v.fresh()?);
            Ok(declared(Declared::new(DeclaredWhen::Evolved, call)))
        },
    },
    // サイドを多くとる効果があっても、とれない（公式 Q&A のヌケニン）。
    Whole {
        key: "このポケモンが、相手の「ポケモンex」からワザのダメージを受けてきぜつしても、\
              相手はサイドをとれない。",
        build: |_, _| {
            let none = ContinuousEffect::NoPrizesTaken(BY_OPPONENTS_EX);
            Ok(passives(vec![this(none)]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の{type}ポケモンが、相手の「ポケモンex」からワザのダメージを\
              受けてきぜつしたとき、とられるサイドは{n}枚少なくなる。この特性の効果は重ならない。",
        build: |p, _| {
            let amount = i8::try_from(p.n(0)?);
            let amount = amount.map_err(|_| BuildError::Unsupported("数が大きすぎる"))?;
            let typed = own(Position::Any).of_type(p.params.energy_type(0)?);
            let fewer = ContinuousEffect::PrizesTaken {
                amount: -amount,
                when: BY_OPPONENTS_EX,
            };
            Ok(passives(vec![
                Passive::new(Recipients::Field(typed), fewer).once(),
            ]))
        },
    },
    Whole {
        key: "このポケモンが、相手の{type}または{type}ポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p, _| {
            let kind = |index| Ok::<_, BuildError>(Some(p.params.energy_type(index)?));
            let less = ContinuousEffect::DamageTakenFromOpponents {
                amount: -p.params.signed(0)?,
                from: AttackerKind::OfAnyType([kind(0)?, kind(1)?, None, None]),
            };
            Ok(passives(vec![this(less)]))
        },
    },
    // バトルポケモンが場を離れたときは働かない（公式 Q&A のムウマージex）。いた場所は、もどったときに見る。
    Whole {
        key: "このポケモンがバトル場にいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、\
              新しく出てきたポケモンを{condition}にする。",
        build: |p, _| {
            let new = Target::Active(OPPONENT);
            let condition = Effect::apply_condition(new, p.params.condition(0)?);
            Ok(triggered(Trigger {
                when: TriggerWhen::OpponentsActiveBenched(Position::Active),
                effect: condition,
            }))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、\
              そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            Ok(triggered(Trigger {
                when: TriggerWhen::OpponentsActiveBenched(Position::Any),
                effect: place(Target::EventPokemon, Expr::Const(p.n(0)?)),
            }))
        },
    },
    // 自分のワザの効果でトラッシュしたときは働かない（公式 Q&A のナットレイ）。
    Whole {
        key: "相手の番に、このカードが相手のワザ・特性・グッズ・サポートの効果で山札からトラッシュされたとき、\
              相手の山札を上から{n}枚トラッシュする。",
        build: |p, v| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DiscardedFromDeckByOpponent,
                effect: Effect::DiscardDeckTop {
                    player: OPPONENT,
                    count: Expr::Const(p.n(0)?),
                    store: v.fresh()?,
                },
            }))
        },
    },
    // 進化させたときに使わなくても、きぜつしたときに使える（公式 Q&A のフライゴン）。
    Whole {
        key: "自分の番に、このカードを手札から出して進化させたときと、\
              このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、それぞれ1回使える。\
              相手の山札を上から{n}枚トラッシュする。",
        build: |p, v| {
            let (evolving, knocked_out) = (v.fresh()?, v.fresh()?);
            let count = Expr::Const(p.n(0)?);
            let mill = |store| Effect::DiscardDeckTop {
                player: OPPONENT,
                count: count.clone(),
                store,
            };
            let when = TriggerWhen::KnockedOut {
                pokemon: TriggerPokemon::This,
                when: KnockOutCondition::AttackDamageInActive(DamageCondition::OpponentsPokemon),
            };
            Ok(declared_and_triggered(
                Declared::new(DeclaredWhen::Evolved, mill(evolving)),
                Trigger {
                    when,
                    effect: Effect::Optional {
                        chooser: YOU,
                        effect: Box::new(mill(knocked_out)),
                    },
                },
            ))
        },
    },
    Whole {
        key: "このポケモンがベンチにいて、自分の場に「メガシンカex」がいるなら、自分の番に1回使える。\
              このポケモンをバトルポケモンと入れ替える。",
        build: |_, v| {
            let this = v.fresh()?;
            let switch = Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: this,
                },
                Effect::Switch {
                    player: YOU,
                    with: this,
                    receiver: SwitchReceiver::Benched,
                },
            ]);
            let mega = PokemonFilter::WithTag(CardTag::MegaEx);
            let possible = Cond::And(vec![
                Cond::Not(Box::new(Cond::IsActive(Target::This))),
                Cond::has_pokemon(PokemonGroup::Field(YOU), mega),
            ]);
            let usage = UseEffect::new(switch).when(possible);
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    Whole {
        key: "このポケモンが使うワザの、相手のバトル場の特性を持つポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let more = ContinuousEffect::DamageToOpponentsActiveWithAbility(p.params.signed(0)?);
            Ok(passives(vec![this(more)]))
        },
    },
    Whole {
        key: "自分の番に1回使える。このポケモンにダメカンを{n}個のせる。\
              その場合、この番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let hurt = place(Target::This, Expr::Const(p.n(0)?));
            let more = Effect::ApplyContinuous {
                target: Target::This,
                effect: ContinuousEffect::DamageToOpponentsActive(p.params.signed(1)?),
                duration: Duration::ThisTurn,
            };
            let usage = UseEffect::new(hurt.and_then(more));
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    Whole {
        key: "自分の番に何回でも使える。自分の場のポケモンについているエネルギーを{n}個選び、\
              このポケモンにつけ替える。",
        build: |p, v| {
            let energy = v.fresh()?;
            let gather = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Attached(Target::FieldExceptThis(YOU)),
                    filter: CardFilter::Any,
                    selection: units(p.n(0)?),
                    store: energy,
                },
                Effect::AttachEnergy {
                    cards: energy,
                    to: Target::This,
                },
            ]);
            let usage = UseEffect::new(gather);
            Ok(activated_when(AbilityLimit::Unlimited, usage))
        },
    },
    Whole {
        key: "自分の番に、自分の手札から「{card_name}」を{n}枚トラッシュするなら、1回使える。\
              相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |p, v| {
            let cost = UseCost::DiscardFromHand {
                filter: named(p, 0)?,
                count: small(p.n(0)?)?,
            };
            let usage = UseEffect::new(Effect::gust_opponent(v.fresh()?)).cost(cost);
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    // --- 上の型と同じしくみで書ける、一覧の外のカード ---
    Whole {
        key: "このポケモンがいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、\
              新しく出てきたポケモンを{condition}にする。",
        build: |p, _| {
            let new = Target::Active(OPPONENT);
            Ok(triggered(Trigger {
                when: TriggerWhen::OpponentsActiveBenched(Position::Any),
                effect: Effect::apply_condition(new, p.params.condition(0)?),
            }))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、\
              そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            let theirs = TriggerPokemon::Field(Whose::Opponent);
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(theirs),
                effect: place(Target::EventPokemon, Expr::Const(p.n(0)?)),
            }))
        },
    },
    Whole {
        key: "自分の場に「{card_name}」がいるなら、はたらく。\
              このポケモンがいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、\
              そのポケモンにダメカンを{n}個のせる。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |p, _| {
            let theirs = TriggerPokemon::Field(Whose::Opponent);
            let partner = PokemonFilter::SameName(p.params.card(0)?);
            let partner = Cond::has_pokemon(PokemonGroup::Field(YOU), partner);
            let counters = place(Target::EventPokemon, Expr::Const(p.n(0)?));
            Ok(triggered_once(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(theirs),
                effect: Effect::when(partner, counters),
            }))
        },
    },
    Whole {
        key: "このポケモンが{condition}なら、このポケモンがワザのダメージを受けるとき、\
              自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。",
        build: |p, _| {
            let state = FieldState::InCondition(p.params.condition(0)?);
            let holder = PassiveCondition::Holder(own(Position::Any).in_state(state));
            let avoid = this(ContinuousEffect::AvoidAttackDamageOnHeads);
            Ok(passives(vec![avoid.only_while(holder)]))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分のバトルポケモンのHPを「{n}」回復し、特殊状態も1つ回復する。",
        build: |p, _| {
            let active = Target::Active(YOU);
            let heal = Effect::seq([
                Effect::Heal {
                    target: active,
                    amount: Expr::Const(p.n(0)?),
                },
                Effect::RecoverCondition {
                    target: active,
                    condition: None,
                },
            ]);
            Ok(declared(Declared::new(DeclaredWhen::PlayedToBench, heal)))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、相手の{condition}のポケモンは、進化・退化しても\
              {condition}が回復しない。",
        build: |p, _| {
            let condition = p.params.condition(0)?;
            if condition != p.params.condition(1)? {
                return Err(BuildError::Unsupported("残る特殊状態が違う"));
            }
            let theirs = FieldFilter::new(Whose::Opponent, Position::Any);
            let affected = theirs.in_state(FieldState::InCondition(condition));
            Ok(passives(vec![Passive::new(
                Recipients::Field(affected),
                ContinuousEffect::KeepsCondition(condition),
            )]))
        },
    },
    Whole {
        key: "このポケモンがベンチにいるかぎり、自分の「{card_name}」が使うワザの、\
              相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let named = own(Position::Any).named(p.params.card(0)?);
            let more = ContinuousEffect::DamageToOpponentsActive(p.params.signed(0)?);
            let passive = Passive::new(Recipients::Field(named), more);
            Ok(passives(vec![passive.only_while(this_at(Position::Bench))]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、相手のバトル場の進化ポケモンのにげるためのエネルギーは、\
              {n}個ぶん多くなる。",
        build: |p, _| {
            let more = i8::try_from(p.n(0)?);
            let more = more.map_err(|_| BuildError::Unsupported("エネルギーの数が多すぎる"))?;
            let active = FieldFilter::new(Whose::Opponent, Position::Active);
            let of = |stage| {
                let evolved = Recipients::Field(active.of_stage(stage));
                Passive::new(evolved, ContinuousEffect::RetreatCost(more))
            };
            Ok(passives(vec![of(Stage::Stage1), of(Stage::Stage2)]))
        },
    },
    // --- 手札から使い、このカードをベンチに出す ---
    Whole {
        key: "自分の番に、このカードが手札にあり、自分の場に{type}タイプの「メガシンカex」がいるなら、\
              1回使える。このカードをベンチに出す。",
        build: |p, _| {
            let mega = traits(PokemonTraits {
                energy_type: Some(p.params.energy_type(0)?),
                tag: Some(CardTag::MegaEx),
                ..PokemonTraits::default()
            });
            Ok(benched_from_hand(Cond::has_pokemon(
                PokemonGroup::Field(YOU),
                mega,
            )))
        },
    },
    Whole {
        key: "自分の番に、このカードが手札にあり、相手の場に2進化ポケモンがいるなら、1回使える。\
              このカードをベンチに出す。",
        build: |_, _| {
            let stage2 = PokemonFilter::OfStage(Stage::Stage2);
            Ok(benched_from_hand(Cond::has_pokemon(
                PokemonGroup::Field(OPPONENT),
                stage2,
            )))
        },
    },
    Whole {
        key: "自分の番に、このカードが手札にあり、自分のサイドの残り枚数が、\
              相手のサイドの残り枚数より多いなら、1回使える。このカードをベンチに出す。",
        build: |_, _| {
            Ok(benched_from_hand(Cond::Compare(
                Expr::PrizesRemaining(YOU),
                Cmp::Gt,
                Expr::PrizesRemaining(OPPONENT),
            )))
        },
    },
];
