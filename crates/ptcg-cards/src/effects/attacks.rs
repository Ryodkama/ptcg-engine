//! ワザの効果文の登録。

use ptcg_engine::{
    CardFilter, CardSource, CardZone, Cond, ContinuousEffect, DamageCondition, Destination,
    Duration, Effect, Expr, Flips, PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup,
    Recipients, Selection, Target, TrainerKind, Var, Whose,
};

use crate::registry::{
    AttackText, Entry, also_damage, attack, before_damage, bonus_damage, effects, times_damage,
    without_weakness,
};

/// ダメージを決めるコインの結果を入れる変数。
const COINS: Var = Var(0);
/// ダメージを与えるポケモンを選んだ結果を入れる変数。
const CHOSEN: Var = Var(1);
/// トラッシュしたカードや、選んだカード、動かすカードを入れる変数。
const CARDS: Var = Var(2);
/// 選んだカードを 1 枚ずつ動かすときの、その 1 枚を入れる変数。
const ONE: Var = Var(3);

pub(crate) const ATTACKS: &[Entry<AttackText>] = &[
    attack! {
        "このポケモンにも{n}ダメージ。"
        => |p| also_damage(Target::This, p.n(0)?)
    },
    attack! {
        "相手のベンチポケモン1匹にも、{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
        => |p| before_damage(choose_opponent_bench(CHOSEN))
            .and(also_damage(Target::Chosen(CHOSEN), p.n(0)?))
    },
    attack! {
        "コインを1回投げオモテなら、{n}ダメージ追加。"
        => |p| before_damage(flip_coins(Expr::Const(1)))
            .and(bonus_damage(times(Expr::Heads(COINS), p.n(0)?)))
    },
    // 2 つ目の {n} はダメージの表記の数と同じで、素点には表記を使う。
    attack! {
        "コインを{n}回投げ、オモテの数×{n}ダメージ。"
        => |p| before_damage(flip_coins(Expr::Const(p.n(0)?)))
            .and(times_damage(Expr::Heads(COINS)))
    },
    attack! {
        "このポケモンのHPを「{n}」回復する。"
        => |p| Effect::Heal {
            target: Target::This,
            amount: Expr::Const(p.n(0)?),
        }
    },
    // 今は枚数で数える。1 枚で複数個ぶんのエネルギーの数え方は #133 と合わせて決める。
    attack! {
        "おたがいのバトルポケモンについているエネルギーの数×{n}ダメージ追加。"
        => |p| bonus_damage(times(
            Expr::Add(
                Box::new(Expr::Energies(Target::Active(PlayerSpec::You))),
                Box::new(Expr::Energies(Target::Active(PlayerSpec::Opponent))),
            ),
            p.n(0)?,
        ))
    },
    attack! {
        "自分の山札を{n}枚引く。"
        => |p| Effect::Draw {
            player: PlayerSpec::You,
            count: Expr::Const(p.n(0)?),
        }
    },
    // 2 つ目の {n} はダメージの表記の数と同じで、素点には表記を使う。
    attack! {
        "自分の山札を上から{n}枚トラッシュし、その中にある「基本{type}エネルギー」の枚数×{n}ダメージ。"
        => |p| before_damage(Effect::DiscardDeckTop {
            player: PlayerSpec::You,
            count: Expr::Const(p.n(0)?),
            store: CARDS,
        })
        .and(times_damage(Expr::CountOf(
            CARDS,
            CardFilter::BasicEnergyOf(p.energy_type(0)?),
        )))
    },
    // トラッシュは誰にも見えるので、「見せ」る命令は要らない。もどすエネルギーが無ければ、
    // 「その後」の山札を切ることもしない（上級ガイド p.61）。
    attack! {
        "自分のトラッシュにある「基本{type}エネルギー」をすべて相手に見せ、その枚数×{n}ダメージ。\
         その後、見せたエネルギーを山札にもどして切る。"
        => |p| before_damage(Effect::CollectCards {
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Discard,
            },
            filter: CardFilter::BasicEnergyOf(p.energy_type(0)?),
            store: CARDS,
        })
        .and(times_damage(Expr::Count(CARDS)))
        .and(effects(
            Effect::MoveCards {
                cards: CARDS,
                to: Destination::DeckTop,
            }
            .and_then(Effect::ShuffleDeck {
                player: PlayerSpec::You,
            }),
        ))
    },
    attack! {
        "このポケモンについているエネルギーを{n}個選び、トラッシュする。"
        => |p| Effect::discard_energy(
            Target::This,
            Selection::Exactly(Expr::Const(p.n(0)?)),
            CARDS,
        )
    },
    // 相手の番には相手のワザだけを受けるので、ダメージの出どころの条件は付けない。
    attack! {
        "次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。"
        => |p| Effect::ApplyContinuous {
            target: Target::This,
            effect: ContinuousEffect::DamageTaken {
                amount: -p.signed(0)?,
                when: DamageCondition::Always,
            },
            duration: Duration::OpponentsNextTurn,
        }
    },
    // 「」はこのワザ自身の名前。進化やベンチにもどることで消える（上級ガイド p.33）。
    attack! {
        "次の自分の番、このポケモンは「{card_name}」が使えない。"
        => |p| Effect::ApplyContinuous {
            target: Target::This,
            effect: ContinuousEffect::CannotUseAttack(p.attack(0)?),
            duration: Duration::OwnNextTurn,
        }
    },
    // メガルカリオex「はどうづき」
    attack! {
        "自分のトラッシュから「基本{type}エネルギー」を{n}枚まで選び、ベンチポケモンに好きなようにつける。"
        // つける先がいなければ、何も選ばない。
        => |p| Effect::when(
            Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
            Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::BasicEnergyOf(p.energy_type(0)?),
                selection: Selection::UpTo(Expr::Const(p.n(0)?)),
                store: CARDS,
            },
            Effect::attach_freely(CARDS, PokemonGroup::Bench(PlayerSpec::You), ONE, CHOSEN),
        ]))
    },
    // ソルロック「コスモビーム」。失敗はダメージの前に決める（上級ガイド p.39）。
    attack! {
        "自分のベンチに「{card_name}」がいないなら、このワザは失敗。このワザのダメージは弱点・抵抗力を計算しない。"
        => |p| before_damage(Effect::when(
            Cond::Not(Box::new(Cond::has_pokemon(
                PokemonGroup::Bench(PlayerSpec::You),
                PokemonFilter::SameName(p.card(0)?),
            ))),
            Effect::FailAttack,
        ))
        .and(without_weakness())
    },
    // ソルロック「なかまをよぶ」
    attack! {
        "自分の山札からたねポケモンを{n}枚まで選び、ベンチに出す。そして山札を切る。"
        => |p| Effect::search_deck(
            CardFilter::BasicPokemon,
            Selection::UpTo(Expr::Const(p.n(0)?)),
            Destination::Bench,
            CARDS,
        )
    },
    attack! {
        "相手のバトルポケモンを{condition}にする。"
        => |p| Effect::apply_condition(Target::Active(PlayerSpec::Opponent), p.condition(0)?)
    },
    // ドラパルトex「ファントムダイブ」
    attack! {
        "ダメカン{n}個を、相手のベンチポケモンに好きなようにのせる。"
        => |p| Effect::distribute_damage_counters(
            PokemonGroup::Bench(PlayerSpec::Opponent),
            Expr::Const(p.n(0)?),
            CHOSEN,
        )
    },
    // キチキギスex「クルーエルアロー」。ダメージの表記が無く、効果文のダメージだけを与える。
    // ［］の無い印刷もある。
    attack! {
        "相手のポケモン1匹に、{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
        => |p| damage_one_opponent_pokemon(p.n(0)?)
    },
    attack! {
        "相手のポケモン1匹に、{n}ダメージ。ベンチは弱点・抵抗力を計算しない。"
        => |p| damage_one_opponent_pokemon(p.n(0)?)
    },
    // スボミー「むずむずかふん」。プレイヤーが受ける効果なので、スボミーが場を離れても続く。
    attack! {
        "次の相手の番、相手は手札からグッズを出して使えない。"
        => Effect::ApplyContinuousToPlayer {
            player: PlayerSpec::Opponent,
            recipients: Recipients::Players(Whose::Own),
            effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
            duration: Duration::OpponentsNextTurn,
        }
    },
    // ニャースex「しっぽをまく」
    attack! {
        "このポケモンと、ついているすべてのカードを、手札にもどす。"
        => Effect::seq([
            Effect::CollectPokemon {
                target: Target::This,
                store: CHOSEN,
            },
            Effect::MoveCards {
                cards: CHOSEN,
                to: Destination::Hand,
            },
        ])
    },
    // 「このワザを受けたポケモン」は、ワザのダメージを与えた相手のバトルポケモン。
    attack! {
        "次の相手の番、このワザを受けたポケモンは、にげられない。"
        => Effect::ApplyContinuous {
            target: Target::Active(PlayerSpec::Opponent),
            effect: ContinuousEffect::Cannot(PokemonAction::Retreat),
            duration: Duration::OpponentsNextTurn,
        }
    },
];

