"""無作為な対戦の速さを、`Game` と、スレッドの数を変えた `VecEnv` で測る。

`VecEnv` は、観測を作らない場合、数の配列にする場合（`encode=True`）、辞書を Python で数の列にする場合を比べる。

使い方: python bench.py cards.json deck.txt [deck.txt ...] [--games 1000] [--envs 256] [--threads 1 2 4]

CPU 時間も出す。ほかのプログラムが動いていて実時間がぶれるときは、CPU 時間で比べる。
"""

import argparse
import time

import ptcg_py


def run_games(cards, decks, seed, games):
    decisions = 0
    for index in range(games):
        matchup = ptcg_py.Matchup(seed, index, len(decks))
        game = ptcg_py.Game(cards, [decks[i] for i in matchup.decks], matchup.seed)
        chooser = ptcg_py.RandomChooser(seed, index)
        while not game.done:
            game.step(chooser.choose(game.num_actions))
        decisions += game.decisions
    return games, decisions


def run_vec(cards, decks, seed, games, num_envs, num_threads, read=None, **options):
    """判断の数をそろえて測る。終わっていない対戦の判断も数える。"""
    env = ptcg_py.VecEnv(cards, decks, num_envs, seed, num_threads=num_threads, **options)
    finished = steps = 0
    while finished < games:
        finished += len(env.step(env.random_actions()).finished)
        steps += 1
        if read:
            for i in range(num_envs):
                read(env.observe(i))
    return finished, steps * num_envs


ZONES = ["active", "bench", "hand", "deck", "prizes", "discard", "playing"]


def rows_from_dict(observation):
    """観測の辞書を、カードと行動の行にする。`encode` の一部の列だけを、同じ考え方で作る。"""
    me = int(observation["me"][1])
    entities, row_of = [], {}

    def add(card, side, zone, slot, holder=-1, **values):
        if card:
            row_of[card["idx"]] = len(entities)
        card_id = card["id"] if card else 0
        entities.append([card_id, side, zone, slot, holder, *values.values()])

    for side, player in enumerate((observation["players"][me], observation["players"][1 - me])):
        for zone, name in enumerate(ZONES):
            cards = player[name]
            if name in ("active", "bench"):
                for slot, pokemon in enumerate([cards] if name == "active" else cards):
                    if pokemon is None:
                        continue
                    row = len(entities)
                    damage = pokemon["damage_counters"]
                    add(pokemon["card"], side, zone, slot, damage=damage, turn=pokemon["entered_turn"])
                    for part, key in enumerate(("evolved_from", "energies", "tools"), len(ZONES)):
                        for i, card in enumerate(pokemon[key]):
                            add(card, side, part, i, row)
                continue
            for slot, card in enumerate(cards if isinstance(cards, list) else cards["known"]):
                add(card, side, zone, slot)
    actions = []
    for choice in observation["decision"]["choices"]:
        ((kind, value),) = choice.items() if isinstance(choice, dict) else ((choice, {}),)
        if isinstance(value, dict):
            actions.append([kind, *(row_of.get(card, -1) for card in value.values())])
        else:
            actions.append([kind, row_of.get(value, -1) if kind == "Card" else value])
    return entities, actions


def measure(name, run, *args, **options):
    wall, cpu = time.perf_counter(), time.process_time()
    games, decisions = run(*args, **options)
    wall, cpu = time.perf_counter() - wall, time.process_time() - cpu
    print(
        f"{name:16} {games / wall:8.1f} 対戦/秒 {decisions / wall:9.0f} 判断/秒"
        f"  CPU {cpu / decisions * 1e6:6.2f} μs/判断",
        flush=True,
    )


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("cards")
    parser.add_argument("decks", nargs="+")
    parser.add_argument("--seed", type=int, default=0)
    parser.add_argument("--games", type=int, default=1000)
    parser.add_argument("--envs", type=int, default=256)
    parser.add_argument("--threads", type=int, nargs="+", default=[1, 2, 4, 8])
    args = parser.parse_args()

    cards = ptcg_py.CardDb.load(args.cards)
    decks = [ptcg_py.read_deck(path) for path in args.decks]
    measure("Game", run_games, cards, decks, args.seed, args.games)
    for threads in args.threads:
        run = (run_vec, cards, decks, args.seed, args.games, args.envs, threads)
        measure(f"VecEnv {threads} スレッド", *run)
        measure("  数の配列", *run, encode=True)
        if threads == 1:
            # 辞書は 1 つのスレッドでしか作れないので、少ない対戦で測る。
            run = (*run[:4], max(args.games // 10, 1), *run[5:])
            measure("  辞書", *run, read=lambda observation: None)
            measure("  辞書から数の列", *run, read=rows_from_dict)


if __name__ == "__main__":
    main()
