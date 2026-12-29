//! ソード＆シールド期の、小さな仕組みが要る効果文の全体の型（#293）。

use ptcg_cards::parts::{
    AttackText, TrainerText, activated_in_hand, activated_when, also_damage, also_damage_by,
    before_damage, effects, only_by_replacing, passives, times_damage, triggered, unprinted,
    usable_when,
};
use ptcg_engine::{
    Ability, AbilityLimit, AttackLender, AttackSource, AttackerKind, CardFilter, CardSource,
    CardTag, CardZone, Cmp, Cond, ContinuousEffect, DamageCondition, DamageReceiver, Destination,
    Duration, Effect, EnergyFilter, EvolveTiming, Expr, FieldFilter, Hp, KnockOutCondition,
    LastAttacker, Passive, PassiveCondition, PlayerSpec, PokemonAction, PokemonFilter,
    PokemonGroup, PokemonTraits, Position, PrizeCondition, Recipients, SpecialCondition, Stage,
    TagFilter, Target, TrainerKind, Trigger, TriggerPokemon, TriggerWhen, UseCost, UseEffect, Var,
    Whose,
};

use super::{
    BY_OPPONENTS_ATTACK, OPPONENT, Whole, YOU, all_cards, at, at_least_one, attach, bonus_when,
    choose, choose_pokemon, collect, compare, discard_all, draw, exactly, hand, hand_of, heal,
    held_by, lasting, look_top, matching, move_to, name_part, named, once_a_turn, optional, own,
    own_deck, own_discard, place, send_away, shuffled, small, take_from_deck, this, traits, two_on,
    units, up_to,
};
use crate::phrase::usage::heal_all;
use crate::phrase::{Bound, BuildError, Vars};

const BY_OPPONENTS: DamageCondition = DamageCondition::OpponentsPokemon;

/// 相手のポケモンからワザのダメージを受けて、HP がまんたんの状態からきぜつした。
const AT_FULL_HP: TriggerWhen = TriggerWhen::KnockedOut {
    pokemon: TriggerPokemon::This,
    when: KnockOutCondition::AttackDamageFromOpponentsAtFullHp,
};

/// 「（まとまりの）ワザの、相手の `to` の `receiver` へのダメージは「+n」される」。
fn stronger(
    p: &Bound,
    to: Position,
    receiver: DamageReceiver,
) -> Result<ContinuousEffect, BuildError> {
    Ok(ContinuousEffect::DamageToOpponents {
        amount: p.params.signed(0)?,
        to,
        receiver,
    })
}

/// どうぐ。つけているポケモンが `effect` を受ける。
fn tool(effect: ContinuousEffect) -> TrainerText {
    held_by(own(), &[effect])
}

fn while_prizes(effect: ContinuousEffect, prizes: PrizeCondition) -> Passive {
    this(effect).only_while(PassiveCondition::Prizes(prizes))
}

fn with_tool() -> PokemonFilter {
    traits(PokemonTraits {
        with_tool: true,
        ..PokemonTraits::default()
    })
}

/// 出来事のポケモンに、ダメカンを {n} 個のせる。
fn counters_on(p: &Bound, when: TriggerWhen) -> Result<Trigger, BuildError> {
    Ok(Trigger {
        when,
        effect: place(Target::EventPokemon, Expr::Const(p.n(0)?)),
    })
}

/// 前の自分の番に、`user` 番目の「」が（`attack` 番目の「」の）ワザを使っていた。
fn used_last_turn(p: &Bound, user: usize, attack: Option<usize>) -> Result<Cond, BuildError> {
    let attack = attack.map(|index| p.params.card_name(index));
    Ok(Cond::AttackedLastTurn {
        player: YOU,
        user: LastAttacker::Named(p.params.card(user)?),
        attack: attack.transpose()?.map(str::to_owned),
    })
}

/// ウラになっている `player` のサイドを 1 枚選び、山札の上のカードと入れ替える。
fn swap_prize(player: PlayerSpec, v: &mut Vars) -> Result<Effect, BuildError> {
    let prize = v.fresh()?;
    Ok(Effect::seq([
        Effect::ChooseFaceDownPrize {
            player,
            store: prize,
        },
        Effect::SwapPrizeWithDeckTop { prize },
    ]))
}

fn swappable(player: PlayerSpec) -> Cond {
    at_least_one(Expr::FaceDownPrizes(player))
}

