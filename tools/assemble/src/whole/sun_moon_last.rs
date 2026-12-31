//! サン＆ムーン期のカードのうち、1 枚のカードのために部品を足した文の全体の型（#344）。

use ptcg_cards::parts::{AttackText, TrainerText, declared, effects, passives, triggered};
use ptcg_cards::skill_name_id;
use ptcg_engine::{
    Ability, CardFilter, ContinuousEffect, Declared, DeclaredWhen, Destination, Duration, Effect,
    Expr, FieldFilter, Flips, KnockOutCondition, Passive, PlayerSpec, PokemonAction, Position,
    Recipients, Skill, SpecialCondition, Target, Trigger, TriggerPokemon, TriggerWhen, Whose,
};

use super::Whole;
use super::pool_attacks::{choose, move_to, when_heads};
use super::sword_shield::if_else;
use crate::phrase::usage::draw;
use crate::phrase::{BuildError, at_least_one, exactly, hand_of, up_to};
use crate::slot::name_part;

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// 相手のバトルポケモンを、`conditions` のすべてにする。
fn afflict<const N: usize>(conditions: [SpecialCondition; N]) -> Effect {
    let active = Target::Active(OPPONENT);
    Effect::seq(conditions.map(|condition| Effect::apply_condition(active, condition)))
}

/// 両方のプレイヤーが受けるスタジアムの効果。
fn for_both(effect: ContinuousEffect) -> TrainerText {
    TrainerText::Passives(vec![Passive::new(Recipients::Players(Whose::Both), effect)])
}

pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // ウラにして置く間も、手札にあるままにする。ポケモンV-UNION も選べる（公式 Q&A のヤレユータン）。
    Whole {
        key: "自分の手札からポケモンを{n}枚、ウラにして置く。その後、相手はそのポケモンのタイプを答える。\
              そのカードをオモテにして、正解なら、相手は山札を{n}枚引く。\
              不正解なら、自分は山札を{n}枚引く。そして置いたカードを手札にもどす。",
        build: |p, v| {
            let (card, right) = (v.fresh()?, v.fresh()?);
            let cards = |index| Ok::<_, BuildError>(Expr::Const(p.n(index)?));
            let quiz = Effect::seq([
                Effect::AnswerType {
                    chooser: OPPONENT,
                    card,
                    store: right,
                },
                Effect::Reveal { cards: card },
                if_else(
                    at_least_one(Expr::Count(right)),
                    draw(OPPONENT, cards(1)?),
                    draw(YOU, cards(2)?),
                ),
            ]);
            Ok(effects(Effect::seq([
                choose(hand_of(YOU), CardFilter::Pokemon, exactly(p.n(0)?), card),
                Effect::when(at_least_one(Expr::Count(card)), quiz),
            ])))
        },
    },
    // 出せるのは 1 枚だけで、グッズを出せないときは出せない（公式 Q&A のピッピ）。
    Whole {
        key: "このポケモンと、ついているすべてのカードを、手札にもどす。\
              その後、のぞむなら、自分の手札にある「{card_name}」を直接バトル場に出す。",
        build: |p, v| {
            let (returned, doll) = (v.fresh()?, v.fresh()?);
            let named = CardFilter::SameName(p.params.card(0)?);
            let playable = named.and(CardFilter::AttachableFromHand);
            let leave = Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: returned,
                },
                move_to(returned, Destination::Hand),
            ]);
            Ok(effects(leave.and_then(Effect::seq([
                choose(hand_of(YOU), playable, up_to(1), doll),
                Effect::PutInActive { card: doll },
            ]))))
        },
    },
];

pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    // 2 匹いても、同時に 3 枚はつけられない（公式 Q&A のアシレーヌ）。
    Whole {
        key: "このポケモンがいるかぎり、手札から自分のポケモンにエネルギーをつけるとき、\
              同時に{n}枚までつけられる。\
              （ワザ・「ハーモニクス」以外の特性・トレーナーズでつける場合はのぞく。）",
        build: |p, _| {
            if p.n(0)? != 2 {
                return Err(BuildError::Unsupported("同時につけられるのは 2 枚まで"));
            }
            let own = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any));
            let two = ContinuousEffect::TwoEnergiesFromHand;
            Ok(passives(vec![Passive::new(own, two)]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、相手のバトルポケモンがきぜつしたとき、\
              自分はコインを{n}回投げる。オモテなら、次にバトル場に出す相手のベンチポケモンは、\
              このポケモンの持ち主が選ぶ。",
        build: |p, v| {
            let flips = Flips::Times(Expr::Const(p.n(0)?));
            let pick = Effect::ChooseNextActive { player: OPPONENT };
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::Active(Whose::Opponent),
                    when: KnockOutCondition::Any,
                },
                effect: when_heads(flips, v.fresh()?, pick),
            }))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、相手のバトルポケモンがにげるたび、\
              新しく出てきたポケモンを{condition}にする。",
        build: |p, _| {
            let condition = p.params.condition(0)?;
            Ok(triggered(Trigger {
                when: TriggerWhen::OpponentRetreated,
                effect: Effect::apply_condition(Target::EventPokemon, condition),
            }))
        },
    },
    Whole {
        key: "自分の番に、自分の手札からワザ「{card_name}」を持つポケモンを場に出すたび、\
              1回使える。相手のバトルポケモンをどくとねむりにする。",
        build: |p, _| {
            let name = skill_name_id(p.params.card_name(0)?);
            let name = name.ok_or(BuildError::Unsupported("一覧に無いワザ"))?;
            let when = DeclaredWhen::PlayedWithAttack(Skill::Attack(name));
            let both = afflict([SpecialCondition::Poisoned, SpecialCondition::Asleep]);
            Ok(declared(Declared::new(when, both)))
        },
    },
    Whole {
        key: "自分の番に、自分の手札から名前に「フェアリーチャーム」とつく「ポケモンのどうぐ」を、\
              このポケモンにつけるたび、1回使える。相手のバトルポケモンをこんらんにする。",
        build: |_, _| {
            let when = DeclaredWhen::ToolAttachedNamed(name_part("フェアリーチャーム")?);
            let confuse = afflict([SpecialCondition::Confused]);
            Ok(declared(Declared::new(when, confuse)))
        },
    },
];

pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // 特殊状態にはなる。
    Whole {
        key: "このカードは、HP{n}の{type}タイプのたねポケモンとして、場に出すことができる。\
              自分の番の中でなら、バトル場に出ているこのカードを山札の下にもどしてよい。\
              （ついているカードは、すべてトラッシュする。）\
              このカードは、にげられない。このカードがきぜつしても、相手はサイドをとれない。",
        build: |_, _| {
            let this = |effect| Passive::new(Recipients::This, effect);
            Ok(TrainerText::Fossil(vec![
                this(ContinuousEffect::Cannot(PokemonAction::Retreat)),
                this(ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any)),
                this(ContinuousEffect::ReturnsFromActiveToDeck),
            ]))
        },
    },
    Whole {
        key: "おたがいのプレイヤーが、手札から別の名前のスタジアムを場に出したとき、\
              このスタジアムをトラッシュしたあと、そのスタジアムもトラッシュする。\
              （新しく出たスタジアムの効果ははたらかない。）",
        build: |_, _| Ok(for_both(ContinuousEffect::DiscardsNextStadium)),
    },
    Whole {
        key: "おたがいのプレイヤーが、自分のどくのバトルポケモンをトレーナーズの効果で\
              ベンチポケモンと入れ替えたとき、新しく出てきたポケモンが、そのどくを引きつぐ。\
              （どくでのせるダメカンの数が増えているなら、その数も引きつぐ。）",
        build: |_, _| Ok(for_both(ContinuousEffect::PoisonFollowsTrainerSwitch)),
    },
    // もう受けているのに使うと、何も変わらない。
    Whole {
        key: "この番、このカードを使ったあとに、ワザ・特性・トレーナーズの効果で自分が次に投げるコインは、\
              最初の{n}回だけ、オモテかウラか選べる。",
        build: |p, _| {
            if p.n(0)? != 1 {
                return Err(BuildError::Unsupported("結果を選べるコインは 1 回だけ"));
            }
            let choice = Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::ChoosesNextCoin,
                duration: Duration::ThisTurn,
                per: None,
            };
            Ok(choice.into())
        },
    },
];
