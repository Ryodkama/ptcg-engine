//! 公式データの欠けと誤りの直し。どれも、カードの画像か、同じカードの別の刷りで確かめた。
//!
//! 直す前の値と違っていれば使わない。公式データが直ったときに、古い直しが残らないようにするため。

use ptcg_cards::{CardTag, EnergyType, TrainerKind};

use crate::input::{CardText, TextAttack, TypeValue};

/// 一覧に載っていない、カード検索の区分。
const MISSING_GROUPS: [(u32, CardTag); 19] = [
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
    // フライゴンEX
    (30961, CardTag::OldEx),
    // フリーザー（[`ANCIENT_TRAITS`]）
    (37396, CardTag::AncientTrait),
    // ホルビー（同じ表）
    (49623, CardTag::AncientTrait),
    // ボルケニオンEX、MサーナイトEX（[`SECOND_TYPES`]）
    (33567, CardTag::DualType),
    (37393, CardTag::DualType),
    (33644, CardTag::DualType),
    (37406, CardTag::DualType),
];

/// 詳細で空になっている進化段階。ヒードラン。
const MISSING_STAGES: [(u32, &str); 1] = [(38073, "たね")];

/// 2 つのタイプを持つポケモンの、2 つ目のタイプ。公式データにはタイプが 1 つしか無い。カードの ID、公式データの値、
/// 公式のカードの画像で、その右に並ぶタイプ。
const SECOND_TYPES: [(u32, &str, EnergyType); 15] = [
    // ダーテング
    (32015, "grass", EnergyType::Darkness),
    // ボルケニオンEX
    (32024, "fire", EnergyType::Water),
    (35850, "fire", EnergyType::Water),
    (33567, "fire", EnergyType::Water),
    (37393, "fire", EnergyType::Water),
    // デンチュラ
    (32034, "electric", EnergyType::Grass),
    // MハガネールEX
    (32045, "steel", EnergyType::Fighting),
    (35852, "steel", EnergyType::Fighting),
    // ウルガモス
    (32076, "grass", EnergyType::Fire),
    // キリキザン
    (32098, "dark", EnergyType::Metal),
    // マリルリ
    (32103, "fairy", EnergyType::Water),
    // MサーナイトEX
    (32105, "fairy", EnergyType::Psychic),
    (35856, "fairy", EnergyType::Psychic),
    (33644, "fairy", EnergyType::Psychic),
    (37406, "fairy", EnergyType::Psychic),
];

/// 特性の欄に無い古代能力の、名前と効果文。どちらも、カードの画像と別の刷りにある。
const ANCIENT_TRAITS: [(u32, &str, &str); 3] = [
    // フリーザー。効果文だけが、特別なルールの欄に入っている
    (
        37396,
        "Δプラス",
        "このポケモンが、ワザのダメージで相手のポケモンをきぜつさせたなら、サイドを1枚多くとる。",
    ),
    // MレックウザEX
    (
        37410,
        "Δ進化",
        "このカードは、最初の自分の番や出したばかりのポケモンからでも、手札から進化できる。",
    ),
    // ホルビー。ワザの欄に入っている（別の刷りの 30721 では古代能力）
    (
        49623,
        "Ω連打",
        "このポケモンは、ワザを2回連続で使える。（1回目で相手のバトルポケモンがきぜつしたなら、次のポケモンが出た後、2回目を使う。）",
    ),
];

/// ダメージの表記。カードの ID、ワザの名前、公式データの値、カードの値。
const DAMAGES: [(u32, &str, &str, &str); 11] = [
    // コータスV、ダダリンV、ヤミラミV
    (37876, "かえんばしら", "", "90＋"),
    (37868, "イカリのいかり", "", "30＋"),
    (37879, "マッドネイル", "", "10＋"),
    // サーナイトEX
    (37405, "リンクブラスト", "", "30＋"),
    // パルキア、ギガイアス、MヤドランEX。カードにも「＋」があるが、増えるのは次の番のダメージで、素点は変わらない
    (40074, "オーバースマッシュ", "80＋", "80"),
    (30520, "オーバースマッシュ", "60＋", "60"),
    (32314, "ロールロールスピン", "100＋", "100"),
    // カプ・テテフGX
    (44842, "エナジードライブ", "20＋", "20×"),
    // メガミミロップ&プリンGX。同じカードの別の版（37137）には「60＋」がある
    (37385, "ジャンピングバルーン", "", "60＋"),
    (37386, "ジャンピングバルーン", "", "60＋"),
    // フリーザー
    (37396, "トライエッジ", "", "20＋"),
];

