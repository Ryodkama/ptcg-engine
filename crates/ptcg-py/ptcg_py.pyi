"""ポケモンカードゲームのシミュレータ。強化学習の環境として使う。

見えない情報の扱い:
    `Game.copy`、`Game.save`、`VecEnv.game`、`FinishedGame.final_game` は、相手の手札、山札の並び、これからのコインの
    結果まで含む。複製を進めて手を選ぶ探索は、見えない情報を使う「ずる」になる。探索は、
    `Game.information_set` から作った対戦で行う（`InformationSet`）。
    方策に渡してよいのは、`observe`、`decision`、`encode`（`Batch.encoded`）の結果と、`information_set` だけ。

スレッド:
    `Game.step`、`VecEnv` の `step` と `reset`、`InformationSet.determinize_many`、`GameBatch` の処理は
    GIL を離す。1 つの `Game`、`VecEnv`、`GameBatch` を、
    複数のスレッドから同時に使うと RuntimeError になる。`fork` したプロセスでは、
    フォークの前に作った `VecEnv` を使わない。`GameBatch` のスレッドはプロセスで 1 組なので、前に使って
    いれば、フォークした先では `num_threads=1` のほかは止まる。`spawn` を使う。
"""

from collections.abc import Sequence
from os import PathLike
from typing import Any, Final, Literal, TypedDict, final, type_check_only

from typing_extensions import Buffer

_CardRows = Buffer | Sequence[int] | Sequence[Sequence[int]] | Sequence[Buffer]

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

class ChanceError(PtcgError):
    """コインの結果を待っているので判断が無いか、待っていないのに `apply_chance` を呼んだ。状態は変わらない。

    `chance="external"` で作った対戦だけで起きる。`Game.chance` で確かめてから呼ぶ。
    """

class DeterminizeError(PtcgError):
    """見えるものだけからは、探索用の対戦を作れない。

    自分が答える判断では、どちらの Hidden*Error も起きないはず。相手の判断の間に先読みするときに起きる。
    """

class HiddenChoiceError(DeterminizeError):
    """相手が、見えないカードから選んでいる途中（手札から選ぶ、山札から探す、など）。

    選べる数から見えないカードが分かるので扱わない。相手が答えるのを待ち、次の自分の判断で探索する。
    """

class HiddenCardInEffectError(DeterminizeError):
    """解決中の効果が、見えないカードを選んで持っている。

    効果が終わるまで待つ。答えなければならないときは、探索せずに方策か無作為で選ぶ。
    """

class DeckMismatchError(DeterminizeError):
    """仮定したデッキが、見えているものと合わない。候補から外し、別のデッキで試す。

    候補が無くなったら、見えたカードをデッキに入れて作り直す。
    """

    card_id: int | None
    """見えているのに足りないか、定義に無いカードの ID。枚数か、たねポケモンが合わないときは None。"""

class AssumptionError(DeterminizeError):
    """`determinize_worlds` で指定した所の中身が、分かっていることか、ほかの指定と合わない。"""

    zone: str
    """合わない所。`determinize_worlds` の引数の名前。"""
    card_id: int | None
    """足りないか、定義に無いカードの ID。枚数、位置、たねポケモンが合わないときと、指定が足りないときは None。"""

class SituationError(PtcgError):
    """`InformationSet.situation` か `from_situation` が使えない場面か、書いたことどうしが合わない。"""

    scene: Literal["Setup", "Resolving", "Finished"] | None
    """番の中の行動を選ぶ場面でないときの、場面。`"Resolving"` は、ワザ、効果、きぜつなどの処理の途中。
    合わないことがあるだけなら None。"""

class SaveError(PtcgError):
    """保存と読み込みに失敗した。"""

class ReplayError(PtcgError):
    """対戦の記録を作れないか、読めないか、再生すると違う対戦になる。"""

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
class ChosenUse(TypedDict):
    purpose: str
    """`"ToHand"`、`"Discard"`、`"Damage"` など（engine の `Purpose` の名前。`encoding_schema` の語彙にもある）。"""
    amount: int | None
    """1 匹ごとの量（ダメージの素点、ダメカンの数、回復する HP）。決まっていないか、量が無ければ None。"""

