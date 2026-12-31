//! スカーレット＆バイオレットのカードの、効果文の全体の型（[`super`]）。

use ptcg_cards::parts::{
    AttackText, TrainerText, activated_when, also_damage, before_damage, bonus_damage, effects,
    passives, times_damage, unprinted,
};
use ptcg_engine::{
    Ability, AbilityLimit, AttackerKind, CardFilter, CardSource, CardTag, CardZone, Cond,
    ContinuousEffect, DamageSpec, Destination, Duration, Effect, EnergyType, Expr, FieldFilter,
    Flips, HandCondition, Hp, Passive, PassiveCondition, PlayerSpec, PokemonFilter, PokemonGroup,
    PokemonTraits, Position, Recipients, TagFilter, Target, TrainerKind, Trigger, TriggerPokemon,
    TriggerWhen, UseEffect, Var, Whose,
};

use super::Whole;
use super::decks::{draw, place, search};
use crate::phrase::usage::single_kind;
use crate::phrase::{
    Bound, BuildError, at_least_one, discard_all, exactly, hand_of, indicator, look_at_hand, mul,
    own_deck, units, up_to,
};
use crate::slot::{any_energy, traits};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

fn collect(from: PokemonGroup, filter: PokemonFilter, store: Var) -> Effect {
    Effect::CollectPokemonMatching {
        from,
        filter,
        store,
    }
}

/// 「のぞむなら、」
fn optional(effect: Effect) -> Effect {
    Effect::Optional {
        chooser: YOU,
        effect: Box::new(effect),
    }
}

/// `var` に入ったカードがあれば、表記のダメージに `amount` を足す。
fn bonus_if_any(var: Var, amount: u16) -> AttackText {
    let any = at_least_one(Expr::Count(var));
    bonus_damage(mul(indicator(&any), amount))
}

/// `first` と `second` 番目の「」のどちらかの名前のポケモン。
fn either_name(p: &Bound, first: usize, second: usize) -> Result<PokemonFilter, BuildError> {
    Ok(traits(PokemonTraits {
        name: Some(p.params.card(first)?),
        or_name: Some(p.params.card(second)?),
        ..PokemonTraits::default()
    }))
}

