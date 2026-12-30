//! 公式データから基本データを作る。
//!
//! 対象は BW 期より後のカードのうち、使える進化段階（たね、1 進化、2 進化など）の
//! ポケモン、エネルギー、トレーナーズ。対象外のカードは理由ごとに数え、対象のカードで項目が
//! 足りないか矛盾するものはエラーにする。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ptcg_engine::CardId;

use crate::corrections;
use crate::groups::{
    SearchGroups, Searched, break_evolves_from, energy_tags, missing_from_name, pokemon_tags,
    rule_groups, split_search_only, trainer_tags,
};
use crate::input::{
    CardText, Detail, Evolution, Evolutions, Index, IndexCard, Records, Regulations, TextAbility,
    TextAttack, Texts, TypeValue, record,
};
use ptcg_cards::{
    AncientTrait, BasicEnergy, CardData, CardTag, CardTags, CardTagsError, Damage, DamageMark,
    EnergyType, Fossil, Hp, Pokemon, PokemonAbility, PokemonAttack, PrizeCount, Regulation,
    Resistance, RetreatCost, SpecialEnergy, Stage, Trainer, TrainerKind, Weakness,
    WeaknessModifier, owner_id,
};

/// 読める `evolutions.json` の版。
const EVOLUTIONS_VERSION: u32 = 1;

/// BW 期のエキスパンション。
const BLACK_WHITE_SETS: [&str; 47] = [
    "HSt", "HSp", "HSm", "BW1-Bb", "BW1-Bw", "BWP", "BKv", "BKt", "BKc", "BTV", "BW2-B", "BW3-Bp",
    "BW3-Bh", "BKR", "BKZ", "BGSt", "BGSv", "HSPt", "HSPp", "HSPm", "BW4-B", "DS", "BW5-Brz",
    "BW5-Brn", "SZD", "GBR", "KLD", "HSZt", "HSZp", "HSZm", "BW6-Bf", "BW6-Bc", "BW7-B", "PPD",
    "MDB", "BKB", "BKW", "PBG", "WAK", "BW8-Brf", "BW8-Brn", "SC", "KK", "BW9-B", "MG_pcgbw",
    "BW10-B", "BW",
];

/// XY 期のエキスパンション。
const XY_SETS: [&str; 42] = [
    "HXY", "XY1-Bx", "XY1-By", "XYP", "X30", "Y30", "XY2", "XYA", "XY3", "XY4", "XYB", "XYC",
    "XY5-Bg", "XY5-Bt", "CP1", "XY6-B", "XYD", "XY7-B", "CP2", "XYE", "MMB-P", "MMB-S", "XY8-Bb",
    "XY8-Br", "SNPr", "SNPo", "XYF", "XY9-B", "CP3", "20th", "XY10-B", "XYG", "XYH", "CP4",
    "XY11-Bb", "XY11-Br", "CP5", "CP6", "XY", "XY6", "XY7", "XY-P",
];

/// `M` で始まるが、BW 期より前のエキスパンション。
const OLD_M_SET: &str = "MPS08";

/// 25 周年の、前の期のカードの再録。元の期のカードと同じく扱う。
const REPRINT_SET: &str = "S8a-P";

/// どの期の印刷にも属さない、基本エネルギーの一覧。
const BASIC_ENERGY_SET: &str = "ENE";

/// まだ扱わない進化段階。対象外として数える。
const UNSUPPORTED_STAGES: [&str; 1] = ["レベルアップ"];

/// 公式のページが、枝分かれする系統の進化元をどちらも書くポケモンと、カードに書かれている進化元。
/// ドクケイルとヌメルゴンは公式 Q&A（ドクケイル「ハザードしんか」、ヌメルゴン「スリップトリップ」）。
/// アゲハントとヒスイ ヌメルゴンは、それぞれの系統の残りの枝。
const BRANCHED_EVOLUTIONS: [(&str, &str); 4] = [
    ("アゲハント", "カラサリス"),
    ("ドクケイル", "マユルド"),
    ("ヌメルゴン", "ヌメイル"),
    ("ヒスイ ヌメルゴン", "ヒスイ ヌメイル"),
];

/// 索引の `tk` のうち、トレーナーズの種類のコード。
const TRAINER_KIND_CODES: [(&str, TrainerKind); 4] = [
    ("tr", TrainerKind::Item),
    ("sp", TrainerKind::Supporter),
    ("st", TrainerKind::Stadium),
    ("tool", TrainerKind::Tool),
];

/// 索引の `tk` の、ACE SPEC のトレーナーズのコード。
const ACE_SPEC_CODE: &str = "ace";

/// 索引の `tk` の、特殊エネルギーのコードと、そのうちの ACE SPEC のコード。
const SPECIAL_ENERGY_CODE: &str = "esp";
const ACE_SPEC_ENERGY_CODE: &str = "eace";

/// 何種類かを組み合わせて出すカードで、2 種類目からの ID を作るために、公式のカード ID に種類の順番の数だけ足す値。
/// 公式のカード ID はこれより小さい。
const PART_ID_OFFSET: u32 = 1 << 16;
/// ポケモンV-UNION の種類。「左上」「右上」「左下」「右下」の順（公式 Q&A のピカチュウV-UNION）。
const V_UNION_PARTS: u32 = 4;

/// 古い刷りで、GX ワザに付いている節。使える回数は、VSTAR パワーと同じく、注記から決まる。
const GX_SECTION: &str = "GXワザ";
/// GX ワザの、終わりの注記。
const GX_NOTE: &str = "［対戦中、自分はGXワザを1回しか使えない。］";
/// TAG TEAM の GX ワザの、コストの終わりにある「＋」のアイコン。
const EXTRA_COST_ICON: &str = "plus";
const VSTAR_SECTION: &str = "VSTARパワー";
/// 特性の欄に入っている、古代能力の節。
const ANCIENT_TRAIT_SECTION: &str = "古代能力";
/// VSTAR パワーのワザか特性の、終わりの注記。使える回数は、効果の登録がこの文から決める。
const VSTAR_NOTE: &str = "［対戦中、自分はVSTARパワーを1回しか使えない。］";
/// VSTAR パワーを持つどうぐの文。ワザか特性の効果文の始めに書かれているカードもある。
const VSTAR_HOLDER: &str = "このカードをつけている「ポケモンV」は、このVSTARパワーを使える。";

/// 種類ごとのルールの文が始まる言葉。効果文がこれで始まることは無い。
const KIND_RULE_PREFIXES: [&str; 4] = [
    "グッズは、",
    "サポートは、",
    "スタジアムは、",
    "ポケモンのどうぐは、",
];

/// 生成の結果。
#[derive(Debug, Default)]
pub(crate) struct Report {
    /// ID の昇順。
    pub(crate) cards: Vec<CardData>,
    pub(crate) skipped: BTreeMap<SkipReason, usize>,
    pub(crate) errors: Vec<CardError>,
    /// 同じカードの別の刷りからレギュレーションを写した枚数。
    pub(crate) inherited_regulations: usize,
    /// 名前、HP、ワザが同じなのに、タイプや弱点などが違うポケモンの説明。
    pub(crate) differing_prints: Vec<String>,
}

/// 対象外として生成しなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum SkipReason {
    /// BW 期より前のカード
    OtherEra,
    /// レベルアップなど、まだ扱わない進化段階
    UnsupportedStage,
}

impl fmt::Display for SkipReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            SkipReason::OtherEra => "BW 期より前",
            SkipReason::UnsupportedStage => "まだ扱わない進化段階（レベルアップなど）",
        };
        f.write_str(text)
    }
}

/// 入力のファイル全体に関わるエラー。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum InputError {
    UnsupportedEvolutionsVersion(u32),
    DuplicateCardId(CardId),
    /// 索引の `grp` に、この区分のカードが 1 枚も無い
    MissingGroup(&'static str),
    /// 索引の `grp` に、知らない区分がある
    UnknownGroup(String),
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputError::UnsupportedEvolutionsVersion(v) => {
                write!(
                    f,
                    "evolutions.json の版 {v} は読めない（{EVOLUTIONS_VERSION} だけ）"
                )
            }
            InputError::DuplicateCardId(id) => write!(f, "索引でカード ID {} が重複している", id.0),
            InputError::MissingGroup(code) => write!(
                f,
                "索引の grp に {code} のカードが無い（ptcg-ai-toolkit の build_card_tags.py で取り直す）"
            ),
            InputError::UnknownGroup(code) => write!(
                f,
                "索引の grp に知らない区分 {code} がある（carddata の SEARCH_GROUPS に足す）"
            ),
        }
    }
}

impl std::error::Error for InputError {}

/// 1 枚のカードのエラー。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CardError {
    pub(crate) id: CardId,
    pub(crate) name: String,
    pub(crate) kind: CardErrorKind,
}

impl fmt::Display for CardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.id.0, self.name, self.kind)
    }
}

/// 1 枚のカードで、項目が足りないか矛盾していること。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CardErrorKind {
    /// 画像ファイル名から大分類が決まらない
    UnknownCategory(String),
    /// 名前に、文字に直せないタグが残る
    UnknownMarkupInName,
    /// `基本` で始まり `エネルギー` で終わるが、タイプが分からない
    UnknownBasicEnergy,
    MissingDetail,
    /// 詳細の形が違う
    InvalidDetail(String),
    /// 詳細が空なのに、基本エネルギーの名前でない
    EmptyDetail,
    UnknownStage(String),
    UnknownType(String),
    InvalidHp(u32),
    MissingText,
    /// 効果文のデータの形が違う（項目が無いなど）
    InvalidText(String),
    MissingWeakness,
    MissingResistance,
    MissingRetreat,
    InvalidWeakness(String),
    InvalidResistance(String),
    /// GX ワザなど、M1 で扱わない節のワザ
    UnsupportedAttackSection(String),
    /// ポケパワーなど、特性でない節
    UnsupportedAbilitySection(String),
    /// 索引の詳細と効果文のデータで、特性の名前が違う
    AbilitiesMismatch,
    /// 古代能力の欄が 1 つでないか、カード検索の区分と食い違う
    AncientTraitMismatch,
    /// 2 つ目のタイプ（[`corrections::second_type`]）が、カード検索の区分と食い違う
    SecondTypeMismatch,
    /// 進化段階とルールの文の、片方だけがポケモンV-UNION
    VUnionMismatch,
    UnknownCostIcon(String),
    /// コストの欄にアイコンが無い。エネルギーが要らないワザは void のアイコンを持つ
    EmptyCost,
    /// コストに「＋」があるのに、効果文に「追加で〜なら」が無い
    ExtraCostWithoutText,
    InvalidDamage(String),
    /// 索引の詳細と効果文のデータで、ワザの名前かダメージが違う
    AttacksMismatch,
    /// ワザも特性も無い
    NoAttacksOrAbilities,
    /// 進化の系統の形が違う
    InvalidEvolution(String),
    /// たねなのに進化元がある
    BasicWithEvolvesFrom,
    MissingEvolvesFrom,
    /// 公式のページから進化元が 1 つに決まらない
    AmbiguousEvolvesFrom(Vec<String>),
    /// 進化元が、系統の中で進化段階の 1 つ下の段に無い
    EvolvesFromNotInLine(String),
    /// 進化元の名前のカードが、出力するカードに無い
    UnresolvedEvolvesFrom(String),
    /// 特別なルールのとられるサイドの枚数が読めない
    InvalidPrizeRule(String),
    /// 特別なルールに、とられるサイドの枚数が違う文が 2 つ以上ある
    ConflictingPrizeRules(Vec<u8>),
    /// 特別なルールが無く、名前からはメガシンカ ex か、名前が「メガ」で始まるポケモン ex か決まらない
    AmbiguousPrizeCount,
    /// 索引の `alt` の代表のカード ID の形が違う
    InvalidAlt(String),
    /// 索引の `tk` に、トレーナーズの種類が無い
    MissingTrainerKind,
    /// 索引の `tk` で、トレーナーズの種類が 2 つ以上ある
    ConflictingTrainerKinds(Vec<TrainerKind>),
    /// 種類ごとのルールの文に見えるが、そのカードの種類の文として知らない文
    UnknownTrainerRule(String),
    /// 索引の `tk` の ACE SPEC と、特別なルールの ACE SPEC の文が食い違う
    AceSpecMismatch,
    /// ルールの文を除くと、効果文が無い
    MissingTrainerText,
    /// 化石ではないトレーナーズに特性があるか、化石の文から HP とタイプを読めない
    InvalidFossil,
    /// どうぐではないトレーナーズに、ワザがある
    TrainerWithAttacks,
    /// ルールの文を除くと、効果文が 2 つ以上ある
    MultipleTrainerTexts,
    /// テラスタル以外の、分からない注記
    UnknownNote(String),
    /// 特別なルールの、知らない文
    UnknownRule(String),
    /// 特別なルールの文が表す区分なのに、カード検索の区分に無い
    NotInSearch(CardTag),
    /// カード検索の区分なのに、それを表す特別なルールの文が無い
    NotPrinted(CardTag),
    /// 名前の形から分かる区分が無い
    NotInName(CardTag),
    /// カードの種類に付かない区分
    MisplacedGroup(CardTag),
    /// 区分どうしの含みを満たさない
    InvalidTags(CardTagsError),
    /// 「古代」と「未来」の両方に入っている
    ConflictingLabels,
    /// 同じエキスパンションの同じカードなのに、カード検索の区分が違う
    SearchMismatch(CardId),
    /// 索引の `tk` に、特殊エネルギーとして載っていない
    NotListedAsSpecialEnergy,
    /// ワザか特性を持つエネルギー
    EnergyWithAttacksOrAbilities,
    /// 特殊エネルギーの効果文が、何個ぶんのエネルギーとして働くかを決めていない
    NoEnergyInText(String),
    /// 効果文の「●●のポケモン」の持ち主が、知らない持ち主
    UnknownOwner(String),
}

impl fmt::Display for CardErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CardErrorKind::UnknownCategory(file) => {
                write!(f, "大分類が分からない画像ファイル名 {file}")
            }
            CardErrorKind::UnknownMarkupInName => f.write_str("名前に文字に直せないタグがある"),
            CardErrorKind::UnknownBasicEnergy => f.write_str("基本エネルギーのタイプが分からない"),
            CardErrorKind::MissingDetail => f.write_str("索引に詳細（det）が無い"),
            CardErrorKind::InvalidDetail(e) => write!(f, "詳細（det）の形が違う: {e}"),
            CardErrorKind::EmptyDetail => f.write_str("詳細（det）が空"),
            CardErrorKind::UnknownStage(s) => write!(f, "分からない進化段階 {s:?}"),
            CardErrorKind::UnknownType(t) => write!(f, "分からないタイプ {t:?}"),
            CardErrorKind::InvalidHp(hp) => write!(f, "HP が不正 {hp}"),
            CardErrorKind::MissingText => f.write_str("効果文のデータが無い"),
            CardErrorKind::InvalidText(e) => write!(f, "効果文のデータの形が違う: {e}"),
            CardErrorKind::MissingWeakness => f.write_str("弱点の項目が無い"),
            CardErrorKind::MissingResistance => f.write_str("抵抗力の項目が無い"),
            CardErrorKind::MissingRetreat => f.write_str("にげるの項目が無い"),
            CardErrorKind::InvalidWeakness(v) => write!(f, "弱点の値が読めない {v:?}"),
            CardErrorKind::InvalidResistance(v) => write!(f, "抵抗力の値が読めない {v:?}"),
            CardErrorKind::UnsupportedAttackSection(s) => write!(f, "M1 で扱わないワザの節 {s:?}"),
            CardErrorKind::UnsupportedAbilitySection(s) => write!(f, "特性でない節 {s:?}"),
            CardErrorKind::AncientTraitMismatch => {
                f.write_str("古代能力の欄が 1 つでないか、カード検索の区分と食い違う")
            }
            CardErrorKind::VUnionMismatch => {
                f.write_str("進化段階とルールの文の、片方だけがポケモンV-UNION")
            }
            CardErrorKind::SecondTypeMismatch => f.write_str(
                "2 つ目のタイプがカード検索の区分と食い違う（corrections の SECOND_TYPES に足す）",
            ),
            CardErrorKind::AbilitiesMismatch => f.write_str("詳細と効果文のデータで特性が違う"),
            CardErrorKind::UnknownCostIcon(c) => write!(f, "分からないコストのアイコン {c:?}"),
            CardErrorKind::EmptyCost => f.write_str("コストのアイコンが無い"),
            CardErrorKind::ExtraCostWithoutText => {
                f.write_str("コストに「＋」があるのに、効果文に「追加で」が無い")
            }
            CardErrorKind::InvalidDamage(d) => write!(f, "ダメージが読めない {d:?}"),
            CardErrorKind::AttacksMismatch => f.write_str("詳細と効果文のデータでワザが違う"),
            CardErrorKind::NoAttacksOrAbilities => f.write_str("ワザも特性も無い"),
            CardErrorKind::InvalidEvolution(e) => write!(f, "進化の系統の形が違う: {e}"),
            CardErrorKind::BasicWithEvolvesFrom => f.write_str("たねなのに進化元がある"),
            CardErrorKind::MissingEvolvesFrom => f.write_str("進化元が無い"),
            CardErrorKind::AmbiguousEvolvesFrom(names) => {
                write!(f, "進化元が 1 つに決まらない {names:?}")
            }
            CardErrorKind::EvolvesFromNotInLine(name) => {
                write!(f, "進化元 {name} が系統の 1 つ下の段に無い")
            }
            CardErrorKind::UnresolvedEvolvesFrom(name) => {
                write!(f, "進化元 {name} が出力するカードに無い")
            }
            CardErrorKind::InvalidPrizeRule(rule) => {
                write!(f, "特別なルールのサイドの枚数が読めない {rule:?}")
            }
            CardErrorKind::ConflictingPrizeRules(counts) => {
                write!(f, "特別なルールのサイドの枚数が食い違う {counts:?}")
            }
            CardErrorKind::AmbiguousPrizeCount => {
                f.write_str("特別なルールが無く、名前からサイドの枚数が決まらない")
            }
            CardErrorKind::InvalidAlt(e) => write!(f, "別の刷り（alt）の形が違う: {e}"),
            CardErrorKind::MissingTrainerKind => f.write_str("索引にトレーナーズの種類が無い"),
            CardErrorKind::ConflictingTrainerKinds(kinds) => {
                write!(f, "トレーナーズの種類が 1 つに決まらない {kinds:?}")
            }
            CardErrorKind::UnknownTrainerRule(rule) => write!(f, "知らないルールの文 {rule:?}"),
            CardErrorKind::AceSpecMismatch => {
                f.write_str("索引と特別なルールで ACE SPEC かどうかが違う")
            }
            CardErrorKind::InvalidFossil => {
                f.write_str("化石の文と特性が合わないか、HP とタイプを読めない")
            }
            CardErrorKind::TrainerWithAttacks => {
                f.write_str("どうぐではないトレーナーズにワザがある")
            }
            CardErrorKind::MissingTrainerText => f.write_str("トレーナーズの効果文が無い"),
            CardErrorKind::MultipleTrainerTexts => {
                f.write_str("トレーナーズの効果文が 2 つ以上ある")
            }
            CardErrorKind::UnknownNote(note) => write!(f, "分からない注記 {note:?}"),
            CardErrorKind::UnknownRule(rule) => write!(f, "知らない特別なルール {rule:?}"),
            CardErrorKind::NotInSearch(tag) => write!(
                f,
                "特別なルールでは {tag:?} なのに、カード検索（grp）の区分に無い"
            ),
            CardErrorKind::NotPrinted(tag) => write!(
                f,
                "カード検索（grp）の区分は {tag:?} なのに、特別なルールの文が無い"
            ),
            CardErrorKind::NotInName(tag) => {
                write!(f, "名前からは {tag:?} なのに、その区分が無い")
            }
            CardErrorKind::MisplacedGroup(tag) => {
                write!(f, "区分 {tag:?} は、この種類のカードに付かない")
            }
            CardErrorKind::InvalidTags(e) => write!(f, "区分の組が正しくない: {e}"),
            CardErrorKind::ConflictingLabels => f.write_str("「古代」と「未来」の両方に入っている"),
            CardErrorKind::SearchMismatch(other) => {
                write!(f, "同じカードの ID {} とカード検索の区分が違う", other.0)
            }
            CardErrorKind::NotListedAsSpecialEnergy => {
                f.write_str("索引に特殊エネルギーとして載っていない")
            }
            CardErrorKind::EnergyWithAttacksOrAbilities => {
                f.write_str("エネルギーなのにワザか特性がある")
            }
            CardErrorKind::NoEnergyInText(text) => {
                write!(f, "何個ぶんのエネルギーとして働くか分からない {text:?}")
            }
            CardErrorKind::UnknownOwner(owner) => {
                write!(
                    f,
                    "効果文の「{owner}のポケモン」が、知らない持ち主（ptcg-cards の OWNERS に足す）"
                )
            }
        }
    }
}

