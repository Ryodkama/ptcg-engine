"""ポケモンカードゲームのシミュレータ。強化学習の環境として使う。

見えない情報の扱い:
    `Game.copy`、`Game.save`、`VecEnv.game`、`FinishedGame.final_game` は、相手の手札、山札の並び、これからのコインの
    結果まで含む。複製を進めて手を選ぶ探索は、見えない情報を使う「ずる」になる。見えない情報を
    仮のものに入れ替える determinize は engine にはあるが、Python からはまだ使えない（#209）。それまで、
    公平な探索には使えない。
    方策に渡してよいのは、`observe`、`decision`、`encode`（`Batch.encoded`）の結果だけ。

スレッド:
    `Game.step` と `VecEnv` の `step`、`reset` は GIL を離す。1 つの `Game` や `VecEnv` を、
    複数のスレッドから同時に使うと RuntimeError になる。`fork` したプロセスでは、
    フォークの前に作った `VecEnv` を使わない（`spawn` を使う）。
"""

from collections.abc import Sequence
from os import PathLike
from typing import Any, Final, Literal, TypedDict, final, type_check_only

from typing_extensions import Buffer

# 型の確認だけに使う名前。実行時には無い。
_Rules = Literal["official", "cabt_compatible"]

ENCODING_VERSION: Final[int]
"""`Encoded` と `CardDb.features` の、列の並びと意味の版。変わると、前の版で学んだ重みは使えない。

カードを足しても変わらない（`CardDb.card_number` を参照）。"""

OUTCOME_NONE: Final[int]
"""対戦は続いている。"""
OUTCOME_WIN_P0: Final[int]
OUTCOME_WIN_P1: Final[int]
OUTCOME_DRAW: Final[int]
OUTCOME_ABORTED: Final[int]
"""判断か処理の数の上限で打ち切った。学習では、終端ではなく打ち切り（truncated）として扱う。

打ち切ったときの価値を見積もるには、`VecEnv` に `keep_final=True` を渡し、
`FinishedGame.final_game` を観測する。
"""
OUTCOME_ERROR: Final[int]
"""engine の不具合で続けられない。"""

class PtcgError(Exception):
    """このモジュールの例外の親。引数の誤りは組み込みの例外になる。値の誤りは、負の数や大きすぎる数も
    含めて ValueError、型の誤りは TypeError。"""

class CardDataError(PtcgError):
    """カードのデータを読めない。"""

class DeckError(PtcgError):
    """デッキのファイルを読めないか、デッキを受け付けない。"""

    problems: list[str]

class InvalidActionError(PtcgError):
    """選べない行動。負の数や大きすぎる数も含む。状態は変わらない。"""

class GameFinishedError(PtcgError):
    """対戦はもう終わっている。"""

class SaveError(PtcgError):
    """保存と読み込みに失敗した。"""

class EngineError(PtcgError):
    """engine の不具合（panic を含む）。その対戦は終わりになり、`outcome.kind` は "error"。"""

@type_check_only
class CardRef(TypedDict):
    idx: int
    """対戦の中の 1 枚を指す番号。観測の `idx` と同じ。"""
    id: int | None
    name: str | None

@type_check_only
class Action(TypedDict):
    index: int
    """`step` に渡す番号。"""
    kind: str
    """種類。`"Attach"`、`"Attack"`、`"EndTurn"` など（engine の `Choice` の名前）。"""
    fields: dict[str, CardRef | int]
    """中身。例：`"Attach"` は `energy` と `to`、`"Attack"` は `attack`。"""
    text: str
    """人が読むための説明。形は決めない。"""

@type_check_only
class Decision(TypedDict):
    player: int
    kind: str
    """何を決めるか。`"MainAction"`、`"TakePrize"` など（engine の `DecisionKind` の名前）。"""
    detail: dict[str, Any]
    picked: int
    """1 つずつ選ぶ判断で、もう選んだ数。"""
    min_picks: int
    max_picks: int
    actions: list[Action]
    """選べる行動。並びは、同じ状態ならいつも同じ。"""

