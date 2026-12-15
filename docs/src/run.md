# 動かす

Apple Container（`container` CLI）で、release の image を動かす。host（callboard を動かす環境）の `127.0.0.1` だけに出し、LAN にもインターネットにも開かない。

> [!WARNING]
> callboard の container を起こす・止める・消す・版を上げるのは、roster では **DevOps Engineer メンバーだけ**がする（repo の `.claude/roles/config.jsonc` の `infra.callboard` は `tpm`で、`--name callboard`・`container start callboard`・`container stop callboard` などに当たる命令は、ほかのメンバーには断られる）。ほかのメンバーは `roster ask devops` で頼む。

| 物 | 値 |
|---|---|
| image | `ghcr.io/uraitakahito/callboard:v<version>`（release に digest がある。arm64） |
| container | `callboard`（`127.0.0.1:8803` → 中の 8080。メモリは Apple Container の下限の 200 MiB、CPU は 1） |
| URL | host の browser から `http://127.0.0.1:8803/`（入口） |
| data | 無い（DB も volume も持たない） |
| 記録 | `container logs callboard`（stdout だけ。起きた時の行・止める合図・呼ぶ先に聞けなかった時の行・セキュリティの層が断った要求の行。問い合わせごとの行は出さない） |

## 設定

環境変数で渡す。起きる時に 1 度読み、形が違えば、訳を出して起きない。

| 名 | 中身 | 既定 |
|---|---|---|
| `CALLBOARD_LISTEN` | 待ち受ける所 | `0.0.0.0:8080`（image の既定のままでよい） |
| `CALLBOARD_CASTLIST_URL` | castlist に聞く先 | 無い（必ず書く） |
| `CALLBOARD_PAGETRAY_URL` | pagetray に聞く先（メッセージの記録。pagetray 3.0.0 から、メッセージの記録だけを持つ） | 無い（必ず書く） |
| `CALLBOARD_ARTIFACT_SHELF_URL` | artifact-shelf（pagetray から、ページと file を分けた server）に聞く先（1.12.0 から。2.0.0 から必ず書く）。ページの一覧・Key の file の枠・file を上げる form と、その新着の知らせを、ここに聞く。**`CALLBOARD_PAGETRAY_URL` と別の server を書く**（同じ値（字の大小だけが違う物も）なら起きない。`localhost` と `127.0.0.1` のような、字の違う同じ所は見分けられないので、書き損じない。同じ所を指すと、新着の知らせが 2 度流れ、入口に同じ server が 2 つの名で出る）。1.12.0 の「書かない・空・同じ値なら pagetray に聞く」は 2.0.0 で無くした | 無い（必ず書く） |
| `CALLBOARD_FOUR_KEYS_URL` | four-keys（開発の 4 つの数）に聞く先（3.2.0 から）。入口の four-keys の節と、Four Keys の頁（`/four-keys/`。[画面](ui.md)）が読む。**任意**（ほかの聞く先と違い、書かなくても起きる） | 無い（入口の four-keys の節と Four Keys の頁は「設定がありません」。聞かない） |
| `CALLBOARD_ARTIFACT_SHELF_LINK_URL` | browser が、ページの本文と file を開く URL の頭（ページの一覧の、本文の枠と file の link。その画面の CSP にも入る）。指すのは artifact-shelf の口（pagetray 2.x の口 8801 を引き継いだ）。3.0.0 で `CALLBOARD_PAGETRAY_LINK_URL` から名を替えた | `http://127.0.0.1:8801` |
| `CALLBOARD_HEXASCOPE_LINK_URL` | 頭の帯の「ほかの画面」で、browser が hexascope を開く URL の頭（1.8.0 から。1.9.0 までは名が `CALLBOARD_USAGESCOPE_LINK_URL`） | `http://127.0.0.1:8804` |
| `CALLBOARD_AUTHZDESK_LINK_URL` | 頭の帯の「ほかの画面」で、browser が authzdesk を開く URL の頭（1.8.0 から）。authzdesk の `AUTHZDESK_PUBLIC_URL` と同じ字にする（`localhost` と `127.0.0.1` を取り違えると、サインインの cookie の host が戻り先と食い違い、サインインが通らない） | `http://127.0.0.1:8805` |
| `CALLBOARD_EXCHANGES_SINCE` | メッセージを送る側（roster）が、返事の先（`replyTo`）を付け始めた時刻（RFC 3339。`2026-11-28T08:00:00Z` の形）。課題の一覧と課題のやりとり（[画面](ui.md)）が、それより前に送った頼みを、返事が無くても待ちにしない。値は、送る側が、どの返事にも `replyTo` を付けるようになった時刻（roster なら、#295・#297・#298 のうち最後の #298 を、動かしている checkout に入れた時刻。早すぎる時刻にすると、その間の問いが返事待ちに見える） | 無い（どの頼みも数える） |

