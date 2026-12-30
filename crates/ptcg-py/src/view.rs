//! 判断と選べる行動の、読んで分かる説明。
//!
//! カードの名前と ID は、答えるプレイヤーの観測に出ているカードだけから引く。engine の状態は見ない
//! ので、選択肢に見えないカードが混ざっても漏れない。

use std::collections::BTreeMap;

use ptcg_cards::{CardData, CardDb};
use ptcg_engine::{
    CardId, CardIdx, CardView, Choice, ChoicePurpose, Event, HandSign, Observation,
    PendingDecision, PlayerId, PokemonView,
};
use serde::Serialize;
use serde_json::{Map, Value};

/// 今の判断。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DecisionView {
    /// 答えるプレイヤー（0 か 1）。
    pub player: u8,
    /// 何を決めるか。engine の `DecisionKind` の名前。
    pub kind: String,
    /// `kind` ごとの細かい情報。無ければ空。
    pub detail: Map<String, Value>,
    /// 効果の中で選ぶものが、このあとどうなるか。カードかポケモンかワザを選ぶ判断のほかでは `None`。
    pub purpose: Option<ChoicePurpose>,
    /// 1 つずつ選ぶ判断で、もう選んだ数。
    pub picked: u8,
    /// 1 つずつ選ぶ判断で、選ぶ数の最小。
    pub min_picks: u8,
    /// 1 つずつ選ぶ判断で、選ぶ数の最大。
    pub max_picks: u8,
    /// 選べる行動。並びの番号を `step` に渡す。
    pub actions: Vec<ActionView>,
}

/// 選べる行動 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ActionView {
    /// `step` に渡す番号。
    pub index: usize,
    /// 行動の種類。engine の `Choice` の名前。
    pub kind: &'static str,
    /// 行動の中身。
    pub fields: BTreeMap<&'static str, ActionField>,
    /// 人が読むための説明。
    pub text: String,
}

/// 行動の中身の値。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum ActionField {
    /// カード。
    Card(CardRef),
    /// 数か、並びの番号。
    Number(u16),
}

/// 行動が指すカード。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CardRef {
    /// 対戦の中の 1 枚を指す番号。観測の `idx` と同じ。
    pub idx: u16,
    /// 公式のカード ID。見えないカードなら `None`。
    pub id: Option<u32>,
    /// カードの名前。見えないカードなら `None`。
    pub name: Option<String>,
}

impl CardRef {
    fn label(&self) -> String {
        match &self.name {
            Some(name) => format!("{name}[{}]", self.idx),
            None => format!("カード[{}]", self.idx),
        }
    }
}

impl DecisionView {
    /// `observation` は、答えるプレイヤーの観測。
    pub(crate) fn new(db: &CardDb, decision: &PendingDecision, observation: &Observation) -> Self {
        let (kind, detail) = name_and_detail(&decision.kind());
        let picks = decision.picks();
        let visible = Visible::new(db, observation);
        Self {
            player: player_number(decision.player()),
            kind,
            detail,
            purpose: observation.purpose().cloned(),
            picked: picks.picked(),
            min_picks: picks.min(),
            max_picks: picks.max(),
            actions: decision
                .choices()
                .iter()
                .enumerate()
                .map(|(index, &choice)| visible.action(index, choice))
                .collect(),
        }
    }
}

/// 出来事 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventView {
    /// 出来事の種類。engine の `Event` の名前。
    pub kind: String,
    /// `kind` ごとの中身。
    pub detail: Map<String, Value>,
}

impl EventView {
    /// `event` の説明。
    #[must_use]
    pub fn new(event: &Event) -> Self {
        let (kind, detail) = name_and_detail(event);
        Self { kind, detail }
    }
}

/// プレイヤーの番号。
pub(crate) fn player_number(player: PlayerId) -> u8 {
    match player {
        PlayerId::P0 => 0,
        PlayerId::P1 => 1,
    }
}

/// serde の「名前だけ」か「名前と中身」の形を、名前と中身に分ける。
fn name_and_detail(kind: &impl Serialize) -> (String, Map<String, Value>) {
    match serde_json::to_value(kind) {
        Ok(Value::String(name)) => (name, Map::new()),
        Ok(Value::Object(map)) => match map.into_iter().next() {
            Some((name, Value::Object(detail))) => (name, detail),
            Some((name, value)) => (name, Map::from_iter([("value".to_owned(), value)])),
            None => (String::new(), Map::new()),
        },
        Ok(Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_)) | Err(_) => {
            (String::new(), Map::new())
        }
    }
}

/// 答えるプレイヤーに見えているカード。
struct Visible<'a> {
    db: &'a CardDb,
    ids: BTreeMap<CardIdx, CardId>,
    active: Option<CardIdx>,
}