/// 「」の名前のカードか、その名前の「ポケモンex」（「「●●（『ポケモンex』をふくむ）」」）。
fn named_or_ex(p: &Bound) -> Result<CardFilter, BuildError> {
    let (plain, ex) = (p.params.card(0)?, p.params.ex_card(0)?);
    Ok(CardFilter::SameName(plain).or(CardFilter::SameName(ex)))
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // ダメカンを 1 個ずつ、選ぶのをやめるまでのせ替える。のせる側が効果を受けなくても、取り除いたダメカンは
    // もどらない（公式 Q&A のヤミラミとミストエネルギー）。
    Whole {
        key: "相手のベンチポケモンにのっているダメカンを好きなだけ選び、相手のバトルポケモンにのせ替える。",
        build: |_, v| {
            let (from, moved) = (v.fresh()?, v.fresh()?);
            let bench = PokemonGroup::Bench(OPPONENT);
            let more = || at_least_one(Expr::Count(from));
            let pick = Effect::ChoosePokemon {
                chooser: YOU,
                from: bench,
                filter: PokemonFilter::Damaged,
                selection: up_to(1),
                store: from,
            };
            let move_one = Effect::seq([
                Effect::RemoveDamageCounters {
                    target: Target::Chosen(from),
                    count: Expr::Const(1),
                    store: moved,
                },
                place(Target::Active(OPPONENT), Expr::Count(moved)),
            ]);
            let step = Effect::when(more(), Effect::seq([pick, Effect::when(more(), move_one)]));
            Ok(effects(Effect::seq([
                collect(bench, PokemonFilter::Damaged, from),
                Effect::Repeat {
                    times: Expr::DamageCounters(Target::Bench(OPPONENT)),
                    body: Box::new(step),
                },
            ])))
        },
    },
    Whole {
        key: "このポケモン以外の、ダメカンがのっているおたがいのポケモン全員に、それぞれ{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let hurt = v.fresh()?;
            let others = traits(PokemonTraits {
                damaged: true,
                except_this: true,
                ..PokemonTraits::default()
            });
            Ok(
                before_damage(collect(PokemonGroup::BothFields, others, hurt))
                    .and(also_damage(Target::Chosen(hurt), p.n(0)?))
                    .and(unprinted()),
            )
        },
    },
    // 選んだサポートの使える条件を満たさなければ、効果は使えない（公式 Q&A のバリヤードとメロコ）。
    Whole {
        key: "相手の手札を見る。のぞむなら、その中にあるサポートを1枚選び、その効果を、\
              このワザの効果として使う。",
        build: |_, v| {
            let (seen, supporter) = (v.fresh()?, v.fresh()?);
            Ok(effects(Effect::seq([
                look_at_hand(seen),
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Chosen(seen),
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                    selection: up_to(1),
                    store: supporter,
                },
                Effect::Reveal { cards: supporter },
                Effect::UseTrainerEffect(supporter),
            ])))
        },
    },
    // つけたエネルギーの効果などで、このあとベンチにもどっても、番は終わる（公式 Q&A のスリーパーと
    // ワープエネルギー）。
    Whole {
        key: "次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、\
              相手の番は終わる。",
        build: |_, _| {
            Ok(effects(Effect::Listen {
                target: Target::Active(OPPONENT),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                    effect: Effect::EndTurn,
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    Whole {
        key: "のぞむなら、ウラになっている自分のサイドを1枚選び、オモテにする。その場合、{n}ダメージ追加。\
              （対戦が終わるまで、そのサイドはオモテのまま。）",
        build: |p, v| {
            let prize = v.fresh()?;
            let turn_up = Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: YOU,
                    store: prize,
                },
                Effect::ShowPrize {
                    prize,
                    face_up: true,
                },
            ]);
            Ok(before_damage(optional(turn_up)).and(bonus_if_any(prize, p.n(0)?)))
        },
    },
    // 見たカードは、相手には見せない（公式 Q&A のマーイーカ）。
    Whole {
        key: "相手の山札を上から{n}枚見て、もとにもどす。のぞむなら、その山札を切る。",
        build: |p, v| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: OPPONENT,
                    count: Expr::Const(p.n(0)?),
                    store: v.fresh()?,
                },
                optional(Effect::ShuffleDeck { player: OPPONENT }),
            ])))
        },
    },
    // もどしたカードも選べる（公式 Q&A のワタシラガ）。
    Whole {
        key: "このポケモンと、ついているすべてのカードを、自分の山札にもどす。\
              その後、山札から好きなカードを{n}枚まで選び、手札に加える。そして山札を切る。",
        build: |p, v| {
            let (this, chosen) = (v.fresh()?, v.fresh()?);
            let put_back = Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: this,
                },
                Effect::MoveCards {
                    cards: this,
                    to: Destination::DeckTop,
                },
            ]);
            let take =
                Effect::search_deck(CardFilter::Any, up_to(p.n(0)?), Destination::Hand, chosen);
            Ok(effects(put_back.and_then(take)))
        },
    },
    Whole {
        key: "自分の場の「{card_name}」と「{card_name}」の数×{n}ダメージ。\
              自分の場の「{card_name}」と「{card_name}」全員にも、それぞれ{n}ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let hurt = v.fresh()?;
            let field = PokemonGroup::Field(YOU);
            let count = Expr::PokemonMatching {
                from: field,
                filter: either_name(p, 0, 1)?,
            };
            Ok(before_damage(collect(field, either_name(p, 2, 3)?, hurt))
                .and(times_damage(count, p.n(0)?))
                .and(also_damage(Target::Chosen(hurt), p.n(1)?)))
        },
    },
    Whole {
        key: "自分の山札から、このポケモンについている基本エネルギーと同じタイプのポケモンを合計{n}枚まで\
              選び、相手に見せて、手札に加える。そして山札を切る。",
        build: |p, v| {
            let same_type = CardFilter::PokemonOfBasicEnergyOn(Target::This);
            Ok(effects(search(same_type, up_to(p.n(0)?), v)?))
        },
    },
    // バトルポケモンが効果を受けなければ入れ替わらず、「その後」のダメージも与えない（公式 Q&A の
    // オーロンゲとミストエネルギー）。
    Whole {
        key: "相手のバトルポケモンをベンチポケモンと入れ替える（バトル場に出すポケモンは相手が選ぶ）。\
              その後、新しく出てきたポケモンに{n}ダメージ。",
        build: |p, v| {
            let hit = DamageSpec::new(Target::Active(OPPONENT), Expr::Const(p.n(0)?));
            let switch = Effect::switch_opponent_active(v.fresh()?);
            Ok(effects(switch.and_then(Effect::Damage(hit))).and(unprinted()))
        },
    },
    // のぞむかはダメージの前に決め、ダメージのあとにトラッシュする（公式 Q&A のトドロクツキex、デンリュウex）。
    Whole {
        key: "のぞむなら、自分の手札をすべてトラッシュする。トラッシュした場合、{n}ダメージ追加。",
        build: |p, v| {
            // のぞんだことを、このポケモンを変数に入れて残す。
            let (wished, discarded) = (v.fresh()?, v.fresh()?);
            let wish = optional(Effect::CollectPokemon {
                target: Target::This,
                store: wished,
            });
            let hand = Expr::CardsMatching {
                from: hand_of(YOU),
                filter: CardFilter::Any,
            };
            let discard = discard_all(hand_of(YOU), CardFilter::Any, discarded);
            Ok(before_damage(Effect::when(at_least_one(hand), wish))
                .and(bonus_if_any(wished, p.n(0)?))
                .and(effects(Effect::when(
                    at_least_one(Expr::Count(wished)),
                    discard,
                ))))
        },
    },
    Whole {
        key: "のぞむなら、相手のバトル場の{kind}についているエネルギーを{n}個選び、相手の手札にもどす。",
        build: |p, v| {
            let energies = v.fresh()?;
            let active = Target::Active(OPPONENT);
            let put_back = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Attached(active),
                    filter: CardFilter::Any,
                    selection: units(p.n(0)?),
                    store: energies,
                },
                Effect::MoveCards {
                    cards: energies,
                    to: Destination::Hand,
                },
            ]);
            let attached = Expr::CardsMatching {
                from: CardSource::Attached(active),
                filter: CardFilter::Any,
            };
            let possible = Cond::And(vec![
                Cond::Matches(active, single_kind(p, 0)?),
                at_least_one(attached),
            ]);
            Ok(effects(Effect::when(possible, optional(put_back))))
        },
    },
    // マヒにならなくても、エネルギーはトラッシュする（公式 Q&A のマッギョとキョジオーンex）。
    Whole {
        key: "コインを1回投げオモテなら、相手のバトルポケモンを{condition}にする。\
              さらに、そのポケモンについているエネルギーを{n}個選び、トラッシュする。",
        build: |p, v| {
            let (coin, energies) = (v.fresh()?, v.fresh()?);
            let active = Target::Active(OPPONENT);
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: YOU,
                    flips: Flips::Times(Expr::Const(1)),
                    store: coin,
                },
                Effect::when(
                    Cond::heads(coin),
                    Effect::seq([
                        Effect::apply_condition(active, p.params.condition(0)?),
                        Effect::discard_energy(active, units(p.n(0)?), energies),
                    ]),
                ),
            ])))
        },
    },
    // あとからベンチに出たポケモンも受ける（公式 Q&A のミライドン）。
    Whole {
        key: "次の相手の番、自分の「未来」のポケモン全員は、「ポケモンex」からワザのダメージを受けない。\
              このポケモンがバトル場をはなれたら、この効果はなくなる。",
        build: |_, _| {
            let own = FieldFilter::new(Whose::Own, Position::Any);
            let future = own.tagged(TagFilter::With(CardTag::Future));
            let from_ex = AttackerKind::WithTag(CardTag::Ex);
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: Recipients::Field(future),
                effect: ContinuousEffect::NoAttackDamageFrom(from_ex),
                duration: Duration::OpponentsNextTurnWhileUserActive,
                per: None,
            }))
        },
    },
    // 特殊エネルギーも選べる（公式 Q&A のタギングル）。
    Whole {
        key: "相手のトラッシュからエネルギーを{n}枚まで選び、相手のポケモンに好きなようにつける。",
        build: |p, v| {
            let (chosen, one, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Zone {
                        player: OPPONENT,
                        zone: CardZone::Discard,
                    },
                    filter: any_energy(),
                    selection: up_to(p.n(0)?),
                    store: chosen,
                },
                Effect::attach_freely(chosen, PokemonGroup::Field(OPPONENT), one, pokemon),
            ])))
        },
    },
    Whole {
        key: "自分の山札から「{card_name}（『ポケモンex』をふくむ）」を{n}枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |p, v| {
            let to = Destination::Bench;
            let call = Effect::search_deck(named_or_ex(p)?, up_to(p.n(0)?), to, v.fresh()?);
            Ok(effects(call))
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    // 山札からのせるので、「進化させたとき」の特性は使えない。効果文に無い進化の時期の制限は受けない
    // （上級ガイド p.31）。
    Whole {
        key: "このポケモンの残りHPが「{n}」以下なら、自分の番に1回使える。\
              自分の山札から「{card_name}（『ポケモンex』をふくむ）」を1枚選び、\
              この「{card_name}」にのせて進化させる。そして山札を切る。",
        build: |p, v| {
            let (card, this) = (v.fresh()?, v.fresh()?);
            let evolve = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: own_deck(),
                    filter: named_or_ex(p)?,
                    selection: exactly(1),
                    store: card,
                },
                Effect::CollectPokemon {
                    target: Target::This,
                    store: this,
                },
                Effect::Evolve {
                    card,
                    pokemon: this,
                },
                Effect::ShuffleDeck { player: YOU },
            ]);
            let weak = PokemonFilter::RemainingHpAtMost(Hp(p.n(0)?));
            let usage = UseEffect::new(evolve).when(Cond::Matches(Target::This, weak));
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    Whole {
        key: "自分の番に1回使える。コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、\
              バトルポケモンと入れ替える。その後、新しく出てきたポケモンを{condition}にする。",
        build: |p, v| {
            let (coin, with) = (v.fresh()?, v.fresh()?);
            let condition =
                Effect::apply_condition(Target::Active(OPPONENT), p.params.condition(0)?);
            let bench = PokemonGroup::Bench(OPPONENT);
            let usage = UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: YOU,
                    flips: Flips::Times(Expr::Const(1)),
                    store: coin,
                },
                Effect::when(
                    Cond::heads(coin),
                    Effect::gust_opponent(with).and_then(condition),
                ),
            ]));
            let usage = usage.when(Cond::has_pokemon(bench, PokemonFilter::Any));
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    // 増やす効果より、「なくなる」が優先する（上級ガイド p.45〜47）。
    Whole {
        key: "自分の手札と相手の手札が同じ枚数なら、このポケモンが「{card_name}」を使うためのエネルギーは、\
              すべてなくなる。",
        build: |p, _| {
            let free = ContinuousEffect::AttackCostBecomes {
                attack: p.params.attack(0)?,
                energy_type: EnergyType::Colorless,
                count: 0,
            };
            let same = PassiveCondition::Hand(HandCondition::Same);
            Ok(passives(vec![
                Passive::new(Recipients::This, free).only_while(same),
            ]))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // 山札が無ければ、「公民館」が出ていても使えない（公式 Q&A の管理人）。
    Whole {
        key: "自分の山札を{n}枚引く。その後、場に「{card_name}」が出ているなら、この「{card_name}」は\
              トラッシュせず、山札にもどして切る。",
        build: |p, v| {
            let used = v.fresh()?;
            let stadium = Expr::CardsMatching {
                from: CardSource::Stadium,
                filter: CardFilter::SameName(p.params.card(0)?),
            };
            let put_back = Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Playing,
                    filter: CardFilter::Any,
                    store: used,
                },
                Effect::MoveCards {
                    cards: used,
                    to: Destination::DeckTop,
                },
                Effect::ShuffleDeck { player: YOU },
            ]);
            let then = Effect::when(at_least_one(stadium), put_back);
            Ok(UseEffect::new(draw(p.n(0)?).and_then(then)).into())
        },
    },
    // ウラにして置く間も、手札にあるままにする。伝えた名前のほかは、相手に分からない。
    Whole {
        key: "自分の手札からポケモンを1枚選び、そのポケモンの名前を相手に伝えてから、ウラにして置く。\
              相手はそのポケモンのHPを答える。ウラにしたポケモンをオモテにして、正解なら、相手は山札を{n}枚引く。\
              不正解なら、自分は山札を{n}枚引く。その後、置いたカードを自分の手札にもどす。",
        build: |p, v| {
            let (card, right) = (v.fresh()?, v.fresh()?);
            let draw = |player, count| Effect::Draw {
                player,
                count: Expr::Const(count),
            };
            let quiz = Effect::seq([
                Effect::TellName { card },
                Effect::AnswerHp {
                    chooser: OPPONENT,
                    card,
                    store: right,
                },
                Effect::Reveal { cards: card },
                Effect::If {
                    cond: at_least_one(Expr::Count(right)),
                    then: Box::new(draw(OPPONENT, p.n(0)?)),
                    otherwise: Some(Box::new(draw(YOU, p.n(1)?))),
                },
            ]);
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: CardSource::Zone {
                        player: YOU,
                        zone: CardZone::Hand,
                    },
                    // 場に出ていないポケモンV-UNION は、HP を調べられない（公式 Q&A のアローラ ガラガラと、
                    // カツラのクイズショー）。
                    filter: CardFilter::Pokemon.except(CardFilter::WithTag(CardTag::VUnion)),
                    selection: exactly(1),
                    store: card,
                },
                Effect::when(at_least_one(Expr::Count(card)), quiz),
            ]))
            .into())
        },
    },
];
