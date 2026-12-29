//! スカーレット＆バイオレットより前に作られ、あとの商品に再録されたカードの、効果文の全体の型（[`super`]）。

use ptcg_cards::parts::{
    AttackText, TrainerText, activated_when, before_damage, declared, effects, minus_damage,
    passives, times_damage,
};
use ptcg_cards::skill_name_id;
use ptcg_engine::{
    Ability, AbilityHolder, AbilityLimit, CardFilter, CardSource, CardTag, Cmp, Cond,
    ContinuousEffect, Declared, DeclaredWhen, Destination, Effect, EnergyType, EvolveTiming, Expr,
    FieldFilter, Flips, Passive, PassiveCondition, PlayerSpec, PokemonFilter, PokemonGroup,
    PokemonTraits, Position, Recipients, Selection, Skill, SpecialCondition, Stage, Target,
    UseEffect, Whose,
};

use super::Whole;
use super::decks::{all, both_fields, place};
use super::pool_attacks::{choose, move_to, when_heads};
use crate::phrase::field::own_discard;
use crate::phrase::passive::at;
use crate::phrase::{
    BuildError, Vars, all_cards, at_least_one, choose_pokemon, exactly, indicator, mul, own_deck,
};
use crate::slot::name_part;

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// おたがいの場の `field` と、手札とトラッシュの `holder` の特性が、すべてなくなる。
fn negate_everywhere(field: FieldFilter, holder: AbilityHolder) -> [Passive; 2] {
    let players = Recipients::Players(Whose::Both);
    [
        both_fields(field, ContinuousEffect::NegateAbilities),
        Passive::new(players, ContinuousEffect::NegateAbilitiesOutOfPlay(holder)),
    ]
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // 残っているサイドを数える（公式 Q&A のマッシブーンGX「イクスパンションGX」）。
    Whole {
        key: "自分のサイドの枚数×{n}ダメージ。",
        build: |p, _| Ok(times_damage(Expr::PrizesRemaining(YOU), p.n(0)?)),
    },
    // どちらか 1 つのタイプを選び、そのタイプの基本エネルギーをすべてトラッシュする（英語版の効果文「all basic Fire
    // Energy or all basic Lightning Energy」。公式 Q&A に答えなし）。片方しかついていなければ、選ばない。
    Whole {
        key: "このポケモンについている{type}または{type}の基本エネルギーをすべてトラッシュし、\
              トラッシュしたエネルギーの枚数×{n}ダメージ。",
        build: |p, v| {
            let store = v.fresh()?;
            let from = CardSource::Attached(Target::This);
            let types = [p.params.energy_type(0)?, p.params.energy_type(1)?];
            let collect = |energy| Effect::CollectCards {
                from,
                filter: CardFilter::BasicEnergyOf(energy),
                store,
            };
            let attached = |energy| {
                at_least_one(Expr::CardsMatching {
                    from,
                    filter: CardFilter::BasicEnergyOf(energy),
                })
            };
            let either = Effect::ChooseOne {
                chooser: YOU,
                options: types.map(collect).to_vec(),
            };
            let [first, second] = types;
            let pick = Effect::If {
                cond: attached(first),
                then: Box::new(Effect::If {
                    cond: attached(second),
                    then: Box::new(either),
                    otherwise: Some(Box::new(collect(first))),
                }),
                otherwise: Some(Box::new(collect(second))),
            };
            Ok(before_damage(pick)
                .and(times_damage(Expr::Count(store), p.n(0)?))
                .and(effects(move_to(store, Destination::Discard))))
        },
    },
    Whole {
        key: "相手にダメージカウンターがのっている時、このワザのダメージは「-{n}」される。",
        build: |p, _| {
            let damaged = at_least_one(Expr::DamageCounters(Target::Active(OPPONENT)));
            Ok(minus_damage(mul(indicator(&damaged), p.n(0)?)))
        },
    },
    // ダメージカウンターをとりのぞくのは、HP を回復すること。回復するポケモンは、今の回復と同じく、ダメカンの
    // のっているものから選ぶ（上級ガイド p.27）。
    Whole {
        key: "自分の控えポケモンを{n}匹選ぶ。その後、自分についている「{type}」エネルギーの数ぶんの\
              ダメージカウンターを、選んだポケモンからとりのぞく。\
              （自分に控えがいないとき、このワザは失敗する。）",
        build: |p, v| {
            let bench = PokemonGroup::Bench(YOU);
            let chosen = v.fresh()?;
            let none = Cond::Not(Box::new(Cond::has_pokemon(bench, PokemonFilter::Any)));
            let energies = Expr::EnergiesOf(Target::This, p.params.energy_type(0)?);
            Ok(effects(Effect::seq([
                Effect::when(none, Effect::FailAttack),
                choose_pokemon(bench, PokemonFilter::Damaged, p.n(0)?, chosen),
                Effect::Heal {
                    target: Target::Chosen(chosen),
                    amount: mul(energies, 10),
                },
            ])))
        },
    },
    Whole {
        key: "［相手］についている「エネルギー」の数ぶんコインを投げる。1枚でも「おもて」なら、\
              「どく・ねむり・こんらん」の中から1つを選び、相手をその状態にする。",
        build: |_, v| {
            let active = Target::Active(OPPONENT);
            let options = [
                SpecialCondition::Poisoned,
                SpecialCondition::Asleep,
                SpecialCondition::Confused,
            ];
            let options = options.map(|condition| Effect::apply_condition(active, condition));
            let afflict = Effect::ChooseOne {
                chooser: YOU,
                options: options.to_vec(),
            };
            let flips = Flips::Times(Expr::Energies(active));
            Ok(effects(when_heads(flips, v.fresh()?, afflict)))
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    // 2 枚あれば、1 枚だけ加えることはできない。1 枚しか無ければ、その 1 枚を加える（公式 Q&A のカイリューEX）。
    Whole {
        key: "この特性は、このカードを手札からベンチに出したとき、1回使える。\
              自分のトラッシュからたねポケモン（「{card_name}」をのぞく）を{n}枚選び、\
              相手に見せてから、手札に加える。",
        build: |p, v| {
            let cards = v.fresh()?;
            let named = CardFilter::SameName(p.params.card(0)?);
            let pull = Effect::seq([
                choose(
                    own_discard(),
                    CardFilter::BasicPokemon.except(named),
                    exactly(p.n(0)?),
                    cards,
                ),
                Effect::MoveCardsRevealed {
                    cards,
                    to: Destination::Hand,
                },
            ]);
            Ok(declared(Declared::new(DeclaredWhen::PlayedToBench, pull)))
        },
    },
    // のせるポケモンが特性の効果を受けなくても選べ、取り除いたダメカンはなくなる（公式 Q&A の
    // かがやくフーディン）。
    Whole {
        key: "自分の番に1回使える。相手の場のポケモン1匹にのっているダメカンを2個まで選び、\
              相手の別のポケモン1匹にのせ替える。",
        build: |_, v| {
            let field = PokemonGroup::Field(OPPONENT);
            let (from, removed, to) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let remove = |count| Effect::RemoveDamageCounters {
                target: Target::Chosen(from),
                count: Expr::Const(count),
                store: removed,
            };
            let counters = Expr::DamageCounters(Target::Chosen(from));
            let take = Effect::If {
                cond: Cond::Compare(counters, Cmp::Ge, Expr::Const(2)),
                then: Box::new(Effect::ChooseOne {
                    chooser: YOU,
                    options: vec![remove(1), remove(2)],
                }),
                otherwise: Some(Box::new(remove(1))),
            };
            let shift = Effect::seq([
                choose_pokemon(field, PokemonFilter::Damaged, 1, from),
                take,
                choose_pokemon(field, PokemonFilter::Other(from), 1, to),
                place(Target::Chosen(to), Expr::Count(removed)),
            ]);
            let pokemon = Expr::PokemonCount(Target::Field(OPPONENT));
            let another = Cond::Compare(pokemon, Cmp::Ge, Expr::Const(2));
            let usage = UseEffect::new(shift).when(another);
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    // ワザの効果で手札からつけたときも使える（公式 Q&A のゲノセクトEX）。
    Whole {
        key: "この特性は、自分の手札から「プラズマエネルギー」をこのポケモンにつけるたび、1回使える。\
              相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_, v| {
            let plasma = DeclaredWhen::EnergyAttachedNamed(name_part("プラズマエネルギー")?);
            let gust = Effect::gust_opponent(v.fresh()?);
            Ok(declared(Declared::new(plasma, gust)))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、おたがいの場・手札・トラッシュにあるポケモン\
              （{type}ポケモンはのぞく）の特性は、すべてなくなる。",
        build: |p, _| {
            let energy_type: EnergyType = p.params.energy_type(0)?;
            let field = FieldFilter {
                except_type: Some(energy_type),
                ..all(Position::Any)
            };
            let negate = negate_everywhere(field, AbilityHolder::ExceptType(energy_type));
            let active = |passive: Passive| passive.only_while(at(Position::Active));
            Ok(passives(negate.map(active).to_vec()))
        },
    },
    // どうぐの効果がなくなっていても、ついていれば働く（公式 Q&A のダストダス）。
    Whole {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、\
              おたがいの場・手札・トラッシュのカードに書かれている特性（「ダストオキシン」をのぞく）は、\
              すべてなくなる。",
        build: |_, _| {
            let known = skill_name_id("ダストオキシン");
            let this = known.map(Skill::Ability);
            let this = this.ok_or(BuildError::Unsupported("名前で指す特性の一覧に無い"))?;
            let field = all(Position::Any).except_skill(this);
            let negate = negate_everywhere(field, AbilityHolder::ExceptSkill(this));
            let holding = |passive: Passive| passive.only_while(PassiveCondition::AnyToolAttached);
            Ok(passives(negate.map(holding).to_vec()))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    Whole {
        key: "おたがいの場・手札・トラッシュにあるたねポケモンの特性は、すべてなくなる。",
        build: |_, _| {
            let basics = all(Position::Any).of_stage(Stage::Basic);
            let negate = negate_everywhere(basics, AbilityHolder::OfStage(Stage::Basic));
            Ok(TrainerText::Passives(negate.to_vec()))
        },
    },
    // 使うなら 1 枚は選ぶ。どうぐを選んだあと、残りの枚数でスタジアムを選ぶ。
    Whole {
        key: "場にある「ポケモンのどうぐ」または「スタジアム」を、2枚までトラッシュする。",
        build: |_, v| {
            let (tools, stadium) = (v.fresh()?, v.fresh()?);
            let on_field = CardSource::Tools(Target::BothFields);
            let any = CardFilter::Any;
            let stadium_in_play = at_least_one(all_cards(CardSource::Stadium));
            let tools_in_play = at_least_one(all_cards(on_field));
            let left = |most| {
                let picked = Box::new(Expr::Count(tools));
                Expr::Sub(Box::new(Expr::Const(most)), picked)
            };
            // スタジアムが無ければ、どうぐを 1 枚は選ぶ。
            let least = Expr::Sub(
                Box::new(Expr::Const(1)),
                Box::new(indicator(&stadium_in_play)),
            );
            let blow = Effect::seq([
                choose(
                    on_field,
                    any.clone(),
                    Selection::Between(least, Expr::Const(2)),
                    tools,
                ),
                Effect::when(
                    Cond::And(vec![stadium_in_play.clone(), at_least_one(left(2))]),
                    choose(
                        CardSource::Stadium,
                        any,
                        Selection::Between(left(1), Expr::Const(1)),
                        stadium,
                    ),
                ),
                move_to(tools, Destination::Discard),
                move_to(stadium, Destination::Discard),
            ]);
            let possible = Cond::Or(vec![tools_in_play, stadium_in_play]);
            Ok(UseEffect::new(blow).when(possible).into())
        },
    },
    // 山札の中は相手に見えないので、進化するカードがあるかを確かめずに使える。「ポケモンEX」しかいなければ使えない
    // （公式 Q&A のミツル）。
    Whole {
        key: "自分の場のポケモン1匹（「ポケモンEX」をのぞく）から進化するカードを、\
              自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。\
              （最初の自分の番や、出したばかりのポケモンにも使える。）",
        build: |_, v| evolve_except(CardTag::OldEx, v),
    },
];

/// `except` のタグのポケモンを除く自分のポケモン 1 匹を、山札から選んだカードで進化させる。
fn evolve_except(except: CardTag, v: &mut Vars) -> Result<TrainerText, BuildError> {
    let (among, card, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
    let field = PokemonGroup::Field(YOU);
    let filter = PokemonFilter::AllOf(PokemonTraits {
        except_tag: Some(except),
        ..PokemonTraits::default()
    });
    let any_time = EvolveTiming::AnyTime;
    let evolve = Effect::seq([
        Effect::CollectPokemonMatching {
            from: field,
            filter,
            store: among,
        },
        choose(
            own_deck(),
            CardFilter::EvolvesFrom(Target::Chosen(among), any_time),
            exactly(1),
            card,
        ),
        // 進化元の名前は 1 つなので、除いたポケモンは選べない。
        choose_pokemon(
            field,
            PokemonFilter::EvolvesInto(card, any_time),
            1,
            pokemon,
        ),
        Effect::Evolve { card, pokemon },
        Effect::ShuffleDeck { player: YOU },
    ]);
    let possible = Cond::has_pokemon(field, filter);
    Ok(UseEffect::new(evolve).when(possible).into())
}
