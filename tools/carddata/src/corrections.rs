//! 公式データの欠けと誤りの直し。どれも、カードの画像か、同じカードの別の刷りで確かめた。
//!
//! 直す前の値と違っていれば使わない。公式データが直ったときに、古い直しが残らないようにするため。

use ptcg_cards::{CardTag, TrainerKind};

use crate::input::TextAttack;

/// 一覧に載っていない、カード検索の区分。
const MISSING_GROUPS: [(u32, CardTag); 12] = [
    // ザルードV、デンリュウV、マホイップV、セキタンザンV、ハガネールV、トゲキッスV
    (38493, CardTag::V),
    (38599, CardTag::V),
    (38600, CardTag::V),
    (38601, CardTag::V),
    (38602, CardTag::V),
    (38603, CardTag::V),
    (38604, CardTag::V),
    // リーフィアV、グレイシアV
    (41182, CardTag::V),
    (41184, CardTag::V),
    // バンギラスV
    (39262, CardTag::SingleStrike),
    (39263, CardTag::SingleStrike),
    // コルニの気合い
    (41128, CardTag::RapidStrike),
];

/// 詳細で空になっている進化段階。ヒードラン。
const MISSING_STAGES: [(u32, &str); 1] = [(38073, "たね")];

/// ダメージの表記。カードの ID、ワザの名前、公式データの値、カードの値。
const DAMAGES: [(u32, &str, &str, &str); 7] = [
    // コータスV、ダダリンV、ヤミラミV
    (37876, "かえんばしら", "", "90＋"),
    (37868, "イカリのいかり", "", "30＋"),
    (37879, "マッドネイル", "", "10＋"),
    // パルキア。カードにも「＋」があるが、増えるのは次の番のダメージで、素点は変わらない
    (40074, "オーバースマッシュ", "80＋", "80"),
    // カプ・テテフGX
    (44842, "エナジードライブ", "20＋", "20×"),
    // メガミミロップ&プリンGX。同じカードの別の版（37137）には「60＋」がある
    (37385, "ジャンピングバルーン", "", "60＋"),
    (37386, "ジャンピングバルーン", "", "60＋"),
];

/// 効果文の誤り。カードの ID、公式データの言葉、カードの言葉。
/// カードの言葉が空なら、効果文の全体がその言葉のときだけ直す。
const TEXTS: [(u32, &str, &str); 9] = [
    // ウールー。効果文の無いワザに、数字だけが入っている
    (37610, "0", ""),
    // ピカチュウ。効果文の無いワザに、ダメージの切れ端が入っている
    (41666, "/20", ""),
    // 「たね」が抜けている。オーキド博士のセッティング、オタチ、マホイップV、キャプチャーエネルギー、嵐の山脈
    (37054, "タイプのポケモンを", "タイプのたねポケモンを"),
    (38118, "からポケモンを", "からたねポケモンを"),
    (38601, "受けたポケモンは", "受けたたねポケモンは"),
    (38833, "からポケモンを", "からたねポケモンを"),
    (39243, "からポケモンを", "からたねポケモンを"),
    (39802, "タイプのポケモンを", "タイプのたねポケモンを"),
    // アルセウス&ディアルガ&パルキアGX。「+」が空白になっている
    (38911, "「 30」", "「+30」"),
];

/// 公式データに無いワザ。カードの ID と、ワザの名前、コスト、ダメージ、効果文。オコリザル。
const MISSING_ATTACKS: [(u32, &str, &[&str], &str, &str); 1] = [(
    45063,
    "あばれパンチ",
    &["fighting"],
    "70",
    "このポケモンにも20ダメージ。",
)];

/// 公式のカード検索が「れんげき」のカードを 1 枚も出さないエキスパンション（スタートデッキ100）。カードには印がある。
pub(crate) const UNTAGGED_SET: &str = "SI";

