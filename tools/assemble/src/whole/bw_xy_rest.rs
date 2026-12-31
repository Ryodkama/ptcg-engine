//! BW 期と XY 期の残りのカードの、効果文の全体の型（[`super`]、#364）。

use ptcg_cards::parts::{
    AttackText, TrainerText, activated_in_hand, activated_when, effects, passives,
    placed_going_second, triggered,
};
use ptcg_cards::skill_name_id;
use ptcg_engine::{
    Ability, AbilityLimit, AttachedForm, AttackLender, AttackSource, AttackerKind, CardFilter,
    CardSource, CardTag, Cond, ConditionImmunity, ContinuousEffect, DamageCondition, Destination,
    Duration, Effect, Expr, FieldFilter, Flips, KnockOutCondition, Passive, PassiveCondition,
    PassiveCount, PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup, PokemonTraits, Position,
    PrizeChange, Provides, Recipients, SpecialCondition, SpecialEnergyDef, SwitchReceiver, Target,
    TrainerKind, Trigger, TriggerPokemon, TriggerWhen, UseEffect, Var, Whose,
};

use super::Whole;
use super::black_white::flip;
use super::decks::{choose_and_restrict_attack, small, spread_counters_of};
use super::pool_attacks::when_heads;
use super::sword_shield::once_a_turn;
use crate::phrase::field::own_discard;
use crate::phrase::passive::at;
use crate::phrase::{
    Bound, BuildError, Vars, choose_pokemon, continuous, discard_all, exactly, hand_of,
    look_at_hand, not, own_deck, up_to,
};
use crate::slot::traits;

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

fn choose_card(from: CardSource, filter: CardFilter, store: Var) -> Effect {
    Effect::ChooseCards {
        chooser: YOU,
        from,
        filter,
        selection: exactly(1),
        store,
    }
}

/// このポケモンを、「ポケモンのどうぐ」をまだつけられる、自分の別のポケモンにつける。
fn as_tool(v: &mut Vars) -> Result<UseEffect, BuildError> {
    let to = v.fresh()?;
    let other = traits(PokemonTraits {
        except_this: true,
        tool_room: true,
        ..PokemonTraits::default()
    });
    Ok(UseEffect::new(Effect::seq([
        choose_pokemon(PokemonGroup::Field(YOU), other, 1, to),
        Effect::AttachThisCard {
            to: Target::Chosen(to),
        },
    ])))
}

/// 「このカードは、ポケモンについているかぎり、`energy_type` 番目のタイプのエネルギー●個ぶんとしてはたらく」。
fn energy_form(p: &Bound, energy_type: usize) -> Result<AttachedForm, BuildError> {
    let provides = Provides::Type(p.params.energy_type(energy_type)?);
    let units = small(p.n(0)?)?;
    Ok(AttachedForm::Energy(SpecialEnergyDef::new(provides, units)))
}

/// `from` のワザを 1 つ選び、必要なエネルギーがこのポケモンについていれば、このワザとして使う。GX ワザなどの残りを
/// 選ぶときに見られるように、使う命令は条件の中に入れない。
fn copy_with_energy(from: PokemonGroup, v: &mut Vars) -> Result<AttackText, BuildError> {
    let attack = v.fresh()?;
    Ok(effects(Effect::seq([
        Effect::ChooseAttack {
            chooser: YOU,
            from: AttackSource::Pokemon(from, PokemonFilter::Any),
            optional: false,
            store: attack,
        },
        Effect::when(not(Cond::HasEnergyFor(attack)), Effect::FailAttack),
        Effect::UseAttack(attack),
    ])))
}

