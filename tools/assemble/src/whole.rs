//! 効果文の全体の型：文に分けると意味が決まらない効果文の、全体と定義の対応
//! （docs/design-cards.md 10.3）。
//!
//! 文ごとに意味が決まる効果文は、ここではなく句の型（[`crate::phrase`]）に書く。全体の型は文に
//! 分ける前に照合し、文ごとの組み立てでも読める効果文はエラーにする。1 つの効果文の定義を
//! 1 か所だけにするため。

pub(crate) mod black_white;
pub(crate) mod bw_xy_rest;
pub(crate) mod decks;
pub(crate) mod evolving;
pub(crate) mod obsidian;
pub(crate) mod older;
pub(crate) mod pool_abilities;
pub(crate) mod pool_attacks;
pub(crate) mod pool_trainers;
pub(crate) mod prism_stadiums;
pub(crate) mod prizes;
pub(crate) mod promo;
pub(crate) mod reprints;
pub(crate) mod shown;
pub(crate) mod sun_moon;
pub(crate) mod sun_moon_borrowed;
pub(crate) mod sun_moon_last;
pub(crate) mod sun_moon_mechanisms;
pub(crate) mod sun_moon_outside;
pub(crate) mod sun_moon_passives;
pub(crate) mod sun_moon_rest;
pub(crate) mod sun_moon_singles;
pub(crate) mod sv;
pub(crate) mod sword_shield;
pub(crate) mod sword_shield_large;
pub(crate) mod sword_shield_records;
pub(crate) mod violet;
pub(crate) mod vstar;
pub(crate) mod xy;
pub(crate) mod xy_mechanisms;
pub(crate) mod xy_trainers;

use std::fmt;

use ptcg_cards::owner_id;
use ptcg_cards::parts::{
    AttackText, TrainerText, activated_when, also_damage_by, before_damage, bonus_damage, declared,
    effects, only_by_replacing, stadium_use, times_damage, unprinted,
};
use ptcg_engine::{
    Ability, AbilityLimit, AttackLender, AttackSource, CardFilter, CardSource, CardTag, CardZone,
    Cmp, Cond, ConditionImmunity, ContinuousEffect, DeckEnd, Declared, DeclaredWhen, Destination,
    Duration, Effect, EvolveTiming, Expr, FieldFilter, FieldState, Flips, Hp, Passive,
    PassiveCondition, PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup, PokemonTraits,
    Position, Recipients, Selection, Stage, SwitchReceiver, Target, TrainerKind, Trigger,
    TriggerWhen, UseEffect, Var, Whose,
};

use crate::assemble::{find, unsupported, use_of};
use crate::matcher::Matcher;
use crate::phrase::cards::{draw_by_coin, invite};
use crate::phrase::shuffled_if_attached;
use crate::phrase::{
    Bound, BuildError, Keyed, Vars, at_least_one, attach_chosen_among, choose_pokemon, discard_all,
    exactly, hand, hand_of, indicator, move_chosen, mul, own_deck, return_and_shuffle, units,
    up_to,
};
use crate::slot::{evolved, name_part};
use crate::{CardContext, PhraseUse, Rejection, Scope, Step};

/// 効果文の全体の型。`T` は、ワザなら [`AttackText`]、特性なら [`Ability`]、トレーナーズなら
/// [`TrainerText`]。
pub(crate) struct Whole<T> {
    /// 型。変数は句の型と同じ。
    pub(crate) key: &'static str,
    /// 型の値から定義を作る。
    pub(crate) build: fn(&Bound, &mut Vars) -> Result<T, BuildError>,
}

impl<T> fmt::Debug for Whole<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Whole").field("key", &self.key).finish()
    }
}

impl<T> Keyed for Whole<T> {
    fn key(&self) -> &'static str {
        self.key
    }
}

/// トラッシュの基本エネルギーをすべて見せ、枚数でダメージを決め、山札にもどす。「見せたエネルギー」は、ダメージを
/// 決めるために見せたカードを指す。トラッシュは誰にも見えるので、「見せ」る命令は要らない。もどすエネルギーが
/// 無ければ、山札も切らない（上級ガイド p.61）。
fn show_discarded_energies(p: &Bound, v: &mut Vars) -> Result<AttackText, BuildError> {
    let shown = v.fresh()?;
    let collect = Effect::CollectCards {
        from: CardSource::Zone {
            player: PlayerSpec::You,
            zone: CardZone::Discard,
        },
        filter: CardFilter::BasicEnergyOf(p.params.energy_type(0)?),
        store: shown,
    };
    let put_back = return_and_shuffle(PlayerSpec::You, shown);
    Ok(before_damage(collect)
        .and(times_damage(Expr::Count(shown), p.n(0)?))
        .and(effects(put_back)))
}

/// 自分の山札からエネルギーを選び、自分のポケモン 1 匹につけて、山札を切る。
fn attached_to_one(
    energy: CardFilter,
    selection: Selection,
    v: &mut Vars,
) -> Result<Effect, BuildError> {
    let (own, any) = (PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any);
    let attach = attach_chosen_among(own_deck(), energy, selection, own, any, v)?;
    Ok(shuffled_if_attached(attach))
}