/// 進化元。カードの ID、公式データの値（系統が無ければ空）、カードの値。
const EVOLVES_FROM: [(u32, &[&str], &str); 15] = [
    // アップリュー
    (37896, &[], "カジッチュ"),
    (38663, &[], "カジッチュ"),
    (38944, &[], "カジッチュ"),
    (40165, &[], "カジッチュ"),
    (41017, &[], "カジッチュ"),
    // ヒスイジュナイパー
    (41467, &[], "フクスロー"),
    // ロズレイド。系統の最初の段がスボミーになっている
    (41496, &["スボミー"], "ロゼリア"),
    // アローラ ロコンVSTAR。カードの名前には空白がある
    (41984, &["アローラロコンV"], "アローラ ロコンV"),
    // アローラ ベトベトンGX
    (33896, &[], "アローラ ベトベター"),
    (35650, &[], "アローラ ベトベター"),
    // アローラ ゴローニャGX
    (34147, &[], "アローラ ゴローン"),
    (35665, &[], "アローラ ゴローン"),
    // アローラ ラッタGX
    (34545, &[], "アローラ コラッタ"),
    // ムウマージ
    (36358, &[], "ムウマ"),
    // アーケオス
    (27400, &[], "アーケン"),
];

/// ワザの効果文に、GX ワザを使える回数の注記が無いカード。ヒコウZ エアスラッシュ、ドラゴンZ ドラゴンクロー。
const MISSING_GX_NOTES: [u32; 2] = [36700, 36898];

/// ワザの名前の終わりに、ダメージが付いているカード。カードの ID、公式データの名前、カードの名前とダメージ。
/// Gブースター。
const ATTACK_NAMES: [(u32, &str, &str, &str); 1] =
    [(28746, "Gブースター 200", "Gブースター", "200")];

/// 後の期で内容が変わったトレーナーズ。名前、変わる前の効果文、今の効果文。
///
/// 前の期のカードも、同じ名前のカードの最新の記述で使う（公式のレギュレーションのページ。
/// docs/design-cards.md 3 章）。意味が同じ言い回しの違いは載せない。
const RENEWED_TEXTS: [(&str, &str, &str); 7] = [
    (
        "ポケモンキャッチャー",
        "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        "コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
    ),
    (
        "エネルギー回収",
        "自分のトラッシュから基本エネルギーを2枚選び、相手に見せてから、手札に加える。",
        "自分のトラッシュから基本エネルギーを2枚まで選び、相手に見せて、手札に加える。",
    ),
    (
        "エネルギー回収",
        "自分のトラッシュにある基本エネルギーを2枚、相手に見せてから、手札に加える。",
        "自分のトラッシュから基本エネルギーを2枚まで選び、相手に見せて、手札に加える。",
    ),
    (
        "エネルギーリサイクル",
        "自分のトラッシュにある基本エネルギーを5枚、相手に見せてから、山札にもどして切る。",
        "自分のトラッシュから基本エネルギーを5枚まで選び、相手に見せて、山札にもどして切る。",
    ),
    (
        "ともだちてちょう",
        "自分のトラッシュにあるサポートを2枚、相手に見せてから、山札にもどして切る。",
        "自分のトラッシュからサポートを2枚まで選び、相手に見せて、山札にもどして切る。",
    ),
    (
        "すごいつりざお",
        "自分のトラッシュからポケモンと基本エネルギーを合計3枚選び、相手に見せてから、山札にもどす。そして山札を切る。",
        "自分のトラッシュからポケモンと基本エネルギーを合計3枚まで選び、相手に見せて、山札にもどして切る。",
    ),
    (
        "スーパーエネルギー回収",
        "このカードは、自分の手札を2枚トラッシュしなければ使えない。\n自分のトラッシュから基本エネルギーを4枚選び、相手に見せてから、手札に加える。（このカードの効果でトラッシュしたエネルギーは選べない。）",
        "このカードは、自分の手札を2枚トラッシュしなければ使えない。\n自分のトラッシュから基本エネルギーを4枚まで選び、相手に見せて、手札に加える。（このカードの効果でトラッシュしたエネルギーは選べない。）",
    ),
];

/// 1 つの効果文が、2 つの文に分かれているカード。ファーストチケット。
const SPLIT_TEXTS: [u32; 1] = [27854];

