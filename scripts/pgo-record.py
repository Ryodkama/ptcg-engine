"""PGO の記録のために、`ptcg_py` の主な使い方で対戦を進める。`pgo-build.sh` から呼ぶ。

使い方: python pgo-record.py cards.json deck.txt [deck.txt ...]

記録に無い処理は、めったに通らないものとして遅い形にビルドされる。学習、探索、観測を読む使い方を 1 通り行う。
"""

import sys

import ptcg_py

ENVS = 64
SEED = 7


def train(cards, decks, games):
    """学習と同じく、数の配列にした観測を作りながら進める。"""
    # スレッドが 1 つなら、記録の回数を数え落とさない。
    env = ptcg_py.VecEnv(cards, decks, ENVS, SEED, num_threads=1, encode=True)
    finished = 0
    while finished < games:
        finished += len(env.step(env.random_actions()).finished)


def read(cards, decks, games):
    """観測と出来事を、辞書と JSON で読み、探索の前の複製もしながら進める。"""
    for index in range(games):
        matchup = ptcg_py.Matchup(SEED, index, len(decks))
        game = ptcg_py.Game(cards, [decks[i] for i in matchup.decks], matchup.seed)
        game.record_events()
        chooser = ptcg_py.RandomChooser(SEED, index)
        while not game.done:
            player = game.player
            game.observe(player)
            game.observe_json(player)
            game.decision()
            game.copy()
            game.information_set()
            game.step(chooser.choose(game.num_actions))
            for player in (0, 1):
                game.take_events(player)


def search(cards, decks, games, worlds):
    """見えないカードを仮定で埋め、先を無作為に進める。"""
    for index in range(games):
        matchup = ptcg_py.Matchup(SEED, index, len(decks))
        game = ptcg_py.Game(cards, [decks[i] for i in matchup.decks], matchup.seed)
        chooser = ptcg_py.RandomChooser(SEED, index)
        while not game.done:
            if game.decisions % 20 == 10 and game.decision()["kind"] == "MainAction":
                deck = decks[matchup.decks[1 - game.player]]
                info = game.information_set()
                batch = info.determinize_many([deck], worlds, SEED, num_threads=1)
                batch = batch.select(range(worlds))
                batch.encode()
                batch.action_keys()
                batch.step([0] * worlds)
                batch.rollout(SEED)
            game.step(chooser.choose(game.num_actions))


def main():
    cards = ptcg_py.CardDb.load(sys.argv[1])
    decks = [ptcg_py.read_deck(path) for path in sys.argv[2:]]
    train(cards, decks, 400)
    read(cards, decks, 20)
    search(cards, decks, 20, 16)


if __name__ == "__main__":
    main()