@type_check_only
class ChoicePurpose(TypedDict):
    uses: list[ChosenUse]
    """使いみち。行う順。条件によって行わないことがあるものも含む。効果から分からなければ `"Unknown"`。"""
    remaining: int | None
    """これから選ぶものも含めた、のせるダメカンか、個数で選ぶエネルギーの残りの数。"""
    by_choice: list[str]
    """選択肢ごとに使いみちが違うときの、`actions` と同じ並びの使いみち（きぜつしたポケモンを手札にもどすか、
    ロストゾーンに置くかを選ぶ判断と、行き先の違うエネルギーがある `RetreatEnergy`）。選び終える行動は `"Unknown"`。
    ほかの判断では空。"""

@type_check_only
class Event(TypedDict):
    kind: str
    """種類。`"CardMoved"`、`"AttackUsed"`、`"TurnStarted"` など（engine の `Event` の名前）。"""
    detail: dict[str, Any]
    """中身。カードは観測と同じ `idx` と `id` で書く。見えないカードの移動は `"HiddenCardMoved"` になり、
    カードを出さない。"""

@type_check_only
class Decision(TypedDict):
    player: int
    kind: str
    """何を決めるか。`"MainAction"`、`"TakePrize"` など（engine の `DecisionKind` の名前）。"""
    detail: dict[str, Any]
    purpose: ChoicePurpose | None
    """選んだものの使いみち。効果の中でカードかポケモンかワザを選ぶとき、コストの手札、にげるためのエネルギー、
    サイドを選ぶときと、きぜつしたポケモンの行き先を選ぶとき。ほかの判断では None。"""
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

    def cards(self) -> list[dict[str, Any]]:
        """すべてのカードの、`card` と同じ基本データ。ID の昇順。

        名前、数値、ワザと特性の名前と効果文が入る。`i` 番目は、カードの番号 `i + 1`。変わらないので、1 回だけ
        読んで取っておく。
        """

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
        record_events: bool = False,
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
    def chance(self) -> list[tuple[Literal["heads", "tails"], float]] | None:
        """待っているコインの、起こりうる結果と確率。待っていなければ None。

        `InformationSet` から `chance="external"` で作った対戦だけが待つ。待っている間は、`done` は偽、
        `player` は None、`num_actions` は 0。
        """

    def apply_chance(self, outcome: int) -> bool:
        """コインの結果を `chance` の番号で与え、次の判断かコインまで進める。対戦が終わったら True。

        番号が無ければ InvalidActionError、待っていなければ ChanceError。両方の結果を調べるには、`copy` した
        対戦にそれぞれ与える。
        """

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

    def record_events(self, enabled: bool = True) -> None:
        """これからの出来事を記録するか、やめる。やめると、まだ受け取っていないものは捨てる。

        `Game(record_events=True)` なら、準備から記録する。複製は、まだ受け取っていないものと一緒に引き継ぐ。
        `save` には入らず、`load` した対戦と `InformationSet` から作った対戦は、始めは記録しない。
        """

    def take_events(self, player: int) -> list[Event]:
        """`player` に見える出来事のうち、前に `player` として受け取ったあとのもの。起きた順。

        プレイヤーごとに別々に覚えているので、相手の分を先に受け取っても減らない。記録していなければ
        ValueError。
        """

    def take_events_json(self, player: int) -> str:
        """`take_events` と同じ内容の JSON。"""

    def action_keys(self) -> memoryview:
        """選べる行動ごとの、内容から決まる値。int64[num_actions]。

        行動の番号は、見えないカードが違う対戦では別の行動を指す。値は、カード、場所、数が同じなら同じなので、
        仮定の違う対戦の間で、木の枝を突き合わせるのに使う。1 つの判断の中で値が同じ行動は、同じカードの
        別の 1 枚を選ぶだけなので、どれを選んでもよい。同じ版と同じカードの定義の間でだけ比べられる。
        """

    def information_set(self, player: int | None = None) -> InformationSet:
        """`player` に見えるものだけを残した対戦の様子。`player` を省くと、今答えるプレイヤー。

        見えるものだけで表せなければ HiddenChoiceError か HiddenCardInEffectError。
        """

    def copy(self) -> Game:
        """対戦を丸ごと複製する。見えない情報を含む（モジュールの説明を参照）。"""

    def __copy__(self) -> Game: ...
    def __deepcopy__(self, memo: Any, /) -> Game: ...
    def replay(self) -> Replay:
        """始めから今までの記録。見えない情報を含む。

        `Game` で始めた対戦と、その複製だけが持つ。`load` した対戦と `InformationSet` から作った対戦では ReplayError。
        engine の不具合で終わった対戦からも、報告のために取り出せる。
        """

    def save(self) -> bytes:
        """対戦を保存する。見えない情報を含む。同じ版とカードの定義でだけ読める。"""

    @staticmethod
    def load(cards: CardDb, data: bytes) -> Game:
        """`save` で保存した対戦を読む。読めなければ SaveError。"""

