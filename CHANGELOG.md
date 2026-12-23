# 変えたこと

版ごとに、画面と、呼ぶ先（castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch）の要る版と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。出す前の変更は `## Unreleased` の節に書き、出す時にその節を版の節にする。

## 6.1.0

セッションのパネルに CLI の行を、使用量の画面に CLI の絞りと effort ごとの表を足す版（AI-82）。呼ぶ先（castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch）の要る版は 6.0.0 と同じ（CLI と effort の欄を読むのは castlist 6.1.0 から。前の版の castlist でも画面は出る）。動かし方は同じ（image を替えるだけ）。

- **呼ぶ先の版（castlist）**: castlist の定義の留め（`ci/gen.sh` の `CASTLIST_TAG`）と、試験に使う image（`ci/upstream.env`）を 5.1.1 から 6.1.0 にし、`crates/castlist-client/` を作り直した（AI-82）。6.1.0 で足された欄（セッションの `cli`・使用量の `effort`）を読めるようにするため。callboard は frame の操作を呼ばないので、6.0.0 の変更（frame の受け渡しの名・`hints.explain`）は関わらない。`common.smithy` は替わっていない（artifact-shelf・pagetray は留めたまま）。足された欄はどれも任意なので、この変更だけなら前の版の castlist でも動く。画面と動かし方は替わらない。
- **docs**: [作る](docs/src/development.md) の、castlist を build する例の tag を、日英とも v6.1.0 にした。
- **セッションのパネル**（相関図）: 「今の状態」の model · effort の前に「CLI」の行（castlist の `GetSession` の `cli`。`claude`・`codex`。無ければ「—」）を足した（AI-82）。
- **使用量の画面**（`/usage/`）（AI-82）:
  - **CLI の絞り**: 「CLI」の一覧（引数 `cli`。1 つだけ。形は castlist の名と同じで、違えば 400）を足した。castlist には送らず、`ListUsage` の答えのセッションの `cli` で callboard が行を絞る。CLI の分からない行は「すべて」にだけ入り、在れば絞りの下に数を出す。
  - **effort ごと**の表（節の id `efforts`）を、「model と役割ごと」と「役割ごと」の間に足した。使用量の行の `effort` で数え、無い行は「記録なし」。セッションの数・リクエストの数・total input tokens の和・出力のトークンの和・額を出す（Codex CLI の model は額が $0 なので、トークンで比べる）。
  - 「model と役割ごと」の役割の行の effort を、使用量の行の値で数え、行に値が無い時だけセッションの最新の値で補うようにした（前は、みなセッションの最新の値）。役割の行は main のリクエストだけで数える。表の下の注と、最新の値を引けなかった時の注も替えた（引けなくても、行に記録された effort は出す）。
  - 「全体」の「API リクエスト」の説明に、Codex CLI では使った量の記録 1 つを 1 リクエストと数えることを足した。
  - **要る castlist**: 絞りと effort の表は、castlist 6.1.0 から（`cli`・`effort` の欄）。前の版の castlist でも画面は出る（CLI はみな分からない行、effort はみな「記録なし」で、役割の行の effort は前と同じ最新の値）。
  - 訳の鍵 `usage.filters.cli`・`usage.filters.cliUnknown`・`usage.efforts.*`・`params.shape.name` ・`usage.col.allInputTokens`・`usage.col.allOutputTokens` を足し、`usage.notes.effort`・`usage.models.effortUnread`・`usage.models.effortPartial`・`usage.total.requestsNote` の字を替えた。
- **docs**: [画面](docs/src/ui.md)（日本語と英語）の使用量の画面に、CLI の絞りと effort ごとの表を書いた。

## 6.0.0

頭の帯の「ほかの画面」の hexascope を、改名した heptascope にする版。設定の名を替えたので、版の頭を上げる。呼ぶ先（castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch）の要る版は 5.9.1 と同じ。動かし方は、`CALLBOARD_HEXASCOPE_LINK_URL` を書いていなければ同じ（image を替えるだけ）。

- **設定の名を替えた**: `CALLBOARD_HEXASCOPE_LINK_URL` → `CALLBOARD_HEPTASCOPE_LINK_URL`（browser が heptascope を開く URL の頭。既定は同じ `http://127.0.0.1:8804`）。**前の名が書いてあれば起きない**（新しい名と並べて書いても。3.0.0 の `CALLBOARD_PAGETRAY_LINK_URL` と同じ訳で、既定に黙って戻ると、書いた値が効いていないことに気づけないため）。空の値は、無いのと同じ。
- **画面の字**: 頭の帯の link の名と読み上げの名（「heptascope（新しいタブで開く）」）、Four Keys の頁の下の link（「heptascope で課題ごとに調べる」）を替えた。訳の鍵も `nav.apps.heptascope`・`fourKeys.toHeptascope` に替えた。指す所（既定の `http://127.0.0.1:8804/`）は同じ。
- **docs**: [起動と運用](docs/src/run.md) と [画面](docs/src/ui.md)（日本語と英語）の名と設定を替えた。

## 5.9.1

相関図の説明の段落を消す版（t-42cy）。図・凡例・パネル・CI の帯・設定・呼ぶ先の要る版は 5.9.0 と同じ。

- **図の説明の段落**: 相関図（`/graph/network`）の凡例の上にあった、図の読み方と操作の長い段落を、日本語と英語の画面から消した。読み方と操作は、docs の「画面」の「相関図」にある。訳の鍵 `network.legend` を消した。

## 5.9.0

相関図の下のセッションの表を消す版（t-5r6d）。図・パネル・CI の帯・設定・呼ぶ先の要る版は 5.8.1 と同じ。

- **セッションの表**: 相関図（`/graph/network`）の下の表と、その絞りの form・次の頁・額の列を消した。相関図の頁を組む時に castlist へ聞かなくなった（前は、開くたびに `ListSessions` と `ListUsage` を 1 度ずつ。図の材料とパネルは今までどおり聞く）。期間のセッションを一覧で絞って探すには、castlist の `ListSessions`（`GET /api/sessions`）を使う。
- **前の URL**: 表の引数（`binding`・`at`・`kind`・`model`・`effort`・`active`・`launched_by`・`skewed`・`sort`・`order`・`limit`・`after`）と 2 つ目からの `label` の付いた URL は、それを落とした相関図へ 308 で送る。`/actors/` は、初めの `label` と期間だけを運ぶ（`#sessions` は付けない）。
- **3D を描けない browser**: 表を勧める代わりに、「相関図を表示するには、WebGL と JavaScript が必要です。」とだけ書く。

## 5.8.1

相関図の CI の帯が、多い時に新しい方から欠けないようにする版（ACTSW-1）。画面・道・設定・呼ぶ先の要る版は 5.8.0 と同じ。

- **CI の記録**: 期間を 1 日ごとに分け、新しい方から読む。数（10,000 ほど）か時間（1 秒）の上限で止めた時と、途中の日が聞けなかった時は、読み終えた新しい日だけを描き、図の端の行に「新しい方だけを描いています」と出す（前は、数の上限では新しい方が欠け、時間の上限では CI の帯が 1 本も出なかった）。
- **release の手順**: `ci/release.sh tag` が、tag を打てたのに終わりの片付けで落ち、1 で終わっていたのを直した。

## 5.8.0

相関図に、GitHub Actions の CI の待ちと実行を帯で添える版（ACTSW-1）。記録は actions-stopwatch から読む。要る版: castlist・artifact-shelf・pagetray・four-keys は 5.7.1 と同じ。actions-stopwatch は任意で、使うなら 0.1.0 から。

- **CI の帯**: 相関図の課題の筋の内側に、run の試み 1 回を細い線 1 本で出す（灰の実線 = 実行、白い破線 = runner を 3 分を越えて待った間、薄緑 = 走っている、× = 落ちて終わった。時間の上限で切れた物を含む）。課題に結べない物は、筒の下の外に並べる。「CI を出す」で消せる。凡例の下に、記録がどこまで届いているか（止まっている・設定なし・読めないも）を 1 行で書く。
- **CI の記録**: `GET /api/network/lanes` の答えに `ci` の欄を足した。期間に動いた workflow の回ごとに、runner を待った間・job が動いた間・落ちた時刻と、branch の名（push の回は merge の題も）から読んだ課題の Key を返す。actions-stopwatch を 1 秒まで待ち、応えない時は訳だけを返す（図のほかの材料は今までどおり返る）。
- **設定**: `CALLBOARD_ACTIONS_STOPWATCH_URL` を足した。書かなければ actions-stopwatch には聞かず、`ci` は「設定なし」を返す。起動した時の行の終わりに `actions-stopwatch=…` が出る。
- **release の手順**: 手で打っていた段を `ci/release.sh` にした（`prepare <版>` で版を上げる file を書き替え、`tag <版>` で origin の main に tag を打って push し、`check <版>` で release の run を待って image・`latest`・release の中身の一覧・本が出たかを見る）。手順の訳・落ちた時の流し直し・rc・戻す時・機微な物が出てしまった時は、script の頭の注に移した。試験は `ci/test-release.sh`（CI の job `test`）。
- **docs**: 「release を出す」を、script の 3 つの命令への案内と「image に入る物」の表に縮めた。表の下にあった直し方の注（musl の版など）は、`Containerfile` などそれぞれの file の注に移した。

## 5.7.1

image に tag `latest` も付ける版。画面・道・設定・呼ぶ先の要る版は 5.7.0 と同じ（image を `ghcr.io/uraitakahito/callboard:v5.7.1` か `:latest` にして起動し直す）。docs の「動かす」の命令は `ghcr.io/uraitakahito/callboard:latest` を取るので、版を書き替えずにそのまま写して打てる。

- **release の workflow**: 版の tag（`v<版>`）を置いた後、新しい job `latest` が、その image（同じ digest）に `latest` も付ける。付けるのは、tag が rc を除いていちばん新しい版の時だけ（`ci/is-newest-release.sh`。試験は `ci/test-is-newest-release.sh`）。rc と、新しい版の後に出した古い版の直しは、`latest` を動かさない。版ごとの `:v<版>` は今までどおり置く。
- **docs**: 「動かす」の image と起動の 2 行を `:latest` にし、版を上げる時は `container image pull` で取り直してから起動する、戻す時は前の版の `:v<版>` で起動する、と書いた。「release を出す」に job `latest` と、それだけが落ちた時の流し直しを書いた。
- **image の取り**（AI-90）: CI と release で、元の image・相手の image・置いた image を先に取り、registry との通信が切れたら取りだけをやり直す（`ci/pull-image.sh`）。image の中身は変わらない。

## 5.7.0

課題の額を、字でなく回る $ の金貨で出す（AI-83）。前は、課題の名の後の小さな字（`t-23zs $1.8`）でしか読めず、どの課題に額がかかったかが、ひと目で分からなかった。道・設定・呼ぶ先の要る版は 5.6.0 と同じ。image を `ghcr.io/uraitakahito/callboard:v5.7.0` にして起こし直す。

- **課題の金貨**: 相関図の課題の名の上に、$ の金貨を 1 枚置いて回し、まわりに星をまたたかせる。図に出ている課題のうち、いちばん大きい額との比の根で、金貨の径（4〜20）と星の数（1〜8）が決まる。額の無い課題と、額を出せない期間では出さない。OS の「視差効果を減らす」（`prefers-reduced-motion`）では、回さず、またたかせない。
- **額の字**: 課題の名の後の額の字を消した。額は、課題の名か金貨に重ねると出る（「額 $1.8（この期間）」。前は、課題の名に重ねても何も出なかった）。図の上の計は変わらない。
- 凡例に金貨の行を足した（訳の鍵 `network.keys.coin`）。
- 図の説明の文から「（今のプロフィールと同じ中身）」（英語は「(the same contents as its profile)」）を消した。プロフィールの頁は 5.0.0 で無くなっている。

## 5.6.0

ページの一覧とメッセージの一覧で、左の欄の長い名の並びを短くする（t-rb62・t-qxas）。ページの一覧は、前は候補をみな出していて（送り手 100・workspace 100・Key 100 など）、下の組（種類・Key・project）まで長く送る要があった。メッセージの一覧は、名の並びを外し、行の名と探す欄で絞る。道は、メッセージの一覧の引数 `q` が足されただけ。設定は 5.5.1 と同じ。呼ぶ先の要る版も同じ（ページの送り手の候補が新しく置いた順に並ぶのは、artifact-shelf 2.1.0 から。前の版でも動き、順が多い順のままなだけ）。image を `ghcr.io/uraitakahito/callboard:v5.6.0` にして起こし直す。

