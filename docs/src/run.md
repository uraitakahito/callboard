# 起動と運用

Apple Container（`container` CLI）で、release の image を動かす。host（callboard を動かす環境）の `127.0.0.1` だけに出し、LAN にもインターネットにも開かない。

> [!WARNING]
> callboard の container を起動する・止める・消す・版を上げるのは、roster では **DevOps Engineer メンバーだけ**がする（repo の `.claude/roles/config.jsonc` の `infra.callboard` は `tpm`で、`--name callboard`・`container start callboard`・`container stop callboard` などに当たる命令は、ほかのメンバーには断られる）。ほかのメンバーは `roster ask devops` で頼む。

| 物 | 値 |
|---|---|
| image | `ghcr.io/uraitakahito/callboard:latest`（いちばん新しい release。版ごとの `:v<version>` もあり、release に digest がある。arm64） |
| container | `callboard`（`127.0.0.1:8803` → 中の 8080。メモリは Apple Container の下限の 200 MiB、CPU は 1） |
| URL | host の browser から `http://127.0.0.1:8803/`（入口） |
| data | 無い（DB も volume も持たない） |
| 記録 | `container logs callboard`（stdout だけ。起動した時の行・止める合図・呼ぶ先に聞けなかった時の行・セキュリティの層が断った要求の行。問い合わせごとの行は出さない） |

## 設定

環境変数で渡す。起動する時に 1 度読み、形が違えば、訳を出して起動しない。

| 名 | 中身 | 既定 |
|---|---|---|
| `CALLBOARD_LISTEN` | 待ち受ける所 | `0.0.0.0:8080`（image の既定のままでよい） |
| `CALLBOARD_CASTLIST_URL` | castlist に聞く先 | 無い（必ず書く） |
| `CALLBOARD_PAGETRAY_URL` | pagetray に聞く先（メッセージの記録） | 無い（必ず書く） |
| `CALLBOARD_ARTIFACT_SHELF_URL` | artifact-shelf（ページと file を持つ server）に聞く先。ページの一覧・Key の file の枠・file を上げる form と、その新着の知らせを、ここに聞く。**`CALLBOARD_PAGETRAY_URL` と別の server を書く**（同じ値（字の大小だけが違う物も）なら起動しない。`localhost` と `127.0.0.1` のような、字の違う同じ所は見分けられないので、書き損じない。同じ所を指すと、新着の知らせが 2 度流れ、入口に同じ server が 2 つの名で出る） | 無い（必ず書く） |
| `CALLBOARD_FOUR_KEYS_URL` | four-keys（開発の 4 つの数）に聞く先。入口の four-keys の節と、Four Keys の頁（`/four-keys/`。[画面](ui.md)）が読む。**任意**（ほかの聞く先と違い、書かなくても起動する） | 無い（入口の four-keys の節と Four Keys の頁は「設定がありません」。聞かない） |
| `CALLBOARD_ACTIONS_STOPWATCH_URL` | actions-stopwatch（GitHub Actions の run の待ちと実行の記録）に聞く先。相関図（`/graph/network`。[画面](ui.md)）の材料に、CI の記録を添える。**任意**（書かなくても起動する）。1 秒の内に読めなければ、CI だけを出さずに図を返す | 無い（CI の記録は無し。聞かない） |
| `CALLBOARD_ARTIFACT_SHELF_LINK_URL` | browser が、ページの本文と file を開く URL の頭（ページの一覧の、本文の枠と file の link。その画面の CSP にも入る）。指すのは artifact-shelf の口 | `http://127.0.0.1:8801` |
| `CALLBOARD_HEPTASCOPE_LINK_URL` | 頭の帯の「ほかの画面」で、browser が heptascope を開く URL の頭。6.0.0 で `CALLBOARD_HEXASCOPE_LINK_URL` から名を替えた。**前の名が書いてあれば起動しない**（新しい名で書く。空なら、無いのと同じ） | `http://127.0.0.1:8804` |
| `CALLBOARD_AUTHZDESK_LINK_URL` | 頭の帯の「ほかの画面」で、browser が authzdesk を開く URL の頭。authzdesk の `AUTHZDESK_PUBLIC_URL` と同じ字にする（`localhost` と `127.0.0.1` を取り違えると、サインインの cookie の host が戻り先と食い違い、サインインが通らない） | `http://127.0.0.1:8805` |
| `CALLBOARD_EXCHANGES_SINCE` | メッセージを送る側（roster）が、返事の先（`replyTo`）を付け始めた時刻（RFC 3339。`2026-11-28T08:00:00Z` の形）。課題の一覧と課題のやりとり（[画面](ui.md)）が、それより前に送った頼みを、返事が無くても待ちにしない。値は、送る側が、どの返事にも `replyTo` を付けるようになった時刻（roster なら、#295・#297・#298 のうち最後の #298 を、動かしている checkout に入れた時刻。早すぎる時刻にすると、その間の問いが返事待ちに見える） | 無い（どの頼みも数える） |