/// 抵抗力の誤り。カードの ID と、カードのタイプと値。ジバコイルEX、サーナイトEX、カイリューEX、
/// フリーザー。
const RESISTANCES: [(u32, &str, &str); 4] = [
    (35765, "steel", "－20"),
    (37405, "dark", "－20"),
    (44843, "fighting", "－20"),
    (37396, "fighting", "－20"),
];

/// [`WRONG_STATS`] の 1 枚。
type WrongStats = (u32, Option<(&'static str, &'static str)>, u8);

/// 弱点、抵抗力、にげるエネルギーが、別のポケモンの値になっているカード。カードの ID、カードの弱点のタイプと値、
/// にげるエネルギーの数。どちらも、公式データの弱点は悪、抵抗力は闘で、カードに抵抗力は無い。
const WRONG_STATS: [WrongStats; 2] = [
    // カプ・テテフGX
    (44842, None, 1),
    // クレッフィ
    (45397, Some(("steel", "×2")), 1),
];

/// 名前、HP、ワザが同じ刷りと、タイプや弱点などが違うカード。どれも、カードの画像のとおり。
const DIFFERENT_PRINTS: [(&str, &[u32]); 8] = [
    ("エモンガ", &[27924, 28323, 28833, 28915]),
    ("クサイハナ", &[36322]),
    ("ピカチュウ", &[32239]),
    ("ディアルガGX", &[34598, 35696]),
    ("パルキアGX", &[34573, 35693]),
    ("フカマル、ガバイト、ガブリアス", &[34589, 34590, 34591]),
    ("アローラ ガラガラ", &[35500]),
    ("アローラ ナッシー", &[35556]),
];

