/*
 * ポケモンカードの対戦エンジンを C から使う口。
 *
 * 対戦       ptcg_game_*   人やボットの実際の対戦。答えの検査、出来事、保存、投了がある。
 * 探索と学習 ptcg_state_*  数値だけで速く進める状態。複製できる。
 * 見える情報 ptcg_info_*   1 人に見えるものだけの情報。見えないカードを仮定して、探索の状態を作る。
 * カード     ptcg_cards_*  カードの定義、一覧、デッキの検査。
 *
 * どの関数にも共通の決まり
 *
 * - 戻り値の int32_t は PTCG_OK（0）か、エラーコード。理由の文は ptcg_last_error で読む。
 * - ハンドルは 0 でない番号で、使い回さない。0 は「無し」。解放済みの番号や、種類の違う番号を渡すと
 *   PTCG_ERROR_HANDLE になる。*_free に 0 を渡すと、何もしない。
 * - 結果はポインターの引数 out に書く。失敗すると、out は 0 か空になる（out が NULL のときを除く）。
 *   out は、入力やほかの出力と重ねない。
 * - ptcg_buffer の中身は、使い終えたら ptcg_buffer_free で解放する。中身のあるものを out に渡すと、前の
 *   中身を解放できなくなるので、先に解放する。
 * - 文字列は UTF-8 で、長さをバイトで渡す。最後の 0 は要らない。長さが 0 なら NULL でもよい。
 * - 渡すポインターは、NULL か、書いた長さを読み書きできる場所にする。NULL はエラーになるが、ほかの
 *   誤ったポインターは確かめられない。関数は、渡されたポインターを、もどったあとに使わない。
 * - プレイヤーは 0 か 1。me は見るか答えるプレイヤーで、その人に見えるものだけを返す。
 * - どのスレッドから呼んでもよい。1 つの対戦か状態を同時に使うと、順番に行う。
 * - seed は 32 バイト。同じ種と同じ答えからは、同じ対戦になる。
 *
 * ビルド
 *
 * - このファイルは UTF-8 で書いてある。Windows の cl では /utf-8 を付ける。
 * - 静的ライブラリを使うときは、システムのライブラリも要る。何が要るかは、次のコマンドで出る。
 *   cargo rustc -p ptcg-ffi --lib --crate-type staticlib -- --print native-static-libs
 */
#ifndef PTCG_H
#define PTCG_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* このヘッダーの版。ptcg_abi_version() と違えば、ライブラリと合わない。 */
#define PTCG_ABI_VERSION 1

/* 戻り値 */
#define PTCG_OK 0
/* 引数が誤っている（NULL、無い番号、UTF-8 でない文字列など）。 */
#define PTCG_ERROR_ARGUMENT 1
/* ハンドルかバッファが無い。 */
#define PTCG_ERROR_HANDLE 2
/* JSON か保存したものを読めない。 */
#define PTCG_ERROR_DATA 3
/* デッキを対戦に使えない。 */
#define PTCG_ERROR_DECK 4
/* 今はその答えを受け付けない。対戦は変わらない。 */
#define PTCG_ERROR_REFUSED 5
/* 探索の状態を作れない場面か、仮定が見えているものと合わない。 */
#define PTCG_ERROR_ASSUMPTION 6
/* エンジンの不具合。進めている途中なら、その対戦か状態は、解放のほかに使えなくなる。 */
#define PTCG_ERROR_INTERNAL 7

/* ptcg_status の waiting */
#define PTCG_WAITING_DECISION 1
#define PTCG_WAITING_CHANCE 2
#define PTCG_WAITING_FINISHED 3

/* ptcg_status の end。続いていれば 0。 */
#define PTCG_END_WIN 1
#define PTCG_END_DRAW 2
/* 投了や時間切れ（ptcg_game_forfeit）。 */
#define PTCG_END_FORFEIT 3
/* 判断か処理の数の上限で打ち切った。 */
#define PTCG_END_LIMIT_REACHED 4
/* エンジンの不具合。 */
#define PTCG_END_FAULT 5

/* ptcg_game_forfeit の reason */
#define PTCG_FORFEIT_CONCEDED 0
#define PTCG_FORFEIT_TIME_OUT 1
#define PTCG_FORFEIT_OTHER 2

/* コインの結果の番号 */
#define PTCG_COIN_HEADS 0
#define PTCG_COIN_TAILS 1

/* 返す文字列。len に含まない 0 が最後に付く。 */
typedef struct ptcg_buffer {
    const char *data;
    size_t len;
    /* 解放するときに照らし合わせる番号。変えない。 */
    uint64_t id;
} ptcg_buffer;

