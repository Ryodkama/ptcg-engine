# 分析 1：コア（盤面の状態、ゲームの進行、乱数、状態のコピー）

対象は C++ 版エンジン（cabt Engine）の次のファイルです。行番号は分析した時点（2026-12-11）のものです。

State.h、Types.h、Card.h、PlayerState.h、BattleData.h、Game.h、GameFunction.h、GameProc.h、GameUtil.h、SetupProc.h、CardMove.h、FixedList.h、Binary.h、Core.h、Framework.h、Search.h、TargetList.h、All.h

ソースは読んだだけで、変更・ビルド・実行はしていません。

## 1. 構成

### データの持ち方

- `State`（State.h:110-237）がゲーム全体を持ちます。`turn` から `options` までが固定レイアウトの部分で、スカラー値、選択の状態、効果とワザの実行中の文脈、`turnHistories[3]`、各種の領域（`stadium`、`looking`、`selectedList`、`eachList`、`playing`、`checkList`）、`players[2]`、`allCard[128]` が並びます。その後ろに、選択肢、対象の一覧、3 種類のトリガーのスタック、ターンごとの履歴、`functionStack`、ログなど、約 15 個の `std::vector` があります。`turn` の前には `Game* game` があります。
- `PlayerState`（PlayerState.h:33-147）は、`active`（容量 1）、`bench`（8）と、サイド・手札・山札・トラッシュ・エネルギー・どうぐ・進化前・一時置き場を持ちます。後ろの 8 つはどれも `FixedList<CardRef,61>` です。状態の情報はビットフィールドと無名構造体の union に入っていて、整数のメンバーへの代入でまとめて消します（`turnState = 0`）。
- `Card`（Card.h:192-399）はカード 1 枚ごとの変化する状態です。約 100 個のフラグや修正値を union（`continualState`、`turnState`、`nextTurn` など）に詰めています。`CardMaster` は変化しない定義で、グローバルの `CardTable`・`SkillTable`・`AttackTable`・`NameTable`（Card.h:158-161）に入っています。
- `CardRef` は `allCard` への `unsigned char` の添字です。0 が空、1 と 2 がプレイヤーを表す擬似カードです（State.h:653、BattleData.h:24-29）。
- `AreaRef = {CardRef, moveCounter}` です。`State::moveCounter` はゲーム全体の通し番号で、カードが場に出入りするたびに `cardMoved()` が新しい値を振ります（State.h:712-761）。`AreaRef` は弱い参照で、その後カードが動いていれば `checkGetCard` は空を返します（State.h:678）。
- カードの付属関係（エネルギー、どうぐ、進化前）は暗黙です。付属カードの `attachMoveCounter` がポケモンの `moveCounter` と等しいとき、そのポケモンに付いているとみなします。問い合わせのたびに、持ち主のエネルギー・どうぐ・進化前の一覧を全部たどります（State.h:836-1061、1332-1385）。

### ゲームの進行

コルーチンや再帰ではなく、明示的な継続（continuation）のスタックで進めます。

- `functionStack` は `GameFunction`（関数の番号、最大 3 個の int 引数、`callCount`/`calledCount`）の `vector` です（GameFunction.h:34-48）。
- 各処理は、仕事を終えるか、自分の続きを積んで（「After… を積んでから X を呼ぶ」など）戻ります。`callFunction()`（State.h:1695-1731）は先頭の処理を実行し、`callCount` 回呼んだか `isBreak` が立ったら取り除きます。
- `step()`（State.h:1735-1753）は、`selectType != None`（判断待ち）になるまで処理を呼び続けて戻ります。エージェントが `selected` を入れ、呼び出し側がもう一度 `step()` を呼びます。`ApiSelect` と `Search::step` は、`selectMax == 0` の判断を自動で飛ばします（Api.h:134-137）。
- 関数ポインタは、手で並べた約 115 個の一覧 `FunctionTable`（決まった順で登録）と、ポインタのアドレスを鍵にした逆引きの表で、番号に変えて保存できるようにしています（BattleData.h:89-210）。

### 対戦の流れ

