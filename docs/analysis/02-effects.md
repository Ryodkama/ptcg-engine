# 分析 2：効果と選択の仕組み

対象は C++ 版エンジン（cabt Engine）の次のファイルです。行番号は分析した時点（2026-12-11）のものです。

EffectInstant.h、EffectContinual.h、EffectProc.h、PullTrigger.h、SatisfyCondition.h、SelectProc.h、SetProperty.h、AddOption.h、ActivateInfo.h、Skill.h、AddLog.h

ソースは読んだだけで、変更・ビルド・実行はしていません。

## 1. 構成

### データの持ち方（Skill.h）

カードはデータで、CardImpl.h のつなげて書く DSL で組み立てます（例：ブーメランエネルギー、CardImpl.h:47-54）。

- `Skill`（Skill.h:101）は、特性、トレーナーズを使ったときの効果、遅れて働く効果を表します。`std::vector<Effect>` を平らに持ち、任意の `triggers` と、`onceTurn`、`notStack`、`canSelectActivate`、`secondEffectStartIndex`、`triggerStartIndex` などのフラグを持ちます。
- `Attack`（Skill.h:147）は `preEffects` と `postEffects` を持ち、特殊な場合のための 21 ビットのフラグの union（`noTargetWeakness`、`prizePlus1`、`deckTopAttack` など）を持ちます。
- `Effect`（Skill.h:30）は 1 つの「太い」構造体です。修飾として働く約 30 個の bool（`eachSelectedList`、`notPreTarget`、`selectCoinHeadCount2`、`canNoSelectIfExistPreTarget` など）、`values[2]`、`Target`（プレイヤー、領域、条件）を持ち、条件（`isCondition`、`conditionType`、`failSkip`）か行動（`effectType`）のどちらかを表します。
- 即時の効果と継続する効果は 1 つの `EffectType` の enum を共有し、`ContinualEffectSeparator` で分かれています（Skill.h:74）。

### 継続する効果（重ね合わせ）

`RefreshEffect`（EffectProc.h:157）は全体を計算し直します。

1. すべてのカードの `continualState` の union（Card.h:261）と、各プレイヤーの継続状態を 0 にします。
2. 特性が `hasContinual()` を満たすカードを集めます。
3. （優先度の降順、skillOrder、moveCounter）で並べます。
4. `StaticEffect`（EffectProc.h:102）で 1 つずつ適用します。条件を評価し、`TargetList` を求め、`EffectContinual`（EffectContinual.h:23）を呼びます。これは約 70 の case を持つ switch で、フィールドに加算したり（`ClampShort(card.hpChange, v)`）、フラグを立てたりします。

`NoAbility` がすでに適用済みのカードを無効にすると、全体をやり直します（`updateOrder`、EffectContinual.h:168-179）。やり直しは深さ 10 まで再帰します（EffectProc.h:238）。計算の後には、副作用として特殊状態を消します（EffectProc.h:243-256）。派生した値は、読むときに求めます：`getMaxHp` = master.hp + hpChange（State.h:949）、`getWeakness`（State.h:1132）。

### 即時の効果

`ActivateAbility`（EffectProc.h:868）は、使うかどうかの「はい・いいえ」と、「2 つの効果から 1 つを選ぶ」選択を扱います。そのあと callCount = effects.size() で `ActivateSkillEffect` を積みます。「どこまで実行したか」は、継続の `calledCount` が表します。

- `ActivateEffectLoop`（EffectProc.h:764）は、`effectJump` による読み飛ばし、`separator`、each やループの変種を扱い、`ActivateEffect` を呼びます。
- `ActivateEffect`（EffectProc.h:352-716、約 360 行）は、条件を評価し、対象を求め直し、`effectSelectType` で分岐して選択を作ります。再開すると、`Selected*` のコールバックが `targetList` を埋め、`ActivateEffect2` が `EffectInstatnt`（EffectInstant.h:434、約 170 の case）に振り分けます。
- 処理の流れは、カウンターを書き換えて制御します。`breakEffect()` は `effectJump = 99` にし（State.h:1632）、条件が満たされないと `lastFunction().calledCount += failSkip` で先へ飛びます（EffectProc.h:363）。

### 中断と再開

