"""Python から見た動きのテスト。`mise run py:test` で実行する。架空のカードだけを使う。"""

import ast
import copy
import json
import os
import re
import subprocess
import sys
import threading
import unittest
from pathlib import Path

import ptcg_py
from digest import digest, play_games, play_vec
from encoding import tables

try:
    import numpy
except ImportError:
    # mise run py:test では必ず入っている。
    if "PTCG_CLI" in os.environ:
        raise
    numpy = None

HERE = Path(__file__).parent
DATA = HERE / "data"
CARDS_PATH = DATA / "cards.json"
DECK_PATHS = [DATA / "fire.txt", DATA / "water.txt"]
CARDS = ptcg_py.CardDb.load(CARDS_PATH)
FIRE, WATER = DECKS = [ptcg_py.read_deck(path) for path in DECK_PATHS]


def new_game(seed=0, **config):
    return ptcg_py.Game(CARDS, (FIRE, WATER), seed, **config)


def play(game, chooser, limit=None):
    while not game.done and limit != 0:
        game.step(chooser.choose(game.num_actions))
        limit = None if limit is None else limit - 1
    return game


class CardsAndDecks(unittest.TestCase):
    def test_cards_are_loaded(self):
        self.assertEqual(len(CARDS), 9)
        self.assertEqual(CARDS.card(1)["name"], "ヒノコグマ")
        self.assertIsNone(CARDS.card(999))
        self.assertTrue(CARDS.is_supported(202))
        self.assertFalse(CARDS.is_supported(5))
        with self.assertRaisesRegex(ptcg_py.CardDataError, "missing.json"):
            ptcg_py.CardDb.load(DATA / "missing.json")
        with self.assertRaises(ptcg_py.CardDataError):
            ptcg_py.CardDb.from_json("{}")

    def test_all_cards_are_read_at_once(self):
        cards = CARDS.cards()
        ids = CARDS.card_ids().tolist()[1:]
        self.assertEqual(cards, [CARDS.card(card_id) for card_id in ids])
        by_id = {card["id"]: card for card in cards}
        self.assertEqual(by_id[1]["attacks"][0]["name"], "ひっかく")
        self.assertEqual(by_id[1]["attacks"][0]["damage"]["base"], 10)
        self.assertEqual(by_id[202]["text"], "自分の山札を3枚引く。")

    def test_bad_decks_say_what_is_wrong(self):
        CARDS.check_deck(FIRE)
        self.assertEqual(CARDS.deck_problems(FIRE), [])
        bad = FIRE[:-2] + [5]
        with self.assertRaises(ptcg_py.DeckError) as caught:
            CARDS.check_deck(bad)
        problems = caught.exception.problems
        self.assertEqual(problems, CARDS.deck_problems(bad))
        self.assertEqual(problems[0], "デッキが 59 枚（60 枚にする）")
        self.assertIn("レンダコ", problems[1])
        with self.assertRaisesRegex(ptcg_py.DeckError, "プレイヤー 1 のデッキ"):
            ptcg_py.Game(CARDS, (FIRE, bad), 0)
        with self.assertRaisesRegex(ptcg_py.DeckError, "1 番目のデッキ"):
            ptcg_py.VecEnv(CARDS, [FIRE, bad], 2, 0)
        with self.assertRaises(ptcg_py.DeckError) as caught:
            ptcg_py.read_deck(CARDS_PATH)
        self.assertEqual(len(caught.exception.problems), 1)


