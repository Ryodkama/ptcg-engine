//! 見えるものだけの情報の保存と読み込み。
//!
//! 対戦を進めるプログラムと AI のプログラムが別でも探索を始められるように、[`InformationSet`] だけを
//! 渡せるようにする。保存するのは [`GameState::information_set`] が残したもので、ここでは何も隠さない。
//! 見えないカードの一覧など、残した状態から求まるものは保存せず、読み込むときに求め直す。

use std::fmt;
use std::sync::Arc;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{InformationSet, UNKNOWN};
use crate::card::CardInstance;
use crate::catalog::CardCatalog;
use crate::ids::{CardIdx, PlayerId};
use crate::state::{GameState, InvariantViolation, UncheckedGameState};

/// 保存の形の版。形を変えたら上げる。
const FORMAT: u32 = 1;

/// 効果の木など、中身の形は版ごとに変わりうるので、同じ版でだけ読む。
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Serialize)]
#[serde(rename = "InformationSet")]
struct Saved<'a> {
    format: u32,
    version: &'a str,
    me: PlayerId,
    state: &'a GameState,
}

#[derive(Deserialize)]
#[serde(rename = "InformationSet")]
struct Unchecked {
    format: u32,
    version: String,
    me: PlayerId,
    state: UncheckedGameState,
}

/// 見えないカードを [`UNKNOWN`] にした状態が、対戦の途中の様子として正しくない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BrokenBase {
    /// どちらのカードにも、たねポケモンが見当たらない。
    NoBasicPokemon,
    /// 不変条件の違反。
    Violations(Vec<InvariantViolation>),
    /// 効果か記録が多すぎる。
    TooLarge(super::Excess),
    /// 処理の途中に、見えないカードが関わっている。
    Hidden(super::DeterminizeError),
}

impl fmt::Display for BrokenBase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BrokenBase::NoBasicPokemon => f.write_str("たねポケモンが 1 枚も無い"),
            BrokenBase::Violations(violations) => {
                write!(f, "状態の不変条件の違反：{violations:?}")
            }
            BrokenBase::TooLarge(excess) => excess.fmt(f),
            BrokenBase::Hidden(error) => error.fmt(f),
        }
    }
}

/// 見えない情報は含まない。[`InformationSet::restore`] で読む。
impl Serialize for InformationSet {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // フィールドを足したときに、保存するかを決め忘れないよう、すべて書き出す。
        let Self {
            me,
            base,
            hidden: _,
            seen: _,
            hand_rule: _,
        } = self;
        Saved {
            format: FORMAT,
            version: VERSION,
            me: *me,
            state: base,
        }
        .serialize(serializer)
    }
}

impl InformationSet {
    /// 保存したものを、カードの定義 `catalog` と合わせて読む。読んだものからは、同じ乱数で、保存する前と
    /// 同じ状態ができる。
    ///
    /// 定義は保存しないので、保存したときと同じ定義を渡す。
    ///
    /// # Errors
    ///
    /// 形か engine の版が違うときと、対戦の途中の様子として正しくないとき。
    pub fn restore<'de, D: Deserializer<'de>>(
        deserializer: D,
        catalog: Arc<dyn CardCatalog>,
    ) -> Result<Self, D::Error> {
        let Unchecked {
            format,
            version,
            me,
            state,
        } = Unchecked::deserialize(deserializer)?;
        if format != FORMAT || version != VERSION {
            return Err(D::Error::custom(format!(
                "版 {version}（形 {format}）で保存したものは読めない"
            )));
        }
        Self::from_base(state.into_state_unchecked(catalog), me).map_err(D::Error::custom)
    }

    /// 相手の、何のカードか分からないカードを [`UNKNOWN`] にした状態から作る。
    pub(super) fn from_base(mut base: GameState, me: PlayerId) -> Result<Self, BrokenBase> {
        super::limits::check(&base).map_err(BrokenBase::TooLarge)?;
        let opponent = me.opponent();
        let catalog = base.catalog();
        // 見えないカードは何でもよいが、裏向きのポケモンにもなるので、たねポケモンで確かめる。
        let stand_in = base.cards().iter().map(CardInstance::id);
        let stand_in = stand_in
            .into_iter()
            .find(|&id| catalog.is_basic_pokemon(id))
            .ok_or(BrokenBase::NoBasicPokemon)?;
        let mut identified = Vec::new();
        let (cards, _) = base.cards_and_zones_mut();
        for (idx, card) in (0..=u16::MAX).map(CardIdx).zip(cards) {
            if card.owner() != opponent {
                continue;
            }
            if card.id() == UNKNOWN && !card.is_known_by(me) {
                card.assume(stand_in);
            } else {
                identified.push(idx);
            }
        }
        base.check_invariants().map_err(BrokenBase::Violations)?;
        base.check_hidden_frames(me).map_err(BrokenBase::Hidden)?;
        Ok(base.hide_from(me, &identified))
    }
}

#[cfg(test)]
pub(in crate::determinize) mod tests;
