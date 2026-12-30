//! 効果文の正規化と、型（テンプレート）の照合（docs/design-cards.md 4 章）。

use std::fmt;

use ptcg_engine::{AttackIndex, CardId, EnergyType, SpecialCondition};

/// 効果文を鍵にする形。空白と改行を除くだけにする。公式の表記は統一されていて、
/// それ以上の変換は誤った一致のもとになる。
#[must_use]
pub fn normalize(text: &str) -> String {
    // カードの読み込みで何万回も呼ぶので、伸ばさずに済む大きさを初めに取る。
    let mut normalized = String::with_capacity(text.len());
    normalized.extend(text.split_whitespace());
    normalized
}

/// 型の変数の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Placeholder {
    /// `{n}`：数。ASCII の数字の並び。
    Number,
    /// `{type}`：タイプ（草、炎、水、雷、超、闘、悪、鋼、ドラゴン、フェアリー、無色）。
    Type,
    /// `{condition}`：特殊状態（マヒ、ねむり、どく、やけど、こんらん）。
    Condition,
    /// `{card_name}`：「」の中のカード名。型には `「{card_name}」` と書く。「」の中の「」は『』になる。
    CardName,
}

impl Placeholder {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "n" => Some(Placeholder::Number),
            "type" => Some(Placeholder::Type),
            "condition" => Some(Placeholder::Condition),
            "card_name" => Some(Placeholder::CardName),
            _ => None,
        }
    }
}

impl fmt::Display for Placeholder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Placeholder::Number => "{n}",
            Placeholder::Type => "{type}",
            Placeholder::Condition => "{condition}",
            Placeholder::CardName => "{card_name}",
        })
    }
}

const TYPES: [(&str, EnergyType); 11] = [
    ("草", EnergyType::Grass),
    ("炎", EnergyType::Fire),
    ("水", EnergyType::Water),
    ("雷", EnergyType::Lightning),
    ("超", EnergyType::Psychic),
    ("闘", EnergyType::Fighting),
    ("悪", EnergyType::Darkness),
    ("鋼", EnergyType::Metal),
    ("ドラゴン", EnergyType::Dragon),
    ("フェアリー", EnergyType::Fairy),
    ("無色", EnergyType::Colorless),
];

const CONDITIONS: [(&str, SpecialCondition); 5] = [
    ("ねむり", SpecialCondition::Asleep),
    ("やけど", SpecialCondition::Burned),
    ("こんらん", SpecialCondition::Confused),
    ("マヒ", SpecialCondition::Paralyzed),
    ("どく", SpecialCondition::Poisoned),
];

/// 型の変数に当てはまった値。
#[derive(Debug, Clone, PartialEq, Eq)]
enum Value {
    Number(u16),
    Type(EnergyType),
    Condition(SpecialCondition),
    CardName(String),
}

/// 型に当てはまった値。種類ごとに、文に現れた順に番号で引く。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Params {
    values: Vec<Value>,
    /// 効果文を持つカード。`{card_name}` の名前を、データベースの中のカードやワザに直すのに使う。
    card: Context,
}

/// 「ポケモンex」「ポケモンEX」「ポケモンGX」の名前の終わり。
pub const EX_SUFFIXES: [&str; 3] = ["ex", "EX", "GX"];

/// 効果文の中での書き方が、基本データのカード名と違う名前と、そのカード名。
const NAMES_IN_DATA: [(&str, &str); 1] = [(
    "ユニットエネルギー闘悪妖",
    "ユニットエネルギー闘悪フェアリー",
)];

/// 効果文に書かれた `name` のカードの、基本データでの名前。
#[must_use]
pub fn name_in_data(name: &str) -> &str {
    let known = NAMES_IN_DATA.iter().find(|(written, _)| *written == name);
    known.map_or(name, |&(_, in_data)| in_data)
}