class OneGame(unittest.TestCase):
    def test_a_random_game_ends_with_a_result(self):
        game = play(new_game(), ptcg_py.RandomChooser(0))
        self.assertTrue(game.done)
        self.assertEqual(game.outcome.kind, "win")
        self.assertIn(game.outcome.winner, (0, 1))
        self.assertEqual(sum(game.outcome.rewards), 0)
        self.assertEqual((game.player, game.num_actions), (None, 0))
        for call in (lambda: game.step(0), game.decision):
            with self.assertRaises(ptcg_py.GameFinishedError):
                call()
        self.assertIsNone(game.observe(0)["decision"])

    def test_actions_match_the_observed_choices(self):
        game, chooser = new_game(2), ptcg_py.RandomChooser(2)
        while not game.done:
            decision = game.decision()
            self.assertEqual(decision["player"], game.player)
            self.assertEqual([a["index"] for a in decision["actions"]], list(range(game.num_actions)))
            choices = game.observe(game.player)["decision"]["choices"]
            names = [c if isinstance(c, str) else next(iter(c)) for c in choices]
            self.assertEqual([a["kind"] for a in decision["actions"]], names)
            self.assertIsNone(game.observe(1 - game.player)["decision"])
            game.step(chooser.choose(game.num_actions))

    def test_an_invalid_action_changes_nothing(self):
        game = new_game()
        before = game.save()
        for action in (-1, game.num_actions, 2**62, 2**64, -(2**64)):
            with self.assertRaises(ptcg_py.InvalidActionError):
                game.step(action)
        self.assertEqual(game.save(), before)

    def test_wrong_arguments_are_builtin_errors(self):
        for call in (
            lambda: new_game(b"short"),
            lambda: ptcg_py.Game(CARDS, [FIRE], 0),
            lambda: new_game(max_decisions=0),
            lambda: new_game(rules="house"),
            lambda: new_game().observe(2),
            lambda: ptcg_py.RandomChooser(0).choose(0),
            lambda: ptcg_py.Matchup(0, 0, 0),
            lambda: ptcg_py.VecEnv(CARDS, DECKS, 0, 0),
            lambda: ptcg_py.VecEnv(CARDS, [], 1, 0),
            lambda: ptcg_py.VecEnv(CARDS, DECKS, 1, 0, num_threads=0),
            lambda: new_game(-1),
            lambda: new_game(2**64),
            lambda: new_game(max_decisions=-1),
            lambda: new_game().observe(-1),
            lambda: ptcg_py.Game(CARDS, (FIRE, [-1] * 60), 0),
            lambda: CARDS.card(-1),
            lambda: ptcg_py.RandomChooser(-1),
            lambda: ptcg_py.Matchup(0, -1, 1),
            lambda: ptcg_py.VecEnv(CARDS, DECKS, -1, 0),
            lambda: ptcg_py.VecEnv(CARDS, DECKS, 1, -1),
            lambda: ptcg_py.VecEnv(CARDS, DECKS, 1, 0).observe(0, -1),
        ):
            with self.assertRaises(ValueError):
                call()
        with self.assertRaises(TypeError):
            new_game("seed")

    def test_the_decision_limit_is_not_a_draw(self):
        game = play(new_game(max_decisions=5), ptcg_py.RandomChooser(0))
        self.assertEqual(game.outcome.kind, "aborted")
        self.assertEqual(game.outcome.reason, "DecisionLimit")
        self.assertIsNone(game.outcome.winner)

    def test_settings_reach_the_engine(self):
        # コインは、いつもエンジンの中で投げる。
        inside = {"chance": "internal"}
        default = {"max_decisions": 10_000, "tiebreak": False, "rules": "official", **inside}
        self.assertEqual(config_of(new_game()), default)
        settings = {"max_decisions": None, "tiebreak": True, "rules": "cabt_compatible"}
        self.assertEqual(config_of(new_game(**settings)), {**settings, **inside})
        env = ptcg_py.VecEnv(CARDS, DECKS, 1, 0)
        self.assertEqual(config_of(env.game(0)), default)
        env = ptcg_py.VecEnv(CARDS, DECKS, 1, 0, **settings)
        self.assertEqual(config_of(env.game(0)), {**settings, **inside})

    def test_copies_and_saves_continue_the_same_way(self):
        game = play(new_game(3), ptcg_py.RandomChooser(3), limit=50)
        others = [game.copy(), copy.copy(game), copy.deepcopy(game)]
        others.append(ptcg_py.Game.load(CARDS, game.save()))
        saved = game.save()
        ends = [play(g, ptcg_py.RandomChooser(9)).save() for g in others]
        self.assertEqual(game.save(), saved)
        self.assertEqual(set(ends), {play(game, ptcg_py.RandomChooser(9)).save()})

    def test_broken_saves_are_errors(self):
        saved = new_game().save()
        for data in (b"", b"\n", saved[:-10], saved.replace(b'"format":1', b'"format":99')):
            with self.assertRaises(ptcg_py.SaveError):
                ptcg_py.Game.load(CARDS, data)
        other = ptcg_py.CardDb.from_json(CARDS_PATH.read_text(encoding="utf-8") + " ")
        with self.assertRaisesRegex(ptcg_py.SaveError, "カードの定義"):
            ptcg_py.Game.load(other, saved)

    def test_reset_starts_a_new_game_with_the_same_decks(self):
        game = play(new_game(1), ptcg_py.RandomChooser(1))
        game.reset(4)
        self.assertEqual(game.save(), new_game(4).save())
        game.reset(4, (WATER, FIRE))
        self.assertNotEqual(game.save(), new_game(4).save())


