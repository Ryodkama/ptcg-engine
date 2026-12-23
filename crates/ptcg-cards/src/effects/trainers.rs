//! トレーナーズの効果文の登録。

use ptcg_engine::{
    CardFilter, CardSource, CardZone, Cmp, Cond, ContinuousEffect, DeckEnd, Destination, Duration,
    Effect, EnergyType, Expr, FieldFilter, Flips, Hp, Passive, PlayerSpec, PokemonFilter,
    PokemonGroup, PokemonTag, Position, Recipients, Selection, Stage, SwitchReceiver, Target,
    TrainerKind, Trigger, TriggerWhen, UseCost, UseEffect, Var, Whose,
};

use crate::registry::{Entry, TrainerText, stadium_use, trainer};

/// コインの結果を入れる変数。
const COINS: Var = Var(1);
/// 選んだポケモンを入れる変数。
const CHOSEN: Var = Var(2);
/// 選んだカードや、動かすカードを入れる変数。
const CARDS: Var = Var(3);

/// 山札の上か下から見たカードを入れる変数。
const LOOKED: Var = Var(1);

/// 種類ごとに 1 枚ずつ選ぶときに、選んだカードを入れる変数。種類の順に使う。
const EACH: [Var; 4] = [Var(4), Var(5), Var(6), Var(7)];

/// 山札から選んだエネルギーを入れる変数。
const ENERGIES: Var = Var(1);

/// 1 枚。
fn one() -> Selection {
    Selection::Exactly(Expr::Const(1))
}

/// 自分の山札から `filter` のカードを `selection` の数だけ選び、相手に見せて、手札に加える。そして山札を切る。
fn search_to_hand(filter: CardFilter, selection: Selection) -> Effect {
    Effect::search_deck_revealed(filter, selection, Destination::Hand, Var(0))
}

/// 自分の山札の `end` から `count` 枚見て、その中から `filter` のカードを `selection` の数だけ選び、
/// 相手に見せて、手札に加える。残りのカードは山札にもどして切る。
fn look_to_hand(end: DeckEnd, count: u16, filter: CardFilter, selection: Selection) -> Effect {
    Effect::look_and_take_revealed(
        end,
        Expr::Const(count),
        filter,
        selection,
        Destination::Hand,
        LOOKED,
        Var(0),
    )
}

pub(crate) const TRAINERS: &[Entry<TrainerText>] = &[
    // ネストボール
    trainer! {
        "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。"
        => Effect::search_deck(
            CardFilter::BasicPokemon,
            Selection::Exactly(Expr::Const(1)),
            Destination::Bench,
            Var(0),
        )
    },
    // リーリエの決心
    trainer! {
        "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。\
         自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。"
        => Effect::ShuffleHandIntoDeck { player: PlayerSpec::You }.and_then(Effect::If {
            cond: Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::You),
                Cmp::Eq,
                Expr::Const(6),
            ),
            then: Box::new(draw(PlayerSpec::You, 8)),
            otherwise: Some(Box::new(draw(PlayerSpec::You, 6))),
        })
    },
    // ジャッジマン
    trainer! {
        "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。\
         その後、それぞれ山札を4枚引く。"
        => shuffle_both_hands_into_decks().and_then(Effect::seq([
            draw(PlayerSpec::You, 4),
            draw(PlayerSpec::Opponent, 4),
        ]))
    },
    // アンフェアスタンプ
    trainer! {
        "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。\
         おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。\
         その後、自分は5枚、相手は2枚、山札を引く。"
        => UseEffect::new(shuffle_both_hands_into_decks().and_then(Effect::seq([
            draw(PlayerSpec::You, 5),
            draw(PlayerSpec::Opponent, 2),
        ])))
        .when(Cond::KnockedOutLastTurn(PlayerSpec::You))
    },
    // ゼイユ
    trainer! {
        "このカードは、先攻プレイヤーの最初の番でも使える。\
         自分の手札をすべてトラッシュし、山札を5枚引く。"
        => UseEffect::new(Effect::seq([
            Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                filter: CardFilter::Any,
                store: Var(0),
            },
            Effect::MoveCards {
                cards: Var(0),
                to: Destination::Discard,
            },
            draw(PlayerSpec::You, 5),
        ]))
        .usable_on_first_turn()
    },
    // ハイパーボール
    trainer! {
        "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
         自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。"
        => UseEffect::new(search_to_hand(CardFilter::Pokemon, one()))
            .cost(UseCost::discard_from_hand(2))
    },
    // ポケパッド
    trainer! {
        "自分の山札からポケモン（「ルールを持つポケモン」をのぞく）を1枚選び、相手に見せて、手札に加える。\
         そして山札を切る。"
        => search_to_hand(
            CardFilter::Pokemon.except(CardFilter::PokemonWithTag(PokemonTag::RuleBox)),
            one(),
        )
    },
    // ファイトゴング
    trainer! {
        "自分の山札から闘タイプのたねポケモンまたは「基本闘エネルギー」を1枚選び、相手に見せて、\
         手札に加える。そして山札を切る。"
        => search_to_hand(
            CardFilter::BasicPokemon
                .and(CardFilter::PokemonOfType(EnergyType::Fighting))
                .or(CardFilter::BasicEnergyOf(EnergyType::Fighting)),
            one(),
        )
    },
    // メガシグナル
    trainer! {
        "自分の山札から「メガシンカex」を1枚選び、相手に見せて、手札に加える。そして山札を切る。"
        => search_to_hand(CardFilter::PokemonWithTag(PokemonTag::MegaEx), one())
    },
    // ダークボール
    trainer! {
        "自分の山札を下から7枚見て、その中からポケモンを1枚選び、相手に見せて、手札に加える。\
         残りのカードは山札にもどして切る。"
        => look_to_hand(DeckEnd::Bottom, 7, CardFilter::Pokemon, one())
    },
    // ポケギア3.0
    trainer! {
        "自分の山札を上から7枚見て、その中からサポートを1枚選び、相手に見せて、手札に加える。\
         残りのカードは山札にもどして切る。"
        => look_to_hand(DeckEnd::Top, 7, CardFilter::Trainer(TrainerKind::Supporter), one())
    },
    // むしとりセット
    trainer! {
        "自分の山札を上から7枚見て、その中から草ポケモンと「基本草エネルギー」を合計2枚まで選び、\
         相手に見せて、手札に加える。残りのカードは山札にもどして切る。"
        => look_to_hand(
            DeckEnd::Top,
            7,
            CardFilter::PokemonOfType(EnergyType::Grass)
                .or(CardFilter::BasicEnergyOf(EnergyType::Grass)),
            Selection::UpTo(Expr::Const(2)),
        )
    },
    // なかよしポフィン
    trainer! {
        "自分の山札から、HPが「70」以下のたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。"
        => Effect::search_deck(
            CardFilter::BasicPokemon.and(CardFilter::HpAtMost(Hp(70))),
            Selection::UpTo(Expr::Const(2)),
            Destination::Bench,
            Var(0),
        )
    },
    // プレシャスキャリー
    trainer! {
        "自分の山札からたねポケモンを好きなだけ選び、ベンチに出す。そして山札を切る。"
        => Effect::search_deck(
            CardFilter::BasicPokemon,
            Selection::AnyNumber,
            Destination::Bench,
            Var(0),
        )
    },
    // ヒカリ
    trainer! {
        "自分の山札から「たねポケモン」「1進化ポケモン」「2進化ポケモン」を1枚ずつ選び、相手に見せて、\
         手札に加える。そして山札を切る。"
        => one_of_each_to_hand([
            CardFilter::BasicPokemon,
            CardFilter::PokemonOfStage(Stage::Stage1),
            CardFilter::PokemonOfStage(Stage::Stage2),
        ])
    },
    // シークレットボックス
    trainer! {
        "このカードは、自分の手札を3枚トラッシュしなければ使えない。\
         自分の山札から「グッズ」「ポケモンのどうぐ」「サポート」「スタジアム」を1枚ずつ選び、\
         相手に見せて、手札に加える。そして山札を切る。"
        => UseEffect::new(one_of_each_to_hand([
            CardFilter::Trainer(TrainerKind::Item),
            CardFilter::Trainer(TrainerKind::Tool),
            CardFilter::Trainer(TrainerKind::Supporter),
            CardFilter::Trainer(TrainerKind::Stadium),
        ]))
        .cost(UseCost::discard_from_hand(3))
    },
    // ロケット団のラムダ
    trainer! {
        "自分の山札からトレーナーズを1枚選び、相手に見せて、手札に加える。そして山札を切る。"
        => search_to_hand(CardFilter::AnyTrainer, one())
    },
    // アカマツ。1 枚だけ選んだら、それを手札に加える。
    trainer! {
        "自分の山札から、それぞれちがうタイプの基本エネルギーを2枚まで選び、相手に見せて、\
         どちらか1枚を手札に加え、残りのエネルギーを自分のポケモンにつける。そして山札を切る。"
        => Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Deck,
                },
                filter: CardFilter::BasicEnergy.and(CardFilter::DifferentTypeFromPicked),
                selection: Selection::UpTo(Expr::Const(2)),
                store: ENERGIES,
            },
            Effect::Reveal { cards: ENERGIES },
            // 選んだカードは、動かすまで山札にある。
            Effect::If {
                cond: Cond::Compare(Expr::Count(ENERGIES), Cmp::Ge, Expr::Const(2)),
                then: Box::new(Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(ENERGIES),
                    filter: CardFilter::Any,
                    selection: one(),
                    store: CARDS,
                }),
                otherwise: Some(Box::new(Effect::CollectCards {
                    from: CardSource::Looked(ENERGIES),
                    filter: CardFilter::Any,
                    store: CARDS,
                })),
            },
            Effect::MoveCardsRevealed {
                cards: CARDS,
                to: Destination::Hand,
            },
            Effect::CollectCards {
                from: CardSource::Looked(ENERGIES),
                filter: CardFilter::Any,
                store: CARDS,
            },
            Effect::when(
                Cond::Compare(Expr::Count(CARDS), Cmp::Ge, Expr::Const(1)),
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::Any,
                        selection: one(),
                        store: CHOSEN,
                    },
                    Effect::AttachEnergy {
                        cards: CARDS,
                        to: Target::Chosen(CHOSEN),
                    },
                ]),
            ),
            Effect::ShuffleDeck {
                player: PlayerSpec::You,
            },
        ])
    },
    // 夜のタンカ
    trainer! {
        "自分のトラッシュからポケモンまたは基本エネルギーを1枚選び、相手に見せて、手札に加える。"
        => Effect::take_cards(
            CardZone::Discard,
            CardFilter::Pokemon.or(CardFilter::BasicEnergy),
            one(),
            Destination::Hand,
            Var(0),
        )
    },
    // パワープロテイン。プレイヤーが受ける効果なので、使ったあとにバトル場に出た闘ポケモンも受ける。
    trainer! {
        "この番、自分の{type}ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。"
        => |p| Effect::ApplyContinuousToPlayer {
            player: PlayerSpec::You,
            recipients: Recipients::Field(
                FieldFilter::new(Whose::Own, Position::Any).of_type(p.energy_type(0)?),
            ),
            effect: ContinuousEffect::DamageToOpponentsActive(p.signed(0)?),
            duration: Duration::ThisTurn,
        }
    },
    // ヒーローマント
    trainer! {
        "このカードをつけているポケモンの最大HPは「＋{n}」される。"
        => |p| vec![Passive::new(Recipients::This, ContinuousEffect::MaxHp(p.signed(0)?))]
    },
    // 力の砂時計。「バトル場にいるなら」は、番の終わりに効果を行うときに確かめる。
    trainer! {
        "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、自分のトラッシュから基本エネルギーを1枚選び、そのポケモンにつけてよい。"
        => Trigger {
            when: TriggerWhen::EndOfTurn(Whose::Own),
            effect: Effect::when(
                Cond::IsActive(Target::This),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(Expr::Const(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            ),
        }
    },
    // ボスの指令
    trainer! {
        "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。"
        => Effect::gust_opponent(CHOSEN)
    },
    // ポケモンいれかえ
    trainer! {
        "自分のバトルポケモンをベンチポケモンと入れ替える。"
        => Effect::switch_own_active(CHOSEN)
    },
    // クラッシュハンマー。「1個」は 1 枚と数える（docs/design-cards.md 4 章）。
    trainer! {
        "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを1個選び、トラッシュする。"
        => Effect::seq([
            Effect::FlipCoins {
                flips: Flips::Times(Expr::Const(1)),
                store: COINS,
            },
            Effect::when(
                Cond::heads(COINS),
                Effect::discard_energy(
                    Target::Field(PlayerSpec::Opponent),
                    Selection::Exactly(Expr::Const(1)),
                    CARDS,
                ),
            ),
        ])
    },
    // ミツルの思いやり。回復するので、ダメカンののっていないポケモンは選べない（上級ガイド p.27）。
    trainer! {
        "自分の「メガシンカex」1匹のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべて手札にもどす。"
        => Effect::seq([
            Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::DamagedWithTag(PokemonTag::MegaEx),
                selection: Selection::Exactly(Expr::Const(1)),
                store: CHOSEN,
            },
            Effect::Heal {
                target: Target::Chosen(CHOSEN),
                amount: Expr::Mul(
                    Box::new(Expr::DamageCounters(Target::Chosen(CHOSEN))),
                    Box::new(Expr::Const(10)),
                ),
            }
            .and_then(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::Chosen(CHOSEN)),
                    filter: CardFilter::Any,
                    store: CARDS,
                },
                Effect::MoveCards {
                    cards: CARDS,
                    to: Destination::Hand,
                },
            ])),
        ])
    },
    // ふしぎなアメ。括弧書きの制限は、選ぶ元の条件が持つ。
    trainer! {
        "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）"
        => Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                filter: CardFilter::SkipsStage1,
                selection: Selection::Exactly(Expr::Const(1)),
                store: CARDS,
            },
            Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::SkipsStage1Into(CARDS),
                selection: Selection::Exactly(Expr::Const(1)),
                store: CHOSEN,
            },
            Effect::Evolve {
                card: CARDS,
                pokemon: CHOSEN,
            },
        ])
    },
    // ロケット団の監視塔。特性をなくす効果（層 1）なので、カードのタイプで比べる。
    trainer! {
        "おたがいの場の無色ポケモン全員の特性は、すべてなくなる。"
        => vec![Passive::new(
            Recipients::Field(FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Colorless)),
            ContinuousEffect::NegateAbilities,
        )]
    },
    // グラビティーマウンテン
    trainer! {
        "おたがいの場の2進化ポケモン全員の最大HPは、それぞれ「-30」される。"
        => vec![Passive::new(
            Recipients::Field(FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Stage2)),
            ContinuousEffect::MaxHp(-30),
        )]
    },
    // 活力の森。最初の自分の番に進化できない決まりは、エンジンの進化の時期の制限のまま残る。
    trainer! {
        "おたがいの草ポケモン全員は、出したばかりの番（最初の自分の番をのぞく）でも草ポケモンに進化できる。"
        => vec![Passive::new(
            Recipients::Field(FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Grass)),
            ContinuousEffect::EvolveOnEnteredTurn(EnergyType::Grass),
        )]
    },
    // なみのりビーチ。使うプレイヤーから見て「自分」と読む。
    trainer! {
        "おたがいのプレイヤーは、自分の番ごとに1回、自分のバトル場の水ポケモンを、ベンチの水ポケモンと入れ替えてよい。"
        => stadium_use(UseEffect::new(Effect::seq([
            Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::OfType(EnergyType::Water),
                selection: Selection::Exactly(Expr::Const(1)),
                store: CHOSEN,
            },
            Effect::Switch {
                player: PlayerSpec::You,
                with: CHOSEN,
                receiver: SwitchReceiver::Active,
            },
        ]))
        .when(Cond::has_pokemon(
            PokemonGroup::Active(PlayerSpec::You),
            PokemonFilter::OfType(EnergyType::Water),
        )))
    },
];

