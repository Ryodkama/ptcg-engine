# コマンド（ptcg-cli）

`mise run build` で `bin/ptcg-cli` ができます。ここでは主な使い方を示します。すべての指定は `bin/ptcg-cli <コマンド> --help` で確かめてください。

| コマンド | 内容 |
| --- | --- |
| `random` | 無作為に選ぶ対戦を回す |
| `deck check` | デッキが対戦に使えるかを確かめる |
| `cards coverage` | 使えるカードの数と、対応していない効果文を見る |
| `cards explain` | 1 枚のカードの定義を見る |
| `replay check` | 対戦の記録を再生し、同じ対戦になるかを確かめる |
| `replay view` | 対戦の記録を、1 手ずつ見る HTML か JSON にする |
| `bench` | 速さを測る |

`deck` と `cards` のコマンドは、指定が無ければ `data/cards.json` を読みます。`random`、`replay`、`bench` は、指定が無ければ架空のカードを使います。実際のカードを使うときは `--cards data/cards.json` を付けてください。

## 無作為な対戦を回す

```sh
bin/ptcg-cli random --games 1000 --seed 1 \
  --cards data/cards.json \
  --deck data/decks/a.txt --deck data/decks/b.txt
```

- 対戦ごとに、渡したデッキから両者のデッキを無作為に選びます。
- `--deck` を省くと、使えるポケモンと基本エネルギーだけでデッキを無作為に組みます。トレーナーズと特殊エネルギーは入りません。
- 最後に、勝敗、1 秒あたりの対戦数、結果の要約を表示します。`--deck` を 2 つ以上渡すと、デッキの組み合わせごとの勝敗も出ます。同じ条件なら、結果の要約は同じ値になります。変更の前後で対戦の結果が変わっていないかを確かめるときに使えます。
- 打ち切った対戦が 1 つでもあれば、コマンドは失敗で終わります。

問題のあった対戦だけをやり直すには、対戦の番号を指定します。`--cards`、`--deck`、`--max-decisions` は元のコマンドと同じものを付けてください。打ち切った対戦があると、付ける引数が最後に表示されます。

```sh
bin/ptcg-cli random --seed 1 --start 123 --games 1
```

## 対戦を 1 手ずつ見る

記録を残し、HTML にしてブラウザで開きます。

```sh
bin/ptcg-cli random --games 3 --seed 1 --replays games.jsonl
bin/ptcg-cli replay view games.jsonl --line 1 --player 0 --out game.html
```

- `--player 0` は、プレイヤー 0 に見えるものだけを出します。両者の手札や山札の並びも見るときは、代わりに `--full` を付けます。
- 実際のカードの対戦を記録したときは、`replay` にも `--cards data/cards.json` を付けます。記録と HTML にはカードのデータが入るので、Git の対象外の `data/` に書き出してください。

## カードの定義を見る

```sh
bin/ptcg-cli cards explain ゲコガシラ
```

カードの ID か名前を渡します。HP やワザなどの基本データと、効果文をエンジンがどう解釈しているかを表示します。カードの動きが効果文と違うように見えるときは、まずここを確かめてください。

## 速さを測る

```sh
bin/ptcg-cli bench
```

1 秒あたりの対戦数と、状態の複製や観測などにかかる時間を表示します。測り方と、これまでに測った値は[設計書の 4 章](../design-runtime.md)にあります。
