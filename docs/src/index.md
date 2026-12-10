# callboard

castlist（セッションの台帳）・artifact-shelf（ページの置き場）・pagetray（メッセージの記録）・four-keys（開発の 4 つの数。任意）の画面をまとめるサーバー。

- 画面は callboard が持ち、castlist・artifact-shelf（ページの置き場）・pagetray（メッセージの記録）・four-keys（開発の 4 つの数）は API を通して使う。API の形は、それぞれの repo の Smithy の定義で決まり、callboard はその定義から作った client で呼ぶ。
- data は持たない（DB も volume も無い）。止めても、起こし直しても、失う物は無い。
- 画面は、サーバーが HTML を組んで返す。

v5.0.0 を出した（image は `ghcr.io/uraitakahito/callboard:v5.0.0`。セッションの一覧 `/actors/` とプロフィール `/actors/{id}` の頁を消し、前の道は相関図の表と盤へ 308 で送る（t-q7bu。外の URL は転送で開き続ける）。4.2.0 で、相関図の横に選んだセッションの盤（プロフィールと同じ中身）を、図の下に同じ絞りのセッションの表を出し、頁を離れずに読めるようにした（t-q7bu。表と盤は script と WebGL が無くても読める）。4.1.1 で、画面と docs の Claude Code の session 1 つの呼び名を、hexascope・castlist と同じ「アクター」にそろえ（英語の画面は actor。t-pmaz）、呼ぶ先の castlist の client を 3.0.0 の定義で作り直して、使用量の欄の前の名を読む道を外した（t-m4kv。使用量は castlist 2.5.0 から）。4.1.0 で、castlist の client を 2.5.0 の定義で作り直し、使用量の欄の新しい名（`apiRequestCount`・`peakTotalInputTokens`）を読むようにした（t-m4kv。画面の字は同じ）。4.0.2 で、使用量の画面・セッションの一覧・プロフィールの subagent と agent type の名を、Claude Code の名に揃えた（subagent・agent type・main。t-6j58。日本語でも訳さない）。4.0.1 で、使用量の画面・セッションの一覧・プロフィールの、1 つの API リクエストで送ったトークンの数の名を、Anthropic の呼び名の「total input tokens」（いちばん大きい物は「最大の total input tokens」）に、「回」を「API リクエスト」に揃えた（t-by27。日本語でも訳さない）。4.0.0 で、タイムラインの画面を消し、相関図の筋の上にセッションごとの帯（稼働した間。停止と再入で切れる）を足した（AI-47。前の道 `/graph/timeline` は相関図へ送る）。Four Keys の頁の直し（初めの週のリードタイム・長さの字）とトレイの画面の狭い幅の直し（3.2.1）。開発の 4 つの数（four-keys）を出す Four Keys の頁 `/four-keys/` と、入口の four-keys の節を足した（t-9gxu。聞く先 `CALLBOARD_FOUR_KEYS_URL` は任意）。相関図の「動いている課題へ」の寄る先を直した（AI-47）。相関図を「期間の筋」の時のトンネル（3D）にした（AI-47。奥行きが時刻・課題ごとの筋・動いている所が光る。WebGL で描く）。トークンの数を日本語の画面でも「121k」の形で出す（t-rhtq）。画面と設定で、ページの置き場を artifact-shelf の名で呼ぶ版（AI-63。設定 `CALLBOARD_PAGETRAY_LINK_URL` は `CALLBOARD_ARTIFACT_SHELF_LINK_URL` に名を替え、前の名が在れば起きない）。ページと file は artifact-shelf に、メッセージの記録は pagetray に、いつも分けて聞く（設定 `CALLBOARD_ARTIFACT_SHELF_URL` が要る。AI-59）。画面は日本語と英語で出す（1.1.0 から）。castlist と pagetray の画面は、1.0.0 でみな移し終えた。変えたことは repo の `CHANGELOG.md`）。今あるのは、入口（`/`。castlist・artifact-shelf・pagetray（3.2.0 から four-keys も。聞く先は任意）が生きているかと版、それぞれの画面への link）と、castlist から移した相関図（`/graph/network`。セッションの一覧 `/actors/` とプロフィール `/actors/{id}` は 5.0.0 で消し、相関図の下のセッションの表と、図の横のセッションの盤に移した。タイムライン `/graph/timeline` は 4.0.0 で消し、セッションごとの帯を相関図に移した。前の道は、どれも相関図へ送る）と、pagetray から移した 2 つの画面（メッセージの一覧 `/messages`・ページの一覧 `/pages/`）と、メッセージの記録を課題ごとに見る 2 つの画面（課題の一覧 `/messages/tasks`・課題の筋 `/messages/tasks/{key}`）と、callboard で初めて作った使用量の画面（`/usage/`）と、開発の 4 つの数を出す Four Keys の頁（`/four-keys/`。3.2.0 から。four-keys の聞く先が要る）。castlist は 1.1.0 から（使用量は 2.5.0 から）、artifact-shelf は 1.0.0 から、pagetray は 3.0.0 からが要る。

## 守り

castlist・pagetray と同じ守りを、callboard の入口に持つ。

- host（callboard を動かす機械）の外からは届かない（`127.0.0.1` だけに出す）。`Host` が `127.0.0.1`・`localhost` でない要求と、`Origin` の付いた書く要求は 403（browser で開いたほかのページからの読み書きを断る物）。
- 画面の応答には Content-Security-Policy を付け、callboard 自身が配る script と style だけを許す（inline の script と style も断る。form は callboard 自身へだけ送れる）。画面の字は日本語と英語で出す（サーバーが日本語を書き、英語はブラウザーの i18next が差し替える。JavaScript を切っても、相関図のほかは日本語で読める）。外の library（字の i18next と、相関図の 3D を描く three.js・3d-force-graph などを束ねた network3d。MIT・ISC・BSD-3-Clause・Apache-2.0）も CDN から読まず、npm の物と同じか（i18next）・lock から束ね直した物と同じか（network3d）を CI で確かめて callboard が配る。
- 1 つの問い合わせは 5 秒まで（過ぎれば 503）、本文は 2 MiB まで（超えれば 413）。
- castlist と pagetray には、browser から来た header（`Origin`・`Cookie` など）を渡さない。`Host: 127.0.0.1` で聞く。言語だけは、`ja` か `en` に直して `Accept-Language` で伝える（[画面](ui.md) の「呼ぶ先に頼む言語」）。
- container を起こす・止める・版を上げるのは、DevOps Engineer メンバーだけ（repo の設定の `infra.callboard` は `tpm`。[動かす](run.md)）。
