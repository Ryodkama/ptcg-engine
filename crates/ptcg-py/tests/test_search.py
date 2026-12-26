"""見えない情報を使わない探索のテスト。架空のカードだけを使う。"""

import importlib.util
import json
import unittest

import ptcg_py
from encoding import tables
from test_encoding import edited, new_game, states
from test_ptcg_py import CARDS, DECKS, HERE, numpy

KNOWS_NOTHING = [False, False]


def arrays(batch):
    names = ("players", "num_actions", "dones", "outcomes", "rewards", "decisions")
    return [getattr(batch, name).tolist() for name in names]


def saves(batch):
    return [batch.game(i).save() for i in range(len(batch))]


def positions(seeds, every=1):
    """答えるプレイヤーがいる場面。"""
    for i, game in enumerate(states(seeds)):
        if i % every == 0 and not game.done:
            yield game


def main_phase(seed=0):
    """番の中の行動の判断で、選べる行動が 2 つ以上ある場面。"""
    for game in states([seed]):
        if game.turn > 3 and game.decision()["kind"] == "MainAction" and game.num_actions > 1:
            return game
    raise AssertionError("条件に合う場面が無い")


def asleep():
    """番を終えると、答えるプレイヤーのポケモンがねむりのコインを投げる場面と、番を終える行動。"""
    game = main_phase()

    def change(state):
        conditions = {"poisoned": None, "burned": None, "exclusive": "Asleep"}
        state["players"][game.player]["active"]["conditions"] = conditions

    game = edited(game, change)
    kinds = [action["kind"] for action in game.decision()["actions"]]
    return game, kinds.index("EndTurn")


def contents(game):
    """対戦の本当の中身。山札は上から。"""
    state = json.loads(game.save().split(b"\n", 1)[1])
    me = game.player
    found = {}
    for side, zones in (("own", state["players"][me]), ("opponent", state["players"][1 - me])):
        for zone in ("deck", "prizes", "hand"):
            found[f"{side}_{zone}"] = [state["cards"][i]["id"] for i in zones[zone]]
        found[f"{side}_deck"].reverse()
    del found["own_hand"]
    return found


