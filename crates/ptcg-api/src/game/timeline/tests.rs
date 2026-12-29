use std::collections::BTreeSet;
use std::sync::LazyLock;

use ptcg_cards::CardDb;
use ptcg_engine::{CardIdx, GameConfig, Zone};

use super::*;
use crate::game::tests::{Player, catalog, new_game};

static CARDS: LazyLock<CardDb> = LazyLock::new(|| {
    CardDb::from_json(include_str!("../../../examples/json_table/cards.json")).unwrap()
});

fn label(id: CardId) -> Option<CardLabel> {
    let card = CARDS.get(id)?;
    let attacks = card.attacks().iter();
    let abilities = card.abilities().iter();
    Some(CardLabel {
        name: card.name().to_owned(),
        attacks: attacks.map(|attack| attack.name.clone()).collect(),
        abilities: abilities.map(|ability| ability.name.clone()).collect(),
    })
}

fn finished(seed: u8) -> (Game, Replay) {
    let mut game = new_game(seed, GameConfig::default());
    Player(usize::from(seed)).play(&mut game, usize::MAX);
    let replay = game.replay(catalog()).unwrap();
    (game, replay)
}

/// `value` に出てくる [`CardView`] の添字と ID。
fn card_views(value: &Value, found: &mut BTreeSet<(u64, u64)>) {
    match value {
        Value::Object(fields) => {
            let number = |name| fields.get(name).and_then(Value::as_u64);
            if let (Some(idx), Some(id)) = (number("idx"), number("id")) {
                found.insert((idx, id));
            }
            fields.values().for_each(|inner| card_views(inner, found));
        }
        Value::Array(items) => items.iter().for_each(|inner| card_views(inner, found)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn views_in(value: &impl Serialize) -> BTreeSet<(u64, u64)> {
    let mut found = BTreeSet::new();
    card_views(&serde_json::to_value(value).unwrap(), &mut found);
    found
}

fn keys(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => {
            for (key, inner) in fields {
                found.insert(key.clone());
                keys(inner, found);
            }
        }
        Value::Array(items) => items.iter().for_each(|inner| keys(inner, found)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

#[test]
fn the_full_timeline_has_every_step_and_every_card() {
    for seed in 0..5 {
        let (game, replay) = finished(seed);
        let timeline = replay.full_timeline(catalog(), label).unwrap();
        assert_eq!(timeline.mismatch, None);
        let steps: Vec<_> = timeline
            .frames
            .iter()
            .filter_map(|frame| frame.step)
            .collect();
        assert_eq!(steps, replay.steps);
        assert_eq!(timeline.frames.len(), steps.len() + 1);
        let last = timeline.frames.last().unwrap();
        assert_eq!(last.waiting, game.waiting());

        // 60 枚ずつが、どれも一度だけ出てくる。
        for frame in &timeline.frames {
            let mut all = BTreeSet::new();
            for (observation, player) in frame.observations.iter().zip(PlayerId::ALL) {
                all.extend(views_in(observation.player(player)));
            }
            for hidden in &frame.hidden {
                all.extend(views_in(hidden));
            }
            assert_eq!(all.len(), 120);
        }

        // 引いたカードは、引いた本人に見えるので伏せない。
        let events = timeline.frames.iter().flat_map(|frame| &frame.events);
        let drawn = |event: &&Event| {
            matches!(event, Event::HiddenCardMoved { from, to }
                if from.zone == Zone::Deck && to.zone == Zone::Hand)
        };
        assert_eq!(events.clone().filter(drawn).count(), 0);
        let count = |player| game.view(player, 0).events.len();
        assert_eq!(events.count(), count(PlayerId::P0));
    }
}

/// 出来事と観測は [`Game::view`] のもので、記録、デッキ、シードを指す項目が無い。
#[test]
fn the_player_timeline_shows_what_the_player_was_shown() {
    for seed in 0..10 {
        let (game, replay) = finished(seed);
        for me in PlayerId::ALL {
            let timeline = replay.player_timeline(catalog(), me, label).unwrap();
            let events = timeline.frames.iter().flat_map(|frame| &frame.events);
            assert!(events.eq(&game.view(me, 0).events));
            for frame in &timeline.frames {
                assert_eq!(frame.observation.me(), me);
                let mine = frame.waiting == Waiting::Decision(me);
                assert_eq!(frame.observation.decision().is_some(), mine);
                assert_eq!(frame.choice.is_some(), mine);
            }
            let value = serde_json::to_value(&timeline).unwrap();
            let top: Vec<&String> = value.as_object().unwrap().keys().collect();
            assert_eq!(top, ["cards", "format", "frames", "player"]);
            let mut names = BTreeSet::new();
            keys(&value, &mut names);
            for secret in [
                "seed",
                "decks",
                "steps",
                "step",
                "hidden",
                "observations",
                "checkpoints",
                "card_hashes",
                "mismatch",
                "revision",
            ] {
                assert!(!names.contains(secret), "{secret}");
            }
        }
    }
}

/// その場面で相手の手札、山札、サイドにあり、`me` が知らないカードは、見える様子に出ない。出来事に出るのは、
/// `me` が見たことのあるカードだけ。名前の一覧も同じ。
#[test]
fn hidden_cards_never_reach_the_player_timeline() {
    let mut checked = 0;
    for seed in 0..8 {
        let (_, replay) = finished(seed);
        let full = replay.full_timeline(catalog(), label).unwrap();
        for me in PlayerId::ALL {
            let mut frames = Vec::new();
            replay
                .run(catalog(), |game, steps, _| {
                    if is_shown_to(game, me) {
                        frames.push(steps);
                    }
                })
                .unwrap();
            let timeline = replay.player_timeline(catalog(), me, label).unwrap();
            assert_eq!(frames.len(), timeline.frames.len());
            let mut seen = BTreeSet::new();
            for (steps, frame) in frames.into_iter().zip(&timeline.frames) {
                let truth = &full.frames[steps];
                let shown = views_in(&frame.observation);
                let mut hidden = BTreeSet::new();
                for owner in PlayerId::ALL {
                    let view = frame.observation.player(owner);
                    let actual = truth.observations[owner as usize].player(owner);
                    let cards = &truth.hidden[owner as usize];
                    let known = |zone: &[CardView]| -> BTreeSet<CardIdx> {
                        zone.iter().map(|card| card.idx()).collect()
                    };
                    for (actual, zone) in [
                        (actual.hand().known(), view.hand()),
                        (&cards.deck[..], view.deck()),
                        (&cards.prizes[..], view.prizes()),
                    ] {
                        let known = known(zone.known());
                        let unknown = actual.iter().filter(|card| !known.contains(&card.idx()));
                        hidden.extend(unknown.map(|card| u64::from(card.idx().0)));
                    }
                }
                for (idx, _) in &shown {
                    assert!(!hidden.contains(idx), "{idx}");
                }
                checked += hidden.len();
                seen.extend(shown);

                // 出来事は、伏せる前のものと比べる。見えたカードは、見えたことが記録に残っている。
                for event in &frame.events {
                    if let Event::CardMoved { from, to, .. } = event {
                        let secret = [Zone::Deck, Zone::Hand, Zone::Prizes];
                        let public = |zone| !secret.contains(&zone);
                        let own_hand =
                            from.player == me && [from.zone, to.zone].contains(&Zone::Hand);
                        let known = own_hand || public(from.zone) || public(to.zone);
                        let idx = views_in(event);
                        assert!(known || idx.is_subset(&seen), "{event:?}");
                    }
                    seen.extend(views_in(event));
                }
            }
            let named: BTreeSet<u64> = timeline.cards.keys().map(|id| u64::from(id.0)).collect();
            assert_eq!(named, seen.iter().map(|(_, id)| *id).collect());
        }
        assert!(full.cards.len() >= 5);
    }
    assert!(checked > 5_000, "{checked}");
}

/// 相手がほかの判断をしたことは、場面の区切りからも分からない。
#[test]
fn the_opponents_hidden_decisions_make_no_frame() {
    let mut left_out = 0;
    for seed in 0..8 {
        let (_, replay) = finished(seed);
        let full = replay.full_timeline(catalog(), label).unwrap();
        for me in PlayerId::ALL {
            let timeline = replay.player_timeline(catalog(), me, label).unwrap();
            let rival = me.opponent();
            let of = |waiting: &Waiting| *waiting == Waiting::Decision(rival);
            let shown = timeline
                .frames
                .iter()
                .filter(|frame| of(&frame.waiting))
                .count();
            let decisions = full.frames.iter().filter(|frame| of(&frame.waiting));
            let kind = |frame: &&FullFrame| {
                let observation = &frame.observations[rival as usize];
                observation.decision().unwrap().kind() == DecisionKind::MainAction
            };
            assert_eq!(shown, decisions.clone().filter(kind).count());
            left_out += decisions.count() - shown;
        }
    }
    assert!(left_out > 40, "{left_out}");
}

/// 外から読み込むものが無く、データの中の文字で `<script>` が閉じない。
#[test]
fn the_page_is_one_file_that_loads_nothing() {
    let (_, replay) = finished(1);
    let evil = |_| {
        Some(CardLabel {
            name: "</script><img src=x>".to_owned(),
            ..CardLabel::default()
        })
    };
    let player = replay
        .player_timeline(catalog(), PlayerId::P1, evil)
        .unwrap();
    let full = replay.full_timeline(catalog(), evil).unwrap();
    for (page, timeline) in [
        (player.to_html().unwrap(), serde_json::to_value(&player)),
        (full.to_html().unwrap(), serde_json::to_value(&full)),
    ] {
        assert!(page.contains("default-src 'none'"));
        for outside in ["http://", "https://", "<img", "<link", "src=\"", "@DATA@"] {
            assert!(!page.contains(outside), "{outside}");
        }
        assert_eq!(page.matches("</script>").count(), 2);
        let (_, rest) = page.split_once(r#"type="application/json">"#).unwrap();
        let (data, _) = rest.split_once("</script>").unwrap();
        let data: Value = serde_json::from_str(data).unwrap();
        assert_eq!(data, timeline.unwrap());
    }
}

/// 伝えた名前も一覧に入る。名前だけの出来事に、`CardView` は無い。
#[test]
fn told_names_are_labelled() {
    let id = CARDS.cards()[0].id();
    let told = Event::NameTold {
        player: PlayerId::P0,
        name: ptcg_engine::CardName(id),
    };
    let labels = labels(&[told], label).unwrap();
    assert_eq!(labels.into_keys().collect::<Vec<_>>(), [id]);
}
