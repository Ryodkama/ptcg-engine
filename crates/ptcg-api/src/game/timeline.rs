//! 記録を、場面ごとの盤面、出来事、選択の並びにする。1 手ずつ見るための JSON と HTML のもと。
//!
//! 両者のすべてが見える [`FullTimeline`] と、1 人から見える [`PlayerTimeline`] は別の型にし、互いに変換しない。
//! [`PlayerTimeline`] は、そのプレイヤーに渡す [`Game::view`] だけから組み立て、デッキ、シード、記録そのものを
//! 持たない。

use std::collections::BTreeMap;
use std::sync::Arc;

use ptcg_engine::{
    CardCatalog, CardId, CardView, Choice, DecisionKind, Event, GameState, Observation, PlayerId,
    StepResult,
};
use serde::Serialize;
use serde_json::Value;

use super::{Game, Mismatch, Replay, ReplayError, ReplayStep, Waiting};

/// [`FullTimeline`] と [`PlayerTimeline`] の JSON の形の版。形を変えたら上げる。
/// 2 で [`Event::DamageCountersMoved`](ptcg_engine::event::Event::DamageCountersMoved) を、
/// 3 で [`Event::HandAbilityUsed`](ptcg_engine::event::Event::HandAbilityUsed) を、
/// 4 で [`Event::NameTold`](ptcg_engine::event::Event::NameTold) と
/// [`Event::HpAnswered`](ptcg_engine::event::Event::HpAnswered) を、
/// 5 で [`Event::AbilityUsed`](ptcg_engine::event::Event::AbilityUsed) の `of` を、
/// 6 でロストゾーンを、7 で効果で持った特性を、8 で GX ワザを使ったかを、9 で選択肢ごとの行き先を、
/// 10 で [`Event::UsedOutsidePlay`](ptcg_engine::event::Event::UsedOutsidePlay) と
/// [`Event::HandSignsShown`](ptcg_engine::event::Event::HandSignsShown) を、11 でとったサイドを使う判断を、
/// 12 で [`Choice::PlayTogether`](ptcg_engine::Choice::PlayTogether) と、ポケモンの前の番の記録を、
/// 13 でバトル場でワザのダメージを受けたかを、
/// 14 でスタジアムの向きと [`Choice::PlayTurned`](ptcg_engine::Choice::PlayTurned) を、
/// 15 で組み合わせて 1 匹になっているカードを、
/// 16 で [`Event::TypeAnswered`](ptcg_engine::event::Event::TypeAnswered) を、
/// 17 で使えば先攻になるカードをデッキから使うかの判断を、
/// 18 でコインの結果を選ぶ判断を足した。
pub const TIMELINE_FORMAT: u32 = 18;

/// 画面に出す、カードの名前。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct CardLabel {
    /// カードの名前。
    pub name: String,
    /// ワザの名前。並びはカードの表記どおり。
    pub attacks: Vec<String>,
    /// 特性の名前。並びはカードの表記どおり。
    pub abilities: Vec<String>,
}

/// 両者のカードが、山札の並びまで見える対戦の流れ。プレイヤーに見せない。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FullTimeline {
    /// 形の版（[`TIMELINE_FORMAT`]）。
    pub format: u32,
    /// 出てくるカードの名前。
    pub cards: BTreeMap<CardId, CardLabel>,
    /// 判断とコインと終わりごとの場面。
    pub frames: Vec<FullFrame>,
    /// 記録と違う対戦になった所。`frames` はそこまで。
    pub mismatch: Option<Mismatch>,
}

/// 両者のカードが見える 1 つの場面。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FullFrame {
    /// それまでに行った [`Replay::steps`] の数。
    pub steps: usize,
    /// 待っているもの。
    pub waiting: Waiting,
    /// プレイヤー 0 と 1 から見た様子。
    pub observations: [Observation; 2],
    /// プレイヤー 0 と 1 の、伏せてあるカード。
    pub hidden: [HiddenCards; 2],
    /// 前の場面からの出来事。どちらにも見えなかったカードは伏せる。
    pub events: Vec<Event>,
    /// この場面で行ったこと。記録の終わりなら `None`。
    pub step: Option<ReplayStep>,
}

