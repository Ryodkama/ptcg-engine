# カードのデータの用意

実際のカードで対戦するには、カードのデータ `data/cards.json` とデッキのファイルが要ります。

カードのデータは公式サイトのもので、個人での利用に限られます。このリポジトリには入れず、各自の手元で集めます。`data/` は Git の対象外です。集めたデータや、そこから作ったファイルを公開しないでください。

データが無くても、[架空のカード](#架空のカードで試す)でひととおり試せます。

## カードのデータを作る

データの収集には [ptcg-ai-toolkit](https://github.com/Ryodkama/ptcg-ai-toolkit) を使います。初回は 5 時間ほどかかります。Windows では WSL で行ってください。

1. ptcg-engine の隣に ptcg-ai-toolkit をクローンし、データを集めます。詳しい手順は[ptcg-ai-toolkit の開発の手引き](https://github.com/Ryodkama/ptcg-ai-toolkit/blob/main/docs/DEVELOPMENT.md)にあります。

   ```sh
   git clone https://github.com/Ryodkama/ptcg-ai-toolkit.git
   cd ptcg-ai-toolkit
   mise trust && mise install
   mise run collect
   ```

2. ptcg-engine に移り、索引に無いカードを取ります。BREAK進化ポケモンと、イマクニ？などの 5 枚です。対戦に使うだけで、これらが要らなければ、この手順は飛ばせます。

   ```sh
   cd ../ptcg-engine
   mise exec -- python -I tools/carddata/fetch_unlisted.py ../ptcg-ai-toolkit data/unlisted
   ```

3. 集めたデータを、エンジンが読む形に変換します。手順 2 を飛ばしたときは、`--add data/unlisted` を外します。

   ```sh
   mise exec -- cargo run --release -p carddata -- ../ptcg-ai-toolkit/data --add data/unlisted --skip-invalid
   ```

   `data/cards.json` ができます。`--skip-invalid` は、データの一部を読めないカードを除いて書き出す指定です。付けないと、そのようなカードが 1 枚でもあれば何も書き出しません。

4. 使えるカードの数を確かめます。

   ```sh
   bin/ptcg-cli cards coverage --limit 0
   ```

   「使えるカード」の行に、対応しているカードの数が出ます。

公式サイトに負荷をかけないよう、収集のスクリプトは間隔をあけて取得します。間隔を縮めないでください。

`data/cards.json` の形式にはバージョンがあります。「基本データの版 ○ は読めない」と表示されたら、使っているエンジンで手順 3 をやり直してください。

## デッキのファイル

1 行に「枚数 カードの公式 ID」を書きます。`#` から行の終わりまではメモとして扱います。

```text
# 架空のカードのデッキ
4 1    # ヒノコグマ
4 2    # ヒグマロン
```

公式 ID は公式サイトのカード検索でカードを開いたときの URL にある番号です。

対戦に使えるかどうかは次のコマンドで確かめます。

```sh
bin/ptcg-cli deck check data/decks/my-deck.txt
```

## 架空のカードで試す

リポジトリに、テスト用の架空のカードとデッキが入っています。

- カード：`crates/ptcg-py/tests/data/cards.json`
- デッキ：`crates/ptcg-py/tests/data/fire.txt`、`crates/ptcg-py/tests/data/water.txt`

デッキは同じ場所の `cards.json` と一緒に使います。

```sh
D=crates/ptcg-py/tests/data
bin/ptcg-cli random --games 50 --cards $D/cards.json --deck $D/fire.txt --deck $D/water.txt
```

`random`、`replay`、`bench` のコマンドは `--cards` を省いても動きます。このとき使う架空のカードは上のファイルとは別のもので、上のデッキは使えません。