class GivenContents(unittest.TestCase):
    def test_the_true_contents_make_the_true_game(self):
        for game in positions(range(3), every=5):
            if game.turn == 0:
                continue
            truth = contents(game)
            try:
                info = game.information_set()
            except ptcg_py.DeterminizeError:
                continue
            ordered = ("own_deck", "own_prizes", "opponent_deck", "opponent_prizes")
            batch = info.determinize_worlds(1, **truth, ordered=ordered)
            self.assertEqual(len(batch), 1)
            built = batch.game(0)
            made = contents(built)
            made["opponent_hand"].sort()
            truth["opponent_hand"].sort()
            self.assertEqual(made, truth)
            self.assertEqual(built.observe(game.player), game.observe(game.player))
            self.assertEqual(built.decision(), game.decision())

    def test_each_row_is_one_world(self):
        game = main_phase()
        info = game.information_set()
        deck = DECKS[1 - game.player]
        # 相手の手札の仮定。1 つの仮定で決まった手札を、別の仮定に使う。
        sampled = info.determinize_many([deck], 8, 5)
        hands = [sorted(contents(sampled.game(i))["opponent_hand"]) for i in range(8)]
        self.assertGreater(len(set(map(tuple, hands))), 1)
        given = info.determinize_worlds(2, opponent_deck_list=deck, opponent_hand=hands)
        made = [sorted(contents(given.game(i))["opponent_hand"]) for i in range(8)]
        self.assertEqual(made, hands)
        one = info.determinize_worlds(2, opponent_deck_list=[deck] * 8, opponent_hand=hands)
        self.assertEqual(saves(one), saves(given))
        for threads in (1, 3):
            same = info.determinize_worlds(
                2, opponent_deck_list=deck, opponent_hand=hands, num_threads=threads
            )
            self.assertEqual(saves(same), saves(given))
        # 1 行だけなら、同じ手札で、ほかが違う対戦。
        same_hand = info.determinize_worlds(
            2, opponent_deck_list=deck, opponent_hand=hands[0], count=5
        )
        made = {tuple(sorted(contents(same_hand.game(i))["opponent_hand"])) for i in range(5)}
        self.assertEqual(made, {tuple(hands[0])})
        self.assertEqual(len(set(saves(same_hand))), 5)
        # デッキだけなら、`determinize_many` と同じ。
        plain = info.determinize_worlds(5, opponent_deck_list=deck, count=8)
        self.assertEqual(saves(plain), saves(sampled))
        given.rollout(1)
        self.assertTrue(all(given.dones))
        coins = info.determinize_worlds(1, opponent_deck_list=deck, chance="external")
        self.assertEqual(len(coins), 1)

    @unittest.skipIf(numpy is None, "numpy が無い")
    def test_arrays_are_the_same_as_lists(self):
        game = main_phase()
        info = game.information_set()
        deck = DECKS[1 - game.player]
        sampled = info.determinize_many([deck], 4, 5)
        hands = [contents(sampled.game(i))["opponent_hand"] for i in range(4)]
        expected = saves(info.determinize_worlds(2, opponent_deck_list=deck, opponent_hand=hands))
        for dtype in (numpy.int64, numpy.int32, numpy.uint16):
            table = numpy.array(hands, dtype)
            for given in (table, table.T.copy().T, list(table)):
                batch = info.determinize_worlds(
                    2, opponent_deck_list=numpy.array(deck), opponent_hand=given
                )
                self.assertEqual(saves(batch), expected)
        empty = numpy.zeros((0, len(hands[0])), numpy.int64)
        self.assertEqual(
            len(info.determinize_worlds(2, opponent_deck_list=deck, opponent_hand=empty)), 0
        )
        with self.assertRaises(ValueError):
            info.determinize_worlds(2, opponent_hand=numpy.zeros((1, 2, 3), numpy.int64))
        with self.assertRaises(ValueError):
            info.determinize_worlds(2, opponent_hand=table.astype(">i8"))

    def test_a_batch_records_events_on_request(self):
        game = main_phase()
        batch = game.information_set().determinize_many([DECKS[1 - game.player]], 2, 1)
        with self.assertRaises(ValueError):
            batch.take_events(0, 0)
        batch.record_events()
        batch.step([game.num_actions - 1] * 2)
        events = batch.take_events(1, game.player)
        self.assertTrue(events)
        self.assertEqual(batch.take_events(1, game.player), [])
        self.assertTrue(batch.select([0, 0]).take_events(1, game.player))
        with self.assertRaises(IndexError):
            batch.take_events(2, 0)

    def test_misfits_name_the_zone_and_every_bad_world(self):
        game = main_phase()
        info = game.information_set()
        deck = DECKS[1 - game.player]
        truth = contents(game)
        hand = truth["opponent_hand"]
        with self.assertRaises(ptcg_py.AssumptionError) as caught:
            info.determinize_worlds(
                0,
                opponent_deck_list=deck,
                opponent_hand=[hand, [9999] * len(hand), hand, [5] * len(hand)],
            )
        error = caught.exception
        self.assertIsInstance(error, ptcg_py.DeterminizeError)
        self.assertEqual((error.zone, error.card_id), ("opponent_hand", 9999))
        self.assertEqual(error.worlds, [1, 3])
        self.assertIn("1 番目の仮定", str(error))
        with self.assertRaises(ptcg_py.AssumptionError) as caught:
            info.determinize_worlds(0, opponent_deck_list=deck, own_prizes=[1])
        self.assertEqual((caught.exception.zone, caught.exception.card_id), ("own_prizes", None))
        # 相手のデッキが決まらない。
        with self.assertRaises(ptcg_py.AssumptionError) as caught:
            info.determinize_worlds(0, opponent_hand=hand)
        self.assertEqual(caught.exception.zone, "opponent_prizes")
        # 見えているカードと、指定した所のカードを合わせたデッキも確かめる。
        with self.assertRaises(ptcg_py.DeckError) as caught:
            limited = next(i for i in deck if deck.count(i) == 4)
            many = [limited] * len(truth["opponent_deck"])
            info.determinize_worlds(0, **truth | {"opponent_deck": many})
        self.assertTrue(caught.exception.problems)
        self.assertEqual(caught.exception.worlds, [0])
        with self.assertRaises(ptcg_py.DeckMismatchError):
            info.determinize_worlds(0, opponent_deck_list=[DECKS[game.player], deck])
        with self.assertRaises(ptcg_py.DeckError):
            info.determinize_worlds(0, opponent_deck_list=deck[:-1])
        for bad in (
            {"opponent_hand": [hand, hand], "own_prizes": [truth["own_prizes"]] * 3},
            {"opponent_hand": [hand, hand], "count": 3},
            {"opponent_hand": [hand, hand[1:]]},
            {"opponent_hand": [-1] * len(hand)},
            {"ordered": ["opponent_hand"]},
            {"ordered": ["x"]},
            {"chance": "x"},
            {"num_threads": 0},
        ):
            with self.subTest(bad), self.assertRaises(ValueError):
                info.determinize_worlds(0, opponent_deck_list=deck, **bad)

    def test_hidden_information_does_not_reach_the_worlds(self):
        """元の対戦の見えない所が違っても、同じ仮定からは同じ対戦ができる。"""
        game = main_phase()
        deck = DECKS[1 - game.player]
        truth = contents(game)
        info = game.information_set()
        other = info.determinize(deck, 9)
        self.assertNotEqual(contents(other), truth)
        given = {"opponent_deck_list": deck, "opponent_hand": truth["opponent_hand"]}
        results = [
            saves(source.determinize_worlds(4, **given, own_deck=truth["own_deck"], count=3))
            for source in (info, other.information_set())
        ]
        self.assertEqual(*results)