- 聞く先と link の頭は、どれも `http://<host>:<port>` の形だけを受ける（path・`https://` は受けない）。
- heptascope と authzdesk は、callboard が聞かない（頭の帯から移るだけ）ので、link の頭だけを持つ。既定があるので、書かなくても帯にいつも出る。
- **聞く先と link の頭は別**。callboard は container の中から聞くので、聞く先は同じ network の container の名で書く（container の中の `127.0.0.1` は container 自身で、host の port には届かない）。link は人が host の browser で開くので、`127.0.0.1` の port で書く。
- **artifact-shelf と pagetray の聞き分け**: ページと file の問い（ListPages・GetPageFacets・ListReviews・ListFiles・GetFileRules・CreateFile）は artifact-shelf に、メッセージの記録の問い（ListMessages・GetMessageFacets）は pagetray に聞く（どちらの API も、それぞれの repo の Smithy の定義から生成したクライアントで呼び出す。[開発](development.md)の「定義と生成」）。新着の知らせの中継（`/api/events`）は、両方の `GET /api/events` につなぎ、知らせ 1 つ（空の行で終わる所まで）ずつ混ぜて流す。どちらかにつなげなければ 503（画面の script は少し待ってつなぎ直す）、どちらかが流れを閉じれば中継も閉じる（browser が両方につなぎ直す）。空の行が来ないまま 1 MiB を超えて bytes が来た流れも、誤りで閉じる（browser がつなぎ直す）。入口の画面は、artifact-shelf（ページの一覧）と pagetray（メッセージ）を別の節にして、それぞれが生きているかと版を出す。
- castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch へは、つなぐ先に関わらず `Host: 127.0.0.1` で送る（どれも、`Host` が `127.0.0.1`・`localhost` でない要求を断る）。
- 起動した時の行（`container logs callboard` の頭）に、聞く先を `castlist=… pagetray=… artifact-shelf=… four-keys=… actions-stopwatch=…` の形で出す（four-keys・actions-stopwatch を書かなければ `four-keys=-`・`actions-stopwatch=-`）。

## 起動

```sh
container image pull ghcr.io/uraitakahito/callboard:latest
container run -d --name callboard -p 127.0.0.1:8803:8080 -m 200M -c 1 -e CALLBOARD_CASTLIST_URL=http://castlist.box:8080 -e CALLBOARD_ARTIFACT_SHELF_URL=http://artifact-shelf.box:8080 -e CALLBOARD_PAGETRAY_URL=http://pagetray.box:8080 ghcr.io/uraitakahito/callboard:latest
```

