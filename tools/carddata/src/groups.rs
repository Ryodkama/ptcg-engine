//! カードの区分（[`CardTag`]）を、公式のカード検索（索引の `grp`）と、カードに印刷された特別なルールの
//! 文から決める。
//!
//! 両方から分かる区分は、食い違えばエラーにする。片方のデータの欠けや、言い回しの変化に気づくため。

use std::collections::{BTreeMap, BTreeSet};

use ptcg_cards::{CardData, CardTag, CardTags};

use crate::generate::{CardErrorKind, InputError};

/// 索引の `grp` のコードと、そのカードが持つタグ。公式のカード検索の区分。
const SEARCH_GROUPS: [(&str, CardTag); 31] = [
    ("ichigeki", CardTag::SingleStrike),
    ("rengeki", CardTag::RapidStrike),
    ("fusion", CardTag::FusionStrike),
    ("ancient", CardTag::Ancient),
    ("future", CardTag::Future),
    ("prism", CardTag::PrismStar),
    ("terastal", CardTag::Terastal),
    ("ex", CardTag::Ex),
    ("mega_ex", CardTag::MegaEx),
    ("v", CardTag::V),
    ("vmax", CardTag::VMax),
    ("vstar", CardTag::VStar),
    ("vunion", CardTag::VUnion),
    ("radiant", CardTag::Radiant),
    ("gx", CardTag::Gx),
    ("ub", CardTag::UltraBeast),
    ("alola", CardTag::Alolan),
    ("ex_old", CardTag::OldEx),
    ("m_evo", CardTag::MegaEvolution),
    ("break", CardTag::Break),
    ("restored", CardTag::Restored),
    ("dual", CardTag::DualType),
    ("trait", CardTag::AncientTrait),
    ("plasma_p", CardTag::TeamPlasma),
    ("plasma_t", CardTag::TeamPlasma),
    ("plasma_e", CardTag::TeamPlasma),
    ("flare", CardTag::FlareGear),
    ("great", CardTag::Great),
    ("legend", CardTag::Legend),
    ("sp", CardTag::Sp),
    ("lv_x", CardTag::LvX),
];

/// 特別なルールの「●●がきぜつしたとき、相手はサイドをN枚とる。」の●●と、その区分。
///
/// 名前ではなく文で決めるのは、メガヤンマex のように「メガ」で始まってもメガシンカex でないカードがあるため。
/// メガシンカex はポケモンex でもある（上級ガイドに記述なし。C++ 版と同じ）。「ポケモンV」を数える特性は
/// VMAX も数え（公式 Q&A、ガラル サンダーV「とうそうほんのう」）、公式のカード検索の「ポケモンV」には
/// VMAX、VSTAR、V-UNION も入る。
const KNOCK_OUT_RULES: [(&str, &[CardTag]); 10] = [
    ("ポケモンex", &[CardTag::Ex]),
    ("メガシンカex", &[CardTag::Ex, CardTag::MegaEx]),
    ("ポケモンV", &[CardTag::V]),
    // S3a の表記
    ("ポケモン【V】", &[CardTag::V]),
    ("ポケモンVMAX", &[CardTag::V, CardTag::VMax]),
    ("ポケモンVSTAR", &[CardTag::V, CardTag::VStar]),
    ("ポケモンV-UNION", &[CardTag::V, CardTag::VUnion]),
    ("ポケモンGX", &[CardTag::Gx]),
    ("TAG TEAM", &[CardTag::Gx, CardTag::TagTeam]),
    ("ポケモンEX", &[CardTag::OldEx]),
];

/// テラスタルのポケモンの注記。公式データでは、ほぼ注記にあり、特別なルールにある印刷もある。
pub(crate) const TERASTAL_NOTE: &str =
    "このポケモンは、ベンチにいるかぎり、ワザのダメージを受けない。";

/// ACE SPEC のカードに印刷された特別なルールの文。
pub(crate) const ACE_SPEC_RULE: &str = "ACE SPECのカードは、デッキに1枚しか入れられない。";