/// 本当の山札の並びとサイド。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HiddenCards {
    /// 山札。上から順。
    pub deck: Vec<CardView>,
    /// サイド。位置の順。
    pub prizes: Vec<CardView>,
}

/// 1 人のプレイヤーから見える対戦の流れ。そのプレイヤーに見せてよい。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlayerTimeline {
    /// 形の版（[`TIMELINE_FORMAT`]）。
    pub format: u32,
    /// 見ているプレイヤー。
    pub player: PlayerId,
    /// `frames` に出てくるカードだけの名前。
    pub cards: BTreeMap<CardId, CardLabel>,
    /// 場面。次の所だけにし、相手がほかの判断をしたことは分からないようにする。判断があったかどうかで、相手の
    /// 手札が分かることがあるため。
    ///
    /// - 本人の判断
    /// - 相手が番の中の行動を選ぶ所
    /// - 終わり
    pub frames: Vec<PlayerFrame>,
}

/// 1 人のプレイヤーから見える 1 つの場面。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlayerFrame {
    /// 待っているもの。
    pub waiting: Waiting,
    /// 見える様子。本人の判断なら、選択肢を含む。
    pub observation: Observation,
    /// 前の場面からの、見える出来事。
    pub events: Vec<Event>,
    /// 本人がこの場面で選んだもの。
    pub choice: Option<Choice>,
}

impl Replay {
    /// 両者のすべてが見える流れ。`label` は、カードの名前を答える。
    ///
    /// # Errors
    ///
    /// 記録の対戦を始められないとき。途中で違う対戦になったら、そこまでを返す。
    pub fn full_timeline(
        &self,
        catalog: Arc<dyn CardCatalog>,
        label: impl Fn(CardId) -> Option<CardLabel>,
    ) -> Result<FullTimeline, ReplayError> {
        let mut frames = Vec::new();
        let (mut from_p0, mut from_p1) = (0, 0);
        let (_, mismatch) = self.run(catalog, |game, steps, step| {
            let p0 = game.events_since(PlayerId::P0, &mut from_p0);
            let p1 = game.events_since(PlayerId::P1, &mut from_p1);
            frames.push(FullFrame {
                steps,
                waiting: game.waiting(),
                observations: PlayerId::ALL.map(|player| game.observe(player)),
                hidden: PlayerId::ALL.map(|player| hidden_cards(&game.state, player)),
                events: p0.into_iter().zip(p1).map(seen_by_either).collect(),
                step,
            });
        })?;
        Ok(FullTimeline {
            format: TIMELINE_FORMAT,
            cards: labels(&frames, label)?,
            frames,
            mismatch,
        })
    }

    /// `player` から見える流れ。`label` は、カードの名前を答える。
    ///
    /// # Errors
    ///
    /// 記録の対戦を始められないとき。途中で違う対戦になったとき。
    pub fn player_timeline(
        &self,
        catalog: Arc<dyn CardCatalog>,
        player: PlayerId,
        label: impl Fn(CardId) -> Option<CardLabel>,
    ) -> Result<PlayerTimeline, ReplayError> {
        let mut frames = Vec::new();
        let mut from = 0;
        let (_, mismatch) = self.run(catalog, |game, _, step| {
            if !is_shown_to(game, player) {
                return;
            }
            let mine = game.waiting() == Waiting::Decision(player);
            frames.push(PlayerFrame {
                waiting: game.waiting(),
                observation: game.observe(player),
                events: game.events_since(player, &mut from),
                choice: match step {
                    Some(ReplayStep::Choice(choice)) if mine => Some(choice),
                    Some(
                        ReplayStep::Choice(_) | ReplayStep::Chance(_) | ReplayStep::Forfeit { .. },
                    )
                    | None => None,
                },
            });
        })?;
        if let Some(mismatch) = mismatch {
            return Err(ReplayError::Diverged(mismatch));
        }
        Ok(PlayerTimeline {
            format: TIMELINE_FORMAT,
            player,
            cards: labels(&frames, label)?,
            frames,
        })
    }
}

