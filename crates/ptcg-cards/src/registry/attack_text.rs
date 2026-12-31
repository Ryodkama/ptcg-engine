//! ワザの効果文から作る部品と、部品からワザの定義を組み立てる処理（docs/design-cards.md 4 章）。
//!
//! 「ダメージ追加」「×」「このポケモンにも」「ベンチにも」は効果ではなくダメージ計算の一部
//! （上級ガイド p.17〜22、docs/design-effects.md 2.2）なので、[`AttackDef::damage`] に入れる。
//! それ以外は段階 3（ダメージを与える前に）か段階 5 の効果に入れる。

use std::fmt;

use ptcg_engine::{
    AttackDef, Cond, Damage, DamageMark, DamageSpec, Effect, EnergyType, Expr, FirstTurn, Target,
    WeaknessRule,
};

/// ワザの効果文 1 つから作った部品の集まり。[`AttackText::and`] でつなぐ。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AttackText {
    before_damage: Vec<Effect>,
    modifiers: Vec<Modifier>,
    extra_damage: Vec<DamageSpec>,
    effects: Vec<Effect>,
    /// 相手のバトルポケモンへのダメージ（表記が無ければ、効果文のダメージ）の、弱点・抵抗力の計算。
    /// `None` なら通常どおり。
    weakness: Option<WeaknessRule>,
    /// 同じダメージで、受けるポケモンにかかっている効果を計算しない。
    ignores_effects: bool,
    /// 表記のダメージを与えるポケモン。`None` なら相手のバトルポケモン。
    aim: Option<Target>,
    /// ダメージの表記の無いワザにだけ使える。
    unprinted: bool,
    /// 使える条件。すべてを満たすときだけ使える。
    conditions: Vec<Cond>,
    /// 先攻プレイヤーの最初の番に使えるか。
    first_turn: FirstTurn,
    /// ベンチにいても使えるか。
    from_bench: bool,
    asleep: bool,
    /// 条件を満たすときに、もとの数のほかに使える、必要なエネルギー。
    alternate_cost: Option<(Cond, Vec<EnergyType>)>,
    /// VSTAR パワーのワザか。
    vstar_power: bool,
    /// GX ワザか。
    gx_attack: bool,
}

/// ダメージの表記の記号（＋、×、−）に対応する、素点の変え方。
#[derive(Debug, Clone, PartialEq, Eq)]
enum Modifier {
    Plus(Expr),
    /// 掛ける数と、効果文の「×{n}ダメージ」の `{n}`。
    Times(Expr, u16),
    Minus(Expr),
    /// 条件を満たせば、この数になる。
    Become(Cond, u16),
}

impl Modifier {
    fn mark(&self) -> Option<DamageMark> {
        match self {
            Modifier::Plus(_) => Some(DamageMark::Plus),
            Modifier::Times(..) => Some(DamageMark::Times),
            Modifier::Minus(_) => Some(DamageMark::Minus),
            Modifier::Become(..) => None,
        }
    }
}

