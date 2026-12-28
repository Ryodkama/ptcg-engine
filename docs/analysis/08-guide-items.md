# 分析 8：上級ガイドの確認項目

公式の上級プレイヤー用ルールガイド Ver.3.4（`https://www.pokemon-card.com/assets/document/advanced_manual.pdf`、2026-12-13 に取得）の全 74 ページを読み直し、基本のルールだけでは誤りやすい項目を一覧にしました（2026-12-13）。M2 のルールの場面のテスト（design.md 9 章）は、この一覧を最初の対象にします。

元の資料の 05 の 11 節にあった一覧は手元に無いので、この一覧で置き換えます。番号 G01〜は元の項目番号とは対応しません。材料にしたのは次のものです。

- [07-guide-recheck.md](07-guide-recheck.md) の R1〜R27
- [06-guide-check.md](06-guide-check.md) に残っている項目 22〜30、39〜42
- [design-effects.md](../design-effects.md) で「ガイドに記述なし」として決めた扱い
- 読み直して足した項目

内容はガイドの記述を要約したもので、引用ではありません。

## 列の読み方

| 列 | 内容 |
| --- | --- |
| ページ | ガイドのページ。「なし」はガイドに記述が無く、design-effects.md で扱いを決めた項目。「遊びかた」は公式の遊びかたのページ |
| 章 | 項目を受け持つ design-effects.md の章。「—」は design-effects.md に章の無い基本ルールの手順 |
| Issue | テストを受け持つ M2 の Issue。M3 の項目では、テストが使う仕組みを作る Issue。「M1 済み」は M1 のテストがある項目で、#91 で確かめる |
| 段階 | M2：試験用のカードで確かめる。M3：特定の実在のカードにしか無い効果が要るので、M3 でカードを書くときにテストを足す。M5：M3 と同じだが、M3 の 4 デッキにかかわるカードが無かったので、M5 でカードを書くときにテストを足す（#148）。M1：M1 のテストで確かめた |
| 元 | 材料にした項目。R は 07、番号だけのものは 06 の項目 |

## 一覧

### ワザの手順

| 番号 | 内容 | ページ | 章 | Issue | 段階 | 元 |
| --- | --- | --- | --- | --- | --- | --- |
| G01 | ワザが使えない効果を受けているか、ねむり・マヒのポケモンは、ワザを宣言できない | 4 | 2.1 | #80 | M2 | R1 |
| G02 | 「【ワザ名】が使えない」は指定のワザだけを禁じ、ほかのワザは宣言できる | 33 | 2.1、8.2 | #80 | M2 | |
| G03 | 相手の効果による失敗のコインを、こんらんの判定より先に投げる。ウラならワザを使ったことにならず番が終わる | 4〜5、39 | 2.1 | #80 | M2 | R2 |
| G04 | こんらんでウラなら、ワザを使おうとしたポケモンにダメカンを 3 個のせて番が終わる。ワザを使ったことにならない | 5 | 2.1、7.1 | #81 | M2 | R3 |
| G05 | ワザ自身に書かれた条件で失敗したときは、ワザを使ったことになる。与える側のダメージ追加の効果も加えない | 39 | 2.1 | #80 | M2 | |
| G06 | 「ダメージを与える前に」の部分は、こんらんの判定のあと、ダメージ計算の前に行う | 5、55 | 2.1 | #80 | M2 | R4 |
| G07 | ダメージ以外の効果は、ダメージを与えたあと、効果文に書かれた順に行う | 5 | 2.1 | #80 | M2 | |
| G08 | 効果のあとにダメージが書かれたワザは、効果文の順に処理し、ダメージも通常のダメージ計算を通す | なし | 2.2 | #80 | M2 | |
| G09 | 効果文の一部に従えなくても、従える部分だけを行う | 17 | 2.1 | #78 | M2 | |
| G10 | 「その後」は、前の文の効果を 1 つでも行えたときだけ後の文を行う。後の文に従えなくても前の文は行う | 61 | 2.1 | #78 | M2 | 24 |
| G11 | トレーナーズと特性は、「その後」の前の文を全く行えないなら使えない | 61、66 | 2.1 | #84 | M2 | 24 |
| G12 | トレーナーズと特性は、使っても状況が何も変わらないと分かっていれば使えない。ワザにはこの制限が無い | 7、9〜11、40〜41 | 2.1 | #84 | M2 | |
| G13 | 効果を最後まで解決できないワザも宣言でき、解決できない効果は起きないまま番が終わる | 7、9〜11 | 2.1 | #86 | M2 | |
| G14 | 「のぞむなら」の部分を行えなかったときは、「その場合」の効果を行わない | 55 | 2.1 | #78 | M2 | |
| G15 | 指定の数は任意に減らせない。対象が足りなければ、指定に一番近い数を選ぶ | 17、40 | 2.1 | #78 | M2 | |
| G16 | 「好きなだけ」「●●まで」は、ワザなら 0 枚を選べる。トレーナーズと特性では、0 枚で何も変わらないなら使えない | 40〜41 | 2.1 | #78 | M2 | |
| G17 | 山札や自分の手札、サイドから選ぶときは、指定より少なくても 0 枚でもよい。「好きなカード」は指定の枚数を選ぶ | 16、68〜69 | 2.1 | #78 | M2 | |
| G18 | 山札を見たら、何も選ばなくても山札を切る。もどすカードが 1 枚も無いときも切る（ガイドでは切らないが、公式 Q&A のマサキの転送を優先した。#170） | 16、61、70〜71 | 2.1 | #78 | M2 | R18 |
| G19 | ベンチに空きが無いとき、ベンチに出すワザは山札を見ずに終える。ベンチに出すトレーナーズと特性は使えない | 31 | 2.1 | #78 | M2 | |
| G20 | 「このワザとして使う」では、名前は元のワザのまま。写したワザの必要なエネルギーが無くても行え、従えない部分は飛ばす | 36〜37 | 2.1 | #80 | M5 | R16 |

