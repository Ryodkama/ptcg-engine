//! つなぎの規則：文と文、句と句の関係を、ワザの定義の構造にする（docs/design-cards.md 10.3）。
//!
//! 効果文のすべての文が、規則と句の型に完全に当てはまったときだけ組み立てる（10.4）。

use std::fmt;

use ptcg_cards::parts::{
    AttackText, TextPart, TrainerText, also_damage_by, before_damage, bonus_damage, effects,
    gx_attack, normalize, unprinted, usable_when, vstar_power,
};
use ptcg_cards::{AttackTextError, TemplateError};
use ptcg_engine::{
    Ability, AttackDef, CardId, CardSource, CardZone, Cmp, Cond, Damage, DamageSpec, Effect, Expr,
    Flips, PlayerSpec, SpecialCondition, Target, Var,
};

use crate::matcher::{Matched, Matcher};
use crate::phrase::usage::RESTS;
use crate::phrase::{
    self, AFTER, AFTER_THEN, BENCH_NOTE, BuildError, Condition, Follow, Hit, Keyed, LEADS, Lead,
    MORE_PRIZES, NEEDS_CONDITION, Phrase, Piece, Vars, at_least_one, indicator, not,
};
use crate::reword::Reworded;
use crate::sentence::{Unit, split};
use crate::usage::{Named, UsageTables};
use crate::whole::{self, Whole};

/// 「そして山札を切る。」
const SHUFFLE: &str = "そして山札を切る。";
/// 「〜し、」の句の終わり。
const LEAD_ENDS: [&str; 4] = [
    "トラッシュし、",
    "手札にもどし、",
    "もどして切り、",
    "ロストゾーンに置き、",
];
/// 「{n}ダメージ追加し、」の、数のあと。
const ALSO_BONUS: &str = "ダメージ追加し、";
/// 「ウラが出るまで」投げたコインの面を条件にする言葉。
const FIRST_TAILS: &str = "最初のコインがウラなら、";
/// 「ウラが出るまでコインを投げ」
const UNTIL_TAILS: &str = "ウラが出るまで";
/// ダメージを受けたポケモンを指す句の言い回し。
const RECEIVER: &str = "このワザを受けた";
/// ワザ自身のダメージで変わる条件の言い回し。
const COUNTERS: &str = "ダメカン";

/// 句の型とつなぎの規則で、ワザの効果文を組み立てる。表は作るときに 1 回だけ展開する。
#[derive(Debug)]
pub struct Assembler {
    /// 効果文の全体の型。
    pub(crate) whole_attacks: Matcher<Whole<AttackText>>,
    pub(crate) whole_abilities: Matcher<Whole<Ability>>,
    pub(crate) whole_trainers: Matcher<Whole<TrainerText>>,
    pub(crate) phrases: Matcher<Phrase>,
    pub(crate) conditions: Matcher<Condition>,
    pub(crate) leads: Matcher<Lead>,
    /// 「」の名前のカードを指す、ワザの句の型。
    pub(crate) named: Named<Phrase>,
    /// 「」の名前のカードを指す条件の句の型。
    pub(crate) named_conditions: Named<Condition>,
    pub(crate) usage: UsageTables,
}

/// 文を読むのに使う表。ワザと、特性・トレーナーズで違う。
#[derive(Clone, Copy)]
pub(crate) struct Words<'a> {
    /// 句の型。
    pub(crate) phrases: &'a [&'a Matcher<Phrase>],
    /// 「」の名前のカードを選ぶ句の型。
    pub(crate) named: Option<&'a Named<Phrase>>,
    pub(crate) conditions: &'a Matcher<Condition>,
    /// 「」の名前のカードを指す条件の句の型。
    pub(crate) named_conditions: Option<&'a Named<Condition>>,
    pub(crate) leads: &'a Matcher<Lead>,
    /// [`AFTER_THEN`] と同じ形の表。
    pub(crate) after_then: &'a [AfterTable],
    /// すぐ前の文の句の型を決めている句の型。
    pub(crate) after: &'a [AfterTable],
}

/// 句の型と、前の文の句の型。
type AfterTable = &'static [(&'static str, &'static [&'static str])];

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
    /// 「その場合、」：前の文の「のぞむなら、」の効果を行ったときだけ行う。
    IfDone,
    /// 「のぞむなら、」
    Wish,
    /// 「ダメージを与える前に、」：段階 3 の効果にする。
    BeforeDamage,
    /// 「コインを1回投げオモテなら、」「コインを1回投げウラなら、」
    Coin(Face),
    /// 前の文で投げたコインの「オモテなら、」「ウラなら、」
    SameCoin(Face),
    /// 「コインを{n}回投げ、すべてオモテなら、」「〜すべてウラなら、」
    AllCoins(u16, Face),
    /// 前の文でダメージを決めるために投げたコインの、「1回でもオモテなら、」など。値は言葉。
    CoinCount(String),
    /// 「{n}ダメージ追加し、」：前の条件が、ダメージの追加と後の句の両方にかかる。
    AlsoBonus(u16),
    /// 「入れ替えた場合、」「トラッシュした場合、」：前の文の効果を行えたときだけ行う。
    InCase(&'static str),
    /// 「〜し、」：後の句の前に行う。値は型の鍵と、当てはまった値。
    Lead(PhraseUse),
    /// 「〜なら、」。値は条件の句の型の鍵と、当てはまった値。
    If(PhraseUse),
    /// 「そして山札を切る。」：直前の山札から選ぶ句が、山札を切るところまで含む。
    Shuffle,
    /// ［］の注記、または［］の無い同じ文。値は注記の文。
    Note(String),
    /// 特性の種類やトレーナーズの使う条件を決める文か、文の始め。値は型の鍵と、当てはまった値。
    Frame(PhraseUse),
    /// スタジアムの「〜してよい」。
    MayDo,
}

/// コインの面。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// オモテ
    Heads,
    /// ウラ
    Tails,
}

/// 型を当てはめた範囲。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// 1 つの文か句。
    Clause,
    /// 効果文の全体。
    Whole,
}

/// 当てはまった句の型か、効果文の全体の型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhraseUse {
    /// 当てはめた範囲。
    pub scope: Scope,
    /// 型の鍵。
    pub key: &'static str,
    /// 当てはまった値。`{n}` などの値、組み立てだけが使う変数の言い回しの順。
    pub values: Vec<String>,
    /// そのうち `{card_name}` の値。
    pub card_names: Vec<String>,
}

/// 効果文の 1 つの単位（文か注記。全体の型なら効果文の全体）をどう読んだか。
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
            Rule::If(phrase) | Rule::Lead(phrase) | Rule::Frame(phrase) => Some(phrase),
            Rule::Then
            | Rule::IfDone
            | Rule::Wish
            | Rule::BeforeDamage
            | Rule::Coin(_)
            | Rule::SameCoin(_)
            | Rule::AllCoins(..)
            | Rule::CoinCount(_)
            | Rule::AlsoBonus(_)
            | Rule::InCase(_)
            | Rule::Shuffle
            | Rule::Note(_)
            | Rule::MayDo => None,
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
    /// [`AttackText::into_def`] と同じとき。コインを投げる命令を 2 つ以上行いうるとき。
    pub fn into_def(self, printed: Option<Damage>) -> Result<AttackDef, Rejection> {
        let def = self.parts.into_def(printed).map_err(Rejection::Damage)?;
        let parts = def.before_damage.iter().chain(&def.effects);
        if parts.map(coin_instructions).sum::<usize>() > 1 {
            let texts = self.steps.iter().map(|step| step.text.as_str());
            return Err(rule(&texts.collect::<String>(), TWO_COIN_INSTRUCTIONS));
        }
        Ok(def)
    }
}

/// 組み立てなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    /// 括弧が対応しない、「。」で終わらない、など文に分けられない。
    Malformed,
    /// この文（規則を除いた句）に当てはまる句の型が無い。
    NoPhrase(String),
    /// この文が 2 つ以上の句の型に、または効果文が 2 つ以上の全体の型に当てはまる。
    Ambiguous {
        /// 文。
        text: String,
        /// 当てはまった型の鍵。
        keys: Vec<&'static str>,
    },
    /// この文が、つなぎの規則と句の型の 2 つ以上の組み合わせで読める。
    ReadTwice {
        /// 文。
        text: String,
        /// それぞれの読み方。
        readings: Vec<String>,
    },
    /// 効果文が、全体の型と、文ごとの組み立ての両方で読める。
    DefinedTwice {
        /// 効果文。
        text: String,
        /// 全体の型の鍵。
        whole: &'static str,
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
}

impl Rejection {
    /// 効果文の定義が 2 か所にあるためか。ほかの理由は、まだ書いていない効果文で、誤りではない。
    #[must_use]
    pub fn is_double_definition(&self) -> bool {
        match self {
            Rejection::Ambiguous { .. }
            | Rejection::ReadTwice { .. }
            | Rejection::DefinedTwice { .. } => true,
            Rejection::Malformed
            | Rejection::NoPhrase(_)
            | Rejection::Unsupported { .. }
            | Rejection::Rule { .. }
            | Rejection::Damage(_) => false,
        }
    }
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rejection::Malformed => f.write_str("文に分けられない"),
            Rejection::NoPhrase(text) => write!(f, "句の型が無い：{text}"),
            Rejection::Ambiguous { text, keys } => {
                write!(f, "2 つ以上の型に当てはまる：{text}（{}）", keys.join("、"))
            }
            Rejection::ReadTwice { text, readings } => write!(
                f,
                "2 つ以上の読み方がある：{text}（{}）",
                readings.join("／")
            ),
            Rejection::DefinedTwice { text, whole } => write!(
                f,
                "全体の型と、文ごとの組み立ての両方で読める。どちらかを消す：{text}（全体の型 {whole}）"
            ),
            Rejection::Unsupported { text, reason } => write!(f, "{reason}：{text}"),
            Rejection::Rule { text, reason } => write!(f, "{reason}：{text}"),
            Rejection::Damage(error) => write!(f, "{error}"),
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

/// VSTAR パワーのワザか特性の、終わりの注記。
const VSTAR_NOTE: &str = "［対戦中、自分はVSTARパワーを1回しか使えない。］";

/// GX ワザの、終わりの注記。
const GX_NOTE: &str = "［対戦中、自分はGXワザを1回しか使えない。］";

/// 正規化した効果文 `text` の終わりの [`VSTAR_NOTE`] を分ける。無ければ `None`。
pub(crate) fn split_vstar_note(text: &str) -> (&str, Option<Step>) {
    split_note(text, VSTAR_NOTE)
}

/// 正規化した効果文 `text` の終わりの注記 `note` を分ける。無ければ `None`。
fn split_note<'a>(text: &'a str, note: &str) -> (&'a str, Option<Step>) {
    match text.strip_suffix(note) {
        None => (text, None),
        Some(body) => {
            let note = Step {
                text: note.to_owned(),
                rules: vec![Rule::Note(note.to_owned())],
                phrase: None,
            };
            (body, Some(note))
        }
    }
}