/// 自分の山札から `kinds` の種類を 1 枚ずつ選び、相手に見せて、手札に加える。そして山札を切る。
fn one_of_each_to_hand<const N: usize>(kinds: [CardFilter; N]) -> Effect {
    const { assert!(N <= EACH.len(), "変数が足りない") };
    Effect::search_deck_one_of_each_revealed(kinds.into_iter().zip(EACH).collect())
}

/// `player` が山札を `count` 枚引く。
fn draw(player: PlayerSpec, count: u16) -> Effect {
    Effect::Draw {
        player,
        count: Expr::Const(count),
    }
}

/// 「おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る」。
fn shuffle_both_hands_into_decks() -> Effect {
    Effect::seq([
        Effect::ShuffleHandIntoDeck {
            player: PlayerSpec::You,
        },
        Effect::ShuffleHandIntoDeck {
            player: PlayerSpec::Opponent,
        },
    ])
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
    use ptcg_engine::{
        CardId, Choice, DamageCounters, DecisionKind, EffectPrompt, EnergyType, PlayerId,
        TrainerKind, Zone,
    };

    use crate::CardDb;
    use crate::data::CardData;
    use crate::testing::{attack, basic, db, energy, trainer};

    const ACTIVE: CardId = CardId(1);
    const BASIC: CardId = CardId(2);
    const NEST_BALL: CardId = CardId(3);
    const FILL: CardId = CardId(4);
    const TEXT: &str = "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。";

    #[effect_test("自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。")]
    fn puts_a_basic_pokemon_from_deck_onto_bench() {
        let cards = db(vec![
            CardData::Pokemon(basic(ACTIVE.0, "バトルのポケモン", 100)),
            CardData::Pokemon(basic(BASIC.0, "山札のポケモン", 60)),
            trainer(NEST_BALL.0, TrainerKind::Item, TEXT),
            energy(FILL.0),
        ]);
        let mut game = Scenario::new(cards)
            .you(
                Side::new()
                    .active(ACTIVE)
                    .hand([NEST_BALL])
                    .deck([FILL, BASIC, FILL]),
            )
            .opponent(Side::new().active(ACTIVE).deck([FILL; 3]))
            .build();
        game.play(NEST_BALL);
        let basic = game
            .state()
            .zones(YOU)
            .deck()
            .iter()
            .copied()
            .find(|&card| game.id_of(card) == BASIC)
            .unwrap();
        game.choose(basic);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.bench(YOU, 0).card(), basic);
        assert_eq!(game.ids(YOU, Zone::Deck).len(), 2);
        assert_eq!(game.ids(YOU, Zone::Discard), [NEST_BALL]);
    }

    const LILLIE: CardId = CardId(10);
    const JUDGE: CardId = CardId(11);
    const STAMP: CardId = CardId(12);
    const CARMINE: CardId = CardId(13);
    const ATTACKER: CardId = CardId(14);
    const LILLIE_TEXT: &str = "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。";
    const JUDGE_TEXT: &str = "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、それぞれ山札を4枚引く。";
    const STAMP_TEXT: &str = "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。\nおたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、自分は5枚、相手は2枚、山札を引く。";
    const CARMINE_TEXT: &str = "このカードは、先攻プレイヤーの最初の番でも使える。\n自分の手札をすべてトラッシュし、山札を5枚引く。";

    /// 手札を入れ替えるトレーナーズと、ワザで 100 ダメージを与えるポケモン。
    fn hand_refresh_cards() -> Arc<CardDb> {
        let mut attacker = basic(ATTACKER.0, "ワザを使うポケモン", 100);
        attacker.attacks.push(attack(Some((100, None)), ""));
        db(vec![
            CardData::Pokemon(basic(ACTIVE.0, "バトルのポケモン", 100)),
            CardData::Pokemon(basic(BASIC.0, "ベンチのポケモン", 60)),
            CardData::Pokemon(attacker),
            trainer(LILLIE.0, TrainerKind::Supporter, LILLIE_TEXT),
            trainer(JUDGE.0, TrainerKind::Supporter, JUDGE_TEXT),
            trainer(STAMP.0, TrainerKind::Item, STAMP_TEXT),
            trainer(CARMINE.0, TrainerKind::Supporter, CARMINE_TEXT),
            energy(FILL.0),
        ])
    }

    /// 手札の `id` を使い、次の行動を待つところまで進める。
    fn play(game: &mut Game, id: CardId) {
        game.play(id);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    }

    fn offers_play(game: &mut Game, id: CardId) -> bool {
        let card = game.in_hand(YOU, id);
        game.offers(Choice::Play { card })
    }

    fn count(game: &Game, player: PlayerId, zone: Zone) -> usize {
        game.ids(player, zone).len()
    }

    /// サイドが `prizes` 枚、手札が `hand`、山札が `deck` 枚の自分の番。
    fn lillie_game(prizes: usize, hand: &[CardId], deck: usize) -> Game {
        lillie_scenario(prizes, hand, deck).build()
    }

    fn lillie_scenario(prizes: usize, hand: &[CardId], deck: usize) -> Scenario {
        Scenario::new(hand_refresh_cards())
            .you(
                Side::new()
                    .active(ACTIVE)
                    .hand(hand.iter().copied())
                    .deck(vec![FILL; deck])
                    .prizes(vec![FILL; prizes]),
            )
            .opponent(Side::new().active(ACTIVE).deck([FILL; 3]))
    }

    #[effect_test(
        "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。"
    )]
    fn lillie_draws_six_unless_six_prizes_remain() {
        let mut game = lillie_game(5, &[LILLIE, BASIC, BASIC], 10);
        play(&mut game, LILLIE);
        assert_eq!(count(&game, YOU, Zone::Hand), 6);
        assert_eq!(count(&game, YOU, Zone::Deck), 6);
        assert_eq!(game.ids(YOU, Zone::Discard), [LILLIE]);
    }

    #[effect_test(
        "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。"
    )]
    fn lillie_draws_eight_with_six_prizes_remaining() {
        let mut game = lillie_game(6, &[LILLIE, BASIC, BASIC], 10);
        play(&mut game, LILLIE);
        assert_eq!(count(&game, YOU, Zone::Hand), 8);
        assert_eq!(count(&game, YOU, Zone::Deck), 4);
    }

    #[effect_test(
        "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。"
    )]
    fn lillie_draws_what_is_left_when_the_deck_is_short() {
        let mut game = lillie_game(6, &[LILLIE, BASIC], 2);
        play(&mut game, LILLIE);
        assert_eq!(count(&game, YOU, Zone::Hand), 3);
        assert_eq!(count(&game, YOU, Zone::Deck), 0);
    }

    /// 公式 Q&A：手札がこのカードだけでも、山札が 1 枚以上あれば使える。
    #[effect_test(
        "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。"
    )]
    fn lillie_alone_in_hand_needs_a_deck() {
        let mut game = lillie_game(5, &[LILLIE], 3);
        play(&mut game, LILLIE);
        assert_eq!(count(&game, YOU, Zone::Hand), 3);

        // 山札も、ほかの手札も無ければ、何も変わらないので使えない。
        let mut game = lillie_game(5, &[LILLIE], 0);
        assert!(!offers_play(&mut game, LILLIE));
        // 山札が無くても、ほかの手札があれば使える。
        let mut game = lillie_game(5, &[LILLIE, BASIC], 0);
        play(&mut game, LILLIE);
        assert_eq!(count(&game, YOU, Zone::Hand), 1);
    }

    /// 互換モード（docs/design.md 7 章）：C++ 版は山札を切ることを「その後」の前の文を行えたことに
    /// 数えない。手札がこのカードだけなら、使えるが引かない。ほかの手札があれば公式と同じく引く。
    #[effect_test(
        "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。"
    )]
    fn lillie_alone_in_hand_draws_nothing_in_compat_mode() {
        let mut game = lillie_scenario(5, &[LILLIE], 3).cabt_compatible().build();
        play(&mut game, LILLIE);
        assert_eq!(count(&game, YOU, Zone::Hand), 0);
        assert_eq!(count(&game, YOU, Zone::Deck), 3);
        assert_eq!(game.ids(YOU, Zone::Discard), [LILLIE]);

        let mut game = lillie_scenario(5, &[LILLIE, BASIC], 3)
            .cabt_compatible()
            .build();
        play(&mut game, LILLIE);
        assert_eq!(count(&game, YOU, Zone::Hand), 4);
    }

    fn judge_game(opponent_hand: usize, opponent_deck: usize) -> Game {
        Scenario::new(hand_refresh_cards())
            .you(
                Side::new()
                    .active(ACTIVE)
                    .hand([JUDGE, BASIC, BASIC, BASIC])
                    .deck([FILL; 5]),
            )
            .opponent(
                Side::new()
                    .active(ACTIVE)
                    .hand(vec![BASIC; opponent_hand])
                    .deck(vec![FILL; opponent_deck]),
            )
            .build()
    }

    #[effect_test(
        "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、それぞれ山札を4枚引く。"
    )]
    fn judge_refreshes_both_hands_to_four() {
        let mut game = judge_game(7, 5);
        play(&mut game, JUDGE);
        assert_eq!(count(&game, YOU, Zone::Hand), 4);
        assert_eq!(count(&game, YOU, Zone::Deck), 4);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), 4);
        assert_eq!(count(&game, OPPONENT, Zone::Deck), 8);
        assert_eq!(game.ids(YOU, Zone::Discard), [JUDGE]);
        // もどしたカードは見せないので、切ったあとの山札はだれも知らない。
        let state = game.state();
        for &card in state.zones(OPPONENT).deck() {
            let instance = state.card(card).unwrap();
            assert!(!instance.is_known_by(YOU) && !instance.is_known_by(OPPONENT));
        }
    }

    #[effect_test(
        "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、それぞれ山札を4枚引く。"
    )]
    fn judge_draws_what_is_left_when_a_deck_is_short() {
        let mut game = judge_game(2, 0);
        play(&mut game, JUDGE);
        assert_eq!(count(&game, YOU, Zone::Hand), 4);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), 2);
        assert_eq!(count(&game, OPPONENT, Zone::Deck), 0);
    }

    /// 公式 Q&A：相手の手札が 0 枚でも使える。
    #[effect_test(
        "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、それぞれ山札を4枚引く。"
    )]
    fn judge_is_usable_when_the_opponent_has_no_hand() {
        let mut game = judge_game(0, 5);
        play(&mut game, JUDGE);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), 4);
    }

    /// 自分の番 2 から始め、番 3 で相手のワザで自分のバトルポケモンをきぜつさせ、番 4 まで進める。
    fn stamp_game() -> Game {
        let mut game = Scenario::new(hand_refresh_cards())
            .you(
                Side::new()
                    .active(ACTIVE)
                    .bench(BASIC)
                    .hand([STAMP, BASIC])
                    .deck([FILL; 10])
                    .prizes([FILL; 2]),
            )
            .opponent(
                Side::new()
                    .active(ATTACKER)
                    .hand([BASIC; 3])
                    .deck([FILL; 10])
                    .prizes([FILL; 2]),
            )
            .build();
        // 番 2：前の相手の番に、自分のポケモンはきぜつしていない。
        assert!(!offers_play(&mut game, STAMP));
        game.end_turn();
        game.use_attack(0);
        game.take_prize(0);
        let benched = game.bench(YOU, 0).card();
        game.choose(benched);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        game
    }

    #[effect_test(
        "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、自分は5枚、相手は2枚、山札を引く。"
    )]
    fn unfair_stamp_after_a_knock_out_last_turn() {
        let mut game = stamp_game();
        play(&mut game, STAMP);
        assert_eq!(count(&game, YOU, Zone::Hand), 5);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), 2);
        assert!(game.ids(YOU, Zone::Discard).contains(&STAMP));
    }

    #[effect_test(
        "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、自分は5枚、相手は2枚、山札を引く。"
    )]
    fn unfair_stamp_needs_the_knock_out_in_the_last_turn() {
        let mut game = stamp_game();
        // 番 6：きぜつしたのは前の相手の番ではない。
        game.end_turn();
        game.end_turn();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert!(!offers_play(&mut game, STAMP));
    }

    fn carmine_game(turn: u32, deck: usize) -> Game {
        Scenario::new(hand_refresh_cards())
            .turn(turn)
            .you(
                Side::new()
                    .active(ACTIVE)
                    .hand([CARMINE, LILLIE, BASIC])
                    .deck(vec![FILL; deck]),
            )
            .opponent(Side::new().active(ACTIVE).deck([FILL; 3]))
            .build()
    }

    #[effect_test(
        "このカードは、先攻プレイヤーの最初の番でも使える。自分の手札をすべてトラッシュし、山札を5枚引く。"
    )]
    fn carmine_is_usable_on_the_first_players_first_turn() {
        let mut game = carmine_game(1, 10);
        // ほかのサポートは使えない（上級ガイド p.10）。
        assert!(!offers_play(&mut game, LILLIE));
        play(&mut game, CARMINE);
        assert_eq!(game.ids(YOU, Zone::Hand), [FILL; 5]);
        let mut discard = game.ids(YOU, Zone::Discard);
        discard.sort();
        assert_eq!(discard, [BASIC, LILLIE, CARMINE]);
    }

    #[effect_test(
        "このカードは、先攻プレイヤーの最初の番でも使える。自分の手札をすべてトラッシュし、山札を5枚引く。"
    )]
    fn carmine_draws_what_is_left_when_the_deck_is_short() {
        let mut game = carmine_game(2, 2);
        play(&mut game, CARMINE);
        assert_eq!(game.ids(YOU, Zone::Hand), [FILL; 2]);
        assert_eq!(count(&game, YOU, Zone::Deck), 0);
    }

    const PROTEIN: CardId = CardId(7);
    const FIGHTER: CardId = CardId(8);
    const PROTEIN_TEXT: &str =
        "この番、自分の闘ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。";

    /// 自分のバトルポケモンが `active`、ベンチが `bench` で、手札にパワープロテインがある番。
    /// [`FIGHTER`] は闘、[`ACTIVE`] は炎のポケモンで、どちらもワザは 10 ダメージ。
    fn protein_game(active: CardId, bench: CardId) -> Game {
        let mut fighter = basic(FIGHTER.0, "闘のポケモン", 100);
        fighter.pokemon_type = EnergyType::Fighting;
        fighter.attacks.push(attack(Some((10, None)), ""));
        let mut fire = basic(ACTIVE.0, "炎のポケモン", 100);
        fire.attacks.push(attack(Some((10, None)), ""));
        let cards = db(vec![
            CardData::Pokemon(fighter),
            CardData::Pokemon(fire),
            trainer(PROTEIN.0, TrainerKind::Item, PROTEIN_TEXT),
            energy(FILL.0),
        ]);
        Scenario::new(cards)
            .you(
                Side::new()
                    .active(pokemon(active).energies([FILL]))
                    .bench(bench)
                    .hand([PROTEIN])
                    .deck([FILL; 3])
                    .prizes([FILL]),
            )
            .opponent(
                Side::new()
                    .active(ACTIVE)
                    .bench(ACTIVE)
                    .deck([FILL; 3])
                    .prizes([FILL]),
            )
            .build()
    }

    #[effect_test(
        "この番、自分の闘ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。"
    )]
    fn protein_adds_damage_to_fighting_attacks() {
        let mut game = protein_game(FIGHTER, ACTIVE);
        game.play(PROTEIN);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(4));
        // 次の番には働かない。
        game.use_attack(0);
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    }

    #[effect_test(
        "この番、自分の闘ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+30」される。"
    )]
    fn protein_works_for_fighting_pokemon_that_come_in_later() {
        // 炎のポケモンのワザには働かない。
        let mut game = protein_game(ACTIVE, FIGHTER);
        game.play(PROTEIN);
        let mut fire_only = protein_game(ACTIVE, FIGHTER);
        fire_only.play(PROTEIN);
        fire_only.use_attack(0);
        assert_eq!(fire_only.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(fire_only.damage_counters(OPPONENT), DamageCounters(1));
        // 使ったあとににげて出た闘ポケモンも受ける。
        game.apply(Choice::Retreat);
        if let (YOU, DecisionKind::RetreatEnergy { .. }) = game.waiting() {
            let energy = game.active(YOU).energies()[0];
            game.choose(energy);
        }
        let fighter = game.bench(YOU, 0).card();
        game.choose(fighter);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(4));
    }

    #[effect_test("このカードをつけているポケモンの最大HPは「＋100」される。")]
    fn tool_raises_max_hp() {
        const TEXT: &str = "このカードをつけているポケモンの最大HPは「＋100」される。";
        const CAPE: CardId = CardId(5);
        let mut attacker = basic(ACTIVE.0, "つかうポケモン", 100);
        attacker.attacks.push(attack(Some((190, None)), ""));
        let cards = db(vec![
            CardData::Pokemon(attacker),
            CardData::Pokemon(basic(BASIC.0, "うけるポケモン", 100)),
            trainer(CAPE.0, TrainerKind::Tool, TEXT),
            energy(FILL.0),
        ]);
        let mut game = Scenario::new(cards)
            .you(Side::new().active(ACTIVE).deck([FILL; 3]).prizes([FILL]))
            .opponent(
                Side::new()
                    .active(pokemon(BASIC).tools([CAPE]))
                    .deck([FILL; 3])
                    .prizes([FILL]),
            )
            .build();
        game.use_attack(0);
        // 最大 HP が 200 になり、190 ダメージではきぜつしない。
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(19));
    }

    const HOURGLASS: CardId = CardId(6);
    const HOURGLASS_TEXT: &str = "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、自分のトラッシュから基本エネルギーを1枚選び、そのポケモンにつけてよい。";

    fn hourglass_game(you: Side) -> Game {
        hourglass_scenario(you).build()
    }

    fn hourglass_scenario(you: Side) -> Scenario {
        let cards = db(vec![
            CardData::Pokemon(basic(ACTIVE.0, "ポケモン", 100)),
            trainer(HOURGLASS.0, TrainerKind::Tool, HOURGLASS_TEXT),
            trainer(NEST_BALL.0, TrainerKind::Item, TEXT),
            energy(FILL.0),
        ]);
        Scenario::new(cards)
            .you(you.deck([FILL; 3]).prizes([FILL]))
            .opponent(Side::new().active(ACTIVE).deck([FILL; 3]).prizes([FILL]))
    }

    /// バトル場とベンチの両方に力の砂時計がある場面。公式では「なら」を行うときに確かめるので、
    /// 両方が働き、順番を選ぶ。互換モード（docs/design.md 7 章）では C++ 版と同じく働く前に確かめ、
    /// バトル場のものだけが働く。トラッシュに基本エネルギーが無ければ、互換モードではどちらも働かない。
    #[effect_test(
        "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、自分のトラッシュから基本エネルギーを1枚選び、そのポケモンにつけてよい。"
    )]
    fn compat_mode_checks_the_condition_before_triggering() {
        let side = |discard: Vec<CardId>| {
            Side::new()
                .active(pokemon(ACTIVE).tools([HOURGLASS]))
                .bench(pokemon(ACTIVE).tools([HOURGLASS]))
                .discard(discard)
        };
        let mut official = hourglass_game(side(vec![FILL]));
        official.end_turn();
        assert!(matches!(
            official.waiting(),
            (YOU, DecisionKind::TriggerOrder { .. })
        ));

        let mut compat = hourglass_scenario(side(vec![FILL]))
            .cabt_compatible()
            .build();
        compat.end_turn();
        assert!(matches!(
            compat.waiting(),
            (
                YOU,
                DecisionKind::EffectChoice {
                    prompt: EffectPrompt::Cards,
                    ..
                }
            )
        ));
        let energy_card = compat.state().zones(YOU).discard()[0];
        compat.choose(energy_card);
        assert_eq!(compat.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(compat.active(YOU).energies(), [energy_card]);

        let mut compat = hourglass_scenario(side(vec![NEST_BALL]))
            .cabt_compatible()
            .build();
        compat.end_turn();
        assert_eq!(compat.waiting(), (OPPONENT, DecisionKind::MainAction));
    }

    #[effect_test(
        "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、自分のトラッシュから基本エネルギーを1枚選び、そのポケモンにつけてよい。"
    )]
    fn attaches_basic_energy_from_discard_at_end_of_turn() {
        let mut game = hourglass_game(
            Side::new()
                .active(pokemon(ACTIVE).tools([HOURGLASS]))
                .discard([NEST_BALL, FILL]),
        );
        game.end_turn();
        let (player, kind) = game.waiting();
        assert_eq!(player, YOU);
        assert!(matches!(
            kind,
            DecisionKind::EffectChoice {
                prompt: EffectPrompt::Cards,
                ..
            }
        ));
        // 「よい」なので選ばなくてもよい。基本エネルギーでないカードは選べない。
        assert!(game.offers(Choice::Done));
        let trainer_card = game.state().zones(YOU).discard()[0];
        assert!(!game.offers(Choice::Card(trainer_card)));
        let energy_card = game.state().zones(YOU).discard()[1];
        game.choose(energy_card);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.active(YOU).energies(), [energy_card]);
        assert_eq!(game.ids(YOU, Zone::Discard), [NEST_BALL]);
    }

    #[effect_test(
        "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、自分のトラッシュから基本エネルギーを1枚選び、そのポケモンにつけてよい。"
    )]
    fn does_nothing_on_bench_or_on_opponents_turn() {
        let mut game = hourglass_game(
            Side::new()
                .active(ACTIVE)
                .bench(pokemon(ACTIVE).tools([HOURGLASS]))
                .discard([FILL]),
        );
        game.end_turn();
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert!(game.bench(YOU, 0).energies().is_empty());
        // 相手の番の終わりにも働かない。
        let mut game = hourglass_game(
            Side::new()
                .active(pokemon(ACTIVE).tools([HOURGLASS]))
                .discard([FILL]),
        );
        game.end_turn();
        game.done();
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Discard), [FILL]);
        game.end_turn();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    }
}