- 聞く先と link の頭は、どれも `http://<host>:<port>` の形だけを受ける（path・`https://` は受けない）。
- hexascope と authzdesk は、callboard が聞かない（頭の帯から移るだけ）ので、link の頭だけを持つ。既定があるので、書かなくても帯にいつも出る。
- 0.1.0 にあった `CALLBOARD_CASTLIST_LINK_URL`（castlist の画面を開く URL の頭）は、0.2.0 で無くした（castlist の画面をみな移したので、指す先が無い）。書いてあっても読まない。
- **聞く先と link の頭は別**。callboard は container の中から聞くので、聞く先は同じ network の container の名で書く（container の中の `127.0.0.1` は container 自身で、host の port には届かない）。link は人が host の browser で開くので、`127.0.0.1` の port で書く。
- **artifact-shelf と pagetray の聞き分け**: ページと file の問い（ListPages・GetPageFacets・ListReviews・ListFiles・GetFileRules・CreateFile）は artifact-shelf に、メッセージの記録の問い（ListMessages・GetMessageFacets）は pagetray に聞く（それぞれの定義から作った client で。[開発](development.md)の「定義と生成」）。新着の知らせの中継（`/api/events`）は、両方の `GET /api/events` につなぎ、知らせ 1 つ（空の行で終わる所まで）ずつ混ぜて流す。どちらかにつなげなければ 503（画面の script は少し待ってつなぎ直す）、どちらかが流れを閉じれば中継も閉じる（browser が両方につなぎ直す）。空の行が来ないまま 1 MiB を超えて bytes が来た流れも、誤りで閉じる（browser がつなぎ直す）。入口の画面は、artifact-shelf（ページの一覧）と pagetray（メッセージ）を別の節にして、それぞれが生きているかと版を出す。
- castlist・artifact-shelf・pagetray・four-keys へは、つなぐ先に関わらず `Host: 127.0.0.1` で送る（どれも、`Host` が `127.0.0.1`・`localhost` でない要求を断る）。
- 起きた時の行（`container logs callboard` の頭）に、聞く先を `castlist=… pagetray=… artifact-shelf=… four-keys=…` の形で出す（2.0.0 から artifact-shelf も、3.2.0 から four-keys も。four-keys を書かなければ `four-keys=-`）。

## 起こす

```sh
container image pull ghcr.io/uraitakahito/callboard:v<version>
container run -d --name callboard -p 127.0.0.1:8803:8080 -m 200M -c 1 -e CALLBOARD_CASTLIST_URL=http://castlist.box:8080 -e CALLBOARD_ARTIFACT_SHELF_URL=http://artifact-shelf.box:8080 -e CALLBOARD_PAGETRAY_URL=http://pagetray.box:8080 ghcr.io/uraitakahito/callboard:v<version>
```

