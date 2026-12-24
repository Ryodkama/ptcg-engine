"""見えない情報を使わない探索で、単純な相手と対戦する例。

使い方: python search_play.py cards.json deck.txt [deck.txt ...] [--games 100] [--worlds 16]
    [--opponent random|first]

numpy が要る。探索は、選べる行動ごとに、見えないカードを仮定で埋めた対戦を最後まで無作為に進め、勝率が
最も高い行動を選ぶ（flat Monte Carlo）。相手のデッキは知らず、渡したデッキのどれかとだけ考える。

API の使い方を見せるための例で、強くはない。無作為に選ぶ相手にはよく勝つが、いつも最初の行動を選ぶ相手
（`--opponent first`）とは五分に近い。先を無作為に進めて比べるので、相手がまともに打つと外れやすい。
"""

import argparse
import math
import time

import numpy as np
import ptcg_py

DISCOUNT = 0.995
"""判断 1 回ごとに、勝ちの点に掛ける割引。"""


def fits(info, deck):
    """相手のデッキが `deck` でも、今まで見えたものと合うか。"""
    try:
        info.determinize(deck, 0)
    except ptcg_py.DeckMismatchError:
        return False
    return True


def search(info, decks, worlds, seed, num_threads=None):
    """行動の番号を選ぶ。

    本物の `Game` は受け取らない。`Game.copy` を進めると、見えない情報を使うことになるため。
    """
    if info.num_actions == 1:
        return 0
    possible = [deck for deck in decks if fits(info, deck)]
    games = info.determinize_many(possible, worlds, seed, num_threads=num_threads)
    # どの行動も同じ仮定の組で試し、仮定の当たり外れの差を減らす。
    actions = np.arange(info.num_actions)
    games = games.select(np.repeat(np.arange(worlds), len(actions)))
    games.step(np.tile(actions, worlds))
    # コインと山札の切り方も、`rollout` が対戦ごとに決め直す。
    games.rollout(seed)
    decisions = np.asarray(games.decisions)
    won = np.asarray(games.rewards)[:, info.player] > 0
    # 早い勝ちほど高くする。負けは割り引かない。遅い負けを高くすると、何度でも使える特性で引き延ばす。
    # 同じ点なら短い方にする。
    scores = won * DISCOUNT ** (decisions - decisions.min()) - 1e-6 * decisions
    return int(scores.reshape(worlds, -1).mean(0).argmax())


def play(cards, decks, seed, game_index, worlds, num_threads=None, opponent="random"):
    """探索する側の結果（`"win"`、`"loss"`、`"undecided"`）と、探索した回数と時間。"""
    # 続く 2 つの対戦で、同じデッキとシードのまま、受け持つ側を入れ替える。
    matchup = ptcg_py.Matchup(seed, game_index // 2, len(decks))
    searcher = game_index % 2
    game = ptcg_py.Game(cards, [decks[i] for i in matchup.decks], matchup.seed)
    chooser = ptcg_py.RandomChooser(seed, game_index)
    moves, seconds = 0, 0.0
    while not game.done:
        if game.player != searcher:
            game.step(0 if opponent == "first" else chooser.choose(game.num_actions))
            continue
        start = time.perf_counter()
        info = game.information_set()
        move = search(info, decks, worlds, chooser.choose(2**63), num_threads)
        if info.num_actions > 1:
            seconds += time.perf_counter() - start
            moves += 1
        game.step(move)
    winner = game.outcome.winner
    result = "undecided" if winner is None else "win" if winner == searcher else "loss"
    return result, moves, seconds


def interval(rate, games):
    """勝率の 95% の信頼区間（ウィルソンの式）。"""
    z = 1.96
    center = rate + z * z / (2 * games)
    margin = z * math.sqrt(rate * (1 - rate) / games + (z / (2 * games)) ** 2)
    scale = 1 + z * z / games
    return (center - margin) / scale, (center + margin) / scale


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("cards")
    parser.add_argument("decks", nargs="+")
    parser.add_argument("--seed", type=int, default=0)
    parser.add_argument("--games", type=int, default=100)
    parser.add_argument("--worlds", type=int, default=16, help="仮定の数")
    parser.add_argument("--opponent", choices=["random", "first"], default="random")
    parser.add_argument("--threads", type=int)
    args = parser.parse_args()

    cards = ptcg_py.CardDb.load(args.cards)
    decks = [ptcg_py.read_deck(path) for path in args.decks]
    results = [
        play(cards, decks, args.seed, index, args.worlds, args.threads, args.opponent)
        for index in range(args.games)
    ]
    ends, moves, seconds = zip(*results)
    moves, seconds = sum(moves), sum(seconds)
    wins, losses, undecided = map(ends.count, ("win", "loss", "undecided"))
    print(f"{args.games} 対戦：勝ち {wins}、負け {losses}、引き分けか打ち切り {undecided}")
    low, high = interval(wins / args.games, args.games)
    print(f"勝った割合 {wins / args.games:.1%}（95% の信頼区間 {low:.1%}〜{high:.1%}）")
    print(f"探索 1 回あたり {seconds / max(moves, 1) * 1000:.1f} ms（{moves} 回）")


if __name__ == "__main__":
    main()
