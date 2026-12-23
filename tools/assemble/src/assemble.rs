//! つなぎの規則：文と文、句と句の関係を、ワザの定義の構造にする（docs/design-cards.md 10.3）。
//!
//! 効果文のすべての文が、規則と句の型に完全に当てはまったときだけ組み立てる（10.4）。

use std::fmt;

use ptcg_cards::parts::{AttackText, before_damage, bonus_damage, effects, normalize};
use ptcg_cards::{AttackTextError, TemplateError};
use ptcg_engine::{AttackDef, CardId, Cmp, Cond, Damage, Effect, Expr, Flips, PlayerSpec, Var};

use crate::matcher::{Matched, Matcher};
use crate::phrase::{
    AFTER_THEN, BuildError, CONDITIONS, Condition, Follow, PHRASES, Phrase, Piece, Vars, indicator,
};
use crate::sentence::{Unit, split};

/// 「そして山札を切る。」
const SHUFFLE: &str = "そして山札を切る。";

/// 句の型とつなぎの規則で、ワザの効果文を組み立てる。表は作るときに 1 回だけ展開する。
#[derive(Debug)]
pub struct Assembler {
    phrases: Matcher<Phrase>,
    conditions: Matcher<Condition>,
}

/// 効果文を持つカードの文脈。`{card_name}` の名前を、カードやワザに直すのに使う。
#[derive(Clone, Copy)]
pub struct CardContext<'a> {
    /// 正規化した名前から、その名前を持つカード。決まらない名前は `None`。
    pub card_of: &'a dyn Fn(&str) -> Option<CardId>,
    /// 効果文を持つポケモンのワザの名前。並び順どおり。
    pub attacks: &'a [String],
}

impl fmt::Debug for CardContext<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CardContext")
            .field("attacks", &self.attacks)
            .finish_non_exhaustive()
    }
}

/// 文に当てはめたつなぎの規則。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rule {
    /// 「その後、」：前の文の効果を 1 つでも行えたときだけ行う。
    Then,
    /// 「のぞむなら、」
    Wish,
    /// 「ダメージを与える前に、」：段階 3 の効果にする。
    BeforeDamage,
    /// 「コインを1回投げオモテなら、」「コインを1回投げウラなら、」
    Coin(Face),
    /// 前の文で投げたコインの「オモテなら、」「ウラなら、」
    SameCoin(Face),
    /// 「〜なら、」。値は条件の句の型の鍵と、当てはまった値。
    If(PhraseUse),
    /// 「そして山札を切る。」：直前の山札から選ぶ句が、山札を切るところまで含む。
    Shuffle,
    /// ［］の注記、または［］の無い同じ文。値は注記の文。
    Note(String),
}

/// コインの面。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// オモテ
    Heads,
    /// ウラ
    Tails,
}

/// 当てはまった句の型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhraseUse {
    /// 句の型の鍵。
    pub key: &'static str,
    /// 当てはまった値。`{n}` などの値、組み立てだけが使う変数の言い回しの順。
    pub values: Vec<String>,
    /// そのうち `{card_name}` の値。
    pub card_names: Vec<String>,
}

/// 効果文の 1 つの単位（文か注記）をどう読んだか。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// 文、または［］を含めた注記。
    pub text: String,
    /// 当てはめたつなぎの規則。前から順。
    pub rules: Vec<Rule>,
    /// 当てはめた句の型。規則だけの単位（注記、「そして山札を切る。」）は `None`。
    pub phrase: Option<PhraseUse>,
}

impl Step {
    /// `{card_name}` に当てはまった名前。文に現れた順。
    pub(crate) fn card_names(&self) -> impl Iterator<Item = &str> {
        // 条件は句の前に書かれる
        let conditions = self.rules.iter().filter_map(|rule| match rule {
            Rule::If(phrase) => Some(phrase),
            Rule::Then
            | Rule::Wish
            | Rule::BeforeDamage
            | Rule::Coin(_)
            | Rule::SameCoin(_)
            | Rule::Shuffle
            | Rule::Note(_) => None,
        });
        conditions
            .chain(&self.phrase)
            .flat_map(|phrase| phrase.card_names.iter().map(String::as_str))
    }
}

/// 組み立てた効果。ダメージの表記と合わせて [`Assembly::into_def`] でワザの定義にする。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assembly {
    /// 単位ごとの読み方。
    pub steps: Vec<Step>,
    parts: AttackText,
    times_unit: Option<u16>,
    without_printed: bool,
}

