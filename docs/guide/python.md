# Python から使う

`ptcg_py` は、強化学習と探索のためのモジュールです。Python 3.11 以降で動きます。

先に[対戦の進み方](concepts.md)を読むと、用語が分かりやすくなります。関数と引数の一覧は [ptcg_py.pyi](../../crates/ptcg-py/ptcg_py.pyi) にあります。

## 入れる

リポジトリの一番上で実行します。

```sh
mise install
mise exec -- python -m venv .venv
source .venv/bin/activate
mise exec -- maturin develop --release --manifest-path crates/ptcg-py/Cargo.toml
```

別の環境に入れるときは、wheel を作ります。

```sh
mise exec -- maturin build --release --manifest-path crates/ptcg-py/Cargo.toml --out dist
```

学習や探索でたくさんの対戦を回すなら、より速い wheel を作れます。実際に対戦を進めて記録を取り、その記録を使ってビルドし直すので、2 回分のビルドの時間がかかります。

```sh
mise run build:pgo
```

`target/pgo/dist` に `ptcg_py` の wheel と `ptcg-cli` ができます。対戦の結果はふだんのビルドと変わりません。`data/` に実際のカードとデッキがあれば、その対戦を記録します。注意することと測った値は[設計書の 4.8](../design-runtime.md)にあります。

## 1 つの対戦を進める

リポジトリに入っている架空のカードで動く例です。

```python
import ptcg_py

DATA = "crates/ptcg-py/tests/data"
cards = ptcg_py.CardDb.load(f"{DATA}/cards.json")
decks = [ptcg_py.read_deck(f"{DATA}/{name}.txt") for name in ("fire", "water")]

game = ptcg_py.Game(cards, decks, seed=1)
while not game.done:
    decision = game.decision()                      # 誰が、何を選ぶか
    observation = game.observe(decision["player"])  # そのプレイヤーに見えるもの
    action = 0                                      # ここで方策が番号を選ぶ
    game.step(action)

print(game.outcome.kind, game.outcome.winner, game.turn)
```

- `decision["actions"]` に、選べる行動の説明が番号の順に並びます。`step` には、この番号を渡します。
- `game.num_actions` は、選べる行動の数です。
- `game.outcome.rewards` は、プレイヤーごとの報酬です。

実際のカードを使うときは、`data/cards.json` と自分のデッキのファイルを読み込みます（[カードのデータの用意](card-data.md)）。

## たくさんの対戦を並列に進める

学習には `VecEnv` を使います。終わった対戦は自動で次の対戦に替わります。ここから先の例には NumPy が要ります（`python -m pip install numpy`）。

```python
import numpy as np
import ptcg_py

DATA = "crates/ptcg-py/tests/data"
cards = ptcg_py.CardDb.load(f"{DATA}/cards.json")
decks = [ptcg_py.read_deck(f"{DATA}/{name}.txt") for name in ("fire", "water")]

env = ptcg_py.VecEnv(cards, decks, num_envs=64, seed=0, encode=True)
batch = env.current()
finished = 0
while finished < 100:
    players = np.asarray(batch.players)       # 対戦ごとの、答えるプレイヤー
    entities = np.asarray(batch.encoded.entities)  # 観測の配列
    actions = np.zeros(len(env), dtype=np.int64)   # ここで方策が番号を選ぶ
    batch = env.step(actions)
    finished += len(batch.finished)
```

- `VecEnv` の `decks` は候補の一覧です。対戦ごとに両者のデッキを無作為に選ぶので、同じデッキどうしにもなります。選ばれたデッキの番号は `env.deck_indices(i)` で分かります。
- 2 人の対戦なので、答えるプレイヤーは対戦ごとに違います。`batch.players` で確かめてください。
- `batch.dones[i]` が真のとき、`batch.rewards[i]` は終わった対戦の報酬、`batch.players[i]` は次の対戦のものです。
- `encode=True` を付けると、観測と行動を数の配列にした `batch.encoded` が入ります。配列の列の意味は `ptcg_py.encoding_schema()` で確かめられます。
- `ENCODING_VERSION` が変わると、列の並びか意味が変わっています。前のバージョンで学習した重みは使えません。
- `OUTCOME_ABORTED` は、判断の数の上限で打ち切った対戦です。学習では、決着ではなく打ち切り（truncated）として扱ってください。

## 見えない情報を使わずに探索する

`Game.copy` で複製した対戦には、相手の手札や山札の並びが入っています。そのまま先を読むと、見えない情報を使うことになります。探索には `information_set` を使ってください。

```python
import numpy as np
import ptcg_py

DATA = "crates/ptcg-py/tests/data"
cards = ptcg_py.CardDb.load(f"{DATA}/cards.json")
decks = [ptcg_py.read_deck(f"{DATA}/{name}.txt") for name in ("fire", "water")]
game = ptcg_py.Game(cards, decks, seed=1)

info = game.information_set()          # 今答えるプレイヤーに見えるものだけ
opponent = decks[1 - info.player]      # 相手のデッキの仮定
worlds = 16
actions = range(info.num_actions)

games = info.determinize_many([opponent], worlds, seed=0)              # 仮定を 16 通り作る
games = games.select(np.repeat(range(worlds), len(actions)))          # 行動ごとに複製する
games.step(np.tile(actions, worlds))                                   # それぞれの行動を行う
games.rollout(seed=0)                                                  # 最後まで無作為に進める

rewards = np.asarray(games.rewards)[:, info.player].reshape(worlds, -1)
game.step(int(rewards.mean(axis=0).argmax()))
```

仮定した対戦で選べる行動は元の対戦と番号の順まで同じです。選んだ番号を、そのまま元の対戦に渡せます。

対戦の中で繰り返し探索するときは、`determinize_many` と `rollout` の `seed` を判断ごとに変えてください。同じ値を使い続けると、似た割り当てと同じコインが繰り返され、結果が偏ります。

失敗したときは、次の例外が起きます。

| 例外 | 起きるとき |
| --- | --- |
| `HiddenChoiceError`、`HiddenCardInEffectError` | 相手が答える判断の間に、`information_set(player)` で自分に見えるものを取り出そうとした。次の自分の判断まで待つ |
| `DeckMismatchError` | `determinize_many` などに渡したデッキが、これまでに見えたカードと合わない |
| `DeckError` | 渡したデッキが、デッキの条件に合わない |

## 例

`crates/ptcg-py/examples/` にあります。どれも、カードのファイルとデッキのファイルを引数に渡します。

| ファイル | 内容 |
| --- | --- |
| `random_play.py` | `Game` と `VecEnv` で無作為な対戦を回す最小の例 |
| `score_actions.py` | 観測の配列から行動に点を付けて選ぶ例 |
| `search_play.py` | 見えない情報を使わない探索で対戦する例 |
| `bench.py`、`bench_search.py` | 速さの計測 |

```sh
python crates/ptcg-py/examples/random_play.py \
  crates/ptcg-py/tests/data/cards.json \
  crates/ptcg-py/tests/data/fire.txt crates/ptcg-py/tests/data/water.txt
```

## 注意すること

- 1 つの `Game`、`VecEnv`、`GameBatch` を、複数のスレッドから同時に使えません。
- 複数のプロセスで使うときは、`fork` ではなく `spawn` で起動してください。
- `Game.save` で保存した対戦を読めるのは、保存したときと同じバージョンのエンジンと、同じカードの定義を使うときだけです。
