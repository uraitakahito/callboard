# callboard

castlist（セッションの台帳）・artifact-shelf（ページの置き場）・pagetray（メッセージの記録）・four-keys（開発の 4 つの数。任意）の画面をまとめるサーバー。

- 画面は callboard が持ち、castlist・artifact-shelf・pagetray・four-keys は、Smithy の定義から作った client で API を通して使う。
- data は持たない（DB も volume も無い）。止めても、起こし直しても、失う物は無い。
- 画面は日本語と英語で出す。

<!-- release の時は、下の行の版と image の tag だけを替える。版ごとに変えたことは CHANGELOG.md に書き、ここには足さない。 -->
v5.5.0 を出した（image は `ghcr.io/uraitakahito/callboard:v5.5.0`）。版ごとに変えたことは [CHANGELOG.md](CHANGELOG.md)。

## 画面

| 道 | 画面 | 読む先 |
|---|---|---|
| `/` | 入口。呼ぶ先が生きているかと版、それぞれの画面への link | みな |
| `/graph/network` | 相関図。メンバーたちの起動の関わりを 3D で表示する。図の下にセッションの表、図の横にセッションの盤と課題の盤 | castlist（課題の盤のメッセージの数は pagetray） |
| `/usage/` | 使用量。セッションが使ったトークンの数と額の表 | castlist |
| `/messages` | メッセージの一覧 | pagetray |
| `/messages/tasks` | 課題の一覧。メッセージの記録を課題ごとにまとめる | pagetray |
| `/messages/tasks/{key}` | 課題のやりとり。課題 1 つのメッセージを、頼みから返事までの往復で並べる | pagetray |
| `/pages/` | ページの一覧 | artifact-shelf |
| `/four-keys/` | Four Keys。開発の 4 つの数（デプロイの頻度・変更のリードタイム・変更障害率・復元時間） | four-keys と castlist |

消した画面の前の道（セッションの一覧 `/actors/`・プロフィール `/actors/{id}`・タイムライン `/graph/timeline`）は、相関図へ送る。画面ごとの決まりは [docs/src/ui.md](docs/src/ui.md)。

## 動かす

release の image を Apple Container（`container` CLI）で動かし、host の `127.0.0.1:8803` だけに出す。聞く先は環境変数で渡す。

| 環境変数 | 聞く先 | 要るか |
|---|---|---|
| `CALLBOARD_CASTLIST_URL` | castlist | 必ず書く |
| `CALLBOARD_ARTIFACT_SHELF_URL` | artifact-shelf | 必ず書く |
| `CALLBOARD_PAGETRAY_URL` | pagetray | 必ず書く |
| `CALLBOARD_FOUR_KEYS_URL` | four-keys | 任意 |

起こす命令・ほかの設定・呼ぶ先の要る版・確かめ方は [docs/src/run.md](docs/src/run.md)。

## 本

https://uraitakahito.github.io/callboard/ （release の後に出る。原文は [docs/src/](docs/src/)）

| 章 | 中身 |
|---|---|
| [概要](docs/src/index.md) | 何をする物か・守り |
| [動かす](docs/src/run.md) | 設定・起こす・止める・版を上げる・確かめる |
| [画面](docs/src/ui.md) | 画面ごとの決まり・画面の字の言語 |
| [release を出す](docs/src/release.md) | 版の出し方・image に入る物 |
| [開発](docs/src/development.md) | 道具・置き場所・定義と生成・試験 |

## license

MIT（[LICENSE](LICENSE)）。取り込んだ物の許しは次のとおり。

- i18next（画面の字の多言語化）: MIT（[static/vendor/i18next-LICENSE](static/vendor/i18next-LICENSE)。出どころは [static/vendor/SOURCES.md](static/vendor/SOURCES.md)）
- network3d（相関図の 3D の library を束ねた物）: MIT・ISC・BSD-3-Clause・Apache-2.0 の package から成る（[static/vendor/network3d-LICENSES.txt](static/vendor/network3d-LICENSES.txt)。束ねる元は [vendor/network3d/](vendor/network3d/README.md)）