- **候補の多い組を畳む**: 絞り込みの列で、候補が 10 件を超える組は、頭の 5 件だけを出し、残りを「ほか N 件を表示」に畳む（押すと開く。候補は減らさない）。組の名では分けず、どの組にも同じ決まり。選んである候補が畳む側にあれば、出す側の終わりに出す。開いた畳みは、ページが置かれて列が差し替わった後も開いたまま。
- **付随する id を行から隠す**: 一覧の行の送り手の名の下に出していた付随する id（`claude.session:…`）は、名に重ねると出る（`title`）。Key の画面の file の枠は、前のまま。
- **workspace に添える Key を 1 行に**: 候補の下の Key の並びは 1 行で切り（…）、全部は重ねると出る（`title`）。
- **メッセージの一覧の絞り込み**（t-qxas）: 絞り込みの列から、受け手・送り手・Key の候補の並びを外した（列は状態と project だけ）。前は、名が 100 行ずつ 3 組並び、ほとんどが課題の Key で、名の 8 割は 100 行の外で選べなかった。代わりに、行の「送り手 → 受け手」の名を押すと、その名で絞る。操作の帯に探す欄（引数 `q`。本文・送り手・受け手に含む字。pagetray の `ListMessages` の `q` に渡す。Key は探さない）と、今の絞りの釦（「受け手: tpm ×」。押すと、その絞りだけ外す）を足した。引数 `to`・`from`・`key` は今までどおり（相関図のパネルの link はそのまま働く）。今選んでいる状態・project は、件数が 0 になっても列に残る（押すと外せる）。道・設定・呼ぶ先の要る版は同じ。訳の鍵は `messages.search.*`・`messages.tagRemove`・`messages.bySender`・`messages.byRecipient` を足した。

## 5.5.1

相関図のカメラの釦を消す版（t-tqgp。Product Manager の言葉: 「相関図のこのボタンは不要です。削除してください。」）。道・設定・呼ぶ先の要る版は 5.5.0 と同じ（image を `ghcr.io/uraitakahito/callboard:v5.5.1` にして起こし直す）。

- **カメラの釦**: 図の上の「横から」「正面から」「動いている課題へ」（英語は「Side」「Front」「Go to running issues」）の 3 つを消した。カメラは今までどおり初めは横から見て、ドラッグで回し、ホイールで寄る。
- 訳の鍵 `network.views.*` を消した。
- **「盤」を「パネル」に**: 相関図の図の横に出す、選んだセッションと課題の中身の枠の呼び名を、「盤」から「パネル」にした（「セッションのパネル」「課題のパネル」。英語の画面と本は、前から panel）。画面の日本語の字は、図の説明の文と、「課題 `<Key>`（課題のパネルへ）」「課題のパネルの読みが時間内に終わりませんでした。頁を読み直してください。」「セッションのパネルを読めませんでした（訳）」を替えた（訳の鍵 `network.legend`・`profile.related.task`・`network.task.slow`・`network.js.panelFailed`。鍵は同じ）。本（日本語）と code の注も合わせた。道・訳の鍵・code の名（panel）は替えない。この file の前の版の節は「盤」のまま（出した版の記録）で、`ci/check-wording.sh` は、ほかの所の「盤」を止める。
- **client の作り直し**: castlist と four-keys の client を、castlist 5.1.1・four-keys 0.2.1 の定義で作り直した（t-3xtr）。足された操作（`GetUsageFrame`・`PutImageVersions`・`DismissGap`）は呼ばないので、要る版は変わらない。CI で試す相手の image も、この 2 つの版にした。

## 5.5.0

相関図に、額と effort を足す（t-ktwr）。前は、どのセッションがいつ多く使ったか・どの effort で動いているかを、図から読めなかった。道と設定は 5.4.1 と同じ。呼ぶ先の要る版も同じ（額は castlist の `ListUsage` で読む。castlist 2.1.0 から在り、セッションの一覧の額の列がもう使っている）。image を `ghcr.io/uraitakahito/callboard:v5.5.0` にして起こし直す。

- **管の太さ＝額**: セッションごとの帯を、額の在る 1 時間（UTC の時の境）ごとに切り、その 1 時間に使った額で太さを決める（額の無い間は 1.8、1 時間 $20 で 4.0 になって止まる。額が大きいほど太く、伸びは根で抑える）。太い管ほど薄く描く。太い管が隣と重ならないよう、同じ筋のセッションをずらす幅を 3 から 8 に、役割の位置の間を 14 から 34 に広げた。帯を持たない軸のセッション（TPM メンバーなど）は、期間の額で点を大きくする（$100 で止まる）。
- **effort の点**: セッションの形の上に、effort の段の数だけ小さな灰の点を並べる（low 1 〜 max 5。記録なしは点なし。人には付けない）。
- **額の字**: 筋の手前の端の課題の名の後に、その課題の期間の額（`t-23zs $1.8`）。セッションに重ねた説明に期間の額（「額 $47.2（この期間）」）、額の在る 1 時間の管に重ねた説明に、その 1 時間の額（「この 1 時間 $11.0」）。図の上に、額を聞いた期間と計（「額の期間: … から …（UTC の時の境に揃えています）。計 $619.8」）。凡例に、管の太さと effort の点の 2 行。
- **材料の道** `GET /api/network/lanes`: セッションに `cost`・`spend`（1 時間ごとの額）、筋に `cost`、頭に `cost`（`window`・`total`・`note`）を足した。castlist の `ListUsage` を 1 度読む。額を出せない時（期間が 31 日を越える・時間内に読めない・記録が多すぎる・castlist が読めない）も図は出し、管を元の太さで描いて、図の上に訳を書く。
- 訳の鍵は `network.costNote.*`・`network.js.cost`・`network.js.hourCost`・`network.js.costWindow`・`network.keys.spend`・`network.keys.effort` を足した。

## 5.4.1

「課題の筋」の言い方を替え、相関図の説明の文を短くする版（t-hars）。初めて使う人に、押すと何が出るかが伝わるように。道・設定・呼ぶ先の要る版は 5.4.0 と同じ（image を `ghcr.io/uraitakahito/callboard:v5.4.1` にして起こし直す）。

- **課題のやりとり**: 課題 1 つのメッセージを往復で並べる画面（`/messages/tasks/<Key>`）の呼び名を「課題の筋」から「課題のやりとり」にした。相関図の課題の盤の link は「この課題のやりとりを見る」（前は「メッセージの画面へ（課題の筋）」。英語は「Show this task's thread」）、メッセージの一覧の Key の説明・課題の一覧の断り・tab の題（「<Key> のやりとり ・ メッセージの記録 ・ callboard」）も合わせた。道と code の名（thread）は替えない。
- **課題の盤の見出し**: 「課題の筋」を「課題の期間」に、行を「始め」「終わり」に、「筋のセッション（登場の順）」を「この課題のセッション（登場の順）」にした（英語は「Issue period」「Start」「End」「Sessions of this issue」）。図の線の名（説明の文の「課題の筋」）は替えない。
- **説明の文**: 頭の「奥行きは時刻で、手前が期間の終わり（今）、奥ほど古い時刻です。」（英語の画面は「Depth is time: …」）を消した。図の目盛りの輪と時刻の字で見れば分かるため。
- 訳の鍵は `messages.toThread`・`thread.title`・`tasks.older`・`network.legend`・`network.task.*` の文を替えた（鍵は同じ）。

## 5.4.0

相関図で課題の名を押すと、図の横に課題の盤を出す版（t-fg7q）。前は課題の筋の画面へ移り、図から離れた。道を 1 つ足した。設定・呼ぶ先の要る版は 5.3.0 と同じ（image を `ghcr.io/uraitakahito/callboard:v5.4.0` にして起こし直す）。

- **課題の盤**: 筋の手前の端の課題の名を押すと、その課題の筋の始めと終わり・メッセージの数（通数・往復・返事待ち・最後の時刻。課題の筋の画面と同じ数え方）・筋のセッション（登場の順に名・役割・状態）を、セッションの盤と同じ所に出す。課題の筋の画面へは盤の中の link で行く。URL は `?task=<Key>`（`session` と両方なら `session`）。断片の道 `GET /graph/network/task/{key}` を足した。
- **セッションの盤の link**: 「課題とメッセージ」の節を足した。筋に乗るセッションは課題の盤と名簿の Key のメッセージへ（課題の筋の画面へは課題の盤から）、軸のセッションは名簿の Key が送った・受けたメッセージへ。
- **待ち**: `?task=` で開いた頁は、課題の盤と下のセッションの表を並べて引き、盤が 4 秒の内に読めなければ、頁と表は出して盤にそう書く。
- 訳の鍵は `network.panel.taskLabel`・`network.panel.taskNotFound`・`network.task.*`・`profile.related.*` を足し、`network.legend` の文を替えた。

## 5.3.0

相関図で、セッションの色と形を役割で分ける版（t-ss4n）。前は色が最新の model で、どれが TPM か・Staff Engineer かを図から読めなかった。道・設定・呼ぶ先の要る版は 5.2.0 と同じ（image を `ghcr.io/uraitakahito/callboard:v5.3.0` にして起こし直す）。

- **色**: セッション・帯・起動した線を、材料の `role` の色にした（TPM 黄・Software Engineer 空色・Staff Engineer 橙・Tech Lead 赤紫・DevOps Engineer 青緑・Sustaining Engineer 砂・Auditor 朱・人 白・役割なし 灰。色の覚えにくい人にも分かれやすい Okabe–Ito の組が基）。線は起こした側の役割の色で、濃さを 0.5 から 0.7 に、幅を 0.4・1.4 から 0.8・1.6 に上げた。動いている帯は緑のまま。色は `site.css` の `--r-*`（明るい色と暗い色で同じ。図の地はいつも暗い）。`--m-*` は使用量の図とタイムラインのために残す。
- **形**: TPM 立方体・Software Engineer 球・Staff Engineer 三角錐・Tech Lead 六角の板・DevOps Engineer 柱・Sustaining Engineer 横の錠剤・Auditor 逆さの四角錐・人 八面体・役割なし 球。球のほかは暗い角の線を引く。筋の上の止まったセッションを 3.2 から 4.5 に大きくし、動いているセッションの色は 0.7 倍に落とす（光の滲みで形が潰れないように）。
- **遠くの点**: カメラとの道のりが 700 を越えたら、形と輪を道のり ÷ 700 倍（2.5 倍まで）に大きく描く。名の字は大きくしない。
- **凡例と説明**: 凡例の model の色の丸を、役割ごとの印（形の SVG）と名に替えた。点に重ねた時の説明に役割の名の行を足した。訳の鍵は `network.keys.role.*`・`network.keys.roleLine`・`network.roles.*` を足し、`network.keys.otherModel`・`network.keys.human` を消した（人の印は `network.keys.role.human`）。
- **目盛り**: 時刻の目盛りの字を、輪の上 22 から 75 へ上げた（手前の筋の名の字と重ならないように）。
- model・effort の絞りは今のまま。

## 5.2.0

頭の帯で、今開いている画面の項目を、地を強調の色にした塊で示す版（t-u84a）。画面の写しを小さく切っても、どの画面の写しかがわかるように。道・設定・呼ぶ先の要る版は 5.1.1 と同じ（image を `ghcr.io/uraitakahito/callboard:v5.2.0` にして起こし直す）。

- **頭の帯の印**: 画面の間の link（相関図・使用量・Four Keys・ページ・メッセージ）のうち、今の画面の物に `aria-current="page"` を付け、`site.css` が地を強調の色・字を地の色の太字にする（明るい色と暗い色の両方で、同じ変数を使う）。課題の一覧と課題の筋は「メッセージ」に付ける。入口と誤りの画面には付けない。読み上げでも、今の画面の項目と読まれる。
- **組み方**: 画面ごとの処理が、今の画面（`Screen`）を template に渡す（`Nav::at`。入口と誤りの画面は `Nav::nowhere`）。template は前と同じく `nav.pages` などの link を読み、`base.html` が `nav.is(…)` で印を付ける。

## 5.1.1

呼ぶ先の castlist・artifact-shelf・pagetray の client を、前の名（「アクター」）を消した castlist 5.0.0 と、その定義を写し直した artifact-shelf 2.0.1・pagetray 4.0.1 の定義で作り直した版（t-2gjz）。画面・道・設定は 5.1.0 と同じ。**要る版: castlist 5.0.0・artifact-shelf 2.0.1・pagetray 4.0.1 から**（この 3 つの定義で作った client で呼び、この 3 つの版で試した）。動かし方（設定）は 5.1.0 と同じ（先に castlist を 5.0.0 に、artifact-shelf を 2.0.1 に、pagetray を 4.0.1 に上げてから、image を `ghcr.io/uraitakahito/callboard:v5.1.1` にして起こし直す）。