@final
class Replay:
    """1 つの対戦の記録。同じ対戦をやり直せる。

    両者のデッキとシードを持つので、プレイヤーに見せない。`save` と違い、版が変わっても読める。カードの効果が変わって
    違う対戦になるときは、`check` で分かる。
    """

    def to_json(self) -> str:
        """1 行の JSON にする。`ptcg-cli replay` でも使える。"""

    @staticmethod
    def from_json(text: str) -> Replay:
        """`to_json` で作った JSON を読む。読めなければ ReplayError。"""

    @property
    def steps(self) -> int:
        """記録した手の数。"""

    def check(self, cards: CardDb) -> ReplayCheck:
        """再生し、記録と同じ対戦になるかを確かめる。"""

    def timeline(self, cards: CardDb, player: Literal[0, 1] | None) -> dict[str, Any]:
        """場面ごとの盤面、出来事、選択の並び。

        `player` が 0 か 1 なら、そのプレイヤーに見えるものだけで、本人に見せてよい。本人の判断、相手が番の中の行動を選ぶ所、
        終わりを場面にする。違う対戦になる記録では ReplayError。

        `None` なら、両者の手札、山札の並び、サイドを含む。プレイヤーに見せない。違う対戦になったら、そこまでの場面と、
        その場所を `mismatch` に入れる。

        出来事と選択は engine の JSON の形で、`take_events` と `decision` の形とは違う。
        """

    def timeline_json(self, cards: CardDb, player: Literal[0, 1] | None) -> str:
        """`timeline` と同じ内容の JSON。"""

    def html(self, cards: CardDb, player: Literal[0, 1] | None) -> str:
        """`timeline` を 1 手ずつ見る HTML。1 つのファイルで開け、外と通信しない。"""

    def __eq__(self, other: object, /) -> bool: ...

