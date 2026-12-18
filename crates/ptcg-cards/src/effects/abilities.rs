//! 特性の効果文の登録。

use ptcg_engine::{
    Ability, AbilityLimit, Activated, CardFilter, CardSource, CardZone, Cmp, Cond,
    ContinuousEffect, DamageCondition, Declared, DeclaredWhen, Destination, Effect, Expr,
    FieldFilter, Passive, PlayerSpec, PokemonFilter, PokemonGroup, Position, Recipients, Selection,
    Target, TrainerKind, UseCost, UseEffect, Var, Whose,
};

use crate::registry::{Entry, ParamError, ability, activated, activated_when, declared, passive};

/// 選んだカードを入れる変数。
const CARDS: Var = Var(0);
/// 選んだポケモンを入れる変数。
const POKEMON: Var = Var(1);

pub(crate) const ABILITIES: &[Entry<Ability>] = &[
    // 「相手のポケモンから」の条件が無いので、自分のワザで受けるダメージにも働く（上級ガイド p.23）。
    ability! {
        "このポケモンが受けるワザのダメージは「-{n}」される。"
        => |p| passive(Passive::new(
            Recipients::This,
            ContinuousEffect::DamageTaken {
                amount: -p.signed(0)?,
                when: DamageCondition::Always,
            },
        ))
    },
    // ハリテヤマ「つっぱりげいこ」
    ability! {
        "このポケモンがいるかぎり、自分のポケモン全員が、相手のポケモンから受けるワザのダメージは「-{n}」される。"
        => |p| passive(Passive::new(
            Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
            ContinuousEffect::DamageTaken {
                amount: -p.signed(0)?,
                when: DamageCondition::OpponentsPokemon,
            },
        ))
    },
    // ハリテヤマ「どすこいキャッチャー」。宣言して使う特性（上級ガイド p.53〜54）。
    ability! {
        "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。"
        => Ability {
            declared: Some(Declared::new(DeclaredWhen::Evolved, Effect::gust_opponent(Var(0)))),
            ..Ability::default()
        }
    },
    // ルナトーン「ルナサイクル」。2 つ目の「」はこの特性の名前で、同じ名前の特性は番に 1 回だけ
    // 使える（上級ガイド p.57〜58）。1 匹ごとの「1回」もそれに含まれる。
    ability! {
        "自分の場に「{card_name}」がいて、自分の番に、自分の手札から「基本{type}エネルギー」を{n}枚トラッシュするなら、1回使える。自分の山札を{n}枚引く。この特性は別の「{card_name}」を使った番は使えない。"
        => |p| Ability {
            activated: Some(Activated {
                limit: AbilityLimit::OncePerTurnByName,
                usage: UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Const(p.n(1)?),
                })
                .when(Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::SameName(p.card(0)?),
                ))
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::BasicEnergyOf(p.energy_type(0)?),
                    count: small(p.n(0)?)?,
                }),
            }),
            ..Ability::default()
        }
    },
    // ドロンチ「ていさつしれい」
    ability! {
        "自分の番に1回使える。自分の山札を上から2枚見て、どちらか1枚を選び、手札に加える。残りのカードは、山札の下にもどす。"
        => activated(
            AbilityLimit::OncePerTurn,
            Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: Expr::Const(2),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Hand,
                },
                Effect::put_looked_on_bottom(Var(0), Var(2)),
            ]),
        )
    },
    // マシマシラ「アドレナブレイン」。のせ替えるダメカンの数は、1 から {n} までを選ぶ。
    ability! {
        "このポケモンに{type}エネルギーがついているなら、自分の番に1回使える。自分の場のポケモン1匹にのっているダメカンを{n}個まで選び、相手の場のポケモン1匹にのせ替える。"
        => |p| activated_when(
            AbilityLimit::OncePerTurn,
            UseEffect::new(Effect::move_damage_counters(
                PokemonGroup::Field(PlayerSpec::You),
                PokemonGroup::Field(PlayerSpec::Opponent),
                small(p.n(0)?)?,
                [Var(0), Var(1), Var(2)],
            ))
            .when(Cond::Compare(
                Expr::EnergiesOf(Target::This, p.energy_type(0)?),
                Cmp::Ge,
                Expr::Const(1),
            )),
        )
    },
    // キチキギスex「さかてにとる」。同じ名前の特性は、どのポケモンのものでも番に 1 回だけ
    // 使える（上級ガイド p.57〜58）。1 匹ごとの「1回」もそれに含まれる。
    ability! {
        "前の相手の番に、自分のポケモンがきぜつしていたなら、自分の番に1回使える。自分の山札を3枚引く。この番、すでに別の「さかてにとる」を使っていたなら、この特性は使えない。"
        => activated_when(
            AbilityLimit::OncePerTurnByName,
            UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(3),
            })
            .when(Cond::KnockedOutLastTurn(PlayerSpec::You)),
        )
    },
    // ニャースex「おくのてキャッチ」。宣言して使う特性（上級ガイド p.53〜54）。
    ability! {
        "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の山札からサポートを1枚選び、相手に見せて、手札に加える。そして山札を切る。この番、名前に「おくのて」とつく特性を使っていたなら、この特性は使えない。"
        => declared(
            Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::Exactly(Expr::Const(1)),
                    Destination::Hand,
                    Var(0),
                ),
            )
            .when(Cond::Not(Box::new(Cond::UsedAbilityNamed(
                PlayerSpec::You,
                "おくのて".to_owned(),
            )))),
        )
    },
    // メガフシギバナex「ソーラートランス」。2 個以上を選ぶ文は、付いていたポケモンを除くとつけ替える
    // 先が無くなることがあり、まだ書いていない。
    ability! {
        "自分の番に何回でも使える。自分の場のポケモンについている「基本{type}エネルギー」を1個選び、自分の別のポケモンにつけ替える。"
        => |p| activated(
            AbilityLimit::Unlimited,
            Effect::move_energy(CardFilter::BasicEnergyOf(p.energy_type(0)?), CARDS, POKEMON),
        )
    },
    // オーガポン みどりのめんex「みどりのまい」。「その後」は、つけられたときだけ引く（上級ガイド p.55、61）。
    ability! {
        "自分の番に1回使える。自分の手札から「基本{type}エネルギー」を{n}枚選び、このポケモンにつける。その後、自分の山札を{n}枚引く。"
        => |p| activated(
            AbilityLimit::OncePerTurn,
            Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergyOf(p.energy_type(0)?),
                    selection: Selection::Exactly(Expr::Const(p.n(0)?)),
                    store: CARDS,
                },
                Effect::AttachEnergy {
                    cards: CARDS,
                    to: Target::This,
                },
            ])
            .and_then(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(p.n(1)?),
            }),
        )
    },
];

