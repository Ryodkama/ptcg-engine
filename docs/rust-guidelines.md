# Rust の読みやすさと設計の指針

`CLAUDE.md` の「Rust の実装の決まり」を補う文書。あちらが「守ること」、ここは「どう書くと読みやすく、直しやすいか」。食い違うときは `CLAUDE.md` が正しい。

## 1. 設計：中心は純粋に、外側でつなぐ

クリーンアーキテクチャ（ヘキサゴナルアーキテクチャも同じ考え）は、「中心のロジックは外の都合を知らず、依存は外から中への一方向」とする設計。このプロジェクトでは、層をクレート（Rust のライブラリや実行ファイルの単位）で分ける。

### 依存の向き

```text
外側（入出力、他言語）   ptcg-cli   ptcg-ffi   ptcg-py
                               │
外に見せる形             ptcg-api    （JSON の型と、対戦を進める口 Game）
                               │
カードの定義             ptcg-cards
                               │
中心（ルール）           ptcg-engine （状態、進行、効果の仕組み）
```

- 依存は下向きだけ。下の段は上の段を知らない。段を飛ばして下に依存してよい。
- 逆向きの依存は Cargo が循環として拒むので、依存を正しい向きに足していれば崩れない。依存を足す PR では、向きを確かめる。
- `ptcg-engine` はファイル、画面、ネットワーク、時刻を使わない。読み込みは `ptcg-cards` や `ptcg-cli` が行い、できた値を渡す。
- 中心がカード固有の処理を呼ぶ必要があるところ（`Custom(CustomId)`）は、呼ぶ形を `ptcg-engine` が決め、中身を `ptcg-cards` が渡す（依存性の逆転）。

### 状態を変える部分と、計算する部分を分ける

「中心は計算、外側が入出力」という考え（functional core, imperative shell）を、engine の中にも当てはめる。

- 派生値やダメージの計算は、`&GameState` か、そこから写した入力（派生値では `Inputs`）を受け取って値を返すだけの関数にする。同じ入力なら同じ結果になり、テストしやすい。
- 状態を変える処理は `step` と `apply` から入る。`&mut GameState` を受け取る関数を必要以上に増やさない。
- 判断が必要になったら、入力を待たず、判断待ちを値として返す。誰が答えるか（人、AI、再生の記録）は engine の外の話。

### やりすぎない

- クリーンアーキテクチャの「ユースケース層」「リポジトリ」などの型を、そのまま作らない。このプロジェクトの中心はルールのエンジンで、データベースも画面も無い。
- `trait`（他の言語のインターフェース）は、実装が 2 つ以上あるか、依存の向きを逆にする必要があるときだけ作る。テストで差し替えるためだけの trait は、まず作らない（状態を組み立ててそのまま呼べば試せる）。
- クレートは今の構成を保つ。分けたくなったら、まずモジュールで分ける。

## 2. モジュール

- 技術の種類（`structs`、`enums`、`utils`）ではなく、ゲームの言葉で分ける（`zones`、`turn`、`damage`、`knockout`）。
- 型と、その型を扱う処理は近くに置く。`utils`、`helpers`、`common` という何でも置き場は作らない。
- 1 ファイルが 500 行を超えたら、分けられないか考える（目安であって、上限ではない）。
- 外から使うものだけをクレートの `lib.rs` で `pub use` する。中の構成は公開しない。
- `use super::*` のようなまとめての取り込みは、テストのモジュールだけにする。

## 3. 型で間違いを防ぐ

### 取り違える値は型を分ける（newtype）

```rust
// 避ける：引数を逆に渡してもコンパイルできる
fn place_counters(player: u8, count: u8) {}

// よい：逆に渡すとコンパイルエラー
struct PlayerId(u8);
struct Counters(u8);
fn place_counters(player: PlayerId, count: Counters) {}
```

### `bool` の引数を避ける

```rust
// 避ける：呼ぶ側の draw(state, true) では、true の意味が分からない
fn draw(state: &mut State, is_turn_start: bool) {}

// よい：draw(state, DrawReason::TurnStart)
enum DrawReason {
    TurnStart,
    Effect,
}
fn draw(state: &mut State, reason: DrawReason) {}
```

### ありえない状態を作れない形にする

