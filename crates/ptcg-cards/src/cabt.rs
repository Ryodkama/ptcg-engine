//! 互換モード（docs/design.md 7 章「C++ 版との互換モード」）で、使う前に確かめる条件が違うカードの表。
//!
//! 互換モードの共通の判定（何も変わらないと分かっているか）では C++ 版と合わないカードだけを、カード ID、効果の位置、
//! 確かめる条件の種類で書く。公式ルールでは使わない。

use std::collections::BTreeMap;
use std::sync::LazyLock;

use ptcg_engine::{
    AbilityIndex, AttackIndex, CardFilter, CardId, CardSource, CardTag, CardZone, Cmp, Cond,
    EffectSlot, EnergyType, Expr, PlayerSpec, PokemonFilter, PokemonGroup, Stage, Target,
};

/// 使う前に確かめる条件の種類。コストと、使える時期や回数は、どれでも確かめる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Check {
    /// 何も確かめない。
    Nothing,
    /// 自分の山札がある。
    Deck,
    /// 自分の山札があり、自分のベンチに空きがある。
    DeckAndBenchRoom,
    /// 自分の山札があり、この番に出したのではない自分のたねポケモンがいる（最初の番をのぞく）。
    DeckAndBasicInTime,
    /// 自分のベンチポケモンがいる。
    Bench,
    /// このポケモンがバトル場にいる。
    Active,
    /// 自分の手札が 5 枚以下。
    HandUpToFive,
    /// 自分の手札に基本炎エネルギーがある。
    FireInHand,
    /// 自分のトラッシュに基本エネルギーがある。
    EnergyInDiscard,
    /// 自分のトラッシュにトレーナーズがある。
    TrainerInDiscard,
    /// 自分の場に「古代」のポケモンがいる。
    Ancient,
    /// 相手のベンチポケモンが 4 匹以上いる。
    FourOnOpponentsBench,
    /// 相手の場のポケモンにエネルギーがついている。
    OpponentsEnergy,
}

const FIRST_ATTACK: EffectSlot = EffectSlot::Attack(AttackIndex(0));
const SECOND_ATTACK: EffectSlot = EffectSlot::Attack(AttackIndex(1));
const ABILITY: EffectSlot = EffectSlot::Ability(AbilityIndex(0));
const TRAINER: EffectSlot = EffectSlot::Trainer;

/// 1 行が 1 種類の効果で、同じ名前と効果文のカードの ID を並べる。
const TABLE: &[(Check, EffectSlot, &[u32])] = &[
    // せんじがえし
    (
        Check::Nothing,
        FIRST_ATTACK,
        &[45585, 45674, 45684, 46680, 48795],
    ),
    // カラフルキャッチ
    (Check::Nothing, FIRST_ATTACK, &[45925, 46229]),
    // そうじゅくしんか
    (Check::Nothing, FIRST_ATTACK, &[46230, 46311, 48725]),
    // バライトジェイル
    (Check::Nothing, SECOND_ATTACK, &[46397, 46646]),
    // プリズムチャージ
    (
        Check::Nothing,
        FIRST_ATTACK,
        &[46433, 48666, 49345, 49835, 49953],
    ),
    // ビクトリーシンボル
    (Check::Nothing, SECOND_ATTACK, &[47048]),
    // サンダーブリッツ
    (Check::Nothing, SECOND_ATTACK, &[47335, 48577, 49763, 49881]),
    // ハンドパワー
    (Check::Nothing, FIRST_ATTACK, &[47834, 48457]),
    // かさねゆき
    (Check::Nothing, FIRST_ATTACK, &[48561, 49750, 49868]),
    // ひどうなひとさし
    (Check::Nothing, FIRST_ATTACK, &[45761, 49178]),
    // フラワーシャワー
    (Check::Deck, FIRST_ATTACK, &[45981]),
    // かくらんレーダー
    (Check::Deck, FIRST_ATTACK, &[47436]),
    // はなをとどける
    (Check::Deck, FIRST_ATTACK, &[49636]),
    // おさそいキッス
    (Check::DeckAndBenchRoom, FIRST_ATTACK, &[45719]),
    // あふれるねがい
    (
        Check::Bench,
        FIRST_ATTACK,
        &[47838, 48464, 48473, 48478, 48593, 49986],
    ),
    // でんじソナー
    (Check::TrainerInDiscard, FIRST_ATTACK, &[46395]),
    // おいだしトルネード
    (Check::FourOnOpponentsBench, FIRST_ATTACK, &[45222, 45544]),
    // ちょっとずらす
    (Check::OpponentsEnergy, FIRST_ATTACK, &[47579, 47950, 48126]),
    // よりどりねんえき
    (Check::Nothing, ABILITY, &[45943]),
    // いきなりけずる
    (
        Check::Nothing,
        ABILITY,
        &[46343, 46642, 46653, 48768, 49472],
    ),
    // おさそいウインク
    (Check::Nothing, ABILITY, &[47050, 47225, 49055]),
    // でたとこハンマー
    (Check::Nothing, ABILITY, &[47782, 49245]),
    // ラスターアシスト
    (Check::Nothing, ABILITY, &[47846]),
    // パニックプリズン
    (Check::Nothing, ABILITY, &[48381]),
    // やけつくじょうき
    (Check::Active, ABILITY, &[47025, 47233, 47244, 48845, 49495]),
    // こんじきのほのお
    (
        Check::FireInHand,
        ABILITY,
        &[47315, 47378, 47387, 47391, 48543, 49613],
    ),
    // アップテンポ
    (Check::HandUpToFive, ABILITY, &[46244, 48929, 49508]),
    // エネルギー転送PRO
    (Check::Nothing, TRAINER, &[46281]),
    // エネルギーコイン
    (Check::Nothing, TRAINER, &[47615, 48159, 49353]),
    // 覚醒のドラム
    (Check::Ancient, TRAINER, &[45208, 49358]),
    // Nのポイントアップ
    (
        Check::EnergyInDiscard,
        TRAINER,
        &[47097, 48668, 49351, 49974],
    ),
    // ネリネ
    (Check::Deck, TRAINER, &[46834, 46980, 47115, 47153]),
    // 偉大な大樹
    (Check::DeckAndBasicInTime, TRAINER, &[46040]),
];

