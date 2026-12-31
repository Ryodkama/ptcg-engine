"""観測と選べる行動の、数の配列のテスト。架空のカードだけを使う。"""

import json
import unittest

import ptcg_py
from encoding import RAGGED, SCHEMA, decode, expected, rows, tables
from test_ptcg_py import CARDS, DATA, DECKS, HERE, numpy

EFFECTS = [
    "NegateAbilities",
    "NegateTools",
    "NegateSelfKnockOutAbilities",
    {"NegateSpecialEnergy": 1},
    {"AddType": "fire"},
    {"MaxHp": 30},
    "NoWeakness",
    "NoResistance",
    {"AttackCost": -1},
    "NoAttackCost",
    {"RetreatCost": 2},
    "NoRetreatCost",
    {"Cannot": "Retreat"},
    {"Can": "Attack"},
    {"EvolveOnEnteredTurn": "grass"},
    "EvolveAnyTurn",
    "AttackOnFirstTurn",
    {"CannotUseAttack": 1},
    {"CannotUseAttackOf": {"card": 1, "attack": 1}},
    {"CannotUseAttackOf": {"card": 2, "attack": 1}},
    {"UseAttacksOf": "EvolvedFrom"},
    {"UseAttacksOf": "OwnBench"},
    {"UseAttacksOf": "ThisTool"},
    {"AttackTwice": {"own_only": True}},
    {"AttackTwice": {"own_only": False}},
    "AttackNeedsHeads",
    {"NoAttackDamage": "OpponentsPokemon"},
    {"NoAttackDamageFrom": "Basic"},
    {"NoAttackDamageFrom": {"OfType": "water"}},
    {"NoAttackDamageFromOpponents": {"WithTag": "ex"}},
    {"NoAttackDamageFromOpponents": {"WithTag": {"owned_by": 3}}},
    {"NoAttackEffects": "Always"},
    {"NoTrainerEffects": "supporter"},
    {"NoCondition": "All"},
    {"NoCondition": {"Only": "Asleep"}},
    {"RecoversFrom": "All"},
    {"RecoversFrom": {"Only": "Confused"}},
    "CannotAttachSpecialEnergy",
    {"DamageDealt": {"amount": -20, "when": "Always"}},
    {"DamageToOpponentsActive": 30},
    {"DamageToOpponentsActiveWithTag": {"amount": 30, "tag": "ex"}},
    "IgnoresOpponentsActiveEffects",
    {"DamageTaken": {"amount": -30, "when": "OpponentsPokemon"}},
    {"ConditionCounters": {"condition": "Poisoned", "change": {"Become": 3}}},
    {"ConditionCounters": {"condition": "Poisoned", "change": {"More": 3}}},
    {"SurviveAttack": {"full_hp": True, "when": "Always"}},
    {"KnockedOutToHand": "Any"},
    {"PrizesTaken": {"amount": -1, "when": {"AttackDamage": "OpponentsPokemon"}}},
    {"PrizesTakenOncePerGame": {"amount": -1, "when": {"AttackDamage": "OpponentsPokemon"}}},
    {"NoPrizesTaken": {"AttackDamage": "Always"}},
    {"NoPrizesTaken": {"AttackDamageInActive": "Always"}},
    {"NoPrizesTaken": {"AttackDamageInActive": "OpponentsPokemon"}},
    {"MorePrizes": {"count": 1, "from": "Active"}},
    {"MorePrizes": {"count": 2, "from": {"OfStage": "stage1"}}},
    "RetreatEnergyToHand",
    {"WeaknessType": "psychic"},
    "NoColorlessAttackCost",
    {"NoAttackEffectsFromOpponents": {"BasicWithTag": "ex"}},
    {"AttackCostOf": {"attack": 1, "amount": -1}},
    "NoHeal",
    {"DamageTakenFromOpponents": {"amount": -30, "from": {"InCondition": "Burned"}}},
    {"AttackDamage": {"attack": 0, "change": {"Become": 120}}},
    {"AttackDamage": {"attack": 0, "change": {"More": 120}}},
    {"AttackDamageOf": {"attack": {"card": 2, "attack": 1}, "change": {"More": 50}}},
    {"BenchCapacity": 3},
    {"ToolCapacity": 2},
    {"ReflipAttackCoins": {"limit": "EachCard", "any_player": False}},
    "AvoidAttackDamageOnHeads",
    "SurviveAttackOnHeads",
    {"AttackCostBecomes": {"attack": 1, "energy_type": "colorless", "count": 2}},
    {"AttackCostBecomes": {"attack": 1, "energy_type": "darkness", "count": 1}},
    {"AttackCostLess": 1},
    "SurviveAttackThenDiscard",
    "NoCountersFromOpponents",
    "NoOpponentsEffects",
    "NoOpponentsAbilityEffects",
    "CountersCannotMove",
    {"BasicEnergyUnits": {"energy_type": "grass", "units": 2}},
    "StaysInDiscard",
    {"NoPrizesTaken": {"AttackDamageFromOpponentsWithTag": "ex"}},
    {"WeaknessTimes": 4},
    "RetreatNeedsHeads",
    {"DamageToOpponentsActiveEvolved": 30},
    {"NoAttackDamageFromOpponents": "WithSpecialEnergy"},
    {"NoAttackDamageFromOpponents": {"EnergiesAtMost": 2}},
    {"NoAttackDamageOf": {"size": {"AtLeast": 200}, "when": "Always"}},
    {"NoAttackDamageOf": {"size": {"AtMost": 60}, "when": "OpponentsPokemon"}},
    "NoEnergyFromHand",
    "CannotReturnToHand",
    {"KeepsCondition": "Poisoned"},
    {"EvolvesFromHandAs": {"name": 1, "into": "ex"}},
    {"DamageToOpponentsActiveWithAbility": 50},
    {"DamageTakenThenDiscard": {"amount": -60, "from": {"OfType": "psychic"}}},
    {"DamageTakenFromOpponents": {"amount": -50, "from": {"OfAnyType": ["grass", "fire", "water", "lightning"]}}},
    "CannotEvolveFromHand",
    {"CannotPlayPokemonWithAbility": {"except": "ex"}},
    {"OnlyTypeInPlay": "darkness"},
    "TrainersNeedHeads",
    "AddTypesOfOwnBench",
    {"AttackCostNamed": {"attack": 0, "amount": -1}},
    "KnockedOutToLostZone",
    "PrizesToLostZone",
    "HealsDouble",
    {"DamageToOpponentsBench": 30},
    "IgnoresResistance",
    "NoStadiumEffects",
    {"NoCountersFromOpponentsAttacks": "Basic"},
    "KeepsDeck",
    "CannotTakeFromDiscard",
    "OnlyInSetup",
    "CannotEvolveByHand",
    "CoinsAreTails",
    "KeepsTrainersInDiscard",
    {"SleepCoins": 2},
    {"NegateAbilitiesOutOfPlay": {"OfStage": "basic"}},
    {"NegateAbilitiesOutOfPlay": {"ExceptType": "psychic"}},
    {"NoAttackDamageFromOpponents": {"RemainingHpAtMost": 40}},
    {"NegateToolsExcept": 1},
    "TypesOfOwnBasicEnergy",
    "AttackAsleepOrParalyzed",
    "EnergyFromHandNeedsHeads",
    {"TurnContinuesAfter": 1},
    {"KeepsConditionOnHeads": "Burned"},
    {"DamageToOpponents": {"amount": 30, "to": "Active", "receiver": {"OfType": "fire"}}},
    {"DamageToOpponents": {"amount": 30, "to": "Bench", "receiver": {"WithTag": "ex"}}},
    {"DamageToOpponents": {"amount": 30, "to": "Active", "receiver": "OfAttackersWeakness"}},
    "BasicRetreatEnergyToHand",
    {"SupporterLimit": 3},
    {"KeepsEnergies": {"basic_only": True, "returning": False}},
    {"SupportersOnlyDraw": 3},
    {"PrizesTakenDiscarded": "Any"},
    {"PrizesTakenDiscarded": {"AttackDamage": "OpponentsPokemon"}},
    "NoSupporterEffectsOnPlayer",
    {"TurnContinuesOnEvolvingInto": 1},
    "EvolveOnEnteredTurnToAny",
    {"EvolvesFromHandHealingAs": 1},
    {"EvolvesFromHandInto": "stage1"},
    "EvolvesFromHandAnyTurn",
    "HealsOnEvolving",
    "TwoEnergiesFromHand",
    {"MaxHpIs": 200},
    {"EnergiesAre": "fire"},
    {"TypeIs": "water"},
    "IgnoresWeakness",
    "NoDamageFromOwnAttacks",
    "KeepsBasicEnergies",
    {"AttackCostLessOf": {"energy_type": "fairy", "count": 1}},
    {"DamageToActive": 10},
    {"NoAttackEffectsFrom": {"WithTag": "old_ex"}},
    {"LessAttackDamageOnHeads": 50},
    {"AddTag": "team_plasma"},
    {"DamageToType": {"amount": 50, "energy_type": "darkness"}},
    {"ResistanceMinus": 40},
    "CannotUseGxAttacks",
    "CannotPlayFromHand",
    "AnyNumberOfEnergiesFromHand",
    {"OnlyAttackOf": {"card": 1, "attack": 1}},
    {"CoinsOfAttack": {"attack": 0, "count": 6}},
    {"TurnDraw": 2},
    "CalculatesWeaknessOnBench",
    "TypesOfOpponentsActive",
    "NegateStadiums",
    {"KnockedOutEnergiesToHand": "Any"},
    "NoAttackEffectsOnPlayer",
    {"NegateAbilitiesOutOfPlay": "Any"},
    {"NegateAbilitiesOutOfPlay": "AnyInDiscard"},
    "StadiumIgnoresTrainers",
    {"WeaknessNotCalculated": "psychic"},
    "DiscardedToHand",
    "KnocksOutToLostZone",
    {"NoOwnersTrainerEffects": "item"},
    "GxAttackAgain",
    "DiscardsNextStadium",
    "ChoosesNextCoin",
    "PoisonFollowsTrainerSwitch",
    "ReturnsFromActiveToDeck",
]
"""ポケモンが受ける継続効果。種類ごとに 1 つ以上。"""