@type_check_only
class Column(TypedDict):
    name: str
    meaning: Literal["number", "flag", "category", "card", "entity", "key"]
    """値の意味。

    - `"number"`：大小に意味のある数。
    - `"flag"`：0 か 1。
    - `"category"`：`vocabulary` の番号。0 は「無し」。
    - `"card"`：カードの番号（`CardDb.features` の行）。0 は「無し」か「見えない」。
    - `"entity"`：同じ観測の `entities` の行。観測ごとに 0 から数える。-1 は「無し」か「見えない」。
      そのまま添字にすると最後の行を指すので、1 を足して先頭に空の行を置くか、マスクする。
    - `"key"`：等しいかだけに意味がある番号。
    """
    vocabulary: str | None
    padding: int
    """`Encoded.padded` が、足りない行を埋める値。`"entity"` は -1、ほかは 0。"""
    description: str

@type_check_only
class EncodingSchema(TypedDict):
    version: int
    """`ENCODING_VERSION`。"""
    dtype: Literal["int32"]
    tables: dict[
        Literal["globals", "entities", "pokemon", "effects", "resolving", "history", "actions", "cards"],
        list[Column],
    ]
    """列の順の一覧。`"cards"` は `CardDb.features`。"""
    vocabularies: dict[str, list[str]]
    """番号の順の名前。0 番は `"none"`。"""

def encoding_schema() -> EncodingSchema:
    """配列の列の名前、意味、語彙。"""

@final
class CardDb:
    """読み込んだカードの定義。変化せず、スレッドの間で共有できる。"""

    @staticmethod
    def load(path: str | PathLike[str]) -> CardDb:
        """carddata が書いた JSON のファイルを読む。読めなければ CardDataError。"""

    @staticmethod
    def from_json(json: str) -> CardDb: ...
    def card(self, card_id: int) -> dict[str, Any] | None:
        """カードの基本データ。"""

    def card_number(self, card_id: int) -> int | None:
        """配列に出るカードの番号。

        カードを ID の昇順に並べた 1 からの番号なので、同じカードのファイルなら変わらない。
        カードを足したファイルでは、番号も、`features` の `name`、`evolves_from`、`definition` の値も
        ずれるが、`ENCODING_VERSION` は変わらない。学んだ埋め込みは `card_ids` と一緒に保存し、
        ID で引き直す。
        """

    def card_ids(self) -> memoryview:
        """カードの番号ごとの、公式のカード ID。int64[len + 1]。0 番は 0。"""

    def features(self) -> memoryview:
        """カードの番号ごとの、変わらない性質（種類、HP、ワザなど）。int32[len + 1, 列]。0 番はすべて 0。

        呼ぶたびに作るので、1 回だけ呼んで取っておく。効果文は `card` で読める。
        """

    def is_supported(self, card_id: int) -> bool:
        """カードの効果がすべて書いてあるか。"""

    def deck_problems(self, deck: Sequence[int]) -> list[str]:
        """デッキの問題の一覧。対戦に使えるなら空。"""

    def check_deck(self, deck: Sequence[int]) -> None:
        """対戦に使えなければ DeckError。"""

    def __len__(self) -> int: ...

def read_deck(path: str | PathLike[str]) -> list[int]:
    """デッキのファイルを読む。1 行に `<枚数> <カード ID>` で、`#` から行の終わりまでは読み飛ばす。

    形が違えば DeckError。デッキの決まりは確かめない（`CardDb.check_deck`）。
    """

@final
class Outcome:
    """対戦の結果。"""

    @property
    def kind(self) -> Literal["win", "draw", "aborted", "error"]:
        """`"aborted"` は上限での打ち切り、`"error"` は engine の不具合。引き分けとは分ける。"""

    @property
    def winner(self) -> int | None: ...
    @property
    def reason(self) -> str | None:
        """打ち切りか不具合の理由。"""

    @property
    def rewards(self) -> tuple[float, float]:
        """プレイヤー 0 と 1 の報酬。勝ちは 1、負けは -1、ほかは 0。"""

