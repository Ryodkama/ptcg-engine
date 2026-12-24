"""無作為に選ぶ対戦を、`Game` と `VecEnv` で回す最小の例。

ptcg-cli random と同じシードなら、同じ対戦になる。

使い方: python random_play.py cards.json deck.txt [deck.txt ...] [--games 100] [--envs 64]
"""

import argparse

import ptcg_py


def play_one(cards, decks, seed, game_index):
    """1 つの対戦を、判断の説明を出しながら進める。"""
    matchup = ptcg_py.Matchup(seed, game_index, len(decks))
    game = ptcg_py.Game(cards, [decks[i] for i in matchup.decks], matchup.seed)
    chooser = ptcg_py.RandomChooser(seed, game_index)
    while not game.done:
        decision = game.decision()
        # 方策は、答えるプレイヤーに見えるものだけから選ぶ。
        observation = game.observe(decision["player"])
        assert observation["decision"] is not None
        action = chooser.choose(game.num_actions)
        if game.decisions < 10:
            print(f"P{decision['player']} {decision['kind']}: {decision['actions'][action]['text']}")
        game.step(action)
    print(game)


def play_many(cards, decks, seed, games, num_envs):
    """`games` 対戦を並列に進め、結果を番号の順に返す。"""
    env = ptcg_py.VecEnv(cards, decks, num_envs, seed)
    results = {}
    while len(results) < games:
        batch = env.step(env.random_actions())
        # 早く終わった対戦だけを数えると偏るので、番号で区切る。
        results.update((g.game_index, g) for g in batch.finished if g.game_index < games)
    return [results[i] for i in range(games)]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("cards")
    parser.add_argument("decks", nargs="+")
    parser.add_argument("--seed", type=int, default=0)
    parser.add_argument("--games", type=int, default=100)
    parser.add_argument("--envs", type=int, default=64)
    args = parser.parse_args()

    cards = ptcg_py.CardDb.load(args.cards)
    decks = [ptcg_py.read_deck(path) for path in args.decks]
    play_one(cards, decks, args.seed, 0)
    results = play_many(cards, decks, args.seed, args.games, args.envs)
    wins = [sum(g.outcome.winner == player for g in results) for player in (0, 1)]
    turns = sum(g.turns for g in results) / len(results)
    print(f"{len(results)} 対戦、勝ち {wins}、平均の番の数 {turns:.2f}")


if __name__ == "__main__":
    main()
