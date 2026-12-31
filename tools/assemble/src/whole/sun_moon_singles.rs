//! サン＆ムーン期のカードの、今ある部品で作る 1 枚ずつの文の全体の型（#344）。

use ptcg_cards::parts::{
    AttackText, TrainerText, aimed_at, also_damage, also_damage_by, become_damage, before_damage,
    bonus_damage, damage_weakness, effects, ignoring_effects, stadium_use, unprinted,
    without_weakness,
};
use ptcg_cards::{name_group, skill_name_id};
use ptcg_engine::{
    Ability, CardFilter, CardSource, CardTag, CardZone, Cmp, Cond, Destination, Effect, Expr,
    Flips, PlayerSpec, PokemonFilter, PokemonGroup, PokemonTraits, RetreatCost, Selection, Skill,
    SpecialCondition, Stage, Target, TrainerKind, UseEffect, Var, WeaknessRule,
};

use super::Whole;
use super::black_white::collect;
use super::decks::{repeated_hits, search, small};
use super::pool_attacks::{choose, move_to, place_on_self};
use super::sun_moon::anything;
use super::sword_shield::{compare, if_else, matching, mill, once_a_turn, optional, paid, times};
use crate::phrase::black_white::redistribute_among;
use crate::phrase::usage::draw;
use crate::phrase::{
    Bound, BuildError, Vars, all_cards, at_least_one, attach_to_one_of, choose_pokemon, exactly,
    hand, hand_of, indicator, knock_out_chosen, look_at_hand, mul, not, own_deck, shuffled, up_to,
};
use crate::slot::{any_energy, name_part, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;
const OPPONENTS_ACTIVE: Target = Target::Active(OPPONENT);

fn confuse(target: Target) -> Effect {
    Effect::apply_condition(target, SpecialCondition::Confused)
}

fn collect_pokemon(from: PokemonGroup, filter: PokemonFilter, store: Var) -> Effect {
    Effect::CollectPokemonMatching {
        from,
        filter,
        store,
    }
}

/// 効果文に並ぶ「」の名前のポケモン。並びが、カード `card` の名前の組と同じであること。
fn one_of_names(p: &Bound, card: &'static str) -> Result<PokemonFilter, BuildError> {
    let names = name_group(card).unwrap_or_default();
    let written = (0..names.len()).map(|index| p.params.card_name(index));
    let written = written.collect::<Result<Vec<_>, _>>()?;
    if names.is_empty() || written != names {
        return Err(BuildError::Unsupported("一覧と違う名前の並び"));
    }
    Ok(traits(PokemonTraits {
        name_part: Some(name_part(card)?),
        ..PokemonTraits::default()
    }))
}

/// 自分の手札から `energy` を 1 枚選び、自分の場の `among` の 1 匹につける。
fn attach_one(
    energy: CardFilter,
    among: PokemonFilter,
    v: &mut Vars,
) -> Result<TrainerText, BuildError> {
    let chosen = v.fresh()?;
    let field = PokemonGroup::Field(YOU);
    let possible = Cond::And(vec![
        at_least_one(matching(hand_of(YOU), energy.clone())),
        Cond::has_pokemon(field, among),
    ]);
    Ok(UseEffect::new(Effect::seq([
        choose(hand_of(YOU), energy, exactly(1), chosen),
        attach_to_one_of(chosen, field, among, v)?,
    ]))
    .when(possible)
    .into())
}

/// 「ポケモンのどうぐ」がついていないポケモン。
fn without_tool() -> PokemonFilter {
    traits(PokemonTraits {
        without_tool: true,
        ..PokemonTraits::default()
    })
}

/// `player` が、のぞむなら、山札を 1 枚から `most` 枚まで、選んだ枚数だけ引く。山札より多い枚数は選ばせない。
fn draw_some(player: PlayerSpec, most: u16) -> Effect {
    let deck = || {
        all_cards(CardSource::Zone {
            player,
            zone: CardZone::Deck,
        })
    };
    let one = draw(player, Expr::Const(1));
    let amounts = (2..=most).fold(one, |fewer, most| {
        let choice = Effect::ChooseOne {
            chooser: player,
            options: (1..=most).map(|n| draw(player, Expr::Const(n))).collect(),
        };
        if_else(compare(deck(), Cmp::Ge, most), choice, fewer)
    });
    Effect::when(at_least_one(deck()), optional(player, amounts))
}

pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // 「ポケモンGX・EX」がいなくても使える（公式 Q&A のフーパGX）。
    Whole {
        key: "相手の「ポケモンGX・EX」を{n}回選び、選んだポケモン全員に、弱点・抵抗力を計算せず、\
              選んだ回数×{n}ダメージ。（1匹を2回以上選べる。）",
        build: |p, v| repeated_hits(p, PokemonFilter::WithTag(CardTag::GxOrOldEx), v),
    },
    Whole {
        key: "おたがいのポケモン（{type}ポケモンをのぞく）全員に、それぞれ{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let hurt = v.fresh()?;
            let others = traits(PokemonTraits {
                except_type: Some(p.params.energy_type(0)?),
                ..PokemonTraits::default()
            });
            let gather = collect_pokemon(PokemonGroup::BothFields, others, hurt);
            Ok(before_damage(gather)
                .and(also_damage(Target::Chosen(hurt), p.n(0)?))
                .and(unprinted()))
        },
    },
    // ダメカンは、ワザを使い始めたときに見る。
    Whole {
        key: "このポケモンにダメカンがのっているなら、{n}ダメージ追加し、\
              おたがいのバトルポケモンをこんらんにする。",
        build: |p, v| {
            let counters = v.fresh()?;
            let record = Effect::SetNumber {
                value: Expr::DamageCounters(Target::This),
                store: counters,
            };
            let damaged = at_least_one(Expr::Count(counters));
            let both = Effect::seq([confuse(OPPONENTS_ACTIVE), confuse(Target::Active(YOU))]);
            Ok(before_damage(record)
                .and(bonus_damage(mul(indicator(&damaged), p.n(0)?)))
                .and(effects(Effect::when(damaged, both))))
        },
    },
    // 0 個は選べない（公式 Q&A のマンムー）。
    Whole {
        key: "このポケモンにダメカンを{n}個までのせ、のせた数×{n}ダメージ追加。",
        build: |p, v| {
            let (put, placed) = place_on_self(1..=p.n(0)?, v)?;
            Ok(before_damage(put).and(bonus_damage(mul(placed, p.n(1)?))))
        },
    },
    Whole {
        key: "このポケモン以外の、おたがいの場のポケモン全員の中から、\
              残りHPが一番少ないポケモンのうち1匹を選び、きぜつさせる。",
        build: |_, v| {
            let store = v.fresh()?;
            let least = PokemonFilter::LeastRemainingHpExceptThis;
            Ok(effects(knock_out_chosen(
                PokemonGroup::BothFields,
                least,
                1,
                store,
            )))
        },
    },
    Whole {
        key: "このワザのダメージは、抵抗力と相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_, _| Ok(damage_weakness(WeaknessRule::NoResistance).and(ignoring_effects())),
    },
    // 相手のバトルポケモンへのダメージと、同時に与える。
    Whole {
        key: "のぞむなら、{n}ダメージ追加。その場合、自分のポケモン1匹にも、{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let own = v.fresh()?;
            let choose = choose_pokemon(PokemonGroup::Field(YOU), PokemonFilter::Any, 1, own);
            Ok(before_damage(optional(YOU, choose))
                .and(bonus_damage(mul(Expr::Count(own), p.n(0)?)))
                .and(also_damage(Target::Chosen(own), p.n(1)?)))
        },
    },
    Whole {
        key: "のぞむなら、おたがいのバトルポケモンについているすべてのカードを、\
              それぞれの山札にもどして切る。",
        build: |_, v| {
            let mut both = Vec::new();
            for player in [YOU, OPPONENT] {
                let active = Target::Active(player);
                let (energies, tools) = (v.fresh()?, v.fresh()?);
                let back = Effect::seq([
                    move_to(energies, Destination::DeckTop),
                    move_to(tools, Destination::DeckTop),
                ]);
                both.extend([
                    collect(CardSource::Attached(active), CardFilter::Any, energies),
                    collect(CardSource::Tools(active), CardFilter::Any, tools),
                    back.and_then(Effect::ShuffleDeck { player }),
                ]);
            }
            Ok(effects(optional(YOU, Effect::Seq(both))))
        },
    },
    Whole {
        key: "コインを{n}回投げ、オモテの数×{n}ダメージを相手のポケモン全員に、\
              ウラの数×{n}ダメージを自分のポケモン全員に、それぞれ与える。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let coins = v.fresh()?;
            let heads = mul(Expr::Heads(coins), p.n(1)?);
            let tails = mul(Expr::Tails(coins), p.n(2)?);
            Ok(before_damage(Effect::FlipCoins {
                player: YOU,
                flips: times(p.n(0)?),
                store: coins,
            })
            .and(also_damage_by(Target::Field(OPPONENT), heads))
            .and(also_damage_by(Target::Field(YOU), tails))
            .and(unprinted()))
        },
    },
    Whole {
        key: "相手のバトルポケモンが「ポケモンGX・EX」なら、このワザのダメージは「{n}」になる。",
        build: |p, _| {
            let kind = PokemonFilter::WithTag(CardTag::GxOrOldEx);
            let when = Cond::Matches(OPPONENTS_ACTIVE, kind);
            Ok(become_damage(when, p.n(0)?))
        },
    },
    Whole {
        key: "相手のベンチポケモン1匹にも、このポケモンについている{type}エネルギーの数×{n}ダメージ。\
              ベンチへのダメージは{type}エネルギー{n}個ぶんまで。［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let energy_type = p.params.energy_type(0)?;
            if p.params.energy_type(1)? != energy_type {
                return Err(BuildError::Unsupported("2 つのタイプが違う"));
            }
            let benched = v.fresh()?;
            let bench = PokemonGroup::Bench(OPPONENT);
            let count = Expr::Min(
                Box::new(Expr::EnergiesOf(Target::This, energy_type)),
                Box::new(Expr::Const(p.n(1)?)),
            );
            let choose = choose_pokemon(bench, PokemonFilter::Any, 1, benched);
            Ok(before_damage(choose)
                .and(also_damage_by(Target::Chosen(benched), mul(count, p.n(0)?))))
        },
    },
    Whole {
        key: "相手の場のポケモンに{type}エネルギーがついている場合、のぞむなら、\
              このワザのダメージを、相手のバトルポケモンではなくベンチポケモン1匹に与える。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let hit = v.fresh()?;
            let bench = PokemonGroup::Bench(OPPONENT);
            let energy = Expr::EnergiesOf(Target::Field(OPPONENT), p.params.energy_type(0)?);
            let possible = Cond::And(vec![
                at_least_one(energy),
                Cond::has_pokemon(bench, PokemonFilter::Any),
            ]);
            let redirect = choose_pokemon(bench, PokemonFilter::Any, 1, hit);
            Ok(before_damage(Effect::seq([
                Effect::CollectPokemon {
                    target: OPPONENTS_ACTIVE,
                    store: hit,
                },
                Effect::when(possible, optional(YOU, redirect)),
            ]))
            .and(aimed_at(Target::Chosen(hit))))
        },
    },
    Whole {
        key: "相手の山札を上から1枚トラッシュする。トラッシュしたカードがポケモンなら、\
              相手のバトルポケモンに、そのポケモンのHPぶんのダメージを与える。",
        build: |_, v| {
            let top = v.fresh()?;
            Ok(before_damage(mill(OPPONENT, Expr::Const(1), top))
                .and(also_damage_by(OPPONENTS_ACTIVE, Expr::PrintedHpOf(top)))
                .and(unprinted()))
        },
    },
    Whole {
        key: "相手は相手自身のポケモンを1匹選ぶ。そのポケモンに、{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let chosen = v.fresh()?;
            let choose = Effect::ChoosePokemon {
                chooser: OPPONENT,
                from: PokemonGroup::Field(OPPONENT),
                filter: PokemonFilter::Any,
                selection: exactly(1),
                store: chosen,
            };
            let by_opponent = Effect::when(Cond::OpponentIsAffected, choose);
            Ok(before_damage(by_opponent)
                .and(also_damage(Target::Chosen(chosen), p.n(0)?))
                .and(unprinted()))
        },
    },
    // ワザを使うポケモンも数える（公式 Q&A のメロエッタ）。
    Whole {
        key: "自分の場にいるワザ「{card_name}」を持つポケモンの数ぶんコインを投げ、\
              オモテの数×{n}ダメージを、相手のポケモン全員にそれぞれ与える。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let coins = v.fresh()?;
            let skill = skill_name_id(p.params.card_name(0)?);
            let skill = skill.ok_or(BuildError::Unsupported("一覧に無いワザ"))?;
            let singers = Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: PokemonFilter::WithSkill(Skill::Attack(skill)),
            };
            let damage = mul(Expr::Heads(coins), p.n(0)?);
            Ok(before_damage(Effect::FlipCoins {
                player: YOU,
                flips: Flips::Times(singers),
                store: coins,
            })
            .and(also_damage_by(Target::Field(OPPONENT), damage))
            .and(unprinted()))
        },
    },
    Whole {
        key: "自分の場のにげるためのエネルギーが{n}個のポケモンの数ぶん、山札を引く。",
        build: |p, _| {
            let heavy = traits(PokemonTraits {
                retreat_cost: Some(RetreatCost(small(p.n(0)?)?)),
                ..PokemonTraits::default()
            });
            let count = Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: heavy,
            };
            Ok(effects(draw(YOU, count)))
        },
    },
    // このカードのころの「グッズ」には「ポケモンのどうぐ」も入り、後の文もそれを前提にする。
    Whole {
        key: "自分の山札にあるグッズを1枚、相手に見せてから、手札に加える。そして山札を切る。\
              そのカードが「ポケモンのどうぐ」の場合、のぞむなら、手札に加える前に、\
              自分の場の「ポケモンのどうぐ」がついていないポケモンに、そのカードをつける。",
        build: |_, v| {
            let (card, holder, rest) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let tool = CardFilter::Trainer(TrainerKind::Tool);
            let item = CardFilter::Trainer(TrainerKind::Item).or(tool.clone());
            let field = PokemonGroup::Field(YOU);
            let attach = Effect::seq([
                choose_pokemon(field, without_tool(), 1, holder),
                Effect::AttachTool {
                    cards: card,
                    to: Target::Chosen(holder),
                },
            ]);
            let may_attach = Cond::And(vec![
                at_least_one(Expr::CountOf(card, tool)),
                Cond::has_pokemon(field, without_tool()),
            ]);
            // つけたカードは山札に無いので、残っているときだけ手札に加える
            let left = CardFilter::Not(Box::new(CardFilter::NotChosen(card)));
            Ok(effects(shuffled(Effect::seq([
                choose(own_deck(), item, exactly(1), card),
                Effect::Reveal { cards: card },
                Effect::when(may_attach, optional(YOU, attach)),
                collect(own_deck(), left, rest),
                move_to(rest, Destination::Hand),
            ]))))
        },
    },
    // 山札からつけるどうぐは、選んだポケモンごとに 1 枚まで選ぶ。
    Whole {
        key: "「ポケモンのどうぐ」がついていない自分のベンチポケモンを好きなだけ選ぶ。\
              その後、選んだ数ぶんまでの「ポケモンのどうぐ」を自分の山札から選び、\
              選んだポケモンにそれぞれつける。そして山札を切る。",
        build: |_, v| {
            let (chosen, each, tool) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let kind = CardFilter::Trainer(TrainerKind::Tool);
            let equip = Effect::seq([
                choose(own_deck(), kind, up_to(1), tool),
                Effect::AttachTool {
                    cards: tool,
                    to: Target::Chosen(each),
                },
            ]);
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: YOU,
                    from: PokemonGroup::Bench(YOU),
                    filter: without_tool(),
                    selection: Selection::AnyNumber,
                    store: chosen,
                },
                Effect::when(
                    paid(chosen),
                    shuffled(Effect::ForEachPokemon {
                        pokemon: chosen,
                        each,
                        body: Box::new(equip),
                    }),
                ),
            ])))
        },
    },
    // コインを投げる順は自分が決め、すべて自分が投げる（公式 Q&A のバンギラス）。
    Whole {
        key: "おたがいのベンチポケモン全員に、コインを1回ずつ投げ、\
              オモテが出たポケモンに、それぞれ{n}ダメージ。\
              このワザのダメージは、弱点・抵抗力を計算しない。",
        build: |p, v| {
            let (ordered, hit) = (v.fresh()?, v.fresh()?);
            Ok(before_damage(Effect::seq([
                Effect::OrderForCoins {
                    chooser: YOU,
                    from: PokemonGroup::BothBenches,
                    store: ordered,
                },
                Effect::FlipCoinForEach {
                    pokemon: ordered,
                    heads: hit,
                },
            ]))
            .and(also_damage(Target::Chosen(hit), p.n(0)?))
            .and(without_weakness()))
        },
    },
    Whole {
        key: "自分の手札が1枚なら、{n}ダメージ追加。{n}枚なら、相手のバトルポケモンをこんらんにする。\
              {n}枚なら、相手のベンチポケモン全員にも、それぞれ{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let benched = v.fresh()?;
            let holding = |count| compare(hand(YOU), Cmp::Eq, count);
            let bench = PokemonGroup::Bench(OPPONENT);
            let gather = collect_pokemon(bench, PokemonFilter::Any, benched);
            Ok(before_damage(Effect::when(holding(p.n(2)?), gather))
                .and(bonus_damage(mul(indicator(&holding(1)), p.n(0)?)))
                .and(also_damage(Target::Chosen(benched), p.n(3)?))
                .and(effects(Effect::when(
                    holding(p.n(1)?),
                    confuse(OPPONENTS_ACTIVE),
                ))))
        },
    },
    Whole {
        key: "自分の手札にあるグッズを1枚トラッシュし、相手のポケモン1匹に、\
              弱点・抵抗力を計算せず、{n}ダメージ。トラッシュできないなら、このワザは失敗。",
        build: |p, v| {
            let (item, hit) = (v.fresh()?, v.fresh()?);
            let kind = CardFilter::Trainer(TrainerKind::Item);
            Ok(before_damage(Effect::seq([
                choose(hand_of(YOU), kind, exactly(1), item),
                Effect::when(not(paid(item)), Effect::FailAttack),
                move_to(item, Destination::Discard),
                choose_pokemon(PokemonGroup::Field(OPPONENT), PokemonFilter::Any, 1, hit),
            ]))
            .and(also_damage(Target::Chosen(hit), p.n(0)?))
            .and(without_weakness())
            .and(unprinted()))
        },
    },
];