impl Assembly {
    /// ダメージの表記と合わせる前の、ワザの部品。
    #[must_use]
    pub fn parts(&self) -> &AttackText {
        &self.parts
    }

    /// ダメージの表記 `printed` と合わせて、ワザの定義にする。
    ///
    /// # Errors
    ///
    /// 表記の記号と効果文の部品が合わないか、「×{n}ダメージ」の数が表記の数と違うか、表記の
    /// 無いワザだけの句が表記のあるワザにあるとき。
    pub fn into_def(self, printed: Option<Damage>) -> Result<AttackDef, Rejection> {
        if self.without_printed && printed.is_some() {
            return Err(Rejection::PrintedDamage);
        }
        if let Some(unit) = self.times_unit
            && printed.map(|d| d.base) != Some(unit)
        {
            return Err(Rejection::TimesUnit {
                printed: printed.map(|d| d.base),
                text: unit,
            });
        }
        self.parts.into_def(printed).map_err(Rejection::Damage)
    }
}

/// 組み立てなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    /// 括弧が対応しない、「。」で終わらない、など文に分けられない。
    Malformed,
    /// この文（規則を除いた句）に当てはまる句の型が無い。
    NoPhrase(String),
    /// この文が 2 つ以上の句の型に当てはまる。
    Ambiguous {
        /// 文。
        text: String,
        /// 当てはまった句の型の鍵。
        keys: Vec<&'static str>,
    },
    /// 句の型には当てはまるが、値か言い回しの組み合わせを扱えない。
    Unsupported {
        /// 文。
        text: String,
        /// 理由。
        reason: String,
    },
    /// つなぎの規則に合わない（「その後」の前に効果が無い、など）。
    Rule {
        /// 文。
        text: String,
        /// 理由。
        reason: &'static str,
    },
    /// ダメージの表記の記号と、効果文の部品が合わない。
    Damage(AttackTextError),
    /// ダメージの表記の無いワザだけの句（「相手のポケモン1匹に、{n}ダメージ」）が、表記のある
    /// ワザにある。
    PrintedDamage,
    /// 「×{n}ダメージ」の数が、ダメージの表記の数と違う。
    TimesUnit {
        /// 表記の数。
        printed: Option<u16>,
        /// 効果文の数。
        text: u16,
    },
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rejection::Malformed => f.write_str("文に分けられない"),
            Rejection::NoPhrase(text) => write!(f, "句の型が無い：{text}"),
            Rejection::Ambiguous { text, keys } => {
                write!(
                    f,
                    "2 つ以上の句の型に当てはまる：{text}（{}）",
                    keys.join("、")
                )
            }
            Rejection::Unsupported { text, reason } => write!(f, "{reason}：{text}"),
            Rejection::Rule { text, reason } => write!(f, "{reason}：{text}"),
            Rejection::Damage(error) => write!(f, "{error}"),
            Rejection::PrintedDamage => f.write_str("表記の無いワザだけの句に、表記がある"),
            Rejection::TimesUnit { printed, text } => {
                write!(f, "×の数 {text} が表記 {printed:?} と違う")
            }
        }
    }
}

/// 表を作れなかった理由。句の型の書き誤り。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableError {
    /// 句の型の鍵。
    pub key: &'static str,
    /// 誤り。
    pub error: TemplateError,
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "句の型 {:?} が誤っている: {}", self.key, self.error)
    }
}

impl std::error::Error for TableError {}

impl Assembler {
    /// 組み込みの句の型の表から作る。
    ///
    /// # Errors
    ///
    /// 句の型の書き方が誤っているとき。
    pub fn new() -> Result<Self, TableError> {
        let table_error = |(key, error)| TableError { key, error };
        Ok(Self {
            phrases: Matcher::new(PHRASES).map_err(table_error)?,
            conditions: Matcher::new(CONDITIONS).map_err(table_error)?,
        })
    }

    /// ワザの効果文を組み立てる。
    ///
    /// # Errors
    ///
    /// 効果文のどこかが、句の型とつなぎの規則に完全には当てはまらないとき。
    pub fn attack(&self, text: &str, card: CardContext<'_>) -> Result<Assembly, Rejection> {
        let text = normalize(text);
        let units = split(&text).ok_or(Rejection::Malformed)?;
        let mut state = State::default();
        for unit in units {
            match unit {
                Unit::Note(note) => state.note(note, true)?,
                Unit::Sentence(sentence) => self.sentence(&mut state, sentence, card)?,
            }
        }
        state.finish()
    }