/// ワザの効果文の全体の型。型ごとに、`ptcg-cards` に `#[effect_test]` のテストが要る。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    Whole {
        key: "相手は相手自身の場のポケモンが持っているワザを1つ選ぶ。選ばれたワザをこのワザとして使う。",
        build: |_, v| {
            let attack = v.fresh()?;
            let field = PokemonGroup::Field(PlayerSpec::Opponent);
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::Opponent,
                    from: AttackSource::Pokemon(field, PokemonFilter::Any),
                    optional: false,
                    store: attack,
                },
                Effect::UseAttack(attack),
            ])))
        },
    },
    // オモテにしたカードを山札にもどして切ってから、選んだワザの処理をする（公式 Q&A のロケット団の
    // ペルシアンex「こうまんしれい」）。
    Whole {
        key: "相手の山札を上から{n}枚オモテにする。\
              のぞむなら、その中にあるポケモンが持つワザを1つ選び、このワザとして使う。\
              オモテにしたカードは山札にもどして切る。",
        build: |p, v| {
            let (shown, attack) = (v.fresh()?, v.fresh()?);
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
                    count: Expr::Const(p.n(0)?),
                    store: shown,
                },
                Effect::Reveal { cards: shown },
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Cards(shown, CardFilter::Pokemon),
                    optional: true,
                    store: attack,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                },
                Effect::UseAttack(attack),
            ])))
        },
    },
    Whole {
        key: "自分の山札を上から1枚トラッシュし、\
              そのカードがポケモン（「ルールを持つポケモン」をのぞく）なら、\
              そのポケモンが持っているワザを1つ選び、このワザとして使う。",
        build: |_, v| {
            let (discarded, attack) = (v.fresh()?, v.fresh()?);
            let without_rule = CardFilter::Not(Box::new(CardFilter::WithTag(CardTag::RuleBox)));
            let from = AttackSource::Cards(discarded, CardFilter::Pokemon.and(without_rule));
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: Expr::Const(1),
                    store: discarded,
                },
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from,
                    optional: false,
                    store: attack,
                },
                Effect::UseAttack(attack),
            ])))
        },
    },
    Whole {
        key: "自分のトラッシュにある「基本{type}エネルギー」をすべて相手に見せ、その枚数×{n}ダメージ。\
              その後、見せたエネルギーを山札にもどして切る。",
        build: show_discarded_energies,
    },
    Whole {
        key: "自分のトラッシュにある「基本{type}エネルギー」をすべて相手に見せて、その枚数×{n}ダメージ。\
              その後、見せたエネルギーを山札にもどして切る。",
        build: show_discarded_energies,
    },
    // オモテにしたカードは、ダメージを決めたあとにトラッシュする。残りが無くても切る（公式 Q&A の
    // マサキの転送）。
    Whole {
        key: "自分の山札を上から{n}枚オモテにして、その中にある「未来」のカードの枚数×{n}ダメージ。\
              オモテにした「未来」のカードはトラッシュし、残りのカードは山札にもどして切る。",
        build: |p, v| {
            let (shown, future) = (v.fresh()?, v.fresh()?);
            let label = CardFilter::WithTag(CardTag::Future);
            let show = Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: Expr::Const(p.n(0)?),
                    store: shown,
                },
                Effect::Reveal { cards: shown },
            ]);
            let put_away = Effect::seq([
                discard_all(CardSource::Looked(shown), label.clone(), future),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]);
            Ok(before_damage(show)
                .and(times_damage(Expr::CountOf(shown, label), p.n(1)?))
                .and(effects(put_away)))
        },
    },
    // 選んだあとにコインを投げる。ベンチへのダメージの注記は、句の型と同じく部品を変えない。
    Whole {
        key: "相手のポケモンを1匹選び、自分の場の、名前に「ケンタロス」とつくポケモンの数ぶんコインを投げる。\
              選んだポケモンに、オモテの数×{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let (chosen, coins) = (v.fresh()?, v.fresh()?);
            let tauros = Expr::PokemonMatching {
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::NameContains(name_part("ケンタロス")?),
            };
            let first = Effect::seq([
                choose_pokemon(
                    PokemonGroup::Field(PlayerSpec::Opponent),
                    PokemonFilter::Any,
                    1,
                    chosen,
                ),
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(tauros),
                    store: coins,
                },
            ]);
            let amount = mul(Expr::Heads(coins), p.n(0)?);
            Ok(before_damage(first)
                .and(also_damage_by(Target::Chosen(chosen), amount))
                .and(unprinted()))
        },
    },
    // 足りなければ、1 枚もトラッシュせずに失敗する（公式 Q&A のカミツオロチ：5 枚だけトラッシュすることは
    // できない）。手札は相手に見えないので、足りても選ばないことができる（上級ガイド p.68〜69）。
    Whole {
        key: "自分の手札から「基本{type}エネルギー」を{n}枚トラッシュし、相手のバトルポケモンをきぜつさせる。\
              {n}枚トラッシュできないなら、このワザは失敗。",
        build: |p, v| {
            let (energy, count) = (p.params.energy_type(0)?, p.n(0)?);
            if count != p.n(1)? {
                return Err(BuildError::Unsupported("トラッシュする枚数が違う"));
            }
            let chosen = v.fresh()?;
            let hand = Expr::CardsMatching {
                from: hand_of(PlayerSpec::You),
                filter: CardFilter::BasicEnergyOf(energy),
            };
            let fewer = |count_of| Cond::Compare(count_of, Cmp::Lt, Expr::Const(count));
            let discard_and_knock_out = Effect::seq([
                Effect::MoveCards {
                    cards: chosen,
                    to: Destination::Discard,
                },
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                },
            ]);
            let choose = Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: hand_of(PlayerSpec::You),
                filter: CardFilter::BasicEnergyOf(energy),
                selection: exactly(count),
                store: chosen,
            };
            Ok(effects(Effect::seq([
                Effect::when(fewer(hand), Effect::FailAttack),
                choose,
                Effect::when(fewer(Expr::Count(chosen)), Effect::FailAttack),
                discard_and_knock_out,
            ])))
        },
    },
    // 「コインを3回投げる。」のコインで、ダメージの追加を決める。
    Whole {
        key: "コインを3回投げる。オモテが1回なら、{n}ダメージ追加。オモテが2回なら、{n}ダメージ追加。\
              すべてオモテなら、{n}ダメージ追加。",
        build: |p, v| {
            let coins = v.fresh()?;
            let when = |heads, index| {
                let heads = Cond::Compare(Expr::Heads(coins), Cmp::Eq, Expr::Const(heads));
                Ok::<_, BuildError>(mul(indicator(&heads), p.n(index)?))
            };
            let sum = |a, b| Expr::Add(Box::new(a), Box::new(b));
            let bonus = sum(sum(when(1, 0)?, when(2, 1)?), when(3, 2)?);
            Ok(before_damage(Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::Const(3)),
                store: coins,
            })
            .and(bonus_damage(bonus)))
        },
    },
    // ダメカンをのせられなければ、エネルギーはもどさない（公式 Q&A のヤバソチャex「せんじがえし」）。
    Whole {
        key: "自分のトラッシュにある「基本{type}エネルギー」をすべて相手に見せ、その枚数×{n}個ぶんのダメカンを、\
              相手のポケモン1匹にのせる。その後、見せたエネルギーを山札にもどして切る。",
        build: |p, v| {
            let (shown, target) = (v.fresh()?, v.fresh()?);
            let place = Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergyOf(p.params.energy_type(0)?),
                    store: shown,
                },
                choose_pokemon(
                    PokemonGroup::Field(PlayerSpec::Opponent),
                    PokemonFilter::Any,
                    1,
                    target,
                ),
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(target),
                    count: mul(Expr::Count(shown), p.n(0)?),
                },
            ]);
            let put_back = Effect::seq([
                Effect::MoveCards {
                    cards: shown,
                    to: Destination::DeckTop,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]);
            Ok(effects(place.and_then(put_back)))
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    // 進化でも、ベンチに出す効果でも場に出せない（公式 Q&A のイルカマンexとスリーパー、キングドラex）。
    Whole {
        key: "このカードは、「{card_name}」の特性「{card_name}」の効果によってしか場に出せない。",
        build: |_, _| Ok(only_by_replacing()),
    },
    // 「このカード」は、いちばん上のカードだけ。進化前のカードは残る（公式 Q&A のイルカマン「マイティチェンジ」）。
    Whole {
        key: "自分の番に、このポケモンがバトル場からベンチにもどったとき、1回使える。\
              自分の山札から「{card_name}」を1枚選び、このカードと入れ替える\
              （ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。\
              入れ替えたなら、このカードは山札にもどす。そして山札を切る。",
        build: |p, v| {
            let card = v.fresh()?;
            let effect = Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: own_deck(),
                    filter: CardFilter::SameName(p.params.card(0)?),
                    selection: exactly(1),
                    store: card,
                },
                Effect::ReplaceCard {
                    card,
                    pokemon: Target::This,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]);
            Ok(declared(Declared::new(DeclaredWhen::MovedToBench, effect)))
        },
    },
    // コインは、にげるときに相手が投げる。ウラでも、にげる権利は使う（公式 Q&A のヌメルゴン）。
    Whole {
        key: "このポケモンがいるかぎり、相手のバトルポケモンがにげるとき、相手はコインを1回投げる。\
              ウラなら、にげるためのエネルギーはトラッシュせず、入れ替えをしない。\
              この特性の効果は重ならない。",
        build: |_, _| {
            let active = FieldFilter::new(Whose::Opponent, Position::Active);
            let coin = Passive::new(
                Recipients::Field(active),
                ContinuousEffect::RetreatNeedsHeads,
            );
            Ok(Ability {
                passives: vec![coin.once()],
                ..Ability::default()
            })
        },
    },
    Whole {
        key: "自分の番に1回使える。コインを1回投げオモテなら、\
              {condition}・{condition}・{condition}の中から1つ選び、相手のバトルポケモンをその状態にする。",
        build: |p, v| {
            let coin = v.fresh()?;
            let inflict = |index| {
                let condition = p.params.condition(index)?;
                let target = Target::Active(PlayerSpec::Opponent);
                Ok::<_, BuildError>(Effect::apply_condition(target, condition))
            };
            let options = vec![inflict(0)?, inflict(1)?, inflict(2)?];
            let effect = Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(Expr::Const(1)),
                    store: coin,
                },
                Effect::when(
                    Cond::heads(coin),
                    Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options,
                    },
                ),
            ]);
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(effect),
            ))
        },
    },
    // コストを払ったあとに引けるときだけ使える。
    Whole {
        key: "自分の番に、このポケモンについている「基本{type}エネルギー」を{n}個トラッシュするなら、1回使える。\
              自分の手札が{n}枚になるように、山札を引く。",
        build: |p, v| {
            let energy = CardFilter::BasicEnergyOf(p.params.energy_type(0)?);
            let (cost, full) = (p.n(0)?, p.n(1)?);
            let attached = CardSource::Attached(Target::This);
            let condition = Cond::And(vec![
                Cond::Compare(
                    Expr::CardsMatching {
                        from: attached,
                        filter: energy.clone(),
                    },
                    Cmp::Ge,
                    Expr::Const(cost),
                ),
                Cond::Compare(hand(PlayerSpec::You), Cmp::Lt, Expr::Const(full)),
                at_least_one(Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Deck,
                }),
            ]);
            let discard = move_chosen(attached, energy, units(cost), Destination::Discard, v)?;
            let usage = UseEffect::new(Effect::seq([discard, draw_up_to(full)]));
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                usage.when(condition),
            ))
        },
    },
    // もどしたあとの手札で引けるときだけ使える（公式 Q&A のウェーニバル：手札が 6 枚以上なら使えず、山札が
    // 足りなくても使える）。
    Whole {
        key: "自分の番に、自分の手札を1枚山札の下にもどすなら、1回使える。\
              自分の手札が{n}枚になるように、山札を引く。",
        build: |p, v| {
            let full = p.n(0)?;
            let own_hand = || hand(PlayerSpec::You);
            let condition = Cond::And(vec![
                at_least_one(own_hand()),
                Cond::Compare(own_hand(), Cmp::Le, Expr::Const(full)),
            ]);
            let bottom = Destination::DeckBottom;
            let from = hand_of(PlayerSpec::You);
            let put = move_chosen(from, CardFilter::Any, exactly(1), bottom, v)?;
            let usage = UseEffect::new(Effect::seq([put, draw_up_to(full)]));
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                usage.when(condition),
            ))
        },
    },
    // （）の制限は、つける先の条件が持つ（公式 Q&A のサーナイトex：残りHP「20」には使えない）。
    Whole {
        key: "自分の番に何回でも使える。自分のトラッシュから「基本{type}エネルギー」を1枚選び、\
              自分の{type}ポケモンにつける。その後、つけたポケモンにダメカンを{n}個のせる。\
              （きぜつするポケモンに、この特性は使えない。）",
        build: |p, v| {
            let counters = p.n(0)?;
            let survives = PokemonFilter::AllOf(PokemonTraits {
                energy_type: Some(p.params.energy_type(1)?),
                remaining_hp: Some((Cmp::Gt, Hp(counters.saturating_mul(10)))),
                ..PokemonTraits::default()
            });
            let attach = attach_chosen_among(
                CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                CardFilter::BasicEnergyOf(p.params.energy_type(0)?),
                exactly(1),
                PokemonGroup::Field(PlayerSpec::You),
                survives,
                v,
            )?;
            let place = Effect::PlaceDamageCounters {
                target: v.chosen_pokemon()?,
                count: Expr::Const(counters),
            };
            let usage = UseEffect::new(attach.and_then(place));
            Ok(activated_when(AbilityLimit::Unlimited, usage))
        },
    },
    // 「見る。その中から」と、文が 2 つに分かれている。
    Whole {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を上から{n}枚見る。\
              その中からグッズを1枚選び、相手に見せて、手札に加える。残りのカードは山札にもどして切る。",
        build: |p, v| {
            let effect = Effect::look_and_take_revealed(
                DeckEnd::Top,
                Expr::Const(p.n(0)?),
                CardFilter::Trainer(TrainerKind::Item),
                exactly(1),
                Destination::Hand,
                v.fresh()?,
                v.fresh()?,
            );
            let usage = UseEffect::new(effect).when(Cond::IsActive(Target::This));
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
];

/// 自分の手札が `full` 枚になるように引く。
fn draw_up_to(full: u16) -> Effect {
    Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Sub(Box::new(Expr::Const(full)), Box::new(hand(PlayerSpec::You))),
    }
}

