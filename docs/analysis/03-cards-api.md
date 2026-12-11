# 分析 3：カードの実装と外部 API

対象は C++ 版エンジン（cabt Engine）の次のファイルです。行番号は分析した時点（2026-12-11）のもので、改行の CRLF を除いた後の値です。数値は grep による集計です。

CardImpl.h、CreateCard.h、InitializeCard.h、Api.h、ApiData.h、ApiJson.h、ApiType.h、Export.cpp、ToJson.h、JsonBuilder.h

ソースは読んだだけで、変更・ビルド・実行はしていません。

## 1. カードの実装

### 定義の方法

カードは、データとコードを 1 本のつなげて書くビルダーの呼び出しに混ぜて書いています。`CardImpl()` という 1 つの関数の中に、`CreateCard(id, 日本語名, CardType, no).nameEn(..).pokemon(..).weakness(..).attack(..).textEn(..).setPostEffect().effect(..)...` が並んでいます（CardImpl.h:11 から）。

- `CreateCard` はグローバルの `CardTable[cardId]` に書き込み、グローバルの `ChainInstance` に placement-new し直して返します（CreateCard.h:2024-2039）。
- `Chain` はカーソルとして `sk/at/ef/tgt` のポインタを持ちます。後に続く `.targetXxx()` は、直前に作った Effect に適用されます。
- 表はすべて `inline` のグローバルです：`CardTable`、`SkillTable`、`AttackTable`、`NameTable`（Card.h:158-161）、`FunctionTable`/`FunctionIndexTable`（GameFunction.h:20。関数ポインタを long long にキャストして番号に変えます）。
- `InitializeCard()`（InitializeCard.h）は後処理として、2 進化の `evolvesFrom2` を名前で解決し、`CancelFailAttack` を差し込みます。

### 規模

- `CreateCard` は 1268 か所ですが、1 件はコメントアウトされています（CardImpl.h:2348）。有効なカードは ID 1〜1267 の連番で 1267 枚です。
- 内訳は、ポケモン 1057、グッズ 77、サポート 61、スタジアム 26、ポケモンのどうぐ 27、特殊エネルギー 12、基本エネルギー 8 です。
- ワザは 1556 件で、ID 1〜1556 に重複はありません。1 枚あたりの行数は、中央値 11 行、90 パーセンタイル 14 行です。

### DSL（CreateCard.h、約 300 のメソッド）

- 基本データ：`pokemon`、`weakness`、`evolvesFrom`、`tera`、`aceSpec`、キャラクターの所属を表す bool（`hop()`、`iono()` など 13 種類）。
- スキルの種類：`ability*`（10 種）、`playSkill`、`toolSkill`、`stadiumSkill`、`energySkill`、`attachSkill`、`activateSkillOnceTurn*`。
- 効果の生成：`effect`/`preEffect`/`postEffect` と、`*Me`/`*ActiveEnemy`。
- 条件：`exist*`、`condition*`。
- 対象：`target*` が約 50 種。
- 選択：`singleSelect`、`maxSelect`、`selectEnergy` など。
- 複合の補助：`effectLookAndToHandRestDeckAndShuffle` など約 60 種。

### 使われる頻度（CardImpl.h）

- メソッド：`eVal` 436、`effect` 419、`targetCondition` 287、`setPostEffect` 246、`postEffect` 176、`targetPokemon` 155、`playSkill` 138、`preEffectAttackDamageChange` 127、`effectDraw` 58、`effectDeckToHandAndShuffle` 58。
- EffectType の上位：ToTrash 99、AttackDamageChangeTargetCount 58、Heal 39、DamageCounter 32、CannotRetreatNextTurn 29、ToHand 28、Poison 27、AttackDamage 27。
- ダメージの表記：空 1264、`+` 180、`×` 110、`−` 2。

### enum の規模と偏り

- EffectType 245、TargetType 102、ConditionType 24、TriggerType 21 です。
- EffectType のうち 99 種は、CardImpl/CreateCard の中で 1 回しか使われていません。例：`AttackCostDownColorlessOwnAttackEnemyTakenPrize`（CardImpl.h:315）。カード 1 枚専用の enum の値が多い状態です。

### 単純なカードと複雑なカードの例

- 単純なカード：基本エネルギー（CardImpl.h:20）、リッチエネルギー `.attachSkill(..).effectDraw(4)`（:88）、ボスの指令 `.effectSwitchEnemyBench()`（:3814）。
- 複雑なカード：ロケット団のサンダー（ID 425）は、条件、選んで使う起動、エネルギーの付け替え、名前の条件による追加ダメージを組み合わせています。ID 193 のワザ 259（:1865-1869）は、コインの分岐を `SkipIfCoinTail eVal(2)` と `conditionAlwaysFail()` で表しています。分岐を飛ぶ量とわざと失敗する条件で書く、バイトコードに近い表現です。

