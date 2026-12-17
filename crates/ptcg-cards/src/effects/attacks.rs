//! ワザの効果文の登録。

use ptcg_engine::{
    Effect, Expr, Flips, PlayerSpec, PokemonFilter, PokemonGroup, Selection, Target, Var,
};

use crate::registry::{
    AttackText, Entry, also_damage, attack, before_damage, bonus_damage, times_damage,
};

/// ダメージを決めるコインの結果を入れる変数。
const COINS: Var = Var(0);
/// ダメージを与えるポケモンを選んだ結果を入れる変数。
const CHOSEN: Var = Var(1);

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
    use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
    use ptcg_engine::{
        CardId, CoinFace::Heads, CoinFace::Tails, DamageCounters, DamageMark, DecisionKind,
        EnergyType, PokemonTag, PokemonTags, Weakness, WeaknessModifier, Zone,
    };

    use crate::data::CardData;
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
}