class Rebuilding(unittest.TestCase):
    def test_the_viewer_sees_the_same_game(self):
        refused = 0
        for game in positions(range(6)):
            for player in (0, 1):
                try:
                    info = game.information_set(player)
                except ptcg_py.HiddenChoiceError:
                    # 自分の判断では起きない。
                    self.assertNotEqual(player, game.player)
                    refused += 1
                    continue
                built = info.determinize(DECKS[1 - player], 3)
                self.assertEqual(info.player, player)
                self.assertEqual(info.observe(), game.observe(player))
                self.assertEqual(built.observe(player), game.observe(player))
                self.assertEqual(tables(info.encode()), tables(game.encode(player)))
                self.assertEqual(tables(built.encode(player)), tables(game.encode(player)))
                self.assertEqual((built.player, built.turn), (game.player, game.turn))
                if player != game.player:
                    self.assertEqual((info.num_actions, info.decision()), (0, None))
                    self.assertEqual(info.action_keys().tolist(), [])
                    continue
                # 選べる行動は、並びの順まで同じ。
                self.assertEqual(info.num_actions, game.num_actions)
                self.assertEqual(info.decision(), game.decision())
                self.assertEqual(built.decision(), game.decision())
                self.assertEqual(info.action_keys().tolist(), game.action_keys().tolist())
                self.assertEqual(built.action_keys().tolist(), game.action_keys().tolist())
        self.assertGreater(refused, 0)

    def test_hidden_information_does_not_leak(self):
        """見えないものだけが違う 2 つの対戦から、同じシードで同じ結果になる。"""
        changed = 0
        for game in positions(range(5), every=3):
            me = game.player

            def change(state):
                nonlocal changed
                cards = state["cards"]
                hidden = lambda i: cards[i]["known"] == KNOWS_NOTHING
                for owner, player in enumerate(state["players"]):
                    # どちらも知らない山札とサイドのカードを、逆の順に入れ替える。
                    slots = [
                        (zone, at)
                        for zone in ("deck", "prizes")
                        for at, card in enumerate(player[zone])
                        if hidden(card)
                    ]
                    inside = [player[zone][at] for zone, at in slots]
                    for (zone, at), card in zip(slots, reversed(inside)):
                        changed += player[zone][at] != card
                        player[zone][at] = card
                    if owner != me:
                        # 相手の見えないカードの種類を、1 つずつずらす。準備の間に裏向きで場に出した
                        # ポケモンは、エネルギーにならないように、その中でずらす。
                        field = [player["active"], *player["bench"]]
                        field = {p["card"] for p in field if p is not None}
                        unseen = [
                            i
                            for i, c in enumerate(cards)
                            if c["owner"] == f"P{owner}" and not c["known"][me]
                        ]
                        for group in (
                            [cards[i] for i in unseen if i in field],
                            [cards[i] for i in unseen if i not in field],
                        ):
                            ids = [c["id"] for c in group]
                            for card, card_id in zip(group, ids[1:] + ids[:1]):
                                changed += card["id"] != card_id
                                card["id"] = card_id
                state["rng"]["seed"] = [byte ^ 0x5A for byte in state["rng"]["seed"]]

            other = edited(game, change)
            self.assertNotEqual(other.save(), game.save())
            results = []
            for source in (game, other):
                info = source.information_set()
                batch = info.determinize_many([DECKS[1 - me]], 3, 11)
                before = saves(batch)
                batch.step([0] * 3)
                batch.rollout(5)
                results.append((before, saves(batch), arrays(batch)))
            self.assertEqual(*results)
        self.assertGreater(changed, 1000)

    def test_seeds_and_assumed_decks_change_the_hidden_cards(self):
        game = main_phase()
        fire = game.player
        info = game.information_set()
        deck = DECKS[1 - fire]
        batch = info.determinize_many([deck], 5, 1)
        self.assertEqual(len(batch), 5)
        self.assertEqual(len(set(saves(batch))), 5)
        self.assertEqual(batch.game(0).save(), info.determinize(deck, 1).save())
        self.assertNotEqual(batch.game(0).save(), info.determinize(deck, 2).save())
        # 見えていないカードを替えたデッキは、番号の順に使われる。
        def cards_of(game):
            state = json.loads(game.save().split(b"\n", 1)[1])
            return sorted(c["id"] for c in state["cards"] if c["owner"] == f"P{1 - fire}")

        energy = max(deck, key=deck.count)
        others = sorted(deck)
        others[others.index(energy)] = 101 if energy == 102 else 102
        decks = [deck, others]
        batch = info.determinize_many(decks, 5, 1)
        for i in range(5):
            self.assertEqual(cards_of(batch.game(i)), sorted(decks[i % 2]))

    def test_refusals_say_why(self):
        game = main_phase()
        info = game.information_set()
        deck = DECKS[1 - game.player]
        for call in (info.determinize, lambda deck, seed: info.determinize_many([deck], 2, seed)):
            with self.assertRaises(ptcg_py.DeckMismatchError) as caught:
                call(DECKS[game.player], 0)
            self.assertIn(caught.exception.card_id, deck)
            self.assertIsInstance(caught.exception, ptcg_py.DeterminizeError)
            with self.assertRaisesRegex(ptcg_py.DeckError, "仮定したデッキ"):
                call(deck[:-1], 0)
        for call in (
            lambda: info.determinize_many([], 1, 0),
            lambda: info.determinize_many([deck], 1, 0, num_threads=0),
            lambda: info.determinize_many([deck], -1, 0),
            lambda: info.determinize(deck, -1),
            lambda: info.determinize(deck, 0, chance="both"),
            lambda: game.information_set(2),
        ):
            with self.assertRaises(ValueError):
                call()
        empty = info.determinize_many([deck], 0, 0)
        self.assertEqual((len(empty), arrays(empty)), (0, [[]] * 6))
        self.assertEqual(empty.rewards.shape, (0, 2))
        self.assertEqual(empty.encode().entity_offsets.tolist(), [0])
        while not game.done:
            game.step(0)
        with self.assertRaises(ptcg_py.GameFinishedError):
            game.information_set()


    def test_a_hidden_card_held_by_an_effect_is_refused(self):
        def change(state):
            effect = state["stack"]["progress"]["Waiting"]["Effect"]
            prize = state["players"][int(effect["owner"][1])]["prizes"][0]
            # このあと、見えないサイドのカードを手札に加える。
            effect["vars"]["1"] = {"Cards": [prize]}
            effect["tasks"].insert(0, {"Run": {"MoveCards": {"cards": 1, "to": "Hand"}}})

        game = next(g for g in positions(range(9)) if g.decision()["kind"] == "EffectChoice")
        game.information_set()
        with self.assertRaises(ptcg_py.HiddenCardInEffectError):
            edited(game, change).information_set()