### ダメージ計算

| 番号 | 内容 | ページ | 章 | Issue | 段階 | 元 |
| --- | --- | --- | --- | --- | --- | --- |
| G21 | ダメージは、素点、与える側の効果、弱点、抵抗力、受ける側の効果、受けない効果の順に計算する | 5〜6 | 3.1 | #80 | M2 | R5 |
| G22 | 「×」「−」で素点が 0 以下になったら計算を終え、与える側の「+」も加えない | 5、18 | 3.1 | #80 | M2 | R6 |
| G23 | 与える側の効果、抵抗力、受ける側の効果で 0 以下になったら計算を終える。弱点の手順には打ち切りが無い | 5〜6 | 3.1 | #80 | M2 | |
| G24 | 弱点と抵抗力は、カードに書かれた値で計算する | 6 | 3.2 | M1 済み | M1 | R7 |
| G25 | ダメージの修正は、加算か減算かではなく、どちらのポケモンが受けている効果かで手順 2 と 5 に振り分ける。同じ手順の修正は合計する | 19〜20 | 3.2 | #79 | M2 | |
| G26 | 「ダメージ追加」「×」「−」「ベンチにも」「このポケモンにも」は効果ではなくダメージ計算の一部で、ワザの効果を受けないポケモンにも働く | 17〜22、34 | 2.2、3.1 | #80 | M2 | |
| G27 | ベンチへのダメージは、特別な指示がないかぎり弱点と抵抗力を計算しない | 20、22 | 3.1 | #80 | M2 | R9 |
| G28 | 「かかっている効果を計算しない」は、受ける側の効果と「ワザのダメージを受けない」を無視する。弱点・抵抗力をなくす効果は無視しない | 20〜21、34 | 3.1 | #80 | M2 | R8 |
| G29 | 自分のポケモンへのダメージも、弱点・抵抗力と受ける側の効果を計算する。「相手のポケモンから受ける」の条件の付いた軽減は働かない | 22〜23 | 3.2 | #80 | M2 | R10 |
| G30 | 2 つのタイプを持つポケモンからのダメージは、どちらかのタイプが一致すれば弱点・抵抗力を計算する | なし | 3.2 | #80 | M2 | |
| G31 | 「ワザのダメージを受けたとき」は 10 以上のダメージを受けたときで、0 以下になったら受けたことにならない | 51 | 3.1、6.2 | #80 | M2 | |

### 防ぐ効果

| 番号 | 内容 | ページ | 章 | Issue | 段階 | 元 |
| --- | --- | --- | --- | --- | --- | --- |
| G32 | ワザのダメージを受けないポケモンは、最後の手順でダメージが 0 になる。同時にダメージを受けるほかのポケモンは受ける | 6、34 | 4 | #80 | M2 | |
| G33 | ワザのダメージや効果を受けないポケモンも、ダメージや効果の対象に選べる。選んでも起きない | 22、28 | 4.2 | #80 | M2 | 42 |
| G34 | ワザの効果を受けないポケモンは、段階 5 の効果（特殊状態、ダメージの増減、ついているカードのトラッシュ、ダメカン、ワザ・にげるの禁止、入れ替え）を受けない | 34〜35 | 4 | #80 | M2 | |
| G35 | 相手のバトルポケモンをベンチと入れ替える効果はバトルポケモンが受け、ベンチポケモンを選んで出す効果は選んだベンチポケモンが受ける | 25〜26、66 | 4.1 | #80 | M2 | R11 |
| G36 | 「手札から●●を出して使えない」は、ポケモンではなくプレイヤーが受けるので、ポケモンの防ぐ効果で防げない | 37 | 4.1 | #80 | M2 | R17 |
| G37 | ワザのダメカンをのせる・のせ替える効果は段階 5 で行い、弱点・抵抗力とダメージの修正を使わない。残り HP 以上になればきぜつする | 27〜28 | 4.2 | #80 | M2 | |
| G38 | ワザの効果を受けないポケモンを選んでダメカンをのせても、のらない | 28 | 4.2 | #80 | M2 | R13 |
| G39 | ダメカンをのせ替える先がワザの効果を受けないなら、元からは取り除き、先にはのせない | 28 | 4.2 | #80 | M2 | R12 |
| G40 | 防ぐ効果を後から得ても、すでに受けている効果と特殊状態は残る | 36 | 4.2 | #80 | M2 | |
| G41 | 「手札から出したグッズ・サポートの効果を受けない」ポケモンがいても、そのカードは使え、ほかの部分は行う | 65〜66 | 4 | #84 | M2 | 39 |

### 置き換える効果

| 番号 | 内容 | ページ | 章 | Issue | 段階 | 元 |
| --- | --- | --- | --- | --- | --- | --- |
| G42 | 「きぜつせず、残り HP が 10 で残る」は、ワザのダメージでダメカンをのせる時点で判定する | なし | 5 | #83 | M2 | |
| G43 | 同じ出来事に置き換える効果が 2 つ以上働くときは、効果を受けるポケモンの持ち主が順番を決める | なし | 5 | #83 | M5 | |
| G44 | とられるサイドの枚数を変える効果は、きぜつの処理でサイドをとるときに使う | 12、43、49 | 5、7.2 | #83 | M2 | |