- **client の作り直し**: `ci/gen.sh` の定義の tag と digest、`ci/upstream.env` の 3 つの image と版を替え、3 つの crate を作り直した。castlist の client からは、5.0.0 で消えた前の名の操作（`RegisterActor`・`GetActor`・`ListActors`・`GetLineage`・`ListActorSettings`・`GetActorSettingAt`・`ResolveActors`）と型（`ActorId`・`ActorKind`・`ActorSummary`・`ActorRef`）、答えの欄（`actorId`・`actorName`・`actors`・`actor`）と引数（`ListEvents` の `actor`・`ListUsage`・`ListWork` の `actorId`）が消え、`ActorState` は `SessionState` になった。artifact-shelf・pagetray の client からは、答えの送り手の `sender.actor` が消え、送り手の型は `SessionSummary`・`SessionRef` になった（置く要求の古い名 `actorIssuer`・`actorRef` と絞りの `actor` は、相手が断るために `@deprecated` のまま定義に残る。callboard は使わず、server の crate の lint `deprecated = "deny"` で止める）。callboard は 5.1.0 で新しい名だけを使っていたので、code は替えていない。
- **新しい名の欄の空**: castlist の `sessionId`・`sessions` は 5.0.0 でも `@required @clientOptional`（生成した client では Option で、答えに無ければ空の字・空の並びで埋める）、artifact-shelf・pagetray の送り手の `session` は任意の欄（中の id・名は、答えに無ければ空の字で埋める）のままなので、無い・空の答えを読めない答え（503「答えを読めません」）にする扱いは 5.1.0 のまま残す。
- **前の URL の受け**: castlist 5.0.0 は、セッションの行の `url` を `/graph/network?session={id}` で返す。callboard の前の引数 `?actor=` の 308 の転送は、置いた後のページや控えの中の古い URL を受けるために残す。
- **古い版に向けた時**: castlist 4.1.0 より古い版・artifact-shelf 1.1.0 より古い版に向けた時は、5.1.0 と同じく動かない（[動かす](docs/src/run.md)）。castlist 4.1.x・artifact-shelf 1.1.0〜2.0.0・pagetray 3.1.0〜4.0.0 は、callboard が呼ぶ操作と欄の形が同じで動く見込みだが、試していないので支えない。
- **試験**: 相手の答えを真似る所を 5.0.0・2.0.1 の形にした（偽の castlist のセッションの行の `url` を `/graph/network?session={id}` に、ページの一覧の試験の送り手から `actor` を外した）。

## 5.1.0

Claude Code の session 1 つの呼び名を「アクター」から「セッション」に替え、呼ぶ先の castlist・artifact-shelf・pagetray を、それぞれが新旧を並べた版で足したセッションの名で呼ぶ版（t-2gjz）。前の道と引数は今の名へ 308 で送るので、外の URL は開き続ける。呼ぶ先の新しい名を使うので、**castlist は 4.1.0 から、artifact-shelf は 1.1.0 から、pagetray は 3.1.0 から**要る。動かし方（設定）は 5.0.0 と同じ（先に castlist・artifact-shelf・pagetray を上げてから、image を `ghcr.io/uraitakahito/callboard:v5.1.0` にして起こし直す）。

- **docs**: 5.0.0 の節と [画面](docs/src/ui.md) の、`/actors/` の転送の期間の字を直した。`active_from` だけの時、`active_from` から今までが 24 時間に満たなければ、終わりは今でなく `active_from` の 24 時間後（相関図の期間の決まり）。挙動は替えていない（t-v4ps。t-q7bu の review-11 の提案）。
- **呼び名**: 画面と docs の、Claude Code の session 1 つの呼び名を「アクター」から「セッション」（英語の画面は Session）に、課題を受け持つ者の呼び名を「担当」から「メンバー」（Member）に替えた。Claude Code が付ける id は「Claude Code の session id」と書く。英語の画面の「main session」は「main agent」に替えた（t-2gjz）。字の見張り（`ci/check-wording.sh`）は、「」で包まない「アクター」「担当」も当てる。
  - **道と引数**: 盤の断片の道を `/graph/network/actor/{id}` から `/graph/network/session/{id}` に、相関図とページの一覧の選んだセッション（送り手）の引数を `actor` から `session` に替えた。前の道と引数は今の名へ 308 で送る（ほかの引数は並びを保ち、両方あれば `session` を取る）。前の一覧とプロフィールの道（`/actors/`・`/actors`・`/actors/{id}`）は、`#sessions`・`?session=<id>` へじかに送る。ページの一覧の送り手の link は `?session=<id>`。相関図の材料の道（`/api/network/lanes`）の答えの `actors` は `sessions` に替えた（読むのは callboard の script だけ）。
  - **訳の鍵**: `nav.actors` を `nav.sessions`、`thread.holder.seat` を `thread.holder.member`、`usage.col.seats`・`usage.total.seats` を `usage.col.sessions`・`usage.total.sessions`、`usage.models.effortSeats_*` を `usage.models.effortSessions_*` に替えた。HTML の id と class も替えた（`#actors` は `#sessions`、`actor-panel` は `session-panel`、`h-seat` は `h-member`）。前の `…#actors` の URL（5.0.0 の 308 の行き先・控えのページの link）は、頁は開くが表までは寄らない。
- **castlist の呼び**: castlist の client を castlist 4.1.0 の定義で作り直し、セッションの名の操作と欄（`ListSessions`・`GetSession`・`GetSessionLineage`、`ListUsage` の `sessionId`・`sessions`、`GetTimeline` の出来事の `sessionId`）を呼ぶようにした。前の名（`ListActors`・`GetActor`・`GetLineage`・`actorId`・`actors`）は読まず、server の crate の lint `deprecated = "deny"` で読み残しを止める。新しい名の欄の無い答えは、読めない答え（503「答えを読めません」）とする。**castlist は 4.1.0 から**要る（t-2gjz）。
- **artifact-shelf・pagetray の呼び**: artifact-shelf と pagetray の client を artifact-shelf 1.1.0・pagetray 3.1.0 の定義で作り直し、ページの一覧の送り手を新しい名（答えの `sender.session`・`ListPages` の絞り `session`）で読むようにした。前の名（`sender.actor`・絞りの `actor`）は使わない（同じ lint で止める）。送り手の `session` が無い（castlist の答えの無い送り手）時は、前と同じ「未確認」。`session` が在るのに id か名が空の答えは、読めない答え（503「答えを読めません」。ページの一覧と file の枠）とする。**artifact-shelf は 1.1.0 から、pagetray は 3.1.0 から**要る（1.1.0 より古い artifact-shelf では、送り手がみな「未確認」になり、送り手の絞りが効かない。callboard が呼ぶ pagetray のメッセージの操作の形は 3.0.0 と同じ。t-2gjz）。

## 5.0.0

アクターの一覧 `/actors/` とプロフィール `/actors/{id}` の 2 つの頁を消し、相関図の表と盤へ 308 で送る版（t-q7bu の段 2。Product Manager の言葉: 「足りた。段 2 へ」。相関図の盤と表で足りた）。画面の頁を消すので major。呼ぶ先（castlist・artifact-shelf・pagetray・four-keys）の要る版と、動かし方（設定）は 4.2.0 と同じ（image を `ghcr.io/uraitakahito/callboard:v5.0.0` にして起こし直す）。

- **前の道は、相関図へ 308 で送る**（消さずに残す。置いた後のページの link は直せないため）。外の URL（roster と castlist が出すプロフィールの URL・置き場のページの中の link）は、この転送で開き続ける。

  | 前の道 | 送る先 |
  |---|---|
  | `/actors/{id}` | `/graph/network?actor=<id>`（期間を付けない。盤がそのアクターの稼働した間から窓を決める。引数は運ばない） |
  | `/actors/`・`/actors` | `/graph/network?…#actors`（図の下の表）。`label`（重ねも）はそのまま、`active_from` は `from`、`active_to` は `to` に名を替え、表の絞りと並べ・`limit`・`after` は同じ名で運ぶ。知らない引数と空の値は落とす |

  - `/actors/` に期間（`active_from`・`active_to`）が無ければ、直近 7 日（前の一覧の既定）を `from`・`to` に書いて送る。前の一覧は、ほかの絞りがあって期間の無い時は期間を切らなかったが、図は窓が要るので、その時も 7 日になる。
  - 期間の端が片方だけなら、その端だけを運ぶ。無い方の端は相関図の決まりで埋める（`active_to` だけなら、その 24 時間前から。`active_from` だけなら、今まで（そこから今までが 24 時間に満たなければ、`active_from` から 24 時間）。前の一覧は、無い方の端では切らなかった）。
  - 登場の記録が無いアクター（登録だけのアクター）は、表に出ない（表は、いつも期間で castlist に聞き、castlist は期間で聞くと登場していないアクターを返さない。前の一覧は、ラベルなどで絞って期間が無い時に出していた）。盤は、id で今も開ける（`/graph/network?actor=<id>`）。
  - `/actors/{id}` は、無いアクターでも、castlist に聞けない時も、相関図の頁（200）に着き、盤に訳を書く（前は 404・503 の頁）。
  - 308 は browser が覚えるので、`/actors` の道の名は、ほかの物に使い直さない。
- **消した物**: 一覧とプロフィールの頁、上の帯の「アクター」、入口の castlist の節の「アクターの一覧」、相関図の見出しの「一覧へ」と、使わなくなった訳の鍵（`common.toActors`・`home.castlist.actors`・`list.title`・`list.heading`・`list.defaulted`・`list.filters.activeFrom`・`list.filters.activeTo`・`profile.title`）。
- **ページの一覧の送り手の link**: 押した先を、プロフィールから相関図の盤（`/graph/network?actor=<id>`）に替えた。

## 4.2.0

相関図で、選んだアクターの中身と、同じ絞りのアクターの表を、頁を離れずに読めるようにした版（t-q7bu）。呼ぶ先（castlist・artifact-shelf・pagetray・four-keys）の要る版と、動かし方（設定）は 4.1.1 と同じ（image を `ghcr.io/uraitakahito/callboard:v4.2.0` にして起こし直す）。

- **相関図の横に、選んだアクターの盤を出す**: 点か帯を押すと、図の横（狭い画面では図の下）に、そのアクターのプロフィールと同じ中身（事実・起こした系譜・使用量・出来事）の盤を出す。選んだアクターは URL の `actor=<id>` が持ち、戻る・進むで盤も替わる。盤の中のほかのアクターへの link は、頁を読み直さずに盤を替える。盤の断片は `GET /graph/network/actor/{id}` が返す。期間を書かずに `?actor=<id>` で開くと、そのアクターの稼働した間から窓を決める。プロフィール `/actors/{id}` の本文も、同じ部品（`templates/actor_panel.html`）で組む（中身は替えていない）。
- **相関図の下に、アクターの表を出す**: 図と同じラベルと同じ稼働した期間で絞ったアクターの表（アクターの一覧 `/actors/` と同じ列・額の列・次の頁）を、図の下の `#actors` に出す。表の絞り（種類・model・effort・稼働中・時計のずれ・並べ・ラベルを重ねる など。名は一覧と同じ）は、相関図の URL が持つ。名の link は、そのアクターを選んだ相関図で、script は頁を読み直さずに盤を出す。表と盤は、script と WebGL が無くても読める。
  - 3D を描けない browser（JavaScript を切った・WebGL が無い）に勧める先を、アクターの一覧 `/actors/?…` から、下の表（`#actors`）に替えた。
  - 頁は表を引いてから返す（castlist を待つのは 2 秒まで。`?actor=` で開いた時は盤と合わせて 4 秒まで）。castlist に聞けない・時間内に答えない時も、頁は出し、表の所に訳を書く。
  - `label` を重ねた時、図は初めの 1 つだけで絞り（材料の道が 1 つだけを受けるため）、そう書く（表は、みなのラベルで絞る）。前は 2 つ目からを 400 で断っていた。
  - アクターの一覧の画面は、表の部品（`templates/actor_table.html`）を相関図と分け合うようにした（画面は替えていない）。
- **依存**: serde_json を 1.0.157、serde を 1.0.230 に上げた（advisories の落ちを直す）。

## 4.1.1

画面と docs の呼び名「席」を「アクター」にそろえ（t-pmaz）、呼ぶ先の castlist の client を 3.0.0 の定義で作り直した（t-m4kv の段 5）版。**使用量は castlist 2.5.0 から要る**（4.1.0 までは前の名でも読めた）。artifact-shelf・pagetray・four-keys の要る版と、動かし方（設定）は 4.1.0 と同じ（image を `ghcr.io/uraitakahito/callboard:v4.1.1` にして起こし直す）。

- **呼ぶ先の castlist**: castlist 3.0.0 の定義（`ci/gen.sh`・`ci/upstream.env`）で client を作り直し、答えの前の名（`turns`・`maxContext`）を読む道を外した（新しい名 `apiRequestCount`・`peakTotalInputTokens` だけを読む）。**castlist 2.5.0 から要る**（2.4.0 までの castlist の答えには新しい名が無く、この版は 0 で読む）。
- **「席」を「アクター」に替えた**（t-pmaz。Product Manager の言葉: 「callboardの「席」も直してください。」）: 画面の字（使用量の画面の欄の名「席（アクター）」「席」・数の「（3 席）」・相関図の説明・課題の筋の「席を閉じた」・役割の説明など）を「アクター」に、英語の画面の seat(s) を actor(s) にした（hexascope の t-65wy・castlist と同じ呼び名）。docs・試験・コードの注釈も同じ。
  - 訳の鍵・コードの名・CSS の class（`usage.col.seats`・`Seat`・`h-seat` など）と、API の欄の名は替えていない。
  - 字の見張り（`ci/check-wording.sh`）が、公開する字と画面の字（CHANGELOG.md の前の節を除く）の「席」を落とすようにした。

## 4.1.0


castlist の使用量の欄の名替え（t-m4kv。castlist 2.5.0 で足した新しい名）に合わせる版。画面の字は替えない。呼ぶ先の要る版と、動かし方（設定）は 4.0.2 と同じ（image を `ghcr.io/uraitakahito/callboard:v4.1.0` にして起こし直す）。

