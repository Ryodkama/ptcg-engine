# ptcg-engine

ポケモンカードゲームの対戦を、公式ルールに沿って進める Rust 製のシミュレーターです。強化学習や探索で大量の対戦を回すことと、対戦画面やサーバーのルール処理に使うことを目的にしています。

## できること

- 対戦の準備から決着までを、1 つずつの判断に分けて進める
- プレイヤーごとに、見えるカードだけの情報（観測）と、選べる行動の一覧を返す
- 同じシードと同じ選択から、どの OS でも同じ対戦を再現する
- 対戦を途中で複製、保存、再開し、終わった対戦を 1 手ずつ見る
- 見えないカードを仮定で埋めて、先の展開を探索する
- コマンド、Python、Rust、C から使う

使えるカードはエクストラレギュレーションまでの 22,064 枚のうち 22,061 枚です（2026-12-31 時点）。使えない 3 枚の理由は[カードの設計書](docs/design-cards.md)にあります。殿堂レギュレーションだけで使えるカードは[対象外](docs/analysis/09-hall-of-fame.md)です。

カードのデータと画像は、このリポジトリに入っていません。[手順](docs/guide/card-data.md)に沿って、各自の手元で用意します。

## すぐに試す

[mise](https://mise.jdx.dev/) と C のコンパイラーが要ります。コンパイラーは、macOS なら `xcode-select --install`、Ubuntu なら `build-essential`、Windows なら Visual Studio Build Tools の C++ で入ります。

次のコマンドを実行します。カードのデータが無くても、架空のカードで動きます。

```sh
git clone https://github.com/Ryodkama/ptcg-engine.git
cd ptcg-engine
mise trust && mise install     # Rust、Python などを入れる
mise run build                 # bin/ptcg-cli を作る
bin/ptcg-cli random --games 200 --seed 1
```

無作為に選ぶ対戦を 200 回行い、勝敗と速さを表示します。

端末で人が遊べる例もあります。使える入力は `help` で表示します。

```sh
mise exec -- cargo run -p ptcg-api --example json_table
```

## 使い方の資料

初めて使うときは「対戦の進み方」を読んでから、使う言語の資料に進んでください。

| 資料 | 内容 |
| --- | --- |
| [対戦の進み方](docs/guide/concepts.md) | 判断と行動、観測、シード、従うルール、保存。どの言語でも共通の考え方 |
| [カードのデータの用意](docs/guide/card-data.md) | 実際のカードで対戦するためのデータとデッキのファイル |
| [コマンド](docs/guide/cli.md) | 無作為な対戦、デッキの確認、カードの定義の表示、対戦の再生 |
| [Python](docs/guide/python.md) | 強化学習の環境、並列の対戦、探索 |
| [Rust](docs/guide/rust.md) | 対戦を進める API と、画面やサーバーへの組み込み |
| [C](docs/guide/c.md) | C ABI と、ほかの言語からの呼び出し |
| [開発の手引き](docs/guide/development.md) | 環境の用意、確認の仕方、カードの追加、コードの構成 |

## 設計の資料

| 資料 | 内容 |
| --- | --- |
| [design.md](docs/design.md) | 全体の設計、公式ルールとの対応、決めたこと |
| [design-decisions.md](docs/design-decisions.md) | 判断、選択肢、見えない情報、探索 |
| [design-effects.md](docs/design-effects.md) | ワザ、ダメージ計算、特性などの効果の仕組み |
| [design-cards.md](docs/design-cards.md) | カードのデータと効果の登録 |
| [design-runtime.md](docs/design-runtime.md) | 保存と再生、対戦の実行、性能 |
| [rust-guidelines.md](docs/rust-guidelines.md) | Rust の書き方の指針 |
| [analysis/](docs/analysis/) | 公式ルールと、作り直す前のエンジンの分析 |
