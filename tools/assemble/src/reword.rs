//! 言い回しだけが違う古い効果文の読み替え（docs/design-cards.md 10.3）。
//!
//! そのままでは組み立てられない効果文だけを、句の型にある言い回しに直してから読む。登録の鍵は、カードに書かれた
//! 効果文のままにする。

mod black_white;
mod xy;

use crate::Step;

/// 読み替えの規則。前の言い回しと、後の言い回し。上から順に、当てはまるすべての場所を直す。
///
/// `{n}` と `{m}` は数、`{x}` は「。」を含まない、いちばん短い文字列。意味が同じ言い回しだけを書く。
const RULES: &[(&str, &str)] = &[
    // 記号と数え方
    ("｢{x}｣", "「{x}」"),
    ("[{x}。]", "［{x}。］"),
    ("ダメージは「＋{n}」", "ダメージは「+{n}」"),
    (
        "コインを{n}枚投げ、「おもて」の数×{m}のダメージ。",
        "コインを{n}回投げ、オモテの数×{m}ダメージ。",
    ),
    (
        "コインを{n}回投げオモテの数×",
        "コインを{n}回投げ、オモテの数×",
    ),
    (
        "コインを1回投げ、ウラなら失敗。",
        "コインを1回投げウラなら、このワザは失敗。",
    ),
    ("ダメージを追加。", "ダメージ追加。"),
    (
        "コインを投げて「うら」なら、自分にも{n}ダメージ。",
        "コインを1回投げウラなら、このポケモンにも{n}ダメージ。",
    ),
    (
        "自分の場にいるポケモンの数ぶんコインを投げ、「おもて」の数×{n}のダメージ。",
        "自分の場のポケモンの数ぶんコインを投げ、オモテの数×{n}ダメージ。",
    ),
    // 番と回数
    (
        "1回使えて、使ったなら、自分の番は終わる。",
        "1回使えて、使ったなら、番は終わる。",
    ),
    // 山札、手札、トラッシュ
    ("見る。その中から", "見て、その中から"),
    ("見る。そのカードを", "見て、そのカードを"),
    ("から名前に「", "から、名前に「"),
    ("見せてから、", "見せて、"),
    ("オモテを見てから、", "オモテを見て、"),
    (
        "自分の山札にある{x}を{n}枚、",
        "自分の山札から{x}を{n}枚選び、",
    ),
    (
        "自分の山札にある{x}を{n}枚まで、",
        "自分の山札から{x}を{n}枚まで選び、",
    ),
    (
        "自分の手札にある{x}を{n}枚まで、",
        "自分の手札から{x}を{n}枚まで選び、",
    ),
    (
        "自分の手札を{n}枚選び、トラッシュする。",
        "自分の手札を{n}枚トラッシュする。",
    ),
    (
        "は、それぞれ、手札をすべて山札にもどし、山札を切る。その後、それぞれ、",
        "は、それぞれ手札をすべて山札にもどして切る。その後、それぞれ",
    ),
    (
        "相手は相手自身の手札をすべてウラにして切り、相手の山札の下に",
        "相手は相手自身の手札をすべてウラにして切り、山札の下に",
    ),
    (
        "残りのカードは山札にもどし、山札を切る。",
        "残りのカードは山札にもどして切る。",
    ),
    (
        "自分のトラッシュから特殊エネルギーを{n}枚選び、相手に見せて、山札にもどす。そして山札を切る。",
        "自分のトラッシュから特殊エネルギーを{n}枚選び、相手に見せて、山札にもどして切る。",
    ),
    (
        "その中のエネルギーをすべて、",
        "その中にあるエネルギーをすべて、",
    ),
    (
        "自分の手札を{n}枚までトラッシュし、その枚数×{m}枚、自分の山札を引く。",
        "自分の手札から好きなカードを{n}枚までトラッシュし、その枚数×{m}枚ぶん、山札を引く。",
    ),
    ("自分の手札からワザ「", "自分の手札から、ワザ「"),
    (
        "その中にある好きなカードを{n}枚、手札に加える。",
        "その中からカードを{n}枚選び、手札に加える。",
    ),
    (
        "その中にある{x}を{n}枚まで、相手に見せて、手札に加えてよい。",
        "その中から{x}を{n}枚まで選び、相手に見せて、手札に加える。",
    ),
    ("枚見る。その中から", "枚見て、その中から"),
    (
        "どちらか1枚を選び、手札に加える。",
        "その中からカードを1枚選び、手札に加える。",
    ),
    (
        "どちらか1枚を手札に加える。",
        "その中からカードを1枚選び、手札に加える。",
    ),
    // 場の外にある特殊エネルギーは、どのタイプでもないので、手札の「●エネルギー」は基本エネルギーだけ
    (
        "自分の手札から{x}エネルギーを{n}枚トラッシュする。{m}枚トラッシュできないなら、",
        "自分の手札から「基本{x}エネルギー」を{n}枚トラッシュする。{m}枚トラッシュできないなら、",
    ),
    (
        "手札からカードを{n}枚選んでトラッシュしなければ、このカードは使えない。",
        "このカードは、自分の手札を{n}枚トラッシュしなければ使えない。",
    ),
    // ダメージのあとの効果
    (
        "相手のベンチポケモンを1匹選び、そのポケモンにも{n}ダメージ。［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        "相手のベンチポケモン1匹にも、{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
    ),
    (
        "ダメージ追加。その後、相手のバトルポケモンの特殊状態を",
        "ダメージ追加。相手のバトルポケモンの特殊状態を",
    ),
    (
        "相手のベンチポケモンを1匹選び、そのポケモンにも{n}ダメージ。\
         ［ベンチへのダメージは弱点・抵抗力の計算をしない。］",
        "相手のベンチポケモン1匹にも、{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
    ),
    // 「対戦ポケモン」はバトルポケモン、「控えポケモン」はベンチポケモン
    (
        "「{x}」が使うワザが対戦ポケモンにダメージを与える時、この番だけ、そのダメージは「+{n}」される。\
         （控えポケモンへのダメージは、そのまま）",
        "この番、自分の「{x}」が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
    ),
    // ついているエネルギー
    (
        "についているエネルギーを、{n}個トラッシュする。",
        "についているエネルギーを{n}個選び、トラッシュする。",
    ),
    (
        "自分の場のポケモンについている{x}の数",
        "自分のポケモン全員についている{x}の数",
    ),
    (
        "相手の場のポケモンについている{x}の数",
        "相手のポケモン全員についている{x}の数",
    ),
    (
        "相手の場のポケモンについている特殊エネルギーの枚数",
        "相手のポケモン全員についている特殊エネルギーの枚数",
    ),
    (
        "相手の場のポケモンにのっているダメカンの数",
        "相手のポケモン全員にのっているダメカンの数",
    ),
    (
        "ダメージを与えたあとに、トラッシュから",
        "自分のトラッシュから",
    ),
    (
        "手札からエネルギーを出してつけられない。",
        "手札から出すエネルギーをつけられない。",
    ),
    (
        "手札からポケモンを出して進化できない。",
        "手札から出すポケモンに進化できない。",
    ),
    (
        "手札から、「特殊エネルギー」を出してつけられず「スタジアム」も出せない。",
        "手札から特殊エネルギーを出してつけられず、スタジアムも出せない。",
    ),
    (
        "、すべてトラッシュする。その場合、",
        "すべてトラッシュする。その場合、",
    ),
    ("にげるために必要なエネルギー", "にげるためのエネルギー"),
    // 回復
    (
        "自分のベンチポケモン{n}匹のHPを、すべて回復する。",
        "自分のベンチポケモンを{n}匹選び、HPをすべて回復する。",
    ),
    (
        "お互いの場にいるポケモン全員から、それぞれダメージカウンターを1つずつ、とりのぞく。",
        "おたがいのポケモン全員のHPを、それぞれ「10」回復する。",
    ),
    ("自分のポケモンを1匹選び、HPを", "自分のポケモン1匹のHPを"),
    (
        "自分のベンチポケモンを1匹選び、HPを",
        "自分のベンチポケモン1匹のHPを",
    ),
    ("のHPをすべて回復する。", "のHPを、すべて回復する。"),
    (
        "の特殊状態をすべて回復する。",
        "の特殊状態を、すべて回復する。",
    ),
    (
        "自分のポケモン全員のHPを「{n}」回復する。",
        "自分のポケモン全員のHPを、それぞれ「{n}」回復する。",
    ),
    // 最大 HP
    ("最大HPは「{n}」大きくなる。", "最大HPは「＋{n}」される。"),
    ("最大HPは「{n}」小さくなる。", "最大HPは「-{n}」される。"),
    (
        "最大HPは、それぞれ「{n}」大きくなる。",
        "最大HPは、それぞれ「＋{n}」される。",
    ),
    (
        "最大HPは、それぞれ「{n}」小さくなる。",
        "最大HPは、それぞれ「-{n}」される。",
    ),
    (
        "このポケモンの最大HPは、このポケモンについている{x}エネルギー1個につき「{n}」大きくなる。",
        "このポケモンについている{x}エネルギー1個につき、このポケモンの最大HPは「＋{n}」される。",
    ),
    // 入れ替え、スタジアム
    (
        "相手は相手自身のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        "相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。",
    ),
    ("場に出ている「スタジアム」を", "場に出ているスタジアムを"),
    // 進化
    (
        "（最初の自分の番と、この番出したばかりのポケモンには使えない。）",
        "（最初の自分の番や、出したばかりのポケモンには使えない。）",
    ),
    (
        "このポケモンは、最初の自分の番や出したばかりの番でも",
        "このポケモンは、最初の自分の番や、出したばかりの番でも",
    ),
    // 化石
    (
        "たねポケモンとして、場に出すことができる。",
        "たねポケモンとして、場に出せる。",
    ),
    (
        "場に出ているこのカードをトラッシュしてよい。",
        "場に出ているこのカードをトラッシュできる。",
    ),
    // 特殊エネルギー
    ("「ポケモン【V】・【GX】」", "「ポケモンV・GX」"),
    (
        "ぶんとしてはたらき、このカードをつけている",
        "ぶんとしてはたらく。このカードをつけている",
    ),
    (
        "このカードはポケモンについているかぎり",
        "このカードは、ポケモンについているかぎり、",
    ),
];

/// 効果文を持つポケモンを、名前で指す言い回し。
const THIS: (&str, &str) = ("この「{x}」", "このポケモン");

/// 読み替えた効果文。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reworded {
    /// 読み替えた文字と、元の効果文での位置（文字の番号）。
    chars: Vec<(char, usize)>,
}