/// ワザの効果文の部品 1 つ。作る関数と 1 対 1 に対応する。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextPart<'a> {
    /// [`before_damage`]
    BeforeDamage(&'a Effect),
    /// [`bonus_damage`]
    Bonus(&'a Expr),
    /// [`times_damage`]
    Times(&'a Expr, u16),
    /// [`minus_damage`]
    Minus(&'a Expr),
    /// [`become_damage`]
    Become(&'a Cond, u16),
    /// [`also_damage`]
    AlsoDamage(&'a DamageSpec),
    /// 相手のバトルポケモンへのダメージの弱点・抵抗力の計算（[`damage_weakness`]）。
    Weakness(WeaknessRule),
    /// [`ignoring_effects`]
    IgnoringEffects,
    /// [`aimed_at`]
    AimedAt(Target),
    /// [`unprinted`]
    Unprinted,
    /// [`usable_when`]
    UsableWhen(&'a Cond),
    /// [`usable_on_first_turn`]
    UsableOnFirstTurn,
    /// [`usable_from_bench`]
    UsableFromBench,
    /// [`usable_asleep`]
    UsableAsleep,
    /// [`alternate_cost`]
    AlternateCost(&'a Cond, &'a [EnergyType]),
    /// [`vstar_power`]
    VstarPower,
    /// [`gx_attack`]
    GxAttack,
    /// [`effects`]
    Effects(&'a Effect),
}

impl AttackText {
    /// 部品の一覧。この順に [`AttackText::and`] でつなぐと、同じ値になる。
    #[must_use]
    pub fn parts(&self) -> Vec<TextPart<'_>> {
        let before = self.before_damage.iter().map(TextPart::BeforeDamage);
        let modifiers = self.modifiers.iter().map(|modifier| match modifier {
            Modifier::Plus(e) => TextPart::Bonus(e),
            Modifier::Times(e, unit) => TextPart::Times(e, *unit),
            Modifier::Minus(e) => TextPart::Minus(e),
            Modifier::Become(cond, damage) => TextPart::Become(cond, *damage),
        });
        let extra = self.extra_damage.iter().map(TextPart::AlsoDamage);
        let ignoring = self.ignores_effects.then_some(TextPart::IgnoringEffects);
        let unprinted = self.unprinted.then_some(TextPart::Unprinted);
        let first_turn = match self.first_turn {
            FirstTurn::Allowed => Some(TextPart::UsableOnFirstTurn),
            FirstTurn::Forbidden => None,
        };
        let conditions = self.conditions.iter().map(TextPart::UsableWhen);
        let cost = self.alternate_cost.iter();
        let cost = cost.map(|(cond, cost)| TextPart::AlternateCost(cond, cost));
        let from_bench = self.from_bench.then_some(TextPart::UsableFromBench);
        let asleep = self.asleep.then_some(TextPart::UsableAsleep);
        first_turn
            .into_iter()
            .chain(from_bench)
            .chain(asleep)
            .chain(conditions)
            .chain(cost)
            .chain(before)
            .chain(modifiers)
            .chain(self.aim.map(TextPart::AimedAt))
            .chain(extra)
            .chain(unprinted)
            .chain(self.weakness.map(TextPart::Weakness))
            .chain(ignoring)
            .chain(self.effects.iter().map(TextPart::Effects))
            .chain(self.vstar_power.then_some(TextPart::VstarPower))
            .chain(self.gx_attack.then_some(TextPart::GxAttack))
            .collect()
    }

    /// `other` の部品を後ろにつなぐ。効果は文の順に並ぶ。
    #[must_use]
    pub fn and(mut self, other: AttackText) -> AttackText {
        self.before_damage.extend(other.before_damage);
        self.modifiers.extend(other.modifiers);
        self.extra_damage.extend(other.extra_damage);
        self.effects.extend(other.effects);
        self.weakness = other.weakness.or(self.weakness);
        self.ignores_effects |= other.ignores_effects;
        self.aim = other.aim.or(self.aim);
        self.unprinted |= other.unprinted;
        self.vstar_power |= other.vstar_power;
        self.gx_attack |= other.gx_attack;
        self.from_bench |= other.from_bench;
        self.asleep |= other.asleep;
        self.conditions.extend(other.conditions);
        self.alternate_cost = other.alternate_cost.or(self.alternate_cost);
        self.first_turn = match self.first_turn {
            FirstTurn::Allowed => FirstTurn::Allowed,
            FirstTurn::Forbidden => other.first_turn,
        };
        self
    }

    /// ダメージの表記 `printed` と合わせて、ワザの定義を組み立てる。
    ///
    /// # Errors
    ///
    /// 表記の記号と素点の変え方の部品が合わないか、「×{n}ダメージ」の数が表記の数と違うか、表記の無い
    /// ワザだけの部品が表記のあるワザにあるとき。
    pub fn into_def(self, printed: Option<Damage>) -> Result<AttackDef, AttackTextError> {
        // 「{n}×」の表記のダメージを、効果文が与える先も含めて言うワザ（「相手のポケモン1匹に、〜の数×{n}ダメージ」）。
        let printed = printed.filter(|printed| !(self.unprinted && self.states_whole(*printed)));
        if self.unprinted && printed.is_some() {
            return Err(AttackTextError::Printed);
        }
        let main = match (printed, self.modifiers.as_slice()) {
            (None, []) => None,
            (None, [modifier]) => {
                return Err(AttackTextError::MarkMismatch(None, modifier.mark()));
            }
            (Some(damage), []) => match damage.mark {
                None => Some(Expr::Const(damage.base)),
                Some(mark) => return Err(AttackTextError::MarkMismatch(Some(mark), None)),
            },
            (Some(damage), [modifier]) => {
                let base = Box::new(Expr::Const(damage.base));
                let expr = match (damage.mark, modifier.clone()) {
                    (Some(DamageMark::Plus), Modifier::Plus(e)) => Expr::Add(base, Box::new(e)),
                    (Some(DamageMark::Times), Modifier::Times(e, unit)) => {
                        if unit != damage.base {
                            return Err(AttackTextError::TimesUnit {
                                printed: damage.base,
                                text: unit,
                            });
                        }
                        Expr::Mul(base, Box::new(e))
                    }
                    (Some(DamageMark::Minus), Modifier::Minus(e)) => Expr::Sub(base, Box::new(e)),
                    (None, Modifier::Become(cond, damage)) => {
                        let holds = Expr::Holds(Box::new(cond.clone()));
                        let not = Expr::Holds(Box::new(Cond::Not(Box::new(cond))));
                        let changed = Expr::Mul(Box::new(Expr::Const(damage)), Box::new(holds));
                        let same = Expr::Mul(base, Box::new(not));
                        Expr::Add(Box::new(same), Box::new(changed))
                    }
                    (mark, _) => {
                        return Err(AttackTextError::MarkMismatch(mark, modifier.mark()));
                    }
                };
                Some(expr)
            }
            (_, [_, _, ..]) => return Err(AttackTextError::TwoModifiers),
        };
        let mut extra_damage = self.extra_damage;
        let changes_damage = self.weakness.is_some() || self.ignores_effects;
        if main.is_none() && changes_damage {
            // 表記の無いワザでは、「このワザのダメージ」は効果文のダメージを指す。
            let [spec] = extra_damage.as_mut_slice() else {
                return Err(AttackTextError::NoDamage);
            };
            spec.weakness = self.weakness.unwrap_or(spec.weakness);
            spec.ignores_effects = self.ignores_effects;
        }
        let main = main.map(|base| {
            let opponents = Target::Active(ptcg_engine::PlayerSpec::Opponent);
            let spec = DamageSpec::new(self.aim.unwrap_or(opponents), base);
            DamageSpec {
                weakness: self.weakness.unwrap_or(spec.weakness),
                ignores_effects: self.ignores_effects,
                ..spec
            }
        });
        let damage = main.into_iter().chain(extra_damage).collect();
        Ok(AttackDef {
            before_damage: seq(self.before_damage),
            damage,
            effects: seq(self.effects),
            condition: all_of(self.conditions),
            first_turn: self.first_turn,
            alternate_cost: self.alternate_cost,
            vstar_power: self.vstar_power,
            gx_attack: self.gx_attack,
            usable_from_bench: self.from_bench,
            usable_asleep: self.asleep,
            ..AttackDef::default()
        })
    }

    /// 効果文のただ 1 つのダメージが、表記「{n}×」のとおりに、数に `{n}` を掛けたものか。
    fn states_whole(&self, printed: Damage) -> bool {
        let [spec] = self.extra_damage.as_slice() else {
            return false;
        };
        let times = matches!(&spec.base, Expr::Mul(_, unit) if **unit == Expr::Const(printed.base));
        printed.mark == Some(DamageMark::Times) && self.modifiers.is_empty() && times
    }
}

fn seq(mut effects: Vec<Effect>) -> Option<Effect> {
    match effects.len() {
        0 => None,
        1 => effects.pop(),
        _ => Some(Effect::seq(effects)),
    }
}

fn all_of(mut conditions: Vec<Cond>) -> Option<Cond> {
    match conditions.len() {
        0 | 1 => conditions.pop(),
        _ => Some(Cond::And(conditions)),
    }
}

impl From<Effect> for AttackText {
    fn from(effect: Effect) -> Self {
        effects(effect)
    }
}

/// 段階 5 の効果。
#[must_use]
pub fn effects(effect: Effect) -> AttackText {
    AttackText {
        effects: vec![effect],
        ..AttackText::default()
    }
}

/// 段階 3「ダメージを与える前に」の効果。ダメージを決めるコインや、ダメージを与える
/// ポケモンを選ぶことにも使う。
#[must_use]
pub fn before_damage(effect: Effect) -> AttackText {
    AttackText {
        before_damage: vec![effect],
        ..AttackText::default()
    }
}

/// 「{n}ダメージ追加」。表記「＋」の素点に足す。
#[must_use]
pub fn bonus_damage(amount: Expr) -> AttackText {
    modifier(Modifier::Plus(amount))
}

/// 「×{unit}ダメージ」。表記「×」の数に `count` を掛ける。`unit` は表記の数と同じでなければならない。
#[must_use]
pub fn times_damage(count: Expr, unit: u16) -> AttackText {
    modifier(Modifier::Times(count, unit))
}

/// 「{n}ダメージ小さくなる」。表記「−」の素点から引く。
#[must_use]
pub fn minus_damage(amount: Expr) -> AttackText {
    modifier(Modifier::Minus(amount))
}

/// 「〜なら、このワザのダメージは「{n}」になる」。記号の無い表記の素点を変える。
#[must_use]
pub fn become_damage(when: Cond, damage: u16) -> AttackText {
    modifier(Modifier::Become(when, damage))
}

fn modifier(modifier: Modifier) -> AttackText {
    AttackText {
        modifiers: vec![modifier],
        ..AttackText::default()
    }
}

/// 「このポケモンにも」「ベンチにも」。相手のバトルポケモンへのダメージのあとに、
/// `target` に `amount` のダメージを与える。弱点・抵抗力はバトル場のポケモンにだけ計算する
/// （上級ガイド p.22〜23）。
#[must_use]
pub fn also_damage(target: Target, amount: u16) -> AttackText {
    also_damage_by(target, Expr::Const(amount))
}

/// [`also_damage`] と同じだが、量を式で決める（「相手のポケモン1匹に、このポケモンについている
/// エネルギーの数×30ダメージ」）。
#[must_use]
pub fn also_damage_by(target: Target, amount: Expr) -> AttackText {
    AttackText {
        extra_damage: vec![DamageSpec::new(target, amount)],
        ..AttackText::default()
    }
}

/// [`also_damage`] と同じだが、弱点を計算しない（「弱点の計算をせずに、このポケモンにも20ダメージ」）。相手のバトル
/// ポケモンへのダメージでは、弱点を計算する（公式 Q&A のニドクイン「ダイナマイトパンチ」）。
#[must_use]
pub fn also_damage_without_weakness(target: Target, amount: u16) -> AttackText {
    let damage = DamageSpec::new(target, Expr::Const(amount));
    AttackText {
        extra_damage: vec![damage.weakness(WeaknessRule::NoWeakness)],
        ..AttackText::default()
    }
}

/// 表記のダメージを、相手のバトルポケモンではなく `target` に与える。
#[must_use]
pub fn aimed_at(target: Target) -> AttackText {
    AttackText {
        aim: Some(target),
        ..AttackText::default()
    }
}

/// 相手のバトルポケモンにもダメージを与えうる文（「相手のポケモン1匹に、{n}ダメージ。」）に付ける。
/// 表記のダメージと二重にならないよう、ダメージの表記の無いワザにだけ使える。
#[must_use]
pub fn unprinted() -> AttackText {
    AttackText {
        unprinted: true,
        ..AttackText::default()
    }
}

/// 「このワザは、〜なら（でなければ）使えない。」。`condition` を満たすときだけワザを使える。
#[must_use]
pub fn usable_when(condition: Cond) -> AttackText {
    AttackText {
        conditions: vec![condition],
        ..AttackText::default()
    }
}

/// 「このワザは、先攻プレイヤーの最初の番でも使える。」
#[must_use]
pub fn usable_on_first_turn() -> AttackText {
    AttackText {
        first_turn: FirstTurn::Allowed,
        ..AttackText::default()
    }
}

/// 「このワザは、このポケモンがベンチにいても使える。」
#[must_use]
pub fn usable_from_bench() -> AttackText {
    AttackText {
        from_bench: true,
        ..AttackText::default()
    }
}

/// 「このワザは、このポケモンがねむりでも使える。」
#[must_use]
pub fn usable_asleep() -> AttackText {
    AttackText {
        asleep: true,
        ..AttackText::default()
    }
}

/// 「このワザは、〜なら、悪エネルギー1個で使える。」「〜なら、このワザを使うためのエネルギーがこのポケモンに
/// ついていなくても、使える。」。`condition` を満たせば、`cost` のエネルギーでも使える。
#[must_use]
pub fn alternate_cost(condition: Cond, cost: impl IntoIterator<Item = EnergyType>) -> AttackText {
    AttackText {
        alternate_cost: Some((condition, cost.into_iter().collect())),
        ..AttackText::default()
    }
}

/// VSTAR パワーのワザ。「対戦中、自分はVSTARパワーを1回しか使えない。」
#[must_use]
pub fn vstar_power() -> AttackText {
    AttackText {
        vstar_power: true,
        ..AttackText::default()
    }
}

/// GX ワザ。「対戦中、自分はGXワザを1回しか使えない。」
#[must_use]
pub fn gx_attack() -> AttackText {
    AttackText {
        gx_attack: true,
        ..AttackText::default()
    }
}

/// 「このワザのダメージは弱点・抵抗力を計算しない。」。相手のバトルポケモンへのダメージに
/// 弱点・抵抗力を計算しない（上級ガイド p.5〜6 の手順 3、4）。
#[must_use]
pub fn without_weakness() -> AttackText {
    damage_weakness(WeaknessRule::Never)
}

/// 「このワザのダメージは弱点を計算しない。」（`NoWeakness`）、「〜抵抗力を計算しない。」
/// （`NoResistance`）など、弱点・抵抗力の計算を `rule` にする。
#[must_use]
pub fn damage_weakness(rule: WeaknessRule) -> AttackText {
    AttackText {
        weakness: Some(rule),
        ..AttackText::default()
    }
}

/// 「このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。」。相手の
/// バトルポケモンへのダメージで、手順 5 と手順 6 の「ワザのダメージを受けない」を行わない
/// （上級ガイド p.20〜21）。
#[must_use]
pub fn ignoring_effects() -> AttackText {
    AttackText {
        ignores_effects: true,
        ..AttackText::default()
    }
}

/// 部品からワザの定義を組み立てられない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttackTextError {
    /// ダメージの表記の記号（左）と、効果文の素点の変え方（右）が合わない。
    MarkMismatch(Option<DamageMark>, Option<DamageMark>),
    /// 素点の変え方が 2 つある。
    TwoModifiers,
    /// ダメージの計算を変える部品があるのに、ダメージの表記が無い。
    NoDamage,
    /// 効果文の「×{n}ダメージ」の数 `text` が、ダメージの表記の数 `printed` と違う。
    TimesUnit {
        /// 表記の数。
        printed: u16,
        /// 効果文の数。
        text: u16,
    },
    /// 表記の無いワザだけの部品（[`unprinted`]）があるのに、ダメージの表記がある。
    Printed,
}

impl fmt::Display for AttackTextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AttackTextError::MarkMismatch(printed, text) => {
                write!(
                    f,
                    "ダメージの記号 {printed:?} と効果文の {text:?} が合わない"
                )
            }
            AttackTextError::TwoModifiers => f.write_str("素点の変え方が 2 つある"),
            AttackTextError::NoDamage => f.write_str("ダメージの表記が無いのに計算を変えている"),
            AttackTextError::TimesUnit { printed, text } => {
                write!(f, "効果文の「×{text}ダメージ」が、表記の {printed} と違う")
            }
            AttackTextError::Printed => {
                f.write_str("表記の無いワザだけの効果文なのに、ダメージの表記がある")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use ptcg_engine::{PlayerSpec, Var};

    use super::*;

    fn damage(base: u16, mark: Option<DamageMark>) -> Option<Damage> {
        Some(Damage { base, mark })
    }

    fn opponent_active(base: Expr) -> DamageSpec {
        DamageSpec::new(Target::Active(PlayerSpec::Opponent), base)
    }

    #[test]
    fn without_weakness_applies_to_main_damage_only() {
        let def = also_damage(Target::This, 10)
            .and(without_weakness())
            .into_def(damage(70, None))
            .unwrap();
        assert_eq!(def.damage[0].weakness, WeaknessRule::Never);
        assert_eq!(def.damage[1].weakness, WeaknessRule::ActiveOnly);
        assert_eq!(
            without_weakness().into_def(None),
            Err(AttackTextError::NoDamage)
        );
    }

    #[test]
    fn ignoring_effects_applies_to_main_damage_only() {
        let def = also_damage(Target::This, 10)
            .and(ignoring_effects())
            .into_def(damage(70, None))
            .unwrap();
        assert!(def.damage[0].ignores_effects);
        assert!(!def.damage[1].ignores_effects);
        assert_eq!(
            ignoring_effects().into_def(None),
            Err(AttackTextError::NoDamage)
        );
    }

    /// 「相手のポケモン1匹に、70ダメージ。このワザのダメージは弱点・抵抗力を計算しない。」
    #[test]
    fn rules_apply_to_the_texts_damage_without_a_printed_one() {
        let bench = Target::Bench(PlayerSpec::Opponent);
        let def = also_damage(bench, 70)
            .and(without_weakness())
            .and(ignoring_effects())
            .into_def(None)
            .unwrap();
        assert_eq!(
            def.damage,
            [DamageSpec::new(bench, Expr::Const(70))
                .weakness(WeaknessRule::Never)
                .ignoring_effects()]
        );
        // ダメージが 2 つあると、どれを指すか決まらない
        assert_eq!(
            also_damage(bench, 70)
                .and(also_damage(Target::This, 10))
                .and(without_weakness())
                .into_def(None),
            Err(AttackTextError::NoDamage)
        );
    }

    #[test]
    fn damage_parts_go_to_damage_and_the_rest_to_effects() {
        let draw = Effect::Draw {
            player: PlayerSpec::You,
            count: Expr::Const(1),
        };
        let def = also_damage(Target::This, 10)
            .and(effects(draw.clone()))
            .into_def(damage(30, None))
            .unwrap();
        assert_eq!(
            def.damage,
            [
                opponent_active(Expr::Const(30)),
                DamageSpec::new(Target::This, Expr::Const(10)),
            ]
        );
        assert_eq!(def.effects, Some(draw));
        assert_eq!(def.before_damage, None);
    }

    #[test]
    fn numbers_in_the_text_must_match_the_printed_damage() {
        let text = || times_damage(Expr::Heads(Var(0)), 20);
        assert!(text().into_def(damage(20, Some(DamageMark::Times))).is_ok());
        assert_eq!(
            text().into_def(damage(10, Some(DamageMark::Times))),
            Err(AttackTextError::TimesUnit {
                printed: 10,
                text: 20
            })
        );
    }

    /// 「相手のポケモン1匹に、{n}ダメージ。」
    #[test]
    fn text_only_damage_needs_an_attack_without_printed_damage() {
        let text = || also_damage(Target::Chosen(Var(0)), 30).and(unprinted());
        assert!(text().into_def(None).is_ok());
        assert_eq!(
            text().into_def(damage(30, None)),
            Err(AttackTextError::Printed)
        );
    }

    #[test]
    fn modifier_follows_the_printed_mark() {
        let heads = Expr::Heads(Var(0));
        let def = times_damage(heads.clone(), 20)
            .into_def(damage(20, Some(DamageMark::Times)))
            .unwrap();
        assert_eq!(
            def.damage,
            [opponent_active(Expr::Mul(
                Box::new(Expr::Const(20)),
                Box::new(heads.clone())
            ))]
        );
        let def = bonus_damage(heads.clone())
            .into_def(damage(20, Some(DamageMark::Plus)))
            .unwrap();
        assert_eq!(
            def.damage,
            [opponent_active(Expr::Add(
                Box::new(Expr::Const(20)),
                Box::new(heads.clone())
            ))]
        );
        let def = minus_damage(heads.clone())
            .into_def(damage(90, Some(DamageMark::Minus)))
            .unwrap();
        assert_eq!(
            def.damage,
            [opponent_active(Expr::Sub(
                Box::new(Expr::Const(90)),
                Box::new(heads)
            ))]
        );
    }

    #[test]
    fn mark_and_modifier_must_agree() {
        let bonus = || bonus_damage(Expr::Const(20));
        assert_eq!(
            bonus().into_def(damage(20, Some(DamageMark::Times))),
            Err(AttackTextError::MarkMismatch(
                Some(DamageMark::Times),
                Some(DamageMark::Plus)
            ))
        );
        assert_eq!(
            bonus().into_def(damage(20, None)),
            Err(AttackTextError::MarkMismatch(None, Some(DamageMark::Plus)))
        );
        assert_eq!(
            bonus().into_def(None),
            Err(AttackTextError::MarkMismatch(None, Some(DamageMark::Plus)))
        );
        assert_eq!(
            AttackText::default().into_def(damage(20, Some(DamageMark::Plus))),
            Err(AttackTextError::MarkMismatch(Some(DamageMark::Plus), None))
        );
        assert_eq!(
            bonus()
                .and(bonus())
                .into_def(damage(20, Some(DamageMark::Plus))),
            Err(AttackTextError::TwoModifiers)
        );
    }

    #[test]
    fn no_printed_damage_and_no_parts_deal_no_damage() {
        let def = AttackText::default().into_def(None).unwrap();
        assert_eq!(def, AttackDef::default());
    }
}