- castlist は container の名 `castlist.box` で、artifact-shelf は `artifact-shelf.box` で、pagetray は `pagetray.box` で届く（既定の network では、Apple Container の DNS が domain `box` の名を答える）。
- four-keys の 4 つの数も出す所（four-keys の container `four-keys.box` が動いている所）では、上の行の image の前に `-e CALLBOARD_FOUR_KEYS_URL=http://four-keys.box:8080` を足す。上の行は four-keys を起動しない所（roster の `roster setup` が起動する環境）と同じにしておくので、足すのはこの 1 つだけ（書かなければ、入口の four-keys の節と Four Keys の頁（`/four-keys/`）に「設定がありません」と出るだけで、ほかは同じ）。
- CI の記録も出す所（actions-stopwatch の container `actions-stopwatch.box` が動いている所）では、同じ所に `-e CALLBOARD_ACTIONS_STOPWATCH_URL=http://actions-stopwatch.box:8809` を足す（書かなければ、相関図に CI の帯が出ないだけで、ほかは同じ）。
- pagetray の container の名が、domain の付かない `pagetray` だと、**名では届かない**（Apple Container の DNS は、domain（`box`）の付いた名だけを答える: `Name does not resolve`）。届かない間、入口の画面は pagetray を「届きません」と出し、メッセージの一覧は 503 の画面になる（callboard は起動し、castlist の画面はみな使える）。pagetray の container を `pagetray.box` の名で作り直す（pagetray の docs の「動かす」）。

> [!WARNING]
> `-p` には必ず `127.0.0.1:` を書く。`-p 8803:8080` と書くと LAN に開く。

## 停止・再起動・バージョンアップ

```sh
container stop callboard
container start callboard
```

版を上げる時は、止めて消し、「起動」の 2 行（`container image pull` で latest を取り直し、`container run`）を打つ（`latest` は手元に取った時の版のままなので、`pull` を飛ばすと前の版で起動する）。data を持たないので、写しも移行も無い。戻す時は、「起動」の 2 行の `latest` を前の版の `v<version>` に替えて同じことをする（出した版は CHANGELOG.md と release にある）。

```sh
container stop callboard
container delete callboard
```

- host を再起動すると止まったままになる。`container system start` の後に `container start callboard` を打ち、「確かめる」をする。castlist と pagetray より先に起動してもよい（呼ぶ先が答えなくても起動し、入口の画面に「届きません」と出す）。

## 確かめる

1. `container list` で `callboard` が `running`。
2. `curl -s http://127.0.0.1:8803/healthz` が `{"status":"ok","version":"<version>","now":"…"}` を返す（`version` が起動した版）。これは callboard 自身が生きているかで、castlist と pagetray には聞かない。
3. `lsof -nP -iTCP:8803 -sTCP:LISTEN` が `127.0.0.1:8803` だけを出す（`*:` で始まる行があれば LAN に開いている）。
4. browser で `http://127.0.0.1:8803/` を開き、入口の画面で、castlist・artifact-shelf・pagetray の 3 つとも「つながっています」と版が出る。four-keys の節は、`CALLBOARD_FOUR_KEYS_URL` を書いていれば「つながっています」と版、書いていなければ「設定がありません」。four-keys を書いていれば、`http://127.0.0.1:8803/four-keys/` を開き、週の棒と repo の表が出て、どこにも「聞けません」が出ないことも見る。「届きません」と出たら、その横の訳（つながりません・時間内に答えがありません・`<状態>` が返りました・答えを読めません）を見て、`container logs callboard` の `呼ぶ先に聞けない` の行（`upstream=` どの呼ぶ先か・`api=` 聞く先・`error=` 詳しい訳。名が引けないのか、port が違うのかは、ここで分かる）を読む。
5. 画面が 403 になる時は、`container logs callboard` の `refused` の行（`reason="host"` は `Host` が `127.0.0.1`・`localhost` でない、`reason="origin"` は `Origin` の付いた書く要求）を読む。
6. `container logs callboard` の頭の行が `callboard <version> listen=0.0.0.0:8080 castlist=<聞く先> pagetray=<聞く先> artifact-shelf=<聞く先> four-keys=<聞く先か -> actions-stopwatch=<聞く先か ->` で終わる。
