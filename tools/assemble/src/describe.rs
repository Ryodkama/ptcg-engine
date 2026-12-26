//! 組み立ての読み方（つなぎの規則と句の型）を、人が読む 1 行にする。生成したファイルのコメントと
//! `explain` で同じ書き方にする。

use crate::{Face, PhraseUse, Rule, Scope, Step};

/// 1 つの文の読み方。`hidden` の名前は値に出さない（登録の鍵では `{card_name}` になり、カードごとに
/// 違うため）。
pub(crate) fn describe(step: &Step, hidden: &[String]) -> String {
    let mut parts: Vec<String> = step
        .rules
        .iter()
        .map(|rule| format!("規則 {}", rule_text(rule, hidden)))
        .collect();
    if let Some(phrase) = &step.phrase {
        let scope = match phrase.scope {
            Scope::Clause => "句",
            Scope::Whole => "全体",
        };
        parts.push(format!("{scope} {}", phrase_text(phrase, hidden)));
    }
    parts.join(" ＋ ")
}

fn rule_text(rule: &Rule, hidden: &[String]) -> String {
    match rule {
        Rule::If(phrase) => format!("〜なら、：{}", phrase_text(phrase, hidden)),
        Rule::Lead(phrase) | Rule::Frame(phrase) => phrase_text(phrase, hidden),
        Rule::AllCoins(count, _) => format!("{}（値 {count}）", rule.name()),
        Rule::AlsoBonus(n) => format!("{}（値 {n}）", rule.name()),
        Rule::Then
        | Rule::IfDone
        | Rule::InCase(_)
        | Rule::CoinCount(_)
        | Rule::Wish
        | Rule::BeforeDamage
        | Rule::Coin(_)
        | Rule::SameCoin(_)
        | Rule::Shuffle
        | Rule::Note(_)
        | Rule::MayDo => rule.name(),
    }
}

fn phrase_text(phrase: &PhraseUse, hidden: &[String]) -> String {
    let values: Vec<&str> = phrase
        .values
        .iter()
        .filter(|value| !hidden.contains(value))
        .map(String::as_str)
        .collect();
    if values.is_empty() {
        phrase.key.to_owned()
    } else {
        format!("{}（値 {}）", phrase.key, values.join("、"))
    }
}

impl Rule {
    /// 規則の名前。「〜なら、」は条件の句の型ごとに分ける。
    #[must_use]
    pub fn name(&self) -> String {
        match self {
            Rule::Then => "その後、".to_owned(),
            Rule::IfDone => "その場合、".to_owned(),
            Rule::Wish => "のぞむなら、".to_owned(),
            Rule::BeforeDamage => "ダメージを与える前に、".to_owned(),
            Rule::Coin(face) => format!("コインを1回投げ{}なら、", face_name(*face)),
            Rule::SameCoin(face) => format!("（同じコインの）{}なら、", face_name(*face)),
            Rule::AllCoins(_, face) => {
                format!("コインを{{n}}回投げ、すべて{}なら、", face_name(*face))
            }
            Rule::CoinCount(word) => format!("（同じコインの）{word}"),
            Rule::AlsoBonus(_) => "{n}ダメージ追加し、".to_owned(),
            Rule::InCase(word) => (*word).to_owned(),
            Rule::Lead(phrase) | Rule::Frame(phrase) => phrase.key.to_owned(),
            Rule::If(phrase) => format!("{}なら、", phrase.key),
            Rule::Shuffle => "そして山札を切る。".to_owned(),
            Rule::MayDo => "〜してよい。".to_owned(),
            Rule::Note(note) => format!("注記 {note}"),
        }
    }
}

fn face_name(face: Face) -> &'static str {
    match face {
        Face::Heads => "オモテ",
        Face::Tails => "ウラ",
    }
}

impl Step {
    /// 文の読み方を 1 行で。
    #[must_use]
    pub fn describe(&self) -> String {
        describe(self, &[])
    }
}