/// 1 枚を処理した結果。
enum Outcome {
    Card(Box<CardData>),
    Skipped(SkipReason),
}

/// 4 つの入力から基本データを作る。カードごとのエラーは `Report::errors` に集める。
///
/// # Errors
///
/// `evolutions.json` の版が読めないものか、索引のカード ID が重複しているか、索引の区分の
/// 一覧が欠けているか、知らない区分があるとき。
pub(crate) fn generate(
    index: &Index,
    texts: &Texts,
    evolutions: &Evolutions,
    regulations: &Regulations,
) -> Result<Report, InputError> {
    if evolutions.v != EVOLUTIONS_VERSION {
        return Err(InputError::UnsupportedEvolutionsVersion(evolutions.v));
    }
    let mut ids: Vec<u32> = index.cards.iter().map(|c| c.0).collect();
    ids.sort_unstable();
    for pair in ids.windows(2) {
        if let [a, b] = pair
            && a == b
        {
            return Err(InputError::DuplicateCardId(CardId(*a)));
        }
    }

    let sources = Sources {
        index,
        texts: &texts.cards,
        evolutions: &evolutions.cards,
        regulations: regulations_by_card(regulations),
        trainer_tags: trainer_tags_by_card(&index.tk),
        groups: SearchGroups::new(&index.grp)?,
    };
    let mut report = Report::default();
    for card in &index.cards {
        match sources.convert(card) {
            Ok(Outcome::Card(data)) => report.cards.push(*data),
            Ok(Outcome::Skipped(reason)) => *report.skipped.entry(reason).or_default() += 1,
            Err(kind) => report.errors.push(CardError {
                id: CardId(card.0),
                name: clean_name(&card.1).unwrap_or_else(|_| card.1.clone()),
                kind,
            }),
        }
    }
    copy_search_groups(&mut report, &index.alt);
    tag_untagged_set(&mut report.cards);
    check_names(&mut report);
    drop_unresolved_evolutions(&mut report);
    report.inherited_regulations = inherit_regulations(&mut report.cards);
    add_other_parts(&mut report.cards);
    report.cards.sort_by_key(CardData::id);
    report.differing_prints = differing_prints(&report.cards);
    report.errors.sort_by_key(|e| e.id);
    Ok(report)
}

/// 刷りの違いを比べる値。1 つの項目の名前と、カードごとの値。
type Compared = (&'static str, fn(&Pokemon) -> String);

/// 名前、HP、ワザ（名前、エネルギー、ダメージ）が同じなのに、タイプや弱点などが違うポケモンの説明。`cards` は ID の昇順。
///
/// 公式データの欠けに気づくため。画像で確かめたカード（[`corrections::is_different_print`]）は比べない。
fn differing_prints(cards: &[CardData]) -> Vec<String> {
    const COMPARED: [Compared; 6] = [
        ("タイプ", |p| format!("{:?}", p.pokemon_type)),
        ("2 つ目のタイプ", |p| format!("{:?}", p.second_type)),
        ("弱点", |p| format!("{:?}", p.weakness)),
        ("抵抗力", |p| format!("{:?}", p.resistance)),
        ("にげるエネルギー", |p| format!("{:?}", p.retreat)),
        ("古代能力", |p| {
            format!("{:?}", p.ancient_trait.is_some())
        }),
    ];
    let mut prints: BTreeMap<_, Vec<&Pokemon>> = BTreeMap::new();
    for card in cards {
        let CardData::Pokemon(p) = card else {
            continue;
        };
        if corrections::is_different_print(p.id.0) {
            continue;
        }
        let attacks = p.attacks.iter();
        let attacks: Vec<_> = attacks
            .map(|a| format!("{} {:?} {:?}", a.name, a.cost, a.damage))
            .collect();
        let same = prints.entry((p.name.as_str(), p.hp, attacks)).or_default();
        same.push(p);
    }
    let mut found = Vec::new();
    for ((name, ..), prints) in &prints {
        for (item, value) in COMPARED {
            let mut values: BTreeMap<String, Vec<u32>> = BTreeMap::new();
            for print in prints {
                values.entry(value(print)).or_default().push(print.id.0);
            }
            if values.len() > 1 {
                found.push(format!("{name} の{item}: {values:?}"));
            }
        }
    }
    found
}

/// 何種類かを組み合わせて出すスタジアムとポケモンの、ほかの種類を足す。公式のデータではすべての種類が 1 つの ID で、
/// 名前、効果文、レギュレーションも同じ。
fn add_other_parts(cards: &mut Vec<CardData>) {
    let others = |card: &CardData| match card {
        CardData::Trainer(t) => Vec::from_iter(t.stadium_partner.map(|partner| {
            CardData::Trainer(Trainer {
                id: partner,
                stadium_partner: Some(t.id),
                ..t.clone()
            })
        })),
        CardData::Pokemon(p) => {
            let others = p.union_parts.iter().filter(|&&part| part != p.id);
            let part = |&id| CardData::Pokemon(Pokemon { id, ..p.clone() });
            others.map(part).collect()
        }
        CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) => Vec::new(),
    };
    let added: Vec<CardData> = cards.iter().flat_map(others).collect();
    cards.extend(added);
}

/// カード検索だけで分かる区分、カードの ID、刷りごとの項目とその区分を除いたデータ。
type Grouped<'a> = (&'a [CardTag], CardId, &'a CardData);

/// 検索に出てこない別の刷り（索引の `alt`）に、同じエキスパンションでデータが同じカードの、カード検索だけで
/// 分かる区分を写す。検索に出てくるのに区分が違うカードは、エラーにして除く。
///
/// `alt` の代表は、名前だけが同じ別のカードのことがある（MC のコライドンex）ので使わない。
fn copy_search_groups(report: &mut Report, alt: &Records) {
    let split: Vec<(Vec<CardTag>, CardData)> = report
        .cards
        .iter()
        .map(|card| {
            let (own, rest) = split_search_only(card);
            let mut plain = without_printing_fields(card);
            set_tags(&mut plain, rest);
            (own, plain)
        })
        .collect();
    let mut grouped: BTreeMap<&str, Vec<Grouped<'_>>> = BTreeMap::new();
    for (card, (own, plain)) in report.cards.iter().zip(&split) {
        if !own.is_empty() {
            let printed = grouped.entry(plain.expansion()).or_default();
            printed.push((own, card.id(), plain));
        }
    }
    let mut kept = Vec::with_capacity(report.cards.len());
    for (mut card, (own, plain)) in std::mem::take(&mut report.cards).into_iter().zip(&split) {
        let other = grouped
            .get(plain.expansion())
            .into_iter()
            .flatten()
            .find(|(groups, _, same)| *same == plain && groups != own);
        if let Some(&(groups, other, _)) = other {
            if !own.is_empty() || !alt.contains_key(&card.id().0.to_string()) {
                report.errors.push(CardError {
                    id: card.id(),
                    name: card.name().to_owned(),
                    kind: CardErrorKind::SearchMismatch(other),
                });
                continue;
            }
            let all = plain.tags().iter().chain(groups.iter().copied());
            set_tags(&mut card, all);
        }
        kept.push(card);
    }
    report.cards = kept;
}

/// カード検索に区分が出てこないエキスパンション（[`corrections::UNTAGGED_SET`]）のカードに、データが同じ
/// ほかのエキスパンションのカードの区分を写す。
fn tag_untagged_set(cards: &mut [CardData]) {
    let bare = |card: &CardData| {
        let (own, rest) = split_search_only(card);
        let mut plain = without_printing_fields(card);
        expansion_mut(&mut plain).clear();
        set_tags(&mut plain, rest);
        (own, plain)
    };
    let untagged = |card: &CardData| card.expansion() == corrections::UNTAGGED_SET;
    let mut tagged: BTreeMap<String, Vec<(Vec<CardTag>, CardData)>> = BTreeMap::new();
    for card in cards.iter().filter(|card| !untagged(card)) {
        let (own, plain) = bare(card);
        if !own.is_empty() {
            let same_name = tagged.entry(card.name().to_owned()).or_default();
            same_name.push((own, plain));
        }
    }
    for card in cards.iter_mut().filter(|card| untagged(card)) {
        let (own, plain) = bare(card);
        let same = tagged.get(card.name()).into_iter().flatten();
        let found = same.into_iter().find(|(_, other)| *other == plain);
        if let Some((groups, _)) = found.filter(|_| own.is_empty()) {
            let all: Vec<_> = plain.tags().iter().chain(groups.iter().copied()).collect();
            set_tags(card, all);
        }
    }
}

/// タグを取り替える。`tags` は、同じカードの正しい組から、ほかの区分に含まれない区分だけを出し入れした
/// ものなので、組は必ず正しい。
fn set_tags(card: &mut CardData, tags: impl IntoIterator<Item = CardTag>) {
    let tags = CardTags::new(tags).unwrap_or_else(|_| card.tags());
    match card {
        CardData::Pokemon(p) => p.tags = tags,
        CardData::Trainer(t) => t.tags = tags,
        CardData::SpecialEnergy(e) => e.tags = tags,
        CardData::BasicEnergy(_) => {}
    }
}

/// 名前の形から分かる区分が無いポケモンを、エラーにして除く。検索に出てこない刷りに区分を写したあとに行う。
fn check_names(report: &mut Report) {
    let errors = &mut report.errors;
    report.cards.retain(|card| {
        let CardData::Pokemon(p) = card else {
            return true;
        };
        let Some(tag) = missing_from_name(&p.name, p.tags) else {
            return true;
        };
        errors.push(CardError {
            id: p.id,
            name: p.name.clone(),
            kind: CardErrorKind::NotInName(tag),
        });
        false
    });
}

/// 進化元の名前のポケモンか化石が出力に無いポケモンを、エラーにして除く。
///
/// 除いたカードを進化元にするカードも解決できなくなるので、除くものが無くなるまで繰り返す。
fn drop_unresolved_evolutions(report: &mut Report) {
    loop {
        // 読み込み（CardDb）と同じく、進化元になれるのはポケモンと化石だけ
        let names: BTreeSet<String> = report
            .cards
            .iter()
            .filter_map(|c| match c {
                CardData::Pokemon(p) => Some(p.name.clone()),
                CardData::Trainer(t) => t.fossil.as_ref().map(|_| t.name.clone()),
                CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) => None,
            })
            .collect();
        let (kept, dropped): (Vec<_>, Vec<_>) = std::mem::take(&mut report.cards)
            .into_iter()
            .partition(|card| match card {
                CardData::Pokemon(p) => p.evolves_from.as_ref().is_none_or(|n| names.contains(n)),
                CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) | CardData::Trainer(_) => {
                    true
                }
            });
        report.cards = kept;
        if dropped.is_empty() {
            return;
        }
        for card in dropped {
            let CardData::Pokemon(p) = card else {
                continue;
            };
            report.errors.push(CardError {
                id: p.id,
                name: p.name,
                kind: CardErrorKind::UnresolvedEvolvesFrom(p.evolves_from.unwrap_or_default()),
            });
        }
    }
}

/// どのレギュレーションにも無いカードに、同じエキスパンションでデータが同じカードの
/// レギュレーションを写す。写した枚数を返す。
///
/// 公式の検索はイラストやレアリティだけが違う刷りを 1 枚にまとめるので、残りの刷りは
/// `regulations.json` に載らない。写し元のレギュレーションが食い違うときは写さない。
fn inherit_regulations(cards: &mut [CardData]) -> usize {
    let plain: Vec<CardData> = cards.iter().map(without_printing_fields).collect();
    let mut by_expansion: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, card) in cards.iter().enumerate() {
        by_expansion.entry(card.expansion()).or_default().push(i);
    }
    let mut inherited = Vec::new();
    for members in by_expansion.values() {
        for &i in members {
            if !regulations_of(cards, i).is_empty() {
                continue;
            }
            let mut found: Vec<&[Regulation]> = Vec::new();
            for &j in members {
                let source = regulations_of(cards, j);
                if !source.is_empty() && plain.get(j) == plain.get(i) && !found.contains(&source) {
                    found.push(source);
                }
            }
            if let [source] = found.as_slice() {
                inherited.push((i, source.to_vec()));
            }
        }
    }
    let count = inherited.len();
    for (i, regulations) in inherited {
        if let Some(card) = cards.get_mut(i) {
            *regulations_mut(card) = regulations;
        }
    }
    count
}

fn regulations_of(cards: &[CardData], i: usize) -> &[Regulation] {
    cards.get(i).map_or(&[], CardData::regulations)
}

fn regulations_mut(card: &mut CardData) -> &mut Vec<Regulation> {
    match card {
        CardData::Pokemon(p) => &mut p.regulations,
        CardData::BasicEnergy(e) => &mut e.regulations,
        CardData::SpecialEnergy(e) => &mut e.regulations,
        CardData::Trainer(t) => &mut t.regulations,
    }
}

fn expansion_mut(card: &mut CardData) -> &mut String {
    match card {
        CardData::Pokemon(p) => &mut p.expansion,
        CardData::BasicEnergy(e) => &mut e.expansion,
        CardData::SpecialEnergy(e) => &mut e.expansion,
        CardData::Trainer(t) => &mut t.expansion,
    }
}

/// 刷りごとの ID とレギュレーションを除いたデータ。
fn without_printing_fields(card: &CardData) -> CardData {
    let mut card = card.clone();
    regulations_mut(&mut card).clear();
    match &mut card {
        CardData::Pokemon(p) => {
            p.id = CardId(0);
            p.union_parts.fill(CardId(0));
        }
        CardData::BasicEnergy(e) => e.id = CardId(0),
        CardData::SpecialEnergy(e) => e.id = CardId(0),
        CardData::Trainer(t) => {
            t.id = CardId(0);
            t.stadium_partner = t.stadium_partner.map(|_| CardId(0));
        }
    }
    card
}

struct Sources<'a> {
    index: &'a Index,
    texts: &'a Records,
    evolutions: &'a Records,
    /// カード ID ごとの、使えるレギュレーション。昇順。
    regulations: BTreeMap<u32, Vec<Regulation>>,
    trainer_tags: BTreeMap<u32, TrainerTags>,
    groups: SearchGroups,
}

/// 索引の `tk` から分かる、トレーナーズ 1 枚の種類。
#[derive(Debug, Default)]
struct TrainerTags {
    /// 重複は無い。
    kinds: Vec<TrainerKind>,
    ace_spec: bool,
}

/// カード ID ごとの、トレーナーズの種類。特殊エネルギーのコードなど、ほかのコードは見ない。
fn trainer_tags_by_card(tk: &BTreeMap<String, Vec<u32>>) -> BTreeMap<u32, TrainerTags> {
    let mut by_card: BTreeMap<u32, TrainerTags> = BTreeMap::new();
    for (code, ids) in tk {
        let kind = TRAINER_KIND_CODES
            .iter()
            .find(|(c, _)| c == code)
            .map(|&(_, kind)| kind);
        if kind.is_none() && code != ACE_SPEC_CODE {
            continue;
        }
        for id in ids {
            let tags = by_card.entry(*id).or_default();
            match kind {
                Some(kind) if !tags.kinds.contains(&kind) => tags.kinds.push(kind),
                Some(_) => {}
                None => tags.ace_spec = true,
            }
        }
    }
    by_card
}

/// カード ID ごとの、使えるレギュレーション。
fn regulations_by_card(regulations: &Regulations) -> BTreeMap<u32, Vec<Regulation>> {
    let mut by_card: BTreeMap<u32, Vec<Regulation>> = BTreeMap::new();
    for (regulation, ids) in [
        (Regulation::Standard, &regulations.standard),
        (Regulation::Extra, &regulations.extra),
        (Regulation::HallOfFame, &regulations.hall),
    ] {
        for id in ids {
            let list = by_card.entry(*id).or_default();
            if !list.contains(&regulation) {
                list.push(regulation);
            }
        }
    }
    by_card
}