/// 使うカードを除いた自分の手札が、`count` 枚以上。
fn other_cards_in_hand(count: u16) -> Cond {
    Cond::Compare(hand(PlayerSpec::You), Cmp::Ge, Expr::Const(count))
}

/// 自分の手札を 2 枚トラッシュし、トラッシュにもとからあった `filter` のカードを手札に加える。
fn recover_other_than_cost(
    filter: CardFilter,
    selection: Selection,
    v: &mut Vars,
) -> Result<TrainerText, BuildError> {
    let discard = CardSource::Zone {
        player: PlayerSpec::You,
        zone: CardZone::Discard,
    };
    let (cost, chosen) = (v.fresh()?, v.fresh()?);
    let choose = |from, filter, selection, store| Effect::ChooseCards {
        chooser: PlayerSpec::You,
        from,
        filter,
        selection,
        store,
    };
    let others = filter.clone().and(CardFilter::NotChosen(cost));
    let effect = Effect::seq([
        choose(hand_of(PlayerSpec::You), CardFilter::Any, exactly(2), cost),
        Effect::MoveCards {
            cards: cost,
            to: Destination::Discard,
        },
        choose(discard, others, selection, chosen),
        Effect::MoveCards {
            cards: chosen,
            to: Destination::Hand,
        },
    ]);
    let in_discard = at_least_one(Expr::CardsMatching {
        from: discard,
        filter,
    });
    let condition = Cond::And(vec![other_cards_in_hand(2), in_discard]);
    Ok(UseEffect::new(effect).when(condition).into())
}