/// 正規化した効果文 `text` を `read` で読み、読めなければ、言い回しを読み替えて読む。`this` は [`Reworded::of`] と同じ。
pub(crate) fn or_reworded<T>(
    text: &str,
    this: bool,
    read: impl Fn(&str) -> Result<T, Rejection>,
    steps: impl FnOnce(&mut T) -> &mut Vec<Step>,
) -> Result<T, Rejection> {
    let rejection = match read(text) {
        Ok(made) => return Ok(made),
        Err(rejection) if rejection.is_double_definition() => return Err(rejection),
        Err(rejection) => rejection,
    };
    // 期の言い回しは、ほかの期の表だけでは読めないときに使う
    let news = [
        Reworded::of(text, this),
        Reworded::of_black_white(text, this),
        Reworded::of_xy(text, this),
    ];
    let mut last = rejection;
    for new in news.into_iter().flatten() {
        match read(&new.text()) {
            Ok(mut made) => {
                new.restore(text, steps(&mut made));
                return Ok(made);
            }
            Err(rejection) if rejection.is_double_definition() => return Err(rejection),
            Err(rejection) => last = rejection,
        }
    }
    Err(last)
}

impl Assembler {
    /// 組み込みの句の型の表から作る。
    ///
    /// # Errors
    ///
    /// 句の型の書き方が誤っているとき。
    pub fn new() -> Result<Self, TableError> {
        let table_error = |(key, error)| TableError { key, error };
        Ok(Self {
            whole_attacks: Matcher::of_tables(&[
                whole::ATTACKS,
                whole::decks::ATTACKS,
                whole::obsidian::ATTACKS,
                whole::pool_attacks::ATTACKS,
                whole::promo::ATTACKS,
                whole::shown::ATTACKS,
                whole::sv::ATTACKS,
                whole::older::ATTACKS,
                whole::sun_moon::ATTACKS,
                whole::prizes::ATTACKS,
                whole::evolving::ATTACKS,
                whole::sun_moon_rest::ATTACKS,
                whole::violet::ATTACKS,
                whole::reprints::ATTACKS,
                whole::vstar::ATTACKS,
                whole::sword_shield::ATTACKS,
                whole::sword_shield::small::ATTACKS,
                whole::sword_shield_large::ATTACKS,
                whole::sword_shield_records::ATTACKS,
                whole::black_white::ATTACKS,
                whole::xy::ATTACKS,
                whole::xy_mechanisms::ATTACKS,
                whole::sun_moon_mechanisms::ATTACKS,
                whole::sun_moon_singles::ATTACKS,
                whole::sun_moon_borrowed::ATTACKS,
                whole::sun_moon_last::ATTACKS,
                whole::sun_moon_passives::ATTACKS,
                whole::bw_xy_rest::ATTACKS,
            ])
            .map_err(table_error)?,
            whole_abilities: Matcher::of_tables(&[
                whole::ABILITIES,
                whole::decks::ABILITIES,
                whole::obsidian::ABILITIES,
                whole::pool_abilities::ABILITIES,
                whole::promo::ABILITIES,
                whole::sv::ABILITIES,
                whole::older::ABILITIES,
                whole::sun_moon::ABILITIES,
                whole::prizes::ABILITIES,
                whole::evolving::ABILITIES,
                whole::sun_moon_rest::ABILITIES,
                whole::violet::ABILITIES,
                whole::reprints::ABILITIES,
                whole::vstar::ABILITIES,
                whole::sword_shield::ABILITIES,
                whole::sword_shield::small::ABILITIES,
                whole::sword_shield_large::ABILITIES,
                whole::sword_shield_records::ABILITIES,
                whole::black_white::ABILITIES,
                whole::xy::ABILITIES,
                whole::xy_mechanisms::ABILITIES,
                whole::sun_moon_mechanisms::ABILITIES,
                whole::sun_moon_singles::ABILITIES,
                whole::sun_moon_outside::ABILITIES,
                whole::sun_moon_last::ABILITIES,
                whole::sun_moon_passives::ABILITIES,
                whole::bw_xy_rest::ABILITIES,
            ])
            .map_err(table_error)?,
            whole_trainers: Matcher::of_tables(&[
                whole::TRAINERS,
                whole::decks::TRAINERS,
                whole::obsidian::TRAINERS,
                whole::pool_trainers::TRAINERS,
                whole::promo::TRAINERS,
                whole::shown::TRAINERS,
                whole::sv::TRAINERS,
                whole::older::TRAINERS,
                whole::sun_moon::TRAINERS,
                whole::prizes::TRAINERS,
                whole::evolving::TRAINERS,
                whole::sun_moon_rest::TRAINERS,
                whole::violet::TRAINERS,
                whole::reprints::TRAINERS,
                whole::vstar::TRAINERS,
                whole::sword_shield::TRAINERS,
                whole::sword_shield::small::TRAINERS,
                whole::sword_shield_large::TRAINERS,
                whole::sword_shield_records::TRAINERS,
                whole::black_white::TRAINERS,
                whole::xy_trainers::TRAINERS,
                whole::xy_mechanisms::TRAINERS,
                whole::sun_moon_mechanisms::TRAINERS,
                whole::sun_moon_singles::TRAINERS,
                whole::sun_moon_outside::TRAINERS,
                whole::sun_moon_last::TRAINERS,
                whole::prism_stadiums::TRAINERS,
                whole::sun_moon_passives::TRAINERS,
                whole::bw_xy_rest::TRAINERS,
            ])
            .map_err(table_error)?,
            phrases: Matcher::of_tables(phrase::TABLES).map_err(table_error)?,
            conditions: Matcher::of_tables(phrase::CONDITION_TABLES).map_err(table_error)?,
            leads: Matcher::new(LEADS).map_err(table_error)?,
            named: Named::new(phrase::NAMED_TABLES).map_err(table_error)?,
            named_conditions: Named::new(phrase::NAMED_CONDITION_TABLES).map_err(table_error)?,
            usage: UsageTables::new().map_err(table_error)?,
        })
    }

    /// ワザの効果文を組み立てる。
    ///
    /// # Errors
    ///
    /// 全体の型に当てはまらず、効果文のどこかが、句の型とつなぎの規則に完全には当てはまらないとき。
    /// 効果文の定義が 2 か所にあるとき（[`Rejection::is_double_definition`]）。
    pub fn attack(&self, text: &str, card: CardContext<'_>) -> Result<Assembly, Rejection> {
        let make = |step, parts| Assembly {
            steps: vec![step],
            parts,
        };
        let text = normalize(text);
        let (body, note) = split_vstar_note(&text);
        let (body, gx_note) = split_note(body, GX_NOTE);
        let mut assembly = if body.is_empty() && (note.is_some() || gx_note.is_some()) {
            Assembly {
                steps: Vec::new(),
                parts: AttackText::default(),
            }
        } else {
            or_reworded(
                body,
                true,
                |text| {
                    whole::read(&self.whole_attacks, text, card, make, || {
                        self.attack_by_sentence(text, card)
                    })
                },
                |assembly| &mut assembly.steps,
            )?
        };
        if let Some(note) = note {
            assembly.steps.push(note);
            assembly.parts = assembly.parts.and(vstar_power());
        }
        if let Some(note) = gx_note {
            assembly.steps.push(note);
            assembly.parts = assembly.parts.and(gx_attack());
        }
        Ok(assembly)
    }

    /// ワザの効果文を、文に分けて組み立てる。
    fn attack_by_sentence(&self, text: &str, card: CardContext<'_>) -> Result<Assembly, Rejection> {
        let units = split(text).ok_or(Rejection::Malformed)?;
        let words = Words {
            phrases: &[&self.phrases],
            named: Some(&self.named),
            conditions: &self.conditions,
            named_conditions: Some(&self.named_conditions),
            leads: &self.leads,
            after_then: &[AFTER_THEN, phrase::usage::AFTER_THEN],
            after: &[AFTER, phrase::usage::AFTER],
        };
        let mut state = State::default();
        words.units(&mut state, &units, card)?;
        state.finish()
    }

    /// 「〜し、」の表。
    pub(crate) fn leads(&self) -> &Matcher<Lead> {
        &self.leads
    }
}

