# C から使う

`ptcg-ffi` は、C の関数としてエンジンを呼び出すためのライブラリです。C の関数を呼び出せる言語なら、ほかの言語からも使えます。

関数の説明と共通の決まりは、ヘッダーの [ptcg.h](../../crates/ptcg-ffi/include/ptcg.h) にあります。先に[対戦の進み方](concepts.md)を読むと、用語が分かりやすくなります。

## ビルドする

```sh
mise exec -- cargo build --release -p ptcg-ffi
```

`target/release/` に、動的ライブラリ（macOS は `libptcg_ffi.dylib`、Linux は `libptcg_ffi.so`、Windows は `ptcg_ffi.dll`）と静的ライブラリができます。

次のコマンドは C で書いた例をビルドして動かします。例のソースは [table.c](../../crates/ptcg-ffi/examples/table.c) です。

```sh
mise run ffi:test
```

自分のプログラムは macOS と Linux なら次のようにコンパイルします。

```sh
cc -std=c11 -I crates/ptcg-ffi/include main.c -o main \
  -L target/release -lptcg_ffi -Wl,-rpath,"$PWD/target/release"
```

静的ライブラリを使うときに要るシステムのライブラリの調べ方は、`ptcg.h` の先頭にあります。

## 関数の種類

| 名前の始まり | 内容 |
| --- | --- |
| `ptcg_cards_` | カードのデータの読み込み、一覧、デッキの確認 |
| `ptcg_game_` | 人やボットの対戦。答えの検査、出来事、保存、投了を扱う |
| `ptcg_state_` | 探索と学習。数値だけで速く進め、複製できる |
| `ptcg_info_` | 1 人のプレイヤーに見えるものだけの情報。見えないカードを仮定して、探索用の状態を作る |

## 対戦を進める流れ

1. `ptcg_cards_from_json` で、カードのデータを読みます。
2. `ptcg_game_new` に、両者のデッキと 32 バイトのシードを渡します。
3. `ptcg_game_status` で、次に答えるプレイヤーを確かめます。
4. `ptcg_game_choice_count` で選べる行動の数を調べ、`ptcg_game_choose` で番号を答えます。
5. `waiting` が `PTCG_WAITING_FINISHED` になるまで、3 と 4 を繰り返します。
6. `ptcg_game_free` と `ptcg_cards_free` で解放します。

```c
#include <stdio.h>
#include "ptcg.h"

/* cards と deck（60 枚の公式 ID）を用意してから呼ぶ。 */
int play(uint64_t cards, const uint32_t deck[60]) {
    uint8_t seed[32] = {1};
    uint64_t game = 0;
    if (ptcg_game_new(cards, deck, 60, deck, 60, seed, NULL, 0, &game) != PTCG_OK) {
        return 1;
    }
    ptcg_status status;
    int32_t code = ptcg_game_status(game, &status);
    while (code == PTCG_OK && status.waiting == PTCG_WAITING_DECISION) {
        int32_t index = 0; /* ここで行動を選ぶ */
        code = ptcg_game_choose(game, status.player, index);
        if (code == PTCG_OK) {
            code = ptcg_game_status(game, &status);
        }
    }
    if (code == PTCG_OK) {
        /* 引き分けと打ち切りでは -1 */
        printf("勝ったプレイヤー: %d\n", (int)status.winner);
    }
    ptcg_game_free(game);
    return code == PTCG_OK ? 0 : 1;
}
```

## 注意すること

- どの関数も成功すると `PTCG_OK` を返します。失敗の理由は `ptcg_last_error` で読めます。
- `ptcg_buffer` で受け取った文字列は使い終わったら `ptcg_buffer_free` で解放します。
- 起動したときに `ptcg_abi_version()` の値がヘッダーの `PTCG_ABI_VERSION` と同じかを確かめてください。違えば、ヘッダーとライブラリが合っていません。
- `ptcg_game_save` の結果には、両者の手札や山札の並びが入ります。プレイヤーに渡さないでください。
