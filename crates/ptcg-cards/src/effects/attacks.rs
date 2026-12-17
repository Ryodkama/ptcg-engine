//! ワザの効果文の登録。

use ptcg_engine::{
    CardFilter, CardSource, CardZone, Cond, ContinuousEffect, Destination, Duration, Effect, Expr,
    Flips, PlayerSpec, PokemonFilter, PokemonGroup, Selection, Target, Var,
};

use crate::registry::{
    AttackText, Entry, also_damage, attack, before_damage, bonus_damage, times_damage,
    without_weakness,
};

/// ダメージを決めるコインの結果を入れる変数。
const COINS: Var = Var(0);
/// ダメージを与えるポケモンを選んだ結果を入れる変数。
const CHOSEN: Var = Var(1);
/// 選んだカードを入れる変数。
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
        "自分の山札を{n}枚引く。"
        => |p| Effect::Draw {
            player: PlayerSpec::You,
            count: Expr::Const(p.n(0)?),
        }
    },
    // 「」はこのワザ自身の名前。進化やベンチにもどることで消える（上級ガイド p.33）。
    attack! {
        "次の自分の番、このポケモンは「{card_name}」が使えない。"
        => |p| Effect::Continuous {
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
];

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
    use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU};
    use ptcg_engine::{
        CardId, Choice, CoinFace::Heads, CoinFace::Tails, DamageCounters, DamageMark, DecisionKind,
        EnergyType, Weakness, WeaknessModifier, Zone,
    };

    use crate::data::{BasicEnergy, CardData, PokemonAttack, Regulation};
    use crate::testing::{attack, basic, db, energy};

    const USER: CardId = CardId(1);
    const TARGET: CardId = CardId(2);
    const BENCHED: CardId = CardId(3);
    const FILL: CardId = CardId(4);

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

    #[effect_test("自分の山札を2枚引く。")]
    fn draws_cards() {
        let mut game = scenario("自分の山札を2枚引く。", None).build();
        attack_and_pass(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand), [FILL; 2]);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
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
}
