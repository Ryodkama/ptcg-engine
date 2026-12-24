"""`ptcg-cli random` の「結果の要約」と同じ値を、Python から回した対戦で求める。"""

import struct

import ptcg_py


def digest(results):
    """`(番号, 結果, 番の数, 判断の数)` の列の FNV-1a。"""
    value = 0xCBF29CE484222325
    for index, outcome, turns, decisions in results:
        end = {"win": outcome.winner, "draw": 2}.get(outcome.kind, 3)
        for byte in struct.pack("<QBII", index, end, turns, decisions):
            value = (value ^ byte) * 0x100000001B3 % 2**64
    return f"{value:016x}"


def play_games(cards, decks, seed, games):
    """`Game` で 1 対戦ずつ回す。"""
    for index in range(games):
        matchup = ptcg_py.Matchup(seed, index, len(decks))
        game = ptcg_py.Game(cards, [decks[i] for i in matchup.decks], matchup.seed)
        chooser = ptcg_py.RandomChooser(seed, index)
        while not game.done:
            game.step(chooser.choose(game.num_actions))
        yield index, game.outcome, game.turn, game.decisions


def play_vec(cards, decks, seed, games, num_envs, num_threads=None):
    """`VecEnv` で並列に回し、番号の順に返す。"""
    env = ptcg_py.VecEnv(cards, decks, num_envs, seed, num_threads=num_threads)
    results = {}
    # 無作為な対戦は、長くても数百判断で終わる。番号を誤ると終わらないので、上限を設ける。
    for _ in range(1000 * (games // num_envs + 2)):
        if len(results) == games:
            break
        for g in env.step(env.random_actions()).finished:
            if g.game_index < games:
                results[g.game_index] = (g.game_index, g.outcome, g.turns, g.decisions)
    missing = [index for index in range(games) if index not in results]
    assert not missing, f"始まらないか終わらない対戦がある: {missing}"
    return [results[index] for index in range(games)]