impl Words<'_> {
    /// 並んだ単位を、前から順に読む。
    pub(crate) fn units(
        self,
        state: &mut State,
        units: &[Unit<'_>],
        card: CardContext<'_>,
    ) -> Result<(), Rejection> {
        for (i, unit) in units.iter().enumerate() {
            let next = match units.get(i.saturating_add(1)) {
                Some(Unit::Sentence(next)) => Some(*next),
                Some(Unit::Note(_)) | None => None,
            };
            match unit {
                Unit::Note(note) => state.note(note, true)?,
                Unit::Sentence(sentence) => self.sentence(state, sentence, next, card)?,
            }
        }
        Ok(())
    }

    /// 文を 1 つ読む。`next` は次の文。
    pub(crate) fn sentence(
        self,
        state: &mut State,
        sentence: &str,
        next: Option<&str>,
        card: CardContext<'_>,
    ) -> Result<(), Rejection> {
        match state.follow {
            Follow::Shuffle | Follow::ShuffleThenNote(_) => {
                if sentence != SHUFFLE {
                    return Err(rule(
                        sentence,
                        "山札を見たあとに「そして山札を切る。」が無い",
                    ));
                }
                state.follow = match state.follow {
                    Follow::ShuffleThenNote(note) => Follow::RequiredNote(note),
                    Follow::Shuffle
                    | Follow::Note(_)
                    | Follow::RequiredNote(_)
                    | Follow::Rest
                    | Follow::Nothing => Follow::Nothing,
                };
                let step = Step {
                    text: sentence.to_owned(),
                    rules: vec![Rule::Shuffle],
                    phrase: None,
                };
                self.only_a_rule(&step, card)?;
                state.steps.push(step);
                return Ok(());
            }
            // ［］の無い印刷も同じ注記として読む
            Follow::Note(note) | Follow::RequiredNote(note) if sentence == note => {
                state.note(note, false)?;
                return match state.steps.last() {
                    Some(step) => self.only_a_rule(step, card),
                    None => Ok(()),
                };
            }
            Follow::RequiredNote(_) => {
                return Err(rule(sentence, "なければならない注記が無い"));
            }
            Follow::Note(_) | Follow::Rest | Follow::Nothing => {}
        }
        if sentence == SHUFFLE {
            return Err(rule(
                sentence,
                "山札を見ていないのに「そして山札を切る。」がある",
            ));
        }
        let (split, matched) = self.reading(state, sentence, card)?;
        let prefixes = split
            .heads
            .into_iter()
            .map(|head| head.build(sentence, &mut state.vars))
            .collect::<Result<Vec<_>, _>>()?;
        let before = |table: AfterTable| {
            let found = table.iter().find(|(key, _)| *key == matched.phrase.key);
            found.map(|(_, before)| *before)
        };
        let after_then = self.after_then.iter().find_map(|table| before(table));
        let follows = |p: &Prefix| matches!(p, Prefix::Then | Prefix::IfDone | Prefix::InCase(_));
        if after_then.is_some() && !prefixes.iter().any(follows) {
            return Err(rule(sentence, "この句は「その後、」のあとにだけ置ける"));
        }
        let after = self.after.iter().find_map(|table| before(table));
        if let Some(before) = after_then.or(after) {
            let previous = state.steps.iter().rev().find_map(|s| s.phrase.as_ref());
            if !before.is_empty() && !previous.is_some_and(|p| before.contains(&p.key)) {
                return Err(rule(sentence, "前の文と合わない句"));
            }
        }
        let needed = NEEDS_CONDITION
            .iter()
            .find(|(key, _)| *key == matched.phrase.key);
        if let Some((_, start)) = needed
            && !(sentence.starts_with(start) && matches!(prefixes.as_slice(), [Prefix::If(..)]))
        {
            return Err(rule(sentence, "条件と合わない句"));
        }
        // 「オモテなら、」は直前の文のコインだけを指す
        if !prefixes.iter().any(|p| {
            matches!(
                p,
                Prefix::Coin(_) | Prefix::SameCoin(_) | Prefix::CoinCount { .. }
            )
        }) {
            state.coin = None;
        }
        let piece = (matched.phrase.build)(&matched.bound, &mut state.vars)
            .map_err(|error| unsupported(sentence, &error))?;
        let mut follow = matched.phrase.follow;
        let piece = if let Piece::Look {
            mut effects,
            looked,
            chosen,
            needed,
        } = piece
        {
            let rest = RESTS.iter().find(|(text, _)| next == Some(*text));
            let (note, rest) = rest.ok_or_else(|| rule(sentence, "残りのカードの扱いが無い"))?;
            let rest = rest(looked, chosen, &mut state.vars)
                .map_err(|error| unsupported(sentence, &error))?;
            effects.extend(rest);
            follow = Follow::RequiredNote(note);
            let look = Effect::seq(effects);
            Piece::Effect(match needed {
                Some(needed) => Effect::when(needed, look),
                None => look,
            })
        } else {
            piece
        };
        if matched.phrase.key.contains(RECEIVER) || matched.phrase.key == MORE_PRIZES {
            // 「このワザを受けたポケモン」の句は、今の相手のバトルポケモンを対象にする
            if state.effects.iter().any(may_move_opponents_active) {
                return Err(rule(
                    sentence,
                    "ワザを受けたポケモンが、もうバトル場にいない",
                ));
            }
            state.receiver = Some(sentence.to_owned());
        }
        let mut rules = Vec::new();
        let coins = state.vars.take_coins();
        let before_damage = matches!(piece, Piece::Damage { .. });
        state.apply(sentence, &prefixes, piece, &mut rules)?;
        if let Some(var) = coins.filter(|_| before_damage) {
            state.coin = Some(Coin {
                var,
                before_damage,
                single: false,
            });
        }
        state.bench_note |= follow == Follow::Note(BENCH_NOTE);
        state.follow = follow;
        state.steps.push(Step {
            text: sentence.to_owned(),
            rules,
            phrase: Some(use_of(matched.phrase.key, &matched)),
        });
        Ok(())
    }

    /// 文のただ 1 つの読み方。2 つ以上あれば、どれかの型がほかの定義と重なっている。
    fn reading<'s>(
        self,
        state: &mut State,
        sentence: &'s str,
        card: CardContext<'_>,
    ) -> Result<(Split<'s>, Matched<Phrase>), Rejection> {
        let splits = self.splits(sentence, card)?;
        let mut readings = Vec::new();
        for split in &splits {
            if let Some(matched) = self.phrase(sentence, split.clause, card)? {
                readings.push((split.clone(), matched));
            }
        }
        if readings.len() > 1 {
            return Err(Rejection::ReadTwice {
                text: sentence.to_owned(),
                readings: readings
                    .iter()
                    .map(|(split, matched)| split.describe(sentence, matched))
                    .collect(),
            });
        }
        readings
            .pop()
            .ok_or_else(|| missing(state, sentence, splits))
    }

    /// 規則だけで読んだ文 `step` が、句の型では読めないことを確かめる。
    fn only_a_rule(self, step: &Step, card: CardContext<'_>) -> Result<(), Rejection> {
        let mut readings = vec![step.describe()];
        for split in self.splits(&step.text, card)? {
            if let Some(matched) = self.phrase(&step.text, split.clause, card)? {
                readings.push(split.describe(&step.text, &matched));
            }
        }
        if readings.len() == 1 {
            return Ok(());
        }
        Err(Rejection::ReadTwice {
            text: step.text.clone(),
            readings,
        })
    }

    /// 文の始めのつなぎの規則と残りの句への、すべての分け方。規則を 1 つも読まない分け方から始める。
    fn splits<'s>(
        self,
        sentence: &'s str,
        card: CardContext<'_>,
    ) -> Result<Vec<Split<'s>>, Rejection> {
        let mut splits = vec![Split {
            heads: Vec::new(),
            clause: sentence,
            next: 0,
        }];
        let mut read = 0;
        while let Some(split) = splits.get(read).cloned() {
            read += 1;
            for (order, (word, prefix)) in (0..).zip(WORDS) {
                if order >= split.next
                    && let Some(tail) = split.clause.strip_prefix(word)
                {
                    splits.push(split.then(Head::Word(prefix), tail, order + 1));
                }
            }
            if split.next < AFTER_CONDITION {
                for (word, prefix) in COINS {
                    if let Some(tail) = split.clause.strip_prefix(word) {
                        splits.push(split.then(Head::Word(prefix), tail, AFTER_CONDITION));
                    }
                }
                let counted = all_coins(split.clause).or_else(|| coin_count(split.clause));
                if let Some((prefix, tail)) = counted {
                    splits.push(split.then(Head::Word(prefix), tail, AFTER_CONDITION));
                }
                for (at, word) in split.clause.match_indices(IF) {
                    let (head, tail) = split.clause.split_at(at);
                    if let Some(matched) = self.find_condition(sentence, head, card)? {
                        let tail = tail.strip_prefix(word).unwrap_or(tail);
                        splits.push(split.then(Head::If(matched), tail, AFTER_CONDITION));
                    }
                }
            }
            if split.next < AFTER_LEAD {
                let ends = LEAD_ENDS
                    .iter()
                    .flat_map(|end| split.clause.match_indices(end));
                for (at, word) in ends {
                    let (head, tail) = split.clause.split_at(at.saturating_add(word.len()));
                    if let Some(matched) = find(self.leads, sentence, head, card)? {
                        splits.push(split.then(Head::Lead(matched), tail, AFTER_LEAD));
                    }
                }
            }
            if split.next == AFTER_CONDITION
                && let Some((n, tail)) = split.clause.split_once(ALSO_BONUS)
                && let Ok(n) = n.parse()
            {
                splits.push(split.then(Head::Word(Prefix::AlsoBonus(n)), tail, AFTER_LEAD));
            }
        }
        Ok(splits)
    }

    /// 「〜なら、」の「〜」に当てはまる、ただ 1 つの条件の句の型。
    fn find_condition(
        self,
        sentence: &str,
        head: &str,
        card: CardContext<'_>,
    ) -> Result<Option<Matched<Condition>>, Rejection> {
        let plain = find(self.conditions, sentence, head, card)?;
        let named = match self.named_conditions {
            Some(named) => named.find(sentence, head, card)?,
            None => None,
        };
        match (plain, named) {
            (Some(plain), Some(named)) => Err(Rejection::Ambiguous {
                text: sentence.to_owned(),
                keys: vec![plain.phrase.key, named.phrase.key],
            }),
            (found, None) | (None, found) => Ok(found),
        }
    }

    /// 「〜なら、」の「〜」に当てはまる条件。
    pub(crate) fn condition(
        self,
        sentence: &str,
        head: &str,
        card: CardContext<'_>,
    ) -> Result<Option<(Cond, PhraseUse)>, Rejection> {
        let Some(matched) = self.find_condition(sentence, head, card)? else {
            return Ok(None);
        };
        let cond = (matched.phrase.build)(&matched.bound)
            .map_err(|error| unsupported(sentence, &error))?;
        Ok(Some((cond, use_of(matched.phrase.key, &matched))))
    }

    /// 規則を除いた句に当てはまる句の型。
    fn phrase(
        self,
        sentence: &str,
        clause: &str,
        card: CardContext<'_>,
    ) -> Result<Option<Matched<Phrase>>, Rejection> {
        let mut found = Vec::new();
        for phrases in self.phrases {
            found.extend(find(phrases, sentence, clause, card)?);
        }
        if let Some(named) = self.named {
            found.extend(named.find(sentence, clause, card)?);
        }
        match found.len() {
            0 | 1 => Ok(found.pop()),
            _ => Err(Rejection::Ambiguous {
                text: sentence.to_owned(),
                keys: found.iter().map(|matched| matched.phrase.key).collect(),
            }),
        }
    }
}

/// 条件の終わり。
const IF: &str = "なら、";

/// 効果文に書かれる順の、文の始めの言葉。
const WORDS: [(&str, Prefix); 6] = [
    ("その後、", Prefix::Then),
    ("その場合、", Prefix::IfDone),
    ("入れ替えた場合、", Prefix::InCase("入れ替えた場合、")),
    (
        "トラッシュした場合、",
        Prefix::InCase("トラッシュした場合、"),
    ),
    ("のぞむなら、", Prefix::Wish),
    ("ダメージを与える前に、", Prefix::BeforeDamage),
];

/// 1 回投げるコインの面を条件にする言葉。[`WORDS`] のあとに、「〜なら、」と合わせて 1 つだけ書かれる。
const COINS: [(&str, Prefix); 4] = [
    ("コインを1回投げオモテなら、", Prefix::Coin(Face::Heads)),
    ("コインを1回投げウラなら、", Prefix::Coin(Face::Tails)),
    ("オモテなら、", Prefix::SameCoin(Face::Heads)),
    ("ウラなら、", Prefix::SameCoin(Face::Tails)),
];

/// 条件を読んだあとの [`Split::next`]。「〜し、」だけが続く。
const AFTER_CONDITION: usize = WORDS.len() + 1;
/// 「〜し、」を読んだあとの [`Split::next`]。
const AFTER_LEAD: usize = AFTER_CONDITION + 1;

/// 文の始めのつなぎの規則と、残りの句への分け方。
#[derive(Debug, Clone)]
struct Split<'s> {
    heads: Vec<Head>,
    clause: &'s str,
    /// 次に読める規則の順番。
    next: usize,
}

impl<'s> Split<'s> {
    /// さらに `head` を読んだ分け方。
    fn then(&self, head: Head, clause: &'s str, next: usize) -> Self {
        let mut heads = self.heads.clone();
        heads.push(head);
        Self {
            heads,
            clause,
            next,
        }
    }

    fn describe(&self, sentence: &str, matched: &Matched<Phrase>) -> String {
        let step = Step {
            text: sentence.to_owned(),
            rules: self.heads.iter().map(Head::rule).collect(),
            phrase: Some(use_of(matched.phrase.key, matched)),
        };
        step.describe()
    }
}

/// 照合しただけで、まだ部品を作っていないつなぎの規則。
#[derive(Debug, Clone)]
enum Head {
    /// 値を作らなくてよい規則。
    Word(Prefix),
    If(Matched<Condition>),
    Lead(Matched<Lead>),
}

impl Head {
    fn rule(&self) -> Rule {
        match self {
            Head::Word(prefix) => prefix.rule(),
            Head::If(matched) => Rule::If(use_of(matched.phrase.key, matched)),
            Head::Lead(matched) => Rule::Lead(use_of(matched.phrase.key, matched)),
        }
    }