def config_of(game):
    """保存した状態の中の、engine の設定。"""
    return json.loads(game.save().split(b"\n", 1)[1])["stack"]["config"]


def card_refs(value):
    """`idx` と `id` を持つ辞書を、すべて `(idx, id)` で返す。"""
    if isinstance(value, dict):
        if "idx" in value and "id" in value:
            yield value["idx"], value["id"]
        value = value.values()
    elif not isinstance(value, (list, tuple)):
        return
    for item in value:
        yield from card_refs(item)


class Events(unittest.TestCase):
    def test_events_tell_what_happened_since_the_last_time(self):
        game = new_game(3, record_events=True)
        chooser = ptcg_py.RandomChooser(3)
        seen = ([], [])
        while not game.done:
            for player in (0, 1):
                seen[player].extend(game.take_events(player))
                self.assertEqual(game.take_events(player), [])
            game.step(chooser.choose(game.num_actions))
        for player in (0, 1):
            seen[player].extend(json.loads(game.take_events_json(player)))
        kinds = [[event["kind"] for event in events] for events in seen]
        self.assertEqual(kinds[0][0], "CoinFlipped")
        self.assertEqual([k[-1] for k in kinds], ["GameEnded"] * 2)
        self.assertEqual([k.count("TurnStarted") for k in kinds], [game.turn] * 2)
        # 番の始めに引いたカードは、引いた人だけに見える。
        for player, events in enumerate(seen):
            drawn = {"moved": set(), "hidden": set()}
            for event in events:
                detail = event["detail"]
                if detail.get("from", {}).get("zone") != "Deck":
                    continue
                if detail["to"]["zone"] == "Hand":
                    name = "moved" if event["kind"] == "CardMoved" else "hidden"
                    drawn[name].add(detail["from"]["player"])
                    self.assertEqual("card" in detail, name == "moved")
            self.assertIn(f"P{player}", drawn["moved"])
            self.assertEqual(drawn["hidden"], {f"P{1 - player}"})

    def test_recording_is_off_unless_asked(self):
        game = new_game()
        with self.assertRaisesRegex(ValueError, "record_events"):
            game.take_events(0)
        recorded = new_game(record_events=True)
        chooser = ptcg_py.RandomChooser(0)
        for _ in range(20):
            self.assertEqual(recorded.observe(0), game.observe(0))
            action = chooser.choose(game.num_actions)
            game.step(action)
            recorded.step(action)
        self.assertEqual(recorded.save(), game.save())
        copied = recorded.copy()
        self.assertEqual(copied.take_events(1), recorded.take_events(1))
        with self.assertRaises(ValueError):
            ptcg_py.Game.load(CARDS, recorded.save()).take_events(0)
        # 途中から記録すると、そのあとのものだけ。
        game.record_events()
        self.assertEqual(game.take_events(0), [])
        recorded.take_events(0)
        for each in (game, recorded):
            each.step(0)
        self.assertEqual(game.take_events(0), recorded.take_events(0))
        game.record_events(False)
        with self.assertRaises(ValueError):
            game.take_events(0)
        recorded.reset(5)
        self.assertEqual(recorded.take_events(0)[0]["kind"], "CoinFlipped")

    def test_many_games_give_the_same_events(self):
        env = ptcg_py.VecEnv(CARDS, DECKS, 3, 7, record_events=True, keep_final=True)
        kinds = []
        for _ in range(2000):
            if "GameEnded" in kinds:
                break
            batch = env.step(env.random_actions())
            for finished in batch.finished:
                if finished.env == 1:
                    kinds += [e["kind"] for e in finished.final_game.take_events(0)]
            if "GameEnded" not in kinds:
                kinds += [e["kind"] for e in env.take_events(1, 0)]
        match = ptcg_py.Matchup(7, 1, 2)
        decks = [DECKS[i] for i in match.decks]
        game = ptcg_py.Game(CARDS, decks, match.seed, record_events=True)
        play(game, ptcg_py.RandomChooser(7, 1))
        self.assertEqual(kinds, [e["kind"] for e in game.take_events(0)])
        with self.assertRaises(IndexError):
            env.take_events(3, 0)
        with self.assertRaises(ValueError):
            ptcg_py.VecEnv(CARDS, DECKS, 1, 0).take_events(0, 0)


