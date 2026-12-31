"""数の配列を読みもどし、辞書の観測と比べられる形にする。

どちらも、カードを ID と、場所（どちらのプレイヤーの、どの領域の、何番目か）で表す。
"""

import json

import ptcg_py

SCHEMA = ptcg_py.encoding_schema()
VOCABULARIES = SCHEMA["vocabularies"]
RAGGED = {
    "entities": "entity_offsets",
    "pokemon": "pokemon_offsets",
    "effects": "effect_offsets",
    "resolving": "resolving_offsets",
    "history": "history_offsets",
    "actions": "action_offsets",
}


PURPOSE = (
    "decision_purpose",
    "decision_purpose_amount",
    "decision_purpose_second",
    "decision_purpose_third",
    "decision_remaining",
)
THIS_TURN = (
    "healed",
    "moved_from_bench",
    "moved_from_bench_last_turn",
    "retreated",
    "tool_attached_from_hand",
)


def tables(encoded):
    """配列の中身を、名前ごとの一覧にする。"""
    names = ("globals", *RAGGED, *RAGGED.values())
    return {name: getattr(encoded, name).tolist() for name in names}


def rows(encoded, index=0):
    """`index` 番目の観測の行。語彙の番号は名前に、0 番の「無し」は None にする。"""

    def named(table, row):
        columns = SCHEMA["tables"][table]
        assert len(row) == len(columns)
        result = {}
        for column, value in zip(columns, row):
            if column["meaning"] == "category":
                value = VOCABULARIES[column["vocabulary"]][value] if value else None
            elif column["meaning"] == "flag":
                assert value in (0, 1)
                value = bool(value)
            result[column["name"]] = value
        return result

    found = {"globals": named("globals", encoded.globals.tolist()[index])}
    for table, offsets in RAGGED.items():
        start, end = getattr(encoded, offsets).tolist()[index:][:2]
        values = getattr(encoded, table).tolist()[start:end]
        found[table] = [named(table, row) for row in values]
    return found