/// そのほかの特別なルールの文と、その区分。
const OTHER_RULES: [(&str, &[CardTag]); 7] = [
    (TERASTAL_NOTE, &[CardTag::Terastal]),
    (ACE_SPEC_RULE, &[CardTag::AceSpec]),
    (
        "かがやくポケモンは、デッキに1枚しか入れられない。",
        &[CardTag::Radiant],
    ),
    (
        "同じ名前の（プリズムスター）のカードは、デッキに1枚しか入れられない。トラッシュには行かず、ロストゾーンに置く。",
        &[CardTag::PrismStar],
    ),
    (
        "M進化ポケモンになったとき、自分の番は終わる。",
        &[CardTag::OldEx, CardTag::MegaEvolution],
    ),
    (
        "ポケモン☆は、デッキに1枚しか入れることができません。",
        &[CardTag::Star],
    ),
    (
        "【ポケモン☆】は、デッキに1枚しか入れることができません。",
        &[CardTag::Star],
    ),
];

/// カードに「●●（の）ルール」と書かれたポケモンの区分（公式 Q&A「ルールを持つポケモンとは、
/// どのようなカードですか？」、上級ガイド p.49〜50）。含まれる区分（VMAX など）は書かない。
const RULE_BOX_GROUPS: [CardTag; 7] = [
    CardTag::Ex,
    CardTag::V,
    CardTag::Radiant,
    CardTag::Gx,
    CardTag::OldEx,
    CardTag::Break,
    CardTag::PrismStar,
];

/// 名前の形と、その名前のポケモンが必ず持つ区分。検索に出てこない刷りの、データの欠けに気づくため。
const NAMED_GROUPS: [(NameForm, CardTag); 10] = [
    (NameForm::Ends("ex"), CardTag::Ex),
    (NameForm::Ends("V"), CardTag::V),
    (NameForm::Ends("VMAX"), CardTag::VMax),
    (NameForm::Ends("VSTAR"), CardTag::VStar),
    (NameForm::Ends("V-UNION"), CardTag::VUnion),
    (NameForm::Ends("GX"), CardTag::Gx),
    (NameForm::Ends("EX"), CardTag::OldEx),
    (NameForm::Ends("BREAK"), CardTag::Break),
    (NameForm::Starts("かがやく"), CardTag::Radiant),
    (NameForm::Starts("アローラ "), CardTag::Alolan),
];