/// 自分のバトルポケモンをベンチポケモンと入れ替え、`then` を行う。`then` には、ベンチに入れ替えたポケモンの
/// 変数を渡す。
fn switch_out(
    v: &mut Vars,
    then: impl FnOnce(Var, &mut Vars) -> Result<Effect, BuildError>,
) -> Result<Effect, BuildError> {
    let (out, with) = (v.fresh()?, v.fresh()?);
    let then = then(out, v)?;
    Ok(Effect::seq([
        Effect::CollectPokemon {
            target: Target::Active(PlayerSpec::You),
            store: out,
        },
        Effect::switch_own_active(with).and_then(then),
    ]))
}

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // 自分の番にトラッシュできることは、どの化石でも同じなので、エンジンが持つ。
    Whole {
        key: "このカードは、HP{n}の{type}タイプのたねポケモンとして、場に出せる。\
              このカードは、特殊状態にならず、にげられない。\
              自分の番の中でなら、場に出ているこのカードをトラッシュできる。",
        build: |_, _| {
            let this = |effect| Passive::new(Recipients::This, effect);
            Ok(TrainerText::Fossil(vec![
                this(ContinuousEffect::NoCondition(ConditionImmunity::All)),
                this(ContinuousEffect::Cannot(PokemonAction::Retreat)),
            ]))
        },
    },
    Whole {
        key: "このカードをつけているポケモンは、このカードに書かれているワザを使える。\
              ［ワザを使うためのエネルギーは必要。］\
              ポケモンについているこのカードは、自分の番の終わりにトラッシュする。",
        build: |_, _| Ok(machine(PassiveCondition::Always, true)),
    },
    Whole {
        key: "このカードをつけているポケモンは、このカードに書かれているワザを使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |_, _| Ok(machine(PassiveCondition::Always, false)),
    },
    // ほかのポケモンにもつけられるが、ワザは使えない（公式 Q&A のコアメモリ）。
    Whole {
        key: "このカードをつけている「{card_name}」は、このカードに書かれているワザを使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |p, _| {
            let named = FieldFilter::new(Whose::Own, Position::Any).named(p.params.card(0)?);
            Ok(machine(PassiveCondition::Holder(named), false))
        },
    },
    // 1 枚目は、1 進化ポケモンを選んでから、進化させるたねポケモンを選ぶ（順番は公式の記述に無く、C++ 版に
    // 合わせる）。最初の番と、この番に場に出たポケモンは除き、1 進化ポケモンのカードがあるたねポケモンが
    // いなければ使えない（公式 Q&A の偉大な大樹、レッド&グリーンとイーブイGX）。2 枚目は、いま進化させたポケモンにのせるので、時期を問わない。
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分の場のたねポケモン1匹から進化する1進化ポケモンを、\
              自分の山札から1枚選び、そのポケモンにのせて進化させてよい。\
              進化したなら、続けて2進化ポケモンを1枚選び、進化させてよい。そして山札を切る。\
              （最初の自分の番や、出したばかりのたねポケモンは進化させられない。）",
        build: |_, v| {
            let (stage1, stage2, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let basics = v.fresh()?;
            let field = PokemonGroup::Field(PlayerSpec::You);
            let choose = |stage, base, timing, store| Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: own_deck(),
                filter: CardFilter::PokemonOfStage(stage)
                    .and(CardFilter::EvolvesFrom(base, timing)),
                selection: exactly(1),
                store,
            };
            let again = Effect::seq([
                choose(
                    Stage::Stage2,
                    Target::Chosen(pokemon),
                    EvolveTiming::AnyTime,
                    stage2,
                ),
                Effect::Evolve {
                    card: stage2,
                    pokemon,
                },
            ]);
            let first = Effect::Evolve {
                card: stage1,
                pokemon,
            };
            // 1 進化ポケモンに進化できる復元ポケモンは、たねポケモンではないので除く（公式 Q&A のアーケンと
            // スカイアローブリッジ）。
            let evolve = Effect::seq([
                Effect::CollectPokemonMatching {
                    from: field,
                    filter: PokemonFilter::BasicEvolvableIntoStage1,
                    store: basics,
                },
                choose(
                    Stage::Stage1,
                    Target::Chosen(basics),
                    EvolveTiming::ByRule,
                    stage1,
                ),
                choose_pokemon(
                    field,
                    PokemonFilter::EvolvesInto(stage1, EvolveTiming::ByRule),
                    1,
                    pokemon,
                ),
                first.and_then(again),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]);
            let possible = Cond::has_pokemon(field, PokemonFilter::BasicEvolvableIntoStage1);
            Ok(stadium_use(UseEffect::new(evolve).when(possible)))
        },
    },
    // 「入れ替えてよい」は、バトル場にこのタイプのポケモンがいることも使える条件にする。
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分のバトル場の{type}ポケモンを、\
              ベンチの{type}ポケモンと入れ替えてよい。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let switch = Effect::seq([
                choose_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::OfType(p.params.energy_type(1)?),
                    1,
                    chosen,
                ),
                Effect::Switch {
                    player: PlayerSpec::You,
                    with: chosen,
                    receiver: SwitchReceiver::Active,
                },
            ]);
            let active = PokemonFilter::OfType(p.params.energy_type(0)?);
            Ok(stadium_use(UseEffect::new(switch).when(Cond::has_pokemon(
                PokemonGroup::Active(PlayerSpec::You),
                active,
            ))))
        },
    },
    // 「つけてよい」は、エネルギーを 1 枚も選ばないことで、つけないことを選べる。「バトル場にいるなら」は、
    // 番の終わりに効果を行うときに確かめる。
    Whole {
        key: "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、\
              自分のトラッシュから基本エネルギーを1枚選び、そのポケモンにつけてよい。",
        build: |_, v| {
            let energy = v.fresh()?;
            let attach = Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::Between(Expr::Const(0), Expr::Const(1)),
                    store: energy,
                },
                Effect::AttachEnergy {
                    cards: energy,
                    to: Target::This,
                },
            ]);
            Ok(TrainerText::from(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Own),
                effect: Effect::when(Cond::IsActive(Target::This), attach),
            }))
        },
    },
    // 「2匹まで」は 1 匹以上（上級ガイド p.41）なので、1 匹目は必ず選び、2 匹目は選ばなくてもよい。
    // トラッシュに基本エネルギーが無ければ使えず、山札が無くても使える（公式 Q&A）。
    Whole {
        key: "自分の「古代」のポケモンを2匹まで選び、トラッシュから基本エネルギーを1枚ずつつける。\
              その後、自分の山札を{n}枚引く。",
        build: |p, v| {
            let ancient = CardTag::Ancient;
            let (first, second) = (v.fresh()?, v.fresh()?);
            let attach = attach_one_from_discard;
            let others = PokemonFilter::OtherWithTag(first, ancient);
            let discard = CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Discard,
            };
            let energy_left = at_least_one(Expr::CardsMatching {
                from: discard,
                filter: CardFilter::BasicEnergy,
            });
            let field = PokemonGroup::Field(PlayerSpec::You);
            let another = Effect::when(
                energy_left,
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: field,
                        filter: others,
                        selection: up_to(1),
                        store: second,
                    },
                    Effect::when(
                        at_least_one(Expr::Count(second)),
                        attach(v.fresh()?, second),
                    ),
                ]),
            );
            let draw = Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(p.n(0)?),
            };
            let both = Effect::seq([
                choose_pokemon(field, PokemonFilter::WithTag(ancient), 1, first),
                attach(v.fresh()?, first),
                another,
            ]);
            Ok(both.and_then(draw).into())
        },
    },
    // ベンチにポケモンがいなければ、上の効果は選べない（公式 Q&A のスグリ）。
    Whole {
        key: "このカードは、2つの効果から1つを選んで使う。\
              ◆自分のバトルポケモンをベンチポケモンと入れ替える。\
              ◆この番、自分のポケモンが使うワザの、相手のバトル場の「ポケモンex・V」へのダメージは「+{n}」される。",
        build: |p, v| {
            let switch = Effect::switch_own_active(v.fresh()?);
            let more = Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                effect: ContinuousEffect::DamageToOpponentsActiveWithTag {
                    amount: p.params.signed(0)?,
                    tag: CardTag::ExOrV,
                },
                duration: Duration::ThisTurn,
                per: None,
            };
            let benched = Expr::PokemonCount(Target::Bench(PlayerSpec::You));
            Ok(either(at_least_one(benched), switch, more).into())
        },
    },
    // 上は、この番に手札がほかに無ければ選べず、1 枚以上をトラッシュする。下は、相手のベンチに
    // 「ポケモンV」がいなければ選べない（公式 Q&A のセレナ）。
    Whole {
        key: "このカードは、2つの効果から1つを選んで使う。\
              ◆自分の手札を3枚まで選び、トラッシュする。（必ず1枚は選ぶ。）\
              その後、自分の手札が{n}枚になるように、山札を引く。\
              ◆相手のベンチの「ポケモンV」を1匹選び、バトルポケモンと入れ替える。",
        build: |p, v| {
            let hand = CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            };
            let mut discard =
                |selection| move_chosen(hand, CardFilter::Any, selection, Destination::Discard, v);
            let refresh =
                Effect::seq([discard(exactly(1))?, discard(up_to(2))?]).and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Sub(
                        Box::new(Expr::Const(p.n(0)?)),
                        Box::new(crate::phrase::hand(PlayerSpec::You)),
                    ),
                });
            let with = v.fresh()?;
            let bench = PokemonGroup::Bench(PlayerSpec::Opponent);
            let is_v = PokemonFilter::WithTag(CardTag::V);
            let gust = Effect::seq([
                choose_pokemon(bench, is_v, 1, with),
                Effect::Switch {
                    player: PlayerSpec::Opponent,
                    with,
                    receiver: SwitchReceiver::Benched,
                },
            ]);
            let can_refresh = at_least_one(crate::phrase::hand(PlayerSpec::You));
            let only_refresh = refresh.clone();
            Ok(Effect::If {
                cond: Cond::has_pokemon(bench, is_v),
                then: Box::new(either(can_refresh, refresh, gust)),
                otherwise: Some(Box::new(only_refresh)),
            }
            .into())
        },
    },
    // 「回復するHPは「100」になる」は、前の文の量を変える。
    Whole {
        key: "自分のバトルポケモンのHPを「{n}」回復する。\
              そのポケモンが「ペパーのポケモン」なら、回復するHPは「{n}」になる。",
        build: |p, _| {
            let arven = owner_id("ペパー").map(CardTag::OwnedBy);
            let arven = arven.ok_or(BuildError::Unsupported("一覧に無い持ち主"))?;
            let heal = |amount| Effect::Heal {
                target: Target::Active(PlayerSpec::You),
                amount: Expr::Const(amount),
            };
            Ok(Effect::If {
                cond: Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::You),
                    PokemonFilter::WithTag(arven),
                ),
                then: Box::new(heal(p.n(1)?)),
                otherwise: Some(Box::new(heal(p.n(0)?))),
            }
            .into())
        },
    },
    Whole {
        key: "コインを1回投げる。オモテなら進化ポケモンの「ロケット団のポケモン」、\
              ウラならたねポケモンの「ロケット団のポケモン」を自分の山札から1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_, v| {
            let rocket = owner_id("ロケット団").map(CardTag::OwnedBy);
            let rocket = rocket.ok_or(BuildError::Unsupported("一覧に無い持ち主"))?;
            let (coin, card) = (v.fresh()?, v.fresh()?);
            let search = |kind: CardFilter| {
                let filter = kind.and(CardFilter::PokemonWithTag(rocket));
                Box::new(Effect::search_deck_revealed(
                    filter,
                    exactly(1),
                    Destination::Hand,
                    card,
                ))
            };
            Ok(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(Expr::Const(1)),
                    store: coin,
                },
                Effect::If {
                    cond: Cond::heads(coin),
                    then: search(evolved()),
                    otherwise: Some(search(CardFilter::BasicPokemon)),
                },
            ])
            .into())
        },
    },
    // コストでトラッシュしたエネルギーは選べない（公式 Q&A のスーパー
    // エネルギー回収：はじめに基本エネルギーが無ければ使えない）。
    Whole {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              自分のトラッシュから基本エネルギーを{n}枚まで選び、相手に見せて、手札に加える。\
              （このカードの効果でトラッシュしたエネルギーは選べない。）",
        build: |p, v| recover_other_than_cost(CardFilter::BasicEnergy, up_to(p.n(0)?), v),
    },
    // コストでトラッシュしたカードは選べない（公式 Q&A のダウジングマシン）。
    Whole {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              自分のトラッシュからトレーナーズを1枚選び、相手に見せてから、手札に加える。",
        build: |_, v| recover_other_than_cost(CardFilter::AnyTrainer, exactly(1), v),
    },
    // 「（このカードをのぞく）」：使っているカードは、まだトラッシュに無い。
    Whole {
        key: "自分の山札からポケモン（「ルールを持つポケモン」をのぞく）を1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。手札に加えられるポケモンの枚数は、\
              自分のトラッシュにある「{card_name}」（このカードをのぞく）の枚数ぶん多くなる。",
        build: |p, v| {
            let same = Expr::CardsMatching {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::SameName(p.params.card(0)?),
            };
            let count = Expr::Add(Box::new(Expr::Const(1)), Box::new(same));
            let no_rule = CardFilter::PokemonWithTag(CardTag::RuleBox);
            Ok(Effect::search_deck_revealed(
                CardFilter::Pokemon.except(no_rule),
                Selection::Exactly(count),
                Destination::Hand,
                v.fresh()?,
            )
            .into())
        },
    },
    // ポケモンを選んだ順に、1 匹ずつエネルギーを選んでつける。どくになるのは、つけたときだけ。
    Whole {
        key: "自分の{type}ポケモンを{n}匹まで選び、自分の山札から「基本{type}エネルギー」を1枚ずつつける。\
              そして山札を切る。バトルポケモンにつけた場合、そのポケモンを{condition}にする。",
        build: |p, v| {
            let (pokemon, each, energy) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let on_each = Target::Chosen(each);
            let field = PokemonGroup::Field(PlayerSpec::You);
            let among = PokemonFilter::OfType(p.params.energy_type(0)?);
            let attach = Effect::AttachEnergy {
                cards: energy,
                to: on_each,
            };
            let inflict = Effect::when(
                Cond::IsActive(on_each),
                Effect::apply_condition(on_each, p.params.condition(0)?),
            );
            let effect = Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: field,
                    filter: among,
                    selection: up_to(p.n(0)?),
                    store: pokemon,
                },
                Effect::ForEachPokemon {
                    pokemon,
                    each,
                    body: Box::new(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: own_deck(),
                            filter: CardFilter::BasicEnergyOf(p.params.energy_type(1)?),
                            selection: exactly(1),
                            store: energy,
                        },
                        attach.and_then(inflict),
                    ])),
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]);
            Ok(Effect::when(Cond::has_pokemon(field, among), effect).into())
        },
    },
    Whole {
        key: "自分の手札を1枚選び、山札の下にもどす。その後、自分の手札が{n}枚になるように、山札を引く。\
              （自分の手札がこのカード1枚だけなら、このカードは使えない。）",
        build: |p, v| {
            let bottom = Destination::DeckBottom;
            let hand = hand_of(PlayerSpec::You);
            let put = move_chosen(hand, CardFilter::Any, exactly(1), bottom, v)?;
            let usage = UseEffect::new(put.and_then(draw_up_to(p.n(0)?)));
            Ok(usage.when(other_cards_in_hand(1)).into())
        },
    },
    // 選んだ順に山札の下に置く。
    Whole {
        key: "自分の手札を2枚選び、好きな順番に入れ替えて、山札の下にもどす。その後、山札を{n}枚引く。\
              （自分の手札を2枚もどせないなら、このカードは使えない。）",
        build: |p, v| {
            let bottom = Destination::DeckBottom;
            let hand = hand_of(PlayerSpec::You);
            let put = move_chosen(hand, CardFilter::Any, exactly(2), bottom, v)?;
            let draw = Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(p.n(0)?),
            };
            let usage = UseEffect::new(put.and_then(draw));
            Ok(usage.when(other_cards_in_hand(2)).into())
        },
    },
    Whole {
        key: "コインを1回投げる。オモテなら{n}枚、ウラなら{n}枚、自分の山札を引く。",
        build: |p, v| Ok(draw_by_coin(PlayerSpec::You, [p.n(0)?, p.n(1)?], v)?.into()),
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、自分はコインを1回投げ、\
              オモテなら自分は{n}枚、相手は{n}枚、山札を引く。ウラなら自分は{n}枚、相手は{n}枚、山札を引く。",
        build: |p, v| {
            let coin = v.fresh()?;
            let both = [PlayerSpec::You, PlayerSpec::Opponent];
            let back = both.map(|player| Effect::ShuffleHandIntoDeck { player });
            let draw = |own, opponents| {
                let counts = [p.n(own)?, p.n(opponents)?];
                let draws = both
                    .into_iter()
                    .zip(counts)
                    .map(|(player, count)| Effect::Draw {
                        player,
                        count: Expr::Const(count),
                    });
                Ok::<_, BuildError>(Box::new(Effect::seq(draws)))
            };
            let draws = Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(Expr::Const(1)),
                    store: coin,
                },
                Effect::If {
                    cond: Cond::heads(coin),
                    then: draw(0, 1)?,
                    otherwise: Some(draw(2, 3)?),
                },
            ]);
            Ok(Effect::seq(back).and_then(draws).into())
        },
    },
    // 新しく出たポケモンは、前からベンチにいたポケモンとは別のポケモン。
    Whole {
        key: "相手の手札を見て、その中からたねポケモンを1枚選び、相手のベンチに出す。\
              その後、そのポケモンをバトルポケモンと入れ替える。",
        build: |_, v| {
            let (before, card, with) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let bench = PokemonGroup::Bench(PlayerSpec::Opponent);
            let switch = Effect::seq([
                Effect::CollectPokemonMatching {
                    from: bench,
                    filter: PokemonFilter::Other(before),
                    store: with,
                },
                Effect::Switch {
                    player: PlayerSpec::Opponent,
                    with,
                    receiver: SwitchReceiver::Benched,
                },
            ]);
            let invite = invite(CardFilter::BasicPokemon, exactly(1), card);
            Ok(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Bench(PlayerSpec::Opponent),
                    store: before,
                },
                invite.and_then(switch),
            ])
            .into())
        },
    },
    // --- 入れ替えて、ベンチに入れ替えたポケモンに続きを行う ---
    Whole {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。\
              「ポケモンex」をベンチに入れ替えた場合、そのポケモンのHPを「{n}」回復する。",
        build: |p, v| {
            let amount = Expr::Const(p.n(0)?);
            let healed = switch_out(v, |out, _| {
                Ok(Effect::Heal {
                    target: Target::Chosen(out),
                    amount,
                })
            })?;
            let is_ex = Cond::has_pokemon(
                PokemonGroup::Active(PlayerSpec::You),
                PokemonFilter::WithTag(CardTag::Ex),
            );
            Ok(Effect::If {
                cond: is_ex,
                then: Box::new(healed),
                otherwise: Some(Box::new(Effect::switch_own_active(v.fresh()?))),
            }
            .into())
        },
    },
    // エネルギーがついていなくても使え、ついていれば必ずつけ替える（公式 Q&A のヒガナの信頼）。
    Whole {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンについている\
              エネルギーを1個選び、新しいバトルポケモンにつけ替える。",
        build: |_, v| Ok(switch_out(v, |out, v| move_to_new_active(out, units(1), v))?.into()),
    },
    Whole {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンについている\
              エネルギーを好きなだけ選び、新しいバトルポケモンにつけ替える。",
        build: |_, v| {
            let any = Selection::AnyNumber;
            Ok(switch_out(v, |out, v| move_to_new_active(out, any, v))?.into())
        },
    },
    // バトル場のたねポケモンだけ。ダメカンがのっていなくても使える（公式 Q&A のいれかえカート）。
    Whole {
        key: "自分のバトル場のたねポケモンをベンチポケモンと入れ替える。\
              その後、ベンチに入れ替えたポケモンのHPを「{n}」回復する。",
        build: |p, v| {
            let amount = Expr::Const(p.n(0)?);
            let switch = switch_out(v, |out, _| {
                Ok(Effect::Heal {
                    target: Target::Chosen(out),
                    amount,
                })
            })?;
            let is_basic = Cond::has_pokemon(
                PokemonGroup::Active(PlayerSpec::You),
                PokemonFilter::OfStage(Stage::Basic),
            );
            Ok(Effect::when(is_basic, switch).into())
        },
    },
    // 「そのポケモン」はどうぐをつけているポケモンで、残りHPの条件は 2 つ目の文だけにかかる。
    Whole {
        key: "このカードをつけているポケモンは、にげるためのエネルギーが1個ぶん少なくなる。\
              そのポケモンの残りHPが「{n}」以下なら、にげるためのエネルギーは、すべてなくなる。",
        build: |p, _| {
            let weak = FieldFilter::new(Whose::Own, Position::Any)
                .in_state(FieldState::RemainingHpAtMost(Hp(p.n(0)?)));
            Ok(TrainerText::Passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::RetreatCost(-1)),
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost)
                    .only_while(PassiveCondition::Holder(weak)),
            ]))
        },
    },
];