- **呼ぶ先の castlist**: castlist 2.5.0 の定義（`ci/gen.sh` の `CASTLIST_TAG`・`ci/upstream.env`）で client を作り直した（2.2.1 から。間の 2.3.0〜2.5.0 は足すだけの変わり）。答えの新しい名（`apiRequestCount`・`peakTotalInputTokens`・段の `apiRequestCount`）を読み、無い答え（2.5.0 より前の castlist）は前の名（`turns`・`maxContext`）で読む（前の名の道は、castlist 3.0.0 で前の名を外す時に外す）。要る castlist の版は今までどおり。
- **コードの名と訳の鍵**: `turns`・`max_context` を `api_request_count`・`peak_total_input_tokens` に、`helper_turns` などを `helper_requests` などに、訳の鍵 `common.turns`・`usage.models.turns`（`{{turns}}`）・`usage.total.turnsNote`・`…Turns`・`…PerTurn` を `common.apiRequestCount`・`usage.models.apiRequestCount`（`{{apiRequestCount}}`）・`usage.total.requestsNote`・`…Requests`・`…PerRequest` に替えた（4.0.2 の節の「替えていない」の続き）。訳の字と URL は替えていない。

## 4.0.2

画面の subagent の名を、Claude Code の名に揃える版（t-6j58）。呼ぶ先（castlist・artifact-shelf・pagetray・four-keys）の要る版と、動かし方（設定）は 4.0.1 と同じ（image を `ghcr.io/uraitakahito/callboard:v4.0.2` にして起こし直す）。

- **「手伝い」「手伝いの種類」を「subagent」「agent type」に、「本体」を「main」に替えた**（t-6j58。Product Manager の言葉: 「手伝いの種類を英語も日本語もagent typeに変更する計画を立ててください。」）: Claude Code の subagent の種類を、Claude Code の名（hooks の `agent_type`・写しの `agentType`）のまま、日本語の画面でも訳さずに agent type と書く。使用量の画面とプロフィールと一覧の「本体と手伝い」は「main と subagent」、行列の行の見出し「役割・手伝い」は「役割・agent type」、行の名「手伝い: Explore」は「subagent: Explore」にした。英語の画面の helper(s) も subagent(s)、"Role / helper" は "Role / agent type" にした。
  - 訳の鍵・コードの名・API の欄の名（`helper`・`helperTurns`・`agent` など）は替えていない。
  - 字の見張り（`ci/check-wording.sh`）が、公開する字と画面の字（CHANGELOG.md の前の節を除く）の「手伝い」「手伝いの種類」と、使わないと決めた字「agent の種類」を落とすようにした。
- **「API リクエスト」の説明の主語を「Claude Code」にした**（t-6j58。Product Manager の言葉: 「callboardの説明の２箇所も直してください」）: 使用量の画面の数の下の説明と docs の「席が AI（model）にリクエストを送り…」を、castlist の用語集に揃えて「Claude Code が AI（model）にリクエストを送り…」にした（英語の画面も "Claude Code sent …"）。

## 4.0.1

画面の量の名を、castlist の用語集の名に揃える版（t-by27）。呼ぶ先（castlist・artifact-shelf・pagetray・four-keys）の要る版と、動かし方（設定）は 4.0.0 と同じ（image を `ghcr.io/uraitakahito/callboard:v4.0.1` にして起こし直す）。

- **「文脈の長さ」を「total input tokens」に替えた**（t-by27。t-mhus の計画の字の決まり。Product Manager の言葉: 「「total input tokens」に修正する計画を立ててください。ただし、日本語でも「total input tokens」を使う計画としてください。」）: 1 つの API リクエストで送ったトークンの数（入力 ＋ cache 読み ＋ cache 書き）を、Anthropic の呼び名のまま、日本語の画面でも訳さずに書く（業界の context length は model の上限を指すので取り違えるため）。一覧の列「いちばん長い文脈」は「最大の total input tokens」（英語は Max total input tokens）、使用量の画面の「文脈の長さの中央」は「total input tokens の中央」、表「役割ごとの文脈の長さ（本体の回）」は「役割ごとの total input tokens（本体）」、プロフィールの線は「total input tokens の段々の線」にした。要約の印の「前と後の文脈の長さ」は、Claude Code が付けた別の数なので「要約の前と後のトークン」にした。
- **「回」を「API リクエスト」に替えた**（t-by27。castlist の用語集の名）: 使用量の画面とプロフィールの数の名「回」を「API リクエスト」に、表の見出しでは略して「リクエスト」（「リクエスト（本体）」「1 リクエストあたり」「200k 以上のリクエスト」）にした。英語の画面の "Responses" も "API requests"・"Requests" にした。
  - API の欄の名・コードの名・URL の鍵・訳の鍵（`maxContext`・`turns`・`list.col.context` など）は替えていない（castlist の API の名替えの課題で替える）。ふつうの言葉の「文脈」は残した。
  - 字の見張り（`ci/check-wording.sh`）が、公開する字と画面の字（CHANGELOG.md の前の節を除く）の「文脈の長さ」「いちばん長い文脈」と、使わないと決めた字「入力トークンの合計」「入力の合計」を落とすようにした（t-mhus の計画の 1 章）。

## 4.0.0

タイムラインの画面を消し、相関図の筋の上に席ごとの帯を足す版（AI-47）。画面と道（`/graph/timeline`）を外したので、版の頭を上げる（前の道は相関図へ 308 で送る）。呼ぶ先（castlist・artifact-shelf・pagetray・four-keys）の要る版と、動かし方（設定）は 3.2.1 と同じ（image を `ghcr.io/uraitakahito/callboard:v4.0.0` にして起こし直す）。

- **相関図の筋の上に、席ごとの帯を足した**（AI-47。Product Manager の言葉: 「タイムラインを消します。また、席ごとの帯も足します。」）: 筋の席ごとに、稼働した間を細い管で描く（停止の後にまた登場すれば切れる。色は最新の model、動いている帯は緑、推しの幕引きで終わった帯は薄い）。課題の筋は細い案内の線にした。同じ筋の席は、役割の位置から少しずつ外へずらし、4 段を超えたら内へ折り返して畳む。帯に重ねると、名前と、帯の初めと終わりの時刻（日本時間・秒まで）を出し、押すとプロフィールへ。
  - 材料の道 `/api/network/lanes` は、線を引く castlist の操作を `GetGraph` から `GetTimeline` に替え（同じ点と線に、点の出来事が付く）、筋の席に `spans`（`start`・`end`・`open`・`inferred`）を足した。線と出来事を引く窓の始めは、期間の始めの 7 日前より前にしない（GetTimeline の点に無い筋の席は、最初の登場から最後の退場までの 1 本の帯）。帯の決め方（出来事の振り分けと帯の作り方）は、タイムラインの物を書き直さずに `crates/server/src/ui/presence.rs` に移した。
  - 呼ぶ先の要る版と、動かし方は変わらない（`GetTimeline` は castlist 1.1.0 から在る）。
- **タイムラインの画面を消した**（AI-47。Product Manager の言葉: 「タイムラインを消します。」）: `GET /graph/timeline` の画面と、頭の帯・入口・アクターの一覧・相関図の見出しの link を外した（版の頭を上げる訳: 画面と道を外した）。席ごとの稼働した間は相関図の帯（上）に移した。model の替わり目と出来事の印と秒までの時刻は、プロフィールの表で読む。
  - 前の道 `/graph/timeline`（引数つきも）は、相関図 `/graph/network` へ 308 で送る（`label`・`from`・`to` はそのまま渡し、ほかの引数は落とす）。期間の意味は「登録した期間」から「稼働した期間」に替わる（同じ期間でも、出る席の組は少し違う）。この道の名は、別の物に使い直さない。
  - 相関図を描けない browser（JavaScript を切った・WebGL が無い）に勧める先を、タイムラインから、同じラベルと同じ稼働した期間で絞ったアクターの一覧にした。
  - 中: `ui/timeline.rs`・`ui/timeline_layout.rs`・`templates/timeline.html`・CSS のタイムラインの決まり・訳の鍵（`timeline.*`・`nav.timeline`・`common.toTimeline`・`filters.registeredFrom`・`filters.registeredTo`）・castlist の client の `timeline` を外した。時刻の目盛りを選ぶ `ticks` は、プロフィールの使用量の図が使うので `ui/ticks.rs` に試験ごと移した。

## 3.2.1

Four Keys の頁の直し（t-9gxu）と、トレイの画面の狭い幅の直し（AI-67）の版。呼ぶ先（castlist・artifact-shelf・pagetray・four-keys）の要る版と、動かし方（設定）は 3.2.0 と同じ（image を `ghcr.io/uraitakahito/callboard:v3.2.1` にして起こし直す）。

- **狭い幅でも、メッセージの一覧とページの一覧の操作の帯を画面の頭に留める**（AI-67 の #72）: 幅が 900px 以下の時は、帯が画面と一緒に上へ流れ、下へ送っている間に出た新着の印（「● 新着 n 件（上へ）」）が見えなかった（見るために上へ送ると、一覧の頭が見えた所で印が消えるので、押せなかった）。帯を画面の頭に留め、帯の下に隠れた行は「見ていない」と数え、印を押すと一覧の頭の行を帯の下に出す。新着で帯が伸びても（印や待ちの数の釦が出て段が増える）、見ていた行は帯の下の端から同じ所に置く。課題の一覧と課題の筋の帯も、同じく留まる。

- **Four Keys の頁の試験が、月曜 0 時（UTC）の直前に落ちうるのを根から直した**（t-9gxu）: 窓を決める「今」を試験が `Config::now` で固め、偽の four-keys と castlist の使用量は問いの from・to から答えを作る（時計を読まない）。月曜 0 時の直前と直後で試す。
- **初めの週のリードタイムが少なめに出るのを直した**（t-9gxu）: `ListChanges` の from だけを窓の 4 週前に広げ、窓の前に merge して初めの週にデプロイした変更も、その週の中央に入れる。リードタイム・復元の字を、1 時間未満は「29 分」（0 分は「1 分未満」）・48 時間未満は「1.5 時間」・その先は「3.6 日」にした（英語は min・h・d）。
- 入口の説明の文に four-keys を足した。呼ぶ先の要る版と、動かし方は 3.2.0 と同じ。

## 3.2.0

開発の 4 つの数（four-keys）を出す版（t-9gxu）と、相関図の「動いている課題へ」の直し（AI-47）。呼ぶ先の castlist・artifact-shelf・pagetray の要る版は 3.1.0 と同じ。four-keys は 0.1.1 から（任意）。動かし方: image を `ghcr.io/uraitakahito/callboard:v3.2.0` にして起こし直す。four-keys の数を出す所では `-e CALLBOARD_FOUR_KEYS_URL=http://four-keys.box:8080` を足す（書かなくても起き、入口の four-keys の節に「設定がありません」と出る）。

- **入口に four-keys の節を足した**（t-9gxu の C1）: four-keys（開発の 4 つの数を数える server）が生きているかと版。聞く先 `CALLBOARD_FOUR_KEYS_URL` は**任意**（書かなくても起きる。書かなければ節に「設定がありません」）。起きた行の終わりに `four-keys=<聞く先か ->` を足した。four-keys の定義（v0.1.1）から呼ぶ側の crate（`crates/four-keys-client/`）を作った。
- **Four Keys の頁（`/four-keys/`）を足した**（t-9gxu の C2）: 頭の帯の「使用量」と「ページ」の間に「Four Keys」。入口の four-keys の節からも link する。今の週を含む直近 4 週（UTC の月曜 0 時から）の、週ごとのデプロイの棒（記したデプロイの上に推し量りのデプロイを黄で積み、「（推 n）」と字でも書く）と、週の表（デプロイ・変更障害率・リードタイムの中央・額）・repo ごとの表（デプロイ・リードタイム・変更障害率・復元と、それぞれの段）・今の状態（開いた障害・記し忘れの候補・取り込みの時刻）・hexascope への link。数は four-keys の API（GetMetrics を既定と `recordedOnly=true` の 2 度・ListChanges・ListIncidents・ListGaps・ListRepos と repo ごとの GetSyncState）を、週の額は castlist の使用量を、開くたびに並べて読む（どれにも同じ窓の from・to を渡す）。`?recorded=true` で記した物だけ。上流が落ちても頁は 200 で、落ちた所にだけ訳を書く。`CALLBOARD_FOUR_KEYS_URL` が無ければ「設定がありません」と設定の名を書く。CSS に推し量りの色の変数（`--inferred`・`--inferred-bg`。明るい画面と暗い画面）を足した。要る four-keys は 0.1.1 から（`/api/metrics`・`/api/changes`・`/api/gaps`・`/api/repos/{owner}/{name}/sync-state`）。
- browser の試験（e2e）と image の試験（smoke）に、出した版の four-keys-server（0.1.1。`ci/upstream.env` の `FOUR_KEYS_IMAGE`・`FOUR_KEYS_VERSION`、`ci/four-keys-binary.sh`）を足した。smoke は、入口の「つながっています」が 4 つ・four-keys の版・`/four-keys/` が CSP どおりに出ることを見る。
- **相関図の釦「動いている課題へ」の寄る先を、筋の上の動いている席だけにした**（AI-47。Product Manager の言葉: 「直して」）: 前は軸の TPM 担当も寄る先に入り、真ん中へ引かれて課題の筋が画面の外に出やすかった。今は筋の上の動いている席の真ん中へ、筋の外側の手前から、どの席も視野に収まる遠さで寄る。呼ぶ先の要る版と、動かし方は変わらない。