    fn sentence(
        &self,
        state: &mut State,
        sentence: &str,
        card: CardContext<'_>,
    ) -> Result<(), Rejection> {
        match state.follow {
            Follow::Shuffle => {
                if sentence != SHUFFLE {
                    return Err(rule(
                        sentence,
                        "山札を見たあとに「そして山札を切る。」が無い",
                    ));
                }
                state.follow = Follow::Nothing;
                state.steps.push(Step {
                    text: sentence.to_owned(),
                    rules: vec![Rule::Shuffle],
                    phrase: None,
                });
                return Ok(());
            }
            // ［］の無い印刷も同じ注記として読む
            Follow::Note(note) | Follow::RequiredNote(note) if sentence == note => {
                return state.note(note, false);
            }
            Follow::RequiredNote(_) => {
                return Err(rule(sentence, "なければならない注記が無い"));
            }
            Follow::Note(_) | Follow::Nothing => {}
        }
        if sentence == SHUFFLE {
            return Err(rule(
                sentence,
                "山札を見ていないのに「そして山札を切る。」がある",
            ));
        }
        let (prefixes, clause) = self.prefixes(sentence)?;
        let matched = self.phrase(sentence, clause, card)?;
        if AFTER_THEN.contains(&matched.phrase.key)
            && !prefixes.iter().any(|p| matches!(p, Prefix::Then))
        {
            return Err(rule(sentence, "この句は「その後、」のあとにだけ置ける"));
        }
        // 「オモテなら、」は直前の文のコインだけを指す
        if !prefixes
            .iter()
            .any(|p| matches!(p, Prefix::Coin(_) | Prefix::SameCoin(_)))
        {
            state.coin = None;
        }
        let piece = (matched.phrase.build)(&matched.bound, &mut state.vars)
            .map_err(|error| unsupported(sentence, &error))?;
        let mut rules = Vec::new();
        state.apply(sentence, &prefixes, piece, &mut rules)?;
        state.follow = matched.phrase.follow;
        state.steps.push(Step {
            text: sentence.to_owned(),
            rules,
            phrase: Some(use_of(matched.phrase.key, &matched)),
        });
        Ok(())
    }

    /// 文の始めのつなぎの規則と、残りの句。
    fn prefixes<'s>(&self, sentence: &'s str) -> Result<(Vec<Prefix>, &'s str), Rejection> {
        let mut prefixes = Vec::new();
        let mut rest = sentence;
        for (word, prefix) in [
            ("その後、", Prefix::Then),
            ("のぞむなら、", Prefix::Wish),
            ("ダメージを与える前に、", Prefix::BeforeDamage),
        ] {
            if let Some(tail) = rest.strip_prefix(word) {
                prefixes.push(prefix);
                rest = tail;
            }
        }
        for (word, prefix) in [
            ("コインを1回投げオモテなら、", Prefix::Coin(Face::Heads)),
            ("コインを1回投げウラなら、", Prefix::Coin(Face::Tails)),
            ("オモテなら、", Prefix::SameCoin(Face::Heads)),
            ("ウラなら、", Prefix::SameCoin(Face::Tails)),
        ] {
            if let Some(tail) = rest.strip_prefix(word) {
                prefixes.push(prefix);
                return Ok((prefixes, tail));
            }
        }
        if let Some((head, tail)) = rest.split_once("なら、") {
            match self.conditions.find(head) {
                Ok(Some(matched)) => {
                    let cond = (matched.phrase.build)(&matched.bound)
                        .map_err(|error| unsupported(sentence, &error))?;
                    prefixes.push(Prefix::If(cond, use_of(matched.phrase.key, &matched)));
                    return Ok((prefixes, tail));
                }
                Ok(None) => return Err(Rejection::NoPhrase(format!("{head}なら、"))),
                Err(keys) => {
                    return Err(Rejection::Ambiguous {
                        text: sentence.to_owned(),
                        keys,
                    });
                }
            }
        }
        Ok((prefixes, rest))
    }

    /// 規則を除いた句に当てはまる句の型。`{card_name}` の名前はカードの文脈で直す。
    fn phrase(
        &self,
        sentence: &str,
        clause: &str,
        card: CardContext<'_>,
    ) -> Result<Matched<Phrase>, Rejection> {
        match self.phrases.find(clause) {
            Ok(Some(mut matched)) => {
                matched
                    .bound
                    .params
                    .locate(card.card_of, card.attacks.iter().map(String::as_str));
                Ok(matched)
            }
            Ok(None) => Err(Rejection::NoPhrase(clause.to_owned())),
            Err(keys) => Err(Rejection::Ambiguous {
                text: sentence.to_owned(),
                keys,
            }),
        }
    }
}