class Replays(unittest.TestCase):
    def test_a_replay_is_the_same_game(self):
        game = play(new_game(3), ptcg_py.RandomChooser(3))
        replay = game.replay()
        self.assertEqual(replay.steps, game.decisions)
        text = replay.to_json()
        self.assertNotIn("\n", text)
        read = ptcg_py.Replay.from_json(text)
        self.assertEqual(read, replay)
        check = read.check(CARDS)
        self.assertEqual((check.same, check.mismatch, check.changed_cards), (True, None, []))

        data = json.loads(text)
        first = data["checkpoints"][0]
        first["state"] = "0" * 16
        other = ptcg_py.Replay.from_json(json.dumps(data))
        check = other.check(CARDS)
        self.assertEqual((check.same, check.mismatch_step), (False, first["steps"]))
        with self.assertRaises(ptcg_py.ReplayError):
            other.timeline(CARDS, 0)
        for bad in ["", "{}", json.dumps(data | {"format_version": 0})]:
            with self.assertRaises(ptcg_py.ReplayError):
                ptcg_py.Replay.from_json(bad)

    def test_only_whole_games_have_a_replay(self):
        game = play(new_game(3), ptcg_py.RandomChooser(3), 20)
        self.assertEqual(game.copy().replay(), game.replay())
        with self.assertRaises(ptcg_py.ReplayError):
            ptcg_py.Game.load(CARDS, game.save()).replay()

    def test_a_timeline_shows_only_what_the_player_sees(self):
        game = play(new_game(3, record_events=True), ptcg_py.RandomChooser(3))
        replay = game.replay()
        full = replay.timeline(CARDS, None)
        self.assertEqual(len(full["frames"]), replay.steps + 1)
        for player in (0, 1):
            timeline = replay.timeline(CARDS, player)
            self.assertEqual(set(timeline), {"format", "player", "cards", "frames"})
            self.assertEqual(timeline["frames"][-1]["observation"], game.observe(player))
            events = sum(len(frame["events"]) for frame in timeline["frames"])
            self.assertEqual(events, len(game.take_events(player)))
            as_json = json.loads(replay.timeline_json(CARDS, player))
            # 数の決まった並びは、辞書では組になる。
            self.assertEqual(as_json["frames"], json.loads(json.dumps(timeline["frames"])))
            self.assertIn("ヒノコグマ", replay.html(CARDS, player))
        with self.assertRaises(ValueError):
            replay.html(CARDS, 2)


