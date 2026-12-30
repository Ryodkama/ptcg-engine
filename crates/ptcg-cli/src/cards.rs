//! カードの登録の進み具合と、1 枚の定義を見るコマンド（docs/design-cards.md 7 章、11.3）。

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Subcommand, ValueEnum};
use ptcg_cards::{
    CardData, CardDb, Coverage, Damage, DamageMark, EffectSlot, EffectSource, EnergyType, Pokemon,
    Regulation, Stage, TextKind, Trainer, TrainerKind, WeaknessModifier,
};
use ptcg_engine::{AbilityIndex, CardCatalog, CardId};

use crate::deck::DeckFile;

/// `cards` の下のコマンド。
#[derive(Subcommand)]
pub(crate) enum CardsCommand {
    /// 未対応の効果文を、それだけで使えるようになるカードの多い順に並べる。
    ///
    /// 範囲を絞る指定は、すべてに当てはまるカードだけを数える。
    Coverage(CoverageArgs),
    /// 1 枚の基本データと、効果文ごとに当てた登録、効果の木を表示する。
    Explain(ExplainArgs),
}

#[derive(clap::Args)]
pub(crate) struct CoverageArgs {
    /// carddata が書いた基本データ。
    #[arg(long, default_value = "data/cards.json")]
    cards: PathBuf,
    /// エキスパンションの記号（`SV1S,M1L` など）。大文字と小文字は区別しない。末尾の `*` は前方一致（`SV*`）。
    #[arg(long, value_delimiter = ',')]
    pool: Vec<String>,
    /// 使えるレギュレーション。
    #[arg(long, value_enum)]
    regulation: Option<RegulationArg>,
    /// デッキのファイル。1 行に `<枚数> <カード ID>`。`#` から行の終わりまでは読み飛ばす。
    #[arg(long)]
    deck: Option<PathBuf>,
    /// 未対応の効果文を表示する件数。0 ならすべて。
    #[arg(long, default_value_t = 30)]
    limit: usize,
}

#[derive(clap::Args)]
pub(crate) struct ExplainArgs {
    /// carddata が書いた基本データ。
    #[arg(long, default_value = "data/cards.json")]
    cards: PathBuf,
    /// カード ID か名前。名前なら、その名前の定義（`DefId`）ごとに 1 枚ずつ表示する。
    card: String,
}

#[derive(Clone, Copy, ValueEnum)]
enum RegulationArg {
    Standard,
    Extra,
    HallOfFame,
}

impl From<RegulationArg> for Regulation {
    fn from(arg: RegulationArg) -> Self {
        match arg {
            RegulationArg::Standard => Regulation::Standard,
            RegulationArg::Extra => Regulation::Extra,
            RegulationArg::HallOfFame => Regulation::HallOfFame,
        }
    }
}

pub(crate) fn run(command: &CardsCommand) -> Result<()> {
    match write(command) {
        // `| head` などで読む側が先に閉じても、失敗にしない
        Err(e)
            if e.downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe) =>
        {
            Ok(())
        }
        result => result,
    }
}

fn write(command: &CardsCommand) -> Result<()> {
    let mut out = io::stdout().lock();
    match command {
        CardsCommand::Coverage(args) => {
            let db = load(&args.cards)?;
            let scope = Scope::new(&db, args)?;
            let coverage = db.coverage(|card| scope.includes(card));
            write_coverage(&mut out, &coverage, &scope.describe(), args.limit)?;
        }
        CardsCommand::Explain(args) => {
            let db = load(&args.cards)?;
            for id in explained_cards(&db, &args.card)? {
                explain(&mut out, &db, id)?;
            }
        }
    }
    Ok(())
}

/// carddata が書いた基本データを読む。
pub(crate) fn load(path: &Path) -> Result<CardDb> {
    let json =
        std::fs::read_to_string(path).with_context(|| format!("{} を読めない", path.display()))?;
    CardDb::from_json(&json).with_context(|| format!("{} を読めない", path.display()))
}

/// `coverage` で数えるカードの範囲。
struct Scope {
    pool: Vec<PoolPattern>,
    regulation: Option<Regulation>,
    deck: Option<BTreeSet<CardId>>,
    /// 表示用の指定。
    labels: Vec<String>,
}