def decode(cards, encoded, index=0):
    """配列だけから、`expected` と同じ形を作る。"""
    ids = cards.card_ids().tolist()
    found = rows(encoded, index)
    top, entities = found["globals"], found["entities"]

    def path(row):
        if row == -1:
            return None
        entity = entities[row]
        holder = path(entity["holder"])
        return (holder or entity["side"], entity["zone"], entity["slot"], ids[entity["card"]])

    def inside(side, zone, holder=-1):
        return [
            ids[e["card"]]
            for e in entities
            if (e["side"], e["zone"], e["holder"]) == (side, zone, holder)
        ]

    def hidden(side, zone):
        if (side, zone) == ("own", "hand"):
            return inside(side, zone)
        here = [e for e in entities if (e["side"], e["zone"]) == (side, zone)]
        return [((e["slot"], e["slot_min"], e["slot_max"]), ids[e["card"]]) for e in here]

    def effects(side, pokemon):
        return [
            {
                "name": e["effect"],
                "amount": e["amount"],
                "attack_card": ids[e["attack_card"]],
                "signature": e["signature"],
                "period": (e["period"], e["turns_left"]),
                "source": (e["source"], ids[e["source_card"]]),
                "user": e["user"],
                "while_user_active": e["while_user_active"],
                "is_ability": e["is_ability"],
            }
            for e in found["effects"]
            if (e["side"], e["pokemon"]) == (side, pokemon)
        ]

    def marked(name):
        return sorted(path(row) for row, e in enumerate(entities) if e[name])

    def stats(row):
        now = found["pokemon"][row]
        return {
            "this_turn": tuple(now[name] for name in THIS_TURN),
            "attack_damage_taken": now["attack_damage_taken"],
            "damaged_in_active": now["damaged_in_active"],
            "stats": now["known"]
            and {
                "max_hp": now["max_hp"],
                "retreat": now["retreat"],
                "attack_costs": [now[f"attack{i}_cost"] for i in range(4)],
                "weakness": tuple(now[f"weakness_{k}"] for k in ("type", "times", "plus")),
                "resistance": tuple(now[f"resistance_{k}"] for k in ("type", "minus")),
                "types": {t for t in VOCABULARIES["energy_type"][1:] if now[f"type_{t}"]},
                "active": (now["abilities_active"], now["tools_active"]),
            },
        }

    def pokemon(row):
        e = entities[row]
        exclusive = [name for name in ("asleep", "paralyzed", "confused") if e[name]]
        assert len(exclusive) <= 1
        return {
            "id": ids[e["card"]] or None,
            "evolved_from": inside(e["side"], "evolved_from", row),
            "united_with": inside(e["side"], "united_with", row),
            "energies": inside(e["side"], "energy", row),
            "tools": inside(e["side"], "tool", row),
            "hp": e["hp"],
            "damage": e["damage"],
            "entered": (e["entered_turn"], e["entered_this_turn"]),
            "poisoned": (e["poisoned"], e["poison_counters"]),
            "burned": (e["burned"], e["burn_counters"]),
            "exclusive": (
                *exclusive,
                e["paralyzed_turn"],
                e["confusion_counters"],
                e["sleep_coins"],
            ),
            "knocked_out": e["knocked_out"],
            "energy_counts": {
                name: e[f"energy_{name}"]
                for name in (*VOCABULARIES["energy_type"][1:], "any", "total")
                if e[f"energy_{name}"]
            },
            "effects": effects(e["side"], row),
            **stats(row),
        }

    def player(side):
        field = {"active": [], "bench": []}
        for row, e in enumerate(entities):
            if e["side"] == side and e["zone"] in field:
                assert e["slot"] == len(field[e["zone"]])
                field[e["zone"]].append(pokemon(row))
        assert top[f"{side}_bench"] == len(field["bench"])
        discard = inside(side, "discard")
        assert top[f"{side}_discard"] == len(discard)
        lost_zone = inside(side, "lost_zone")
        assert top[f"{side}_lost_zone"] == len(lost_zone)
        return {
            **field,
            "bench_capacity": top[f"{side}_bench_capacity"],
            "discard": discard,
            "lost_zone": lost_zone,
            **{zone: (top[f"{side}_{zone}"], hidden(side, zone)) for zone in ("hand", "deck", "prizes")},
            "stadium": inside(side, "stadium"),
            "playing": inside(side, "playing"),
            "setup": (top[f"{side}_has_basic"], top[f"{side}_mulligans"]),
            "effects": effects(side, -1),
            "history": [
                {
                    "record": h["record"],
                    "card": ids[h["card"]],
                    "turn": h["turn"],
                    "by_attack_damage": h["by_attack_damage"],
                    "types": {t for t in VOCABULARIES["energy_type"][1:] if h[f"type_{t}"]},
                    "used": (path(h["pokemon"]), h["index"], ids[h["attack_card"]], h["by_gx_effect"]),
                }
                for h in found["history"]
                if h["side"] == side
            ],
        }

    used = ("energy_attached", "retreated", "supporter_played", "stadium_played")
    decision = None
    if top["decision"]:
        numbers = ("decision_number", "picked", "min_picks", "max_picks")
        decision = {
            "kind": top["decision"],
            "detail": (top["decision_prompt"], top["decision_reason"], top["decision_timing"]),
            "numbers": tuple(top[name] for name in numbers),
            "source": (path(top["decision_source"]), ids[top["decision_source_card"]]),
            "purpose": tuple(top[name] for name in PURPOSE),
            "actions": [
                {
                    "kind": a["action"],
                    "cards": [path(a["source"]), path(a["target"])],
                    "ids": [ids[a["source_card"]], ids[a["target_card"]]],
                    "number": a["number"],
                    "purpose": a["purpose"],
                }
                for a in found["actions"]
            ],
        }
    else:
        assert not found["actions"]
    assert len(found["pokemon"]) == sum(e["zone"] in ("active", "bench") for e in entities)
    return {
        "turn": (
            top["turn"],
            top["turn_side"],
            top["first_side"],
            top["in_checkup"],
            top["extra_turn"],
        ),
        "used": [top[name] for name in used],
        "stadium_effect": (top["stadium_effect_used"], ids[top["stadium_effect_card"]]),
        "stadium_turned": top["stadium_turned"],
        "tiebreaks": top["tiebreaks"],
        "own": player("own"),
        "opponent": player("opponent"),
        "decision": decision,
        "resolving": [
            (
                r["source"],
                ids[r["source_card"]],
                path(r["card"]),
                r["attack"],
                (ids[r["using_card"]], r["using_attack"]),
                r["user"],
            )
            for r in found["resolving"]
        ],
        "picking": (top["effect_picker"], top["effect_picked"]),
        "first_attack": top["first_attack"],
        "picked": marked("picked"),
        "held": marked("held"),
    }