### トリガー

| 番号 | 内容 | ページ | 章 | Issue | 段階 | 元 |
| --- | --- | --- | --- | --- | --- | --- |
| G45 | 同時に働く効果の順番を決める人：ダメージを受けたときは受けたポケモンの持ち主、きぜつしたとき・エネルギーをつけるたび・番の終わりは番のプレイヤー、ポケモンチェックは次の番のプレイヤー | 14、52、54、62 | 6.1 | #82 | M2 | R22 |
| G46 | 順番を決める人がガイドに書かれていない時期は、番を行っているプレイヤーが決める | なし | 6.1 | #82 | M2 | |
| G47 | 「ワザのダメージを受けたとき」の効果は、ワザのダメージと効果のあと、きぜつの確認の前に行う。残り HP がなくなっていても行ってからきぜつする | 5、51〜52 | 2.1、6.2 | #82 | M2 | |
| G48 | 段階 5 で特性をなくされたポケモンは、段階 6 の特性が働かない。ダメージ計算で働く特性は、その時点では有効 | 62〜63 | 6.2 | #82 | M2 | |
| G49 | 「エネルギーをつけるたび」は、効果でつけたときも働き、つけた枚数ぶん働く。1 枚で複数個ぶんのエネルギーでも 1 回 | 29、53〜54 | 6.2 | #82 | M2 | |
| G50 | 「進化させたとき」「ベンチに出したとき」「エネルギーをつけたとき」に 1 回使える特性は、ほかの行動を宣言すると使えなくなる | 53〜54 | 6.3 | #82 | M2 | 22 |
| G51 | 「手札に加える前に」の効果は、オモテを見たあと手札に加える前に 1 枚ずつ働く。そこから場に出しても手札から出したことにならない | 67 | 6 | #82 | M5 | 23 |

### ポケモンチェックときぜつ

| 番号 | 内容 | ページ | 章 | Issue | 段階 | 元 |
| --- | --- | --- | --- | --- | --- | --- |
| G52 | 番の終わりの効果は、ポケモンチェックの前に行い、ポケモンチェックには含まない | 62 | 7.1 | #81 | M2 | 30 |
| G53 | ポケモンチェックは、どく、やけど、ねむり、マヒの順に、両者のポケモンを確かめる。チェックで働く特性とトレーナーズは、特殊状態の前か後に置ける | 14 | 7.1 | #81 | M2 | R21 |
| G54 | チェックで働く効果を特殊状態の前と後のどちらに置くかも、次の番を行うプレイヤーが選ぶ | なし | 7.1 | #81 | M2 | |
| G55 | ポケモンチェックの特殊状態のコインは、番を行ったプレイヤーのポケモンから投げる | なし | 7.1 | #81 | M2 | |
| G56 | どく・やけどはほかの特殊状態と重なり、ねむり・マヒ・こんらんは新しく受けたほうになる | 遊びかた | 7.1 | #81 | M2 | |
| G57 | マヒは、マヒとして自分の番を 1 回すごしたあとのポケモンチェックで回復する。自分の番にマヒになったら、直後のチェックでは回復しない | 遊びかた | 7.1 | #81 | M2 | |
| G58 | 特殊状態でのせるダメカンの数は、「個になる」のうち最も大きい数を 1 回使ってから「多くなる」を合計する。同じ種類の特殊状態を、のせる数の違うものとして受け直したら、新しく受けたほうで上書きする | 58〜60 | 7.1 | #81 | M2 | 27 |
| G59 | きぜつは、ワザの最後とポケモンチェックの最後のほか、特性やグッズでダメカンがのって残り HP がなくなったときにも確かめる | 12 | 7.2 | #83 | M2 | |
| G60 | 「きぜつしたとき」の効果は、トラッシュの直前に行う。同時にきぜつしたら番のプレイヤーが順番を決め、すべて行ってから同時にトラッシュする | 12、52 | 7.2 | #83 | M2 | |
| G61 | 同時にきぜつしたら、両者が相手のきぜつしたポケモンの数ぶんサイドをとり、両者のバトルポケモンなら次の番のプレイヤーから出す | 12 | 7.2 | M1 済み | M1 | |
| G62 | 片方のバトルポケモンだけがきぜつしたら、サイドをとり勝敗を判定したあとに新しいバトルポケモンを出す | なし | 7.2 | M1 済み | M1 | |
| G63 | 2 人が同時に負けの条件を満たしたら、p.13 の表で判定し、条件の数が同じなら引き分け | 13 | 7.3 | M1 済み | M1 | 29 |
| G64 | 勝敗は、きぜつの処理でサイドをとったあとと、番の最初に山札を引くときに判定する | なし | 7.3 | M1 済み | M1 | |
| G65 | 設定で、引き分けのときにタイブレーク（最初からやり直し、サイド 6 枚、先に相手よりサイドが少なくなった側の勝ち）を行える | 13 | 7.3 | #90 | M2 | |
| G66 | 「この対戦は自分の勝ち」の効果で決着する。プレイヤーにかかる効果ではないので、プレイヤーを守る効果で防げない | 72〜73 | 7.3 | #78 | M5 | R27 |

### 継続効果の重ね合わせ