- 準備：`SetupGame`（SetupProc.h:244）が山札を切り、先攻・後攻を聞きます。7 枚引く、マリガン、相手の追加ドロー（任意）、サイド、ベンチへの配置を行い（SetupProc.h:76-224）、`TurnStart` を呼びます。
- 番：`TurnStart`（GameProc.h:957）が山札切れ（負け）を確かめてから引き、`ToMain` → `MainSelect` に進みます。`MainSelect`（GameProc.h:749-948）が選べる行動をすべて作り、`SelectedMain` が選ばれた行動を実行します。
- 番の終わり：`TurnEnd` → `TurnEnd2` → `PokemonCheckup` → `PokemonCheckupEnd` → `TurnStart`。間で `Refresh` とトリガーの解決を行います。
- 勝敗：`finishCheck` がサイドを取りきったこと、場にポケモンがいないことを確かめ、両方が同時に起きたら引き分けにします（State.h:372-399）。山札切れは `TurnStart` で確かめ、効果による勝ちもあります。上限として、エージェントの判断 3000 回で引き分け（BattleData.h:71）、1 つの番で 10000 回の行動で番を強制終了、10000 番目で引き分けがあります（GameProc.h:758-765）。

### 乱数

- `Game` ごとに `std::mt19937` を 1 つ持ちます（Game.h:59）。山札を切るのは `std::shuffle`（CardMove.h:258-270）、コインは `rng() % 2`（SelectProc.h:56）です。
- `deviceRand` が立っていると、代わりに `std::random_device` を使います。`ApiBattleStart` がこれを立てるので（Api.h:33）、公式の対戦は再現できません。
- `manualCoin` を立てると、コイン投げのたびに「はい・いいえ」の判断になり、探索でコインの結果を列挙できます。

### 状態のコピーと保存

- `State` は既定のコピー代入でコピーします。
- `serialize`（State.h:243-260）は、`&turn` から `&options` までの生のバイトを書き、続けて各 vector を長さと生の `T` のバイトで書きます。結果は、文字 'A' の連続を圧縮した base64 にします（Binary.h）。
- 相手に見せない情報は、送る前に `erasePlayerData`（State.h:288-315）で消します。見えないカードとその参照を 0 にしますが、一覧の枚数は残します。

### Search.h と TargetList.h

- `Search` は `State` の複製を 128 個ずつ確保する置き場です（Search.h:48、227-241）。API を通じてエージェントに探索の木を提供します。`start` はエージェントが渡した推測で見えないカードを埋め（determinization）、`step(id, 選択)` はノードを複製して進めます。ノードの番号は増える一方です。
- `TargetList.h` は、`Target` の条件（領域と条件）を評価して `vector<AreaRef>` にします。`IsTargetSingle` は `TargetType` の大きな switch（TargetList.h:11-560）で、`TargetList` は Me、Effected、TriggerSubject、Attach などの擬似領域を解決します（585-757）。

## 2. 問題点

### 重要度：高

- **探索用の複製が `Game*` を共有しています。** すべての複製が同じ乱数、同じ作業用の vector、同じ設定を使います。`Search::start` は `s.game->config.manualCoin` を本番の対戦にまで書き込みます（Search.h:160）。そのため探索すると本番の乱数が進み、シードによる再現が壊れます。探索の分岐を並列に実行することもできません。
- **作業用の領域が `Game` にあり、`const` のメソッドから書き換えられています。** `energyCount`、`typeEnergyCount`、`getEnergies` はどれも `game->energyList` や `game->cardList` に書き込みます（State.h:992-1026、TargetList.h:311-389）。入れ子で呼ぶと呼び出し元の領域を上書きします。例えば `MainSelect` は 898 行目で `energyList` を埋めますが、902 行目より前に `canAttack` → `energyCount` がそれを上書きし、941 行目で `CanRetreat` がまた使います。今は偶然動いている状態です。
- **実際のバグ：** `attachedToolPositionFromOption` は `ps.tool` をループしながら `ps.energy[i]` を読んでいます（State.h:899-900）。今は使われていない `attachedCardRefFromOption` からしか呼ばれません。
- **保存の形式がコンパイラのメモリレイアウトに依存しています。** パディングのバイト、ビットフィールドの配置（bool のビットフィールドを型の混ざった構造体に詰める方法は MSVC と GCC/Clang で違います）、エンディアン、構造体の `sizeof` をそのまま書いています。`BinaryReader` は範囲を確かめません（Binary.h:118-138、173-176）。`readInt` はバイトを符号ビットへシフトしていて（`buf[pos+3] << 24`）、未定義動作です。
- **関数の表の番号が壊れやすいです。** 番号は登録順で決まり、`void*` にキャストした関数のアドレスを鍵にしています（C++ では条件付きでしか認められていません）。同じ中身の関数をまとめる最適化（MSVC の `/OPT:ICF`）で、`ReservedFunction1/2/3` のような関数が 1 つにまとめられると、2 つの項目が衝突します。新しい継続は手で登録する必要があり、登録漏れは実行時に `.at()` で初めて分かります。
- **OS をまたいだ決定性がありません。** 同じシードでも、`std::shuffle` の結果は libstdc++、libc++、MSVC で違います。mt19937 の状態は、保存する `State` に含まれません。
- **見せない情報の消し方が「消すものを列挙する」方式です。** `targetList` は準備のときにしか消しません（State.h:310）。トリガーのスタック、`koList`、`turnPlay` に残った参照から、変わらないカードの添字が見え、添字はデッキリストの順からカードを特定する手がかりになります。この方式は、`clear()` と `operator=` がたまたま一覧の後ろを 0 のまま残すことにも頼っています（Api.h:101-103）。