static CONDITIONS: LazyLock<BTreeMap<(CardId, EffectSlot), Cond>> = LazyLock::new(|| {
    let row = |&(check, slot, ids): &(Check, EffectSlot, &'static [u32])| {
        ids.iter().map(move |&id| ((CardId(id), slot), cond(check)))
    };
    TABLE.iter().flat_map(row).collect()
});

/// `id` のカードの `slot` の効果が表にあれば、互換モードで使える条件。
pub(crate) fn condition(id: CardId, slot: EffectSlot) -> Option<&'static Cond> {
    CONDITIONS.get(&(id, slot))
}

fn cond(check: Check) -> Cond {
    let you = PlayerSpec::You;
    let cards = |zone| Expr::CardsIn { player: you, zone };
    // 自分の領域に `filter` のカードがある。
    let has = |zone, filter| {
        let from = CardSource::Zone { player: you, zone };
        at_least(Expr::CardsMatching { from, filter }, 1)
    };
    let deck = || at_least(cards(CardZone::Deck), 1);
    let on_bench = |player| Expr::PokemonCount(Target::Bench(player));
    match check {
        Check::Nothing => Cond::And(Vec::new()),
        Check::Deck => deck(),
        Check::DeckAndBenchRoom => Cond::And(vec![deck(), at_least(Expr::BenchRoom(you), 1)]),
        Check::DeckAndBasicInTime => Cond::And(vec![
            deck(),
            Cond::has_pokemon(
                PokemonGroup::Field(you),
                PokemonFilter::EvolvableOfStage(Stage::Basic),
            ),
        ]),
        Check::Bench => at_least(on_bench(you), 1),
        Check::Active => Cond::IsActive(Target::This),
        Check::HandUpToFive => Cond::Compare(cards(CardZone::Hand), Cmp::Le, Expr::Const(5)),
        Check::FireInHand => has(CardZone::Hand, CardFilter::BasicEnergyOf(EnergyType::Fire)),
        Check::EnergyInDiscard => has(CardZone::Discard, CardFilter::BasicEnergy),
        Check::TrainerInDiscard => has(CardZone::Discard, CardFilter::AnyTrainer),
        Check::Ancient => Cond::has_pokemon(
            PokemonGroup::Field(you),
            PokemonFilter::WithTag(CardTag::Ancient),
        ),
        Check::FourOnOpponentsBench => at_least(on_bench(PlayerSpec::Opponent), 4),
        Check::OpponentsEnergy => at_least(Expr::Energies(Target::Field(PlayerSpec::Opponent)), 1),
    }
}

fn at_least(count: Expr, least: u16) -> Cond {
    Cond::Compare(count, Cmp::Ge, Expr::Const(least))
}

#[cfg(test)]
mod tests;