fn use_of<T>(key: &'static str, matched: &Matched<T>) -> PhraseUse {
    let mut values = matched.bound.params.to_texts();
    values.extend(matched.labels.iter().cloned());
    let card_names = (0..)
        .map_while(|i| matched.bound.params.card_name(i).ok())
        .map(str::to_owned)
        .collect();
    PhraseUse {
        key,
        values,
        card_names,
    }
}

fn rule(text: &str, reason: &'static str) -> Rejection {
    Rejection::Rule {
        text: text.to_owned(),
        reason,
    }
}

fn unsupported(text: &str, error: &BuildError) -> Rejection {
    Rejection::Unsupported {
        text: text.to_owned(),
        reason: error.to_string(),
    }
}

/// 文の始めのつなぎの規則。
#[derive(Debug, Clone)]
enum Prefix {
    Then,
    Wish,
    BeforeDamage,
    Coin(Face),
    SameCoin(Face),
    If(Cond, PhraseUse),
}

/// 投げたコイン。
#[derive(Debug, Clone, Copy)]
struct Coin {
    var: Var,
    /// 段階 3（ダメージを与える前）で投げたか。段階 5 で投げたコインは、ダメージに使えない。
    before_damage: bool,
}

/// 組み立ての途中の状態。
#[derive(Debug)]
struct State {
    /// 段階 3 の効果とダメージの部品。
    parts: AttackText,
    /// 段階 5 の効果。文の順。
    effects: Vec<Effect>,
    /// 最後の効果に「その後、」をつなげられるか。
    then_ok: bool,
    coin: Option<Coin>,
    times_unit: Option<u16>,
    without_printed: bool,
    vars: Vars,
    follow: Follow,
    steps: Vec<Step>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            parts: AttackText::default(),
            effects: Vec::new(),
            then_ok: false,
            coin: None,
            times_unit: None,
            without_printed: false,
            vars: Vars::default(),
            follow: Follow::Nothing,
            steps: Vec::new(),
        }
    }
}

/// 条件をつけた部品の置き場所。
enum Conditioned {
    Effect(Effect),
    Parts(AttackText),
}

impl State {
    fn note(&mut self, note: &str, bracketed: bool) -> Result<(), Rejection> {
        let shown = if bracketed {
            format!("［{note}］")
        } else {
            note.to_owned()
        };
        match self.follow {
            Follow::Note(expected) | Follow::RequiredNote(expected) if expected == note => {}
            Follow::Note(_) | Follow::RequiredNote(_) | Follow::Nothing | Follow::Shuffle => {
                return Err(rule(&shown, "前の句に付けられない注記"));
            }
        }
        // ベンチへのダメージの注記（BENCH_NOTE）は、ベンチのポケモンへのダメージの決まりを言い直した
        // だけ（上級ガイド p.22）で、部品はもともと弱点・抵抗力をバトルポケモンにだけ計算する。
        self.follow = Follow::Nothing;
        self.steps.push(Step {
            text: shown,
            rules: vec![Rule::Note(note.to_owned())],
            phrase: None,
        });
        Ok(())
    }

