//! 1 人分の画面。サーバーから届いた JSON だけを持つ。

use std::collections::BTreeMap;
use std::fmt::Write as _;

use ptcg_api::{Answer, CardId, Choice, PlayerId, Revision};
use ptcg_cards::CardDb;
use serde_json::Value;

use crate::{Failure, Request, Server, ask};

pub(crate) struct Screen {
    me: PlayerId,
    /// 次に読む出来事の番号。
    next_event: usize,
    /// 届いた今の様子。
    view: Value,
    /// 選んだだけで、まだ確定していない答え。
    draft: Vec<Choice>,
    /// `draft` の続きの様子。
    preview: Option<Value>,
}

impl Screen {
    pub(crate) fn new(me: PlayerId) -> Self {
        Self {
            me,
            next_event: 0,
            view: Value::Null,
            draft: Vec::new(),
            preview: None,
        }
    }

    pub(crate) fn me(&self) -> PlayerId {
        self.me
    }

    /// 今の様子を読み直し、新しい出来事を返す。
    pub(crate) fn refresh(&mut self, server: &mut Server) -> Result<Vec<Value>, Failure> {
        let request = Request::View {
            from: self.next_event,
        };
        let mut view = ask(server, self.me, &request)?;
        // 番号が変わっていたら、選びかけのものは古い判断への答えになっている。
        if view.get("revision") != self.view.get("revision") {
            self.draft.clear();
            self.preview = None;
        }
        self.next_event = serde_json::from_value(field(&view, "next_event").clone())?;
        let events = view.get_mut("events").map(Value::take).unwrap_or_default();
        self.view = view;
        Ok(serde_json::from_value(events)?)
    }

    fn answer(&self, choices: Vec<Choice>) -> Result<Answer, Failure> {
        let revision: Revision = serde_json::from_value(field(&self.view, "revision").clone())?;
        Ok(Answer::new(revision, choices))
    }

    /// 今出している様子。選びかけなら、その続き。
    fn shown(&self) -> &Value {
        self.preview.as_ref().unwrap_or(&self.view)
    }

    /// `3` か `3.2` の形の番号が指す答え。
    fn numbered(&self, word: &str) -> Result<Choice, Failure> {
        let (option, copy) = word.split_once('.').unwrap_or((word, ""));
        let index = |number: &str| number.parse::<usize>().ok()?.checked_sub(1);
        let find = || {
            let option = field(self.shown(), "choices").get(index(option)?)?;
            match copy {
                "" => option.get("choice"),
                copy => option.get("copies")?.get(index(copy)?),
            }
        };
        let choice = find().ok_or("その番号は無い")?;
        Ok(serde_json::from_value(choice.clone())?)
    }

    /// 1 つ選ぶ。確定はしない。
    pub(crate) fn pick(&mut self, server: &mut Server, word: &str) -> Result<(), Failure> {
        let mut draft = self.draft.clone();
        draft.push(self.numbered(word)?);
        self.redraw(server, draft)
    }

    /// 選んだうちの `number` 番目（1 から）を外す。あとから選んだものは残る。
    pub(crate) fn unpick(&mut self, server: &mut Server, number: usize) -> Result<(), Failure> {
        let mut draft = self.draft.clone();
        let index = number.checked_sub(1).filter(|&index| index < draft.len());
        draft.remove(index.ok_or("その番号は選んでいない")?);
        self.redraw(server, draft)
    }

    /// 選んだものを `draft` に替え、続きの様子を読む。
    fn redraw(&mut self, server: &mut Server, draft: Vec<Choice>) -> Result<(), Failure> {
        let request = serde_json::to_string(&Request::Preview(self.answer(draft.clone())?))?;
        let mut reply: Value = serde_json::from_str(&server.handle(self.me, &request))?;
        self.preview = if let Some(preview) = reply.get_mut("ok") {
            Some(preview.take())
        } else {
            let refused = field(&reply, "refused");
            let last = draft.len().checked_sub(1);
            let complete = field(refused, "reason") == "CommitRequired"
                && field(refused, "index").as_u64() == last.and_then(|last| last.try_into().ok());
            if !complete {
                return Err(refused.to_string().into());
            }
            // すべて選べたので、確定するだけ。続きに選べるものは無い。
            Some(Value::Null)
        };
        self.draft = draft;
        Ok(())
    }

