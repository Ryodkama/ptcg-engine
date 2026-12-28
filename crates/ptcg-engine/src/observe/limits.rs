//! 場のカードのために手札から出せないものの見え方。

use serde::Serialize;

use crate::applied::EffectPeriod;
use crate::catalog::{Passive, Recipients, Whose};
use crate::derived::{HandLimit, LimitReceiver, Source};
use crate::state::GameState;

use super::{CardView, EffectSource};

/// 場のカードのために手札から出せない効果 1 つ。[`PlayerEffectView`](super::PlayerEffectView) と同じ項目を持ち、
/// 同じ読み方ができる。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HandLimitView {
    effect: Passive,
    period: EffectPeriod,
    source: EffectSource,
    card: CardView,
}

impl HandLimitView {
    /// 受けるものと効果。「自分」は手札の持ち主。働く条件は確かめてあるので、いつも働くものとして出す。
    #[must_use]
    pub fn effect(&self) -> &Passive {
        &self.effect
    }

    /// 働く期間。出どころが場にあるかぎり。
    #[must_use]
    pub fn period(&self) -> EffectPeriod {
        self.period
    }

    /// 効果が書かれているカードの種類。スタジアムと化石は [`EffectSource::Trainer`]。
    #[must_use]
    pub fn source(&self) -> EffectSource {
        self.source
    }

    /// 効果が書かれている、場のカード。
    #[must_use]
    pub fn card(&self) -> CardView {
        self.card
    }
}

impl GameState {
    /// 準備の間は、裏向きのポケモンの特性が分かってしまわないように空にする。
    pub(super) fn hand_limit_sources(&self) -> Vec<HandLimit> {
        if self.turn().is_none() {
            return Vec::new();
        }
        self.derived().hand_limit_sources(self.catalog())
    }

    /// `limits` のうち、`receiver` が場のカードから受けるもの。
    pub(super) fn limit_views(
        &self,
        limits: &[HandLimit],
        receiver: LimitReceiver,
    ) -> Vec<HandLimitView> {
        let recipients = match receiver {
            LimitReceiver::Player(_) => Recipients::Players(Whose::Own),
            LimitReceiver::Pokemon(_) => Recipients::This,
        };
        let received = limits.iter().filter(|limit| limit.receiver == receiver);
        received
            .filter_map(|limit| {
                let card = self.card_view(limit.source.printed_on())?;
                let source = match limit.source {
                    Source::Ability { .. } => EffectSource::Ability(card.id()),
                    Source::Fossil { .. } | Source::Stadium { .. } => {
                        EffectSource::Trainer(card.id())
                    }
                    Source::Tool { .. } => EffectSource::Tool(card.id()),
                    Source::Energy { .. } => EffectSource::Energy(card.id()),
                    // 受けている効果の一覧にある。
                    Source::Applied(_) => return None,
                };
                Some(HandLimitView {
                    effect: Passive::new(recipients, limit.effect),
                    period: EffectPeriod::WhileInPlay,
                    source,
                    card,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