    fn build(self, sentence: &str, vars: &mut Vars) -> Result<Prefix, Rejection> {
        let fail = |error| unsupported(sentence, &error);
        match self {
            Head::Word(prefix) => Ok(prefix),
            Head::If(matched) => {
                let cond = (matched.phrase.build)(&matched.bound).map_err(fail)?;
                Ok(Prefix::If(cond, use_of(matched.phrase.key, &matched)))
            }
            Head::Lead(matched) => {
                let effect = (matched.phrase.build)(&matched.bound, vars).map_err(fail)?;
                Ok(Prefix::Lead(effect, use_of(matched.phrase.key, &matched)))
            }
        }
    }
}

/// どの分け方でも読めない文の、足りない型。規則を最も多く読めた分け方で決める。
fn missing(state: &mut State, sentence: &str, splits: Vec<Split<'_>>) -> Rejection {
    let Some(longest) = splits.into_iter().min_by_key(|split| split.clause.len()) else {
        return Rejection::NoPhrase(sentence.to_owned());
    };
    for head in longest.heads {
        if let Err(rejection) = head.build(sentence, &mut state.vars) {
            return rejection;
        }
    }
    let condition = longest.clause.split_once(IF);
    match condition.filter(|_| longest.next < AFTER_CONDITION) {
        Some((head, _)) => Rejection::NoPhrase(format!("{head}{IF}")),
        None => Rejection::NoPhrase(longest.clause.to_owned()),
    }
}

/// `clause` に当てはまる型。`{card_name}` の名前はカードの文脈で直す。`sentence` は `clause` を含む文。
pub(crate) fn find<T: Keyed>(
    table: &Matcher<T>,
    sentence: &str,
    clause: &str,
    card: CardContext<'_>,
) -> Result<Option<Matched<T>>, Rejection> {
    let found = table.find(clause).map_err(|keys| Rejection::Ambiguous {
        text: sentence.to_owned(),
        keys,
    })?;
    Ok(found.map(|mut matched| {
        matched
            .bound
            .params
            .locate(card.card_of, card.attacks.iter().map(String::as_str));
        matched
    }))
}

/// 前の文で投げたコインの数の条件（「1回でもオモテなら、」「オモテが{n}回以上なら、」など）と、残りの句。
fn coin_count(text: &str) -> Option<(Prefix, &str)> {
    let fixed = [
        ("1回でもオモテなら、", Cmp::Ge, 1),
        ("すべてウラなら、", Cmp::Eq, 0),
        (FIRST_TAILS, Cmp::Eq, 0),
    ];
    let fixed = fixed.into_iter().find_map(|(word, cmp, heads)| {
        Some((word.to_owned(), cmp, heads, text.strip_prefix(word)?))
    });
    let (word, cmp, heads, tail) = fixed.or_else(|| {
        let (count, tail) = text.strip_prefix("オモテが")?.split_once("回以上なら、")?;
        let heads = count.parse().ok().filter(|&n| n > 0)?;
        Some((format!("オモテが{heads}回以上なら、"), Cmp::Ge, heads, tail))
    })?;
    Some((Prefix::CoinCount { word, cmp, heads }, tail))
}

/// 「コインを{n}回投げ、すべてオモテなら、」「〜すべてウラなら、」と、残りの句。
fn all_coins(text: &str) -> Option<(Prefix, &str)> {
    let (count, rest) = text
        .strip_prefix("コインを")?
        .split_once("回投げ、すべて")?;
    let count: u16 = count.parse().ok().filter(|&n| n > 0)?;
    [Face::Heads, Face::Tails].into_iter().find_map(|face| {
        let word = match face {
            Face::Heads => "オモテなら、",
            Face::Tails => "ウラなら、",
        };
        Some((Prefix::AllCoins(count, face), rest.strip_prefix(word)?))
    })
}

pub(crate) fn use_of<T>(key: &'static str, matched: &Matched<T>) -> PhraseUse {
    let mut values = matched.bound.params.to_texts();
    values.extend(matched.labels.iter().cloned());
    let card_names = (0..)
        .map_while(|i| matched.bound.params.card_name(i).ok())
        .map(str::to_owned)
        .collect();
    PhraseUse {
        scope: Scope::Clause,
        key,
        values,
        card_names,
    }
}

pub(crate) fn rule(text: &str, reason: &'static str) -> Rejection {
    Rejection::Rule {
        text: text.to_owned(),
        reason,
    }
}

pub(crate) fn unsupported(text: &str, error: &BuildError) -> Rejection {
    Rejection::Unsupported {
        text: text.to_owned(),
        reason: error.to_string(),
    }
}

/// 文の始めのつなぎの規則。
#[derive(Debug, Clone)]
enum Prefix {
    Then,
    IfDone,
    Wish,
    BeforeDamage,
    Coin(Face),
    SameCoin(Face),
    AllCoins(u16, Face),
    /// オモテの数が、`heads` と `cmp` の関係にあるとき。
    CoinCount {
        word: String,
        cmp: Cmp,
        heads: u16,
    },
    AlsoBonus(u16),
    InCase(&'static str),
    Lead(Effect, PhraseUse),
    If(Cond, PhraseUse),
}

impl Prefix {
    fn rule(&self) -> Rule {
        match self {
            Prefix::Then => Rule::Then,
            Prefix::IfDone => Rule::IfDone,
            Prefix::Wish => Rule::Wish,
            Prefix::BeforeDamage => Rule::BeforeDamage,
            Prefix::Coin(face) => Rule::Coin(*face),
            Prefix::SameCoin(face) => Rule::SameCoin(*face),
            Prefix::AllCoins(count, face) => Rule::AllCoins(*count, *face),
            Prefix::CoinCount { word, .. } => Rule::CoinCount(word.clone()),
            Prefix::AlsoBonus(n) => Rule::AlsoBonus(*n),
            Prefix::InCase(word) => Rule::InCase(word),
            Prefix::Lead(_, phrase) => Rule::Lead(phrase.clone()),
            Prefix::If(_, phrase) => Rule::If(phrase.clone()),
        }
    }
}

/// 投げたコイン。
#[derive(Debug, Clone, Copy)]
struct Coin {
    var: Var,
    /// 段階 3（ダメージを与える前）で投げたか。段階 5 で投げたコインは、ダメージに使えない。
    before_damage: bool,
    /// 1 回だけ投げたか。「オモテなら、」は 1 回のコインだけ、「1回でもオモテなら、」などはほかのコインだけを指す。
    single: bool,
}

/// 「その場合、」が指す、前の文の条件。
#[derive(Debug, Clone)]
struct Done {
    cond: Cond,
    /// 条件を満たせば 1、満たさなければ 0 になる式。
    amount: Expr,
}

/// 組み立ての途中の状態。
#[derive(Debug)]
pub(crate) struct State {
    /// ワザの効果文か。ほかでは、ダメージや「このワザは失敗」の句を使えない。
    attack: bool,
    /// 段階 3 の効果とダメージの部品。
    parts: AttackText,
    /// 段階 5 の効果。文の順。
    effects: Vec<Effect>,
    /// 最後の効果に「その後、」をつなげられるか。
    then_ok: bool,
    /// 最後の効果が「のぞむなら、」で、「その場合、」をつなげられるか。
    wished: bool,
    /// 前の文が条件つきの「{n}ダメージ追加」なら、その条件。
    done: Option<Done>,
    /// スタジアムの「〜してよい」で始まる効果か。使うことが、「その場合、」の指す「のぞむ」になる。
    may_do: bool,
    /// ベンチへのダメージの注記を、あとの文のうしろに置けるか。
    bench_note: bool,
    coin: Option<Coin>,
    /// 「このワザを受けたポケモン」の句がある文。
    receiver: Option<String>,
    vars: Vars,
    follow: Follow,
    pub(crate) steps: Vec<Step>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            attack: true,
            parts: AttackText::default(),
            effects: Vec::new(),
            then_ok: false,
            wished: false,
            done: None,
            may_do: false,
            bench_note: false,
            coin: None,
            receiver: None,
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

impl Conditioned {
    /// 条件を決める `first`（コインを投げる）を先に行う。
    fn after(self, first: Effect) -> Self {
        match self {
            Conditioned::Effect(e) => Conditioned::Effect(Effect::seq([first, e])),
            Conditioned::Parts(parts) => Conditioned::Parts(before_damage(first).and(parts)),
        }
    }
}

impl State {
    /// 特性かトレーナーズの効果文を読み始める状態。
    pub(crate) fn of_usage() -> Self {
        Self {
            attack: false,
            ..Self::default()
        }
    }

    /// スタジアムの「〜してよい」で始まる効果文を読み始める状態。
    pub(crate) fn of_stadium() -> Self {
        Self {
            may_do: true,
            ..Self::of_usage()
        }
    }