LISTENERS = [
    "Damaged",
    "DamagedInActiveByOpponent",
    {"EnergyAttached": "This"},
    {"AttachedFromHand": "Any"},
    {"AttachedFromHand": "Bench"},
    {"AttachedFromHand": "Active"},
    {"DiscardedByHoldersAttack": "fire"},
    {"EndOfTurn": "Opponent"},
    "Checkup",
    {"KnockedOut": {"pokemon": {"Field": "Own"}, "when": "Any"}},
    {"KnockedOut": {"pokemon": {"Active": "Opponent"}, "when": "Any"}},
    "DamagedByOpponent",
    {"OwnDamagedInActiveByOpponent": "fire"},
    {"BasicPutOnBench": {"except": "darkness"}},
    {"OpponentsActiveBenched": "Any"},
    {"OpponentsActiveBenched": "Active"},
    "DiscardedFromDeckByOpponent",
    {"OwnNamedDamagedInActiveByOpponent": [1, 1]},
    "StayedAsleep",
    {"EnergyAttachedFromHand": {"Field": "Opponent"}},
    {"EvolvedFromHand": {"Field": "Opponent"}},
    {"EnergyAttachedFromHand": {"ExceptType": ["Both", "psychic"]}},
    {"EnergyAttachedFromHand": {"WithTag": ["Both", "ex"]}},
    {"EnergyOfAttachedFromHand": "water"},
    "BasicPlayedToBench",
    "OwnActiveBenched",
    "DiscardedFromHandByOpponent",
    {"DiscardedByOwnTrainer": 1},
    "OpponentRetreated",
    {"KnockedOut": {"pokemon": "This", "when": "AttackDamageFromOpponentsAtFullHp"}},
]

FIELD = {
    "whose": "Own",
    "position": "Any",
    "with_ability": False,
    "exclude_this": False,
    "pokemon_type": None,
    "stage": None,
    "tag": None,
    "energy": None,
    "except_name": None,
}


def passive(effect, recipients="This", condition="Always"):
    return {
        "recipients": recipients,
        "effect": effect,
        "stacking": "Stacks",
        "condition": condition,
    }


def new_game(seed, cards=CARDS):
    return ptcg_py.Game(cards, DECKS, seed)


def states(seeds, cards=CARDS):
    """無作為な対戦の、すべての判断と終わりの状態。"""
    for seed in seeds:
        game, chooser = new_game(seed, cards), ptcg_py.RandomChooser(seed)
        while not game.done:
            yield game
            game.step(chooser.choose(game.num_actions))
        yield game