## 3.1.0

相関図を「期間の筋」の時のトンネル（3D）にする版（AI-47）。呼ぶ先（castlist・artifact-shelf・pagetray）の要る版と、動かし方（設定）は 3.0.1 と同じ（image を `ghcr.io/uraitakahito/callboard:v3.1.0` にして起こし直す）。相関図は WebGL で描くので、WebGL の使える browser で開く（使えない browser には、タイムラインを勧める文を出す）。image の `/licenses` は file 7 つ（cytoscape の許しの文を外し、束ねた network3d の許しの文を 3.0.0 で足した）。

- **相関図を「期間の筋」の時のトンネル（3D）にした**（AI-47 の PR 3。Product Manager の選び: 3d-force-graph の 3D・時のトンネル・課題の筋（横から）・期間の筋）: 奥行きが時刻（手前が今、奥ほど古い）で、期間（既定は直近 24 時間）に稼働した課題ごとの筋を周りに並べ、人と課題をまたぐ席（TPM 担当・Auditor・DevOps Engineer 担当）を真ん中の軸に置く。動いている席と筋は緑に光り、起動した線に粒子が流れる。カメラの釦（横から・正面から・動いている課題へ）。課題の名を押すと課題の筋の画面へ。描くのは PR 1 で取り込んだ network3d、材料は PR 2 の `/api/network/lanes`。
  - 期間の欄は「稼働した期間」になり、すぐ選ぶ期間の頭に「直近 24 時間」を足した。
  - WebGL の無い browser には、同じ期間を登録した期間で絞ったタイムラインを勧める文を出す。
  - cytoscape（`/static/vendor/cytoscape-3.35.0.min.js`・`/licenses/cytoscape-LICENSE`）と、中継の道 `GET /api/castlist/graph` を外した（image の `/licenses` は file 7 つ）。

## 3.0.1

トークンの数を、日本語の画面でも「121k」の形で出す版（t-rhtq）。呼ぶ先（castlist・artifact-shelf・pagetray）の要る版と、動かし方（設定）は 3.0.0 と同じ（image を `ghcr.io/uraitakahito/callboard:v3.0.1` にして起こし直す）。

- **トークンの数を、日本語の画面でも「k」の形で出す**（t-rhtq。Product Manager の言葉: 「万」は要らない。121k の形でよい）: アクターの一覧の「いちばん長い文脈」・プロフィールの使用量（いちばん長い文脈・圧縮の印の前と後の文脈の長さ・線の図の縦の目盛りとマウスを重ねた時の字）・使用量の画面（いちばん長い文脈・中央と上から 1 割の段の下の端・段の幅の注）の数を、「12.1 万」「22.5 万〜」から「121k」「225k〜」にした（英語の画面と同じ形。千に四捨五入し、3 桁ごとに `,`）。決まった字の「20 万」（図の点線の字・「20 万以上の回」の列と注）も「200k」にした。訳の値 `common.tokens` の `man`（万の数）を外し、`k` だけにした。呼ぶ先（castlist・artifact-shelf・pagetray）の要る版と、動かし方は変わらない。

## 3.0.0

画面と設定で、ページの置き場を artifact-shelf の名で呼ぶ版（AI-63）。設定の名と道を替えたので、版の頭を上げる。呼ぶ先（castlist・artifact-shelf・pagetray）の要る版は 2.1.0 と同じ。動かし方は、`CALLBOARD_PAGETRAY_LINK_URL` を書いていなければ同じ（image を `ghcr.io/uraitakahito/callboard:v3.0.0` にして起こし直す。書いていれば `CALLBOARD_ARTIFACT_SHELF_LINK_URL` に書き替える）。開いている画面は、起こし直した後に読み直す（新着の知らせの道が替わった）。AI-47 の相関図の 3D の library の取り込み（画面はまだ替えない）も、この版に載る。

- **画面と設定で、ページの置き場を artifact-shelf の名で呼ぶ**（AI-63）:
  - 画面: ページの画面の題を「ページの置き場（artifact-shelf）」／ "Page store (artifact-shelf)"、メッセージの画面の題を「メッセージの記録（pagetray）」／ "Message log (pagetray)" にした（tab の題も）。入口の説明を「アクターの台帳（castlist）、ページの置き場（artifact-shelf）、メッセージの記録（pagetray）の画面の入口です。」に、ページの画面の下の注を「artifact-shelf が受け取った時刻」にした。
  - **設定の名を替えた**: `CALLBOARD_PAGETRAY_LINK_URL` → `CALLBOARD_ARTIFACT_SHELF_LINK_URL`（browser がページの本文と file を開く URL の頭。既定は同じ `http://127.0.0.1:8801`）。**前の名が書いてあれば起きない**（前の改名（0.2.0 の `CALLBOARD_CASTLIST_LINK_URL`・1.10.0 の `CALLBOARD_USAGESCOPE_LINK_URL`）と違い、黙って読まずにはおかない。この名は既定と違う値を書いた時だけ要るので、黙って既定に戻ると、書いた値が効いていないことに気づけないため）。roster の setup はこの名を渡していないので、動かし方は変わらない。
  - **道を替えた**: file を上げる道 `POST /api/pagetray/projects/{project}/keys/{key}/files` → `POST /api/artifact-shelf/projects/{project}/keys/{key}/files`。新着の知らせの道 `GET /api/pagetray/events` → `GET /api/events`（pagetray と artifact-shelf の両方の知らせを流し、ページの画面も聞くので、持ち主を言わない名にした）。前の道は 404。開いている画面は、起こし直した後に読み直すまで新着が来ない。
  - 呼ぶ先（castlist・artifact-shelf・pagetray）の要る版は変わらない。

- **相関図の 3D の library を取り込んだ**（AI-47 の PR 1。画面はまだ替えない）: three.js 0.187.0・3d-force-graph 1.80.3・three-spritetext 1.10.0 と three の UnrealBloomPass を、`vendor/network3d/` で esbuild を使って 1 つの file に束ね、`/static/vendor/network3d.min.js` と、library が差し込む `<style>` を抜き出した `/static/vendor/network3d.css` で配る。束ねに入った 36 の package の許しの文を `/licenses/network3d-LICENSES.txt` で返し（どの画面の足にも link）、image の `/licenses` にも置く（file が 8 つになる）。CI の job `test` が、lock から束ね直した物と commit した物が同じかを `ci/check-bundle.sh` で見る。
- **相関図の「期間の筋」の材料の道 `GET /api/network/lanes` を足した**（AI-47 の PR 2。画面はまだ替えない）: 期間（既定は直近 24 時間）に稼働した席を castlist の `ListActors` から引き、ラベル（`tpm.subject`・`tpm.key`・`tpm.role`）で課題ごとの筋と真ん中の軸（人・TPM 担当・Auditor・DevOps Engineer 担当）に分け、`GetGraph` の線（筋の席の最も古い登録から）と目盛りを付けて JSON で返す（人の席は、稼働の窓に入らないことがあるので、GetGraph が線の端として返す点から足す）。呼ぶ先の要る版は替わらない。

## 2.1.0

使用量の画面から、「文脈の長さの段ごとの額」と「日ごとの額（日本時間）」の 2 つの図を外す版（t-kd82）。呼ぶ先（castlist・artifact-shelf・pagetray）の要る版と、動かし方（設定）は 2.0.0 と同じ（image を `ghcr.io/uraitakahito/callboard:v2.1.0` にして起こし直す）。

- **使用量の画面の 2 つの図を外した**（t-kd82。Product Manager の言葉: 「文脈の長さの段ごとの額」と「日ごとの額（日本時間）」は不要）:
  - 図「文脈の長さの段ごとの額（本体の回）」（節の id `by-context`）と、図「日ごとの額・時ごとの額・10 分ごとの額（日本時間）」（節の id `by-day`。棒の下の区切りごと × 役割の升と、畳んだ 2 つの字の表を含む）を消した。表（全体・model と役割ごと・役割ごと・役割ごとの文脈の長さ・課題ごと）は今までどおり。
  - 図の棒の区切りを選ぶ「幅」の欄（引数 `step`）も外した。`step` を付けた URL は、ほかの知らない引数と同じく 400 の画面になる。10 分の幅の時だけの期間の揃え方（10 分の境）と、期間の端をまたぐ記録の注も無くなり、期間はいつも時の境に揃える。
  - 図だけに使っていた計算（区切りに額を配る `spread`・升の `by_slot_role` と `slot_heat`・段ごとの額 `by_bucket`・棒の座標）と、訳の字（`usage.byContext`・`usage.bySlot`・`usage.byRole`・`usage.step` など）と、CSS の規則（棒・升・本体と手伝いの色の見本。`--chart-helper`）を消した。castlist の `ListUsage` の答えの欄は替えない（段 `buckets` は、役割ごとの文脈の長さの表が使う。答えの形は castlist の物）。
  - プロフィールの節「使用量」の文脈の長さの線の図は、そのまま。
  - 呼ぶ先（castlist・artifact-shelf・pagetray）の要る版と、動かし方は 2.0.0 と同じ。

## 2.0.0

ページと file は artifact-shelf に、メッセージの記録は pagetray に、いつも分けて聞く版（AI-59 の段 7）。**`CALLBOARD_ARTIFACT_SHELF_URL` を必ず書く**（1.12.0 の「書かなければ pagetray に聞く」を外したので、設定の形が変わる。版を 2 に上げた）。

- **呼ぶ先の要る版**: artifact-shelf 1.0.0 から・pagetray 3.0.0 から（メッセージの記録の操作の形は 2.x と同じなので、`CALLBOARD_PAGETRAY_URL` が pagetray 2.x を指していても、メッセージの画面は動く）。castlist は 1.12.0 と同じ。
- **設定**: `CALLBOARD_ARTIFACT_SHELF_URL` は要る（無い・空なら起きない）。`CALLBOARD_PAGETRAY_URL` と同じ値（後ろの `/` の有る無しと、字の大小を問わない）も起きない（同じ server を 2 つに書くと、新着の知らせが 2 度流れるため）。1.12.0 で `CALLBOARD_ARTIFACT_SHELF_URL` を書いて動かしていた所は、設定を替えずに image を `ghcr.io/uraitakahito/callboard:v2.0.0` にして起こし直す。本文と file を開く link の頭は、名を替えずに `CALLBOARD_PAGETRAY_LINK_URL`（指すのは artifact-shelf の口 8801）。
- **client を 2 つの定義から作る**: artifact-shelf v1.0.0 の定義（`ai.artifactshelf`）から `crates/artifact-shelf-client/` を足し、`crates/pagetray-client/` を pagetray v3.0.0 の定義（メッセージの記録だけ）から作り直した。server の呼ぶ所も `src/upstream/artifact_shelf.rs`（ページと file）と `src/upstream/pagetray.rs`（メッセージの記録）に分け、新着の知らせの中継は `src/upstream/events.rs` にした。
- **新着の知らせの中継**（`GET /api/pagetray/events`）: いつも artifact-shelf と pagetray の両方につなぎ、知らせ 1 つずつ混ぜる（1 つの呼ぶ先の時に塊をそのまま流す道は外した）。空の行が来ないまま 1 MiB を超えた流れは、誤りで閉じる（browser がつなぎ直す。空の行を送らない呼ぶ先で、溜める所が上限なく育たないように）。
- **入口の画面**: いつも castlist・artifact-shelf（ページの一覧）・pagetray（メッセージ）の 3 つの節。
- **起きた時の行**: 聞く先の後ろに ` artifact-shelf=<聞く先>` を足した（`container logs` の頭で、分けた先を見分けられるように）。
- 試験と CI: 偽の server と e2e（Playwright）と image の確かめ（`ci/smoke-image.sh`）は、出した版の artifact-shelf 1.0.0 と pagetray 3.0.0 を別々に起こす（`ci/upstream.env`・`ci/artifact-shelf-binary.sh`）。
- **使用量の画面の手伝いの説明**（t-p9s6）: 手伝いの種類 `figure-fixer`（roster の文書の図を描く skill `figure-fix` が使う。Haiku）の名の説明を足した。`general-purpose` の説明から「図を直す skill（figure-fix）もこれで動く」の 1 文を消した（roster の figure-fix が figure-fixer で動くようになったため）。この項だけでは、呼ぶ先の要る版と動かし方は変わらない（2.0.0 の節の頭のとおり、版としては変わる）。

## 1.12.0

ページと file を、pagetray から分けた artifact-shelf に聞けるようにする版（AI-59）。設定を書かなければ、画面の振る舞い・呼ぶ先（castlist・pagetray）の要る版・動かし方は 1.11.0 と同じ（image を `ghcr.io/uraitakahito/callboard:v1.12.0` にして起こし直す）。