impl Reworded {
    /// 効果文 `text` を読み替える。`this` なら、「この「●●」」を「このポケモン」とも読む。当てはまる規則が無ければ
    /// `None`。
    pub(crate) fn of(text: &str, this: bool) -> Option<Self> {
        Self::by(text, text.chars().zip(0..).collect(), &[], this)
    }

    /// BW 期の言い回しを読み替えてから、[`Reworded::of`] と同じに読み替える。
    pub(crate) fn of_black_white(text: &str, this: bool) -> Option<Self> {
        Self::by(
            text,
            trailing_frame_first(text),
            &[black_white::RULES],
            this,
        )
    }

    /// XY 期の言い回しを読み替えてから、[`Reworded::of_black_white`] と同じに読み替える。
    pub(crate) fn of_xy(text: &str, this: bool) -> Option<Self> {
        let rules = [xy::RULES, black_white::RULES];
        Self::by(text, trailing_frame_first(text), &rules, this)
    }

    /// `chars` を、`rules`、[`RULES`]、[`THIS`] の順に読み替える。
    fn by(
        text: &str,
        mut chars: Vec<(char, usize)>,
        rules: &[&[(&str, &str)]],
        this: bool,
    ) -> Option<Self> {
        let rules = rules.iter().copied().flatten().chain(RULES).copied();
        for (from, to) in rules.chain(this.then_some(THIS)) {
            chars = replace(&chars, &parts(from), &parts(to));
        }
        let changed = !chars.iter().map(|&(c, _)| c).eq(text.chars());
        changed.then_some(Self { chars })
    }