def with_trainers():
    """場に残るトレーナーズ（ID は 301 と 302）と、組み合わせて出すスタジアム（303 と 304）を足したカード。"""
    data = json.loads((DATA / "cards.json").read_text(encoding="utf-8"))
    item = next(card for card in data["cards"] if card.get("trainer") == "item")
    for card_id, kind in ((301, "stadium"), (302, "tool")):
        card = {"id": card_id, "name": f"架空の{kind}", "trainer": kind, "text": "架空の効果。"}
        data["cards"].append(item | card)
    for card_id, partner in ((303, 304), (304, 303)):
        card = {"id": card_id, "name": "架空の組", "trainer": "stadium", "text": "架空の効果。"}
        data["cards"].append(item | card | {"stadium_partner": partner})
    return ptcg_py.CardDb.from_json(json.dumps(data))


def with_union():
    """4 枚を組み合わせて 1 匹になるポケモン（ID は 501 から 504）を足したカード。"""
    data = json.loads((DATA / "cards.json").read_text(encoding="utf-8"))
    pokemon = next(card for card in data["cards"] if card["kind"] == "pokemon")
    parts = [501, 502, 503, 504]
    for card_id in parts:
        card = {"id": card_id, "name": "架空の合体", "stage": "v_union", "union_parts": parts}
        tags = {"tags": ["rule_box", "v", "v_union"], "evolves_from": None, "prizes": 3}
        data["cards"].append(pokemon | card | tags)
    return ptcg_py.CardDb.from_json(json.dumps(data))


def with_special_energies():
    """特殊エネルギー（ID は 401 と 402）を足したカードと、それを入れたデッキ。"""
    data = json.loads((DATA / "cards.json").read_text(encoding="utf-8"))
    colorless = "このカードは、ポケモンについているかぎり、無色エネルギー"
    texts = {
        401: f"{colorless}1個ぶんとしてはたらく。たねポケモンについているなら、すべてのタイプの"
        "エネルギー1個ぶんとしてはたらく。",
        402: f"{colorless}2個ぶんとしてはたらく。このカードをつけているポケモンが使うワザの、"
        "相手のポケモンへのダメージは「-20」される。",
    }
    for card_id, text in texts.items():
        name = f"架空のエネルギー{card_id}"
        card = {"kind": "special_energy", "id": card_id, "name": name, "text": text}
        data["cards"].append(card | {"expansion": "SV1S", "regulations": [], "tags": []})
    decks = []
    for deck in DECKS:
        energies = [i for i, card in enumerate(deck) if card in (101, 102)]
        deck = list(deck)
        for i, card in zip(energies, [401, 402] * 4):
            deck[i] = card
        decks.append(deck)
    return ptcg_py.CardDb.from_json(json.dumps(data)), decks


def with_fossils():
    """化石（ID は 501）と、ワザが書かれているどうぐ（502）を足したカードと、それを入れたデッキ。"""
    data = json.loads((DATA / "cards.json").read_text(encoding="utf-8"))
    lend = (
        "このカードをつけているポケモンは、このカードに書かれているワザを使える。"
        "［ワザを使うためのエネルギーは必要。］\n"
        "ポケモンについているこのカードは、自分の番の終わりにトラッシュする。"
    )
    fossil = (
        "このカードは、HP60の無色タイプのたねポケモンとして、場に出せる。"
        "このカードは、特殊状態にならず、にげられない。\n"
        "自分の番の中でなら、場に出ているこのカードをトラッシュできる。"
    )
    hidden = {"name": "まもり", "text": "このポケモンは、相手のポケモンが使うワザの効果を受けない。"}
    attack = {"name": "かりもの", "cost": ["colorless"], "damage": {"base": 30, "mark": None}}
    attack["text"] = "このワザは、このポケモンがベンチにいても使える。"
    cards = [
        {"id": 501, "name": "架空の化石", "trainer": "item", "text": fossil}
        | {"fossil": {"hp": 60, "type": "colorless", "abilities": [hidden]}},
        {"id": 502, "name": "架空のどうぐ", "trainer": "tool", "text": lend, "attacks": [attack]},
    ]
    common = {"kind": "trainer", "expansion": "SV1S", "regulations": [], "tags": []}
    data["cards"] += [common | card for card in cards]
    decks = []
    for deck in DECKS:
        energies = [i for i, card in enumerate(deck) if card in (101, 102)]
        deck = list(deck)
        for i, card in zip(energies, [501, 502] * 4):
            deck[i] = card
        decks.append(deck)
    return ptcg_py.CardDb.from_json(json.dumps(data)), decks


def edited(game, change, cards=CARDS):
    """保存した状態を `change` で書き換えて読む。"""
    header, body = game.save().split(b"\n", 1)
    state = json.loads(body)
    change(state)
    return ptcg_py.Game.load(cards, header + b"\n" + json.dumps(state, ensure_ascii=False).encode())