@final
class ReplayCheck:
    """記録を再生して確かめた結果。"""

    @property
    def same(self) -> bool:
        """記録と同じ対戦になったか。"""

    @property
    def mismatch(self) -> str | None:
        """最初の違いの説明。同じ対戦になれば None。"""

    @property
    def mismatch_step(self) -> int | None:
        """違いを見つけるまでに行った手の数。"""

    @property
    def changed_cards(self) -> list[int]:
        """記録したときと定義が違うデッキのカードの ID。使われ方が同じなら、同じ対戦になる。"""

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
        """前の番と今の番のきぜつ、今の番に使ったトレーナーズと特性、最後に使ったワザ、対戦中に 1 回の効果が
        もう働いたカード。int32[行, 列]。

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
class InformationSet:
    """1 人のプレイヤーに見えるものだけを残した対戦の様子。

    元の `Game` とはつながっておらず、相手の手札、山札の並び、これからのコインは持たない。探索する AI には、
    `Game` でなくこれを渡す。

    見えないカードを仮定で埋めた対戦を、何度でも作れる。作った対戦では、見ているプレイヤーの観測が元と同じで、
    自分の判断なら、選べる行動も番号の順まで同じ。選んだ番号を、そのまま元の `Game.step` に渡せる。
    """

    @property
    def player(self) -> int:
        """見ているプレイヤー。"""

    @property
    def num_actions(self) -> int:
        """選べる行動の数。見ているプレイヤーの判断でなければ 0。"""

    def observe(self) -> dict[str, Any]: ...
    def decision(self) -> Decision | None:
        """見ているプレイヤーの判断でなければ None。"""

    def encode(self) -> Encoded: ...
    def action_keys(self) -> memoryview: ...
    def save(self) -> bytes:
        """保存する。見えない情報は含まないので、対戦を進めるプログラムから AI のプログラムに渡せる。

        処理の途中や準備の間も保存できる。同じ版とカードの定義でだけ読める。
        """

    @staticmethod
    def load(cards: CardDb, data: bytes) -> InformationSet:
        """`save` で保存したものを読む。同じ `seed` から、保存する前と同じ対戦ができる。

        版かカードの定義が違うか、壊れていれば SaveError。
        """

    def situation(self) -> dict[str, Any]:
        """番の中の行動を選ぶ場面で分かっていることを、`from_situation` に渡せる辞書にする。

        カードはカード ID で、場のポケモンはバトル場を 0、ベンチを 1 からとする番号で表し、観測の `idx` は
        使わない。ほかの場面では SituationError。
        """

    @staticmethod
    def from_situation(cards: CardDb, situation: dict[str, Any]) -> InformationSet:
        """番の中の行動を選ぶ場面で分かっていることから組み立てる。別のプログラムで進めている対戦から、
        探索を始めるのに使う。

        形は `situation` が返すものと同じ。次のほかは省ける（何も無いか、起きていないとする）。

        - `me`（`"P0"` か `"P1"`）、`scene`（`"MainAction"`）
        - `turn`：`number`（先攻の最初の番が 1）、`first`（先攻のプレイヤー）
        - `own`：`deck_list`（自分のデッキのすべて）、`hand`（`{"id": ...}` の一覧）、`deck` と `prizes`
          （`count`）、`public`
        - `opponent`：`hand`、`deck`、`prizes`（`count`）、`public`
        - `public`：`active`（`card` と `entered_turn`）。サイドや手札のほかの、両者に見えるもの

        次は、選べる行動が変わるので、None のときも書く。

        - ポケモンの `entered_turn`：場に出した番か進化した番。準備で置いて進化していなければ None
        - `used_abilities`、`last_attack`、`earlier_attacks` の `pokemon`：使ったポケモンの番号。もう場にいなければ None

        受けている効果（`effects`）は、カードからは作られないので書く。

        次は両者に見えたことで、あれば書く。省いたときの意味は、それぞれに書いたとおり。

        - ポケモンの `devolved`：退化してから進化していないか。`entered_turn` は退化した番も指す。省くと False で、
          `entered_turn` が今の番なら、今の番に進化したか場に出たとする
        - ポケモンの `attack_damage_taken`：最後の相手の番（今が相手の番なら今の番）に受けたワザのダメージぶんの、
          ダメカンの数。回復しても減らさない。省くと 0
        - ポケモンの `damaged_in_active`：最後の相手の番に、バトル場でワザのダメージを受けたか。省くと False
        - `public` の `bench_capacity`：ベンチの枠の数。省くか None なら、場のスタジアムと特性から決める。それと違う値は
          SituationError
        - `public` の `trims_first`：ベンチの枠の数を最後に変えたスタジアムを、このプレイヤーが出したか。おたがいの
          ベンチを減らすとき、出したプレイヤーから選ぶ。省くか None なら、場のスタジアムが枠の数を変えていれば、
          その持ち主から決める。もう場に無いスタジアムのことは決められないので、False とする。場のスタジアムと
          合わない値は SituationError
        - `public` の `prizes_taken`：前の番と今の番の中で、このプレイヤーがとったサイド（`turn` と `count`）。
          省くと、とっていない
        - `public` の `effects` の `except`：効果を受けたときに場にいて、受けなかったポケモンの番号（「ミスト
          エネルギー」がついていたなど）。省くと、いない
        - `knock_outs` の `attack` の `user_card`：きぜつさせたポケモンのカード ID。省くか None なら、どのカードか
          分からないとし、使ったポケモンの種類で決まる条件は満たさない

        観測の `idx` は付け直すので、選べる行動は元の対戦と同じでも、並びは違うことがある。元の対戦の行動とは
        `action_keys` で突き合わせる。

        処理の途中は、続きの手順が見えるものだけから決まらないので扱わない。書いたことどうしが合わなければ
        SituationError、自分のデッキが決まりに合わなければ DeckError、辞書の形が違うか、知らないキーがあれば
        ValueError。効果の入れ子、くり返しとコインの回数、記録の数には、実際の対戦に十分な上限があり、超えれば
        SituationError になる。
        """

    def determinize(
        self,
        opponent_deck: Sequence[int],
        seed: int,
        *,
        chance: Literal["internal", "external"] = "internal",
    ) -> Game:
        """見えないカードを仮定で埋めた対戦を 1 つ作る。`determinize_many` の 0 番と同じ。

        相手のデッキを `opponent_deck` とし、見えていない残りを、相手の手札、山札、サイドに無作為に分ける。
        自分の山札とサイドも分け直す。どう分けるかと、作った対戦の乱数は、`seed` だけで決まる。判断ごとに
        違う `seed` を渡す。同じ値を使い続けると、似た分け方と同じコインがくり返され、偏りが消えない。

        `chance="external"` なら、コインを投げる所で止まり、`Game.apply_chance` を待つ。山札を切ることと
        無作為に選ぶことは、どちらでも対戦の中の乱数で決まる。判断の数の上限は元の対戦と同じ値で、
        0 から数え直す。

        デッキが見えているものと合わなければ DeckMismatchError、デッキの決まりに合わなければ DeckError。
        """

    def determinize_many(
        self,
        opponent_decks: Sequence[Sequence[int]],
        count: int,
        seed: int,
        *,
        chance: Literal["internal", "external"] = "internal",
        num_threads: int | None = None,
    ) -> GameBatch:
        """対戦を `count` 個、並列に作る。`i` 番目は `opponent_decks[i % len(opponent_decks)]` を仮定する。

        `seed` は、`determinize` と同じく、判断ごとに変える。

        ありそうなデッキは、一覧に何度も入れると重みになる。1 つでも合わないデッキを使えばエラーになるので、
        先に `determinize` で合うものを選ぶ。

        `num_threads` は、作った `GameBatch` の処理でも同時に使うスレッドの数の上限。省くと CPU の数。結果は
        スレッドの数によらない。
        """

    def determinize_worlds(
        self,
        seed: int,
        *,
        opponent_deck_list: _CardRows | None = None,
        own_deck: _CardRows | None = None,
        own_prizes: _CardRows | None = None,
        opponent_deck: _CardRows | None = None,
        opponent_prizes: _CardRows | None = None,
        opponent_hand: _CardRows | None = None,
        opponent_active: _CardRows | None = None,
        opponent_bench: _CardRows | None = None,
        ordered: Sequence[
            Literal["own_deck", "own_prizes", "opponent_deck", "opponent_prizes"]
        ] = (),
        count: int | None = None,
        chance: Literal["internal", "external"] = "internal",
        num_threads: int | None = None,
    ) -> GameBatch:
        """見えない所の中身を指定して、対戦を並列に作る。相手の手札などを予測するモデルの標本を、そのまま渡せる。

        どの引数も、カードの ID の表 `[n, 枚数]` で、`i` 行目を合わせたものが `i` 番目の対戦の仮定。1 行だけか
        1 次元なら、すべての対戦に使う。int64 か int32 の numpy の配列が速い。対戦の数は行の数で、`count` は
        どの表も 1 行のときに使う（省くと 1）。

        - `opponent_deck_list`：相手のデッキの 60 枚。相手の見えない所をすべて指定するなら、省ける。
        - `own_deck`、`own_prizes`、`opponent_deck`、`opponent_prizes`、`opponent_hand`：その所にあるカードの
          すべて。もう分かっているカードも含める。枚数は `observe` で分かる。
        - `opponent_active`、`opponent_bench`：準備の間の、裏向きのポケモン。いなければ省く。

        省いた所は、残りのカードから無作為に決まる。並びも無作為で、`ordered` に書いた所だけは行の順にする
        （山札は上から）。山札の上に戻したカードのように、位置を知っているカードとは合わせる。`opponent_bench` は
        いつも並びの順。`seed` と `chance` は `determinize` と同じ。

        合わない仮定が 1 つでもあれば、対戦は作らない。例外は先頭の仮定のもので、`worlds` に、合わない仮定の
        番号の一覧がある。指定した所が合わなければ AssumptionError、`opponent_deck_list` が見えているものと
        合わなければ DeckMismatchError、相手のデッキが決まりに合わなければ DeckError。
        """

@final
class GameBatch:
    """まとめて進める、探索用の対戦。

    木の探索では、1 段ごとに `num_actions` と `action_keys` を読んで `step` を 1 回呼ぶ。枝を広げるときは `select`、
    葉では `rollout` か `encode` を使う。配列は対戦の順に並び、読むたびに今の様子から作る。
    """

    @property
    def players(self) -> memoryview:
        """今答えるプレイヤー。uint8[n]。終わっているか、コインの結果を待っていれば 255。"""

    @property
    def num_actions(self) -> memoryview:
        """選べる行動の数。int32[n]。コインの結果を待っていれば結果の数（2）、終わっていれば 0。"""

    @property
    def dones(self) -> memoryview:
        """終わったか。bool[n]。"""

    @property
    def outcomes(self) -> memoryview:
        """`OUTCOME_*`。uint8[n]。"""

    @property
    def rewards(self) -> memoryview:
        """プレイヤーごとの報酬。float32[n, 2]。終わっていないか、打ち切った対戦は 0。"""

    @property
    def decisions(self) -> memoryview:
        """答えた判断の数。int32[n]。`InformationSet` から作ったときを 0 とする。長引く手を避けるのに使う。"""

    def step(self, actions: Buffer | Sequence[int]) -> None:
        """対戦ごとに 1 つの番号で答え、次に止まる所まで進める。

        コインの結果を待っている対戦では、結果の番号（0 が表、1 が裏）。-1 の対戦と、終わった対戦は進めない。
        選べない番号が 1 つでもあれば InvalidActionError で、どの対戦も進めない。
        """

    def rollout(self, seed: int, max_decisions: int | None = None) -> None:
        """対戦ごとに、行動を無作為に選んで進める。

        これから出るコインと山札の切り方も決め直す。結果は `seed` と何番目かだけで決まり、同じ対戦の複製も
        別々に進む。同じ対戦から何度も試すときは、毎回 `seed` を変える。

        終わるまでか、`max_decisions` 回の判断に答えるまで。この一組を書き換えるので、残すなら先に `select` する。
        """

    def select(self, indices: Buffer | Sequence[int], seed: int | None = None) -> GameBatch:
        """`indices` の対戦を、この順に複製した新しい一組。

        同じ番号を何度書いてもよい。例えば `numpy.repeat(numpy.arange(n), k)` で、どの対戦も `k` 個ずつになる。
        対戦の無い番号は IndexError。

        `seed` を省くと、これから出るコインと山札の切り方まで同じ複製になる。続けて `step` すると、同じ行動は
        同じ結果になるので、行動どうしを同じ運で比べるときに使う。別々の続きを試すときは `seed` を渡すと、
        `seed` と新しい番号で決め直す。`rollout` は、どちらでも決め直す。
        """

    def encode(self, player: int | None = None) -> Encoded:
        """対戦ごとの観測と選べる行動の配列。

        `player` を省くと、答えるプレイヤーから見る。いなければ、元の `InformationSet` のプレイヤー。
        """

    def action_keys(self) -> tuple[memoryview, memoryview]:
        """`Game.action_keys` を続けた int64[行] と、区切りの int64[n + 1]。

        コインの結果を待っている対戦では 0 と 1、終わった対戦では 0 行。
        """

    def record_events(self, enabled: bool = True) -> None:
        """すべての対戦で、これからの出来事を記録するか、やめる。始めは記録しない。"""

    def take_events(self, index: int, player: int) -> list[Event]:
        """`index` 番目の対戦の `Game.take_events`。"""

    def game(self, index: int) -> Game:
        """`index` 番目の対戦の複製。"""

    def __len__(self) -> int: ...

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
        record_events: bool = False,
    ) -> VecEnv:
        """対戦ごとに、`decks` からプレイヤーそれぞれのデッキを無作為に選ぶ。

        `record_events` を真にすると、`take_events` で出来事を受け取れる。終わった対戦の残りは
        `keep_final` で残した `FinishedGame.final_game` から受け取る。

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
    def take_events(self, env: int, player: int) -> list[Event]:
        """`Game.take_events` と同じ。対戦が終わると、次の対戦の出来事になる。"""

    def game(self, env: int) -> Game:
        """`env` 番目の対戦の複製。見えない情報を含む（モジュールの説明を参照）。"""

    def game_index(self, env: int) -> int: ...
    def deck_indices(self, env: int) -> tuple[int, int]: ...
    @property
    def num_envs(self) -> int: ...
    def __len__(self) -> int: ...
