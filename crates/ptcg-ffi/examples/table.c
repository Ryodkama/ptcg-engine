/*
 * 対戦を最後まで進め、プレイヤー 0 は探索で手を選ぶ例。
 *
 *     table <カードの JSON> [乱数の種]
 *
 * scripts/ffi-test.sh がビルドして動かす。カードは crates/ptcg-api/examples/json_table/cards.json を使う。
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "ptcg.h"

enum { DECK_SIZE = 60, WORLDS = 2, MAX_STEPS = 100 };

/* 失敗したら、理由を出して終える。 */
#define CHECK(call) check((call), __LINE__)

static void check(int32_t code, int line) {
    if (code == PTCG_OK) {
        return;
    }
    ptcg_buffer reason = {0};
    ptcg_last_error(&reason);
    fprintf(stderr, "table.c:%d: エラー %d: %s\n", line, (int)code, reason.data ? reason.data : "");
    ptcg_buffer_free(&reason);
    exit(1);
}

static void expect(int ok, const char *what) {
    if (!ok) {
        fprintf(stderr, "合わない: %s\n", what);
        exit(1);
    }
}

static char *read_file(const char *path, size_t *len) {
    FILE *file = fopen(path, "rb");
    char *data = NULL;
    long size = -1;
    if (file != NULL && fseek(file, 0, SEEK_END) == 0) {
        size = ftell(file);
    }
    if (size > 0) {
        rewind(file);
        data = malloc((size_t)size);
    }
    if (data == NULL || fread(data, 1, (size_t)size, file) != (size_t)size) {
        fprintf(stderr, "読めない: %s\n", path);
        exit(1);
    }
    fclose(file);
    *len = (size_t)size;
    return data;
}

static void fill_deck(uint32_t deck[DECK_SIZE]) {
    static const struct {
        int count;
        uint32_t card;
    } list[] = {{4, 1}, {4, 2}, {4, 4}, {36, 101}, {4, 201}, {4, 202}, {4, 203}};
    size_t next = 0;
    for (size_t i = 0; i < sizeof list / sizeof list[0]; i++) {
        for (int n = 0; n < list[i].count; n++) {
            deck[next++] = list[i].card;
        }
    }
}

/* どの環境でも同じ列になる、簡単な乱数。 */
static uint32_t random_below(uint32_t *state, int32_t count) {
    *state = *state * 1103515245u + 12345u;
    return (*state >> 16) % (uint32_t)count;
}

static void make_seed(uint8_t seed[32], uint32_t value) {
    memset(seed, 0, 32);
    for (int i = 0; i < 4; i++) {
        seed[i] = (uint8_t)(value >> (8 * i));
    }
}

/* 無作為に進めて、me の勝ちなら 1、負けなら -1、ほかは 0。 */
static int play_out(uint64_t state, int32_t me, ptcg_status now, uint32_t *random) {
    for (int step = 0; now.waiting != PTCG_WAITING_FINISHED && step < MAX_STEPS; step++) {
        int32_t index = (int32_t)random_below(random, now.count);
        if (now.waiting == PTCG_WAITING_CHANCE) {
            CHECK(ptcg_state_apply_chance(state, index, &now));
        } else {
            CHECK(ptcg_state_choose(state, index, &now));
        }
    }
    if (now.end != PTCG_END_WIN) {
        return 0;
    }
    return now.winner == me ? 1 : -1;
}

/* 見えるものだけから、見えないカードの仮定をいくつか作り、いちばんよく勝つ手の番号を返す。 */
static int32_t search(uint64_t game, int32_t me, int32_t count, const char *assumption, uint32_t *random) {
    uint64_t info = 0;
    int32_t code = ptcg_info_from_game(game, me, &info);
    if (code == PTCG_ERROR_ASSUMPTION) {
        /* 解決中の効果に、見えないカードが関わっている。 */
        return (int32_t)random_below(random, count);
    }
    CHECK(code);
    int *scores = calloc((size_t)count, sizeof *scores);
    expect(scores != NULL, "メモリ");
    for (int world = 0; world < WORLDS; world++) {
        uint8_t seed[32];
        uint64_t root = 0;
        make_seed(seed, random_below(random, 0x7fff));
        CHECK(ptcg_info_determinize(info, assumption, strlen(assumption), seed, &root));
        ptcg_status now;
        CHECK(ptcg_state_status(root, &now));
        expect(now.player == me && now.count == count, "探索の選択肢の数");
        for (int32_t index = 0; index < count; index++) {
            uint64_t child = 0;
            CHECK(ptcg_state_clone(root, &child));
            CHECK(ptcg_state_choose(child, index, &now));
            scores[index] += play_out(child, me, now, random);
            CHECK(ptcg_state_free(child));
        }
        CHECK(ptcg_state_free(root));
    }
    CHECK(ptcg_info_free(info));
    int32_t best = 0;
    for (int32_t index = 1; index < count; index++) {
        if (scores[index] > scores[best]) {
            best = index;
        }
    }
    free(scores);
    return best;
}

