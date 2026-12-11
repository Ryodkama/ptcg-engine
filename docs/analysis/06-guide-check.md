> **写真に写っている部分だけです。** 題名と冒頭、表の項目 1〜38、項目 1〜21 と 31〜42 の確認内容は写っていません。

（写真なし）

| 番号 | 内容 | 判定 | （列の見出しは写真なし） | 根拠 |
| --- | --- | --- | --- | --- |
| 39 | 「その効果を受けない」型の特性があってもカード自体は使え（行頭はガイド p.65 の E-29 から補った）、ほかの部分は行う | 一致 | − | State.h:1434-1446, EffectInstant.h:667-684 |
| 40 | 前の相手の番にきぜつしていたなら、は何回満たしても 1 度。回復していたなら、は 10 以上の回復が条件 | 一致 | − | SatisfyCondition.h:121-129, EffectProc.h:1042-1056, SetProperty.h:241-257, TargetList.h:238-243 |
| 41 | 退化したポケモンはその番出したばかり扱い。直接場に出した進化ポケモンは退化できない。のせて進化させる効果は最初の番や出したばかりのポケモンにも使える | 一致 | − | CardMove.h:364-409, State.h:736-741, State.h:1260-1279, TargetList.h:200-210 |
| 42 | ワザのダメージを受けないポケモンも対象に選べる | 一致 | − | SetProperty.h:410-424, TargetList.h（免疫による絞り込みなし）, EffectInstant.h:667-684 |

判定の件数：一致 20、違い 0、該当カードなし 1、判断できない 0

## 各項目の確認内容

項目 22：`abilityEvolve` は `TriggerType::EvolveFromHand` を登録し、`canSelectActivate = true` で発動するかどうかを選ばせます（CreateCard.h:249-254）。このトリガーは `EvolveProc` の中で `area == AreaType::Hand` のときに引かれます（CardMove.h:358-360）。ふしぎなアメは `EffectSelectType::Evolve2` で手札のカードを選ぶので、`SelectedEvolveTarget` から `EvolveProc(state, Hand, ...)` が呼ばれ、同じトリガーが引かれます（EffectProc.h:476-500, 292-302）。発動の確認はトリガー解決時にすぐ Yes/No で聞かれるので（EffectProc.h:872-876）、ほかの行動をしてから後で使うことはできません。

項目 23：CardImpl.h を「サイドから」「サイドにある」「手札に加える前に」で検索し、該当がありませんでした。サイドを動かす効果は `PrizeToHand`（サイドをとる）と、サイドを山札にもどして置き直すもの（CardImpl.h:3563）、オモテを見るもの（CardImpl.h:4889, 9979）だけです。仮にサイドからベンチへ動かしても、`HandToBench` は `fromArea == AreaType::Hand` のときしか引かれないので（CardMove.h:186-187）、ガイドと同じ扱いになります。

項目 24：「その後」は `.separator()` で表され、`SeparatorProc` が `state.changed` を見て、前文で何も変化がなければ以降を打ち切ります（EffectProc.h:755-761）。`changed` は特性・トレーナーズの開始時（EffectProc.h:870）とワザの効果の開始時（GameProc.h:409）にリセットされます。使用可否は、スキル先頭の条件だけを `SatisfySkillCondition` で判定し、最初の非条件の効果で打ち切ります（SatisfyCondition.h:197-217）。`effectSwitch` などのヘルパーは直前に存在条件を自動で入れるので（CreateCard.h:1550-1556）、前文の条件だけが使用可否に効き、後文の条件は実行時に判定されて満たさなければ打ち切られます（EffectProc.h:358-371）。プライムキャッチャー（CardImpl.h:3349-3352）は相手のベンチがなければ使えず、自分のベンチがなくても使えます。ロケット団のサカキ（CardImpl.h:10187-10192）、げきりゅうのうず（CardImpl.h:6932-6935）、サーファー（CardImpl.h:3997-4000）も同じ形です。

項目 25：にげられない効果は `CanRetreat` で `cannotRetreat` を見て拒否し（GameProc.h:732）、にげるエネルギーがなくなる効果（State.h:1117）より優先されます。特殊状態にならない効果も `EffectPoison` などの先頭で判定されます（SetProperty.h:25-33）。できない効果をできる効果が上書きする経路は見つかりませんでした。

項目 26：にげるエネルギーは `master.retreatCost + retreatCostChange + thisTurn.retreatCostChange` の合計で、`noRetreatCost` があれば 0 になります（State.h:1114-1124）。ワザのエネルギーも増減を合計してから適用します（GameUtil.h:71-87）。スナイパーアイ（なくなる）は −99 の合算で実装されていますが（CardImpl.h:11789-11791）、合計の結果が常に【無】を全部打ち消すので、なくなるが優先される場合と結果は変わりません。ガッツスイングなど条件でエネルギーが決まるワザは `fixEnergy` で増減をすべて無視します（GameUtil.h:31-47）。

項目 27：個になる効果を持つのはダーティホーン（8 個）だけで、`poisonDamageCounter` に 8 を設定します（CardImpl.h:5568, SetProperty.h:25-40）。ポケモンチェックでは `poisonDamageCounter * 10 + poisonDamageChange` と、【悪】以外への増加分を合計します（EffectProc.h:82-86）。通常の【どく】を受けると 1 に上書きされ、ガイド p.58 の上書き規定とも合います。個になる効果が複数重なる組み合わせは、カードプールにありません。

項目 28：両者がたねポケモンを持たないときは、引き直し回数を数えずに両者が引き直します（SetupProc.h:132-136）。片方だけが引き直した場合は回数を数え（SetupProc.h:105-108）、相手は 0 枚から回数ぶんまでの枚数を選んで引けます（SetupProc.h:78-89）。既知の配置順の件は除いています。

項目 29：`finishCheck` は、自分がサイドをとり終えたこと、相手の場にポケモンがいないことをそれぞれ 1 点として比べます（State.h:372-399）。ガイド p.13 の表の 11 行すべてで、結果が一致することを確かめました。タイブレークが実装されていないことは既知です。

項目 30：`TurnEnd` で番の終わりのトリガーを集め（GameProc.h:93-118）、`TurnEnd2` で `thisTurn` の状態を消し、そのあとに `PokemonCheckup` を積みます（GameProc.h:47-90）。次の相手の番の効果（`thisTurn`、`nextEnemyTurnEndState`）はポケモンチェックの前に消えます（Card.h:372-381）。カードプールを「終わりまで」で検索したところ該当はなく、ポケモンチェック中も続く効果は使われていません。

（写真なし）