/// 効果文を持つカードの文脈。読み込みのときに [`Params::locate`] で入れる。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Context {
    /// `{card_name}` ごとの、その名前を持つカード。決まらない名前は `None`。
    named: Vec<Option<CardId>>,
    /// `{card_name}` ごとの、その名前に [`EX_SUFFIXES`] をつけた名前のカード。無ければ `None`。
    named_ex: Vec<[Option<CardId>; 3]>,
    /// 効果文を持つカードのワザの名前。正規化して、並び順どおり。
    attacks: Vec<String>,
}

impl Params {
    /// `index` 番目の `{n}`。
    ///
    /// # Errors
    ///
    /// 型にその数の `{n}` が無いとき。
    pub fn n(&self, index: usize) -> Result<u16, ParamError> {
        self.find(Placeholder::Number, index, |v| match v {
            Value::Number(n) => Some(*n),
            Value::Type(_) | Value::Condition(_) | Value::CardName(_) => None,
        })
    }

    /// `index` 番目の `{n}` を、符号付きの量にする（「-{n}」される、など）。
    ///
    /// # Errors
    ///
    /// 型にその数の `{n}` が無いか、`i16` に収まらないとき。
    pub fn signed(&self, index: usize) -> Result<i16, ParamError> {
        let n = self.n(index)?;
        i16::try_from(n).map_err(|_| ParamError::OutOfRange(n))
    }

    /// `index` 番目の `{type}`。
    ///
    /// # Errors
    ///
    /// 型にその数の `{type}` が無いとき。
    pub fn energy_type(&self, index: usize) -> Result<EnergyType, ParamError> {
        self.find(Placeholder::Type, index, |v| match v {
            Value::Type(t) => Some(*t),
            Value::Number(_) | Value::Condition(_) | Value::CardName(_) => None,
        })
    }

    /// `index` 番目の `{condition}`。
    ///
    /// # Errors
    ///
    /// 型にその数の `{condition}` が無いとき。
    pub fn condition(&self, index: usize) -> Result<SpecialCondition, ParamError> {
        self.find(Placeholder::Condition, index, |v| match v {
            Value::Condition(c) => Some(*c),
            Value::Number(_) | Value::Type(_) | Value::CardName(_) => None,
        })
    }

    /// `index` 番目の `{card_name}`。
    ///
    /// # Errors
    ///
    /// 型にその数の `{card_name}` が無いとき。
    pub fn card_name(&self, index: usize) -> Result<&str, ParamError> {
        self.find(Placeholder::CardName, index, |v| match v {
            Value::CardName(name) => Some(name.as_str()),
            Value::Number(_) | Value::Type(_) | Value::Condition(_) => None,
        })
    }

    /// `index` 番目の `{card_name}` の名前を持つカード（ID の最も小さいもの）。名前で比べる効果に使う
    /// （[`ptcg_engine::PokemonFilter::SameName`]）。
    ///
    /// # Errors
    ///
    /// 型にその数の `{card_name}` が無いか、その名前のカードが決まらないとき。
    pub fn card(&self, index: usize) -> Result<CardId, ParamError> {
        let name = self.card_name(index)?;
        self.card
            .named
            .get(index)
            .copied()
            .flatten()
            .ok_or_else(|| ParamError::UnknownName(name.to_owned()))
    }

    /// `index` 番目の `{card_name}` の名前に「ex」をつけた名前のカード。「「●●（『ポケモンex』をふくむ）」」に使う。
    /// 「ポケモンex」が無ければ、[`Params::card`] と同じカード。
    ///
    /// # Errors
    ///
    /// [`Params::card`] と同じ。
    pub fn ex_card(&self, index: usize) -> Result<CardId, ParamError> {
        self.card_with_suffix(index, 0)
    }

    /// `index` 番目の `{card_name}` の名前に「EX」をつけた名前のカード。「「●●（EXをふくむ）」」に使う。
    /// 無ければ、[`Params::card`] と同じカード。
    ///
    /// # Errors
    ///
    /// [`Params::card`] と同じ。
    pub fn old_ex_card(&self, index: usize) -> Result<CardId, ParamError> {
        self.card_with_suffix(index, 1)
    }