/// トレーナーズの種類。カードの ID、索引の値、カードの値。エスケープボード（ほかの刷りはポケモンのどうぐ）。
const TRAINER_KINDS: [(u32, TrainerKind, TrainerKind); 1] =
    [(36966, TrainerKind::Item, TrainerKind::Tool)];

/// 詳細に無い特別なルールの文。
const MISSING_RULES: [(u32, &str); 2] = [
    // ピカチュウVMAX
    (
        41152,
        "ポケモンVMAXがきぜつしたとき、相手はサイドを3枚とる。",
    ),
    // デデンネGX
    (42905, "ポケモンGXがきぜつしたとき、相手はサイドを2枚とる。"),
];

/// 特性が、名前の無いまま特別なルールの欄に入っているカードと、その特性の名前。
const ABILITY_NAMES: [(u32, &str); 2] = [
    // 森の封印石
    (46097, "スターアルケミー"),
    // アルセウスVSTAR
    (50740, "スターバース"),
];

/// `id` のカードの、詳細に無い特別なルールの文。
pub(crate) fn missing_rule(id: u32) -> Option<&'static str> {
    MISSING_RULES
        .iter()
        .find(|&&(card, _)| card == id)
        .map(|&(_, rule)| rule)
}

/// `id` のカードのワザの効果文に、GX ワザの注記を足すか。
pub(crate) fn lacks_gx_note(id: u32) -> bool {
    MISSING_GX_NOTES.contains(&id)
}

/// `id` のカードのワザの、名前とダメージ。公式データの名前が正しければ `None`。
pub(crate) fn attack_name(id: u32, listed: &str) -> Option<(&'static str, &'static str)> {
    ATTACK_NAMES
        .iter()
        .find(|&&(card, wrong, ..)| (card, wrong) == (id, listed))
        .map(|&(_, _, name, damage)| (name, damage))
}

/// `id` のカードの効果文が、2 つの文に分かれているか。
pub(crate) fn has_split_text(id: u32) -> bool {
    SPLIT_TEXTS.contains(&id)
}

/// `id` のトレーナーズの種類。
pub(crate) fn trainer_kind(id: u32, listed: TrainerKind) -> TrainerKind {
    TRAINER_KINDS
        .iter()
        .find(|&&(card, wrong, _)| (card, wrong) == (id, listed))
        .map_or(listed, |&(_, _, printed)| printed)
}

/// `id` のカードの、公式データに無いワザ。
pub(crate) fn missing_attack(id: u32) -> Option<TextAttack> {
    MISSING_ATTACKS
        .iter()
        .find(|&&(card, ..)| card == id)
        .map(|&(_, name, cost, damage, text)| TextAttack {
            name: name.to_owned(),
            text: text.to_owned(),
            cost: cost.iter().map(|&icon| icon.to_owned()).collect(),
            damage: damage.to_owned(),
            section: None,
        })
}

/// `id` のカードの、特別なルールの欄に入っている特性の名前。
pub(crate) fn ability_name(id: u32) -> Option<&'static str> {
    ABILITY_NAMES
        .iter()
        .find(|&&(card, _)| card == id)
        .map(|&(_, name)| name)
}

/// `id` のカードに足す、カード検索の区分。
pub(crate) fn missing_groups(id: u32) -> impl Iterator<Item = CardTag> {
    MISSING_GROUPS
        .into_iter()
        .filter(move |&(card, _)| card == id)
        .map(|(_, tag)| tag)
}

/// `id` のカードの進化段階。詳細にあれば、その値。
pub(crate) fn stage(id: u32, listed: &str) -> &str {
    let missing = MISSING_STAGES.iter().find(|&&(card, _)| card == id);
    match missing {
        Some((_, stage)) if listed.is_empty() => stage,
        Some(_) | None => listed,
    }
}

/// `id` のカードのワザ `attack` のダメージの表記。
pub(crate) fn damage<'a>(id: u32, attack: &str, listed: &'a str) -> &'a str {
    DAMAGES
        .iter()
        .find(|&&(card, name, wrong, _)| (card, name, wrong) == (id, attack, listed))
        .map_or(listed, |&(_, _, _, printed)| printed)
}

