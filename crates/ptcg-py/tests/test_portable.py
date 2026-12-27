"""見えるものだけの保存と、外からの組み立てのテスト。架空のカードだけを使う。"""

import copy
import json
import random
import unittest

import ptcg_py
from test_encoding import passive
from test_ptcg_py import CARDS, CARDS_PATH, DECKS
from test_search import main_phase, positions, saves


def main_phases(seeds, every):
    for game in positions(seeds):
        if game.decision()["kind"] == "MainAction" and game.decisions % every == 0:
            yield game


def sampled(info, game):
    return info.determinize_many([DECKS[1 - game.player]], 3, 5)


class Saved(unittest.TestCase):
    def test_a_loaded_set_makes_the_same_games(self):
        for game in positions(range(3), every=9):
            info = game.information_set()
            loaded = ptcg_py.InformationSet.load(CARDS, info.save())
            self.assertEqual(loaded.observe(), game.observe(game.player))
            self.assertEqual(loaded.save(), info.save())
            if game.turn > 0:
                self.assertEqual(
                    saves(sampled(loaded, game)), saves(sampled(info, game))
                )

    def test_hidden_cards_do_not_change_what_is_saved(self):
        for game in main_phases(range(3), 9):
            info = game.information_set()
            games = sampled(info, game)
            self.assertGreater(len(set(saves(games))), 1)
            for i in range(len(games)):
                other = games.game(i).information_set(game.player)
                self.assertEqual(other.save(), info.save())
                self.assertEqual(other.situation(), info.situation())

    def test_what_cannot_be_read_is_refused(self):
        game = main_phase()
        saved = game.information_set().save()
        header, body = saved.split(b"\n", 1)
        other_version = json.loads(header) | {"version": "0.0.0"}
        broken = [
            b"",
            b"\n",
            saved[:-10],
            saved + b"0",
            saved.replace(b'"format":1', b'"format":99', 1),
            json.dumps(other_version).encode() + b"\n" + body,
            # 対戦の保存は、見えない情報を含む。
            game.save(),
            header + b"\n" + game.save().split(b"\n", 1)[1],
        ]
        for data in broken:
            with self.assertRaises(ptcg_py.SaveError):
                ptcg_py.InformationSet.load(CARDS, data)
        with self.assertRaises(ptcg_py.SaveError):
            ptcg_py.Game.load(CARDS, saved)
        other_cards = ptcg_py.CardDb.from_json(
            CARDS_PATH.read_text(encoding="utf-8") + " "
        )
        with self.assertRaisesRegex(ptcg_py.SaveError, "カードの定義"):
            ptcg_py.InformationSet.load(other_cards, saved)


def build(situation):
    return ptcg_py.InformationSet.from_situation(CARDS, situation)


def by_hand(**changes):
    """省けるものを省いて手で書いた、先攻の 2 回目の番の場面。"""
    mine, theirs = DECKS
    basic, other_basic = (
        next(card for card in deck if CARDS.card(card).get("stage") == "basic")
        for deck in DECKS
    )
    energy = next(card for card in mine if CARDS.card(card).get("stage") is None)
    return {
        "me": "P0",
        "scene": "MainAction",
        "turn": {"number": 3, "first": "P0"},
        "own": {
            "deck_list": mine,
            "hand": [{"id": energy}],
            "deck": {"count": 52},
            "prizes": {"count": 6},
            "public": {"active": {"card": basic, "entered_turn": None}},
        },
        "opponent": {
            "hand": {"count": 7},
            "deck": {"count": len(theirs) - 14},
            "prizes": {"count": 6},
            "public": {"active": {"card": other_basic, "entered_turn": None}},
        },
        **changes,
    }


def mutate(value, rng):
    """辞書と一覧のどこか 1 か所を書き換える。"""
    while True:
        key = rng.choice(list(value) if isinstance(value, dict) else range(len(value)))
        inner = value[key]
        if not isinstance(inner, (dict, list)) or not inner or rng.random() < 0.1:
            value[key] = rng.choice(
                [None, 0, 1, 2, 7, 60, 255, 2**32 - 1, -1, "P0", [], True]
            )
            return
        value = inner


