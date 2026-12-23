//! 特性とトレーナーズのつなぎの規則（docs/design-cards.md 10.3）。
//!
//! 特性の種類（起動、宣言して使う、出来事に合わせて働く、継続）と、トレーナーズの使う条件とコストを
//! 効果文から決め、残りの文をワザと同じ句の型とつなぎの規則で読む。

use ptcg_cards::TemplateError;
use ptcg_cards::parts::{
    TrainerText, activated_when, declared, normalize, passives, stadium_use, triggered,
};
use ptcg_engine::{
    Ability, AbilityLimit, CardSource, CardZone, Cmp, Cond, ContinuousEffect, DamageCondition,
    Declared, DeclaredWhen, Effect, Expr, FieldFilter, KnockOutCondition, Passive,
    PassiveCondition, PlayerSpec, Recipients, Selection, Target, TrainerKind, Trigger,
    TriggerPokemon, TriggerWhen, UseCost, UseEffect, Whose,
};

use crate::assemble::{State, Words, find, rule, unsupported, use_of};
use crate::matcher::Matcher;
use crate::phrase::passive::{
    KEPT_NOTE, ONCE_NOTES, PASSIVES, PLACES, PassivePhrase, TOOL_PASSIVES, WHILES, While,
};
use crate::phrase::{
    AFTER_THEN, Bound, BuildError, CONDITIONS, Condition, Keyed, PHRASES, Phrase, usage,
};
use crate::sentence::{Unit, split};
use crate::{Assembler, CardContext, PhraseUse, Rejection, Rule, Scope, Step};

/// 組み立てた特性かトレーナーズの定義。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageAssembly<T> {
    /// 単位ごとの読み方。
    pub steps: Vec<Step>,
    /// 定義。特性の名前は空。
    pub definition: T,
}

/// 特性とトレーナーズの効果文を読む表。
#[derive(Debug)]
pub(crate) struct UsageTables {
    phrases: Matcher<Phrase>,
    named: Matcher<Phrase>,
    against_attacker: Matcher<Phrase>,
    on_holder: Matcher<Phrase>,
    conditions: Matcher<Condition>,
    ability_frames: Matcher<Frame>,
    trainer_frames: Matcher<Frame>,
    stadium_costs: Matcher<Frame>,
    passives: Matcher<PassivePhrase>,
    tool_passives: Matcher<PassivePhrase>,
    whiles: Matcher<While>,
}

impl UsageTables {
    pub(crate) fn new() -> Result<Self, (&'static str, TemplateError)> {
        Ok(Self {
            phrases: Matcher::of_tables(&[PHRASES, usage::PHRASES])?,
            named: Matcher::new(usage::NAMED)?,
            against_attacker: Matcher::new(usage::AGAINST_ATTACKER)?,
            on_holder: Matcher::new(usage::ON_HOLDER)?,
            conditions: Matcher::of_tables(&[CONDITIONS, usage::CONDITIONS])?,
            ability_frames: Matcher::new(ABILITY_FRAMES)?,
            trainer_frames: Matcher::new(TRAINER_FRAMES)?,
            stadium_costs: Matcher::new(STADIUM_COSTS)?,
            passives: Matcher::new(PASSIVES)?,
            tool_passives: Matcher::new(TOOL_PASSIVES)?,
            whiles: Matcher::new(WHILES)?,
        })
    }
}

/// 使う条件や回数を決める文の型。
#[derive(Debug)]
pub(crate) struct Frame {
    /// 型。
    pub(crate) key: &'static str,
    /// 型の値から、決まることを作る。
    build: fn(&Bound) -> Result<Vec<Part>, BuildError>,
}

impl Keyed for Frame {
    fn key(&self) -> &'static str {
        self.key
    }
}

/// [`Frame`] が決めること。
enum Part {
    /// 起動の特性で、使える回数。
    Limit(AbilityLimit),
    /// 宣言して使う特性（上級ガイド p.53〜54）。
    Declared(DeclaredWhen),
    /// 使える条件。
    When(Cond),
    /// コスト。
    Cost(UseCost),
    /// 先攻の最初の番にも使えるサポート。
    FirstTurn,
}

const YOU: PlayerSpec = PlayerSpec::You;