/// 山札やトラッシュから選んで手札に加えるグッズのテスト。
#[cfg(test)]
mod search_tests {
    use std::sync::Arc;

    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU};
    use ptcg_engine::{
        CardId, CardIdx, Choice, DecisionKind, EnergyType, Event, PokemonTag, PokemonTags, Stage,
        TrainerKind, Zone,
    };

    use crate::data::{BasicEnergy, CardData, Regulation};
    use crate::db::CardDb;
    use crate::testing::{basic, db, energy, trainer};

    const ACTIVE: CardId = CardId(1);
    /// ルールを持たない炎のたねポケモン。
    const MON: CardId = CardId(2);
    /// ポケモンex。
    const EX: CardId = CardId(3);
    /// メガシンカex。
    const MEGA: CardId = CardId(4);
    const FIGHTING: CardId = CardId(5);
    /// 闘の 1 進化ポケモン。
    const FIGHTING_STAGE1: CardId = CardId(6);
    const FIGHTING_ENERGY: CardId = CardId(7);
    const GRASS: CardId = CardId(8);
    const GRASS_ENERGY: CardId = CardId(9);
    const SUPPORTER: CardId = CardId(10);
    /// 基本炎エネルギー。
    const FILL: CardId = CardId(11);
    const ITEM: CardId = CardId(20);

    const HYPER_BALL: &str = "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
                              自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。";

    fn pokemon(id: CardId, energy_type: EnergyType, tags: &[PokemonTag]) -> CardData {
        let mut card = basic(id.0, &format!("ポケモン{}", id.0), 100);
        card.pokemon_type = energy_type;
        card.tags = PokemonTags::new(tags.iter().copied()).unwrap();
        CardData::Pokemon(card)
    }

    pub(super) fn basic_energy(id: CardId, energy_type: EnergyType, name: &str) -> CardData {
        CardData::BasicEnergy(BasicEnergy {
            id,
            name: name.to_owned(),
            expansion: "SV1S".to_owned(),
            regulations: vec![Regulation::Standard],
            energy_type,
        })
    }

    /// 効果文 `text` のグッズ [`ITEM`] と、条件の違うカードを集めたデータベース。
    fn cards(text: &str) -> Arc<CardDb> {
        let mut stage1 = basic(FIGHTING_STAGE1.0, "闘の1進化", 100);
        stage1.pokemon_type = EnergyType::Fighting;
        stage1.stage = Stage::Stage1;
        stage1.evolves_from = Some(format!("ポケモン{}", FIGHTING.0));
        db(vec![
            pokemon(ACTIVE, EnergyType::Fire, &[]),
            pokemon(MON, EnergyType::Fire, &[]),
            pokemon(EX, EnergyType::Fire, &[PokemonTag::Ex, PokemonTag::RuleBox]),
            pokemon(
                MEGA,
                EnergyType::Fire,
                &[PokemonTag::Ex, PokemonTag::MegaEx, PokemonTag::RuleBox],
            ),
            pokemon(FIGHTING, EnergyType::Fighting, &[]),
            CardData::Pokemon(stage1),
            basic_energy(FIGHTING_ENERGY, EnergyType::Fighting, "基本闘エネルギー"),
            pokemon(GRASS, EnergyType::Grass, &[]),
            basic_energy(GRASS_ENERGY, EnergyType::Grass, "基本草エネルギー"),
            trainer(SUPPORTER.0, TrainerKind::Supporter, "サポートの効果文"),
            energy(FILL.0),
            trainer(ITEM.0, TrainerKind::Item, text),
        ])
    }

    /// 手札に [`ITEM`] と `hand`、山札に `deck`（最初が上）、トラッシュに `discard` を置いた対戦。
    fn setup(text: &str, hand: &[CardId], deck: &[CardId], discard: &[CardId]) -> Game {
        let hand = [ITEM].into_iter().chain(hand.iter().copied());
        Scenario::new(cards(text))
            .you(
                Side::new()
                    .active(ACTIVE)
                    .hand(hand)
                    .deck(deck.iter().copied())
                    .discard(discard.iter().copied()),
            )
            .opponent(Side::new().active(ACTIVE).deck([FILL; 3]))
            .build()
    }

    /// 今の判断で選べるカードの ID。
    pub(super) fn offered(game: &mut Game) -> Vec<CardId> {
        let mut ids: Vec<CardId> = game
            .decision()
            .choices()
            .iter()
            .filter_map(|choice| {
                if let Choice::Card(card) = *choice {
                    Some(game.id_of(card))
                } else {
                    None
                }
            })
            .collect();
        ids.sort();
        ids
    }

    /// 選べるカードのうち、ID が `id` の最初の 1 枚。
    pub(super) fn offered_card(game: &mut Game, id: CardId) -> CardIdx {
        game.decision()
            .choices()
            .iter()
            .find_map(|choice| {
                if let Choice::Card(card) = *choice {
                    (game.id_of(card) == id).then_some(card)
                } else {
                    None
                }
            })
            .unwrap()
    }

    fn can_play(game: &mut Game) -> bool {
        let card = game.in_hand(YOU, ITEM);
        game.offers(Choice::Play { card })
    }

    /// 山札を切った数。
    pub(super) fn shuffles(game: &mut Game) -> usize {
        game.state_mut()
            .take_events()
            .events()
            .filter(|event| matches!(event, Event::DeckShuffled { .. }))
            .count()
    }

    /// `id` の手札のカードを、相手が知っているか。
    pub(super) fn opponent_knows(game: &Game, id: CardId) -> bool {
        let card = game.in_hand(YOU, id);
        game.state().card(card).unwrap().is_known_by(OPPONENT)
    }

    /// `game` でグッズを使い、選べるカードが `choices` であることを確かめて `take` を選ぶ。
    fn play_and_take(game: &mut Game, choices: &[CardId], take: CardId) {
        game.play(ITEM);
        assert_eq!(offered(game), choices);
        let card = offered_card(game, take);
        game.choose(card);
    }

    #[effect_test(
        "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
         自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。"
    )]
    fn hyper_ball_discards_two_then_searches_a_pokemon() {
        let mut game = setup(HYPER_BALL, &[FILL, GRASS_ENERGY], &[FILL, EX, FILL], &[]);
        game.state_mut().take_events();
        game.play(ITEM);
        assert!(matches!(
            game.waiting(),
            (YOU, DecisionKind::UseCost { .. })
        ));
        for id in [FILL, GRASS_ENERGY] {
            let card = game.in_hand(YOU, id);
            game.choose(card);
        }
        assert_eq!(offered(&mut game), [EX]);
        let ex = offered_card(&mut game, EX);
        game.choose(ex);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [EX]);
        assert!(opponent_knows(&game, EX));
        let mut discard = game.ids(YOU, Zone::Discard);
        discard.sort();
        assert_eq!(discard, [GRASS_ENERGY, FILL, ITEM]);
        assert_eq!(game.ids(YOU, Zone::Deck), [FILL, FILL]);
        assert_eq!(shuffles(&mut game), 1);

        // 手札がほかに 1 枚では払えない。
        let mut game = game_with(HYPER_BALL, &[FILL], &[MON]);
        assert!(!can_play(&mut game));
        // 山札が無ければ、何も変わらないので使えない（上級ガイド p.9）。
        let mut game = game_with(HYPER_BALL, &[FILL, FILL], &[]);
        assert!(!can_play(&mut game));
    }

    fn game_with(text: &str, hand: &[CardId], deck: &[CardId]) -> Game {
        setup(text, hand, deck, &[])
    }

    /// 山札に条件に合うカードが無くても、山札の中身は見えないので使え、0 枚を選んで山札を切って終わる
    /// （上級ガイド p.16）。
    #[test]
    fn deck_search_is_playable_without_a_match_and_may_take_nothing() {
        let mut game = game_with(HYPER_BALL, &[FILL, FILL], &[FILL, FILL]);
        game.state_mut().take_events();
        assert!(can_play(&mut game));
        game.play(ITEM);
        for _ in 0..2 {
            let card = game.in_hand(YOU, FILL);
            game.choose(card);
        }
        // 選べるカードが無いので、判断を出さずに終える。
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert!(game.ids(YOU, Zone::Hand).is_empty());
        assert_eq!(shuffles(&mut game), 1);
    }

    #[effect_test(
        "自分の山札からポケモン（「ルールを持つポケモン」をのぞく）を1枚選び、相手に見せて、手札に加える。\
         そして山札を切る。"
    )]
    fn poke_pad_takes_a_pokemon_without_a_rule() {
        let text = "自分の山札からポケモン（「ルールを持つポケモン」をのぞく）を1枚選び、相手に見せて、\
                    手札に加える。そして山札を切る。";
        let mut game = game_with(text, &[], &[EX, MEGA, MON, FILL, FIGHTING_STAGE1]);
        play_and_take(&mut game, &[MON, FIGHTING_STAGE1], MON);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [MON]);
        assert!(opponent_knows(&game, MON));
    }

    #[effect_test(
        "自分の山札から闘タイプのたねポケモンまたは「基本闘エネルギー」を1枚選び、相手に見せて、\
         手札に加える。そして山札を切る。"
    )]
    fn fight_gong_takes_a_basic_fighting_pokemon_or_energy() {
        let text = "自分の山札から闘タイプのたねポケモンまたは「基本闘エネルギー」を1枚選び、相手に見せて、\
                    手札に加える。そして山札を切る。";
        let deck = [FIGHTING, FIGHTING_STAGE1, FIGHTING_ENERGY, MON, FILL];
        let mut game = game_with(text, &[], &deck);
        play_and_take(&mut game, &[FIGHTING, FIGHTING_ENERGY], FIGHTING_ENERGY);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [FIGHTING_ENERGY]);
        assert!(opponent_knows(&game, FIGHTING_ENERGY));
    }

    #[effect_test(
        "自分の山札から「メガシンカex」を1枚選び、相手に見せて、手札に加える。そして山札を切る。"
    )]
    fn mega_signal_takes_a_mega_evolution_ex() {
        let text = "自分の山札から「メガシンカex」を1枚選び、相手に見せて、手札に加える。そして山札を切る。";
        let mut game = game_with(text, &[], &[EX, MON, MEGA]);
        play_and_take(&mut game, &[MEGA], MEGA);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [MEGA]);
        assert!(opponent_knows(&game, MEGA));
    }

    #[effect_test(
        "自分の山札を下から7枚見て、その中からポケモンを1枚選び、相手に見せて、手札に加える。\
         残りのカードは山札にもどして切る。"
    )]
    fn dark_ball_looks_at_the_bottom_seven() {
        let text = "自分の山札を下から7枚見て、その中からポケモンを1枚選び、相手に見せて、手札に加える。\
                    残りのカードは山札にもどして切る。";
        // いちばん上の EX は見ない。
        let deck = [EX, GRASS, FILL, FILL, FILL, FILL, FILL, MON];
        let mut game = game_with(text, &[], &deck);
        game.state_mut().take_events();
        play_and_take(&mut game, &[MON, GRASS], GRASS);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [GRASS]);
        assert!(opponent_knows(&game, GRASS));
        assert_eq!(game.ids(YOU, Zone::Deck).len(), 7);
        assert_eq!(shuffles(&mut game), 1);
    }

    #[effect_test(
        "自分の山札を上から7枚見て、その中からサポートを1枚選び、相手に見せて、手札に加える。\
         残りのカードは山札にもどして切る。"
    )]
    fn poke_gear_takes_a_supporter_from_the_top_seven() {
        let text = "自分の山札を上から7枚見て、その中からサポートを1枚選び、相手に見せて、手札に加える。\
                    残りのカードは山札にもどして切る。";
        let deck = [MON, FILL, FILL, SUPPORTER, FILL, FILL, FILL];
        let mut game = game_with(text, &[], &deck);
        play_and_take(&mut game, &[SUPPORTER], SUPPORTER);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [SUPPORTER]);
        assert!(opponent_knows(&game, SUPPORTER));

        // 8 枚目のサポートは見ない。見た中に無ければ、選ばずに終え、山札を切る。
        let deck = [MON, FILL, FILL, FILL, FILL, FILL, FILL, SUPPORTER];
        let mut game = game_with(text, &[], &deck);
        game.state_mut().take_events();
        game.play(ITEM);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert!(game.ids(YOU, Zone::Hand).is_empty());
        assert_eq!(shuffles(&mut game), 1);
    }

    #[effect_test(
        "自分の山札を上から7枚見て、その中から草ポケモンと「基本草エネルギー」を合計2枚まで選び、\
         相手に見せて、手札に加える。残りのカードは山札にもどして切る。"
    )]
    fn bug_catching_set_takes_up_to_two_grass_cards() {
        let text = "自分の山札を上から7枚見て、その中から草ポケモンと「基本草エネルギー」を合計2枚まで選び、\
                    相手に見せて、手札に加える。残りのカードは山札にもどして切る。";
        let deck = [GRASS_ENERGY, MON, GRASS, FILL];
        let mut game = game_with(text, &[], &deck);
        play_and_take(&mut game, &[GRASS, GRASS_ENERGY], GRASS);
        let energy = offered_card(&mut game, GRASS_ENERGY);
        game.choose(energy);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        let mut hand = game.ids(YOU, Zone::Hand);
        hand.sort();
        assert_eq!(hand, [GRASS, GRASS_ENERGY]);
        assert!(opponent_knows(&game, GRASS) && opponent_knows(&game, GRASS_ENERGY));

        // 2 枚までなので、1 枚で終えてもよい。
        let mut game = game_with(text, &[], &deck);
        play_and_take(&mut game, &[GRASS, GRASS_ENERGY], GRASS);
        game.done();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [GRASS]);
    }

    #[effect_test(
        "自分のトラッシュからポケモンまたは基本エネルギーを1枚選び、相手に見せて、手札に加える。"
    )]
    fn night_stretcher_takes_a_pokemon_or_basic_energy_from_discard() {
        let text = "自分のトラッシュからポケモンまたは基本エネルギーを1枚選び、相手に見せて、手札に加える。";
        let mut game = setup(text, &[], &[FILL], &[SUPPORTER, MON, FIGHTING_ENERGY]);
        game.state_mut().take_events();
        play_and_take(&mut game, &[MON, FIGHTING_ENERGY], MON);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [MON]);
        assert!(opponent_knows(&game, MON));
        // 山札は見ないので切らない。
        assert_eq!(shuffles(&mut game), 0);

        // トラッシュは見えるので、合うカードが無ければ使えない。
        let mut game = setup(text, &[], &[FILL], &[SUPPORTER]);
        assert!(!can_play(&mut game));
    }
}

