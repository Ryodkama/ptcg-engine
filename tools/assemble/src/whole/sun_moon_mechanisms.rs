//! サン&ムーン期のカードの、新しい仕組みを使う効果文の全体の型（[`super`]、#344）。

use ptcg_cards::parts::{AttackText, TrainerText, alternate_cost, effects, passives};
use ptcg_engine::{
    Ability, AttackLender, AttackerKind, CardFilter, CardId, CardSource, CardTag, Cmp, Cond,
    ContinuousEffect, DamageCondition, DamageSize, Duration, Effect, EnergyFilter, EnergyType,
    Expr, FieldFilter, FieldState, Hp, Passive, PassiveCondition, PlayerSpec, PokemonAction,
    PokemonFilter, PokemonGroup, Position, PrizeCondition, PrizeSource, Recipients, Stage,
    TagFilter, Target, Trigger, TriggerWhen, UseEffect, Whose,
};

use super::Whole;
use super::decks::small;
use super::sun_moon::{extra_energies, extra_of_type};
use super::sword_shield::{compare, once_a_turn, sub};
use crate::phrase::passive::at;
use crate::phrase::{Bound, BuildError, Vars, discard_all, hand};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

/// 自分の場のポケモン。
fn own() -> FieldFilter {
    FieldFilter::new(Whose::Own, Position::Any)
}