impl Scope {
    fn new(db: &CardDb, args: &CoverageArgs) -> Result<Self> {
        let mut labels = Vec::new();
        let pool: Vec<PoolPattern> = args.pool.iter().map(|p| PoolPattern::new(p)).collect();
        for pattern in &pool {
            if !db.cards().iter().any(|c| pattern.matches(c.expansion())) {
                bail!("--pool の {} に当てはまるエキスパンションが無い", pattern.0);
            }
        }
        if !args.pool.is_empty() {
            labels.push(format!("エキスパンション {}", args.pool.join(",")));
        }
        let regulation = args.regulation.map(Regulation::from);
        if let Some(r) = regulation {
            labels.push(format!("レギュレーション {}", regulation_name(r)));
        }
        let deck = match &args.deck {
            Some(path) => {
                let ids: BTreeSet<CardId> = DeckFile::read(path)?.cards.into_iter().collect();
                let unknown: Vec<String> = ids
                    .iter()
                    .filter(|id| db.get(**id).is_none())
                    .map(|id| id.0.to_string())
                    .collect();
                if !unknown.is_empty() {
                    bail!(
                        "デッキのカード ID {} が基本データに無い",
                        unknown.join(", ")
                    );
                }
                labels.push(format!("デッキ {}", path.display()));
                Some(ids)
            }
            None => None,
        };
        Ok(Self {
            pool,
            regulation,
            deck,
            labels,
        })
    }

    fn includes(&self, card: &CardData) -> bool {
        (self.pool.is_empty() || self.pool.iter().any(|p| p.matches(card.expansion())))
            && self
                .regulation
                .is_none_or(|r| card.regulations().contains(&r))
            && self.deck.as_ref().is_none_or(|d| d.contains(&card.id()))
    }

    fn describe(&self) -> String {
        if self.labels.is_empty() {
            "すべてのカード".to_owned()
        } else {
            self.labels.join("、")
        }
    }
}

/// `--pool` の 1 つ。大文字にそろえて持つ。
struct PoolPattern(String);

impl PoolPattern {
    fn new(pattern: &str) -> Self {
        Self(pattern.trim().to_ascii_uppercase())
    }

    fn matches(&self, expansion: &str) -> bool {
        let expansion = expansion.to_ascii_uppercase();
        match self.0.strip_suffix('*') {
            Some(prefix) => expansion.starts_with(prefix),
            None => expansion == self.0,
        }
    }
}

fn write_coverage(
    out: &mut impl Write,
    coverage: &Coverage,
    scope: &str,
    limit: usize,
) -> io::Result<()> {
    writeln!(out, "範囲：{scope}")?;
    let (mut implemented, mut total) = (0, 0);
    let mut kinds = Vec::new();
    for (kind, count) in &coverage.texts {
        implemented += count.implemented;
        total += count.total;
        kinds.push(format!(
            "{kind} {} / {}",
            grouped(count.implemented),
            grouped(count.total)
        ));
    }
    writeln!(
        out,
        "効果文：登録あり {} / {}（{}）",
        grouped(implemented),
        grouped(total),
        kinds.join("、")
    )?;
    writeln!(
        out,
        "使えるカード：{} / {}",
        grouped(coverage.supported_cards),
        grouped(coverage.cards)
    )?;
    let counts: Vec<String> = coverage
        .replacements
        .iter()
        .map(|(form, texts)| format!("{form} {}", texts.len()))
        .collect();
    writeln!(out, "置き換えの形の文：{}", counts.join("、"))?;
    for (form, texts) in &coverage.replacements {
        for text in texts {
            writeln!(out, "  {form} {}", one_line(text))?;
        }
    }
    writeln!(out)?;
    let shown = if limit == 0 {
        coverage.missing.len()
    } else {
        limit.min(coverage.missing.len())
    };
    writeln!(
        out,
        "未対応の効果文 {} 件（それだけで使えるようになるカードの多い順、{shown} 件を表示）",
        grouped(coverage.missing.len())
    )?;
    if shown == 0 {
        return Ok(());
    }
    writeln!(out, "  使える  含む  種類        効果文")?;
    for missing in coverage.missing.iter().take(shown) {
        let text = if missing.text.is_empty() && missing.kind == TextKind::Attack {
            "（効果文の無い「×」のワザ）".to_owned()
        } else {
            one_line(&missing.text)
        };
        writeln!(
            out,
            "  {:>6}  {:>4}  {}  {text}",
            grouped(missing.unlocks),
            grouped(missing.cards),
            pad_kind(missing.kind)
        )?;
    }
    Ok(())
}

/// 種類の名前を、表の列がそろうように全角の幅で埋める。
fn pad_kind(kind: TextKind) -> &'static str {
    match kind {
        TextKind::Attack => "ワザ        ",
        TextKind::Ability => "特性        ",
        TextKind::Trainer => "トレーナーズ",
        TextKind::SpecialEnergy => "特殊エネ    ",
    }
}