pub(crate) const ABILITIES: &[Whole<Ability>] = &[Whole {
    key: "自分の番に1回使える。相手の山札を上から1枚、オモテを見ないで、相手の山札の下にもどす。",
    build: |_, _| {
        let back = Effect::PutDeckTopOnBottom { player: OPPONENT };
        Ok(once_a_turn(UseEffect::new(back)))
    },
}];

pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    Whole {
        key: "自分の手札にある基本エネルギーを1枚、\
              自分の{type}または{type}または{type}タイプの2進化ポケモンにつける。",
        build: |p, v| {
            let among = traits(PokemonTraits {
                energy_type: Some(p.params.energy_type(0)?),
                or_type: Some(p.params.energy_type(1)?),
                third_type: Some(p.params.energy_type(2)?),
                stage: Some(Stage::Stage2),
                ..PokemonTraits::default()
            });
            attach_one(CardFilter::BasicEnergy, among, v)
        },
    },
    // すべてのタイプとして働く特殊エネルギーも選べる（公式 Q&A のカスミの水さばき）。
    Whole {
        key: "自分の場のポケモンについている{type}エネルギーを好きなだけ選び、\
              自分の「{card_name}」「{card_name}」「{card_name}」「{card_name}」\
              「{card_name}」「{card_name}」「{card_name}」に好きなようにつけ替える。",
        build: |p, v| {
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let among = one_of_names(p, "カスミの水さばき")?;
            let attached = CardSource::Attached(Target::Field(YOU));
            let possible = Cond::And(vec![
                at_least_one(matching(attached, energy.clone())),
                Cond::has_pokemon(PokemonGroup::Field(YOU), among),
            ]);
            Ok(UseEffect::new(redistribute_among(YOU, energy, among, v)?)
                .when(possible)
                .into())
        },
    },
    // 特殊エネルギーも選べる（公式 Q&A のタケシのトレーニング）。
    Whole {
        key: "自分の手札にあるエネルギーを1枚、\
              自分の「{card_name}」「{card_name}」「{card_name}」「{card_name}」\
              「{card_name}」「{card_name}」「{card_name}」「{card_name}」の中から1匹につける。",
        build: |p, v| attach_one(any_energy(), one_of_names(p, "タケシのトレーニング")?, v),
    },
    Whole {
        key: "自分の山札にある、相手の場のポケモンと同じタイプのポケモンを1枚、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_, v| {
            let same = CardFilter::SharesTypeWithField(OPPONENT);
            Ok(UseEffect::new(search(same, exactly(1), v)?).into())
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、のぞむなら、それぞれ山札を{n}枚まで引く。\
              （カードを引くのは自分から。）",
        build: |p, _| {
            let most = p.n(0)?;
            Ok(Effect::seq([draw_some(YOU, most), draw_some(OPPONENT, most)]).into())
        },
    },
    // 相手の手札が無ければ使えない（公式 Q&A のシオンタウン）。
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、相手の手札を見てよい。",
        build: |_, v| {
            let look = UseEffect::new(look_at_hand(v.fresh()?));
            Ok(stadium_use(look.when(anything(hand_of(OPPONENT)))))
        },
    },
    // 1 枚も選ばなくても、番は終わる。
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の山札にある「{card_name}」から進化するポケモンを{n}枚まで、ベンチに出してよい。\
              その場合、山札を切る。この効果を使ったなら、自分の番は終わる。",
        build: |p, v| {
            let restored = CardFilter::EvolvesFromCard(p.params.card(0)?);
            let to = Destination::Bench;
            let search = Effect::search_deck(restored, up_to(p.n(0)?), to, v.fresh()?);
            let usage = UseEffect::new(Effect::seq([search, Effect::EndTurn]));
            Ok(stadium_use(usage.when(at_least_one(Expr::BenchRoom(YOU)))))
        },
    },
];