## 2. API

### 公開する関数（Export.cpp）

- `GameInitialize()`：すべての表を作ります。何度呼んでも同じ結果になる作りではなく、2 回呼ぶと、デバッグビルドでは assert で止まり、リリースビルドでは二重に登録されます（All.h:14-21）。
- `BattleStart(int* cards)`：120 個の ID を受け取り、`StartData{ApiData*, errorPlayer, errorType}` を返します。
    - errorType は、1 = 不正な ID、2 = 同名 5 枚以上、3 = たねポケモンなし、4 = ACE SPEC が複数です（Api.h:25-83）。
    - シードは `std::random_device` で決まり、引数で指定できません。
- `GetBattleData(data)`：`SerialData{json, base64, count, selectPlayer}` を返します。可視化用の JSON も `visData` にためます。
- `Select(data, int*, n)`：戻り値は、0、4 = 選んだ数が範囲外、5 = 添字が範囲外、6 = 重複、30 = 種類違いです（State.h:1755-1781）。
- `VisualizeData`、`BattleFinish(data)`（delete します）。
- エージェント用：`AgentStart`、`SearchBegin(data, base64, count, 非公開情報の配列…)`、`SearchStep`、`SearchEnd`、`SearchRelease`。エラーコードは 1/2/3/98/99 と、Select のコードです。
- `AllCard()`/`AllAttack()`：静的なバッファに、初めて呼んだときに作ります。

### 対戦の呼び出し順

`GameInitialize` → `BattleStart` → 繰り返し（`GetBattleData` → `Select`）→ `VisualizeData` → `BattleFinish`。

エージェントは `AgentStart` → `SearchBegin(base64)` → `SearchStep` を何度か → `SearchRelease`/`SearchEnd` を使います。

### JSON

- 手書きの `JsonBuilder` で組み立てています（JsonBuilder.h）。
- API 用は `{select, logs, current}` です（ToJson.h:285）。Search 用は `{state:{observation, searchId}, error}`、可視化用は web 形式で、enum の値を文字列で出し、`selected` を含みます。
- 非公開情報は、`playerIndex`（2 はすべて公開）と、Log の `param[5]` の公開範囲のコードで、その場ごとに判定して隠します（ApiJson.h:183-230）。
- 状態の本体は、POD 構造体を memcpy した独自のバイナリを base64 にしたものです。

### メモリの所有

返すポインタはすべて、`ApiData` の中の `jsonBuilder.buf`/`writer.base64` か、静的なバッファを指しています。次の API の呼び出しで無効になり、例えば `VisualizeData` を呼ぶと、`GetBattleData` の json のポインタが無効になります。解放するのは `BattleFinish` だけです。

## 3. 問題点

### 重要度：高

1. **C ABI の境界を例外がそのまま越えます。** try/catch があるのは Search 系だけです。`BattleStart`/`Select`/`GetBattleData`/`GameInitialize` は、`CardTable.at`、`evolveMap.at`、`Exception()`（Core.h:48）の例外をそのまま C 側に投げ、未定義動作になります。
2. **入力を検証していません。**
    - `BinaryReader` に範囲の確認がありません（Binary.h:117-136）。
    - `SearchBegin` は呼び出し側の配列の長さを受け取らず、state 側のサイズで読みます（Export.cpp:96-110）。
    - `SearchStep` は負の id を確かめません（Search.h:167）。
    - NULL や解放済みの `ApiData*` も検出できません。
3. **再現性がありません。** `deviceRand` により、山札を切る、コイン、ランダムな選択に `std::random_device` を使います（CardMove.h:262、SelectProc.h:56、EffectInstant.h:584）。Rust 版との出力の照合には、シードを固定するモードが必要です。
4. **処理の流れを位置で暗黙に表しています。** `SkipIfCoinTail eVal(n)`、`failSkip(n)`（7 件）、`separator`（42 件）、`conditionAlwaysFail`（11 件）、`secondEffectStartIndex`、補助の関数の中の `setEffect(index)` によるカーソルの巻き戻し（CreateCard.h:1287-1295）があります。後に続く `.targetSupporter()` がどの Effect に適用されるかは、補助の関数の実装を読まないと分かりません。
5. **カード固有の処理がエンジンのあちこちに散らばっています。**
    - ID による分岐：NEO_UPPER/PRISM/IGNITION（State.h:1081-1103）、BOOMERANG/NITRO（SelectProc.h:201）、ANGE_FLOETTE（GameProc.h:837）。
    - 日本語名の文字列の比較：ウタンのみ（SetProperty.h:228）、TargetList.h:152-156、GameUtil.h:179、State.h:1274。
    - `NITRO_FIRE_ENERGY=1268` と `ANGE_FLOETTE=1429` は、定義の無い ID を参照しています（Core.h:35-37）。