fn borrows(lender: AttackLender) -> Ability {
    passives(vec![this(ContinuousEffect::UseAttacksOf(lender))])
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    Whole {
        key: "自分のサイドの枚数×{n}ダメージ。",
        build: |p, _| Ok(times_damage(Expr::PrizesRemaining(YOU), p.n(0)?)),
    },
    Whole {
        key: "自分のベンチポケモン2匹のHPを、すべて回復する。",
        build: |_, v| {
            let chosen = v.fresh()?;
            Ok(effects(Effect::seq([
                choose_pokemon(PokemonGroup::Bench(YOU), PokemonFilter::Any, 2, chosen),
                heal_all(Target::Chosen(chosen)),
            ])))
        },
    },
    Whole {
        key: "「{card_name}」から進化するカードを、自分の山札から{n}枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |p, v| {
            let evolution = CardFilter::EvolvesFromCard(p.params.card(0)?);
            let take = take_from_deck(vec![(evolution, exactly(p.n(0)?))], v)?;
            Ok(effects(shuffled(take)))
        },
    },
    // たねポケモンでなくても出せる（公式 Q&A のオムスターV）。
    Whole {
        key: "自分の山札から、名前に「化石」とつくグッズから進化するポケモンを{n}枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |p, v| {
            let restored = CardFilter::EvolvesFromNameContains(name_part("化石")?);
            Ok(effects(Effect::search_deck(
                restored.and(CardFilter::CanBeBenched),
                up_to(p.n(0)?),
                Destination::Bench,
                v.fresh()?,
            )))
        },
    },
    Whole {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、{n}ダメージ追加。\
              その場合、このワザのダメージは抵抗力を計算しない。",
        build: |p, _| {
            let equipped = Cond::Matches(Target::This, with_tool());
            let ignore = ContinuousEffect::IgnoresResistance;
            let ignore = lasting(Target::This, ignore, Duration::ThisTurn);
            Ok(bonus_when(&equipped, p.n(0)?).and(before_damage(Effect::when(equipped, ignore))))
        },
    },
    Whole {
        key: "「ポケモンのどうぐ」がついている相手のポケモン全員に、それぞれ{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let equipped = v.fresh()?;
            let all = Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(OPPONENT),
                filter: with_tool(),
                store: equipped,
            };
            let damage = also_damage_by(Target::Chosen(equipped), Expr::Const(p.n(0)?));
            Ok(before_damage(all).and(damage).and(unprinted()))
        },
    },
    // 効果を受けない相手のポケモンは残る。相手のベンチにポケモンがいなければ、自分が勝つ
    // （公式 Q&A のゴルダック「まきこみダイブ」）。
    Whole {
        key: "おたがいのバトルポケモンと、ついているすべてのカードを、トラッシュする。\
              ［バトル場に次のポケモンを出すのは自分から。］",
        build: |_, v| {
            let next = v.fresh()?;
            let discard =
                |player, v: &mut Vars| send_away(Target::Active(player), Destination::Discard, v);
            let bench = PokemonGroup::Bench(YOU);
            let come_out = Effect::seq([
                choose_pokemon(bench, PokemonFilter::Any, 1, next),
                Effect::PutInActive { card: next },
            ]);
            let here = Cond::has_pokemon(bench, PokemonFilter::Any);
            Ok(effects(Effect::seq([
                discard(YOU, v)?,
                discard(OPPONENT, v)?,
                Effect::when(here, come_out),
            ])))
        },
    },
    Whole {
        key: "おたがいの手札を見せ合い、その中にそれぞれ同じ名前のカードがあるなら、{n}ダメージ追加。",
        build: |p, v| {
            let mut show = |player| {
                let cards = v.fresh()?;
                Ok::<_, BuildError>(Effect::seq([
                    Effect::CollectCards {
                        from: hand_of(player),
                        filter: CardFilter::Any,
                        store: cards,
                    },
                    Effect::Reveal { cards },
                ]))
            };
            let both = Effect::seq([show(YOU)?, show(OPPONENT)?]);
            Ok(before_damage(both).and(bonus_when(&Cond::HandsShareName, p.n(0)?)))
        },
    },
    Whole {
        key: "このポケモンが進化前に持っていたワザを1つ選び、このワザとして使う。",
        build: |_, v| {
            let attack = v.fresh()?;
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: YOU,
                    from: AttackSource::EvolvedFrom(Target::This),
                    optional: false,
                    store: attack,
                },
                Effect::UseAttack(attack),
            ])))
        },
    },
    // 使ったときのカードの名前で見る（公式 Q&A のピカチュウ「ピカストライク」とメタモン）。
    Whole {
        key: "前の自分の番、自分の「{card_name}」がワザを使っていたなら、{n}ダメージ追加。",
        build: |p, _| Ok(bonus_when(&used_last_turn(p, 0, None)?, p.n(0)?)),
    },
    Whole {
        key: "前の自分の番、自分の「{card_name}」が「{card_name}」を使っていたなら、{n}ダメージ追加。",
        build: |p, _| Ok(bonus_when(&used_last_turn(p, 0, Some(1))?, p.n(0)?)),
    },
    Whole {
        key: "このワザは、前の自分の番に「{card_name}」が「{card_name}」を使っていなければ使えない。\
              相手のポケモン全員に、それぞれ{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, _| {
            Ok(usable_when(used_last_turn(p, 0, Some(1))?)
                .and(also_damage(Target::Field(OPPONENT), p.n(0)?))
                .and(unprinted()))
        },
    },
    Whole {
        key: "このワザは、前の自分の番に「{card_name}」が「{card_name}」を使っていなければ使えない。\
              相手のバトルポケモンを{condition}にする。",
        build: |p, _| {
            let condition = p.params.condition(0)?;
            let apply = Effect::apply_condition(Target::Active(OPPONENT), condition);
            Ok(usable_when(used_last_turn(p, 0, Some(1))?).and(effects(apply)))
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    // --- 継続効果 ---
    Whole {
        key: "自分のトラッシュに「スタジアム」が{n}枚以上あるなら、\
              このポケモンがワザを使うためのエネルギーは、すべてなくなる。",
        build: |p, _| {
            let enough =
                PassiveCondition::OwnDiscardedAtLeast(TrainerKind::Stadium, small(p.n(0)?)?);
            Ok(passives(vec![
                this(ContinuousEffect::NoAttackCost).only_while(enough),
            ]))
        },
    },
    // 前の番に使ったものや、ほかのカードの効果として使ったものは数えない（公式 Q&A のモクロー）。
    Whole {
        key: "この番、自分の手札から「{card_name}」を出して使っていたなら、\
              このポケモンがワザを使うためのエネルギーは、すべてなくなる。",
        build: |p, _| {
            let played = PassiveCondition::PlayedThisTurn(p.params.card(0)?);
            Ok(passives(vec![
                this(ContinuousEffect::NoAttackCost).only_while(played),
            ]))
        },
    },
    Whole {
        key: "相手のサイドの残り枚数が{n}枚以下なら、はたらく。\
              このポケモンがいるかぎり、自分のベンチの「ポケモンV」全員は、\
              相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |p, _| {
            let few = PrizeCondition::OpponentsAtMost(small(p.n(0)?)?);
            let bench = FieldFilter::new(Whose::Own, Position::Bench);
            let bench = bench.tagged(TagFilter::With(CardTag::V));
            let immune = ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter);
            let immune = Passive::new(Recipients::Field(bench), immune);
            Ok(passives(vec![
                immune.only_while(PassiveCondition::Prizes(few)),
            ]))
        },
    },
    Whole {
        key: "相手のサイドの残り枚数が{n}枚以下なら、このポケモンの最大HPは「{n}」大きくなる。",
        build: |p, _| {
            let few = PrizeCondition::OpponentsAtMost(small(p.n(0)?)?);
            let more = ContinuousEffect::MaxHp(p.params.signed(1)?);
            Ok(passives(vec![while_prizes(more, few)]))
        },
    },
    Whole {
        key: "自分のサイドの残り枚数が{n}枚・{n}枚・{n}枚なら、このポケモンはワザが使えない。",
        build: |p, _| {
            let lazy = (0..3).map(|index| {
                let count = PrizeCondition::OwnExactly(small(p.n(index)?)?);
                let cannot = ContinuousEffect::Cannot(PokemonAction::Attack);
                Ok(while_prizes(cannot, count))
            });
            Ok(passives(lazy.collect::<Result<_, BuildError>>()?))
        },
    },
    Whole {
        key: "場にスタジアムが出ているなら、このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_, _| {
            let stadium = PassiveCondition::AnyStadiumInPlay(Whose::Both);
            Ok(passives(vec![
                this(ContinuousEffect::NoRetreatCost).only_while(stadium),
            ]))
        },
    },
    Whole {
        key: "場に自分のスタジアムが出ているなら、このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_, _| {
            let stadium = PassiveCondition::AnyStadiumInPlay(Whose::Own);
            Ok(passives(vec![
                this(ContinuousEffect::NoRetreatCost).only_while(stadium),
            ]))
        },
    },
    Whole {
        key: "場にスタジアムが出ているなら、このポケモンはワザが使えない。",
        build: |_, _| {
            let stadium = PassiveCondition::AnyStadiumInPlay(Whose::Both);
            let cannot = ContinuousEffect::Cannot(PokemonAction::Attack);
            Ok(passives(vec![this(cannot).only_while(stadium)]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の「れんげき」のポケモンが使うワザの、\
              相手のベンチの「ポケモンV・GX」へのダメージは「+{n}」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |p, _| {
            let rapid = own().tagged(TagFilter::With(CardTag::RapidStrike));
            let to = DamageReceiver::WithTag(CardTag::VOrGx);
            let more = stronger(p, Position::Bench, to)?;
            Ok(passives(vec![
                Passive::new(Recipients::Field(rapid), more).once(),
            ]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分のたねポケモンが使うワザの、\
              相手のバトル場の{type}ポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let to = DamageReceiver::OfType(p.params.energy_type(0)?);
            let more = stronger(p, Position::Active, to)?;
            let basics = own().of_stage(Stage::Basic);
            Ok(passives(vec![Passive::new(
                Recipients::Field(basics),
                more,
            )]))
        },
    },
    Whole {
        key: "このポケモンが使うワザの、相手の{type}ポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let to = DamageReceiver::OfType(p.params.energy_type(0)?);
            Ok(passives(vec![this(stronger(p, Position::Any, to)?)]))
        },
    },
    Whole {
        key: "このカードは、テッカニンの特性「からぬけ」の効果によってしか場に出せない。\
              （このカードは、対戦準備でも場に出せない。）",
        build: |_, _| Ok(only_by_replacing()),
    },
    Whole {
        key: "このポケモンがいるかぎり、相手の{condition}のポケモンは、\
              ポケモンチェックのときに投げるコインがオモテでも、{condition}は回復しない。",
        build: |p, _| {
            let condition = p.params.condition(0)?;
            if p.params.condition(1)? != condition || condition != SpecialCondition::Burned {
                return Err(BuildError::Unsupported("やけどだけ"));
            }
            let theirs = FieldFilter::new(Whose::Opponent, Position::Any);
            Ok(passives(vec![Passive::new(
                Recipients::Field(theirs),
                ContinuousEffect::KeepsConditionOnHeads(condition),
            )]))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、相手は手札からエネルギーをポケモンにつけるとき、\
              つける前にコインを1回投げる。\
              ウラなら、そのエネルギーはつけたことにならず、トラッシュする。",
        build: |_, _| {
            let flips = Passive::new(
                Recipients::Players(Whose::Opponent),
                ContinuousEffect::EnergyFromHandNeedsHeads,
            );
            Ok(passives(vec![flips.only_while(at(Position::Active))]))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、自分の「{card_name}」を使っても、自分の番は終わらない。",
        build: |p, _| {
            let goes_on = Passive::new(
                Recipients::Players(Whose::Own),
                ContinuousEffect::TurnContinuesAfter(p.params.card(0)?),
            );
            Ok(passives(vec![goes_on.only_while(at(Position::Active))]))
        },
    },
    Whole {
        key: "このポケモンは、自分のトラッシュにあるたねポケモン（「ルールを持つポケモン」をのぞく）が\
              持っているワザを、すべて使える。［ワザを使うためのエネルギーは必要。］",
        build: |_, _| Ok(borrows(AttackLender::OwnDiscardedBasics)),
    },
    Whole {
        key: "このポケモンは、自分の場のたねポケモンが持つワザをすべて使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |_, _| Ok(borrows(AttackLender::OwnBasics)),
    },
    // 基本エネルギーがついていなければ、もとのタイプ（公式 Q&A のカクレオン「いろいろへんげ」）。
    Whole {
        key: "このポケモンは、このポケモンについている基本エネルギーと同じタイプになる。\
              （2種類以上のタイプの基本エネルギーがついているなら、それぞれのタイプになる。）",
        build: |_, _| {
            Ok(passives(vec![this(
                ContinuousEffect::TypesOfOwnBasicEnergy,
            )]))
        },
    },
    // --- 出来事 ---
    Whole {
        key: "自分の番に、自分の手札から{type}エネルギーをこのポケモンにつけるたび、\
              このポケモンのHPを「{n}」回復する。",
        build: |p, _| {
            let energy = p.params.energy_type(0)?;
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyOfAttachedFromHand(energy),
                effect: heal(Target::This, p.n(0)?),
            }))
        },
    },
    // もとの効果がすべて終わってから働く（公式 Q&A のモロバレル「どくどくばくだん」）。
    Whole {
        key: "相手の番に、このカードが相手のワザ・特性・グッズ・サポートの効果で手札からトラッシュされたとき、\
              相手の手札をすべてトラッシュする。",
        build: |_, v| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DiscardedFromHandByOpponent,
                effect: discard_all(hand_of(OPPONENT), CardFilter::Any, v.fresh()?),
            }))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、おたがいのプレイヤーは、手札からエネルギーを「ポケモンV」につけるたび、\
              そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            let pokemon = TriggerPokemon::WithTag(Whose::Both, CardTag::V);
            let when = TriggerWhen::EnergyAttachedFromHand(pokemon);
            Ok(triggered(counters_on(p, when)?))
        },
    },
    Whole {
        key: "このポケモンのHPがまんたんの状態で、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              ワザを使ったポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            Ok(triggered(Trigger {
                when: AT_FULL_HP,
                effect: place(Target::AttackUser, Expr::Const(p.n(0)?)),
            }))
        },
    },
    // このポケモン自身のきぜつにも、2 匹いればそれぞれが使える（公式 Q&A のジラーチV「ほしのみちびき」）。
    Whole {
        key: "自分のたねポケモンの「ポケモンV」が、相手のポケモンからワザのダメージを受けてきぜつするたび、\
              1回使える。きぜつしたポケモンについている基本エネルギーを{n}枚選び、\
              自分の別のポケモンにつけ替える。",
        build: |p, v| {
            let (knocked_out, energy, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let from = CardSource::Attached(Target::EventPokemon);
            let basic = CardFilter::BasicEnergy;
            let basic_v = traits(PokemonTraits {
                stage: Some(Stage::Basic),
                tag: Some(CardTag::V),
                ..PokemonTraits::default()
            });
            let possible = Cond::And(vec![
                Cond::Matches(Target::EventPokemon, basic_v),
                at_least_one(matching(from, basic.clone())),
                two_on(YOU),
            ]);
            let other = PokemonFilter::Other(knocked_out);
            let give = Effect::seq([
                collect(Target::EventPokemon, knocked_out),
                choose(from, basic, exactly(p.n(0)?), energy),
                choose_pokemon(PokemonGroup::Field(YOU), other, 1, pokemon),
                attach(energy, Target::Chosen(pokemon)),
            ]);
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::Field(Whose::Own),
                    when: BY_OPPONENTS_ATTACK,
                },
                effect: Effect::when(possible, optional(YOU, give)),
            }))
        },
    },
    Whole {
        key: "自分の番に、自分の別の「{card_name}」が手札から出したポケモンに進化したなら、1回使える。\
              このポケモンから進化するカードを、自分の山札から1枚選び、このポケモンにのせて進化させる。\
              そして山札を切る。",
        build: |p, v| {
            let (card, me) = (v.fresh()?, v.fresh()?);
            let next = CardFilter::EvolvesFrom(Target::This, EvolveTiming::AnyTime);
            let evolve = Effect::seq([
                choose(own_deck(), next, exactly(1), card),
                collect(Target::This, me),
                Effect::Evolve { card, pokemon: me },
            ]);
            let possible = Cond::And(vec![
                Cond::EvolvedFrom(Target::EventPokemon, p.params.card(0)?),
                at_least_one(all_cards(own_deck())),
            ]);
            Ok(triggered(Trigger {
                when: TriggerWhen::EvolvedFromHand(TriggerPokemon::Field(Whose::Own)),
                effect: Effect::when(possible, optional(YOU, shuffled(evolve))),
            }))
        },
    },
    // --- 宣言して使うもの ---
    Whole {
        key: "自分の番に1回使える。ウラになっている相手のサイドを1枚選び、相手の山札の一番上のカードと、\
              ウラのまま入れ替える。",
        build: |_, v| {
            let possible = Cond::And(vec![swappable(OPPONENT), has_deck(OPPONENT)]);
            let swap = swap_prize(OPPONENT, v)?;
            Ok(once_a_turn(UseEffect::new(swap).when(possible)))
        },
    },
    Whole {
        key: "自分の番に何回でも使える。自分の場の{type}ポケモンにのっているダメカンを{n}個選び、\
              自分の別の{type}ポケモンにのせ替える。",
        build: |p, v| {
            let (from, to, removed) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let of_type = p.params.energy_type(0)?;
            if p.params.energy_type(1)? != of_type {
                return Err(BuildError::Unsupported("2 つのタイプが違う"));
            }
            let field = PokemonGroup::Field(YOU);
            let damaged = traits(PokemonTraits {
                energy_type: Some(of_type),
                damaged: true,
                ..PokemonTraits::default()
            });
            let both = Expr::PokemonMatching {
                from: field,
                filter: PokemonFilter::OfType(of_type),
            };
            let effect = Effect::seq([
                choose_pokemon(field, damaged, 1, from),
                choose_pokemon(field, PokemonFilter::OtherOfType(from, of_type), 1, to),
                Effect::RemoveDamageCounters {
                    target: Target::Chosen(from),
                    count: Expr::Const(p.n(0)?),
                    store: removed,
                },
                place(Target::Chosen(to), Expr::Count(removed)),
            ]);
            let possible = Cond::And(vec![
                Cond::has_pokemon(field, damaged),
                compare(both, Cmp::Ge, 2),
            ]);
            let usage = UseEffect::new(effect).when(possible);
            Ok(activated_when(AbilityLimit::Unlimited, usage))
        },
    },
    Whole {
        key: "自分の番に1回使える。自分の手札から「{card_name}」を1枚選び、このカードと入れ替える\
              （ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。このカードは、手札にもどす。",
        build: |p, v| {
            let card = v.fresh()?;
            let other = named(p, 0)?;
            let swap = Effect::seq([
                choose(hand_of(YOU), other.clone(), exactly(1), card),
                Effect::ReplaceCard {
                    card,
                    pokemon: Target::This,
                },
            ]);
            let holds = at_least_one(matching(hand_of(YOU), other));
            Ok(once_a_turn(UseEffect::new(swap).when(holds)))
        },
    },
    // 山札が無くても、ベンチに出せるので使える。
    Whole {
        key: "自分の番に、自分の手札がこのカード1枚だけなら、1回使える。\
              このカードをベンチに出す。その後、自分の山札を{n}枚引く。",
        build: |p, _| {
            let usage = UseEffect::new(draw(YOU, Expr::Const(p.n(0)?)))
                .cost(UseCost::BenchThis)
                .when(compare(hand(YOU), Cmp::Eq, 0));
            Ok(activated_in_hand(usage))
        },
    },
];