    /// `index` 番目の `{card_name}` の名前に「GX」をつけた名前のカード。「「●●（GXをふくむ）」」に使う。
    /// 無ければ、[`Params::card`] と同じカード。
    ///
    /// # Errors
    ///
    /// [`Params::card`] と同じ。
    pub fn gx_card(&self, index: usize) -> Result<CardId, ParamError> {
        self.card_with_suffix(index, 2)
    }

    /// `index` 番目の `{card_name}` の名前に、[`EX_SUFFIXES`] の `suffix` 番目をつけた名前のカード。
    fn card_with_suffix(&self, index: usize, suffix: usize) -> Result<CardId, ParamError> {
        let plain = self.card(index)?;
        let named = self.card.named_ex.get(index);
        let ex = named.and_then(|named| named.get(suffix).copied().flatten());
        Ok(ex.unwrap_or(plain))
    }

    /// `index` 番目の `{card_name}` を、効果文を持つポケモンのワザの名前として読み、その並び順。
    ///
    /// # Errors
    ///
    /// 型にその数の `{card_name}` が無いか、その名前のワザが無いとき。
    pub fn attack(&self, index: usize) -> Result<AttackIndex, ParamError> {
        let name = self.card_name(index)?;
        self.card
            .attacks
            .iter()
            .position(|attack| attack == name)
            .and_then(|i| u8::try_from(i).ok())
            .map(AttackIndex)
            .ok_or_else(|| ParamError::UnknownAttack(name.to_owned()))
    }

    /// 効果文を持つカードの文脈を入れる。`card_of` は正規化した名前からその名前のカードを、
    /// `attacks` はそのカードのワザの名前を並び順に返す。
    pub fn locate<'a>(
        &mut self,
        card_of: impl Fn(&str) -> Option<CardId>,
        attacks: impl IntoIterator<Item = &'a str>,
    ) {
        let names = self.values.iter().filter_map(|value| match value {
            Value::CardName(name) => Some(name),
            Value::Number(_) | Value::Type(_) | Value::Condition(_) => None,
        });
        let (named, named_ex) = names
            .map(|name| {
                let name = name_in_data(name);
                let ex = EX_SUFFIXES.map(|suffix| card_of(&format!("{name}{suffix}")));
                (card_of(name), ex)
            })
            .unzip();
        self.card = Context {
            named,
            named_ex,
            attacks: attacks.into_iter().map(normalize).collect(),
        };
    }

    /// 当てはまった値を、効果文の表記で文に現れた順に。
    #[must_use]
    pub fn to_texts(&self) -> Vec<String> {
        self.values
            .iter()
            .map(|value| match value {
                Value::Number(n) => n.to_string(),
                Value::Type(t) => name_of(&TYPES, t),
                Value::Condition(c) => name_of(&CONDITIONS, c),
                Value::CardName(name) => name.clone(),
            })
            .collect()
    }

    fn find<'a, T>(
        &'a self,
        kind: Placeholder,
        index: usize,
        pick: impl Fn(&'a Value) -> Option<T>,
    ) -> Result<T, ParamError> {
        self.values
            .iter()
            .filter_map(pick)
            .nth(index)
            .ok_or(ParamError::Missing { kind, index })
    }
}

/// 表の値の表記。表は型の変数が取りうる値をすべて持つ。
fn name_of<T: PartialEq>(table: &[(&str, T)], value: &T) -> String {
    table
        .iter()
        .find(|(_, v)| v == value)
        .map_or_else(String::new, |(name, _)| (*name).to_owned())
}

/// 型の値を引けなかった理由。登録の書き誤りなので、読み込みのときのエラーにする。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamError {
    /// 型に無い変数を引いた。
    Missing {
        /// 変数の種類。
        kind: Placeholder,
        /// 0 から数えた番号。
        index: usize,
    },
    /// 値が大きすぎる。
    OutOfRange(u16),
    /// `{card_name}` の名前のカードがデータベースに無いか、空白だけが違う別の名前のカードがあって
    /// 決まらない。
    UnknownName(String),
    /// 登録が指す持ち主か、名前に含まれる言葉が、一覧に無い。
    UnknownGroup(&'static str),
    /// `{card_name}` の名前のワザが、効果文を持つポケモンに無い。
    UnknownAttack(String),
}

