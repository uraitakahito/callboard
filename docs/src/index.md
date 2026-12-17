# callboard

[English](en/index.html)

[castlist](https://github.com/uraitakahito/castlist)（セッションの台帳）・[artifact-shelf](https://github.com/uraitakahito/artifact-shelf)（ページの置き場）・[pagetray](https://github.com/uraitakahito/pagetray)（メッセージの記録）・[four-keys](https://github.com/uraitakahito/four-keys)（開発の 4 つの数。任意）の画面をまとめるサーバー。

- 画面は callboard が持ち、castlist・artifact-shelf（ページの置き場）・pagetray（メッセージの記録）・four-keys（開発の 4 つの数）は API を通して使う。API の形は、それぞれの repo の Smithy の定義で決まり、callboard はその定義から作った client で呼ぶ。
- data は持たない（DB も volume も無い）。止めても、再起動しても、失う物は無い。
- 画面は、サーバーが HTML を組んで返す。

<!-- release の時は、ci/release.sh prepare が下の行の版と image の tag だけを替える。版ごとに変えたことは CHANGELOG.md に書き、ここには足さない。 -->
v5.8.1 を出した（image は `ghcr.io/uraitakahito/callboard:v5.8.1`）。版ごとに変えたことは repo の [CHANGELOG.md](https://github.com/uraitakahito/callboard/blob/main/CHANGELOG.md)。

## 画面

| 道 | 画面 | 読む先 |
|---|---|---|
| `/` | 入口。呼ぶ先が生きているかと版、それぞれの画面への link | みな |
| `/graph/network` | 相関図。メンバーたちの起動の関わりを 3D で表示する。図の下にセッションの表、図の横にセッションのパネルと課題のパネル | castlist（課題のパネルのメッセージの数は pagetray） |
| `/usage/` | 使用量。セッションが使ったトークンの数と額の表 | castlist |
| `/messages` | メッセージの一覧 | pagetray |
| `/messages/tasks` | 課題の一覧。メッセージの記録を課題ごとにまとめる | pagetray |
| `/messages/tasks/{key}` | 課題のやりとり。課題 1 つのメッセージを、頼みから返事までの往復で並べる | pagetray |
| `/pages/` | ページの一覧 | artifact-shelf |
| `/four-keys/` | Four Keys。開発の 4 つの数（デプロイの頻度・変更のリードタイム・変更障害率・復元時間） | four-keys と castlist |

消した画面の前の道（セッションの一覧 `/actors/`・プロフィール `/actors/{id}`・タイムライン `/graph/timeline`）は、相関図へ送る。画面ごとの決まりは [画面](ui.md)。

## 起動と運用

release の image を Apple Container（`container` CLI）で動かし、host の `127.0.0.1:8803` だけに出す。聞く先は環境変数で渡す。

| 環境変数 | 聞く先 | 要るか |
|---|---|---|
| `CALLBOARD_CASTLIST_URL` | castlist | 必ず書く |
| `CALLBOARD_ARTIFACT_SHELF_URL` | artifact-shelf | 必ず書く |
| `CALLBOARD_PAGETRAY_URL` | pagetray | 必ず書く |
| `CALLBOARD_FOUR_KEYS_URL` | four-keys | 任意 |
| `CALLBOARD_ACTIONS_STOPWATCH_URL` | actions-stopwatch | 任意 |

起動する命令・ほかの設定・確かめ方は [起動と運用](run.md)。

## セキュリティ

castlist・pagetray と同じセキュリティの決まりを、callboard の入口に持つ。

- host（callboard を動かす環境）の外からは届かない（`127.0.0.1` だけに出す）。`Host` が `127.0.0.1`・`localhost` でない要求と、`Origin` の付いた書く要求は 403（browser で開いたほかのページからの読み書きを断る物）。
- 画面の応答には Content-Security-Policy を付け、callboard 自身が配る script と style だけを許す（inline の script と style も断る。form は callboard 自身へだけ送れる）。画面の字は日本語と英語で出す（サーバーが日本語を書き、英語はブラウザーの i18next が差し替える。JavaScript を切っても、相関図のほかは日本語で読める）。外の library（字の i18next と、相関図の 3D を描く three.js・3d-force-graph などを束ねた network3d。MIT・ISC・BSD-3-Clause・Apache-2.0）も CDN から読まず、npm の物と同じか（i18next）・lock から束ね直した物と同じか（network3d）を CI で確かめて callboard が配る。
- 1 つの問い合わせは 5 秒まで（過ぎれば 503）、本文は 2 MiB まで（超えれば 413）。
- castlist と pagetray には、browser から来た header（`Origin`・`Cookie` など）を渡さない。`Host: 127.0.0.1` で聞く。言語だけは、`ja` か `en` に直して `Accept-Language` で伝える（[画面](ui.md) の「呼ぶ先に頼む言語」）。
- container を起動する・止める・版を上げるのは、DevOps Engineer メンバーだけ（repo の設定の `infra.callboard` は `tpm`。[起動と運用](run.md)）。

## license

MIT（[LICENSE](https://github.com/uraitakahito/callboard/blob/main/LICENSE)）。取り込んだ物の許しは次のとおり。

- i18next（画面の字の多言語化）: MIT（[static/vendor/i18next-LICENSE](https://github.com/uraitakahito/callboard/blob/main/static/vendor/i18next-LICENSE)。出どころは [static/vendor/SOURCES.md](https://github.com/uraitakahito/callboard/blob/main/static/vendor/SOURCES.md)）
- network3d（相関図の 3D の library を束ねた物）: MIT・ISC・BSD-3-Clause・Apache-2.0 の package から成る（[static/vendor/network3d-LICENSES.txt](https://github.com/uraitakahito/callboard/blob/main/static/vendor/network3d-LICENSES.txt)。束ねる元は [vendor/network3d/](https://github.com/uraitakahito/callboard/tree/main/vendor/network3d)）