保存できる継続のスタックです。`State::functionStack` は `GameFunction{functionIndex, 最大 3 個の int 引数, callCount, calledCount}`（GameFunction.h:28）を持ちます。`step()`（State.h:1735）は、`selectType != None` になるまで処理を取り出して呼び、エージェントに戻ります。選択を用意するときは、`setSelect` と `AddOption*`（AddOption.h：型付きの選択肢と、型の無い param0〜param4）を呼び、`pushFunction(SelectedX)` を積みます。入力は `checkPlayerSelect`（State.h:1755）で検証します。スタックを含む `State` 全体を memcpy で保存できます（State.h:247）。この層でいちばん良い設計判断です。

### トリガー

`PullTrigger`（PullTrigger.h:162）は、プレイヤー 0、1 の順に（バトル場、ベンチ、どうぐ、エネルギー、トラッシュ）、最後にスタジアムを調べます。`TriggerList` はトリガーの対象を照合し、4 種類の条件だけを事前に確かめ（PullTrigger.h:94）、`onceTurn` と `notStack` の重複を除いて、`temporaryTriggerStack` に追加します。

- `ResolveTriggerStack(depth)`（EffectProc.h:982）は、トリガーを `triggerStack` に移します。2 つ以上あれば、1 人のプレイヤーに順番を決めさせます。
- `AfterMoveTriggerStack`（EffectProc.h:929）は、トリガーを取り出して実行し、1 つごとに `RefreshEffect` を呼びます。
- 遅れて働く効果は `delayTriggerStack`（EffectInstant.h:1320）にあります。深さで、入れ子のきぜつやダメージの区切り（深さ 1）と、いちばん外側の区切り（深さ 0）を分けます。
- きぜつの流れは、Refresh → ToolCountProc → KOProc（PreKo のトリガー）→ KOProc2（Ko のトリガー）→ KOProc3（サイド、トラッシュへの移動）です（EffectProc.h:1029-1218）。

### 条件

`SatisfyCondition`（SatisfyCondition.h:11）は `ConditionType` の switch で、比較には `Compare`/`BoolCompare` を使います。

### ダメージ

`CalcDamage`（SetProperty.h:261）はルールブックの手順に沿っています：攻撃側の修正 → 弱点 ×2 → 抵抗力 −30 → 防御側の修正 → ダメージを受けない効果。`AddDamage`（SetProperty.h:138）はダメージを範囲内に収め、きぜつの原因のフラグを約 12 個記録し、ダメージのトリガーをその場で発生させます。

### ログ

AddLog.h には約 30 個の `LogX` の補助関数があり、`Log{type, FixedList<int,7>}` を `State::logs` に追加します。`isAddLog()` で記録するかを決めます。ログは型の無い int の並びです。

## 2. 問題点

### 重要度：高

- **トリガーの順番を決める人を、一覧の最後のトリガーの種類から選んでいます。** 同時に起きたトリガーの順番は、メインの段階では手番のプレイヤー、ダメージを受けたときのトリガーとメインの段階の外では相手が、すべて決めます（EffectProc.h:987-996）。上級ガイドでは、時期ごとに決める人が 1 人に定まっていて（[design-effects.md](../design-effects.md) の 6.1）、この決め方はおおむね一致しています。ただし、時期の違うトリガーが同じ一覧に混ざると、最後のトリガーの種類だけで決める人が決まります。最初の版では「ルールでは各プレイヤーが自分の効果の順番を決める」と書いていましたが、ガイドを読んだ結果、誤りでした。
- **重ね合わせの依存関係を一部しか解決していません。** `StaticEffect` は `c.noEnemyAbility` で対象を絞ります（EffectProc.h:147）。このフラグ自体が継続効果で作られるので、結果が並べる順番に依存します。並べ直しとやり直しを起こすのは `NoAbility` だけです。やり直しの上限 10 回で、黙って打ち切ります（EffectProc.h:238）。`IsNoEffectActive`（EffectContinual.h:11）が同じ確認を別の形で重複して持っています。
- **`failSkip` が 3 通りの意味を持っています。** `StaticEffect` では N 個の効果を飛ばし（EffectProc.h:131）、`SatisfySkillCondition` では確認をやめて成功とし（SatisfyCondition.h:204）、`SatisfyAttackCondition` では評価する前に抜けます（SatisfyCondition.h:261）。さらに `SatisfyAttackCondition` は、pre と post の両方の効果があると常に真を返します（SatisfyCondition.h:253）。
- **ToolCountProc のバグ：** 内側の `for (int i ...)` がプレイヤーの添字を隠していて、`MoveCard(state, state.activePlayerIndex(), Energy, i, ...)` が持ち主ではなく手番のプレイヤーを使っています（EffectProc.h:1165-1174）。手番でないプレイヤー側のロケット団のエネルギーでは、違うカードが動きます。
- **隠れた作業用の領域が const を破っています。** `SatisfyCondition(const State&)` が `state.game->targetList` に書き込み（SatisfyCondition.h:18）、`StaticEffect` も繰り返しの途中で同じ領域を使います（EffectProc.h:118）。再入の危険があります。`Game` は `abilitySet`、`cardEffectList`、`rng` も `State` の外に持つので、State を保存しても乱数は含まれません。そのため探索と再生が再現できません。mt19937 の `std::shuffle` は標準ライブラリ間で移植性もありません。
- **`EffectState` が 1 つしかありません。** 実行中の特性、`targetList`、`selectedList`、`coinHeadCount`、`attackDamageChange` をまとめて持ちます（State.h:186-200）。入れ子にできず、`EffectStackElement`（State.h:101）は定義されていますが使われていません。効果の解決中に別の効果を起こすと、これらのフィールドが上書きされます。