impl<'a> Visible<'a> {
    fn new(db: &'a CardDb, observation: &Observation) -> Self {
        let mut ids = BTreeMap::new();
        let mut add = |cards: &[CardView]| ids.extend(cards.iter().map(|c| (c.idx(), c.id())));
        for player in PlayerId::ALL {
            let view = observation.player(player);
            for pokemon in view.active().into_iter().chain(view.bench()) {
                add(pokemon.card().as_slice());
                add(pokemon.evolved_from());
                add(pokemon.united_with());
                add(pokemon.energies());
                add(pokemon.tools());
            }
            for zone in [view.hand(), view.deck(), view.prizes()] {
                add(zone.known());
            }
            add(view.discard());
            add(view.lost_zone());
            add(view.playing());
            add(view.stadium().as_slice());
            add(view.stadium_partner().as_slice());
        }
        let active = observation
            .player(observation.me())
            .active()
            .and_then(PokemonView::card)
            .map(CardView::idx);
        Self { db, ids, active }
    }

    fn card(&self, idx: CardIdx) -> CardRef {
        let id = self.ids.get(&idx).copied();
        CardRef {
            idx: idx.0,
            id: id.map(|id| id.0),
            name: id
                .and_then(|id| self.db.get(id))
                .map(|card| card.name().to_owned()),
        }
    }

    fn data(&self, idx: CardIdx) -> Option<&CardData> {
        self.db.get(*self.ids.get(&idx)?)
    }

    fn attack_name(&self, attack: u8) -> String {
        self.attack_name_of(self.active, attack)
    }

    fn attack_name_of(&self, card: Option<CardIdx>, attack: u8) -> String {
        card.and_then(|idx| self.data(idx)?.attacks().get(usize::from(attack)))
            .map_or_else(|| format!("{attack} 番目"), |a| a.name.clone())
    }

    fn ability_name(&self, pokemon: CardIdx, ability: u8) -> String {
        self.data(pokemon)
            .and_then(|card| card.abilities().get(usize::from(ability)))
            .map_or_else(|| format!("{ability} 番目"), |a| a.name.clone())
    }