/* 対戦が何を待っているか。 */
typedef struct ptcg_status {
    /* PTCG_WAITING_* */
    int32_t waiting;
    /* 答えるプレイヤー。いなければ -1。 */
    int32_t player;
    /* 選べる答えか、コインの結果の数。ptcg_game_status の判断では、相手の手札が分かるので -1。 */
    int32_t count;
    /* PTCG_END_*。続いていれば 0。 */
    int32_t end;
    /* 勝ったプレイヤー。いなければ -1。 */
    int32_t winner;
} ptcg_status;

uint32_t ptcg_abi_version(void);

/* ---- エラーとメモリ ---- */

/* このスレッドで最後に失敗した理由の文。成功しても消えない。隠れたカードを指すことがあるので、
 * プレイヤーに見せず、記録に使う。 */
int32_t ptcg_last_error(ptcg_buffer *out);

/* 最後の失敗が、ptcg_game_preview、ptcg_game_apply、ptcg_game_choose で答えを受け付けなかったためなら、
 * 位置と理由の JSON。答えた人に見せてよい。ほかの関数の PTCG_ERROR_REFUSED を含め、ほかの失敗では空。
 * 例: {"index":0,"reason":{"Stale":{"current":3}}} */
int32_t ptcg_last_refusal(ptcg_buffer *out);

/* 中身を解放し、buffer を空にする。空のバッファと NULL には何もしない。返したものでないか、解放済みの
 * もの（写しも）なら、PTCG_ERROR_HANDLE になる。 */
int32_t ptcg_buffer_free(ptcg_buffer *buffer);

/* 解放していないハンドルとバッファの数。漏れを調べるのに使う。 */
size_t ptcg_live_objects(void);

/* ---- カード ---- */

/* carddata が書いた JSON を読む。 */
int32_t ptcg_cards_from_json(const char *json, size_t len, uint64_t *out);

/* 解放する。始めた対戦と状態は、続けて使える。 */
int32_t ptcg_cards_free(uint64_t cards);

/* すべてのカードの基本データ（名前、数値、ワザと特性の名前と効果文）の JSON の配列。ID の昇順。
 * 変わらないので、1 回だけ読む。 */
int32_t ptcg_cards_list(uint64_t cards, ptcg_buffer *out);

/* カードの効果がすべて書いてあれば 1。無いカードも 0。 */
int32_t ptcg_cards_is_supported(uint64_t cards, uint32_t card_id, int32_t *out);

/* デッキの問題を書いた文の JSON の配列。対戦に使えるなら []。 */
int32_t ptcg_cards_deck_problems(uint64_t cards, const uint32_t *deck, size_t count, ptcg_buffer *out);

/* ---- 対戦 ---- */

/* 対戦を始め、最初の判断まで進める。options は次の項目の JSON で、書かない項目は既定の値になる。
 * 全部が既定なら、長さを 0 にする。
 *   max_decisions  判断の数の上限。既定は無し。
 *   tiebreak       引き分けのときにタイブレークをするか。既定は false。
 *   rules          "official"（既定）か "cabt_compatible"。
 *   chance         コインを "internal"（既定。種から決める）か "external"（*_apply_chance で与える）。
 * サーバーでは、種を推測できない値にし、プレイヤーに渡さない。 */
int32_t ptcg_game_new(uint64_t cards, const uint32_t *deck0, size_t count0, const uint32_t *deck1, size_t count1, const uint8_t *seed, const char *options, size_t options_len, uint64_t *out);

/* 終える。途中でもよい。 */
int32_t ptcg_game_free(uint64_t game);

/* 何を待っているか。両者に見せてよい。 */
int32_t ptcg_game_status(uint64_t game, ptcg_status *out);

/* me の画面に出すものすべての JSON。出来事は from_event 番目から付ける（次は next_event を渡す）。 */
int32_t ptcg_game_view(uint64_t game, int32_t me, size_t from_event, ptcg_buffer *out);

/* me の観測だけの JSON。me の判断なら、選択肢も入る。 */
int32_t ptcg_game_observe(uint64_t game, int32_t me, ptcg_buffer *out);

/* me が answer のとおりに答えたあとの様子の JSON。対戦は変えない。answer は
 * {"format":13,"revision":<ptcg_game_view の revision>,"choices":[<選んだ順の答え>]}。
 * 最後の答えの位置で CommitRequired と断られたら、ptcg_game_apply で確定するだけになっている。 */
int32_t ptcg_game_preview(uint64_t game, int32_t me, const char *answer, size_t answer_len, ptcg_buffer *out);

/* me の答えで進める。1 つでも受け付けられなければ、どれも行わない。 */
int32_t ptcg_game_apply(uint64_t game, int32_t me, const char *answer, size_t answer_len);

/* me が選べる答えの数。me の判断でなければ 0。 */
int32_t ptcg_game_choice_count(uint64_t game, int32_t me, int32_t *out);

