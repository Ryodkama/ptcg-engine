"""探索で使う処理の時間を測る。

使い方: python bench_search.py cards.json deck.txt [deck.txt ...] [--count 1024] [--threads 1 2 4 8]
"""

import argparse
import statistics
import time

import ptcg_py


def positions(cards, decks, count):
    """無作為な対戦の途中の、番の中の判断と、相手のデッキ。"""
    found = []
    index = 0
    while len(found) < count:
        matchup = ptcg_py.Matchup(1, index, len(decks))
        game = ptcg_py.Game(cards, [decks[i] for i in matchup.decks], matchup.seed)
        chooser = ptcg_py.RandomChooser(1, index)
        while not game.done and not (game.turn >= 6 and game.decision()["kind"] == "MainAction"):
            game.step(chooser.choose(game.num_actions))
        if not game.done:
            found.append((game, decks[matchup.decks[1 - game.player]]))
        index += 1
    return found


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("cards")
    parser.add_argument("decks", nargs="+")
    parser.add_argument("--count", type=int, default=1024)
    parser.add_argument("--positions", type=int, default=8)
    parser.add_argument("--threads", type=int, nargs="+", default=[1, 2, 4, 8])
    args = parser.parse_args()

    cards = ptcg_py.CardDb.load(args.cards)
    decks = [ptcg_py.read_deck(path) for path in args.decks]
    found = positions(cards, decks, args.positions)

    def measure(run):
        """`(実時間, CPU 時間)` の中央値。対戦 1 つあたりの µs。`run` の結果も返す。"""
        times, results = [], []
        for game, deck in found:
            wall, cpu = time.perf_counter(), time.process_time()
            results.append(run(game, deck))
            times.append((time.perf_counter() - wall, time.process_time() - cpu))
        return [statistics.median(t) * 1e6 for t in zip(*times)], results

    (wall, _), infos = measure(lambda game, _: game.information_set())
    print(f"information_set {wall:.1f} µs")
    for threads in args.threads:
        print(f"{threads} スレッド（対戦 1 つあたりの、実時間 / CPU 時間 µs）")
        batches = []

        def show(name, run):
            (wall, cpu), results = measure(run)
            print(f"  {name:16} {wall / args.count:8.2f} / {cpu / args.count:8.2f}", flush=True)
            return results

        jobs = {id(game): info for (game, _), info in zip(found, infos)}
        batches = show(
            "determinize_many",
            lambda game, deck: jobs[id(game)].determinize_many(
                [deck], args.count, 0, num_threads=threads
            ),
        )
        jobs = {id(game): batch for (game, _), batch in zip(found, batches)}
        show("select（複製）", lambda game, _: jobs[id(game)].select(range(args.count)))
        show("encode", lambda game, _: jobs[id(game)].encode())
        show("action_keys", lambda game, _: jobs[id(game)].action_keys())
        show("step", lambda game, _: jobs[id(game)].step([0] * args.count))
        show("rollout", lambda game, _: jobs[id(game)].rollout(0))


if __name__ == "__main__":
    main()