impl FullTimeline {
    /// 1 手ずつ見る HTML。1 つのファイルで開け、外と通信しない。プレイヤーに見せない。
    ///
    /// # Errors
    ///
    /// JSON にできないとき。
    pub fn to_html(&self) -> Result<String, ReplayError> {
        html(self)
    }
}

impl PlayerTimeline {
    /// 1 手ずつ見る HTML。1 つのファイルで開け、外と通信しない。
    ///
    /// # Errors
    ///
    /// JSON にできないとき。
    pub fn to_html(&self) -> Result<String, ReplayError> {
        html(self)
    }
}

impl Game {
    /// `player` に見える、`from` 番目からの出来事。`from` を次の番号に進める。
    fn events_since(&self, player: PlayerId, from: &mut usize) -> Vec<Event> {
        let events = self.events(player);
        let since = events.kept.iter().skip(*from).copied().collect();
        *from = events.kept.len();
        since
    }
}

/// [`PlayerTimeline::frames`] に入れる所か。
fn is_shown_to(game: &Game, player: PlayerId) -> bool {
    match &game.result {
        StepResult::Decision(decision) => {
            decision.player() == player || decision.kind() == DecisionKind::MainAction
        }
        StepResult::Chance(_) => false,
        StepResult::Finished(_) => true,
    }
}

/// 同じ出来事の、それぞれからの見え方のうち、カードが見えるほう。
fn seen_by_either((p0, p1): (Event, Event)) -> Event {
    if matches!(
        p0,
        Event::HiddenCardMoved { .. } | Event::HiddenCardRevealed { .. }
    ) {
        p1
    } else {
        p0
    }
}

fn hidden_cards(state: &GameState, player: PlayerId) -> HiddenCards {
    let zones = state.zones(player);
    HiddenCards {
        deck: (zones.deck().iter().rev())
            .filter_map(|&card| state.card_view(card))
            .collect(),
        prizes: (zones.prizes().iter())
            .filter_map(|&card| state.card_view(card))
            .collect(),
    }
}

/// `frames` に見えているカードだけの名前。見えないカードを名前の一覧から知られないようにする。
fn labels(
    frames: &[impl Serialize],
    label: impl Fn(CardId) -> Option<CardLabel>,
) -> Result<BTreeMap<CardId, CardLabel>, ReplayError> {
    let mut labels = BTreeMap::new();
    for frame in frames {
        add_labels(&serde_json::to_value(frame)?, &label, &mut labels);
    }
    Ok(labels)
}

/// `value` の中の [`CardView`] と、伝えた名前を足す。
fn add_labels(
    value: &Value,
    label: &impl Fn(CardId) -> Option<CardLabel>,
    labels: &mut BTreeMap<CardId, CardLabel>,
) {
    match value {
        Value::Object(fields) => {
            let id = fields.get("idx").and(fields.get("id"));
            // 名前だけを伝える出来事の `name` は、その名前のカードの ID。
            let id = id.or(fields.get("name")).and_then(Value::as_u64);
            if let Some(id) = id.and_then(|id| u32::try_from(id).ok()).map(CardId)
                && !labels.contains_key(&id)
                && let Some(label) = label(id)
            {
                labels.insert(id, label);
            }
            for inner in fields.values() {
                add_labels(inner, label, labels);
            }
        }
        Value::Array(items) => {
            for inner in items {
                add_labels(inner, label, labels);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn html(timeline: &impl Serialize) -> Result<String, ReplayError> {
    // カードの名前などに `</script>` があっても、データの終わりにならないように。
    let data = serde_json::to_string(timeline)?.replace('<', "\\u003c");
    Ok(include_str!("viewer.html").replacen("@DATA@", &data, 1))
}

#[cfg(test)]
mod tests;