    fn note(&mut self, note: &str, bracketed: bool) -> Result<(), Rejection> {
        let shown = if bracketed {
            format!("［{note}］")
        } else {
            note.to_owned()
        };
        match self.follow {
            Follow::Note(expected) | Follow::RequiredNote(expected) if expected == note => {}
            Follow::Note(_) | Follow::Nothing
                if bracketed && self.bench_note && note == BENCH_NOTE => {}
            Follow::Note(_)
            | Follow::RequiredNote(_)
            | Follow::Nothing
            | Follow::Rest
            | Follow::ShuffleThenNote(_)
            | Follow::Shuffle => {
                return Err(rule(&shown, "前の句に付けられない注記"));
            }
        }
        // ベンチへのダメージの注記（BENCH_NOTE）は、ベンチのポケモンへのダメージの決まりを言い直した
        // だけ（上級ガイド p.22）で、部品はもともと弱点・抵抗力をバトルポケモンにだけ計算する。
        self.follow = Follow::Nothing;
        self.bench_note = false;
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
        if !self.attack
            && !matches!(
                piece,
                Piece::Effect(_)
                    | Piece::Flip
                    | Piece::ConditionCounters(..)
                    | Piece::DrawInstead(_)
                    | Piece::DrawUpToInstead(_)
            )
        {
            return Err(rule(text, "ワザだけの句"));
        }
        if let Some(drawn) = piece.drawn_instead() {
            let [Prefix::If(cond, phrase)] = prefixes else {
                return Err(rule(text, "引く枚数を変える句に、条件が無い"));
            };
            rules.push(Rule::If(phrase.clone()));
            return self.draw_instead(text, cond.clone(), drawn);
        }
        if let Some(at) = prefixes
            .iter()
            .position(|p| matches!(p, Prefix::AlsoBonus(_)))
            && let (outer, [Prefix::AlsoBonus(n)]) = prefixes.split_at(at)
        {
            return self.bonus_and(text, outer, *n, piece, rules);
        }
        let wished = std::mem::take(&mut self.wished);
        let done = std::mem::take(&mut self.done);
        if let ([Prefix::Wish, Prefix::Lead(lead, _)], Piece::Bonus(bonus)) = (prefixes, &piece) {
            rules.extend(prefixes.iter().map(Prefix::rule));
            // のぞめば、エネルギーが足りなくても追加する（公式 Q&A のメタグロス「メタリックハンマー」、
            // メガゲッコウガex「ニンジャスピナー」）。
            return self.wished_bonus(text, None, lead.clone(), bonus.clone());
        }
        if let ([Prefix::Wish], Piece::Bonus(bonus)) = (prefixes, &piece) {
            rules.push(Rule::Wish);
            let done = self.wish_before_damage(text, None)?;
            let bonus = bonus_damage(multiplied(done.amount.clone(), bonus.clone()));
            self.parts = std::mem::take(&mut self.parts).and(bonus);
            self.done = Some(done);
            return Ok(());
        }
        if let [prefix @ Prefix::InCase(word)] = prefixes
            && !wished
        {
            // 前の文がすることを、必ず行う効果なら「その後、」と同じ。
            let verb = word.strip_suffix("た場合、").unwrap_or(word);
            let before = self.steps.last().is_some_and(|step| {
                let phrase = step.phrase.as_ref();
                phrase.is_some_and(|phrase| phrase.key.contains(verb))
            });
            let Piece::Effect(e) = piece else {
                return Err(rule(text, "「〜した場合、」のあとは効果だけ"));
            };
            if !before {
                return Err(rule(text, "「〜した場合、」が前の文と合わない"));
            }
            rules.push(prefix.rule());
            self.then(text, e)?;
            self.then_ok = false;
            return Ok(());
        }
        let if_done = prefixes
            .iter()
            .any(|p| matches!(p, Prefix::IfDone | Prefix::InCase(_)));
        if let ([prefix], true, Piece::Bonus(bonus)) = (prefixes, wished && if_done, &piece) {
            rules.push(prefix.rule());
            let Some(Effect::Optional { effect, .. }) = self.effects.pop() else {
                return Err(rule(text, "「その場合」の前に「のぞむなら」の効果が無い"));
            };
            let possible =
                possible(&effect).ok_or_else(|| rule(text, "行えるかを先に確かめられない効果"))?;
            return self.wished_bonus(text, Some(possible), *effect, bonus.clone());
        }
        if let ([prefix], true, Piece::Hit(hit), Some(Effect::Optional { effect, .. })) =
            (prefixes, wished && if_done, &piece, self.effects.last())
            && !hit.without_printed
        {
            let effect = effect.clone();
            let damage = self.hit_as_effect(hit.clone());
            if let Some(whole) = hit_before_moving(&effect, true, &damage) {
                rules.push(prefix.rule());
                self.effects.pop();
                self.effects.push(wish(whole));
                self.then_ok = false;
                return Ok(());
            }
        }
        if let ([prefix], true, Some(done)) = (prefixes, if_done, done) {
            rules.push(prefix.rule());
            return match piece {
                Piece::Effect(e) => {
                    self.effects.push(Effect::when(done.cond, e));
                    self.then_ok = false;
                    Ok(())
                }
                Piece::Hit(Hit {
                    choose: None,
                    target,
                    amount,
                    without_printed: false,
                }) => {
                    let amount = multiplied(done.amount, amount);
                    self.parts =
                        std::mem::take(&mut self.parts).and(also_damage_by(target, amount));
                    self.then_ok = false;
                    Ok(())
                }
                Piece::EffectWithoutPrinted(_)
                | Piece::Damage { .. }
                | Piece::Hit(_)
                | Piece::DamageRule(_)
                | Piece::Bonus(_)
                | Piece::Fail
                | Piece::Unusable
                | Piece::Usable(_)
                | Piece::Flip
                | Piece::Look { .. }
                | Piece::DrawInstead(_)
                | Piece::DrawUpToInstead(_)
                | Piece::ConditionCounters(..) => Err(rule(text, "「その場合」のあとに置けない句")),
            };
        }
        if if_done && !wished {
            return Err(rule(text, "「その場合」の前に「のぞむなら」の効果が無い"));
        }
        let follows = prefixes.iter().any(|p| matches!(p, Prefix::Then));
        let piece = match piece {
            Piece::EffectWithoutPrinted(e) => {
                self.parts = std::mem::take(&mut self.parts).and(unprinted());
                Piece::Effect(e)
            }
            // 「その後」は、選ばずに決まるポケモンへのダメージだけ。
            Piece::Hit(hit) if if_done || (follows && hit.choose.is_none()) => {
                Piece::Effect(self.hit_as_effect(hit))
            }
            other @ (Piece::Effect(_)
            | Piece::Damage { .. }
            | Piece::Hit(_)
            | Piece::DamageRule(_)
            | Piece::Bonus(_)
            | Piece::Fail
            | Piece::Unusable
            | Piece::Usable(_)
            | Piece::Flip
            | Piece::Look { .. }
            | Piece::DrawInstead(_)
            | Piece::DrawUpToInstead(_)
            | Piece::ConditionCounters(..)) => other,
        };
        // 内側（句に近い規則）から順に当てはめる
        let mut placed = None;
        // 効果のあとに書かれていても、ワザを使う前に決まる部品か。
        let mut settled = false;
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
                Prefix::AllCoins(count, face) => {
                    let p = piece.take().ok_or_else(|| rule(text, "条件が 2 つある"))?;
                    placed = Some(self.all_coins(text, *count, *face, p)?);
                }
                Prefix::CoinCount { word, cmp, heads } => {
                    let p = piece.take().ok_or_else(|| rule(text, "条件が 2 つある"))?;
                    placed = Some(self.coin_count(text, word, *cmp, *heads, p)?);
                }
                Prefix::If(cond, phrase) => {
                    let p = piece.take().ok_or_else(|| rule(text, "条件が 2 つある"))?;
                    // 段階 5 の効果の条件に、ワザのダメージを含めるかは、ガイドにも公式 Q&A にも無い。
                    // 「このポケモンにも」などの量は、相手のバトルポケモンへのダメージのあとに求める。
                    let after_damage =
                        matches!(p, Piece::Effect(_) | Piece::Hit(Hit { choose: None, .. }));
                    // ダメージの表記が無ければ、どちらでも同じ。
                    let deals_damage = !self.parts.parts().contains(&TextPart::Unprinted);
                    if self.attack && phrase.key.contains(COUNTERS) && after_damage && deals_damage
                    {
                        return Err(rule(text, "ダメカンの条件をいつ判定するかが決まらない"));
                    }
                    // 「追加で●エネルギーが●個ついているなら」は、ワザの効果を行う前の数で決める。
                    // 効果でエネルギーが動くので、前に効果があれば、始めに数えておく。
                    let extra = phrase.key.starts_with(EXTRA);
                    let cond = &if extra && !self.effects.is_empty() {
                        self.counted_first(text, cond)?
                    } else {
                        cond.clone()
                    };
                    settled = extra
                        || matches!(p, Piece::Unusable)
                        || (matches!(p, Piece::Fail) && settled_before_attack(cond));
                    let amount = indicator(cond);
                    if matches!(p, Piece::Bonus(_))
                        && self.effects.is_empty()
                        && !phrase.key.contains(COUNTERS)
                    {
                        self.done = Some(Done {
                            cond: cond.clone(),
                            amount: amount.clone(),
                        });
                    }
                    placed = Some(self.conditioned(text, cond.clone(), amount, p)?);
                }
                Prefix::Lead(first, _) => {
                    let then = match piece.take() {
                        Some(Piece::Effect(e)) => e,
                        Some(Piece::Hit(hit)) => {
                            let damage = self.hit_as_effect(hit);
                            let whole = hit_before_moving(first, false, &damage)
                                .unwrap_or_else(|| Effect::seq([first.clone(), damage]));
                            piece = Some(Piece::Effect(whole));
                            continue;
                        }
                        Some(
                            Piece::EffectWithoutPrinted(_)
                            | Piece::Damage { .. }
                            | Piece::DamageRule(_)
                            | Piece::Bonus(_)
                            | Piece::Fail
                            | Piece::Unusable
                            | Piece::Usable(_)
                            | Piece::Flip
                            | Piece::Look { .. }
                            | Piece::DrawInstead(_)
                            | Piece::DrawUpToInstead(_)
                            | Piece::ConditionCounters(..),
                        )
                        | None => return Err(rule(text, "「〜し、」のあとに置けない句")),
                    };
                    piece = Some(Piece::Effect(Effect::seq([first.clone(), then])));
                }
                // 「〜トラッシュし、その枚数×」は、ついているエネルギーをダメージのあとにトラッシュする形に作る
                Prefix::BeforeDamage
                    if matches!(
                        piece,
                        Some(Piece::Damage {
                            first: Some(
                                Effect::ChooseCards {
                                    from: CardSource::Attached(_),
                                    ..
                                } | Effect::CollectCards {
                                    from: CardSource::Attached(_),
                                    ..
                                }
                            ),
                            ..
                        })
                    ) =>
                {
                    return Err(rule(text, "ダメージの前にエネルギーをトラッシュする文"));
                }
                // ダメージの量を決めるためにすることは、もともとダメージの前に行う
                Prefix::BeforeDamage
                    if matches!(piece, Some(Piece::Damage { first: Some(_), .. })) => {}
                // 1 枚も選ばないことが、のぞまないことになる
                Prefix::Wish
                    if matches!(
                        piece,
                        Some(Piece::Damage {
                            may_choose_none: true,
                            ..
                        })
                    ) => {}
                Prefix::Wish => {
                    let e = effect_of(
                        text,
                        &mut piece,
                        &mut placed,
                        "「のぞむなら」は効果にだけ付く",
                    )?;
                    placed = Some(Conditioned::Effect(wish(e)));
                }
                Prefix::BeforeDamage => {
                    let e =
                        effect_of(text, &mut piece, &mut placed, "段階 3 にできるのは効果だけ")?;
                    placed = Some(Conditioned::Parts(before_damage(e)));
                }
                Prefix::Then | Prefix::IfDone | Prefix::InCase(_) => then = true,
                Prefix::AlsoBonus(_) => {
                    return Err(rule(text, "「ダメージ追加し、」の前に条件が無い"));
                }
            }
        }
        for prefix in prefixes {
            rules.push(prefix.rule());
        }
        let coin = prefixes.iter().any(|p| {
            matches!(
                p,
                Prefix::Coin(_)
                    | Prefix::SameCoin(_)
                    | Prefix::AllCoins(..)
                    | Prefix::CoinCount { .. }
            )
        });
        let wish = prefixes.iter().any(|p| matches!(p, Prefix::Wish));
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
                self.wished = (wish || self.starts_stadium()) && self.then_ok;
            }
            Conditioned::Parts(parts) => {
                if then {
                    return Err(rule(text, "「その後」は効果にだけ付く"));
                }
                // 段階 3 の部品とダメージは、前に書かれた効果より先に行うことになるので組み立てない
                if !self.effects.is_empty() && !settled {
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
                self.wished = self.starts_stadium() && self.then_ok;
                return Ok(());
            }
            Piece::Hit(Hit {
                choose,
                target,
                amount,
                without_printed,
            }) => {
                if then || !self.effects.is_empty() {
                    return Err(rule(text, "効果のあとにダメージが書かれている"));
                }
                self.mark_unprinted(without_printed);
                let parts = std::mem::take(&mut self.parts);
                let parts = match choose {
                    Some(choose) => parts.and(before_damage(choose)),
                    None => parts,
                };
                self.parts = parts.and(also_damage_by(target, amount));
            }
            Piece::Damage {
                first,
                parts,
                may_choose_none: _,
            } => {
                // 効果のあとに書かれたダメージは、効果文の順に行う形（AttackOrder::Explicit）で、
                // まだ組み立てない。
                if then || !self.effects.is_empty() {
                    return Err(rule(text, "効果のあとにダメージが書かれている"));
                }
                if let Some(e) = first {
                    self.parts = std::mem::take(&mut self.parts).and(before_damage(e));
                }
                self.parts = std::mem::take(&mut self.parts).and(*parts);
            }
            Piece::DamageRule(parts) => {
                if then {
                    return Err(rule(text, "「その後」は効果にだけ付く"));
                }
                self.parts = std::mem::take(&mut self.parts).and(parts);
            }
            Piece::Usable(parts) => {
                if then {
                    return Err(rule(text, "「その後」は効果にだけ付く"));
                }
                self.parts = std::mem::take(&mut self.parts).and(parts);
            }
            Piece::Flip => {
                if then {
                    return Err(rule(text, "「その後」に続くコインは扱わない"));
                }
                let var = self
                    .vars
                    .fresh()
                    .map_err(|error| unsupported(text, &error))?;
                self.effects.push(Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(Expr::Const(1)),
                    store: var,
                });
                self.coin = Some(Coin {
                    var,
                    before_damage: false,
                    single: true,
                });
            }
            Piece::Unusable => return Err(rule(text, "「このワザは使えない」に条件が無い")),
            Piece::Bonus(_) => return Err(rule(text, "「ダメージ追加」に条件が無い")),
            Piece::Fail => return Err(rule(text, "「このワザは失敗」に条件が無い")),
            Piece::ConditionCounters(condition, count) => {
                let last = self.effects.last_mut().filter(|_| !then);
                if !last.is_some_and(|effect| set_counters(effect, condition, count)) {
                    return Err(rule(text, "前の文が、その特殊状態にする効果ではない"));
                }
            }
            Piece::EffectWithoutPrinted(_)
            | Piece::Look { .. }
            | Piece::DrawInstead(_)
            | Piece::DrawUpToInstead(_) => return Err(rule(text, "ここに置けない句")),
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
        // 見るだけでは行えた命令に数えないので、見るカードがあるかで決める（公式 Q&A のカラマネロ「サイコビジョン」）。
        let joined = if let Effect::LookAtDeckTop { player, .. }
        | Effect::LookAtDeckBottom { player, .. } = first
        {
            let zone = CardZone::Deck;
            let has_deck = at_least_one(Expr::CardsIn { player, zone });
            Effect::seq([first, Effect::when(has_deck, e)])
        } else {
            first.and_then(e)
        };
        self.effects.push(joined);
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
        let needs_before = matches!(piece, Piece::Bonus(_) | Piece::Fail | Piece::Hit(_));
        let (flip, coin) = if new {
            let var = self
                .vars
                .fresh()
                .map_err(|error| unsupported(text, &error))?;
            let flip = Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::Const(1)),
                store: var,
            };
            let coin = Coin {
                var,
                before_damage: needs_before,
                single: true,
            };
            self.coin = Some(coin);
            (Some(flip), coin)
        } else {
            let coin = self
                .coin
                .filter(|coin| coin.single)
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
        let placed = self.conditioned(text, cond, count, piece)?;
        Ok(match flip {
            None => placed,
            Some(flip) => placed.after(flip),
        })
    }

    /// 前の文でダメージを決めるために投げたコインの、オモテの数の条件。
    fn coin_count(
        &mut self,
        text: &str,
        word: &str,
        cmp: Cmp,
        heads: u16,
        piece: Piece,
    ) -> Result<Conditioned, Rejection> {
        let coin = self
            .coin
            .filter(|coin| !coin.single)
            .ok_or_else(|| rule(text, "前の文でコインを何回も投げていない"))?;
        let previous = self.steps.last().map_or("", |step| step.text.as_str());
        if (word == FIRST_TAILS) != previous.contains(UNTIL_TAILS) {
            return Err(rule(text, "前の文のコインの投げ方と合わない"));
        }
        let cond = Cond::Compare(Expr::Heads(coin.var), cmp, Expr::Const(heads));
        let amount = indicator(&cond);
        self.conditioned(text, cond, amount, piece)
    }

    /// 「〜なら、{n}ダメージ追加し、〜」。`outer` の条件が、ダメージの追加と `piece` の両方にかかる。
    fn bonus_and(
        &mut self,
        text: &str,
        outer: &[Prefix],
        n: u16,
        piece: Piece,
        rules: &mut Vec<Rule>,
    ) -> Result<(), Rejection> {
        let again = match outer {
            [Prefix::Coin(face) | Prefix::SameCoin(face)] => Prefix::SameCoin(*face),
            [condition @ Prefix::If(..)] => condition.clone(),
            _ => return Err(rule(text, "「ダメージ追加し、」の前に置けない規則")),
        };
        if !matches!(piece, Piece::Effect(_)) {
            return Err(rule(text, "「ダメージ追加し、」のあとは効果だけ"));
        }
        self.apply(text, outer, Piece::Bonus(Expr::Const(n)), rules)?;
        rules.push(Rule::AlsoBonus(n));
        self.apply(text, &[again], piece, &mut Vec::new())?;
        self.then_ok = false;
        Ok(())
    }

    /// 「のぞむなら、」を、ダメージを与える前に決める。`possible` があれば、満たすときだけ聞く。
    fn wish_before_damage(
        &mut self,
        text: &str,
        possible: Option<Cond>,
    ) -> Result<Done, Rejection> {
        if !self.effects.is_empty() {
            return Err(rule(text, "効果のあとにダメージが書かれている"));
        }
        let wished = self
            .vars
            .fresh()
            .map_err(|error| unsupported(text, &error))?;
        // のぞんだことを、このポケモンを変数に入れて残す。
        let decide = wish(Effect::CollectPokemon {
            target: Target::This,
            store: wished,
        });
        let decide = match possible {
            Some(possible) => Effect::when(possible, decide),
            None => decide,
        };
        self.parts = std::mem::take(&mut self.parts).and(before_damage(decide));
        Ok(Done {
            cond: at_least_one(Expr::Count(wished)),
            amount: Expr::Count(wished),
        })
    }

    /// のぞんだときだけ、ダメージを `bonus` 追加し、`effect` を行う。のぞむかはダメージの前に決め、`effect` は
    /// ダメージのあとに行う（公式 Q&A のトドロクツキex「カラミティストーム」：トラッシュするスタジアムの効果を
    /// ダメージ計算に含める。デンリュウex「ライトニングテール」：トラッシュするダブルターボエネルギーも同じ）。
    fn wished_bonus(
        &mut self,
        text: &str,
        possible: Option<Cond>,
        effect: Effect,
        bonus: Expr,
    ) -> Result<(), Rejection> {
        let done = self.wish_before_damage(text, possible)?;
        let bonus = bonus_damage(multiplied(done.amount, bonus));
        self.parts = std::mem::take(&mut self.parts).and(bonus);
        self.effects.push(Effect::when(done.cond, effect));
        self.then_ok = false;
        Ok(())
    }

    /// スタジアムの「〜してよい」の文か。
    fn starts_stadium(&self) -> bool {
        self.may_do && self.steps.is_empty()
    }

    /// 「コインを{n}回投げ、すべてオモテなら、」。`count` 回投げ、すべて `face` のときだけ行う。
    fn all_coins(
        &mut self,
        text: &str,
        count: u16,
        face: Face,
        piece: Piece,
    ) -> Result<Conditioned, Rejection> {
        let var = self
            .vars
            .fresh()
            .map_err(|error| unsupported(text, &error))?;
        let landed = match face {
            Face::Heads => Expr::Heads(var),
            Face::Tails => Expr::Tails(var),
        };
        let cond = Cond::Compare(landed, Cmp::Ge, Expr::Const(count));
        let amount = indicator(&cond);
        let placed = self.conditioned(text, cond, amount, piece)?;
        Ok(placed.after(Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(count)),
            store: var,
        }))
    }

    /// ダメージを与える句を、段階 5 の効果にする。「〜し、」「その場合、」のあとのダメージは、
    /// 段階 5 で与える（docs/design-effects.md 2.2、2.4）。
    fn hit_as_effect(&mut self, hit: Hit) -> Effect {
        self.mark_unprinted(hit.without_printed);
        let damage = Effect::Damage(DamageSpec::new(hit.target, hit.amount));
        match hit.choose {
            Some(choose) => Effect::seq([choose, damage]),
            None => damage,
        }
    }

    /// このポケモンと相手のバトルポケモンのほかに、ワザのダメージを受けるポケモンがいるか。
    fn hits_others(&self) -> bool {
        self.parts.parts().iter().any(|part| {
            matches!(part, TextPart::Unprinted)
                || matches!(part, TextPart::AlsoDamage(spec) if spec.target != Target::This)
        }) || self.effects.iter().any(|effect| {
            any_instruction(
                effect,
                &|e| matches!(e, Effect::Damage(spec) if spec.target != Target::This),
            )
        })
    }

    /// `text_only` なら、ダメージの表記の無いワザだけの文とする。
    fn mark_unprinted(&mut self, text_only: bool) {
        if text_only {
            self.parts = std::mem::take(&mut self.parts).and(unprinted());
        }
    }

    /// 条件 `cond` を付けた部品。`amount` は条件を満たせば 1、満たさなければ 0 になる式で、
    /// 「ダメージ追加」などの量に掛ける。
    fn conditioned(
        &mut self,
        text: &str,
        cond: Cond,
        amount: Expr,
        piece: Piece,
    ) -> Result<Conditioned, Rejection> {
        match piece {
            Piece::Effect(e) => Ok(Conditioned::Effect(Effect::when(cond, e))),
            // 「このワザは失敗」はダメージの前に決める（上級ガイド p.39）
            Piece::Fail => Ok(Conditioned::Parts(before_damage(Effect::when(
                cond,
                Effect::FailAttack,
            )))),
            Piece::Unusable => Ok(Conditioned::Parts(usable_when(not(cond)))),
            Piece::Bonus(bonus) => Ok(Conditioned::Parts(bonus_damage(multiplied(amount, bonus)))),
            Piece::Hit(Hit {
                choose,
                target,
                amount: damage,
                without_printed,
            }) => {
                self.mark_unprinted(without_printed);
                Ok(Conditioned::Parts(match (choose, target) {
                    // 選ばなければ、与える先が無い
                    (Some(choose), Target::Chosen(_)) => before_damage(Effect::when(cond, choose))
                        .and(also_damage_by(target, damage)),
                    (Some(_), _) => return Err(rule(text, "選んだポケモンに与えない句")),
                    (None, _) => also_damage_by(target, multiplied(amount, damage)),
                }))
            }
            Piece::Damage { .. }
            | Piece::DamageRule(_)
            | Piece::EffectWithoutPrinted(_)
            | Piece::Usable(_)
            | Piece::Flip
            | Piece::Look { .. }
            | Piece::DrawInstead(_)
            | Piece::DrawUpToInstead(_)
            | Piece::ConditionCounters(..) => Err(rule(text, "この句には条件を付けられない")),
        }
    }

    /// 「〜なら、引く枚数は{n}枚になる。」。前の文の最後に引く効果を、条件で分ける。引く時点の盤面で
    /// 条件を判定する。
    fn draw_instead(&mut self, text: &str, cond: Cond, drawn: Expr) -> Result<(), Rejection> {
        let error = || rule(text, "前の文が、自分の山札を引く効果ではない");
        let last = self.effects.last_mut().ok_or_else(error)?;
        let place = if let Effect::AndThen { then, .. } = last {
            then.as_mut()
        } else {
            last
        };
        let same_form = if let Effect::Draw {
            player: PlayerSpec::You,
            count,
        } = &*place
        {
            matches!(
                (count, &drawn),
                (Expr::Const(_), Expr::Const(_)) | (Expr::Sub(..), Expr::Sub(..))
            )
        } else {
            false
        };
        if !same_form {
            return Err(error());
        }
        let printed = std::mem::replace(place, Effect::Seq(Vec::new()));
        *place = Effect::If {
            cond,
            then: Box::new(Effect::Draw {
                player: PlayerSpec::You,
                count: drawn,
            }),
            otherwise: Some(Box::new(printed)),
        };
        self.then_ok = false;
        self.wished = false;
        Ok(())
    }

    /// ワザの効果を行う前に `cond` を確かめて覚え、あとの文で読む条件にする。
    fn counted_first(&mut self, text: &str, cond: &Cond) -> Result<Cond, Rejection> {
        let store = self
            .vars
            .fresh()
            .map_err(|error| unsupported(text, &error))?;
        let count = Effect::SetNumber {
            value: Expr::Holds(Box::new(cond.clone())),
            store,
        };
        self.parts = std::mem::take(&mut self.parts).and(before_damage(count));
        Ok(at_least_one(Expr::Count(store)))
    }

    /// 続く文が足りているかを確かめ、文ごとの読み方と、特性やトレーナーズの効果を返す。
    pub(crate) fn finish_usage(self) -> Result<(Vec<Step>, Effect), Rejection> {
        let assembly = self.finish()?;
        match assembly.parts.parts().as_slice() {
            [TextPart::Effects(effect)] => Ok((assembly.steps.clone(), (*effect).clone())),
            _ => Err(rule("", "効果が無い")),
        }
    }

    fn finish(self) -> Result<Assembly, Rejection> {
        match self.follow {
            Follow::Shuffle | Follow::ShuffleThenNote(_) => {
                return Err(rule("", "山札を見たあとに「そして山札を切る。」が無い"));
            }
            Follow::RequiredNote(_) | Follow::Rest => {
                return Err(rule("", "なければならない注記が無い"));
            }
            Follow::Note(_) | Follow::Nothing => {}
        }
        if let Some(sentence) = self.receiver.as_deref().filter(|_| self.hits_others()) {
            return Err(rule(
                sentence,
                "ワザを受けたポケモンが、相手のバトルポケモンとは限らない",
            ));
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
        })
    }
}