class HiddenInformation(unittest.TestCase):
    """答えるプレイヤーに見えないものは、観測にも行動の説明にも出ない。"""

    def states(self):
        for seed in range(6):
            game, chooser = new_game(seed), ptcg_py.RandomChooser(seed)
            while not game.done:
                yield game
                game.step(chooser.choose(game.num_actions))

    def test_unknown_cards_are_not_in_the_observation(self):
        for game in self.states():
            cards = json.loads(game.save().split(b"\n", 1)[1])["cards"]
            for player in (0, 1):
                observation = game.observe(player)
                self.assertEqual(observation["me"], f"P{player}")
                for idx, card_id in card_refs(observation):
                    self.assertTrue(cards[idx]["known"][player])
                    self.assertEqual(cards[idx]["id"], card_id)
                rival = observation["players"][1 - player]
                self.assertLessEqual(len(rival["hand"]["known"]), rival["hand"]["count"])
            for idx, _ in card_refs(game.decision()):
                self.assertTrue(cards[idx]["known"][game.player])

    def test_changing_unknown_cards_changes_nothing_visible(self):
        changed = 0
        for game in self.states():
            header, body = game.save().split(b"\n", 1)
            state = json.loads(body)
            me = game.player
            # 見えないカードの種類を、持ち主ごとに 1 つずつずらす。準備で裏向きに出したポケモンは、
            # ポケモンでなければならないので変えない。
            for owner, player in zip(("P0", "P1"), state["players"]):
                field = {p["card"] for p in (player["active"], *player["bench"]) if p}
                hidden = [
                    c
                    for idx, c in enumerate(state["cards"])
                    if c["owner"] == owner and not c["known"][me] and idx not in field
                ]
                ids = [c["id"] for c in hidden]
                for card, card_id in zip(hidden, ids[1:] + ids[:1]):
                    changed += card["id"] != card_id
                    card["id"] = card_id
            body = json.dumps(state, ensure_ascii=False).encode()
            other = ptcg_py.Game.load(CARDS, header + b"\n" + body)
            self.assertEqual(other.observe(me), game.observe(me))
            self.assertEqual(other.decision(), game.decision())
            self.assertEqual(tables(other.encode()), tables(game.encode()))
        self.assertGreater(changed, 1000)