    pub(crate) fn commit(&mut self, server: &mut Server) -> Result<(), Failure> {
        let answer = self.answer(self.draft.clone())?;
        ask(server, self.me, &Request::Answer(answer))?;
        Ok(())
    }

    /// 空白で区切った番号を続けて選び、確定する。途中で選べなければ、選ぶ前にもどす。
    pub(crate) fn pick_all(&mut self, server: &mut Server, words: &str) -> Result<(), Failure> {
        let before = (self.draft.clone(), self.preview.clone());
        let picked = words
            .split_whitespace()
            .try_for_each(|word| self.pick(server, word))
            .and_then(|()| self.commit(server));
        if picked.is_err() {
            (self.draft, self.preview) = before;
        }
        picked
    }

    /// ドラッグを始めたときのように、番号のカードを置ける場のポケモンを調べる。対戦も選びかけも変えない。
    pub(crate) fn targets(&self, server: &mut Server, word: &str) -> Result<Vec<Value>, Failure> {
        let choice = self.numbered(word)?;
        // つける・進化させる答えは、置く場所も持っている。
        if let Some((card, _)) = placed(&serde_json::to_value(choice)?) {
            let copies = list(field(self.shown(), "choices"));
            let copies = copies.flat_map(|option| list(field(option, "copies")));
            let same = copies
                .filter_map(placed)
                .filter(|(other, _)| *other == card);
            return Ok(same.map(|(_, target)| target).collect());
        }
        // ほかは、続きの判断がポケモンを選ぶものなら、その選択肢。先が見えなければ、直接は置けない。
        let mut draft = self.draft.clone();
        draft.push(choice);
        let Ok(next) = ask(server, self.me, &Request::Preview(self.answer(draft)?)) else {
            return Ok(Vec::new());
        };
        let prompt = next.pointer("/observation/decision/kind/EffectChoice/prompt");
        if prompt.is_none_or(|prompt| prompt != "Pokemon") {
            return Ok(Vec::new());
        }
        let options = list(field(&next, "choices"));
        let cards = options.filter_map(|option| option.pointer("/choice/Card"));
        Ok(cards.cloned().collect())
    }

    /// 場を育て、あとのワザから使う、簡単なコンピューター。人の画面と同じ JSON だけを見る。
    pub(crate) fn play_as_computer(&mut self, server: &mut Server) -> Result<(), Failure> {
        const ORDER: [&str; 9] = [
            "Evolve",
            "PlayBasic",
            "Attach",
            "AttachTool",
            "Play",
            "UseAbility",
            "Attack",
            "Card",
            "PrizeSlot",
        ];
        let rank = |choice: &Value| {
            let place = ORDER.iter().position(|&kind| kind == kind_of(choice));
            place.unwrap_or(ORDER.len())
        };
        let options = list(field(&self.view, "choices")).map(|option| field(option, "choice"));
        // 同じ順位では、あとにあるものを選ぶ。
        let best = options.rev().min_by_key(|choice| rank(choice));
        self.draft = vec![serde_json::from_value(
            best.ok_or("選べる行動が無い")?.clone(),
        )?];
        self.commit(server)
    }