| 番号 | 内容 | ページ | 章 | Issue | 段階 | 元 |
| --- | --- | --- | --- | --- | --- | --- |
| G67 | 「●●する」と「●●できない」が重なったら「できない」を優先する | 17 | 8.1 | #79 | M2 | 25 |
| G68 | 「多くなる」と「少なくなる」は合計し、「なくなる」はほかのすべてより優先する | 45〜47 | 8.1 | #79 | M2 | 26 |
| G69 | 「●●なら、▲▲エネルギー■■個で使える」のように、条件で必要なエネルギーが決まるワザは、必要なエネルギーの増減の効果を受けない | 68 | 8.2 | #79 | M2 | 26 |
| G70 | 特性がなくなっているポケモンは、「特性を持つポケモン」を条件にする効果の対象にならない | 47 | 8.2 | #79 | M2 | |
| G71 | 「この特性の効果は重ならない」特性は、場に何匹いても 1 匹ぶんだけ働く | 58 | 8.1 | #79 | M2 | |
| G72 | 最大 HP を変える効果は、場のポケモンにだけ働く | 48 | 8.1 | #79 | M2 | |
| G73 | 特性をなくす特性どうしは同時に適用し、互いになくしあうなら両方なくなる | なし | 8.3 | #79 | M2 | |
| G74 | すべてのタイプとして働くエネルギーは、一部のタイプだけを働かせられない。あるタイプのエネルギーをすべてトラッシュするときは一緒にトラッシュする | 43 | 8.2 | #79 | M2 | |
| G75 | 1 枚で複数個ぶんのエネルギーは、個数で数えてトラッシュ・つけ替えをする。1 個をトラッシュ・つけ替えるときに、その 1 枚を選んでもよい | 24、30 | 8.2 | #79 | M2 | |
| G76 | 「基本●●エネルギー」はカード名で判定し、エネルギーのタイプを変える効果に左右されない | 73〜74 | 8.2 | #85 | M5 | |
| G77 | 「持つワザ」「ワザ●●を持つポケモン」は、カードに書かれたワザだけを指し、効果で使えるようになったワザを含まない | 42、71〜72 | 8.2 | #78 | M5 | |

### 効果の持続と解除

| 番号 | 内容 | ページ | 章 | Issue | 段階 | 元 |
| --- | --- | --- | --- | --- | --- | --- |
| G78 | 「次の相手の番」「次の自分の番」はポケモンチェックを含まず、「次の●●の番の終わりまで」は含む | 51、62〜63 | 9.2 | #75 | M2 | 30 |
| G79 | にげる、入れ替え、進化で、特殊状態とそのポケモンが受けていた効果がすべてなくなる。どうぐ、エネルギー、ダメカンは残る | 7〜9、25〜26、33 | 9.3 | #75 | M2 | R24 |
| G80 | にげる・入れ替え・進化で解除する効果は、出どころがトレーナーズや特性でも解除する | 遊びかた | 9.3 | #75 | M2 | |
| G81 | 場にいるかぎり働く効果は記録せず毎回求めるので、ポケモンの交代では消えない。プレイヤーにかかる効果も交代では消えない | なし | 9.3 | #79 | M2 | |
| G82 | 場のポケモンを手札や山札にもどすと、ダメカンと受けていた効果はなくなり、進化前のカードも一緒にもどる | 24 | 9.3 | #75 | M2 | |
| G83 | 「自分の番に 1 回」は 1 匹（手札などで使う特性なら 1 枚）ごと。場を離れて出直すと別のポケモンとしてまた使える | 56、60 | 9.1 | #84 | M2 | R19 |
| G84 | 「別の●●を使った番は使えない」は同じ名前の特性を番に 1 回に限る。使ったポケモンが場を離れても同じ番は使えない | 57〜58 | 9.1 | #84 | M2 | R20 |
| G85 | 「きぜつしていたなら」「進化していたなら」「ベンチから出ていたなら」「回復していたなら」は効果ではなく、ベンチにもどっても判定でき、何回満たしても 1 度だけ働く。回復は 10 以上 | 55〜56、63〜65 | 9.3 | #78 | M2 | 40 |
| G86 | 退化すると、特殊状態とかかっていた効果がなくなり、その番に出したばかりとして扱う。引きついだダメカンのダメージが退化後の最大 HP 以上ならきぜつする | 32 | 9.3、7.2 | #75 | M5 | 41 |
| G87 | 効果で直接場に出した進化ポケモンは退化できない | 32 | 9.3 | #75 | M5 | 41 |
| G88 | 「引きつぐ」で入れ替えたポケモンは、その番に使った特性の記録も引きつぐ | 50 | 9.1 | #75 | M5 | |

### 基本ルールの手順

| 番号 | 内容 | ページ | 章 | Issue | 段階 | 元 |
| --- | --- | --- | --- | --- | --- | --- |
| G89 | にげるは番に 1 回で、ねむり・マヒ・にげられない効果を受けているときはできない。ベンチが満員でもでき、ベンチが空ならできない | 7〜8、33 | 7.1、8.2 | #81 | M2 | R23 |
| G90 | 入れ替える効果は、にげられないときでも使え、にげるためのエネルギーをトラッシュしない | 25、33 | — | #78 | M2 | |
| G91 | 最初の番と、出したばかりのポケモン、進化したばかりのポケモンは進化できない | 8 | — | M1 済み | M1 | R25 |
| G92 | 「のせて進化させる」効果は、特別な指示がないかぎり、最初の番や出したばかりのポケモンにも使える。手札の進化カードをのせたときは手札から出して進化させたことになり、山札からのせたときはならない | 31、53 | 6.3 | #84 | M3 | 22、41 |
| G93 | サポートは番に 1 枚、スタジアムは番に 1 枚で、場と同じ名前のスタジアムは出せない | 10 | — | #84 | M2 | R26 |
| G94 | 効果でエネルギーをつけるのは、手札から番に 1 枚つけるのとは別に数える | 29 | — | #84 | M2 | |
| G95 | 回復のトレーナーズ・特性は、ダメカンののっていないポケモンを選んで使えない。複数を同時に回復するなら 1 匹でものっていれば使える | 27 | 2.1 | #84 | M2 | R14 |
| G96 | つけられないポケモンに特殊エネルギーをつけ替えると、そのエネルギーはトラッシュする | 30 | — | #84 | M2 | R15 |
| G97 | トラッシュや手札・山札にもどすカードは、効果を使った側ではなく持ち主の領域に置く | 23〜24 | — | #86 | M2 | |
| G98 | 片方だけが引き直したら相手は回数ぶんまで引け、両者とも引き直すときは回数を数えない | 15 | — | M1 済み | M1 | 28 |

