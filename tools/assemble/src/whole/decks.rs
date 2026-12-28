//! 実際のデッキで使われるカードの、効果文の全体の型（[`super`]）。どれも、使うカードが 1 種類か数種類で、文ごとに
//! 分けると意味が決まらないか、1 回しか使わない言い回し。

use ptcg_cards::parts::{
    AttackText, TrainerText, active_in_setup, also_damage, also_damage_by, become_damage,
    before_damage, bonus_damage, declared, effects, passives, stadium_use, times_damage,
    triggered_once, unprinted,
};
use ptcg_cards::skill_name_id;
use ptcg_engine::{
    Ability, AttackSource, AttackerKind, CardFilter, CardSource, CardTag, CardZone, Cmp, Cond,
    ContinuousEffect, DamageCondition, DamageSpec, Declared, DeclaredWhen, Destination, Duration,
    Effect, Expr, FieldFilter, Flips, KnockOutCondition, Passive, PassiveCondition, PlayerSpec,
    PokemonFilter, PokemonGroup, PokemonTraits, Position, PrizeChange, Recipients, Selection,
    Skill, SwitchReceiver, TagFilter, Target, TrainerKind, Trigger, TriggerPokemon, TriggerWhen,
    UseEffect, WeaknessRule, Whose,
};

use super::{Whole, draw_up_to};
use crate::phrase::fossils::devolve_all;
use crate::phrase::{
    BuildError, Vars, all_cards, at_least_one, at_most, choose_pokemon, discard_all, exactly, hand,
    hand_of, indicator, look_at_hand, move_chosen, mul, own_deck, units, up_to,
};
use crate::slot::{any_energy, name_part};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

pub(super) fn small(n: u16) -> Result<u8, BuildError> {
    u8::try_from(n).map_err(|_| BuildError::Unsupported("数が大きすぎる"))
}

pub(super) fn draw(count: u16) -> Effect {
    Effect::Draw {
        player: YOU,
        count: Expr::Const(count),
    }
}

pub(super) fn place(target: Target, count: Expr) -> Effect {
    Effect::PlaceDamageCounters { target, count }
}

pub(super) fn both_fields(filter: FieldFilter, effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::Field(filter), effect)
}

pub(super) fn all(position: Position) -> FieldFilter {
    FieldFilter::new(Whose::Both, position)
}

/// 同じ山札から選び、相手に見せて手札に加える。
pub(super) fn search(
    filter: CardFilter,
    selection: Selection,
    v: &mut Vars,
) -> Result<Effect, BuildError> {
    let store = v.fresh()?;
    let to = Destination::Hand;
    Ok(Effect::search_deck_revealed(filter, selection, to, store))
}

/// `chooser` が、自身の手札から `selection` のカードを選んでトラッシュする。
pub(super) fn discard_from_hand(
    chooser: PlayerSpec,
    selection: Selection,
    v: &mut Vars,
) -> Result<Effect, BuildError> {
    let store = v.fresh()?;
    Ok(Effect::seq([
        Effect::ChooseCards {
            chooser,
            from: hand_of(chooser),
            filter: CardFilter::Any,
            selection,
            store,
        },
        Effect::MoveCards {
            cards: store,
            to: Destination::Discard,
        },
    ]))
}