/// 3 桁ごとにコンマで区切る。
fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 改行を空白にして 1 行にする。
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `card` が指すカード。ID ならその 1 枚、名前なら定義ごとに最初の 1 枚。
fn explained_cards(db: &CardDb, card: &str) -> Result<Vec<CardId>> {
    if let Ok(id) = card.trim().parse::<u32>() {
        let id = CardId(id);
        if db.get(id).is_none() {
            bail!("カード ID {} が基本データに無い", id.0);
        }
        return Ok(vec![id]);
    }
    let mut seen = BTreeSet::new();
    let ids: Vec<CardId> = db
        .cards()
        .iter()
        .filter(|c| c.name() == card.trim())
        .filter(|c| seen.insert(db.def_id(c.id())))
        .map(CardData::id)
        .collect();
    if ids.is_empty() {
        bail!("名前が {card} のカードが基本データに無い");
    }
    Ok(ids)
}

fn explain(out: &mut impl Write, db: &CardDb, id: CardId) -> Result<()> {
    let Some(card) = db.get(id) else {
        bail!("カード ID {} が基本データに無い", id.0);
    };
    let regulations: Vec<&str> = card
        .regulations()
        .iter()
        .map(|r| regulation_name(*r))
        .collect();
    writeln!(
        out,
        "{} {}（ID {}、{}、レギュレーション {}）",
        kind_name(card),
        card.name(),
        id.0,
        card.expansion(),
        if regulations.is_empty() {
            "なし".to_owned()
        } else {
            regulations.join("・")
        }
    )?;
    let same_def: Vec<String> = db
        .cards()
        .iter()
        .filter(|c| c.id() != id && db.def_id(c.id()) == db.def_id(id))
        .map(|c| c.id().0.to_string())
        .collect();
    writeln!(
        out,
        "  名前の ID {}、定義の ID {}、同じ定義のほかのカード {}",
        db.name_id(id)
            .map_or_else(|| "-".to_owned(), |n| n.0.to_string()),
        db.def_id(id)
            .map_or_else(|| "-".to_owned(), |d| d.0.to_string()),
        if same_def.is_empty() {
            "なし".to_owned()
        } else {
            same_def.join(", ")
        }
    )?;
    match card {
        CardData::Pokemon(p) => write_pokemon(out, p)?,
        CardData::BasicEnergy(e) => writeln!(out, "  {}を出す", type_name(e.energy_type))?,
        CardData::Trainer(t) => write_trainer_kind(out, t)?,
        CardData::SpecialEnergy(_) => writeln!(out, "  特殊エネルギー")?,
    }
    // カードの表記と同じく、特性をワザより先に
    let mut sources: Vec<_> = db.effect_sources(id).unwrap_or_default().iter().collect();
    sources.sort_by_key(|(slot, _)| match slot {
        EffectSlot::AncientTrait => 0,
        EffectSlot::Ability(_) => 1,
        EffectSlot::Attack(_) | EffectSlot::Trainer | EffectSlot::SpecialEnergy => 2,
    });
    for (slot, source) in sources {
        write_effect(out, db, card, *slot, source)?;
    }
    let supported = if db.is_supported(id) {
        "使える"
    } else {
        "未対応の効果があり、デッキに入れられない"
    };
    writeln!(out, "  {supported}")?;
    writeln!(out)?;
    Ok(())
}

fn write_pokemon(out: &mut impl Write, p: &Pokemon) -> io::Result<()> {
    let weakness = p.weakness.map_or_else(
        || "なし".to_owned(),
        |w| match w.modifier {
            WeaknessModifier::Times(n) => format!("{}×{n}", type_name(w.energy_type)),
            WeaknessModifier::Plus(n) => format!("{}＋{n}", type_name(w.energy_type)),
        },
    );
    let resistance = p.resistance.map_or_else(
        || "なし".to_owned(),
        |r| format!("{}－{}", type_name(r.energy_type), r.minus),
    );
    let evolves_from = p
        .evolves_from
        .as_ref()
        .map_or_else(String::new, |name| format!("、{name}から進化"));
    let mut types = type_name(p.pokemon_type).to_owned();
    if let Some(second) = p.second_type {
        types.push('と');
        types.push_str(type_name(second));
    }
    writeln!(
        out,
        "  {}{evolves_from}、{}タイプ、HP {}、弱点 {weakness}、抵抗力 {resistance}、にげる {}、とられるサイド {}",
        stage_name(p.stage),
        types,
        p.hp.0,
        p.retreat.0,
        p.prizes.0
    )
}

