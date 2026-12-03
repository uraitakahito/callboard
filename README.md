# callboard

castlist（アクターの台帳）・artifact-shelf（ページの置き場）・pagetray（メッセージの記録）・four-keys（開発の 4 つの数。任意）の画面をまとめるサーバー。castlist・artifact-shelf・pagetray・four-keys は、Smithy の定義から作った client で API を通して使う。data は持たない。

v3.1.0 を出した（image は `ghcr.io/uraitakahito/callboard:v3.1.0`。相関図を「期間の筋」の時のトンネル（3D）にした（AI-47。奥行きが時刻・課題ごとの筋・動いている所が光る。WebGL で描く）。トークンの数を日本語の画面でも「121k」の形で出す（t-rhtq）。画面と設定で、ページの置き場を artifact-shelf の名で呼ぶ版（AI-63。設定 `CALLBOARD_PAGETRAY_LINK_URL` は `CALLBOARD_ARTIFACT_SHELF_LINK_URL` に名を替え、前の名が在れば起きない）。ページと file は artifact-shelf に、メッセージの記録は pagetray に、いつも分けて聞く（設定 `CALLBOARD_ARTIFACT_SHELF_URL` が要る。AI-59）。画面は日本語と英語で出す（1.1.0 から）。castlist と pagetray の画面は、1.0.0 でみな移し終えた）。今あるのは、入口と、castlist から移した 4 つの画面（アクターの一覧・プロフィール・タイムライン・相関図）と、pagetray から移した 2 つの画面（メッセージの一覧・ページの一覧）と、メッセージの記録を課題ごとに見る 2 つの画面（課題の一覧・課題の筋）と、使用量の画面。変えたことは [CHANGELOG.md](CHANGELOG.md)。

- 本: https://uraitakahito.github.io/callboard/ （release の後に出る。原文は [docs/src/](docs/src/)。概要 [docs/src/index.md](docs/src/index.md)・動かす [docs/src/run.md](docs/src/run.md)・画面 [docs/src/ui.md](docs/src/ui.md)・release を出す [docs/src/release.md](docs/src/release.md)・開発 [docs/src/development.md](docs/src/development.md)）
- license: MIT（[LICENSE](LICENSE)）。取り込んだ i18next（画面の字の多言語化）も MIT（[static/vendor/i18next-LICENSE](static/vendor/i18next-LICENSE)。出どころは [static/vendor/SOURCES.md](static/vendor/SOURCES.md)）。相関図の 3D の library を束ねた network3d は、MIT・ISC・BSD-3-Clause・Apache-2.0 の package から成る（[static/vendor/network3d-LICENSES.txt](static/vendor/network3d-LICENSES.txt)。束ねる元は [vendor/network3d/](vendor/network3d/README.md)）