### 重要度：中

- **日本語名を識別子にしています。** 154 の名前が複数のカードで重複していて、`NameTable` は最後に登録したカードで上書きされます。`evolvesFrom`、`targetName` も名前の文字列で照合しています。定義の無い名前の参照も 1 件あります（イルミーゼ、CardImpl.h:12686）。
- **特性やワザの ID を手で振っています。** 重複の確認は、デバッグビルドの assert だけです。
- **FunctionTable の番号が登録順に依存します。** 保存の形式の互換性も登録順に左右されます。
- **API の副作用が分かりにくいです。**
    - `GetBattleData` は `nextLogStart()` でログの位置を進めるので、2 回目以降はログが空になります（State.h:425）。
    - 呼び出しのたびに State 全体をコピーします（Api.h:104）。
    - `searchId` を long long から int に切り詰めています（ToJson.h:303、Search.h:35）。
    - Search は、エラーになっても確保した枠を解放しません。
- **静的な状態があります。** 初めて呼んだときに作る `AllCardJson`/`AllAttackJson` と `ChainInstance` には排他制御がありません。
    - 並列実行への影響：初期化の後の表は読み取り専用で、`ApiData` も対戦ごとに独立しているので、`GameInitialize` を 1 回呼んだ後なら、複数の対戦を並列に動かせます。妨げになるのは、静的な JSON のバッファの競合と、何度も呼べない初期化です。

### 重要度：低

- JSON のエスケープが不完全です。`\n` と `"` だけを扱い、`\` や制御文字はエスケープせず、名前もエスケープしません。
- `append(INT_MIN)` はオーバーフローします。
- `SelectOptionJson` の default の分岐は、不正な JSON を出します（ApiJson.h:137）。
- LogType ごとの分岐が、web 形式と数値の形式で 25 回重複しています。
- テキストは日本語と英語の両方を持ちますが、JSON に出るのは英語だけです。テキストと実装が合っているかのテストはありません。

## 4. Rust 版への提案

- **カードのデータ：** 基本データ（HP、タイプ、弱点、ワザのコストとダメージ、テキスト）は TOML/JSON などに分け、`build.rs` か `include!` で静的な表を作る。
    - 識別子は `CardId`/`AttackId`/`SkillId` の newtype にし、名前による照合は「同名グループの ID」に置き換える。
    - 起動時に、ID が一意であること、`evolvesFrom` が解決できること、参照する名前が存在することを検証する。
- **効果：** 位置で飛ぶ方式をやめ、木構造の enum にする。
    - 例：`Effect::If{cond, then, else}`、`Effect::Seq(Vec)`、`Effect::Move{from: Zone, to: Zone, filter: Filter, select: Select}`、`Effect::Damage{..}`。
    - よく使う 100 種ほどの汎用のパターンは DSL で表す。1 回しか使わない 99 種と、エンジンに散らばった ID や名前による分岐は、`fn(&mut Ctx)` のカード固有のフックにまとめる。
    - キャラクターの所属を表す bool の群は、bitflags のタグにする。
- **テスト：** カードごとに `#[test]` を書けるよう、シナリオを組み立てる DSL を用意する（盤面を作る → 行動を入力する → 状態を確かめる）。
- **API：** `Game` 構造体と `step(action) -> Result<Observation, Error>` を持つ純粋な Rust のライブラリにする。
    - 乱数は、シードを渡す `ChaCha` 系の RNG で決定的にする。
    - 出力は serde の型付きの構造体にし、enum の数値表現と文字列表現を切り替えられるようにする。
    - 薄い C ABI では、ハンドルを不透明なポインタで渡し、`catch_unwind` で panic を止め、返すバッファは呼び出し側が確保して長さを指定する（または専用の free 関数を用意する）。Python には PyO3 で公開する。初期化は `OnceLock` で何度呼んでも同じ結果にする。
- **移す手順：**
    1. C++ 版に最小の手を入れる（シードを外から渡す、行動の列を記録・再生する仕組み）。
    2. 両方のエンジンに同じシードと行動の列を与え、`ToJsonApi` の出力を比べる差分テストを用意する。
    3. 基本エネルギー、効果の無いワザ、単純なグッズから始め、大会で使われるデッキの単位で移す。
    4. まだ移していないカードはデッキの検証で受け付けず、移したカードの範囲でランダムな対戦のファジングを回す。