/// 相手のポケモンを 1 匹選び、`amount` のダメージを与える。弱点・抵抗力はバトルポケモンにだけ
/// 計算する（上級ガイド p.22〜23）。
fn damage_one_opponent_pokemon(amount: u16) -> AttackText {
    before_damage(Effect::ChoosePokemon {
        chooser: PlayerSpec::You,
        from: PokemonGroup::Field(PlayerSpec::Opponent),
        filter: PokemonFilter::Any,
        selection: Selection::Exactly(Expr::Const(1)),
        store: CHOSEN,
    })
    .and(also_damage(Target::Chosen(CHOSEN), amount))
}

fn flip_coins(count: Expr) -> Effect {
    Effect::FlipCoins {
        flips: Flips::Times(count),
        store: COINS,
    }
}

fn times(count: Expr, amount: u16) -> Expr {
    Expr::Mul(Box::new(count), Box::new(Expr::Const(amount)))
}

fn choose_opponent_bench(store: Var) -> Effect {
    Effect::ChoosePokemon {
        chooser: PlayerSpec::You,
        from: PokemonGroup::Bench(PlayerSpec::Opponent),
        filter: PokemonFilter::Any,
        selection: Selection::Exactly(Expr::Const(1)),
        store,
    }
}

#[cfg(test)]
mod tests {
    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
    use ptcg_engine::{
        CardId, Choice, CoinFace::Heads, CoinFace::Tails, DamageCounters, DamageMark, DecisionKind,
        EnergyType, Event, NewActiveReason, Outcome, PokemonTag, PokemonTags, SpecialCondition,
        TrainerKind, Weakness, WeaknessModifier, Zone,
    };