- **設定を 1 つ足した**: `CALLBOARD_ARTIFACT_SHELF_URL`（artifact-shelf に聞く先。形は `CALLBOARD_PAGETRAY_URL` と同じ `http://<host>:<port>`）。書けば、ページと file の問い（ページの一覧・Key の file の枠・file を上げる form。ListPages・GetPageFacets・ListReviews・ListFiles・GetFileRules・CreateFile）を artifact-shelf に聞き、メッセージの記録（メッセージの一覧・課題の一覧・課題の筋）は pagetray に聞く。**書かない・空・`CALLBOARD_PAGETRAY_URL` と同じ値なら、今までどおりみな pagetray に聞く**（入れ替えで env を足さなくてよい）。本文と file を browser が開く link の頭は、分けても `CALLBOARD_PAGETRAY_LINK_URL`（既定 `http://127.0.0.1:8801`）のまま。
- **新着の知らせの中継**（`GET /api/pagetray/events`。道は替えない）: 分けた時は、pagetray（`message-record`）と artifact-shelf（ページ・`file`・`reply`・`review`）の両方の `GET /api/events` につなぎ、知らせ 1 つ（空の行まで）ずつに切って、届いた順に混ぜて流す。どちらかにつなげなければ、つなげなかった方の名を書いた 503（1 つの時と同じ扱い。画面の script が少し待ってつなぎ直す）。どちらかが流れを閉じれば、中継も閉じる。分けなければ、pagetray に 1 度だけつなぎ、届いた塊をそのまま流す（1.11.0 と同じ）。
- **入口の画面**: 分けた時は、artifact-shelf（ページの一覧）と pagetray（メッセージ）を別の節にし、それぞれが生きているかと版を出す。ページの一覧と上げる道が artifact-shelf に聞けない時の誤りは「artifact-shelf に聞けません」と書く。

## 1.11.0

使用量の画面の「回」を分かりやすくし、1 回あたりの額を足す版（t-jyst。Product Manager の答え: A3 ＋ 1 回あたりのコスト・B2・W3）。呼ぶ先（castlist・pagetray）の要る版と、動かし方は 1.10.0 と同じ（image を `ghcr.io/uraitakahito/callboard:v1.11.0` にして起こし直す）。

- **使用量の画面の「回」と 1 回あたりの額**（t-jyst。Product Manager の答え: A3 ＋ 1 回あたりのコスト・B2・W3）:
  - 「全体」に「1 回あたりの額（本体と手伝い）」の行と、「回」が何の数か（AI（model）が返事を 1 つ返した数）の説明 1 行を足した。
  - 「役割ごと」を 2 つの表に分けた: 「役割ごと」（席・回（本体）・額（本体）・比・1 回あたり（本体）・手伝いの額）と、「役割ごとの文脈の長さ（本体の回）」（節の id `role-contexts`。中央・上から 1 割・いちばん長い文脈・20 万以上の回とその割合・20 万以上の回の額とその割合）。前は「20 万以上の回」「20 万以上の回の額」の列が、名に反して割合だけを出していた。
  - 「課題ごと」に「1 回あたり（本体と手伝い）」の列を足した。
  - 英語の画面の「Turns」「turn」を「Responses」「response」にした（使用量の画面とアクターの頁。Claude Code の turn と読み違えないため）。日本語の「回」は替えない。
  - 呼ぶ先（castlist・pagetray）の要る版と、動かし方は変わらない。
- 試験と CI だけの直し（画面・呼ぶ先の要る版・動かし方は変わらない）: 画面の字の値（`data-i18n-options`）の JSON の鍵を、`serde_json` の feature に依らず名の順に並べる。手元で `cargo test --locked --workspace` を流すと、client の crate の依存が入れる `preserve_order` で鍵の並びが替わり、試験が 10 本落ちていた（本番の image は `-p callboard` で組むので、出す字は前から名の順で替わらない）。CI の生成した crate の試験は `--workspace` で流し、feature を合わせた組み方でも server の試験を流す（AI-57）。

## 1.10.0

頭の帯の「ほかの画面」の link の名を、usagescope から hexascope に替える版（t-m4pw。usagescope が名を hexascope に替えたため）。呼ぶ先（castlist・pagetray）の要る版は 1.9.0 と同じ。

- **link の名**: 頭の帯の `usagescope ↗` を `hexascope ↗` にした（読み上げの名は「hexascope（新しいタブで開く）」・英語は「hexascope (opens in a new tab)」）。link の先（既定 `http://127.0.0.1:8804/`）は替わらない。
- **設定の名を替えた**: `CALLBOARD_USAGESCOPE_LINK_URL` → `CALLBOARD_HEXASCOPE_LINK_URL`（既定は同じ `http://127.0.0.1:8804`）。前の名は読まない。既定のままなら、動かし方は変わらない（image を `ghcr.io/uraitakahito/callboard:v1.10.0` にして起こし直す）。
- 試験と CI だけの直し（画面・呼ぶ先の要る版・動かし方は変わらない）: CI の相手を pagetray 2.1.1 にし、pagetray 2.1.0 のための e2e の回避策 `e2e/listen-port.sh` を外した（pagetray は 2.1.1 から、取った port を起きた行に出す。t-thc6）。

## 1.9.0

image と画面に、配る時に添える許しの文を置く版（t-p9jg）。画面の振る舞い・呼ぶ先（castlist・pagetray）の要る版・設定（環境変数）は 1.8.0 と同じ。

- **image に `/licenses` を足す**: binary に入る第三者の crate の一覧と許しの文（`callboard-server.third-party.txt`。image の build の段で cargo-about が `Cargo.lock` から作る）・Rust の std とその依存（`rust-std-COPYRIGHT.html`）・static に入る musl libc（`musl-COPYRIGHT`）・LICENSE の file も authors も持たない crate の著作権の行（`third-party-holders.txt`）・取り込んだ script の `cytoscape-LICENSE`・`i18next-LICENSE`・callboard 自身の MIT（`callboard-LICENSE`）。前は、crate と取り込んだ script が求める許しの文を、image に添えていなかった。image の layer は 1 枚から 2 枚になる。
- **新しい道 `GET /licenses/cytoscape-LICENSE`・`GET /licenses/i18next-LICENSE`**（`text/plain`）: browser に配る取り込んだ script の許しの文（i18next の min.js は頭に許しの文を持たず、browser には許しの文の無いまま届いていた）。どの画面の足にも、この 2 つへの link を置いた（字の鍵 `common.licenses`）。

## 1.8.0

頭の帯から、callboard の外の画面（usagescope・authzdesk）へ移れるようにした版（t-f97g。Product Manager の答え「「案 A: 頭の帯に 2 つの link だけ」で実装計画を立ててください。」「この計画で進めて」）。席の使った額を見る usagescope と、権限の付け外しの authzdesk へは、URL を覚えて打つしかなかった。

- **ほかの画面**（#45）: どの画面の頭の帯にも、今の画面の link の右に、区切りの線を置いて `usagescope ↗`・`authzdesk ↗` を出す。押すと新しい tab で開く（`target="_blank" rel="noopener"`）。名は画面の名のままで訳さない（読み上げの名は「usagescope（新しいタブで開く）」の形で、英語にも替わる）。どちらも入口（`<頭>/`）を指す。callboard は 2 つの画面に聞かないので、止まっていても印は付けない（押すと browser の「つながらない」）。authzdesk でサインインしていなければ、authzdesk の入口でサインインして入口に戻る。
- **狭い画面の帯**（#45）: 帯を、callboard・今の画面・ほかの画面・言語の行ごとに折る（今までは nav の中だけで折った）。link は語の中で折らない。
- **設定を 2 つ足した**（#45）: `CALLBOARD_USAGESCOPE_LINK_URL`（既定 `http://127.0.0.1:8804`）・`CALLBOARD_AUTHZDESK_LINK_URL`（既定 `http://127.0.0.1:8805`。authzdesk の `AUTHZDESK_PUBLIC_URL` と同じ字にする）。形は `CALLBOARD_PAGETRAY_LINK_URL` と同じ `http://<host>:<port>`。**既定があるので、今の動かし方のままでよい**（入れ替えで env を足さない）。
- 止める合図（SIGTERM・SIGINT）の受け口を、待ち受ける前に作る（#44。起きた行を見てすぐ合図を送る物の合図も、受けてから閉じる）。
- 生成した呼ぶ側の crate の、使わない TLS の features（`rustls`・`default-https-client`）を外し、古い rustls 0.21 を `Cargo.lock` から外した（#40）。
- 試験と CI だけの直し（画面と動かし方は変わらない）: CI の相手を castlist 2.2.1・pagetray 2.1.0 にした（#38・#44）・試験の「つながらない先」を `127.0.0.1:1` に（#39）・e2e の server の口を server 自身に取らせる（#42）・字の見張りが空白を含む path で黙って通るのを直した（#41）・`.claude/roles/config.jsonc` の古い注を消した（#43）。
- **呼ぶ先の要る版は変わらない**: castlist は 1.1.0 から（使用量は 2.1.0 から）、pagetray は 1.3.0 から。呼ぶ先の訳の字を画面の言語で出すには、castlist 2.2.0・pagetray 2.1.0 から。
- image の中身（binary 1 つ）は変わらない。CSP は変わらない。

## 1.7.0

英語の画面に、呼ぶ先（castlist・pagetray）と callboard 自身の日本語の誤りの字が混じるのを、減らす版（AI-48・t-c96q）。画面の言語を、呼ぶ先への頼みの `Accept-Language` で伝えるようにし、相関図の誤りの字を、選んだ言語で出すようにした。**今の castlist（2.1.1 まで）・pagetray（2.0.0 まで）は `Accept-Language` を読まないので、この版だけでは、呼ぶ先が断った訳の字は日本語のまま。**英語になるのは、呼ぶ先を castlist 2.2.0・pagetray 2.1.0 に上げてから。

- **呼ぶ先に頼む言語**（#36）: callboard のサーバーが、画面の言語を画面と同じ順（cookie `callboard-lang` → browser の `Accept-Language` の初めの 1 つ → 日本語。重み `;q=` は見ない）で決め、castlist・pagetray へのどの頼みにも `Accept-Language: ja` か `Accept-Language: en` を付ける（生成の client の頼みと、相関図の中継・file を上げる中継）。新着の知らせの中継（SSE）は、訳の字を運ばないので付けない。browser の header の字は、今までどおり、そのままでは渡さない（渡すのは `ja`・`en` の 2 つの値だけ）。callboard は、今までどおり英語を組まない（呼ぶ先の字を、値 `detail` として運ぶだけ）。
- **呼ぶ先を上げる順**: castlist 2.2.0・pagetray 2.1.0 は、言語を付けない頼みに英語の誤りの文を返す。**callboard をこの版にしてから、呼ぶ先を上げる**（先に呼ぶ先を上げると、日本語の画面に、呼ぶ先の英語の訳が出る）。
- **相関図の誤りの字**（#35）: 相関図の点と線を引けなかった時、callboard の付けた `code`・`values` があれば、選んだ言語の字を組む（ページの一覧の、上げられなかった訳と同じ形）。今までは `message` をじかに出していたので、英語の画面に callboard 自身の 503（「castlist に聞けません（…）」）の日本語が出ていた。`code` の無い本文は、`message`（無ければ `error`、どちらも無ければ状態の字）を出す。日本語の画面の字は変わらない。
- **呼ぶ先の `code` は、今までどおり信じない**（#35）: 中継の誤りの本文に、呼ぶ先の `code` があれば `upstreamCode` に移す。`message` も `error` も無い本文でも移すようにした（呼ぶ先の `code` が、画面の字の鍵として組まれる道を塞ぐ）。
- **知っておくこと**: JavaScript を切った英語の browser と、英語の訳（`/static/locales/en.js`）が届かなかった英語の browser では、呼ぶ先を上げた後、日本語の画面に呼ぶ先の英語の訳が入ることがある（サーバーは、browser が日本語に戻したことを知れない）。
- **呼ぶ先の要る版は変わらない**: castlist は 1.1.0 から（使用量は 2.1.0 から）、pagetray は 1.3.0 から。呼ぶ先の訳の字を画面の言語で出すには、castlist 2.2.0・pagetray 2.1.0 から。
- **設定は変わらない**。image の中身（binary 1 つ）も変わらない。

## 1.6.0

使用量の画面（`/usage/`）で、額を 10 分ごとに見られるようにし、どの時間にどの役割が使ったかを、棒の下の升で見比べられるようにした版（t-ztu7。Product Manager の答え「10分ごとの額も見たいです」「図 4: 案 C（…棒は案 B と同じ。その下に「10 分ごと × 役割」の色の升が付き…）での実装計画を立ててください」「進めてください」「1. どの幅でも出すでお願いします」）。額の図は、いちばん細かくても 1 時間ごとで、1 時間の中のいつ・どの役割で山が起きたかが見えなかった。