impl fmt::Display for ParamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParamError::Missing { kind, index } => {
                write!(f, "型に {index} 番目の {kind} が無い")
            }
            ParamError::OutOfRange(n) => write!(f, "値 {n} が大きすぎる"),
            ParamError::UnknownName(name) => write!(f, "「{name}」という名前のカードが決まらない"),
            ParamError::UnknownGroup(name) => write!(f, "「{name}」が一覧に無い"),
            ParamError::UnknownAttack(name) => write!(f, "「{name}」という名前のワザが無い"),
        }
    }
}

/// 効果文が「」で書く、カードの種類の言葉。カードの名前ではない。
const KIND_WORDS: [&str; 9] = [
    "ポケモンのどうぐ",
    "サポート",
    "スタジアム",
    "特殊エネルギー",
    "ポケモンVMAX",
    "ポケモンV・GX",
    "ポケモンEX",
    "ポケモンGX",
    "ポケモンGX・EX",
];

/// 「「●●（『ポケモンex』をふくむ）」」の、名前のあと。
const WITH_EX: &str = "（『ポケモンex』をふくむ）」";
/// 「「●●（EXをふくむ）」」と「「●●（GXをふくむ）」」の、名前のあと。
const WITH_OLD_EX: &str = "（EXをふくむ）」";
const WITH_GX: &str = "（GXをふくむ）」";

/// `{card_name}` の前と後の書き方。
pub const NAME_QUOTES: [(&str, &str); 5] = [
    ("「", "」"),
    ("「", WITH_EX),
    ("「", WITH_OLD_EX),
    ("「", WITH_GX),
    ("『", "』"),
];

/// 型の区切り。
#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment {
    Literal(String),
    Var(Placeholder),
}

/// 変数を含む効果文の型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    segments: Vec<Segment>,
}

/// 型の書き方の誤り。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateError {
    /// 決まった種類に無い変数。
    UnknownPlaceholder(String),
    /// `{` が閉じていないか、`}` だけがある。
    Unbalanced,
    /// 変数が並んでいて、境目が決まらない。
    AdjacentPlaceholders,
    /// `{card_name}` が「」か『』で囲まれていない。
    BareCardName,
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TemplateError::UnknownPlaceholder(name) => write!(f, "分からない変数 {{{name}}}"),
            TemplateError::Unbalanced => f.write_str("{ と } が対応していない"),
            TemplateError::AdjacentPlaceholders => f.write_str("変数が続けて並んでいる"),
            TemplateError::BareCardName => f.write_str("{card_name} が「」か『』で囲まれていない"),
        }
    }
}

impl Template {
    /// 正規化した鍵を読む。変数が無ければ `None`（完全一致の文）。
    ///
    /// # Errors
    ///
    /// 変数の書き方が誤っているとき。
    pub fn parse(key: &str) -> Result<Option<Self>, TemplateError> {
        let mut segments = Vec::new();
        let mut rest = key;
        while let Some(open) = rest.find(['{', '}']) {
            let (literal, tail) = rest.split_at(open);
            let Some(inner) = tail.strip_prefix('{') else {
                return Err(TemplateError::Unbalanced);
            };
            let Some((name, after)) = inner.split_once('}') else {
                return Err(TemplateError::Unbalanced);
            };
            if name.contains('{') {
                return Err(TemplateError::Unbalanced);
            }
            let placeholder = Placeholder::from_name(name)
                .ok_or_else(|| TemplateError::UnknownPlaceholder(name.to_owned()))?;
            // カード名は「」か『』の中だけにして、任意の文に当てはまらないようにする
            if placeholder == Placeholder::CardName
                && !(NAME_QUOTES.iter())
                    .any(|(open, close)| literal.ends_with(open) && after.starts_with(close))
            {
                return Err(TemplateError::BareCardName);
            }
            if literal.is_empty() && matches!(segments.last(), Some(Segment::Var(_))) {
                return Err(TemplateError::AdjacentPlaceholders);
            }
            if !literal.is_empty() {
                segments.push(Segment::Literal(literal.to_owned()));
            }
            segments.push(Segment::Var(placeholder));
            rest = after;
        }
        if segments.is_empty() {
            return Ok(None);
        }
        if !rest.is_empty() {
            segments.push(Segment::Literal(rest.to_owned()));
        }
        Ok(Some(Self { segments }))
    }

