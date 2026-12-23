"""無作為な対戦の速さを、`Game` と、スレッドの数を変えた `VecEnv` で測る。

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


def run_vec(cards, decks, seed, games, num_envs, num_threads):
    """判断の数をそろえて測る。終わっていない対戦の判断も数える。"""
    env = ptcg_py.VecEnv(cards, decks, num_envs, seed, num_threads=num_threads)
    finished = steps = 0
    while finished < games:
        finished += len(env.step(env.random_actions()).finished)
        steps += 1
    return finished, steps * num_envs


def measure(name, run, *args):
    wall, cpu = time.perf_counter(), time.process_time()
    games, decisions = run(*args)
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
        name = f"VecEnv {threads} スレッド"
        measure(name, run_vec, cards, decks, args.seed, args.games, args.envs, threads)


if __name__ == "__main__":
    main()