### 重要度：中

- **カード固有の処理が汎用の処理に混ざっています。**
    - きのみのどうぐを、`CalcDamage` と `AfterDamage` の両方で日本語名で照合し、−60 を直接書いています（SetProperty.h:228、369）。
    - ブーメランエネルギーとニトロエネルギーを、`AfterEnergyDiscard` でカード ID で照合しています（SelectProc.h:201）。
    - カード名の付いた条件 `MysteryGarden` と `LoveBall` があります（SatisfyCondition.h:149、161）。
    - テラスタルのベンチでのダメージを受けない効果を直接書いています（SetProperty.h:444）。
    - カードごとの番の履歴のフラグがあります（`koAttackDamageEthan`/`Hop`、EffectProc.h:1059）。
- **修正の種類ごとに専用のフィールドがあります。** 新しいカードの文面ごとに、Card の新しいフィールド、EffectType の新しい case、`CalcDamage` の新しい項が要ります（例：`takeEnemyFireOrWaterPokemonAttackDamageChange`、`takeEnemy4TypePokemonAttackDamageChange`）。`AttackDamage`（GameProc.h:352-372）も、ダメージを計算するかどうかを決めるために、18 種類の `AttackDamageChange*` を手で並べています。
- **エネルギーの選択が効果の流れを通りません。** 選択のループの中で移動まで行い（`SelectedPokemonEnergyLoop`、SelectProc.h:232）、`ActivateEffect2` に戻すはずの行はコメントアウトされています（EffectProc.h:543）。
- **魔法の数と切り捨てがあります。**
    - `effectJump = 99`、`effectIndex >= 100`、深さ < 10、コインの上限 10,000,000。
    - ±30000 への `ClampShort`。`unsigned char` のフィールド `callCount` と `noDamageLessEqualAttackNextEnemyTurn` は値を切り捨てます。
    - 抵抗力 −30 と弱点 ×2 が数値で直接書かれています。
    - `abilityUsed` は cardId を鍵にした FixedList<8> で、いちばん古い項目を黙って追い出します（EffectProc.h:808）。
- **潜在的なヌル参照：** `CalcDamage` は `attack != nullptr` を確かめたあとに `attack->` を参照しています（SetProperty.h:322、330）。今の呼び出し元は常に非ヌルを渡します。
- **AddDamage の中でトリガーを発生させています**（SetProperty.h:199-211）。状態の変更と出来事の発生が混ざり、遅れて働くトリガーを手でコピーしています。

### 重要度：低

- **ログが不正確なことがあります。** `LogHpChange` は、範囲内に収めて実際に与えた量ではなく、要求されたダメージを記録します（SetProperty.h:218）。`Heal` は回復量 0 の出来事も記録します。
- **計算し直す処理が純粋ではありません。** ログを出し、特殊状態を消します（EffectProc.h:243）。
- **未定義動作：** Card と State での union による型の読み替え、`State::clear` によるバイト範囲の memset（State.h:240）。
- **使われていないコード：** `AreaTypeTriggerOrder`、`EffectStackElement`、`isEffectStack`。
- **関数の名前をポインタから番号に変えています。** 実行時の `FunctionIndexTable` のハッシュマップを通すので（GameFunction.h:39）、ビルドが変わると壊れやすくなります。
- **性能：**
    - `RefreshEffect` は 13 か所から呼ばれ、トリガーのたびにも呼ばれます。毎回、全カードを調べ直し、ハッシュセットを消し、並べ替え、効果ごとに vector を確保する `TargetList` を呼びます。
    - `PullTrigger` は、トリガーの種類ごとに全領域を調べます。呼び出しは 22 か所あります。
    - `Target` は、条件ごとに `u8string` を持つ `std::vector<TargetCondition>` を持っています。