fn write_trainer_kind(out: &mut impl Write, t: &Trainer) -> io::Result<()> {
    let kind = match t.trainer_kind {
        TrainerKind::Item => "グッズ",
        TrainerKind::Supporter => "サポート",
        TrainerKind::Stadium => "スタジアム",
        TrainerKind::Tool => "ポケモンのどうぐ",
    };
    match &t.fossil {
        Some(fossil) => writeln!(
            out,
            "  {kind}、{}タイプ、HP {} のたねポケモンとして場に出せる",
            type_name(fossil.pokemon_type),
            fossil.hp.0
        ),
        None => writeln!(out, "  {kind}"),
    }
}

/// 効果文 1 つの、見出し、効果文、当てた登録、効果の木。
fn write_effect(
    out: &mut impl Write,
    db: &CardDb,
    card: &CardData,
    slot: EffectSlot,
    source: &EffectSource,
) -> Result<()> {
    let id = card.id();
    let (heading, tree) = match (card, slot) {
        (_, EffectSlot::Attack(i)) => {
            let attack = card.attacks().get(usize::from(i.0)).context("ワザが無い")?;
            let mut cost: String = attack.cost.iter().map(|t| type_symbol(*t)).collect();
            if attack.extra_cost {
                cost.push('＋');
            }
            let damage = attack.damage.map_or_else(String::new, damage_text);
            (
                format!("ワザ {}【{cost}】{damage}", attack.name),
                db.attack_def(id, i).map(|def| format!("{def:#?}")),
            )
        }
        (_, EffectSlot::Ability(i)) => {
            let ability = card
                .abilities()
                .get(usize::from(i.0))
                .context("特性が無い")?;
            (
                format!("特性 {}", ability.name),
                ability_tree(db, id, i, source),
            )
        }
        (CardData::Pokemon(p), EffectSlot::AncientTrait) => {
            let printed = p.ancient_trait.as_ref().context("古代能力が無い")?;
            (
                format!("古代能力 {}", printed.name),
                has_tree(source).then(|| format!("{:#?}", db.ancient_trait(id))),
            )
        }
        (CardData::Trainer(_), EffectSlot::Trainer) => {
            let tree = match db.trainer_effect(id) {
                Some(usage) => Some(format!("{usage:#?}")),
                None => Some(format!("{:#?}", db.trainer_passives(id))),
            };
            ("効果".to_owned(), tree.filter(|_| has_tree(source)))
        }
        (CardData::SpecialEnergy(_), EffectSlot::SpecialEnergy) => (
            "効果".to_owned(),
            db.special_energy(id)
                .filter(|_| has_tree(source))
                .map(|def| format!("{def:#?}")),
        ),
        (CardData::Pokemon(_), EffectSlot::Trainer | EffectSlot::SpecialEnergy)
        | (
            CardData::BasicEnergy(_),
            EffectSlot::Trainer | EffectSlot::SpecialEnergy | EffectSlot::AncientTrait,
        )
        | (CardData::Trainer(_), EffectSlot::SpecialEnergy | EffectSlot::AncientTrait)
        | (CardData::SpecialEnergy(_), EffectSlot::Trainer | EffectSlot::AncientTrait) => {
            bail!("カード ID {} に {slot} が無い", id.0)
        }
    };
    writeln!(out, "  {heading}")?;
    let text = card.effect_text(slot).unwrap_or_default();
    if !text.trim().is_empty() {
        writeln!(out, "    効果文：{}", one_line(text))?;
    }
    writeln!(out, "    登録：{}", source_text(source))?;
    if let Some(tree) = tree {
        writeln!(out, "    定義：")?;
        let mut indented = String::new();
        for line in tree.lines() {
            let _ = writeln!(indented, "      {line}");
        }
        write!(out, "{indented}")?;
    }
    Ok(())
}

/// 特性の定義。未対応の特性は名前だけの空の定義なので表示しない。
fn ability_tree(
    db: &CardDb,
    id: CardId,
    index: AbilityIndex,
    source: &EffectSource,
) -> Option<String> {
    let ability = db.abilities(id).get(usize::from(index.0))?;
    has_tree(source).then(|| format!("{ability:#?}"))
}

fn has_tree(source: &EffectSource) -> bool {
    match source {
        EffectSource::Generated { .. } => true,
        EffectSource::NoText | EffectSource::Missing => false,
    }
}

fn source_text(source: &EffectSource) -> String {
    match source {
        EffectSource::NoText => "効果文なし（ダメージの表記どおり）".to_owned(),
        EffectSource::Generated { key, values } if values.is_empty() => {
            format!("自動の組み立て {key}")
        }
        EffectSource::Generated { key, values } => {
            format!("自動の組み立て {key}（値 {}）", values.join(", "))
        }
        EffectSource::Missing => "未対応".to_owned(),
    }
}