class SameAsTheDictionary(unittest.TestCase):
    maxDiff = None

    def check(self, game, cards=CARDS):
        for player in (0, 1):
            decoded = decode(cards, game.encode(player))
            self.assertEqual(decoded, expected(cards, game.observe(player)))

    def test_random_games(self):
        for game in states(range(8)):
            self.check(game)
            if not game.done:
                self.assertEqual(tables(game.encode()), tables(game.encode(game.player)))
        with self.assertRaises(ptcg_py.GameFinishedError):
            game.encode()
        with self.assertRaises(ValueError):
            game.encode(2)

    def main_phase(self, cards=CARDS):
        """両者の場にポケモンがいる、番の中の行動の判断。"""
        for game in states(range(20), cards):
            if not game.done and game.turn > 3 and game.decision()["kind"] == "MainAction":
                view = game.observe(game.player)["players"]
                if all(p["bench"] for p in view) and len(view[game.player]["hand"]["known"]) > 2:
                    return game
        self.fail("条件に合う場面が無い")

    def test_every_effect(self):
        game = self.main_phase()
        turn = game.turn
        active = game.observe(0)["players"][0]["active"]["card"]["idx"]
        spans = [{"During": turn}, {"Through": turn + 2}, "WhileInPlay"]
        kinds = [{"Continuous": effect} for effect in EFFECTS]
        draw = [{"Draw": {"player": "You", "count": {"Const": n}}} for n in (1, 2)]
        kinds += [
            {"Listener": {"when": when, "effect": effect}} for when in LISTENERS for effect in draw
        ]
        weaken = {"WeaknessType": "psychic"}
        kinds.append({"Ability": passive(weaken, {"Field": FIELD | {"whose": "Opponent"}})})
        players = [
            passive({"CannotPlay": "item"}, {"Players": "Own"}),
            passive({"CannotPlayWithTag": "ace_spec"}, {"Players": "Own"}),
            passive({"DamageTaken": {"amount": -30, "when": "Always"}}, {"Field": FIELD}),
            passive({"DamageTaken": {"amount": -30, "when": "Always"}}, {"Field": FIELD | {"stage": "basic"}}),
            passive({"MaxHp": 10}, {"Field": FIELD | {"whose": "Both"}}, "MorePrizesRemaining"),
            passive({"BenchCapacity": 8}, {"PlayersWith": ["Both", "terastal"]}),
        ]

        def change(state):
            ids = [
                pokemon["id"]
                for player in state["players"]
                for pokemon in (player["active"], *player["bench"])
            ]
            sources = ("Attack", "Ability", "Trainer", "Tool", "Energy")
            for i, kind in enumerate(kinds):
                state["effects"].append(
                    {
                        "pokemon": ids[i % len(ids)],
                        "kind": kind,
                        "span": spans[i % 3],
                        "origin": {sources[i % 5]: active},
                        "user": ("P0", "P1")[i % 2],
                    }
                )
            for i, effect in enumerate(players):
                state["player_effects"].append(
                    {
                        "player": ("P0", "P1")[i % 2],
                        "effect": effect,
                        "span": spans[i % 2],
                        "origin": {"Trainer": active},
                    }
                )
            state["player_effects"][-1] |= {"origin": {"Attack": active}, "while_active": ids[0]}

        other = edited(game, change)
        self.check(other)
        found = rows(other.encode())["effects"]
        self.assertEqual(len(found), len(kinds) + len(players))
        self.assertEqual(sum(e["while_user_active"] for e in found), 1)
        granted = [e for e in found if e["is_ability"]]
        self.assertEqual([(e["effect"], e["argument"]) for e in granted], [("WeaknessType", "type:psychic")])
        self.assertEqual({e["effect"] for e in found} - {None}, set(SCHEMA["vocabularies"]["effect"][1:]))
        signatures = {e["signature"] for e in found}
        self.assertEqual(len(signatures), len(found), "中身の違う効果が見分けられない")

        by_name = {}
        for e in found:
            if e["pokemon"] >= 0 and not e["is_ability"]:
                by_name.setdefault(e["effect"], []).append(e)
        columns = ("amount", "sets_amount", "argument", "when")
        for name, values in {
            "AddType": [(0, False, "type:fire", None)],
            "Cannot": [(0, False, "retreat", None)],
            "CannotUseAttack": [(1, False, None, None)],
            "CannotUseAttackOf": [(1, False, None, None)] * 2,
            "UseAttacksOf": [
                (0, False, "evolved_from", None),
                (0, False, "own_bench", None),
                (0, False, "this_tool", None),
            ],
            "WeaknessTimes": [(4, True, None, None)],
            "RetreatNeedsHeads": [(0, False, None, None)],
            "DamageToOpponentsActiveEvolved": [(30, False, "evolved", None)],
            "AttackTwice": [(0, False, "own_attacks", None), (0, False, None, None)],
            "NoAttackDamage": [(0, False, None, "opponents_pokemon")],
            "NoAttackDamageFrom": [(0, False, "basic", None), (0, False, "type:water", None)],
            "NoAttackDamageFromOpponents": [
                (0, False, "tag:ex", None),
                (0, False, "owner:シロナ", None),
                (0, False, "with_special_energy", None),
                (0, False, "energies_at_most", None),
                (0, False, "remaining_hp_at_most", None),
            ],
            "KeepsConditionOnHeads": [(0, False, "condition:Burned", None)],
            "DamageToOpponents": [
                (30, False, "type:fire", None),
                (30, False, "tag:ex", None),
                (30, False, "of_attackers_weakness", None),
            ],
            "SupporterLimit": [(3, False, None, None)],
            "NegateToolsExcept": [(0, False, None, None)],
            "on:EnergyOfAttachedFromHand": [(0, False, "type:water", None)] * 2,
            "NoCondition": [(0, False, None, None), (0, False, "condition:Asleep", None)],
            "NegateSpecialEnergy": [(1, False, None, None)],
            "RecoversFrom": [(0, False, None, None), (0, False, "condition:Confused", None)],
            "PrizesTakenOncePerGame": [(-1, False, None, "opponents_attack_damage")],
            "on:AttachedFromHand": [
                (0, False, None, None),
                (0, False, "benched", None),
                (0, False, "active", None),
            ]
            * 2,
            "on:DiscardedByHoldersAttack": [(0, False, "type:fire", None)] * 2,
            "DamageToOpponentsActiveWithTag": [(30, False, "tag:ex", None)],
            "ConditionCounters": [
                (3, True, "condition:Poisoned", None),
                (3, False, "condition:Poisoned", None),
            ],
            "SurviveAttack": [(0, False, "full_hp", None)],
            "PrizesTaken": [(-1, False, None, "opponents_attack_damage")],
            "NoPrizesTaken": [
                (0, False, None, "attack_damage"),
                (0, False, None, "attack_damage_in_active"),
                (0, False, None, "opponents_attack_damage_in_active"),
                (0, False, None, "tagged_opponents_attack_damage"),
            ],
            "BenchCapacity": [(3, False, None, None)],
            "ToolCapacity": [(2, False, None, None)],
            "AttackCostBecomes": [(2, False, None, None), (1, False, "type:darkness", None)],
            "NoAttackDamageOf": [(200, False, None, None), (60, False, None, "opponents_pokemon")],
            "KeepsCondition": [(0, False, "condition:Poisoned", None)],
            "EvolvesFromHandAs": [(0, False, "tag:ex", None)],
            "EvolvesFromHandInto": [(0, False, "stage1", None)],
            "MaxHpIs": [(200, True, None, None)],
            "EnergiesAre": [(0, False, "type:fire", None)],
            "TypeIs": [(0, False, "type:water", None)],
            "AttackCostLessOf": [(1, False, "type:fairy", None)],
            "DamageToActive": [(10, False, None, None)],
            "NoAttackEffectsFrom": [(0, False, "tag:old_ex", None)],
            "LessAttackDamageOnHeads": [(50, False, None, None)],
            "AddTag": [(0, False, "tag:team_plasma", None)],
            "DamageToType": [(50, False, "type:darkness", None)],
            "DamageToOpponentsActiveWithAbility": [(50, False, "with_ability", None)],
            "DamageTakenThenDiscard": [(-60, False, "type:psychic", None)],
            "CannotPlayPokemonWithAbility": [(0, False, "tag:ex", None)],
            "AttackCostLess": [(1, False, None, None)],
            "BasicEnergyUnits": [(2, False, "type:grass", None)],
            "on:OwnDamagedInActiveByOpponent": [(0, False, "type:fire", None)] * 2,
            "on:BasicPutOnBench": [(0, False, "type:darkness", None)] * 2,
            "on:EnergyAttachedFromHand": [
                (0, False, "pokemon_of:Opponent", None),
                (0, False, "pokemon_of:Both", None),
                (0, False, "pokemon_of:Both", None),
            ]
            * 2,
            "on:EvolvedFromHand": [(0, False, "pokemon_of:Opponent", None)] * 2,
            "MorePrizes": [(1, False, "active", None), (2, False, "stage1", None)],
            "WeaknessType": [(0, False, "type:psychic", None)],
            "NoAttackEffectsFromOpponents": [(0, False, "tag:ex", None)],
            "AttackCostOf": [(-1, False, None, None)],
            "AttackCostNamed": [(-1, False, None, None)],
            "DamageToOpponentsBench": [(30, False, None, None)],
            "DamageTakenFromOpponents": [
                (-30, False, "condition:Burned", None),
                (-50, False, "type:grass", None),
            ],
            "AttackDamageOf": [(50, False, None, None)],
            "AttackDamage": [(120, True, None, None), (120, False, None, None)],
            "on:EndOfTurn": [(0, False, "pokemon_of:Opponent", None)] * 2,
            "on:KnockedOut": [
                (0, False, "pokemon_of:Own", None),
                (0, False, "pokemon_of:Opponent", None),
                (0, False, "this_pokemon", "opponents_attack_damage_at_full_hp"),
            ]
            * 2,
        }.items():
            actual = [tuple(e[c] for c in columns) for e in by_name[name]]
            self.assertCountEqual(actual, values, name)
        player_rows = {(e["effect"], e["recipients"], e["conditional"]) for e in found if e["pokemon"] < 0}
        self.assertIn(("CannotPlay", "own_player", False), player_rows)
        self.assertIn(("MaxHp", "both_pokemon", True), player_rows)
        self.assertIn(("BenchCapacity", "players_with", False), player_rows)

    def test_knock_outs_and_played_cards(self):
        game = self.main_phase()
        turn, me = game.turn, game.player
        by_damage = {"user": "P0", "in_active": True, "more_prizes": 0}

        def change(state):
            own, rival = state["players"][me], state["players"][1 - me]
            own["bench"][0]["knocked_out"] = True
            names = ("P0", "P1") if me == 0 else ("P1", "P0")
            cards = [player["deck"][0] for player in (own, rival)]
            for card in cards:
                state["cards"][card]["known"] = [True, True]
            fields = ("turn", "owner", "card", "types", "attack")
            state["history"]["knock_outs"] = [
                dict(zip(fields, values))
                for values in (
                    (turn - 1, names[0], cards[0], ["fire", "dragon"], by_damage),
                    (turn, names[0], cards[0], ["water"], None),
                    (turn, names[1], cards[1], [], by_damage),
                )
            ]
            state["history"]["played"] = [{"turn": turn, "player": names[1], "card": cards[1]}]
            state["history"]["once_per_game"][1 - me] = [state["cards"][cards[1]]["id"]]
            state["history"]["vstar_power"] = [index == me for index in range(2)]
            state["history"]["gx_attack"] = [index != me for index in range(2)]
            state["turn"]["extra_turn"] = True

        other = edited(game, change)
        self.check(other)
        found = rows(other.encode(me))
        waiting = [e["slot"] for e in found["entities"] if e["knocked_out"]]
        self.assertEqual(waiting, [0])
        columns = ("record", "side", "turn", "by_attack_damage", "type_fire", "type_water", "type_dragon")
        self.assertEqual(
            [
                tuple(h[c] for c in columns)
                for h in found["history"]
                if h["record"]
                in ("knocked_out", "played", "once_per_game", "vstar_power_used", "gx_attack_used")
            ],
            [
                ("knocked_out", "own", turn - 1, True, True, False, True),
                ("knocked_out", "own", turn, False, False, True, False),
                ("vstar_power_used", "own", 0, False, False, False, False),
                ("knocked_out", "opponent", turn, True, False, False, False),
                ("played", "opponent", turn, False, False, False, False),
                ("once_per_game", "opponent", 0, False, False, False, False),
                ("gx_attack_used", "opponent", 0, False, False, False, False),
            ],
        )

    def test_special_energies_in_random_games(self):
        cards, decks = with_special_energies()
        seen = set()
        for seed in range(6):
            game, chooser = ptcg_py.Game(cards, decks, seed), ptcg_py.RandomChooser(seed)
            while not game.done:
                self.check(game, cards)
                for e in rows(game.encode())["entities"]:
                    if e["energy_total"]:
                        seen |= {name for name in ("any", "colorless") if e[f"energy_{name}"]}
                game.step(chooser.choose(game.num_actions))
        self.assertEqual(seen, {"any", "colorless"})
        kinds = {cards.card(card)["kind"] for card in (101, 401)}
        self.assertEqual(kinds, {"basic_energy", "special_energy"})

    def test_fossils_and_lent_attacks_in_random_games(self):
        cards, decks = with_fossils()
        actions, fossils = set(), set()
        for seed in range(8):
            game, chooser = ptcg_py.Game(cards, decks, seed), ptcg_py.RandomChooser(seed)
            while not game.done:
                self.check(game, cards)
                found = rows(game.encode())
                number = cards.card_number(501)
                on_field = [e for e in found["entities"] if e["zone"] in ("active", "bench")]
                fossils |= {e["hp"] for e in on_field if e["card"] == number}
                actions |= {a["action"] for a in found["actions"]}
                game.step(chooser.choose(game.num_actions))
        self.assertEqual(fossils, {60})
        self.assertLessEqual({"DiscardFossil", "AttackOf", "BenchAttack"}, actions)

    def test_the_present_and_this_turn(self):
        """無作為な対戦の中で、足した配列の列がどれも使われ、辞書と同じになる（中身は `check` で比べる）。"""
        cards = with_trainers()
        seen = {name: set() for name in ("resolving", "attack_used", "stats")}
        for game in states(range(6), cards):
            for player in (0, 1):
                found = rows(game.encode(player))
                seen["resolving"] |= {(r["source"], r["user"]) for r in found["resolving"]}
                seen["attack_used"] |= {
                    h["index"] for h in found["history"] if h["record"] == "attack_used"
                }
                seen["stats"] |= {p["known"] for p in found["pokemon"]}
        self.assertEqual(seen["resolving"], {("Trainer", "own"), ("Trainer", "opponent")})
        self.assertTrue(seen["attack_used"])
        self.assertEqual(seen["stats"], {False, True})

    def test_picks_in_an_effect(self):
        """山札から 1 枚選んだところ。選んだカードは選ぶ人にだけ見え、相手には数だけが見える。"""
        for game in states(range(20)):
            if not game.done and game.decision()["kind"] == "EffectChoice" and game.turn > 2:
                break
        me = game.player
        view = game.observe(me)
        choices = [c["Card"] for c in view["decision"]["choices"] if c != "Done"]
        active = view["players"][me]["active"]["card"]["idx"]

        def change(state):
            effect = state["stack"]["progress"]["Waiting"]["Effect"]
            ask = effect["tasks"][-1]["Ask"]["kind"]["Cards"]
            ask["picked"] = [choices[0]]
            ask["picks"] = {"picked": 1, "min": 0, "max": 3}
            effect["vars"]["7"] = {"Pokemon": [state["players"][me]["active"]["id"]]}
            borrowed = {"card": 1, "attack": 1}
            effect["using"] = {"used": [borrowed], "before_change": 0, "next": None}

        other = edited(game, change)
        self.check(other)
        self.assertEqual(other.observe(me)["picked"]["cards"][0]["idx"], choices[0])
        self.assertEqual([c["idx"] for c in other.observe(me)["resolving"][0]["held"]], [active])
        [resolving] = rows(other.encode(me))["resolving"]
        using = (resolving["using_card"], resolving["using_attack"])
        self.assertEqual(using, (CARDS.card_number(1), 1))
        for player, picker, zones in ((me, "own", ["deck"]), (1 - me, "opponent", [])):
            found = rows(other.encode(player))
            top = found["globals"]
            self.assertEqual((top["effect_picker"], top["effect_picked"]), (picker, 1))
            self.assertEqual([e["zone"] for e in found["entities"] if e["picked"]], zones)
            self.assertEqual([e["zone"] for e in found["entities"] if e["held"]], ["active"])

    def test_conditions_stadium_and_tools(self):
        cards = with_trainers()
        game = self.main_phase(cards)
        turn, me = game.turn, game.player

        def change(state):
            own, rival = state["players"][me], state["players"][1 - me]
            own["active"]["damage"] = 3
            own["active"]["conditions"] = {
                "poisoned": {"counters": 2},
                "burned": {"counters": None},
                "exclusive": {"Paralyzed": {"since": turn - 1}},
            }
            rival["active"]["conditions"]["exclusive"] = {"ConfusedWith": {"counters": 8}}
            rival["bench"][0]["damage"] = 1
            stadium, tool, playing = (own["hand"].pop() for _ in range(3))
            own["stadium"] = stadium
            own["bench"][0]["tools"].append(tool)
            own["playing"].append(playing)
            state["cards"][stadium]["id"] = 301
            state["cards"][tool]["id"] = 302
            for card in (stadium, tool, playing):
                state["cards"][card]["known"] = [True, True]
            # 相手の手札と、自分のサイドの一部を知っている。
            for card in rival["hand"][-2:]:
                state["cards"][card]["known"][me] = True
            # この場面までに山札を見ていると、サイドはすべて分かっている。
            for slot, card in enumerate(own["prizes"]):
                state["cards"][card]["known"][me] = slot in (1, 2)
            # 自分の山札の、いちばん上と上から 3 枚目の位置を知っている。
            for card in (own["deck"][-1], own["deck"][-3]):
                state["cards"][card]["known"][me] = True
                state["cards"][card]["placed"] = [player == me for player in (0, 1)]
            # 自分の山札の下の 3 枚は、下の 3 枚だとだけ知っている。
            for card in own["deck"][:3]:
                state["cards"][card]["known"][me] = True
                state["cards"][card]["group"] = [int(player == me) for player in (0, 1)]
            rival["bench_capacity"] = 8
            state["turn"]["checkup"] = True
            state["turn"]["used"] |= {"retreat": True, "supporter": True, "stadium_effect": stadium}

        other = edited(game, change, cards)
        self.check(other, cards)
        found = rows(other.encode(me))
        entities, top = found["entities"], found["globals"]
        self.assertTrue(top["in_checkup"])
        self.assertEqual((top["own_bench_capacity"], top["opponent_bench_capacity"]), (5, 8))
        known = [(e["side"], e["slot"]) for e in entities if e["zone"] in ("hand", "prizes")]
        self.assertEqual(known.count(("opponent", -1)), 2)
        self.assertEqual(known.count(("own", -1)), 2)
        deck = {e["slot"] for e in entities if (e["side"], e["zone"]) == ("own", "deck")}
        self.assertLessEqual({0, 2}, deck)
        count = top["own_deck"]
        grouped = [
            (e["slot_min"], e["slot_max"])
            for e in entities
            if (e["side"], e["zone"], e["slot"]) == ("own", "deck", -1) and e["slot_min"] >= 0
        ]
        self.assertEqual(grouped, [(count - 3, count - 1)] * 3)
        active = entities[0]
        self.assertEqual((active["damage"], active["poison_counters"]), (30, 2))
        self.assertEqual((active["paralyzed"], active["paralyzed_turn"]), (True, turn - 1))
        confused = [(e["side"], e["confusion_counters"]) for e in entities if e["confused"]]
        self.assertEqual(confused, [("opponent", 8)])

    def test_sleep_keeps_how_many_coins_to_flip(self):
        game = self.main_phase()
        for exclusive, coins in (("Asleep", -1), ({"AsleepWith": {"coins": 2}}, 2)):

            def change(state, exclusive=exclusive):
                own = state["players"][game.player]["active"]
                own["conditions"] = {"poisoned": None, "burned": None, "exclusive": exclusive}

            other = edited(game, change)
            self.check(other)
            active = rows(other.encode(game.player))["entities"][0]
            self.assertEqual((active["asleep"], active["sleep_coins"]), (True, coins))

    def test_a_paired_stadium_has_two_rows(self):
        cards = with_trainers()
        game = self.main_phase(cards)
        me = game.player

        def change(state):
            own = state["players"][me]
            pair = [own["hand"].pop() for _ in range(2)]
            own["stadium"], own["stadium_partner"] = pair
            for card, card_id in zip(pair, (303, 304)):
                state["cards"][card] |= {"id": card_id, "known": [True, True]}

        other = edited(game, change, cards)
        self.check(other, cards)
        for player in (0, 1):
            entities = rows(other.encode(player))["entities"]
            stadium = [e for e in entities if e["zone"] == "stadium"]
            self.assertEqual([e["slot"] for e in stadium], [0, 1])
            self.assertNotEqual(stadium[0]["card"], stadium[1]["card"])

    def test_a_united_pokemon_has_a_row_for_each_card(self):
        cards = with_union()
        game = self.main_phase(cards)
        me = game.player

        def change(state):
            own = state["players"][me]
            active = own["active"]
            others = [own["hand"].pop() for _ in range(3)]
            own["discard"] += active["evolved_from"]
            active |= {"evolved_from": others, "united": True, "damage": 0}
            for card, card_id in zip([active["card"], *others], (501, 502, 503, 504)):
                state["cards"][card] |= {"id": card_id, "known": [True, True]}

        other = edited(game, change, cards)
        self.check(other, cards)
        for player in (0, 1):
            entities = rows(other.encode(player))["entities"]
            united = [e for e in entities if e["zone"] == "united_with"]
            self.assertEqual([e["slot"] for e in united], [0, 1, 2])
            self.assertEqual(len({e["card"] for e in united}), 3)

    def test_hand_limits_are_only_in_the_dictionary(self):
        """場のカードのために手札から出せないものは、辞書の観測にだけ出る。"""
        data = json.loads((DATA / "cards.json").read_text(encoding="utf-8"))
        ability = {
            "name": "架空の特性",
            "text": "このポケモンがバトル場にいるかぎり、相手は手札からグッズを出して使えない。",
        }
        for card in data["cards"]:
            if card["kind"] == "pokemon":
                card["abilities"] = [ability]
        cards = ptcg_py.CardDb.from_json(json.dumps(data))
        game = self.main_phase(cards)
        for player in (0, 1):
            seen = game.observe(player)
            for owner in (0, 1):
                active = seen["players"][1 - owner]["active"]["card"]
                expected = {
                    "effect": passive({"CannotPlay": "item"}, {"Players": "Own"}),
                    "period": "WhileInPlay",
                    "source": {"Ability": active["id"]},
                    "card": active,
                }
                self.assertEqual(seen["players"][owner]["hand_limits"], [expected])
                self.assertEqual(seen["players"][owner]["effects"], [])
        self.check(game, cards)


    def test_known_prizes_do_not_tell_their_order(self):
        """自分のサイドの中身を知っていても、どの位置に何があるかは、配列に出ない。"""
        found = 0
        for game in states(range(8)):
            if game.done:
                continue
            me = game.player
            known = game.observe(me)["players"][me]["prizes"]["known"]
            if not known:
                continue
            found += 1
            prizes = [
                e
                for e in rows(game.encode())["entities"]
                if (e["side"], e["zone"]) == ("own", "prizes")
            ]
            self.assertEqual(len(prizes), len(known))
            self.assertEqual({(e["slot"], e["slot_min"], e["slot_max"]) for e in prizes}, {(-1, -1, -1)})

            def reverse(state, me=me):
                state["players"][me]["prizes"].reverse()

            self.assertEqual(tables(edited(game, reverse).encode(me)), tables(game.encode()))
        self.assertGreater(found, 0)