/// `id` のカードの効果文。半角の括弧は、ほかのカードと同じ全角にする。
pub(crate) fn text(id: u32, listed: &str) -> String {
    let listed = listed
        .replace('[', "［")
        .replace(']', "］")
        .replace('｢', "「")
        .replace('｣', "」");
    match TEXTS.iter().find(|&&(card, _, _)| card == id) {
        Some((_, wrong, "")) if listed != *wrong => listed,
        Some((_, wrong, printed)) => listed.replace(wrong, printed),
        None => listed,
    }
}

/// `name` のトレーナーズの、今の効果文。
pub(crate) fn renewed(name: &str, text: String) -> String {
    RENEWED_TEXTS
        .iter()
        .find(|&&(card, old, _)| (card, old) == (name, text.as_str()))
        .map_or(text, |&(_, _, new)| new.to_owned())
}

/// `id` のカードの、公式データに無いか誤っている進化元。`listed` は公式データの値で、系統が無ければ空。
pub(crate) fn evolves_from(id: u32, listed: &[String]) -> Option<&'static str> {
    EVOLVES_FROM
        .iter()
        .find(|&&(card, wrong, _)| card == id && listed == wrong)
        .map(|&(_, _, printed)| printed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_known_wrong_values_change() {
        assert_eq!(damage(40074, "オーバースマッシュ", "80＋"), "80");
        assert_eq!(damage(40074, "オーバースマッシュ", "90＋"), "90＋");
        assert_eq!(damage(40074, "ひのこ", "80＋"), "80＋");
        assert_eq!(damage(1, "オーバースマッシュ", "80＋"), "80＋");
        assert_eq!(text(41666, "/20"), "");
        assert_eq!(text(1, "/20"), "/20");
        assert_eq!(text(37610, "0"), "");
        assert_eq!(text(37610, "30ダメージ。"), "30ダメージ。");
        let fixed = "自分の山札からたねポケモンを1枚選び、";
        assert_eq!(text(38118, "自分の山札からポケモンを1枚選び、"), fixed);
        assert_eq!(text(38118, fixed), fixed);
        assert_eq!(text(1, "｢A｣[B]"), "「A」［B］");
        assert_eq!(stage(38073, ""), "たね");
        assert_eq!(stage(38073, "1進化"), "1進化");
        assert_eq!(stage(1, ""), "");
        let listed = |name: &str| [name.to_owned()];
        assert_eq!(evolves_from(41496, &listed("スボミー")), Some("ロゼリア"));
        assert_eq!(evolves_from(41496, &listed("ロゼリア")), None);
        assert_eq!(evolves_from(41496, &[]), None);
        assert_eq!(evolves_from(41467, &[]), Some("フクスロー"));
        assert_eq!(evolves_from(41467, &listed("フクスロー")), None);
        assert_eq!(evolves_from(1, &[]), None);
        assert_eq!(trainer_kind(36966, TrainerKind::Item), TrainerKind::Tool);
        assert_eq!(trainer_kind(1, TrainerKind::Item), TrainerKind::Item);
        assert_eq!(
            missing_groups(39262).collect::<Vec<_>>(),
            [CardTag::SingleStrike]
        );
        assert_eq!(missing_groups(1).count(), 0);
        for (name, old, new) in RENEWED_TEXTS {
            assert_eq!(renewed(name, old.to_owned()), new);
            assert_eq!(renewed(name, new.to_owned()), new);
        }
        // 同じ効果文のサポートは、そのまま
        let (_, old, _) = RENEWED_TEXTS[0];
        assert_eq!(renewed("フウロ", old.to_owned()), old);
        let fixed = Some(("Gブースター", "200"));
        assert_eq!(attack_name(28746, "Gブースター 200"), fixed);
        assert_eq!(attack_name(28746, "Gブースター"), None);
        assert_eq!(attack_name(1, "Gブースター 200"), None);
    }
}
