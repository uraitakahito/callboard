# 画面

callboard が HTML を組んで返す画面（askama。`templates/`）。callboard を動かす機械の browser で `http://127.0.0.1:8803/` を開く。

- 字はみな HTML として逃がす（ラベル・名・出来事の `detail` など、送り手が書いた字も）。
- どの画面も、`<head>` で字の差し替えの script（取り込んだ i18next・訳 2 つ・`GET /static/i18n.js`。下の「画面の字の言語」）を読む。そのほかに script を使うのは相関図（`GET /static/network.js` と、束ねた 3D の library `network3d`）・メッセージの一覧（`GET /static/messages.js`）・課題の一覧と課題の筋（`GET /static/tasks.js`）・ページの一覧（`GET /static/pages.js`）だけで、callboard が配る file だけを読む。JavaScript を切っても日本語で読める（相関図は、3D の図のほかの物。下のセッションの表と盤）。inline の script は無い。style は callboard が配る CSS（`GET /static/site.css`。相関図は、束ねた library の CSS `GET /static/vendor/network3d.css` も）だけで、inline の style も無い。どの file も binary に埋め込む。
- どの画面にも Content-Security-Policy を付ける: `default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'`。browser は、castlist と pagetray の API に直には聞かない（`connect-src 'self'`）。ページの一覧だけは、pagetray が持つページの本文と file を browser が直に読むので、`img-src` と `frame-src` に pagetray の link の頭を足した物を付ける（下の「ページの一覧」）。
- 時刻は、日本時間（UTC+9）で表示する（castlist の画面は castlist が受け取った時刻、メッセージの一覧は送り手が書いた時刻、ページの一覧は pagetray が受け取った時刻）。ISO 8601 の字（UTC・ミリ秒まで）は `<time datetime>` と `title` に置く（時刻にマウスを重ねると表示される）。
- 明るい色と暗い色の両方を持つ（`prefers-color-scheme`）。
- どの画面の頭にも、画面の間の link（相関図・使用量・Four Keys・ページ・メッセージ。セッションの一覧への link は、5.0.0 で一覧と一緒に外した）を出す。
  - 今開いている画面の項目には `aria-current="page"` を付け、地を強調の色にした塊で出す（5.2.0 から。t-u84a）。画面の写しを小さく切っても、暗い色の画面でも、どの画面の写しかがわかるように。課題の一覧（`/messages/tasks`）と課題の筋（`/messages/tasks/{key}`）は「メッセージ」に付ける。入口と誤りの画面は、帯のどの項目でもないので付けない。
- その右に、区切りの線を置いて、callboard の外の画面への link（「ほかの画面」。hexascope・authzdesk）を出す（1.8.0 から）。名は画面の名のままで訳さず、↗ を付け、新しい tab で開く（`target="_blank" rel="noopener"`。読み上げの名は「hexascope（新しいタブで開く）」の形）。どちらも入口（`<頭>/`）を指し、URL の頭は設定の `CALLBOARD_HEXASCOPE_LINK_URL`・`CALLBOARD_AUTHZDESK_LINK_URL`（[動かす](run.md)）。callboard は 2 つの画面に聞かないので、止まっていても印は付けない（押すと browser の「つながらない」）。authzdesk の入口でサインインしていなければ、入口でサインインして入口に戻る。

## 移した画面と、まだ移していない画面

castlist と pagetray の画面を、1 つずつ callboard に移した。castlist の 4 つの画面（0.2.0 まで）と、pagetray の 2 つの画面（メッセージの一覧は 0.3.0、ページの一覧は 0.4.0）。castlist は 2.0.0 で、pagetray は 2.0.0 で、自分の画面を外した（表の「castlist・pagetray での道」は、前の道。今は 404）。ページの本文と file の中身は、画面でなく pagetray が持つ物なので、browser が pagetray から直に読む（URL の頭は設定の `CALLBOARD_PAGETRAY_LINK_URL`。[動かす](run.md)）。

| 画面 | 今ある所 | callboard の道 | castlist・pagetray での道（どちらも 2.0.0 で無くなった） |
|---|---|---|---|
| 入口 | callboard | `/` | — |
| セッションの一覧 | 5.0.0 で消した（t-q7bu。0.2.0 から callboard。表は相関図の下のセッションの表に移した。前の道 `/actors/` は相関図の表へ 308 で送る） | `/actors/` | castlist の `/` |
| プロフィール | 5.0.0 で消した（t-q7bu。0.1.0 から callboard。中身は相関図のセッションの盤に移した。前の道 `/actors/{id}` は、そのセッションを選んだ相関図へ 308 で送る） | `/actors/{id}` | castlist の `/actors/{id}` |
| タイムライン | 4.0.0 で消した（AI-47。セッションごとの帯は相関図に移した。前の道 `/graph/timeline` は相関図へ 308 で送る） | `/graph/timeline` | castlist の `/graph/timeline` |
| 相関図 | callboard（0.1.0 から） | `/graph/network` | castlist の `/graph/network` |
| 使用量 | callboard（0.5.0 から。移した物でなく、callboard で初めて作った画面） | `/usage/` | —（castlist は、2.1.0 で読む API だけを足した） |
| Four Keys | callboard（3.2.0 から。callboard で初めて作った画面。t-9gxu） | `/four-keys/` | —（four-keys は画面を持たない） |
| ページの一覧 | callboard（0.4.0 から） | `/pages/` | pagetray の `/`・`/<project>/`・`/<project>/<key>/` |
| メッセージ | callboard（0.3.0 から） | `/messages` | pagetray の `/messages` |

castlist にあった画面との違い（画面の中身。頭の帯の下）は 2 つだけ: 送り手の時刻の ISO の字をミリ秒までにそろえることと、誤りの画面の戻りの link（「一覧へ」でなく「入口へ」）。castlist が画面を外す前（1.1.0）に、同じ castlist を相手に、castlist の画面と callboard の画面の中身を比べて確かめた（CI の browser の試験と、動いている台帳の写し（セッション 114 人。2026-11-27）。比べる相手が無くなったので、その試験は外した）。

## `GET /` 入口

castlist・artifact-shelf・pagetray が生きているか（「つながっています」と版。聞けなければ「届きません」と訳）と、それぞれの画面への link（ページの一覧は artifact-shelf の節、メッセージは pagetray の節）。呼ぶ先が答えなくても 200 で返す。生きているかは、開くたびに聞く（1 秒まで待つ）。

3.2.0 から、four-keys（開発の 4 つの数）の節も出す（t-9gxu）。聞く先（`CALLBOARD_FOUR_KEYS_URL`）は任意なので、書いていなければ、生きているかを聞かずに「設定がありません」（灰）と出す。「届きません」とは分けて書く（設定していない所で、止まっているように見せない）。節には、設定の有無に依らず Four Keys の頁（`/four-keys/`）への link を置く。

## 期間の欄

相関図の稼働した期間（`from`・`to`。図と下のセッションの表で同じ）と、使用量の期間（`from`・`to`）の欄は、browser の日時の欄（`<input type="datetime-local" step="any">`。script は使わない）。

- browser が送る `YYYY-MM-DDTHH:MM`（`:SS`・`:SS.sss` も）は日本時間（UTC+9）として、RFC 3339（`2026-11-22T11:00:00+09:00`）にしてから、今までと同じ検索をする。URL に RFC 3339 の値（`Z` や別のずれの付いた前の link）を書けば、そのまま効く。どちらでもない値は 400 の画面で、欄の見出しと直し方を書く（「「稼働した期間（から）」の日時を読めません。日時の欄で選ぶか、2026-11-22T13:00 の形で入れてください。」。API の訳「RFC 3339 の時刻」は画面に出さない）。
- 期間を付けて開いた画面では、欄にその期間を日本時間の字（`2026-11-22T11:00`。秒やミリ秒があれば `:07`・`:07.120` まで）で出す。form を送り直しても同じ時刻。`step="any"` は、秒やミリ秒の付いた値でも browser が送るのを断らないため。
- 欄の下に「期間（今の条件のまま、期間だけを替えます）」の link: 直近 1 時間・今日・昨日・直近 7 日。今の画面の URL のまま、期間の 2 つの引数だけを替える（ほかの条件は残し、次のページの `after` は落とす）。期間は callboard が今の時刻から決め、RFC 3339（`+09:00`。秒まで）で URL に置くので、開いた URL をそのまま証拠に貼れる。直近 1 時間・直近 7 日は今まで（今の秒を切り上げる）、今日・昨日は日本時間の 0 時から次の 0 時まで。
- 日本時間の字にするのは画面だけ。castlist の API には、UTC の字（`Z`）にして渡す。

## `GET /actors/`・`GET /actors/{id}` 前のセッションの一覧とプロフィール（5.0.0 で消した）