- **幅**: 絞りの form に「幅」（`step`）を足した。「自動」（今までの決まり: 期間が 1 日までなら時ごと、長ければ日ごと）・「10 分」（`10m`）・「1 時間」（`1h`）・「1 日」（`1d`）。棒が多すぎる幅（10 分は期間が 1 日を越える時・1 時間は 7 日を越える時）は、断らずに、描ける粗い幅で描いて訳を書く。幅を選ばない時の額は、変わらない（下の、棒の link と、棒の下の升は、幅を選ばない時の図にも付く）。
- **10 分ごとの額**: 行（castlist の使用量の 1 行）の区間が 10 分の区切りに収まれば、額を正確に入れる。10 分の境をまたぐ行は、回がどの 10 分に在ったかが分からないので、重なる時間の比で額を配る（見立て）。見立てを含む棒は薄く描き、字と凡例でそう書く。設定は足していない（行の区間だけで判じる）。
- **正確な 10 分の額が出るのは、送る側が行を 10 分で切ってから**: roster は、PR #302 から（動かしている checkout に入れたのは 2026-11-28T09:59Z）、行を UTC の 10 分の枠で切って送る。その前の記録は 1 時間の枠で、10 分の図では見立てになる（castlist の行は書き替えられない）。
- **棒を押すと絞る**: 額の在る棒を押すと、期間がその区切りに絞られる。日の棒は時ごとに、時の棒は 10 分ごとに、10 分の棒はその 10 分になる。図の下の字の表の行にも、同じ link（キーボードと読み上げは、こちらを使う。図の中の link は、マウスの近道だけ）。
- **10 分の期間と表**: 幅が 10 分の時だけ、期間を 10 分の境に揃える。表（全体・段ごと・行列・役割・課題）には、区間がその期間に収まる行だけを入れ、期間の端をまたぐ行の額は、棒には見立てで入れて、注に書く。
- **棒の下の升**: 額の棒の下に、役割（`tpm.role`）ごとの升の行を、棒と同じ横の並びで描く（どの幅でも）。手伝い（subagent）の額は、起こした席の役割に入れる。色は行列と同じ 3 色で、境は、その図でいちばん多い升に対する比（境の額を凡例に書く）。区切りが 24 までは、升に額を書き（升の幅に入る時だけ）、押すとその区切りとその役割に絞る。越えたら色だけにし、畳んだ字の表から絞る。
- 時ごとの図で期間が 1 日より長い時（1 時間の幅の 2〜7 日）は、目盛りを日の初めだけにして、日付を書く。
- 英語の画面では、足した字も英語に替わる（升にマウスを重ねた字は、区切り・役割の名・額だけで、言語に依らない）。script は足していない（CSP は変わらない）。
- **呼ぶ先の要る版は変わらない**: castlist は 1.1.0 から（使用量は 2.1.0 から）、pagetray は 1.3.0 から。castlist の API と DB は変えていない（10 分の枠の行は、castlist 2.1.0 がそのまま受ける）。
- **設定は変わらない**。image の中身（binary 1 つ）も変わらない。
- 測った値（手元。動いている台帳の実の値）: 10 分の幅の 1 日（棒 144 本・升 264 個）で 267 KB・0.06 秒、既定（直近 7 日・日ごと）で 144 KB・0.08 秒（1.5.0 は 123 KB）。

## 1.5.0

メッセージの記録を、一連のまとまりで見る画面を足した版（t-sf5x。Product Manager の答え「「B. 往復の筋」の実装計画を立ててください。」「進めてください」）。メッセージの一覧は 1 通ずつ新しい順に並べるだけで、課題のやり取りが散り、誰の返事を待っているかが読めなかった。

- **課題の筋**（`GET /messages/tasks/{key}`）: 課題 1 つのメッセージを、頼み（`brief`・`dismiss`・`ask-*`）から返事までの往復の棒と、片道の知らせの印にして、時間の上に並べる。頭に、課題の今の様子（「<誰> の返事待ち」・「済み」・「次の依頼待ち」）と、最新の 1 通の全文と、球の持ち手（頼みの受け手: 担当・Staff・PM・TPM）の帯と合計。行を押すと、頼みと返事の全文。依頼書の往復には、時間の軸を絞る link。返事の無い頼みは、破線の薄い棒が今まで伸びる。
- **往復のつなぎ方**: 返事は、記録の `replyTo`（返事の先の id）でつなぐ。メッセージを送る側（roster）が、返事を送る命令で付ける（roster #295・#297・#298）。頼みを閉じるのは、`replyTo` の指す記録・その席への `dismiss`・その席の `end` の 3 つだけ。見出しや本文から往復を推すことはしない。
- **古い記録**: `replyTo` の無い返事は片道で出し、数を注に出す。設定 `CALLBOARD_EXCHANGES_SINCE`（下）より前に送った頼みは、`replyTo` の返事でつながった時だけ往復にする。
- **課題の一覧**（`GET /messages/tasks`）: 新しい 1,000 通を課題ごと（project と、Key の点の前の字）にまとめ、最新の 1 通が新しい課題から並べる。行に、今の様子・返事待ちならいつから・通数・期間・最新の 1 通。「返事待ちだけ n 件」で絞る。古い課題は「続きを出す」（続きの頁では、今の様子と返事待ちを出さない）。
- **メッセージの一覧**（`/messages`）: 行の Key を、その課題の筋への link にし、操作の帯に「課題ごと」を足した。ほかは変わらない。
- **新着**: 課題の一覧と課題の筋は、記録が置かれると「● 新しい記録（読み直す）」を出す（行は差し替えない。課題の筋は、その課題の記録の時だけ）。配る script が 1 つ増えた（`/static/tasks.js`）。CSP は変わらない（棒は SVG の属性で描き、inline の style は無い）。
- 英語の画面では、足した字も英語に替わる。
- **呼ぶ先の要る版は変わらない**: castlist は 1.1.0 から（使用量は 2.1.0 から）、pagetray は 1.3.0 から（`ListMessages` の `key` と `GetMessageFacets` を使う。pagetray の定義は変えていない）。往復の棒が出るのは、送る側が `replyTo` を付けた記録から。roster は 3 つの変更で付けるようになった: 依頼書・片付け・レビュー・確認への返事は #295、席を起こす時の頼み（最初の依頼書・最初のレビューの頼み）は #297、TPM 担当への問い（`ask-tpm`・`ask-devops`・`ask-lead`）への返事は #298 から。
- **設定が 1 つ増えた**: `CALLBOARD_EXCHANGES_SINCE`（送る側が `replyTo` を付け始めた時刻。RFC 3339）。値は、送る側が、どの返事にも `replyTo` を付けるようになった時刻にする（roster なら、上の 3 つのうち最後の #298 を、動かしている checkout に入れた時刻。それより早い時刻にすると、その間の問いが返事待ちに見える）。無くても動く（どの頼みも数えるので、付け始める前の頼みが返事待ちに見える）。image の中身（binary 1 つ）は変わらない。

## 1.4.0

使用量の画面の役割と手伝いの名に、何をする物かの説明を出した版（t-3jkq。Product Manager の答え「「案 1. title だけ」で修正してください」）。

- **名の説明**: 使用量の画面（`/usage/`）の「model と役割ごと」と「役割ごと」の表の名（役割と「手伝い: 種類」）にマウスを重ねると、何をする役割・手伝いかの説明を出す（`title`）。説明を書いた名には点線の下線を引き、表の下の凡例にも書いた。英語の画面では英語の説明に替わる。
- **説明の字**: 役割 7 つ（tpm・software-engineer・staff-engineer・tech-lead・devops-engineer・sustaining-engineer・auditor）と手伝い 7 つ（general-purpose・Explore・Plan・web-fetch・claude-code-guide・statusline-setup・audit-reader）。書いていない名は「説明はまだありません」（下線は無い）。名の無い行には付けない。キーボードと触る画面では出ない。
- **push の前の確かめ**（t-fcp8）: roster の担当が `roster push` で push する前に流す確かめの一覧（`.claude/roles/config.jsonc`）を足し、release の tag を `roster push --tag` で push する手順を `docs/src/release.md` に書いた。画面と image の中身は変わらない。
- ほかの節と数、URL の引数は変わらない。script は足していない（CSP も同じ）。
- **呼ぶ先の要る版は変わらない**: castlist は 1.1.0 から（使用量は 2.1.0 から）、pagetray は 1.3.0 から。
- 設定・image の中身（binary 1 つ）は変わらない。

## 1.3.0

使用量の画面に、どの model の額が、どの役割と手伝いの種類から出ているかを 1 つの表で見る行列を足した版（t-dues。Product Manager の答え「「B. 行列（お勧め）」で計画を立ててください。」「進めてください」）。

- **model と役割ごと**: 使用量の画面（`/usage/`）の「日ごとの額」と「役割ごと」の間に、節「model と役割ごと」を足した。行は役割（本体の回・`tpm.role`）と手伝いの種類（`agent`。役割では分けない）、列は model（列の額の大きい順）、升は額と回の数（マウスを重ねると 1 回あたりの額）、下の行は model ごとの計・全体の額に対する比・1 回あたり。期間とラベルの絞りに、そのまま従う。
- **地の色**: 升の額の、全体の額に対する比で 3 段（10% 以上・1% 以上・それより下）。1 つの色相で、凡例に色見本を付けた。class で塗るので CSP は変わらない。
- **effort**: 役割の行に、席の最新の effort（「medium（76 席）・low（1 席）」の形）。絞りの候補と同じ `ListActors` の答えから引く（castlist への問いは増えない）。引けない時と、席が 1,000 を越えた時は注を書く。
- ほかの節（全体・図・役割ごと・課題ごと）と、アクターの一覧の額の列・プロフィールの節「使用量」の数は変わらない。URL の引数も変わらない。
- **呼ぶ先の要る版は変わらない**: castlist は 1.1.0 から（使用量は 2.1.0 から。`ListUsage` の `model`・`agent` と `ListActors` の `effort` は前から在る）、pagetray は 1.3.0 から。
- 設定・image の中身（binary 1 つ）は変わらない。

## 1.2.0

使用量の画面の絞り込みで、ラベルを覚えていなくても選べるようにした版（t-nd3w。Product Manager の答え「案Bでお願いします。」）。

- **役割と課題は選ぶ一覧**: 使用量の画面（`/usage/`）の「役割」（`tpm.role`）と「課題」（`tpm.subject`）を、選ぶ一覧にした（「software-engineer（79 席）」の形。席の多い順。「すべて」で外す）。
- **ほかのラベルは候補付きの欄**: 「ほかのラベル」の欄に、候補（「tpm.key:devops（22 席）」の形）を付けた。`tpm.launch`（起こした回の id）は候補にしない。
- **候補の元**: 表示と同じ期間に稼働した席を、castlist の `ListActors`（`activeFrom`・`activeTo`。ラベルの絞りは付けない）で、使用量の行と並べて聞く。絞っても候補は減らない。候補は 1 秒で切り、引けなくても使用量の画面はそのまま出す。
- URL の引数（`label=鍵:値`）と castlist への渡し方は変わらない（前の link はそのまま効く）。script は足していない（CSP も同じ）。アクターの一覧（`/actors/`）の「ラベル」の欄は変わらない。
- **呼ぶ先の要る版は変わらない**: castlist は 1.1.0 から（使用量は 2.1.0 から。`ListActors` の `activeFrom`・`activeTo` は前から在る）、pagetray は 1.3.0 から。
- 設定・image の中身（binary 1 つ）は変わらない。

## 1.1.0

画面を日本語と英語で出す版（AI-34・AI-50）。

- **画面の字を日本語と英語で出す**: 字は `static/locales/ja.json`・`en.json`（i18next の形）の 1 か所に置き、画面・Rust・JavaScript は鍵で引く。サーバーは今までどおり日本語の字を書き、英語の時はブラウザーの i18next（取り込んだ 27.2.9。MIT）が字を差し替える。頭の帯の右の言語の切り替えのほかは、日本語の画面の字と見た目は 1.0.1 と同じ（一覧の引数の誤りの字だけは、1.0.1 の後に t-5dhg が直した字）。
- **言語の選び**: cookie `callboard-lang` → ブラウザーの言語の並びの初めの 1 つ → 日本語。頭の帯の右に「日本語 / English」の切り替え。JavaScript を切った時は日本語（相関図のほかは今までどおり読める）。
- どの画面も `<head>` で、i18next・訳 2 つ（`/static/locales/{ja,en}.js`）・`/static/i18n.js` を読む。CSP は変えない（inline の script は無い）。
- callboard が返す誤りの JSON（守りの層・file を上げる道・中継の道）に、字の鍵の `code` と `values` を足した（`message` は今までのまま）。呼ぶ先の本文に `code` があれば `upstreamCode` に移す。
- **呼ぶ先の要る版は変わらない**: castlist は 1.1.0 から（使用量は 2.1.0 から）、pagetray は 1.3.0 から。castlist・pagetray が返す訳（誤りの詳しい本文など）は、呼ぶ先の言葉（日本語）のまま出る（英語にするのは AI-48）。
- 設定・image の中身（binary 1 つ）は変わらない。`ci/check-vendor.sh` は取り込んだ package ごとの節を見る形にした。`ci/check-wording.sh` は `static/locales/ja.json` も見る。前の画面の字と「費え」は、画面の字を持つ code（`crates/server/src`・`static/*.js`）でも見る（t-5dhg）。

## 1.0.1

使用量の画面の名を替えた版（t-5dhg）。字だけで、動き・設定・image の中身は 1.0.0 と同じ。