    fn action(&self, index: usize, choice: Choice) -> ActionView {
        let card = |idx| ActionField::Card(self.card(idx));
        let label = |idx| self.card(idx).label();
        let number = |value: u8| ActionField::Number(value.into());
        let (kind, fields, text) = match choice {
            Choice::GoFirst => ("GoFirst", vec![], "先攻を選ぶ".to_owned()),
            Choice::GoSecond => ("GoSecond", vec![], "後攻を選ぶ".to_owned()),
            Choice::Count(count) => (
                "Count",
                vec![("count", number(count))],
                format!("{count} を選ぶ"),
            ),
            Choice::Card(idx) => (
                "Card",
                vec![("card", card(idx))],
                format!("{} を選ぶ", label(idx)),
            ),
            Choice::PrizeSlot(slot) => (
                "PrizeSlot",
                vec![("slot", number(slot))],
                format!("{slot} 番目のサイドをとる"),
            ),
            Choice::PlayBasic { card: idx } => (
                "PlayBasic",
                vec![("card", card(idx))],
                format!("{} をベンチに出す", label(idx)),
            ),
            Choice::Evolve { card: idx, target } => (
                "Evolve",
                vec![("card", card(idx)), ("target", card(target))],
                format!("{} を {} に進化させる", label(target), label(idx)),
            ),
            Choice::Attach { energy, to } => (
                "Attach",
                vec![("energy", card(energy)), ("to", card(to))],
                format!("{} を {} につける", label(energy), label(to)),
            ),
            Choice::Play { card: idx } => (
                "Play",
                vec![("card", card(idx))],
                format!("{} を使う", label(idx)),
            ),
            Choice::PlayTogether { card: idx } => (
                "PlayTogether",
                vec![("card", card(idx))],
                format!("{} を何枚か同時に使う", label(idx)),
            ),
            Choice::PlayTurned { card: idx } => (
                "PlayTurned",
                vec![("card", card(idx))],
                format!("{} を、上側を相手に向けて出す", label(idx)),
            ),
            Choice::UseInDiscard { card: idx } => (
                "UseInDiscard",
                vec![("card", card(idx))],
                format!("トラッシュの {} を使う", label(idx)),
            ),
            Choice::AttachTool { tool, to } => (
                "AttachTool",
                vec![("to", card(to)), ("tool", card(tool))],
                format!("{} を {} につける", label(tool), label(to)),
            ),
            Choice::Retreat => ("Retreat", vec![], "にげる".to_owned()),
            Choice::Attack { attack } => (
                "Attack",
                vec![("attack", number(attack.0))],
                format!("ワザ「{}」を使う", self.attack_name(attack.0)),
            ),
            Choice::AttackOf { card: idx, attack } => (
                "AttackOf",
                vec![("attack", number(attack.0)), ("card", card(idx))],
                format!(
                    "{} のワザ「{}」を使う",
                    label(idx),
                    self.attack_name_of(Some(idx), attack.0)
                ),
            ),
            Choice::BenchAttack {
                pokemon,
                of,
                attack,
            } => {
                let mut fields = vec![("attack", number(attack.0)), ("pokemon", card(pokemon))];
                fields.extend(of.map(|of| ("of", card(of))));
                let name = self.attack_name_of(Some(of.unwrap_or(pokemon)), attack.0);
                let text = format!("ベンチの {} がワザ「{name}」を使う", label(pokemon));
                ("BenchAttack", fields, text)
            }
            Choice::UseAbility { pokemon, ability } => (
                "UseAbility",
                vec![("ability", number(ability.0)), ("pokemon", card(pokemon))],
                format!(
                    "{} の特性「{}」を使う",
                    label(pokemon),
                    self.ability_name(pokemon, ability.0)
                ),
            ),
            Choice::UseStadium => ("UseStadium", vec![], "スタジアムの効果を使う".to_owned()),
            Choice::DiscardFossil { pokemon } => (
                "DiscardFossil",
                vec![("pokemon", card(pokemon))],
                format!("{} をトラッシュする", label(pokemon)),
            ),
            Choice::EndTurn => ("EndTurn", vec![], "番を終える".to_owned()),
            Choice::Done => ("Done", vec![], "選ぶのを終える".to_owned()),
            Choice::Yes => ("Yes", vec![], "はい".to_owned()),
            Choice::No => ("No", vec![], "いいえ".to_owned()),
            Choice::Option(option) => (
                "Option",
                vec![("option", number(option))],
                format!("{option} 番目の効果を選ぶ"),
            ),
            Choice::HandSign(sign) => {
                let (value, name) = match sign {
                    HandSign::Rock => (0, "グー"),
                    HandSign::Scissors => (1, "チョキ"),
                    HandSign::Paper => (2, "パー"),
                };
                (
                    "HandSign",
                    vec![("sign", number(value))],
                    format!("{name}を出す"),
                )
            }
            Choice::Number(value) => (
                "Number",
                vec![("number", ActionField::Number(value))],
                format!("{value} と答える"),
            ),
            Choice::OtherNumber => (
                "OtherNumber",
                vec![],
                "ほかの数を答える（不正解）".to_owned(),
            ),
        };
        ActionView {
            index,
            kind,
            fields: fields.into_iter().collect(),
            text,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ptcg_engine::GameConfig;

    use super::*;
    use crate::game::{Game, GameSettings};
    use crate::seed::RandomChooser;
    use crate::testing;

    /// 観測の JSON から、カードの番号をすべて集める。
    fn card_indices(value: &Value, found: &mut BTreeSet<u64>) {
        match value {
            Value::Object(map) => {
                if let (Some(idx), Some(_)) = (map.get("idx"), map.get("id")) {
                    found.insert(idx.as_u64().unwrap());
                }
                map.values().for_each(|v| card_indices(v, found));
            }
            Value::Array(items) => items.iter().for_each(|v| card_indices(v, found)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }

    #[test]
    fn actions_name_only_cards_in_the_players_observation() {
        let settings = GameSettings::new(GameConfig::default()).unwrap();
        let mut kinds = BTreeSet::new();
        for seed in 0..10 {
            let mut game =
                Game::new(&testing::cards(), testing::decks(), [seed; 32], settings).unwrap();
            let mut chooser = RandomChooser::new(u64::from(seed), 0);
            while let Some(player) = game.player() {
                let decision = game.decision().unwrap();
                assert_eq!(decision.player, player_number(player));
                assert_eq!(decision.actions.len(), game.num_actions());
                let observation = game.observe(player).unwrap();
                let mut visible = BTreeSet::new();
                card_indices(&serde_json::to_value(&observation).unwrap(), &mut visible);
                for (index, action) in decision.actions.iter().enumerate() {
                    assert_eq!(action.index, index);
                    kinds.insert(action.kind);
                    for field in action.fields.values() {
                        if let ActionField::Card(card) = field {
                            assert!(visible.contains(&u64::from(card.idx)), "{action:?}");
                            assert!(card.name.is_some(), "{action:?}");
                        }
                    }
                }
                let action = chooser.choose(game.num_actions()).unwrap();
                game.step(i64::try_from(action).unwrap()).unwrap();
            }
        }
        for kind in ["GoFirst", "Attach", "Attack", "Play", "Card", "PrizeSlot"] {
            assert!(kinds.contains(kind), "{kinds:?}");
        }
    }
}