    /// 正規化した効果文 `text` が型に当てはまれば、変数の値。
    #[must_use]
    pub fn matches(&self, text: &str) -> Option<Params> {
        let mut values = Vec::new();
        match_segments(&self.segments, text, &mut values).then(|| Params {
            values,
            card: Context::default(),
        })
    }
}

/// 区切りを前から順に当てはめる。変数は当てはまる長さを短い順に試す。
fn match_segments(segments: &[Segment], text: &str, values: &mut Vec<Value>) -> bool {
    let Some((first, rest)) = segments.split_first() else {
        return text.is_empty();
    };
    match first {
        Segment::Literal(literal) => text
            .strip_prefix(literal.as_str())
            .is_some_and(|tail| match_segments(rest, tail, values)),
        Segment::Var(kind) => {
            for (value, len) in candidates(*kind, text) {
                let Some(tail) = text.get(len..) else {
                    continue;
                };
                values.push(value);
                if match_segments(rest, tail, values) {
                    return true;
                }
                values.pop();
            }
            false
        }
    }
}

/// `text` の先頭で変数に当てはまる値と、その長さ（バイト数）。
fn candidates(kind: Placeholder, text: &str) -> Vec<(Value, usize)> {
    match kind {
        Placeholder::Number => {
            let digits = text.bytes().take_while(u8::is_ascii_digit).count();
            (1..=digits)
                .filter_map(|len| {
                    let n = text.get(..len)?.parse().ok()?;
                    Some((Value::Number(n), len))
                })
                .collect()
        }
        Placeholder::Type => TYPES
            .iter()
            .filter(|(label, _)| text.starts_with(label))
            .map(|&(label, t)| (Value::Type(t), label.len()))
            .collect(),
        Placeholder::Condition => CONDITIONS
            .iter()
            .filter(|(label, _)| text.starts_with(label))
            .map(|&(label, c)| (Value::Condition(c), label.len()))
            .collect(),
        Placeholder::CardName => text
            .char_indices()
            .skip(1)
            .map(|(end, _)| end)
            .chain(std::iter::once(text.len()))
            // 「（『ポケモンex』をふくむ）」などは、1 つの名前ではなく 2 つの名前を指す。
            .take_while(|&end| {
                text.get(..end)
                    .is_some_and(|name| !name.contains(['「', '」', '『', '』']))
            })
            .filter(|&end| end > 0)
            .filter_map(|end| Some((text.get(..end)?, end)))
            // 「エリカのポケモン」は、カードの名前ではなく、名前のまとまりを指す。
            .filter(|(name, _)| !name.ends_with("のポケモン") && !KIND_WORDS.contains(name))
            .filter(|(name, _)| !name.ends_with("をふくむ）"))
            .map(|(name, end)| (Value::CardName(name.to_owned()), end))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn template(key: &str) -> Template {
        Template::parse(&normalize(key)).unwrap().unwrap()
    }

    #[test]
    fn normalize_removes_only_whitespace() {
        assert_eq!(
            normalize(" 自分の山札を\n2枚　引く。"),
            "自分の山札を2枚引く。"
        );
        assert_eq!(normalize("「-30」"), "「-30」");
    }

    #[test]
    fn text_without_placeholder_is_exact() {
        assert_eq!(Template::parse("自分の山札を2枚引く。"), Ok(None));
    }

    #[test]
    fn number_and_type_are_read_in_order() {
        let t = template("このポケモンについている{type}エネルギーの数×{n}ダメージ追加。");
        let p = t
            .matches("このポケモンについている炎エネルギーの数×20ダメージ追加。")
            .unwrap();
        assert_eq!(p.energy_type(0), Ok(EnergyType::Fire));
        assert_eq!(p.n(0), Ok(20));
        assert_eq!(
            p.n(1),
            Err(ParamError::Missing {
                kind: Placeholder::Number,
                index: 1
            })
        );
        assert!(
            t.matches("このポケモンについている光エネルギーの数×20ダメージ追加。")
                .is_none()
        );
        assert!(
            t.matches("このポケモンについている炎エネルギーの数×ダメージ追加。")
                .is_none()
        );
    }

    #[test]
    fn same_kind_twice_is_numbered() {
        let t = template("コインを{n}回投げ、オモテの数×{n}ダメージ。");
        let p = t
            .matches("コインを3回投げ、オモテの数×10ダメージ。")
            .unwrap();
        assert_eq!((p.n(0), p.n(1)), (Ok(3), Ok(10)));
    }

    #[test]
    fn kinds_of_cards_are_not_names() {
        let t = template("自分の山札から「{card_name}」を1枚選び、手札に加える。");
        let text = |name| format!("自分の山札から「{name}」を1枚選び、手札に加える。");
        assert!(t.matches(&text("ポケモンのどうぐ")).is_none());
        assert!(t.matches(&text("げんきのハチマキ")).is_some());
    }

    #[test]
    fn condition_and_card_name() {
        let t = template("相手のバトルポケモンを{condition}にする。");
        let p = t.matches("相手のバトルポケモンをこんらんにする。").unwrap();
        assert_eq!(p.condition(0), Ok(SpecialCondition::Confused));
        assert!(
            t.matches("相手のバトルポケモンをねむりとどくにする。")
                .is_none()
        );

        let t = template("自分の山札から「{card_name}」を1枚選び、手札に加える。");
        let p = t
            .matches(
                "自分の山札から「ポケモン いれかえ」を1枚選び、手札に加える。"
                    .replace(' ', "")
                    .as_str(),
            )
            .unwrap();
        assert_eq!(p.card_name(0), Ok("ポケモンいれかえ"));
        // 」をまたいで当てはめない
        assert!(
            t.matches("自分の山札から「A」と「B」を1枚選び、手札に加える。")
                .is_none()
        );
    }

    #[test]
    fn a_group_of_owned_pokemon_is_not_a_card_name() {
        let t = template("自分の山札から「{card_name}」を1枚選び、手札に加える。");
        let text = |name: &str| format!("自分の山札から「{name}」を1枚選び、手札に加える。");
        assert!(t.matches(&text("エリカのポケモン")).is_none());
        assert!(t.matches(&text("エリカのモンジャラ")).is_some());
    }

    #[test]
    fn card_name_is_located_as_card_or_attack() {
        let t = template("自分の場に「{card_name}」がいて、「{card_name}」が使えない。");
        let mut p = t
            .matches("自分の場に「ソルロック」がいて、「メガブレイブ」が使えない。")
            .unwrap();
        // 読み込みの前は、名前をカードやワザに直せない。
        assert_eq!(
            p.card(0),
            Err(ParamError::UnknownName("ソルロック".to_owned()))
        );
        p.locate(
            |name| (name == "ソルロック").then_some(CardId(7)),
            ["はどうづき", "メガ ブレイブ"],
        );
        assert_eq!(p.card(0), Ok(CardId(7)));
        assert_eq!(
            p.card(1),
            Err(ParamError::UnknownName("メガブレイブ".to_owned()))
        );
        assert_eq!(p.attack(1), Ok(AttackIndex(1)));
        assert_eq!(
            p.attack(0),
            Err(ParamError::UnknownAttack("ソルロック".to_owned()))
        );
        assert_eq!(
            p.attack(2),
            Err(ParamError::Missing {
                kind: Placeholder::CardName,
                index: 2
            })
        );
    }

    /// 「ポケモンex」が無ければ、もとの名前のカードと同じ。
    #[test]
    fn a_card_name_can_include_its_ex() {
        let t = template("自分の場の「{card_name}（『ポケモンex』をふくむ）」の数×{n}ダメージ。");
        let locate = |name: &str| {
            let text = format!("自分の場の「{name}（『ポケモンex』をふくむ）」の数×40ダメージ。");
            let mut p = t.matches(&text).unwrap();
            let id = |name: &str| match name {
                "ピカチュウ" => Some(CardId(1)),
                "ピカチュウex" => Some(CardId(2)),
                "ヨワシ" => Some(CardId(3)),
                _ => None,
            };
            p.locate(id, []);
            (p.card(0).ok(), p.ex_card(0).ok())
        };
        assert_eq!(locate("ピカチュウ"), (Some(CardId(1)), Some(CardId(2))));
        assert_eq!(locate("ヨワシ"), (Some(CardId(3)), Some(CardId(3))));
        assert_eq!(locate("ピチュー"), (None, None));
        let old = template("相手の場に「{card_name}（EXをふくむ）」がいる。");
        let mut p = old
            .matches("相手の場に「ゼルネアス（EXをふくむ）」がいる。")
            .unwrap();
        p.locate(
            |name| match name {
                "ゼルネアス" => Some(CardId(4)),
                "ゼルネアスEX" => Some(CardId(5)),
                "ゼルネアスGX" => Some(CardId(6)),
                _ => None,
            },
            [],
        );
        assert_eq!(p.ex_card(0), Ok(CardId(4)));
        assert_eq!(p.old_ex_card(0), Ok(CardId(5)));
        assert_eq!(p.gx_card(0), Ok(CardId(6)));
        let plain = template("相手の場に「{card_name}」がいる。");
        assert!(
            plain
                .matches("相手の場に「ゼルネアス（EXをふくむ）」がいる。")
                .is_none()
        );
        assert!(
            t.matches("自分の場の「ピカチュウ」の数×40ダメージ。")
                .is_none()
        );
    }

    /// 「」の中の名前は『』で囲む。種類の言葉は、名前として読まない。
    #[test]
    fn a_card_name_can_be_in_nested_quotes() {
        let t = template("「『{card_name}』をのぞく。」という効果の特性を持つ。");
        let read = |name: &str| {
            let text = format!("「『{name}』をのぞく。」という効果の特性を持つ。");
            let p = t.matches(&text)?;
            p.card_name(0).ok().map(str::to_owned)
        };
        assert_eq!(read("ピカチュウ").as_deref(), Some("ピカチュウ"));
        assert_eq!(read("ピカチュウ』と『ピチュー"), None);
        assert_eq!(read("ポケモンVMAX"), None);
        assert_eq!(read("ポケモンEX"), None);
        assert_eq!(read("サポート"), None);
        assert_eq!(
            Template::parse("『{card_name}」"),
            Err(TemplateError::BareCardName)
        );
    }

    #[test]
    fn signed_amount_must_fit() {
        let t = template("「-{n}」");
        assert_eq!(t.matches("「-30」").unwrap().signed(0), Ok(30));
        assert_eq!(
            t.matches("「-40000」").unwrap().signed(0),
            Err(ParamError::OutOfRange(40000))
        );
        // u16 に収まらない数は当てはまらない
        assert!(t.matches("「-70000」").is_none());
    }

    #[test]
    fn malformed_templates_are_errors() {
        assert_eq!(
            Template::parse("{x}ダメージ"),
            Err(TemplateError::UnknownPlaceholder("x".to_owned()))
        );
        assert_eq!(
            Template::parse("{nダメージ"),
            Err(TemplateError::Unbalanced)
        );
        assert_eq!(
            Template::parse("n}ダメージ"),
            Err(TemplateError::Unbalanced)
        );
        assert_eq!(Template::parse("{{n}}"), Err(TemplateError::Unbalanced));
        assert_eq!(
            Template::parse("{n}{type}"),
            Err(TemplateError::AdjacentPlaceholders)
        );
        assert_eq!(
            Template::parse("{card_name}を手札に加える。"),
            Err(TemplateError::BareCardName)
        );
    }
}