/// 「この番、すでに別の「●●」を使っていたなら、この特性は使えない。」。「」はこの特性の名前
/// （上級ガイド p.57〜58）。
const BY_NAME: [(&str, &str, &str); 2] = [
    (
        "この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。",
        "この番、すでに別の「",
        "」を使っていたなら、この特性は使えない。",
    ),
    (
        "この特性は別の「{card_name}」を使った番は使えない。",
        "この特性は別の「",
        "」を使った番は使えない。",
    ),
];

fn discard(p: &Bound, any: bool) -> Result<Part, BuildError> {
    let count =
        u8::try_from(p.n(0)?).map_err(|_| BuildError::Unsupported("コストの枚数が多すぎる"))?;
    Ok(Part::Cost(if any {
        UseCost::discard_from_hand(count)
    } else {
        UseCost::DiscardFromHand {
            filter: p.cards(0)?,
            count,
        }
    }))
}

/// 特性の始めの文。
pub(crate) const ABILITY_FRAMES: &[Frame] = &[
    Frame {
        key: "自分の番に1回使える。",
        build: |_| Ok(vec![Part::Limit(AbilityLimit::OncePerTurn)]),
    },
    Frame {
        key: "自分の番に何回でも使える。",
        build: |_| Ok(vec![Part::Limit(AbilityLimit::Unlimited)]),
    },
    Frame {
        key: "最初の自分の番にだけ1回使える。",
        build: |_| {
            Ok(vec![
                Part::Limit(AbilityLimit::OncePerTurn),
                Part::When(Cond::FirstTurnOf(YOU)),
            ])
        },
    },
    Frame {
        key: "自分の番に、自分の手札を{n}枚トラッシュするなら、1回使える。",
        build: |p| {
            Ok(vec![
                Part::Limit(AbilityLimit::OncePerTurn),
                discard(p, true)?,
            ])
        },
    },
    Frame {
        key: "自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。",
        build: |p| {
            Ok(vec![
                Part::Limit(AbilityLimit::OncePerTurn),
                discard(p, false)?,
            ])
        },
    },
    Frame {
        key: "このポケモンがバトル場にいて、自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。",
        build: |p| {
            Ok(vec![
                Part::Limit(AbilityLimit::OncePerTurn),
                Part::When(Cond::IsActive(Target::This)),
                discard(p, false)?,
            ])
        },
    },
    Frame {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。",
        build: |_| Ok(vec![Part::Declared(DeclaredWhen::Evolved)]),
    },
    Frame {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。",
        build: |_| Ok(vec![Part::Declared(DeclaredWhen::PlayedToBench)]),
    },
];

/// 条件を挟める [`ABILITY_FRAMES`]。条件の前と後ろに分けて書く。
const CONDITIONED_FRAMES: [(&str, &str); 4] = [
    ("", "自分の番に1回使える。"),
    ("", "自分の番に何回でも使える。"),
    (
        "自分の番に、このカードを手札から出して進化させたとき、",
        "1回使える。",
    ),
    (
        "自分の番に、このカードを手札からベンチに出したとき、",
        "1回使える。",
    ),
];

/// グッズとサポートの始めの文。
pub(crate) const TRAINER_FRAMES: &[Frame] = &[
    Frame {
        key: "このカードは、自分の手札を{n}枚トラッシュしなければ使えない。",
        build: |p| Ok(vec![discard(p, true)?]),
    },
    Frame {
        key: "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。",
        build: |_| Ok(vec![Part::When(Cond::KnockedOutLastTurn(YOU))]),
    },
    // 使えるかは手札にあるうちに判定するので、このカードを数えて 1 枚。
    Frame {
        key: "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。",
        build: |_| {
            let hand = Expr::CardsIn {
                player: YOU,
                zone: CardZone::Hand,
            };
            Ok(vec![Part::When(Cond::Compare(
                hand,
                Cmp::Eq,
                Expr::Const(1),
            ))])
        },
    },
    Frame {
        key: "このカードは、最初の自分の番にしか使えない。",
        build: |_| Ok(vec![Part::When(Cond::FirstTurnOf(YOU))]),
    },
    Frame {
        key: "このカードは、先攻プレイヤーの最初の番でも使える。",
        build: |_| Ok(vec![Part::FirstTurn]),
    },
];