@final
class Game:
    """1 つの対戦。"""

    def __new__(
        cls,
        cards: CardDb,
        decks: Sequence[Sequence[int]],
        seed: int | bytes,
        *,
        max_decisions: int | None = 10_000,
        tiebreak: bool = False,
        rules: _Rules = "official",
    ) -> Game:
        """対戦を始め、最初の判断まで進める。

        `decks` はプレイヤー 0 と 1 のデッキの 2 つ。`seed` は 0 以上 2^64 未満の整数か、32 バイト。`max_decisions` は判断の数の上限で、
        達すると打ち切る。デッキが検証を通らなければ DeckError。
        """

    def reset(
        self,
        seed: int | bytes,
        decks: Sequence[Sequence[int]] | None = None,
    ) -> None:
        """同じ設定で始め直す。`decks` を省くと、同じデッキを使う。"""

    def step(self, action: int) -> bool:
        """選べる行動の番号で答え、次の判断まで進める。対戦が終わったら True。

        選べない番号なら InvalidActionError、終わった対戦なら GameFinishedError。
        """

    @property
    def done(self) -> bool: ...
    @property
    def player(self) -> int | None:
        """今答えるプレイヤー。同じプレイヤーが続けて答えることも、相手の番に答えることもある。"""

    @property
    def num_actions(self) -> int:
        """選べる行動の数。1 のこともある。終わっていれば 0。"""

    @property
    def outcome(self) -> Outcome | None: ...
    @property
    def turn(self) -> int:
        """番の数。準備の間は 0。"""

    @property
    def decisions(self) -> int:
        """答えた判断の数。"""

    def decision(self) -> Decision:
        """今の判断と、選べる行動の説明。答えるプレイヤーの手札などを含むので、相手には見せない。

        カードは、答えるプレイヤーに見えるものだけを出す。
        """

    def observe(self, player: int) -> dict[str, Any]:
        """`player` から見える対戦の様子。相手の手札や山札は、枚数と、知っているカードだけを含む。

        `decision` は、`player` が答える判断のときだけ入る。`decision["choices"]` の並びは、
        `step` に渡す番号と同じ。
        """

    def observe_json(self, player: int) -> str:
        """`observe` と同じ内容の JSON。"""

    def encode(self, player: int | None = None) -> Encoded:
        """`player` の観測と、`player` が答える判断の行動を、数の配列にする（1 つの観測）。

        `player` を省くと、今答えるプレイヤーで、終わった対戦なら GameFinishedError。
        ほかのプレイヤーか、終わった対戦では、`decision` は 0 で、行動は 0 行。
        見えないカードは出さない。
        """

    def copy(self) -> Game:
        """対戦を丸ごと複製する。見えない情報を含む（モジュールの説明を参照）。"""

    def __copy__(self) -> Game: ...
    def __deepcopy__(self, memo: Any, /) -> Game: ...
    def save(self) -> bytes:
        """対戦を保存する。見えない情報を含む。同じ版とカードの定義でだけ読める。"""

    @staticmethod
    def load(cards: CardDb, data: bytes) -> Game:
        """`save` で保存した対戦を読む。読めなければ SaveError。"""

@final
class Matchup:
    """全体のシードと対戦の番号から決まる、デッキの組と対戦のシード。

    `VecEnv` と `ptcg-cli random` も、同じ決め方で対戦を作る。
    """

    def __new__(cls, seed: int, game_index: int, num_decks: int) -> Matchup: ...
    @property
    def decks(self) -> tuple[int, int]:
        """プレイヤー 0 と 1 のデッキの番号。"""

    @property
    def seed(self) -> bytes:
        """`Game` に渡すシード。"""

@final
class RandomChooser:
    """選べる行動から無作為に選ぶ。`ptcg-cli random` と同じ列になる。"""

    def __new__(cls, seed: int, game_index: int = 0) -> RandomChooser: ...
    def choose(self, num_actions: int) -> int: ...