    use crate::data::{BasicEnergy, CardData, PokemonAttack, Regulation};
    use crate::testing::{attack, basic, db, energy, trainer};

    const USER: CardId = CardId(1);
    const TARGET: CardId = CardId(2);
    const BENCHED: CardId = CardId(3);
    const FILL: CardId = CardId(4);
    const WATER: CardId = CardId(5);

    /// ワザを使う HP 100 のポケモンと、相手の HP 200 のバトルポケモン、炎 ×2 の弱点を持つ
    /// 相手のベンチポケモン。
    fn scenario(text: &str, damage: Option<(u16, Option<DamageMark>)>) -> Scenario {
        let mut user = basic(USER.0, "つかうポケモン", 100);
        user.attacks.push(attack(damage, text));
        let mut benched = basic(BENCHED.0, "ベンチのポケモン", 100);
        benched.weakness = Some(Weakness {
            energy_type: EnergyType::Fire,
            modifier: WeaknessModifier::Times(2),
        });
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 200)),
            CardData::Pokemon(benched),
            energy(FILL.0),
        ]);
        let side = |active| Side::new().active(active).deck([FILL; 3]).prizes([FILL; 2]);
        Scenario::new(cards)
            .you(side(USER))
            .opponent(side(TARGET).bench(BENCHED))
    }

    /// ワザを使い、相手の番の行動を待つところまで進める。
    fn attack_and_pass(game: &mut Game) {
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    }

    #[effect_test("このポケモンにも10ダメージ。")]
    fn damages_this_pokemon_too() {
        let mut game = scenario("このポケモンにも10ダメージ。", Some((30, None))).build();
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
        assert_eq!(game.damage_counters(YOU), DamageCounters(1));
    }

    #[effect_test(
        "相手のベンチポケモン1匹にも、20ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
    )]
    fn damages_a_chosen_benched_pokemon_without_weakness() {
        let mut game = scenario(
            "相手のベンチポケモン1匹にも、20ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
            Some((30, None)),
        )
        .build();
        game.use_attack(0);
        let benched = game.bench(OPPONENT, 0).card();
        game.choose(benched);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
        // 弱点は炎 ×2 だが、ベンチには計算しない（上級ガイド p.22）
        assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(2));
    }

    #[effect_test("コインを1回投げオモテなら、20ダメージ追加。")]
    fn adds_damage_on_heads() {
        let text = "コインを1回投げオモテなら、20ダメージ追加。";
        let damage = Some((10, Some(DamageMark::Plus)));
        let mut game = scenario(text, damage).coins([Heads]).build();
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));

        let mut game = scenario(text, damage).coins([Tails]).build();
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
    }

    #[effect_test("コインを3回投げ、オモテの数×10ダメージ。")]
    fn damage_times_heads() {
        let text = "コインを3回投げ、オモテの数×10ダメージ。";
        let damage = Some((10, Some(DamageMark::Times)));
        let mut game = scenario(text, damage).coins([Heads, Tails, Heads]).build();
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));

        let mut game = scenario(text, damage).coins([Tails; 3]).build();
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
    }

    #[effect_test("このポケモンのHPを「20」回復する。")]
    fn heals_this_pokemon() {
        let mut game = scenario("このポケモンのHPを「20」回復する。", Some((30, None))).build();
        let user = game.active(YOU).card();
        game.place_damage_counters(user, 5);
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(YOU), DamageCounters(3));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
    }

    #[effect_test("おたがいのバトルポケモンについているエネルギーの数×30ダメージ追加。")]
    fn adds_damage_for_energies_on_both_active_pokemon() {
        let text = "おたがいのバトルポケモンについているエネルギーの数×30ダメージ追加。";
        let mut user = basic(USER.0, "つかうポケモン", 100);
        user.attacks
            .push(attack(Some((30, Some(DamageMark::Plus))), text));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 300)),
            CardData::Pokemon(basic(BENCHED.0, "ベンチのポケモン", 100)),
            energy(FILL.0),
        ]);
        let side = |s: Side| s.deck([FILL; 3]).prizes([FILL; 2]);
        let mut game = Scenario::new(cards)
            .you(side(Side::new().active(pokemon(USER).energies([FILL; 2]))))
            .opponent(side(
                Side::new()
                    .active(pokemon(TARGET).energies([FILL]))
                    .bench(pokemon(BENCHED).energies([FILL; 3])),
            ))
            .build();
        attack_and_pass(&mut game);
        // ベンチポケモンのエネルギーは数えない。30 + 3 × 30。
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(12));
    }

    /// オーガポン みどりのめんex などのテラスタルは、ベンチにいるかぎりワザのダメージを受けない。
    #[test]
    fn benched_terastal_pokemon_takes_no_attack_damage() {
        let text =
            "相手のベンチポケモン1匹にも、20ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
        let mut user = basic(USER.0, "つかうポケモン", 100);
        user.attacks.push(attack(Some((30, None)), text));
        let mut terastal = basic(BENCHED.0, "テラスタルのポケモン", 210);
        terastal.tags =
            PokemonTags::new([PokemonTag::Ex, PokemonTag::Terastal, PokemonTag::RuleBox]).unwrap();
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 200)),
            CardData::Pokemon(terastal),
            energy(FILL.0),
        ]);
        let side = |active| Side::new().active(active).deck([FILL; 3]).prizes([FILL; 2]);
        let mut game = Scenario::new(cards)
            .you(side(USER))
            .opponent(side(TARGET).bench(BENCHED))
            .build();
        game.use_attack(0);
        let benched = game.bench(OPPONENT, 0).card();
        game.choose(benched);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
        assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(0));
    }

    #[effect_test("自分の山札を2枚引く。")]
    fn draws_cards() {
        let mut game = scenario("自分の山札を2枚引く。", None).build();
        attack_and_pass(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand), [FILL; 2]);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
    }

    /// ワザを使う HP 100 のポケモンと、ワザ 50 を持つ相手の HP 500 のバトルポケモン、
    /// 基本水エネルギー（[`WATER`]）。山札とサイドは炎エネルギー（[`FILL`]）。
    fn water_scenario(
        text: &str,
        damage: Option<(u16, Option<DamageMark>)>,
        you: impl FnOnce(Side) -> Side,
    ) -> Scenario {
        let mut user = basic(USER.0, "つかうポケモン", 100);
        user.attacks.push(attack(damage, text));
        let mut target = basic(TARGET.0, "うけるポケモン", 500);
        target.attacks.push(attack(Some((50, None)), ""));
        let water = CardData::BasicEnergy(BasicEnergy {
            id: WATER,
            name: "基本水エネルギー".to_owned(),
            expansion: "SV1S".to_owned(),
            regulations: vec![Regulation::Standard],
            energy_type: EnergyType::Water,
        });
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(target),
            energy(FILL.0),
            water,
        ]);
        Scenario::new(cards)
            .you(you(Side::new().active(USER).prizes([FILL; 2])))
            .opponent(Side::new().active(TARGET).deck([FILL; 3]).prizes([FILL; 2]))
    }

    /// 山札を切った数。
    fn shuffles(game: &mut Game) -> usize {
        game.state_mut()
            .take_events()
            .events()
            .filter(|event| matches!(event, Event::DeckShuffled { .. }))
            .count()
    }

    #[effect_test(
        "自分の山札を上から6枚トラッシュし、その中にある「基本水エネルギー」の枚数×100ダメージ。"
    )]
    fn discards_deck_top_and_counts_the_energy() {
        let text = "自分の山札を上から6枚トラッシュし、その中にある「基本水エネルギー」の枚数×100ダメージ。";
        let damage = Some((100, Some(DamageMark::Times)));
        let deck = [WATER, FILL, WATER, WATER, FILL, FILL, WATER];
        let mut game = water_scenario(text, damage, |side| side.deck(deck)).build();
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(30));
        assert_eq!(game.ids(YOU, Zone::Deck), [WATER]);
        assert_eq!(game.ids(YOU, Zone::Discard).len(), 6);

        // 山札が 6 枚に足りなければ、あるだけトラッシュする（上級ガイド p.17）。
        let mut game = water_scenario(text, damage, |side| side.deck([WATER, FILL])).build();
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(10));
        assert_eq!(game.ids(YOU, Zone::Discard), [WATER, FILL]);
    }

    #[effect_test(
        "自分のトラッシュにある「基本水エネルギー」をすべて相手に見せ、その枚数×20ダメージ。\
         その後、見せたエネルギーを山札にもどして切る。"
    )]
    fn counts_discarded_energy_then_shuffles_it_back() {
        let text = "自分のトラッシュにある「基本水エネルギー」をすべて相手に見せ、その枚数×20ダメージ。\
                    その後、見せたエネルギーを山札にもどして切る。";
        let damage = Some((20, Some(DamageMark::Times)));
        let mut game = water_scenario(text, damage, |side| {
            side.deck([FILL; 3]).discard([WATER, FILL, WATER])
        })
        .build();
        game.state_mut().take_events();
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(4));
        assert_eq!(game.ids(YOU, Zone::Discard), [FILL]);
        let mut deck = game.ids(YOU, Zone::Deck);
        deck.sort();
        assert_eq!(deck, [FILL, FILL, FILL, WATER, WATER]);
        assert_eq!(shuffles(&mut game), 1);

        // もどすエネルギーが無ければ、山札を切らない。
        let mut game =
            water_scenario(text, damage, |side| side.deck([FILL; 3]).discard([FILL])).build();
        game.state_mut().take_events();
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
        assert_eq!(shuffles(&mut game), 0);
    }

    #[effect_test("このポケモンについているエネルギーを2個選び、トラッシュする。")]
    fn discards_chosen_energy_from_this_pokemon() {
        let text = "このポケモンについているエネルギーを2個選び、トラッシュする。";
        let mut game = water_scenario(text, Some((130, None)), |side| {
            side.active(pokemon(USER).energies([WATER, WATER, FILL]))
                .deck([FILL; 3])
        })
        .build();
        game.use_attack(0);
        // ダメージを与えてから選ぶ。
        assert!(matches!(
            game.waiting(),
            (YOU, DecisionKind::EffectChoice { .. })
        ));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(13));
        let energies = game.active(YOU).energies().to_vec();
        game.choose(energies[0]);
        game.choose(energies[2]);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.active(YOU).energies(), [energies[1]]);
        assert_eq!(game.ids(YOU, Zone::Discard), [WATER, FILL]);
    }

    #[effect_test("次の相手の番、このポケモンが受けるワザのダメージは「-30」される。")]
    fn reduces_damage_during_the_next_opponent_turn() {
        let text = "次の相手の番、このポケモンが受けるワザのダメージは「-30」される。";
        let mut game = water_scenario(text, Some((10, None)), |side| side.deck([FILL; 3])).build();
        attack_and_pass(&mut game);
        game.use_attack(0);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(YOU), DamageCounters(2));
        // その次の相手の番には働かない。
        game.end_turn();
        game.use_attack(0);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(YOU), DamageCounters(7));
    }

    #[effect_test("次の相手の番、このワザを受けたポケモンは、にげられない。")]
    fn the_attacked_pokemon_cannot_retreat_during_the_next_opponent_turn() {
        let text = "次の相手の番、このワザを受けたポケモンは、にげられない。";
        let mut user = basic(USER.0, "つかうポケモン", 100);
        user.attacks.push(attack(Some((10, None)), text));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 200)),
            energy(FILL.0),
        ]);
        let side = |s: Side| s.deck([FILL; 3]).prizes([FILL; 2]);
        let mut game = Scenario::new(cards)
            .you(side(Side::new().active(USER)))
            .opponent(side(
                Side::new()
                    .active(pokemon(TARGET).energies([FILL; 2]))
                    .bench(TARGET),
            ))
            .build();
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
        assert!(!game.offers(Choice::Retreat));
        // その次の相手の番には、にげられる。
        game.end_turn();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        game.end_turn();
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert!(game.offers(Choice::Retreat));
    }

    /// 名前を付けたワザ。
    fn named_attack(name: &str, damage: u16, text: &str) -> PokemonAttack {
        PokemonAttack {
            name: name.to_owned(),
            ..attack(Some((damage, None)), text)
        }
    }

    fn fighting_energy(id: u32) -> CardData {
        CardData::BasicEnergy(BasicEnergy {
            id: CardId(id),
            name: "基本闘エネルギー".to_owned(),
            expansion: "M1L".to_owned(),
            regulations: vec![Regulation::Standard],
            energy_type: EnergyType::Fighting,
        })
    }

    #[effect_test("次の自分の番、このポケモンは「かそくづき」が使えない。")]
    fn named_attack_is_unusable_during_next_own_turn() {
        let mut user = basic(USER.0, "つかうポケモン", 100);
        user.attacks.push(named_attack("ジャブ", 10, ""));
        user.attacks.push(named_attack(
            "かそくづき",
            30,
            "次の自分の番、このポケモンは「かそくづき」が使えない。",
        ));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 300)),
            energy(FILL.0),
        ]);
        let side = |active| Side::new().active(active).deck([FILL; 8]).prizes([FILL; 2]);
        let mut game = Scenario::new(cards)
            .you(side(USER))
            .opponent(side(TARGET))
            .build();
        game.use_attack(1);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
        game.end_turn();
        // 次の自分の番は、ほかのワザだけが使える。
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.offered_attacks(), [0]);
        game.end_turn();
        game.end_turn();
        assert_eq!(game.offered_attacks(), [0, 1]);
    }

    #[effect_test(
        "自分のトラッシュから「基本闘エネルギー」を3枚まで選び、ベンチポケモンに好きなようにつける。"
    )]
    fn attaches_energy_from_discard_to_benched_pokemon_as_you_like() {
        const TEXT: &str = "自分のトラッシュから「基本闘エネルギー」を3枚まで選び、ベンチポケモンに好きなようにつける。";
        const FIGHTING: CardId = CardId(5);
        let mut user = basic(USER.0, "つかうポケモン", 100);
        user.attacks.push(attack(Some((130, None)), TEXT));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 300)),
            CardData::Pokemon(basic(BENCHED.0, "ベンチのポケモン", 100)),
            energy(FILL.0),
            fighting_energy(FIGHTING.0),
        ]);
        let mut game = Scenario::new(cards.clone())
            .you(
                Side::new()
                    .active(USER)
                    .bench(BENCHED)
                    .bench(BENCHED)
                    .deck([FILL; 3])
                    .prizes([FILL; 2])
                    .discard([FIGHTING, FILL, FIGHTING, FIGHTING, FIGHTING]),
            )
            .opponent(Side::new().active(TARGET).deck([FILL; 3]).prizes([FILL; 2]))
            .build();
        game.use_attack(0);
        // 炎エネルギーは選べない。基本闘エネルギーを 3 枚選ぶ。
        for _ in 0..3 {
            let choices = game.decision().choices().to_vec();
            let Some(&Choice::Card(card)) = choices.first() else {
                panic!("カードを選ぶ判断ではない：{choices:?}");
            };
            assert_eq!(game.id_of(card), FIGHTING);
            game.choose(card);
        }
        // 1 枚ずつ、つけるカードとつける先を選ぶ。1 匹目に 2 枚、2 匹目に 1 枚。
        let (first, second) = (game.bench(YOU, 0).card(), game.bench(YOU, 1).card());
        for to in [first, second, first] {
            let choices = game.decision().choices().to_vec();
            let Some(&Choice::Card(card)) = choices.first() else {
                panic!("カードを選ぶ判断ではない：{choices:?}");
            };
            assert_eq!(game.id_of(card), FIGHTING);
            game.choose(card);
            game.choose(to);
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.bench(YOU, 0).energies().len(), 2);
        assert_eq!(game.bench(YOU, 1).energies().len(), 1);
        assert_eq!(game.ids(YOU, Zone::Discard), [FILL, FIGHTING]);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(13));

        // ベンチが空なら、エネルギーを選ばずにダメージだけを与える。
        let mut game = Scenario::new(cards)
            .you(
                Side::new()
                    .active(USER)
                    .deck([FILL; 3])
                    .prizes([FILL; 2])
                    .discard([FIGHTING; 3]),
            )
            .opponent(Side::new().active(TARGET).deck([FILL; 3]).prizes([FILL; 2]))
            .build();
        attack_and_pass(&mut game);
        assert_eq!(game.ids(YOU, Zone::Discard), [FIGHTING; 3]);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(13));
    }

    #[effect_test(
        "自分のベンチに「ルナトーン」がいないなら、このワザは失敗。このワザのダメージは弱点・抵抗力を計算しない。"
    )]
    fn fails_without_named_pokemon_and_ignores_weakness() {
        const TEXT: &str = "自分のベンチに「ルナトーン」がいないなら、このワザは失敗。このワザのダメージは弱点・抵抗力を計算しない。";
        let mut user = basic(USER.0, "ソルロック", 110);
        user.attacks.push(attack(Some((70, None)), TEXT));
        let mut target = basic(TARGET.0, "うけるポケモン", 300);
        target.weakness = Some(Weakness {
            energy_type: EnergyType::Fire,
            modifier: WeaknessModifier::Times(2),
        });
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(target),
            CardData::Pokemon(basic(BENCHED.0, "ルナトーン", 110)),
            energy(FILL.0),
        ]);
        let build = |you: Side| {
            Scenario::new(cards.clone())
                .you(you.deck([FILL; 3]).prizes([FILL; 2]))
                .opponent(Side::new().active(TARGET).deck([FILL; 3]).prizes([FILL; 2]))
                .build()
        };
        let mut game = build(Side::new().active(USER).bench(BENCHED));
        attack_and_pass(&mut game);
        // 弱点は炎 ×2 だが計算しない。
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(7));

        // バトル場にいてもベンチにいなければ失敗する。
        let mut game = build(Side::new().active(USER));
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
    }

    #[effect_test("自分の山札からたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。")]
    fn puts_basic_pokemon_from_deck_onto_bench() {
        let mut game = scenario(
            "自分の山札からたねポケモンを2枚まで選び、ベンチに出す。そして山札を切る。",
            None,
        )
        .you(
            Side::new()
                .active(USER)
                .deck([BENCHED, FILL, BENCHED, BENCHED])
                .prizes([FILL; 2]),
        )
        .build();
        game.use_attack(0);
        for _ in 0..2 {
            let choices = game.decision().choices().to_vec();
            let Some(&Choice::Card(card)) = choices.first() else {
                panic!("カードを選ぶ判断ではない：{choices:?}");
            };
            game.choose(card);
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.id_of(game.bench(YOU, 0).card()), BENCHED);
        assert_eq!(game.id_of(game.bench(YOU, 1).card()), BENCHED);
        assert_eq!(game.ids(YOU, Zone::Deck).len(), 2);
    }

    #[effect_test("相手のバトルポケモンをこんらんにする。")]
    fn confuses_the_opponents_active() {
        let mut game = scenario("相手のバトルポケモンをこんらんにする。", Some((60, None))).build();
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(6));
        assert!(
            game.active(OPPONENT)
                .conditions()
                .has(SpecialCondition::Confused)
        );
    }

    /// 相手のベンチにいるテラスタルのポケモン ex。HP 320。
    fn terastal(id: CardId) -> CardData {
        let mut pokemon = basic(id.0, "テラスタルのポケモン", 320);
        pokemon.tags =
            PokemonTags::new([PokemonTag::Ex, PokemonTag::Terastal, PokemonTag::RuleBox]).unwrap();
        CardData::Pokemon(pokemon)
    }

    #[effect_test("ダメカン6個を、相手のベンチポケモンに好きなようにのせる。")]
    fn places_damage_counters_on_the_bench_as_you_like() {
        const TERASTAL: CardId = CardId(5);
        let text = "ダメカン6個を、相手のベンチポケモンに好きなようにのせる。";
        let mut user = basic(USER.0, "ドラパルトex", 320);
        user.attacks.push(attack(Some((50, None)), text));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 200)),
            CardData::Pokemon(basic(BENCHED.0, "ベンチのポケモン", 100)),
            energy(FILL.0),
            terastal(TERASTAL),
        ]);
        let side = |s: Side| s.deck([FILL; 3]).prizes([FILL; 2]);
        let mut game = Scenario::new(cards.clone())
            .you(side(Side::new().active(USER)))
            .opponent(side(
                Side::new().active(TARGET).bench(BENCHED).bench(TERASTAL),
            ))
            .build();
        game.use_attack(0);
        let benched = game.bench(OPPONENT, 0).card();
        let terastal = game.bench(OPPONENT, 1).card();
        // バトルポケモンにはのせられない。
        assert!(!game.offers(Choice::Card(game.active(OPPONENT).card())));
        for pokemon in [benched, benched, benched, benched, terastal, terastal] {
            game.choose(pokemon);
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
        assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(4));
        // ダメカンをのせるのはダメージではないので、ベンチのテラスタルにものる。
        assert_eq!(game.bench(OPPONENT, 1).damage_counters(), DamageCounters(2));

        // 相手のベンチが空なら、のせずに終える。
        let mut game = Scenario::new(cards)
            .you(side(Side::new().active(USER)))
            .opponent(side(Side::new().active(TARGET)))
            .build();
        attack_and_pass(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    }

    /// 「相手のポケモン1匹に、{n}ダメージ。」のワザで、相手のバトルポケモン（弱点 炎 ×2）、
    /// ベンチポケモン（弱点 炎 ×2）、ベンチのテラスタルのポケモンを順にねらう。
    fn damages_a_chosen_opponents_pokemon(text: &str) {
        const TERASTAL: CardId = CardId(5);
        let weak = |id: CardId, name: &str| {
            let mut pokemon = basic(id.0, name, 200);
            pokemon.weakness = Some(Weakness {
                energy_type: EnergyType::Fire,
                modifier: WeaknessModifier::Times(2),
            });
            CardData::Pokemon(pokemon)
        };
        let mut user = basic(USER.0, "キチキギスex", 210);
        user.attacks.push(attack(None, text));
        let cards = db(vec![
            CardData::Pokemon(user),
            weak(TARGET, "うけるポケモン"),
            weak(BENCHED, "ベンチのポケモン"),
            energy(FILL.0),
            terastal(TERASTAL),
        ]);
        let side = |s: Side| s.deck([FILL; 3]).prizes([FILL; 2]);
        let game = || {
            Scenario::new(cards.clone())
                .you(side(Side::new().active(USER)))
                .opponent(side(
                    Side::new().active(TARGET).bench(BENCHED).bench(TERASTAL),
                ))
                .build()
        };
        let expected = [
            (None, DamageCounters(6)),
            (Some(0), DamageCounters(3)),
            (Some(1), DamageCounters(0)),
        ];
        for (bench, counters) in expected {
            let mut game = game();
            game.use_attack(0);
            let target = match bench {
                None => game.active(OPPONENT).card(),
                Some(index) => game.bench(OPPONENT, index).card(),
            };
            game.choose(target);
            assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
            let damage = match bench {
                None => game.damage_counters(OPPONENT),
                Some(index) => game.bench(OPPONENT, index).damage_counters(),
            };
            // バトルポケモンは弱点を計算し、ベンチは計算しない（上級ガイド p.22）。
            // ベンチのテラスタルはワザのダメージを受けない。
            assert_eq!(damage, counters, "ベンチ {bench:?}");
        }
    }

    #[effect_test("相手のポケモン1匹に、30ダメージ。［ベンチは弱点・抵抗力を計算しない。］")]
    fn damages_a_chosen_opponents_pokemon_bracketed() {
        damages_a_chosen_opponents_pokemon(
            "相手のポケモン1匹に、30ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        );
    }

    #[effect_test("相手のポケモン1匹に、30ダメージ。ベンチは弱点・抵抗力を計算しない。")]
    fn damages_a_chosen_opponents_pokemon_unbracketed() {
        damages_a_chosen_opponents_pokemon(
            "相手のポケモン1匹に、30ダメージ。ベンチは弱点・抵抗力を計算しない。",
        );
    }

    #[effect_test("次の相手の番、相手は手札からグッズを出して使えない。")]
    fn opponent_cannot_play_items_during_their_next_turn() {
        const ITEM: CardId = CardId(5);
        const BASIC: CardId = CardId(6);
        let text = "次の相手の番、相手は手札からグッズを出して使えない。";
        let mut user = basic(USER.0, "スボミー", 30);
        user.attacks.push(attack(Some((10, None)), text));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 200)),
            CardData::Pokemon(basic(BASIC.0, "山札のポケモン", 60)),
            energy(FILL.0),
            trainer(
                ITEM.0,
                TrainerKind::Item,
                "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。",
            ),
        ]);
        let side = |s: Side| s.deck([BASIC, FILL, FILL, FILL]).prizes([FILL; 2]);
        let mut game = Scenario::new(cards)
            .you(side(Side::new().active(USER).bench(TARGET)))
            .opponent(side(Side::new().active(TARGET).hand([ITEM])))
            .build();
        game.use_attack(0);
        let item = game.in_hand(OPPONENT, ITEM);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert!(!game.offers(Choice::Play { card: item }));
        game.end_turn();
        // 働くのは次の相手の番だけ。
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        game.end_turn();
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert!(game.offers(Choice::Play { card: item }));
    }

    #[effect_test("このポケモンと、ついているすべてのカードを、手札にもどす。")]
    fn returns_this_pokemon_and_attached_cards_to_hand() {
        let text = "このポケモンと、ついているすべてのカードを、手札にもどす。";
        let mut user = basic(USER.0, "ニャースex", 170);
        user.attacks.push(attack(Some((60, None)), text));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(TARGET.0, "うけるポケモン", 200)),
            energy(FILL.0),
        ]);
        let side = |s: Side| s.deck([FILL; 3]).prizes([FILL; 2]);
        let mut game = Scenario::new(cards.clone())
            .you(side(
                Side::new()
                    .active(pokemon(USER).energies([FILL, FILL]))
                    .bench(TARGET),
            ))
            .opponent(side(Side::new().active(TARGET)))
            .build();
        game.use_attack(0);
        // バトル場が空いたので、ベンチから出す。
        assert_eq!(
            game.waiting(),
            (
                YOU,
                DecisionKind::NewActive {
                    reason: NewActiveReason::KnockedOut
                }
            )
        );
        let benched = game.bench(YOU, 0).card();
        game.choose(benched);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(6));
        assert_eq!(game.ids(YOU, Zone::Hand), [USER, FILL, FILL]);
        assert_eq!(game.ids(YOU, Zone::Discard), []);

        // ベンチにポケモンがいなければ、場にポケモンがいなくなって負ける（上級ガイド p.13）。
        let mut game = Scenario::new(cards)
            .you(side(Side::new().active(USER)))
            .opponent(side(Side::new().active(TARGET)))
            .build();
        game.use_attack(0);
        assert_eq!(game.outcome(), Outcome::Win(OPPONENT));
    }
}
