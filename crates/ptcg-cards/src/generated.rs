//! 効果文から自動で組み立てた効果の登録（docs/design-cards.md 10 章）。
//!
//! `generated/` のファイルは `tools/assemble` の `generate` が書くので、手で直さない。誤りは
//! `tools/assemble` の句の型で直して生成し直すか、[`crate::effects`] に手で書いた登録で置き換える。
//! ここには、生成したコードが使う短い書き方だけを手で書く。

mod cards;
mod damage;
mod energy;
mod field;
mod next_turn;
mod status;

use ptcg_engine::{ContinuousEffect, Duration, Effect, Expr, PlayerSpec, Target};

use crate::registry::{AttackText, Entry, ParamError, Params};

/// 自動で組み立てたワザの登録。ファイルごと。
pub(crate) const ATTACKS: &[&[Entry<AttackText>]] = &[
    cards::ATTACKS,
    damage::ATTACKS,
    energy::ATTACKS,
    field::ATTACKS,
    next_turn::ATTACKS,
    status::ATTACKS,
];

/// 自動で組み立てたワザの登録 1 つ。今の句の型で組み立てた結果と同じかを、`tools/assemble` の
/// テストが確かめるのに使う。
#[derive(Debug, Clone, Copy)]
pub struct GeneratedAttack(&'static Entry<AttackText>);

impl GeneratedAttack {
    /// 登録の鍵。効果文か、`{card_name}` を含む型。
    #[must_use]
    pub fn key(self) -> &'static str {
        self.0.key
    }

    /// 型の値から部品を作る。
    ///
    /// # Errors
    ///
    /// 型の値を引けないとき。
    pub fn build(self, params: &Params) -> Result<AttackText, ParamError> {
        (self.0.build)(params)
    }
}

/// 自動で組み立てたワザの登録のすべて。
pub fn generated_attacks() -> impl Iterator<Item = GeneratedAttack> {
    ATTACKS.iter().copied().flatten().map(GeneratedAttack)
}

const fn n(value: u16) -> Expr {
    Expr::Const(value)
}

fn add(a: Expr, b: Expr) -> Expr {
    Expr::Add(Box::new(a), Box::new(b))
}

fn sub(a: Expr, b: Expr) -> Expr {
    Expr::Sub(Box::new(a), Box::new(b))
}

fn mul(a: Expr, b: Expr) -> Expr {
    Expr::Mul(Box::new(a), Box::new(b))
}

fn min(a: Expr, b: Expr) -> Expr {
    Expr::Min(Box::new(a), Box::new(b))
}

/// 「のぞむなら、」
fn optional(effect: Effect) -> Effect {
    Effect::Optional {
        chooser: PlayerSpec::You,
        effect: Box::new(effect),
    }
}

/// 期間つきの継続効果をポケモンにかける。
fn continuous(target: Target, effect: ContinuousEffect, duration: Duration) -> Effect {
    Effect::ApplyContinuous {
        target,
        effect,
        duration,
    }
}

#[cfg(test)]
mod tests {
    use ptcg_cards_macros::effect_test;
    use ptcg_engine::testing::{OPPONENT, Scenario, Side};
    use ptcg_engine::{
        CardId, CoinFace::Heads, CoinFace::Tails, DamageCounters, DecisionKind, SpecialCondition,
    };

    use super::*;
    use crate::data::CardData;
    use crate::registry::{Registry, normalize};
    use crate::testing::{attack, basic, db, energy};

    /// 効果の中身は句の型ごとのテスト（`tools/assemble`）で確かめる。ここでは、生成した登録が
    /// カードに当たり、対戦で働くことを確かめる。
    #[effect_test("コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。")]
    fn generated_registration_works_in_a_game() {
        let mut user = basic(1, "つかうポケモン", 100);
        user.attacks.push(attack(
            Some((30, None)),
            "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。",
        ));
        let cards = db(vec![
            CardData::Pokemon(user),
            CardData::Pokemon(basic(2, "うけるポケモン", 200)),
            energy(3),
        ]);
        let side = |active| {
            Side::new()
                .active(CardId(active))
                .deck([CardId(3); 3])
                .prizes([CardId(3); 2])
        };
        for (coin, paralyzed) in [(Heads, true), (Tails, false)] {
            let mut game = Scenario::new(cards.clone())
                .you(side(1))
                .opponent(side(2))
                .coins([coin])
                .build();
            game.use_attack(0);
            assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
            assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
            assert_eq!(
                game.active(OPPONENT)
                    .conditions()
                    .has(SpecialCondition::Paralyzed),
                paralyzed
            );
        }
    }

    /// 手で書いた型が当てはまる効果文は、生成しない。残っていれば生成し直していない。
    #[test]
    fn no_generated_text_has_a_hand_written_registration() {
        let registry = Registry::hand_written().unwrap();
        for attack in generated_attacks() {
            let text = normalize(&attack.key().replace("{card_name}", "ワザ"));
            assert!(
                registry.attacks.resolve(&text).unwrap().is_none(),
                "手で書いた登録が当てはまる: {}",
                attack.key()
            );
        }
    }
}
