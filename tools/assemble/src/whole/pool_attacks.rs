//! C++ 版にあるカードの、ワザの効果文の全体の型（[`super`]）。

use ptcg_cards::parts::{
    AttackText, also_damage, also_damage_by, alternate_cost, before_damage, bonus_damage,
    damage_weakness, effects, times_damage, unprinted, without_weakness,
};
use ptcg_cards::skill_name_id;
use ptcg_engine::{
    CardFilter, CardSource, CardTag, Cmp, Cond, ContinuousEffect, DamageCondition, DamageSize,
    Destination, Duration, Effect, EnergyFilter, Expr, FieldFilter, Flips, PlayerSpec,
    PokemonAction, PokemonFilter, PokemonGroup, PokemonTraits, Position, Recipients, Selection,
    Skill, SpecialCondition, Target, TrainerKind, Trigger, TriggerPokemon, TriggerWhen, Var,
    WeaknessRule, Whose,
};

use super::Whole;
use super::decks::{discard_from_hand, forbid_chosen_attack, place, search, small};
use super::pool_trainers::call_opponents_basics;
use crate::phrase::field::{own_discard, place_until, strip};
use crate::phrase::{
    Bound, BuildError, Vars, all_cards, at_least_one, at_most, choose_pokemon, discard_all,
    exactly, hand, hand_of, indicator, look_at_hand, move_chosen, mul, own_deck, units, up_to,
};
use crate::slot::{name_part, special_energy, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// `cond` を満たすなら、表記のダメージに `amount` を足す。
fn bonus_when(cond: &Cond, amount: u16) -> AttackText {
    bonus_damage(mul(indicator(cond), amount))
}

/// コインを `flips` だけ投げ、オモテが出たときだけ `then` を行う。
fn when_heads(flips: Flips, coins: Var, then: Effect) -> Effect {
    Effect::seq([
        Effect::FlipCoins {
            flips,
            store: coins,
        },
        Effect::when(Cond::heads(coins), then),
    ])
}

fn choose(from: CardSource, filter: CardFilter, selection: Selection, store: Var) -> Effect {
    choose_by(YOU, from, filter, selection, store)
}

fn choose_by(
    chooser: PlayerSpec,
    from: CardSource,
    filter: CardFilter,
    selection: Selection,
    store: Var,
) -> Effect {
    Effect::ChooseCards {
        chooser,
        from,
        filter,
        selection,
        store,
    }
}

fn move_to(cards: Var, to: Destination) -> Effect {
    Effect::MoveCards { cards, to }
}

fn attach(cards: Var, to: Target) -> Effect {
    Effect::AttachEnergy { cards, to }
}

/// 自分のベンチに、「」の名前のポケモンが `count` 種類ともいる。
fn all_on_bench(p: &Bound, count: usize) -> Result<Cond, BuildError> {
    let on_bench = |index| {
        let named = PokemonFilter::SameName(p.params.card(index)?);
        Ok(Cond::has_pokemon(PokemonGroup::Bench(YOU), named))
    };
    let all = (0..count).map(on_bench);
    Ok(Cond::And(all.collect::<Result<_, BuildError>>()?))
}

/// 自分の手札から「基本エネルギー」を `count` 枚トラッシュする。足りなければ、1 枚もトラッシュせずに失敗する
/// （公式 Q&A のラランテス「はなきりまい」）。手札は相手に見えないので、足りても選ばないことができる
/// （上級ガイド p.68〜69）。
fn discard_basics_or_fail(p: &Bound, count: u16, v: &mut Vars) -> Result<AttackText, BuildError> {
    let filter = CardFilter::BasicEnergyOf(p.params.energy_type(0)?);
    let chosen = v.fresh()?;
    let fewer = |held| Cond::Compare(held, Cmp::Lt, Expr::Const(count));
    let in_hand = Expr::CardsMatching {
        from: hand_of(YOU),
        filter: filter.clone(),
    };
    Ok(before_damage(Effect::seq([
        Effect::when(fewer(in_hand), Effect::FailAttack),
        choose(hand_of(YOU), filter, exactly(count), chosen),
        Effect::when(fewer(Expr::Count(chosen)), Effect::FailAttack),
        move_to(chosen, Destination::Discard),
    ])))
}

/// 自分のトラッシュか手札の基本エネルギーを `selection` の数だけ選び、`to` の `among` に好きなようにつける。
fn attach_freely(
    from: CardSource,
    filter: CardFilter,
    selection: Selection,
    (to, among): (PokemonGroup, PokemonFilter),
    v: &mut Vars,
) -> Result<Effect, BuildError> {
    let (chosen, one, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
    Ok(Effect::when(
        Cond::has_pokemon(to, among),
        Effect::seq([
            choose(from, filter, selection, chosen),
            Effect::attach_freely_among(chosen, to, among, one, pokemon),
        ]),
    ))
}

/// `player` が、自身の手札から基本エネルギーを `most` 枚まで選び、自身のポケモンに好きなようにつける。
fn attach_from_own_hand(player: PlayerSpec, most: u16, v: &mut Vars) -> Result<Effect, BuildError> {
    let (chosen, one, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
    let attach_one = Effect::seq([
        choose_by(
            player,
            CardSource::Chosen(chosen),
            CardFilter::Any,
            exactly(1),
            one,
        ),
        Effect::ChoosePokemon {
            chooser: player,
            from: PokemonGroup::Field(player),
            filter: PokemonFilter::Any,
            selection: exactly(1),
            store: pokemon,
        },
        attach(one, Target::Chosen(pokemon)),
        Effect::Exclude {
            cards: one,
            from: chosen,
        },
    ]);
    let basics = CardFilter::BasicEnergy;
    Ok(Effect::seq([
        choose_by(player, hand_of(player), basics, up_to(most), chosen),
        Effect::Repeat {
            times: Expr::Count(chosen),
            body: Box::new(attach_one),
        },
    ]))
}

/// 相手のポケモン 1 匹を `filter` から選び、ダメージを与える。
fn snipe(filter: PokemonFilter, amount: u16, v: &mut Vars) -> Result<AttackText, BuildError> {
    let chosen = v.fresh()?;
    let choose = choose_pokemon(PokemonGroup::Field(OPPONENT), filter, 1, chosen);
    Ok(before_damage(choose)
        .and(also_damage(Target::Chosen(chosen), amount))
        .and(unprinted()))
}

/// `from` の「」の名前のポケモン全員にのっているダメカンの数×`{n}` ダメージ。
fn counters_on_named(
    from: PokemonGroup,
    p: &Bound,
    v: &mut Vars,
) -> Result<AttackText, BuildError> {
    let named = v.fresh()?;
    let collect = Effect::CollectPokemonMatching {
        from,
        filter: PokemonFilter::SameName(p.params.card(0)?),
        store: named,
    };
    let counters = Expr::DamageCounters(Target::Chosen(named));
    Ok(before_damage(collect).and(times_damage(counters, p.n(0)?)))
}

/// コインを `times` 回投げ、オモテの数ぶんまで、トラッシュの `basics` をベンチポケモンにつける。
fn charge_bench_by_coins(
    times: u16,
    basics: CardFilter,
    v: &mut Vars,
) -> Result<AttackText, BuildError> {
    let coins = v.fresh()?;
    let most = Selection::UpTo(Expr::Heads(coins));
    let bench = (PokemonGroup::Bench(YOU), PokemonFilter::Any);
    let add = attach_freely(own_discard(), basics, most, bench, v)?;
    let flips = Flips::Times(Expr::Const(times));
    Ok(effects(when_heads(flips, coins, add)))
}

/// 自分の場の `energies` を好きなだけ選び、自分のポケモンに好きなようにつけ替える。
fn rearrange_energies(energies: CardFilter, v: &mut Vars) -> Result<AttackText, BuildError> {
    let from = CardSource::Attached(Target::Field(YOU));
    let to = (PokemonGroup::Field(YOU), PokemonFilter::Any);
    let selection = Selection::AnyNumber;
    Ok(effects(attach_freely(from, energies, selection, to, v)?))
}

/// 次の相手の番、このポケモンがワザのダメージを受けたとき、ワザを使ったポケモンにダメカンをのせる。
fn strike_back(count: Expr) -> AttackText {
    effects(Effect::Listen {
        target: Target::This,
        trigger: Box::new(Trigger {
            when: TriggerWhen::Damaged,
            effect: place(Target::AttackUser, count),
        }),
        duration: Duration::OpponentsNextTurn,
    })
}

/// 次の相手の番の終わりに、このワザを受けたポケモンに `effect` を行う。受けた効果なので、ベンチにもどるか
/// 進化すれば消える（公式 Q&A のルージュラ「きょうれつキッス」）。
fn at_end_of_next_turn(effect: Effect) -> AttackText {
    effects(Effect::Listen {
        target: Target::Active(OPPONENT),
        trigger: Box::new(Trigger {
            when: TriggerWhen::EndOfTurn(Whose::Opponent),
            effect,
        }),
        duration: Duration::OpponentsNextTurn,
    })
}

/// 相手のポケモンと、ついているすべてのカードを、相手の山札にもどして切る。
fn shuffle_away(pokemon: Var) -> Effect {
    Effect::seq([
        move_to(pokemon, Destination::DeckTop),
        Effect::ShuffleDeck { player: OPPONENT },
    ])
}

/// `from` のカードをすべてトラッシュする。無ければ、このワザは失敗する。
fn discard_or_fail(from: CardSource, v: &mut Vars) -> Result<AttackText, BuildError> {
    let missing = Cond::Not(Box::new(at_least_one(all_cards(from))));
    let discard = discard_all(from, CardFilter::Any, v.fresh()?);
    Ok(before_damage(Effect::seq([
        Effect::when(missing, Effect::FailAttack),
        discard,
    ])))
}

/// 相手の `group` のポケモンを `count` 匹選び、それぞれ残りHPが `hp` になるように
/// ダメカンをのせる。
fn counters_until(
    group: PokemonGroup,
    count: u16,
    hp: u16,
    v: &mut Vars,
) -> Result<AttackText, BuildError> {
    let (chosen, each) = (v.fresh()?, v.fresh()?);
    Ok(effects(Effect::seq([
        choose_pokemon(group, PokemonFilter::Any, count, chosen),
        Effect::ForEachPokemon {
            pokemon: chosen,
            each,
            body: Box::new(place_until(Target::Chosen(each), hp)?),
        },
    ])))
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    Whole {
        key: "自分の山札を上から{n}枚トラッシュし、そのカードがサポートなら、その効果を、\
              このワザの効果として使う。",
        build: |p, v| {
            let (discarded, supporter) = (v.fresh()?, v.fresh()?);
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: YOU,
                    count: Expr::Const(p.n(0)?),
                    store: discarded,
                },
                Effect::CollectCards {
                    from: CardSource::Chosen(discarded),
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                    store: supporter,
                },
                Effect::UseTrainerEffect(supporter),
            ])))
        },
    },
    Whole {
        key: "のぞむなら、このポケモンを手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）",
        build: |_, _| {
            let back = Effect::ReturnToHand {
                target: Target::This,
            };
            Ok(effects(Effect::Optional {
                chooser: YOU,
                effect: Box::new(back),
            }))
        },
    },
    Whole {
        key: "このポケモンについているエネルギーをすべてトラッシュし、自分のサイドを{n}枚とる。",
        build: |p, v| {
            let attached = CardSource::Attached(Target::This);
            Ok(effects(Effect::seq([
                discard_all(attached, CardFilter::Any, v.fresh()?),
                Effect::TakePrizes {
                    player: YOU,
                    count: small(p.n(0)?)?,
                },
            ])))
        },
    },
    Whole {
        key: "自分の山札から「基本{type}エネルギー」を{n}枚まで選び、このポケモンにつける。\
              そして山札を切る。つけた場合、このポケモンを{condition}にする。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let basics = CardFilter::BasicEnergyOf(p.params.energy_type(0)?);
            let search = Effect::seq([
                choose(own_deck(), basics, up_to(p.n(0)?), chosen),
                attach(chosen, Target::This),
                Effect::ShuffleDeck { player: YOU },
            ]);
            let condition = Effect::apply_condition(Target::This, p.params.condition(0)?);
            let attached = at_least_one(Expr::Count(chosen));
            Ok(effects(Effect::seq([
                search,
                Effect::when(attached, condition),
            ])))
        },
    },
    // 1 回目がウラなら、山札は見ず、切らない（公式 Q&A）。
    Whole {
        key: "ウラが出るまでコインを投げ、オモテの数ぶんまで、自分の山札から好きなカードを選び、手札に加える。\
              そして山札を切る。",
        build: |_, v| {
            let (coins, chosen) = (v.fresh()?, v.fresh()?);
            let most = Selection::UpTo(Expr::Heads(coins));
            let search = Effect::search_deck(CardFilter::Any, most, Destination::Hand, chosen);
            Ok(effects(when_heads(Flips::UntilTails, coins, search)))
        },
    },
    Whole {
        key: "ウラが出るまでコインを投げ、オモテの数ぶんまで、自分の山札から基本エネルギーを選び、\
              このポケモンにつける。そして山札を切る。",
        build: |_, v| {
            let (coins, chosen) = (v.fresh()?, v.fresh()?);
            let most = Selection::UpTo(Expr::Heads(coins));
            let search = Effect::seq([
                choose(own_deck(), CardFilter::BasicEnergy, most, chosen),
                attach(chosen, Target::This),
                Effect::ShuffleDeck { player: YOU },
            ]);
            Ok(effects(when_heads(Flips::UntilTails, coins, search)))
        },
    },
    // 両方の状態でも、足すのは 1 回だけ（公式 Q&A のアオキのムクホーク）。
    Whole {
        key: "このポケモンが{condition}または{condition}なら、{n}ダメージ追加。",
        build: |p, _| {
            let is = |index| {
                let condition = p.params.condition(index)?;
                Ok::<_, BuildError>(Cond::InCondition(Target::This, Some(condition)))
            };
            Ok(bonus_when(&Cond::Or(vec![is(0)?, is(1)?]), p.n(0)?))
        },
    },
    Whole {
        key: "相手のポケモン全員についているエネルギーの数ぶんまで、\
              自分のトラッシュから「基本{type}エネルギー」を選び、自分の{type}ポケモンに好きなようにつける。",
        build: |p, v| {
            let basics = CardFilter::BasicEnergyOf(p.params.energy_type(0)?);
            let most = Selection::UpTo(Expr::Energies(Target::Field(OPPONENT)));
            let own = PokemonFilter::OfType(p.params.energy_type(1)?);
            let to = (PokemonGroup::Field(YOU), own);
            Ok(effects(attach_freely(own_discard(), basics, most, to, v)?))
        },
    },
    Whole {
        key: "自分の手札から「{card_name}」「{card_name}」「{card_name}」を好きなだけ相手に見せて、\
              その枚数×{n}ダメージ。",
        build: |p, v| {
            let shown = v.fresh()?;
            let named = |index| Ok::<_, BuildError>(CardFilter::SameName(p.params.card(index)?));
            let any = CardFilter::AnyOf(vec![named(0)?, named(1)?, named(2)?]);
            let show = Effect::seq([
                choose(hand_of(YOU), any, Selection::AnyNumber, shown),
                Effect::Reveal { cards: shown },
            ]);
            Ok(before_damage(show).and(times_damage(Expr::Count(shown), p.n(0)?)))
        },
    },
    Whole {
        key: "自分のベンチの「{card_name}」全員にのっているダメカンの数×{n}ダメージ。",
        build: |p, v| counters_on_named(PokemonGroup::Bench(YOU), p, v),
    },
    Whole {
        key: "自分の山札から、抵抗力が{type}タイプのポケモンを{n}枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |p, v| {
            let resists = CardFilter::ResistsType(p.params.energy_type(0)?);
            Ok(effects(search(resists, up_to(p.n(0)?), v)?))
        },
    },
    // 相手には見せない（公式 Q&A）。
    Whole {
        key: "ウラになっている相手のサイドを1枚選び、そのカードのオモテを見て、もとにもどす。",
        build: |_, v| {
            let prize = v.fresh()?;
            Ok(effects(Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: OPPONENT,
                    store: prize,
                },
                Effect::ShowPrize {
                    prize,
                    face_up: false,
                },
            ])))
        },
    },
    Whole {
        key: "相手の手札を、オモテを見ないで{n}枚になるように、トラッシュする。",
        build: |p, v| {
            let unseen = v.fresh()?;
            let left = Expr::Const(p.n(0)?);
            Ok(effects(Effect::seq([
                Effect::PickUnseen {
                    player: OPPONENT,
                    count: Expr::Sub(Box::new(hand(OPPONENT)), Box::new(left)),
                    store: unseen,
                },
                move_to(unseen, Destination::Discard),
            ])))
        },
    },
    // 効果で減ったぶんも数える（公式 Q&A のマスキッパ）。
    Whole {
        key: "相手のバトルポケモンのにげるためのエネルギーがないなら、{n}ダメージ追加。",
        build: |p, _| {
            let free = at_most(Expr::RetreatCost(Target::Active(OPPONENT)), 0);
            Ok(bonus_when(&free, p.n(0)?))
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、のぞむなら、それぞれ自分の手札から基本エネルギーを{n}枚まで選び、\
              自分のポケモンに好きなようにつける。（相手から行う。）",
        build: |p, v| {
            Ok(effects(Effect::seq([
                attach_from_own_hand(OPPONENT, p.n(0)?, v)?,
                attach_from_own_hand(YOU, p.n(0)?, v)?,
            ])))
        },
    },
    Whole {
        key: "このワザを使うためのエネルギーより、{n}個多くエネルギーがついているなら、\
              相手のベンチポケモン{n}匹にも、{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let chosen = v.fresh()?;
            let more = Cond::EnergiesOverCost(small(p.n(0)?)?);
            let bench = PokemonGroup::Bench(OPPONENT);
            let choose = choose_pokemon(bench, PokemonFilter::Any, p.n(1)?, chosen);
            Ok(before_damage(Effect::when(more, choose))
                .and(also_damage(Target::Chosen(chosen), p.n(2)?)))
        },
    },
    Whole {
        key: "コインを{n}回投げる。オモテが出たなら、相手の手札を見て、\
              その中からカードをオモテの数ぶん選び、相手の山札にもどして切る。",
        build: |p, v| {
            let (coins, seen, chosen) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let heads = Selection::Exactly(Expr::Heads(coins));
            let put_back = Effect::seq([
                look_at_hand(seen),
                choose(hand_of(OPPONENT), CardFilter::Any, heads, chosen),
                shuffle_away(chosen),
            ]);
            let flips = Flips::Times(Expr::Const(p.n(0)?));
            Ok(effects(when_heads(flips, coins, put_back)))
        },
    },
    // 7 枚より少なければ、あるだけオモテにする。山札にもどすのは、ワザ「バグパニック」を持たないものも
    // ふくめたポケモン（公式 Q&A のヤクデ）。
    Whole {
        key: "自分の山札を下から{n}枚オモテにして、その中にある、ワザ「バグパニック」を持つポケモンの枚数×{n}ダメージ。\
              オモテにしたポケモンは山札にもどして切る。残りのカードはトラッシュする。",
        build: |p, v| {
            let (shown, others) = (v.fresh()?, v.fresh()?);
            let panic = skill_name_id("バグパニック").map(Skill::Attack);
            let panic = panic.ok_or(BuildError::Unsupported("知らないワザ"))?;
            let show = Effect::seq([
                Effect::LookAtDeckBottom {
                    player: YOU,
                    count: Expr::Const(p.n(0)?),
                    store: shown,
                },
                Effect::Reveal { cards: shown },
            ]);
            let rest = CardFilter::Not(Box::new(CardFilter::Pokemon));
            let count = Expr::CountOf(shown, CardFilter::WithSkill(panic));
            Ok(before_damage(show)
                .and(times_damage(count, p.n(1)?))
                .and(effects(Effect::seq([
                    discard_all(CardSource::Looked(shown), rest, others),
                    Effect::ShuffleDeck { player: YOU },
                ]))))
        },
    },
    Whole {
        key: "名前に「古びた」とつく自分のベンチポケモンの数×{n}ダメージ追加。",
        build: |p, _| {
            let count = Expr::PokemonMatching {
                from: PokemonGroup::Bench(YOU),
                filter: PokemonFilter::NameContains(name_part("古びた")?),
            };
            Ok(bonus_damage(mul(count, p.n(0)?)))
        },
    },
    Whole {
        key: "このポケモンに「{card_name}」がついていないなら、このワザは失敗。",
        build: |p, _| {
            let attached = at_least_one(Expr::CardsMatching {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::SameName(p.params.card(0)?),
            });
            let missing = Cond::Not(Box::new(attached));
            Ok(before_damage(Effect::when(missing, Effect::FailAttack)))
        },
    },
    Whole {
        key: "自分の手札を好きなだけ選び、トラッシュする。",
        build: |_, v| Ok(effects(discard_from_hand(YOU, Selection::AnyNumber, v)?)),
    },
    Whole {
        key: "次の相手の番の終わりに、このワザを受けたポケモンと、ついているすべてのカードを、トラッシュする。",
        build: |_, v| {
            let this = v.fresh()?;
            Ok(at_end_of_next_turn(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: this,
                },
                move_to(this, Destination::Discard),
            ])))
        },
    },
    Whole {
        key: "次の相手の番の終わりに、このワザを受けたポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            let counters = place(Target::This, Expr::Const(p.n(0)?));
            Ok(at_end_of_next_turn(counters))
        },
    },
    Whole {
        key: "特殊エネルギーがついている相手のポケモン1匹に、{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let special = traits(PokemonTraits {
                energy: Some(EnergyFilter::Special),
                ..PokemonTraits::default()
            });
            snipe(special, p.n(0)?, v)
        },
    },
    Whole {
        key: "自分のベンチポケモンに「{card_name}」がついているなら、{n}ダメージ追加。",
        build: |p, _| {
            let attached = at_least_one(Expr::CardsMatching {
                from: CardSource::Attached(Target::Bench(YOU)),
                filter: CardFilter::SameName(p.params.card(0)?),
            });
            Ok(bonus_when(&attached, p.n(0)?))
        },
    },
    Whole {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「+{n}」される。",
        build: |p, _| {
            Ok(effects(Effect::ApplyContinuous {
                target: Target::This,
                effect: ContinuousEffect::DamageTaken {
                    amount: p.params.signed(0)?,
                    when: DamageCondition::Always,
                },
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    Whole {
        key: "このポケモンにも、このポケモンにのっているダメカンの数×{n}ダメージ。",
        build: |p, _| {
            let amount = mul(Expr::DamageCounters(Target::This), p.n(0)?);
            Ok(also_damage_by(Target::This, amount))
        },
    },
    // プレイヤーが受ける効果なので、「ふしぎなアメ」と特性「にじいろDNA」での進化も止める（公式 Q&A の
    // ドータクン）。
    Whole {
        key: "次の相手の番、相手は手札からポケモンを出して進化させられない。",
        build: |_, _| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: OPPONENT,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotEvolveFromHand,
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
    // 3 匹以下なら、その全員を選び、もどすポケモンはいない（公式 Q&A のダーテング）。
    Whole {
        key: "相手のベンチポケモンを{n}匹選ぶ。その後、選んでいない相手のベンチポケモン全員と、\
              ついているすべてのカードを、相手の山札にもどして切る。",
        build: |p, v| {
            let (kept, others) = (v.fresh()?, v.fresh()?);
            let bench = PokemonGroup::Bench(OPPONENT);
            Ok(effects(Effect::seq([
                choose_pokemon(bench, PokemonFilter::Any, p.n(0)?, kept),
                Effect::CollectPokemon {
                    target: Target::Bench(OPPONENT),
                    store: others,
                },
                Effect::Exclude {
                    cards: kept,
                    from: others,
                },
                Effect::when(at_least_one(Expr::Count(others)), shuffle_away(others)),
            ])))
        },
    },
    Whole {
        key: "場にスタジアムが出ているなら、相手のベンチポケモン全員にも、それぞれ{n}ダメージを与え、\
              そのスタジアムをトラッシュする。［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let (bench, stadium) = (v.fresh()?, v.fresh()?);
            let in_play = at_least_one(all_cards(CardSource::Stadium));
            let collect = Effect::CollectPokemon {
                target: Target::Bench(OPPONENT),
                store: bench,
            };
            let discard = discard_all(CardSource::Stadium, CardFilter::Any, stadium);
            Ok(before_damage(Effect::when(in_play, collect))
                .and(also_damage(Target::Chosen(bench), p.n(0)?))
                .and(effects(discard)))
        },
    },
    Whole {
        key: "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。\
              その後、このポケモンについているエネルギーを{n}個選び、新しく出したポケモンにつけ替える。",
        build: |p, v| {
            let (new, energy) = (v.fresh()?, v.fresh()?);
            let to = Destination::Bench;
            let call = Effect::search_deck(CardFilter::BasicPokemon, exactly(1), to, new);
            let give = Effect::seq([
                choose(
                    CardSource::Attached(Target::This),
                    CardFilter::Any,
                    units(p.n(0)?),
                    energy,
                ),
                attach(energy, Target::Chosen(new)),
            ]);
            let benched = at_least_one(Expr::Count(new));
            Ok(effects(Effect::seq([call, Effect::when(benched, give)])))
        },
    },
    Whole {
        key: "このワザは、このポケモンが特殊状態なら、\
              このワザを使うためのエネルギーがこのポケモンについていなくても、使える。",
        build: |_, _| Ok(alternate_cost(Cond::InCondition(Target::This, None), [])),
    },
    Whole {
        key: "このワザは、このポケモンにダメカンがのっているなら、{type}エネルギー{n}個で使える。",
        build: |p, _| {
            let hurt = at_least_one(Expr::DamageCounters(Target::This));
            let energy = p.params.energy_type(0)?;
            let cost = std::iter::repeat_n(energy, p.n(0)?.into());
            Ok(alternate_cost(hurt, cost))
        },
    },
    Whole {
        key: "自分のベンチポケモンの数ぶんまで、自分の山札から好きなカードを選び、手札に加える。\
              そして山札を切る。",
        build: |_, v| {
            let bench = Expr::PokemonCount(Target::Bench(YOU));
            let most = Selection::UpTo(bench.clone());
            let to = Destination::Hand;
            let search = Effect::search_deck(CardFilter::Any, most, to, v.fresh()?);
            Ok(effects(Effect::when(at_least_one(bench), search)))
        },
    },
    Whole {
        key: "自分の手札から「基本{type}エネルギー」を{n}枚トラッシュする。\
              トラッシュできないなら、このワザは失敗。",
        build: |p, v| discard_basics_or_fail(p, p.n(0)?, v),
    },
    Whole {
        key: "自分の手札から「基本{type}エネルギー」を{n}枚トラッシュする。\
              {n}枚トラッシュできないなら、このワザは失敗。",
        build: discard_counted_or_fail,
    },
    Whole {
        key: "自分の手札から「基本{type}エネルギー」を{n}枚選び、トラッシュする。\
              {n}枚トラッシュできないなら、このワザは失敗。",
        build: discard_counted_or_fail,
    },
    // ダメージを受けないポケモンからもトラッシュする（公式 Q&A のカットロトム）。
    Whole {
        key: "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」を、\
              すべてトラッシュする。",
        build: |_, v| Ok(before_damage(strip(Target::Active(OPPONENT), v)?)),
    },
    Whole {
        key: "ダメージを与える前に、相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。\
              トラッシュした場合、相手のバトルポケモンを{condition}にする。",
        build: |p, v| {
            let active = Target::Active(OPPONENT);
            let tools = CardSource::Tools(active);
            let discard = discard_all(tools, CardFilter::Any, v.fresh()?);
            let condition = Effect::apply_condition(active, p.params.condition(0)?);
            Ok(before_damage(discard.and_then(condition)))
        },
    },
    Whole {
        key: "相手のバトル場の「ポケモンex」についているエネルギーを{n}個選び、トラッシュする。",
        build: |p, v| {
            let active = Target::Active(OPPONENT);
            let is_ex = Cond::Matches(active, PokemonFilter::WithTag(CardTag::Ex));
            let discard = Effect::discard_energy(active, units(p.n(0)?), v.fresh()?);
            Ok(effects(Effect::when(is_ex, discard)))
        },
    },
    Whole {
        key: "相手のベンチポケモン全員に、それぞれ残りHPが「{n}」になるように、ダメカンをのせる。",
        build: |p, v| {
            let (all, each) = (v.fresh()?, v.fresh()?);
            Ok(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Bench(OPPONENT),
                    store: all,
                },
                Effect::ForEachPokemon {
                    pokemon: all,
                    each,
                    body: Box::new(place_until(Target::Chosen(each), p.n(0)?)?),
                },
            ])))
        },
    },
    Whole {
        key: "次の相手の番、このポケモンがワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを{n}個のせる。",
        build: |p, _| Ok(strike_back(Expr::Const(p.n(0)?))),
    },
    Whole {
        key: "次の相手の番、このポケモンがワザのダメージを受けたとき、\
              受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。",
        build: |_, _| Ok(strike_back(Expr::CountersReceived)),
    },
    // 弱点・抵抗力と、ダメージを減らす効果を計算したあとのダメージで比べる（公式 Q&A のトランセル）。
    Whole {
        key: "次の相手の番、このポケモンは「{n}」以下のワザのダメージを受けない。",
        build: |p, _| {
            Ok(effects(Effect::ApplyContinuous {
                target: Target::This,
                effect: ContinuousEffect::NoAttackDamageOf {
                    size: DamageSize::AtMost(p.n(0)?),
                    when: DamageCondition::Always,
                },
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    Whole {
        key: "相手は相手自身の手札を{n}枚選び、山札にもどして切る。",
        build: |p, v| {
            let chosen = v.fresh()?;
            Ok(effects(Effect::seq([
                choose_by(
                    OPPONENT,
                    hand_of(OPPONENT),
                    CardFilter::Any,
                    exactly(p.n(0)?),
                    chosen,
                ),
                Effect::when(at_least_one(Expr::Count(chosen)), shuffle_away(chosen)),
            ])))
        },
    },
    // どちらもいるときだけ（公式 Q&A のメタグロス）。
    Whole {
        key: "自分のベンチに「{card_name}」「{card_name}」がいるなら、{n}ダメージ追加。",
        build: |p, _| Ok(bonus_when(&all_on_bench(p, 2)?, p.n(0)?)),
    },
    Whole {
        key: "自分のベンチに「{card_name}」「{card_name}」がいないなら、このワザは失敗。",
        build: |p, _| {
            let missing = Cond::Not(Box::new(all_on_bench(p, 2)?));
            Ok(before_damage(Effect::when(missing, Effect::FailAttack)))
        },
    },
    Whole {
        key: "このワザを使ったとき、自分のサイドの残り枚数が{n}枚なら、この対戦は自分の勝ちになる。",
        build: |p, _| {
            let left = Expr::PrizesRemaining(YOU);
            let last = Cond::Compare(left, Cmp::Eq, Expr::Const(p.n(0)?));
            Ok(effects(Effect::when(last, Effect::WinGame { player: YOU })))
        },
    },
    // つけたぶんも、ダメージに数える（公式 Q&A のサクラビス）。
    Whole {
        key: "このポケモンについている{type}エネルギーの数×{n}ダメージ。\
              のぞむなら、ダメージを与える前に、自分の手札から「基本{type}エネルギー」を好きなだけ選び、\
              このポケモンにつける。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let basics = CardFilter::BasicEnergyOf(p.params.energy_type(1)?);
            let add = Effect::seq([
                choose(hand_of(YOU), basics, Selection::AnyNumber, chosen),
                attach(chosen, Target::This),
            ]);
            let count = Expr::EnergiesOf(Target::This, p.params.energy_type(0)?);
            Ok(before_damage(add).and(times_damage(count, p.n(0)?)))
        },
    },
    Whole {
        key: "このポケモンに{type}エネルギーが{n}個以上ついているなら、{n}ダメージ追加。",
        build: |p, _| {
            let count = Expr::EnergiesOf(Target::This, p.params.energy_type(0)?);
            let enough = Cond::Compare(count, Cmp::Ge, Expr::Const(p.n(0)?));
            Ok(bonus_when(&enough, p.n(1)?))
        },
    },
    Whole {
        key: "このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、{n}ダメージ追加。",
        build: |p, _| {
            let own = Expr::Energies(Target::This);
            let theirs = Expr::Energies(Target::Active(OPPONENT));
            Ok(bonus_when(&Cond::Compare(own, Cmp::Eq, theirs), p.n(0)?))
        },
    },
    Whole {
        key: "自分の場のポケモンについている{type}エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつけ替える。",
        build: |p, v| rearrange_energies(CardFilter::EnergyOf(p.params.energy_type(0)?), v),
    },
    // 抵抗力が効果でなくなっていれば、追加しない（公式 Q&A のガントル）。
    Whole {
        key: "相手のバトルポケモンの抵抗力が{type}タイプなら、{n}ダメージ追加。",
        build: |p, _| {
            let energy = p.params.energy_type(0)?;
            let resists = Cond::Resists(Target::Active(OPPONENT), energy);
            Ok(bonus_when(&resists, p.n(0)?))
        },
    },
    Whole {
        key: "コインを1回投げオモテなら、相手のポケモンを1匹選び、そのポケモンと、\
              ついているすべてのカードを、相手の山札にもどして切る。",
        build: |_, v| {
            let (coin, chosen) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(OPPONENT);
            let put_back = Effect::seq([
                choose_pokemon(field, PokemonFilter::Any, 1, chosen),
                shuffle_away(chosen),
            ]);
            Ok(effects(when_heads(once(), coin, put_back)))
        },
    },
    Whole {
        key: "このポケモンについている{type}エネルギーを{n}個選び、手札にもどす。",
        build: |p, v| {
            let from = CardSource::Attached(Target::This);
            let energies = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let to = Destination::Hand;
            Ok(effects(move_chosen(from, energies, units(p.n(0)?), to, v)?))
        },
    },
    Whole {
        key: "コインを1回投げオモテなら、特殊状態の中から1つ選び、相手のバトルポケモンをその状態にする。",
        build: |_, v| {
            let options = [
                SpecialCondition::Poisoned,
                SpecialCondition::Burned,
                SpecialCondition::Asleep,
                SpecialCondition::Paralyzed,
                SpecialCondition::Confused,
            ];
            let active = Target::Active(OPPONENT);
            let options = options.map(|condition| Effect::apply_condition(active, condition));
            let choose = Effect::ChooseOne {
                chooser: YOU,
                options: options.to_vec(),
            };
            Ok(effects(when_heads(once(), v.fresh()?, choose)))
        },
    },
    Whole {
        key: "場に自分のスタジアムが出ているなら、{n}ダメージ追加。",
        build: |p, _| {
            let own = at_least_one(all_cards(CardSource::StadiumOf(YOU)));
            Ok(bonus_when(&own, p.n(0)?))
        },
    },
    Whole {
        key: "場に出ている相手のスタジアムをトラッシュする。\
              トラッシュした場合、次の相手の番、相手は手札からスタジアムを出せない。",
        build: |_, v| {
            let theirs = CardSource::StadiumOf(OPPONENT);
            let forbid = Effect::ApplyContinuousToPlayer {
                player: OPPONENT,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotPlay(TrainerKind::Stadium),
                duration: Duration::OpponentsNextTurn,
                per: None,
            };
            let discard = discard_all(theirs, CardFilter::Any, v.fresh()?);
            Ok(effects(discard.and_then(forbid)))
        },
    },
    Whole {
        key: "おたがいのベンチポケモン全員にも、それぞれ{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, _| {
            let amount = p.n(0)?;
            let theirs = also_damage(Target::Bench(OPPONENT), amount);
            Ok(theirs.and(also_damage(Target::Bench(YOU), amount)))
        },
    },
    // のぞめば、相手がマヒにならなくても、このポケモンはダメージを受ける。このポケモンがきぜつしても、マヒに
    // する（公式 Q&A のパーモット）。
    Whole {
        key: "のぞむなら、このポケモンにも{n}ダメージを与え、相手のバトルポケモンを{condition}にする。",
        build: |p, v| {
            let this = v.fresh()?;
            let wish = Effect::Optional {
                chooser: YOU,
                effect: Box::new(Effect::CollectPokemon {
                    target: Target::This,
                    store: this,
                }),
            };
            let active = Target::Active(OPPONENT);
            let condition = Effect::apply_condition(active, p.params.condition(0)?);
            let wished = at_least_one(Expr::Count(this));
            Ok(before_damage(wish)
                .and(also_damage(Target::Chosen(this), p.n(0)?))
                .and(effects(Effect::when(wished, condition))))
        },
    },
    Whole {
        key: "自分の場の、ダメカンがのっている名前に「ケンタロス」とつくポケモンの数×{n}ダメージ。",
        build: |p, _| {
            let count = Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: traits(PokemonTraits {
                    name_part: Some(name_part("ケンタロス")?),
                    damaged: true,
                    ..PokemonTraits::default()
                }),
            };
            Ok(times_damage(count, p.n(0)?))
        },
    },
    Whole {
        key: "このポケモンの残りHPが「{n}」以下なら、{n}ダメージ追加。",
        build: |p, _| {
            let left = p.n(0)?;
            if !left.is_multiple_of(10) {
                return Err(BuildError::Unsupported("残りHPが 10 の倍数でない"));
            }
            let low = at_most(Expr::RemainingCounters(Target::This), left / 10);
            Ok(bonus_when(&low, p.n(1)?))
        },
    },
    Whole {
        key: "コインを{n}回投げ、オモテの数ぶんまで、自分のトラッシュから基本エネルギーを選び、\
              ベンチポケモンに好きなようにつける。",
        build: |p, v| charge_bench_by_coins(p.n(0)?, CardFilter::BasicEnergy, v),
    },
    // 実際にとった枚数を数える（公式 Q&A のイイネイヌ）。
    Whole {
        key: "前の相手の番に、相手がとったサイドの枚数×{n}ダメージ追加。",
        build: |p, _| {
            let taken = Expr::PrizesTakenLastTurn(OPPONENT);
            Ok(bonus_damage(mul(taken, p.n(0)?)))
        },
    },
    // 相手の番にワザを使うのは、相手のポケモンだけ。
    Whole {
        key: "次の相手の番、ついているエネルギーが{n}個以下のポケモン全員は、ワザが使えない。\
              （新しく場に出したポケモンもふくむ。）",
        build: |p, _| {
            let few = EnergyFilter::AtMost(small(p.n(0)?)?);
            let theirs = FieldFilter::new(Whose::Own, Position::Any);
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: OPPONENT,
                recipients: Recipients::Field(theirs.with_energy(few)),
                effect: ContinuousEffect::Cannot(PokemonAction::Attack),
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
    Whole {
        key: "このポケモンにダメカンを{n}個までのせ、のせた数×{n}ダメージ。",
        build: |p, v| {
            let before = v.fresh()?;
            let counters = || Expr::DamageCounters(Target::This);
            let put = |count| place(Target::This, Expr::Const(count));
            let choose = Effect::ChooseOne {
                chooser: YOU,
                options: (0..=p.n(0)?).map(put).collect(),
            };
            let placed = Expr::Sub(Box::new(counters()), Box::new(Expr::Count(before)));
            Ok(before_damage(Effect::seq([
                Effect::SetNumber {
                    value: counters(),
                    store: before,
                },
                choose,
            ]))
            .and(times_damage(placed, p.n(1)?)))
        },
    },
    Whole {
        key: "次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけるたび、\
              そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            Ok(effects(Effect::Listen {
                target: Target::Active(OPPONENT),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                    effect: place(Target::This, Expr::Const(p.n(0)?)),
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    Whole {
        key: "相手の手札を見て、その中にある「グッズ」と「ポケモンのどうぐ」を、すべてトラッシュする。",
        build: |_, v| {
            let kinds = [TrainerKind::Item, TrainerKind::Tool].map(CardFilter::Trainer);
            let either = CardFilter::AnyOf(kinds.to_vec());
            Ok(effects(Effect::seq([
                look_at_hand(v.fresh()?),
                discard_all(hand_of(OPPONENT), either, v.fresh()?),
            ])))
        },
    },
    Whole {
        key: "相手は相手自身のベンチポケモンの数ぶんコインを投げる。\
              相手のバトルポケモンに、ウラの数×{n}ダメージ。このワザのダメージは弱点・抵抗力を計算しない。",
        build: |p, v| {
            let coins = v.fresh()?;
            let flip = Effect::FlipCoins {
                flips: Flips::Times(Expr::PokemonCount(Target::Bench(OPPONENT))),
                store: coins,
            };
            Ok(before_damage(flip)
                .and(times_damage(Expr::Tails(coins), p.n(0)?))
                .and(without_weakness()))
        },
    },
    Whole {
        key: "自分の手札から「基本{type}エネルギー」を{n}枚まで選び、自分のポケモンに好きなようにつける。",
        build: |p, v| {
            let basics = CardFilter::BasicEnergyOf(p.params.energy_type(0)?);
            let to = (PokemonGroup::Field(YOU), PokemonFilter::Any);
            let most = up_to(p.n(0)?);
            Ok(effects(attach_freely(hand_of(YOU), basics, most, to, v)?))
        },
    },
    // 効果を受けないポケモンがいても、ほかのポケモンにはのせる。
    Whole {
        key: "おたがいの特性を持つポケモン全員に、それぞれダメカンを{n}個のせる。",
        build: |p, v| {
            let all = v.fresh()?;
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::BothFields,
                    filter: traits(PokemonTraits {
                        with_ability: true,
                        ..PokemonTraits::default()
                    }),
                    store: all,
                },
                place(Target::Chosen(all), Expr::Const(p.n(0)?)),
            ])))
        },
    },
    Whole {
        key: "自分の場に、相手の場のポケモンと同じタイプのポケモンがいるなら、{n}ダメージ追加。",
        build: |p, _| {
            let same = PokemonFilter::SharesTypeWithField(OPPONENT);
            let same = Cond::has_pokemon(PokemonGroup::Field(YOU), same);
            Ok(bonus_when(&same, p.n(0)?))
        },
    },
    Whole {
        key: "自分の場にエネルギーが{n}個以上あるなら、{n}ダメージ追加。このワザのダメージは弱点を計算しない。",
        build: |p, _| {
            let count = Expr::Energies(Target::Field(YOU));
            let enough = Cond::Compare(count, Cmp::Ge, Expr::Const(p.n(0)?));
            let rule = damage_weakness(WeaknessRule::NoWeakness);
            Ok(bonus_when(&enough, p.n(1)?).and(rule))
        },
    },
    // --- 上の型と同じしくみで書ける、一覧の外のカード ---
    Whole {
        key: "相手のバトルポケモンが持っているワザを1つ選ぶ。\
              次の相手の番、このワザを受けたポケモンは、選ばれたワザが使えない。",
        build: |_, v| forbid_chosen_attack(v),
    },
    Whole {
        key: "相手の山札を上から{n}枚オモテにして、その中からたねポケモンを好きなだけ選び、\
              相手のベンチに出す。残りのカードは山札にもどして切る。",
        build: |p, v| {
            let room = at_least_one(Expr::BenchRoom(OPPONENT));
            let call = call_opponents_basics(p.n(0)?, v)?;
            Ok(effects(Effect::when(room, call)))
        },
    },
    Whole {
        key: "場に出ているスタジアムをトラッシュする。トラッシュできないなら、このワザは失敗。",
        build: |_, v| discard_or_fail(CardSource::Stadium, v),
    },
    Whole {
        key: "ダメージを与える前に、このポケモンについている「ポケモンのどうぐ」をトラッシュする。\
              トラッシュできないなら、このワザは失敗。",
        build: |_, v| discard_or_fail(CardSource::Tools(Target::This), v),
    },
    Whole {
        key: "自分の場の「{card_name}」全員にのっているダメカンの数×{n}ダメージ。",
        build: |p, v| counters_on_named(PokemonGroup::Field(YOU), p, v),
    },
    Whole {
        key: "自分の山札の残り枚数が{n}枚以下なら、{n}ダメージ追加。",
        build: |p, _| {
            let few = at_most(all_cards(own_deck()), p.n(0)?);
            Ok(bonus_when(&few, p.n(1)?))
        },
    },
    Whole {
        key: "コインを{n}回投げ、オモテの数ぶんまで、自分のトラッシュから「基本{type}エネルギー」を選び、\
              ベンチポケモンに好きなようにつける。",
        build: |p, v| {
            let basics = CardFilter::BasicEnergyOf(p.params.energy_type(0)?);
            charge_bench_by_coins(p.n(0)?, basics, v)
        },
    },
    Whole {
        key: "相手のポケモン全員についている特殊エネルギーを、すべてトラッシュする。",
        build: |_, v| {
            let attached = CardSource::Attached(Target::Field(OPPONENT));
            let special = special_energy();
            Ok(effects(discard_all(attached, special, v.fresh()?)))
        },
    },
    Whole {
        key: "相手の場のポケモンについている「ポケモンのどうぐ」を{n}枚まで選び、トラッシュする。",
        build: |p, v| {
            let tools = CardSource::Tools(Target::Field(OPPONENT));
            let to = Destination::Discard;
            let discard = move_chosen(tools, CardFilter::Any, up_to(p.n(0)?), to, v)?;
            Ok(effects(discard))
        },
    },
    Whole {
        key: "自分の場のポケモンについているエネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつけ替える。",
        build: |_, v| rearrange_energies(CardFilter::Any, v),
    },
    Whole {
        key: "相手のポケモン1匹に、そのポケモンの残りHPが「{n}」になるように、ダメカンをのせる。",
        build: |p, v| counters_until(PokemonGroup::Field(OPPONENT), 1, p.n(0)?, v),
    },
    Whole {
        key: "相手のポケモン{n}匹に、それぞれ残りHPが「{n}」になるように、ダメカンをのせる。",
        build: |p, v| counters_until(PokemonGroup::Field(OPPONENT), p.n(0)?, p.n(1)?, v),
    },
    Whole {
        key: "自分のベンチの「{card_name}」の数×{n}ダメージ追加。",
        build: |p, _| {
            let count = Expr::PokemonMatching {
                from: PokemonGroup::Bench(YOU),
                filter: PokemonFilter::SameName(p.params.card(0)?),
            };
            Ok(bonus_damage(mul(count, p.n(0)?)))
        },
    },
    Whole {
        key: "相手のバトルポケモンのにげるためのエネルギーが{n}個以上なら、{n}ダメージ追加。",
        build: |p, _| {
            let cost = Expr::RetreatCost(Target::Active(OPPONENT));
            let heavy = Cond::Compare(cost, Cmp::Ge, Expr::Const(p.n(0)?));
            Ok(bonus_when(&heavy, p.n(1)?))
        },
    },
    Whole {
        key: "このポケモンについているエネルギーの数が、相手のバトルポケモンについているエネルギーの数より\
              多いなら、{n}ダメージ追加。",
        build: |p, _| {
            let own = Expr::Energies(Target::This);
            let theirs = Expr::Energies(Target::Active(OPPONENT));
            Ok(bonus_when(&Cond::Compare(own, Cmp::Gt, theirs), p.n(0)?))
        },
    },
    Whole {
        key: "自分のベンチポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、\
              山札にもどして切る。",
        build: |_, v| {
            let chosen = v.fresh()?;
            let bench = PokemonGroup::Bench(YOU);
            Ok(effects(Effect::seq([
                choose_pokemon(bench, PokemonFilter::Any, 1, chosen),
                Effect::when(
                    at_least_one(Expr::Count(chosen)),
                    Effect::seq([
                        move_to(chosen, Destination::DeckTop),
                        Effect::ShuffleDeck { player: YOU },
                    ]),
                ),
            ])))
        },
    },
    Whole {
        key: "自分のポケモン全員についている{type}と{type}エネルギーの数×{n}ダメージ。",
        build: |p, _| {
            let (first, second) = (p.params.energy_type(0)?, p.params.energy_type(1)?);
            let energies = Expr::EnergiesOfEither(Target::Field(YOU), first, second);
            Ok(times_damage(energies, p.n(0)?))
        },
    },
    Whole {
        key: "次の相手の番、相手は手札からトレーナーズを出して使うたび、使う前にコインを1回投げる。\
              ウラなら、そのカードは使ったことにならず、トラッシュする。",
        build: |_, _| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: OPPONENT,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::TrainersNeedHeads,
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
];

fn once() -> Flips {
    Flips::Times(Expr::Const(1))
}

/// [`discard_basics_or_fail`] の、枚数を 2 回書く文。
fn discard_counted_or_fail(p: &Bound, v: &mut Vars) -> Result<AttackText, BuildError> {
    if p.n(0)? == p.n(1)? {
        discard_basics_or_fail(p, p.n(0)?, v)
    } else {
        Err(BuildError::Unsupported("トラッシュする枚数が違う"))
    }
}