fn small(n: u16) -> Result<u8, ParamError> {
    u8::try_from(n).map_err(|_| ParamError::OutOfRange(n))
}

#[cfg(test)]
mod tests {
    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
    use ptcg_engine::{
        AbilityIndex, CardId, CardIdx, Choice, DamageCounters, DecisionKind, EnergyType, Stage,
        TrainerKind, Zone,
    };

    use crate::data::{BasicEnergy, CardData, PokemonAbility, Regulation};
    use crate::testing::{ability, attack, basic, db, energy, trainer};

    const USER: CardId = CardId(1);
    const TARGET: CardId = CardId(2);
    const FILL: CardId = CardId(3);

    #[effect_test("このポケモンが受けるワザのダメージは「-30」される。")]
    fn reduces_attack_damage_taken() {
        let mut user = basic(USER.0, "つかうポケモン", 100);
        user.attacks.push(attack(Some((50, None)), ""));
        let mut target = basic(TARGET.0, "うけるポケモン", 100);
        target.abilities.push(ability(
            "このポケモンが受けるワザのダメージは「-30」される。",
        ));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(target),
            energy(FILL.0),
        ]);
        let side = |active| Side::new().active(active).deck([FILL; 3]).prizes([FILL; 2]);
        let mut game = Scenario::new(cards)
            .you(side(USER))
            .opponent(side(TARGET))
            .build();
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
    }

    #[effect_test(
        "このポケモンがいるかぎり、自分のポケモン全員が、相手のポケモンから受けるワザのダメージは「-10」される。"
    )]
    fn reduces_damage_to_all_own_pokemon_from_opponent() {
        const HOLDER: CardId = CardId(4);
        let mut user = basic(USER.0, "つかうポケモン", 100);
        user.attacks
            .push(attack(Some((50, None)), "このポケモンにも30ダメージ。"));
        let mut holder = basic(HOLDER.0, "ハリテヤマ", 140);
        holder.abilities.push(ability(
            "このポケモンがいるかぎり、自分のポケモン全員が、相手のポケモンから受けるワザのダメージは「-10」される。",
        ));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 100)),
            CardData::Pokemon(holder),
            energy(FILL.0),
        ]);
        let side = |s: Side| s.deck([FILL; 3]).prizes([FILL; 2]);
        // 特性を持つポケモンがベンチにいても、バトルポケモンが受けるダメージが減る。
        let mut game = Scenario::new(cards.clone())
            .you(side(Side::new().active(USER)))
            .opponent(side(Side::new().active(TARGET).bench(HOLDER)))
            .build();
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(4));

        // 自分のワザで自分のポケモンが受けるダメージは減らない。
        let mut game = Scenario::new(cards)
            .you(side(Side::new().active(USER).bench(HOLDER)))
            .opponent(side(Side::new().active(TARGET)))
            .build();
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(YOU), DamageCounters(3));
    }

    #[effect_test(
        "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。"
    )]
    fn switches_in_opponent_benched_pokemon_when_evolved_from_hand() {
        const EVOLVED: CardId = CardId(4);
        let mut evolved = basic(EVOLVED.0, "ハリテヤマ", 150);
        evolved.stage = Stage::Stage1;
        evolved.evolves_from = Some("つかうポケモン".to_owned());
        evolved.abilities.push(ability(
            "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        ));
        let cards = db(vec![
            CardData::Pokemon(basic(USER.0, "つかうポケモン", 100)),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 100)),
            CardData::Pokemon(evolved),
            energy(FILL.0),
        ]);
        let side = |s: Side| s.deck([FILL; 3]).prizes([FILL; 2]);
        let mut game = Scenario::new(cards)
            .you(side(Side::new().active(USER).hand([EVOLVED])))
            .opponent(side(Side::new().active(TARGET).bench(USER)))
            .turn(3)
            .build();
        let card = game.in_hand(YOU, EVOLVED);
        let target = game.active(YOU).card();
        game.apply(Choice::Evolve { card, target });
        game.apply(Choice::UseAbility {
            pokemon: card,
            ability: AbilityIndex(0),
        });
        let benched = game.bench(OPPONENT, 0).card();
        game.choose(benched);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.active(OPPONENT).card(), benched);
        assert_eq!(game.id_of(game.bench(OPPONENT, 0).card()), TARGET);
    }

    #[effect_test(
        "自分の場に「ソルロック」がいて、自分の番に、自分の手札から「基本闘エネルギー」を1枚トラッシュするなら、1回使える。自分の山札を3枚引く。この特性は別の「ルナサイクル」を使った番は使えない。"
    )]
    fn draws_after_discarding_energy_once_per_turn_by_name() {
        const TEXT: &str = "自分の場に「ソルロック」がいて、自分の番に、自分の手札から「基本闘エネルギー」を1枚トラッシュするなら、1回使える。自分の山札を3枚引く。この特性は別の「ルナサイクル」を使った番は使えない。";
        const LUNATONE: CardId = CardId(4);
        const SOLROCK: CardId = CardId(5);
        const FIGHTING: CardId = CardId(6);
        let mut lunatone = basic(LUNATONE.0, "ルナトーン", 110);
        lunatone.abilities.push(crate::data::PokemonAbility {
            name: "ルナサイクル".to_owned(),
            text: TEXT.to_owned(),
        });
        let cards = db(vec![
            CardData::Pokemon(basic(USER.0, "つかうポケモン", 100)),
            CardData::Pokemon(lunatone),
            CardData::Pokemon(basic(SOLROCK.0, "ソルロック", 110)),
            energy(FILL.0),
            CardData::BasicEnergy(BasicEnergy {
                id: FIGHTING,
                name: "基本闘エネルギー".to_owned(),
                expansion: "M1L".to_owned(),
                regulations: vec![Regulation::Standard],
                energy_type: EnergyType::Fighting,
            }),
        ]);
        let build = |you: Side| {
            Scenario::new(cards.clone())
                .you(you.deck([FILL; 8]).prizes([FILL; 2]))
                .opponent(Side::new().active(USER).deck([FILL; 3]).prizes([FILL; 2]))
                .build()
        };
        let use_ability = |pokemon| Choice::UseAbility {
            pokemon,
            ability: AbilityIndex(0),
        };

        let mut game = build(
            Side::new()
                .active(LUNATONE)
                .bench(LUNATONE)
                .bench(SOLROCK)
                .hand([FIGHTING, FILL]),
        );
        let (active, benched) = (game.active(YOU).card(), game.bench(YOU, 0).card());
        game.apply(use_ability(active));
        // トラッシュできるのは基本闘エネルギーだけ。
        let fighting = game.in_hand(YOU, FIGHTING);
        assert_eq!(game.decision().choices(), [Choice::Card(fighting)]);
        game.choose(fighting);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Discard), [FIGHTING]);
        assert_eq!(game.ids(YOU, Zone::Hand), [FILL; 4]);
        // 同じ名前の特性は、別のポケモンのものでも、この番はもう使えない。
        assert!(!game.offers(use_ability(active)));
        assert!(!game.offers(use_ability(benched)));

        // ソルロックがいなければ使えない。
        let mut game = build(Side::new().active(LUNATONE).hand([FIGHTING]));
        let active = game.active(YOU).card();
        assert!(!game.offers(use_ability(active)));
        // 基本闘エネルギーが手札に無ければ使えない。
        let mut game = build(Side::new().active(LUNATONE).bench(SOLROCK).hand([FILL]));
        let active = game.active(YOU).card();
        assert!(!game.offers(use_ability(active)));
    }

    /// `pokemon` の最初の特性を使う。
    fn apply_use_ability(game: &mut Game, pokemon: CardIdx) {
        game.apply(Choice::UseAbility {
            pokemon,
            ability: AbilityIndex(0),
        });
    }

    /// `pokemon` の最初の特性を、今使えるか。
    fn offers_ability(game: &mut Game, pokemon: CardIdx) -> bool {
        game.offers(Choice::UseAbility {
            pokemon,
            ability: AbilityIndex(0),
        })
    }

    #[effect_test(
        "自分の番に1回使える。自分の山札を上から2枚見て、どちらか1枚を選び、手札に加える。残りのカードは、山札の下にもどす。"
    )]
    fn takes_one_of_the_top_two_and_puts_the_other_on_the_bottom() {
        const TOP: CardId = CardId(4);
        const SECOND: CardId = CardId(5);
        let mut user = basic(USER.0, "ドロンチ", 90);
        user.abilities.push(ability(
            "自分の番に1回使える。自分の山札を上から2枚見て、どちらか1枚を選び、手札に加える。残りのカードは、山札の下にもどす。",
        ));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 100)),
            energy(FILL.0),
            CardData::Pokemon(basic(TOP.0, "いちばん上", 60)),
            CardData::Pokemon(basic(SECOND.0, "2 枚目", 60)),
        ]);
        let mut game = Scenario::new(cards)
            .you(Side::new().active(USER).deck([TOP, SECOND, FILL, FILL]))
            .opponent(Side::new().active(TARGET).deck([FILL; 3]))
            .build();
        let user = game.active(YOU).card();
        apply_use_ability(&mut game, user);
        // 見た 2 枚から、2 枚目を手札に加える。山札の並びは下から。
        let [.., second, top] = game.state().zones(YOU).deck()[..] else {
            unreachable!()
        };
        assert_eq!((game.id_of(top), game.id_of(second)), (TOP, SECOND));
        game.choose(second);
        // 残りの 1 枚を、山札の下にもどす順に選ぶ。
        game.choose(top);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [SECOND]);
        assert_eq!(game.ids(YOU, Zone::Deck), [FILL, FILL, TOP]);
        // 1 匹につき番に 1 回。
        assert!(!offers_ability(&mut game, user));
    }

    #[effect_test(
        "このポケモンに悪エネルギーがついているなら、自分の番に1回使える。自分の場のポケモン1匹にのっているダメカンを3個まで選び、相手の場のポケモン1匹にのせ替える。"
    )]
    fn moves_up_to_three_damage_counters_to_an_opponents_pokemon() {
        const TEXT: &str = "このポケモンに悪エネルギーがついているなら、自分の番に1回使える。自分の場のポケモン1匹にのっているダメカンを3個まで選び、相手の場のポケモン1匹にのせ替える。";
        const DARK: CardId = CardId(4);
        const BENCHED: CardId = CardId(5);
        let mut user = basic(USER.0, "マシマシラ", 110);
        user.abilities.push(ability(TEXT));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 100)),
            energy(FILL.0),
            CardData::BasicEnergy(BasicEnergy {
                id: DARK,
                name: "基本悪エネルギー".to_owned(),
                expansion: "SV1S".to_owned(),
                regulations: vec![Regulation::Standard],
                energy_type: EnergyType::Darkness,
            }),
            CardData::Pokemon(basic(BENCHED.0, "ベンチのポケモン", 100)),
        ]);
        let board = |energy: CardId| {
            Scenario::new(cards.clone())
                .you(
                    Side::new()
                        .active(pokemon(USER).energies([energy]).counters(1))
                        .bench(pokemon(BENCHED).counters(5))
                        .deck([FILL; 3]),
                )
                .opponent(Side::new().active(TARGET).bench(TARGET).deck([FILL; 3]))
                .build()
        };
        // 悪エネルギーがついていなければ使えない。
        let mut without = board(FILL);
        let user = without.active(YOU).card();
        assert!(!offers_ability(&mut without, user));

        let mut game = board(DARK);
        let user = game.active(YOU).card();
        apply_use_ability(&mut game, user);
        // ダメカンののっているポケモンから選ぶ。
        let benched = game.bench(YOU, 0).card();
        assert!(game.offers(Choice::Card(user)));
        game.choose(benched);
        // 数は 1〜3 個から選ぶ。3 個を選ぶ。
        assert_eq!(
            game.decision().choices(),
            [Choice::Option(0), Choice::Option(1), Choice::Option(2)]
        );
        game.choose_option(2);
        let target = game.bench(OPPONENT, 0).card();
        game.choose(target);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.bench(YOU, 0).damage_counters(), DamageCounters(2));
        assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(3));
        assert!(!offers_ability(&mut game, user));

        // のっている数より多くは選ばせない。1 個なら数を選ばずにのせ替える。
        let mut game = board(DARK);
        let user = game.active(YOU).card();
        apply_use_ability(&mut game, user);
        game.choose(user);
        let target = game.active(OPPONENT).card();
        game.choose(target);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(YOU), DamageCounters(0));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
    }

    #[effect_test(
        "前の相手の番に、自分のポケモンがきぜつしていたなら、自分の番に1回使える。自分の山札を3枚引く。この番、すでに別の「さかてにとる」を使っていたなら、この特性は使えない。"
    )]
    fn draws_three_after_own_pokemon_was_knocked_out() {
        const TEXT: &str = "前の相手の番に、自分のポケモンがきぜつしていたなら、自分の番に1回使える。自分の山札を3枚引く。この番、すでに別の「さかてにとる」を使っていたなら、この特性は使えない。";
        const KICHIKIGISU: CardId = CardId(4);
        let mut kichikigisu = basic(KICHIKIGISU.0, "キチキギスex", 210);
        kichikigisu.abilities.push(PokemonAbility {
            name: "さかてにとる".to_owned(),
            text: TEXT.to_owned(),
        });
        let mut target = basic(TARGET.0, "うけるポケモン", 100);
        target.attacks.push(attack(Some((30, None)), ""));
        let cards = db(vec![
            CardData::Pokemon(basic(USER.0, "きぜつするポケモン", 30)),
            CardData::Pokemon(target),
            energy(FILL.0),
            CardData::Pokemon(kichikigisu),
        ]);
        let mut game = Scenario::new(cards)
            .you(
                Side::new()
                    .active(USER)
                    .bench(KICHIKIGISU)
                    .bench(KICHIKIGISU)
                    .deck([FILL; 8])
                    .prizes([FILL; 2]),
            )
            .opponent(Side::new().active(TARGET).deck([FILL; 3]).prizes([FILL; 2]))
            .build();
        // 前の番にきぜつしていなければ使えない。
        let first = game.bench(YOU, 0).card();
        assert!(!offers_ability(&mut game, first));
        // 相手の番に、自分のバトルポケモンがきぜつする。
        game.end_turn();
        game.use_attack(0);
        game.take_prize(0);
        let second = game.bench(YOU, 1).card();
        game.choose(second);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        let hand = game.ids(YOU, Zone::Hand).len();
        apply_use_ability(&mut game, first);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand).len(), hand + 3);
        // 別の「さかてにとる」も、この番は使えない。
        assert!(!offers_ability(&mut game, first));
        assert!(!offers_ability(&mut game, second));
    }

    #[effect_test(
        "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の山札からサポートを1枚選び、相手に見せて、手札に加える。そして山札を切る。この番、名前に「おくのて」とつく特性を使っていたなら、この特性は使えない。"
    )]
    fn searches_a_supporter_when_played_to_the_bench() {
        const TEXT: &str = "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の山札からサポートを1枚選び、相手に見せて、手札に加える。そして山札を切る。この番、名前に「おくのて」とつく特性を使っていたなら、この特性は使えない。";
        const NYARTH: CardId = CardId(4);
        const SUPPORTER: CardId = CardId(5);
        const ITEM: CardId = CardId(6);
        let mut nyarth = basic(NYARTH.0, "ニャースex", 170);
        nyarth.abilities.push(PokemonAbility {
            name: "おくのてキャッチ".to_owned(),
            text: TEXT.to_owned(),
        });
        let cards = db(vec![
            CardData::Pokemon(basic(USER.0, "バトルのポケモン", 100)),
            energy(FILL.0),
            CardData::Pokemon(nyarth),
            trainer(SUPPORTER.0, TrainerKind::Supporter, "未登録のサポート。"),
            trainer(ITEM.0, TrainerKind::Item, "未登録のグッズ。"),
        ]);
        let mut game = Scenario::new(cards.clone())
            .you(
                Side::new()
                    .active(USER)
                    .hand([NYARTH, NYARTH])
                    .deck([SUPPORTER, ITEM, SUPPORTER, FILL]),
            )
            .opponent(Side::new().active(USER).deck([FILL; 3]))
            .build();
        let first = game.in_hand(YOU, NYARTH);
        game.apply(Choice::PlayBasic { card: first });
        apply_use_ability(&mut game, first);
        // サポートだけを選べる。
        let deck = game.state().zones(YOU).deck().to_vec();
        let item = deck
            .iter()
            .copied()
            .find(|&c| game.id_of(c) == ITEM)
            .unwrap();
        let supporter = deck
            .iter()
            .copied()
            .find(|&c| game.id_of(c) == SUPPORTER)
            .unwrap();
        assert!(!game.offers(Choice::Card(item)));
        game.choose(supporter);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [NYARTH, SUPPORTER]);
        assert!(game.state().card(supporter).unwrap().is_known_by(OPPONENT));
        // この番は「おくのて」とつく特性を使ったので、2 匹目は使えない。
        let second = game.in_hand(YOU, NYARTH);
        game.apply(Choice::PlayBasic { card: second });
        assert!(!offers_ability(&mut game, second));

        // 山札が無ければ、何も変わらないので使えない。
        let mut game = Scenario::new(cards)
            .you(Side::new().active(USER).hand([NYARTH]))
            .opponent(Side::new().active(USER).deck([FILL; 3]))
            .build();
        let nyarth = game.in_hand(YOU, NYARTH);
        game.apply(Choice::PlayBasic { card: nyarth });
        assert!(!offers_ability(&mut game, nyarth));
    }

    const GRASS: CardId = CardId(4);

    fn grass_energy() -> CardData {
        CardData::BasicEnergy(BasicEnergy {
            id: GRASS,
            name: "基本草エネルギー".to_owned(),
            expansion: "M1L".to_owned(),
            regulations: vec![Regulation::Standard],
            energy_type: EnergyType::Grass,
        })
    }

    fn use_ability(pokemon: CardIdx) -> Choice {
        Choice::UseAbility {
            pokemon,
            ability: AbilityIndex(0),
        }
    }

    #[effect_test(
        "自分の番に何回でも使える。自分の場のポケモンについている「基本草エネルギー」を1個選び、自分の別のポケモンにつけ替える。"
    )]
    fn moves_basic_grass_energy_to_another_pokemon_any_number_of_times() {
        const TEXT: &str = "自分の番に何回でも使える。自分の場のポケモンについている「基本草エネルギー」を1個選び、自分の別のポケモンにつけ替える。";
        let mut holder = basic(USER.0, "メガフシギバナex", 380);
        holder.abilities.push(ability(TEXT));
        let cards = db(vec![
            CardData::Pokemon(holder),
            CardData::Pokemon(basic(TARGET.0, "ほかのポケモン", 100)),
            energy(FILL.0),
            grass_energy(),
        ]);
        let build = |you: Side| {
            Scenario::new(cards.clone())
                .you(you.deck([FILL; 3]).prizes([FILL; 2]))
                .opponent(Side::new().active(TARGET).deck([FILL; 3]).prizes([FILL; 2]))
                .build()
        };

        let mut game = build(
            Side::new()
                .active(pokemon(USER).energies([GRASS, FILL]))
                .bench(TARGET)
                .bench(TARGET),
        );
        let (active, first, second) = (
            game.active(YOU).card(),
            game.bench(YOU, 0).card(),
            game.bench(YOU, 1).card(),
        );
        let grass = game.active(YOU).energies()[0];
        game.apply(use_ability(active));
        // 選べるのは基本草エネルギーだけで、つけ替える先はついているポケモンの別のポケモン。
        assert_eq!(game.decision().choices(), [Choice::Card(grass)]);
        game.choose(grass);
        assert_eq!(
            game.decision().choices(),
            [Choice::Card(first), Choice::Card(second)]
        );
        game.choose(first);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.bench(YOU, 0).energies(), [grass]);
        assert_eq!(game.ids(YOU, Zone::Discard), []);
        // 何回でも使え、ベンチポケモンについたエネルギーもつけ替えられる。
        game.apply(use_ability(active));
        game.choose(grass);
        assert_eq!(
            game.decision().choices(),
            [Choice::Card(active), Choice::Card(second)]
        );
        game.choose(active);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.active(YOU).energies().len(), 2);
        assert_eq!(game.bench(YOU, 0).energies(), []);

        // 場のポケモンが 1 匹だけなら、つけ替える先が無いので使えない。
        let mut game = build(Side::new().active(pokemon(USER).energies([GRASS])));
        let active = game.active(YOU).card();
        assert!(!game.offers(use_ability(active)));
        // 基本草エネルギーがついていなければ使えない。
        let mut game = build(
            Side::new()
                .active(pokemon(USER).energies([FILL]))
                .bench(TARGET),
        );
        let active = game.active(YOU).card();
        assert!(!game.offers(use_ability(active)));
    }

    #[effect_test(
        "自分の番に1回使える。自分の手札から「基本草エネルギー」を1枚選び、このポケモンにつける。その後、自分の山札を1枚引く。"
    )]
    fn attaches_basic_grass_energy_from_hand_then_draws_once_per_turn() {
        const TEXT: &str = "自分の番に1回使える。自分の手札から「基本草エネルギー」を1枚選び、このポケモンにつける。その後、自分の山札を1枚引く。";
        let mut holder = basic(USER.0, "オーガポン みどりのめんex", 210);
        holder.abilities.push(ability(TEXT));
        let cards = db(vec![
            CardData::Pokemon(holder),
            CardData::Pokemon(basic(TARGET.0, "ほかのポケモン", 100)),
            energy(FILL.0),
            grass_energy(),
        ]);
        let build = |you: Side| {
            Scenario::new(cards.clone())
                .you(you.deck([FILL; 3]).prizes([FILL; 2]))
                .opponent(Side::new().active(TARGET).deck([FILL; 3]).prizes([FILL; 2]))
                .build()
        };

        // ベンチにいても使え、このポケモンにつける。
        let mut game = build(
            Side::new()
                .active(TARGET)
                .bench(USER)
                .hand([GRASS, FILL, GRASS]),
        );
        let benched = game.bench(YOU, 0).card();
        game.apply(use_ability(benched));
        let grass = game.in_hand(YOU, GRASS);
        let fire = game.in_hand(YOU, FILL);
        assert!(!game.decision().choices().contains(&Choice::Card(fire)));
        game.choose(grass);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.bench(YOU, 0).energies(), [grass]);
        assert_eq!(game.ids(YOU, Zone::Hand), [FILL, GRASS, FILL]);
        assert_eq!(game.ids(YOU, Zone::Deck).len(), 2);
        // 1 匹ごとに、番に 1 回。
        assert!(!game.offers(use_ability(benched)));

        // 手札から条件つきで選ぶので、選ばなくてもよい。つけなければ引かない。
        let mut game = build(Side::new().active(USER).hand([GRASS]));
        let active = game.active(YOU).card();
        game.apply(use_ability(active));
        game.done();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [GRASS]);
        assert_eq!(game.ids(YOU, Zone::Deck).len(), 3);

        // 手札に基本草エネルギーが無ければ使えない。
        let mut game = build(Side::new().active(USER).hand([FILL]));
        let active = game.active(YOU).card();
        assert!(!game.offers(use_ability(active)));
    }
}