def provided_types(provides):
    """`Provides` が数えられる列。"""
    if provides == "all_types":
        return ["any"]
    types = next(iter(provides.values()))
    return types if isinstance(types, list) else [types]


def printed_hp(card):
    """ポケモンか、場に出した化石の HP。"""
    return card.get("fossil", card)["hp"]


def expected(cards, observation):
    """辞書の観測から、`decode` が返すはずの形を作る。"""
    me = observation["me"]
    turn = observation["turn"]
    number = turn["number"] if turn else 0
    paths = {}

    def side(player):
        return None if player is None else "own" if player == me else "opponent"

    def place(cards, where, zone, slots=None):
        for slot, card in enumerate(cards):
            slot = slots[card["idx"]] if slots else slot
            paths[card["idx"]] = (where, zone, slot, card["id"])
        return [card["id"] for card in cards]

    def effect(view):
        content = view["effect"]
        if "recipients" in content:
            inner, prefix = content["effect"], ""
        elif "Ability" in content:
            inner, prefix = content["Ability"]["effect"], ""
        elif "Listener" in content:
            inner, prefix = content["Listener"]["when"], "on:"
        else:
            inner, prefix = content["Continuous"], ""
        name, detail = split(inner)
        amount = next((detail[key] for key in ("amount", "count", "value", "units", "attack") if key in detail), 0)
        if name in ("ConditionCounters", "AttackDamage", "AttackDamageOf"):
            amount = next(iter(detail["change"].values()))
        if "size" in detail:
            amount = next(iter(detail["size"].values()))
        # どのカードかは、`signature` で見分ける。
        if name in (
            "NegateToolsExcept",
            "TurnContinuesAfter",
            "TurnContinuesOnEvolvingInto",
            "EvolvesFromHandHealingAs",
            "DiscardedByOwnTrainer",
        ):
            amount = 0
        attack_card = 0
        if name in ("CannotUseAttackOf", "OnlyAttackOf"):
            attack_card = detail["card"]
        elif name == "AttackDamageOf":
            attack_card = detail["attack"]["card"]
        kind, period = split(view["period"])
        source, card = split(view["source"])
        return {
            "name": prefix + name,
            "amount": amount if isinstance(amount, int) else 0,
            "attack_card": attack_card,
            "signature": signature(content),
            "period": (kind, period["value"] - number if period else 0),
            "source": (source, card["value"]),
            "user": side(view.get("user")),
            "while_user_active": view.get("while_user_active", False),
            "is_ability": "Ability" in content,
        }

    def now(view):
        turn, stats = view["this_turn"], view["stats"]
        result = {
            "this_turn": tuple(turn.get(name, False) for name in THIS_TURN),
            "attack_damage_taken": turn["attack_damage_taken"] * 10,
            "damaged_in_active": turn.get("damaged_in_active", False),
            "stats": False,
        }
        if stats:
            weakness = stats["weakness"] or {"type": None}
            resistance = stats["resistance"] or {"type": None, "minus": 0}
            costs = list(stats["attack_costs"])
            result["stats"] = {
                "max_hp": stats["max_hp"],
                # 化石は、にげるためのエネルギーを持たない。
                "retreat": stats["retreat_cost"] or 0,
                "attack_costs": costs + [-1] * (4 - len(costs)),
                "weakness": (weakness["type"], weakness.get("times", 0), weakness.get("plus", 0)),
                "resistance": (resistance["type"], resistance["minus"]),
                "types": set(stats["types"]),
                "active": (stats["abilities_active"], stats["tools_active"]),
            }
        return result

    def pokemon(view, where, zone, slot):
        card = view["card"]
        path = (where, zone, slot, card["id"] if card else 0)
        if card:
            paths[card["idx"]] = path
        conditions = view["conditions"]
        counters = {}
        for name in ("poisoned", "burned"):
            inflicted = conditions[name] or {"counters": None}
            count = inflicted["counters"]
            counters[name] = (conditions[name] is not None, -1 if count is None else count)
        exclusive, detail = split(conditions["exclusive"]) if conditions["exclusive"] else (None, {})
        counts = {}
        for energy in view["provided"]:
            for kind in provided_types(energy["provides"]):
                counts[kind] = counts.get(kind, 0) + energy["units"]
            counts["total"] = counts.get("total", 0) + energy["units"]
        entered = view["entered_turn"]
        return {
            "id": card and card["id"],
            "evolved_from": place(view["evolved_from"], path, "evolved_from"),
            "united_with": place(view.get("united_with", []), path, "united_with"),
            "energies": place(view["energies"], path, "energy"),
            "tools": place(view["tools"], path, "tool"),
            "hp": printed_hp(cards.card(card["id"])) if card else 0,
            "damage": view["damage_counters"] * 10,
            "entered": (entered or 0, entered is not None and entered == number),
            **counters,
            "exclusive": (
                *([exclusive.removesuffix("With").lower()] if exclusive else []),
                detail.get("since", 0),
                detail.get("counters", -1),
                detail.get("coins", -1),
            ),
            "knocked_out": view["knocked_out"],
            "energy_counts": counts,
            "effects": [effect(e) for e in view["effects"]],
            **now(view),
        }

    def player(view, where):
        def hidden(zone):
            known, count = view[zone]["known"], view[zone]["count"]
            if (where, zone) == ("own", "hand"):
                return count, place(known, where, zone)
            slots = {card["idx"]: -1 for card in known}
            slots |= {p["card"]["idx"]: p["from_top"] for p in view[zone]["positions"]}
            ranges = {idx: (slot, slot, slot) for idx, slot in slots.items()}
            for group in view[zone]["groups"]:
                places = (-1, min(group["from_top"]), max(group["from_top"]))
                ranges |= {card["idx"]: places for card in group["cards"]}
            known = sorted(known, key=lambda card: (card["id"], ranges[card["idx"]]))
            return count, [
                (ranges[card["idx"]], card_id)
                for card, card_id in zip(known, place(known, where, zone, slots))
            ]

        def used(record, turn, use, index):
            return {
                "record": record,
                "card": use["card"],
                "turn": turn,
                "by_attack_damage": False,
                "types": set(),
                "used": (paths.get(use["pokemon"]), index, use.get("of", 0), use.get("by_gx_effect", False)),
            }

        active = [view["active"]] if view["active"] else []
        setup = view["setup"]
        return {
            "active": [pokemon(p, where, "active", 0) for p in active],
            "bench": [pokemon(p, where, "bench", i) for i, p in enumerate(view["bench"])],
            "bench_capacity": view["bench_capacity"],
            "discard": place(view["discard"], where, "discard"),
            "lost_zone": place(view["lost_zone"], where, "lost_zone"),
            "hand": hidden("hand"),
            "deck": hidden("deck"),
            "prizes": hidden("prizes"),
            "stadium": place(
                [view[k] for k in ("stadium", "stadium_partner") if view.get(k)], where, "stadium"
            ),
            "playing": place(view["playing"], where, "playing"),
            "setup": ({None: None, False: "no", True: "yes"}[setup["has_basic"]], setup["mulligans"]),
            "effects": [effect(e) for e in view["effects"]],
            "history": [
                {
                    "record": "knocked_out",
                    "card": k["card"],
                    "turn": k["turn"],
                    "by_attack_damage": k["by_attack_damage"],
                    "types": set(k["types"]),
                    "used": (None, -1, 0, False),
                }
                for k in view["knock_outs"]
            ]
            + [
                {
                    "record": "played",
                    "card": card,
                    "turn": number,
                    "by_attack_damage": False,
                    "types": set(),
                    "used": (None, -1, 0, False),
                }
                for card in view["played"]
            ]
            + [used("ability_used", number, u, u["ability"]) for u in view["used_abilities"]]
            + [
                used("earlier_attack_used", u["turn"], u, u["attack"])
                for u in view.get("earlier_attacks", [])
            ]
            + [used("attack_used", u["turn"], u, u["attack"]) for u in [view["last_attack"]] if u]
            + [
                {
                    "record": "once_per_game",
                    "card": card,
                    "turn": 0,
                    "by_attack_damage": False,
                    "types": set(),
                    "used": (None, -1, 0, False),
                }
                for card in view["once_per_game"]
            ]
            + [
                {
                    "record": "vstar_power_used",
                    "card": 0,
                    "turn": 0,
                    "by_attack_damage": False,
                    "types": set(),
                    "used": (None, -1, 0, False),
                }
            ]
            * view["vstar_power_used"]
            + [
                {
                    "record": "gx_attack_used",
                    "card": 0,
                    "turn": 0,
                    "by_attack_damage": False,
                    "types": set(),
                    "used": (None, -1, 0, False),
                }
            ]
            * view["gx_attack_used"],
        }

    first, second = observation["players"]
    own, opponent = (first, second) if me == "P0" else (second, first)
    own, opponent = player(own, "own"), player(opponent, "opponent")
    used = turn["used"] if turn else {}
    stadium = used.get("stadium_effect")
    result = {
        "turn": (0, None, None, False, False),
        "used": [used.get(k, False) for k in ("attach_energy", "retreat", "supporter", "stadium")],
        "stadium_effect": (stadium is not None, paths.get(stadium, (0,))[-1]),
        "stadium_turned": any(p.get("stadium_turned", False) for p in (first, second)),
        "tiebreaks": observation["tiebreaks"],
        "own": own,
        "opponent": opponent,
        "decision": None,
        "resolving": [
            (
                *next(iter(r["source"].items())),
                r["card"] and paths[r["card"]["idx"]],
                -1 if r["attack"] is None else r["attack"],
                (r["using"]["card"], r["using"]["attack"]) if r["using"] else (0, -1),
                side(r["user"]),
            )
            for r in observation["resolving"]
        ],
        "picking": (None, 0),
        "first_attack": observation["first_attack"],
        "picked": [],
        "held": sorted({paths[c["idx"]] for r in observation["resolving"] for c in r["held"]}),
    }
    if observation["picked"]:
        picked = observation["picked"]
        result["picking"] = (side(picked["player"]), picked["count"])
        result["picked"] = sorted(paths[c["idx"]] for c in picked["cards"])
    if turn:
        rival = {"P0": "P1", "P1": "P0"}[turn["first"]]
        current = turn["first"] if number % 2 else rival
        result["turn"] = (
            number,
            side(current),
            side(turn["first"]),
            turn["checkup"],
            turn.get("extra_turn", False),
        )
    if observation["decision"]:
        active = next((p for p in paths.values() if p[:2] == ("own", "active")), None)
        stadium = next((p for p in paths.values() if p[1] == "stadium"), None)
        result["decision"] = decision(observation["decision"], paths, active, stadium)
        view = observation["purpose"]
        result["decision"]["purpose"] = purpose(view)
        actions = result["decision"]["actions"]
        each = (view and view["by_choice"]) or [None] * len(actions)
        for one, use in zip(actions, each, strict=True):
            one["purpose"] = use
    return result


