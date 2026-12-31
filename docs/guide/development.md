# 開発の手引き

ptcg-engine を変更する人のための資料です。守ることは [CLAUDE.md](../../CLAUDE.md) に、設計は [design.md](../design.md) にあります。

## 環境の用意

[mise](https://mise.jdx.dev/) が Rust、Python、静的解析のツールを決まったバージョンで入れます。

```sh
mise trust && mise install
mise run setup      # Git のフックとコミットのひな形を有効にする
```

macOS で C のコンパイルに失敗するときは、環境変数 `SDKROOT` が古い場所を指していないかを確かめてください。

## 確認の仕方

| コマンド | 内容 |
| --- | --- |
| `mise run fmt` | Rust と TOML を整形する |
| `mise run check` | 静的解析、整形の確認、clippy、Rust のテスト |
| `mise run py:test` | Python のテスト |
| `mise run ffi:test` | C の例のビルドと実行 |
| `mise run build:pgo` | 対戦の記録で最適化した `ptcg-cli` と Python の wheel を作る |

CI は `check`、`py:test`、`ffi:test` と、コミットの件名の検査を行います。

`mise run check` は、脆弱性の情報を取得するためにネットワークにつながります。

ルールや速さに関わる変更では、変更の前後で `bin/ptcg-cli random` の「結果の要約」を比べます。結果を変えないはずの変更なら、同じ値になります。比べる前に、変更の前後それぞれで `mise run build` をやり直し、`--cards`、`--deck`、`--seed`、`--games` をそろえてください。`--deck` を省いたデッキにはトレーナーズと特殊エネルギーが入らないので、効果に関わる変更では、そのカードを入れたデッキを渡します。

## コードの構成

| 場所 | 内容 |
| --- | --- |
| `crates/ptcg-engine` | 対戦の状態、進行、効果の仕組み、ルール。特定のカードの処理は置かない |
| `crates/ptcg-cards` | カードのデータの読み込みと、カードの効果 |
| `crates/ptcg-api` | 画面やサーバー向けの API、再生の記録、JSON の形 |
| `crates/ptcg-cli` | コマンド |
| `crates/ptcg-py` | Python のモジュール |
| `crates/ptcg-ffi` | C のライブラリ |
| `tools/carddata` | 公式のデータからカードのデータを作る |
| `tools/assemble` | 効果文からカードの効果を組み立てる |
| `tools/diff-harness` | 互換モードの結果が cabt Engine と同じになるかを確かめる（[説明](../../tools/diff-harness/README.md)） |

## カードの効果の仕組み

効果はカードごとに書かず、公式の効果文から組み立てます。同じ文のワザはどのカードでも同じ効果になります。

`tools/assemble` が効果文を句に分けて効果を組み立て、`crates/ptcg-cards/src/generated/` に Rust のコードとして書き出します。書き出したコードは手で直しません。

## 新しいカードに対応する

1. カードのデータを取り直し、`data/cards.json` を作り直します（[カードのデータの用意](card-data.md)）。索引に無いカードを取る手順も飛ばさないでください。次の手順は `data/cards.json` にある効果文だけからコードを作り直すので、足りないカードの効果が消えます。`carddata` が表示する、読めなかったカードの一覧も確かめます。
2. 効果を組み立て直します。

   ```sh
   mise exec -- cargo run --release -p assemble -- generate --cards data/cards.json
   ```

   `git diff` で、意図しない効果が消えていないかを見ます。

3. 対応していない効果文を確かめます。

   ```sh
   mise run build && bin/ptcg-cli cards coverage
   ```

4. 残った効果文に合わせて、`tools/assemble` に型を加え、手順 2 からやり直します。

   - ほかのカードにも出てくる言い回しには、句の型を加えます。
   - 文に分けると意味が決まらないものには、効果文全体の型と、対戦のテストを加えます。

5. `bin/ptcg-cli cards explain <カード名>` で、組み立てた効果が効果文のとおりかを確かめます。
6. `mise run check` を実行します。

型の書き方とテストの決まりは、[design-cards.md](../design-cards.md) の 6 章、8 章、10 章にあります。

## ルールの根拠

カードの効果文、公式の上級プレイヤー用ルールガイドと「あそびかた」、設計書の順に優先します。ルールのテストには根拠にしたガイドのページを書きます。
