//! 効果文の全体の型：文に分けると意味が決まらない効果文の、全体と定義の対応
//! （docs/design-cards.md 10.3）。
//!
//! 文ごとに意味が決まる効果文は、ここではなく句の型（[`crate::phrase`]）に書く。全体の型は文に
//! 分ける前に照合し、文ごとの組み立てでも読める効果文はエラーにする。1 つの効果文の定義を
//! 1 か所だけにするため。

use std::fmt;

use ptcg_cards::owner_id;
use ptcg_cards::parts::{
    AttackText, TrainerText, activated_when, also_damage_by, before_damage, bonus_damage, declared,
    effects, only_by_replacing, stadium_use, times_damage, unprinted,
};
use ptcg_engine::{
    Ability, AbilityLimit, AttackSource, CardFilter, CardSource, CardTag, CardZone, Cmp, Cond,
    ContinuousEffect, Declared, DeclaredWhen, Destination, Duration, Effect, EvolveTiming, Expr,
    FieldFilter, Flips, PlayerSpec, PokemonFilter, PokemonGroup, Position, Recipients, Stage,
    SwitchReceiver, Target, Trigger, TriggerWhen, UseEffect, Var, Whose,
};

use crate::assemble::{find, unsupported, use_of};
use crate::matcher::Matcher;
use crate::phrase::{
    Bound, BuildError, Keyed, Vars, at_least_one, choose_pokemon, discard_all, exactly, hand_of,
    indicator, knocked_out_by_attack, move_chosen, mul, own_deck, up_to,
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
    // 「見せたエネルギー」は、ダメージを決めるために見せたカードを指す。トラッシュは誰にも見えるので、
    // 「見せ」る命令は要らない。もどすエネルギーが無ければ、山札も切らない（上級ガイド p.61）。
    Whole {
        key: "自分のトラッシュにある「基本{type}エネルギー」をすべて相手に見せ、その枚数×{n}ダメージ。\
              その後、見せたエネルギーを山札にもどして切る。",
        build: |p, v| {
            let shown = v.fresh()?;
            let collect = Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::BasicEnergyOf(p.params.energy_type(0)?),
                store: shown,
            };
            let put_back = Effect::MoveCards {
                cards: shown,
                to: Destination::DeckTop,
            }
            .and_then(Effect::ShuffleDeck {
                player: PlayerSpec::You,
            });
            Ok(before_damage(collect)
                .and(times_damage(Expr::Count(shown), p.n(0)?))
                .and(effects(put_back)))
        },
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
    // 1 つの条件が、ダメージの追加と効果の両方にかかる。
    Whole {
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、\
              {n}ダメージ追加し、相手のバトルポケモンを{condition}にする。",
        build: |p, _| {
            let cond = knocked_out_by_attack(PokemonFilter::Any);
            let target = Target::Active(PlayerSpec::Opponent);
            let inflict = Effect::apply_condition(target, p.params.condition(0)?);
            Ok(bonus_damage(mul(indicator(&cond), p.n(0)?))
                .and(effects(Effect::when(cond, inflict))))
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
    // 「」は「ポケモンのどうぐ」のような種類の言葉のこともあるので、条件の句の型にはしない。
    Whole {
        key: "このポケモンに「{card_name}」がついているなら、自分の番に1回使える。\
              おたがいのバトルポケモンを、それぞれ{condition}にする。",
        build: |p, _| {
            let attached = Cond::Compare(
                Expr::CardsMatching {
                    from: CardSource::Tools(Target::This),
                    filter: CardFilter::SameName(p.params.card(0)?),
                },
                Cmp::Ge,
                Expr::Const(1),
            );
            let condition = p.params.condition(0)?;
            let both = [PlayerSpec::You, PlayerSpec::Opponent]
                .map(|player| Effect::apply_condition(Target::Active(player), condition));
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq(both)).when(attached),
            ))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // 1 枚目は、1 進化ポケモンを選んでから、進化させるたねポケモンを選ぶ（順番は公式の記述に無く、C++ 版に
    // 合わせる）。最初の番と、この番に場に出たポケモンは除き、進化させられるたねポケモンがいなければ
    // 使えない（公式 Q&A の偉大な大樹）。2 枚目は、いま進化させたポケモンにのせるので、時期を問わない。
    Whole {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分の場のたねポケモン1匹から進化する1進化ポケモンを、\
              自分の山札から1枚選び、そのポケモンにのせて進化させてよい。\
              進化したなら、続けて2進化ポケモンを1枚選び、進化させてよい。そして山札を切る。\
              （最初の自分の番や、出したばかりのたねポケモンは進化させられない。）",
        build: |_, v| {
            let (stage1, stage2, pokemon) = (v.fresh()?, v.fresh()?, v.fresh()?);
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
            let evolve = Effect::seq([
                choose(
                    Stage::Stage1,
                    Target::Field(PlayerSpec::You),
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
            Ok(stadium_use(UseEffect::new(Effect::when(
                Cond::has_pokemon(field, PokemonFilter::EvolvableOfStage(Stage::Basic)),
                evolve,
            ))))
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
                    selection: up_to(1),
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
];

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