impl Sources<'_> {
    fn convert(&self, card: &IndexCard) -> Result<Outcome, CardErrorKind> {
        let IndexCard(raw_id, raw_name, set, file) = card;
        if !is_in_scope(set) {
            return Ok(Outcome::Skipped(SkipReason::OtherEra));
        }
        let id = CardId(*raw_id);
        let key = raw_id.to_string();
        let printing = Printing {
            expansion: set.clone(),
            regulations: self.regulations.get(raw_id).cloned().unwrap_or_default(),
        };
        let mut searched = (self.groups).of(*raw_id, self.index.alt.contains_key(&key));
        searched.tags.extend(corrections::missing_groups(*raw_id));
        if file.contains("_T_") {
            return self.trainer(id, &key, raw_name, printing, &searched);
        }
        // 基本エネルギーの名前はタグや文字参照を含まないので、索引の名前のまま見分ける
        if file.contains("_E_") {
            return match basic_energy_type(raw_name)? {
                Some(energy_type) => Ok(Outcome::Card(Box::new(basic_energy(
                    id,
                    raw_name,
                    energy_type,
                    printing,
                    &searched,
                )?))),
                None => self.special_energy(id, &key, raw_name, printing, &searched),
            };
        }
        if !file.contains("_P_") {
            return Err(CardErrorKind::UnknownCategory(file.clone()));
        }
        let detail: Detail = record(&self.index.det, &key)
            .ok_or(CardErrorKind::MissingDetail)?
            .map_err(|e| CardErrorKind::InvalidDetail(e.to_string()))?;
        // 一部の基本エネルギーは画像ファイル名が _P_ で、詳細が空になっている
        if detail.is_empty() {
            return match basic_energy_type(raw_name)? {
                Some(energy_type) => Ok(Outcome::Card(Box::new(basic_energy(
                    id,
                    raw_name,
                    energy_type,
                    printing,
                    &searched,
                )?))),
                None => Err(CardErrorKind::EmptyDetail),
            };
        }
        let name = clean_name(raw_name)?;
        let Some(stage) = parse_stage(corrections::stage(*raw_id, detail.stage()), &name)? else {
            return Ok(Outcome::Skipped(SkipReason::UnsupportedStage));
        };
        let mut text: CardText = record(self.texts, &key)
            .ok_or(CardErrorKind::MissingText)?
            .map_err(|e| CardErrorKind::InvalidText(e.to_string()))?;
        let missing = corrections::missing_rule(*raw_id);
        let missing = missing.filter(|missing| !text.rules.iter().any(|rule| rule == missing));
        text.rules.extend(missing.map(str::to_owned));
        if let Some((energy_type, value)) = corrections::resistance(*raw_id) {
            text.resistance = Some(Some(TypeValue {
                energy_type: energy_type.to_owned(),
                value: value.to_owned(),
            }));
        }
        corrections::fix_stats(*raw_id, &mut text);
        let misplaced = ability_in_rules(id, &mut text);
        let unlisted_trait = unlisted_trait(id, &mut text);
        let evolves_from = self.evolves_from(*raw_id, &name, stage, &text.rules)?;
        let prizes = prize_count(&name, &text.rules)?;
        check_owners(
            (text.attacks.iter().map(|a| &a.text)).chain(text.abilities.iter().map(|a| &a.text)),
        )?;
        let tags = pokemon_tags(&name, &text.rules, &text.notes, &searched)?;
        let (ancient_trait, mut abilities) = parse_abilities(id, &detail, &text.abilities)?;
        let ancient_trait = ancient_trait.or(unlisted_trait);
        if ancient_trait.is_some() != tags.contains(CardTag::AncientTrait) {
            return Err(CardErrorKind::AncientTraitMismatch);
        }
        let second_type = corrections::second_type(*raw_id, detail.pokemon_type());
        if second_type.is_some() != tags.contains(CardTag::DualType) {
            return Err(CardErrorKind::SecondTypeMismatch);
        }
        abilities.extend(unlisted_abilities(id, misplaced.as_slice())?);
        let mut attacks = parse_attacks(id, &detail, &text.attacks)?;
        // 古代能力がワザの欄に入っているカードがある
        attacks.retain(|attack| {
            let listed = ancient_trait.as_ref();
            listed.is_none_or(|listed| attack.text != listed.text)
        });
        if (stage == Stage::VUnion) != tags.contains(CardTag::VUnion) {
            return Err(CardErrorKind::VUnionMismatch);
        }
        let union_parts = if stage == Stage::VUnion {
            let offsets = (0..V_UNION_PARTS).map(|part| part.saturating_mul(PART_ID_OFFSET));
            let parts = offsets.map(|offset| CardId(id.0.saturating_add(offset)));
            parts.collect()
        } else {
            Vec::new()
        };
        let pokemon = Pokemon {
            id,
            name,
            expansion: printing.expansion,
            regulations: printing.regulations,
            stage,
            hp: parse_hp(detail.hp())?,
            pokemon_type: parse_type(detail.pokemon_type())?,
            second_type,
            weakness: parse_weakness(&text)?,
            resistance: parse_resistance(&text)?,
            retreat: RetreatCost(text.retreat.ok_or(CardErrorKind::MissingRetreat)?),
            ancient_trait,
            abilities,
            attacks,
            evolves_from,
            prizes,
            union_parts,
            tags,
        };
        Ok(Outcome::Card(Box::new(CardData::Pokemon(pokemon))))
    }

    /// トレーナーズ。種類は索引の `tk` から、効果文は効果文のデータから、種類ごとのルールの文を
    /// 除いて作る。
    fn trainer(
        &self,
        id: CardId,
        key: &str,
        raw_name: &str,
        printing: Printing,
        searched: &Searched,
    ) -> Result<Outcome, CardErrorKind> {
        let mut text: CardText = record(self.texts, key)
            .ok_or(CardErrorKind::MissingText)?
            .map_err(|e| CardErrorKind::InvalidText(e.to_string()))?;
        let misplaced = ability_in_rules(id, &mut text);
        text.abilities.extend(misplaced);
        split_vstar_holder(&mut text);
        let attacks =
            (text.attacks.iter().map(|a| parse_attack(id, a))).collect::<Result<Vec<_>, _>>()?;
        let abilities = unlisted_abilities(id, &text.abilities)?;
        // 別の刷りには tk が無いので、代表のカードの種類を使う
        let tags = match self.trainer_tags.get(&id.0) {
            Some(tags) => Some(tags),
            None => match record::<u32>(&self.index.alt, key) {
                Some(Ok(representative)) => self.trainer_tags.get(&representative),
                Some(Err(e)) => return Err(CardErrorKind::InvalidAlt(e.to_string())),
                None => None,
            },
        }
        .ok_or(CardErrorKind::MissingTrainerKind)?;
        let trainer_kind = match tags.kinds.as_slice() {
            [] => return Err(CardErrorKind::MissingTrainerKind),
            [kind] => corrections::trainer_kind(id.0, *kind),
            kinds => return Err(CardErrorKind::ConflictingTrainerKinds(kinds.to_vec())),
        };
        let name = clean_name(raw_name)?;
        let paired_rule = paired_rule(&name);
        let is_paired = trainer_kind == TrainerKind::Stadium
            && text.rules.iter().any(|rule| rule.trim() == paired_rule);
        let mut own_rules: Vec<&str> = kind_rules(trainer_kind).to_vec();
        if is_paired {
            own_rules.push(&paired_rule);
        }
        if trainer_kind == TrainerKind::Tool {
            // グッズのルールの文は、どうぐのルールの文に添えてあるときだけ除く
            own_rules.push(OLD_TOOL_RULE);
            if searched.tags.contains(&CardTag::FlareGear) {
                own_rules.push(FLARE_GEAR_RULE);
            }
            let mut sentences = text.texts.iter().chain(&text.rules);
            if sentences.any(|sentence| own_rules.contains(&sentence.trim())) {
                own_rules.extend(kind_rules(TrainerKind::Item));
            }
        }
        if attacks.iter().any(|attack| attack.text.ends_with(GX_NOTE)) {
            // ワザの注記が、効果文と並んで入っている印刷がある
            own_rules.push(GX_NOTE);
        }
        if corrections::has_split_text(id.0) {
            join_effects(&own_rules, &mut text);
        }
        let (text, printed) = effect_text(&own_rules, &text)?;
        let text = corrections::soul_link(corrections::text(id.0, &text));
        let text = corrections::renewed(&name, text);
        check_owners(
            std::iter::once(&text)
                .chain(attacks.iter().map(|a| &a.text))
                .chain(abilities.iter().map(|a| &a.text)),
        )?;
        let (own_abilities, abilities) = if trainer_kind == TrainerKind::Tool {
            (abilities, Vec::new())
        } else {
            (Vec::new(), abilities)
        };
        let fossil = fossil(&text, abilities)?;
        // 書かれたワザを使えるのは、つけたポケモンだけ
        if !attacks.is_empty() && trainer_kind != TrainerKind::Tool {
            return Err(CardErrorKind::TrainerWithAttacks);
        }
        if printed.contains(&CardTag::AceSpec) != tags.ace_spec {
            return Err(CardErrorKind::AceSpecMismatch);
        }
        Ok(Outcome::Card(Box::new(CardData::Trainer(Trainer {
            id,
            name,
            expansion: printing.expansion,
            regulations: printing.regulations,
            trainer_kind,
            tags: trainer_tags(printed, searched)?,
            text,
            fossil,
            attacks,
            abilities: own_abilities,
            stadium_partner: is_paired.then_some(CardId(id.0.saturating_add(PART_ID_OFFSET))),
        }))))
    }

    /// 特殊エネルギー。働くタイプや個数などは効果文から決まるので、効果文だけを写す。索引の `tk` と
    /// 特別なルールの文が合い、効果文が働くエネルギーを決めていることを確かめる。
    fn special_energy(
        &self,
        id: CardId,
        key: &str,
        raw_name: &str,
        printing: Printing,
        searched: &Searched,
    ) -> Result<Outcome, CardErrorKind> {
        let mut text: CardText = record(self.texts, key)
            .ok_or(CardErrorKind::MissingText)?
            .map_err(|e| CardErrorKind::InvalidText(e.to_string()))?;
        // BW 期の一部の刷りは、効果文が特別なルールの欄に入っている
        let is_effect = |rule: &mut String| rule.contains(ENERGY_AMOUNT);
        text.texts.extend(text.rules.extract_if(.., is_effect));
        if !text.attacks.is_empty() || !text.abilities.is_empty() {
            return Err(CardErrorKind::EnergyWithAttacksOrAbilities);
        }
        // 別の刷りには tk が無いので、代表のカードで見る
        let listed = |code: &str| {
            let has = |id: u32| self.index.tk.get(code).is_some_and(|ids| ids.contains(&id));
            Ok(has(id.0)
                || match record::<u32>(&self.index.alt, key) {
                    Some(Ok(representative)) => has(representative),
                    Some(Err(e)) => return Err(CardErrorKind::InvalidAlt(e.to_string())),
                    None => false,
                })
        };
        if !listed(SPECIAL_ENERGY_CODE)? {
            return Err(CardErrorKind::NotListedAsSpecialEnergy);
        }
        let (text, printed) = effect_text(&[], &text)?;
        let text = corrections::text(id.0, &text);
        if printed.contains(&CardTag::AceSpec) != listed(ACE_SPEC_ENERGY_CODE)? {
            return Err(CardErrorKind::AceSpecMismatch);
        }
        check_owners([&text])?;
        if !text.contains("エネルギー") || !text.contains(ENERGY_AMOUNT) {
            return Err(CardErrorKind::NoEnergyInText(text));
        }
        Ok(Outcome::Card(Box::new(CardData::SpecialEnergy(
            SpecialEnergy {
                id,
                name: clean_name(raw_name)?,
                expansion: printing.expansion,
                regulations: printing.regulations,
                tags: energy_tags(printed, searched)?,
                text,
            },
        ))))
    }

    /// 進化元の名前。出力の名前と比べられるように、同じ規則で直す。
    fn evolves_from(
        &self,
        id: u32,
        name: &str,
        stage: Stage,
        rules: &[String],
    ) -> Result<Option<String>, CardErrorKind> {
        let evolution: Option<Evolution> = record(self.evolutions, &id.to_string())
            .transpose()
            .map_err(|e| CardErrorKind::InvalidEvolution(e.to_string()))?;
        let listed = evolution.as_ref().map_or(&[][..], |e| &e.from);
        if let Some(printed) = corrections::evolves_from(id, listed) {
            return Ok(Some(printed.to_owned()));
        }
        // line はたねから順なので、進化元は進化段階の 1 つ下の段にある
        let below = match stage {
            Stage::Basic | Stage::Restored | Stage::VUnion => {
                return match evolution {
                    Some(e) if !e.from.is_empty() => Err(CardErrorKind::BasicWithEvolvesFrom),
                    Some(_) | None => Ok(None),
                };
            }
            // ページの系統には、ゲッコウガGX のような別の名前のポケモンも並ぶので、ルールの文の名前を使う
            Stage::Break => {
                let from = rules.iter().find_map(|rule| break_evolves_from(rule));
                let from = from.ok_or(CardErrorKind::MissingEvolvesFrom)?;
                let fits = name.strip_suffix("BREAK") == Some(from);
                return if fits && listed.iter().any(|listed| listed == from) {
                    Ok(Some(from.to_owned()))
                } else {
                    Err(CardErrorKind::EvolvesFromNotInLine(from.to_owned()))
                };
            }
            Stage::Stage1 | Stage::Mega | Stage::VMax | Stage::VStar => 0,
            Stage::Stage2 => 1,
        };
        let evolution = evolution.ok_or(CardErrorKind::MissingEvolvesFrom)?;
        let name = match evolution.from.as_slice() {
            [] => return Err(CardErrorKind::MissingEvolvesFrom),
            [name] => clean_name(name)?,
            names => {
                let known = BRANCHED_EVOLUTIONS.iter().find(|(into, _)| *into == name);
                let from = known.map(|&(_, from)| from.to_owned());
                from.filter(|from| names.contains(from))
                    .ok_or_else(|| CardErrorKind::AmbiguousEvolvesFrom(names.to_vec()))?
            }
        };
        let in_line = match evolution.line.get(below) {
            Some(names) => names
                .iter()
                .map(|n| clean_name(n))
                .collect::<Result<Vec<_>, _>>()?
                .contains(&name),
            None => false,
        };
        if !in_line {
            return Err(CardErrorKind::EvolvesFromNotInLine(name));
        }
        Ok(Some(name))
    }
}

/// 効果文の「●●のポケモン」の持ち主を、どれも知っていることを確かめる。知らない持ち主のポケモンは
/// 読み込みのときに持ち主が付かず、効果が黙って働かなくなるため。
fn check_owners<'a>(texts: impl IntoIterator<Item = &'a String>) -> Result<(), CardErrorKind> {
    for text in texts {
        for quoted in text.split('「').skip(1) {
            let owner = quoted
                .split_once('」')
                .and_then(|(quoted, _)| quoted.strip_suffix("のポケモン"));
            if let Some(owner) = owner
                && owner_id(owner).is_none()
            {
                return Err(CardErrorKind::UnknownOwner(owner.to_owned()));
            }
        }
    }
    Ok(())
}

/// BW 期より後のエキスパンションか。
fn is_in_scope(set: &str) -> bool {
    // `SM`（サン&ムーン期）、`S`、`SV`
    let since_sun_moon = set.starts_with('S') && set != REPRINT_SET;
    let mega = set.starts_with('M') && set != OLD_M_SET;
    let older = BLACK_WHITE_SETS.contains(&set) || XY_SETS.contains(&set);
    older || since_sun_moon || mega || set == BASIC_ENERGY_SET
}

/// 剣盾期までの「ポケモンのどうぐ」のルールの文。どうぐはグッズの一種だったので、グッズのルールの文も付く。
/// 今は、前の期のどうぐもグッズではない（公式の「ポケモンのどうぐ」の扱いの変更）。どうぐのルールの文だけが
/// 今の言い回しで、グッズのルールの文が残った印刷もある（かるいし）。
const OLD_TOOL_RULE: &str = "ポケモンのどうぐは、自分のポケモンにつけて使う。ポケモン1匹につき1枚だけつけられ、つけたままにする。";

/// フレア団ハイパーギアの、どうぐのルールの文。
const FLARE_GEAR_RULE: &str = "このポケモンのどうぐは、相手のポケモンEXにつけて使う。ポケモン1匹につき1枚だけつけられ、つけたままにする。";

/// 種類ごとのルールの文。公式データの文言のまま、知っているものを並べる。
fn kind_rules(kind: TrainerKind) -> &'static [&'static str] {
    match kind {
        TrainerKind::Item => &["グッズは、自分の番に何枚でも使える。"],
        TrainerKind::Supporter => &["サポートは、自分の番に1枚しか使えない。"],
        TrainerKind::Stadium => &[
            "スタジアムは、自分の番に1枚、バトル場の横に出せる。別のスタジアムが場に出たなら、このカードをトラッシュする。同じ名前のスタジアムは場に出せない。",
            // 前の期のカードの再録（頂への雪道など）の言い回し
            "スタジアムは、自分の番に1枚だけ、バトル場の横に出せる。別の名前のスタジアムが場に出たなら、このカードをトラッシュする。",
        ],
        TrainerKind::Tool => &[
            "ポケモンのどうぐは、自分の番に何枚でも、自分のポケモンにつけられる。ポケモン1匹につき1枚だけつけられ、つけたままにする。",
        ],
    }
}

/// 2 種類を組み合わせて 1 枚として出すスタジアム `name` の、特別なルールの文。
fn paired_rule(name: &str) -> String {
    format!(
        "このカードは1枚だけでは出せず、自分の手札から2種類の「{name}」を組み合わせて、1枚のスタジアムとして場に出す。"
    )
}

/// 特殊エネルギーの効果文が、働くエネルギーの個数を決める言葉。「はたらき、」と続く文もある。
const ENERGY_AMOUNT: &str = "個ぶんとしてはたら";

/// 昔の同じ名前のカードを、このカードの代わりに使えないという注意書き（マスターボール）。対戦中の効果ではない。
const REPRINT_NOTE: &str = "※このカードは、過去の同名のカードで代用できませんのでご注意ください。";

/// 初回製造分のパッケージに入っていることのお知らせの始まり（ポケモンエンタープライズ）。
const EDITION_NOTICE: &str = "※このカードは、エディションマークがついたパッケージ";

/// カードの絵の作者の名前を訂正するお知らせの始まり（コルニ）。
const ILLUSTRATOR_NOTICE: &str = "※2018年2月16日発売のデッキビルドBOX「ウルトラムーン」におきまして、本カード券面のイラストレーター名に誤りがございました。";

/// 種類のルールの文でない `texts` の文を、改行でつないで 1 つにする。
fn join_effects(own_rules: &[&str], text: &mut CardText) {
    let is_effect = |sentence: &mut String| !own_rules.contains(&sentence.trim());
    let effects: Vec<String> = text.texts.extract_if(.., is_effect).collect();
    text.texts.push(effects.join("\n"));
}

/// トレーナーズか特殊エネルギーの効果文と、特別なルールの文が表す区分。`own_rules` は、その種類のルールの文。
///
/// 公式データでは、種類のルールの文が `texts` の後か前にあるもの、2 回あるもの、`rules` に
/// あるもの、無いものがある。どこにあっても除き、残りがちょうど 1 つの文であることを確かめる。
/// ルールの文に見える知らない文と、`rules` の知らない文はエラーにする。効果を読み落とさないため。
fn effect_text(
    own_rules: &[&str],
    text: &CardText,
) -> Result<(String, BTreeSet<CardTag>), CardErrorKind> {
    let mut printed = BTreeSet::new();
    let mut effects = Vec::new();
    let sentences = text
        .rules
        .iter()
        .map(|s| (s, true))
        .chain(text.texts.iter().map(|s| (s, false)));
    for (sentence, in_rules) in sentences {
        // ルールの文と効果文が、改行をはさんで 1 つになっている印刷がある
        let sentence = match sentence.trim().split_once('\n') {
            Some((rule, effect)) if own_rules.contains(&rule.trim()) => effect,
            Some(_) | None => sentence,
        };
        let trimmed = sentence.trim();
        let is_notice = trimmed == REPRINT_NOTE || trimmed.starts_with(ILLUSTRATOR_NOTICE);
        let is_notice = is_notice || trimmed.starts_with(EDITION_NOTICE);
        if trimmed.is_empty() || is_notice || own_rules.contains(&trimmed) {
            continue;
        }
        if let Some(groups) = rule_groups(trimmed) {
            printed.extend(groups);
            continue;
        }
        if in_rules || KIND_RULE_PREFIXES.iter().any(|p| trimmed.starts_with(p)) {
            return Err(CardErrorKind::UnknownTrainerRule(sentence.to_owned()));
        }
        effects.push(sentence);
    }
    match effects.as_slice() {
        [] => Err(CardErrorKind::MissingTrainerText),
        [effect] => Ok(((*effect).to_owned(), printed)),
        _ => Err(CardErrorKind::MultipleTrainerTexts),
    }
}

/// カードの効果に関わらない、印刷ごとの項目。
struct Printing {
    expansion: String,
    regulations: Vec<Regulation>,
}

fn basic_energy(
    id: CardId,
    raw_name: &str,
    energy_type: EnergyType,
    printing: Printing,
    searched: &Searched,
) -> Result<CardData, CardErrorKind> {
    // 基本エネルギーに付く区分は無い
    if let Some(&tag) = searched.tags.first() {
        return Err(CardErrorKind::MisplacedGroup(tag));
    }
    Ok(CardData::BasicEnergy(BasicEnergy {
        id,
        name: clean_name(raw_name)?,
        expansion: printing.expansion,
        regulations: printing.regulations,
        energy_type,
    }))
}