class Coins(unittest.TestCase):
    def test_a_search_game_can_stop_at_a_coin(self):
        game, end_turn = asleep()
        me = game.player
        info = game.information_set()
        waiting = info.determinize(DECKS[1 - me], 0, chance="external")
        self.assertIsNone(waiting.chance)
        with self.assertRaises(ptcg_py.ChanceError):
            waiting.apply_chance(0)
        self.assertFalse(waiting.step(end_turn))
        self.assertEqual(waiting.chance, [("heads", 0.5), ("tails", 0.5)])
        self.assertEqual((waiting.player, waiting.num_actions, waiting.done), (None, 0, False))
        self.assertIsNone(waiting.outcome)
        before = waiting.save()
        for call in (
            lambda: waiting.step(0),
            waiting.decision,
            waiting.encode,
            waiting.action_keys,
            waiting.information_set,
        ):
            with self.assertRaises(ptcg_py.ChanceError):
                call()
        for outcome in (-1, 2):
            with self.assertRaises(ptcg_py.InvalidActionError):
                waiting.apply_chance(outcome)
        self.assertEqual(waiting.save(), before)
        # 待っている間も、複製、保存、作り直しができる。
        rebuilt = waiting.information_set(me).determinize(DECKS[1 - me], 1, chance="external")
        copies = [waiting.copy(), ptcg_py.Game.load(CARDS, before), rebuilt]
        for other in (waiting, *copies):
            asleep_after = []
            for outcome in (0, 1):
                branch = other.copy()
                branch.apply_chance(outcome)
                self.assertIsNone(branch.chance)
                active = branch.observe(me)["players"][me]["active"]
                asleep_after.append(active["conditions"]["exclusive"])
            self.assertEqual(asleep_after, [None, "Asleep"])

    def test_coins_are_flipped_inside_by_default(self):
        game, end_turn = asleep()
        me = game.player
        info = game.information_set()
        batch = info.determinize_many([DECKS[1 - me]], 40, 0)
        batch.step([end_turn] * 40)
        results = [
            batch.game(i).observe(me)["players"][me]["active"]["conditions"]["exclusive"]
            for i in range(40)
        ]
        self.assertEqual(set(results), {None, "Asleep"})
        self.assertNotIn(255, batch.players.tolist())
        self.assertIsNone(game.chance)

    def awake(self, batch, me):
        """作ったときに答えるプレイヤーだった `me` の、バトルポケモンが目を覚ましたか。"""
        games = [batch.game(i) for i in range(len(batch))]
        actives = [game.observe(me)["players"][me]["active"] for game in games]
        return [active["conditions"]["exclusive"] is None for active in actives]

    def test_copies_flip_their_own_coins_on_request(self):
        game, end_turn = asleep()
        me = game.player
        batch = game.information_set().determinize_many([DECKS[1 - me]], 1, 0)
        futures = {}
        for seed in (None, 1, 2):
            copies = batch.select([0] * 60, seed)
            for i in (0, 59):
                self.assertEqual(copies.game(i).observe(me), batch.game(0).observe(me))
            copies.step([end_turn] * 60)
            futures[seed] = self.awake(copies, me)
        # シードを渡さなければ、これから出るコインも同じ複製になる。
        self.assertEqual(len(set(futures[None])), 1)
        for seed in (1, 2):
            self.assertTrue(10 < sum(futures[seed]) < 50, futures[seed])
        self.assertNotEqual(futures[1], futures[2])

    def test_rollouts_of_copies_flip_their_own_coins(self):
        """どれも番を終えたのに、コインは複製ごとに違う。"""
        game, _ = asleep()
        me = game.player
        batch = game.information_set().determinize_many([DECKS[1 - me]], 1, 0)
        awake = {}
        for seed in (1, 2):
            copies = batch.select([0] * 120)
            copies.rollout(seed, max_decisions=1)
            ended = [copies.game(i).turn != game.turn for i in range(120)]
            awake[seed] = [a for a, e in zip(self.awake(copies, me), ended) if e]
            self.assertGreater(len(awake[seed]), 20)
            self.assertTrue(0.2 < sum(awake[seed]) / len(awake[seed]) < 0.8, awake[seed])
        self.assertNotEqual(awake[1], awake[2])
        # 同じ番目でも、シードが違えばコインが違う。
        first = set()
        for seed in range(60):
            copy = batch.select([0])
            copy.rollout(seed, max_decisions=1)
            if copy.game(0).turn != game.turn:
                first.update(self.awake(copy, me))
        self.assertEqual(first, {True, False})

    def test_a_batch_answers_coins_and_decisions_together(self):
        game, end_turn = asleep()
        me = game.player
        batch = game.information_set().determinize_many([DECKS[1 - me]], 3, 0, chance="external")
        batch.step([end_turn, end_turn, -1])
        self.assertEqual(batch.players.tolist(), [255, 255, me])
        self.assertEqual(batch.num_actions.tolist(), [2, 2, game.num_actions])
        self.assertEqual(batch.dones.tolist(), [False] * 3)
        keys, offsets = batch.action_keys()
        self.assertEqual(keys.tolist()[:4], [0, 1, 0, 1])
        self.assertEqual(offsets.tolist(), [0, 2, 4, 4 + game.num_actions])
        # コインを待っている対戦は、作ったときに見ていたプレイヤーから見る。
        self.assertEqual(tables(batch.select([0]).encode()), tables(batch.game(0).encode(me)))
        with self.assertRaises(ptcg_py.InvalidActionError):
            batch.step([0, 2, 0])
        batch.step([0, 1, end_turn])
        found = [batch.game(i).observe(me)["players"][me]["active"] for i in range(2)]
        self.assertEqual([p["conditions"]["exclusive"] for p in found], [None, "Asleep"])
        self.assertEqual(batch.players.tolist()[2], 255)
        # 無作為に進めるときは、コインの途中でなく、判断で止まる。
        decisions = batch.decisions.tolist()
        batch.rollout(0, max_decisions=0)
        self.assertNotIn(255, batch.players.tolist())
        self.assertEqual(batch.decisions.tolist(), decisions)
        batch.rollout(0)
        self.assertEqual(batch.dones.tolist(), [True] * 3)