/// 「このカードは、〜ときにしか使えない。」。「〜」は条件の句の型。
const ONLY_WHEN: (&str, &str) = ("このカードは、", "ときにしか使えない。");

/// スタジアムの「自分の番ごとに1回、」のあとのコスト。
pub(crate) const STADIUM_COSTS: &[Frame] = &[
    Frame {
        key: "自分の手札を{n}枚トラッシュするなら、",
        build: |p| Ok(vec![discard(p, true)?]),
    },
    Frame {
        key: "自分の手札から{cards}を{n}枚トラッシュするなら、",
        build: |p| Ok(vec![discard(p, false)?]),
    },
];

const STADIUM_USE: &str = "おたがいのプレイヤーは、自分の番ごとに1回、";

/// 「〜してよい。」と、言い切りの形。使うことを選んだら行う。
const MAY_DO: [(&str, &str); 7] = [
    ("出してよい。", "出す。"),
    ("加えてよい。", "加える。"),
    ("引いてよい。", "引く。"),
    ("回復してよい。", "回復する。"),
    ("入れ替えてよい。", "入れ替える。"),
    ("つけてよい。", "つける。"),
    ("もどしてよい。", "もどす。"),
];

/// 出来事に合わせて働く効果の、文の始め。
struct Occasion {
    text: &'static str,
    when: TriggerWhen,
    /// 効果を行うときに、このポケモンがバトル場にいなければならないか。
    in_active: bool,
}

/// ワザのダメージを受けて、このポケモンがきぜつしたとき。
const KNOCKED_OUT: TriggerWhen = TriggerWhen::KnockedOut {
    pokemon: TriggerPokemon::This,
    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
};

const ABILITY_OCCASIONS: [Occasion; 4] = [
    Occasion {
        text: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、",
        when: TriggerWhen::DamagedInActiveByOpponent,
        in_active: false,
    },
    Occasion {
        text: "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、",
        when: KNOCKED_OUT,
        in_active: false,
    },
    Occasion {
        text: "このポケモンがいるかぎり、ポケモンチェックのたび、",
        when: TriggerWhen::Checkup,
        in_active: false,
    },
    Occasion {
        text: "このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、",
        when: TriggerWhen::Checkup,
        in_active: true,
    },
];

const TOOL_OCCASIONS: [Occasion; 3] = [
    Occasion {
        text: "このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、",
        when: TriggerWhen::DamagedInActiveByOpponent,
        in_active: false,
    },
    Occasion {
        text: "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、",
        when: KNOCKED_OUT,
        in_active: false,
    },
    Occasion {
        text: "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、",
        when: TriggerWhen::EndOfTurn(Whose::Own),
        in_active: true,
    },
];

/// 使う条件などを集めたもの。
#[derive(Default)]
struct Usage {
    limit: Option<AbilityLimit>,
    declared: Option<DeclaredWhen>,
    conditions: Vec<Cond>,
    cost: Option<UseCost>,
    first_turn: bool,
}

impl Usage {
    fn add(&mut self, sentence: &str, parts: Vec<Part>) -> Result<(), Rejection> {
        for part in parts {
            match part {
                Part::Limit(limit) => self.limit = Some(limit),
                Part::Declared(when) => self.declared = Some(when),
                Part::When(cond) => self.conditions.push(cond),
                Part::Cost(cost) => {
                    if self.cost.replace(cost).is_some() {
                        return Err(rule(sentence, "コストが 2 つある"));
                    }
                }
                Part::FirstTurn => self.first_turn = true,
            }
        }
        Ok(())
    }

    /// 使える条件。無ければ `None`。
    fn condition(&mut self) -> Option<Cond> {
        let mut conditions = std::mem::take(&mut self.conditions);
        match conditions.len() {
            0 | 1 => conditions.pop(),
            _ => Some(Cond::And(conditions)),
        }
    }

    fn into_use(mut self, effect: Effect) -> UseEffect {
        let mut usage = UseEffect::new(effect);
        if let Some(cond) = self.condition() {
            usage = usage.when(cond);
        }
        if let Some(cost) = self.cost {
            usage = usage.cost(cost);
        }
        if self.first_turn {
            usage = usage.usable_on_first_turn();
        }
        usage
    }
}