/// ベンチに出すグッズと、種類ごとに選ぶトレーナーズのテスト（#120）。
#[cfg(test)]
mod bench_and_kinds_tests {
    use std::sync::Arc;

    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU};
    use ptcg_engine::{CardId, Choice, DecisionKind, EnergyType, Stage, TrainerKind, Zone};

    use super::search_tests::{basic_energy, offered, offered_card, opponent_knows, shuffles};
    use crate::data::{CardData, Pokemon};
    use crate::db::CardDb;
    use crate::testing::{basic, db, energy, trainer};

    const ACTIVE: CardId = CardId(1);
    /// HP 70 のたねポケモン。
    const HP70: CardId = CardId(2);
    /// HP 60 のたねポケモン。
    const HP60: CardId = CardId(3);
    /// HP 80 のたねポケモン。
    const HP80: CardId = CardId(4);
    /// HP 70 の 1 進化ポケモン。
    const STAGE1: CardId = CardId(5);
    const STAGE2: CardId = CardId(6);
    /// 基本炎エネルギー。
    const FIRE: CardId = CardId(7);
    const WATER: CardId = CardId(8);
    const ITEM: CardId = CardId(9);
    const TOOL: CardId = CardId(10);
    const SUPPORTER: CardId = CardId(11);
    const STADIUM: CardId = CardId(12);
    const CARD: CardId = CardId(20);

    const POFFIN: &str = "自分の山札から、HPが「70」以下のたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。";
    const CARRY: &str =
        "自分の山札からたねポケモンを好きなだけ選び、ベンチに出す。そして山札を切る。";
    const DAWN: &str = "自分の山札から「たねポケモン」「1進化ポケモン」「2進化ポケモン」を1枚ずつ選び、\
                        相手に見せて、手札に加える。そして山札を切る。";
    const SECRET_BOX: &str = "このカードは、自分の手札を3枚トラッシュしなければ使えない。\
                              自分の山札から「グッズ」「ポケモンのどうぐ」「サポート」「スタジアム」を\
                              1枚ずつ選び、相手に見せて、手札に加える。そして山札を切る。";
    const LAMBDA: &str =
        "自分の山札からトレーナーズを1枚選び、相手に見せて、手札に加える。そして山札を切る。";
    const CARMINE: &str = "自分の山札から、それぞれちがうタイプの基本エネルギーを2枚まで選び、相手に見せて、\
                           どちらか1枚を手札に加え、残りのエネルギーを自分のポケモンにつける。\
                           そして山札を切る。";

    /// 効果文 `text` の `kind` のトレーナーズ [`CARD`] と、条件の違うカードを集めたデータベース。
    fn cards(kind: TrainerKind, text: &str) -> Arc<CardDb> {
        let stage1 = Pokemon {
            stage: Stage::Stage1,
            evolves_from: Some("HP70".to_owned()),
            ..basic(STAGE1.0, "1進化", 70)
        };
        let stage2 = Pokemon {
            stage: Stage::Stage2,
            evolves_from: Some("1進化".to_owned()),
            ..basic(STAGE2.0, "2進化", 150)
        };
        db(vec![
            CardData::Pokemon(basic(ACTIVE.0, "バトル", 100)),
            CardData::Pokemon(basic(HP70.0, "HP70", 70)),
            CardData::Pokemon(basic(HP60.0, "HP60", 60)),
            CardData::Pokemon(basic(HP80.0, "HP80", 80)),
            CardData::Pokemon(stage1),
            CardData::Pokemon(stage2),
            energy(FIRE.0),
            basic_energy(WATER, EnergyType::Water, "基本水エネルギー"),
            trainer(ITEM.0, TrainerKind::Item, "グッズの効果文"),
            trainer(TOOL.0, TrainerKind::Tool, "どうぐの効果文"),
            trainer(SUPPORTER.0, TrainerKind::Supporter, "サポートの効果文"),
            trainer(STADIUM.0, TrainerKind::Stadium, "スタジアムの効果文"),
            trainer(CARD.0, kind, text),
        ])
    }

    /// 手札に [`CARD`] と `hand`、ベンチに `bench`、山札に `deck`（最初が上）を置いた対戦。
    fn setup(
        kind: TrainerKind,
        text: &str,
        hand: &[CardId],
        bench: usize,
        deck: &[CardId],
    ) -> Game {
        let mut you = Side::new()
            .active(ACTIVE)
            .hand([CARD].into_iter().chain(hand.iter().copied()))
            .deck(deck.iter().copied());
        for _ in 0..bench {
            you = you.bench(ACTIVE);
        }
        let mut game = Scenario::new(cards(kind, text))
            .you(you)
            .opponent(Side::new().active(ACTIVE).deck([FIRE; 3]))
            .build();
        game.state_mut().take_events();
        game
    }

    fn can_play(game: &mut Game) -> bool {
        let card = game.in_hand(YOU, CARD);
        game.offers(Choice::Play { card })
    }

    fn take(game: &mut Game, id: CardId) {
        let card = offered_card(game, id);
        game.choose(card);
    }

    fn sorted(mut ids: Vec<CardId>) -> Vec<CardId> {
        ids.sort();
        ids
    }

    /// ベンチのポケモンの ID。
    fn bench_ids(game: &Game) -> Vec<CardId> {
        let bench = game.state().zones(YOU).bench();
        sorted(
            bench
                .iter()
                .map(|pokemon| game.id_of(pokemon.card()))
                .collect(),
        )
    }

    #[effect_test(
        "自分の山札から、HPが「70」以下のたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。"
    )]
    fn poffin_benches_up_to_two_basic_pokemon_with_hp_70_or_less() {
        let deck = [HP80, HP70, STAGE1, HP60, FIRE];
        let mut game = setup(TrainerKind::Item, POFFIN, &[], 0, &deck);
        game.play(CARD);
        // HP 80 のたねポケモンと、HP 70 の 1 進化ポケモンは選べない。
        assert_eq!(offered(&mut game), [HP70, HP60]);
        take(&mut game, HP70);
        take(&mut game, HP60);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(bench_ids(&game), [HP70, HP60]);
        assert_eq!(sorted(game.ids(YOU, Zone::Deck)), [HP80, STAGE1, FIRE]);
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
        assert_eq!(shuffles(&mut game), 1);

        // 2 枚までなので、1 枚で終えてもよい。
        let mut game = setup(TrainerKind::Item, POFFIN, &[], 0, &deck);
        game.play(CARD);
        take(&mut game, HP60);
        game.done();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(bench_ids(&game), [HP60]);
    }

    #[effect_test(
        "自分の山札から、HPが「70」以下のたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。"
    )]
    fn poffin_benches_only_as_many_as_there_is_room_for() {
        // ベンチの空きが 1 なら、1 枚しか選べない。
        let mut game = setup(TrainerKind::Item, POFFIN, &[], 4, &[HP70, HP60]);
        game.play(CARD);
        take(&mut game, HP70);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.state().zones(YOU).bench().len(), 5);
        assert_eq!(game.ids(YOU, Zone::Deck), [HP60]);
        // 空きが無ければ使えない（上級ガイド p.31）。
        let mut game = setup(TrainerKind::Item, POFFIN, &[], 5, &[HP70]);
        assert!(!can_play(&mut game));
    }

    /// 合うポケモンが山札に無くても、山札の中身は見えないので使え、山札を切って終わる。
    #[effect_test(
        "自分の山札から、HPが「70」以下のたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。"
    )]
    fn poffin_is_playable_without_a_match_in_the_deck() {
        let mut game = setup(TrainerKind::Item, POFFIN, &[], 0, &[HP80, FIRE]);
        assert!(can_play(&mut game));
        game.play(CARD);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert!(game.state().zones(YOU).bench().is_empty());
        assert_eq!(shuffles(&mut game), 1);
    }

    #[effect_test("自分の山札からたねポケモンを好きなだけ選び、ベンチに出す。そして山札を切る。")]
    fn precious_carry_benches_any_number_of_basic_pokemon() {
        let deck = [HP80, STAGE1, HP70, FIRE, HP60];
        let mut game = setup(TrainerKind::Item, CARRY, &[], 0, &deck);
        game.play(CARD);
        assert_eq!(offered(&mut game), [HP70, HP60, HP80]);
        for id in [HP80, HP70, HP60] {
            take(&mut game, id);
        }
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(bench_ids(&game), [HP70, HP60, HP80]);
        assert_eq!(sorted(game.ids(YOU, Zone::Deck)), [STAGE1, FIRE]);
        assert_eq!(shuffles(&mut game), 1);

        // 好きなだけなので、途中で終えてもよい。
        let mut game = setup(TrainerKind::Item, CARRY, &[], 0, &deck);
        game.play(CARD);
        take(&mut game, HP80);
        game.done();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(bench_ids(&game), [HP80]);
    }

    #[effect_test("自分の山札からたねポケモンを好きなだけ選び、ベンチに出す。そして山札を切る。")]
    fn precious_carry_fills_only_the_bench_room() {
        let mut game = setup(TrainerKind::Item, CARRY, &[], 3, &[HP70, HP60, HP80]);
        game.play(CARD);
        take(&mut game, HP70);
        take(&mut game, HP80);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.state().zones(YOU).bench().len(), 5);
        assert_eq!(game.ids(YOU, Zone::Deck), [HP60]);
        let mut game = setup(TrainerKind::Item, CARRY, &[], 5, &[HP70]);
        assert!(!can_play(&mut game));
    }

    #[effect_test(
        "自分の山札から「たねポケモン」「1進化ポケモン」「2進化ポケモン」を1枚ずつ選び、\
         相手に見せて、手札に加える。そして山札を切る。"
    )]
    fn dawn_takes_one_pokemon_of_each_stage() {
        let deck = [STAGE2, HP70, FIRE, STAGE1, HP80];
        let mut game = setup(TrainerKind::Supporter, DAWN, &[], 0, &deck);
        game.play(CARD);
        assert_eq!(offered(&mut game), [HP70, HP80]);
        take(&mut game, HP80);
        assert_eq!(offered(&mut game), [STAGE1]);
        take(&mut game, STAGE1);
        assert_eq!(offered(&mut game), [STAGE2]);
        take(&mut game, STAGE2);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(sorted(game.ids(YOU, Zone::Hand)), [HP80, STAGE1, STAGE2]);
        for id in [HP80, STAGE1, STAGE2] {
            assert!(opponent_knows(&game, id));
        }
        assert_eq!(sorted(game.ids(YOU, Zone::Deck)), [HP70, FIRE]);
        assert_eq!(shuffles(&mut game), 1);
    }

    #[effect_test(
        "自分の山札から「たねポケモン」「1進化ポケモン」「2進化ポケモン」を1枚ずつ選び、\
         相手に見せて、手札に加える。そして山札を切る。"
    )]
    fn dawn_skips_the_stages_missing_from_the_deck() {
        // たねポケモンと 2 進化ポケモンが無い。
        let mut game = setup(TrainerKind::Supporter, DAWN, &[], 0, &[FIRE, STAGE1]);
        game.play(CARD);
        assert_eq!(offered(&mut game), [STAGE1]);
        // 山札から条件つきで選ぶので、選ばなくてもよい（上級ガイド p.16）。
        assert!(game.offers(Choice::Done));
        take(&mut game, STAGE1);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [STAGE1]);

        // ポケモンが 1 枚も無くても、山札の中身は見えないので使える。
        let mut game = setup(TrainerKind::Supporter, DAWN, &[], 0, &[FIRE]);
        assert!(can_play(&mut game));
        game.play(CARD);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert!(game.ids(YOU, Zone::Hand).is_empty());
        assert_eq!(shuffles(&mut game), 1);
    }

    #[effect_test(
        "このカードは、自分の手札を3枚トラッシュしなければ使えない。\
         自分の山札から「グッズ」「ポケモンのどうぐ」「サポート」「スタジアム」を1枚ずつ選び、\
         相手に見せて、手札に加える。そして山札を切る。"
    )]
    fn secret_box_discards_three_then_takes_one_trainer_of_each_kind() {
        let deck = [STADIUM, HP70, SUPPORTER, ITEM, TOOL, ITEM];
        let mut game = setup(
            TrainerKind::Item,
            SECRET_BOX,
            &[FIRE, FIRE, WATER],
            0,
            &deck,
        );
        game.play(CARD);
        assert!(matches!(
            game.waiting(),
            (YOU, DecisionKind::UseCost { .. })
        ));
        for id in [FIRE, FIRE, WATER] {
            let card = game.in_hand(YOU, id);
            game.choose(card);
        }
        for id in [ITEM, TOOL, SUPPORTER, STADIUM] {
            assert_eq!(offered(&mut game), [id]);
            take(&mut game, id);
        }
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(
            sorted(game.ids(YOU, Zone::Hand)),
            [ITEM, TOOL, SUPPORTER, STADIUM]
        );
        for id in [ITEM, TOOL, SUPPORTER, STADIUM] {
            assert!(opponent_knows(&game, id));
        }
        assert_eq!(sorted(game.ids(YOU, Zone::Deck)), [HP70, ITEM]);
        assert_eq!(
            sorted(game.ids(YOU, Zone::Discard)),
            [FIRE, FIRE, WATER, CARD]
        );
        assert_eq!(shuffles(&mut game), 1);
    }

    #[effect_test(
        "このカードは、自分の手札を3枚トラッシュしなければ使えない。\
         自分の山札から「グッズ」「ポケモンのどうぐ」「サポート」「スタジアム」を1枚ずつ選び、\
         相手に見せて、手札に加える。そして山札を切る。"
    )]
    fn secret_box_skips_missing_kinds_and_needs_three_cards_to_discard() {
        let mut game = setup(
            TrainerKind::Item,
            SECRET_BOX,
            &[FIRE; 3],
            0,
            &[SUPPORTER, FIRE],
        );
        game.play(CARD);
        for _ in 0..3 {
            let card = game.in_hand(YOU, FIRE);
            game.choose(card);
        }
        // グッズ、どうぐ、スタジアムは山札に無いので、サポートだけを選ぶ。
        assert_eq!(offered(&mut game), [SUPPORTER]);
        take(&mut game, SUPPORTER);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [SUPPORTER]);

        // 手札がほかに 2 枚では払えない。
        let mut game = setup(TrainerKind::Item, SECRET_BOX, &[FIRE; 2], 0, &[SUPPORTER]);
        assert!(!can_play(&mut game));
    }

    #[effect_test(
        "自分の山札からトレーナーズを1枚選び、相手に見せて、手札に加える。そして山札を切る。"
    )]
    fn lambda_takes_any_trainer() {
        let deck = [HP70, FIRE, ITEM, SUPPORTER, TOOL, STADIUM];
        let mut game = setup(TrainerKind::Supporter, LAMBDA, &[], 0, &deck);
        game.play(CARD);
        assert_eq!(offered(&mut game), [ITEM, TOOL, SUPPORTER, STADIUM]);
        take(&mut game, STADIUM);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [STADIUM]);
        assert!(opponent_knows(&game, STADIUM));
        assert_eq!(shuffles(&mut game), 1);
    }

    #[effect_test(
        "自分の山札から、それぞれちがうタイプの基本エネルギーを2枚まで選び、相手に見せて、\
         どちらか1枚を手札に加え、残りのエネルギーを自分のポケモンにつける。そして山札を切る。"
    )]
    fn carmine_puts_one_energy_in_hand_and_attaches_the_other() {
        let mut game = setup(
            TrainerKind::Supporter,
            CARMINE,
            &[],
            1,
            &[FIRE, HP70, WATER, FIRE],
        );
        game.play(CARD);
        assert_eq!(offered(&mut game), [FIRE, WATER]);
        take(&mut game, FIRE);
        // 炎を選んだので、ほかの炎は選べない。
        assert_eq!(offered(&mut game), [WATER]);
        take(&mut game, WATER);
        // 手札に加えるほうを選ぶ前に、選んだ 2 枚を相手に見せる。
        assert_eq!(offered(&mut game), [FIRE, WATER]);
        for id in [FIRE, WATER] {
            let card = offered_card(&mut game, id);
            assert!(game.state().card(card).unwrap().is_known_by(OPPONENT));
        }
        take(&mut game, WATER);
        // つけるポケモンを選ぶ。
        let benched = game.bench(YOU, 0).card();
        game.choose(benched);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [WATER]);
        assert!(opponent_knows(&game, WATER));
        let attached = game.bench(YOU, 0).energies();
        assert_eq!(attached.len(), 1);
        assert_eq!(game.id_of(attached[0]), FIRE);
        assert!(game.active(YOU).energies().is_empty());
        assert_eq!(sorted(game.ids(YOU, Zone::Deck)), [HP70, FIRE]);
        assert_eq!(shuffles(&mut game), 1);
    }

    #[effect_test(
        "自分の山札から、それぞれちがうタイプの基本エネルギーを2枚まで選び、相手に見せて、\
         どちらか1枚を手札に加え、残りのエネルギーを自分のポケモンにつける。そして山札を切る。"
    )]
    fn carmine_with_one_type_puts_the_energy_in_hand() {
        // 山札の基本エネルギーが 1 つのタイプだけなら、1 枚しか選べず、それを手札に加える。
        let mut game = setup(TrainerKind::Supporter, CARMINE, &[], 0, &[FIRE, FIRE, HP70]);
        game.play(CARD);
        assert_eq!(offered(&mut game), [FIRE]);
        take(&mut game, FIRE);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [FIRE]);
        assert!(opponent_knows(&game, FIRE));
        assert!(game.active(YOU).energies().is_empty());

        // 2 つのタイプがあっても、1 枚で終えてよい。
        let mut game = setup(TrainerKind::Supporter, CARMINE, &[], 0, &[FIRE, WATER]);
        game.play(CARD);
        take(&mut game, WATER);
        game.done();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [WATER]);
        assert!(game.active(YOU).energies().is_empty());
    }

    #[effect_test(
        "自分の山札から、それぞれちがうタイプの基本エネルギーを2枚まで選び、相手に見せて、\
         どちらか1枚を手札に加え、残りのエネルギーを自分のポケモンにつける。そして山札を切る。"
    )]
    fn carmine_is_playable_without_basic_energy_in_the_deck() {
        let mut game = setup(TrainerKind::Supporter, CARMINE, &[], 0, &[HP70, ITEM]);
        assert!(can_play(&mut game));
        game.play(CARD);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert!(game.ids(YOU, Zone::Hand).is_empty());
        assert_eq!(shuffles(&mut game), 1);
        // 山札が無ければ、何も変わらないので使えない。
        let mut game = setup(TrainerKind::Supporter, CARMINE, &[], 0, &[]);
        assert!(!can_play(&mut game));
    }
}

