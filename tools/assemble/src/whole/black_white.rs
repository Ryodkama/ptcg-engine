//! BW 期のカードの、効果文の全体の型（[`super`]、#328）。

use ptcg_cards::parts::{
    AttackText, TrainerText, activated_in_discard, activated_in_hand, activated_when,
    also_damage_by, become_damage, before_damage, bonus_damage, effects, passives, stadium_use,
    times_damage, unprinted,
};
use ptcg_engine::{
    Ability, AbilityLimit, AttackLender, CardFilter, CardSource, CardTag, Cmp, Cond,
    ContinuousEffect, DamageCondition, Destination, Duration, Effect, Expr, FieldFilter, Flips, Hp,
    KnockOutCondition, Passive, PlayerSpec, PokemonFilter, PokemonGroup, PokemonTraits, Position,
    Recipients, ReflipLimit, Selection, Stage, Target, TrainerKind, Trigger, TriggerPokemon,
    TriggerWhen, UseCost, UseEffect, Var, Whose,
};

use super::Whole;
use super::pool_attacks::{attach, choose, choose_by, move_to, when_heads};
use super::sword_shield_large::bench_this;
use crate::phrase::field::own_discard;
use crate::phrase::usage::draw;
use crate::phrase::{
    Bound, BuildError, Vars, all_cards, at_least_one, choose_pokemon, exactly, hand, hand_of,
    indicator, look_at_hand, mul, not, only_one, own_deck, return_and_shuffle,
};
use crate::slot::special_energy;

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

pub(super) fn collect(from: CardSource, filter: CardFilter, store: Var) -> Effect {
    Effect::CollectCards {
        from,
        filter,
        store,
    }
}

/// ビクティニ「しょうりのほし」。
fn victory_star() -> Ability {
    let own = FieldFilter::new(Whose::Own, Position::Any);
    let again = ContinuousEffect::ReflipAttackCoins {
        limit: ReflipLimit::EachName,
        any_player: true,
    };
    passives(vec![Passive::new(Recipients::Field(own), again)])
}

pub(super) fn has_bench(player: PlayerSpec) -> Cond {
    Cond::has_pokemon(PokemonGroup::Bench(player), PokemonFilter::Any)
}

/// `player` の手札が `count` 枚になるように、多ければ自身が選んでトラッシュし、少なければ山札を引く。
pub(super) fn hand_to(
    player: PlayerSpec,
    count: u16,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let discarded = vars.fresh()?;
    let count = || Box::new(Expr::Const(count));
    let more = Expr::Sub(Box::new(hand(player)), count());
    let fewer = Expr::Sub(count(), Box::new(hand(player)));
    Ok(Effect::If {
        cond: at_least_one(more.clone()),
        then: Box::new(Effect::seq([
            choose_by(
                player,
                hand_of(player),
                CardFilter::Any,
                Selection::Exactly(more),
                discarded,
            ),
            move_to(discarded, Destination::Discard),
        ])),
        otherwise: Some(Box::new(draw(player, fewer))),
    })
}

/// 山札を上から 1 枚ずつ、`filter` のカードが出るまでオモテにし、そのカードを手札に加えて、残りを山札にもどして切る。
pub(super) fn reveal_until(filter: &CardFilter, vars: &mut Vars) -> Result<Effect, BuildError> {
    let (count, seen, found) = (vars.fresh()?, vars.fresh()?, vars.fresh()?);
    let look = |count| Effect::LookAtDeckTop {
        player: YOU,
        count,
        store: seen,
    };
    let next = Effect::seq([
        Effect::SetNumber {
            value: Expr::Add(Box::new(Expr::Count(seen)), Box::new(Expr::Const(1))),
            store: count,
        },
        look(Expr::Count(count)),
    ]);
    let none = Cond::Not(Box::new(at_least_one(Expr::CountOf(seen, filter.clone()))));
    Ok(Effect::seq([
        look(Expr::Const(1)),
        Effect::Repeat {
            times: all_cards(own_deck()),
            body: Box::new(Effect::when(none, next)),
        },
        Effect::Reveal { cards: seen },
        collect(CardSource::Looked(seen), filter.clone(), found),
        Effect::MoveCardsRevealed {
            cards: found,
            to: Destination::Hand,
        },
        Effect::ShuffleDeck { player: YOU },
    ]))
}

