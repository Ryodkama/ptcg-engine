"""数の配列を、乱数の重みの小さな点数の式に通して行動を選ぶ例。学習はしない。

使い方: python score_actions.py cards.json deck.txt [deck.txt ...] [--envs 64] [--steps 200]

numpy が要る。式の形は、行動の数が判断ごとに違うときの、よくある方策の形にしてある。
"""

import argparse

import numpy as np
import ptcg_py

SCHEMA = ptcg_py.encoding_schema()
SIZE = 16


def column(table, name):
    """列の名前から番号を引く。番号を直に書くと、形の版が上がったときに気付けない。"""
    return [c["name"] for c in SCHEMA["tables"][table]].index(name)


class Scorer:
    """行動ごとの点数と、対戦ごとの価値。"""

    def __init__(self, cards, rng):
        def weights(*shape):
            return rng.normal(0, 1 / np.sqrt(shape[0]), shape).astype(np.float32)

        def width(table):
            return len(SCHEMA["tables"][table])

        # カードの性質から作るベクトル。学ぶ埋め込みや、効果文の埋め込みに替えられる。
        features = np.log1p(np.asarray(cards.features()).astype(np.float32))
        self.cards = features @ weights(features.shape[1], SIZE)
        # ほかの列は、本来は意味（number、category など）ごとに分けて扱う。
        self.entity = weights(width("entities"), SIZE)
        self.globals = weights(width("globals"), SIZE)
        self.action = weights(width("actions"), SIZE)
        self.kinds = weights(len(SCHEMA["vocabularies"]["action"]), SIZE)
        self.value = weights(SIZE, 1)

    def __call__(self, encoded):
        """`(点数[n, 幅], マスク[n, 幅], 価値[n])`。"""
        # 0 番の行を「無し」にして、-1 の参照も同じ式で引けるようにする。
        entities, mask = map(np.asarray, encoded.padded("entities"))
        tokens = squash(entities) @ self.entity + self.cards[entities[..., column("entities", "card")]]
        tokens = np.tanh(tokens) * mask[..., None]
        pooled = tokens.sum(1) / np.maximum(mask.sum(1, keepdims=True), 1)
        state = np.tanh(squash(np.asarray(encoded.globals)) @ self.globals + pooled)
        tokens = np.concatenate([np.zeros_like(tokens[:, :1]), tokens], axis=1)

        actions, mask = map(np.asarray, encoded.padded("actions"))
        env = np.arange(len(actions))[:, None]
        source = tokens[env, actions[..., column("actions", "source")] + 1]
        target = tokens[env, actions[..., column("actions", "target")] + 1]
        kinds = self.kinds[actions[..., column("actions", "action")]]
        rows = np.tanh(squash(actions) @ self.action + kinds + source + target)
        scores = np.einsum("naf,nf->na", rows, state)
        return np.where(mask, scores, -np.inf), mask, (state @ self.value)[:, 0]


def squash(values):
    """大きさの違う数を、近い大きさにそろえる。"""
    values = values.astype(np.float32)
    return np.sign(values) * np.log1p(np.abs(values))


def play(cards, decks, seed, num_envs, steps):
    """点数の高い行動ほど選ばれやすいように選んで進め、最後の価値を返す。"""
    rng = np.random.default_rng(seed)
    scorer = Scorer(cards, rng)
    env = ptcg_py.VecEnv(cards, decks, num_envs, seed, encode=True)
    batch = env.current()
    finished = 0
    for _ in range(steps):
        scores, _, _ = scorer(batch.encoded)
        # 点数にガンベル分布の乱数を足して最大を選ぶと、softmax の確率で選ぶのと同じになる。
        # 選べない行動の点数は -∞ なので、選ばれない。
        batch = env.step(np.argmax(scores + rng.gumbel(size=scores.shape), axis=1))
        finished += len(batch.finished)
    print(f"{num_envs * steps} 回の判断、{finished} 対戦が終わった")
    return scorer(batch.encoded)[2]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("cards")
    parser.add_argument("decks", nargs="+")
    parser.add_argument("--seed", type=int, default=0)
    parser.add_argument("--envs", type=int, default=64)
    parser.add_argument("--steps", type=int, default=200)
    args = parser.parse_args()

    cards = ptcg_py.CardDb.load(args.cards)
    decks = [ptcg_py.read_deck(path) for path in args.decks]
    play(cards, decks, args.seed, args.envs, args.steps)


if __name__ == "__main__":
    main()