/// GX ワザの「＋」の条件の始まり。「追加でエネルギーが{n}個ついているなら、」など。
const EXTRA: &str = "追加で";

/// ワザの途中では変わらず、使う前に決まっている条件か。
fn settled_before_attack(cond: &Cond) -> bool {
    match cond {
        Cond::And(conds) | Cond::Or(conds) => conds.iter().all(settled_before_attack),
        Cond::Not(cond) => settled_before_attack(cond),
        Cond::KnockedOutLastTurn(_)
        | Cond::KnockedOutLastTurnWhere { .. }
        | Cond::FirstTurnOf(_)
        | Cond::SecondPlayersFirstTurn
        | Cond::PlayedThisTurn(..)
        | Cond::AttackedLastTurn { .. }
        | Cond::UsedAbilityNamed(..)
        | Cond::VstarPowerUsed(_)
        | Cond::GxAttackUsed(_)
        | Cond::UnderEffectThisTurn { .. }
        | Cond::GxAttackedLastTurn(_)
        | Cond::Evolved(Target::This)
        | Cond::EvolvedFrom(Target::This, _)
        | Cond::ToolAttachedFromHand(Target::This) => true,
        Cond::Compare(..)
        | Cond::KnockedOutByThisAttack(_)
        | Cond::Evolved(_)
        | Cond::EvolvedFrom(..)
        | Cond::HasPreEvolution(_)
        | Cond::SameNameMayRemain(_)
        | Cond::ToolAttachedFromHand(_)
        | Cond::MovedFromBench(_)
        | Cond::MovedFromBenchLastTurn(_)
        | Cond::RetreatedLastTurn(_)
        | Cond::DamagedInActive(_)
        | Cond::AttackCoinTails(_)
        | Cond::Healed(_)
        | Cond::InCondition(..)
        | Cond::EnergiesOverCost(_)
        | Cond::EnergiesOverCostOfEach(_)
        | Cond::HasEnergyFor(_)
        | Cond::Resists(..)
        | Cond::WeakToTypeOf(..)
        | Cond::HandsShareName
        | Cond::OpponentIsAffected
        | Cond::Matches(..)
        | Cond::IsActive(_) => false,
    }
}