- **画面の名「費え」を「使用量」に替えた**（Product Manager の答え）: 頭の帯と入口の link・題・見出し・プロフィールの節「使用量（直近 31 日）」と「使用量の画面へ」・誤りの画面「使用量を表示できません」。
- 図の見出しと読み上げの字: 縦の軸が額だけなので「文脈の長さの段ごとの額（本体の回）」「日ごとの額」「時ごとの額」にした。
- 一覧の注: 「（数は 31 日ずつ読みます）」にした。
- **呼ぶ先の要る版は変わらない**: castlist は 1.1.0 から（使用量は 2.1.0 から）、pagetray は 1.3.0 から。castlist の定義は 2.1.1（データの名を「トークンの使用量」に替えた字だけの版。wire の形は 2.1.0 と同じ）に留め直したが、2.1.0 の castlist でも同じに動く。CI の相手は castlist 2.1.1 にした。
- `ci/check-wording.sh` が「費え」も止める（README・本・template と、画面の字を持つ `crates/server/src`。前の節の記録が残る CHANGELOG.md は見ない）。

## 1.0.0

castlist と pagetray の画面を、みな callboard に移し終えた版（AI-32 の最後の段）。pagetray は 2.0.0 で自分の画面を外した（castlist は 2.0.0 で外していた）。画面は、ここだけにある。

- **呼ぶ先の要る版は変わらない**: castlist は 1.1.0 から（費えの数は 2.1.0 から）、pagetray は 1.3.0 から。pagetray 2.0.0（画面を外した版。API は 1.3.0 と同じ）でも、そのまま動く。CI の相手は pagetray 2.0.0 にした。
- 画面・設定・image の中身は、0.5.0 と同じ。`CALLBOARD_PAGETRAY_LINK_URL` は、browser がページの本文と file を pagetray から開く URL の頭として、引き続き使う。
- 試験: pagetray の画面と中身を比べる browser の試験（新旧の比べ）を外した（比べる相手が無くなった）。比べていた事のうち、続きの頁を辿る事・1 頁 200 行の時の ListReviews が通る事・引数の誤りの画面は、比べない形で残した。相手の pagetray が画面を持たない（前の画面の道が 404）ことを見る試験を足した。
- 外す前の比べの結果（記録）: 動いている置き場で、メッセージの一覧 109 画面（0.3.0）とページの一覧 330 画面（0.4.0）を、pagetray の画面と比べて、違いは 0 だった。

## 0.5.0

費えの画面を足した版（t-j4pp）。席（アクター = Claude Code の session）が使ったトークンの数と額を見せる。castlist から移した画面でなく、callboard で初めて作った画面。

- **呼ぶ先の要る版: 費えの数だけ、castlist 2.1.0 から**（2.1.0 で足した `ListUsage` を使う）。ほかの画面は、castlist 1.1.0 からのまま。古い castlist に向けると、費えの画面は「castlist に聞けません（404 が返りました）」になり、一覧の額の列とプロフィールの節「費え」は「—」と訳になる（一覧とプロフィールそのものは出る）。pagetray は 1.3.0 からのまま。
- 画面: 費え（`/usage/`。頭の帯と入口に link）。期間（既定は直近 7 日。31 日まで）とラベルで絞り、全体・役割ごと（ラベル `tpm.role`）・課題ごと（`tpm.subject`、無ければ `tpm.key`）の表と、2 つの図（文脈の長さの段ごとの費え・日ごとか時ごとの費え。日ごとの額は畳んだ字の表でも）。期間は時の境（UTC）に揃えて castlist に聞き、揃えた期間を出す。本体の回と手伝い（subagent）の回を分け、文脈の長さの数は本体だけで出す。中央と上から 1 割は、2.5 万刻みの段から出す近い値。
- 一覧（`/actors/`）に 2 列: 一覧の期間の、席の額といちばん長い文脈。数は 1 秒だけ待ち、過ぎたら列を空ける（一覧を遅らせない）。
- プロフィール（`/actors/{id}`）に節「費え」: 直近 31 日の額・回の数・いちばん長い文脈と、1 時間ごとの文脈の長さの段々の線に、要約（圧縮）の印。数の問いだけが落ちた時は、節だけを訳にして頁は出す。
- 費えの数は、行が多すぎる（5 万行）・全部の頁を 4 秒の内に読み切れない時、読めた分の数を出して、期間を狭めるように書く。
- 設定は変わらない（4 つ）。CSP は変わらない（図はサーバーで組む SVG で、script を使わない）。

## 0.4.0

pagetray のページの一覧を移した版。castlist と pagetray の画面が、みな callboard で開く（pagetray の画面も、まだ残っている）。

- **呼ぶ先の要る版: pagetray 1.3.0 から**（0.3.0 は 1.2.0 から）。ページの一覧が、1.3.0 で足した操作（`GetPageFacets`・`ListReviews`・`GetFileRules`）を使う。pagetray を先に 1.3.0 に上げてから、callboard を上げる。古い pagetray に向けると、ページの一覧は「pagetray に聞けません（404 が返りました）」になる（ほかの画面は動く）。castlist は 1.1.0 からのまま。
- 画面: ページの一覧（`/pages/`。pagetray の `/` を移した物）。絞り込みの列・待ちの数の釦・探す form・並び・続きの link・返事と判定の印・見た物とレビューの link・送り手・本文の枠・Key の画面の file の枠と上げる枠は、pagetray の画面と同じ（同じ pagetray を相手に比べる試験が通る）。違いは 5 つ:
  - 一覧の道は `/pages/` の 1 つ（pagetray の `/<project>/`・`/<project>/<key>/` の道は無い。`?project=…&key=…` で開く）。
  - 時刻を、callboard が日本時間（UTC+9）で組む。
  - 値の形が違う引数と読めない続きの印は、400 の画面で pagetray の訳を書く（pagetray の画面は、条件が無い物・合う物が無い物として出す）。
  - 送り手の名の link は、callboard のプロフィール（`/actors/<id>`）。
  - 未読の印は、callboard の origin で覚え直す（pagetray の画面で覚えた印は引き継がない）。
- **ページの本文と file の中身は、browser が pagetray から直に読む**（本文の枠の `<iframe>`・file の link と図）。URL の頭は `CALLBOARD_PAGETRAY_LINK_URL`。ページの一覧の答えだけ、CSP に pagetray の link の頭を足す（`frame-src`・`img-src`。`img-src` に、上げる前の図の見本の `blob:`）。ほかの画面の CSP は前のまま。
- **file を上げる道**: `POST /api/pagetray/projects/{project}/keys/{key}/files?name=…`。callboard の初めての書く道。Key の画面の form が送り、callboard が pagetray の `CreateFile` に、役割 `product-manager` で渡す（browser からは名・中身の種類・中身だけを受け、役割・workspace・番号・時刻・送り手は渡さない）。この道だけ、守りを替えた: この callboard の画面の form からの要求（`Origin` が `http://<Host>` と同じで、`Sec-Fetch-Site` が無いか `same-origin`）だけを通し、ほかは `Origin` が無くても 403。本文は 16 MiB まで（ほかの道は 2 MiB のまま）。
- 画面の間の link: 頭の帯と入口の「ページ」・メッセージの一覧の「ページ」が、callboard の `/pages/` を指す。pagetray の画面を指す link は、無くなった。
- メッセージの一覧と、新着の知らせの中継は変わらない（ページの一覧も、同じ中継の道を聞く）。
- 設定は変わらない（4 つ）。`CALLBOARD_PAGETRAY_LINK_URL` は、browser が pagetray のページと file を開く URL の頭として、引き続き使う。

## 0.3.0

pagetray のメッセージの一覧を移した版。pagetray の 2 つの画面のうち 1 つが、callboard で開く。

- **呼ぶ先の要る版: pagetray 1.2.0 から**（0.2.0 までは 1.1.1 から）。メッセージの一覧が、1.2.0 で足した操作（`GetMessageFacets`。絞り込みの候補と件数）を使う。pagetray を先に 1.2.0 に上げてから、callboard を上げる。古い pagetray に向けると、メッセージの一覧は「pagetray に聞けません（404 が返りました）」になる（ほかの画面は動く）。castlist は 1.1.0 からのまま（2.0.0 でも動く）。
- **callboard から pagetray に、container の名で届くこと**が要る（今までは、入口の画面が「届きません」と出すだけだった）。pagetray の container の名は `pagetray.box`（pagetray 1.2.0 の docs から）で、聞く先は `CALLBOARD_PAGETRAY_URL=http://pagetray.box:8080`（[動かす](https://uraitakahito.github.io/callboard/run.html)）。
- 画面: メッセージの一覧（`/messages`。pagetray の `/messages` を移した物）。行・絞り込みの列・「まだ届いていない n 件」・続きの link・長い本文の畳みは、pagetray の画面と同じ（同じ pagetray を相手に、題・数・絞り込みの列・一覧の列を比べる試験が通る）。違いは 3 つ: 時刻を、callboard が日本時間（UTC+9）で組む（pagetray の画面は、script がその機械の時刻に書き替える）。値の形が違う引数と読めない続きの印は、400 の画面で pagetray の訳を書く（pagetray の画面は、条件が無い物として出す）。頭の帯は callboard の物（画面の間の link）。
- 新着の知らせ: pagetray の `GET /api/events`（SSE）を、`GET /api/pagetray/events` でそのまま流す（browser は pagetray に直に聞かない。CSP の `connect-src 'self'`）。メッセージの一覧の script（`/static/messages.js`）が聞き、記録が置かれる・書き足されると、一覧の列と絞り込みの列を、押さずに差し替える。流れには時間切れを付けない。pagetray が閉じれば流れも終わり、browser がつなぎ直す（つなぎ直した時に pagetray が止まっていれば、3 秒ごとに試す）。止める合図（SIGTERM）で、流れを閉じてから終わる。
- 画面の間の link: 頭の帯と入口の「メッセージ」が、callboard の `/messages` を指す。「ページ」（ページの一覧）だけ、まだ pagetray を指す。
- 設定は変わらない（4 つ）。image の中身も同じ（binary 1 つ）。

## 0.2.0

castlist の残りの 2 つの画面（アクターの一覧・タイムライン）を移した版。castlist の 4 つの画面が、みな callboard で開く。

- **呼ぶ先の要る版: castlist 1.1.0 から**（0.1.0 は 1.0.0 から）。一覧とプロフィールが、1.1.0 で足した行の欄（`presence`・`skewed`）を、タイムラインが 1.1.0 で足した操作（`GetTimeline`）を使う。castlist を先に 1.1.0 に上げてから、callboard を上げる。古い castlist に向けると、タイムラインは「castlist に聞けません（404 が返りました）」になり、一覧とプロフィールの時刻ずれの印と、状態の横の出来事の名が出ない。pagetray は 1.1.1 からのまま。
- 画面: アクターの一覧（`/actors/`。castlist の `/` を移した物。絞り込み・期間の欄・次のページ）とタイムライン（`/graph/timeline`。並べる計算ごと移した）。画面の中身（頭の帯の下）の、castlist の画面との違いは、送り手の時刻の ISO の字をミリ秒までにそろえることと、誤りの画面の戻りの link が「入口へ」なことだけ（比べたのは、一覧・タイムライン・プロフィールの中身と、引数の誤りの訳）。
- 画面の間の link: 頭の帯の「アクター」「タイムライン」と、相関図・プロフィールからの行き来が、callboard の中で閉じる。pagetray の 2 つの画面（ページの一覧・メッセージ）だけ、まだ pagetray を指す。
- プロフィール: 「今の状態」の出来事の名と時刻ずれの印を、辿った先の自分の行の欄から読むようにした（0.1.0 は、アクター 1 つの答えから callboard が出していた。同じ値）。
- 設定: `CALLBOARD_CASTLIST_LINK_URL` を無くした（castlist の画面を指す link が無くなったため）。書いてあっても読まない。ほかの 4 つは変わらない。
- 中継の道（`/api/castlist/graph`）は変わらない。

## 0.1.0

初めの版。castlist と pagetray の画面をまとめるサーバーの土台と、castlist から移した 2 つの画面。

- 画面: 入口（`/`。castlist と pagetray が生きているかと版、それぞれの画面への link）・プロフィール（`/actors/{id}`）・相関図（`/graph/network`）。プロフィールと相関図は、castlist の画面を移した物（[画面](https://uraitakahito.github.io/callboard/ui.html)）。画面の中身（頭の帯の下）の、castlist の画面との違いは、送り手の時刻の ISO の字をミリ秒までにそろえることだけ（比べたのは、プロフィールの中身）。頭の帯は替えた: 画面の間の link（アクター・タイムライン・相関図・ページ・メッセージ）を足し、題の終わりを「callboard」にし、browser の tab の印を足した。
- まだ移していない画面（アクターの一覧・タイムライン・ページの一覧・メッセージ）への link は、castlist・pagetray の画面を指す。
- 呼ぶ先の要る版: castlist 1.0.0 から・pagetray 1.1.1 から（定義を取った版。castlist と pagetray は変えていない）。castlist は、API の `GetHealth`・`GetActor`・`GetLineage`・`GetGraph` を呼ぶ。pagetray は `GetHealth` だけ。
- 守り: castlist・pagetray と同じ（`Host` が `127.0.0.1`・`localhost` だけ・`Origin` の付いた書く要求を断る・時間切れ 5 秒・本文 2 MiB・CSP）。
- 動かし方: image は `ghcr.io/uraitakahito/callboard:v0.1.0`（arm64）。data も volume も持たない。設定は環境変数 5 つで、聞く先の 2 つ（`CALLBOARD_CASTLIST_URL`・`CALLBOARD_PAGETRAY_URL`）は必ず書く（[動かす](https://uraitakahito.github.io/callboard/run.html)）。