/// `p` の `index` 番目の数を、効果の量にする。
fn amount(p: &Bound, index: usize) -> Result<i16, BuildError> {
    i16::try_from(p.n(index)?).map_err(|_| BuildError::Unsupported("数が大きすぎる"))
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

/// 対戦が終わるまで、`player` の `field` が受ける効果。
fn rest_of_game(player: PlayerSpec, field: FieldFilter, effect: ContinuousEffect) -> Effect {
    on_player(
        player,
        Recipients::Field(field),
        effect,
        Duration::RestOfGame,
    )
}

/// 次の相手の番、相手が手札からカードを出せない効果。
fn no_play_from_hand() -> Effect {
    let player = Recipients::Players(Whose::Own);
    let forbid = ContinuousEffect::CannotPlayFromHand;
    on_player(OPPONENT, player, forbid, Duration::OpponentsNextTurn)
}

/// このポケモンが、相手の `attacker` からワザのダメージや効果を受けない。
fn guarded_from(attacker: AttackerKind) -> [ContinuousEffect; 2] {
    [
        ContinuousEffect::NoAttackDamageFromOpponents(attacker),
        ContinuousEffect::NoAttackEffectsFromOpponents(attacker),
    ]
}

/// 「`from`・…・`to`」のワザのダメージを、相手のポケモンから受けない。
fn stepped(from: u16, to: u16) -> Ability {
    passives(vec![this(ContinuousEffect::NoAttackDamageOf {
        size: DamageSize::Stepped { from, to, step: 20 },
        when: DamageCondition::OpponentsPokemon,
    })])
}

/// 自分の場の、`p` の最初の「」から進化する「ポケモンGX」が受ける、重ならない効果。
fn cheers(p: &Bound, effect: ContinuousEffect) -> Result<Ability, BuildError> {
    let field = own()
        .tagged(TagFilter::With(CardTag::Gx))
        .evolving_from(p.params.card(0)?);
    let passive = Passive::new(Recipients::Field(field), effect).once();
    Ok(passives(vec![passive]))
}

/// 「`energy`」がついているかぎり、`first` と `more` のタイプになる。
fn three_types(energy: CardId, first: EnergyType, more: [EnergyType; 2]) -> Ability {
    let add = more.map(ContinuousEffect::AddType);
    let types = std::iter::once(ContinuousEffect::TypeIs(first)).chain(add);
    let attached = PassiveCondition::EnergyNamed(energy);
    passives(types.map(|t| this(t).only_while(attached)).collect())
}

/// このカードをつけている`{type}`ポケモンが、相手の `attacker` からワザのダメージを受けない。
fn charm(holder: EnergyType, attacker: AttackerKind) -> TrainerText {
    let guard = this(ContinuousEffect::NoAttackDamageFromOpponents(attacker));
    let holder = PassiveCondition::Holder(own().of_type(holder));
    TrainerText::Passives(vec![guard.only_while(holder)])
}

/// `amount` だけ少ないダメージを、相手のポケモンのワザから受ける効果。
fn less_damage(amount: i16) -> ContinuousEffect {
    ContinuousEffect::DamageTaken {
        amount: -amount,
        when: DamageCondition::OpponentsPokemon,
    }
}

/// `{type}`エネルギー`{n}`個のコスト。数は `p` の `index` 番目。
fn cost(p: &Bound, index: usize) -> Result<Vec<EnergyType>, BuildError> {
    Ok(vec![p.params.energy_type(0)?; usize::from(p.n(index)?)])
}

/// `most` 枚になるように、`player` が山札を引く。
fn draw_until(player: PlayerSpec, most: u16) -> Effect {
    Effect::Draw {
        player,
        count: sub(Expr::Const(most), hand(player)),
    }
}

/// 自分の番の終わりではなく、相手の番の終わりに、このカードをトラッシュする。
fn discarded_after_opponents_turn(v: &mut Vars) -> Result<Trigger, BuildError> {
    Ok(Trigger {
        when: TriggerWhen::EndOfTurn(Whose::Opponent),
        effect: discard_all(CardSource::ThisCard, CardFilter::Any, v.fresh()?),
    })
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // --- この対戦が終わるまで ---
    // 「ふきとばし」でベンチにもどってからきぜつしたポケモンからは、多くとれない（公式 Q&A）。
    Whole {
        key: "この対戦が終わるまで、自分のポケモン全員が使うワザの、\
              相手のバトルポケモンへのダメージはすべて「+{n}」される。\
              追加で{type}エネルギーが{n}個ついているなら、そのワザのダメージで相手のバトルポケモンを\
              きぜつさせた場合、サイドを{n}枚多くとる。",
        build: |p, _| {
            let more = ContinuousEffect::DamageToOpponentsActive(amount(p, 0)?);
            let prizes = ContinuousEffect::MorePrizes {
                count: small(p.n(2)?)?,
                from: PrizeSource::ActiveUntilKnockedOut,
            };
            Ok(effects(Effect::seq([
                rest_of_game(YOU, own(), more),
                Effect::when(extra_of_type(p, 1)?, rest_of_game(YOU, own(), prizes)),
            ])))
        },
    },
    Whole {
        key: "この対戦が終わるまで、自分の{type}ポケモン全員が、相手のポケモンから受けるワザのダメージは\
              「-{n}」される。追加でエネルギーが{n}個ついているなら、\
              相手のバトルポケモンについているエネルギーを、すべてトラッシュする。",
        build: |p, v| {
            let field = own().of_type(p.params.energy_type(0)?);
            let energies = CardSource::Attached(Target::Active(OPPONENT));
            let discard = discard_all(energies, CardFilter::Any, v.fresh()?);
            Ok(effects(Effect::seq([
                rest_of_game(YOU, field, less_damage(amount(p, 0)?)),
                Effect::when(extra_energies(p, 1)?, discard),
            ])))
        },
    },
    Whole {
        key: "この対戦が終わるまで、相手のポケモンはGXワザが使えない。",
        build: |_, _| {
            let forbid = ContinuousEffect::CannotUseGxAttacks;
            Ok(effects(rest_of_game(OPPONENT, own(), forbid)))
        },
    },
    // --- 次の番 ---
    Whole {
        key: "次の相手の番、相手は手札からカードを出して使えない。",
        build: |_, _| Ok(effects(no_play_from_hand())),
    },
    Whole {
        key: "次の相手の番、相手は手札からカードを出して使えない。\
              追加で{type}エネルギーが{n}個ついているなら、おたがいのプレイヤーは、\
              それぞれの手札が{n}枚になるように、山札を引く。",
        build: |p, _| {
            let most = p.n(1)?;
            let draws = Effect::seq([YOU, OPPONENT].map(|player| draw_until(player, most)));
            Ok(effects(Effect::seq([
                no_play_from_hand(),
                Effect::when(extra_of_type(p, 0)?, draws),
            ])))
        },
    },
    Whole {
        key: "次の相手の番、相手は手札から特性を持つポケモンを場に出せない。",
        build: |_, _| {
            let forbid = ContinuousEffect::CannotPlayPokemonWithAbility { except: None };
            let player = Recipients::Players(Whose::Own);
            let next = Duration::OpponentsNextTurn;
            Ok(effects(on_player(OPPONENT, player, forbid, next)))
        },
    },
    Whole {
        key: "次の自分の番、自分のポケモン全員はワザが使えない。（新しく出したポケモンも含む。）",
        build: |_, _| {
            let forbid = ContinuousEffect::Cannot(PokemonAction::Attack);
            let field = Recipients::Field(own());
            Ok(effects(on_player(
                YOU,
                field,
                forbid,
                Duration::OwnNextTurn,
            )))
        },
    },
    Whole {
        key: "次の自分の番、自分は、手札からエネルギーを何枚でもポケモンにつけられる。",
        build: |_, _| {
            let attach = ContinuousEffect::AnyNumberOfEnergiesFromHand;
            let player = Recipients::Players(Whose::Own);
            Ok(effects(on_player(
                YOU,
                player,
                attach,
                Duration::OwnNextTurn,
            )))
        },
    },
    Whole {
        key: "次の自分の番、{type}または{type}ポケモンがワザを使うためのエネルギーは、すべてなくなる。\
              （新しく出したポケモンも含む。）",
        build: |p, _| {
            let types = (p.params.energy_type(0)?, p.params.energy_type(1)?);
            let field = Recipients::Field(own().of_either_type(types.0, types.1));
            let free = ContinuousEffect::NoAttackCost;
            Ok(effects(on_player(YOU, field, free, Duration::OwnNextTurn)))
        },
    },
    // --- 条件で変わる、ワザを使うためのエネルギー ---
    Whole {
        key: "このワザは、おたがいのサイドの残り枚数の合計が{n}枚なら、{type}エネルギー{n}個で使える。",
        build: |p, _| {
            let [own, theirs] =
                [YOU, OPPONENT].map(|player| Box::new(Expr::PrizesRemaining(player)));
            let left = compare(Expr::Add(own, theirs), Cmp::Eq, p.n(0)?);
            Ok(alternate_cost(left, cost(p, 1)?))
        },
    },
    Whole {
        key: "このワザは、相手の場に「ウルトラビースト」がいるなら、{type}エネルギー{n}個で使える。",
        build: |p, _| {
            let beasts = PokemonFilter::WithTag(CardTag::UltraBeast);
            let in_play = Cond::has_pokemon(PokemonGroup::Field(OPPONENT), beasts);
            Ok(alternate_cost(in_play, cost(p, 0)?))
        },
    },
    Whole {
        key: "このワザは、自分の手札が1枚もないなら、このワザを使うためのエネルギーが\
              このポケモンについていなくても、使える。",
        build: |_, _| Ok(alternate_cost(compare(hand(YOU), Cmp::Eq, 0), [])),
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    // --- ほかのカードのワザ ---
    Whole {
        key: "このポケモンは、自分のトラッシュにあるたねポケモンが持っているワザを、すべて使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |_, _| {
            let lender = AttackLender::OwnDiscardedBasicsOfAnyKind;
            Ok(passives(vec![this(ContinuousEffect::UseAttacksOf(lender))]))
        },
    },
    Whole {
        key: "このポケモンは、自分のベンチまたはトラッシュにある「ポケモンGX・EX」が持っているワザを、\
              すべて使える。［ワザを使うためのエネルギーは必要。］",
        build: |_, _| {
            let lender = AttackLender::OwnBenchedOrDiscardedGxOrEx;
            Ok(passives(vec![this(ContinuousEffect::UseAttacksOf(lender))]))
        },
    },
    // --- 受けるダメージ ---
    Whole {
        key: "このポケモンが、相手のポケモン（{type}ポケモンをのぞく）から受けるワザのダメージは\
              「-{n}」される。",
        build: |p, _| {
            let less = ContinuousEffect::DamageTakenFromOpponents {
                amount: -amount(p, 0)?,
                from: AttackerKind::ExceptType(p.params.energy_type(0)?),
            };
            Ok(passives(vec![this(less)]))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、自分のポケモン全員は、\
              相手のポケモンが使うGXワザのダメージや効果を受けない。",
        build: |_, _| {
            let guards = guarded_from(AttackerKind::UsingGxAttack);
            let guards = guards.map(|guard| {
                Passive::new(Recipients::Field(own()), guard).only_while(at(Position::Active))
            });
            Ok(passives(guards.into()))
        },
    },
    // 弱点・抵抗力や、かかっている効果を計算したあとのダメージで見る（公式 Q&A のバリヤードGX「パールバリア」）。
    Whole {
        key: "このポケモンは、相手のポケモンから\
              「20・40・60・80・100・120・140・160・180・200・220・240・260」のワザのダメージを受けない。",
        build: |_, _| Ok(stepped(20, 260)),
    },
    Whole {
        key: "このポケモンは、相手のポケモンから\
              「10・30・50・70・90・110・130・150・170・190・210・230・250」のワザのダメージを受けない。",
        build: |_, _| Ok(stepped(10, 250)),
    },
    Whole {
        key: "自分の場に「{card_name}」がいるなら、このポケモンは、\
              相手の2進化ポケモンからワザのダメージや効果を受けない。",
        build: |p, _| {
            let named = PassiveCondition::AllInPlay([Some(p.params.card(0)?), None, None, None]);
            let guards = guarded_from(AttackerKind::OfStage(Stage::Stage2));
            let guards = guards.map(|guard| this(guard).only_while(named));
            Ok(passives(guards.into()))
        },
    },
    Whole {
        key: "このポケモンに基本エネルギーがついているなら、このポケモンが受けるワザのダメージは\
              「-{n}」される。",
        build: |p, _| {
            let less = this(ContinuousEffect::DamageTaken {
                amount: -amount(p, 0)?,
                when: DamageCondition::Always,
            });
            let attached = PassiveCondition::Holder(own().with_energy(EnergyFilter::Basic));
            Ok(passives(vec![less.only_while(attached)]))
        },
    },
    Whole {
        key: "自分の場のポケモンの数が、相手と同じか少ないなら、このポケモンが使うワザのダメージは\
              「+{n}」され、このポケモンが受けるワザのダメージは「-{n}」される。",
        build: |p, _| {
            let when = DamageCondition::Always;
            let (more, less) = (amount(p, 0)?, -amount(p, 1)?);
            let both = [
                ContinuousEffect::DamageDealt { amount: more, when },
                ContinuousEffect::DamageTaken { amount: less, when },
            ];
            let few = PassiveCondition::OwnFieldNotLarger;
            Ok(passives(both.map(|e| this(e).only_while(few)).into()))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の{type}ポケモン全員の抵抗力は、すべて「-{n}」になる。",
        build: |p, _| {
            let field = Recipients::Field(own().of_type(p.params.energy_type(0)?));
            let minus = ContinuousEffect::ResistanceMinus(p.n(0)?);
            Ok(passives(vec![Passive::new(field, minus)]))
        },
    },
    // --- ワザが使えない ---
    // 3 匹とも、ベンチにいなければならない（公式 Q&A のレジギガス「いにしえのふういん」）。
    Whole {
        key: "自分のベンチに「{card_name}」「{card_name}」「{card_name}」がいないなら、\
              このポケモンはワザが使えない。",
        build: |p, _| {
            let missing = |index| {
                let bench = FieldFilter::new(Whose::Own, Position::Bench);
                let filter = bench.named(p.params.card(index)?);
                let forbid = this(ContinuousEffect::Cannot(PokemonAction::Attack));
                Ok(forbid.only_while(PassiveCondition::FewerThan { filter, count: 1 }))
            };
            let all: Result<Vec<Passive>, BuildError> = (0..3).map(missing).collect();
            Ok(passives(all?))
        },
    },
    Whole {
        key: "このポケモンは、相手のサイドの残り枚数が{n}枚以下でなければ、ワザが使えない。",
        build: |p, _| {
            let more = PrizeCondition::OpponentsAtLeast(small(p.n(0)?)?.saturating_add(1));
            let forbid = this(ContinuousEffect::Cannot(PokemonAction::Attack));
            Ok(passives(vec![
                forbid.only_while(PassiveCondition::Prizes(more)),
            ]))
        },
    },
    // --- にげるためのエネルギー ---
    Whole {
        key: "最初の自分の番、このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_, _| {
            let free = this(ContinuousEffect::NoRetreatCost);
            Ok(passives(vec![
                free.only_while(PassiveCondition::OwnFirstTurn),
            ]))
        },
    },
    // --- 「●●」から進化する「ポケモンGX」 ---
    Whole {
        key: "このポケモンがいるかぎり、自分の場の「{card_name}」から進化する「ポケモンGX」が\
              ワザを使うためのエネルギーは、それぞれ無色エネルギー{n}個ぶん少なくなる。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |p, _| {
            let less = i8::try_from(p.n(0)?);
            let less = less.map_err(|_| BuildError::Unsupported("個数が大きすぎる"))?;
            cheers(p, ContinuousEffect::AttackCost(-less))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の場の「{card_name}」から進化する「ポケモンGX」が使うワザの、\
              相手のバトルポケモンへのダメージは「+{n}」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |p, _| {
            let more = ContinuousEffect::DamageToOpponentsActive(amount(p, 0)?);
            cheers(p, more)
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の場の「{card_name}」から進化する「ポケモンGX」全員の最大HPは、\
              それぞれ「＋{n}」される。この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |p, _| cheers(p, ContinuousEffect::MaxHp(amount(p, 0)?)),
    },
    // --- タイプ ---
    Whole {
        key: "このポケモンに「{card_name}」がついているかぎり、このポケモンは草炎水の3つのタイプになる。",
        build: |p, _| {
            let more = [EnergyType::Fire, EnergyType::Water];
            Ok(three_types(p.params.card(0)?, EnergyType::Grass, more))
        },
    },
    Whole {
        key: "このポケモンに「{card_name}」がついているかぎり、このポケモンは雷超鋼の3つのタイプになる。",
        build: |p, _| {
            let more = [EnergyType::Psychic, EnergyType::Metal];
            Ok(three_types(p.params.card(0)?, EnergyType::Lightning, more))
        },
    },
    Whole {
        key: "このポケモンに「{card_name}」がついているかぎり、\
              このポケモンは闘悪フェアリーの3つのタイプになる。",
        build: |p, _| {
            let more = [EnergyType::Darkness, EnergyType::Fairy];
            Ok(three_types(p.params.card(0)?, EnergyType::Fighting, more))
        },
    },
    Whole {
        key: "自分の番に1回使える。この番の終わりまで、自分の場のポケモンについているエネルギーは、\
              すべて{type}エネルギーとしてあつかう。（新しく場に出したカードもふくむ。）",
        build: |p, _| {
            let all = ContinuousEffect::EnergiesAre(p.params.energy_type(0)?);
            let field = Recipients::Field(own());
            let change = on_player(YOU, field, all, Duration::ThisTurn);
            Ok(once_a_turn(UseEffect::new(change)))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    Whole {
        key: "このカードをつけているポケモンは、にげるためのエネルギーが{n}個ぶん少なくなり、\
              ねむりまたはマヒでも、にげられる。",
        build: |p, _| {
            let less = i8::try_from(p.n(0)?);
            let less = less.map_err(|_| BuildError::Unsupported("個数が大きすぎる"))?;
            Ok(TrainerText::Passives(vec![
                this(ContinuousEffect::RetreatCost(-less)),
                this(ContinuousEffect::Can(PokemonAction::Retreat)),
            ]))
        },
    },
    // --- 受けるダメージ ---
    Whole {
        key: "このカードをつけている{type}ポケモンは、相手の{type}タイプの「ポケモンGX・EX」から\
              ワザのダメージを受けない。",
        build: |p, _| {
            let attacker = p.params.energy_type(1)?;
            let attacker = AttackerKind::OfTypeWithTag(attacker, CardTag::GxOrOldEx);
            Ok(charm(p.params.energy_type(0)?, attacker))
        },
    },
    Whole {
        key: "このカードがついている{type}ポケモンは、相手の{type}タイプの「ポケモンGX・EX」から\
              ワザのダメージを受けない。",
        build: |p, _| {
            let attacker = p.params.energy_type(1)?;
            let attacker = AttackerKind::OfTypeWithTag(attacker, CardTag::GxOrOldEx);
            Ok(charm(p.params.energy_type(0)?, attacker))
        },
    },
    Whole {
        key: "このカードをつけている{type}ポケモンは、相手の「ウルトラビースト」の「ポケモンGX・EX」から\
              ワザのダメージを受けない。",
        build: |p, _| {
            let attacker = AttackerKind::WithBothTags(CardTag::UltraBeast, CardTag::GxOrOldEx);
            Ok(charm(p.params.energy_type(0)?, attacker))
        },
    },
    Whole {
        key: "このカードをつけている{type}ポケモンは、相手の特性を持つ「ポケモンGX・EX」から\
              ワザのダメージを受けない。",
        build: |p, _| {
            let attacker = AttackerKind::WithAbilityAndTag(CardTag::GxOrOldEx);
            Ok(charm(p.params.energy_type(0)?, attacker))
        },
    },
    Whole {
        key: "ポケモンについているこのカードは、相手の番の終わりにトラッシュする。\
              このカードをつけている{type}ポケモンが、相手のポケモンから受けるワザのダメージは\
              「-{n}」される。",
        build: |p, v| {
            let holder = PassiveCondition::Holder(own().of_type(p.params.energy_type(0)?));
            let less = this(less_damage(amount(p, 0)?)).only_while(holder);
            let discard = discarded_after_opponents_turn(v)?;
            Ok(TrainerText::PassivesAndTriggers(vec![less], vec![discard]))
        },
    },
    // --- HP ---
    Whole {
        key: "このカードをつけているにげるためのエネルギーが{n}個のポケモンの最大HPは「{n}」大きくなる。",
        build: |p, _| {
            let (cost, amount) = (small(p.n(0)?)?, amount(p, 1)?);
            let exactly = PassiveCondition::HolderRetreatCost {
                at_least: cost,
                at_most: cost,
            };
            let hp = this(ContinuousEffect::MaxHp(amount)).only_while(exactly);
            Ok(TrainerText::Passives(vec![hp]))
        },
    },
    Whole {
        key: "このカードをつけているポケモンの残りHPが「{n}」以下でダメカンがのっているなら、\
              このカードをつけているポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let hurt = own().in_state(FieldState::DamagedWithHpAtMost(Hp(p.n(0)?)));
            let more = this(ContinuousEffect::DamageToOpponentsActive(amount(p, 1)?));
            let more = more.only_while(PassiveCondition::Holder(hurt));
            Ok(TrainerText::Passives(vec![more]))
        },
    },
    // --- タイプ ---
    Whole {
        key: "このカードをつけている「{card_name}」は、{type}ポケモンになる。",
        build: |p, _| {
            let holder = PassiveCondition::Holder(own().named(p.params.card(0)?));
            let becomes = this(ContinuousEffect::TypeIs(p.params.energy_type(0)?));
            Ok(TrainerText::Passives(vec![becomes.only_while(holder)]))
        },
    },
];