/// 相手のバトルポケモンを、ほかのポケモンに替えるかもしれない効果か。
fn may_move_opponents_active(effect: &Effect) -> bool {
    any_instruction(effect, &|e| {
        matches!(
            e,
            Effect::Switch {
                player: PlayerSpec::Opponent,
                ..
            } | Effect::Custom(_)
        ) || matches!(e, Effect::CollectPokemon { target, .. } if *target != Target::This)
    })
}

/// リトライバッジは「結果をすべてなくし、はじめから投げなおす」が、投げなおすのは直前の命令 1 つだけなので、
/// コインを投げる命令が 2 つ以上あるワザは作らない。
/// ワザを写して使う `UseAttack` は数えない。写したワザもコインを投げると、投げなおせるのは片方だけになる。
const TWO_COIN_INSTRUCTIONS: &str = "コインを投げる命令が 2 つ以上あると、すべてを投げなおせない";

/// `effect` を 1 回行う間に、コインを投げる命令を行いうる数。くり返しの中のものは 2 回と数える。
fn coin_instructions(effect: &Effect) -> usize {
    let is_flip =
        |e: &Effect| matches!(e, Effect::FlipCoins { .. } | Effect::FlipCoinForEach { .. });
    if let Effect::Seq(effects) = effect {
        return effects.iter().map(coin_instructions).sum();
    }
    if let Effect::AndThen { first, then } = effect {
        return coin_instructions(first).saturating_add(coin_instructions(then));
    }
    if let Effect::ChooseOne { options, .. } = effect {
        return options.iter().map(coin_instructions).max().unwrap_or(0);
    }
    if let Effect::If {
        then, otherwise, ..
    } = effect
    {
        let otherwise = otherwise.as_deref().map_or(0, coin_instructions);
        return coin_instructions(then).max(otherwise);
    }
    if let Effect::Optional { effect, .. } = effect {
        return coin_instructions(effect);
    }
    if let Effect::Repeat { body, .. } | Effect::ForEachPokemon { body, .. } = effect {
        return coin_instructions(body).saturating_mul(2);
    }
    usize::from(any_instruction(effect, &is_flip))
}

/// 効果の木の中の命令のどれかが `pred` を満たすか。
pub(crate) fn any_instruction(effect: &Effect, pred: &dyn Fn(&Effect) -> bool) -> bool {
    let any = |effects: &[Effect]| effects.iter().any(|e| any_instruction(e, pred));
    match effect {
        Effect::Seq(effects)
        | Effect::ChooseOne {
            options: effects, ..
        } => any(effects),
        Effect::If {
            then, otherwise, ..
        } => {
            any_instruction(then, pred)
                || otherwise
                    .as_deref()
                    .is_some_and(|effect| any_instruction(effect, pred))
        }
        Effect::AndThen { first, then } => {
            any_instruction(first, pred) || any_instruction(then, pred)
        }
        Effect::Optional { effect: body, .. }
        | Effect::Repeat { body, .. }
        | Effect::ForEachPokemon { body, .. } => any_instruction(body, pred),
        Effect::Switch { .. }
        | Effect::CollectPokemon { .. }
        | Effect::CollectPokemonMatching { .. }
        | Effect::ChooseAttack { .. }
        | Effect::UseAttack(_)
        | Effect::UseRecordedAttack { .. }
        | Effect::UseTrainerEffect(_)
        | Effect::LetOpponentUse(_)
        | Effect::ReplaceCard { .. }
        | Effect::Cover { .. }
        | Effect::PutInPlaceOf { .. }
        | Effect::Custom(_)
        | Effect::FlipCoins { .. }
        | Effect::FlipCoinForEach { .. }
        | Effect::LookAtDeckTop { .. }
        | Effect::LookAtDeckBottom { .. }
        | Effect::ChooseCards { .. }
        | Effect::CollectCards { .. }
        | Effect::OrderForCoins { .. }
        | Effect::ChoosePokemon { .. }
        | Effect::ChooseReceiver { .. }
        | Effect::MoveCards { .. }
        | Effect::MoveCardsRevealed { .. }
        | Effect::Reveal { .. }
        | Effect::TellName { .. }
        | Effect::AnswerHp { .. }
        | Effect::AnswerType { .. }
        | Effect::PlayRockPaperScissors { .. }
        | Effect::Draw { .. }
        | Effect::DrawFromBottom { .. }
        | Effect::DiscardDeckTop { .. }
        | Effect::LoseDeckTop { .. }
        | Effect::ShuffleDeck { .. }
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::ShuffleToDeckBottom { .. }
        | Effect::Clear(_)
        | Effect::Exclude { .. }
        | Effect::KeepMovable { .. }
        | Effect::PickUnseen { .. }
        | Effect::PlaceDamageCounters { .. }
        | Effect::RemoveDamageCounters { .. }
        | Effect::KnockOut { .. }
        | Effect::Heal { .. }
        | Effect::Damage(_)
        | Effect::FailAttack
        | Effect::EndTurn
        | Effect::ExtraTurn
        | Effect::AttachEnergy { .. }
        | Effect::AttachEnergyToEach { .. }
        | Effect::Listen { .. }
        | Effect::ListenForYou { .. }
        | Effect::ApplyContinuous { .. }
        | Effect::GrantAbility { .. }
        | Effect::ApplyContinuousToPlayer { .. }
        | Effect::EndAttackEffects { .. }
        | Effect::ApplyCondition { .. }
        | Effect::RecoverConditions { .. }
        | Effect::RecoverCondition { .. }
        | Effect::AttachTool { .. }
        | Effect::AttachThisCard { .. }
        | Effect::SetNumber { .. }
        | Effect::WinGame { .. }
        | Effect::Evolve { .. }
        | Effect::Devolve { .. }
        | Effect::ReturnToHand { .. }
        | Effect::LosePokemon { .. }
        | Effect::PutInActive { .. }
        | Effect::DiscardPokemon { .. }
        | Effect::ChangePrizes { .. }
        | Effect::ChooseNextActive { .. }
        | Effect::ReplacePrizes { .. }
        | Effect::ChooseFaceDownPrize { .. }
        | Effect::ChoosePrizes { .. }
        | Effect::CollectPrizes { .. }
        | Effect::PutDeckTopInPrizes { .. }
        | Effect::PutDeckTopOnBottom { .. }
        | Effect::PutInPrizes { .. }
        | Effect::LookAtPrizes { .. }
        | Effect::ShufflePrizes { .. }
        | Effect::ShowPrize { .. }
        | Effect::SwapPrize { .. }
        | Effect::SwapPrizeWithDeckTop { .. }
        | Effect::PutStadiumInPlay { .. }
        | Effect::MorePoisonCounters { .. }
        | Effect::ForbidAttack { .. }
        | Effect::TakePrizes { .. } => pred(effect),
    }
}