/// コインを `count` 回投げる。
pub(super) fn flip(count: u16, store: Var) -> Effect {
    Effect::FlipCoins {
        player: YOU,
        flips: Flips::Times(Expr::Const(count)),
        store,
    }
}

/// このポケモンに「」の名前のエネルギーがついているなら、`count` の 1 つにつき、効果文の数だけダメージを追加する。
fn bonus_if_attached(p: &Bound, count: Expr) -> Result<AttackText, BuildError> {
    let attached = at_least_one(Expr::CardsMatching {
        from: CardSource::Attached(Target::This),
        filter: CardFilter::SameName(p.params.card(0)?),
    });
    let count = Expr::Mul(Box::new(indicator(&attached)), Box::new(count));
    Ok(bonus_damage(mul(count, p.n(0)?)))
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    Whole {
        key: "「{card_name}」から進化する、それぞれちがうタイプのポケモンを、自分の山札から{n}枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |p, v| {
            let evolved = CardFilter::EvolvesFromCard(p.params.card(0)?);
            let different = evolved.and(CardFilter::DifferentTypeFromPicked);
            let count = exactly(p.n(0)?);
            let search =
                Effect::search_deck_revealed(different, count, Destination::Hand, v.fresh()?);
            Ok(effects(search))
        },
    },
    // 山札が足りなければ、あるだけ引くかトラッシュする。
    Whole {
        key: "ジャンケンをして、勝ったプレイヤーは、自身の山札を{n}枚引く。\
              負けたプレイヤーは、自身の山札を上から{n}枚トラッシュする。",
        build: |p, v| {
            let won = v.fresh()?;
            let (draws, discards) = (p.n(0)?, p.n(1)?);
            let mut result = |winner, loser| -> Result<Effect, BuildError> {
                let discard = Effect::DiscardDeckTop {
                    player: loser,
                    count: Expr::Const(discards),
                    store: v.fresh()?,
                };
                Ok(Effect::seq([draw(winner, Expr::Const(draws)), discard]))
            };
            Ok(effects(Effect::seq([
                Effect::PlayRockPaperScissors { store: won },
                Effect::If {
                    cond: at_least_one(Expr::Count(won)),
                    then: Box::new(result(YOU, OPPONENT)?),
                    otherwise: Some(Box::new(result(OPPONENT, YOU)?)),
                },
            ])))
        },
    },
    Whole {
        key: "このポケモンの残りHPが「{n}」以下なら、このワザのダメージは「{n}」になる。",
        build: |p, _| {
            let weak = PokemonFilter::RemainingHpAtMost(Hp(p.n(0)?));
            Ok(become_damage(Cond::Matches(Target::This, weak), p.n(1)?))
        },
    },
    Whole {
        key: "このポケモンをベンチポケモンと入れ替える。次の自分の番、このワザでバトル場に出したポケモンが使うワザの、\
              バトルポケモンへのダメージは「+{n}」される。",
        build: |p, v| {
            let new = v.fresh()?;
            let more = Effect::ApplyContinuous {
                target: Target::Chosen(new),
                effect: ContinuousEffect::DamageToActive(p.params.signed(0)?),
                duration: Duration::OwnNextTurn,
            };
            Ok(effects(Effect::seq([Effect::switch_own_active(new), more])))
        },
    },
    Whole {
        key: "相手は山札を{n}枚引く。",
        build: |p, _| Ok(effects(draw(OPPONENT, Expr::Const(p.n(0)?)))),
    },
    Whole {
        key: "相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。",
        build: |_, v| {
            let store = v.fresh()?;
            Ok(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Active(OPPONENT),
                    store,
                },
                move_to(store, Destination::Hand),
            ])))
        },
    },
    Whole {
        key: "自分の手札をすべて山札にもどして切る。その後、山札を{n}枚引く。\
              自分のベンチに「{card_name}」がいるなら、さらに{n}枚引く。",
        build: |p, _| {
            let friend = PokemonFilter::SameName(p.params.card(0)?);
            let more = Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(YOU), friend),
                draw(YOU, Expr::Const(p.n(1)?)),
            );
            let draws = Effect::seq([draw(YOU, Expr::Const(p.n(0)?)), more]);
            Ok(effects(
                Effect::ShuffleHandIntoDeck { player: YOU }.and_then(draws),
            ))
        },
    },
    Whole {
        key: "このポケモンに「{card_name}」がついているなら、\
              相手のバトルポケモンについているエネルギーの数×{n}ダメージ追加。",
        build: |p, _| bonus_if_attached(p, Expr::Energies(Target::Active(OPPONENT))),
    },
    Whole {
        key: "このポケモンに「{card_name}」がついているなら、\
              相手のバトルポケモンにのっているダメカンの数×{n}ダメージ追加。",
        build: |p, _| bonus_if_attached(p, Expr::DamageCounters(Target::Active(OPPONENT))),
    },
    // ウラなら 0 ダメージで、ワザは失敗しない。
    Whole {
        key: "コインを1回投げオモテなら、{count}×{n}ダメージ。",
        build: |p, v| {
            let coin = v.fresh()?;
            let held = p.count(0)?.expr(&p.params)?;
            let count = Expr::Mul(Box::new(Expr::Heads(coin)), Box::new(held));
            Ok(before_damage(flip(1, coin)).and(times_damage(count, p.n(0)?)))
        },
    },
    Whole {
        key: "コインを{n}回投げ、すべてオモテなら、相手のバトルポケモンを{condition}にする。\
              すべてウラなら、このワザは失敗。",
        build: |p, v| {
            let (coins, count) = (v.fresh()?, p.n(0)?);
            let all = |faces| Cond::Compare(faces, Cmp::Ge, Expr::Const(count));
            let condition = p.params.condition(0)?;
            let affect = Effect::apply_condition(Target::Active(OPPONENT), condition);
            Ok(before_damage(Effect::seq([
                flip(count, coins),
                Effect::when(all(Expr::Tails(coins)), Effect::FailAttack),
            ]))
            .and(effects(Effect::when(all(Expr::Heads(coins)), affect))))
        },
    },
    Whole {
        key: "コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンを{condition}にする。",
        build: |p, v| {
            let (coin, chosen) = (v.fresh()?, v.fresh()?);
            let condition = p.params.condition(0)?;
            let affect = Effect::apply_condition(Target::Active(OPPONENT), condition);
            let gust = Effect::gust_opponent(chosen).and_then(affect);
            let once = Flips::Times(Expr::Const(1));
            Ok(effects(when_heads(once, coin, gust)))
        },
    },
    // 今の「その中にあるサポートを1枚選び、その効果を〜」と違い、先にトラッシュする。
    Whole {
        key: "相手の手札を見て、その中からサポートを1枚選び、トラッシュする。\
              その後、そのカードの効果を、このワザの効果として使う。",
        build: |_, v| {
            let (seen, supporter) = (v.fresh()?, v.fresh()?);
            let kind = CardFilter::Trainer(TrainerKind::Supporter);
            Ok(effects(Effect::seq([
                look_at_hand(seen),
                choose(CardSource::Chosen(seen), kind, exactly(1), supporter),
                move_to(supporter, Destination::Discard),
                Effect::UseTrainerEffect(supporter),
            ])))
        },
    },
    Whole {
        key: "このポケモンについている「{card_name}」を{n}個選び、トラッシュする。\
              トラッシュできないなら、このワザは失敗。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let energy = v.fresh()?;
            let on_this = CardSource::Attached(Target::This);
            let named = CardFilter::SameName(p.params.card(0)?);
            Ok(before_damage(Effect::seq([
                choose(on_this, named, exactly(1), energy),
                Effect::when(not(at_least_one(Expr::Count(energy))), Effect::FailAttack),
                move_to(energy, Destination::Discard),
            ])))
        },
    },
    Whole {
        key: "相手のバトルポケモンが「プラズマ団」のポケモンなら、きぜつさせる。\
              （「プラズマ団」のポケモンでないなら、このワザは失敗。）",
        build: |_, _| {
            let target = Target::Active(OPPONENT);
            let plasma = Cond::Matches(target, PokemonFilter::WithTag(CardTag::TeamPlasma));
            Ok(before_damage(Effect::when(not(plasma), Effect::FailAttack))
                .and(effects(Effect::KnockOut { target })))
        },
    },
    Whole {
        key: "自分のトラッシュから「{card_name}」を{n}枚選び、ベンチに出す。\
              その後、自分のトラッシュからエネルギーを{n}枚選び、そのポケモンにつける。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let (pokemon, energy) = (v.fresh()?, v.fresh()?);
            let named = CardFilter::SameName(p.params.card(0)?);
            let bench = Effect::seq([
                choose(own_discard(), named, exactly(1), pokemon),
                move_to(pokemon, Destination::Bench),
            ]);
            let any = CardFilter::BasicEnergy.or(special_energy());
            let give = Effect::seq([
                choose(own_discard(), any, exactly(p.n(1)?), energy),
                attach(energy, Target::Chosen(pokemon)),
            ]);
            let room = at_least_one(Expr::BenchRoom(YOU));
            Ok(effects(Effect::when(room, bench.and_then(give))))
        },
    },
    Whole {
        key: "自分のトラッシュにある{type}エネルギーと{type}エネルギーをすべて相手に見せて、\
              そのエネルギーの枚数×{n}ダメージ。その後、見せたエネルギーを山札にもどし、山札を切る。",
        build: |p, v| {
            let shown = v.fresh()?;
            let of_type = |index| -> Result<CardFilter, BuildError> {
                Ok(CardFilter::EnergyOf(p.params.energy_type(index)?))
            };
            let energies = of_type(0)?.or(of_type(1)?);
            Ok(before_damage(collect(own_discard(), energies, shown))
                .and(times_damage(Expr::Count(shown), p.n(0)?))
                .and(effects(return_and_shuffle(YOU, shown))))
        },
    },
    Whole {
        key: "自分の山札を上から1枚トラッシュし、そのカードが基本エネルギーなら、自分のポケモンにつける。",
        build: |_, v| {
            let (top, energy, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let basic = CardSource::Chosen(top);
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: YOU,
                    count: Expr::Const(1),
                    store: top,
                },
                collect(basic, CardFilter::BasicEnergy, energy),
                Effect::when(
                    at_least_one(Expr::Count(energy)),
                    Effect::seq([
                        choose_pokemon(PokemonGroup::Field(YOU), PokemonFilter::Any, 1, pokemon),
                        attach(energy, Target::Chosen(pokemon)),
                    ]),
                ),
            ])))
        },
    },
    Whole {
        key: "コインを{n}回投げる。オモテの数が1回なら{n}ダメージ、オモテの数が2回なら{n}ダメージ、\
              すべてオモテなら{n}ダメージを、相手のバトルポケモンに与える。",
        build: |p, v| {
            let coins = v.fresh()?;
            if p.n(0)? != 3 {
                return Err(BuildError::Unsupported("コインの回数と場合分けが合わない"));
            }
            let when = |heads: u16, damage: u16| {
                let count = Cond::Compare(Expr::Heads(coins), Cmp::Eq, Expr::Const(heads));
                mul(indicator(&count), damage)
            };
            let (one, two, three) = (when(1, p.n(1)?), when(2, p.n(2)?), when(3, p.n(3)?));
            let amount = Expr::Add(
                Box::new(one),
                Box::new(Expr::Add(Box::new(two), Box::new(three))),
            );
            Ok(before_damage(flip(3, coins))
                .and(also_damage_by(Target::Active(OPPONENT), amount))
                .and(unprinted()))
        },
    },
    Whole {
        key: "のぞむなら、ダメージを与える前に、コインを1回投げてよい。\
              オモテなら、{n}ダメージ追加。ウラなら、このワザは失敗。",
        build: |p, v| {
            let coin = v.fresh()?;
            let risk = Effect::seq([
                flip(1, coin),
                Effect::when(at_least_one(Expr::Tails(coin)), Effect::FailAttack),
            ]);
            let optional = Effect::Optional {
                chooser: YOU,
                effect: Box::new(risk),
            };
            Ok(before_damage(optional).and(bonus_damage(mul(Expr::Heads(coin), p.n(0)?))))
        },
    },
    // 1 枚を両方のぶんにできるのは、2 個ぶんとして働くときだけ。そろわないなら、トラッシュしない。
    Whole {
        key: "のぞむなら、このポケモンについている{type}エネルギーと{type}エネルギーを、\
              それぞれ{n}個ずつ選び、トラッシュしてよい。\
              その場合、相手のバトルポケモンを{condition}にする。",
        build: |p, v| {
            only_one(p.n(0)?)?;
            let (first, second) = (p.params.energy_type(0)?, p.params.energy_type(1)?);
            let either = Expr::EnergiesOfEither(Target::This, first, second);
            let both = Cond::And(vec![
                at_least_one(Expr::EnergiesOf(Target::This, first)),
                at_least_one(Expr::EnergiesOf(Target::This, second)),
                Cond::Compare(either, Cmp::Ge, Expr::Const(2)),
            ]);
            let each = Selection::OneOfEach(vec![first, second]);
            let discard = Effect::discard_energy(Target::This, each, v.fresh()?);
            let active = Target::Active(OPPONENT);
            let condition = Effect::apply_condition(active, p.params.condition(0)?);
            let optional = Effect::Optional {
                chooser: YOU,
                effect: Box::new(discard.and_then(condition)),
            };
            Ok(effects(Effect::when(both, optional)))
        },
    },
    Whole {
        key: "前の相手の番に、このポケモンが受けたワザのダメージと同じダメージを、\
              相手のバトルポケモンに与える。",
        build: |_, _| {
            let amount = mul(Expr::AttackDamageTaken(Target::This), 10);
            Ok(also_damage_by(Target::Active(OPPONENT), amount).and(unprinted()))
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    // 自分のワザのダメージでも投げる（公式 Q&A のアバゴーラとランドロス）。
    Whole {
        key: "このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。\
              オモテなら、このポケモンが受けるダメージは「-{n}」される。",
        build: |p, _| {
            let less = ContinuousEffect::LessAttackDamageOnHeads(p.n(0)?);
            Ok(passives(vec![Passive::new(Recipients::This, less)]))
        },
    },
    Whole {
        key: "このポケモンは、おたがいのポケモンが持つワザをすべて使える。\
              [ワザを使うためのエネルギーは必要。]",
        build: |_, _| {
            let lends = ContinuousEffect::UseAttacksOf(AttackLender::BothFields);
            Ok(passives(vec![Passive::new(Recipients::This, lends)]))
        },
    },
    // つけられるだけ必ずつけ、タイプが {n} つに足りなければ、あるだけつける（公式 Q&A のホウオウEX）。1 枚も無くても
    // 使える（公式の記述なし。基本エネルギーが無くても使えるホウオウV の公式 Q&A に合わせる）。
    Whole {
        key: "この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。コインを1回投げオモテなら、\
              自分のトラッシュから、それぞれちがうタイプの基本エネルギー{n}枚を、このカードにつけてベンチに出す。",
        build: |p, v| {
            let (coin, energies) = (v.fresh()?, v.fresh()?);
            let different = CardFilter::BasicEnergy.and(CardFilter::DifferentTypeFromPicked);
            let card = v.fresh()?;
            let attach = Effect::AttachEnergy {
                cards: energies,
                to: Target::Chosen(card),
            };
            let bench = bench_this(
                card,
                [
                    choose(own_discard(), different, exactly(p.n(0)?), energies),
                    attach,
                ],
            );
            let once = Flips::Times(Expr::Const(1));
            let revive = when_heads(once, coin, bench.effect);
            Ok(activated_in_discard(
                UseEffect::new(revive).when(bench.condition),
            ))
        },
    },
    // 相手が投げたコインも投げなおせる（公式 Q&A のビクティニとカラマネロ）。
    Whole {
        key: "自分のポケモンのワザでコインを投げたとき使える。\
              そのコインの結果をすべてなくし、はじめからコインを投げなおす。\
              ビクティニが何匹いても、「しょうりのほし」は自分の番に1回しか使えない。",
        build: |_, _| Ok(victory_star()),
    },
    Whole {
        key: "自分の番に、自分のポケモンのワザでコインを投げたとき、1回使える。\
              そのコインの結果をすべてなくし、はじめからコインを投げなおす。\
              「ビクティニ」が何匹いても、「しょうりのほし」は自分の番に1回しか使えない。",
        build: |_, _| Ok(victory_star()),
    },
    Whole {
        key: "この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。\
              このカードを、自分の山札の下にもどす。",
        build: |_, v| {
            let card = v.fresh()?;
            let this = collect(CardSource::ThisCard, CardFilter::Any, card);
            let back = Effect::seq([this, move_to(card, Destination::DeckBottom)]);
            Ok(activated_in_discard(UseEffect::new(back)))
        },
    },
    Whole {
        key: "自分の番に1回使える。自分の山札から{type}エネルギーを1枚選び、自分のポケモンにつける。\
              その後、つけたポケモンにダメカンを{n}個のせる。そして山札を切る。",
        build: |p, v| {
            let (energy, pokemon) = (v.fresh()?, v.fresh()?);
            let filter = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let to = Target::Chosen(pokemon);
            let own = PokemonGroup::Field(YOU);
            let give = Effect::seq([
                choose_pokemon(own, PokemonFilter::Any, 1, pokemon),
                attach(energy, to),
                Effect::PlaceDamageCounters {
                    target: to,
                    count: Expr::Const(p.n(0)?),
                },
            ]);
            let search = Effect::seq([
                choose(own_deck(), filter, exactly(1), energy),
                Effect::when(at_least_one(Expr::Count(energy)), give),
                Effect::ShuffleDeck { player: YOU },
            ]);
            let usage = UseEffect::new(search).when(at_least_one(all_cards(own_deck())));
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    // ダメカンがのっているか、特殊状態なら使える（公式 Q&A のタブンネ「せわやき」）。
    // 先にトラッシュしても、結果は変わらない。
    Whole {
        key: "この特性は、このカードが手札にあるなら、自分の番に1回使える。\
              自分のバトルポケモンのHPを「{n}」回復し、特殊状態も1つ回復する。その後、このカードをトラッシュする。",
        build: |p, _| {
            let active = Target::Active(YOU);
            let ill = Cond::InCondition(active, None);
            let care = Effect::seq([
                Effect::Heal {
                    target: active,
                    amount: Expr::Const(p.n(0)?),
                },
                Effect::RecoverCondition {
                    target: active,
                    condition: None,
                },
            ]);
            let hurt = at_least_one(Expr::DamageCounters(active));
            let usage = UseEffect::new(care).when(Cond::Or(vec![hurt, ill]));
            Ok(activated_in_hand(usage.cost(UseCost::DiscardThis)))
        },
    },
    // 同じ名前の特性は、別のポケモンのものでも、この番はもう使えない。
    Whole {
        key: "自分の山札から「プラズマ団」のカードを1枚選び、相手に見せて、手札に加える。そして山札を切る。\
              この特性は、自分の番に1回使える。使ったなら、この番に同じ名前の特性は使えない。",
        build: |_, v| {
            let found = CardFilter::WithTag(CardTag::TeamPlasma);
            let search =
                Effect::search_deck_revealed(found, exactly(1), Destination::Hand, v.fresh()?);
            let usage = UseEffect::new(search).when(at_least_one(all_cards(own_deck())));
            Ok(activated_when(AbilityLimit::OncePerTurnByName, usage))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // つけたエネルギー 1 枚ごとにのせる（公式 Q&A の凍てついた街とテラキオンEX、フライゴン）。
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、自分の手札からエネルギーをポケモン\
              （「プラズマ団」のポケモンをのぞく）につけるたび、そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            let target = Target::EventPokemon;
            let others = PokemonFilter::AllOf(PokemonTraits {
                except_tag: Some(CardTag::TeamPlasma),
                ..PokemonTraits::default()
            });
            let counters = Effect::PlaceDamageCounters {
                target,
                count: Expr::Const(p.n(0)?),
            };
            Ok(TrainerText::Triggers(vec![Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::Field(Whose::Both)),
                effect: Effect::when(Cond::Matches(target, others), counters),
            }]))
        },
    },
    // もどすポケモンが無ければ使えない。
    Whole {
        key: "自分の手札からポケモンを1枚選び、相手に見せて、山札にもどす。\
              もどした場合、自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。",
        build: |_, v| {
            let (returned, found) = (v.fresh()?, v.fresh()?);
            let pokemon = || CardFilter::Pokemon;
            let swap = Effect::seq([
                choose(hand_of(YOU), pokemon(), exactly(1), returned),
                Effect::MoveCardsRevealed {
                    cards: returned,
                    to: Destination::DeckTop,
                },
                choose(own_deck(), pokemon(), exactly(1), found),
                Effect::MoveCardsRevealed {
                    cards: found,
                    to: Destination::Hand,
                },
                Effect::ShuffleDeck { player: YOU },
            ]);
            let held = Expr::CardsMatching {
                from: hand_of(YOU),
                filter: pokemon(),
            };
            Ok(UseEffect::new(swap).when(at_least_one(held)).into())
        },
    },
    // サポートが無くても使え、山札を切る（公式 Q&A のランダムレシーバー）。
    Whole {
        key: "自分の山札を上から1枚ずつオモテにして、最初に出た「サポート」を、相手に見せてから手札に加える。\
              その後、オモテにしたカードをすべて山札にもどし、山札を切る。",
        build: |_, v| {
            let supporter = CardFilter::Trainer(TrainerKind::Supporter);
            let usage = UseEffect::new(reveal_until(&supporter, v)?);
            Ok(usage.when(at_least_one(all_cards(own_deck()))).into())
        },
    },
    // 片方のベンチにだけポケモンがいるときも使える（公式 Q&A のあなぬけのヒモ）。
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、自分のバトルポケモンをベンチポケモンと入れ替える。\
              （入れ替えは相手からおこない、ベンチがいないプレイヤーは、入れ替えをしない。）",
        build: |_, v| {
            let theirs = Effect::switch_opponent_active(v.fresh()?);
            let own = Effect::switch_own_active(v.fresh()?);
            let usage = UseEffect::new(Effect::seq([theirs, own]));
            Ok(usage
                .when(Cond::Or(vec![has_bench(OPPONENT), has_bench(YOU)]))
                .into())
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、自分の手札を{n}枚にする。\
              （多いなら手札をトラッシュし、少ないなら山札を引く。{n}枚にするのは相手から。）",
        build: |p, v| {
            let count = p.n(0)?;
            if p.n(1)? != count {
                return Err(BuildError::Unsupported("手札の枚数が合わない"));
            }
            let theirs = hand_to(OPPONENT, count, v)?;
            Ok(UseEffect::new(Effect::seq([theirs, hand_to(YOU, count, v)?])).into())
        },
    },
    // グッズが無くても山札を切る（公式 Q&A のゲーチス）。
    Whole {
        key: "相手の手札を見て、その中の「グッズ」をすべて相手の山札にもどし、山札を切る。\
              その後、もどしたカードの枚数ぶん、このカードの持ち主は山札を引く。",
        build: |_, v| {
            let (seen, items, returned) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let filter = CardFilter::Trainer(TrainerKind::Item);
            Ok(UseEffect::new(Effect::seq([
                look_at_hand(seen),
                collect(hand_of(OPPONENT), filter, items),
                Effect::SetNumber {
                    value: Expr::Count(items),
                    store: returned,
                },
                Effect::MoveCards {
                    cards: items,
                    to: Destination::DeckTop,
                },
                Effect::ShuffleDeck { player: OPPONENT },
                draw(YOU, Expr::Count(returned)),
            ]))
            .when(at_least_one(hand(OPPONENT)))
            .into())
        },
    },
    Whole {
        key: "自分の進化しているポケモンを1匹選び、そのポケモンの上から「進化カード」を1枚はがして退化させる。\
              はがしたカードは、手札にもどす。［退化したポケモンは、その番に進化できない。］",
        build: |_, v| {
            let chosen = v.fresh()?;
            let own = PokemonGroup::Field(YOU);
            let devolve = Effect::seq([
                choose_pokemon(own, PokemonFilter::Evolved, 1, chosen),
                Effect::Devolve {
                    target: Target::Chosen(chosen),
                    to: Destination::Hand,
                },
            ]);
            let evolved = Cond::has_pokemon(own, PokemonFilter::Evolved);
            Ok(UseEffect::new(devolve).when(evolved).into())
        },
    },
    Whole {
        key: "自分のサイドをすべてオモテにする。（対戦が終わるまで、そのサイドはオモテのまま。）",
        build: |_, v| {
            let prize = v.fresh()?;
            let hidden = Expr::FaceDownPrizes(YOU);
            let show = Effect::Repeat {
                times: hidden.clone(),
                body: Box::new(Effect::seq([
                    Effect::ChooseFaceDownPrize {
                        player: YOU,
                        store: prize,
                    },
                    Effect::ShowPrize {
                        prize,
                        face_up: true,
                    },
                ])),
            };
            Ok(UseEffect::new(show).when(at_least_one(hidden)).into())
        },
    },
    Whole {
        key: "自分の山札を上から1枚オモテにして、そのカードが基本エネルギーなら、自分のポケモンにつける。\
              基本エネルギーでないなら、もとにもどす。",
        build: |_, v| {
            let (top, pokemon) = (v.fresh()?, v.fresh()?);
            let found = Expr::CountOf(top, CardFilter::BasicEnergy);
            let give = Effect::seq([
                choose_pokemon(PokemonGroup::Field(YOU), PokemonFilter::Any, 1, pokemon),
                attach(top, Target::Chosen(pokemon)),
            ]);
            let usage = UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: YOU,
                    count: Expr::Const(1),
                    store: top,
                },
                Effect::Reveal { cards: top },
                Effect::when(at_least_one(found), give),
            ]));
            Ok(usage.when(at_least_one(all_cards(own_deck()))).into())
        },
    },
    // --- ポケモンのどうぐ ---
    Whole {
        key: "この効果は、このカードをつけているポケモンのワザでコインを投げたとき、1回使える。\
              そのコインの結果をすべてなくし、はじめからコインを投げなおす。\
              （コインを投げなおす効果は、ほかのカードの効果もふくめ、自分の番ごとに1回だけしか使えない。）",
        build: |_, _| {
            let again = ContinuousEffect::ReflipAttackCoins {
                limit: ReflipLimit::OnceInAll,
                any_player: true,
            };
            Ok(TrainerText::Passives(vec![Passive::new(
                Recipients::This,
                again,
            )]))
        },
    },
    Whole {
        key: "このカードをつけているポケモンは、ワザのダメージを受けてきぜつしたとき、トラッシュせずに手札にもどす。\
              ［ポケモン以外のカードは、すべてトラッシュする。］",
        build: |_, _| {
            let when = KnockOutCondition::AttackDamage(DamageCondition::Always);
            Ok(TrainerText::Passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::KnockedOutToHand(when),
            )]))
        },
    },
    // --- スタジアム ---
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、コインを1回投げてよい。\
              オモテなら、自分の山札を{n}枚引く。",
        build: |p, v| {
            let draws = draw(YOU, Expr::Const(p.n(0)?));
            let flip = when_heads(Flips::Times(Expr::Const(1)), v.fresh()?, draws);
            let has_deck = at_least_one(all_cards(own_deck()));
            Ok(stadium_use(UseEffect::new(flip).when(has_deck)))
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、コインを1回投げてよい。\
              オモテなら、自分の手札から復元ポケモンを1枚選び、ベンチに出す。",
        build: |_, v| {
            let (coin, card) = (v.fresh()?, v.fresh()?);
            let restored = CardFilter::PokemonOfStage(Stage::Restored);
            let bench = Effect::seq([
                choose(hand_of(YOU), restored, exactly(1), card),
                move_to(card, Destination::Bench),
            ]);
            let flip = when_heads(Flips::Times(Expr::Const(1)), coin, bench);
            let room = at_least_one(Expr::BenchRoom(YOU));
            Ok(stadium_use(UseEffect::new(flip).when(room)))
        },
    },
];