5.0.0 で、セッションの一覧とプロフィールの頁を消した（t-q7bu）。一覧の表は相関図の下の[セッションの表](#セッションの表)に、プロフィールの中身は相関図の[セッションの盤](#セッションの盤)に移した（どちらも 4.2.0 から、同じ部品で出していた物）。頭の帯の「アクター」の link と、入口の castlist の節の一覧への link と、相関図の見出しの「一覧へ」の link も外した。

前の道は、相関図へ 308 で送る（台帳・ページ・前の記録に残る link が、相関図で開くように。送る道は消さずに残す。`crates/server/src/ui/network.rs` の `old_list`・`old_profile`）。

| 前の道 | 送る先 |
|---|---|
| `/actors/{id}` | そのセッションを選んだ相関図 `/graph/network?session=<id>`。期間は付けず（盤がそのセッションから窓を決める。下の「セッションの盤」）、ほかの引数は持ち回さない。形の違う id も送る（盤が「そのセッションは無い」と書く） |
| `/actors/`・`/actors` | 相関図の下の表 `/graph/network?…#sessions`。`label`（何度でも）はそのまま、期間の `active_from` は `from`、`active_to` は `to` に名を替えて渡し、表の引数（`binding`・`at`・`kind`・`model`・`effort`・`active`・`launched_by`・`skewed`・`sort`・`order`・`limit`・`after`）はそのまま渡す。ほかの引数と空の値は落とす（値は相関図が確かめる） |

- 前の一覧の URL に期間の端が 1 つも無ければ、直近 7 日（今まで）を `from`・`to` に明示して付ける（条件の無い一覧の既定と同じ組。相関図の既定は 24 時間なので）。この時、次の頁の `after` は落とす。期間を書かずにラベルなどで絞った一覧は期間を切らなかったが、図は窓が要るので、7 日に縮む。
- 期間の端が片方だけなら、その端だけを運び、無い方は相関図の決まりで埋める（`active_to` だけなら、その 24 時間前から。`active_from` だけなら、今まで（そこから今までが 24 時間に満たなければ、`active_from` から 24 時間）。前の一覧は、無い方の端では切らなかった）。
- 登場の記録が無いセッション（登録だけのセッション）は、表に出ない（表は、いつも期間で castlist の `ListSessions` に聞き、castlist は期間で聞くと登場していないセッションを返さない）。前の一覧は、期間を書かずにラベルなどで絞った時に出していた。盤は、id で今も開ける。
- `/actors/{id}` は、無いセッションでも castlist に聞けない時も、相関図の頁（200）に着き、盤に訳を書く（前のプロフィールは 404・503 の頁）。
- 308 は browser が覚えるので、`/actors` の道の名（`/actors/`・`/actors`・`/actors/{id}`）は、別の物に使い直さない。

## 前の名の道と引数（t-2gjz で替えた）

Claude Code の session 1 つの呼び名を「アクター」（英語の画面は actor）から「セッション」（session）に替えた時に（t-2gjz）、道と引数の名も替えた。前の名の道と引数は、今の名へ 308 で送る（盤の URL と、相関図とページの一覧の URL が、台帳・ページ・前の記録に残るため。送る道は消さずに残す。`crates/server/src/ui/network.rs` の `old_panel`・`OLD_SESSION_PARAM` と、`crates/server/src/ui/pages.rs` の `pages`・`redirect`）。

| 前の道・引数 | 送る先 |
|---|---|
| `/graph/network/actor/{id}` | 今の盤の道 `/graph/network/session/{id}`。引数は並びを保って運び、`actor` は `session` に替える |
| `/graph/network?…&actor=<id>` | `actor` を `session` に替えた相関図 `/graph/network?…&session=<id>`。ほかの引数は並びを保って残す。`actor` と `session` の両方があれば、`session` を取り `actor` を落とす |
| `/pages/?…&actor=<id>`・`/pages?…&actor=<id>` | 同じ決まりで、`actor` を `session` に替えたページの一覧 `/pages/?…&session=<id>`（送り手の絞り。後ろに / の無い道も 1 度で送る） |

- 前の一覧とプロフィールの道（上の `/actors/`・`/actors`・`/actors/{id}`）は、今の名（`#sessions`・`?session=<id>`）へじかに送る（2 度送らない）。
- castlist の API は、castlist 4.1.0 で足したセッションの名の操作と欄（`ListSessions`・`GetSession`・`GetSessionLineage`、`sessionId`・`sessions`）を呼ぶ。前の名（`ListActors`・`actorId`・`actors` など。castlist 4.1.0 で @deprecated にし、5.0.0 で消した。5.1.1 の client には無い）は読まない（server の crate の lint `deprecated = "deny"` は残す）。新しい名の欄の無い・空の答えは、読めない答えとする（「castlist に聞けません（答えを読めません）」。欄は castlist 5.0.0 でも生成した client で Option で、答えに無ければ空の字・空の並びで埋められるため）。artifact-shelf の API も、artifact-shelf 1.1.0 で足したセッションの名（答えの送り手の `sender.session`・一覧の絞りの `session`）を使い、前の名（`sender.actor`・絞りの `actor`。artifact-shelf 1.1.0 で @deprecated にし、2.0.0 で答えの `sender.actor` を消して絞りの `actor` を断るようにした。定義には断るための形だけ @deprecated で残る）は使わない（同じ lint で止める）。送り手の `session` は任意の欄（castlist の答えの無い送り手には無い）なので、無ければ「未確認」と出す。在るのに id か名が空の答えは、読めない答えとする（「artifact-shelf に聞けません（答えを読めません）」。ページの一覧と file の枠）。
- 308 は browser が覚えるので、前の名の道（`/graph/network/actor/{id}`）は、別の物に使い直さない。

## `GET /graph/timeline` 前のタイムライン（4.0.0 で消した）

4.0.0 で、タイムラインの画面を消した（AI-47。Product Manager の言葉:「タイムラインを消します。また、セッションごとの帯も足します。」）。セッションごとに稼働した間（停止と再入の切れ・推しの幕引き）は、相関図の筋の上の帯に移した（[`GET /graph/network`](#get-graphnetwork-相関図)）。model の替わり目と出来事の印と秒までの時刻は、相関図のセッションの盤の表で読む（5.0.0 から。前はプロフィールの表）。

- 前の道 `/graph/timeline`（引数つきも）は、相関図 `/graph/network` へ 308 で送る。`label`・`from`・`to` はそのまま渡し、ほかの引数は落とす（台帳・ページ・前の記録に残る link が、相関図で開くように）。期間の意味は「登録した期間」から「稼働した期間」に替わるので、同じ期間でも、出るセッションの組は少し違う。
- 308 は browser が覚えるので、`/graph/timeline` の道の名は、別の物に使い直さない。
- castlist の `GetTimeline` は、相関図の材料の道（下の `GET /api/network/lanes`）が使う。

## `GET /usage/` 使用量

Claude Code のセッションが使ったトークンの数と額を、全体・model と役割ごと・役割ごと・課題ごとの表で表示する（図は無い。「total input tokens の段ごとの額」と「日ごとの額」の 2 つの図と、その幅の欄は、Product Manager が要らないと言ったので外した。t-kd82）。castlist の `ListUsage`（`GET /api/usage`。castlist 2.1.0 から）の行を、期間の内でみな読み、callboard がまとめる（castlist は集計しない）。script は使わない。

- **行**: castlist の 1 行は、セッション 1 人の、同じ種類（model・agent type・速さ・service tier）の API リクエストのまとめ。行の区間（`fromAt`〜`toAt`。まとめたリクエストの初めと終わりの時刻）は、同じ UTC の時の内に収まる（castlist の決まり）。どの長さでまとめるかは送り手が決める: roster は、UTC の 10 分の枠ごとにまとめて送る（roster の PR #302 から。その前の行は、1 時間の枠ごと）。同じセッション・同じ枠・同じ種類の行は 2 つ以上在りうるので、数は足し、最大の total input tokens は大きい方を取り、total input tokens の段は番号ごとに足す。
- **引数**: `label`（`鍵:値`。何度でも。重ねれば、どれも持つセッションの行）・`from`・`to`（期間。「期間の欄」と同じ欄と、期間をすぐ選ぶ link）。form は空の欄も送るので、空の値は付けなかったのと同じにする。
- **ラベルの欄**（t-nd3w）: ラベルを覚えていなくても選べるように、form は「役割」（`tpm.role`）と「課題」（`tpm.subject`）を選ぶ一覧（`<select>`）にし、ほかのラベルは「ほかのラベル」の欄（`<input list>`）に打つ。一覧の値も欄の値も、引数の名は `label`（値は `鍵:値`。一覧の「すべて」は空の値）なので、URL と castlist への渡し方は欄だけの時と同じ。
  - **候補**: 表示と同じ期間（揃えた後）に稼働したセッションを、castlist の `ListSessions`（`activeFrom`・`activeTo`・`sort=entered`・`order=desc`・`maxResults=1000`。ラベルの絞りは付けない）で、`ListUsage` と並べて聞き、セッションのラベルから作る。絞っても候補は減らない。1 頁だけ読むので、期間に稼働したセッションが 1,000 を越えると、古く登場したセッションのラベルは候補に出ない（log に 1 行書く）。一覧の option は「software-engineer（72 セッション）」、欄の候補（`<datalist>`）は値と「tpm.key:t-nd3w（1 セッション）」（字にも値を書く。Firefox は候補に値の代わりに字を出すため）。並びはセッションの多い順、同じなら字の順。`tpm.launch`（起こした回の id）は候補にしない。作る計算は `crates/server/src/ui/usage_labels.rs`（外に触らない純な計算で、単体の試験を持つ）。
  - **今の値**: URL の `label` のうち、初めの `tpm.role:…` を役割の一覧で、初めの `tpm.subject:…` を課題の一覧で選んでおき、残りは「ほかのラベル」の欄に URL の順に出す（その後に空の欄を 1 つ）。一覧で選んだ値が候補に無ければ（期間の外のセッションなど）、セッションの数を付けずに一覧に足す（送り直しても条件が消えない）。
  - **待つ長さ**: 候補は 1 秒（`CANDIDATE_TIMEOUT`。相関図のセッションの表の額の列と同じ）で切る。候補は飾りで、使用量の数は `ListUsage` だけで決まるので、候補のために画面を待たせない。候補を引けない時（castlist が `ListSessions` に答えない・断った・1 秒を過ぎた）も、使用量の画面は出す（一覧は今の値だけ、欄は候補無し。log に 1 行）。
  - **課題の一覧は `tpm.subject` だけ**: 「課題ごと」の表は `tpm.subject` が無ければ `tpm.key` で分けるが、課題の一覧は `tpm.subject` だけから作る（絞りはラベルのどれも持つセッションなので、「`tpm.subject` か `tpm.key`」をまとめて選ぶ形は作れない）。`tpm.key` だけのセッション（表の「devops」など）は、「ほかのラベル」の欄で `tpm.key:…` を選ぶ。
  - 候補の数は、稼働したセッションの数で、使用量の行の無いセッションも入る。そのラベルを選ぶと、表が空になることがある。相関図のセッションの表の「ラベル」の欄は、手で打つ欄のまま。
- **期間**: 時の境に揃えてから castlist に送る（始めは時の初めに切り下げ、終わりは時の境に切り上げる。日本時間と UTC は、時の境が同じ）。行が期間に入るかは、行の終わりの時刻で決まるので、時の途中で切ると、端の 1 時間の行が欠けたり余ったりするため。**送った期間（揃えた後）を、日本時間で画面に書く**（「集めた期間」）。form の欄には、入れたとおりの値を出す。
  - 終わりが無ければ今まで、始めが無ければ、揃えた終わりの 7 日前から（どちらも無ければ、直近 7 日。そう書く）。
  - 揃えた後で 31 日を越える期間（castlist の上限）と、終わりが始めより後でない期間は、400 の画面。
- **main と subagent**: main の API リクエスト（castlist の行に `agent` が無い）と、subagent のリクエスト（`agent` が在る）を分ける。total input tokens の数（中央・上から 1 割・最大・200k 以上のリクエスト）は、main の API リクエストだけで出す（subagent は自分の短い文脈で動くので、混ぜると中央が下がる）。

| 節 | 中身 |
|---|---|
| 全体 | セッションの数・API リクエストの数・額（main と subagent の計）・1 リクエストあたりの額（main と subagent の額 ÷ リクエスト）・subagent のリクエストの数と額（全体の額に対する比）。欄の下に、「API リクエスト」が何の数かの説明 1 行（「API リクエスト: Claude Code が AI（model）にリクエストを送り、返事（レスポンス）を 1 つ受け取った数です。…」。t-jyst・t-by27） |
| model と役割ごと（t-dues） | 行が「役割（main の API リクエスト）と agent type」、列が model の行列（下の「model と役割ごとの行列」）。「全体」と「役割ごと」の間 |
| 役割ごと | セッションのラベル `tpm.role`（無ければ「（無し）」）ごとに: セッションの数・リクエストの数（main）・額（main）・全体の額に対する比・1 リクエストあたり（main の額 ÷ main のリクエスト）・subagent の額。main の額の大きい順 |
| 役割ごとの total input tokens（main） | 「役割ごと」と同じ行と並びで: total input tokens の中央・上から 1 割・最大の total input tokens・200k 以上のリクエストの数とその割合・200k 以上のリクエストの額とその割合（2 つの「その割合」の見出しには、読み上げの名「200k 以上のリクエストの割合」「200k 以上のリクエストの額の割合」を `aria-label` で付ける）。1 つの表では幅 1280 の窓に収まらないので、「役割ごと」から分けた（t-jyst。Product Manager の答え: W3。節の id は `role-contexts`） |
| 課題ごと | ラベル `tpm.subject`（無ければ `tpm.key`。どちらも無ければ「（無し）」）ごとに: セッションの数・リクエストの数と額（main と subagent の計）・1 リクエストあたり（main と subagent の額 ÷ リクエスト）・最大の total input tokens（main）。額の大きい順 |

- **中央と上から 1 割**: castlist の行は、リクエストごとの total input tokens でなく、25k 刻みの段（段 n は n×25,000 以上 (n+1)×25,000 未満。40 は 1,000k 以上）ごとのリクエストの数を持つ。main のリクエストの段を足し合わせ、リクエストを total input tokens の小さい順に並べた時の、真ん中（下から 5 割。順位は切り上げ）と、上から 1 割（下から 9 割）のリクエストが入る段を取り、**その段の下の端**を「225k〜」の形で出す（近い値。幅は 25k）。
- **200k 以上のリクエスト**: 段 8（200k 以上）から上の段の、リクエストの数と額と、その割合（main のリクエストの段の計に対して）。ちょうど 200k のリクエストも入る。段を持つ main のリクエストが無い役割は、みな「—」。
- **API リクエスト**: Claude Code が AI（model）にリクエストを 1 つ送り、返事（レスポンス）を 1 つ受け取った数（roster が Claude Code の写しの応答を、応答の id で 1 つにして数えた物）。castlist の[用語集](https://uraitakahito.github.io/castlist/glossary.html#api-request)の名に揃え、画面の見出しでは略して「リクエスト」と書く（前の名は「回」。t-by27）。英語の画面では "API requests"・"Requests"（Claude Code の turn と読み違えないため。API の欄の名 `turns` は前のまま）。
- **1 リクエストあたり**: 額 ÷ リクエストの数を、ドルの小数 3 桁で（四捨五入。行列の升の 1 リクエストあたりと同じ `usage.rs` の `per_request`）。割る物は表で違い、列の名に書く（全体と課題ごとは main と subagent、役割ごとは main だけ）。リクエストが無ければ「—」。
- **数の字**: 額は 100 万分の 1 ドルの整数で足し、出す時にドルの小数 2 桁（四捨五入）。比は % の小数 1 桁（元が 0 なら「—」）。トークンは千（k）の単位（`225k`・`970k`・`1,000k`。千に四捨五入）。日本語の画面でも「万」は使わない（t-rhtq）。main のリクエストが無い行の、total input tokens の欄は「—」。
- 表の下に注を書く: 額は、使った量を API の値段に直した目安で、払う額ではないこと・役割と課題を分けるラベル・total input tokens は main の API リクエストだけで出すこと・中央と上から 1 割は段から出した近い値なこと・稼働中のセッションの数は、長くて 1 時間ほど遅れて出ること（送り手が、1 時間に 1 度まとめて送るため）。
- 行が 1 つも無ければ、表を出さずにそう書く（「この期間に、数の記録はありません。」）。
- **行が多い時**: 1 度に 1,000 行ずつ、50 頁（5 万行）まで読む。まだ続きが在れば、誤りにせず、読めた分の数を出して「記録が多すぎて、全部を読めませんでした」と期間を狭めるように書く。全部の頁を読み終えるまでの時間は 4 秒（`upstream::TIMEOUT`）。初めの頁が時間内に来なければ 503 の画面（「時間内に答えがありません」）。2 頁目より後で時間を過ぎたら、頁の上限の時と同じく、読めた分の数を出して「時間内に、全部を読めませんでした」と書く。2 頁目より後で castlist が頁の印を断った時も、人には直せないので 503 の画面（「次の頁を断られました」）。
- 引数の誤り（知らない名・`from` と `to` の重なり・`label` の形・読めない日時・31 日を越える期間・始めだけを先の時刻にした）は、訳を書いた 400 の画面。castlist には聞かない。
- castlist に聞けない時は 503 の画面で、訳を書く。castlist が 2.1.0 より古いと、「castlist に聞けません（404 が返りました）」になる（ほかの画面は動く）。

### model と役割ごとの行列

どの model の額が、どの役割と agent type から出ているかを、1 つの表で見る（重い model を軽い仕事に使っていないかを見つけるため）。表と同じ行（`ListUsage` の答え）から作るので、期間とラベルの絞りに、そのまま従う（足す引数は無い）。

- **列**: 行に出てきた model の名（castlist の行の `model`。訳さない）を、その列の額（main と subagent の計）の大きい順に。同じ額なら名の順。右の端に「計」。
- **行（上の組）**: main の API リクエスト（`agent` が無い）を、ラベル `tpm.role` ごとに（無ければ「（無し）」）。並びは「役割ごと」の表と同じ（main の額の大きい順・同じなら名の順・「（無し）」は後ろ）。
- **行（下の組）**: subagent のリクエストを、agent type（`agent`）ごとに「subagent: Explore」の形で。役割では分けない（額の大きい順・同じなら名の順）。subagent の model は、agent type の決まりで決まる物と、起こした main の model を受け継ぐ物があるので、どの役割のセッションの subagent かは、役割で絞って見る（表の下の注にも書く）。
- **名の説明**（t-3jkq）: 役割と agent type の名（「役割ごと」の表の名も）にマウスを重ねると、何をする物かの説明（`title`）。説明の付いた名には点線の下線を引き、凡例でも言う。字は訳の file（`static/locales/{ja,en}.json` の `usage.about`）に書き、名から鍵を引く表は `usage.rs` の `ROLE_ABOUT`・`HELPER_ABOUT`（名は大文字と小文字も合わせる）。書いていない名は「説明はまだありません」、名の無い行（「（無し）」）には付けない。役割や agent type が増えたら、表と訳の file（ja・en）に足す（単体の試験が、説明を書いた名に日本語と英語の両方があるかを見る）。`title` なので、キーボードと触る画面では出ない（Product Manager の答え: 案 1 の `title` だけ）。
- **升**: 額（ドルの小数 2 桁）とリクエストの数。その組の行が無ければ「—」。マウスを重ねると、1 リクエストあたりの額（ドルの小数 3 桁。`title`）。
- **下の行**: model ごとの計・全体の額に対する比・1 リクエストあたり（右の端は全体）。
- **地の色**: 升の額の、全体の額（絞った後）に対する比で 3 段（10% 以上・1% 以上・0 より大きい）。段の境は `usage_summary.rs` の `HEAT` の 1 か所で、凡例の字は境の数を値で受ける。class（`heat-1`〜`heat-3`）で塗り、色は `site.css` の `--heat-1`〜`--heat-3`（明るい色と暗い色）。CSP は替えない。全体の額が 0 なら、どの升も塗らない。
- **effort**: 役割の行の名の下に、その行の main のリクエストを持つセッションの、最新の effort（1 種類なら名だけ、2 種類以上なら「medium（76 セッション）・low（1 セッション）」とセッションの多い順）。使用量の行に effort は無いので、絞りの候補と同じ `ListSessions` の答え（セッションの最新の `effort`）から引く（castlist への問いは増やさない）。期間の内に effort を替えたセッションも今の値で数え、subagent の effort は記録に無い（表の下の注）。候補を引けない時（1 秒を過ぎた・断られた）は effort を出さず、表の下に「effort を、時間内に引けませんでした」と書く。セッションが 1,000 を越えた時（答えに次の頁の印が在る時）は、新しく登場したセッションの分だけなので、そう書く。
- 行列の計算（`by_model`・`heat`）も、`usage_summary.rs` の純な計算で、単体の試験を持つ。

まとめる計算（`crates/server/src/ui/usage_summary.rs`）は、外に触らない純な計算で、単体の試験を持つ。まとめる計算と HTML を組むのは、`tokio::task::spawn_blocking` の糸で行う。

## `GET /four-keys/` Four Keys

開発の 4 つの数（デプロイの頻度・変更のリードタイム・変更障害率・復元時間）を、週ごとの棒と表・repo ごとの表・今の状態で出す（3.2.0 から。t-9gxu）。数は four-keys の API を、週の額は castlist の使用量（`ListUsage`）を、開くたびに読む（callboard は覚えない）。script は使わない。

- **読む物**（みな並べて読む。どれも 1 度に 4 秒（`upstream::TIMEOUT`）まで。`Host: 127.0.0.1` で聞く）: four-keys の `GetMetrics`（既定）・`GetMetrics`（`recordedOnly=true`）・`ListChanges`・`ListIncidents`（`open=true`）・`ListGaps`・`ListRepos` と repo ごとの `GetSyncState`（`ListRepos` の後に並べて読む。2 つを合わせて 4 秒まで）と、castlist の `ListUsage`（使用量の画面と同じ読み方。1,000 行ずつ 50 頁まで、全部の頁で 4 秒まで）。
- **窓**: 開いた時刻から 1 度だけ決める。今の週（ISO の週・UTC。月曜 0 時から）を含む直近 4 週で、`from` は 3 週前の月曜 0 時、`to` は次の月曜 0 時（28 日）。`GetMetrics` の 2 度・`ListUsage` に同じ `from`・`to` を渡す（2 度の読みの間に月曜 0 時をまたいでも、窓がずれない）。`ListChanges` だけは、`to` は同じで、`from` を窓の初めの 4 週前に広げる（`ListChanges` は merge の時で切るので、窓の前に merge して初めの週にデプロイした変更も読むため。3.2.1 から。t-9gxu）。広げるのは 4 週なので、初めの週に入る変更はリードタイムがおよそ 4 週までの物（終わりの週はおよそ 7 週まで）。初めの週の中央は、まれにまだ少し低めに出うる。画面には日本時間で書く。今の週は「途中」と書く。窓を決める「今」は時計の今で、試験は `Config::now` で固める（月曜 0 時 UTC の直前と直後を試す）。
- **週ごと**（repo の和）: デプロイ・障害・推し量りの障害は足す。変更障害率は、足した障害 ÷ 足したデプロイで出し直す（デプロイが無ければ「-」）。リードタイムは repo をまたいで中央を足せないので、その週にデプロイした変更（`ListChanges` の `deployedAt` がその週。bot の変更とデプロイ前の変更は除く）の `leadTimeHours` の中央を取る。窓より前に merge して窓の内にデプロイした変更も、`deployedAt` の週に入る（`ListChanges` の `from` を広げてあるので。週に入れるのは `deployedAt` が窓の内の変更だけ。広げた分は 4 週なので、それより長く待ってデプロイした変更は入らない）。復元時間は週の数に出さない（repo ごとの表だけ）。額は、castlist の使用量の行の `costMicroUsd` を、行の `toAt` の ISO の週（UTC）に足す（すべての行。使用量の画面と同じ）。
- **図**: 週のデプロイの棒を、サーバーが組む固定の大きさ（720×230）の SVG で描く（座標は `src/ui/four_keys.rs`。数は `src/ui/four_keys_summary.rs`）。記したデプロイ（`--accent`）の上に、推し量りのデプロイ（`--inferred`。黄）を積む。棒の上に「147（推 13）」の形で数を書く（色だけにしない）。下に週の表（デプロイ・変更障害率・リードタイム（中央）・額）。
- **推し量り**: four-keys は、記録を始める前の release を「その時に起こした」と推し量ったデプロイと、記し始める前の直しの版の障害を、既定で数に入れる。答えは推し量りの障害の数（`inferredFailedDeployments`）しか持たないので、推し量りのデプロイは、既定の答えと `recordedOnly=true` の答えの差を取る（repo ごと・週ごと。差が負なら 0 にして記録に 1 行残す）。数の後に「（推し量り n）」（狭い所は「（推 n）」。英語は「(inferred n)」）と書き、推し量りを含む数の地を黄（`--inferred-bg`）にする。推し量りの色は `--warn`（返事待ち・PM の印）と分けた変数で、明るい画面と暗い画面の両方に持つ。
- **長さの字**（週の表と repo ごとの表のリードタイム・復元）: 時間の値を、丸めた後の値で単位を決めて書く。1 時間未満は分（分に四捨五入。「29 分」。0 分なら「1 分未満」）、48 時間未満は時間（小数 1 桁。「1.5 時間」）、その先は日（小数 1 桁。「3.6 日」）。英語は「29 min」「under 1 min」「1.5 h」「3.6 d」。境は丸めた後で見る（59.6 分は 60 分に丸まるので「1.0 時間」、47.95 時間は 48.0 時間に丸まるので「2.0 日」）。関数は `src/ui/four_keys.rs` の `duration`（境の単体の試験つき）。**hexascope の Four Keys の数の字も、この決まりに揃える**（3.2.1 から。t-9gxu）。
- **記した物だけ**: 頁の link `?recorded=true` で、`recordedOnly=true` の答えで同じ物を描く（推し量りの印を出さない）。値は `true` だけを受け、ほかの値と知らない引数は 400 の画面（上流には聞かない）。
- **repo ごと**（窓の全体。デプロイの多い順、同じなら名の順）: デプロイ（推し量り）・リードタイム（`GetMetrics` の全体の中央）・変更障害率（障害 ÷ デプロイ。推し量りの障害の数を添える）・復元（中央。閉じた障害が無ければ「-」）。どの数の下にも、窓の全体の段（DORA 2023。エリート・高・中・低）を書く。
- **今の状態**: 開いた障害の数（あれば repo と題と始まり）・記し忘れの候補（`ListGaps`）の数と中身（repo・種類・版・時刻）・取り込み（repo ごとの、種類 `changes` の最後の取り込みの終わり（`finishedAt`）のうち、いちばん古い物と、その repo。`changes` の記録の無い repo は名を挙げる）。
- 頁の下に、hexascope への link（「hexascope で課題ごとに調べる」。`CALLBOARD_HEXASCOPE_LINK_URL` の入口。新しい tab）。
- **誤り**: 頁はいつも 200 で返し、聞けなかった上流の所にだけ訳を書く（`four-keys に聞けません（つながりません）` など。訳は入口と同じ `upstream.*`）。`GetMetrics`（出す方）が駄目なら週ごとと repo ごとの所、記した物だけの答え（差を取る方）が駄目なら「推し量りの分を出せません」、`ListChanges` が駄目なら週のリードタイム、castlist が駄目なら週の額、`ListIncidents`・`ListGaps`・取り込みが駄目なら今の状態のその行。four-keys が引数を断った 400（`ValidationException`。four-keys の client の誤りの型には無いので、誤りの code で見る）は、`four-keys が引数を断りました: <four-keys の訳>`。castlist の使用量が途中で切れた時（行が多すぎる・時間内に読み切れない）は、読んだ行の額を出して、そう書く。
- **設定が無い時**: `CALLBOARD_FOUR_KEYS_URL` を書いていなければ、どこにも聞かずに「設定がありません」と設定の名を書く（404 にしない。頭の帯の link はいつも出す）。

| 節 | 中身 |
|---|---|
| 週ごと（`#weeks`） | 棒の図（4 週。記したデプロイと推し量りのデプロイを積む）・凡例・週の表（週・デプロイ・変更障害率・リードタイム（中央）・額）・注 |
| repo ごと（`#repos`） | repo・デプロイ・リードタイム（中央）・変更障害率・復元（中央）と、それぞれの段 |
| 今の状態（`#now`） | 開いた障害・記し忘れの候補・取り込み |
| 設定が無い時（`#unset`） | 「設定がありません」と設定の名 `CALLBOARD_FOUR_KEYS_URL` |

## `GET /graph/network` 相関図

メンバーたちの起動の関わりを、「期間の筋」の時のトンネル（3D）で表示する（AI-47。3.1.0 から。前は cytoscape の 2D の点と線）。奥行きが時刻で、手前が期間の終わり（今）、奥ほど古い。図は script と WebGL が無いと読めない（図の下のセッションの表と、選んだセッションの盤は、切っても読める。下の「セッションの表」）。

- 絞りは `label`・`from`・`to`（期間はどちらも 1 つだけ）と、選んだセッション `session`（下の「セッションの盤」）か課題 `task`（下の「課題の盤」）と、下の表の絞り（下の「セッションの表」）。`label` は重ねられるが、図は初めの 1 つだけで絞り（材料の道が 1 つだけを受けるため）、重ねた時はそう書く（表は、みなのラベルで絞る）。期間は「稼働した期間」（見出しは「稼働した期間（から）」「（まで）」）で、書かなければ直近 24 時間。すぐ選ぶ期間は、頭に「直近 24 時間」を足した 5 つ（ほかの 4 つは「期間の欄」と同じ）。form は空の欄も送るので、空の値は付けなかったのと同じにする。
- callboard は引数を確かめるだけで（誤りは、引数の名を書いた 400 の画面）、絵は描かない。同じ絞りの材料の道（下の `GET /api/network/lanes`）の URL を、絵の場所の `data-src` に置く（期間は日本時間の RFC 3339）。
- `static/network.js` が、その URL から材料を引き、束ねた 3D の library（下の「取り込んだ外の JavaScript」の network3d）で WebGL に描く。字は DOM の `textContent` でだけ置く（点に重ねた時の説明も、library の `nodeLabel`（`innerHTML` に入る）を使わず、自分の要素に置く）。
- 3D を描けない browser には、図の下のセッションの表（`#sessions`）を勧める字を表示する（4.2.0 から。4.0.0 から 4.1.1 までは、同じ絞りのセッションの一覧 `/actors/?…`。その前はタイムライン）。JavaScript を切った時は `<noscript>`、WebGL が無い時は script が文を出す。

| 物 | 描き方 |
|---|---|
| 奥行き | 時刻。手前（z = 0）が期間の終わり、奥（z = -1400）が期間の始め。目盛りの輪と日付・時刻の字（日本時間。間は期間の長さで替わる）。字は、手前の筋の名の字と重ならないよう、輪の上 75 に置く（5.3.0 から。前は 22） |
| 課題の筋 | 周りに等しく並ぶ細い案内の線（課題ごと。角は筋の始めの順）。課題のセッションの最初の登場から最後の停止まで伸びる。手前の端に課題の名（押すと、図の横にその課題の盤。下の「課題の盤」。5.3.0 までは、押すと課題の筋の画面 `/messages/tasks/<Key>` へ移った） |
| 筋の上のセッション | 1 つのセッション（役割の形。下の「セッションの形」）。置き場は、その筋の、最初の登場の時刻。メンバーは筋の上、Staff Engineer メンバーは少し外、ほかの役割は少し内。同じ筋・同じ役割の位置のセッションは、そこから 1 段（3）ずつ外へずらし、4 段を超えたら内へ折り返して畳む（0・1・2・3・2・1・0・…。セッションの多い筋が壁にならないように。段の幅の合計 9 は、役割の位置の間 14 より狭い） |
| セッションごとの帯 | 筋の上のセッションの、稼働した間（材料の `spans`）ごとの細い管。セッションの球の横の位置を、奥行きの時刻に沿って伸びる。停止の後にまた登場すれば切れる。色は役割の色（5.3.0 から。前は最新の model）、動いている帯（稼働中で、窓が今まで届いている）は緑、推しの幕引きで終わった帯は薄い。軸のセッションは帯を持たない（点だけ） |
| 真ん中の軸のセッション | 人（八面体）と、課題をまたぐセッション（TPM メンバー・Auditor・DevOps Engineer メンバー）。人は真ん中の上、DevOps Engineer メンバーは下、Auditor は人のさらに上 |
| セッションの色 | 役割（材料の `role`。5.3.0 から。t-ss4n。前は最新の model の系統）。TPM 黄 `#f0e442`・Software Engineer 空色 `#56b4e9`・Staff Engineer 橙 `#e69f00`・Tech Lead 赤紫 `#cc79a7`・DevOps Engineer 青緑 `#2bb58f`・Sustaining Engineer 砂 `#b8a27a`・Auditor 朱 `#e8603c`・人 白 `#f4f4f4`・役割の分からないセッション 灰 `#9aa1ad`（色の覚えにくい人にも分かれやすい Okabe–Ito の組が基）。色は `site.css` の `--r-tpm` などを読む。地がいつも暗いので、明るい色と暗い色で同じ値。止まったセッションは、古いほど暗い。動いているセッションも 0.7 倍に落とす（光の滲みで形が潰れないように。動いている印は緑の輪） |
| セッションの形 | 役割（5.3.0 から）。TPM 立方体・Software Engineer 球・Staff Engineer 三角錐・Tech Lead 六角の板・DevOps Engineer 柱・Sustaining Engineer 横の錠剤・Auditor 逆さの四角錐・人 八面体・役割の分からないセッション 球。色の近い組（Staff と Auditor、TPM と人など）も形で分かれる。球のほかは、面の向きの境に暗い角の線を引く（光を当てない絵でも形が分かる）。筋の上の止まったセッションの大きさは 4.5（前は 3.2） |
| 遠くの点 | カメラとの道のりが 700 を越えたら、形（角の線・輪も）を道のり ÷ 700 倍、2.5 倍まで大きく描く（描くたびに測る）。名の字は大きくしない |
| 線の色 | 起動した（`launched`）線は、起こした側のセッションの役割の色（5.3.0 から。前は、動いているセッションへの線が緑、ほかは青）。動いているセッションへの線は太く（1.6、ほかは 0.8）、粒子が流れる |
| 緑の輪と光 | 動いている（窓が今まで届いていて、今稼働中の）セッションと筋。名を浮かべる。光は three.js の UnrealBloomPass |
| 紫の線 | 引き継いだ（`continued`。/clear の交代・fork の分身） |

- 地はいつも暗い（光が映えるように。明るい画面でも）。
- 凡例は、役割ごとの印（形を真横から見た小さな SVG。色は `site.css` の `--r-*` を class で塗る。CSP は替えない）と名を並べる（5.3.0 から。前は model の色の丸）。
- カメラは、既定は横から。釦「横から」「正面から」「動いている課題へ」で動く。「動いている課題へ」は、筋の上の動いているセッション（軸のセッションは入れない）の真ん中へ、筋の外側の手前から寄り、どのセッションも縦と横の視野に収まる遠さまで引く（筋の上に動いているセッションが無ければ、軸の動いているセッションへ）。ドラッグで回し、ホイールで寄れる。セッションは動かせない（並べは callboard が決める）。
- セッションを押すと、図の横にそのセッションの盤を表示する（下の「セッションの盤」）。セッションにマウスを重ねると、名前・種類・役割（人は無し。5.3.0 から）・model · effort・状態を表示する。帯にマウスを重ねると、名前と、帯の初めと終わりの時刻（日本時間・秒まで。稼働中の帯は「（稼働中）」、過去の窓で窓の終わりの後も稼働している帯は「（… の後も稼働）」、推しで終わった帯は「停止（推し）」も）を表示し、押すとそのセッションの盤を表示する（帯は library の点でないので、script が光線を当てて見る）。
- 「表示する点を選ぶ」の model（短い名）と effort は、ページの中だけで、合わないセッションと、そのセッションに付く線と帯を隠す（聞き直さない）。
- 絵の下に、課題とセッションと線の数と、castlist が答えた時刻（日本時間）を書く。筋に乗らないセッションがあれば、その数を足す。期間に稼働したセッションがなければ、そう書く。材料を引けなければ「相関図を表示できません: 503 castlist に聞けません（…）」と書く。
- 束ねた library の力学の engine は既定の `d3` のまま（`ngraph` は `new Function` を使い、CSP が断る）。並べは計算で決めるので、力学は回さない。

### セッションの盤

相関図で選んだセッションの中身を、図の横（狭い画面では図の下）に表示する（t-q7bu。4.2.0 から）。中身（`templates/session_panel.html`・`crates/server/src/ui/session_panel.rs`。事実・起こした系譜・使用量・出来事）は、4.2.0 ではプロフィール（`/actors/{id}`）の本文と同じ部品で、5.0.0 でプロフィールの頁を消してからは、この盤だけが出す（前の道は、そのセッションを選んだ相関図へ送る。上の「前のセッションの一覧とプロフィール」）。callboard が castlist の API の 2 つの答え（セッション 1 つ `GetSession` と、起動した・引き継いだ線を辿った先 `GetSessionLineage`。上は人の起点まで、下は 1 段）から組んで、HTML で返す。

- 選んだセッションは URL の `session=<id>` が持つ。点か帯を押すと、script が URL に `session` と、描いた図の期間（`from`・`to`。既定の 24 時間でも明示する）を足して履歴に積み、盤を出す（頁は読み直さない）。戻る・進むで盤も替わる。図と表の絞りの form（隠した欄）と、「すぐ選ぶ期間」・表の次の頁・表の絞りを消す link は `session` を持ち回し、script が選び替える・閉じるたびに書き替える。無いセッションは持ち回さない（castlist に聞けなかった時は持ち回す）。選んでいる点をもう 1 度押しても、履歴は積まない。描き終える前に盤の中の link を押した時の期間は、材料の道（`data-src`）の物。
- 期間を書かずに `?session=<id>` で開くと、そのセッションの稼働した間から窓を決める: 終わりは、稼働中か退場が無ければ今、退場していれば最後の退場（今より後にはしない）。始めは最初の登場（無ければ登録）。窓は 24 時間から 7 日に収め、長ければ終わりから 7 日、短ければ終わりの 24 時間前から（登場が無く今は稼働していないセッションは、終わりが今になるので、登録が 7 日より前なら窓は今までの 7 日になり、図にそのセッションが出ないことがある）。決めた窓（秒に丸めた日本時間）を、材料の道と頭の link に明示する。
- 盤の中の、ほかのセッションへの link（起こした系譜）は `/graph/network?…&session=<id>`（今の絞りと期間のまま）。script は、修飾の鍵の無い左の押しを受け、頁を読み直さずに盤だけを替える。閉じる link は `session` を外した相関図。
- `GET /graph/network/session/{id}`: 盤の断片（`<aside id="session-panel">` だけ。頭の無い HTML）を返す。引数は相関図と同じ（盤の中の link と閉じる link に使う。script は今の頁の絞りをみな渡す）。script が `DOMParser` で読み、`data-i18n` を訳してから、盤の要素ごと差し替える（`innerHTML` は使わない）。セッションが無ければ 404、castlist に聞けなければ 503、引数の誤りは 400 で、どれも盤の中に文を書いた断片を返す。
- 相関図の頁（`?session=`）でも、盤の中身は同じ断片を埋める。セッションが無い・読めない時も、図はふつうに描き、盤に文を書く（頁は 200）。script が盤を引けなかった時（断片でない答え・つながらない）も、盤の所に訳を書いた盤を出す（前のセッションの盤は残さない）。

| 節 | 中身 |
|---|---|
| 頭 | 名前・種類（盤の見出し）・id・発行元（issuer）・登録した時刻 |
| 課題とメッセージ | 乗る課題とメッセージへの link（下。t-fg7q） |
| 今の状態 | 状態（稼働中・停止・停止（推し）と、最新の出来事の名）・最新の model と effort（指定・実際 と受け取った時刻）・最初の登場・最後の退場・時刻ずれの印 |
| ラベル | ラベルの全部（鍵の順） |
| 外部の id | 受け取った順の全部（履歴）。キーの物に「キー」、種類ごとの最新に「今」 |
| 起動した人 | 起動した（`launched`）・引き継がせた（`continued`）線を上り、人の起点までの鎖（起点から順）。両方あれば起動した方を辿る |
| 起動したセッション | このセッションが `launched` で起動したセッション |
| 引き継ぎ | `continued` で、このセッションに引き継がせたセッション（引き継ぎ元）と、このセッションから引き継いだセッション（引き継ぎ先） |
| model と effort の履歴 | 受け取った時刻・model・effort・指定 / 実際（`requested` / `observed`）。実際の値のうち、その前に最後に指定した値と model か effort が違う物に「食い違い」（castlist の監査の検索の `mismatch=true` と同じ決め方） |
| 使用量（直近 31 日） | そのセッションの額（main と subagent の計と、それぞれ）・API リクエストの数（subagent のリクエストの数）・最大の total input tokens（main）と、total input tokens の段々の線（下の「節「使用量」」） |
| 出来事 | 受け取った時刻・出来事の日本語の名（字に重ねると id）・理由（`detail.reason`）・きっかけ（`detail.source`）・ほかの `detail`（鍵の順の JSON の字）・送り手の時刻・時刻ずれの印 |

- 「課題とメッセージ」の節（t-fg7q）: 乗る筋は図と同じ決まり（`crates/server/src/ui/network_lanes.rs` の `place_of`。ラベル `tpm.key`・`tpm.subject` か名の決まりから Key）で引き、名簿の Key はラベル `tpm.key` を読む。
  - 筋に乗るセッション: 「課題 `<Key>`（課題の盤へ）」（`/graph/network?…&task=<Key>`。今の絞りと期間のまま。script は頁を読み直さずに課題の盤へ替える）・「メッセージの画面へ（課題の筋）」（`/messages/tasks/<Key>`）と、`tpm.key` があれば「このセッションの Key のメッセージ」（`/messages?key=<tpm.key>`）。
  - 真ん中の軸のセッション（人・TPM メンバー・Auditor・DevOps Engineer メンバー）: `tpm.key` があれば、送った（`/messages?from=<tpm.key>`）・受けた（`/messages?to=<tpm.key>`）の 2 つ。
  - 筋にも軸にも乗らず `tpm.key` だけあるセッションは、「このセッションの Key のメッセージ」だけ。課題も `tpm.key` も無ければ、節を出さない。
- 種類の印は、人（Product Manager）にだけ「人」。AI には何も出さない（セッションはほとんど AI なので）。
- 無い id と、id の形（小文字の UUID の字）でない物は、盤に「そのセッションは無い」と書く（断片の道は 404）。形でない物は、castlist に聞かない。
- castlist に聞けない時は、盤に訳（つながりません・時間内に答えがありません・`<状態>` が返りました・答えを読めません）を書く（断片の道は 503）。聞く先の URL と、castlist の誤りの字は出さない（記録に残る。[動かす](run.md) の「確かめる」）。
- 無い物は「ありません。」（起動した人が無い人の起点は「ありません（起点）。」）と書く。
- 盤の下に「表示した時刻」（castlist がセッションを読み始めた時刻）を書く。
- 2 つの答えは別々の読みなので、間に記録が足されると、片方にだけ出ることがある。名を引けないセッションは、id のまま出す。
- 「今の状態」の出来事の名と時刻ずれの印は、辿った先の自分の行の欄（`presence`・`skewed`。castlist 1.1.0 から）から読む（表の行と同じ値）。

#### 節「使用量」

castlist の `ListUsage` を、セッションの 2 つの問いと一緒に、3 つ目として聞く（`sessionId` で、そのセッションの行だけ。期間は、今を時の境に切り上げた時刻までの 31 日）。

- **3 つ目が落ちても、盤は出す**: 数の問いが落ちた時（castlist が 2.1.0 より古い 404・503・時間切れ）は、この節だけを「数を読めません（訳）。」にする。セッションの 2 つの問いのどちらかが落ちた時は、今までどおり盤ごと「そのセッションは無い」か、聞けない訳（断片の道は 404 か 503）。
- 行が無ければ「この 31 日に、数の記録はありません。」。
- **total input tokens の段々の線**: 横は時刻（日本時間。目盛りの決め方は `crates/server/src/ui/ticks.rs`。前はタイムラインと共有）、縦は total input tokens。1 時間（UTC の時。行の区間の終わりの時刻 `toAt` で決める）ごとの、main の API リクエストの最大の total input tokens を、その時の初めから終わりまでの横の線にし、続く時は縦の線でつなぐ。記録の無い時は線を切る。200k に横の点線（縦の目盛りは、いつも 200k を含める）。横の幅は、数の記録の在る時の内だけ（その外の圧縮の印は描かない）。時にマウスを重ねると、時と値。横の範囲は、記録の在る初めの時から終わりの時まで（圧縮の印がその外なら、印まで延ばす）。main の API リクエストが無ければ、線の図は出さない。
- **圧縮の印**: このセッションの出来事のうち、期間の内の要約（`compacted`）の受け取った時刻に、縦の点線。マウスを重ねると、出来事の名と時刻と、`detail` に `preTokens`・`postTokens` が在れば「（180k → 30k）」の形で要約の前と後のトークン（Claude Code が付けた別の数なので、total input tokens とは呼ばない）。出来事は、盤がもう読んでいる `GetSession` の答えから取る。
- **図の作り**: サーバーで座標を出し、template が `<svg>` の中に `rect`・`line`・`path`・`text` を並べる（script は使わない）。座標の計算（縦の目盛り・段々の線の path）は `crates/server/src/ui/usage_chart.rs`（外に触らない純な計算で、単体の試験を持つ）、SVG は `templates/macros.html` の `chart`。幅 720 px・高さ 220 px の決まった大きさ（左に 64 px の縦の目盛りの字、下に 28 px の横の目盛りの字）。狭い画面では、図ごと横に送る。縦の目盛りは 0 から、1・2・5 × 10 の冪の刻みで 4 つほど（10k より細かくしない。字は「100k」）。字は SVG の `text`、図に `role="img"` と `aria-label`、マウスを重ねた時の字は `<title>`。線の色は `site.css` の `--chart-main`（model の色 `--m-opus` を借りるので、明るい色と暗い色の両方で替わる。点線は `--warn`）。CSP は替えない（`style=""` を使わない）。

### 課題の盤

相関図で筋の課題の名（手前の端）を押すと、その課題の、図の期間の中の動きとメッセージの数を、セッションの盤と同じ所に表示する（t-fg7q。5.4.0 から。前は課題の筋の画面へ移った）。盤は 1 つで、セッションの盤と入れ替わる。中身は `templates/task_panel.html`・`crates/server/src/ui/task_panel.rs`。

| 節 | 中身 |
|---|---|
| 頭 | 「選んだ課題」・Key（盤の見出し）・閉じる |
| link | 「メッセージの画面へ（課題の筋）」（`/messages/tasks/<Key>`）。メッセージの記録が 1 通も無ければ出さない |
| 課題の筋 | 筋の始め・終わり（筋のセッションが稼働中なら「稼働中」）。期間に筋が無ければ「この期間に、この課題のセッションはありません」 |
| メッセージ | 通数・往復・返事待ち・最後のメッセージの時刻。数え方は課題の筋の画面の頭と同じ（`<Key>` と `<Key>.*` の記録を、みなの project で。往復と返事待ちは `crates/server/src/ui/exchanges.rs`）。古い課題で記録の一部だけを読んだ時は、課題の筋の画面と同じ断りを書く。記録が無ければ「メッセージの記録はありません」 |
| 筋のセッション | 筋に乗るセッションを登場の順に: 名（そのセッションを選んだ相関図への link。script は盤だけを替える）・役割（図の凡例と同じ名）・状態 |

- 選んだ課題は URL の `task=<Key>` が持つ。持ち回しと履歴は `session` と同じ（上の「セッションの盤」）。盤は 1 つなので、`session` と `task` の両方を書いた URL はセッションの盤を出し、`task` は持ち回さない。形の違う Key（課題の筋の画面と同じ決まり）は持ち回さない。
- 期間は図と同じ（書かなければ直近 24 時間。セッションの盤と違い、課題から期間を決めない）。図の label も同じ物で絞る。
- 筋は、図の材料の道と同じ読み（castlist の `ListSessions` を、稼働した期間で。頁の上限も同じ）と同じ決まりで組み、Key の大小をそろえて探す（`?task=ai-47` と `?task=AI-47` は同じ盤）。見出しと link の Key は、図の課題の名と同じ字（ラベルから取った字を先に使う）。人と帯のための `GetTimeline` は読まない。期間のセッションを読み切れない時は「読み切れていません」と書く。
- メッセージは、見出しの Key の字のまま pagetray に聞く（記録の Key は字のまま比べるので、名の決まりだけから取った小文字の Key では、記録が在っても「メッセージの記録はありません」になる）。castlist と pagetray には並べて聞く。
- `GET /graph/network/task/{key}`: 盤の断片を返す（セッションの盤の断片と同じ形で、枠の `data-task` が Key）。引数は相関図と同じ。盤が在れば 200、形の違う Key は「その課題はありません」で 404、castlist に聞けなければ訳を書いて 503、引数の誤りは 400。pagetray に聞けない・断られた時は、メッセージの節に「メッセージの記録を読めません: <訳>」と書き、ほかの節は出す（200）。
- 盤の下に「表示した時刻」（castlist がセッションを読み始めた時刻）を書く。

### セッションの表

相関図の下（`<section id="sessions">`）に、図と同じラベルと同じ「稼働した期間」で絞ったセッションを、最初の登場の新しい順に表で出す（t-q7bu。4.2.0 から）。表（`templates/session_table.html`・`crates/server/src/ui/session_table.rs`。列・額の列・次の頁）は、4.2.0 ではセッションの一覧（`/actors/`）と同じ部品で、5.0.0 で一覧の頁を消してからは、この表だけが出す（前の道は、この表へ送る。上の「前のセッションの一覧とプロフィール」）。callboard が castlist の `ListSessions` に 1 度聞いて組む。script も WebGL も使わない。

| 列 | 中身 |
|---|---|
| 名前 | そのセッションを選んだ相関図への link（下） |
| 種類 | 人（Product Manager）にだけ「人」。AI には何も出さない（セッションはほとんど AI なので） |
| 状態 | 稼働中・停止（推しの幕引きで停止した者は「停止（推し）」）と、状態を替える出来事の最新（日本語の名） |
| 課題の Key・役割 | ラベル `tpm.key`・`tpm.role` |
| model · effort | 最新の model と effort |
| 最初の登場・最後の退場 | 受け取った時刻 |
| 時刻ずれ | セッション・出来事・model と effort のどれかに、送り手の時計がずれた行がある |
| 額・最大の total input tokens | 表の期間の、そのセッションの額（main と subagent の計）と、最大の total input tokens（main の API リクエスト）。数の無いセッションは「—」（下の「額の列」） |

絞り込みは、castlist の監査の検索 `ListSessions`（`GET /api/sessions`）と同じ条件を、画面の引数の名（snake_case。`launchedBy` は `launched_by`、`maxResults` は `limit`、`nextToken` は `after`）で URL に置く。引数は callboard が確かめ（`crates/server/src/ui/session_table.rs`・`ui/params.rs`）、確かめた物を castlist の API に渡す（稼働した期間は、図の `from`・`to` を `activeFrom`・`activeTo` にして渡す）。表の form には `label`（2 つ目から。何度でも）・`active`（状態: すべて・稼働中・停止）・`kind`（種類: すべて・人。人を探す道として残す。AI だけに絞る選び肢は無いが、URL の `kind=ai` は今と同じく AI だけに絞る）・`model`・`effort`・`skewed`（時刻ずれあり）の欄がある。ほかの引数（`binding`・`at`・`launched_by`・`sort`・`order`・`limit`）も URL に書けば効き、form を送り直しても残る。

- 絞りは前の一覧と同じ名（`label`・`binding`・`at`・`kind`・`model`・`effort`・`active`・`launched_by`・`skewed`・`sort`・`order`・`limit`・`after`）で、期間だけが相関図の `from`・`to`（書かなければ直近 24 時間。5.0.0 から、前の一覧の既定（条件が無ければ「この 7 日に稼働したセッション」）と、そう書く注は無い。`?session=` で開いた時は、そのセッションから決めた窓）。表の絞りの form は、期間と選んだセッションと、図の絞りの初めの `label` を隠した欄で持ち（初めの `label` は図の form で替える。表の欄は 2 つ目からの `label`）、`/graph/network#sessions` へ送る。消す link は、図の絞りと選んだセッションを残して表の絞りを外す。図の form も、表の絞りを隠した欄で持つ（次の頁の `after` は、どちらの form も落とす）。
- 名の link は、今の絞りと期間のまま、そのセッションを選んだ相関図（`/graph/network?…&session=<id>`）。script は、修飾の鍵の無い左の押しを受け、頁を読み直さずに盤を出して図の所へ戻る（WebGL が無くても同じ）。
- 次の頁の link は `/graph/network?…&after=<印>#sessions`（選んだセッションも持ち回す）。
- 頁は、表を castlist から引いてから返す。待つのは 2 秒まで（`?session=` で開いた時は盤を先に引くので、盤と合わせて 4 秒まで。callboard 自身の時間切れ 5 秒より先に返す）。castlist に聞けない・時間内に答えが無い時も、頁は 200 で出し、表の所に訳を書く（図の材料は、別の道で引く）。
- 絞り込みは、すべての条件に合うセッションを表示する（AND）。
- form は空の欄も送るので、空の値は付けなかったのと同じにする。
- `order` が無ければ `desc`（新しい順）、`limit` が無ければ 100。
- 引数の誤り（知らない名・1 つだけの名の重なり・読めない値・崩れた `after`）は、引数の名を書いた 400 の画面（期間の欄の読めない値だけは、[期間の欄](#期間の欄)の字）。castlist には聞かない。
- 行の「状態」の横の出来事の名と、「時刻ずれ」の印は、castlist 1.1.0 で足した欄（`presence`・`skewed`）から出す。

#### 額の列

表の行の「額」と「最大の total input tokens」は、castlist の `ListUsage`（castlist 2.1.0 から）を 1 度（頁はみな引く）聞いて、callboard がセッションごとに足した物。表の問い（`ListSessions`）と一緒に聞く。

- **期間**: 表の期間（図の `from`・`to`）を、[使用量](#get-usage-使用量)と同じく時の境に揃えた物。ラベル（`label`）も同じ物で絞る。表の下に、揃えた期間を書く。
- **中身**: 額は main と subagent の API リクエストの計。最大の total input tokens は main の API リクエストだけ（同じ時の行が 2 つ以上あれば、大きい方）。数の行の無いセッションは「—」。
- 揃えた期間が 31 日を越える時は、castlist に数を聞かずに列を「—」にし、表の下に 1 行の注を書く。終わりが始めより後でない期間も、数は聞かない。
- 数を聞けない時（castlist が 2.1.0 より古い 404・503・時間切れ）と、記録が多すぎて全部を読めなかった時は、列を「—」にし、表の下に訳を書く。**表そのものは、今までどおり出す**。
- **表を遅らせない**: 表は人がいちばん開く所なので、数は 1 秒だけ待つ（使用量の画面とセッションの盤は、castlist の口の期限のまま）。過ぎたら列を「—」にし、「時間内に読めませんでした」と書く。
- 表の下の注は「額を数えた期間」と、揃えた期間の日時。
- 並べ替え（`sort`）は castlist の一覧の作りに依るので、額では並べない。

### `GET /api/network/lanes` 期間の筋の材料

相関図を「期間の筋」（3D の時のトンネル。AI-47）にするための材料を、callboard が castlist から組んで返す道（JSON）。並べ方の計算は純な関数（`crates/server/src/ui/network_lanes.rs`。セッションごとの帯の決め方は `crates/server/src/ui/presence.rs`。前のタイムラインの決め方を移した物）で、描くのは script。

- 引数: `label`（`鍵:値`）・`from`・`to`（稼働した期間の窓。RFC 3339 か、画面の日時の欄の形）。期間を書かなければ直近 24 時間。`from` だけなら今まで（24 時間に満たなければ `from` から 24 時間）、`to` だけなら `to` の 24 時間前から。`from` が `to` より後なら 400（`network.errors.notAfter`）、24 時間の足し引きが扱える時刻（9999 年まで）を越えれば 400（`network.errors.range`）。
- セッション: castlist の `ListSessions` を `activeFrom`・`activeTo`（最初の登場から最後の退場まで、退場が無ければ今まで、が窓に掛かるセッション）で、1000 ずつ頁をみな引く（10 頁まで。越えたら `truncated` が真）。castlist の稼働の窓は、稼働中のセッションを先の窓（今より後）にも入れるので、稼働した間（稼働中なら今まで）が窓に掛からないセッションは落とす。人のセッションは、登場の出来事を持たないと稼働の窓に入らないので、下の `GetTimeline` が線の端として返す点（`kind` が `human`）のうち、期間に稼働したセッションと線で結ばれた人だけを足す。
- 置き場: 人と、課題をまたぐセッション（ラベル `tpm.role` が `tpm`・`auditor`・`devops-engineer`）は真ん中の軸（`axis`）。ほかのセッションは、課題の Key（ラベル `tpm.subject`、無ければ `tpm.key`）の筋（`lane`）。Staff Engineer メンバーのセッションは `tpm.subject`（親の課題）を持つので、メンバーと同じ筋に入る。ラベルの無いセッションだけ、名の決まり `<Key>-<役>.<番号>` を控えに使う。Key も役割も取れないセッションは、数（`unplaced`）だけを返す。
- 筋: 期間に稼働したセッションを 1 人でも持つ課題。Key の大小はそろえて 1 つにまとめ（名の決まりから取った `ai-47` とラベルの `AI-47`）、見せる字はラベルの物を先に使う。`tpm.subject` の無い前の版のセッションの `tpm.key`（`t-m4pw.staff`）は `.` の前を取る。始めと終わりは、その課題のセッションの最初の登場と最後の退場（稼働中のセッションがあれば今）で、終わりは窓の終わりで切る。筋は始めの順（同じなら Key の字の順）。
- セッションごとの帯（筋のセッションの `spans`）: 下の `GetTimeline` の、そのセッションの出来事から、前のタイムラインと同じ決め方で作る（登場・再登場・分身で始まり、交代・退場・幕引きで終わる。居る間の登場と居ない間の退場は何もしない）。停止の後にまた来れば帯は別。終わりの無い帯は今まで（セッションが今は止まっていれば最後の退場まで）で、セッションが稼働中なら `open` が真。推しの幕引き（`closed` で `inferred`）で終わった帯は `inferred` が真。窓の外の帯は落とし、窓の端で切る。GetTimeline の出来事は、点のセッション（窓に登録された組と、組に触れる線の向こうの端）の出来事の全部で、窓で切られない。点に無い筋のセッション（線と出来事を引く窓の始めより前に登録され、窓の中のセッションと線で結ばれないセッション）は出来事が無く、最初の登場から最後の退場まで（稼働中なら今まで）の 1 本。軸のセッションの `spans` は空。
- 「動いている」（筋とセッションの `live`）は、窓が今まで届いていて（窓の終わりが今かそれより後）、セッションが今稼働中の時だけ。過去の窓では、今稼働中のセッションも光らない（セッションの `present` は今の状態のまま）。
- 線と出来事: castlist の `GetTimeline` を、筋に置くセッションの最も古い登録から期間の終わりまで（登録の窓）引く。ただし窓の始めは、期間の始めの 7 日前より前にしない（GetTimeline は頁を分けないので、何週も前に登録され、まだ動いているセッションが 1 つ在っても、窓に登録される組が延びないように。2026-12-04 の記録の全部（14 日）で答えは 988 KB・0.05 秒）。答えの大きさは、点のセッション（組に触れる線の向こうの端も）の出来事と model の行の全部でも決まるので、何週も動く軸のセッション（TPM メンバーなど）が窓の中のセッションを起こしていれば、そのセッションの歴史の分は延びる。両端が答えのセッションに在る線だけを、種類（`launched` 起こした・`continued` 後を継いだ）ごと返す。GetTimeline は、窓に登録されたセッションに触れる線を返すので、窓の始めより後に登録された筋のセッションの線はみな拾える。拾えないのは、どちらの端も窓の始めより前に登録されたセッション（軸のセッションどうし・期間の 7 日より前に登録された筋のセッションとその起こし手など）の線。
- 目盛り（`ticks`。日本時間の切りのよい時刻）の間（`step`）は、期間の長さで替える: 2 時間まで 15 分・2 日まで 3 時間・14 日まで 1 日・それより長ければ 7 日。
- 時刻はみな UNIX の時からのミリ秒。答えの形: `{"asOf","now","window":{"from","to"},"step","ticks":[…],"lanes":[{"key","start","end","live","sessions":[id…]}],"sessions":[{"id","name","kind","role","lane","axis","model","effort","present","live","inferred","start","end","spans":[{"start","end","open","inferred"}…]}],"edges":[{"id","type","from","to"}],"unplaced","truncated"}`。
- 引数の誤りは 400 `ValidationException`、castlist に聞けなければ 503 `Unavailable`（どちらも `code`・`values` の付いた誤りの JSON）。

### 取り込んだ外の JavaScript

- [i18next](https://www.i18next.com/) 27.2.9（MIT）。画面の字を言語ごとに差し替える（AI-50）。npm の tarball の `package/dist/umd/i18next.min.js` を、そのまま `static/vendor/i18next-27.2.9.min.js` に置く。license の写しは `static/vendor/i18next-LICENSE`。
- callboard が binary に埋め込んで配る（CDN からは読まない）。license の写しも埋め込み、`/licenses/i18next-LICENSE` で返す（i18next の min.js は頭に許しの文を持たないため。どの画面の足にも link がある。image の `/licenses` にも同じ file を置く）。出どころの記録は `static/vendor/SOURCES.md`（package ごとに 1 節）。cytoscape（3.0.0 まで相関図が使った）は 3.1.0 で外した。`ci/check-vendor.sh`（CI の job `test`）が、節ごとに、npm の registry の物と、commit した file とを突き合わせる（package ごとに書き替えた写しを当てること・2 つ目の節の壊れた記録を当てること・表を書き損じた節を当てることも、落ちた訳まで CI で見る）。表を書き損じた節・同じ package の節が 2 つ・どの節にも名指されない `static/vendor/` の file も落とす。

- **束ねた network3d**（AI-47）。相関図の 3D の図に使う library（[3d-force-graph](https://github.com/vasturiano/3d-force-graph) 1.80.3・[three.js](https://threejs.org/) 0.187.0・three-spritetext 1.10.0 と、three の UnrealBloomPass）を、`vendor/network3d/` で esbuild を使って 1 つの file に束ね、`static/vendor/network3d.min.js` に置く（引く package も入れて 36。MIT・ISC・BSD-3-Clause と、dompurify の「MPL-2.0 OR Apache-2.0」の Apache-2.0）。許しの文はみな `static/vendor/network3d-LICENSES.txt` に並べ、`/licenses/network3d-LICENSES.txt` で返す（足にも link。image の `/licenses` にも置く）。
  - library が読んだ時に `<style>` を差し込む所（3d-force-graph・three-render-objects・float-tooltip）は、CSP（`style-src 'self'`）が断るので、束ねる時に差し込みを消し、その決まりを `static/vendor/network3d.css` に抜き出して callboard が配る。
  - 束ねた物には ngraph の `new Function` も入るが、使うのは 3d-force-graph の力学の engine を `ngraph` にした時だけ。画面の CSP（`script-src 'self'`）が断るので、engine は既定の `d3` のままにする。
  - npm の 1 file をそのまま取り込んだ物でないので、`SOURCES.md` に節を置かない。`ci/check-bundle.sh`（CI の job `test`）が、`vendor/network3d/` の lock から一時の folder に入れ直して束ね直し、commit した 3 つ（`vendor/network3d/OUTPUTS`）と byte で同じかを見る（1 字書き替えた写しを当てること・lock の integrity を壊した記録を当てることも、落ちた訳まで CI で見る）。名は版で替えず、画面は `?v=<中身の写しの頭>` を付けて読む。版の上げ方は [`vendor/network3d/README.md`](https://github.com/uraitakahito/callboard/blob/main/vendor/network3d/README.md)。

版の上げ方（npm の 1 file をそのまま取り込んだ物。今は i18next）:

1. 新しい版が npm の `latest` で、公開から 2 日たっていることを見る（`curl -s https://registry.npmjs.org/<名> | jq '."dist-tags", .time["<版>"]'`）。
2. 空の folder で tarball を落とし、SOURCES.md の節の `path` の file を `static/vendor/<名>-<版>.min.js` に、`package/LICENSE` を `static/vendor/<名>-LICENSE` に写す。古い版の file は消す。
3. `static/vendor/SOURCES.md` のその節の version・tarball・integrity・file・sha256 を書き替える。
4. 版の入った path を替える: `crates/server/src/ui/i18n.rs` の `I18NEXT_…`、試験（`crates/server/tests/i18n.rs`）、`ci/smoke-image.sh`。
5. `ci/check-vendor.sh`・`cargo test --locked`・`cd e2e && pnpm test`（console の誤りと CSP の違反が 0 か）を流す。

## 出来事の名

id は英語のまま（castlist の API）。名は画面だけで、字は訳の file（`static/locales/ja.json`・`en.json`）の `events` の 1 か所に置く（id と鍵の組は `crates/server/src/ui/session_panel.rs` の `EVENT_NAMES`）。知らない id は、id のまま出す。

| id | 名 |
|---|---|
| `entered` | 登場 |
| `reentered` | 再登場 |
| `forked` | 分身 |
| `compacted` | 要約 |
| `cleared` | 交代 |
| `exited` | 退場 |
| `closed` | 幕引き |
| `reported_in` | 名乗り |
| `model_unreadable` | model 不明 |
| `retracted` | 取り消し |

## 画面の字の言語

画面の字は、日本語と英語で出す（AI-34・AI-50）。字は `static/locales/ja.json`・`en.json`（[i18next](https://www.i18next.com/) の JSON v4）の 1 か所に置き、画面は鍵で引く。

- **サーバーは日本語の字だけを組む。** 英語の字は組まない（英語の字は、ブラウザーが同じ鍵と値で組む）。 template は字を書く要素に鍵を付け（`<a href="/graph/network" data-i18n="nav.network">{{ "nav.network"|t }}</a>`）、filter `t`（`crates/server/src/ui/i18n.rs`）が `ja.json` から日本語の字を引く。JavaScript を切っても日本語で読め、日本語の人には開いた時の字の空きが無い。属性は `data-i18n-attr="aria-label:<鍵>;title:<鍵>"`、差し込む値は `data-i18n-options='{"n":3}'`。
- **英語はブラウザーで差し替える。** どの画面も `<head>` で、取り込んだ i18next・`/static/locales/ja.js`・`/static/locales/en.js`・`/static/i18n.js` の順に、`defer` を付けずに読む。訳の中身を同期の script で読むので、i18next は同期で起き、本文の script は起きた時から `window.callboardT(鍵, 値)` で字を引ける。
- **言語の選び**: cookie `callboard-lang`（`ja` か `en` のほかの値は無い物とみなす）→ ブラウザーの言語の並びの初めの 1 つ（`en-US` は `en` に寄せる）→ 日本語。`ja`・`en` のほかは日本語。頭の帯の右の「日本語 / English」で選び直せ、選んだ物は cookie（1 年・`SameSite=Lax`）に残る。切り替えは JavaScript が出す（JavaScript が無い時は出さない）。選んだ言語の訳が届かなければ日本語のまま。i18next が届かない時も日本語のままで、`callboardT` は日本語の字を返す（本文の script が止まらないように、`i18n.js` が i18next を起こす前に出す仮の物。`{{名}}` に値を入れるだけ）。
- **呼ぶ先に頼む言語**: castlist・pagetray が断った訳の字（誤りの `message`）は、呼ぶ先が言語を見て文にする（castlist 2.2.0・pagetray 2.1.0 から。それより前の版は、頭を読まずに日本語で返す）。callboard のサーバーは、画面の言語を上の「言語の選び」と同じ順（cookie `callboard-lang` → browser の `Accept-Language` の初めの 1 つ → 日本語。重み `;q=` は見ない）で決め、呼ぶ先へのどの頼みにも `Accept-Language: ja` か `Accept-Language: en` を付ける（`crates/server/src/lang.rs`。付ける所は `upstream.rs` の `ask`（相関図の材料の道の ListSessions・GetTimeline もこれ）と、手で組む頼み: file を上げる中継）。browser の header の字は、そのままでは渡さない。新着の知らせの中継（SSE）は、訳の字を運ばないので付けない。callboard は、ここでも英語を組まない（呼ぶ先の字を、値 `detail` として運ぶだけ）。JavaScript を切った英語の browser と、英語の訳（`/static/locales/en.js`）が届かなかった英語の browser では、日本語の画面に、呼ぶ先の英語の訳が入ることがある（サーバーは、browser が日本語に戻したことを知れない）。
- **英語の時**: `<head>` の内に `<html>` へ `i18n-wait` を付けて本文を隠し、読み終えたら `[data-i18n]` と `[data-i18n-attr]` を差し替え、`lang="en"` にして外す。差し替えは `textContent` と属性でだけする（`innerHTML` は使わない）。途中で止まっても、`site.css` の守り（CSS だけで効く）が 1.5 秒で本文を日本語のまま見せる。
- **JavaScript の決まり**: 新着で server の HTML を読み直す script は、比べと差し替えの前に `window.callboardLocalize(読み直した木)` で訳す。JavaScript は、起きた時に DOM の字を読まない（本文の終わりの script は差し替えより先に動くので、日本語を取る）。字は `callboardT` で引く。
- **鍵を付ける要素の決まり**: `data-i18n` は、子の要素を持たない要素にだけ付ける（英語の時は字を丸ごと替えるので、子の link・強め・数の要素は消える）。字の中に link や時刻がある文は、その前と後で鍵を分け、それぞれを `<span>` に入れる。
- **Rust が組む字**: Rust（`crates/server/src/`）は、画面に出す字を日本語で返さず、鍵と値（`ui/i18n.rs` の `Text`）で返す。`Text` を `{{ x }}` で書くと日本語の字、`{{ x.attrs()|safe }}` でその要素の `data-i18n`（と `data-i18n-options`）、属性の字は `x.attr("title")`。英語は、ブラウザーが同じ鍵と値で組む。時・日のように言語で替わる単位は、値に入れずに鍵を分ける（`thread.duration.minutes`・`.hours`）。鍵の無い字（数・時刻・記録の値）は `Text::plain` で、鍵を付けない。
- **入れ子の字と名の並び**: ほかの字の中に入れる字（「castlist に聞けません（つながりません）」の「つながりません」）は、鍵と値のまま `data-i18n-options` に `{"why":{"$t":"upstream.unreachable"}}`（値があれば `{"$t":"<鍵>","values":{…}}`。入れ子の中の入れ子も同じ）で書く（`Text::with_text`）。名の並びは `{"$join":["ai","human"],"sep":"common.listSep"}`（`Text::with_list`）。サーバーは日本語で組み（区切りは「・」）、`i18n.js` は i18next に渡す前に、値の中の `$t`・`$join` を今の言語で先に組む（`callboardT(鍵, 値)` も同じ）。`$t` は値の側にだけ置き、訳の file には `$t(…)` を書かない。
- **トークンの数**: 値は数の部分だけ（`common.tokens` の `k`（千の数。3 桁ごとに `,`））で、形は訳の file に置く（日本語も英語も「{{k}}k」。日本語の画面でも「万」は使わない。Product Manager の言葉。t-rhtq）。段の幅などは、この字を入れ子で入れる。
- **誤りの JSON**: callboard が返す誤りの答え（守りの層・file を上げる道・相関図の材料の道）は、`message`（日本語の字。今までのまま）に、`code`（その字の鍵）と `values`（差し込む値）を足す。ブラウザーは `callboardT(code, values)` で選んだ言語の字を組む（今はページの一覧の、上げられなかった訳と、相関図の、点と線を引けなかった訳。`code` の無い本文は `message` のまま出す）。castlist・pagetray が断った答えを運ぶ時は、`code` を型の名（`X-Amzn-Errortype`。`#` の前と `:` の後は落として比べる）の鍵（`errors.kind.unsupportedMediaType` など）にし、呼ぶ先の訳（`message`、無ければ `error`）を `values` の `detail` に入れる（日本語の字は `{{detail}}` で呼ぶ先の訳のまま。英語は型ごとの決まった字に、呼ぶ先の訳を「（…）」で添える）。`code` は callboard が付けた物だけを信じ、呼ぶ先の本文に `code` があれば `upstreamCode` に移す（訳の無い本文でも移す）。訳の無い本文には `code`・`values` を足さない。
- **区切りの記号**: 字の間の区切りの記号（「 ・ 」「 · 」と、全角の括弧「（…）」）は、題（`<title>`）のほかは、鍵にせず記号のまま template と字に残す（英語の時も同じ記号。題だけは、鍵の字に「 ・ callboard」「 · callboard」まで入れる）。
- **訳の file の決まり**: 差し込みは `{{名}}` だけ（サーバーとブラウザーで字が食い違わないように。`$t(…)`・`{{n, number}}` は使わない）。数で言い分ける英語は `<鍵>_one`・`<鍵>_other`（日本語は `<鍵>_other` だけ。値の名は `count`）。`data-i18n-options` で数になるのは、数の型で渡した値だけ（字の `007` は字のまま）。`ja.json` と `en.json` は同じ鍵を持つ。画面に書いた鍵と、template と Rust の source に書いた鍵は、みな `ja.json` にある。どれも試験（`crates/server/tests/i18n.rs`・`e2e/tests/i18n.spec.ts`）が見る。画面の字の決まり（`ci/check-wording.sh`）は `ja.json` も見る。

### 訳語

英語の画面の字は、次の訳語にそろえる（`static/locales/en.json`）。

| 日本語 | 英語 |
|---|---|
| セッション | Session（並びは Sessions） |
| ラベル | Label |
| 稼働中・停止・停止（推し） | Running・Stopped・Stopped (inferred) |
| 人 | Human |
| 相関図 | Network |
| 使用量・額 | Usage・Cost |
| 時刻ずれ | Clock skew |
| 絞り込み | Filters |
| ページの置き場・メッセージの記録 | Page store・Message log |
| 返事待ち・レビュー待ち | Awaiting reply・Awaiting review |
| 届いた | Delivered |
| 課題・役割 | Issue・Role |
| 文脈・要約 | Context・Compaction |
| total input tokens（訳さない。最大・中央は「最大の total input tokens」「total input tokens の中央」） | total input tokens（Max total input tokens・Median total input tokens） |
| API リクエスト（見出しでは「リクエスト」） | API requests（見出しでは Requests） |
| 要約の前と後のトークン | Tokens before / after compaction |

### 言語を足す・字を足す

- **字を足す**: `ja.json` と `en.json` に同じ鍵を足し、template には `data-i18n` と `{{ "<鍵>"|t }}`、Rust には `Text::new("<鍵>")`、JavaScript には `callboardT("<鍵>")` で書く。鍵が片方にしか無い・画面に書いた鍵が無い・差し込みの形が違う、は試験が落とす。
- **言語を足す**: 今の作りでは、言語を名指す所が次のようにあり、どれにも 1 つずつ足す（サーバーが書く字は日本語のまま替えない。言語の並び 1 つから回す形にするのは、まだ）。
  1. `static/locales/<言語>.json`（`ja.json` と同じ鍵）。
  2. Rust: `crates/server/src/ui/i18n.rs` に `<言語>` の JSON と、配る script（`<言語>_JS`）と `?v=` の付いた path（`<言語>_JS_HREF`）を足し、`crates/server/src/ui.rs` に配る関数と route（`/static/locales/<言語>.js`）を足す。
  3. `templates/base.html`: `<head>` の訳の script と、言語の切り替えの釦。
  4. `static/i18n.js`: `LANGS` に足し、`pick()`（今はブラウザーの言語が `en` かだけを見る）をその言語も選ぶ形にし、`i18next.init` の `resources` に足す。
  5. 試験と smoke: `crates/server/tests/common/mod.rs` の `without_i18n_scripts`（head の script の並び）、`crates/server/tests/i18n.rs`（鍵のそろいと配る道。今は `ja`・`en` だけを比べる）、`ci/smoke-image.sh` の `i18n_scripts`、`e2e/tests/i18n.spec.ts`。

## 配る file

| 道 | 中身 |
|---|---|
| `GET /static/site.css` | 画面の CSS（`text/css`） |
| `GET /static/network.js` | 相関図の script（`application/javascript`） |
| `GET /static/vendor/i18next-27.2.9.min.js` | 取り込んだ i18next（画面の字の言語） |
| `GET /static/locales/ja.js`・`GET /static/locales/en.js` | 日本語と英語の字（`static/locales/{ja,en}.json` を script に包んだ物。`application/javascript`） |
| `GET /static/i18n.js` | 画面の字を差し替える script |
| `GET /static/icon.svg` | browser の tab に出す印（`image/svg+xml`） |
| `GET /static/vendor/network3d.min.js`・`GET /static/vendor/network3d.css` | 束ねた 3D の library と、その CSS（相関図。`vendor/network3d/`） |
| `GET /licenses/i18next-LICENSE`・`GET /licenses/network3d-LICENSES.txt` | 取り込んだ script の許しの文（`static/vendor/` の写し。`text/plain`） |

どれも binary に埋め込む。画面は CSS と script を `?v=<中身の写しの頭>` を付けて読み、取り込んだ i18next は版が path に入り、束ねた network3d（script と CSS）は `?v=` を付けて読むので、中身が替われば browser は読み直す。長く持たせてよい（`Cache-Control: public, max-age=31536000, immutable`）。印と許しの文は 1 日。

## `GET /messages` メッセージの一覧

AI のメンバーどうしのメッセージ（roster が配る）の記録を、送った時刻の新しい順に表示する。pagetray の `/messages` を移した物で、記録は pagetray の API（`ListMessages` と、絞り込みの候補と件数の `GetMessageFacets`。pagetray 1.2.0 から）で読む。callboard は見せるだけ（状態は、pagetray が残した字を、画面の字にして出す）。

- **操作の帯**: 「メッセージの記録」（条件の無い一覧へ）・「課題ごと」（課題の一覧 `/messages/tasks` へ）・「ページ」（ページの一覧へ）・「まだ届いていない n 件」（押すと、ほかの絞り込みを外して、まだ届いていない物だけに絞る。0 件なら出さない。tab の題にも出す）・「絞り込みを外す」（絞っている時だけ）・新着の印。幅が狭い時（900px 以下。列が縦に並び、画面全体を送る）も、帯は画面の頭に留まり、下へ送っている間も新着の印が見える（AI-67）。
- **絞り込みの列**: 状態・受け手・送り手・Key・project の候補と件数。件数は、絞りに関わらず置き場の全部。押すと今の条件に重ね、選んである候補をもう 1 度押すと外す。条件は URL に出る（`project`・`key`・`to`・`from`・`state`）。受け手・送り手・Key の候補は 100 件まで（今絞っている値は、その外でも出す）。
- **行**: 送った時刻・Key（押すと、その課題の筋 `/messages/tasks/<Key>` へ。下の「課題の筋」）・見出し・状態（まだ届いていない・届いた・渡せない・期限切れ・ほかの道具で運んだ）・「送り手 → 受け手」・届いた時刻・渡した時（`gate` は「検査が止めた後」、`wake` は「起こした」、`prompt` は「人の入力の時」、`max-deliveries` は「渡し直しの上限を超えた」、`ttl` は「期限で消えた」、`closed` は「セッションを閉じた」。ほかの名は書かれた字のまま）・渡し直しの数・本文。本文は HTML として出さない。200 字か 5 行を超える本文は、頭の 120 字だけを見せ、開くと全部。
- **続き**: 1 度に 200 件。続きがあれば「続きを出す」の link（`at` に、pagetray の続きの印を付ける）。
- **引数**: 空の値・知らない状態（`state`）・知らない引数は、書かないのと同じ。同じ名を 2 度書いた物は 400 の画面。値の形が違う物（受け手の名が 200 字を超える・Key の形が違う・読めない続きの印）は、pagetray が断り、その訳を書いた 400 の画面。
- pagetray に聞けない時は 503 の画面で、訳を書く。pagetray が 1.2.0 より古いと、「pagetray に聞けません（404 が返りました）」になる。

### 新着の知らせ

script（`/static/messages.js`）が、`GET /api/events` を `EventSource` で聞く。この道は、pagetray（メッセージの記録）と artifact-shelf（ページと file）の新着の知らせ（どちらも `GET /api/events`。SSE）を、名も中身もそのまま 1 本に混ぜて流す（browser は 2 つに直には聞かない）。3.0.0 で `/api/pagetray/events` から、持ち主を言わない名に替えた（2 つの知らせを流し、ページの画面も聞くため。AI-63）。

- メッセージの記録が置かれる・書き足されるたびに（`event: message-record`）、script が今の URL を callboard から読み直し、一覧の列と絞り込みの列・まだ届いていない数・tab の題を、押さずに差し替える。開いていた本文は開いたまま。下へ送って見ている時は、見ている行を同じ所に置き、頭に入った数を新着の印（「● 新着 n 件（上へ）」）に出す。続き（`at` のある URL）を見ている時は、行は替えず、「● 新しい記録（読み直す）」を出す。ほかの知らせ（ページを置いた知らせなど）では読み直さない。
- 流れには時間切れを付けない（つなぎっぱなし。pagetray が 15 秒ごとに送る注釈の行も、そのまま流す）。browser 1 つにつき、pagetray へのつなぎが 1 本。browser が閉じれば、pagetray へのつなぎも切れる。
- pagetray を起こし直すと流れが終わり、browser がつなぎ直す。つなぎ直した時に pagetray が止まっていれば（callboard が 503 を返す）、script が 3 秒ごとに試す。つながるたびに（初めての時も）、今の URL を読み直す（つながる前・切れていた間の記録を入れる）。callboard を起こし直した時も同じ。
- pagetray の答えの頭は 4 秒まで待つ。届かない・知らせの流れでない答え（200 でない・型が `text/event-stream` でない）は 503 `Unavailable`。
- script が動かなくても、一覧は開き、絞り込みも続きも link で動く（新着は、読み直すと出る）。

pagetray の画面との違いは 3 つ: 時刻を callboard が日本時間で組むこと（pagetray の画面は、UTC の字を出して、script がその機械の時刻に書き替える）・値の形が違う引数と読めない続きの印を 400 の画面にすること（pagetray の画面は、条件が無い物として出す）・頭の帯。外す前（pagetray 1.3.0 まで）は、CI の browser の試験が、同じ pagetray を相手に、pagetray の画面と中身を比べていた（動いている置き場の 109 画面でも、違いは 0）。比べる相手が無くなったので、その試験は外した（1.0.0）。


## `GET /messages/tasks` 課題の一覧

メッセージの記録を課題ごとにまとめ、最新の 1 通が新しい課題から並べる（1.5.0 から）。課題の筋（下）の入口。

- **読む範囲**: pagetray の API（`ListMessages`）で、新しい順に 1,000 通を 1 度読み、その中で課題ごとにまとめる（読んだ数を頭に出す）。それより古い課題は「続きを出す」の link（`at` に、pagetray の続きの印を付ける）。新しい頁では、返事は頼みより後に送られるので、範囲の中の頼みの返事はみな範囲に入る（範囲より前に送った頼みの返事待ちは、ここには出ない。課題の筋を開けば出る）。**続きの頁では、今の様子と返事待ちを出さない**（頼みの返事が、読んでいない新しい側に在りうるので、うその返事待ちになる。頭の注にそう書き、「新しい頁へ」の link を出す。「返事待ちだけ」も効かせない）。同じ課題が、新しい頁と続きの頁の両方に出ることがある（続きの頁の行は、その頁の記録だけの通数と期間）。
- **課題**: project と、Key の点の前の字の組でまとめる（`<Key>.staff`・`<Key>.<repo のセッション>` の記録は、親の課題へ）。Key の無い記録・課題の Key の形でない記録は、数えない。読んだ記録に project がいくつもある時は、行に project の名を出し、課題の筋への link に project を付ける。
- **行**: Key（押すと、その課題の筋へ）・今の様子（課題の筋と同じ決め: 「<誰> の返事待ち」・「済み」・「次の依頼待ち」）・返事待ちなら、いつから（その者への、いちばん古い返事待ちの頼みの時刻）と、ほかの返事待ちの数・通数・期間・最新の 1 通の見出しと本文の頭（URL は外す。本文は HTML として出さない）。
- **操作の帯**: 「メッセージの記録」「1 通ずつ」（メッセージの一覧へ）・「返事待ちだけ n 件」（返事待ちの課題の数。押すと、その課題だけに絞る。もう 1 度押すと外す。0 件なら出さないが、絞っている時は 0 件でも出す）・新着の印。幅が狭い時（900px 以下）も、帯は画面の頭に留まる（メッセージの一覧と同じ。AI-67）。
- **引数**: `project`（その project の記録だけ。課題の筋への link にも付ける）・`waiting`（`1` なら、返事待ちの課題だけ）・`at`。知らない引数は、書かないのと同じ。値の形が違う物（読めない続きの印など）は、pagetray が断り、その訳を書いた 400 の画面。
- **新着**: script（`/static/tasks.js`）が、メッセージの記録が置かれる・書き足されると「● 新しい記録（読み直す）」を出す（どの課題の記録でも。一覧が数えない記録と、`project` で絞っている時のほかの project の記録では出さない。行は差し替えない）。
- メッセージの一覧と課題の筋の操作の帯に、「課題ごと」の link を出す（課題の筋を `project` で絞っていれば、同じ project の一覧へ）。
- pagetray に聞けない時は 503 の画面で、訳を書く。

## `GET /messages/tasks/{key}` 課題の筋

課題 1 つのメッセージを、頼みから返事までの往復の棒で、時間の上に並べる（1.5.0 から）。「この課題はどう進んだか・どこで時間がかかったか・今、誰の返事を待っているか」を読む画面。記録は pagetray の API で読む（callboard は見せるだけ）。

- **課題**: Key の点の前の字でまとめる（`<Key>.staff`・`<Key>.<repo のセッション>` の記録は、親の課題へ）。絞り込みの候補（`GetMessageFacets` の keys。新しい 100 個）から `<Key>` と `<Key>.` で始まる Key を選び、Key の完全一致（`ListMessages` の `key`）で読む。候補に無い古い課題は、`<Key>` と `<Key>.staff` だけを読み、そう注を出す（Key 1 つの記録が 5,000 通を超えて読み切れない時も、同じ注）。`{key}` は、英数字と `-`・`_`（点は入らない）。形の違う Key と、記録の無い Key は 404 の画面。
- **往復**: 頼み（見出しが `brief`・`dismiss` か、`ask-` で始まる記録）と、その返事。返事は、記録の `replyTo`（返事の先の id。メッセージを送る側が、返事を送る時に付ける）でつながる。頼みを閉じるのは 3 つだけ: `replyTo` がその頼みを指す、いちばん早い記録（見出しは問わない）・そのセッションへの `dismiss`（返事の無い `brief` を「取り消した」）・そのセッションの `end`（そのセッションが送った・受けた、返事の無い頼みを「返事なしで終わった」）。ほかの記録は、片道の知らせ（知らない見出しも）。見出しや本文から往復を推すことはしない。
- **古い記録**: `replyTo` の無い返事（`done`・`end`・`review`・`answer`）は、頼みとつながらないので片道で出し、数を注に出す。設定 `CALLBOARD_EXCHANGES_SINCE`（送る側が `replyTo` を付け始めた時刻。[動かす](run.md)）があれば、それより前に送った頼みは、`replyTo` の返事でつながった時だけ往復にし、ほかは片道で出す（返事が無い時も、`dismiss`・`end` が閉じた時も。前の依頼書には、`replyTo` の無い `done` が返っているので、「取り消した」と出さない）。設定が無ければ、どの頼みも数える。
- **頭**: Key・今の様子（「<誰> の返事待ち」・「済み」（`end` がある）・「次の依頼待ち」）・通数・往復と片道の数・期間。その下に、最新の 1 通の全文。
- **行**: 往復 1 つが 1 行（棒）、片道 1 通が 1 行（細い印。`incident` は赤、`merged`・`doc-fix`・`done`・`end` は緑）。頼みと片道の、送った時刻の順。行の左に、時刻・種類（依頼書・レビュー・PM に確認 など。決めていない見出しは書かれた字のまま）・本文の中の link（置き場のページは `brief-2`、PR は `roster#291` と短くする。3 つまで。URL の後ろに続く括弧・句読点・引用符は、URL に入れない）・結果（返事の見出しと、その link。取り消した・返事なしで終わった・まだ（返事待ち））・球の持ち手とかかった時間。行を押すと、頼みと返事の全文・届いた時刻が開く。依頼書の往復には「時間の軸を、この往復に絞る」の link（`at=<頼みの id>`）。
- **時間の軸**: 課題の最初の 1 通から、返事待ちがあれば今まで、無ければ最後の 1 通まで。目盛りは等しい幅の 6 つ。`at` で絞ると、その往復の始めから終わりまでになり、重ならない行は出さない（「課題の全体に戻す」で外す）。棒の幅は、細くなりすぎないように下限を持つ。
- **球の持ち手**: 往復の間、頼みの受け手が球を持つ。受け手の名が `tpm` なら TPM、`.staff` で終わるなら Staff（レビュー）、ほかはメンバー。`ask-pm` だけは、受け手が TPM メンバーでも PM。色のほかに、行の字でも書く。頭の下の帯は、時間ごとに、開いている往復の持ち手を塗る（重なる時は PM・Staff・TPM・メンバーの順）。横に、持ち手ごとの合計と、誰も持っていなかった時間。
- **待ち**: 返事の無い頼みは、破線の薄い棒が今まで伸び、行に「まだ（返事待ち）」。
- 棒は、行ごとの SVG に属性（`x`・`width`）で描き、色は CSS で付ける（inline の style は無い）。本文は HTML として出さない。本文の中の URL は、`http://`・`https://` で始まり、上の 2 つの形の物だけを link にする。
- **引数**: `project`（その project の記録だけ。書かずに開いて、いくつもの project の記録が当たった時は、project を選ぶ link を注に出す）・`at`。知らない引数と、当たる往復の無い `at` は、書かないのと同じ。
- **新着**: script（`/static/tasks.js`）が、メッセージの一覧と同じ道（`GET /api/events`）を聞き、この課題の記録（Key の点の前の字が同じ）が置かれる・書き足されると「● 新しい記録（読み直す）」を出す（ほかの課題の記録では出さない。棒や行は差し替えない。読んでいる途中で、時間の軸が動かないように）。印のある操作の帯は、幅が狭い時（900px 以下）も画面の頭に留まる（メッセージの一覧と同じ。AI-67）。
- pagetray に聞けない時は 503 の画面で、訳を書く。

## `GET /pages/` ページの一覧

メンバーが置いたページ（依頼書・提案・計画・成果・確認・レビュー）を、置いた時刻の新しい順に表示する。pagetray 2.x の `/` を移した物で、記録は artifact-shelf の API（`ListPages`・`GetPageFacets`・`ListReviews`。Key の画面では `ListFiles`・`GetFileRules` も。`GetPageFacets`・`ListReviews`・`GetFileRules` は pagetray 1.3.0 から。AI-59 で artifact-shelf に移った）で読む。`/pages`（後ろに `/` の無い道）は、`/pages/` へ送る。

- **3 つの列**: 絞り込みの列・一覧の列・本文の枠。幅が狭い時（900px 以下）は、縦に並ぶ（画面全体を送る。操作の帯は、メッセージの一覧と同じく画面の頭に留まる）。
- **操作の帯**: 「ページの置き場」（条件の無い一覧へ）・「メッセージ」（メッセージの一覧へ）・探す form（題と本文。今の絞り込みを保つ）・並び（新しい順・古い順）・待ちの数の釦（返事待ち・レビュー待ち・上げた。押すと、その待ちだけに絞る。0 件なら出さない。返事待ちの数は tab の題にも出す）・「絞り込みを外す」・新着の印。
- **絞り込みの列**: 返事（返事待ち・答えた・レビュー待ち・上げた）・判定・送り手・メンバー（役割）・workspace（その ID で置かれた Key を添える）・種類・Key・project の候補と件数。件数は、絞りに関わらず置き場の全部。条件は URL に出る（`project`・`key`・`kind`・`role`・`workspace`・`q`・`reply`・`on`・`verdict`・`session`・`sort=created_at`）。
- **行**: 置いた時刻・Key・種類と番号・レビューの判定・返事の印（返事待ち・答えた・レビュー待ち・レビュー済み・上げた・決まった）・題・役割と workspace。行の下に、見た物（レビューのページ）・見る物（ほかのページ）の link、このページを見たレビューの link と判定、送り手（castlist の名。押すと、そのセッションを選んだ callboard の相関図 `/graph/network?session=<id>`。5.0.0 から。前は callboard のプロフィール。castlist の答えの無い送り手は「未確認」）と付随する id。
- **本文の枠**: 行を押すと、そのページが本文の枠（`<iframe sandbox="allow-scripts">`）に 1 枚だけ出る（URL に `open=<ページの path>`）。枠の中身は、browser が artifact-shelf から直に読む（`<artifact-shelf の link の頭>/<project>/<key>/<kind>-<n>.html`）。ページの path の形でない `open` は、書かないのと同じ。
- **続き**: 1 度に 200 枚。続きがあれば「続きを出す」の link（`at` に、artifact-shelf の続きの印を付ける）。
- **引数**: 空の値（workspace だけは、空も条件）・知らない返事の状態と判定と並び・知らない引数は、書かないのと同じ。同じ名を 2 度書いた物は 400 の画面。値の形が違う物（project・Key・種類の形・セッションの id・読めない続きの印）は、artifact-shelf が断り、その訳を書いた 400 の画面。
- artifact-shelf に聞けない時は 503 の画面で、訳を書く。
- **この画面の CSP**: `default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' blob: <artifact-shelf の link の頭>; connect-src 'self'; frame-src <artifact-shelf の link の頭>; frame-ancestors 'none'; base-uri 'none'; form-action 'self'`。足したのは、本文の枠（`frame-src`）・file の枠の図（`img-src`）・上げる前の図の見本（`blob:`）だけ。

### 新着・返事の状態・未読

script（`/static/pages.js`）が、メッセージの一覧と同じ道（`GET /api/events`）を聞く。

- ページが置かれると（名の無い知らせ）、一覧の列と絞り込みの列を押さずに差し替える（本文の枠は読み込み直さない）。今の絞り込みで一覧に入ったページの数を、tab の題の頭（`(n)`）に出す。下へ送って見ている時は、見ている行を同じ所に置き、新着の印（「● 新着 n 件（上へ）」）を出す。
- 返事の状態・レビューの印が書かれると（`reply`・`review`）、行の印と待ちの数を新しくする（新着には数えない）。
- **未読の印**（題の頭の ●）: この browser で初めて開いた時より後に置かれ、まだ本文の枠に出していないページ。browser が覚える（`localStorage` の `callboard.pages.since`・`callboard.pages.seen`。5,000 枚まで）。pagetray の画面で覚えた印は、origin が違うので引き継がない。
- つなぎ直しは、メッセージの一覧と同じ（つながるたびに読み直し、つなげなかった時は 3 秒ごとに試す）。

### Key の画面（file の枠と、上げる枠）

project と Key を 1 つずつ選んだ時（`?project=…&key=…`）だけ、一覧の列の下に 2 つの枠を出す（project が `api` の時と、形の違う名には出さない）。

- **file の枠**: その Key の file（新しい順に 200 まで）。名（押すと、artifact-shelf の file を別の tab で開く）・図なら小さな見本・大きさ・役割・置いた時刻・ページから参照する時の相対の path（`files/<語>-<番号>.<拡張子>`）・送り手。
- **上げる枠**: file を選ぶ（か、落とす）と、拡張子と大きさを見て（受ける種類と上限は、artifact-shelf の `GetFileRules` の答え）、見本を出す。「秘密が写っていないか見た」に印を付けると、送れる。script が要る。
- 送る先は、callboard の `POST /api/artifact-shelf/projects/{project}/keys/{key}/files?name=<語>.<拡張子>`（本文は file の中身。`Content-Type` は、その拡張子の種類）。callboard が、artifact-shelf の `CreateFile` に、**役割 `product-manager`** で渡す。browser からは、名・中身の種類・中身だけを受ける（役割・workspace・番号・時刻・付随する id を書いても、渡さない）。答えは、artifact-shelf の答え（置いた記録の 201 か、断った訳。種類が合わなければ 415）の状態・型・本文を返す（断った答えの本文には `code`・`values` を足す）。artifact-shelf に聞けなければ 503（artifact-shelf の答えを 4 秒まで待つ。時間切れの時は、置かれたかもしれないので、画面は file の枠を読み直し、確かめてから送り直すように書く）。
- **この道の守り**: callboard の、ただ 1 つの書く道。この callboard の画面の form からの要求（`Origin` が `http://<Host>` とそのまま同じで、`Sec-Fetch-Site` が無いか `same-origin`）だけを通す。ほかの site・本文の枠の中のページ（pagetray の origin か、sandbox の `null`）・`Origin` の無い要求は 403。本文は 16 MiB まで（pagetray が file 1 つに受ける大きさ。ほかの道は 2 MiB）。project と Key の形が違う・名が無い要求は 400。
- ほかの所（`roster file put` など）から、この Key に file が置かれると（`file` の知らせ）、file の枠を押さずに読み直す。

pagetray の画面との違いは 5 つ: 一覧の道が `/pages/` の 1 つなこと（pagetray の `/<project>/`・`/<project>/<key>/` の道は無い）・時刻を callboard が日本時間で組むこと・値の形が違う引数と読めない続きの印を 400 の画面にすること・送り手の名の link が callboard の画面（5.0.0 から、そのセッションを選んだ相関図。前はプロフィール）なこと・未読の印を callboard の origin で覚え直すこと。外す前（pagetray 1.3.0 まで）は、CI の browser の試験が、同じ pagetray を相手に、pagetray の画面と中身を比べていた（動いている置き場の 330 画面でも、違いは 0）。比べる相手が無くなったので、その試験は外した（1.0.0）。