    pub(crate) fn text(&self) -> String {
        self.chars.iter().map(|&(c, _)| c).collect()
    }

    /// 読み替えた文で読んだ `steps` の文を、元の効果文 `text` の、同じところの文に直す。
    pub(crate) fn restore(&self, text: &str, steps: &mut [Step]) {
        let original: Vec<char> = text.chars().collect();
        let (mut read, mut start) = (0_usize, 0_usize);
        let last = steps.len().saturating_sub(1);
        for (index, step) in steps.iter_mut().enumerate() {
            read = read.saturating_add(step.text.chars().count());
            let next = self.chars.get(read).filter(|_| index != last);
            let end = next.map_or(original.len(), |&(_, at)| at).max(start);
            step.text = original
                .get(start..end)
                .unwrap_or_default()
                .iter()
                .collect();
            start = end;
        }
    }
}

/// 効果のあとに書かれた、特性をいつ使えるかの文を、始めに移した文字。
fn trailing_frame_first(text: &str) -> Vec<(char, usize)> {
    let mut chars: Vec<(char, usize)> = text.chars().zip(0..).collect();
    let frame = black_white::TRAILING_FRAMES
        .iter()
        .find(|(from, _)| text.ends_with(from) && text != *from);
    if let Some((from, to)) = frame {
        let start = chars.len().saturating_sub(from.chars().count());
        chars.truncate(start);
        // 文頭に移した文は、元の効果文では文末にあるので、位置を持たない（0 とする）
        chars.splice(0..0, to.chars().map(|c| (c, 0)));
    }
    chars
}