class Batches(unittest.TestCase):
    def batch(self, count=6, **options):
        game = main_phase()
        return game.information_set().determinize_many([DECKS[1 - game.player]], count, 2, **options)

    def test_a_batch_equals_single_games(self):
        batch = self.batch()
        singles = [batch.game(i) for i in range(6)]
        chooser = ptcg_py.RandomChooser(4)
        while not all(batch.dones):
            counts = batch.num_actions.tolist()
            self.assertEqual(counts, [game.num_actions for game in singles])
            self.assertEqual(batch.players.tolist(), [255 if g.done else g.player for g in singles])
            keys, offsets = (array.tolist() for array in batch.action_keys())
            for i, game in enumerate(singles):
                mine = keys[offsets[i] : offsets[i + 1]]
                self.assertEqual(mine, [] if game.done else game.action_keys().tolist())
            actions = [chooser.choose(count) if count else 0 for count in counts]
            # ときどき、進めない対戦を混ぜる。
            actions = [-1 if chooser.choose(5) == 0 else action for action in actions]
            batch.step(actions)
            for game, action in zip(singles, actions):
                if action != -1 and not game.done:
                    game.step(action)
        self.assertEqual(saves(batch), [game.save() for game in singles])
        rewards = [list(game.outcome.rewards) for game in singles]
        self.assertEqual(batch.rewards.tolist(), rewards)
        self.assertEqual(batch.decisions.tolist(), [game.decisions for game in singles])
        wins = [ptcg_py.OUTCOME_WIN_P0, ptcg_py.OUTCOME_WIN_P1]
        self.assertEqual(batch.outcomes.tolist(), [wins[g.outcome.winner] for g in singles])
        # 終わった対戦は、進めても変わらない。
        batch.step([0] * 6)
        batch.rollout(0)
        self.assertEqual(saves(batch), [game.save() for game in singles])

    def test_select_copies_games(self):
        batch = self.batch(3)
        before = saves(batch)
        copies = batch.select([2, 0, 0])
        self.assertEqual(saves(copies), [before[2], before[0], before[0]])
        copies.step([0, 0, 1])
        self.assertEqual(saves(batch), before)
        self.assertNotEqual(copies.game(1).save(), copies.game(2).save())
        self.assertEqual(len(batch.select([])), 0)
        for index in (3, -1):
            with self.assertRaises(IndexError):
                batch.select([0, index])
            with self.assertRaises(IndexError):
                batch.game(index)

    def test_invalid_actions_step_no_game(self):
        batch = self.batch(3)
        before = saves(batch)
        for actions in ([0, 0, 99], [0, -2, 0], [0, 0], [0, 2**64, 0]):
            with self.assertRaises(ptcg_py.InvalidActionError):
                batch.step(actions)
        self.assertEqual(saves(batch), before)

    def test_random_futures_depend_only_on_the_seed_and_the_slot(self):
        batch = self.batch()

        def play(indices, seed, select_seed=None):
            copies = batch.select(indices, select_seed)
            chosen = saves(copies)
            copies.rollout(seed)
            return chosen, saves(copies)

        chosen, ended = play([0, 1, 2, 3], 5, 7)
        for indices in ([0, 5, 2, 5], [0, 1, 2]):
            other_chosen, other_ended = play(indices, 5, 7)
            for slot in (0, 2):
                self.assertEqual(other_chosen[slot], chosen[slot])
                self.assertEqual(other_ended[slot], ended[slot])
        # 進める前の乱数は、結果に残らない。
        self.assertEqual(play([0, 1, 2, 3], 5)[1], ended)
        self.assertNotEqual(play([0, 1, 2, 3], 6)[1], ended)
        self.assertNotEqual(play([0, 1, 2, 3], 5, 8)[0], chosen)
        self.assertEqual(play([0, 1], 5)[0], saves(batch)[:2])
        # 行動の選び方も `seed` で変わる。番を終えることも、終えないこともある。
        turns = set()
        for seed in range(30):
            copy = batch.select([0])
            copy.rollout(seed, max_decisions=1)
            turns.add(copy.game(0).turn)
        self.assertEqual(len(turns), 2)

    def test_a_rollout_stops_at_the_depth(self):
        batch = self.batch()
        start = batch.game(0).decisions
        same = batch.select(range(6))
        batch.rollout(1, max_decisions=3)
        same.rollout(1, max_decisions=3)
        self.assertEqual([batch.game(i).decisions for i in range(6)], [start + 3] * 6)
        self.assertEqual(saves(same), saves(batch))
        batch.rollout(1, max_decisions=0)
        self.assertEqual(saves(same), saves(batch))
        # 同じ対戦の複製も、別々に進む。
        copies = batch.select([0] * 6)
        copies.rollout(1)
        self.assertEqual(copies.dones.tolist(), [True] * 6)
        self.assertGreater(len(set(saves(copies))), 1)

    def test_results_do_not_depend_on_the_thread_count(self):
        def run(num_threads):
            batch = self.batch(9, num_threads=num_threads)
            made = saves(batch)
            keys = [array.tolist() for array in batch.action_keys()]
            encoded = tables(batch.encode())
            batch = batch.select([8, 1, 1, 4, 0, 2, 3])
            batch.step([0, 1, 0, 1, 0, 1, 0])
            batch.rollout(7)
            return made, keys, encoded, saves(batch), arrays(batch)

        expected = run(1)
        for num_threads in (2, 5, None):
            self.assertEqual(run(num_threads), expected)

    def test_keys_tell_targets_apart(self):
        targets = 0
        for game in positions(range(4)):
            found = {}
            for key, action in zip(game.action_keys().tolist(), game.decision()["actions"]):
                if action["kind"] == "Attach":
                    target = action["fields"]["to"]["idx"]
                    self.assertEqual(found.setdefault(key, target), target)
            targets += len(found) > 1
        self.assertGreater(targets, 10)

    def test_keys_find_the_same_action_in_another_world(self):
        """相手の行動は仮定ごとに違うので、番号でなく値で突き合わせる。"""
        shared = 0
        for game in positions(range(3), every=4):
            try:
                info = game.information_set(1 - game.player)
            except ptcg_py.HiddenChoiceError:
                continue
            batch = info.determinize_many([DECKS[game.player]], 4, 0)
            meanings = {}
            for i in range(4):
                world = batch.game(i)
                for key, action in zip(world.action_keys().tolist(), world.decision()["actions"]):
                    cards = [
                        (name, field["id"] if isinstance(field, dict) else field)
                        for name, field in action["fields"].items()
                    ]
                    meaning = (action["kind"], cards)
                    shared += key in meanings
                    self.assertEqual(meanings.setdefault(key, meaning), meaning)
        self.assertGreater(shared, 50)


@unittest.skipIf(numpy is None, "numpy が無い")
class Example(unittest.TestCase):
    def test_the_search_beats_random_play(self):
        path = HERE.parent / "examples" / "search_play.py"
        spec = importlib.util.spec_from_file_location("search_play", path)
        example = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(example)
        results = [example.play(CARDS, DECKS, 0, index, worlds=4)[0] for index in range(8)]
        self.assertGreaterEqual(results.count("win"), 6)


class OrdinaryGames(unittest.TestCase):
    def test_searching_changes_nothing_in_the_real_game(self):
        game = new_game(1)
        before = game.save()
        info = game.information_set()
        built = info.determinize(DECKS[1 - game.player], 0, chance="external")
        built.step(0)
        self.assertEqual(game.save(), before)
        self.assertIsNone(game.chance)


if __name__ == "__main__":
    unittest.main()
