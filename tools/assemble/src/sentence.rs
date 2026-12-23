//! 効果文を、文と［］の注記に分ける（つなぎの規則「。」と［］、docs/design-cards.md 10.3）。

/// 効果文の区切りの単位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit<'a> {
    /// 「。」で終わる文。「。」を含む。
    Sentence(&'a str),
    /// ［］の中の注記。［］を含まない。
    Note(&'a str),
}

/// 正規化した効果文を分ける。「」と（）の中の「。」では区切らない。文の始めからの（）は、
/// それだけで 1 つの文にする。［］は文の始めにだけ置け、中身を 1 つの注記にする。括弧が対応しない、文の途中に［がある、最後の文が「。」で
/// 終わらない、のどれかなら `None`。
pub(crate) fn split(text: &str) -> Option<Vec<Unit<'_>>> {
    let mut units = Vec::new();
    let mut start = 0;
    let mut quote = 0_u32;
    let mut paren = 0_u32;
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '「' => quote += 1,
            '」' => quote = quote.checked_sub(1)?,
            '（' => paren += 1,
            '）' => {
                paren = paren.checked_sub(1)?;
                // 文の始めからの（）は、それだけで 1 つの文にする
                if paren == 0 && quote == 0 && text.get(start..)?.starts_with('（') {
                    let end = i + c.len_utf8();
                    units.push(Unit::Sentence(text.get(start..end)?));
                    start = end;
                }
            }
            '［' => {
                if i != start || quote > 0 || paren > 0 {
                    return None;
                }
                let inner_start = i + c.len_utf8();
                let close = text.get(inner_start..)?.find('］')? + inner_start;
                let inner = text.get(inner_start..close)?;
                if inner.contains('［') || inner.is_empty() {
                    return None;
                }
                units.push(Unit::Note(inner));
                start = close + '］'.len_utf8();
                // 閉じ括弧のあとまで読み飛ばす
                while chars.next().is_some_and(|(j, _)| j < close) {}
            }
            '］' => return None,
            '。' if quote == 0 && paren == 0 => {
                let end = i + c.len_utf8();
                units.push(Unit::Sentence(text.get(start..end)?));
                start = end;
            }
            _ => {}
        }
    }
    (start == text.len() && quote == 0 && paren == 0 && !units.is_empty()).then_some(units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_sentences_at_full_stops() {
        assert_eq!(
            split("自分の山札を2枚引く。そして山札を切る。"),
            Some(vec![
                Unit::Sentence("自分の山札を2枚引く。"),
                Unit::Sentence("そして山札を切る。"),
            ])
        );
    }

    #[test]
    fn brackets_become_notes() {
        assert_eq!(
            split(
                "相手のベンチポケモン1匹にも、20ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
            ),
            Some(vec![
                Unit::Sentence("相手のベンチポケモン1匹にも、20ダメージ。"),
                Unit::Note("ベンチは弱点・抵抗力を計算しない。"),
            ])
        );
    }

    #[test]
    fn full_stops_in_quotes_and_parentheses_do_not_split() {
        assert_eq!(
            split("このポケモンを手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）"),
            Some(vec![
                Unit::Sentence("このポケモンを手札にもどす。"),
                Unit::Sentence("（ポケモン以外のカードは、すべてトラッシュする。）"),
            ])
        );
        assert_eq!(
            split("「A。B」を選ぶ。"),
            Some(vec![Unit::Sentence("「A。B」を選ぶ。")])
        );
    }

    #[test]
    fn malformed_texts_are_rejected() {
        assert_eq!(split("自分の山札を2枚引く"), None);
        assert_eq!(split("「A を選ぶ。"), None);
        assert_eq!(split("A」を選ぶ。"), None);
        assert_eq!(split("A［B。］を選ぶ。"), None);
        assert_eq!(split("［B。"), None);
        assert_eq!(split("［］"), None);
        assert_eq!(split(""), None);
    }
}