@final
class FinishedGame:
    """終わった対戦の記録。"""

    @property
    def env(self) -> int: ...
    @property
    def game_index(self) -> int:
        """対戦の番号。`n` 個の環境の `i` 番目は、`i`、`i + n`、`i + 2n`、… を順に行う。"""

    @property
    def decks(self) -> tuple[int, int]: ...
    @property
    def outcome(self) -> Outcome: ...
    @property
    def turns(self) -> int: ...
    @property
    def decisions(self) -> int: ...
    @property
    def final_game(self) -> Game | None:
        """最後の状態。`VecEnv` に `keep_final=True` を渡したときだけ持つ。

        打ち切った対戦（`OUTCOME_ABORTED`）では、次の状態の価値を
        `final_game.observe(player)` か `final_game.encode(player)` から見積もれる。
        `player` には、価値を求めたい側を渡す。打ち切ると次の判断は残らないので、`encode` の
        `decision` は 0、行動は 0 行になり、次に答えるはずだったプレイヤーは分からない
        （`turn_side` は番のプレイヤーで、同じとは限らない）。
        見えない情報を含む（モジュールの説明を参照）。
        `==` では比べない。
        """

@final
class Encoded:
    """1 つ以上の観測と、それぞれの選べる行動の配列。

    列の意味は `encoding_schema` にある。自分と相手は、観測するプレイヤーから見る。
    行の数が観測ごとに違う 6 つの配列は続けて並べ、`i` 番目の観測の行は、
    `entities[entity_offsets[i]:entity_offsets[i + 1]]` のように取り出す。

    pickle できない。別のプロセスに渡すか保存するときは、`numpy.array(encoded.entities)` のように
    配列ごとに写す。
    """

    @property
    def globals(self) -> memoryview:
        """番、枚数、判断の種類など。int32[n, 列]。"""

    @property
    def entities(self) -> memoryview:
        """見えているカード。1 枚 1 行で、場のポケモンが先頭に並ぶ。int32[行, 列]。"""

    @property
    def entity_offsets(self) -> memoryview:
        """int64[n + 1]。"""

    @property
    def pokemon(self) -> memoryview:
        """場のポケモンの、継続効果を反映した今の値と、この番に起きたこと。int32[行, 列]。

        観測の中の `k` 番目の行は、`entities` の `k` 番目の行のポケモン。
        """

    @property
    def pokemon_offsets(self) -> memoryview:
        """int64[n + 1]。"""

    @property
    def effects(self) -> memoryview:
        """ポケモンとプレイヤーが受けている効果。int32[行, 列]。"""

    @property
    def effect_offsets(self) -> memoryview:
        """int64[n + 1]。"""

    @property
    def resolving(self) -> memoryview:
        """解決している途中のワザ、特性、トレーナーズ、どうぐの効果。内側（次に進むもの）が先。int32[行, 列]。"""

    @property
    def resolving_offsets(self) -> memoryview:
        """int64[n + 1]。"""

    @property
    def history(self) -> memoryview:
        """前の番と今の番のきぜつ、今の番に使ったトレーナーズと特性、最後に使ったワザ。int32[行, 列]。

        「前の相手の番に、自分のポケモンがきぜつしていたなら」などの条件を決める。
        """

    @property
    def history_offsets(self) -> memoryview:
        """int64[n + 1]。"""

    @property
    def actions(self) -> memoryview:
        """選べる行動。観測の中の行の番号を `step` に渡す。int32[行, 列]。"""

    @property
    def action_offsets(self) -> memoryview:
        """int64[n + 1]。"""

    def padded(
        self,
        table: Literal["entities", "pokemon", "effects", "resolving", "history", "actions"],
        width: int | None = None,
    ) -> tuple[memoryview, memoryview]:
        """行の数をそろえた int32[n, width, 列] と、行があるかの bool[n, width]。

        足りない行は、`"entity"` の列を -1、ほかの列を 0 で埋める（`Column.padding`）。0 が本物の値と
        重なる列もあるので、行があるかはマスクで見る。`width` を省くと、最も多い観測に合わせる（少なくとも 1）。
        収まらない観測があれば ValueError で、黙って切り捨てない。
        """