/// 入れ替え、エネルギーのトラッシュ、回復、ふしぎなアメのテスト（#122）。
#[cfg(test)]
mod field_tests {
    use std::sync::Arc;

    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
    use ptcg_engine::{
        CardId, Choice, CoinFace, DecisionKind, PokemonTag, PokemonTags, Stage, TrainerKind, Zone,
    };

    use crate::data::{CardData, Pokemon};
    use crate::db::CardDb;
    use crate::testing::{basic, db, energy, trainer};

    const ACTIVE: CardId = CardId(1);
    const BENCHED: CardId = CardId(2);
    const OTHER: CardId = CardId(3);
    const FILL: CardId = CardId(4);
    const CARD: CardId = CardId(5);
    const MEGA: CardId = CardId(6);
    const STAGE1: CardId = CardId(7);
    const STAGE2: CardId = CardId(8);

    const BOSS: &str = "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";
    const SWITCH: &str = "自分のバトルポケモンをベンチポケモンと入れ替える。";
    const HAMMER: &str = "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを1個選び、トラッシュする。";
    const KINDNESS: &str = "自分の「メガシンカex」1匹のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべて手札にもどす。";
    const CANDY: &str = "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）";

    /// `text` のトレーナーズ（ID は [`CARD`]）と、試すためのポケモンとエネルギー。
    fn cards(kind: TrainerKind, text: &str) -> Arc<CardDb> {
        let mut mega = basic(MEGA.0, "メガのポケモン", 300);
        mega.tags =
            PokemonTags::new([PokemonTag::RuleBox, PokemonTag::Ex, PokemonTag::MegaEx]).unwrap();
        let stage1 = Pokemon {
            stage: Stage::Stage1,
            evolves_from: Some("バトルのポケモン".to_owned()),
            ..basic(STAGE1.0, "1進化のポケモン", 100)
        };
        let stage2 = Pokemon {
            stage: Stage::Stage2,
            evolves_from: Some("1進化のポケモン".to_owned()),
            ..basic(STAGE2.0, "2進化のポケモン", 150)
        };
        db(vec![
            CardData::Pokemon(basic(ACTIVE.0, "バトルのポケモン", 100)),
            CardData::Pokemon(basic(BENCHED.0, "ベンチのポケモン", 60)),
            CardData::Pokemon(basic(OTHER.0, "ほかのポケモン", 60)),
            energy(FILL.0),
            trainer(CARD.0, kind, text),
            CardData::Pokemon(mega),
            CardData::Pokemon(stage1),
            CardData::Pokemon(stage2),
        ])
    }