class Cards(unittest.TestCase):
    def test_the_table_matches_the_card_data(self):
        table = CARDS.features()
        names = [column["name"] for column in SCHEMA["tables"]["cards"]]
        ids = CARDS.card_ids().tolist()
        self.assertEqual(table.shape, (len(CARDS) + 1, len(names)))
        self.assertEqual(ids, [0, *sorted(ids[1:])])
        self.assertEqual(set(table.tolist()[0]), {0})
        self.assertIsNone(CARDS.card_number(999))
        words = SCHEMA["vocabularies"]
        by_id = {}
        for number, row in enumerate(table.tolist()[1:], 1):
            self.assertEqual(CARDS.card_number(ids[number]), number)
            card, row = CARDS.card(ids[number]), dict(zip(names, row))
            by_id[card["id"]] = row
            self.assertEqual(words["card_kind"][row["kind"]], card["kind"])
            self.assertEqual(words["trainer"][row["trainer"]], card.get("trainer", "none"))
            self.assertEqual(words["stage"][row["stage"]], card.get("stage", "none"))
            self.assertEqual(words["energy_type"][row["type"]], card.get("type", "none"))
            self.assertEqual(
                words["energy_type"][row["second_type"]], card.get("second_type", "none")
            )
            self.assertEqual(row["ancient_trait"], int("ancient_trait" in card))
            for name in ("hp", "retreat", "prizes"):
                self.assertEqual(row[name], card.get(name, 0))
            for name in ("weakness", "resistance"):
                printed = card.get(name) or {"type": "none"}
                self.assertEqual(words["energy_type"][row[f"{name}_type"]], printed["type"])
                for part in ("times", "plus", "minus"):
                    self.assertEqual(row.get(f"{name}_{part}", 0), printed.get(part, 0))
            attacks = card.get("attacks", [])
            self.assertEqual(row["attack_count"], len(attacks))
            for i, attack in enumerate(attacks):
                cost = {
                    kind: row[f"attack{i}_cost_{kind}"]
                    for kind in words["energy_type"][1:]
                    if row[f"attack{i}_cost_{kind}"]
                }
                self.assertEqual(cost, {k: attack["cost"].count(k) for k in attack["cost"]})
                self.assertEqual(row[f"attack{i}_damage"], attack["damage"]["base"])
                mark = words["damage_mark"][row[f"attack{i}_damage_mark"]]
                self.assertEqual(mark, attack["damage"]["mark"] or "none")
            self.assertEqual(row["supported"], CARDS.is_supported(card["id"]))
            self.assertEqual(row["has_text"], bool(card.get("text")) or "ancient_trait" in card)
        self.assertEqual(by_id[2]["evolves_from"], by_id[1]["name"])
        self.assertEqual(by_id[1]["evolves_from"], 0)

    def test_tags_owners_and_abilities(self):
        data = json.loads((DATA / "cards.json").read_text(encoding="utf-8"))
        data["cards"][0] |= {"name": "Nのヒノコグマ", "tags": ["ex", "rule_box"]}
        data["cards"][0]["abilities"] = [{"name": "架空の特性", "text": "架空の効果。"}]
        data["cards"][1]["evolves_from"] = "Nのヒノコグマ"
        cards = ptcg_py.CardDb.from_json(json.dumps(data))
        names = [column["name"] for column in SCHEMA["tables"]["cards"]]
        row = dict(zip(names, cards.features().tolist()[1]))
        tags = {name for name, value in row.items() if name.startswith("tag_") and value}
        self.assertEqual(tags, {"tag_ex", "tag_rule_box"})
        self.assertEqual(SCHEMA["vocabularies"]["owner"][row["owner"]], "N")
        self.assertEqual((row["ability_count"], row["attack_count"]), (1, 2))
        self.assertTrue(row["has_text"])