    fn apply(
        &mut self,
        text: &str,
        prefixes: &[Prefix],
        piece: Piece,
        rules: &mut Vec<Rule>,
    ) -> Result<(), Rejection> {
        // 内側（句に近い規則）から順に当てはめる
        let mut placed = None;
        let mut piece = Some(piece);
        let mut then = false;
        for prefix in prefixes.iter().rev() {
            match prefix {
                Prefix::Coin(face) => {
                    let p = piece.take().ok_or_else(|| rule(text, "条件が 2 つある"))?;
                    placed = Some(self.coin(text, *face, true, p)?);
                }
                Prefix::SameCoin(face) => {
                    let p = piece.take().ok_or_else(|| rule(text, "条件が 2 つある"))?;
                    placed = Some(self.coin(text, *face, false, p)?);
                }
                Prefix::If(cond, _) => {
                    let p = piece.take().ok_or_else(|| rule(text, "条件が 2 つある"))?;
                    let amount = indicator(cond);
                    placed = Some(conditioned(text, cond.clone(), amount, p)?);
                }
                Prefix::Wish => {
                    let e = effect_of(
                        text,
                        &mut piece,
                        &mut placed,
                        "「のぞむなら」は効果にだけ付く",
                    )?;
                    placed = Some(Conditioned::Effect(Effect::Optional {
                        chooser: PlayerSpec::You,
                        effect: Box::new(e),
                    }));
                }
                Prefix::BeforeDamage => {
                    let e =
                        effect_of(text, &mut piece, &mut placed, "段階 3 にできるのは効果だけ")?;
                    placed = Some(Conditioned::Parts(before_damage(e)));
                }
                Prefix::Then => then = true,
            }
        }
        for prefix in prefixes {
            rules.push(match prefix {
                Prefix::Then => Rule::Then,
                Prefix::Wish => Rule::Wish,
                Prefix::BeforeDamage => Rule::BeforeDamage,
                Prefix::Coin(face) => Rule::Coin(*face),
                Prefix::SameCoin(face) => Rule::SameCoin(*face),
                Prefix::If(_, phrase) => Rule::If(phrase.clone()),
            });
        }
        let coin = prefixes
            .iter()
            .any(|p| matches!(p, Prefix::Coin(_) | Prefix::SameCoin(_)));
        let placed = match (placed, piece) {
            (Some(placed), _) => placed,
            (None, Some(piece)) => return self.plain(text, piece, then),
            (None, None) => return Err(rule(text, "句が無い")),
        };
        match placed {
            Conditioned::Effect(e) => {
                if then {
                    self.then(text, e)?;
                } else {
                    self.effects.push(e);
                }
                // コインを投げる命令も行えたことに数えると、ウラでも「その後」を行ってしまうので、
                // コインの効果には「その後」をつなげない。
                self.then_ok = !coin && !then;
            }
            Conditioned::Parts(parts) => {
                if then {
                    return Err(rule(text, "「その後」は効果にだけ付く"));
                }
                // 段階 3 の部品とダメージは、前に書かれた効果より先に行うことになるので組み立てない
                if !self.effects.is_empty() {
                    return Err(rule(text, "効果のあとにダメージが書かれている"));
                }
                self.parts = std::mem::take(&mut self.parts).and(parts);
                self.then_ok = false;
            }
        }
        Ok(())
    }

    /// 規則の付かない句。
    fn plain(&mut self, text: &str, piece: Piece, then: bool) -> Result<(), Rejection> {
        match piece {
            Piece::Effect(e) => {
                if then {
                    self.then(text, e)?;
                } else {
                    self.effects.push(e);
                }
                // 「その後」を重ねると、最初の効果を行えただけで最後の効果を行ってしまうので、つなげない
                self.then_ok = !then;
                return Ok(());
            }
            Piece::Damage {
                parts,
                times_unit,
                without_printed,
            } => {
                // 効果のあとに書かれたダメージは、効果文の順に行う形（AttackOrder::Explicit）で、
                // まだ組み立てない。
                if then || !self.effects.is_empty() {
                    return Err(rule(text, "効果のあとにダメージが書かれている"));
                }
                if let Some(unit) = times_unit
                    && self.times_unit.replace(unit).is_some()
                {
                    return Err(rule(text, "「×{n}ダメージ」が 2 つある"));
                }
                self.without_printed |= without_printed;
                self.parts = std::mem::take(&mut self.parts).and(parts);
            }
            Piece::DamageRule(parts) => {
                if then {
                    return Err(rule(text, "「その後」は効果にだけ付く"));
                }
                self.parts = std::mem::take(&mut self.parts).and(parts);
            }
            Piece::Bonus(_) => return Err(rule(text, "「ダメージ追加」に条件が無い")),
            Piece::Fail => return Err(rule(text, "「このワザは失敗」に条件が無い")),
        }
        self.then_ok = false;
        Ok(())
    }

    /// 「その後、」：前の効果を行えたときだけ `e` を行う。
    fn then(&mut self, text: &str, e: Effect) -> Result<(), Rejection> {
        if !self.then_ok {
            return Err(rule(text, "「その後」の前に、つなげられる効果が無い"));
        }
        let first = self
            .effects
            .pop()
            .ok_or_else(|| rule(text, "「その後」の前に効果が無い"))?;
        self.effects.push(first.and_then(e));
        Ok(())
    }