    fn playable(game: &mut Game) -> bool {
        let card = game.in_hand(YOU, CARD);
        game.offers(Choice::Play { card })
    }

    #[effect_test("相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。")]
    fn boss_switches_in_the_chosen_opponent_bench_pokemon() {
        let mut game = Scenario::new(cards(TrainerKind::Supporter, BOSS))
            .you(Side::new().active(ACTIVE).hand([CARD]))
            .opponent(Side::new().active(ACTIVE).bench(BENCHED).bench(OTHER))
            .build();
        let old = game.active(OPPONENT).card();
        let chosen = game.bench(OPPONENT, 1).card();
        game.play(CARD);
        assert_eq!(game.waiting().0, YOU);
        game.choose(chosen);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.active(OPPONENT).card(), chosen);
        assert_eq!(game.bench(OPPONENT, 1).card(), old);
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
    }

    #[effect_test("相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。")]
    fn boss_cannot_be_played_without_opponent_bench() {
        let mut game = Scenario::new(cards(TrainerKind::Supporter, BOSS))
            .you(Side::new().active(ACTIVE).bench(BENCHED).hand([CARD]))
            .opponent(Side::new().active(ACTIVE))
            .build();
        assert!(!playable(&mut game));
    }

    #[effect_test("自分のバトルポケモンをベンチポケモンと入れ替える。")]
    fn switch_puts_the_chosen_own_bench_pokemon_into_active() {
        let mut game = Scenario::new(cards(TrainerKind::Item, SWITCH))
            .you(
                Side::new()
                    .active(ACTIVE)
                    .bench(BENCHED)
                    .bench(OTHER)
                    .hand([CARD]),
            )
            .opponent(Side::new().active(ACTIVE).bench(BENCHED))
            .build();
        let old = game.active(YOU).card();
        let chosen = game.bench(YOU, 1).card();
        game.play(CARD);
        assert_eq!(game.waiting().0, YOU);
        game.choose(chosen);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.active(YOU).card(), chosen);
        assert_eq!(game.bench(YOU, 1).card(), old);
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
        // 相手の場は変わらない。
        assert_eq!(game.id_of(game.active(OPPONENT).card()), ACTIVE);
    }

    #[effect_test("自分のバトルポケモンをベンチポケモンと入れ替える。")]
    fn switch_cannot_be_played_without_own_bench() {
        let mut game = Scenario::new(cards(TrainerKind::Item, SWITCH))
            .you(Side::new().active(ACTIVE).hand([CARD]))
            .opponent(Side::new().active(ACTIVE).bench(BENCHED))
            .build();
        assert!(!playable(&mut game));
    }

    fn hammer_game(coin: CoinFace) -> Game {
        Scenario::new(cards(TrainerKind::Item, HAMMER))
            .you(Side::new().active(ACTIVE).hand([CARD]))
            .opponent(
                Side::new()
                    .active(pokemon(ACTIVE).energies([FILL]))
                    .bench(pokemon(BENCHED).energies([FILL])),
            )
            .coins([coin])
            .build()
    }

    #[effect_test(
        "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを1個選び、トラッシュする。"
    )]
    fn hammer_discards_a_chosen_energy_from_any_opponent_pokemon_on_heads() {
        let mut game = hammer_game(CoinFace::Heads);
        let on_bench = game.bench(OPPONENT, 0).energies()[0];
        let on_active = game.active(OPPONENT).energies()[0];
        game.play(CARD);
        assert_eq!(game.waiting().0, YOU);
        assert!(game.offers(Choice::Card(on_active)));
        game.choose(on_bench);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert!(game.bench(OPPONENT, 0).energies().is_empty());
        assert_eq!(game.active(OPPONENT).energies(), [on_active]);
        assert_eq!(game.ids(OPPONENT, Zone::Discard), [FILL]);
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
    }

    #[effect_test(
        "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを1個選び、トラッシュする。"
    )]
    fn hammer_does_nothing_on_tails() {
        let mut game = hammer_game(CoinFace::Tails);
        game.play(CARD);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.active(OPPONENT).energies().len(), 1);
        assert_eq!(game.bench(OPPONENT, 0).energies().len(), 1);
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
    }

    #[effect_test(
        "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを1個選び、トラッシュする。"
    )]
    fn hammer_cannot_be_played_without_opponent_energy() {
        // 自分のポケモンのエネルギーは選べない。
        let mut game = Scenario::new(cards(TrainerKind::Item, HAMMER))
            .you(
                Side::new()
                    .active(pokemon(ACTIVE).energies([FILL]))
                    .hand([CARD]),
            )
            .opponent(Side::new().active(ACTIVE).bench(BENCHED))
            .build();
        assert!(!playable(&mut game));
    }

    fn kindness_game() -> Game {
        Scenario::new(cards(TrainerKind::Supporter, KINDNESS))
            .you(
                Side::new()
                    .active(pokemon(MEGA).energies([FILL, FILL]).counters(12))
                    .bench(pokemon(MEGA).energies([FILL]))
                    .bench(pokemon(BENCHED).counters(3))
                    .hand([CARD]),
            )
            .opponent(Side::new().active(ACTIVE))
            .build()
    }

    #[effect_test(
        "自分の「メガシンカex」1匹のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべて手札にもどす。"
    )]
    fn kindness_heals_a_mega_ex_fully_and_returns_its_energy_to_hand() {
        let mut game = kindness_game();
        let mega = game.active(YOU).card();
        let not_mega = game.bench(YOU, 1).card();
        game.play(CARD);
        assert!(!game.offers(Choice::Card(not_mega)));
        game.choose(mega);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.active(YOU).damage_counters().0, 0);
        assert!(game.active(YOU).energies().is_empty());
        assert_eq!(game.ids(YOU, Zone::Hand), [FILL, FILL]);
        // ほかのポケモンは変わらない。
        assert_eq!(game.bench(YOU, 0).energies().len(), 1);
        assert_eq!(game.bench(YOU, 1).damage_counters().0, 3);
    }

    #[effect_test(
        "自分の「メガシンカex」1匹のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべて手札にもどす。"
    )]
    fn kindness_cannot_choose_an_undamaged_mega_ex() {
        let mut game = kindness_game();
        let damaged = game.active(YOU).card();
        game.play(CARD);
        // 無傷のメガシンカexと、ダメカンののったメガシンカexでないポケモンは選べない。
        assert_eq!(choices(&mut game), [Choice::Card(damaged)]);
    }

    #[effect_test(
        "自分の「メガシンカex」1匹のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべて手札にもどす。"
    )]
    fn kindness_cannot_be_played_without_a_damaged_mega_ex() {
        let mut game = Scenario::new(cards(TrainerKind::Supporter, KINDNESS))
            .you(
                Side::new()
                    .active(pokemon(MEGA).energies([FILL]))
                    .bench(pokemon(BENCHED).counters(3))
                    .hand([CARD]),
            )
            .opponent(Side::new().active(ACTIVE))
            .build();
        assert!(!playable(&mut game));
    }

    fn candy_game(turn: u32, you: Side) -> Game {
        Scenario::new(cards(TrainerKind::Item, CANDY))
            .you(you)
            .opponent(Side::new().active(ACTIVE))
            .turn(turn)
            .build()
    }

    fn choices(game: &mut Game) -> Vec<Choice> {
        game.decision().choices().to_vec()
    }

    #[effect_test(
        "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）"
    )]
    fn candy_evolves_a_basic_pokemon_into_stage2() {
        let mut game = candy_game(
            3,
            Side::new()
                .active(OTHER)
                .bench(ACTIVE)
                .hand([CARD, STAGE1, STAGE2]),
        );
        let basic = game.bench(YOU, 0).card();
        let stage2 = game.in_hand(YOU, STAGE2);
        game.play(CARD);
        // 1 進化のカードは選べない。
        assert_eq!(choices(&mut game), [Choice::Card(stage2), Choice::Done]);
        game.choose(stage2);
        assert_eq!(choices(&mut game), [Choice::Card(basic)]);
        game.choose(basic);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        let evolved = game.bench(YOU, 0);
        assert_eq!(evolved.card(), stage2);
        assert_eq!(evolved.evolved_from(), [basic]);
        assert_eq!(game.ids(YOU, Zone::Hand), [STAGE1]);
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
    }

    #[effect_test(
        "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）"
    )]
    fn candy_cannot_be_played_on_the_first_turns() {
        for turn in [1, 2] {
            let mut game = candy_game(turn, Side::new().active(ACTIVE).hand([CARD, STAGE2]));
            assert!(!playable(&mut game), "{turn} 番目の番");
        }
    }

    #[effect_test(
        "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）"
    )]
    fn candy_skips_pokemon_put_into_play_this_turn() {
        let mut game = candy_game(4, Side::new().active(OTHER).hand([CARD, STAGE2, ACTIVE]));
        let played = game.in_hand(YOU, ACTIVE);
        game.apply(Choice::PlayBasic { card: played });
        assert!(!playable(&mut game));

        let mut game = candy_game(4, Side::new().active(ACTIVE).hand([CARD, STAGE2, ACTIVE]));
        let old = game.active(YOU).card();
        let played = game.in_hand(YOU, ACTIVE);
        game.apply(Choice::PlayBasic { card: played });
        game.play(CARD);
        game.choose(game.in_hand(YOU, STAGE2));
        assert_eq!(choices(&mut game), [Choice::Card(old)]);
    }

    #[effect_test(
        "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）"
    )]
    fn candy_cannot_be_played_without_a_matching_stage2() {
        // 2 進化の進化元の 1 進化は、場のたねポケモンから進化しない。
        let mut game = candy_game(3, Side::new().active(BENCHED).hand([CARD, STAGE2, STAGE1]));
        assert!(!playable(&mut game));
        // 1 進化を重ねることはできない。
        let mut game = candy_game(3, Side::new().active(ACTIVE).hand([CARD, STAGE1]));
        assert!(!playable(&mut game));
    }
}

#[cfg(test)]
mod stadiums;