#[derive(Clone, Copy)]
enum NameForm {
    Starts(&'static str),
    Ends(&'static str),
}

/// カード ID ごとの、公式のカード検索の区分。
#[derive(Debug)]
pub(crate) struct SearchGroups(BTreeMap<u32, BTreeSet<CardTag>>);

impl SearchGroups {
    /// 索引の `grp` から作る。
    ///
    /// # Errors
    ///
    /// 知らないコードがあるとき。コードが無いか一覧が空のとき（検索の失敗と見分けられないため）。
    pub(crate) fn new(grp: &BTreeMap<String, Vec<u32>>) -> Result<Self, InputError> {
        let known = |code: &String| SEARCH_GROUPS.iter().any(|(known, _)| known == code);
        if let Some(code) = grp.keys().find(|code| !known(code)) {
            return Err(InputError::UnknownGroup(code.clone()));
        }
        let mut by_card: BTreeMap<u32, BTreeSet<CardTag>> = BTreeMap::new();
        for (code, tag) in SEARCH_GROUPS {
            let ids = grp
                .get(code)
                .filter(|ids| !ids.is_empty())
                .ok_or(InputError::MissingGroup(code))?;
            for id in ids {
                by_card.entry(*id).or_default().insert(tag);
            }
        }
        Ok(Self(by_card))
    }

    /// `id` のカードの区分。`hidden` は、検索に出てこない別の刷りか。
    pub(crate) fn of(&self, id: u32, hidden: bool) -> Searched {
        Searched {
            tags: self.0.get(&id).cloned().unwrap_or_default(),
            hidden,
        }
    }
}

/// カード検索から分かる、1 枚の区分。
#[derive(Debug, Default)]
pub(crate) struct Searched {
    pub(crate) tags: BTreeSet<CardTag>,
    /// 検索に出てこない別の刷り。区分があっても一覧に載らない。
    pub(crate) hidden: bool,
}

/// BREAK進化ポケモンのルールの文が指す、進化する前のポケモンの名前。
pub(crate) fn break_evolves_from(rule: &str) -> Option<&str> {
    rule.strip_prefix("BREAK進化する前の")?
        .strip_suffix("の「ワザ・特性・弱点・抵抗力・にげる」を引きつぐ。")
}

/// 特別なルールの文 1 つが表す区分。知らない文なら `None`。
pub(crate) fn rule_groups(rule: &str) -> Option<&'static [CardTag]> {
    let knocked_out = KNOCK_OUT_RULES.iter().find(|(kind, _)| {
        rule.strip_prefix(kind)
            .is_some_and(|rest| rest.starts_with("がきぜつしたとき"))
    });
    if let Some((_, tags)) = knocked_out.or_else(|| OTHER_RULES.iter().find(|(r, _)| *r == rule)) {
        return Some(tags);
    }
    // 途中にカードの名前が入る文
    if break_evolves_from(rule).is_some() {
        return Some(&[CardTag::Break]);
    }
    if rule.starts_with("ゲンシ") && rule.ends_with("EXになったとき、自分の番は終わる。")
    {
        return Some(&[CardTag::OldEx, CardTag::MegaEvolution, CardTag::Primal]);
    }
    if rule.starts_with("対戦中に1回、自分の番に、自分のトラッシュにある4種類の")
        && rule.ends_with("V-UNIONを組み合わせて、ベンチに出す。")
    {
        return Some(&[CardTag::V, CardTag::VUnion]);
    }
    None
}

/// ポケモンのタグ。特別なルールの文、注記、カード検索の区分から決める。
///
/// 特別なルールが欠けた ex は、名前と検索の両方がポケモンex なら、ポケモンex にする。知らないルールの
/// 文と注記は、効果を読み落とさないようにエラーにする。
pub(crate) fn pokemon_tags(
    name: &str,
    rules: &[String],
    notes: &[String],
    searched: &Searched,
) -> Result<CardTags, CardErrorKind> {
    if let Some(note) = notes.iter().find(|note| *note != TERASTAL_NOTE) {
        return Err(CardErrorKind::UnknownNote(note.clone()));
    }
    let mut printed = BTreeSet::new();
    for rule in rules.iter().chain(notes) {
        let groups =
            rule_groups(rule).ok_or_else(|| CardErrorKind::UnknownRule(rule.to_owned()))?;
        printed.extend(groups);
    }
    let no_rule = rules.iter().all(|rule| rule == TERASTAL_NOTE);
    if no_rule && name.ends_with("ex") && searched.tags.contains(&CardTag::Ex) {
        printed.insert(CardTag::Ex);
    }
    let mut tags = reconcile(printed, searched)?;
    if RULE_BOX_GROUPS.iter().any(|tag| tags.contains(tag)) {
        tags.insert(CardTag::RuleBox);
    }
    build(tags, CardTag::fits_pokemon)
}

/// トレーナーズのタグ。`printed` は、特別なルールの文が表す区分。
pub(crate) fn trainer_tags(
    printed: BTreeSet<CardTag>,
    searched: &Searched,
) -> Result<CardTags, CardErrorKind> {
    build(reconcile(printed, searched)?, CardTag::fits_trainers)
}

/// 特殊エネルギーのタグ。`printed` は、特別なルールの文が表す区分。
pub(crate) fn energy_tags(
    printed: BTreeSet<CardTag>,
    searched: &Searched,
) -> Result<CardTags, CardErrorKind> {
    build(reconcile(printed, searched)?, CardTag::fits_energies)
}

/// 印刷された文の区分 `printed` と検索の区分を、食い違わないことを確かめて合わせる。
fn reconcile(
    printed: BTreeSet<CardTag>,
    searched: &Searched,
) -> Result<BTreeSet<CardTag>, CardErrorKind> {
    for (_, tag) in SEARCH_GROUPS {
        if is_search_only(tag) {
            continue;
        }
        match (printed.contains(&tag), searched.tags.contains(&tag)) {
            (true, false) if !searched.hidden => return Err(CardErrorKind::NotInSearch(tag)),
            (false, true) => return Err(CardErrorKind::NotPrinted(tag)),
            (true, _) | (false, false) => {}
        }
    }
    let labels = [CardTag::Ancient, CardTag::Future];
    if labels.iter().all(|label| searched.tags.contains(label)) {
        return Err(CardErrorKind::ConflictingLabels);
    }
    Ok(printed.union(&searched.tags).copied().collect())
}

fn build(tags: BTreeSet<CardTag>, fits: fn(CardTag) -> bool) -> Result<CardTags, CardErrorKind> {
    if let Some(&tag) = tags.iter().find(|&&tag| !fits(tag)) {
        return Err(CardErrorKind::MisplacedGroup(tag));
    }
    CardTags::new(tags).map_err(CardErrorKind::InvalidTags)
}

/// カード検索だけで分かり、カードの文からは分からない区分か。
fn is_search_only(tag: CardTag) -> bool {
    let printed = KNOCK_OUT_RULES.iter().chain(&OTHER_RULES);
    SEARCH_GROUPS.iter().any(|&(_, group)| group == tag)
        && tag != CardTag::Break
        && !printed.into_iter().any(|(_, tags)| tags.contains(&tag))
}

/// `card` のタグを、カード検索だけで分かるものと、残りに分ける。
pub(crate) fn split_search_only(card: &CardData) -> (Vec<CardTag>, Vec<CardTag>) {
    card.tags().iter().partition(|&tag| is_search_only(tag))
}

/// 名前の形から必ず持つと分かるのに、`tags` に無い区分。
pub(crate) fn missing_from_name(name: &str, tags: CardTags) -> Option<CardTag> {
    NAMED_GROUPS
        .into_iter()
        .filter(|(form, _)| match form {
            NameForm::Starts(start) => name.starts_with(start),
            NameForm::Ends(end) => name.ends_with(end),
        })
        .map(|(_, tag)| tag)
        .find(|&tag| !tags.contains(tag))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EX: &str = "ポケモンexがきぜつしたとき、相手はサイドを2枚とる。";
    const MEGA: &str = "メガシンカexがきぜつしたとき、相手はサイドを3枚とる。";
    const RADIANT: &str = "かがやくポケモンは、デッキに1枚しか入れられない。";
    const BREAK: &str =
        "BREAK進化する前のメレシーの「ワザ・特性・弱点・抵抗力・にげる」を引きつぐ。";
    const PRISM: &str = "同じ名前の（プリズムスター）のカードは、デッキに1枚しか入れられない。トラッシュには行かず、ロストゾーンに置く。";

    fn searched(tags: &[CardTag]) -> Searched {
        Searched {
            tags: tags.iter().copied().collect(),
            hidden: false,
        }
    }

    fn tags(
        name: &str,
        rules: &[&str],
        notes: &[&str],
        searched: &Searched,
    ) -> Result<Vec<CardTag>, CardErrorKind> {
        let owned = |texts: &[&str]| texts.iter().map(|&t| t.to_owned()).collect::<Vec<_>>();
        pokemon_tags(name, &owned(rules), &owned(notes), searched).map(|t| t.iter().collect())
    }

    /// 印刷された文と検索の両方で決まる区分。
    #[test]
    fn printed_rules_and_the_search_must_agree() {
        use CardTag::{
            Break, Ex, Gx, MegaEvolution, MegaEx, OldEx, Primal, PrismStar, Radiant, RuleBox,
            TagTeam, Terastal, V, VMax, VStar, VUnion,
        };
        let old_ex = "ポケモンEXがきぜつしたとき、相手はサイドを2枚とる。";
        // 文、検索の区分、できるタグ。タグは定義の順
        let cases: [(&[&str], &[CardTag], &[CardTag]); 17] = [
            (&[EX], &[Ex], &[Ex, RuleBox]),
            // メガシンカex はポケモンex でもある
            (&[MEGA], &[Ex, MegaEx], &[Ex, MegaEx, RuleBox]),
            // テラスタルの文は、特別なルールの節に入った印刷もある
            (
                &[TERASTAL_NOTE, EX],
                &[Ex, Terastal],
                &[Ex, Terastal, RuleBox],
            ),
            (
                &["ポケモンVがきぜつしたとき、相手はサイドを2枚とる。"],
                &[V],
                &[RuleBox, V],
            ),
            (
                &["ポケモン【V】がきぜつしたとき、相手はサイドを2枚とる。"],
                &[V],
                &[RuleBox, V],
            ),
            (
                &["ポケモンVMAXがきぜつしたとき、相手はサイドを3枚とる。"],
                &[V, VMax],
                &[RuleBox, V, VMax],
            ),
            (
                &["ポケモンVSTARがきぜつしたとき、相手はサイドを2枚とる。"],
                &[V, VStar],
                &[RuleBox, V, VStar],
            ),
            (
                &[
                    "対戦中に1回、自分の番に、自分のトラッシュにある4種類のモルペコV-UNIONを組み合わせて、ベンチに出す。",
                    "ポケモンV-UNIONがきぜつしたとき、相手はサイドを3枚とる。",
                ],
                &[V, VUnion],
                &[RuleBox, V, VUnion],
            ),
            (
                &["ポケモンGXがきぜつしたとき、相手はサイドを2枚とる。"],
                &[Gx],
                &[RuleBox, Gx],
            ),
            (
                &["TAG TEAMがきぜつしたとき、相手はサイドを3枚とる。"],
                &[Gx],
                &[RuleBox, Gx, TagTeam],
            ),
            (&[old_ex], &[OldEx], &[RuleBox, OldEx]),
            (
                &[old_ex, "M進化ポケモンになったとき、自分の番は終わる。"],
                &[OldEx, MegaEvolution],
                &[RuleBox, OldEx, MegaEvolution],
            ),
            (
                &[old_ex, "ゲンシグラードンEXになったとき、自分の番は終わる。"],
                &[OldEx, MegaEvolution],
                &[RuleBox, OldEx, MegaEvolution, Primal],
            ),
            // サイドの枚数の記載が無いルール（上級ガイド p.49）
            (&[RADIANT], &[Radiant], &[RuleBox, Radiant]),
            (&[BREAK], &[Break], &[RuleBox, Break]),
            (&[PRISM], &[PrismStar], &[RuleBox, PrismStar]),
            (&[], &[], &[]),
        ];
        for (rules, groups, expected) in cases {
            let search = searched(groups);
            assert_eq!(
                tags("ヒトカゲ", rules, &[], &search),
                Ok(expected.to_vec()),
                "{rules:?}"
            );
            // 検索に出てこない刷りは、文だけで決める
            let hidden = Searched {
                hidden: true,
                ..Searched::default()
            };
            assert_eq!(
                tags("ヒトカゲ", rules, &[], &hidden),
                Ok(expected.to_vec()),
                "{rules:?}"
            );
            for &tag in groups {
                let rest: Vec<_> = groups.iter().copied().filter(|&t| t != tag).collect();
                assert_eq!(
                    tags("ヒトカゲ", rules, &[], &searched(&rest)),
                    Err(CardErrorKind::NotInSearch(tag)),
                    "{rules:?}"
                );
                let hidden = Searched {
                    hidden: true,
                    ..searched(&[tag])
                };
                for search in [searched(&[tag]), hidden] {
                    assert_eq!(
                        tags("ヒトカゲ", &[], &[], &search),
                        Err(CardErrorKind::NotPrinted(tag)),
                        "{rules:?}"
                    );
                }
            }
        }
    }

    /// 検索だけで分かる区分。ルールを持つかには関わらない（公式 Q&A のチェリム「はるらんまん」）。
    #[test]
    fn search_only_groups_become_tags() {
        for tag in [
            CardTag::SingleStrike,
            CardTag::RapidStrike,
            CardTag::FusionStrike,
            CardTag::Ancient,
            CardTag::Future,
            CardTag::UltraBeast,
            CardTag::Alolan,
            CardTag::Restored,
            CardTag::DualType,
            CardTag::AncientTrait,
            CardTag::TeamPlasma,
            CardTag::Great,
            CardTag::Legend,
            CardTag::Sp,
            CardTag::LvX,
        ] {
            assert!(is_search_only(tag), "{tag:?}");
            assert_eq!(tags("ヒトカゲ", &[], &[], &searched(&[tag])), Ok(vec![tag]));
        }
        // 3 つとも持つカード（デオキシス）
        let styles = [
            CardTag::SingleStrike,
            CardTag::RapidStrike,
            CardTag::FusionStrike,
        ];
        assert_eq!(
            tags("デオキシス", &[], &[], &searched(&styles)),
            Ok(styles.to_vec())
        );
        assert_eq!(
            tags(
                "ヒトカゲ",
                &[],
                &[],
                &searched(&[CardTag::Ancient, CardTag::Future])
            ),
            Err(CardErrorKind::ConflictingLabels)
        );
        let trainer = |tags: &[CardTag]| {
            trainer_tags(BTreeSet::new(), &searched(tags)).map(|t| t.iter().collect::<Vec<_>>())
        };
        for tag in [
            CardTag::RapidStrike,
            CardTag::Future,
            CardTag::TeamPlasma,
            CardTag::FlareGear,
        ] {
            assert_eq!(trainer(&[tag]), Ok(vec![tag]));
        }
        assert_eq!(
            trainer(&[CardTag::UltraBeast]),
            Err(CardErrorKind::MisplacedGroup(CardTag::UltraBeast))
        );
        assert_eq!(
            tags("ヒトカゲ", &[], &[], &searched(&[CardTag::FlareGear])),
            Err(CardErrorKind::MisplacedGroup(CardTag::FlareGear))
        );
    }

    /// ◇（プリズムスター）のトレーナーズは、「ルールを持つポケモン」ではない。
    #[test]
    fn prism_star_trainers_have_no_rule_box() {
        let printed = || BTreeSet::from([CardTag::PrismStar]);
        let made = trainer_tags(printed(), &searched(&[CardTag::PrismStar])).unwrap();
        assert_eq!(made.iter().collect::<Vec<_>>(), [CardTag::PrismStar]);
        assert_eq!(
            trainer_tags(printed(), &searched(&[])),
            Err(CardErrorKind::NotInSearch(CardTag::PrismStar))
        );
    }

    /// 検索に無い区分は、文だけで決める。☆ は「ルールを持つポケモン」の一覧（公式 Q&A）に無い。
    #[test]
    fn star_comes_from_the_rule_alone() {
        for rule in [
            "ポケモン☆は、デッキに1枚しか入れることができません。",
            "【ポケモン☆】は、デッキに1枚しか入れることができません。",
        ] {
            assert_eq!(
                tags("ブラッキー☆", &[rule], &[], &searched(&[])),
                Ok(vec![CardTag::Star])
            );
        }
    }

    /// 公式データで特別なルールが欠けた ex（Nのゾロアークex など）は、検索と名前で決める。
    #[test]
    fn ex_without_its_rule_needs_the_search_and_the_name() {
        let expected = vec![CardTag::Ex, CardTag::RuleBox];
        let found = searched(&[CardTag::Ex]);
        assert_eq!(tags("Nのゾロアークex", &[], &[], &found), Ok(expected));
        assert_eq!(
            tags("ゾロアーク", &[], &[], &found),
            Err(CardErrorKind::NotPrinted(CardTag::Ex))
        );
        // 検索にも無ければ付かず、名前との突き合わせでエラーになる
        let none = pokemon_tags("Nのゾロアークex", &[], &[], &searched(&[])).unwrap();
        assert_eq!(
            missing_from_name("Nのゾロアークex", none),
            Some(CardTag::Ex)
        );
    }

    #[test]
    fn unknown_rules_and_notes_are_errors() {
        let note = "このポケモンは、にげられない。";
        assert_eq!(
            tags("ヒトカゲ", &[], &[note], &searched(&[])),
            Err(CardErrorKind::UnknownNote(note.to_owned()))
        );
        for rule in [
            "ポケモン〈V〉がきぜつしたとき、相手はサイドを2枚とる。",
            // 特別なルールの節に入った、昔の特殊能力（M6a のリザードン）
            "リザードンは、「炎」以外の自分のエネルギーを「炎」エネルギーとして扱うことができる。",
        ] {
            assert_eq!(
                tags("ヒトカゲ", &[rule], &[], &searched(&[])),
                Err(CardErrorKind::UnknownRule(rule.to_owned()))
            );
        }
    }

    #[test]
    fn names_tell_the_groups_they_must_have() {
        let none = CardTags::default();
        for (name, tag) in [
            ("ピカチュウex", CardTag::Ex),
            ("ピカチュウV", CardTag::V),
            ("ピカチュウVMAX", CardTag::VMax),
            ("ピカチュウVSTAR", CardTag::VStar),
            ("ピカチュウV-UNION", CardTag::VUnion),
            ("ピカチュウGX", CardTag::Gx),
            ("ピカチュウEX", CardTag::OldEx),
            ("かがやくピカチュウ", CardTag::Radiant),
            ("アローラ ライチュウ", CardTag::Alolan),
        ] {
            assert_eq!(missing_from_name(name, none), Some(tag), "{name}");
        }
        assert_eq!(missing_from_name("ピカチュウ", none), None);
        let v = CardTags::new([CardTag::V, CardTag::RuleBox]).unwrap();
        assert_eq!(missing_from_name("ピカチュウV", v), None);
    }

    /// コードの取り違えは、ほかのテストでは分からないので、対応をもう 1 度書いて比べる。
    #[test]
    fn each_code_means_its_own_group() {
        let expected = "ichigeki single_strike, rengeki rapid_strike, fusion fusion_strike, \
            ancient ancient, future future, prism prism_star, terastal terastal, ex ex, \
            mega_ex mega_ex, v v, vmax v_max, vstar v_star, vunion v_union, radiant radiant, gx gx, \
            ub ultra_beast, alola alolan, ex_old old_ex, m_evo mega_evolution, break break, \
            restored restored, dual dual_type, trait ancient_trait, plasma_p team_plasma, \
            plasma_t team_plasma, plasma_e team_plasma, flare flare_gear, great great, \
            legend legend, sp sp, lv_x lv_x";
        let written = SEARCH_GROUPS.map(|(code, tag)| {
            let tag = serde_json::to_value(tag).unwrap();
            format!("{code} {}", tag.as_str().unwrap())
        });
        assert_eq!(written.join(", "), expected);
    }

    /// 知らない区分は、使われずに消えないようにエラーにする。検索の失敗で一覧が欠けたときも同じ。
    #[test]
    fn unknown_missing_and_empty_codes_are_errors() {
        let all = || -> BTreeMap<String, Vec<u32>> {
            (SEARCH_GROUPS
                .iter()
                .map(|(code, _)| ((*code).to_owned(), vec![1])))
            .collect()
        };
        assert!(SearchGroups::new(&all()).is_ok());
        let mut grp = all();
        grp.insert("new_group".to_owned(), vec![1]);
        assert_eq!(
            SearchGroups::new(&grp).unwrap_err(),
            InputError::UnknownGroup("new_group".to_owned())
        );
        for (code, _) in SEARCH_GROUPS {
            let mut grp = all();
            grp.insert(code.to_owned(), Vec::new());
            assert_eq!(
                SearchGroups::new(&grp).unwrap_err(),
                InputError::MissingGroup(code)
            );
            grp.remove(code);
            assert_eq!(
                SearchGroups::new(&grp).unwrap_err(),
                InputError::MissingGroup(code)
            );
        }
    }
}