/// 最後の命令が特殊状態 `wanted` にする効果なら、のせるダメカンの数を `count` 個にして `true`。条件があれば、満たした
/// ときの命令を見る。
fn set_counters(effect: &mut Effect, wanted: SpecialCondition, count: u8) -> bool {
    if let Effect::ApplyCondition {
        condition,
        counters: counters @ None,
        ..
    } = effect
        && *condition == wanted
    {
        *counters = Some(count);
        true
    } else if let Effect::Seq(effects) = effect {
        let last = effects.last_mut();
        last.is_some_and(|effect| set_counters(effect, wanted, count))
    } else if let Effect::If {
        then,
        otherwise: None,
        ..
    } = effect
    {
        set_counters(then, wanted, count)
    } else {
        false
    }
}

/// `effect` を行えるか。始めにカードを選ぶか集める効果だけ、使えるカードがあるかで決める。「3個選び」で 3 個に
/// 足りなくても行え、「その場合、」の効果も行う（公式 Q&A のオーガポン いどのめんex「げきりゅうポンプ」）。
fn possible(effect: &Effect) -> Option<Cond> {
    let Effect::Seq(effects) = effect else {
        return None;
    };
    let (Effect::ChooseCards { from, filter, .. } | Effect::CollectCards { from, filter, .. }) =
        effects.first()?
    else {
        return None;
    };
    Some(at_least_one(Expr::CardsMatching {
        from: *from,
        filter: filter.clone(),
    }))
}

/// ついているエネルギーを選んで動かす `first` と、続くダメージ `damage` を、選ぶ、ダメージ、動かすの順に
/// 並べる。ダメージは、動かす前の状態で計算するので（公式 Q&A のゲッコウガex「ぶんしんれんだ」、オーガポン
/// いどのめんex「げきりゅうポンプ」と「ダブルターボエネルギー」）。`if_done` なら、1 枚以上選んだときだけ
/// ダメージを与える。ついているエネルギーを動かす効果でなければ `None`。
fn hit_before_moving(first: &Effect, if_done: bool, damage: &Effect) -> Option<Effect> {
    let Effect::Seq(steps) = first else {
        return None;
    };
    let (choose, moves) = steps.split_first()?;
    let (Effect::ChooseCards {
        from: CardSource::Attached(_),
        store,
        ..
    }
    | Effect::CollectCards {
        from: CardSource::Attached(_),
        store,
        ..
    }) = choose
    else {
        return None;
    };
    let damage = if if_done {
        Effect::when(at_least_one(Expr::Count(*store)), damage.clone())
    } else {
        damage.clone()
    };
    let steps = [choose.clone(), damage].into_iter();
    Some(Effect::seq(steps.chain(moves.iter().cloned())))
}

/// 「のぞむなら、」
fn wish(effect: Effect) -> Effect {
    Effect::Optional {
        chooser: PlayerSpec::You,
        effect: Box::new(effect),
    }
}

fn multiplied(count: Expr, amount: Expr) -> Expr {
    Expr::Mul(Box::new(count), Box::new(amount))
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
            Some(
                Piece::EffectWithoutPrinted(_)
                | Piece::Damage { .. }
                | Piece::Hit(_)
                | Piece::DamageRule(_)
                | Piece::Bonus(_)
                | Piece::Fail
                | Piece::Unusable
                | Piece::Usable(_)
                | Piece::Flip
                | Piece::Look { .. }
                | Piece::DrawInstead(_)
                | Piece::DrawUpToInstead(_)
                | Piece::ConditionCounters(..),
            ),
        )
        | (None, None) => Err(rule(text, reason)),
    }
}

/// 同じ文を 2 通りに読める型を足すと、どちらかを黙って選ばずにエラーにすること。
#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrase::usage;

    const CONTEXT: CardContext<'static> = CardContext {
        card_of: &|_| None,
        attacks: &[],
    };

    const fn duplicate(key: &'static str) -> Phrase {
        Phrase {
            key,
            build: |_, _| Ok(Piece::Fail),
            follow: Follow::Nothing,
        }
    }

    const PHRASE: &[Phrase] = &[
        duplicate(
            "このポケモンについているエネルギーをすべてトラッシュし、相手のベンチポケモン1匹にも、{n}ダメージ。",
        ),
        duplicate("コインを1回投げオモテなら、{n}ダメージ追加。"),
        duplicate("コインを2回投げ、すべてオモテなら、{n}ダメージ追加。"),
        duplicate("相手のバトルポケモンが特殊状態なら、{n}ダメージ追加。"),
        duplicate("のぞむなら、自分の山札を{n}枚引く。"),
        duplicate("オモテなら、自分の山札を{n}枚引く。"),
        duplicate("その後、山札を{n}枚引く。"),
        duplicate("そして山札を切る。"),
        duplicate("ベンチは弱点・抵抗力を計算しない。"),
    ];

    const fn duplicate_condition(key: &'static str) -> Condition {
        Condition {
            key,
            build: |_| Ok(Cond::And(Vec::new())),
        }
    }

    const CONDITION: &[Condition] = &[
        duplicate_condition("コインを1回投げオモテ"),
        duplicate_condition("のぞむ"),
    ];

    fn with_phrases(more: &'static [Phrase]) -> Assembler {
        Assembler {
            phrases: Matcher::of_tables(&[phrase::PHRASES, usage::PHRASES, more]).unwrap(),
            ..Assembler::new().unwrap()
        }
    }

    /// `text` は足す前には読め、足したあとは 2 通りに読める。
    fn assert_read_twice(assembler: &Assembler, text: &str) {
        let plain = Assembler::new().unwrap().attack(text, CONTEXT);
        assert!(plain.is_ok(), "{text}: {plain:?}");
        let error = assembler.attack(text, CONTEXT).unwrap_err();
        assert!(
            matches!(&error, Rejection::ReadTwice { readings, .. } if readings.len() == 2),
            "{text}: {error:?}"
        );
        assert!(error.is_double_definition());
    }

    #[test]
    fn a_phrase_that_rules_can_also_read_is_an_error() {
        let assembler = with_phrases(PHRASE);
        for text in [
            "このポケモンについているエネルギーをすべてトラッシュし、相手のベンチポケモン1匹にも、90ダメージ。",
            "コインを1回投げオモテなら、30ダメージ追加。",
            "コインを2回投げ、すべてオモテなら、30ダメージ追加。",
            "相手のバトルポケモンが特殊状態なら、30ダメージ追加。",
            "のぞむなら、自分の山札を2枚引く。",
            "コインを1回投げウラなら、このワザは失敗。オモテなら、自分の山札を2枚引く。",
            "自分の手札をすべて山札にもどして切る。その後、山札を3枚引く。",
            "自分の山札からグッズを1枚選び、手札に加える。そして山札を切る。",
            "相手のポケモン1匹に、30ダメージ。ベンチは弱点・抵抗力を計算しない。",
        ] {
            assert_read_twice(&assembler, text);
        }
    }

    #[test]
    fn a_condition_that_a_rule_can_also_read_is_an_error() {
        let assembler = Assembler {
            conditions: Matcher::of_tables(&[phrase::CONDITIONS, usage::CONDITIONS, CONDITION])
                .unwrap(),
            ..Assembler::new().unwrap()
        };
        assert_read_twice(&assembler, "コインを1回投げオモテなら、30ダメージ追加。");
        assert_read_twice(&assembler, "のぞむなら、自分の山札を2枚引く。");
    }

    /// リトライバッジは直前の命令 1 つだけを投げなおすので、コインを投げる命令が 2 つ以上あるワザは作らない。
    /// どちらか 1 つだけを行うなら作れる。
    #[test]
    fn an_attack_flips_coins_by_one_instruction() {
        let flip = |store| Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(1)),
            store: Var(store),
        };
        let when = |then, otherwise| Effect::If {
            cond: Cond::heads(Var(0)),
            then: Box::new(then),
            otherwise: Some(Box::new(otherwise)),
        };
        let def = |before: Effect, effect: Effect| {
            let parts = before_damage(before).and(effects(effect));
            let steps = Vec::new();
            Assembly { steps, parts }.into_def(None)
        };
        let nothing = || Effect::seq([]);
        assert!(def(flip(0), nothing()).is_ok());
        assert!(def(nothing(), when(flip(1), flip(2))).is_ok());
        let twice = Effect::Repeat {
            times: Expr::Const(2),
            body: Box::new(flip(1)),
        };
        for (before, effect) in [
            (flip(0), flip(1)),
            (nothing(), flip(0).and_then(flip(1))),
            (nothing(), twice),
        ] {
            assert!(matches!(def(before, effect), Err(Rejection::Rule { .. })));
        }
    }

    #[test]
    fn both_readings_are_shown() {
        let error = with_phrases(PHRASE)
            .attack("のぞむなら、自分の山札を2枚引く。", CONTEXT)
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "2 つ以上の読み方がある：のぞむなら、自分の山札を2枚引く。\
             （句 のぞむなら、自分の山札を{n}枚引く。（値 2）／\
             規則 のぞむなら、 ＋ 句 自分の山札を{n}枚引く。（値 2））"
        );
    }

    #[test]
    fn a_whole_text_does_not_hide_a_sentence_read_twice() {
        const WHOLES: &[Whole<AttackText>] = &[Whole {
            key: "のぞむなら、自分の山札を{n}枚引く。",
            build: |_, _| Ok(AttackText::default()),
        }];
        const DRAW: &[Phrase] = &[duplicate("自分の山札を{n}枚引く。")];
        let text = "のぞむなら、自分の山札を2枚引く。";
        for (more, ambiguous) in [(PHRASE, false), (DRAW, true)] {
            let assembler = Assembler {
                whole_attacks: Matcher::new(WHOLES).unwrap(),
                ..with_phrases(more)
            };
            let error = assembler.attack(text, CONTEXT).unwrap_err();
            assert_eq!(
                matches!(error, Rejection::Ambiguous { .. }),
                ambiguous,
                "{error:?}"
            );
            assert_eq!(
                matches!(error, Rejection::ReadTwice { .. }),
                !ambiguous,
                "{error:?}"
            );
        }
    }

    /// 表どうしでも同じ文を 2 回書けない。
    #[test]
    fn tables_do_not_hide_each_other() {
        const DRAW: &[Phrase] = &[duplicate("自分の山札を{n}枚引く。")];
        let assembler = Assembler::new().unwrap();
        let more = Matcher::new(DRAW).unwrap();
        let words = Words {
            phrases: &[&more, &assembler.phrases],
            named: None,
            conditions: &assembler.conditions,
            named_conditions: None,
            leads: &assembler.leads,
            after_then: &[],
            after: &[],
        };
        assert!(matches!(
            words.phrase("", "自分の山札を2枚引く。", CONTEXT),
            Err(Rejection::Ambiguous { .. })
        ));
    }
}