/// 効果文の誤り。カードの ID、公式データの言葉、カードの言葉。
/// カードの言葉が空なら、効果文の終わりがその言葉のときだけ直す。
const TEXTS: [(u32, &str, &str); 25] = [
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
    // カイリューEX
    (44843, "からポケモン（", "からたねポケモン（"),
    // 「+」が空白になっている。アルセウス&ディアルガ&パルキアGX、エンペルト、闘魂のまわし、MヤドランEX
    (38911, "「 30」", "「+30」"),
    (31388, "「 20」", "「+20」"),
    (31546, "「 10」", "「+10」"),
    (32144, "「 10」", "「+10」"),
    (32314, "「 100」", "「+100」"),
    // ニドラン♂。漢数字の「二」になっている
    (32086, "二ドラン", "ニドラン"),
    // アーマルド。カードは「つけかえる。」だけ
    (32093, "つけ替える（つけかえる）。", "つけ替える。"),
    // ピカチュウ。カードにも「。」が無い。再録（40066）にはある
    (32239, "10ダメージ", "10ダメージ。"),
    // ナッシー[Exeggutor]。同じ内容の英語が並んでいる
    (
        32294,
        "\nFlip a coin. If heads, this attack does 10 more damage.",
        "",
    ),
    // M進化のマークが抜けている。リザードンEX、レックウザEX、フーディンEX
    (30352, "「リザードンEX」", "「MリザードンEX」"),
    (31055, "「レックウザEX」", "「MレックウザEX」"),
    (31056, "「レックウザEX」", "「MレックウザEX」"),
    (31757, "「フーディンEX」", "「MフーディンEX」"),
    (33592, "「フーディンEX」", "「MフーディンEX」"),
    (35842, "「フーディンEX」", "「MフーディンEX」"),
    // ボスゴドラソウルリンク
    (30727, "ボズゴドラ", "ボスゴドラ"),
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
const EVOLVES_FROM: [(u32, &[&str], &str); 17] = [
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
    // ミロカロス
    (30249, &[], "ヒンバス"),
    (37398, &[], "ヒンバス"),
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
const RENEWED_TEXTS: [(&str, &str, &str); 10] = [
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
        "エネルギーリサイクル",
        "自分のトラッシュから基本エネルギーを5枚選び、相手に見せてから、山札にもどす。そして山札を切る。",
        "自分のトラッシュから基本エネルギーを5枚まで選び、相手に見せて、山札にもどして切る。",
    ),
    (
        "ともだちてちょう",
        "自分のトラッシュからサポートを2枚選び、相手に見せてから、山札にもどす。そして山札を切る。",
        "自分のトラッシュからサポートを2枚まで選び、相手に見せて、山札にもどして切る。",
    ),
    (
        "せいなるはい",
        "自分のトラッシュからポケモンを5枚選び、相手に見せてから、山札にもどす。そして山札を切る。",
        "自分のトラッシュからポケモンを5枚まで選び、相手に見せて、山札にもどして切る。",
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

/// 1 枚の効果文が、2 つの文に分かれているカード。
const SPLIT_TEXTS: [u32; 9] = [
    // ファーストチケット
    27854, // 上下の向きで働く効果が変わるスタジアム。パラレルシティ、リバースバレー、カオスタワー
    31367, 33711, 33839, 49631, 31551, 33713, 33841, 31812,
];

/// トレーナーズの種類。カードの ID、索引の値、カードの値。エスケープボード（ほかの刷りはポケモンのどうぐ）。
const TRAINER_KINDS: [(u32, TrainerKind, TrainerKind); 1] =
    [(36966, TrainerKind::Item, TrainerKind::Tool)];

/// 詳細に無い特別なルールの文。
const MISSING_RULES: [(u32, &str); 3] = [
    // ピカチュウVMAX
    (
        41152,
        "ポケモンVMAXがきぜつしたとき、相手はサイドを3枚とる。",
    ),
    // デデンネGX
    (42905, "ポケモンGXがきぜつしたとき、相手はサイドを2枚とる。"),
    // MサーナイトEX（ほかの刷りにはある）
    (50732, "M進化ポケモンになったとき、自分の番は終わる。"),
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

/// `id` のポケモンの、公式データに無い 2 つ目のタイプ。`listed` は公式データのタイプ。
pub(crate) fn second_type(id: u32, listed: &str) -> Option<EnergyType> {
    SECOND_TYPES
        .iter()
        .find(|&&(card, first, _)| (card, first) == (id, listed))
        .map(|&(_, _, second)| second)
}

/// `id` のポケモンの、特性の欄に無い古代能力の名前と効果文。
pub(crate) fn ancient_trait(id: u32) -> Option<(&'static str, &'static str)> {
    ANCIENT_TRAITS
        .iter()
        .find(|&&(card, ..)| card == id)
        .map(|&(_, name, text)| (name, text))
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

/// `id` のカードの抵抗力のタイプと値。公式データが正しいカードなら `None`。
pub(crate) fn resistance(id: u32) -> Option<(&'static str, &'static str)> {
    let found = RESISTANCES.iter().find(|&&(card, _, _)| card == id);
    found.map(|&(_, energy_type, value)| (energy_type, value))
}

/// `id` のカードの、別のポケモンの値になっている弱点、抵抗力、にげるエネルギーを直す。
pub(crate) fn fix_stats(id: u32, text: &mut CardText) {
    let is_of = |value: &Option<Option<TypeValue>>, code: &str| {
        let value = value.as_ref().and_then(Option::as_ref);
        value.is_some_and(|value| value.energy_type == code)
    };
    let found = WRONG_STATS.iter().find(|&&(card, ..)| card == id);
    if let Some(&(_, weakness, retreat)) = found
        && is_of(&text.weakness, "dark")
        && is_of(&text.resistance, "fighting")
    {
        text.weakness = Some(weakness.map(|(energy_type, value)| TypeValue {
            energy_type: energy_type.to_owned(),
            value: value.to_owned(),
        }));
        text.resistance = Some(None);
        text.retreat = Some(retreat);
    }
}

/// `id` のカードが、ほかの刷りとタイプや弱点などが違うことを、画像で確かめてあるか。
pub(crate) fn is_different_print(id: u32) -> bool {
    let mut prints = DIFFERENT_PRINTS.iter();
    prints.any(|(_, ids)| ids.contains(&id))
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
    ability_text(id, &listed)
}

/// 特性の効果文 `listed` を、`id` のカードの表記にする。括弧は公式の表記のままにする。
pub(crate) fn ability_text(id: u32, listed: &str) -> String {
    match TEXTS.iter().find(|&&(card, _, _)| card == id) {
        Some((_, wrong, "")) => listed.strip_suffix(wrong).unwrap_or(listed).to_owned(),
        Some((_, wrong, printed)) => listed.replace(wrong, printed),
        None => listed.to_owned(),
    }
}

/// ソウルリンクの効果文に、抜けているM進化のマークを足す。カードの画像（ライボルト、ボスゴドラ）と、マークのある
/// 刷り（サーナイト 37423、レックウザ 37424）で確かめた。たねポケモンに「なる」ことは無いので、ほかの読み方は無い。
pub(crate) fn soul_link(text: String) -> String {
    let into = text
        .strip_prefix("このカードをつけているポケモンが「")
        .and_then(|rest| rest.strip_suffix("EX」になっても、自分の番は終わらない。"));
    match into {
        Some(name) if !name.starts_with('M') && !name.starts_with("ゲンシ") => {
            text.replacen('「', "「M", 1)
        }
        Some(_) | None => text,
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
        assert_eq!(resistance(35765), Some(("steel", "－20")));
        assert_eq!(resistance(1), None);
        let stats = |id, weakness: &str| {
            let mut text: CardText = serde_json::from_value(serde_json::json!({
                "weakness": {"type": weakness, "value": "×2"},
                "resistance": {"type": "fighting", "value": "－30"},
                "retreat": 2,
            }))
            .unwrap();
            fix_stats(id, &mut text);
            let weakness = text.weakness.flatten().map(|weakness| weakness.energy_type);
            (weakness, text.resistance.flatten().is_some(), text.retreat)
        };
        assert_eq!(stats(44842, "dark"), (None, false, Some(1)));
        let fixed = (Some("steel".to_owned()), false, Some(1));
        assert_eq!(stats(45397, "dark"), fixed);
        let listed = |code: &str| (Some(code.to_owned()), true, Some(2));
        assert_eq!(stats(45397, "steel"), listed("steel"));
        assert_eq!(stats(1, "dark"), listed("dark"));
        assert_eq!(text(37610, "0"), "");
        assert_eq!(text(37610, "30ダメージ。"), "30ダメージ。");
        let fixed = "自分の山札からたねポケモンを1枚選び、";
        assert_eq!(text(38118, "自分の山札からポケモンを1枚選び、"), fixed);
        assert_eq!(text(38118, fixed), fixed);
        assert_eq!(text(1, "｢A｣[B]"), "「A」［B］");
        assert_eq!(stage(38073, ""), "たね");
        assert_eq!(stage(38073, "1進化"), "1進化");
        assert_eq!(stage(1, ""), "");
        let link = |name: &str| {
            format!(
                "このカードをつけているポケモンが「{name}EX」になっても、自分の番は終わらない。"
            )
        };
        assert_eq!(soul_link(link("ライボルト")), link("Mライボルト"));
        assert_eq!(soul_link(link("Mサーナイト")), link("Mサーナイト"));
        assert_eq!(
            soul_link(link("ゲンシグラードン")),
            link("ゲンシグラードン")
        );
        assert_eq!(soul_link(fixed.to_owned()), fixed);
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