## M2 と M3 の分け方

- M2 の段階の項目は、受け持つ Issue が作る仕組みと、試験用のカード（#77）で確かめます。
- M3 の段階の項目は、効果の種類が特定の実在のカード（写したワザを使う、退化させる、勝ちになる、など）にしか無いものです。受け持つ Issue は、そのテストが使う仕組み（ワザの段階、効果の解除、トリガーなど）を作り、テストは M3 でカードを書くときに足します。
- 「M1 済み」の項目には M1 のテストがあります（`setup`、`turn`、`attack`、`knockout` のテスト）。#91 で、一覧の各項目にテストがあるかを確かめました（下の「テストの索引」）。
- G43 は #91 で M3 に回しました。置き換える効果は 4 つの差し込み口で扱い（design-effects.md 5 章）、当時は、同じ差し込み口に 2 つ働いても結果が同じか、別の差し込み口で、順番を決める場面がありませんでした。そのあと #226 で、コインを投げて残る特性と、残ったあとトラッシュするどうぐが重なるようになりました。持ち主には選ばせず、コインを先に投げます。オモテならどうぐが残り、ウラでもどうぐが働くので、持ち主が損をしない順です。
- #129 で M3 の段階の項目を見直しました。M3 の 4 デッキ（#25）には、G20、G43、G51、G66、G76、G77、G86〜G88 にかかわるカードが無かったので、段階を M5 にし、#148 で追います。4 デッキのカードには置き換える効果が無く、G43 の場面も起きません。G76 は、`CardFilter::BasicEnergyOf` がカードの定義の種類で判定して派生値を見ないので仕組みとしては成り立っていますが、エネルギーのタイプを変える効果がまだ無いので、テストはその効果を書くときに足します。
- G92 は、手札からのせて進化させたときと、時期の制限の書かれていない効果を #129 までに確かめました（下の索引）。山札からのせて進化させたときも、#148 で確かめました。
- #148 で、M5 の段階の項目にテストを足しました。残るのは次の 2 つです。
  - G51：#271 で、「手札に加える前に」の特性を持つラッキーを使えるようにし、テストを足しました。
  - G76 の「エネルギーのタイプを変える効果に左右されない」：その効果を持つカードが、今のカードデータにありません。足すときにテストを書きます。

## テストの索引

M1・M2 の段階の項目と、それを確かめるテスト（#91）。M3 の段階の項目は #129、M5 の段階の項目は #148 で足しました。テストは `crates/ptcg-engine/src/` からのファイルと関数の名前で書きます。