### 重要度：中

- **未定義動作と型の読み替えが多くあります。**
    - Card.h、PlayerState.h、State.h での、union の中の無名構造体と、有効でないメンバーの読み書き。
    - `State::clear()` が、自明にコピーできない型を含む範囲を memset しています（State.h:238-241）。
    - `FixedList::push_front` が容量を確かめません（FixedList.h:38-44）。
    - `take()` が添字を確かめる前に要素を読みます（FixedList.h:169）。
    - `isFull()` が `Capacity-1` で真を返します（FixedList.h:68）。
- **値を黙って切り捨てます。**
    - `CardRef(int)` → `unsigned char`。
    - `callCount` が `unsigned char` で（GameFunction.h:42-48）、コインやループの回数が 255 までに限られます。
    - `abilityUsed` が `CardId`（int）を `short` で持ちます（Card.h:214）。
    - 効果の添字が `signed char` です。
- **固い上限があります。** `allCard[128]` は、予約の 3 枠とデッキ 2 つ分の 120 枚を除くと、残りは 5 枠です。ほかに、61 枚の `CardList`、8 枠のベンチ、ログの引数 7 個があります。
- **ルールが日本語名の文字列に依存しています。** 例：`u8"イーブイ"`、`u8"プリズムタワー"`（State.h:1274、GameProc.h:841）、名前が等しいかで判定する進化（State.h:1278）。
- **領域の管理に食い違いがあります。** `temporary` には `cardMoved` を通さずに直接追加していて（SelectProc.h:374）、`card.area` と実際に入っている一覧が食い違います。`pushCardRef` に Temporary の分岐がありません。`SelectedSetupBenchPokemon` は、順番を決めるために 2 つのバトル場のポケモンの `moveCounter` を入れ替えています（SetupProc.h:46-48）。
- **API が使いにくいです。** `MoveCard` は 10 個の int と bool を位置で受け取り、`openType` に `false` を渡している呼び出しがあります（GameProc.h:124）。移動が妨げられても黙って戻ります。
- **時間制限の単位が誤っています。** `timeLimit*1000` で初期化しているのに、秒で減らしています（BattleData.h:58 と Game.h:101-107）。実時間を使うので、結果が決定的でなくなります。
- **探索の置き場が漏れ、際限なく増えます。** 選択が不正だと 1 枠が漏れ（Search.h:178-183）、`searchList` は詰め直されず、各ノードが `State` 全体のコピーです（内部に約 22KB と、約 15 個の vector の確保）。

### 重要度：低（移植性・テストのしやすさ）

- `Exception()` は標準エラー出力に書いてから例外を投げます。リリースビルドでは `assert` が無効になり、`getCard(0)` の確認（State.h:670）も消えます。
- `checkPlayerSelect` は、60 個を超えて選ぶと重複の確認を飛ばします（State.h:1757）。
- `Game::selecting` はどこからも設定されません。
- MSVC を前提にしています（vcxproj、`__declspec`）。
- テストが無く、ログから状態を再現する手段もありません。
- どの問い合わせも、付属関係を線形にたどります。

### 並列実行について

グローバルの表は `InitializeAll()` の後は実質的に読み取り専用なので、別々の `BattleData` を別々のスレッドで動かすことはできます。ただし初期化はスレッドセーフではなく、1 つの対戦の探索用の複製は同時に動かせません。