/* 誤った使い方が、異常終了でなくエラーになる。 */
static void try_mistakes(uint64_t game) {
    ptcg_status status;
    ptcg_buffer refusal = {0};
    expect(ptcg_state_status(game, &status) == PTCG_ERROR_HANDLE, "種類の違うハンドル");
    expect(ptcg_game_status(game, NULL) == PTCG_ERROR_ARGUMENT, "NULL");
    CHECK(ptcg_game_status(game, &status));
    expect(ptcg_game_choose(game, 1 - status.player, 0) == PTCG_ERROR_REFUSED, "相手の番の答え");
    CHECK(ptcg_last_refusal(&refusal));
    printf("相手の番に答えると: %s\n", refusal.data);
    CHECK(ptcg_buffer_free(&refusal));
}

int main(int argc, char **argv) {
    if (argc < 2) {
        fprintf(stderr, "使い方: %s <カードの JSON> [乱数の種]\n", argv[0]);
        return 2;
    }
    expect(ptcg_abi_version() == PTCG_ABI_VERSION, "ヘッダーの版");
    uint32_t random = argc > 2 ? (uint32_t)strtoul(argv[2], NULL, 10) : 1;

    size_t len = 0;
    char *json = read_file(argv[1], &len);
    uint64_t cards = 0;
    CHECK(ptcg_cards_from_json(json, len, &cards));
    free(json);
    ptcg_buffer text = {0};
    CHECK(ptcg_cards_list(cards, &text));
    printf("カードの一覧: %zu バイト\n", text.len);
    CHECK(ptcg_buffer_free(&text));

    uint32_t deck[DECK_SIZE];
    fill_deck(deck);
    char assumption[1024];
    size_t used = (size_t)snprintf(assumption, sizeof assumption, "{\"opponent_deck_list\":[");
    for (int i = 0; i < DECK_SIZE; i++) {
        used += (size_t)snprintf(assumption + used, sizeof assumption - used, "%s%u", i ? "," : "", (unsigned)deck[i]);
    }
    snprintf(assumption + used, sizeof assumption - used, "],\"chance\":\"external\"}");

    uint8_t seed[32];
    make_seed(seed, random);
    const char *options = "{\"max_decisions\":2000}";
    uint64_t game = 0;
    CHECK(ptcg_game_new(cards, deck, DECK_SIZE, deck, DECK_SIZE, seed, options, strlen(options), &game));
    try_mistakes(game);

    ptcg_status now;
    int decisions = 0;
    CHECK(ptcg_game_status(game, &now));
    while (now.waiting == PTCG_WAITING_DECISION) {
        int32_t count = 0;
        CHECK(ptcg_game_choice_count(game, now.player, &count));
        int32_t index = 0;
        if (count > 1) {
            index = now.player == 0 ? search(game, 0, count, assumption, &random) : (int32_t)random_below(&random, count);
        }
        CHECK(ptcg_game_choose(game, now.player, index));
        CHECK(ptcg_game_status(game, &now));
        decisions++;
        if (decisions == 10) {
            /* 途中で保存して、続きから始める。 */
            CHECK(ptcg_game_save(game, &text));
            CHECK(ptcg_game_free(game));
            CHECK(ptcg_game_restore(cards, text.data, text.len, &game));
            CHECK(ptcg_buffer_free(&text));
        }
    }
    expect(now.waiting == PTCG_WAITING_FINISHED && now.end != PTCG_END_FAULT, "対戦の終わり");
    printf("判断 %d 回で終わり。結果 %d、勝ったプレイヤー %d\n", decisions, (int)now.end, (int)now.winner);

    CHECK(ptcg_game_view(game, 0, 0, &text));
    printf("プレイヤー 0 の画面: %zu バイト\n", text.len);
    CHECK(ptcg_buffer_free(&text));

    CHECK(ptcg_game_free(game));
    expect(ptcg_game_free(game) == PTCG_ERROR_HANDLE, "二重の解放");
    CHECK(ptcg_cards_free(cards));
    expect(ptcg_live_objects() == 0, "解放の漏れ");
    return 0;
}