/// 規則の部分。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Char(char),
    Number(char),
    Text,
}

fn parts(pattern: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        if c != '{' {
            parts.push(Part::Char(c));
            continue;
        }
        let name = chars.next().unwrap_or_default();
        parts.push(if name == 'x' {
            Part::Text
        } else {
            Part::Number(name)
        });
        // 閉じ括弧
        chars.next();
    }
    parts
}

type Chars = [(char, usize)];

/// `pattern` が `text` の始めに当てはまるなら、使った文字の数と、変数に当てはまった文字。
fn matches<'t>(text: &'t Chars, pattern: &[Part]) -> Option<(usize, Vec<(Part, &'t Chars)>)> {
    let Some((&first, rest)) = pattern.split_first() else {
        return Some((0, Vec::new()));
    };
    let run = |allowed: fn(char) -> bool| text.iter().take_while(|&&(c, _)| allowed(c)).count();
    let lengths = match first {
        Part::Char(c) => {
            let (_, tail) = text.split_first().filter(|((t, _), _)| *t == c)?;
            let (used, values) = matches(tail, rest)?;
            return Some((used.saturating_add(1), values));
        }
        // 数は途中で切らない
        Part::Number(_) => {
            let digits = run(|c| c.is_ascii_digit());
            digits..=digits
        }
        Part::Text => 1..=run(|c| c != '。'),
    };
    lengths.filter(|&n| n > 0).find_map(|n| {
        let (value, tail) = text.split_at_checked(n)?;
        let (used, mut values) = matches(tail, rest)?;
        values.insert(0, (first, value));
        Some((used.saturating_add(n), values))
    })
}

fn replace(text: &Chars, from: &[Part], to: &[Part]) -> Vec<(char, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(rest @ [first, ..]) = text.get(at..) {
        let Some((used, values)) = matches(rest, from) else {
            out.push(*first);
            at += 1;
            continue;
        };
        // 変えていない始めの部分は、元の位置のまま残す
        let same = from.iter().zip(to).take_while(|(a, b)| a == b).count();
        let mut origin = first.1;
        let mut position = at;
        for (index, part) in to.iter().enumerate() {
            match part {
                Part::Char(c) => {
                    if index < same
                        && let Some(&(_, here)) = text.get(position)
                    {
                        origin = here;
                    }
                    out.push((*c, origin));
                    position += 1;
                }
                Part::Number(_) | Part::Text => {
                    let value = values.iter().find(|(found, _)| found == part);
                    let value = value.map_or(&[][..], |(_, value)| value);
                    out.extend_from_slice(value);
                    origin = value.last().map_or(origin, |&(_, here)| here);
                    position += value.len();
                }
            }
        }
        at += used.max(1);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(text: &str) -> Step {
        Step {
            text: text.to_owned(),
            rules: Vec::new(),
            phrase: None,
        }
    }

    fn reword(text: &str) -> String {
        Reworded::of(text, true).map_or_else(|| text.to_owned(), |new| new.text())
    }

    #[test]
    fn numbers_and_texts_are_carried_over() {
        assert_eq!(
            reword("自分の山札にある基本エネルギーを2枚まで、相手に見せてから、手札に加える。"),
            "自分の山札から基本エネルギーを2枚まで選び、相手に見せて、手札に加える。"
        );
        assert_eq!(
            reword("この「ミミッキュ」の最大HPは「120」大きくなる。"),
            "このポケモンの最大HPは「＋120」される。"
        );
    }

    #[test]
    fn a_text_without_an_old_wording_is_left_as_it_is() {
        assert_eq!(Reworded::of("自分の山札を2枚引く。", true), None);
        // カードを名前で指すのは、ポケモンの効果文だけ
        assert_eq!(Reworded::of("この「ザクロ」を選ぶ。", false), None);
    }

    /// 特性を使えるときの文は、文頭に移して読む。移した文は最後の文に付ける。
    #[test]
    fn a_trailing_frame_is_read_first() {
        let text =
            "自分の山札を1枚引く。その後、コインを1回投げる。この特性は、自分の番に1回使える。";
        let new = Reworded::of_black_white(text, true).unwrap();
        let read = new.text();
        assert_eq!(
            read,
            "自分の番に1回使える。自分の山札を1枚引く。その後、コインを1回投げる。"
        );
        let mut steps: Vec<Step> = read.split_inclusive('。').map(step).collect();
        new.restore(text, &mut steps);
        let restored: Vec<&str> = steps.iter().map(|step| step.text.as_str()).collect();
        assert_eq!(
            restored,
            [
                "",
                "自分の山札を1枚引く。",
                "その後、コインを1回投げる。この特性は、自分の番に1回使える。"
            ]
        );
    }

    /// 文を合わせても分けても、つなげると元の効果文になる。
    #[test]
    fn steps_get_back_the_text_of_the_card() {
        for (text, sentences) in [
            (
                "自分の山札を上から7枚見る。その中からサポートを1枚選ぶ。そして山札を切る。",
                vec![
                    "自分の山札を上から7枚見る。その中からサポートを1枚選ぶ。",
                    "そして山札を切る。",
                ],
            ),
            (
                "無色エネルギー1個ぶんとしてはたらき、このカードをつけているポケモンはにげられない。",
                vec![
                    "無色エネルギー1個ぶんとしてはた",
                    "らき、このカードをつけているポケモンはにげられない。",
                ],
            ),
        ] {
            let new = Reworded::of(text, true).unwrap();
            let read = new.text();
            let mut steps: Vec<Step> = read.split_inclusive('。').map(step).collect();
            new.restore(text, &mut steps);
            let restored: Vec<&str> = steps.iter().map(|step| step.text.as_str()).collect();
            assert_eq!(restored, sentences);
        }
    }

    #[test]
    fn every_rule_changes_the_words_and_uses_only_its_own_variables() {
        let rules = RULES.iter().chain(black_white::RULES).chain(xy::RULES);
        for (from, to) in rules.copied().chain([THIS]) {
            assert_ne!(from, to);
            let known = parts(from);
            for part in parts(to) {
                assert!(
                    matches!(part, Part::Char(_)) || known.contains(&part),
                    "{to}"
                );
            }
        }
    }
}