/// 規則だけの単位。
fn framed(text: &str, rules: Vec<Rule>) -> Step {
    Step {
        text: text.to_owned(),
        rules,
        phrase: None,
    }
}

/// 値の無い、決まった文の規則。
fn fixed(key: &'static str) -> Rule {
    Rule::Frame(PhraseUse {
        scope: Scope::Clause,
        key,
        values: Vec::new(),
        card_names: Vec::new(),
    })
}

impl Assembler {
    /// 特性の効果文を組み立てる。`name` はその特性の名前。
    ///
    /// # Errors
    ///
    /// 効果文のどこかが、句の型とつなぎの規則に完全には当てはまらないとき。
    pub fn ability(
        &self,
        text: &str,
        name: &str,
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<Ability>, Rejection> {
        let text = normalize(text);
        let units = split(&text).ok_or(Rejection::Malformed)?;
        let Some((Unit::Sentence(first), rest)) = units.split_first() else {
            return Err(Rejection::Malformed);
        };
        if let Some((usage, step)) = self.ability_frame(first, card)? {
            return self.used_ability(usage, step, rest, name, card);
        }
        if let Some((occasion, tail)) = occasion(&ABILITY_OCCASIONS, first) {
            let (steps, trigger) = self.trigger(occasion, tail, rest, &[], card)?;
            return Ok(UsageAssembly {
                steps,
                definition: triggered(trigger),
            });
        }
        let (steps, list) = self.passives(&[&self.usage.passives], first, rest, card)?;
        Ok(UsageAssembly {
            steps,
            definition: passives(list),
        })
    }

    /// トレーナーズの効果文を組み立てる。
    ///
    /// # Errors
    ///
    /// 効果文のどこかが、句の型とつなぎの規則に完全には当てはまらないとき。
    pub fn trainer(
        &self,
        text: &str,
        kind: TrainerKind,
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<TrainerText>, Rejection> {
        let text = normalize(text);
        let units = split(&text).ok_or(Rejection::Malformed)?;
        // 「このポケモン」は、特性かワザを持つポケモンだけを指す
        if text.contains("このポケモン") {
            return Err(rule(&text, "トレーナーズに「このポケモン」がある"));
        }
        let Some((Unit::Sentence(first), rest)) = units.split_first() else {
            return Err(Rejection::Malformed);
        };
        match kind {
            TrainerKind::Item | TrainerKind::Supporter => self.played(&units, kind, card),
            TrainerKind::Stadium => match first.strip_prefix(STADIUM_USE) {
                Some(tail) => self.used_stadium(tail, rest, card),
                None => {
                    let tables = &[&self.usage.passives];
                    let (steps, list) = self.passives(tables, first, rest, card)?;
                    if !list.iter().all(for_both_players) {
                        return Err(rule(first, "スタジアムの「自分」「相手」は扱わない"));
                    }
                    Ok(UsageAssembly {
                        steps,
                        definition: TrainerText::Passives(list),
                    })
                }
            },
            TrainerKind::Tool => {
                if let Some((occasion, tail)) = occasion(&TOOL_OCCASIONS, first) {
                    let on_holder = [&self.usage.on_holder];
                    let (steps, trigger) = self.trigger(occasion, tail, rest, &on_holder, card)?;
                    // どうぐの効果では、エンジンは最初の選択でも 0 を選ばせる（#164）
                    if !visible_choices(std::slice::from_ref(&trigger.effect)).is_empty() {
                        return Err(rule(first, "「●●まで」で 1 つ以上を選ばせられない（#164）"));
                    }
                    return Ok(UsageAssembly {
                        steps,
                        definition: TrainerText::Triggers(vec![trigger]),
                    });
                }
                let tables = &[&self.usage.tool_passives];
                let (steps, list) = self.passives(tables, first, rest, card)?;
                Ok(UsageAssembly {
                    steps,
                    definition: TrainerText::Passives(list),
                })
            }
        }
    }

    /// 特性の始めの文が使える回数などを決めるなら、それと読み方。
    fn ability_frame(
        &self,
        sentence: &str,
        card: CardContext<'_>,
    ) -> Result<Option<(Usage, Step)>, Rejection> {
        let mut usage = Usage::default();
        let frames = &self.usage.ability_frames;
        if let Some(matched) = find(frames, sentence, sentence, card)? {
            let parts = (matched.phrase.build)(&matched.bound)
                .map_err(|error| unsupported(sentence, &error))?;
            usage.add(sentence, parts)?;
            let used = use_of(matched.phrase.key, &matched);
            return Ok(Some((usage, framed(sentence, vec![Rule::Frame(used)]))));
        }
        for (before, after) in CONDITIONED_FRAMES {
            let head = sentence
                .strip_prefix(before)
                .and_then(|tail| tail.strip_suffix(after)?.strip_suffix("なら、"));
            let Some(head) = head else {
                continue;
            };
            let whole = format!("{before}{after}");
            let Some(matched) = find(frames, sentence, &whole, card)? else {
                continue;
            };
            let (cond, used) = self
                .usage_words(&[])
                .condition(sentence, head, card)?
                .ok_or_else(|| Rejection::NoPhrase(format!("{head}なら、")))?;
            let parts = (matched.phrase.build)(&matched.bound)
                .map_err(|error| unsupported(sentence, &error))?;
            usage.add(sentence, parts)?;
            usage.conditions.push(cond);
            let rules = vec![fixed(matched.phrase.key), Rule::If(used)];
            return Ok(Some((usage, framed(sentence, rules))));
        }
        Ok(None)
    }

    /// 起動の特性と、宣言して使う特性。
    fn used_ability(
        &self,
        mut usage: Usage,
        frame: Step,
        rest: &[Unit<'_>],
        name: &str,
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<Ability>, Rejection> {
        let mut body = rest;
        let mut last = None;
        if let Some((Unit::Sentence(sentence), before)) = rest.split_last()
            && let Some((key, named)) = by_name(sentence)
        {
            if named != normalize(name) {
                return Err(rule(sentence, "「」がこの特性の名前ではない"));
            }
            if usage.limit != Some(AbilityLimit::OncePerTurn) {
                return Err(rule(sentence, "番に 1 回使う特性ではない"));
            }
            // 同じ名前の特性は番に 1 回だけなので、1 匹ごとの「1回」もそれに含まれる。
            usage.limit = Some(AbilityLimit::OncePerTurnByName);
            body = before;
            last = Some(framed(
                sentence,
                vec![Rule::Frame(PhraseUse {
                    scope: Scope::Clause,
                    key,
                    values: vec![named.to_owned()],
                    card_names: vec![named.to_owned()],
                })],
            ));
        }
        let (mut steps, effect) = self.effect(body, &[], card)?;
        steps.insert(0, frame);
        steps.extend(last);
        let definition = match (usage.limit, usage.declared) {
            (Some(limit), None) => activated_when(limit, usage.into_use(effect)),
            (None, Some(when)) => {
                let made = Declared::new(when, effect);
                declared(match usage.condition() {
                    Some(cond) => made.when(cond),
                    None => made,
                })
            }
            (None, None) | (Some(_), Some(_)) => {
                return Err(rule("", "特性の使い方が決まらない"));
            }
        };
        Ok(UsageAssembly { steps, definition })
    }

    /// グッズとサポート。
    fn played(
        &self,
        units: &[Unit<'_>],
        kind: TrainerKind,
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<TrainerText>, Rejection> {
        let mut usage = Usage::default();
        let mut frames = Vec::new();
        let mut body = units;
        while let Some((Unit::Sentence(sentence), rest)) = body.split_first() {
            let Some((parts, applied)) = self.trainer_frame(sentence, card)? else {
                break;
            };
            usage.add(sentence, parts)?;
            frames.push(framed(sentence, vec![applied]));
            body = rest;
        }
        if usage.first_turn && kind != TrainerKind::Supporter {
            return Err(rule("", "先攻の最初の番に使えないのはサポートだけ"));
        }
        let (steps, effect) = self.effect(body, &[], card)?;
        frames.extend(steps);
        Ok(UsageAssembly {
            steps: frames,
            definition: usage.into_use(effect).into(),
        })
    }

    /// グッズとサポートの、使う条件かコストの文。
    fn trainer_frame(
        &self,
        sentence: &str,
        card: CardContext<'_>,
    ) -> Result<Option<(Vec<Part>, Rule)>, Rejection> {
        if let Some(matched) = find(&self.usage.trainer_frames, sentence, sentence, card)? {
            let parts = (matched.phrase.build)(&matched.bound)
                .map_err(|error| unsupported(sentence, &error))?;
            let used = use_of(matched.phrase.key, &matched);
            return Ok(Some((parts, Rule::Frame(used))));
        }
        let (before, after) = ONLY_WHEN;
        let head = sentence
            .strip_prefix(before)
            .and_then(|tail| tail.strip_suffix(after));
        let Some(head) = head else {
            return Ok(None);
        };
        // 「3枚以下のとき」「どくのとき」と「多いとき」「いるとき」
        let head = head.strip_suffix('の').unwrap_or(head);
        let (cond, used) = self
            .usage_words(&[])
            .condition(sentence, head, card)?
            .ok_or_else(|| Rejection::NoPhrase(sentence.to_owned()))?;
        Ok(Some((vec![Part::When(cond)], Rule::If(used))))
    }

    /// スタジアムの「おたがいのプレイヤーは、自分の番ごとに1回、〜してよい」。`tail` は「1回、」の
    /// あと。
    fn used_stadium(
        &self,
        tail: &str,
        rest: &[Unit<'_>],
        card: CardContext<'_>,
    ) -> Result<UsageAssembly<TrainerText>, Rejection> {
        let mut usage = Usage::default();
        let mut steps = vec![framed(STADIUM_USE, vec![fixed(STADIUM_USE)])];
        let mut clause = tail;
        if let Some((head, after)) = tail.split_once("なら、") {
            let cost = format!("{head}なら、");
            let matched = find(&self.usage.stadium_costs, tail, &cost, card)?
                .ok_or_else(|| Rejection::NoPhrase(cost.clone()))?;
            let parts = (matched.phrase.build)(&matched.bound)
                .map_err(|error| unsupported(tail, &error))?;
            usage.add(tail, parts)?;
            let used = use_of(matched.phrase.key, &matched);
            steps.push(framed(&cost, vec![Rule::Frame(used)]));
            clause = after;
        }
        let done = MAY_DO.iter().find_map(|(may, does)| {
            let head = clause.strip_suffix(may)?;
            Some(format!("{head}{does}"))
        });
        let done = done.ok_or_else(|| Rejection::NoPhrase(clause.to_owned()))?;
        let mut body = vec![Unit::Sentence(done.as_str())];
        body.extend(rest);
        let (mut read, effect) = self.effect(&body, &[], card)?;
        if let Some(step) = read.first_mut() {
            clause.clone_into(&mut step.text);
            step.rules.insert(0, Rule::MayDo);
        }
        steps.extend(read);
        Ok(UsageAssembly {
            steps,
            definition: stadium_use(usage.into_use(effect)),
        })
    }

    /// 出来事に合わせて働く効果。`tail` は最初の文の、出来事のあと。
    fn trigger(
        &self,
        occasion: &Occasion,
        tail: &str,
        rest: &[Unit<'_>],
        more: &[&Matcher<Phrase>],
        card: CardContext<'_>,
    ) -> Result<(Vec<Step>, Trigger), Rejection> {
        let mut body = vec![Unit::Sentence(tail)];
        body.extend(rest);
        let mut tables = more.to_vec();
        match occasion.when {
            TriggerWhen::DamagedInActiveByOpponent | TriggerWhen::KnockedOut { .. } => {
                tables.push(&self.usage.against_attacker);
            }
            TriggerWhen::Damaged
            | TriggerWhen::EnergyAttached(_)
            | TriggerWhen::EndOfTurn(_)
            | TriggerWhen::Checkup => {}
        }
        let (mut steps, effect) = self.effect(&body, &tables, card)?;
        steps.insert(0, framed(occasion.text, vec![fixed(occasion.text)]));
        let effect = if occasion.in_active {
            Effect::when(Cond::IsActive(Target::This), effect)
        } else {
            effect
        };
        let when = occasion.when;
        Ok((steps, Trigger { when, effect }))
    }

    /// 場にあるかぎり働く効果。1 つの文と、その注記だけを読む。
    fn passives(
        &self,
        tables: &[&Matcher<PassivePhrase>],
        first: &str,
        rest: &[Unit<'_>],
        card: CardContext<'_>,
    ) -> Result<(Vec<Step>, Vec<Passive>), Rejection> {
        let mut rules = Vec::new();
        let mut condition = PassiveCondition::Always;
        let mut clause = first;
        let place = PLACES
            .iter()
            .find_map(|&(text, build)| Some((text, build, first.strip_prefix(text)?)));
        if let Some((text, build, tail)) = place {
            rules.push(fixed(text));
            condition = build();
            clause = tail;
        } else if let Some((head, tail)) = first.split_once("なら、") {
            let matched = find(&self.usage.whiles, first, head, card)?
                .ok_or_else(|| Rejection::NoPhrase(format!("{head}なら、")))?;
            condition = (matched.phrase.build)(&matched.bound)
                .map_err(|error| unsupported(first, &error))?;
            rules.push(Rule::If(use_of(matched.phrase.key, &matched)));
            clause = tail;
        }
        let mut found = None;
        for table in tables {
            found = found.or(find(table, first, clause, card)?);
        }
        let matched = found.ok_or_else(|| Rejection::NoPhrase(clause.to_owned()))?;
        let mut passives =
            (matched.phrase.build)(&matched.bound).map_err(|error| unsupported(first, &error))?;
        if condition != PassiveCondition::Always {
            for passive in &mut passives {
                if passive.condition != PassiveCondition::Always {
                    return Err(rule(first, "働く条件が 2 つある"));
                }
                passive.condition = condition;
            }
        }
        let mut steps = vec![Step {
            text: first.to_owned(),
            rules,
            phrase: Some(use_of(matched.phrase.key, &matched)),
        }];
        for unit in rest {
            let Unit::Sentence(note) = unit else {
                return Err(rule(first, "前の句に付けられない注記"));
            };
            let blocks_effects = passives
                .iter()
                .any(|p| matches!(p.effect, ContinuousEffect::NoAttackEffects(_)));
            if ONCE_NOTES.contains(note) {
                passives = passives.into_iter().map(Passive::once).collect();
            } else if !(*note == KEPT_NOTE && blocks_effects) {
                return Err(Rejection::NoPhrase((*note).to_owned()));
            }
            steps.push(framed(note, vec![Rule::Note((*note).to_owned())]));
        }
        Ok((steps, passives))
    }

    /// 残りの文を効果にする。`more` は、特性とトレーナーズの句の型に加えて当てはめる表。
    fn effect(
        &self,
        units: &[Unit<'_>],
        more: &[&Matcher<Phrase>],
        card: CardContext<'_>,
    ) -> Result<(Vec<Step>, Effect), Rejection> {
        let mut phrases = more.to_vec();
        phrases.push(&self.usage.phrases);
        let mut state = State::of_usage();
        self.usage_words(&phrases).units(&mut state, units, card)?;
        state.finish_usage()
    }

    /// 特性とトレーナーズの文を読む表。
    fn usage_words<'a>(&'a self, phrases: &'a [&'a Matcher<Phrase>]) -> Words<'a> {
        Words {
            phrases,
            fallback: Some(&self.usage.named),
            conditions: &self.usage.conditions,
            leads: self.leads(),
            after_then: &[AFTER_THEN, usage::AFTER_THEN],
            after: usage::AFTER,
        }
    }
}

/// `sentence` の始めの出来事と、残り。
fn occasion<'a>(occasions: &'a [Occasion], sentence: &'a str) -> Option<(&'a Occasion, &'a str)> {
    occasions
        .iter()
        .find_map(|occasion| Some((occasion, sentence.strip_prefix(occasion.text)?)))
}

/// 「別の「●●」を使った番は使えない」の型の鍵と、「」の名前。
fn by_name(sentence: &str) -> Option<(&'static str, &str)> {
    BY_NAME.into_iter().find_map(|(key, before, after)| {
        let name = sentence.strip_prefix(before)?.strip_suffix(after)?;
        Some((key, name))
    })
}

/// 「おたがいの」ポケモンが受けるか。
fn for_both_players(passive: &Passive) -> bool {
    match passive.recipients {
        Recipients::Field(FieldFilter { whose, .. }) | Recipients::Players(whose) => {
            whose == Whose::Both
        }
        Recipients::This => false,
    }
}

/// 見える領域から「●●まで」選ぶか、ポケモンを「●●匹まで」選ぶ命令が、最初の命令のほかにあるか。
/// 今のエンジンは、最初の選択でだけ 1 つ以上を選ばせる（#164）。`effects` は文ごとの効果で、
/// 最初の文で選べても、ほかの文が続くなら 0 を選べてしまうので扱わない。
///
/// 山札と見たカードから選ぶときは、エンジンが順番によらず決めるので見ない。種類を決めた「●●まで」と
/// 「好きなだけ」は 0 枚でもよく、好きなカードの「●●まで」は 1 枚以上（公式 Q&A のカシオペア）。
pub(crate) fn may_wrongly_choose_none(effects: &[Effect]) -> bool {
    match visible_choices(effects).as_slice() {
        [] => false,
        [at_start] => !at_start || effects.len() > 1,
        _ => true,
    }
}

/// 0 を選べる、見える領域からの選択とポケモンの選択。値は、最初の命令だったか。
fn visible_choices(effects: &[Effect]) -> Vec<bool> {
    let mut choices = Choices {
        started: false,
        found: Vec::new(),
    };
    for effect in effects {
        choices.visit(effect);
    }
    choices.found
}

/// 効果の木を行う順にたどり、見える領域から 0 を選べる選択を集める。
struct Choices {
    /// 前に命令があったか。
    started: bool,
    /// 見つけた選択が、最初の命令だったか。
    found: Vec<bool>,
}

impl Choices {
    fn visit(&mut self, effect: &Effect) {
        match effect {
            Effect::Seq(effects) => effects.iter().for_each(|effect| self.visit(effect)),
            Effect::If {
                then, otherwise, ..
            } => {
                self.visit(then);
                if let Some(otherwise) = otherwise {
                    self.visit(otherwise);
                }
            }
            Effect::AndThen { first, then } => {
                self.visit(first);
                self.visit(then);
            }
            Effect::Optional { effect, .. } => {
                self.started = true;
                self.visit(effect);
            }
            Effect::Repeat { body, .. } => {
                self.started = true;
                self.visit(body);
            }
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from,
                selection: Selection::UpTo(_) | Selection::AnyNumber,
                ..
            } if is_visible(*from) => self.found_one(),
            Effect::ChoosePokemon {
                selection: Selection::UpTo(_) | Selection::AnyNumber,
                ..
            } => {
                self.started = true;
                self.found_one();
            }
            Effect::ChooseOne { .. }
            | Effect::FlipCoins { .. }
            | Effect::FlipCoinForEach { .. }
            | Effect::LookAtDeckTop { .. }
            | Effect::LookAtDeckBottom { .. }
            | Effect::ChooseCards { .. }
            | Effect::CollectCards { .. }
            | Effect::OrderForCoins { .. }
            | Effect::ChoosePokemon { .. }
            | Effect::MoveCards { .. }
            | Effect::MoveCardsRevealed { .. }
            | Effect::Reveal { .. }
            | Effect::Draw { .. }
            | Effect::DiscardDeckTop { .. }
            | Effect::ShuffleDeck { .. }
            | Effect::ShuffleHandIntoDeck { .. }
            | Effect::ShuffleToDeckBottom { .. }
            | Effect::Clear(_)
            | Effect::PickUnseen { .. }
            | Effect::CollectPokemon { .. }
            | Effect::PlaceDamageCounters { .. }
            | Effect::RemoveDamageCounters { .. }
            | Effect::Heal { .. }
            | Effect::Switch { .. }
            | Effect::Damage(_)
            | Effect::FailAttack
            | Effect::AttachEnergy { .. }
            | Effect::Listen { .. }
            | Effect::ApplyContinuous { .. }
            | Effect::ApplyContinuousToPlayer { .. }
            | Effect::ApplyCondition { .. }
            | Effect::RecoverConditions { .. }
            | Effect::Evolve { .. }
            | Effect::Custom(_) => self.started = true,
        }
    }

    fn found_one(&mut self) {
        self.found.push(!self.started);
        self.started = true;
    }
}

/// どちらのプレイヤーにも見える領域か。
fn is_visible(from: CardSource) -> bool {
    match from {
        CardSource::Zone { zone, .. } => zone == CardZone::Discard,
        CardSource::Looked(_) | CardSource::Chosen(_) => false,
        CardSource::Attached(_) | CardSource::Tools(_) | CardSource::Stadium => true,
    }
}