| 番号 | テスト |
| --- | --- |
| G01 | `attack/tests/procedure.rs` `effects_forbidding_attacks_limit_what_can_be_declared`、`condition/tests.rs` `asleep_or_paralyzed_pokemon_cannot_attack_or_retreat` |
| G02 | `attack/tests/procedure.rs` `effects_forbidding_attacks_limit_what_can_be_declared` |
| G03 | `attack/tests/procedure.rs` `the_fail_coin_from_an_opponents_effect_on_tails_is_not_using_the_attack`、`the_fail_coin_comes_before_confusion_and_before_damage_comes_after_it` |
| G04 | `condition/tests.rs` `confusion_tails_puts_three_counters_and_ends_the_turn`、`confusion_heads_attacks_as_usual` |
| G05 | `attack/tests/procedure.rs` `an_attack_failing_by_its_own_condition_is_still_used` |
| G06 | `attack/tests/procedure.rs` `stages_run_in_the_guide_order`、`the_fail_coin_comes_before_confusion_and_before_damage_comes_after_it` |
| G07 | `attack/tests/procedure.rs` `stages_run_in_the_guide_order` |
| G08 | `attack/tests/procedure.rs` `an_explicit_order_deals_the_damage_after_the_effect` |
| G09 | `effect/tests/instructions.rs` `draw_takes_what_the_deck_has_and_does_not_lose`、`attack/tests.rs` `a_missing_defender_takes_no_damage_and_the_empty_field_is_judged` |
| G10 | `effect/tests/conditions.rs` `and_then_runs_only_after_something_was_done`、`and_then_keeps_the_first_part_when_the_second_cannot_be_done`、`attack/tests/procedure.rs` `damage_after_an_effect_with_then_needs_the_effect_to_happen` |
| G11 | `play/tests.rs` `and_then_needs_the_first_sentence`、`and_then_needs_the_first_sentence_for_abilities_too` |
| G12 | `play/tests.rs` `trainers_that_would_change_nothing_cannot_be_played`、`abilities_that_would_change_nothing_cannot_be_used`、`attack/tests/procedure.rs` `attacks_that_bench_to_a_full_bench_or_draw_from_an_empty_deck_can_be_used` |
| G13 | `attack/tests/procedure.rs` `an_attack_whose_effect_cannot_resolve_can_still_be_used`、`attacks_that_bench_to_a_full_bench_or_draw_from_an_empty_deck_can_be_used` |
| G14 | `effect/tests/conditions.rs` `if_you_do_needs_the_optional_part_done` |
| G15 | `effect/tests/choices.rs` `exact_count_is_capped_by_what_is_there_and_cannot_be_cut_short` |
| G16 | `effect/tests/choices.rs` `up_to_allows_choosing_none`、`play/tests.rs` `up_to_needs_something_to_choose_for_trainers` |
| G17 | `effect/tests/choices.rs` `searching_the_deck_for_a_kind_may_find_nothing_but_any_card_must_be_taken` |
| G18 | `effect/tests/choices.rs` `searching_shuffles_even_when_nothing_is_taken`、`looking_at_the_top_shuffles_even_when_no_card_goes_back` |
| G19 | `effect/tests/choices.rs` `benching_from_the_deck_with_a_full_bench_does_not_look`、`looking_to_bench_with_a_full_bench_does_not_look`、`play/tests.rs` `a_full_bench_blocks_trainers_that_only_bench_pokemon` |
| G20 | `attack/tests/borrowed.rs` `a_copied_attack_is_used_by_the_copier`、`a_borrowed_attack_counts_as_the_last_attack_by_its_name` |
| G21 | `damage.rs` `the_six_steps_run_in_the_guide_order` |
| G22 | `damage.rs` `zero_base_ends_before_the_attackers_bonus`、`attack/tests/procedure.rs` `zero_times_damage_ends_before_the_attackers_bonus` |
| G23 | `damage.rs` `attacker_and_defender_effects_down_to_zero_end_the_calculation`、`resistance_down_to_zero_or_below_ends_the_calculation`、`weakness_to_zero_is_not_cut_off` |
| G24 | `damage.rs` `weakness_uses_the_value_on_the_card`、`resistance_uses_the_value_on_the_card`、`attack/tests.rs` `weakness_and_resistance_use_the_values_on_the_card` |
| G25 | `attack/tests/procedure.rs` `modifiers_go_to_steps_by_who_has_them`、`modifiers_in_the_same_step_are_added_up_first`、`derived/tests.rs` `damage_modifiers_are_split_by_who_has_them` |
| G26 | `attack/tests/prevention.rs` `damage_parts_still_hit_a_pokemon_guarded_from_effects` |
| G27 | `damage.rs` `bench_damage_skips_weakness_and_resistance`、`attack/tests/procedure.rs` `bench_damage_skips_weakness_unless_told` |
| G28 | `attack/tests/procedure.rs` `ignoring_effects_keeps_the_removed_weakness` |
| G29 | `attack/tests/procedure.rs` `damage_to_itself_uses_weakness_and_unconditional_effects_only`、`attack/tests/prevention.rs` `protection_from_the_opponent_does_not_block_ones_own_attack` |
| G30 | `damage.rs` `either_of_two_types_matches_weakness_and_resistance` |
| G31 | `damage.rs` `damage_is_received_only_when_ten_or_more`、`attack/tests/procedure.rs` `on_damaged_effects_work_only_when_ten_or_more_damage_is_received`、`trigger/tests.rs` `on_damaged_needs_received_damage` |
| G32 | `attack/tests/prevention.rs` `damage_parts_still_hit_a_pokemon_guarded_from_effects` |
| G33 | `attack/tests/prevention.rs` `a_guarded_pokemon_can_be_chosen_but_takes_no_counters` |
| G34 | `attack/tests/prevention.rs` `a_guarded_pokemon_keeps_its_energy_and_takes_no_counters`、`condition/tests.rs` `pokemon_protected_from_attack_effects_do_not_get_conditions` |
| G35 | `attack/tests/prevention.rs` `switching_is_blocked_only_by_the_pokemon_receiving_it`、`only_the_pokemon_switched_in_decides_whether_switching_is_blocked` |
| G36 | `attack/tests/prevention.rs` `effects_on_the_player_are_not_blocked_by_pokemon_protection`、`play/tests.rs` `a_lock_on_the_player_stops_items` |
| G37 | `attack/tests/procedure.rs` `counters_from_an_attack_effect_ignore_weakness_and_knock_out_at_the_end`、`effect/tests/instructions.rs` `placing_counters_is_not_damage` |
| G38 | `attack/tests/prevention.rs` `a_guarded_pokemon_can_be_chosen_but_takes_no_counters` |
| G39 | `attack/tests/prevention.rs` `moving_counters_onto_a_guarded_pokemon_removes_them_but_places_none`、`effect/tests/instructions.rs` `removing_counters_stores_the_count_and_is_not_healing` |
| G40 | `attack/tests/prevention.rs` `protection_gained_later_keeps_effects_already_received` |
| G41 | `play/tests.rs` `a_pokemon_guarded_from_trainers_does_not_stop_the_card` |
| G42 | `knockout/tests/effects.rs` `survive_attack_leaves_ten_hp_only_from_full_hp`、`survive_attack_works_through_the_attack_procedure` |
| G43 | `attack/tests/incoming.rs` `a_survival_tool_is_discarded_after_saving_its_holder`。結果の違う 2 つは、コインを投げる特性を先に行う順に決めている（design-effects.md 5 章。#226） |
| G44 | `knockout/tests/effects.rs` `prize_count_effects_change_the_prizes_taken`、`a_tool_changes_the_prizes_taken` |
| G45 | `trigger/tests.rs` `the_orderer_is_fixed_for_each_timing`、`the_turn_player_orders_attach_triggers_one_at_a_time`、`the_damaged_side_orders_on_damaged_triggers`、`knockout/tests/effects.rs` `simultaneous_on_knock_out_effects_are_ordered_by_the_turn_player_before_trashing`、`checkup/tests.rs` `the_next_player_may_put_checkup_effects_before_the_conditions` |
| G46 | `trigger/tests.rs` `the_orderer_is_fixed_for_each_timing`。今の時期は、どれもガイドに順番を決める人の記述がある。記述の無い時期を足すときに、`TriggerTiming::orderer` とテストを足す |
| G47 | `trigger/tests.rs` `on_damaged_triggers_resolve_before_the_knock_out_check`、`attack/tests/procedure.rs` `on_damaged_effects_work_before_the_knock_out_check` |
| G48 | `trigger/tests.rs` `abilities_negated_before_matching_do_not_trigger` |
| G49 | `trigger/tests.rs` `attaching_energy_by_an_effect_triggers_once_per_card`、`a_multi_unit_energy_triggers_once` |
| G50 | `trigger/tests.rs` `declared_ability_can_be_used_right_after_playing_to_bench`、`declared_ability_is_lost_after_another_action` |
| G51 | `knockout/tests/as_prize.rs` `the_prize_enters_the_bench_and_may_take_another`、`a_declined_prize_goes_to_the_hand`、`the_ability_needs_room_a_face_down_prize_and_the_own_turn` |
| G52 | `checkup/tests.rs` `end_of_turn_effects_come_before_the_checkup` |
| G53 | `checkup/tests.rs` `checkup_goes_poison_burn_sleep_for_both_players_turn_player_first`、`the_next_player_may_put_checkup_effects_before_the_conditions` |
| G54 | `checkup/tests.rs` `the_next_player_may_put_checkup_effects_before_the_conditions`、`checkup_effects_left_for_later_come_after_the_conditions` |
| G55 | `checkup/tests.rs` `checkup_goes_poison_burn_sleep_for_both_players_turn_player_first` |
| G56 | `condition/tests.rs` `poison_and_burn_stack_and_the_others_replace_each_other` |
| G57 | `checkup/tests.rs` `paralysis_recovers_after_the_owner_spends_a_turn_paralyzed`、`paralysis_from_the_owners_own_turn_lasts_through_the_next_own_turn` |
| G58 | `checkup/tests.rs` `poison_counters_use_the_largest_become_then_add_more`、`a_new_poison_overwrites_the_number_of_counters` |
| G59 | `knockout/tests/effects.rs` `damage_counters_from_an_ability_knock_out_at_once`、`knockout/tests.rs` `evolving_into_lower_hp_knocks_out_before_the_next_action`、`checkup/tests.rs` `knock_outs_are_checked_at_the_end_of_the_checkup` |
| G60 | `knockout/tests/effects.rs` `on_knock_out_effects_resolve_before_the_pokemon_is_discarded`、`simultaneous_on_knock_out_effects_are_ordered_by_the_turn_player_before_trashing` |
| G61 | `knockout/tests.rs` `simultaneous_knock_outs_follow_the_next_turn_player_first` |
| G62 | `knockout/tests.rs` `only_the_remaining_prizes_are_taken_and_taking_the_last_one_wins`、`event/tests.rs` `an_attack_that_knocks_out_is_followed_by_prizes_and_a_new_active` |
| G63 | `victory.rs` `simultaneous_conditions_follow_the_table`、`every_combination_compares_the_number_of_conditions`、`knockout/tests.rs` `simultaneous_knock_outs_of_the_last_pokemon_are_judged_by_the_table`、`turn/tests.rs` `deck_out_together_with_the_opponents_empty_field_is_a_draw` |
| G64 | `knockout/tests.rs` `knocking_out_the_last_pokemon_wins_after_taking_prizes`、`turn/tests.rs` `player_who_cannot_draw_at_turn_start_loses`、`empty_deck_loses_only_when_its_owner_must_draw` |
| G65 | `knockout/tests.rs` `a_draw_ends_the_game_unless_tiebreak_is_enabled`、`in_a_tiebreak_taking_more_prizes_wins_at_once`、`a_draw_in_a_tiebreak_starts_another_tiebreak`、`victory.rs` `in_a_tiebreak_fewer_prizes_left_than_the_opponent_wins` |
| G66 | `ptcg-cards` の `generated/pool_tests/attacks.rs` `the_attack_wins_with_one_prize_left`（プレイヤーを守る効果とは組み合わせていない） |
| G67 | `derived/tests.rs` `cannot_wins_over_no_retreat_cost`、`can_works_only_where_the_rule_forbids_and_loses_to_cannot` |
| G68 | `derived/tests.rs` `increases_and_decreases_add_up`、`removal_wins_over_increases` |
| G69 | `derived/tests.rs` `conditional_cost_ignores_increases_and_decreases` |
| G70 | `derived/tests.rs` `negated_pokemon_does_not_count_as_having_an_ability` |
| G71 | `derived/tests.rs` `non_stacking_ability_works_once_however_many_are_in_play` |
| G72 | `derived/tests.rs` `max_hp_changes_only_pokemon_in_play` |
| G73 | `derived/tests.rs` `abilities_negating_each_other_both_disappear`、`ability_negation_is_simultaneous_not_chained` |
| G74 | `derived/tests.rs` `all_types_energy_counts_as_every_type` |
| G75 | `derived/tests.rs` `multi_count_energy_counts_by_units`、`one_unit_may_be_paid_with_a_two_unit_card`、`play/tests.rs` `retreat_counts_energy_in_units` |
| G76 | `effect/tests/sources.rs` `typed_energy_includes_all_type_energies`（特殊エネルギーを数えないことだけ。タイプを変える効果はまだ無い） |
| G77 | `attack/tests/borrowed.rs` `borrowed_attacks_are_not_the_pokemons_own`、`ptcg-cards` の `generated/fossil_tests.rs` `a_lent_attack_is_not_an_attack_the_pokemon_has` |
| G78 | `applied/tests.rs` `this_turn_ends_with_the_turn_before_the_checkup`、`opponents_next_turn_works_only_in_that_turn`、`own_next_turn_works_only_in_that_turn`、`until_end_of_opponents_next_turn_includes_the_checkup_before_it`、`until_end_of_own_next_turn_includes_the_checkups_before_it`、`checkup/tests.rs` `effects_resolved_in_the_checkup_see_the_checkup_phase` |
| G79 | `applied/tests.rs` `retreating_clears_the_effects_of_the_pokemon_going_to_the_bench`、`switching_clears_the_effects_of_the_pokemon_going_to_the_bench`、`evolving_keeps_the_pokemon_but_clears_its_effects`、`condition/tests.rs` `retreating_recovers_from_all_conditions`、`evolving_recovers_from_all_conditions` |
| G80 | `applied/tests.rs` の G79 の 3 つ。かける効果の出どころをトレーナーズにしている |
| G81 | `derived/tests.rs` `passive_effects_follow_the_position_not_the_pokemon`、`play/tests.rs` `a_lock_on_the_player_stays_after_the_pokemon_is_switched` |
| G82 | `effect/tests/instructions.rs` `returning_a_pokemon_to_the_deck_takes_its_cards_and_clears_effects`、`applied/tests.rs` `leaving_play_clears_effects_and_coming_back_is_another_pokemon` |
| G83 | `play/tests.rs` `an_ability_is_once_per_turn_for_each_pokemon`、`a_pokemon_that_returns_to_play_can_use_its_ability_again` |
| G84 | `play/tests.rs` `same_name_abilities_are_once_per_turn_even_after_leaving_play` |
| G85 | `effect/tests/conditions.rs` `healed_this_turn_survives_returning_to_the_bench`、`healing_nothing_is_not_healing`、`healing_twice_meets_the_condition_once`、`moved_from_bench_and_evolved_this_turn`、`knocked_out_during_the_last_turn` |
| G86 | `effect/tests/field.rs` `devolving_returns_the_top_card_and_keeps_the_rest`、`devolving_clears_the_effects_on_the_pokemon`、`a_pokemon_devolved_this_turn_cannot_evolve`、`knockout/tests/bench.rs` `devolving_the_tagged_pokemon_trims_before_the_knock_out` |
| G87 | `effect/tests/field.rs` `devolving_returns_the_top_card_and_keeps_the_rest`、`ptcg-cards` の `generated/deck_tests.rs` `a_pokemon_can_be_devolved_once_or_twice` |
| G88 | `ptcg-cards` の `generated/pool_tests/last_cards.rs` `the_used_ability_is_inherited` |
| G89 | `turn/actions/tests.rs` `retreat_discards_the_energy_and_switches_with_a_bench_pokemon`、`retreat_is_not_offered_without_enough_energy_or_a_bench_pokemon`、`retreat_works_with_a_full_bench`、`condition/tests.rs` `asleep_or_paralyzed_pokemon_cannot_attack_or_retreat`、`derived/tests.rs` `cannot_wins_over_no_retreat_cost` |
| G90 | `effect/tests/instructions.rs` `switching_needs_no_retreat_cost_and_clears_effects_of_the_benched` |
| G91 | `turn/actions/tests/evolve.rs` `evolution_is_not_offered_on_either_players_first_turn`、`pokemon_put_into_play_this_turn_cannot_evolve`、`pokemon_evolved_this_turn_cannot_evolve_again` |
| G92 | `trigger/tests.rs` `declared_ability_is_offered_after_evolving_by_effect_from_hand`、`evolving_by_an_effect_without_a_restriction_works_on_new_pokemon`。`effect/tests/evolution.rs` `only_evolving_from_the_hand_lets_the_ability_be_used` |
| G93 | `play/tests.rs` `supporters_are_once_per_turn`、`stadiums_are_once_per_turn_and_not_with_the_same_name` |
| G94 | `play/tests.rs` `attaching_by_an_effect_is_counted_apart_from_the_hand_attach` |
| G95 | `play/tests.rs` `trainers_that_would_change_nothing_cannot_be_played`、`healing_a_chosen_pokemon_needs_a_damaged_one`、`healing_the_pokemon_that_get_heads_needs_a_damaged_one` |
| G96 | `play/tests.rs` `special_energy_moved_where_it_cannot_be_attached_is_discarded` |
| G97 | `effect/tests/instructions.rs` `moved_cards_go_to_their_owners_zones`、`attachment/tests.rs` `the_discarded_energy_is_the_card_itself_whoever_has_the_turn` |
| G98 | `setup/tests.rs` `one_players_mulligan_lets_the_opponent_draw_after_prizes`、`simultaneous_mulligans_give_no_extra_draw`、`repeated_mulligans_raise_the_extra_draw_limit` |

## 確かめていないこと

- 一覧は、基本のルールだけでは誤りやすいと判断した項目を選んだもので、ガイドのすべての記述を網羅してはいません。
- 用語の定義だけの項目（「まんたん」「すでにとったサイドの枚数」「ルールを持つポケモン」など）は、カードの効果を書くときの確認に回し、この一覧には入れていません。