class Batches(unittest.TestCase):
    def test_rows_of_each_game_are_between_the_offsets(self):
        env = ptcg_py.VecEnv(CARDS, DECKS, 5, 3, encode=True)
        batches = [env.current(), env.reset(4)]
        batches += [env.step(env.random_actions()) for _ in range(150)]
        self.assertTrue(any(batch.finished for batch in batches))
        for batch in batches[-60:]:
            batch = env.step(env.random_actions())
            encoded = batch.encoded
            self.assertEqual(encoded.globals.shape, (5, len(SCHEMA["tables"]["globals"])))
            for i in range(5):
                game = env.game(i)
                self.assertEqual(rows(encoded, i), rows(game.encode()))
                self.assertEqual(len(rows(encoded, i)["actions"]), batch.num_actions[i])
            for table, offsets in RAGGED.items():
                values, offsets = getattr(encoded, table), getattr(encoded, offsets).tolist()
                self.assertEqual((offsets[0], offsets[-1]), (0, len(values)))
                self.assertEqual(values.shape[1], len(SCHEMA["tables"][table]))
                counts = [end - start for start, end in zip(offsets, offsets[1:])]
                for width in (None, max(counts) + 3):
                    padded, mask = encoded.padded(table, width)
                    width = width or max(*counts, 1)
                    self.assertEqual(padded.shape, (5, width, values.shape[1]))
                    self.assertEqual(
                        mask.tolist(), [[j < count for j in range(width)] for count in counts]
                    )
                    # 行を指す列は、0 番の行と取り違えないよう -1 で埋める。
                    filler = [c["padding"] for c in SCHEMA["tables"][table]]
                    flat, padded = values.tolist(), padded.tolist()
                    for i, count in enumerate(counts):
                        empty = [filler] * (width - count)
                        self.assertEqual(padded[i], flat[offsets[i] : offsets[i + 1]] + empty)

    def test_a_width_that_is_too_small_is_an_error(self):
        encoded = new_game(1).encode()
        for call in (
            lambda: encoded.padded("actions", 1),
            lambda: encoded.padded("actions", 0),
            lambda: encoded.padded("actions", 2**62),
            lambda: encoded.padded("globals"),
        ):
            with self.assertRaises(ValueError):
                call()
        encoded.action_offsets[1] = 99
        with self.assertRaises(ValueError):
            encoded.padded("actions")

    def test_encoding_is_off_unless_asked_for(self):
        env = ptcg_py.VecEnv(CARDS, DECKS, 2, 0)
        self.assertIsNone(env.current().encoded)
        self.assertIsNone(env.step(env.random_actions()).encoded)

    def test_arrays_do_not_depend_on_the_thread_count(self):
        def run(num_threads):
            env = ptcg_py.VecEnv(CARDS, DECKS, 7, 5, num_threads=num_threads, encode=True)
            return [tables(env.step(env.random_actions()).encoded) for _ in range(120)]

        expected = run(1)
        for num_threads in (2, 4):
            self.assertEqual(run(num_threads), expected)

    @unittest.skipIf(numpy is None, "numpy が無い")
    def test_arrays_work_with_numpy(self):
        env = ptcg_py.VecEnv(CARDS, DECKS, 3, 0, encode=True)
        encoded = env.current().encoded
        for table, offsets in RAGGED.items():
            array = numpy.asarray(getattr(encoded, table))
            # 受けている効果のように 0 行でも、列の数は変わらない。
            self.assertEqual((array.dtype.name, array.shape[1:]), ("int32", (len(SCHEMA["tables"][table]),)))
            self.assertEqual(numpy.asarray(getattr(encoded, offsets)).dtype.name, "int64")
        padded, mask = map(numpy.asarray, encoded.padded("effects"))
        self.assertEqual((padded.shape[:2], mask.dtype.name, mask.any()), ((3, 1), "bool", False))


class Example(unittest.TestCase):
    @unittest.skipIf(numpy is None, "numpy が無い")
    def test_the_example_plays_with_a_scoring_function(self):
        import importlib.util

        path = HERE.parent / "examples" / "score_actions.py"
        spec = importlib.util.spec_from_file_location("score_actions", path)
        example = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(example)
        self.assertEqual(len(example.play(CARDS, DECKS, seed=0, num_envs=4, steps=50)), 4)


class Schema(unittest.TestCase):
    def test_the_schema_describes_every_column(self):
        self.assertEqual(SCHEMA["version"], ptcg_py.ENCODING_VERSION)
        self.assertEqual(set(SCHEMA["tables"]), {"globals", "cards", *RAGGED})
        for columns in SCHEMA["tables"].values():
            for column in columns:
                self.assertTrue(column["description"])
                self.assertEqual(column["padding"], -1 if column["meaning"] == "entity" else 0)
                self.assertEqual(column["vocabulary"] is not None, column["meaning"] == "category")


if __name__ == "__main__":
    unittest.main()