class ManyGames(unittest.TestCase):
    def test_results_do_not_depend_on_the_thread_count(self):
        def run(num_threads):
            env = ptcg_py.VecEnv(CARDS, DECKS, 7, 5, num_threads=num_threads)
            trace = []
            for _ in range(300):
                batch = env.step(env.random_actions())
                arrays = (batch.players, batch.num_actions, batch.dones, batch.outcomes)
                trace.append([a.tolist() for a in (*arrays, batch.rewards)])
                trace.append(batch.finished)
            return trace

        expected = run(1)
        self.assertTrue(any(expected[1::2]))
        for num_threads in (2, 4, None):
            self.assertEqual(run(num_threads), expected)

    def test_finished_games_are_restarted(self):
        env = ptcg_py.VecEnv(CARDS, DECKS, 3, 1, max_decisions=4)
        self.assertEqual((len(env), env.num_envs), (3, 3))
        self.assertEqual(env.current().dones.tolist(), [False] * 3)
        for _ in range(4):
            batch = env.step(env.random_actions())
        self.assertEqual(batch.dones.tolist(), [True] * 3)
        self.assertEqual(batch.outcomes.tolist(), [ptcg_py.OUTCOME_ABORTED] * 3)
        self.assertEqual(batch.rewards.tolist(), [[0, 0]] * 3)
        self.assertEqual([g.game_index for g in batch.finished], [0, 1, 2])
        self.assertEqual([env.game_index(i) for i in range(3)], [3, 4, 5])
        for i in range(3):
            matchup = ptcg_py.Matchup(1, 3 + i, 2)
            self.assertEqual(env.deck_indices(i), matchup.decks)
            game = ptcg_py.Game(
                CARDS, [DECKS[d] for d in matchup.decks], matchup.seed, max_decisions=4
            )
            self.assertEqual(env.game(i).save(), game.save())
            self.assertEqual((batch.players[i], batch.num_actions[i]), (game.player, game.num_actions))
            self.assertEqual(env.observe(i), game.observe(game.player))
            self.assertEqual(env.observe(i, 1), game.observe(1))
            self.assertEqual(env.decision(i), game.decision())
        for index in (3, -1, 2**64):
            for method in (env.observe, env.decision, env.game, env.game_index, env.deck_indices):
                with self.assertRaises(IndexError):
                    method(index)

    def test_final_games_are_kept_on_request(self):
        def last(**options):
            env = ptcg_py.VecEnv(CARDS, DECKS, 3, 1, max_decisions=4, **options)
            for _ in range(4):
                batch = env.step(env.random_actions())
            return batch.finished

        self.assertEqual([g.final_game for g in last()], [None] * 3)
        for finished in last(keep_final=True):
            matchup = ptcg_py.Matchup(1, finished.game_index, 2)
            game = ptcg_py.Game(
                CARDS, [DECKS[d] for d in matchup.decks], matchup.seed, max_decisions=4
            )
            play(game, ptcg_py.RandomChooser(1, finished.game_index))
            self.assertEqual(finished.final_game.save(), game.save())
            self.assertEqual(finished.final_game.outcome, finished.outcome)
            for player in (0, 1):
                self.assertEqual(finished.final_game.observe(player), game.observe(player))

    def test_rewards_follow_the_winner(self):
        env = ptcg_py.VecEnv(CARDS, DECKS, 8, 2)
        codes = {0: ptcg_py.OUTCOME_WIN_P0, 1: ptcg_py.OUTCOME_WIN_P1}
        winners, uneven = set(), 0
        for _ in range(400):
            batch = env.step(env.random_actions())
            ended = {game.env for game in batch.finished}
            self.assertEqual(batch.dones.tolist(), [i in ended for i in range(8)])
            for i in set(range(8)) - ended:
                self.assertEqual(batch.outcomes[i], ptcg_py.OUTCOME_NONE)
                self.assertEqual(batch.rewards.tolist()[i], [0, 0])
            for game in batch.finished:
                self.assertEqual(game.decks, ptcg_py.Matchup(2, game.game_index, 2).decks)
                uneven += game.decks[0] != game.decks[1]
                winner = game.outcome.winner
                winners.add(winner)
                self.assertEqual(batch.rewards.tolist()[game.env], list(game.outcome.rewards))
                self.assertEqual(batch.rewards[game.env, winner], 1)
                self.assertEqual(batch.outcomes[game.env], codes[winner])
        self.assertEqual(winners, {0, 1})
        self.assertGreater(uneven, 0)

    def test_other_threads_run_during_a_step(self):
        """GIL を離さなければ、もう 1 つのスレッドは `step` の間に 1 度も動けない。"""
        env = ptcg_py.VecEnv(CARDS, DECKS, 64, 0, num_threads=1)
        gate, ran = threading.Lock(), []

        def wait():
            with gate:
                ran.append(True)

        thread = threading.Thread(target=wait)
        interval = sys.getswitchinterval()
        # Python のコードの途中では切り替わらないようにする。
        sys.setswitchinterval(1000)
        try:
            gate.acquire()
            thread.start()
            gate.release()
            # 切り替わるきっかけは `step` だけ。起きるまでの時間は決まらないので繰り返す。
            for _ in range(2000):
                env.step(env.random_actions())
                if ran:
                    break
            self.assertTrue(ran)
        finally:
            sys.setswitchinterval(interval)
            thread.join()

    def test_invalid_actions_step_no_game(self):
        env = ptcg_py.VecEnv(CARDS, DECKS, 3, 1)
        before = [env.game(i).save() for i in range(3)]
        for actions in ([0, 0, 99], [0, -1, 0], [0, 0], [0, 2**64, 0]):
            with self.assertRaises(ptcg_py.InvalidActionError):
                env.step(actions)
        for actions in ([0.5, 0, 0], None, "abc"):
            with self.assertRaises(TypeError):
                env.step(actions)
        self.assertEqual([env.game(i).save() for i in range(3)], before)

    def test_reset_repeats_the_games(self):
        env = ptcg_py.VecEnv(CARDS, DECKS, 3, 1)
        first = env.current().num_actions.tolist()
        env.step([0, 0, 0])
        self.assertEqual(env.reset(1).num_actions.tolist(), first)
        self.assertEqual(env.game_index(0), 0)

    @unittest.skipIf(numpy is None, "numpy が無い")
    def test_arrays_work_with_numpy(self):
        env = ptcg_py.VecEnv(CARDS, DECKS, 4, 1)
        batch = env.step(numpy.zeros(4, dtype=numpy.int64))
        for array, dtype, shape in (
            (batch.players, "uint8", (4,)),
            (batch.num_actions, "int32", (4,)),
            (batch.dones, "bool", (4,)),
            (batch.outcomes, "uint8", (4,)),
            (batch.rewards, "float32", (4, 2)),
            (env.random_actions(), "int64", (4,)),
        ):
            array = numpy.asarray(array)
            self.assertEqual((array.dtype.name, array.shape), (dtype, shape))
            array[...] = 0  # 書き込める
        env.step(numpy.zeros(4, dtype=numpy.int32))
        env.step(numpy.zeros(8, dtype=numpy.int64)[::2])
        env.step(numpy.zeros(4, dtype=numpy.uint8))
        with self.assertRaises(ValueError):
            env.step(numpy.zeros((2, 2), dtype=numpy.int64))
        swapped = numpy.dtype(numpy.int64).newbyteorder("S")
        with self.assertRaisesRegex(ValueError, "バイトの順番"):
            env.step(numpy.zeros(4, dtype=swapped))
        with self.assertRaises(ptcg_py.InvalidActionError):
            env.step(numpy.full(4, 2**64 - 1, dtype=numpy.uint64))