fn has_deck(player: PlayerSpec) -> Cond {
    at_least_one(all_cards(CardSource::Zone {
        player,
        zone: CardZone::Deck,
    }))
}

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // --- スタジアム ---
    Whole {
        key: "おたがいの基本{type}エネルギーがついているポケモン（「ウルトラビースト」をのぞく）が使うワザの、\
              相手のバトルポケモンへのダメージは「+{n}」され、\
              自分のサイドの残り枚数が、相手より多いなら「+{n}」になる。",
        build: |p, _| {
            let energy = EnergyFilter::BasicOf(p.params.energy_type(0)?);
            let of = |whose| {
                let field = FieldFilter::new(whose, Position::Any).with_energy(energy);
                Recipients::Field(field.tagged(TagFilter::Without(CardTag::UltraBeast)))
            };
            let (low, high) = (p.params.signed(0)?, p.params.signed(1)?);
            let more = ContinuousEffect::DamageToOpponentsActive(high - low);
            let behind = PassiveCondition::Prizes(PrizeCondition::OpponentsMore);
            Ok(TrainerText::Passives(vec![
                Passive::new(
                    of(Whose::Both),
                    ContinuousEffect::DamageToOpponentsActive(low),
                ),
                Passive::new(of(Whose::Own), more)
                    .only_while(PassiveCondition::MorePrizesRemaining),
                Passive::new(of(Whose::Opponent), more).only_while(behind),
            ]))
        },
    },
    Whole {
        key: "おたがいの{type}または{type}エネルギーがついているポケモンが、\
              相手のポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p, _| {
            let (one, other) = (p.params.energy_type(0)?, p.params.energy_type(1)?);
            let holders = FieldFilter::new(Whose::Both, Position::Any)
                .with_energy(EnergyFilter::OfEither(one, other));
            Ok(TrainerText::Passives(vec![Passive::new(
                Recipients::Field(holders),
                less_damage(p)?,
            )]))
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、手札からたねポケモンをベンチに出すたび、\
              そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| Ok(stadium(counters_on(p, TriggerWhen::BasicPlayedToBench)?)),
    },
    Whole {
        key: "おたがいのプレイヤーは、自分の番に、自分のバトルポケモンがベンチにもどるたび、\
              ベンチにもどったポケモンにダメカンを{n}個のせる。",
        build: |p, _| Ok(stadium(counters_on(p, TriggerWhen::OwnActiveBenched)?)),
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、自分の手札からエネルギーを\
              ポケモン（{type}ポケモンをのぞく）につけるたび、そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            let others = TriggerPokemon::ExceptType(Whose::Both, p.params.energy_type(0)?);
            let when = TriggerWhen::EnergyAttachedFromHand(others);
            Ok(stadium(counters_on(p, when)?))
        },
    },
    Whole {
        key: "おたがいのバトルポケモンがにげるとき、トラッシュするエネルギーが基本エネルギーなら、\
              そのエネルギーはトラッシュせず、自分の手札にもどす。",
        build: |_, _| {
            let active = FieldFilter::new(Whose::Both, Position::Active);
            Ok(TrainerText::Passives(vec![Passive::new(
                Recipients::Field(active),
                ContinuousEffect::BasicRetreatEnergyToHand,
            )]))
        },
    },
    // --- ポケモンのどうぐ ---
    Whole {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のベンチの「ポケモンV・GX」へのダメージは「+{n}」される。",
        build: |p, _| {
            let to = DamageReceiver::WithTag(CardTag::VOrGx);
            Ok(tool(stronger(p, Position::Bench, to)?))
        },
    },
    Whole {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場の{type}ポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let to = DamageReceiver::OfType(p.params.energy_type(0)?);
            Ok(tool(stronger(p, Position::Active, to)?))
        },
    },
    Whole {
        key: "このカードをつけているポケモンの弱点のタイプと、相手のバトルポケモンのタイプが同じなら、\
              このカードをつけているポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let to = DamageReceiver::OfAttackersWeakness;
            Ok(tool(stronger(p, Position::Active, to)?))
        },
    },
    Whole {
        key: "このカードをつけているポケモン（特性を持つポケモンをのぞく）が、\
              相手のポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p, _| {
            let less = this(less_damage(p)?);
            Ok(TrainerText::Passives(vec![
                less.only_while(PassiveCondition::HolderWithoutAbility),
            ]))
        },
    },
    // ダメージを受けるときの残り HP で見る（公式 Q&A のパニックマスク）。
    Whole {
        key: "このカードをつけているポケモンは、残りHPが「{n}」以下の相手のポケモンから、\
              ワザのダメージを受けない。",
        build: |p, _| {
            let weak = AttackerKind::RemainingHpAtMost(Hp(p.n(0)?));
            Ok(tool(ContinuousEffect::NoAttackDamageFromOpponents(weak)))
        },
    },
    Whole {
        key: "このカードをつけているポケモンは、ねむりまたはマヒでも、ワザが使える。",
        build: |_, _| Ok(tool(ContinuousEffect::AttackAsleepOrParalyzed)),
    },
    Whole {
        key: "このカードをつけているポケモンがバトル場にいるかぎり、\
              相手のバトルポケモンについている「ポケモンのどうぐ」（「{card_name}」をのぞく）の効果は、\
              すべてなくなる。",
        build: |p, _| {
            let active = FieldFilter::new(Whose::Opponent, Position::Active);
            let negate = ContinuousEffect::NegateToolsExcept(p.params.card(0)?);
            let negate = Passive::new(Recipients::Field(active), negate);
            Ok(TrainerText::Passives(vec![
                negate.only_while(at(Position::Active)),
            ]))
        },
    },
    Whole {
        key: "このカードをつけている「ポケモンV」のHPがまんたんの状態で、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              ワザを使ったポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            let is_v = Cond::Matches(Target::This, PokemonFilter::WithTag(CardTag::V));
            let counters = place(Target::AttackUser, Expr::Const(p.n(0)?));
            Ok(TrainerText::Triggers(vec![Trigger {
                when: AT_FULL_HP,
                effect: Effect::when(is_v, counters),
            }]))
        },
    },
    // --- グッズとサポート ---
    // サイドがすべてオモテなら、山札を見るだけ。
    Whole {
        key: "自分の山札を上から1枚見て、もとにもどす。\
              のぞむなら、ウラになっている自分のサイドを1枚選び、\
              自分の山札の上のカードと、ウラのまま入れ替える。",
        build: |_, v| {
            let looked: Var = v.fresh()?;
            let swap = optional(YOU, swap_prize(YOU, v)?);
            let effect =
                Effect::seq([look_top(YOU, 1, looked), Effect::when(swappable(YOU), swap)]);
            Ok(UseEffect::new(effect).when(has_deck(YOU)).into())
        },
    },
    Whole {
        key: "自分の山札から、名前に「ボール」とつく、それぞれちがう名前のグッズを{n}枚まで選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |p, v| {
            let balls = CardFilter::Trainer(TrainerKind::Item)
                .and(CardFilter::NameContains(name_part("ボール")?))
                .and(CardFilter::DifferentNameFromPicked);
            let take = take_from_deck(vec![(balls, up_to(p.n(0)?))], v)?;
            Ok(searching(shuffled(take)))
        },
    },
    Whole {
        key: "自分の山札から、自分のトラッシュにあるポケモンと同じ名前のポケモンを{n}枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |p, v| {
            let same = CardFilter::Pokemon.and(CardFilter::SameNameAsDiscarded(YOU));
            let take = take_from_deck(vec![(same, exactly(p.n(0)?))], v)?;
            let discarded = at_least_one(matching(own_discard(), CardFilter::Pokemon));
            let possible = Cond::And(vec![discarded, has_deck(YOU)]);
            Ok(UseEffect::new(shuffled(take)).when(possible).into())
        },
    },
    // 2 個ぶん以上として働く 1 枚でもよい。HP がまんたんのポケモンには使えない
    // （公式 Q&A のすごいきずぐすり）。
    Whole {
        key: "自分のポケモンを1匹選び、HPを「{n}」回復する。\
              その後、そのポケモンについているエネルギーを{n}個選び、トラッシュする。\
              （エネルギーが{n}個ついていないポケモンには使えない。）",
        build: |p, v| {
            let (chosen, discarded) = (v.fresh()?, v.fresh()?);
            if p.n(1)? != p.n(2)? {
                return Err(BuildError::Unsupported("2 つの個数が違う"));
            }
            let able = traits(PokemonTraits {
                damaged: true,
                energy: Some(EnergyFilter::TotalAtLeast(small(p.n(1)?)?)),
                ..PokemonTraits::default()
            });
            let target = Target::Chosen(chosen);
            let field = PokemonGroup::Field(YOU);
            let effect = Effect::seq([
                choose_pokemon(field, able, 1, chosen),
                heal(target, p.n(0)?),
                choose(
                    CardSource::Attached(target),
                    CardFilter::Any,
                    units(p.n(1)?),
                    discarded,
                ),
                move_to(discarded, Destination::Discard),
            ]);
            let possible = Cond::has_pokemon(field, able);
            Ok(UseEffect::new(effect).when(possible).into())
        },
    },
    Whole {
        key: "このカードは、自分のサイドの残り枚数が、相手より多いときにしか使えない。\
              この番、自分が使えるサポートの枚数は{n}枚になる。（このカードをふくむ。）",
        build: |p, _| {
            let more = Cond::Compare(
                Expr::PrizesRemaining(YOU),
                Cmp::Gt,
                Expr::PrizesRemaining(OPPONENT),
            );
            let effect = Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::SupporterLimit(small(p.n(0)?)?),
                duration: Duration::ThisTurn,
                per: None,
            };
            Ok(UseEffect::new(effect).when(more).into())
        },
    },
];

fn less_damage(p: &Bound) -> Result<ContinuousEffect, BuildError> {
    Ok(ContinuousEffect::DamageTaken {
        amount: -p.params.signed(0)?,
        when: BY_OPPONENTS,
    })
}

fn stadium(trigger: Trigger) -> TrainerText {
    TrainerText::Triggers(vec![trigger])
}

/// 山札があるときに使える。
fn searching(effect: Effect) -> TrainerText {
    UseEffect::new(effect).when(has_deck(YOU)).into()
}