/* me が、観測の判断の選択肢の番号（0 から）で答える。どの判断への答えかは確かめないので、画面からの
 * 答えには ptcg_game_apply を使う。 */
int32_t ptcg_game_choose(uint64_t game, int32_t me, int32_t index);

/* コインの結果（PTCG_COIN_*）を与える。 */
int32_t ptcg_game_apply_chance(uint64_t game, int32_t outcome);

/* loser の負けにして終える。どちらの番でもよい。もう終わっていれば何もしない。 */
int32_t ptcg_game_forfeit(uint64_t game, int32_t loser, int32_t reason);

/* me の出来事のうち、before 番目より前のものを捨てる。 */
int32_t ptcg_game_forget_events(uint64_t game, int32_t me, size_t before);

/* 保存する。両者の手札、山札の並び、これからのコインも入るので、プレイヤーに渡さない。 */
int32_t ptcg_game_save(uint64_t game, ptcg_buffer *out);

/* 保存した対戦の続きを始める。同じ版と、同じカードの定義でだけ読める。 */
int32_t ptcg_game_restore(uint64_t cards, const char *saved, size_t len, uint64_t *out);

/* ---- 見えるものだけの情報 ---- */

/* me に見えるものだけを取り出す。解決中の効果に見えないカードが関わっていれば
 * PTCG_ERROR_ASSUMPTION になる。 */
int32_t ptcg_info_from_game(uint64_t game, int32_t me, uint64_t *out);
int32_t ptcg_info_from_state(uint64_t state, int32_t me, uint64_t *out);

/* 別のプログラムで進めている対戦の、番の中の行動を選ぶ場面を書いた JSON から作る。形は
 * ptcg_info_situation が返すものと同じ。 */
int32_t ptcg_info_from_situation(uint64_t cards, const char *situation, size_t len, uint64_t *out);

/* 解放する。作った状態は残る。 */
int32_t ptcg_info_free(uint64_t info);

/* 見ているプレイヤー（作るときの me）の観測の JSON。 */
int32_t ptcg_info_observe(uint64_t info, ptcg_buffer *out);

/* ptcg_info_from_situation に渡せる JSON。 */
int32_t ptcg_info_situation(uint64_t info, ptcg_buffer *out);

/* 見えないカードを仮定で埋めた、探索の状態を作る。assumption は次の項目の JSON で、カードは ID の配列。
 *   opponent_deck_list  相手のデッキの 60 枚。相手の見えない所をすべて書くなら、省ける。
 *   own_deck、own_prizes、opponent_deck、opponent_prizes、opponent_hand
 *                       その所のすべてのカード。分かっているカードも含める。
 *   opponent_active、opponent_bench  準備の間の、裏向きのポケモン。
 *   ordered             並びも書いたとおりにする所の名前の配列（手札とポケモンのほか）。
 *   chance              コインを "internal"（既定）か "external"。
 * 書かない所は、残りのカードから、seed で無作為に決める。 */
int32_t ptcg_info_determinize(uint64_t info, const char *assumption, size_t assumption_len, const uint8_t *seed, uint64_t *out);

/* ---- 探索と学習の状態 ---- */

/* 新しい対戦を始める。引数は ptcg_game_new と同じ。 */
int32_t ptcg_state_new(uint64_t cards, const uint32_t *deck0, size_t count0, const uint32_t *deck1, size_t count1, const uint8_t *seed, const char *options, size_t options_len, uint64_t *out);

/* 解放する。 */
int32_t ptcg_state_free(uint64_t state);

/* 複製する。これから出るコインと山札の切り方も同じになる。 */
int32_t ptcg_state_clone(uint64_t state, uint64_t *out);

/* 何を待っているか。count に、選択肢の数が入る。 */
int32_t ptcg_state_status(uint64_t state, ptcg_status *out);

/* 選択肢の番号（0 から）で答える。out には進めたあとの様子を書く。要らなければ NULL でよい。 */
int32_t ptcg_state_choose(uint64_t state, int32_t index, ptcg_status *out);

/* コインの結果（PTCG_COIN_*）を与える。確率はどちらも 1/2。out は ptcg_state_choose と同じ。 */
int32_t ptcg_state_apply_chance(uint64_t state, int32_t outcome, ptcg_status *out);

/* これから出るコインと山札の切り方を決め直す。ptcg_info_determinize で作った状態と、その複製だけ。 */
int32_t ptcg_state_reseed(uint64_t state, const uint8_t *seed);

/* me の観測の JSON。me の判断なら、選択肢も入る。 */
int32_t ptcg_state_observe(uint64_t state, int32_t me, ptcg_buffer *out);

#ifdef __cplusplus
}
#endif

#endif