def purpose(view):
    if view is None:
        return (None, -1, None, None, -1)
    first = view["uses"][0]
    names = [used["purpose"] for used in view["uses"]] + [None] * 2
    amount, remaining = (-1 if n is None else n for n in (first["amount"], view["remaining"]))
    return (names[0], amount, names[1], names[2], remaining)


def decision(view, paths, active, stadium):
    kind, detail = split(view["kind"])
    prompt, option = split(detail["prompt"]) if "prompt" in detail else (None, {})
    count = {**detail, **option}
    number = count.get("count", count.get("max", count.get("cost", count.get("round", 0))))
    source = paths.get(detail.get("source", detail.get("card")))
    picks = view["picks"]

    def action(choice):
        name, fields = split(choice)
        order = ("card", "energy", "tool", "pokemon", "of", "target", "to")
        cards = [paths[fields[key]] for key in order if fields.get(key) is not None]
        value = next((fields[key] for key in ("attack", "ability", "value") if key in fields), -1)
        if name == "HandSign":
            value = ("Rock", "Scissors", "Paper").index(value)
        elif name == "Card":
            cards, value = [paths[value]], -1
        elif name in ("Retreat", "Attack"):
            cards = [active]
        elif name == "UseStadium":
            cards = [stadium]
        cards += [None] * (2 - len(cards))
        ids = [card[-1] if card else 0 for card in cards]
        return {"kind": name, "cards": cards, "ids": ids, "number": value}

    return {
        "kind": kind,
        "detail": (prompt, detail.get("reason"), detail.get("timing")),
        "numbers": (number, picks["picked"], picks["min"], picks["max"]),
        "source": (source, source[-1] if source else 0),
        "actions": [action(choice) for choice in view["choices"]],
    }


def split(value):
    """名前だけか、名前と中身の値を、名前と中身の辞書に分ける。"""
    if isinstance(value, str):
        return value, {}
    ((name, detail),) = value.items()
    return name, detail if isinstance(detail, dict) else {"value": detail}


def signature(effect):
    """効果の中身の JSON の FNV-1a を、31 ビットに縮めたもの。"""
    value = 0xCBF29CE484222325
    for byte in json.dumps(effect, ensure_ascii=False, separators=(",", ":")).encode():
        value = (value ^ byte) * 0x100000001B3 % 2**64
    return (value ^ value >> 32) & 0x7FFFFFFF