fn kind_name(card: &CardData) -> &'static str {
    match card {
        CardData::Pokemon(_) => "ポケモン",
        CardData::BasicEnergy(_) => "基本エネルギー",
        CardData::Trainer(_) => "トレーナーズ",
        CardData::SpecialEnergy(_) => "特殊エネルギー",
    }
}

fn regulation_name(regulation: Regulation) -> &'static str {
    match regulation {
        Regulation::Standard => "スタンダード",
        Regulation::Extra => "エクストラ",
        Regulation::HallOfFame => "殿堂",
    }
}

fn stage_name(stage: Stage) -> &'static str {
    match stage {
        Stage::Basic => "たね",
        Stage::Stage1 => "1 進化",
        Stage::Stage2 => "2 進化",
        Stage::Mega => "M進化",
        Stage::Break => "BREAK進化",
        Stage::VMax => "VMAX",
        Stage::VStar => "VSTAR",
        Stage::Restored => "復元",
        Stage::VUnion => "V-UNION",
    }
}

fn type_name(t: EnergyType) -> &'static str {
    match t {
        EnergyType::Grass => "草",
        EnergyType::Fire => "炎",
        EnergyType::Water => "水",
        EnergyType::Lightning => "雷",
        EnergyType::Psychic => "超",
        EnergyType::Fighting => "闘",
        EnergyType::Darkness => "悪",
        EnergyType::Metal => "鋼",
        EnergyType::Dragon => "ドラゴン",
        EnergyType::Fairy => "フェアリー",
        EnergyType::Colorless => "無色",
    }
}

/// コストの 1 文字の表記。
fn type_symbol(t: EnergyType) -> &'static str {
    match t {
        EnergyType::Dragon => "竜",
        EnergyType::Fairy => "妖",
        EnergyType::Colorless => "無",
        EnergyType::Grass
        | EnergyType::Fire
        | EnergyType::Water
        | EnergyType::Lightning
        | EnergyType::Psychic
        | EnergyType::Fighting
        | EnergyType::Darkness
        | EnergyType::Metal => type_name(t),
    }
}

fn damage_text(damage: Damage) -> String {
    let mark = match damage.mark {
        None => "",
        Some(DamageMark::Plus) => "＋",
        Some(DamageMark::Times) => "×",
        Some(DamageMark::Minus) => "－",
    };
    format!(" {}{mark}", damage.base)
}

#[cfg(test)]
mod tests {
    use ptcg_cards::TextCount;

    use super::*;

    #[test]
    fn pool_matches_exactly_or_by_prefix_ignoring_case() {
        assert!(PoolPattern::new("sv1s").matches("SV1S"));
        assert!(!PoolPattern::new("SV1").matches("SV1S"));
        assert!(PoolPattern::new("sv*").matches("SV10"));
        assert!(!PoolPattern::new("SV*").matches("M1L"));
    }

    #[test]
    fn numbers_are_grouped_by_thousands() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1000), "1,000");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }

    #[test]
    fn coverage_and_explain_show_the_registrations() {
        let coverage = Coverage {
            cards: 3,
            supported_cards: 2,
            texts: vec![(
                TextKind::Attack,
                TextCount {
                    total: 1200,
                    implemented: 1100,
                },
            )],
            missing: Vec::new(),
            replacements: Vec::new(),
        };
        let mut out = Vec::new();
        write_coverage(&mut out, &coverage, "すべてのカード", 0).unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains("登録あり 1,100 / 1,200"), "{out}");

        let generated = |values: &[&str]| {
            source_text(&EffectSource::Generated {
                key: "鍵",
                values: values.iter().map(|&v| v.to_owned()).collect(),
            })
        };
        assert_eq!(generated(&[]), "自動の組み立て 鍵");
        assert_eq!(generated(&["ジャブ"]), "自動の組み立て 鍵（値 ジャブ）");
    }

    #[test]
    fn explain_finds_cards_by_id_or_by_name_per_definition() {
        let db = crate::sample::card_db().unwrap();
        let first = db.cards().first().unwrap();
        assert_eq!(
            explained_cards(&db, &first.id().0.to_string()).unwrap(),
            [first.id()]
        );
        let by_name = explained_cards(&db, first.name()).unwrap();
        assert!(by_name.contains(&first.id()));
        assert!(explained_cards(&db, "無い名前").is_err());
        assert!(explained_cards(&db, "4294967295").is_err());
        let mut out = Vec::new();
        explain(&mut out, &db, first.id()).unwrap();
        assert!(String::from_utf8(out).unwrap().contains(first.name()));
    }
}
