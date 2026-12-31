# Rust から使う

先に[対戦の進み方](concepts.md)を読むと、用語が分かりやすくなります。

## クレートの選び方

| クレート | 使うとき |
| --- | --- |
| `ptcg-api` | 対戦画面、ボット、サーバーに組み込む。`Game` が、答えの検査、出来事の記録、保存、投了を扱う |
| `ptcg-engine` | 探索や学習で、対戦の状態（`GameState`）を直接進める |
| `ptcg-cards` | カードのデータを読む。どちらの使い方でも要る |

crates.io には公開していません。Git の依存として加えます。

```toml
[dependencies]
ptcg-api = { git = "https://github.com/Ryodkama/ptcg-engine" }
ptcg-cards = { git = "https://github.com/Ryodkama/ptcg-engine" }
```

`GameState` を直接使うときは、`ptcg-engine` も同じ形で加えます。

Rust 1.100.1 で確かめています。型と関数の説明は、リポジトリで `mise exec -- cargo doc --no-deps --open` を実行すると読めます。

## 対戦を最後まで進める

リポジトリに入っている架空のカードで動く例です。カードのファイルのパスは ptcg-engine のリポジトリの一番上から見たものです。自分のプロジェクトでは、ファイルをコピーしてパスを書き換えてください。

```rust
use std::error::Error;
use std::sync::Arc;

use ptcg_api::{Answer, CardId, Game, GameSetup, Waiting};
use ptcg_cards::CardDb;

fn main() -> Result<(), Box<dyn Error>> {
    let json = std::fs::read_to_string("crates/ptcg-api/examples/json_table/cards.json")?;
    let cards = Arc::new(CardDb::from_json(&json)?);

    // （枚数、カードの ID）
    let list = [(4, 1), (4, 2), (4, 201), (4, 202), (44, 101)];
    let deck: Vec<CardId> = list
        .iter()
        .flat_map(|&(count, id)| std::iter::repeat_n(CardId(id), count))
        .collect();
    cards.check_deck(&deck)?;

    let seed = [1; 32];
    let mut game = Game::new(cards, GameSetup::new([deck.clone(), deck], seed))?;
    loop {
        match game.waiting() {
            Waiting::Decision(player) => {
                // player に見えるものだけが入る。画面には、これを JSON にして渡す。
                let view = game.view(player, 0);
                let decision = view.observation.decision().ok_or("判断が無い")?;
                let choice = decision.choices()[0]; // ここで行動を選ぶ
                game.apply(player, &Answer::new(view.revision, vec![choice]))?;
            }
            Waiting::Chance(_) => return Err("コインはエンジンが投げる".into()),
            Waiting::Finished(end) => {
                println!("{end:?}");
                return Ok(());
            }
        }
    }
}
```

## 画面やサーバーに組み込む

- `Game` は、両者の手札や山札の並びも含むすべての情報を持ちます。サーバーに置き、画面には渡さないでください。
- `GameSetup` のシードからコインの結果と山札の並びが決まります。サーバーでは推測できない値にし、画面には渡さないでください。
- `Game::new` はデッキの枚数などの条件を確かめません。先に `CardDb::check_deck` を呼んでください。
- 画面には `Game::view` と `Game::preview` の結果だけを渡します。どちらも指定したプレイヤーに見えるものだけを含みます。
- `view` の 2 つ目の引数は何番目の出来事から受け取るかです。0 を渡すと、つなぎ直した画面にも始めからの出来事を送れます。
- 画面から `Answer` を受け取ったら、`Game::apply` に渡します。古い画面からの答え、選べない答え、相手の番の答えはエラーになり、対戦の状態は変わりません。
- 投了と時間切れは `Game::forfeit` で伝えます。通信、本人の確認、時間の計測は使う側で用意します。
- `Game::save` と `Game::restore` で、サーバーを再起動しても対戦を続けられます。エンジンのバージョンかカードの定義が変わると、前の保存は読めません。

画面とサーバーが JSON だけをやり取りする例が `crates/ptcg-api/examples/json_table/` にあります。

```sh
mise exec -- cargo run -p ptcg-api --example json_table        # コンピューターと対戦する
mise exec -- cargo run -p ptcg-api --example json_table two    # 2 人で対戦する
```

## 探索や学習で使う

`ptcg-engine` の `GameState` を直接使うと、答えの検査などを省けます。

- `GameState::set_event_recording(EventRecording::Off)` を呼ぶと、画面に出すための出来事の記録も省けます。既定は `On` で、保存から復元したあとも `On` に戻ります。
- `GameState::step` は、次の判断か決着まで進めます。`GameState::apply` で答えます。
- `GameState` は安く複製できるので、枝分かれする探索に使えます。
- `GameState::information_set` で、1 人のプレイヤーに見えるものだけを取り出せます。`InformationSet::determinize` は、見えないカードを仮定で埋めた状態を作ります。

乱数は状態が持つシードから作るので、同じ入力からは同じ結果になります。