/// 書かれているワザを使えるようにするどうぐ。
fn machine(condition: PassiveCondition, discarded_at_end_of_turn: bool) -> TrainerText {
    let lends = ContinuousEffect::UseAttacksOf(AttackLender::ThisTool);
    TrainerText::Machine {
        passives: vec![Passive::new(Recipients::This, lends).only_while(condition)],
        discarded_at_end_of_turn,
    }
}

/// ベンチに入れ替えたポケモン `out` についているエネルギーを、新しいバトルポケモンにつけ替える。
fn move_to_new_active(out: Var, selection: Selection, v: &mut Vars) -> Result<Effect, BuildError> {
    let energy = v.fresh()?;
    Ok(Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Attached(Target::Chosen(out)),
            filter: CardFilter::Any,
            selection,
            store: energy,
        },
        Effect::AttachEnergy {
            cards: energy,
            to: Target::Active(PlayerSpec::You),
        },
    ]))
}

/// 自分のトラッシュから基本エネルギーを 1 枚選び、`to` に入れたポケモンにつける。
fn attach_one_from_discard(energy: Var, to: Var) -> Effect {
    Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Discard,
            },
            filter: CardFilter::BasicEnergy,
            selection: exactly(1),
            store: energy,
        },
        Effect::AttachEnergy {
            cards: energy,
            to: Target::Chosen(to),
        },
    ])
}