    /// コインの「オモテなら、」「ウラなら、」。`new` なら 1 回投げ、そうでなければ前の文のコインを使う。
    fn coin(
        &mut self,
        text: &str,
        face: Face,
        new: bool,
        piece: Piece,
    ) -> Result<Conditioned, Rejection> {
        // 段階 3 で使う部品（ダメージ追加、失敗）なら、コインも段階 3 で投げる
        let needs_before = matches!(piece, Piece::Bonus(_) | Piece::Fail);
        let (flip, coin) = if new {
            let var = self
                .vars
                .fresh()
                .map_err(|error| unsupported(text, &error))?;
            let flip = Effect::FlipCoins {
                flips: Flips::Times(Expr::Const(1)),
                store: var,
            };
            let coin = Coin {
                var,
                before_damage: needs_before,
            };
            self.coin = Some(coin);
            (Some(flip), coin)
        } else {
            let coin = self
                .coin
                .ok_or_else(|| rule(text, "前の文でコインを投げていない"))?;
            if needs_before && !coin.before_damage {
                return Err(rule(
                    text,
                    "ダメージのあとに投げたコインで、ダメージを決めている",
                ));
            }
            (None, coin)
        };
        let count = match face {
            Face::Heads => Expr::Heads(coin.var),
            Face::Tails => Expr::Tails(coin.var),
        };
        let cond = Cond::Compare(count.clone(), Cmp::Ge, Expr::Const(1));
        let placed = conditioned(text, cond, Some(count), piece)?;
        Ok(match (flip, placed) {
            (None, placed) => placed,
            (Some(flip), Conditioned::Effect(e)) => Conditioned::Effect(Effect::seq([flip, e])),
            (Some(flip), Conditioned::Parts(parts)) => {
                Conditioned::Parts(before_damage(flip).and(parts))
            }
        })
    }

    fn finish(self) -> Result<Assembly, Rejection> {
        match self.follow {
            Follow::Shuffle => {
                return Err(rule("", "山札を見たあとに「そして山札を切る。」が無い"));
            }
            Follow::RequiredNote(_) => return Err(rule("", "なければならない注記が無い")),
            Follow::Note(_) | Follow::Nothing => {}
        }
        let mut effects_seq = self.effects;
        let stage5 = match effects_seq.len() {
            0 => None,
            1 => effects_seq.pop(),
            _ => Some(Effect::seq(effects_seq)),
        };
        let parts = match stage5 {
            Some(e) => self.parts.and(effects(e)),
            None => self.parts,
        };
        Ok(Assembly {
            steps: self.steps,
            parts,
            times_unit: self.times_unit,
            without_printed: self.without_printed,
        })
    }
}

/// 条件 `cond` を付けた部品。`amount` は条件を満たせば 1、満たさなければ 0 になる式で、
/// 「ダメージ追加」の量に掛ける。
fn conditioned(
    text: &str,
    cond: Cond,
    amount: Option<Expr>,
    piece: Piece,
) -> Result<Conditioned, Rejection> {
    match piece {
        Piece::Effect(e) => Ok(Conditioned::Effect(Effect::when(cond, e))),
        // 「このワザは失敗」はダメージの前に決める（上級ガイド p.39）
        Piece::Fail => Ok(Conditioned::Parts(before_damage(Effect::when(
            cond,
            Effect::FailAttack,
        )))),
        Piece::Bonus(bonus) => {
            let amount =
                amount.ok_or_else(|| rule(text, "式にできない条件でダメージを増やしている"))?;
            Ok(Conditioned::Parts(bonus_damage(Expr::Mul(
                Box::new(amount),
                Box::new(bonus),
            ))))
        }
        Piece::Damage { .. } | Piece::DamageRule(_) => {
            Err(rule(text, "ダメージの部品には条件を付けられない"))
        }
    }
}

/// 規則の内側で作った効果。
fn effect_of(
    text: &str,
    piece: &mut Option<Piece>,
    placed: &mut Option<Conditioned>,
    reason: &'static str,
) -> Result<Effect, Rejection> {
    match (placed.take(), piece.take()) {
        (Some(Conditioned::Effect(e)), _) | (None, Some(Piece::Effect(e))) => Ok(e),
        (Some(Conditioned::Parts(_)), _)
        | (
            None,
            Some(Piece::Damage { .. } | Piece::DamageRule(_) | Piece::Bonus(_) | Piece::Fail),
        )
        | (None, None) => Err(rule(text, reason)),
    }
}