- castlist は container の名 `castlist.box` で、artifact-shelf は `artifact-shelf.box` で、pagetray は `pagetray.box` で届く（既定の network では、Apple Container の DNS が domain `box` の名を答える）。
- 1.12.0 を `CALLBOARD_ARTIFACT_SHELF_URL` 無しで動かしていた所は、2.0.0 に上げる時に足す（無いと起きない）。
- four-keys の 4 つの数も出す所（four-keys の container `four-keys.box` が動いている所）では、上の行の image の前に `-e CALLBOARD_FOUR_KEYS_URL=http://four-keys.box:8080` を足す。上の行は four-keys を起こさない所（roster の `roster setup` が起こす環境）と同じにしておくので、足すのはこの 1 つだけ（書かなければ、入口の four-keys の節と Four Keys の頁（`/four-keys/`）に「設定がありません」と出るだけで、ほかは同じ）。**four-keys は 0.1.1 から**（Four Keys の頁が、`GetMetrics`・`ListChanges`・`ListIncidents`・`ListGaps`・`ListRepos`・`GetSyncState` を使う）。
- pagetray の container の名が、domain の付かない `pagetray`（pagetray 1.1.x までの docs の名）のままだと、**名では届かない**（Apple Container の DNS は、domain（`box`）の付いた名だけを答える。0.1.0 を起こした時に確かめた: `Name does not resolve`）。届かない間、入口の画面は pagetray を「届きません」と出し、メッセージの一覧は 503 の画面になる（callboard は起き、castlist の画面はみな使える）。pagetray の container を `pagetray.box` の名で作り直す（pagetray の docs の「動かす」）。
- **castlist は 5.0.0 から、artifact-shelf は 2.0.1 から、pagetray は 4.0.1 から**（5.1.1 から。t-2gjz）: 前の名（「アクター」）を消した castlist 5.0.0 と、その定義を写し直した artifact-shelf 2.0.1・pagetray 4.0.1 の定義で作った client で呼び、この 3 つの版で試した。callboard が呼ぶ操作と欄の形は 5.1.0 と同じなので、castlist 4.1.x・artifact-shelf 1.1.0〜2.0.0・pagetray 3.1.0〜4.0.0 でも動く見込みだが、試していないので支えない。それより古い版に向けた時は、下の 5.1.0 の行と同じになる。
- 5.1.0 の callboard は、**castlist は 4.1.0 から**（t-2gjz）: castlist 4.1.0 で足したセッションの名の操作（`ListSessions`・`GetSession`・`GetSessionLineage`）と欄（`sessionId`・`sessions`）を使う。4.1.0 より古い castlist に向けると、相関図・セッションの表とパネルは「castlist に聞けません（404 が返りました）」に、使用量は「castlist に聞けません（答えを読めません）」になる。
- 5.0.0 までの callboard は、**castlist は 1.1.0 から**（相関図と、その下のセッションの表が、1.1.0 で足した欄と操作を使う）。古い castlist に向けると、相関図は「相関図を表示できません: 503 castlist に聞けません（404 が返りました）」になり、相関図のセッションの表とパネルの「時刻ずれ」の印と、状態の横の出来事の名が出ない。castlist 2.0.0（画面を外した版。API は 1.1.0 と同じ）でも、そのまま動く。**使用量（`/usage/` の画面と、相関図のセッションの表とパネルの額と最大の total input tokens）は、castlist 2.5.0 から**（`ListUsage` の新しい名 `apiRequestCount`・`peakTotalInputTokens` を読む。t-m4kv。4.1.0 までは 2.1.0 から）。2.1.0 より古い castlist に向けると、使用量の画面だけが「castlist に聞けません（404 が返りました）」になり、2.1.0〜2.4.0 に向けると、リクエスト数と最大の total input tokens が 0 で出る。
- 5.1.0 の callboard は、**artifact-shelf は 1.1.0 から、pagetray は 3.1.0 から**（t-2gjz）: ページの一覧の送り手を、artifact-shelf 1.1.0 で足した名（答えの `sender.session`・絞りの `session`）で読む。1.1.0 より古い artifact-shelf に向けると、送り手はみな「未確認」と出て、送り手の絞りが効かない（古い artifact-shelf は `session` の絞りを知らない）。pagetray は 3.1.0 の定義で作った client で呼ぶ（callboard が呼ぶメッセージの操作の形は 3.0.0 と同じ）。
- 5.0.0 までの callboard は、**artifact-shelf は 1.0.0 から、pagetray は 3.0.0 から**（2.0.0 から、それぞれの版の定義で作った client で呼ぶ）。pagetray 2.x（ページと file も持つ版）を `CALLBOARD_PAGETRAY_URL` に書いても、メッセージの画面は動く（メッセージの操作の形は 3.0.0 と同じ）が、ページの一覧は artifact-shelf にだけ聞く。

> [!WARNING]
> `-p` には必ず `127.0.0.1:` を書く。`-p 8803:8080` と書くと LAN に開く。

## 止める・起こし直す・版を上げる

```sh
container stop callboard
container start callboard
```

版を上げる時は、止めて消し、新しい版で「起こす」の `container run` を打つ。data を持たないので、写しも移行も無い。戻す時は、前の版で同じことをする。

```sh
container stop callboard
container delete callboard
```

- host を起こし直すと止まったままになる。`container system start` の後に `container start callboard` を打ち、「確かめる」をする。castlist と pagetray より先に起こしてもよい（呼ぶ先が答えなくても起き、入口の画面に「届きません」と出す）。

## 確かめる

1. `container list` で `callboard` が `running`。
2. `curl -s http://127.0.0.1:8803/healthz` が `{"status":"ok","version":"<version>","now":"…"}` を返す（`version` が起こした版）。これは callboard 自身が生きているかで、castlist と pagetray には聞かない。
3. `lsof -nP -iTCP:8803 -sTCP:LISTEN` が `127.0.0.1:8803` だけを出す（`*:` で始まる行があれば LAN に開いている）。
4. browser で `http://127.0.0.1:8803/` を開き、入口の画面で、castlist・artifact-shelf・pagetray の 3 つとも「つながっています」と版が出る。four-keys の節は、`CALLBOARD_FOUR_KEYS_URL` を書いていれば「つながっています」と版、書いていなければ「設定がありません」。four-keys を書いていれば、`http://127.0.0.1:8803/four-keys/` を開き、週の棒と repo の表が出て、どこにも「聞けません」が出ないことも見る。「届きません」と出たら、その横の訳（つながりません・時間内に答えがありません・`<状態>` が返りました・答えを読めません）を見て、`container logs callboard` の `呼ぶ先に聞けない` の行（`upstream=` どの呼ぶ先か・`api=` 聞く先・`error=` 詳しい訳。名が引けないのか、port が違うのかは、ここで分かる）を読む。
5. 画面が 403 になる時は、`container logs callboard` の `refused` の行（`reason="host"` は `Host` が `127.0.0.1`・`localhost` でない、`reason="origin"` は `Origin` の付いた書く要求）を読む。
6. `container logs callboard` の頭の行が `callboard <version> listen=0.0.0.0:8080 castlist=<聞く先> pagetray=<聞く先> artifact-shelf=<聞く先> four-keys=<聞く先か ->` で終わる。