/// 2 つの効果から 1 つを選ぶ。`first` を選べるのは `can_choose_first` のときだけ。
fn either(can_choose_first: Cond, first: Effect, second: Effect) -> Effect {
    Effect::If {
        cond: can_choose_first,
        then: Box::new(Effect::ChooseOne {
            chooser: PlayerSpec::You,
            options: vec![first, second.clone()],
        }),
        otherwise: Some(Box::new(second)),
    }
}

/// 正規化した効果文 `text` を、全体の型の表 `table` か、文ごとの組み立て `by_sentence` で読む。
/// `make` は、全体の型の読み方と定義から結果を作る。
///
/// # Errors
///
/// 両方で読めるときと、どちらでも読めないとき。
pub(crate) fn read<T: 'static, A>(
    table: &Matcher<Whole<T>>,
    text: &str,
    card: CardContext<'_>,
    make: impl FnOnce(Step, T) -> A,
    by_sentence: impl FnOnce() -> Result<A, Rejection>,
) -> Result<A, Rejection> {
    let Some(matched) = find(table, text, text, card)? else {
        return by_sentence();
    };
    let key = matched.phrase.key;
    match by_sentence() {
        Ok(_) => {
            return Err(Rejection::DefinedTwice {
                text: text.to_owned(),
                whole: key,
            });
        }
        // 文の定義が重なっていることを、全体の型で隠さない
        Err(rejection) if rejection.is_double_definition() => return Err(rejection),
        Err(_) => {}
    }
    let made = (matched.phrase.build)(&matched.bound, &mut Vars::default())
        .map_err(|error| unsupported(text, &error))?;
    let step = Step {
        text: text.to_owned(),
        rules: Vec::new(),
        phrase: Some(PhraseUse {
            scope: Scope::Whole,
            ..use_of(key, &matched)
        }),
    };
    Ok(make(step, made))
}