/// 相手のバトルポケモンのワザを 1 つ選び、次の相手の番、そのポケモンが使えないようにする。
pub(super) fn forbid_chosen_attack(v: &mut Vars) -> Result<AttackText, BuildError> {
    let attack = v.fresh()?;
    let from = PokemonGroup::Active(OPPONENT);
    Ok(effects(Effect::seq([
        Effect::ChooseAttack {
            chooser: YOU,
            from: AttackSource::Pokemon(from, PokemonFilter::Any),
            optional: false,
            store: attack,
        },
        Effect::ForbidAttack {
            target: Target::Active(OPPONENT),
            attack,
            duration: Duration::OpponentsNextTurn,
        },
    ])))
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    Whole {
        key: "自分の手札の枚数×{n}個ぶんのダメカンを、相手のバトルポケモンにのせる。",
        build: |p, _| {
            let count = mul(hand(YOU), p.n(0)?);
            Ok(effects(place(Target::Active(OPPONENT), count)))
        },
    },
    Whole {
        key: "場にスタジアムが出ているなら、{n}ダメージ追加。その後、そのスタジアムをトラッシュする。",
        build: |p, v| {
            let in_play = at_least_one(all_cards(CardSource::Stadium));
            let discard = discard_all(CardSource::Stadium, CardFilter::Any, v.fresh()?);
            Ok(bonus_damage(mul(indicator(&in_play), p.n(0)?)).and(effects(discard)))
        },
    },
    Whole {
        key: "このワザを使うためのエネルギーより、{n}個多くエネルギーがついているなら、{n}ダメージ追加。",
        build: |p, _| {
            let more = Cond::EnergiesOverCost(small(p.n(0)?)?);
            Ok(bonus_damage(mul(indicator(&more), p.n(1)?)))
        },
    },
    // 名前に「ロケット団」とつくエネルギーは、「ロケット団エネルギー」だけ。
    Whole {
        key: "このポケモンに「ロケット団エネルギー」がついているなら、{n}ダメージ追加。",
        build: |p, _| {
            let attached = Expr::CardsMatching {
                from: CardSource::Attached(Target::This),
                filter: CardFilter::NameContains(name_part("ロケット団")?),
            };
            let any = indicator(&at_least_one(attached));
            Ok(bonus_damage(mul(any, p.n(0)?)))
        },
    },
    Whole {
        key: "相手の進化しているポケモン全員の上から、それぞれ「進化カード」を1枚ずつはがして退化させる。\
              はがしたカードは、相手の山札にもどして切る。",
        build: |_, v| {
            Ok(effects(Effect::seq([
                devolve_all(Destination::DeckBottom, v)?,
                Effect::ShuffleDeck { player: OPPONENT },
            ])))
        },
    },
    Whole {
        key: "前の相手の番に、このポケモンが受けたワザのダメージと同じダメージ追加。",
        build: |_, _| Ok(bonus_damage(mul(Expr::AttackDamageTaken(Target::This), 10))),
    },
    // 選べるのは、相手のバトルポケモンのカードに書かれているワザだけ（公式 Q&A）。
    Whole {
        key: "相手のバトルポケモンが持つワザを1つ選ぶ。\
              次の相手の番、このワザを受けたポケモンは、選ばれたワザが使えない。",
        build: |_, v| forbid_chosen_attack(v),
    },
    Whole {
        key: "自分の山札の残り枚数が{n}枚以下なら、相手のベンチポケモン{n}匹にも、それぞれ{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let chosen = v.fresh()?;
            let few = at_most(all_cards(own_deck()), p.n(0)?);
            let bench = PokemonGroup::Bench(OPPONENT);
            let choose = choose_pokemon(bench, PokemonFilter::Any, p.n(1)?, chosen);
            Ok(before_damage(Effect::when(few, choose))
                .and(also_damage(Target::Chosen(chosen), p.n(2)?)))
        },
    },
    Whole {
        key: "自分の手札を1枚選び、トラッシュする。その後、相手は相手自身の手札を1枚選び、トラッシュする。",
        build: |_, v| {
            let own = discard_from_hand(YOU, exactly(1), v)?;
            Ok(effects(own.and_then(discard_from_hand(
                OPPONENT,
                exactly(1),
                v,
            )?)))
        },
    },
    Whole {
        key: "自分の山札から{type}ポケモンとスタジアムを合計{n}枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |p, v| {
            let pokemon = CardFilter::PokemonOfType(p.params.energy_type(0)?);
            let wanted = pokemon.or(CardFilter::Trainer(TrainerKind::Stadium));
            Ok(effects(search(wanted, up_to(p.n(0)?), v)?))
        },
    },
    Whole {
        key: "ダメカンがのっているおたがいのベンチポケモン全員にも、それぞれ{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let mut damaged = |player| {
                let store = v.fresh()?;
                let collect = Effect::CollectPokemonMatching {
                    from: PokemonGroup::Bench(player),
                    filter: PokemonFilter::Damaged,
                    store,
                };
                Ok::<_, BuildError>((collect, Target::Chosen(store)))
            };
            let (theirs, own) = (damaged(OPPONENT)?, damaged(YOU)?);
            Ok(before_damage(Effect::seq([theirs.0, own.0]))
                .and(also_damage(theirs.1, p.n(0)?))
                .and(also_damage(own.1, p.n(0)?)))
        },
    },
    Whole {
        key: "自分の手札からエネルギーを{n}枚までトラッシュし、その枚数×{n}ダメージを、相手のポケモン1匹に与える。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let (energies, pokemon) = (v.fresh()?, v.fresh()?);
            let first = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: hand_of(YOU),
                    filter: any_energy(),
                    selection: up_to(p.n(0)?),
                    store: energies,
                },
                Effect::MoveCards {
                    cards: energies,
                    to: Destination::Discard,
                },
                choose_pokemon(
                    PokemonGroup::Field(OPPONENT),
                    PokemonFilter::Any,
                    1,
                    pokemon,
                ),
            ]);
            let amount = mul(Expr::Count(energies), p.n(1)?);
            Ok(before_damage(first)
                .and(also_damage_by(Target::Chosen(pokemon), amount))
                .and(unprinted()))
        },
    },
    // ダメカンを 1 個ずつ、選ぶのをやめるまでのせ替える。同じダメカンを 2 度のせ替えなくても、どの置き方にも
    // できるので、のっている数だけくり返す。
    Whole {
        key: "相手のバトルポケモンを{condition}にする。\
              相手の場のポケモンにのっているダメカンを好きなだけ選び、相手の場のポケモンに好きなようにのせ替える。",
        build: |p, v| {
            let (from, to, moved) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(OPPONENT);
            let choose = |filter, selection, store| Effect::ChoosePokemon {
                chooser: YOU,
                from: field,
                filter,
                selection,
                store,
            };
            let more = || at_least_one(Expr::Count(from));
            let move_one = Effect::seq([
                choose(PokemonFilter::Other(from), exactly(1), to),
                Effect::RemoveDamageCounters {
                    target: Target::Chosen(from),
                    count: Expr::Const(1),
                    store: moved,
                },
                place(Target::Chosen(to), Expr::Count(moved)),
            ]);
            let pick = choose(PokemonFilter::Damaged, up_to(1), from);
            let step = Effect::when(more(), Effect::seq([pick, Effect::when(more(), move_one)]));
            let condition = p.params.condition(0)?;
            let several = Cond::Compare(
                Expr::PokemonCount(Target::Field(OPPONENT)),
                Cmp::Ge,
                Expr::Const(2),
            );
            Ok(effects(Effect::seq([
                Effect::apply_condition(Target::Active(OPPONENT), condition),
                Effect::CollectPokemon {
                    target: Target::Field(OPPONENT),
                    store: from,
                },
                Effect::when(
                    several,
                    Effect::Repeat {
                        times: Expr::DamageCounters(Target::Field(OPPONENT)),
                        body: Box::new(step),
                    },
                ),
            ])))
        },
    },
    Whole {
        key: "相手の手札を見て、その中からカードを1枚選び、相手の山札の下にもどす。",
        build: |_, v| {
            let seen = v.fresh()?;
            let from = hand_of(OPPONENT);
            let put_back = move_chosen(
                from,
                CardFilter::Any,
                exactly(1),
                Destination::DeckBottom,
                v,
            )?;
            Ok(effects(Effect::seq([look_at_hand(seen), put_back])))
        },
    },
    // 選んだ回数で決まるダメージが素点で、修正はそのあと（公式 Q&A のオリーヴァexとマキシマムベルト）。
    Whole {
        key: "相手のポケモンを{n}回選び、選んだポケモン全員に、弱点・抵抗力を計算せず、選んだ回数×{n}ダメージ。\
              （1匹を2回以上選べる。）",
        build: |p, v| {
            let (picked, field, each) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let times = Expr::TimesPicked {
                picked,
                pokemon: each,
            };
            let hit = DamageSpec {
                weakness: WeaknessRule::Never,
                ..DamageSpec::new(Target::Chosen(each), mul(times, p.n(1)?))
            };
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: YOU,
                    from: PokemonGroup::Field(OPPONENT),
                    filter: PokemonFilter::Any,
                    selection: Selection::Repeated(Expr::Const(p.n(0)?)),
                    store: picked,
                },
                Effect::CollectPokemon {
                    target: Target::Chosen(picked),
                    store: field,
                },
                Effect::ForEachPokemon {
                    pokemon: field,
                    each,
                    body: Box::new(Effect::Damage(hit)),
                },
            ])))
        },
    },
    // トラッシュするのは効果なので、きぜつではなく、サイドもとらない。
    Whole {
        key: "このポケモンについている「{card_name}」を1枚選び、トラッシュする。\
              その場合、相手のバトルポケモンと、ついているすべてのカードを、トラッシュする。",
        build: |p, v| {
            let active = v.fresh()?;
            let named = CardFilter::SameName(p.params.card(0)?);
            let own = CardSource::Attached(Target::This);
            let discard = move_chosen(own, named, exactly(1), Destination::Discard, v)?;
            Ok(effects(discard.and_then(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Active(OPPONENT),
                    store: active,
                },
                Effect::MoveCards {
                    cards: active,
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    Whole {
        key: "相手のバトルポケモンにダメカンがのっているなら、このワザのダメージは「{n}」になる。",
        build: |p, _| {
            let hurt = at_least_one(Expr::DamageCounters(Target::Active(OPPONENT)));
            Ok(become_damage(hurt, p.n(0)?))
        },
    },
    // ほかの言葉のつく名前は数えない（公式 Q&A のピカチュウ「ピカれんさ」とトウホクのピカチュウ）。
    Whole {
        key: "自分の場の「{card_name}（『ポケモンex』をふくむ）」の数×{n}ダメージ。",
        build: |p, _| {
            let count = Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: PokemonFilter::AllOf(PokemonTraits {
                    name: Some(p.params.card(0)?),
                    or_name: Some(p.params.ex_card(0)?),
                    ..PokemonTraits::default()
                }),
            };
            Ok(times_damage(count, p.n(0)?))
        },
    },
    Whole {
        key: "自分のトラッシュに、特性「ばけがくれ」を持つポケモンが{n}枚以上あるなら、相手のポケモンを{n}匹選び、\
              それぞれのっているダメカンの数が4倍になるように、ダメカンをのせる。",
        build: |p, v| {
            let (chosen, each) = (v.fresh()?, v.fresh()?);
            let hiding = skill_name_id("ばけがくれ").map(Skill::Ability);
            let hiding = hiding.ok_or(BuildError::Unsupported("知らない特性"))?;
            let discarded = Expr::CardsMatching {
                from: CardSource::Zone {
                    player: YOU,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::WithSkill(hiding),
            };
            let enough = Cond::Compare(discarded, Cmp::Ge, Expr::Const(p.n(0)?));
            let target = Target::Chosen(each);
            let field = PokemonGroup::Field(OPPONENT);
            Ok(effects(Effect::when(
                enough,
                Effect::seq([
                    choose_pokemon(field, PokemonFilter::Any, p.n(1)?, chosen),
                    Effect::ForEachPokemon {
                        pokemon: chosen,
                        each,
                        body: Box::new(place(target, mul(Expr::DamageCounters(target), 3))),
                    },
                ]),
            )))
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "対戦準備でポケモンをバトル場に出すとき、このカードが手札にあるなら、ウラにしてバトル場に出してよい。",
        build: |_, _| Ok(active_in_setup()),
    },
    Whole {
        key: "このポケモンがいるかぎり、自分のポケモン全員についている「基本{type}エネルギー」は、\
              それぞれ{type}エネルギー2個ぶんとしてはたらく。この特性の効果は重ならない。",
        build: |p, _| {
            let energy_type = p.params.energy_type(0)?;
            if energy_type != p.params.energy_type(1)? {
                return Err(BuildError::Unsupported("働くタイプが違う"));
            }
            let own = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any));
            let double = ContinuousEffect::BasicEnergyUnits {
                energy_type,
                units: 2,
            };
            Ok(passives(vec![Passive::new(own, double).once()]))
        },
    },
    Whole {
        key: "このポケモンは、相手のワザや特性の効果を受けない。",
        build: |_, _| {
            let hidden = ContinuousEffect::NoOpponentsEffects;
            Ok(passives(vec![Passive::new(Recipients::This, hidden)]))
        },
    },
    // 何匹いても、コインはきぜつ 1 回につき 1 回だけ投げる（公式 Q&A のトゲキッス）。
    Whole {
        key: "このポケモンがいるかぎり、相手のバトルポケモンがきぜつするたび、自分はコインを1回投げる。\
              オモテなら、サイドを1枚多くとる。この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_, v| {
            let coin = v.fresh()?;
            let when = TriggerWhen::KnockedOut {
                pokemon: TriggerPokemon::Active(Whose::Opponent),
                when: KnockOutCondition::Any,
            };
            let more = Effect::ChangePrizes {
                target: Target::EventPokemon,
                change: PrizeChange::More(1),
            };
            let effect = Effect::seq([
                Effect::FlipCoins {
                    player: YOU,
                    flips: Flips::Times(Expr::Const(1)),
                    store: coin,
                },
                Effect::when(Cond::heads(coin), more),
            ]);
            Ok(triggered_once(Trigger { when, effect }))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、おたがいのポケモン全員にのっているダメカンは、\
              別のポケモンにのせ替えられない。",
        build: |_, _| {
            let stay = ContinuousEffect::CountersCannotMove;
            Ok(passives(vec![both_fields(all(Position::Any), stay)]))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              このポケモンをバトルポケモンと入れ替える。\
              入れ替えた場合、自分の場のポケモンについているエネルギーを好きなだけ選び、このポケモンにつけ替える。",
        build: |_, v| {
            let (this, energies) = (v.fresh()?, v.fresh()?);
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
            let gather = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Attached(Target::FieldExceptThis(YOU)),
                    filter: CardFilter::Any,
                    selection: Selection::AnyNumber,
                    store: energies,
                },
                Effect::AttachEnergy {
                    cards: energies,
                    to: Target::This,
                },
            ]);
            let when = DeclaredWhen::PlayedToBench;
            Ok(declared(Declared::new(when, switch.and_then(gather))))
        },
    },
    Whole {
        key: "相手のトラッシュに、名前に「アクロマ」とつくカードがあるなら、\
              このポケモンが「{card_name}」を使うためのエネルギーは、無色エネルギー{n}個になる。",
        build: |p, _| {
            let becomes = ContinuousEffect::AttackCostBecomes {
                attack: p.params.attack(0)?,
                energy_type: ptcg_engine::EnergyType::Colorless,
                count: small(p.n(0)?)?,
            };
            let part = name_part("アクロマ")?;
            let while_discarded = PassiveCondition::Discarded(Whose::Opponent, part);
            let passive = Passive::new(Recipients::This, becomes);
            Ok(passives(vec![passive.only_while(while_discarded)]))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    Whole {
        key: "おたがいのベンチポケモン全員は、相手のワザや特性の効果で、ダメカンがのらない。\
              ［ワザのダメージは受ける。］",
        build: |_, _| {
            let shield = ContinuousEffect::NoCountersFromOpponents;
            let bench = both_fields(all(Position::Bench), shield);
            Ok(TrainerText::Passives(vec![bench]))
        },
    },
    Whole {
        key: "おたがいのプレイヤーは、それぞれ、自分の番に、たねポケモン（{type}ポケモンをのぞく）を\
              ベンチに出すたび、そのポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            Ok(TrainerText::from(Trigger {
                when: TriggerWhen::BasicPutOnBench {
                    except: Some(p.params.energy_type(0)?),
                },
                effect: place(Target::EventPokemon, Expr::Const(p.n(0)?)),
            }))
        },
    },
    Whole {
        key: "自分の場に「テラスタル」のポケモンがいるプレイヤーが、ベンチに出せるポケモンの数は{n}匹になる。\
              （このカードがトラッシュされたときか、自分の場に「テラスタル」のポケモンがいなくなったとき、\
              ベンチが5匹になるまでトラッシュする。\
              おたがいにトラッシュするなら、このカードの持ち主から行う。）",
        build: |p, _| {
            let players = Recipients::PlayersWith(Whose::Both, CardTag::Terastal);
            let capacity = ContinuousEffect::BenchCapacity(small(p.n(0)?)?);
            Ok(TrainerText::Passives(vec![Passive::new(players, capacity)]))
        },
    },
    // 手札が決まった枚数以下のプレイヤーはトラッシュしない。どちらもしないなら使えない（公式 Q&A）。
    Whole {
        key: "おたがいのプレイヤーは、それぞれ自分の手札が{n}枚になるようにトラッシュする。\
              （トラッシュは相手から行う。手札が{n}枚以下のプレイヤーはトラッシュしない。）",
        build: |p, v| {
            let limit = p.n(0)?;
            if limit != p.n(1)? {
                return Err(BuildError::Unsupported("残す枚数が違う"));
            }
            let mut trim = |player| {
                let over = Expr::Sub(Box::new(hand(player)), Box::new(Expr::Const(limit)));
                discard_from_hand(player, Selection::Exactly(over), v)
            };
            let effects = Effect::seq([trim(OPPONENT)?, trim(YOU)?]);
            Ok(UseEffect::new(effects).into())
        },
    },
    Whole {
        key: "おたがいのポケモン（「ルールを持つポケモン」をのぞく）全員は、\
              相手の「ポケモンex・V」からワザのダメージを受けない。\
              このカードは、トラッシュにあるかぎり、手札に加えられず、山札にもどせない。",
        build: |_, _| {
            let shielded = all(Position::Any).tagged(TagFilter::Without(CardTag::RuleBox));
            let from = AttackerKind::WithTag(CardTag::ExOrV);
            let shield = ContinuousEffect::NoAttackDamageFromOpponents(from);
            Ok(TrainerText::Passives(vec![
                both_fields(shielded, shield),
                Passive::new(Recipients::This, ContinuousEffect::StaysInDiscard),
            ]))
        },
    },
    Whole {
        key: "おたがいの場の「テラスタル」のポケモン全員は、ワザを使うためのエネルギーが、\
              それぞれ無色エネルギー{n}個ぶん多くなる。",
        build: |p, _| {
            let more = i8::try_from(p.n(0)?);
            let more = more.map_err(|_| BuildError::Unsupported("エネルギーの数が多すぎる"))?;
            let tera = all(Position::Any).tagged(TagFilter::With(CardTag::Terastal));
            let cost = ContinuousEffect::AttackCost(more);
            Ok(TrainerText::Passives(vec![both_fields(tera, cost)]))
        },
    },
    Whole {
        key: "自分のポケモン1匹のHPを「{n}」回復する。\
              その後、回復したポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |p, v| {
            let (healed, energy) = (v.fresh()?, v.fresh()?);
            let field = PokemonGroup::Field(YOU);
            let heal = Effect::seq([
                choose_pokemon(field, PokemonFilter::Damaged, 1, healed),
                Effect::Heal {
                    target: Target::Chosen(healed),
                    amount: Expr::Const(p.n(0)?),
                },
            ]);
            let discard = Effect::discard_energy(Target::Chosen(healed), units(1), energy);
            Ok(UseEffect::new(heal.and_then(discard)).into())
        },
    },
    // 必ずつけ替える（公式 Q&A のハンディサーキュレーター）。ワザを使ったポケモンがベンチにもどっていれば、
    // ほかのベンチポケモンにつけ替える。
    Whole {
        key: "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンについているエネルギーを1個選び、相手のベンチポケモンにつけ替える。",
        build: |_, v| {
            let (user, energy, to) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let bench = PokemonGroup::Bench(OPPONENT);
            let others = PokemonFilter::Other(user);
            let attached = all_cards(CardSource::Attached(Target::AttackUser));
            let move_energy = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Attached(Target::AttackUser),
                    filter: CardFilter::Any,
                    selection: units(1),
                    store: energy,
                },
                choose_pokemon(bench, others, 1, to),
                Effect::AttachEnergy {
                    cards: energy,
                    to: Target::Chosen(to),
                },
            ]);
            let possible = Cond::And(vec![
                at_least_one(attached),
                Cond::has_pokemon(bench, others),
            ]);
            Ok(TrainerText::from(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::AttackUser,
                        store: user,
                    },
                    Effect::when(possible, move_energy),
                ]),
            }))
        },
    },
    // 1 枚は必ずはがし、2 進化ポケモンなら、もう 1 枚はがすかを選ぶ（公式 Q&A のケーシィまで退化させる例）。
    Whole {
        key: "自分の進化している{type}ポケモンを1匹選び、「進化カード」を好きなだけはがして退化させる。\
              はがしたカードは、手札にもどす。［退化したポケモンは、その番に進化できない。］",
        build: |p, v| {
            let chosen = v.fresh()?;
            let evolved = PokemonFilter::EvolvedOfType(p.params.energy_type(0)?);
            let field = PokemonGroup::Field(YOU);
            let devolve = || Effect::Devolve {
                target: Target::Chosen(chosen),
                to: Destination::Hand,
            };
            let again = Effect::Optional {
                chooser: YOU,
                effect: Box::new(devolve()),
            };
            let still_evolved = Cond::HasPreEvolution(Target::Chosen(chosen));
            Ok(UseEffect::new(Effect::seq([
                choose_pokemon(field, evolved, 1, chosen),
                devolve(),
                Effect::when(still_evolved, again),
            ]))
            .into())
        },
    },
    Whole {
        key: "このカードをつけているポケモンのHPがまんたんの状態で、\
              相手のポケモンからワザのダメージを受けてきぜつするとき、\
              そのポケモンはきぜつせず、残りHPが「10」の状態で場に残る。その後、このカードをトラッシュする。",
        build: |_, _| {
            let survive = ContinuousEffect::SurviveAttackThenDiscard;
            let passive = Passive::new(Recipients::This, survive);
            Ok(TrainerText::Passives(vec![passive]))
        },
    },
    // 山札が無くても使える（公式 Q&A）。
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札を1枚選び、山札の上にもどしてよい。",
        build: |_, v| {
            let to = Destination::DeckTop;
            let put = move_chosen(hand_of(YOU), CardFilter::Any, exactly(1), to, v)?;
            Ok(stadium_use(UseEffect::new(put)))
        },
    },
    // たねポケモンを選ばなくても、番は終わる（公式 Q&A）。
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札からたねポケモンを1枚選び、ベンチに出してよい。\
              そして山札を切る。この効果を使ったなら、自分の番は終わる。",
        build: |_, v| {
            let search = Effect::search_deck(
                CardFilter::BasicPokemon,
                exactly(1),
                Destination::Bench,
                v.fresh()?,
            );
            let room = at_least_one(Expr::BenchRoom(YOU));
            let usage = UseEffect::new(Effect::seq([search, Effect::EndTurn]));
            Ok(stadium_use(usage.when(room)))
        },
    },
    Whole {
        key: "自分の山札から、相手の場のポケモンと同じ名前のポケモンを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_, v| {
            let same = CardFilter::SameNameAsField(OPPONENT);
            let usage = UseEffect::new(search(same, exactly(1), v)?);
            Ok(usage.when(Cond::SameNameMayRemain(OPPONENT)).into())
        },
    },
    Whole {
        key: "自分の山札から、それぞれちがうタイプの基本エネルギーを好きなだけ選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_, v| {
            let each = CardFilter::BasicEnergy.and(CardFilter::DifferentTypeFromPicked);
            Ok(UseEffect::new(search(each, Selection::AnyNumber, v)?).into())
        },
    },
    Whole {
        key: "自分のサイドを数えたあと、すべてウラにして切り、山札の下にもどす。\
              その後、もどした枚数ぶん、山札を上からサイドとして置く。",
        build: |_, _| Ok(UseEffect::new(Effect::ReplacePrizes { player: YOU }).into()),
    },
    // にげるためのエネルギーは、増減する効果を反映する（公式 Q&A の重力玉）。ベンチポケモンがいれば、必ず
    // つけ替える。
    Whole {
        key: "このカードをつけているにげるためのエネルギーが{n}個のポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              そのポケモンについている基本エネルギーを{n}枚まで選び、\
              自分のベンチポケモンに好きなようにつけ替える。",
        build: |p, v| {
            let (chosen, one, to) = (v.fresh()?, v.fresh()?, v.fresh()?);
            let bench = PokemonGroup::Bench(YOU);
            let attached = CardSource::Attached(Target::This);
            let basic = Expr::CardsMatching {
                from: attached,
                filter: CardFilter::BasicEnergy,
            };
            let choose = |filter, selection, store| Effect::ChooseCards {
                chooser: YOU,
                from: attached,
                filter,
                selection,
                store,
            };
            let left = CardFilter::Not(Box::new(CardFilter::NotChosen(chosen)));
            let move_one = Effect::seq([
                choose(left, exactly(1), one),
                choose_pokemon(bench, PokemonFilter::Any, 1, to),
                Effect::AttachEnergy {
                    cards: one,
                    to: Target::Chosen(to),
                },
            ]);
            let heavy = Cond::Compare(
                Expr::RetreatCost(Target::This),
                Cmp::Eq,
                Expr::Const(p.n(0)?),
            );
            let one_or_more = Selection::Between(Expr::Const(1), Expr::Const(p.n(1)?));
            let possible = Cond::And(vec![
                heavy,
                at_least_one(basic),
                Cond::has_pokemon(bench, PokemonFilter::Any),
            ]);
            Ok(TrainerText::from(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageInActive(
                        DamageCondition::OpponentsPokemon,
                    ),
                },
                effect: Effect::when(
                    possible,
                    Effect::seq([
                        choose(CardFilter::BasicEnergy, one_or_more, chosen),
                        Effect::Repeat {
                            times: Expr::Count(chosen),
                            body: Box::new(move_one),
                        },
                    ]),
                ),
            }))
        },
    },
    Whole {
        key: "このカードをつけている「テラスタル」のポケモンがワザを使うとき、\
              そのワザを使うためのエネルギーは、{n}個ぶん少なくなる。\
              （少なくなるのは、どのタイプのエネルギーでもよい。）",
        build: |p, _| {
            let tera = TagFilter::With(CardTag::Terastal);
            let holder = FieldFilter::new(Whose::Own, Position::Any).tagged(tera);
            let less = ContinuousEffect::AttackCostLess(small(p.n(0)?)?);
            let passive = Passive::new(Recipients::This, less);
            Ok(TrainerText::Passives(vec![
                passive.only_while(PassiveCondition::Holder(holder)),
            ]))
        },
    },
    // ワザを使ったポケモンが場にいなければ、トラッシュしない（公式 Q&A のネオラントV「アクアリターン」）。
    Whole {
        key: "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを{n}個のせる。その後、このカードをトラッシュする。",
        build: |p, v| {
            let counters = place(Target::AttackUser, Expr::Const(p.n(0)?));
            let discard = discard_all(CardSource::ThisCard, CardFilter::Any, v.fresh()?);
            Ok(TrainerText::from(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: counters.and_then(discard),
            }))
        },
    },
    Whole {
        key: "自分の山札を{n}枚引く。その後、自分の手札が{n}枚以上あるなら、さらに{n}枚引く。",
        build: |p, _| {
            let many = Cond::Compare(hand(YOU), Cmp::Ge, Expr::Const(p.n(1)?));
            let more = Effect::when(many, draw(p.n(2)?));
            Ok(UseEffect::new(draw(p.n(0)?).and_then(more)).into())
        },
    },
    Whole {
        key: "このカードは、相手のサイドの残り枚数が{n}枚以下のときにしか使えない。\
              自分の場のポケモンを1匹選ぶ。\
              次の相手の番、そのポケモンは相手の「ポケモンex」からワザのダメージや効果を受けない。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let few = at_most(Expr::PrizesRemaining(OPPONENT), p.n(0)?);
            let from = AttackerKind::WithTag(CardTag::Ex);
            let apply = |effect| Effect::ApplyContinuous {
                target: Target::Chosen(chosen),
                effect,
                duration: Duration::OpponentsNextTurn,
            };
            let guard = Effect::seq([
                choose_pokemon(PokemonGroup::Field(YOU), PokemonFilter::Any, 1, chosen),
                apply(ContinuousEffect::NoAttackDamageFromOpponents(from)),
                apply(ContinuousEffect::NoAttackEffectsFromOpponents(from)),
            ]);
            Ok(UseEffect::new(guard).when(few).into())
        },
    },
    // 引くまえに、手札が必ず決まった枚数より少なくなるまでトラッシュする。山札が無ければ使えない（公式 Q&A の
    // ピュール）。
    Whole {
        key: "自分の手札が{n}枚になるように、山札を引く。\
              のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。",
        build: |p, v| {
            let full = p.n(0)?;
            let most_left = Expr::Const(full.saturating_sub(1));
            let least = Expr::Sub(Box::new(hand(YOU)), Box::new(most_left));
            let discard = discard_from_hand(YOU, Selection::Between(least, hand(YOU)), v)?;
            let any_left = at_least_one(all_cards(own_deck()));
            let effect = Effect::seq([discard, draw_up_to(full)]);
            Ok(UseEffect::new(effect).when(any_left).into())
        },
    },
];