class SameAsTheCli(unittest.TestCase):
    @unittest.skipUnless("PTCG_CLI" in os.environ, "PTCG_CLI に ptcg-cli のパスを入れる")
    def test_the_same_seed_gives_the_same_games(self):
        args = [os.environ["PTCG_CLI"], "random", "--seed", "3", "--games", "30"]
        args += ["--cards", CARDS_PATH]
        for path in DECK_PATHS:
            args += ["--deck", path]
        output = subprocess.run(args, check=True, capture_output=True, encoding="utf-8").stdout
        expected = re.search("結果の要約 ([0-9a-f]{16})", output)[1]
        self.assertEqual(digest(play_games(CARDS, DECKS, 3, 30)), expected)
        self.assertEqual(digest(play_vec(CARDS, DECKS, 3, 30, num_envs=8)), expected)


class Stubs(unittest.TestCase):
    def test_stubs_list_every_public_name(self):
        tree = ast.parse((HERE.parent / "ptcg_py.pyi").read_text(encoding="utf-8"))
        stubs = {}
        for node in tree.body:
            if isinstance(node, ast.AnnAssign):
                stubs[node.target.id] = None
            elif isinstance(node, ast.FunctionDef):
                stubs[node.name] = None
            elif isinstance(node, ast.ClassDef) and node.bases != [] and node.bases[0].id == "TypedDict":
                continue
            elif isinstance(node, ast.ClassDef):
                stubs[node.name] = {
                    item.name for item in node.body if isinstance(item, ast.FunctionDef)
                }
        stubs = {name: members for name, members in stubs.items() if not name.startswith("_")}
        public = {name for name in dir(ptcg_py) if not name.startswith("_")} - {"ptcg_py"}
        self.assertEqual(set(stubs), public)
        for name, members in stubs.items():
            if members:
                actual = {m for m in vars(getattr(ptcg_py, name)) if not m.startswith("_")}
                self.assertEqual({m for m in members if not m.startswith("_")}, actual, name)


if __name__ == "__main__":
    unittest.main()