## 3. Rust 版への提案

### 残す設計

- データとしてのカード定義。
- 保存できる継続の考え方。
- 「継続効果を全部計算し直す」方式。
- ルールブックの順番に沿ったダメージの手順。
- 深さによるきぜつの区切り。
- 検証つきの型付きの選択肢。

### 提案

1. **明示的な判断の状態機械。** 関数ポインタのスタックを、`State` の一部として `Clone`/serde を導出した `Vec<Frame>`（`enum Frame { ResolveSkill{skill, pc, ctx}, AwaitTargets{..}, CoinSeq{remaining}, KoCheck(Stage), ... }`）に置き換える。`step()` は `Decision{player, kind, options, min, max}` か `Finished` を返す。param0〜param4 ではなく、構造のある選択肢の enum（`Card{pos}`、`Attach{from,to}` など）を使う。
2. **効果の表し方。** 大半のカードはデータの enum のままにしつつ、太い構造体を分ける。
    - 約 30 個の bool の代わりに、入れ子の enum を持つ `Effect { action: Action, target: TargetSpec, select: Selection, repeat: Repeat }` にする。`Selection::Choose{min, max, by: Chooser}` で、ありえない組み合わせを表現できなくする。
    - 条件は式の木（`And`/`Not`/`Compare(Expr, Op, Expr)`）にし、処理の流れは `failSkip`/`effectJump` ではなく構造のあるブロック（`If{cond, then, else}`、`ChooseOne([..])`）にする。
    - 本当に 1 枚限りの処理（きのみ、ブーメラン、ラブボール）には逃げ道を用意する：`fn` の表に振り分ける `Action::Custom(CustomId)`。これで汎用のコードをきれいに保てる。
3. **純粋な派生値の計算。** `fn compute_derived(&State) -> Derived` で、カードごとの値（最大 HP、弱点、にげるコスト、ダメージの修正、無効化）を、何も書き換えずに求める。
    - 修正は一覧として表す：`Modifier{source, scope: Predicate(攻撃側/防御側/タイプ/ex/…), kind: DamageAdd(i32) | Prevent | …}`。`CalcDamage` は 40 個の名前付きフィールドを読む代わりに、ルールブックの手順ごとにこの一覧を畳み込む。
    - 特性を無効にする効果は、最初の固定の層（「どの特性が有効か」）で解決し、そのあとで残りを適用する。これでやり直しのループが不要になる。
    - 結果はダーティフラグ付きでキャッシュし、領域や付属関係が変わったら無効にする。
4. **出来事とトリガーのキュー。** 変更は `Event`（Damaged、KO、Attached など）を `State` の中のキューに出し、その場では何も発生させない。決まった区切り（効果の後、ワザの後、きぜつの確認）でトリガーを照合し、時期ごとに上級ガイドが定めるプレイヤーに順番を決めさせ、`ResolveSkill` のフレームを積む。遅れて働く効果は、期限付きの登録済みのリスナーにする。
5. **隠れたグローバルを無くす。** 乱数（ChaCha や PCG のような、シード可能で移植性のあるもの）とすべての作業用の領域を `State` の中に置くか、明示的に渡す。`SatisfyCondition` は `&State` を取って値を返し、共有の出力用の vector を使わない。解決中の特性ごとに、フレームの上に専用の `ResolutionCtx`（対象、選んだもの、コインの結果、ダメージの修正）を持たせ、入れ子もできるようにする。
6. **型付きのログ。** serde 付きの `enum LogEvent { Damage{card, applied}, Coin{heads}, ... }` にし、実際に適用した値を出す。
7. **テスト。** 上で見つけたルールのバグ（ToolCountProc のプレイヤーの添字、failSkip の意味）と、トリガーの順番を決める人を、カードを移す前に最初の回帰テストとして書く。