    /// 盤面と、選んだもの、続けて選べるもの。
    pub(crate) fn show(&self, db: &CardDb) -> String {
        let preview = self.preview.as_ref().filter(|preview| !preview.is_null());
        let shown = preview.unwrap_or(&self.view);
        let observation = field(shown, "observation");
        let mut names = BTreeMap::new();
        collect_names(observation, db, &mut names);
        let mut text = String::new();
        let players = PlayerId::ALL
            .into_iter()
            .zip(list(field(observation, "players")));
        for (player, zones) in players {
            let count = |zone| field(field(zones, zone), "count");
            let counts = ["deck", "hand", "prizes"].map(count);
            let [deck, hand, prizes] = counts;
            let _ = writeln!(text, "{player:?}: 山札 {deck} 手札 {hand} サイド {prizes}");
            let field_pokemon = std::iter::once(field(zones, "active"));
            for pokemon in field_pokemon.chain(list(field(zones, "bench"))) {
                if pokemon.is_null() {
                    continue;
                }
                let card = field(pokemon, "card");
                let name = card.get("idx").and_then(Value::as_u64);
                let name = name
                    .and_then(|idx| names.get(&idx))
                    .map_or("裏向き", String::as_str);
                let counters = field(pokemon, "damage_counters");
                let energies = list(field(pokemon, "energies")).count();
                let _ = writeln!(text, "  {name} ダメカン {counters} エネルギー {energies}");
            }
        }
        for (number, choice) in (1..).zip(&self.draft) {
            let choice = serde_json::to_value(choice).unwrap_or_default();
            let _ = writeln!(text, "選んだもの {number}: {}", label(&choice, &names));
        }
        for (number, option) in (1..).zip(list(field(self.shown(), "choices"))) {
            let copies = list(field(option, "copies")).count();
            let name = label(field(option, "choice"), &names);
            let _ = writeln!(text, "{number}: {name}（{copies} 通り）");
        }
        text
    }
}

/// `value` の `name` の値。無ければ `null`。
fn field<'a>(value: &'a Value, name: &str) -> &'a Value {
    value.get(name).unwrap_or(&Value::Null)
}

fn list(value: &Value) -> impl DoubleEndedIterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// 答えの種類。
fn kind_of(choice: &Value) -> &str {
    let named = choice.as_object().and_then(|fields| fields.keys().next());
    named.map(String::as_str).or(choice.as_str()).unwrap_or("?")
}

/// つける・進化させる答えの、カードと置く場所。
fn placed(choice: &Value) -> Option<(Value, Value)> {
    let (card, target) = match kind_of(choice) {
        "Attach" => ("energy", "to"),
        "AttachTool" => ("tool", "to"),
        "Evolve" => ("card", "target"),
        _ => return None,
    };
    let fields = choice.get(kind_of(choice))?;
    Some((fields.get(card)?.clone(), fields.get(target)?.clone()))
}

/// 見えているカードの番号と名前を集める。
fn collect_names(value: &Value, db: &CardDb, names: &mut BTreeMap<u64, String>) {
    let numbers = ["idx", "id"].map(|name| value.get(name).and_then(Value::as_u64));
    if let [Some(idx), Some(id)] = numbers
        && let Some(card) = u32::try_from(id).ok().and_then(|id| db.get(CardId(id)))
    {
        names.insert(idx, card.name().to_owned());
    }
    let fields = value.as_object().into_iter().flat_map(|map| map.values());
    for inner in fields.chain(list(value)) {
        collect_names(inner, db, names);
    }
}

/// 答えの種類と、使うカードの名前。
fn label(choice: &Value, names: &BTreeMap<u64, String>) -> String {
    let kind = kind_of(choice);
    let inner = field(choice, kind);
    let numbers =
        std::iter::once(inner).chain(inner.as_object().into_iter().flat_map(|m| m.values()));
    let cards = numbers.filter_map(|number| names.get(&number.as_u64()?));
    let cards: Vec<&str> = cards.map(String::as_str).collect();
    match kind {
        // 番号はカードを指さない。
        "Count" | "PrizeSlot" | "Attack" | "Option" => format!("{kind} {inner}"),
        _ => format!("{kind} {}", cards.join(" → ")),
    }
}