@final
class Batch:
    """対戦ごとの今の判断と、直前の `step` で終わった対戦の結果。

    配列は `memoryview` で、`numpy.asarray(batch.players)` なら複製せずに配列になる。
    `step` のたびに新しく作るので、取っておいても書き換わらない。

    `dones[i]` が真のとき、`outcomes[i]` と `rewards[i]` は終わった対戦のもの、`players[i]` と
    `num_actions[i]` は次の対戦のもの。
    """

    @property
    def players(self) -> memoryview:
        """今答えるプレイヤー。uint8[n]。"""

    @property
    def num_actions(self) -> memoryview:
        """選べる行動の数。int32[n]。"""

    @property
    def dones(self) -> memoryview:
        """対戦が終わり、次の対戦を始めたか。bool[n]。"""

    @property
    def outcomes(self) -> memoryview:
        """`OUTCOME_*`。uint8[n]。"""

    @property
    def rewards(self) -> memoryview:
        """プレイヤーごとの報酬。float32[n, 2]。"""

    @property
    def finished(self) -> list[FinishedGame]: ...
    @property
    def encoded(self) -> Encoded | None:
        """答えるプレイヤーの観測と、選べる行動の配列。`VecEnv` に `encode=True` を渡したときだけ持つ。"""

@final
class VecEnv:
    """たくさんの対戦を並列に進める環境。

    2 人の対戦なので、対戦ごとに答えるプレイヤーが違う。`Batch.players` で確かめる。
    結果は `seed` と行動だけで決まり、スレッドの数によらない。
    """

    def __new__(
        cls,
        cards: CardDb,
        decks: Sequence[Sequence[int]],
        num_envs: int,
        seed: int,
        *,
        num_threads: int | None = None,
        keep_final: bool = False,
        encode: bool = False,
        max_decisions: int | None = 10_000,
        tiebreak: bool = False,
        rules: _Rules = "official",
    ) -> VecEnv:
        """対戦ごとに、`decks` からプレイヤーそれぞれのデッキを無作為に選ぶ。

        `num_threads` を省くと CPU の数。`keep_final` を真にすると、終わった対戦の最後の状態を
        `FinishedGame.final_game` に残す。`encode` を真にすると、`Batch.encoded` を作る。
        """

    def current(self) -> Batch:
        """今の判断。最初の行動を決めるのに使う。"""

    def reset(self, seed: int) -> Batch:
        """すべての対戦を、`seed` の最初の番号から始め直す。"""

    def step(self, actions: Buffer | Sequence[int]) -> Batch:
        """対戦ごとに 1 つの行動を行う。終わった対戦は、次の番号の対戦で始め直す。

        `actions` は長さ n の整数の列。int64 か int32 の配列なら速い。
        配列は 1 次元で、バイトの順番がこの機械と同じものにする。違えば ValueError。
        選べない番号が 1 つでもあれば InvalidActionError で、どの対戦も進めない。
        """

    def random_actions(self) -> memoryview:
        """対戦ごとに無作為に選んだ行動。int64[n]。`step` の前に 1 回だけ呼ぶ。

        呼ぶたびに対戦ごとの乱数が進む。`ptcg-cli random` と同じ列になる。
        """

    def observe(self, env: int, player: int | None = None) -> dict[str, Any]:
        """`env` 番目の対戦の観測。`player` を省くと、今答えるプレイヤー。

        `env` を取るメソッドは、0 以上 `num_envs` 未満でなければ IndexError。
        """

    def decision(self, env: int) -> Decision: ...
    def game(self, env: int) -> Game:
        """`env` 番目の対戦の複製。見えない情報を含む（モジュールの説明を参照）。"""

    def game_index(self, env: int) -> int: ...
    def deck_indices(self, env: int) -> tuple[int, int]: ...
    @property
    def num_envs(self) -> int: ...
    def __len__(self) -> int: ...