```rust
// 避ける：「進化していないのに進化前がある」を作れてしまう
struct Pokemon {
    is_evolved: bool,
    previous: Option<CardIdx>,
}

// よい：持っている情報だけで表す（空なら進化していない）
struct Pokemon {
    evolved_from: Vec<CardIdx>,
}
```

- 「A のときだけ使うフィールド」があれば、enum の各場合に持たせる。
- 外から来た値（JSON、デッキ）は、境目で 1 回だけ確かめて専用の型にする。中では確かめ直さない。

## 4. 読みやすい書き方

### 失敗は早く返す

```rust
fn retreat(state: &mut State, player: PlayerId) -> Result<(), RuleError> {
    let Some(active) = state.active(player) else {
        return Err(RuleError::NoActive);
    };
    if state.has_retreated {
        return Err(RuleError::AlreadyRetreated);
    }
    // ここから本来の処理。字下げは深くならない
    state.swap_out(active)
}
```

- `if` と `match` の入れ子は 3 段までを目安にし、超えたら関数に分ける。
- `?` でエラーを呼び出し元に渡す。
- 長い関数は、手順に名前を付けて分ける。ルールの手順（ダメージ計算など）は、ガイドの順番と対応が分かる名前にする。

### 名前

- 型は `UpperCamelCase`、関数と変数は `snake_case`、定数は `SCREAMING_SNAKE_CASE`。
- ゲッターに `get_` を付けない（`state.turn()`）。
- 変換の名前は意味で選ぶ：`as_`（借りるだけで軽い）、`to_`（新しく作る）、`into_`（元の値を使い切る）。
- 略語を避け、ルールブックの言葉に対応する英語にそろえる。対応は型の `///` に日本語で書く。

### イテレータと `for`

- 絞る、変換する、数える、はイテレータ（`filter`、`map`、`count`）で書く。
- 途中で状態を変える、複数のものを更新する、場合は `for` で書く。長い連なりより、途中に名前を付ける。

### 所有と借用

- 読むだけなら `&T` や `&[T]`、変えるなら `&mut T`、持ち続けるなら値で受け取る。
- コンパイルを通すためだけの `clone` をしない。必要な複製（探索での状態の複製など）には理由を書く。
- ライフタイム（`'a`）が型の定義に広がるときは、添字や ID（`CardIdx`）で参照できないか考える。

### 型とマクロ

- よく使う性質は `#[derive]` する（`Debug`、`Clone`、`PartialEq`、`Eq`。必要に応じて `Copy`、`Hash`、`Ord`、serde）。
- ジェネリクスとマクロは、同じコードが 3 回出てから検討する。具体的な型で書いた方が読みやすい。

## 5. ドキュメントコメント

- `///` は、何をするかと、呼ぶ側が知るべきことを書く。型を言い直さない。
- `Result` を返す公開の関数は `# Errors` に、どんなときに失敗するかを書く。
- モジュールの先頭の `//!` に、何を担当し、何を担当しないかを書く。

## 6. レビューの観点

PR を作る前と、レビューのときに確かめる。

- [ ] 依存の向きが 1 章の図のとおりか。engine にカード固有の分岐や入出力が無いか
- [ ] `bool` や裸の整数で、意味を取り違えられる引数が無いか
- [ ] 計算だけの関数が、`&mut` を要求していないか
- [ ] 使う場所が 1 つしかない trait、ジェネリクス、層を足していないか
- [ ] 公開の範囲が必要より広くないか
- [ ] テストの名前と中身から、どのルールを確かめているか分かるか

## 参考

読んで判断の材料にしたもの。公式でないものは意見の 1 つとして扱う。

- [Rust API Guidelines のチェックリスト](https://rust-lang.github.io/api-guidelines/checklist.html)（Rust の公式。命名、型の安全性、ドキュメント）
- [Rust Style Guide](https://doc.rust-lang.org/style-guide/)（Rust の公式。整形）
- [Microsoft の Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/)
- [Large Rust Workspaces（matklad）](https://matklad.github.io/2021/08/22/large-rust-workspaces.html)
- [Hexagonal architecture in Rust（個人ブログ）](https://tuttlem.github.io/2025/08/31/hexagonal-architecture-in-rust.html)