#[cfg(test)]
mod tests {
    use ptcg_engine::Var;

    use super::*;
    use crate::Assembler;

    const TABLE: &[Whole<AttackText>] = &[
        Whole {
            key: "知らない文を{n}回。見せたカードを切る。",
            build: |p, v| Ok(times_damage(Expr::Count(v.fresh()?), p.n(0)?)),
        },
        Whole {
            key: "自分の山札を{n}枚引く。",
            build: |_, _| Ok(AttackText::default()),
        },
        Whole {
            key: "二重の文{n}。",
            build: |_, _| Ok(AttackText::default()),
        },
        Whole {
            key: "二重の文1。",
            build: |_, _| Ok(AttackText::default()),
        },
    ];

    fn read(text: &str) -> Result<crate::Assembly, Rejection> {
        let mut assembler = Assembler::new().unwrap();
        assembler.whole_attacks = Matcher::new(TABLE).unwrap();
        let context = CardContext {
            card_of: &|_| None,
            attacks: &[],
        };
        assembler.attack(text, context)
    }

    #[test]
    fn a_whole_text_is_read_before_it_is_split() {
        let assembly = read("知らない文を 3回。見せたカードを切る。").unwrap();
        assert_eq!(*assembly.parts(), times_damage(Expr::Count(Var(0)), 3));
        let [step] = assembly.steps.as_slice() else {
            panic!("{:?}", assembly.steps);
        };
        assert_eq!(step.text, "知らない文を3回。見せたカードを切る。");
        assert_eq!(
            step.describe(),
            "全体 知らない文を{n}回。見せたカードを切る。（値 3）"
        );
        // 効果文の一部だけには当てはめない
        assert!(read("知らない文を3回。").is_err());
    }

    #[test]
    fn a_text_read_both_ways_is_an_error() {
        let text = "自分の山札を2枚引く。";
        assert_eq!(
            read(text),
            Err(Rejection::DefinedTwice {
                text: text.to_owned(),
                whole: "自分の山札を{n}枚引く。",
            })
        );
        assert!(read("二重の文2。").is_ok());
        assert!(matches!(
            read("二重の文1。"),
            Err(error @ Rejection::Ambiguous { .. }) if error.is_double_definition()
        ));
    }
}