/// 名前を、カードの表記の文字にする。ptcg-ai-toolkit の `clean_name` の規則に加え、
/// 空白の並びを半角の空白 1 つにそろえる。
fn clean_name(raw: &str) -> Result<String, CardErrorKind> {
    let name = raw
        .replace(r#"<span class="pcg pcg-megamark"></span>"#, "M")
        .replace(r#"<span class="pcg pcg-prismstar"></span>"#, "◇");
    if name.contains('<') {
        return Err(CardErrorKind::UnknownMarkupInName);
    }
    // &amp;lt; を < にしないため、&amp; は最後に戻す
    let name = name
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    Ok(name.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// `基本草エネルギー` などのタイプ。基本エネルギーの名前でなければ `None`。
fn basic_energy_type(name: &str) -> Result<Option<EnergyType>, CardErrorKind> {
    let Some(label) = name
        .strip_prefix("基本")
        .and_then(|rest| rest.strip_suffix("エネルギー"))
    else {
        return Ok(None);
    };
    let energy_type = match label {
        "草" => EnergyType::Grass,
        "炎" => EnergyType::Fire,
        "水" => EnergyType::Water,
        "雷" => EnergyType::Lightning,
        "超" => EnergyType::Psychic,
        "闘" => EnergyType::Fighting,
        "悪" => EnergyType::Darkness,
        "鋼" => EnergyType::Metal,
        "フェアリー" => EnergyType::Fairy,
        _ => return Err(CardErrorKind::UnknownBasicEnergy),
    };
    Ok(Some(energy_type))
}

/// 名前が `name` のポケモンの進化段階。扱わない既知の段階は `None`。
fn parse_stage(stage: &str, name: &str) -> Result<Option<Stage>, CardErrorKind> {
    match stage {
        "たね" => Ok(Some(Stage::Basic)),
        "1進化" => Ok(Some(Stage::Stage1)),
        "2進化" => Ok(Some(Stage::Stage2)),
        "復元" => Ok(Some(Stage::Restored)),
        "V-UNION" => Ok(Some(Stage::VUnion)),
        "M進化" => Ok(Some(Stage::Mega)),
        "BREAK進化" => Ok(Some(Stage::Break)),
        "V進化" if name.ends_with("VMAX") => Ok(Some(Stage::VMax)),
        "V進化" if name.ends_with("VSTAR") => Ok(Some(Stage::VStar)),
        _ if UNSUPPORTED_STAGES.contains(&stage) => Ok(None),
        _ => Err(CardErrorKind::UnknownStage(stage.to_owned())),
    }
}

/// 公式のアイコン名のタイプ。
fn parse_type(code: &str) -> Result<EnergyType, CardErrorKind> {
    match code {
        "grass" => Ok(EnergyType::Grass),
        "fire" => Ok(EnergyType::Fire),
        "water" => Ok(EnergyType::Water),
        "electric" => Ok(EnergyType::Lightning),
        "psychic" => Ok(EnergyType::Psychic),
        "fighting" => Ok(EnergyType::Fighting),
        "dark" => Ok(EnergyType::Darkness),
        "steel" => Ok(EnergyType::Metal),
        "dragon" => Ok(EnergyType::Dragon),
        "fairy" => Ok(EnergyType::Fairy),
        "none" => Ok(EnergyType::Colorless),
        _ => Err(CardErrorKind::UnknownType(code.to_owned())),
    }
}

fn parse_hp(hp: u32) -> Result<Hp, CardErrorKind> {
    match u16::try_from(hp) {
        Ok(value) if value > 0 => Ok(Hp(value)),
        Ok(_) | Err(_) => Err(CardErrorKind::InvalidHp(hp)),
    }
}

fn parse_weakness(text: &CardText) -> Result<Option<Weakness>, CardErrorKind> {
    let Some(weakness) = &text.weakness else {
        return Err(CardErrorKind::MissingWeakness);
    };
    let Some(TypeValue { energy_type, value }) = weakness else {
        return Ok(None);
    };
    let invalid = || CardErrorKind::InvalidWeakness(value.clone());
    let modifier = if let Some(n) = value.strip_prefix('×') {
        WeaknessModifier::Times(parse_number(n).ok_or_else(invalid)?)
    } else if let Some(n) = value.strip_prefix('＋') {
        WeaknessModifier::Plus(parse_number(n).ok_or_else(invalid)?)
    } else {
        return Err(invalid());
    };
    Ok(Some(Weakness {
        energy_type: parse_type(energy_type)?,
        modifier,
    }))
}

fn parse_resistance(text: &CardText) -> Result<Option<Resistance>, CardErrorKind> {
    let Some(resistance) = &text.resistance else {
        return Err(CardErrorKind::MissingResistance);
    };
    let Some(TypeValue { energy_type, value }) = resistance else {
        return Ok(None);
    };
    let minus = value
        .strip_prefix('－')
        .and_then(parse_number)
        .ok_or_else(|| CardErrorKind::InvalidResistance(value.clone()))?;
    Ok(Some(Resistance {
        energy_type: parse_type(energy_type)?,
        minus,
    }))
}

/// ワザは効果文のデータから作り、索引の詳細と名前・ダメージが合うことを確かめる。
fn parse_attacks(
    id: CardId,
    detail: &Detail,
    attacks: &[TextAttack],
) -> Result<Vec<PokemonAttack>, CardErrorKind> {
    let same = detail.attacks().len() == attacks.len()
        && detail
            .attacks()
            .iter()
            .zip(attacks)
            .all(|((name, damage), a)| *name == a.name && *damage == a.damage);
    if !same {
        return Err(CardErrorKind::AttacksMismatch);
    }
    let missing = corrections::missing_attack(id.0).filter(|_| attacks.is_empty());
    if let Some(attack) = missing {
        return Ok(vec![parse_attack(id, &attack)?]);
    }
    if attacks.is_empty() && detail.ability_names().is_empty() {
        return Err(CardErrorKind::NoAttacksOrAbilities);
    }
    attacks.iter().map(|a| parse_attack(id, a)).collect()
}

fn parse_attack(id: CardId, attack: &TextAttack) -> Result<PokemonAttack, CardErrorKind> {
    let mut text = corrections::text(id.0, &attack.text);
    if corrections::lacks_gx_note(id.0) && !text.ends_with(GX_NOTE) {
        text.push_str(GX_NOTE);
    }
    if let Some(section) = &attack.section
        && !is_vstar_power(section, &text)
        && !(section == GX_SECTION && text.ends_with(GX_NOTE))
    {
        return Err(CardErrorKind::UnsupportedAttackSection(section.clone()));
    }
    let (icons, extra_cost) = match attack.cost.as_slice() {
        [icons @ .., last] if last == EXTRA_COST_ICON => (icons, true),
        icons => (icons, false),
    };
    // 「＋」だけのコストは、エネルギーなしで使える（ベトベトミックスGX）
    let cost = if extra_cost && icons.is_empty() {
        Vec::new()
    } else {
        parse_cost(icons)?
    };
    // 「＋」が何を求めるかは、効果文が決める
    if extra_cost && !text.contains("追加で") {
        return Err(CardErrorKind::ExtraCostWithoutText);
    }
    // 見出しが、名前に付いているカードがある
    let name = attack.name.strip_prefix(VSTAR_SECTION).map(str::trim_start);
    let listed = (
        name.unwrap_or(&attack.name),
        corrections::damage(id.0, &attack.name, &attack.damage),
    );
    let (name, damage) = corrections::attack_name(id.0, &attack.name).unwrap_or(listed);
    Ok(PokemonAttack {
        name: name.to_owned(),
        cost,
        extra_cost,
        damage: parse_damage(damage)?,
        text,
    })
}

/// 古代能力と特性。効果文のデータから作り、索引の詳細と名前が合うことを確かめる。効果文は公式の表記のまま
/// 持ち、効果の登録が読み込みのときに正規化して引く。
fn parse_abilities(
    id: CardId,
    detail: &Detail,
    abilities: &[TextAbility],
) -> Result<(Option<AncientTrait>, Vec<PokemonAbility>), CardErrorKind> {
    let same = detail.ability_names().len() == abilities.len()
        && detail
            .ability_names()
            .iter()
            .zip(abilities)
            .all(|(name, a)| *name == a.name);
    if !same {
        return Err(CardErrorKind::AbilitiesMismatch);
    }
    let (traits, abilities): (Vec<_>, Vec<_>) = abilities
        .iter()
        .partition(|a| a.section.as_deref() == Some(ANCIENT_TRAIT_SECTION));
    let ancient_trait = match traits.as_slice() {
        [] => None,
        [found] => Some(AncientTrait {
            name: without_reading(&found.name),
            text: found.text.clone(),
        }),
        _ => return Err(CardErrorKind::AncientTraitMismatch),
    };
    Ok((ancient_trait, unlisted_abilities(id, abilities)?))
}

/// 古代能力の名前から、ギリシャ文字の読みがなを除く（「Δ（デルタ）進化」を「Δ進化」にする）。
fn without_reading(name: &str) -> String {
    let parts = name.split_once('（').and_then(|(letter, rest)| {
        let (_, rest) = rest.split_once('）')?;
        Some(format!("{letter}{rest}"))
    });
    parts.unwrap_or_else(|| name.to_owned())
}

/// 特性の欄に無い古代能力。特別なルールの欄にあれば、そこから除く。ワザの欄のものは、呼ぶ側が除く。
fn unlisted_trait(id: CardId, text: &mut CardText) -> Option<AncientTrait> {
    let (name, printed) = corrections::ancient_trait(id.0)?;
    text.rules.retain(|rule| rule != printed);
    Some(AncientTrait {
        name: name.to_owned(),
        text: printed.to_owned(),
    })
}

/// 節 `section` のワザか特性が VSTAR パワーで、効果文 `text` に、使える回数の注記があるか。
fn is_vstar_power(section: &str, text: &str) -> bool {
    section == VSTAR_SECTION && text.ends_with(VSTAR_NOTE)
}

/// 特別なルールの欄に入っている VSTAR パワーの特性を、取り出す。
fn ability_in_rules(id: CardId, text: &mut CardText) -> Option<TextAbility> {
    let name = corrections::ability_name(id.0)?;
    let mut rules = text.rules.iter();
    let index = rules.position(|rule| rule.ends_with(VSTAR_NOTE))?;
    Some(TextAbility {
        name: name.to_owned(),
        text: text.rules.remove(index),
        section: Some(VSTAR_SECTION.to_owned()),
    })
}

/// どうぐのワザと特性の効果文から [`VSTAR_HOLDER`] を除き、どうぐの効果文にする。
fn split_vstar_holder(text: &mut CardText) {
    let attacks = text.attacks.iter_mut().map(|attack| &mut attack.text);
    let abilities = text.abilities.iter_mut().map(|ability| &mut ability.text);
    let mut found = false;
    for effect in attacks.chain(abilities) {
        if let Some(rest) = effect.strip_prefix(VSTAR_HOLDER) {
            *effect = rest.trim_start().to_owned();
            found = true;
        }
    }
    if found {
        text.texts.push(VSTAR_HOLDER.to_owned());
    }
}

fn unlisted_abilities<'a>(
    id: CardId,
    abilities: impl IntoIterator<Item = &'a TextAbility>,
) -> Result<Vec<PokemonAbility>, CardErrorKind> {
    abilities
        .into_iter()
        .map(|a| match &a.section {
            Some(section) if !is_vstar_power(section, &a.text) => {
                Err(CardErrorKind::UnsupportedAbilitySection(section.clone()))
            }
            Some(_) | None => Ok(PokemonAbility {
                name: a.name.clone(),
                text: corrections::ability_text(id.0, &a.text),
            }),
        })
        .collect()
}

/// たねポケモンとして場に出せるトレーナーズの、HP とタイプの前後の文。化石は、いつでも場に出せる（剣盾期までと、
/// その後の言い回し）。最後の 1 つは、対戦準備でだけ出せる。
const FOSSIL_TEXTS: [(&str, &str); 3] = [
    (
        "このカードは、HP",
        "タイプのたねポケモンとして、場に出せる。",
    ),
    (
        "このカードは、HP",
        "タイプのたねポケモンとして、場に出すことができる。",
    ),
    (
        "対戦準備でポケモンを場に出すとき、このカードが手札にあるなら、このカードをHP",
        "タイプのたねポケモンとして、ウラにして場に出してよい。",
    ),
];

/// 「このカードは、HP60の無色タイプのたねポケモンとして、場に出せる。」の化石。ほかのトレーナーズは `None`。
fn fossil(text: &str, abilities: Vec<PokemonAbility>) -> Result<Option<Fossil>, CardErrorKind> {
    let value = FOSSIL_TEXTS.iter().find_map(|(before, after)| {
        let (value, _) = text.strip_prefix(before)?.split_once(after)?;
        Some(value)
    });
    let Some(value) = value else {
        return if abilities.is_empty() {
            Ok(None)
        } else {
            Err(CardErrorKind::InvalidFossil)
        };
    };
    let (hp, energy_type) = value.split_once('の').ok_or(CardErrorKind::InvalidFossil)?;
    // 化石のタイプは、どれも無色
    if energy_type != "無色" {
        return Err(CardErrorKind::InvalidFossil);
    }
    Ok(Some(Fossil {
        hp: Hp(parse_number(hp).ok_or(CardErrorKind::InvalidFossil)?),
        pokemon_type: EnergyType::Colorless,
        abilities,
    }))
}

fn parse_cost(icons: &[String]) -> Result<Vec<EnergyType>, CardErrorKind> {
    // エネルギーが要らないワザは、コストの欄に void のアイコンが 1 つだけある
    if let [icon] = icons
        && icon == "void"
    {
        return Ok(Vec::new());
    }
    if icons.is_empty() {
        return Err(CardErrorKind::EmptyCost);
    }
    icons
        .iter()
        .map(|icon| parse_type(icon).map_err(|_| CardErrorKind::UnknownCostIcon(icon.clone())))
        .collect()
}

/// `30`、`30＋`、`30×`、`30－` を読む。空はダメージの表記が無いワザ。
fn parse_damage(damage: &str) -> Result<Option<Damage>, CardErrorKind> {
    if damage.is_empty() {
        return Ok(None);
    }
    let (digits, mark) = if let Some(n) = damage.strip_suffix('＋') {
        (n, Some(DamageMark::Plus))
    } else if let Some(n) = damage.strip_suffix('×') {
        (n, Some(DamageMark::Times))
    } else if let Some(n) = damage.strip_suffix('－') {
        (n, Some(DamageMark::Minus))
    } else {
        (damage, None)
    };
    let base =
        parse_number(digits).ok_or_else(|| CardErrorKind::InvalidDamage(damage.to_owned()))?;
    Ok(Some(Damage { base, mark }))
}

/// きぜつしたときに相手がとるサイドの枚数。
///
/// 特別なルールの「〜がきぜつしたとき、相手はサイドをN枚とる。」の N を使う（ポケモンex は 2 枚、
/// メガシンカex は 3 枚。V、GX などの再録も同じ形）。公式データには、名前が「ex」で終わるのに
/// 特別なルールが欠けたカードがあるので、そのときはポケモンex として 2 枚にする。
/// 「メガ」で始まる名前は、メガシンカex（3 枚）とメガヤンマex（2 枚）を名前で区別できないので、
/// 特別なルールが無ければエラーにする。
fn prize_count(name: &str, rules: &[String]) -> Result<PrizeCount, CardErrorKind> {
    let mut counts = Vec::new();
    for rule in rules {
        if let Some(count) = prize_rule(rule)?
            && !counts.contains(&count)
        {
            counts.push(count);
        }
    }
    match counts.as_slice() {
        [count] => return Ok(PrizeCount(*count)),
        [] => {}
        _ => return Err(CardErrorKind::ConflictingPrizeRules(counts)),
    }
    if !name.ends_with("ex") {
        return Ok(PrizeCount(1));
    }
    if name.starts_with("メガ") {
        return Err(CardErrorKind::AmbiguousPrizeCount);
    }
    Ok(PrizeCount(2))
}

/// 「〜がきぜつしたとき、相手（プレイヤー）はサイドをN枚とる（とります）。」の N。
/// サイドの枚数の文でなければ `None`。
fn prize_rule(rule: &str) -> Result<Option<u8>, CardErrorKind> {
    let Some((head, tail)) = rule.split_once("サイドを") else {
        return Ok(None);
    };
    if !head.contains("きぜつしたとき") {
        return Ok(None);
    }
    let invalid = || CardErrorKind::InvalidPrizeRule(rule.to_owned());
    let (digits, rest) = tail.split_at(tail.bytes().take_while(u8::is_ascii_digit).count());
    if !rest.starts_with("枚と") {
        return Err(invalid());
    }
    match parse_number(digits).and_then(|n| u8::try_from(n).ok()) {
        Some(count) if count > 0 => Ok(Some(count)),
        Some(_) | None => Err(invalid()),
    }
}

/// ASCII の数字だけからなる文字列。符号や空白は受け付けない。
fn parse_number(digits: &str) -> Option<u16> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::groups::TERASTAL_NOTE;

    /// どの試験用のカードも入っていない区分の一覧。
    fn no_groups() -> Value {
        let codes = "ichigeki rengeki fusion ancient future prism terastal ex mega_ex v vmax vstar \
                     vunion radiant gx ub alola ex_old m_evo break restored dual trait plasma_p \
                     plasma_t plasma_e flare great legend sp lv_x";
        let codes = codes.split_whitespace();
        Value::Object(codes.map(|code| (code.to_owned(), json!([901]))).collect())
    }

    /// たねのヒトカゲ（ID 1）と、1 進化のリザード（ID 2）。数値は架空。
    struct Fixture {
        index: Value,
        texts: Value,
        evolutions: Value,
        regulations: Value,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                index: json!({
                    "cards": [
                        [1, "ヒトカゲ", "SV1S", "000001_P_A.jpg"],
                        [2, "リザード", "M1L", "000002_P_B.jpg"],
                    ],
                    "det": {
                        "1": ["fire", "たね", 70, 4, "", [], [["ひのこ", "30"]]],
                        "2": ["fire", "1進化", 100, 5, "", ["もえる"], [["かえん", "50＋"]]],
                    },
                    "grp": no_groups(),
                    "alt": {},
                }),
                texts: json!({"cards": {
                    "1": {
                        "weakness": {"type": "water", "value": "×2"},
                        "resistance": null,
                        "retreat": 1,
                        "attacks": [{"name": "ひのこ", "text": "", "cost": ["fire"], "damage": "30"}],
                    },
                    "2": {
                        "weakness": {"type": "water", "value": "＋20"},
                        "resistance": {"type": "grass", "value": "－30"},
                        "retreat": 2,
                        "abilities": [{"name": "もえる", "text": "このポケモンは にげられない。"}],
                        "attacks": [{"name": "かえん", "text": "コインを1回投げオモテなら、20ダメージ追加。",
                                     "cost": ["fire", "none"], "damage": "50＋"}],
                    },
                }}),
                evolutions: json!({"v": 1, "cards": {
                    "2": {"from": ["ヒトカゲ"], "line": [["ヒトカゲ"], ["リザード"]]},
                }}),
                regulations: json!({
                    "built": "2026-12-10",
                    "standard": [2],
                    "extra": [1, 2],
                    "hall": [1, 2, 2],
                }),
            }
        }

        /// 索引にカードを 1 枚足す。
        fn add_card(&mut self, id: u32, name: &str, set: &str, file: &str) {
            self.index["cards"]
                .as_array_mut()
                .unwrap()
                .push(json!([id, name, set, file]));
        }

        /// 索引の `tk` の `codes` に入れて、トレーナーズを 1 枚足す。
        fn add_trainer(&mut self, id: u32, name: &str, codes: &[&str], texts: Value) {
            self.add_listed(id, name, &format!("{id:06}_T_X.jpg"), codes, texts);
        }

        fn add_special_energy(&mut self, id: u32, codes: &[&str], texts: Value) {
            let file = format!("{id:06}_E_X.jpg");
            self.add_listed(id, "ヒカリエネルギー", &file, codes, texts);
        }

        /// 索引の `tk` の `codes` に載るカードを足す。
        fn add_listed(&mut self, id: u32, name: &str, file: &str, codes: &[&str], texts: Value) {
            self.add_card(id, name, "SV1S", file);
            for code in codes {
                let list = self.index["tk"][*code].take();
                let mut list: Vec<Value> = serde_json::from_value(list).unwrap_or_default();
                list.push(json!(id));
                self.index["tk"][*code] = Value::Array(list);
            }
            self.texts["cards"][id.to_string()] = texts;
        }

        fn try_report(&self) -> Result<Report, InputError> {
            let index: Index = serde_json::from_value(self.index.clone()).unwrap();
            let texts: Texts = serde_json::from_value(self.texts.clone()).unwrap();
            let evolutions: Evolutions = serde_json::from_value(self.evolutions.clone()).unwrap();
            let regulations: Regulations =
                serde_json::from_value(self.regulations.clone()).unwrap();
            generate(&index, &texts, &evolutions, &regulations)
        }

        fn report(&self) -> Report {
            self.try_report().unwrap()
        }

        /// ID 2 のリザードだけがエラーになり、その種類を返す。
        fn error_of_card2(&self) -> CardErrorKind {
            let mut report = self.report();
            assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
            let error = report.errors.pop().unwrap();
            assert_eq!(error.id, CardId(2));
            error.kind
        }
    }

    fn pokemon(report: &Report, id: u32) -> &Pokemon {
        report
            .cards
            .iter()
            .find_map(|c| match c {
                CardData::Pokemon(p) if p.id == CardId(id) => Some(p),
                CardData::Pokemon(_)
                | CardData::BasicEnergy(_)
                | CardData::SpecialEnergy(_)
                | CardData::Trainer(_) => None,
            })
            .unwrap()
    }

    #[test]
    fn generates_basic_pokemon() {
        let report = Fixture::new().report();
        assert!(report.errors.is_empty());
        assert_eq!(
            *pokemon(&report, 1),
            Pokemon {
                id: CardId(1),
                name: "ヒトカゲ".to_owned(),
                expansion: "SV1S".to_owned(),
                regulations: vec![Regulation::Extra, Regulation::HallOfFame],
                stage: Stage::Basic,
                hp: Hp(70),
                pokemon_type: EnergyType::Fire,
                second_type: None,
                ancient_trait: None,
                weakness: Some(Weakness {
                    energy_type: EnergyType::Water,
                    modifier: WeaknessModifier::Times(2),
                }),
                resistance: None,
                retreat: RetreatCost(1),
                abilities: Vec::new(),
                attacks: vec![PokemonAttack {
                    name: "ひのこ".to_owned(),
                    cost: vec![EnergyType::Fire],
                    extra_cost: false,
                    damage: Some(Damage {
                        base: 30,
                        mark: None,
                    }),
                    text: String::new(),
                }],
                evolves_from: None,
                prizes: PrizeCount(1),
                union_parts: Vec::new(),
                tags: CardTags::default(),
            }
        );
    }

    #[test]
    fn generates_stage1_with_evolves_from() {
        let report = Fixture::new().report();
        let lizard = pokemon(&report, 2);
        assert_eq!(lizard.stage, Stage::Stage1);
        assert_eq!(lizard.evolves_from.as_deref(), Some("ヒトカゲ"));
        assert_eq!(
            lizard.weakness.map(|w| w.modifier),
            Some(WeaknessModifier::Plus(20))
        );
        assert_eq!(
            lizard.resistance,
            Some(Resistance {
                energy_type: EnergyType::Grass,
                minus: 30,
            })
        );
        let attack = lizard.attacks.first().unwrap();
        assert_eq!(attack.cost, [EnergyType::Fire, EnergyType::Colorless]);
        assert_eq!(attack.damage.and_then(|d| d.mark), Some(DamageMark::Plus));
    }

    /// #7 が読む形。変えるときは FORMAT_VERSION を上げる。
    #[test]
    fn serializes_to_documented_shape() {
        let report = Fixture::new().report();
        let file = ptcg_cards::CardDataFile {
            v: ptcg_cards::FORMAT_VERSION,
            cards: report.cards,
        };
        assert_eq!(
            serde_json::to_value(&file).unwrap(),
            json!({"v": 16, "cards": [
                {
                    "kind": "pokemon", "id": 1, "name": "ヒトカゲ", "expansion": "SV1S",
                    "regulations": ["extra", "hall_of_fame"], "stage": "basic", "hp": 70,
                    "type": "fire", "weakness": {"type": "water", "times": 2},
                    "resistance": null, "retreat": 1, "abilities": [],
                    "attacks": [{"name": "ひのこ", "cost": ["fire"],
                                 "damage": {"base": 30, "mark": null}, "text": ""}],
                    "evolves_from": null, "prizes": 1, "tags": [],
                },
                {
                    "kind": "pokemon", "id": 2, "name": "リザード", "expansion": "M1L",
                    "regulations": ["standard", "extra", "hall_of_fame"], "stage": "stage1",
                    "hp": 100,
                    "type": "fire", "weakness": {"type": "water", "plus": 20},
                    "resistance": {"type": "grass", "minus": 30}, "retreat": 2,
                    "abilities": [{"name": "もえる", "text": "このポケモンは にげられない。"}],
                    "attacks": [{"name": "かえん", "cost": ["fire", "colorless"],
                                 "damage": {"base": 50, "mark": "plus"},
                                 "text": "コインを1回投げオモテなら、20ダメージ追加。"}],
                    "evolves_from": "ヒトカゲ", "prizes": 1, "tags": [],
                },
            ]})
        );
    }

    #[test]
    fn output_loads_into_card_db() {
        let report = Fixture::new().report();
        let file = ptcg_cards::CardDataFile {
            v: ptcg_cards::FORMAT_VERSION,
            cards: report.cards,
        };
        let json = serde_json::to_string(&file).unwrap();
        let db = ptcg_cards::CardDb::from_json(&json).unwrap();
        assert_eq!(db.cards(), file.cards.as_slice());
    }

    /// ID 1 のヒトカゲと同じデータの刷りを、`set` のエキスパンションに足す。
    fn add_copy_of_card1(f: &mut Fixture, id: u32, set: &str) {
        f.add_card(id, "ヒトカゲ", set, "000001_P_A.jpg");
        let key = id.to_string();
        f.index["det"][&key] = f.index["det"]["1"].clone();
        f.texts["cards"][&key] = f.texts["cards"]["1"].clone();
    }

    #[test]
    fn hidden_printing_inherits_regulations_of_same_card() {
        let mut f = Fixture::new();
        add_copy_of_card1(&mut f, 5, "SV1S");
        let report = f.report();
        assert!(report.errors.is_empty());
        assert_eq!(
            pokemon(&report, 5).regulations,
            [Regulation::Extra, Regulation::HallOfFame]
        );
        assert_eq!(report.inherited_regulations, 1);
    }

    #[test]
    fn regulations_are_not_inherited_across_expansions_or_different_data() {
        let mut f = Fixture::new();
        add_copy_of_card1(&mut f, 5, "SV2a");
        add_copy_of_card1(&mut f, 6, "SV1S");
        f.index["det"]["6"][2] = json!(80);
        let report = f.report();
        assert!(report.errors.is_empty());
        assert!(pokemon(&report, 5).regulations.is_empty());
        assert!(pokemon(&report, 6).regulations.is_empty());
        assert_eq!(report.inherited_regulations, 0);
    }

    #[test]
    fn conflicting_sources_leave_regulations_empty() {
        let mut f = Fixture::new();
        add_copy_of_card1(&mut f, 5, "SV1S");
        add_copy_of_card1(&mut f, 6, "SV1S");
        f.regulations["standard"] = json!([2, 6]);
        f.regulations["extra"] = json!([1, 2, 6]);
        let report = f.report();
        assert!(pokemon(&report, 5).regulations.is_empty());
        assert_eq!(report.inherited_regulations, 0);
    }

    #[test]
    fn agreeing_sources_are_inherited_once() {
        let mut f = Fixture::new();
        add_copy_of_card1(&mut f, 5, "SV1S");
        add_copy_of_card1(&mut f, 6, "SV1S");
        add_copy_of_card1(&mut f, 7, "SV1S");
        f.regulations["extra"] = json!([1, 2, 6]);
        f.regulations["hall"] = json!([1, 2, 6]);
        let report = f.report();
        for id in [5, 7] {
            assert_eq!(
                pokemon(&report, id).regulations,
                [Regulation::Extra, Regulation::HallOfFame]
            );
        }
        assert_eq!(report.inherited_regulations, 2);
    }

    #[test]
    fn generates_basic_energy_from_either_file_kind() {
        let mut f = Fixture::new();
        f.add_card(3, "基本超エネルギー", "SVI", "000003_E_C.jpg");
        // 一部の基本エネルギーは画像ファイル名が _P_ で、詳細が空
        f.add_card(4, "基本鋼エネルギー", "SVI", "000004_P_D.jpg");
        f.index["det"]["4"] = json!(["", "", 0, 0, "", [], []]);
        let report = f.report();
        assert!(report.errors.is_empty());
        let energies: Vec<_> = report
            .cards
            .iter()
            .filter_map(|c| match c {
                CardData::BasicEnergy(e) => Some((e.id, e.energy_type, e.expansion.as_str())),
                CardData::Pokemon(_) | CardData::Trainer(_) | CardData::SpecialEnergy(_) => None,
            })
            .collect();
        assert_eq!(
            energies,
            [
                (CardId(3), EnergyType::Psychic, "SVI"),
                (CardId(4), EnergyType::Metal, "SVI")
            ]
        );
    }

    #[test]
    fn skips_cards_outside_m1_with_reason() {
        let mut f = Fixture::new();
        f.add_card(10, "ヒトカゲ", "LL", "000010_P_E.jpg");
        f.add_card(11, "ヒトカゲ", "MPS08", "000011_P_F.jpg");
        f.add_card(14, "リザードンLV.X", "SVJL", "000014_P_I.jpg");
        f.index["det"]["14"] = json!(["fire", "レベルアップ", 280, 6, "", [], []]);
        let report = f.report();
        assert!(report.errors.is_empty());
        assert_eq!(report.cards.len(), 2);
        assert_eq!(
            report.skipped,
            BTreeMap::from([(SkipReason::OtherEra, 2), (SkipReason::UnsupportedStage, 1),])
        );
    }

    #[test]
    fn cleans_markup_in_name() {
        assert_eq!(
            clean_name(r#"<span class="pcg pcg-megamark"></span>リザードンEX"#),
            Ok("MリザードンEX".to_owned())
        );
        assert_eq!(
            clean_name("ピカチュウ&amp;ゼクロムGX"),
            Ok("ピカチュウ&ゼクロムGX".to_owned())
        );
        assert_eq!(
            clean_name("<b>ピカチュウ</b>"),
            Err(CardErrorKind::UnknownMarkupInName)
        );
    }

    #[test]
    fn parses_damage_notation() {
        let damage = |base, mark| Ok(Some(Damage { base, mark }));
        assert_eq!(parse_damage(""), Ok(None));
        assert_eq!(parse_damage("120"), damage(120, None));
        assert_eq!(parse_damage("10＋"), damage(10, Some(DamageMark::Plus)));
        assert_eq!(parse_damage("20×"), damage(20, Some(DamageMark::Times)));
        assert_eq!(parse_damage("80－"), damage(80, Some(DamageMark::Minus)));
        for bad in ["＋", "30+", "-30", "３０", "99999"] {
            assert_eq!(
                parse_damage(bad),
                Err(CardErrorKind::InvalidDamage(bad.to_owned())),
                "{bad}"
            );
        }
    }

    #[test]
    fn void_cost_means_no_energy() {
        assert_eq!(parse_cost(&["void".to_owned()]), Ok(Vec::new()));
        assert_eq!(
            parse_cost(&["void".to_owned(), "fire".to_owned()]),
            Err(CardErrorKind::UnknownCostIcon("void".to_owned()))
        );
    }

    #[test]
    fn missing_detail_is_error() {
        let mut f = Fixture::new();
        f.index["det"].as_object_mut().unwrap().remove("2");
        assert_eq!(f.error_of_card2(), CardErrorKind::MissingDetail);
    }

    #[test]
    fn empty_detail_of_non_energy_is_error() {
        let mut f = Fixture::new();
        f.index["det"]["2"] = json!(["", "", 0, 0, "", [], []]);
        assert_eq!(f.error_of_card2(), CardErrorKind::EmptyDetail);
    }

    #[test]
    fn unknown_category_is_error() {
        let mut f = Fixture::new();
        f.index["cards"][1][3] = json!("000002_X_B.jpg");
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::UnknownCategory("000002_X_B.jpg".to_owned())
        );
    }

    #[test]
    fn unknown_stage_type_and_zero_hp_are_errors() {
        let mut f = Fixture::new();
        f.index["det"]["2"][1] = json!("");
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::UnknownStage(String::new())
        );

        let mut f = Fixture::new();
        f.index["det"]["2"][0] = json!("");
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::UnknownType(String::new())
        );

        let mut f = Fixture::new();
        f.index["det"]["2"][2] = json!(0);
        assert_eq!(f.error_of_card2(), CardErrorKind::InvalidHp(0));
    }

    #[test]
    fn unknown_basic_energy_type_is_error() {
        let mut f = Fixture::new();
        f.add_card(3, "基本光エネルギー", "SVI", "000003_E_C.jpg");
        let report = f.report();
        assert_eq!(
            report.errors,
            [CardError {
                id: CardId(3),
                name: "基本光エネルギー".to_owned(),
                kind: CardErrorKind::UnknownBasicEnergy,
            }]
        );
    }

    #[test]
    fn missing_text_fields_are_errors() {
        let mut f = Fixture::new();
        f.texts["cards"].as_object_mut().unwrap().remove("2");
        assert_eq!(f.error_of_card2(), CardErrorKind::MissingText);

        for (key, expected) in [
            ("weakness", CardErrorKind::MissingWeakness),
            ("resistance", CardErrorKind::MissingResistance),
            ("retreat", CardErrorKind::MissingRetreat),
        ] {
            let mut f = Fixture::new();
            f.texts["cards"]["2"].as_object_mut().unwrap().remove(key);
            assert_eq!(f.error_of_card2(), expected, "{key}");
        }
    }

    #[test]
    fn unreadable_weakness_and_resistance_are_errors() {
        let mut f = Fixture::new();
        f.texts["cards"]["2"]["weakness"]["value"] = json!("×");
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::InvalidWeakness("×".to_owned())
        );

        let mut f = Fixture::new();
        f.texts["cards"]["2"]["resistance"]["value"] = json!("＋30");
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::InvalidResistance("＋30".to_owned())
        );

        let mut f = Fixture::new();
        f.texts["cards"]["2"]["resistance"]["type"] = json!("light");
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::UnknownType("light".to_owned())
        );
    }

    #[test]
    fn unsupported_attack_parts_are_errors() {
        let mut f = Fixture::new();
        f.texts["cards"]["2"]["attacks"][0]["cost"] = json!(["plus", "fire"]);
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::UnknownCostIcon("plus".to_owned())
        );

        let mut f = Fixture::new();
        f.texts["cards"]["2"]["attacks"][0]["cost"] = json!(["fire", "plus"]);
        assert_eq!(f.error_of_card2(), CardErrorKind::ExtraCostWithoutText);

        // 使える回数の注記が無い GX ワザ
        let mut f = Fixture::new();
        f.texts["cards"]["2"]["attacks"][0]["section"] = json!("GXワザ");
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::UnsupportedAttackSection("GXワザ".to_owned())
        );

        let mut f = Fixture::new();
        f.texts["cards"]["2"]["attacks"][0]["section"] = json!("ポケパワー");
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::UnsupportedAttackSection("ポケパワー".to_owned())
        );
    }

    #[test]
    fn attacks_disagreeing_with_detail_is_error() {
        let mut f = Fixture::new();
        f.index["det"]["2"][6] = json!([["かえん", "60＋"]]);
        assert_eq!(f.error_of_card2(), CardErrorKind::AttacksMismatch);

        let mut f = Fixture::new();
        f.index["det"]["2"][6] = json!([]);
        assert_eq!(f.error_of_card2(), CardErrorKind::AttacksMismatch);
    }

    #[test]
    fn pokemon_without_attacks_or_abilities_is_error() {
        let mut f = Fixture::new();
        f.index["det"]["2"][5] = json!([]);
        f.index["det"]["2"][6] = json!([]);
        f.texts["cards"]["2"]["abilities"] = json!([]);
        f.texts["cards"]["2"]["attacks"] = json!([]);
        assert_eq!(f.error_of_card2(), CardErrorKind::NoAttacksOrAbilities);

        // 特性だけのポケモンは正しい
        f.index["det"]["2"][5] = json!(["もうか"]);
        f.texts["cards"]["2"]["abilities"] = json!([{"name": "もうか", "text": "効果文。"}]);
        assert!(f.report().errors.is_empty());
    }

    #[test]
    fn carries_effect_texts_of_attacks_and_abilities() {
        let report = Fixture::new().report();
        let lizard = pokemon(&report, 2);
        assert_eq!(
            lizard.abilities,
            [PokemonAbility {
                name: "もえる".to_owned(),
                text: "このポケモンは にげられない。".to_owned(),
            }]
        );
        assert_eq!(
            lizard.attacks.first().map(|a| a.text.as_str()),
            Some("コインを1回投げオモテなら、20ダメージ追加。")
        );
        assert!(pokemon(&report, 1).abilities.is_empty());
    }

    #[test]
    fn abilities_disagreeing_with_detail_or_old_sections_are_errors() {
        let mut f = Fixture::new();
        f.index["det"]["2"][5] = json!(["もうか"]);
        assert_eq!(f.error_of_card2(), CardErrorKind::AbilitiesMismatch);

        let mut f = Fixture::new();
        f.texts["cards"]["2"]["abilities"] = json!([]);
        assert_eq!(f.error_of_card2(), CardErrorKind::AbilitiesMismatch);

        let mut f = Fixture::new();
        f.texts["cards"]["2"]["abilities"][0]["section"] = json!("ポケパワー");
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::UnsupportedAbilitySection("ポケパワー".to_owned())
        );

        // 効果文の項目が無いものは形の誤り
        let mut f = Fixture::new();
        f.texts["cards"]["2"]["attacks"][0]
            .as_object_mut()
            .unwrap()
            .remove("text");
        assert!(matches!(f.error_of_card2(), CardErrorKind::InvalidText(_)));
    }

    #[test]
    fn evolution_problems_are_errors() {
        let mut f = Fixture::new();
        f.evolutions["cards"].as_object_mut().unwrap().remove("2");
        assert_eq!(f.error_of_card2(), CardErrorKind::MissingEvolvesFrom);

        let mut f = Fixture::new();
        f.evolutions["cards"]["2"]["from"] = json!([]);
        assert_eq!(f.error_of_card2(), CardErrorKind::MissingEvolvesFrom);

        // 公式のページで進化元が 2 つ並ぶものは、名前だけでは正しい方が決まらない
        let mut f = Fixture::new();
        f.evolutions["cards"]["2"]["from"] = json!(["ヒトカゲ", "ゼニガメ"]);
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::AmbiguousEvolvesFrom(vec!["ヒトカゲ".to_owned(), "ゼニガメ".to_owned()])
        );

        let mut f = Fixture::new();
        f.evolutions["cards"]["2"]["line"] = json!([["ゼニガメ"], ["リザード"]]);
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::EvolvesFromNotInLine("ヒトカゲ".to_owned())
        );
    }

    /// 復元ポケモンに進化元は無く、1 進化ポケモンの進化元になる（プロトーガ）。
    #[test]
    fn restored_pokemon_have_no_pre_evolution() {
        let mut f = Fixture::new();
        f.index["det"]["1"][1] = json!("復元");
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let restored = pokemon(&report, 1);
        assert_eq!(restored.stage, Stage::Restored);
        assert_eq!(restored.evolves_from, None);
        let evolved = pokemon(&report, 2);
        assert_eq!(evolved.evolves_from.as_deref(), Some("ヒトカゲ"));
    }

    #[test]
    fn basic_with_evolves_from_is_error() {
        let mut f = Fixture::new();
        f.evolutions["cards"]["1"] =
            json!({"from": ["タマゴ"], "line": [["タマゴ"], ["ヒトカゲ"]]});
        let report = f.report();
        let kinds: Vec<_> = report.errors.iter().map(|e| (e.id, &e.kind)).collect();
        // ヒトカゲを除くので、そこから進化するリザードも解決できなくなる
        assert_eq!(
            kinds,
            [
                (CardId(1), &CardErrorKind::BasicWithEvolvesFrom),
                (
                    CardId(2),
                    &CardErrorKind::UnresolvedEvolvesFrom("ヒトカゲ".to_owned())
                ),
            ]
        );
        assert!(report.cards.is_empty());
    }

    #[test]
    fn evolves_from_missing_in_output_is_error_and_cascades() {
        let mut f = Fixture::new();
        // 進化元が出力に無い：化石（トレーナーズ）から進化するカード
        f.add_trainer(
            5,
            "化石",
            &["tr"],
            json!({"texts": ["効果文。", ITEM_RULE]}),
        );
        f.add_card(6, "カブト", "SV2a", "000006_P_K.jpg");
        f.index["det"]["6"] = json!(["fighting", "1進化", 80, 0, "", [], [["ひっかく", "20"]]]);
        f.texts["cards"]["6"] = f.texts["cards"]["2"].clone();
        f.texts["cards"]["6"]["attacks"] =
            json!([{"name": "ひっかく", "text": "", "cost": ["fighting"], "damage": "20"}]);
        f.texts["cards"]["6"]["abilities"] = json!([]);
        f.evolutions["cards"]["6"] = json!({"from": ["化石"], "line": [["化石"], ["カブト"]]});
        // カブトを除くと、カブトから進化するカブトプスも解決できなくなる
        f.add_card(7, "カブトプス", "SV2a", "000007_P_L.jpg");
        f.index["det"]["7"] = json!(["fighting", "2進化", 140, 0, "", [], [["ひっかく", "20"]]]);
        f.texts["cards"]["7"] = f.texts["cards"]["6"].clone();
        f.evolutions["cards"]["7"] =
            json!({"from": ["カブト"], "line": [["化石"], ["カブト"], ["カブトプス"]]});

        let report = f.report();
        let kinds: Vec<_> = report.errors.iter().map(|e| (e.id, &e.kind)).collect();
        assert_eq!(
            kinds,
            [
                (
                    CardId(6),
                    &CardErrorKind::UnresolvedEvolvesFrom("化石".to_owned())
                ),
                (
                    CardId(7),
                    &CardErrorKind::UnresolvedEvolvesFrom("カブト".to_owned())
                ),
            ]
        );
        let ids: Vec<_> = report.cards.iter().map(CardData::id).collect();
        assert_eq!(ids, [CardId(1), CardId(2), CardId(5)]);
    }

    #[test]
    fn evolves_from_basic_energy_name_is_unresolved() {
        let mut f = Fixture::new();
        f.add_card(3, "基本炎エネルギー", "SVI", "000003_E_C.jpg");
        f.evolutions["cards"]["2"] =
            json!({"from": ["基本炎エネルギー"], "line": [["基本炎エネルギー"], ["リザード"]]});
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::UnresolvedEvolvesFrom("基本炎エネルギー".to_owned())
        );
    }

    #[test]
    fn evolves_from_matches_after_same_name_cleaning() {
        let mut f = Fixture::new();
        f.index["cards"][0][1] = json!("ヒスイ ヒトカゲ");
        f.evolutions["cards"]["2"] = json!({"from": ["ヒスイ\u{3000}ヒトカゲ"], "line": [["ヒスイ  ヒトカゲ"], ["リザード"]]});
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(
            pokemon(&report, 2).evolves_from.as_deref(),
            Some("ヒスイ ヒトカゲ")
        );
    }

    #[test]
    fn malformed_record_is_error_of_that_card_only() {
        let mut f = Fixture::new();
        f.texts["cards"]["2"]["attacks"][0]
            .as_object_mut()
            .unwrap()
            .remove("cost");
        assert!(matches!(f.error_of_card2(), CardErrorKind::InvalidText(_)));

        let mut f = Fixture::new();
        f.index["det"]["2"] = json!(["fire", "1進化"]);
        assert!(matches!(
            f.error_of_card2(),
            CardErrorKind::InvalidDetail(_)
        ));

        let mut f = Fixture::new();
        f.evolutions["cards"]["2"] = json!({"from": "ヒトカゲ"});
        assert!(matches!(
            f.error_of_card2(),
            CardErrorKind::InvalidEvolution(_)
        ));
    }

    #[test]
    fn the_scope_starts_at_black_white() {
        for set in [
            "SM1S", "SMP", "SM-XY", "SA", "S-P", "S1W", "S12a", "SI", "S8a-G", "SV1S", "SV-P",
            "M1L", "ENE", "HSt", "BW1-Bb", "SC", "SZD", "MDB", "MG_pcgbw", "BW", "XY1-Bx", "XY-P",
            "SNPr", "20th",
        ] {
            assert!(is_in_scope(set), "{set}");
        }
        for set in ["S8a-P", "XY1", "MPS08", "LL", ""] {
            assert!(!is_in_scope(set), "{set}");
        }
    }

    /// ID 15 の「MリザードンEX」と、進化元の ID 16 の「リザードンEX」を足す。
    fn add_mega(f: &mut Fixture) {
        for (id, name, file) in [
            (15, "MリザードンEX", "000015_P_M.jpg"),
            (16, "リザードンEX", "000016_P_R.jpg"),
        ] {
            f.add_card(id, name, "XY1-Bx", file);
            f.texts["cards"][id.to_string()] = json!({
                "weakness": null, "resistance": null, "retreat": 2,
                "rules": ["ポケモンEXがきぜつしたとき、相手はサイドを2枚とる。"],
                "attacks": [{"name": "たたく", "cost": ["void"], "damage": "10", "text": ""}],
            });
        }
        f.index["det"]["15"] = json!(["fire", "M進化", 230, 6, "", [], [["たたく", "10"]]]);
        f.index["det"]["16"] = json!(["fire", "たね", 180, 6, "", [], [["たたく", "10"]]]);
        let rule = "M進化ポケモンになったとき、自分の番は終わる。";
        f.texts["cards"]["15"]["rules"]
            .as_array_mut()
            .unwrap()
            .push(json!(rule));
        f.evolutions["cards"]["15"] =
            json!({"from": ["リザードンEX"], "line": [["リザードンEX"], ["MリザードンEX"]]});
    }

    #[test]
    fn a_mega_pokemon_evolves_from_a_pokemon_ex() {
        let mut f = Fixture::new();
        add_mega(&mut f);
        f.index["grp"]["m_evo"] = json!([15]);
        f.index["grp"]["ex_old"] = json!([15, 16]);
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let mega = pokemon(&report, 15);
        assert_eq!(mega.stage, Stage::Mega);
        assert_eq!(mega.evolves_from.as_deref(), Some("リザードンEX"));
        assert_eq!(mega.prizes, PrizeCount(2));
        assert!(mega.tags.contains(CardTag::MegaEvolution));
        assert!(mega.tags.contains(CardTag::OldEx));
    }

    /// ID 15 の「リザードンBREAK」を足す。ページの系統には、進化元でない「リザードンGX」も並ぶ。
    fn add_break(f: &mut Fixture) {
        for (id, name, file) in [
            (15, "リザードンBREAK", "000015_P_B.jpg"),
            (16, "リザードン", "000016_P_R.jpg"),
        ] {
            f.add_card(id, name, "XY9-B", file);
            f.texts["cards"][id.to_string()] = json!({
                "weakness": null, "resistance": null, "retreat": 0, "rules": [],
                "attacks": [{"name": "たたく", "cost": ["void"], "damage": "10", "text": ""}],
            });
        }
        f.texts["cards"]["15"]["rules"] = json!([
            "BREAK進化する前のリザードンの「ワザ・特性・弱点・抵抗力・にげる」を引きつぐ。"
        ]);
        f.index["det"]["15"] = json!(["fire", "BREAK進化", 180, 6, "", [], [["たたく", "10"]]]);
        f.index["det"]["16"] = json!(["fire", "たね", 150, 6, "", [], [["たたく", "10"]]]);
        f.index["grp"]["break"] = json!([15]);
        f.evolutions["cards"]["15"] = json!({
            "from": ["リザードン", "リザードンGX"],
            "line": [["リザードン", "リザードンGX"], ["リザードンBREAK"]],
        });
    }

    #[test]
    fn a_break_pokemon_evolves_from_the_pokemon_in_its_rule() {
        let mut f = Fixture::new();
        add_break(&mut f);
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let found = pokemon(&report, 15);
        assert_eq!(found.stage, Stage::Break);
        assert_eq!(found.evolves_from.as_deref(), Some("リザードン"));
        assert!(found.tags.contains(CardTag::Break));
        assert!(found.tags.contains(CardTag::RuleBox));

        // ルールの文と名前が合わない
        let rule = "BREAK進化する前のリザードの「ワザ・特性・弱点・抵抗力・にげる」を引きつぐ。";
        f.texts["cards"]["15"]["rules"] = json!([rule]);
        assert_eq!(f.report().errors.len(), 1);
    }

    /// 古代能力は、特性の並びに入れない。名前の読みがなは、ある刷りと無い刷りがあるので除く。
    #[test]
    fn an_ancient_trait_is_not_an_ability() {
        let mut f = Fixture::new();
        f.index["grp"]["trait"] = json!([2]);
        f.index["det"]["2"][5] = json!(["Θ（シータ）ダブル", "もえる"]);
        let tools = "このポケモンは、「ポケモンのどうぐ」を2枚までつけられる。";
        let ability = f.texts["cards"]["2"]["abilities"][0].take();
        let listed = json!({"name": "Θ（シータ）ダブル", "text": tools, "section": "古代能力"});
        f.texts["cards"]["2"]["abilities"] = json!([listed, ability]);
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let holder = pokemon(&report, 2);
        let found = holder.ancient_trait.as_ref().unwrap();
        assert_eq!(
            (found.name.as_str(), found.text.as_str()),
            ("Θダブル", tools)
        );
        let names: Vec<_> = holder.abilities.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["もえる"]);
        assert!(pokemon(&report, 1).ancient_trait.is_none());
        // 区分と欄のどちらか片方だけなら、取りこぼしなのでエラーにする。
        f.index["grp"]["trait"] = json!([901]);
        assert_eq!(f.error_of_card2(), CardErrorKind::AncientTraitMismatch);
        let mut f = Fixture::new();
        f.index["grp"]["trait"] = json!([2]);
        assert_eq!(f.error_of_card2(), CardErrorKind::AncientTraitMismatch);
    }

    /// 2 つ目のタイプは、公式データに無いので補う。補っていないカードはエラーにする。
    #[test]
    fn a_dual_type_pokemon_needs_its_second_type() {
        let mut f = Fixture::new();
        f.index["grp"]["dual"] = json!([2]);
        assert_eq!(f.error_of_card2(), CardErrorKind::SecondTypeMismatch);
        let known = 32_024;
        f.add_card(known, "ボルケニオン", "XY11-Bb", "032024_P_X.jpg");
        f.index["det"][known.to_string()] = f.index["det"]["1"].clone();
        f.texts["cards"][known.to_string()] = f.texts["cards"]["1"].clone();
        f.index["grp"]["dual"] = json!([known]);
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let dual = pokemon(&report, known);
        let types = (dual.pokemon_type, dual.second_type);
        assert_eq!(types, (EnergyType::Fire, Some(EnergyType::Water)));
        assert_eq!(pokemon(&report, 2).second_type, None);
    }

    /// 名前、HP、ワザが同じ刷りで値が違えば知らせる。カードは除かない。画像で確かめたカードは比べない。
    #[test]
    fn prints_of_the_same_card_with_different_values_are_reported() {
        let print = |id: u32, resistance: Value| {
            let mut f = Fixture::new();
            f.add_card(id, "ヒトカゲ", "SM1S", &format!("{id:06}_P_X.jpg"));
            f.index["det"][id.to_string()] = f.index["det"]["1"].clone();
            f.texts["cards"][id.to_string()] = f.texts["cards"]["1"].clone();
            f.texts["cards"][id.to_string()]["resistance"] = resistance;
            let report = f.report();
            assert!(report.errors.is_empty(), "{:?}", report.errors);
            assert_eq!(report.cards.len(), 3);
            report.differing_prints
        };
        let grass = || json!({"type": "grass", "value": "－20"});
        assert!(print(3, Value::Null).is_empty());
        assert!(print(36_322, grass()).is_empty());
        let found = print(3, grass());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("ヒトカゲ の抵抗力: "), "{found:?}");
    }

    /// ID 14 の「リザードンVSTAR」を足す。
    fn add_vstar(f: &mut Fixture) {
        f.add_card(14, "リザードンVSTAR", "SVJL", "000014_P_I.jpg");
        f.index["det"]["14"] = json!([
            "fire",
            "V進化",
            280,
            6,
            "",
            [],
            [["VSTARパワー スター", ""]]
        ]);
        f.texts["cards"]["14"] = json!({
            "weakness": null, "resistance": null, "retreat": 2,
            "attacks": [{"name": "VSTARパワー スター", "cost": ["fire"], "damage": "",
                         "text": format!("山札を1枚引く。{VSTAR_NOTE}")}],
            "rules": ["ポケモンVSTARがきぜつしたとき、相手はサイドを2枚とる。"],
        });
        f.evolutions["cards"]["14"] =
            json!({"from": ["ヒトカゲ"], "line": [["ヒトカゲ"], ["リザードンVSTAR"]]});
    }

    #[test]
    fn vmax_and_vstar_are_told_apart_by_name() {
        let mut f = Fixture::new();
        add_vstar(&mut f);
        f.index["grp"]["v"] = json!([14]);
        f.index["grp"]["vstar"] = json!([14]);
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let vstar = pokemon(&report, 14);
        assert_eq!(vstar.stage, Stage::VStar);
        assert_eq!(vstar.evolves_from.as_deref(), Some("ヒトカゲ"));
        assert_eq!(vstar.prizes, PrizeCount(2));
        assert!(vstar.tags.contains(CardTag::V) && vstar.tags.contains(CardTag::VStar));
        // 名前に付いた見出しを除く
        let [attack] = vstar.attacks.as_slice() else {
            panic!("{:?}", vstar.attacks);
        };
        assert_eq!(attack.name, "スター");
        assert!(attack.text.ends_with(VSTAR_NOTE));

        assert_eq!(
            parse_stage("V進化", "リザードンVMAX"),
            Ok(Some(Stage::VMax))
        );
        assert_eq!(
            parse_stage("V進化", "リザードン"),
            Err(CardErrorKind::UnknownStage("V進化".to_owned()))
        );
    }

    /// どうぐを付けた「ポケモンV」が使えることは、特性の欄に書かれていても、どうぐの効果文にする。
    #[test]
    fn vstar_powers_of_tools_are_read_from_every_layout() {
        let text = format!("自分の番に使える。山札を1枚引く。{VSTAR_NOTE}");
        let ability = |text: String| json!([{"name": "スターアルケミー", "text": text, "section": "VSTARパワー"}]);
        let layouts = [
            json!({"abilities": ability(format!("{VSTAR_HOLDER}\n{text}")), "texts": [TOOL_RULE]}),
            json!({"abilities": ability(text.clone()), "texts": [VSTAR_HOLDER, TOOL_RULE]}),
            json!({"rules": [text.clone()], "texts": [VSTAR_HOLDER, TOOL_RULE]}),
        ];
        for layout in layouts {
            let mut f = Fixture::new();
            f.add_trainer(46097, "森の封印石", &["tool"], layout);
            let report = f.report();
            assert!(report.errors.is_empty(), "{:?}", report.errors);
            let stone = trainer(&report, 46097);
            assert_eq!(stone.text, VSTAR_HOLDER);
            assert_eq!(
                stone.abilities,
                [PokemonAbility {
                    name: "スターアルケミー".to_owned(),
                    text: text.clone(),
                }]
            );
        }
        // 使える回数の注記が無いものは、VSTAR パワーとして扱わない
        let mut f = Fixture::new();
        let layout = json!({"abilities": ability("山札を1枚引く。".to_owned()), "texts": [VSTAR_HOLDER, TOOL_RULE]});
        f.add_trainer(12, "森の封印石", &["tool"], layout);
        let kinds: Vec<_> = f.report().errors.into_iter().map(|e| e.kind).collect();
        assert_eq!(
            kinds,
            [CardErrorKind::UnsupportedAbilitySection(
                VSTAR_SECTION.to_owned()
            )]
        );
    }

    #[test]
    fn reads_the_plus_in_the_cost_of_gx_attacks() {
        use EnergyType::{Colorless, Fire};
        let text = format!("追加でエネルギーが1個ついているなら、山札を1枚引く。{GX_NOTE}");
        let cases: [(&[&str], &[EnergyType], bool); 3] = [
            (&["fire", "none", "plus"], &[Fire, Colorless], true),
            (&["plus"], &[], true),
            (&["fire", "none"], &[Fire, Colorless], false),
        ];
        // 節の見出しは、付いていない印刷もある。注記の括弧は、半角の印刷もある
        let half = text.replace('［', "[").replace('］', "]");
        for (section, listed) in [(json!("GXワザ"), &half), (json!(null), &text)] {
            for (icons, cost, extra_cost) in cases {
                let mut f = Fixture::new();
                let attack = &mut f.texts["cards"]["2"]["attacks"][0];
                attack["cost"] = json!(icons);
                attack["section"] = section.clone();
                attack["text"] = json!(listed);
                let report = f.report();
                assert!(report.errors.is_empty(), "{:?}", report.errors);
                let [attack] = pokemon(&report, 2).attacks.as_slice() else {
                    panic!("ワザは 1 つ");
                };
                assert_eq!(
                    (attack.cost.as_slice(), attack.extra_cost),
                    (cost, extra_cost)
                );
                assert_eq!(attack.text, text);
                // 「＋」が無いワザには項目を書かない
                let json = serde_json::to_value(attack).unwrap();
                let written = extra_cost.then_some(json!(true));
                assert_eq!(json.get("extra_cost"), written.as_ref());
                assert_eq!(
                    serde_json::from_value::<PokemonAttack>(json).unwrap(),
                    *attack
                );
            }
        }
    }

    #[test]
    fn an_attack_missing_from_the_official_data_is_filled_in() {
        let mut f = Fixture::new();
        f.add_card(45063, "オコリザル", "SV4a", "045063_P_X.jpg");
        f.index["det"]["45063"] = json!(["fighting", "たね", 90, 57, "", [], []]);
        f.texts["cards"]["45063"] = json!({"retreat": 1, "weakness": null, "resistance": null});
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let [attack] = pokemon(&report, 45063).attacks.as_slice() else {
            panic!("ワザは 1 つ");
        };
        assert_eq!(attack.name, "あばれパンチ");
        assert_eq!(attack.cost, [EnergyType::Fighting]);
    }

    #[test]
    fn malformed_record_of_skipped_card_is_ignored() {
        let mut f = Fixture::new();
        f.add_card(8, "ヒトカゲ", "LL", "000008_P_M.jpg");
        f.index["det"]["8"] = json!("壊れた記録");
        f.texts["cards"]["8"] = json!(42);
        let report = f.report();
        assert!(report.errors.is_empty());
        assert_eq!(report.skipped, BTreeMap::from([(SkipReason::OtherEra, 1)]));
    }

    #[test]
    fn skipped_card_name_is_not_cleaned() {
        let mut f = Fixture::new();
        f.add_card(9, "<b>ボール</b>", "LL", "000009_E_N.jpg");
        let report = f.report();
        assert!(report.errors.is_empty());
        assert_eq!(report.skipped, BTreeMap::from([(SkipReason::OtherEra, 1)]));
    }

    #[test]
    fn empty_cost_is_error() {
        let mut f = Fixture::new();
        f.texts["cards"]["2"]["attacks"][0]["cost"] = json!([]);
        assert_eq!(f.error_of_card2(), CardErrorKind::EmptyCost);
    }

    #[test]
    fn errors_do_not_stop_other_cards() {
        let mut f = Fixture::new();
        f.texts["cards"]["2"]["attacks"][0]["damage"] = json!("50?");
        f.index["det"]["2"][6] = json!([["かえん", "50?"]]);
        let report = f.report();
        assert_eq!(report.errors.len(), 1);
        assert_eq!(report.cards.len(), 1);
    }

    #[test]
    fn unsupported_evolutions_version_is_error() {
        let mut f = Fixture::new();
        f.evolutions["v"] = json!(2);
        assert_eq!(
            f.try_report().unwrap_err(),
            InputError::UnsupportedEvolutionsVersion(2)
        );
    }

    #[test]
    fn prize_count_comes_from_the_special_rule() {
        let rules = |texts: &[&str]| texts.iter().map(|&t| t.to_owned()).collect::<Vec<_>>();
        let ex = "ポケモンexがきぜつしたとき、相手はサイドを2枚とる。";
        let mega = "メガシンカexがきぜつしたとき、相手はサイドを3枚とる。";
        assert_eq!(
            prize_count("リザードンex", &rules(&[ex])),
            Ok(PrizeCount(2))
        );
        assert_eq!(
            prize_count("メガリザードンXex", &rules(&[mega])),
            Ok(PrizeCount(3))
        );
        // メガヤンマex は「メガ」で始まるが、メガシンカex ではない
        assert_eq!(
            prize_count("メガヤンマex", &rules(&[ex])),
            Ok(PrizeCount(2))
        );
        // 古い言い回しと、ex 以外のルールを持つポケモンの再録
        assert_eq!(
            prize_count(
                "ピカチュウex",
                &rules(&["ポケモンexがきぜつしたとき、相手プレイヤーはサイドを2枚とります。"])
            ),
            Ok(PrizeCount(2))
        );
        assert_eq!(
            prize_count(
                "ピカチュウ&ゼクロムGX",
                &rules(&["TAG TEAMがきぜつしたとき、相手はサイドを3枚とる。"])
            ),
            Ok(PrizeCount(3))
        );
        // サイドの枚数でないルールは見ない
        assert_eq!(
            prize_count(
                "ミュウex",
                &rules(&[
                    "このポケモンは、ベンチにいるかぎり、ワザのダメージを受けない。",
                    ex
                ])
            ),
            Ok(PrizeCount(2))
        );
        assert_eq!(
            prize_count(
                "ネオラント",
                &rules(&["かがやくポケモンは、デッキに1枚しか入れられない。"])
            ),
            Ok(PrizeCount(1))
        );
        assert_eq!(prize_count("ヒトカゲ", &[]), Ok(PrizeCount(1)));
    }

    #[test]
    fn ex_without_the_special_rule_falls_back_to_its_name() {
        // 公式データで特別なルールが欠けている ex（Nのゾロアークex など）は、名前で 2 枚にする。
        assert_eq!(prize_count("Nのゾロアークex", &[]), Ok(PrizeCount(2)));
        // 名前が「メガ」で始まると、メガシンカex か決まらない
        assert_eq!(
            prize_count("メガリザードンXex", &[]),
            Err(CardErrorKind::AmbiguousPrizeCount)
        );
        // 「メガ」で始まっても ex でなければ 1 枚（メガニウム）
        assert_eq!(prize_count("メガニウム", &[]), Ok(PrizeCount(1)));
    }

    #[test]
    fn unreadable_or_conflicting_prize_rules_are_errors() {
        let bad = "ポケモンexがきぜつしたとき、相手はサイドを２枚とる。".to_owned();
        assert_eq!(
            prize_count("リザードンex", std::slice::from_ref(&bad)),
            Err(CardErrorKind::InvalidPrizeRule(bad))
        );
        let zero = "ポケモンexがきぜつしたとき、相手はサイドを0枚とる。".to_owned();
        assert_eq!(
            prize_count("リザードンex", std::slice::from_ref(&zero)),
            Err(CardErrorKind::InvalidPrizeRule(zero))
        );
        let both = [
            "ポケモンexがきぜつしたとき、相手はサイドを2枚とる。".to_owned(),
            "メガシンカexがきぜつしたとき、相手はサイドを3枚とる。".to_owned(),
        ];
        assert_eq!(
            prize_count("メガリザードンXex", &both),
            Err(CardErrorKind::ConflictingPrizeRules(vec![2, 3]))
        );
    }

    #[test]
    fn generated_pokemon_has_tags() {
        let mut f = Fixture::new();
        f.texts["cards"]["2"]["rules"] =
            json!(["メガシンカexがきぜつしたとき、相手はサイドを3枚とる。"]);
        f.index["grp"]["ex"] = json!([2]);
        f.index["grp"]["mega_ex"] = json!([2]);
        f.texts["cards"]["2"]["notes"] = json!([TERASTAL_NOTE]);
        f.index["grp"]["terastal"] = json!([2]);
        let report = f.report();
        assert!(pokemon(&report, 1).tags.is_empty());
        let expected = [
            CardTag::Ex,
            CardTag::MegaEx,
            CardTag::Terastal,
            CardTag::RuleBox,
        ];
        assert_eq!(
            pokemon(&report, 2).tags.iter().collect::<Vec<_>>(),
            expected
        );

        f.texts["cards"]["2"]["notes"] = json!(["ふしぎな注記"]);
        assert!(matches!(f.error_of_card2(), CardErrorKind::UnknownNote(_)));
    }

    #[test]
    fn ancient_and_future_come_from_the_official_search() {
        let mut f = Fixture::new();
        f.index["grp"]["ancient"] = json!([1]);
        f.index["grp"]["future"] = json!([2]);
        let report = f.report();
        let tags = |id| pokemon(&report, id).tags.iter().collect::<Vec<_>>();
        assert_eq!(tags(1), [CardTag::Ancient]);
        assert_eq!(tags(2), [CardTag::Future]);

        f.index["grp"]["ancient"] = json!([2]);
        assert_eq!(f.error_of_card2(), CardErrorKind::ConflictingLabels);

        // 検索の失敗で一覧が空になっても、黙って区分を落とさない
        f.index["grp"]["future"] = json!([]);
        assert_eq!(
            f.try_report().unwrap_err(),
            InputError::MissingGroup("future")
        );
    }

    /// 検索に出てこない刷りは、同じエキスパンションの同じカードから写す。
    #[test]
    fn hidden_printing_inherits_the_label_of_the_same_card() {
        let mut f = Fixture::new();
        f.index["grp"]["ancient"] = json!([1]);
        add_copy_of_card1(&mut f, 5, "SV1S");
        add_copy_of_card1(&mut f, 6, "SV1S");
        f.index["det"]["6"][2] = json!(80);
        // 代表が、名前だけが同じ別のカードでも、データが同じカードから写す
        f.index["alt"] = json!({"5": 6, "6": 1});
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert!(pokemon(&report, 5).tags.contains(CardTag::Ancient));
        assert!(pokemon(&report, 6).tags.is_empty());
        assert_eq!(pokemon(&report, 5).regulations.len(), 2);

        f.index["alt"] = json!({});
        let report = f.report();
        assert_eq!(
            report
                .errors
                .iter()
                .map(|e| (e.id, &e.kind))
                .collect::<Vec<_>>(),
            [(CardId(5), &CardErrorKind::SearchMismatch(CardId(1)))]
        );
    }

    #[test]
    fn labels_are_not_inherited_across_expansions() {
        let mut f = Fixture::new();
        f.index["grp"]["ancient"] = json!([1]);
        add_copy_of_card1(&mut f, 5, "SV2a");
        f.index["alt"] = json!({"5": 1});
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert!(pokemon(&report, 5).tags.is_empty());
    }

    /// スタートデッキ100 の「れんげき」のカードは、カード検索の区分に出てこない。
    #[test]
    fn labels_of_the_untagged_set_come_from_other_expansions() {
        let mut f = Fixture::new();
        f.index["grp"]["rengeki"] = json!([1]);
        for (id, set) in [(5, "SI"), (6, "SI"), (7, "S8b")] {
            add_copy_of_card1(&mut f, id, set);
        }
        f.index["det"]["6"][2] = json!(80);
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let tagged = |id| pokemon(&report, id).tags.contains(CardTag::RapidStrike);
        assert!(tagged(5));
        assert!(!tagged(6), "HP が違う、別のカード");
        assert!(!tagged(7), "ほかのエキスパンションには写さない");
    }

    /// 同じカードが「古代」と「未来」に分かれていれば、別の刷りでも、どちらも採らない。
    #[test]
    fn twins_with_opposite_labels_are_errors() {
        let mut f = Fixture::new();
        f.index["grp"]["ancient"] = json!([1]);
        f.index["grp"]["future"] = json!([5]);
        add_copy_of_card1(&mut f, 5, "SV1S");
        f.index["alt"] = json!({"5": 1});
        let errors = f.report().errors;
        let mismatch = |id, other| (CardId(id), CardErrorKind::SearchMismatch(CardId(other)));
        let labels: Vec<_> = (errors.into_iter().map(|e| (e.id, e.kind)))
            .filter(|(_, kind)| matches!(kind, CardErrorKind::SearchMismatch(_)))
            .collect();
        assert_eq!(labels, [mismatch(1, 5), mismatch(5, 1)]);
    }

    /// 「古代」のサポートなど。別の刷りにも写す。
    #[test]
    fn trainers_have_labels() {
        let mut f = Fixture::new();
        let text = json!({"texts": ["山札を引く。", SUPPORTER_RULE]});
        f.add_trainer(40, "博士", &["sp"], text.clone());
        f.add_trainer(41, "博士", &["sp"], text);
        f.add_trainer(
            42,
            "ボール",
            &["tr"],
            json!({"texts": ["山札を引く。", ITEM_RULE]}),
        );
        f.index["grp"]["ancient"] = json!([40]);
        f.index["alt"] = json!({"41": 40});
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert!(trainer(&report, 40).tags.contains(CardTag::Ancient));
        assert!(trainer(&report, 41).tags.contains(CardTag::Ancient));
        assert!(trainer(&report, 42).tags.is_empty());

        f.index["grp"]["ancient"] = json!([42]);
        f.index["grp"]["future"] = json!([42]);
        assert_eq!(only_error(&f, 42), CardErrorKind::ConflictingLabels);
    }

    /// 「●●のポケモン」の持ち主は、読み込みのときに名前から決まるので、知らない持ち主を黙って通さない。
    #[test]
    fn unknown_owner_in_effect_text_is_error() {
        let mut f = Fixture::new();
        let text = &mut f.texts["cards"]["2"]["abilities"][0]["text"];
        *text = json!(
            "自分の山札から「ロケット団のポケモン」を1枚選ぶ。「ポケモンのどうぐ」をつける。"
        );
        assert!(f.report().errors.is_empty());
        f.texts["cards"]["2"]["abilities"][0]["text"] =
            json!("「ロケット団のポケモン」と「ギンガ団のポケモン」を選ぶ。");
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::UnknownOwner("ギンガ団".to_owned())
        );

        let unknown = "自分の「ギンガ団のポケモン」を選ぶ。";
        let mut f = Fixture::new();
        f.texts["cards"]["2"]["attacks"][0]["text"] = json!(unknown);
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::UnknownOwner("ギンガ団".to_owned())
        );
        let mut f = Fixture::new();
        f.add_trainer(
            40,
            "博士",
            &["sp"],
            json!({"texts": [unknown, SUPPORTER_RULE]}),
        );
        assert_eq!(
            only_error(&f, 40),
            CardErrorKind::UnknownOwner("ギンガ団".to_owned())
        );
    }

    #[test]
    fn generated_pokemon_has_prizes_from_rules() {
        let mut f = Fixture::new();
        f.texts["cards"]["2"]["rules"] =
            json!(["メガシンカexがきぜつしたとき、相手はサイドを3枚とる。"]);
        f.index["grp"]["ex"] = json!([2]);
        f.index["grp"]["mega_ex"] = json!([2]);
        let report = f.report();
        assert_eq!(pokemon(&report, 1).prizes, PrizeCount(1));
        assert_eq!(pokemon(&report, 2).prizes, PrizeCount(3));

        let odd = "サイドを?枚とる。きぜつしたとき";
        assert_eq!(
            prize_rule(odd),
            Ok(None),
            "きぜつの後にサイドが無い文は見ない"
        );
        f.texts["cards"]["2"]["rules"] = json!([odd]);
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::UnknownRule(odd.to_owned())
        );
        f.texts["cards"]["2"]["rules"] = json!(["きぜつしたとき、相手はサイドを?枚とる。"]);
        assert!(matches!(
            f.error_of_card2(),
            CardErrorKind::InvalidPrizeRule(_)
        ));
    }

    /// 特別なルールの文と検索が食い違うカード、名前の形に合う区分が無いカード、区分の付かない種類の
    /// カードは、そのカードの名前とともにエラーになる。
    #[test]
    fn groups_that_do_not_agree_are_errors_of_that_card() {
        let mut f = Fixture::new();
        f.index["grp"]["radiant"] = json!([2]);
        let report = f.report();
        let error = report.errors.first().unwrap().to_string();
        assert_eq!(
            error,
            "2 リザード: カード検索（grp）の区分は Radiant なのに、特別なルールの文が無い"
        );

        f.texts["cards"]["2"]["rules"] =
            json!(["かがやくポケモンは、デッキに1枚しか入れられない。"]);
        assert!(f.report().errors.is_empty());
        f.index["grp"]["radiant"] = json!([901]);
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::NotInSearch(CardTag::Radiant)
        );

        let mut f = Fixture::new();
        f.index["cards"][1][1] = json!("アローラ リザード");
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::NotInName(CardTag::Alolan)
        );
        f.index["grp"]["alola"] = json!([2]);
        assert!(f.report().errors.is_empty());

        let mut f = Fixture::new();
        f.add_card(10, "基本炎エネルギー", "SV1S", "000010_E_KIHONHONOO.jpg");
        assert!(f.report().errors.is_empty());
        f.index["grp"]["plasma_e"] = json!([10]);
        assert_eq!(
            only_error(&f, 10),
            CardErrorKind::MisplacedGroup(CardTag::TeamPlasma)
        );
    }

    /// 検索だけで分かる区分は、ほかの区分とともに、検索に出てこない刷りに写す。
    #[test]
    fn hidden_printing_keeps_its_own_groups_when_copying() {
        let mut f = Fixture::new();
        let rule = json!(["ポケモンGXがきぜつしたとき、相手はサイドを2枚とる。"]);
        f.texts["cards"]["1"]["rules"] = rule;
        f.index["grp"]["gx"] = json!([1]);
        f.index["grp"]["ub"] = json!([1]);
        add_copy_of_card1(&mut f, 5, "SV1S");
        f.index["alt"] = json!({"5": 1});
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(pokemon(&report, 5).tags, pokemon(&report, 1).tags);
        assert!(pokemon(&report, 5).tags.contains(CardTag::UltraBeast));
    }

    #[test]
    fn duplicate_card_id_is_error() {
        let mut f = Fixture::new();
        f.add_card(1, "ヒトカゲ", "SV1V", "000001_P_Z.jpg");
        assert_eq!(
            f.try_report().unwrap_err(),
            InputError::DuplicateCardId(CardId(1))
        );
    }

    const ITEM_RULE: &str = "グッズは、自分の番に何枚でも使える。";
    const SUPPORTER_RULE: &str = "サポートは、自分の番に1枚しか使えない。";
    const STADIUM_RULE: &str = "スタジアムは、自分の番に1枚、バトル場の横に出せる。別のスタジアムが場に出たなら、このカードをトラッシュする。同じ名前のスタジアムは場に出せない。";
    const TOOL_RULE: &str = "ポケモンのどうぐは、自分の番に何枚でも、自分のポケモンにつけられる。ポケモン1匹につき1枚だけつけられ、つけたままにする。";

    fn trainer(report: &Report, id: u32) -> &Trainer {
        report
            .cards
            .iter()
            .find_map(|c| match c {
                CardData::Trainer(t) if t.id == CardId(id) => Some(t),
                CardData::Pokemon(_)
                | CardData::BasicEnergy(_)
                | CardData::SpecialEnergy(_)
                | CardData::Trainer(_) => None,
            })
            .unwrap()
    }

    /// ID `id` のカードだけがエラーになり、その種類を返す。
    fn only_error(f: &Fixture, id: u32) -> CardErrorKind {
        let mut report = f.report();
        assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
        let error = report.errors.pop().unwrap();
        assert_eq!(error.id, CardId(id));
        error.kind
    }

    #[test]
    fn generates_trainers_of_each_kind_without_kind_rules() {
        let mut f = Fixture::new();
        f.add_trainer(
            40,
            "ボール",
            &["tr"],
            json!({"texts": ["山札を引く。", ITEM_RULE]}),
        );
        f.add_trainer(
            41,
            "博士",
            &["sp"],
            json!({"texts": ["手札を引く。", SUPPORTER_RULE]}),
        );
        f.add_trainer(
            42,
            "塔",
            &["st"],
            json!({"texts": ["特性はなくなる。", STADIUM_RULE]}),
        );
        f.add_trainer(
            43,
            "マント",
            &["tool"],
            json!({"texts": ["最大HPは「＋100」される。", TOOL_RULE]}),
        );
        f.regulations["standard"] = json!([2, 40]);
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(
            *trainer(&report, 40),
            Trainer {
                id: CardId(40),
                name: "ボール".to_owned(),
                expansion: "SV1S".to_owned(),
                regulations: vec![Regulation::Standard],
                trainer_kind: TrainerKind::Item,
                tags: CardTags::default(),
                text: "山札を引く。".to_owned(),
                fossil: None,
                attacks: Vec::new(),
                abilities: Vec::new(),
                stadium_partner: None,
            }
        );
        let kinds: Vec<_> = [41, 42, 43]
            .into_iter()
            .map(|id| {
                let t = trainer(&report, id);
                (
                    t.trainer_kind,
                    t.tags.contains(CardTag::AceSpec),
                    t.text.as_str(),
                )
            })
            .collect();
        assert_eq!(
            kinds,
            [
                (TrainerKind::Supporter, false, "手札を引く。"),
                (TrainerKind::Stadium, false, "特性はなくなる。"),
                (TrainerKind::Tool, false, "最大HPは「＋100」される。"),
            ]
        );
    }

    #[test]
    fn ace_spec_comes_from_index_and_rule() {
        let ace = "ACE SPECのカードは、デッキに1枚しか入れられない。";
        let mut f = Fixture::new();
        // ACE SPEC のカードは、tk で ace と元の種類の両方に入る
        f.add_trainer(
            40,
            "キャリー",
            &["ace", "tr"],
            json!({"rules": [ace], "texts": ["ベンチに出す。", ITEM_RULE]}),
        );
        f.add_trainer(
            41,
            "マント",
            &["tool", "ace"],
            json!({"rules": [ace], "texts": ["最大HPは「＋100」される。", TOOL_RULE]}),
        );
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let t = trainer(&report, 40);
        assert_eq!(
            (
                t.trainer_kind,
                t.tags.contains(CardTag::AceSpec),
                t.text.as_str()
            ),
            (TrainerKind::Item, true, "ベンチに出す。")
        );
        let t = trainer(&report, 41);
        assert_eq!(
            (t.trainer_kind, t.tags.contains(CardTag::AceSpec)),
            (TrainerKind::Tool, true)
        );

        // 索引と特別なルールが食い違うものはエラー
        let mut f = Fixture::new();
        f.add_trainer(
            40,
            "キャリー",
            &["tr"],
            json!({"rules": [ace], "texts": ["ベンチに出す。", ITEM_RULE]}),
        );
        assert_eq!(only_error(&f, 40), CardErrorKind::AceSpecMismatch);
        let mut f = Fixture::new();
        f.add_trainer(
            40,
            "キャリー",
            &["ace", "tr"],
            json!({"texts": ["ベンチに出す。", ITEM_RULE]}),
        );
        assert_eq!(only_error(&f, 40), CardErrorKind::AceSpecMismatch);
    }

    #[test]
    fn alternate_printing_uses_kind_of_representative() {
        let ace = "ACE SPECのカードは、デッキに1枚しか入れられない。";
        let mut f = Fixture::new();
        f.add_trainer(
            40,
            "マント",
            &["ace", "tool"],
            json!({"rules": [ace], "texts": ["効果文。", TOOL_RULE]}),
        );
        f.add_trainer(
            41,
            "マント",
            &[],
            json!({"rules": [ace], "texts": ["効果文。", TOOL_RULE]}),
        );
        f.index["alt"] = json!({"41": 40});
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let t = trainer(&report, 41);
        assert_eq!(
            (t.trainer_kind, t.tags.contains(CardTag::AceSpec)),
            (TrainerKind::Tool, true)
        );

        // 代表が無い別の刷りと、tk に無いカードはエラー
        f.index["alt"] = json!({"41": 99});
        assert_eq!(only_error(&f, 41), CardErrorKind::MissingTrainerKind);
        f.index["alt"] = json!({});
        assert_eq!(only_error(&f, 41), CardErrorKind::MissingTrainerKind);
        // 形の違う代表は、そのカードだけのエラー
        f.index["alt"] = json!({"41": null});
        assert!(matches!(only_error(&f, 41), CardErrorKind::InvalidAlt(_)));
    }

    #[test]
    fn kind_rule_may_come_first_twice_in_rules_or_not_at_all() {
        let mut f = Fixture::new();
        f.add_trainer(
            40,
            "先",
            &["tool"],
            json!({"texts": [TOOL_RULE, "効果文。"]}),
        );
        f.add_trainer(
            41,
            "二度",
            &["sp"],
            json!({"texts": ["効果文。", SUPPORTER_RULE, SUPPORTER_RULE]}),
        );
        f.add_trainer(
            42,
            "ルールの欄",
            &["tool"],
            json!({"rules": [TOOL_RULE], "texts": ["効果文。"]}),
        );
        f.add_trainer(43, "無し", &["sp"], json!({"texts": ["効果文。"]}));
        // 前の期のカードの再録の、スタジアムの古い言い回し
        f.add_trainer(
            44,
            "古い言い回し",
            &["st"],
            json!({"texts": ["効果文。", "スタジアムは、自分の番に1枚だけ、バトル場の横に出せる。別の名前のスタジアムが場に出たなら、このカードをトラッシュする。"]}),
        );
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        for id in 40..=44 {
            assert_eq!(trainer(&report, id).text, "効果文。", "{id}");
        }
    }

    #[test]
    fn effect_text_keeps_official_notation() {
        let mut f = Fixture::new();
        let effect = "このカードは、自分の手札を2枚トラッシュしなければ使えない。\n自分の山札からポケモンを1枚選び、手札に加える。";
        f.add_trainer(40, "ボール", &["tr"], json!({"texts": [effect, ITEM_RULE]}));
        assert_eq!(trainer(&f.report(), 40).text, effect);
    }

    /// ドラゴンZ ドラゴンクローの形。ルールの文と効果文が 1 つになり、ワザの注記が効果文と並んでいる。
    #[test]
    fn a_rule_joined_to_the_text_and_a_stray_gx_note_are_split_off() {
        let mut f = Fixture::new();
        let texts = json!({
            "texts": [format!("{OLD_TOOL_RULE}\n効果文。"), GX_NOTE],
            "attacks": [{"name": "ドラゴンバーンGX", "text": "80ダメージ。", "cost": ["none"], "damage": "80×"}],
        });
        f.add_trainer(36898, "ドラゴンZ", &["tool"], texts);
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let tool = trainer(&report, 36898);
        assert_eq!(tool.text, "効果文。");
        let [attack] = tool.attacks.as_slice() else {
            panic!("ワザは 1 つ");
        };
        assert_eq!(attack.text, format!("80ダメージ。{GX_NOTE}"));

        // ワザの無いカードの注記は、知らない効果文として残す
        let mut f = Fixture::new();
        let texts = json!({"texts": [OLD_TOOL_RULE, "効果文。", GX_NOTE]});
        f.add_trainer(40, "どうぐ", &["tool"], texts);
        assert_eq!(only_error(&f, 40), CardErrorKind::MultipleTrainerTexts);
    }

    #[test]
    fn unknown_or_other_kind_rules_are_errors() {
        // どうぐのルールの文が無い
        let mut f = Fixture::new();
        f.add_trainer(
            40,
            "大きなおまもり",
            &["tool"],
            json!({"texts": ["効果文。", ITEM_RULE]}),
        );
        assert_eq!(
            only_error(&f, 40),
            CardErrorKind::UnknownTrainerRule(ITEM_RULE.to_owned())
        );

        // 剣盾期までのどうぐには、グッズのルールの文も付く。今の言い回しのどうぐの文に残った印刷もある
        for tool_rule in [OLD_TOOL_RULE, TOOL_RULE] {
            let mut f = Fixture::new();
            let texts = json!({"texts": [tool_rule, "効果文。", ITEM_RULE]});
            f.add_trainer(40, "大きなおまもり", &["tool"], texts);
            assert_eq!(trainer(&f.report(), 40).text, "効果文。");
        }

        // 知らない言い回しのルールの文
        let mut f = Fixture::new();
        let odd = "グッズは、自分の番に何枚でも使えます。";
        f.add_trainer(40, "ボール", &["tr"], json!({"texts": ["効果文。", odd]}));
        assert_eq!(
            only_error(&f, 40),
            CardErrorKind::UnknownTrainerRule(odd.to_owned())
        );

        // 2 枚を組み合わせて出すスタジアムなど、特別なルールの知らない文
        let mut f = Fixture::new();
        let combine = "このカードは1枚だけでは出せず、2種類を組み合わせて場に出す。";
        f.add_trainer(
            40,
            "伝説",
            &["st"],
            json!({"rules": [combine, STADIUM_RULE], "texts": ["効果文。"]}),
        );
        assert_eq!(
            only_error(&f, 40),
            CardErrorKind::UnknownTrainerRule(combine.to_owned())
        );
    }

    #[test]
    fn a_stadium_of_two_kinds_becomes_two_cards() {
        let rule = "このカードは1枚だけでは出せず、自分の手札から2種類の「伝説」を組み合わせて、1枚のスタジアムとして場に出す。";
        let mut f = Fixture::new();
        let text = json!({"rules": [rule, STADIUM_RULE], "texts": ["効果文。"]});
        f.add_trainer(40, "伝説", &["st"], text.clone());
        f.regulations["standard"] = json!([2, 40]);
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let first = trainer(&report, 40);
        let second = trainer(&report, 65_576);
        assert_eq!(first.stadium_partner, Some(second.id));
        assert_eq!(first.text, "効果文。");
        let expected = Trainer {
            id: second.id,
            stadium_partner: Some(first.id),
            ..first.clone()
        };
        assert_eq!(*second, expected);
        assert!(report.cards.is_sorted_by_key(CardData::id));

        // 別の名前の文か、スタジアムでないカードの文なら、分からないのでエラーにする
        for (name, kind) in [("別の伝説", "st"), ("伝説", "tr")] {
            let mut f = Fixture::new();
            f.add_trainer(40, name, &[kind], text.clone());
            let error = only_error(&f, 40);
            assert_eq!(error, CardErrorKind::UnknownTrainerRule(rule.to_owned()));
        }
    }

    #[test]
    fn a_v_union_becomes_four_cards() {
        let rules = [
            "対戦中に1回、自分の番に、自分のトラッシュにある4種類のリザードV-UNIONを組み合わせて、ベンチに出す。",
            "ポケモンV-UNIONがきぜつしたとき、相手はサイドを3枚とる。",
        ];
        let fixture = |stage: &str| {
            let mut f = Fixture::new();
            f.index["cards"][1][1] = json!("リザードV-UNION");
            f.index["grp"]["v"] = json!([2]);
            f.index["grp"]["vunion"] = json!([2]);
            f.index["det"]["2"][1] = json!(stage);
            f.texts["cards"]["2"]["rules"] = json!(rules);
            f.evolutions["cards"].as_object_mut().unwrap().remove("2");
            f
        };
        let report = fixture("V-UNION").report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let parts = [2, 65_538, 131_074, 196_610].map(CardId);
        let first = pokemon(&report, 2);
        assert_eq!(
            (first.stage, first.prizes, first.evolves_from.as_deref()),
            (Stage::VUnion, PrizeCount(3), None)
        );
        assert_eq!(first.union_parts, parts);
        for id in parts {
            let expected = Pokemon {
                id,
                ..first.clone()
            };
            assert_eq!(*pokemon(&report, id.0), expected);
        }
        assert!(report.cards.is_sorted_by_key(CardData::id));

        // 進化段階とルールの文が食い違えば、分からないのでエラーにする
        assert_eq!(
            fixture("たね").error_of_card2(),
            CardErrorKind::VUnionMismatch
        );
    }

    #[test]
    fn trainer_kind_and_text_problems_are_errors() {
        let mut f = Fixture::new();
        f.add_trainer(40, "ボール", &["tr", "sp"], json!({"texts": ["効果文。"]}));
        assert_eq!(
            only_error(&f, 40),
            CardErrorKind::ConflictingTrainerKinds(vec![TrainerKind::Supporter, TrainerKind::Item])
        );

        // ACE SPEC だけで元の種類が無い
        let mut f = Fixture::new();
        f.add_trainer(40, "ボール", &["ace"], json!({"texts": ["効果文。"]}));
        assert_eq!(only_error(&f, 40), CardErrorKind::MissingTrainerKind);

        for texts in [
            json!([ITEM_RULE]),
            json!(["", ITEM_RULE]),
            json!([" \n", ITEM_RULE]),
        ] {
            let mut f = Fixture::new();
            f.add_trainer(40, "ボール", &["tr"], json!({"texts": texts}));
            assert_eq!(only_error(&f, 40), CardErrorKind::MissingTrainerText);
        }

        let mut f = Fixture::new();
        f.add_trainer(
            40,
            "ボール",
            &["tr"],
            json!({"texts": ["効果文1。", "効果文2。"]}),
        );
        assert_eq!(only_error(&f, 40), CardErrorKind::MultipleTrainerTexts);

        let mut f = Fixture::new();
        f.add_trainer(40, "ボール", &["tr"], json!({"texts": ["効果文。"]}));
        f.texts["cards"].as_object_mut().unwrap().remove("40");
        assert_eq!(only_error(&f, 40), CardErrorKind::MissingText);

        let mut f = Fixture::new();
        f.add_trainer(40, "ボール", &["tr"], json!({"texts": "効果文。"}));
        assert!(matches!(only_error(&f, 40), CardErrorKind::InvalidText(_)));
    }

    /// ワザが書かれているどうぐ。どうぐではないトレーナーズにワザがあれば、エラーにする。
    #[test]
    fn tools_keep_their_attacks() {
        let texts = json!({
            "attacks": [{"name": "ワザ", "text": "", "cost": ["none"], "damage": "30"}],
            "texts": ["効果文。", TOOL_RULE],
        });
        let mut f = Fixture::new();
        f.add_trainer(40, "ワザマシン", &["tool"], texts);
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let machine = trainer(&report, 40);
        assert_eq!(machine.fossil, None);
        assert_eq!(
            machine.attacks,
            [PokemonAttack {
                name: "ワザ".to_owned(),
                cost: vec![EnergyType::Colorless],
                extra_cost: false,
                damage: Some(Damage {
                    base: 30,
                    mark: None,
                }),
                text: String::new(),
            }]
        );

        let mut f = Fixture::new();
        let texts = json!({
            "attacks": [{"name": "ワザ", "text": "", "cost": ["none"], "damage": "30"}],
            "texts": ["効果文。", ITEM_RULE],
        });
        f.add_trainer(40, "ボール", &["tr"], texts);
        assert_eq!(only_error(&f, 40), CardErrorKind::TrainerWithAttacks);
    }

    const FOSSIL_TEXT: &str = "このカードは、HP60の無色タイプのたねポケモンとして、場に出せる。\
                               このカードは、特殊状態にならず、にげられない。";

    fn add_fossil(f: &mut Fixture, text: &str) {
        f.add_trainer(
            40,
            "ふるい化石",
            &["tr"],
            json!({"abilities": [{"name": "まもり", "text": "このポケモンは にげられない。"}],
                   "texts": [text, ITEM_RULE]}),
        );
    }

    /// 化石は HP とタイプと特性を持ち、進化元になれる。
    #[test]
    fn a_fossil_keeps_its_stats_and_can_be_evolved_from() {
        let mut f = Fixture::new();
        add_fossil(&mut f, FOSSIL_TEXT);
        f.evolutions["cards"]["2"] =
            json!({"from": ["ふるい化石"], "line": [["ふるい化石"], ["リザード"]]});
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let fossil = trainer(&report, 40).fossil.as_ref().unwrap();
        assert_eq!(fossil.hp, Hp(60));
        assert_eq!(fossil.pokemon_type, EnergyType::Colorless);
        let [ability] = fossil.abilities.as_slice() else {
            panic!("{fossil:?}");
        };
        assert_eq!(ability.name, "まもり");
        assert_eq!(
            pokemon(&report, 2).evolves_from.as_deref(),
            Some("ふるい化石")
        );
    }

    /// 対戦準備でだけ場に出せるトレーナーズも、HP とタイプを持つ。
    #[test]
    fn a_card_that_enters_only_in_setup_keeps_its_hp() {
        let text = "対戦準備でポケモンを場に出すとき、このカードが手札にあるなら、このカードをHP120の無色タイプのたねポケモンとして、ウラにして場に出してよい。（このカードは、対戦準備以外では場に出せない。）";
        let fossil = fossil(text, Vec::new()).unwrap().unwrap();
        assert_eq!(fossil.hp, Hp(120));
        assert_eq!(fossil.pokemon_type, EnergyType::Colorless);
        assert!(fossil.abilities.is_empty());
    }

    #[test]
    fn a_fossil_of_the_older_wording_is_a_fossil() {
        let mut f = Fixture::new();
        let text = "このカードは、HP70の無色タイプのたねポケモンとして、場に出すことができる。";
        f.add_trainer(
            40,
            "ふるい化石",
            &["tr"],
            json!({"texts": [text, ITEM_RULE]}),
        );
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let fossil = trainer(&report, 40).fossil.as_ref().unwrap();
        assert_eq!(fossil.hp, Hp(70));
        assert!(fossil.abilities.is_empty());
    }

    #[test]
    fn a_fossil_that_cannot_be_read_is_an_error() {
        for text in [
            "このカードは、HP六十の無色タイプのたねポケモンとして、場に出せる。",
            "このカードは、HP60の炎タイプのたねポケモンとして、場に出せる。",
            "このカードは、HP60タイプのたねポケモンとして、場に出せる。",
            "化石ではない効果文。",
        ] {
            let mut f = Fixture::new();
            add_fossil(&mut f, text);
            assert_eq!(only_error(&f, 40), CardErrorKind::InvalidFossil, "{text}");
        }
    }

    /// 進化元が 2 つ並ぶページは、カードに書かれている進化元が分かるものだけを直す。
    #[test]
    fn a_branched_line_uses_the_printed_pre_evolution() {
        let mut f = Fixture::new();
        f.index["cards"][0][1] = json!("ヌメイル");
        f.index["cards"][1][1] = json!("ヌメルゴン");
        f.evolutions["cards"]["2"] = json!({
            "from": ["ヌメイル", "ヒスイ ヌメイル"],
            "line": [["ヌメイル", "ヒスイ ヌメイル"], ["ヌメルゴン", "ヒスイ ヌメルゴン"]],
        });
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(
            pokemon(&report, 2).evolves_from.as_deref(),
            Some("ヌメイル")
        );

        // ページに無い進化元は使わない
        f.evolutions["cards"]["2"]["from"] = json!(["ヒトカゲ", "ヒスイ ヌメイル"]);
        assert_eq!(
            f.error_of_card2(),
            CardErrorKind::AmbiguousEvolvesFrom(vec![
                "ヒトカゲ".to_owned(),
                "ヒスイ ヌメイル".to_owned()
            ])
        );
    }

    #[test]
    fn generated_trainers_load_into_card_db() {
        let mut f = Fixture::new();
        f.add_trainer(
            40,
            "ボール",
            &["ace", "tr"],
            json!({"rules": ["ACE SPECのカードは、デッキに1枚しか入れられない。"],
                   "texts": ["山札を引く。", ITEM_RULE]}),
        );
        f.add_trainer(
            41,
            "博士",
            &["sp"],
            json!({"texts": ["手札を引く。", SUPPORTER_RULE]}),
        );
        let report = f.report();
        let file = ptcg_cards::CardDataFile {
            v: ptcg_cards::FORMAT_VERSION,
            cards: report.cards,
        };
        let json = serde_json::to_string(&file).unwrap();
        let value: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            value["cards"][2],
            json!({"kind": "trainer", "id": 40, "name": "ボール", "expansion": "SV1S",
                   "regulations": [], "trainer": "item", "tags": ["ace_spec"], "text": "山札を引く。"})
        );
        let db = ptcg_cards::CardDb::from_json(&json).unwrap();
        assert_eq!(db.cards(), file.cards.as_slice());
    }

    const ENERGY_TEXT: &str =
        "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。";

    fn special_energy(report: &Report, id: u32) -> &SpecialEnergy {
        let mut cards = report.cards.iter();
        let found = cards.find_map(|card| match card {
            CardData::SpecialEnergy(e) if e.id == CardId(id) => Some(e),
            CardData::SpecialEnergy(_)
            | CardData::Pokemon(_)
            | CardData::BasicEnergy(_)
            | CardData::Trainer(_) => None,
        });
        found.unwrap()
    }

    /// 特別なルールの文は、効果文に入れずにタグにする。別の刷りは、代表のカードの種類で見る。
    #[test]
    fn generates_special_energies() {
        let mut f = Fixture::new();
        f.add_special_energy(40, &["esp"], json!({"texts": [ENERGY_TEXT]}));
        let ace = json!({"rules": [crate::groups::ACE_SPEC_RULE], "texts": [ENERGY_TEXT]});
        f.add_special_energy(41, &["esp", "eace"], ace.clone());
        f.add_special_energy(42, &[], ace);
        f.index["alt"] = json!({"42": 41});
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let energy = special_energy(&report, 40);
        assert_eq!(energy.text, ENERGY_TEXT);
        assert!(energy.tags.is_empty());
        for id in [41, 42] {
            let energy = special_energy(&report, id);
            assert_eq!(energy.text, ENERGY_TEXT);
            assert!(energy.tags.contains(CardTag::AceSpec));
        }
        let file = ptcg_cards::CardDataFile {
            v: ptcg_cards::FORMAT_VERSION,
            cards: report.cards,
        };
        let value = serde_json::to_value(&file).unwrap();
        assert_eq!(
            value["cards"][3],
            json!({"kind": "special_energy", "id": 41, "name": "ヒカリエネルギー",
                   "expansion": "SV1S", "regulations": [], "tags": ["ace_spec"],
                   "text": ENERGY_TEXT})
        );
        let db = ptcg_cards::CardDb::from_json(&value.to_string()).unwrap();
        assert_eq!(db.cards(), file.cards.as_slice());
    }

    /// ダブル無色エネルギー。効果文が特別なルールの欄に入っている刷りがある。
    #[test]
    fn an_effect_among_the_rules_of_an_energy_is_its_text() {
        let mut f = Fixture::new();
        let text = "このカードは、無色エネルギー2個ぶんとしてはたらく。";
        f.add_special_energy(40, &["esp"], json!({"rules": [text]}));
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(special_energy(&report, 40).text, text);
    }

    /// ファーストチケットとマスターボールの形。
    #[test]
    fn a_split_text_is_joined_and_the_reprint_note_is_dropped() {
        let mut f = Fixture::new();
        let split = json!({"texts": ["1枚だけ使える。", "先攻になる。", ITEM_RULE]});
        f.add_trainer(27854, "チケット", &["tr"], split.clone());
        f.add_trainer(
            40,
            "ボール",
            &["tr"],
            json!({"texts": ["効果文。", REPRINT_NOTE, ILLUSTRATOR_NOTICE]}),
        );
        let report = f.report();
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(
            trainer(&report, 27854).text,
            "1枚だけ使える。\n先攻になる。"
        );
        assert_eq!(trainer(&report, 40).text, "効果文。");

        let mut f = Fixture::new();
        f.add_trainer(40, "チケット", &["tr"], split);
        assert_eq!(only_error(&f, 40), CardErrorKind::MultipleTrainerTexts);
    }

    #[test]
    fn special_energies_that_are_not_understood_are_errors() {
        let error = |codes: &[&str], texts: Value| {
            let mut f = Fixture::new();
            f.add_special_energy(40, codes, texts);
            only_error(&f, 40)
        };
        assert_eq!(
            error(&[], json!({"texts": [ENERGY_TEXT]})),
            CardErrorKind::NotListedAsSpecialEnergy
        );
        assert_eq!(
            error(&["esp", "eace"], json!({"texts": [ENERGY_TEXT]})),
            CardErrorKind::AceSpecMismatch
        );
        // 働くエネルギーが書かれていない効果文は、黙って通さない
        let text = "このカードは、ポケモンについているかぎり、にげるためのエネルギーをなくす。";
        assert_eq!(
            error(&["esp"], json!({"texts": [text]})),
            CardErrorKind::NoEnergyInText(text.to_owned())
        );
        let ability = json!({"abilities": [{"name": "ひかる", "text": "効果文。"}],
                             "texts": [ENERGY_TEXT]});
        assert_eq!(
            error(&["esp"], ability),
            CardErrorKind::EnergyWithAttacksOrAbilities
        );
    }
}