/// `player` が `duration` の間受ける効果。
fn on_player(
    player: PlayerSpec,
    recipients: Recipients,
    effect: ContinuousEffect,
    duration: Duration,
) -> Effect {
    Effect::ApplyContinuousToPlayer {
        player,
        recipients,
        effect,
        duration,
        per: None,
    }
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // 使えないサポートは選べない（公式 Q&A のスリーパーとハウ、エリートトレーナー、バイバニラ）。
    Whole {
        key: "相手の手札を見る。のぞむなら、その中からサポートを1枚選んでよい。\
              その場合、そのサポートを相手プレイヤーに使わせる。\
              ただし、そのサポートの効果で選ぶカードやポケモンなどは、このワザを使ったプレイヤーが決める。\
              （使ったサポートはトラッシュする。）",
        build: |_, v| {
            let (seen, card) = (v.fresh()?, v.fresh()?);
            Ok(effects(Effect::seq([
                look_at_hand(seen),
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Chosen(seen),
                    filter: CardFilter::UsableSupporter,
                    selection: up_to(1),
                    store: card,
                },
                Effect::LetOpponentUse(card),
            ])))
        },
    },
    // GX ワザも使い、自分の 1 回に数える。もう使っていれば、何も起きない（公式 Q&A のウソッキー）。
    Whole {
        key: "前の相手の番に、相手のポケモンがワザを使っていたなら、そのワザをこのワザとして使う。",
        build: |_, _| {
            Ok(effects(Effect::UseRecordedAttack {
                player: OPPONENT,
                except_gx: false,
                order: None,
            }))
        },
    },
    // 選べるのは、使えないワザでもよい（公式 Q&A のエルフーン「アンコール」）。
    Whole {
        key: "相手のバトルポケモンが持っているワザを1つ選ぶ。\
              次の相手の番、このワザを受けた相手のバトルポケモンは、選ばれたワザしか使えない。",
        build: |_, v| choose_and_restrict_attack(true, v),
    },
    Whole {
        key: "相手のバトルポケモンが持っているワザを1つ選ぶ。\
              選んだワザに必要なエネルギーが、このポケモンについているなら、\
              選んだワザをこのワザとして使う。",
        build: |_, v| copy_with_energy(PokemonGroup::Active(OPPONENT), v),
    },
    Whole {
        key: "相手の場のポケモンが持っているワザを1つ選び、このワザとして使う。\
              選んだワザに必要なエネルギーがこのポケモンについていなければ、このワザは失敗。",
        build: |_, v| copy_with_energy(PokemonGroup::Field(OPPONENT), v),
    },
    Whole {
        key: "次の自分の番、このポケモンが「{card_name}」で投げるコインの数は{n}回になる。",
        build: |p, _| {
            let attack = skill_name_id(p.params.card_name(0)?);
            let coins = ContinuousEffect::CoinsOfAttack {
                attack: attack.ok_or(BuildError::Unsupported("一覧に無いワザ"))?,
                count: small(p.n(0)?)?,
            };
            let next = Duration::OwnNextTurn;
            Ok(effects(continuous(Target::This, coins, next)))
        },
    },
    Whole {
        key: "コインを1回投げオモテなら、次の相手の番のはじめに、相手は山札を引けない。",
        build: |_, v| {
            let coins = v.fresh()?;
            let no_draw = on_player(
                OPPONENT,
                Recipients::Players(Whose::Own),
                ContinuousEffect::TurnDraw(0),
                Duration::OpponentsNextTurn,
            );
            Ok(effects(Effect::seq([
                flip(1, coins),
                Effect::when(Cond::heads(coins), no_draw),
            ])))
        },
    },
    // 選んだポケモンごとに、つけるどうぐを選ぶ。どうぐが 1 枚でもついていれば、もう 1 枚つけられるポケモンも選べない
    // （公式 Q&A のシンボラー）。
    Whole {
        key: "「ポケモンのどうぐ」がついていない自分のベンチポケモンを{n}匹まで選ぶ。\
              その後、選んだ数ぶんまでの「ポケモンのどうぐ」を自分の山札から選び、\
              選んだポケモンそれぞれにつける。そして山札を切る。",
        build: |p, v| {
            let (holders, chosen) = (v.fresh()?, v.fresh()?);
            let (each, tool) = (v.fresh()?, v.fresh()?);
            let bench = PokemonGroup::Bench(YOU);
            let with_tool = traits(PokemonTraits {
                with_tool: true,
                ..PokemonTraits::default()
            });
            // 相手のポケモンにつけるどうぐは選べない（公式 Q&A の「ジャミングネット」）。
            let on_opponent = CardFilter::WithTag(CardTag::FlareGear);
            let own_tool =
                CardFilter::Trainer(TrainerKind::Tool).and(CardFilter::Not(Box::new(on_opponent)));
            let equip = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: own_deck(),
                    filter: own_tool,
                    selection: up_to(1),
                    store: tool,
                },
                Effect::AttachTool {
                    cards: tool,
                    to: Target::Chosen(each),
                },
            ]);
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: bench,
                    filter: with_tool,
                    store: holders,
                },
                Effect::ChoosePokemon {
                    chooser: YOU,
                    from: bench,
                    filter: PokemonFilter::Other(holders),
                    selection: up_to(p.n(0)?),
                    store: chosen,
                },
                Effect::ForEachPokemon {
                    pokemon: chosen,
                    each,
                    body: Box::new(equip),
                },
                Effect::ShuffleDeck { player: YOU },
            ])))
        },
    },
    Whole {
        key: "自分または相手の場のポケモンについている「ポケモンのどうぐ」を1枚選び、\
              選んだ側の場のポケモンにつけ替える。\
              （選んだ「ポケモンのどうぐ」をつけられるポケモンがいない場合、このワザは失敗。）",
        build: |_, v| {
            let (tool, to) = (v.fresh()?, v.fresh()?);
            let (both, takes) = (PokemonGroup::BothFields, PokemonFilter::TakesTool(tool));
            let nobody = not(Cond::has_pokemon(both, takes));
            Ok(effects(Effect::seq([
                choose_card(CardSource::Tools(Target::BothFields), CardFilter::Any, tool),
                Effect::when(nobody, Effect::FailAttack),
                choose_pokemon(both, takes, 1, to),
                Effect::AttachTool {
                    cards: tool,
                    to: Target::Chosen(to),
                },
            ])))
        },
    },
    // どうぐの効果は、効果を受けないポケモンを除けるように、それぞれのプレイヤーの場にかける。
    Whole {
        key: "次の相手の番の終わりまで、おたがいの場の「ポケモンのどうぐ」「スタジアム」の効果は、すべてなくなる。\
              （新しく場に出したカードもふくむ。）",
        build: |_, _| {
            let field = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any));
            let players = Recipients::Players(Whose::Both);
            let until = Duration::UntilEndOfOpponentsNextTurn;
            Ok(effects(Effect::seq([
                on_player(YOU, field, ContinuousEffect::NegateTools, until),
                on_player(OPPONENT, field, ContinuousEffect::NegateTools, until),
                on_player(YOU, players, ContinuousEffect::NegateStadiums, until),
            ])))
        },
    },
    Whole {
        key: "このワザを受けたポケモンがどくなら、\
              ポケモンチェックのとき、そのどくでのせるダメカンの数が{n}個多くなる。（この効果は重なる。）",
        build: |p, _| {
            Ok(effects(Effect::MorePoisonCounters {
                target: Target::Active(OPPONENT),
                count: small(p.n(0)?)?,
            }))
        },
    },
    Whole {
        key: "相手のベンチポケモンにのっているダメカンを好きなだけ選び、\
              相手の場のポケモンに好きなようにのせ替える。",
        build: |_, v| {
            let from = (PokemonGroup::Bench(OPPONENT), Target::Bench(OPPONENT));
            Ok(effects(Effect::seq(spread_counters_of(from, v)?)))
        },
    },
    // 「このワザを受けたポケモン」は、入れ替えの効果を受けた、新しいバトルポケモン。
    Whole {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              次の相手の番、このワザを受けたポケモンは、にげられない。",
        build: |_, v| {
            let chosen = v.fresh()?;
            let called = PokemonGroup::Bench(OPPONENT);
            Ok(effects(Effect::seq([
                choose_pokemon(called, PokemonFilter::Any, 1, chosen),
                Effect::Switch {
                    player: OPPONENT,
                    with: chosen,
                    receiver: SwitchReceiver::Benched,
                },
                continuous(
                    Target::Chosen(chosen),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "このポケモンは、バトル場にいるかぎり、相手のバトルポケモンと同じタイプになる。",
        build: |_, _| {
            let types = this(ContinuousEffect::TypesOfOpponentsActive);
            Ok(passives(vec![types.only_while(at(Position::Active))]))
        },
    },
    Whole {
        key: "このポケモンは、バトル場にいるかぎり、相手のバトルポケモンが持っているワザを使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |_, _| {
            let borrow = this(ContinuousEffect::UseAttacksOf(
                AttackLender::OpponentsActive,
            ));
            Ok(passives(vec![borrow.only_while(at(Position::Active))]))
        },
    },
    // どうぐの効果をなくすポケモンにもつけられ、なくなっていれば、相手の番の終わりにトラッシュしない（公式 Q&A の
    // クレッフィとツールジャマー、フラダリラボ）。
    Whole {
        key: "この特性は、このポケモンがベンチにいるなら、自分の番に1回使える。\
              このポケモンについているすべてのカードをトラッシュし、\
              このポケモンを「ポケモンのどうぐ」として自分のポケモンにつける。\
              このカードをつけているポケモンは、相手のM進化ポケモンからワザのダメージを受けない。\
              ポケモンについているこのカードは、相手の番の終わりにトラッシュする。",
        build: |_, v| {
            let mega = AttackerKind::WithTag(CardTag::MegaEvolution);
            let guard = this(ContinuousEffect::NoAttackDamageFromOpponents(mega));
            let benched = not(Cond::IsActive(Target::This));
            let discard = Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Opponent),
                effect: discard_all(CardSource::ThisCard, CardFilter::Any, v.fresh()?),
            };
            let form = AttachedForm::Tool {
                passives: vec![guard],
                triggers: vec![discard],
            };
            Ok(once_a_turn(as_tool(v)?.when(benched)).attached_as(form))
        },
    },
    // きぜつさせたので、相手はサイドをとる。ほかに雷ポケモンがいなければ使えない（公式 Q&A のマルマイン）。
    Whole {
        key: "この特性は、自分の番に1回使える。\
              このポケモンをきぜつさせ、このカードを特殊エネルギーとして自分の{type}ポケモンにつける\
              （このカード以外のカードはすべてトラッシュする）。\
              このカードは、ポケモンについているかぎり{type}エネルギー{n}個ぶんとしてはたらく。",
        build: |p, v| {
            let to = v.fresh()?;
            let other = traits(PokemonTraits {
                energy_type: Some(p.params.energy_type(0)?),
                except_this: true,
                ..PokemonTraits::default()
            });
            let field = PokemonGroup::Field(YOU);
            let attach = Effect::seq([
                choose_pokemon(field, other, 1, to),
                Effect::KnockOut {
                    target: Target::This,
                },
                Effect::AttachThisCard {
                    to: Target::Chosen(to),
                },
            ]);
            let usage = UseEffect::new(attach).when(Cond::has_pokemon(field, other));
            Ok(once_a_turn(usage).attached_as(energy_form(p, 1)?))
        },
    },
    Whole {
        key: "自分の番に1回使える。このポケモンについているカードをすべてトラッシュし、\
              このポケモンを「ポケモンのどうぐ」として、自分のポケモンにつける。\
              このカードをつけているポケモンがきぜつしたとき、相手がとるサイドは1枚少なくなる。",
        build: |_, v| {
            let fewer = this(ContinuousEffect::PrizesTaken {
                amount: -1,
                when: KnockOutCondition::Any,
            });
            let form = AttachedForm::Tool {
                passives: vec![fewer],
                triggers: Vec::new(),
            };
            Ok(once_a_turn(as_tool(v)?).attached_as(form))
        },
    },
    Whole {
        key: "このカードが手札にあるなら、自分の番に1回使える。\
              このカードを特殊エネルギーとして自分の「{card_name}（GXをふくむ）」につける。\
              このカードは、ポケモンについているかぎり{type}エネルギー{n}個ぶんとしてはたらく。",
        build: |p, v| {
            let to = v.fresh()?;
            let holder = traits(PokemonTraits {
                name: Some(p.params.card(0)?),
                or_name: Some(p.params.gx_card(0)?),
                ..PokemonTraits::default()
            });
            let attach = Effect::seq([
                choose_pokemon(PokemonGroup::Field(YOU), holder, 1, to),
                Effect::AttachThisCard {
                    to: Target::Chosen(to),
                },
            ]);
            Ok(activated_in_hand(UseEffect::new(attach)).attached_as(energy_form(p, 0)?))
        },
    },
    // 出しても、たねポケモンがあることにはならない（公式 Q&A のライボルト）。
    Whole {
        key: "自分が後攻プレイヤーなら、対戦準備でポケモンを場に出すとき、このカードを手札からウラにして\
              出してよい。",
        build: |_, _| Ok(placed_going_second()),
    },
    // スタジアムが無ければ使えない（公式 Q&A のゴチルゼル）。別の名前のスタジアムがトラッシュに無くても、前半は行える。
    Whole {
        key: "場に出ているスタジアムをトラッシュする。\
              その後、自分のトラッシュから別の名前のスタジアムを1枚選び、場に出す。\
              この特性は、自分の番に1回使える。",
        build: |_, v| {
            let (old, new) = (v.fresh()?, v.fresh()?);
            let put = Effect::seq([
                choose_card(own_discard(), CardFilter::OtherStadium(old), new),
                Effect::PutStadiumInPlay {
                    card: new,
                    turned: None,
                },
            ]);
            let discard = discard_all(CardSource::Stadium, CardFilter::Any, old);
            Ok(once_a_turn(UseEffect::new(discard.and_then(put))))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、相手の番に、相手が投げるコインは、\
              すべてウラとしてあつかう。",
        build: |_, _| {
            let opponent = Recipients::Players(Whose::Opponent);
            let tails = Passive::new(opponent, ContinuousEffect::CoinsAreTails);
            Ok(passives(vec![
                tails.only_while(PassiveCondition::ActiveInOpponentsTurn),
            ]))
        },
    },
    Whole {
        key: "このポケモンが、相手のポケモンから受けるワザのダメージは、\
              相手のバトルポケモンのにげるために必要なエネルギーの数×{n}ダメージぶん、小さくなる。",
        build: |p, _| {
            let amount =
                i16::try_from(p.n(0)?).map_err(|_| BuildError::Unsupported("数が大きすぎる"))?;
            let less = this(ContinuousEffect::DamageTaken {
                amount: -amount,
                when: DamageCondition::OpponentsPokemon,
            });
            Ok(passives(vec![
                less.per(PassiveCount::OpponentsActiveRetreatCost),
            ]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、このカードの持ち主とその手札は、\
              相手のポケモンが使うワザの効果を受けない。すでに受けている効果は、すべてなくなる。",
        build: |_, _| {
            let owner = Recipients::Players(Whose::Own);
            let shield = ContinuousEffect::NoAttackEffectsOnPlayer;
            Ok(passives(vec![Passive::new(owner, shield)]))
        },
    },
    // 重ねたカードが場に出せるかは、ベンチに出すときと同じ（公式 Q&A のヌケニンとチリーン「ちんもくのすず」）。
    Whole {
        key: "このポケモンは、自分の番に、手札からたねポケモンをこのカードの上にかさねて、そのポケモンになれる。\
              （このポケモンについていたカード・ダメカン・特殊状態・効果などは、\
              すべてかさねたポケモンに引きつぐ。）",
        build: |_, v| {
            let card = v.fresh()?;
            let basic = CardFilter::BasicPokemon.and(CardFilter::CanBeBenched);
            let become_it = Effect::seq([
                choose_card(hand_of(YOU), basic, card),
                Effect::Cover {
                    card,
                    pokemon: Target::This,
                },
            ]);
            let usage = UseEffect::new(become_it);
            Ok(activated_when(AbilityLimit::Unlimited, usage))
        },
    },
    // コインは、きぜつしたときの効果として投げる。ほかの、きぜつしたときの効果との順番は選べる（公式 Q&A の
    // セレビィとねがいのバトン）。
    Whole {
        key: "このポケモンがきぜつしたとき、自分はコインを1回投げる。\
              オモテなら、相手はサイドをとれず、このポケモンと、ついているすべてのカードを、\
              自分の山札にもどす。そして山札を切る。",
        build: |_, v| {
            let cards = v.fresh()?;
            let escape = Effect::seq([
                Effect::ChangePrizes {
                    target: Target::EventPokemon,
                    change: PrizeChange::NoPrizes,
                },
                Effect::CollectPokemon {
                    target: Target::EventPokemon,
                    store: cards,
                },
                Effect::MoveCards {
                    cards,
                    to: Destination::DeckTop,
                },
                Effect::ShuffleDeck { player: YOU },
            ]);
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::Any,
                },
                effect: when_heads(Flips::Times(Expr::Const(1)), v.fresh()?, escape),
            }))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    Whole {
        key: "このカードをつけているポケモンがバトル場にいるかぎり、\
              自分の番のはじめに引く山札の枚数は{n}枚になる。",
        build: |p, _| {
            let draw = ContinuousEffect::TurnDraw(small(p.n(0)?)?);
            let draw = Passive::new(Recipients::Players(Whose::Own), draw);
            Ok(TrainerText::Passives(vec![
                draw.only_while(at(Position::Active)),
            ]))
        },
    },
    // かっこ書きの「ベンチは弱点・抵抗力を計算しない」より優先する（公式 Q&A の「こうかくレンズ」）。
    Whole {
        key: "このカードをつけているポケモンが使うワザの、相手のベンチポケモンへのダメージは、\
              弱点・抵抗力の計算をする。",
        build: |_, _| {
            Ok(TrainerText::Passives(vec![this(
                ContinuousEffect::CalculatesWeaknessOnBench,
            )]))
        },
    },
    Whole {
        key: "このカードをつけているポケモンのにげるために必要なエネルギーの数が「{n}」以上なら、\
              そのポケモンの最大HPは「{n}」大きくなり、こんらんにならない。\
              （受けているこんらんは回復する。）",
        build: |p, _| {
            let heavy = PassiveCondition::HolderRetreatCost {
                at_least: small(p.n(0)?)?,
                at_most: u8::MAX,
            };
            let more =
                i16::try_from(p.n(1)?).map_err(|_| BuildError::Unsupported("数が大きすぎる"))?;
            let confused = ConditionImmunity::Only(SpecialCondition::Confused);
            let received = [
                ContinuousEffect::MaxHp(more),
                ContinuousEffect::NoCondition(confused),
                ContinuousEffect::RecoversFrom(confused),
            ];
            let received = received.map(|effect| this(effect).only_while(heavy));
            Ok(TrainerText::Passives(received.to_vec()))
        },
    },
    Whole {
        key: "このカードは、対戦準備のジャンケンで先攻と後攻の順番を決めるとき、1枚だけ使える。\
              あなたの先攻で対戦をスタートする。\
              相手も「ファーストチケット」を使った場合、ジャンケンで先攻と後攻の順番を決める。",
        build: |_, _| Ok(TrainerText::TakesFirstTurn),
    },
];
