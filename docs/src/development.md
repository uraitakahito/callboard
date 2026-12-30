# 開発

## 道具

Rust は `rustup` で入れる（Homebrew の `rust` は `rust-toolchain.toml` を読まない）。版は `rust-toolchain.toml` が決め、この repo の中で `cargo` を打つと、その版が入って使われる。

Rust の版を上げる時は、`Containerfile` の build の段の image（`rust:<版>-alpine`）の tag と digest も一緒に替える。この image は、Docker Hub でなく ECR Public（`public.ecr.aws/docker/library/rust`。Docker の公式の image の写し）から取る。digest は `docker buildx imagetools inspect public.ecr.aws/docker/library/rust:<版>-alpine` の `Digest`。予備の `mirror.gcr.io/library/rust`（この節の CI の項）は写し（cache）で、古い digest やまだ写していない digest を持たないことがあるので、替えたら `docker buildx imagetools inspect mirror.gcr.io/library/rust@<digest>` が同じ digest を返すかも見る。

CI の job `advisories` の cargo-deny は、release の binary を版と checksum で固定して置く。上げる時は `.github/workflows/ci.yml` の `CARGO_DENY_VERSION` と `CARGO_DENY_SHA256` を一緒に替える（checksum は、[cargo-deny の release](https://github.com/EmbarkStudios/cargo-deny/releases) に付いている `…-x86_64-unknown-linux-musl.tar.gz.sha256` の値）。どちらも自動では上がらない（この repo は Dependabot を使っていない）。

画面の browser の試験（`e2e/`）だけは Node を使う。版は `e2e/.node-version`、pnpm の版は `e2e/package.json` の `packageManager`、Playwright の版は `e2e/pnpm-lock.yaml` が決める（公開から 2 日たっていない版は入れない。`e2e/pnpm-workspace.yaml`）。初めに `cd e2e && pnpm install --frozen-lockfile && pnpm exec playwright install chromium`。設定は `e2e/playwright.config.ts`。Node と Playwright は image にも binary にも入らない。

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps  # 注の link が切れていないか（公開の注が private な item を指す、も落とす）
cargo test --locked
cargo test --locked --workspace                                    # 定義の例から作った、生成した crate の中の試験（protocol の試験）と、workspace の feature を合わせた組み方での server の試験
ci/check-wording.sh                                                # 公開する字と画面の字が、決めた字か
ci/test-check-wording.sh                                           # 上の見張りが、悪い例を当てるか（空白を含む path も）
ci/test-check-release-version.sh                                   # release の tag と版の突き合わせの試験
ci/test-check-image-absent.sh                                      # 同じ tag の image が無いかの確かめの試験（偽の docker で打つ）
ci/test-is-newest-release.sh                                       # release の tag が rc を除いていちばん新しい版か（image に latest も付けるか）の試験
ci/test-release.sh                                                 # release を出す手順（ci/release.sh）の試験
ci/test-pull-image.sh                                              # CI の image の取りのやり直しの試験（偽の docker で打つ）
ci/test-docs-build.sh --with-mdbook                                # 本の作りの検査（ci/docs-build.sh）の試験（偽の mdbook と、本物の mdbook で欠けた日本語の本の写し）
ci/check-vendor.sh                                                 # 取り込んだ i18next が npm の物と同じか（static/vendor/SOURCES.md）
ci/check-bundle.sh                                                 # 束ねた 3D の library（static/vendor/network3d.*）が、vendor/network3d/ の lock から束ね直した物と同じか（Node と pnpm が要る）
(cd e2e && CALLBOARD_E2E_CASTLIST=<castlist-server の binary> CALLBOARD_E2E_ARTIFACT_SHELF=<artifact-shelf-server の binary> CALLBOARD_E2E_PAGETRAY=<pagetray-server の binary> CALLBOARD_E2E_FOUR_KEYS=<four-keys-server の binary> pnpm test)   # 画面を、本物の castlist・artifact-shelf・pagetray・four-keys を相手に、本物の browser で見る（下の「browser の試験の相手」）
CALLBOARD_LISTEN=127.0.0.1:18813 CALLBOARD_CASTLIST_URL=http://127.0.0.1:8802 CALLBOARD_ARTIFACT_SHELF_URL=http://127.0.0.1:8801 CALLBOARD_PAGETRAY_URL=http://127.0.0.1:8806 CALLBOARD_FOUR_KEYS_URL=http://127.0.0.1:8807 CALLBOARD_ACTIONS_STOPWATCH_URL=http://127.0.0.1:8809 cargo run --bin callboard-server   # 手元で起動する（動いている callboard の 8803 とは別の port。呼ぶ先は読むだけ。four-keys と actions-stopwatch は任意）
ci/docs-build.sh docs && ci/docs-build.sh docs/en                  # この本を作る（日本語の本、英語の本の順。英語の本は docs/book/en に出る。mdbook build の出力に ERROR・WARN の行が出たら落とす）
ci/gen.sh                                                          # castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch の定義を tag から取り直し、呼ぶ側の crate を作り直す
ci/gen.sh --check                                                  # 取った定義と、作り直した物が、入れてある物と同じか（CI の job model）
ci/gen.sh --lock                                                   # 生成器とその依存の jar の一覧（model/smithy-lock.json）を作り直す（model/smithy-build.json の Maven の物か取り先を替えた時。gen.sh はこの一覧の jar を取って sha1 を見、Smithy の CLI に Maven で依存を解かせない）
```

手元で起動するのは、試しの callboard だけにする（roster は 2026-12-24 から callboard を動かさない。[起動と運用](run.md)）。

### browser の試験の相手

`e2e/` の試験は、出した版の castlist・artifact-shelf・pagetray・four-keys の server を一時の DB で起動し、それぞれの API で見本の記録を置いてから、callboard の画面を開く。pagetray の画面（古い画面）と中身を比べていた試験（新旧の比べ）は、pagetray が 2.0.0 で画面を外したので、1.0.0 で外した。actions-stopwatch は起動しない（CI の帯の試験は、材料の `ci` を見本に置き換える）。

- CI（job `e2e`）は、`ci/castlist-binary.sh`・`ci/artifact-shelf-binary.sh`・`ci/pagetray-binary.sh`・`ci/four-keys-binary.sh` が、出した版の image（`ci/upstream.env`）から binary を取り出す（arm64 の Linux の binary なので、同じ種類の runner で流す）。
- CI の job `e2e`・`image` と release の workflow は、要る image（`Containerfile` の元の image と `ci/upstream.env`）を、`ci/pull-image.sh` で先に取る。registry（ECR Public・ghcr.io）との通信が切れたら、8 分まで間を空けて取り直し、run に warning を残す。login が断られた時は、続けて取りに行くと断りが長引きうるので、取り直さずに落ちる。build と試験はやり直さない。release の `push` が、置いた image を digest で取り直して見る所も、同じ script を使う。job `image` と release の `check` の元の image は、ECR Public が `toomanyrequests: Data limit exceeded`（送り元の IP の月の上限。login 無しで 500 GB。GitHub の runner は IP を共用する）で断った時と、取り直しを使い切った時に、同じ digest を予備の `mirror.gcr.io/library/rust`（Google の、Docker Hub の公式の image の写し）から取り、`--build-context` で FROM を差し替えて build する（`ci/pull-image.sh --build-args`。AI-123）。
- workflow のどの job にも、時間の上限（`timeout-minutes`）を付ける。付けないと、runner が固まった job は落ちず、GitHub の既定の 6 時間まで「動いている」と出続ける。値は、ふだんの長さに余裕を足して決める（image を取る job は、上の取り直しが入っても切れない長さにする）。step でなく job に付ける（step の上限は runner が数えるので、runner ごと固まると効かない）。
- ほかの OS・CPU では、castlist の同じ版の tag を build した binary を、`CALLBOARD_E2E_CASTLIST` に渡す。castlist の repo を変えないように、tag を別の folder に取り出して build する: `git -C <castlist の repo> archive v6.1.0 | tar -x -C <空の folder>` の後、その folder で `cargo build --locked --bin castlist-server`（binary は `target/debug/castlist-server`）。版は `ci/upstream.env` の `CASTLIST_VERSION` に合わせる。
- artifact-shelf と pagetray も同じ: 同じ版の tag を取り出して `cargo build --locked --bin artifact-shelf-server`・`cargo build --locked --bin pagetray-server` し、binary を `CALLBOARD_E2E_ARTIFACT_SHELF`・`CALLBOARD_E2E_PAGETRAY` に渡す（版は `ARTIFACT_SHELF_VERSION`・`PAGETRAY_VERSION`）。
- four-keys も同じ: 同じ版の tag を取り出して `cargo build --locked --bin four-keys-server` し、binary を `CALLBOARD_E2E_FOUR_KEYS` に渡す（版は `FOUR_KEYS_VERSION`。3.2.0 から。t-9gxu）。

## 置き場所

| 所 | 中身 |
|---|---|
| `crates/server/` | server（package `callboard`・binary `callboard-server`）。`src/config.rs` 設定・`src/guard.rs` 入口のセキュリティ・`src/upstream/` castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch を呼ぶ所と、新着の知らせの中継（`events.rs`）・`src/ui.rs` と `src/ui/` 画面 |
| `crates/castlist-client/`・`crates/artifact-shelf-client/`・`crates/pagetray-client/`・`crates/four-keys-client/`・`crates/actions-stopwatch-client/` | castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch の定義から作った、呼ぶ側の crate。**手で直さない** |
| `model/` | castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch の release の tag から取った定義（`model/castlist/`・`model/artifact-shelf/`・`model/pagetray/`・`model/four-keys/`・`model/actions-stopwatch/`）と、生成器の設定（`smithy-build.json`） |
| `templates/`・`static/` | 画面の template（askama）と、配る CSS・script・取り込んだ i18next・束ねた network3d（`static/vendor/`）。binary に埋め込む |
| `vendor/network3d/` | 相関図の 3D の library を esbuild で束ねる所（版を固めた `package.json` と lock・入口・束ねる手順）。image には入らない |
| `e2e/` | 画面の browser の試験（Playwright） |
| `ci/` | 生成（`gen.sh`）・release を出す手順（`release.sh`）と、出す image に入ってよい物だけが入っているか・動くかを見る script |
| `docs/` | この本（mdBook。日本語）。`docs/en/` は英語の本（日本語の本の訳。章は同じ。「起動と運用」は今の設定と手順だけを書く。食い違う時は日本語の本を正とする）。Pages では、日本語の本が `/callboard/`、英語の本が `/callboard/en/`。表の幅は `docs/tables.css`（英語の本は同じ中身の `docs/en/tables.css`。表は本文より広く、頁の幅の 1000px まで出る。章を送る矢印の所は空ける） |

## 定義と生成

callboard は自分の API の定義を持たない。castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch の定義（Smithy）を、それぞれの repo の release の tag から取り、呼ぶ側の crate を作る。four-keys と actions-stopwatch の定義は `ai.common` を使わないので、castlist の版と揃える要は無い（3.2.0 から。t-9gxu）。

- 取る版は `ci/gen.sh` の頭（`CASTLIST_TAG`・`ARTIFACT_SHELF_TAG`・`PAGETRAY_TAG`・`FOURKEYS_TAG` と、file ごとの digest）に固めてある。`ci/gen.sh` は、取った file の digest が合わなければ何も替えない。
- 生成した crate は workspace の member だが、既定の命令（`default-members`）の外で clippy は掛けない（server の crate が引くので `cargo clippy` も見るが、`ci/gen.sh` が `lib.rs` の頭に `#![allow(clippy::all)]` を足す）。中の protocol の試験は `cargo test --locked --workspace` で流す。`--workspace` では client の crate の依存（`aws-smithy-http-client` の `test-util`）が `serde_json` の `preserve_order` を入れ、server の crate にも効く（Cargo は一緒に組む crate の feature を合わせる）ので、server の試験も、本番（`cargo test --locked`・`-p callboard`）と違う組み方でもう 1 度流れる。画面に字で書く JSON（`data-i18n-options` など、試験が字で比べる物）は、`serde_json::Map` の並びに頼らず、`BTreeMap` で並べてから書く（`ui/i18n.rs` の `options_map`・`ui/session_panel.rs` の `json`）。API の JSON の本文（`errors.rs`）は、読む側も試験も JSON として読むので並べない。fmt は生成器が `rust-toolchain.toml` の rustfmt で整えた物を、`cargo fmt --all --check` が見る。
- 生成器の版は `model/smithy-build.json`（Maven の物）と `ci/gen.sh`（Smithy の CLI と digest）に書く。CLI と trait の package の版は揃える。`smithy-build.json` に名指した Maven の物は、公開から 2 日たっていなければ `ci/gen.sh` が断る。
- 生成器とその依存の jar は、`model/smithy-lock.json`（`smithy lock` が書く一覧と sha1）のとおりに `ci/gen.sh` が取って確かめ、Smithy の CLI に classpath で渡す（Smithy の CLI に Maven で依存を解かせない）。`smithy-build.json` の Maven の物か取り先を替えたら、`ci/gen.sh --lock` で一覧を作り直し、一緒に commit する。
- Maven の物（pom の見出しと jar）の取り先は、`model/smithy-build.json` の `maven.repositories` の並び（1 番目が Google の Maven Central のミラー、2 番目が Maven Central）。`ci/gen.sh` はこの順に聞く。ミラーは Maven Central のような 429 を返さないが、写しが数時間遅れるので、まだ無い物（404）は Maven Central から取る。404 のほかで落ちた取り先は、その run の間はもう聞かない。jar の sha1 が一覧と違えば、次の取り先へは進まずに止まる。`ci/gen.sh` は終わりに、取り先ごとに取った jar の数を出す（t-24ys）。
- artifact-shelf と pagetray の定義は、castlist の定義の共通の形（`ai.common`）を使う。その版が固めている castlist の版と、callboard が固めた castlist の版が合わないと、生成が落ちる。その時は、版を揃えて上げる。
- AI-59（2.0.0）で、pagetray（2.x はページと file とメッセージの記録を持った）から、ページと file を artifact-shelf に分けた。API の道と JSON は分ける前と同じだが、定義の名前空間（`ai.artifactshelf`）と操作の組が違うので、client を 2 つ作る。

### castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch の版を上げる時

1. `ci/gen.sh` の tag と digest を替える（digest は、その tag の `model/model/` の file の SHA-256）。`ci/upstream.env` の、呼ぶ先の image の digest と版も替える（`CASTLIST_*`・`ARTIFACT_SHELF_*`・`PAGETRAY_*`・`FOUR_KEYS_*`・`ACTIONS_STOPWATCH_*`。`ci/smoke-image.sh` が、どちらの版も同じかを見る。four-keys は `FOURKEYS_TAG` と `FOUR_KEYS_VERSION`）。
2. `ci/gen.sh` を流し、取った定義と作り直した crate を、同じ commit に入れる。
3. 動いている castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch が、その版より古くないことを見る（新しい操作を呼ぶと、古い server は 404 を返す）。

## 試験を先に書く

どの PR も、先に試験だけの commit を作り、落ちることを見てから、通る実装を足す（castlist・pagetray と同じ決まり）。

1. 試験だけの commit（`test: … を先に書く（まだ落ちる）`）。型と関数の形は先に置き、build が通らないだけの落ち方にしない（「期待と違う」で落ちるようにする）。
2. 通るまでの最小の実装を、次の commit にする。そのあと形を整える（試験は替えない）。
3. PR の本文に「先に書いた試験」の節を置き、落ちた写しと通った写しを載せる。

試験の層:

| 層 | 中身 | 在り処 |
|---|---|---|
| 受け入れ | 本物の binary を空いた port で起動し、HTTP で叩く（起動する・設定の誤りで起動しない・止める合図で終わる） | `crates/server/tests/server.rs` |
| 道筋 | castlist・artifact-shelf・pagetray の代わりに、決めた答えを返す偽の server を process の中に立て、Router を直に呼ぶ。偽の server が受けた要求（path・header）も見る | `crates/server/tests/` の `guard.rs`（セキュリティの層）・`health.rs`・`home.rs`（入口）・`network.rs`（相関図の画面と、前のタイムライン・前のセッションの一覧・前のプロフィールの道を相関図へ 308 で送ること）・`panel.rs`（相関図のセッションのパネルと、パネルの断片の道。前のプロフィールの試験を移した物）・`network_lanes.rs`（期間の筋の材料の道。castlist に聞く引数と、頁をみな引くこと・人のセッションを線の端の点から足すこと・期間の決め方と範囲の外の 400）・`network_ci.rs`（筋の材料の `ci` の欄。偽の actions-stopwatch で: 動いている・止まっている・応えない・設定が無い時と、応えない時も筋は返ること）・`usage.rs`（使用量。時の境に揃えた期間と、頁をまたいで引くこと・model と役割ごとの行列）・`messages.rs`（メッセージの一覧と、新着の知らせの中継）・`tasks.rs`（課題の一覧）・`thread.rs`（課題のやりとり）・`pages.rs`（ページの一覧と、file を上げる道とそのセキュリティ）・`artifact_shelf.rs`（ページと file は artifact-shelf に、メッセージは pagetray に聞く呼び分けと、2 つの新着の知らせを混ぜる中継）・`four_keys.rs`（Four Keys の頁。偽の four-keys と偽の castlist で: 頁が出る・問いのみなに同じ窓の from と to（ListChanges は from を 4 週前に広げる）と `Host: 127.0.0.1`・今を `Config::now` で固め、月曜 0 時 UTC の直前と直後でも数が同じ週に入る（偽の server は時計を読まず、問いの from・to から答えを作る）・`?recorded=true`・four-keys が止まった時と castlist だけが止まった時に 200 で、その所だけに訳・聞く先の設定が無い時・400 `ValidationException` の写し・頭の帯と入口の link）（道具は `crates/server/tests/common/`。偽の four-keys は `common/four_keys.rs`） |
| browser | 出した版の castlist・artifact-shelf・pagetray・four-keys と、同じ commit の callboard を、それぞれが自分で取った port（`127.0.0.1:0`）で起動し（castlist は 2.2.1 から、pagetray は 2.1.1 から、artifact-shelf は 1.0.0 から、four-keys は 0.1.0 から、取った port を起動した行に出す）、それぞれの API で見本を置き、Chromium で開く。相関図（WebGL をソフトで描く Chromium で、筋とセッションと線の数・セッションと課題の名を押した先・重ねた説明・絞り・色・絵が空でないこと・WebGL の無い browser の文・console の誤りと CSP の違反が 0）、相関図のセッションのパネルの中身、期間の欄・前のタイムラインと前のセッションの一覧・プロフィールの道が相関図へ送られること・消したセッションの表の引数の付いた URL が相関図で開くこと、使用量の表（図と幅の欄が無いこと）・セッションのパネルの節「使用量」（見本の数の行は、castlist の `PutUsage` で置く）、引数の誤りの画面、課題の一覧（課題ごと → 課題のやりとり・返事待ちの絞り・英語・新着の印）、課題のやりとり（棒の色と幅・行を開く・時間の軸を絞る・英語・新着の印）、メッセージの一覧（新着の知らせでの差し替え・つなぎ直し・続きの頁）、ページの一覧（本文の枠・新着と未読・返事と判定の印・file を上げる・続きの頁）、Four Keys の頁（four-keys の API で repo とデプロイを置き、週の棒と repo の行が出ること・記した物だけ）、相手の castlist と pagetray が画面を持たないことを見る | `e2e/`（Playwright。CI の job `e2e`。Node の依存の弱点は job `advisories` の `pnpm audit`） |
| 単体 | 外に触らない純な関数（メッセージの記録を往復と片道に分ける `src/ui/exchanges.rs` と、課題のやりとりの棒の位置・本文の中の link `src/ui/thread.rs` と、課題ごとのまとめ `src/ui/tasks.rs`。セッションごとの帯の決め方 `src/ui/presence.rs` と時刻の目盛り `src/ui/ticks.rs` は、前のタイムラインの並べる計算（castlist から試験ごと移した物。4.0.0 で消した）から、試験ごと移した。CI の帯の決め方（課題の Key の読み方・待ちと実行の間・落ちの時刻） `src/ui/network_ci.rs`。使用量のまとめる計算と model と役割ごとの行列 `src/ui/usage_summary.rs` と、セッションのパネルの図の座標の計算 `src/ui/usage_chart.rs` と、絞りのラベルの候補 `src/ui/usage_labels.rs`。Four Keys の頁の週の数の計算（窓・週の境・推し量りの差と負の差・障害率・中央・欠けた週・額の週・repo の表・取り込みの時刻）`src/ui/four_keys_summary.rs` と、週の棒の座標と数の字（長さの字の境） `src/ui/four_keys.rs`） | 各 file の `#[cfg(test)]` |
| 字の見張り | 悪い例を当て（当たった file と行と NG の行まで）、空白を含む path（名指した file・folder・空白を含む folder に clone した repo の既定の見る所）でも当て、無い path と読めない file で落ちる | `ci/test-check-wording.sh`（CI の job `test`） |
| release の版 | tag と `Cargo.toml` の版・`CHANGELOG.md` の節の突き合わせを、通る形と落ちる形で打つ | `ci/test-check-release-version.sh`（CI の job `test`） |
| 同じ tag の image が無いかの確かめ | release が image を置く前に使う `ci/check-image-absent.sh` を、偽の docker で打つ（無いと確かに分かった時だけ通り、もうある時と、あるか無いかを聞けない時は落ちる） | `ci/test-check-image-absent.sh`（CI の job `test`） |
| latest の判定 | release の tag が、rc を除いていちばん新しい版か（image に `latest` も付けるか）を、新しい版・古い版・版の数の大きさ・rc・古い版の直し・誤った引数で打つ | `ci/test-is-newest-release.sh`（CI の job `test`） |
| release の手順 | `ci/release.sh prepare` が、写した `Cargo.toml`・`Cargo.lock`・`CHANGELOG.md` の決めた行だけを替えること（rc の版も）、要る版を書いていない節に注意を出すこと、版の形の誤り・今と同じ版・`## Unreleased` の節が無い・その版の節がもうある時に、file を替えずに落ちることと、`tag`・`check` の引数の誤りと、`check` が ghcr.io の答え（在る・無い・聞けない）を読み分けることを、偽の gh と curl で打つ（網と本物の gh には触らない） | `ci/test-release.sh`（CI の job `test`） |
| image の取り | image を先に取る script を、偽の docker で打つ（途中で落ちる・答えずに止まる時は取り直し、在らない image・digest と、digest の違いと、login の断りはすぐ落ちる。`--build-args` の時は、ECR Public の断りと使い切りで予備から取る） | `ci/test-pull-image.sh`（CI の job `test`） |
| 本の作り | 本を作る `ci/docs-build.sh`（mdbook は `\{{#include …}}` の先が無くても exit 0 で終わるので、ERROR・WARN の行が出たら落とす。SUMMARY.md の章の file が無い時は、`book.toml` の `create-missing = false` で mdbook が落ちる）を、偽の mdbook で打つ。`--with-mdbook` では、本物の mdbook で、日本語の本の写し（そのまま・include の先が無い・章の file が無い）も作る | `ci/test-docs-build.sh`（CI の job `test`）・`ci/test-docs-build.sh --with-mdbook`（docs.yml と push の前の確かめ） |
| image | 空の image の中で起動し、出した版の castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch の image に名で届き（入口の「つながっています」が 4 つ。actions-stopwatch は入口に出ないので、材料の `ci` で見る）、相関図と材料の道が本物の castlist を通して、Four Keys の頁が本物の four-keys を通して出て、断るべき物を断り、止める合図で終わる | `ci/smoke-image.sh <image>`（CI の job `image`） |

## 待たせない書き方

並列に来る問い合わせを、互いに待たせない。

- handler はみな `async`。tokio の糸を塞ぐ呼び出し（`std::thread::sleep`・`std::fs` の読み書き・同期の `TcpStream::connect` など）は、`clippy.toml` の `disallowed-methods` で断る（`cargo clippy` が誤りにする）。
- 鍵を握ったままの `await`（`clippy::await_holding_lock`）も誤りにする。
- 試験の道具のうち同期で書く物（`crates/server/tests/server.rs`）は、その file の頭で `disallowed_methods` の断りを外している。`crates/server/src/` では外さない。
- 呼ぶ先（castlist・pagetray）を待つ長さ（`upstream::TIMEOUT`）は、callboard 自身の時間切れ（`REQUEST_TIMEOUT`）より短くする。続けて 2 度聞く所（Four Keys の頁の、ListRepos の後の repo ごとの GetSyncState）は、合わせて `upstream::TIMEOUT` で切る。