class Situations(unittest.TestCase):
    def test_a_built_set_equals_the_one_made_in_the_game(self):
        compared = 0
        for game in main_phases(range(4), 5):
            info = game.information_set()
            situation = info.situation()
            # 別のプログラムに JSON で渡せる。
            built = build(json.loads(json.dumps(situation)))
            self.assertEqual(built.situation(), situation)
            # カードの番号が違うので、行動の並びは違いうる。
            keys, expected = (sorted(s.action_keys().tolist()) for s in (built, info))
            self.assertEqual(keys, expected)
            made, original = sampled(built, game), sampled(info, game)
            self.assertEqual(made.num_actions.tolist(), original.num_actions.tolist())
            for i in range(len(made)):
                again = made.game(i).information_set(game.player)
                self.assertEqual(again.situation(), situation)
            compared += 1
        self.assertGreater(compared, 10)

    def test_a_situation_written_by_hand_starts_a_search(self):
        info = build(by_hand())
        batch = info.determinize_many([DECKS[1]], 8, 1)
        self.assertEqual(batch.decisions.tolist(), [0] * 8)
        self.assertEqual(batch.players.tolist(), [0] * 8)
        batch.rollout(2)
        self.assertTrue(all(batch.dones.tolist()))
        self.assertNotIn(ptcg_py.OUTCOME_ERROR, batch.outcomes.tolist())
        self.assertNotIn(ptcg_py.OUTCOME_ABORTED, batch.outcomes.tolist())

    def test_other_scenes_give_the_reason(self):
        scenes = set()
        for game in positions(range(4)):
            try:
                game.information_set().situation()
            except ptcg_py.SituationError as error:
                scenes.add(error.scene)
        self.assertEqual(scenes, {"Setup", "Resolving"})
        for scene in ("Setup", "Resolving", "Finished"):
            with self.assertRaises(ptcg_py.SituationError) as raised:
                build(by_hand(scene=scene))
            self.assertEqual(raised.exception.scene, scene)

    def test_what_does_not_fit_is_refused(self):
        with self.assertRaises(ptcg_py.SituationError) as raised:
            build(by_hand(turn={"number": 0, "first": "P0"}))
        self.assertIsNone(raised.exception.scene)
        small = by_hand()
        small["own"]["deck"]["count"] = 51
        with self.assertRaises(ptcg_py.SituationError):
            build(small)
        short = by_hand()
        short["own"]["deck_list"] = DECKS[0][:-1]
        with self.assertRaises(ptcg_py.DeckError):
            build(short)
        for value in (
            None,
            [],
            {},
            by_hand(me="P2"),
            by_hand(unknown=1),
            by_hand(own=None),
        ):
            with self.assertRaises(ValueError):
                build(value)

    def test_misspelled_and_missing_keys_are_refused(self):
        effect = {
            "effect": passive({"MaxHp": 30}),
            "period": {"ThroughTurn": 4},
            "source": {"Trainer": {"owner": "P0", "id": DECKS[0][0]}},
        }
        situation = by_hand()
        situation["own"]["public"]["effects"] = [effect]
        build(situation)
        # 効果の中の、省けるキーの書き間違い。
        effect["effect"]["condition_"] = effect["effect"].pop("condition")
        with self.assertRaisesRegex(ValueError, "condition_"):
            build(situation)
        with self.assertRaisesRegex(ValueError, "tie_break"):
            build(by_hand(config={"tie_break": True}))
        missing = by_hand()
        del missing["opponent"]["public"]["active"]["entered_turn"]
        with self.assertRaisesRegex(ValueError, "entered_turn"):
            build(missing)

    def test_too_deep_values_do_not_crash_the_process(self):
        effect = "EndTurn"
        for _ in range(100_000):
            effect = {"Seq": [effect]}
        cyclic = by_hand()
        cyclic["own"]["hand"].append(cyclic)
        for value in (effect, by_hand(turn=effect), cyclic):
            with self.assertRaises(ValueError):
                build(value)

    def test_contradictory_input_does_not_crash(self):
        rng = random.Random(0)
        built = refused = 0
        for game in main_phases(range(3), 9):
            situation = game.information_set().situation()
            for _ in range(40):
                changed = copy.deepcopy(situation)
                for _ in range(rng.randint(1, 3)):
                    mutate(changed, rng)
                try:
                    info = build(changed)
                    batch = sampled(info, game)
                    batch.rollout(1, 30)
                except (ptcg_py.PtcgError, ValueError) as error:
                    self.assertNotIsInstance(error, ptcg_py.EngineError)
                    refused += 1
                    continue
                self.assertNotIn(ptcg_py.OUTCOME_ERROR, batch.outcomes.tolist())
                built += 1
        self.assertGreater(built, 20)
        self.assertGreater(refused, 20)


if __name__ == "__main__":
    unittest.main()