## 3. Rust 版への提案

### 残す設計

- 明示的なスタックで中断と再開を行い、`step()` が判断待ちまで進める作り（コルーチンを使わない）。
- 番号の振り直しで古い参照を無効にする、弱い `AreaRef`。
- 小さな整数で指すカードの置き場（アリーナ）。
- 安価な固定容量の領域。
- `Search` の determinization の考え方。
- `manualCoin` による偶然のノード。

### 型

- `CardId(u16)` と `CardIdx(u8)` の newtype。空は `Option<CardIdx>`（または `NonZeroU8`）で表す。
- `AreaRef { idx, gen: u32 }`。
- 領域は `ArrayVec<CardIdx, 64>`。上限を伸ばす必要があれば `SmallVec`。トークンや生成されるカードがありうるなら、カードの置き場は `u16` の添字にする。
- ビットフィールドの union は、寿命ごと（`ThisTurn`、`NextTurn`、`UntilLeavesPlay`、`Continual`）にまとめた `bool`/`i16` の普通の構造体にし、`Default` を導出して `= Default::default()` で消す。`bitflags` は計測で必要と分かった所だけに使う。
- 付属関係は明示的に持つ（`attached_to: Option<CardIdx>` か、ポケモンごとの付属カードの `ArrayVec`）。move counter の照合はやめ、デバッグビルドで不変条件を確かめる。

### 判断の状態機械

- 生の関数ポインタの `functionStack` を、型付きのフィールドを持つ `enum Frame { SelectedMain, AfterAttack{..}, SelectCoinSingle{player, remaining: u16}, ... }` の `Vec<Frame>` に置き換える。
- 関数の表の代わりに `match` で振り分ける。serde で保存が安定し、登録漏れはコンパイルエラーになる。
- `fn step(&mut self) -> StepResult { Decision(PendingDecision), Finished(Outcome) }` と `fn apply(&mut self, choice) -> Result<(), SelectError>` を公開する。判断待ちは、約 15 個のばらばらのフィールドではなく、1 つの enum（種類、文脈、選択肢、最小・最大）で表す。

### 状態と文脈

- 変化しないデータと対戦ごとのデータを分ける。`CardDb` は定義・特性・ワザを `Arc` か `&'static`（`OnceLock`）で持ち、ID で引く。特別な名前は文字列ではなく enum にする。
- `GameState` はすべてを所有する。逆向きのポインタを持たず、乱数を内部に持ち、作業用の領域を持たない。
- 作業用の領域は別の `&mut Scratch` にするか、値で返すスタック上の `ArrayVec` にする。
- 読み取りの問い合わせは `&self` を取り、本当に書き換えない。これで別名による不具合がなくなり、`GameState: Clone + Send` になるので、探索の分岐を複製して rayon のスレッドで動かせる。

### 乱数と決定性

- 移植性のあるシード可能な乱数（`rand_pcg` か `ChaCha8Rng`）を状態の中に持ち、一緒に保存する。Fisher-Yates のシャッフルを自前で書くか、版を固定した `rand` のシャッフルを使い、どの OS でもビット単位で同じ結果にする。
- `random_device` は最初のシードを作るときだけに使う。
- 時間制限は判断の回数で数える（または時計を外から渡す）ことで、コアを決定的に保つ。

### 複製と保存

- `#[derive(Clone, Serialize, Deserialize)]` と `bincode`/`postcard` で、小さくレイアウトに依存しない保存にする。デバッグ用に JSON も出せるようにする。
- 大きな配列は 1 つの連続した構造体にまとめ、複製が memcpy と少数の小さな vec で済むようにする。ログは `Arc` で共有するか、`State` の外に出すことを検討する。
- 見せない情報は「見せるものを列挙する」方式にする。プレイヤーごとの `Observation` を一から組み立て、見えないカードには 0 ではなく新しい不透明な ID を振る。

### テストのしやすさ

- panic や例外ではなく `Result` のエラーにする。
- 各 step の後に `debug_assert` で不変条件を確かめる（どのカードもちょうど 1 つの領域にある、`area` がその領域と一致する、付属関係が正しい）。
- 再生テスト（シードと選択の列 → 期待する最終状態のハッシュ）を用意する。
- 差分テストで移植する。`manualCoin` と固定の山札順で、C++ 版と Rust 版に同じ選択の列を与えて結果を比べる。
