# release を出す

image は public で、だれでも取って中を見られる。**出すのは release の workflow（`.github/workflows/release.yml`）だけ**で、手元から `push` しない（手元の build には、commit していない file と、自分の home の path が入りうる）。callboard に CLI は無いので、release に付ける file も無い。

1. `Cargo.toml` の `[workspace.package]` の `version` を上げ（`Cargo.lock` の `callboard` の版も替わる）、`CHANGELOG.md` に `## <version>` の節を足し、`docs/src/index.md` の「v<版> を出した」の字を替える PR を merge する（`README.md` は本への link だけで、版を書かない）（本は release の workflow が image を置けた時に tag の commit から出て、tag は打ち直さないので、tag の前に替える）。節には、呼ぶ先（castlist・pagetray）の要る版を書く。
2. main のその commit に tag を打って push する: `git tag v<version>` を打ち、別の回に `roster push --tag v<version>` で push する（roster のメンバーは素の `git push` を打たない。`roster push --tag` は tag の commit が origin の main に在る時だけ push する）。Product Manager が自分の terminal で打つ時は `git push origin v<version>`。
3. workflow の `check`（書き込みの権限が無い）が、tag が `Cargo.toml` の初めの `version = "…"` と合い CHANGELOG.md にその節があるか（`ci/check-release-version.sh`）・tag が main の上にあるか・image の中身の一覧・設定・秘密の走査（下の「image に入る物」）・動くか（`ci/smoke-image.sh`）を見る。**1 つでも落ちれば、`push` は動かず、image は出ない。**
4. `push`（`packages: write` と、release を書くための `contents: write`）が、確かめたその image（作り直さない）を `ghcr.io/uraitakahito/callboard:v<version>` に置き、release に digest と中身の一覧を書く。同じ tag がもう ghcr.io にあれば置かない。続く `latest` が、tag が rc を除いていちばん新しい版の時だけ（`ci/is-newest-release.sh`）、置いたその image（同じ digest）に tag `latest` も付ける（[起動と運用](run.md)の命令は `latest` を取る）。rc と、新しい版の後に出した古い版の直しは、`latest` を動かさない。
5. release の中身の一覧が「`callboard-server` と `licenses`（file 7 つ。下の「image に入る物」）だけ」であることを見る（この時、image はもう public。違っていたら、すぐ下の「機微な物が出てしまった時」をする）。
6. `push` が通ると、release の workflow の job `docs` が docs の workflow（`.github/workflows/docs.yml`）を呼び、tag の commit の本を GitHub Pages（https://uraitakahito.github.io/callboard/）に出す。出たのを見る: release の run で job `docs / deploy` が skipped でなく通ったこと（結びが誤って deploy の if が偽になると、job は skipped で run は緑になる）と、[概要](index.md)の頁の「v<版> を出した」が新しい版であること。`check` か `push` が落ちれば `docs` は動かず、公開した本は前の版を指したまま（出ていない image の版を書いた[概要](index.md)を出さない）。tag の push だけでは、docs の workflow は本を出さない。
   - image を ghcr.io に置けたのに本が出なかった時（`docs` だけが落ちた・`push` が image を置いた後の段（digest で取り直す・release を書く）で落ちた）は、本を出し直す:
     - 落ちたのが `docs` だけなら、`gh run rerun <release の run の id> --failed` で落ちた job だけを流し直す（通った `push` は流し直されず、どの run で本を出したかが run に残る）。
     - 落ちたのが `latest` だけの時も、`gh run rerun <release の run の id> --failed` で流し直す（`latest` だけが落ちても、本は出ている。流し直すまで、`latest` は前の版を指す）。
     - `push` が落ちた時は、run を流し直さない（`push` は「同じ tag がもうある」で必ず落ちる）。本は `gh workflow run docs.yml --ref v<version>` で tag の本を出す（日が経って run を流し直せない時も、これ）。release を書けていなければ、書くのは別の手（Product Manager に知らせる）。
     - GitHub Pages の環境は、`main` と tag `v*` からの公開を許している。`--ref main` で出すと、tag の後に main へ入った文も出る。
   - tag を続けて打つ時は、前の release の run が終わってから打つ（本は release の run の終わりに出るので、先に打った版の run が後で終わると、古い版の本が残る）。
7. roster で、`.callboard-version` を新しい版にする PR を出す（DevOps Engineer メンバーが、この版で起動する。roster の docs の「開発」）。
8. DevOps Engineer メンバーに、[起動と運用](run.md) の「停止・再起動・バージョンアップ」を頼む（roster では `roster ask devops`）。castlist・pagetray の版も上げる release なら、先に castlist・pagetray を上げてから callboard を上げる（新しい操作を呼ぶ callboard を、古い castlist・pagetray に向けると、その画面が 503 になる）。

- 出した tag は打ち直さない（digest が変わり、書き留めた値と合わなくなる）。直す時は、次の版を出す。
- **rc**: tag に `-rc.` の付く物（`v<版>-rc.<n>`。`Cargo.toml` の版も `CHANGELOG.md` の節も `<版>-rc.<n>`）は、GitHub の pre-release にする。作り方と確かめは、ほかの tag と同じ。
- image は `Containerfile` で作る（server の crate `crates/server`（package `callboard`）の binary `callboard-server` を `/callboard-server` に置く）。確かめは `ci/smoke-image.sh <image>`。
- **戻す時**: 前の版の image で再起動するだけ（data を持たないので、戻す物は無い）。roster の `.callboard-version` を先に戻す（新しい版のままだと、次に再起動する時に、また新しい版で起動してしまう）。
- **機微な物が出てしまった時**: GitHub の package の画面で、その版を消す。秘密なら、すぐ替える（消しても、pull した人の手元には残る前提で動く）。直して次の版を出し、`ci/` の決まりに、同じ物を止める形を足す。
- **置いた時から public**: この repo は public で、image に repo を指す label を付けて置くので、package は初めの release から、だれでも pull できる見込み（castlist・pagetray はそうだった）。人が見られるのは、tag を打つ前だけ。だから、3 の確かめを push の前に置いてあり、決まりを緩める PR（`ci/` の file・`.dockerignore`・`Containerfile`）は、よく見てから merge する。

## image に入る物

image は外に出す物なので、入ってよい物を決めてあり、CI（job `image` と release の `check`。どちらも `ci/check-image.sh`）が毎回確かめる。1 つでも違えば落ちる。

| 見る物 | 決まり | 書いてある所 |
|---|---|---|
| build の中に入る物 | 名指した source だけ（履歴・CI の設定・試験・手元の file は入れない） | `.dockerignore` |
| image の file | binary 1 つ（`callboard-server`）と、許しの文の `/licenses`（file 7 つ）だけ。layer は 2 枚 | `ci/image-contents.txt` |
| 許しの文（`/licenses`） | 第三者の crate の一覧 `callboard-server.third-party.txt`（cargo-about が build の段で `Cargo.lock` から作る）・Rust の std とその依存の `rust-std-COPYRIGHT.html`（toolchain の `COPYRIGHT-library.html`）・static に入る musl libc の `musl-COPYRIGHT`・LICENSE の file も authors も持たない crate の著作権の行の `third-party-holders.txt`・取り込んだ script の `i18next-LICENSE`・束ねた script の `network3d-LICENSES.txt`（`static/vendor/` の写し）・callboard の `callboard-LICENSE`。型どおりの文の crate が、みな authors か著作権の行を持つ | `about.toml`・`about.hbs`・`licenses/`・`ci/check-licenses.sh` |
| 設定 | 環境変数は待ち受けの 1 つだけ（聞く先は、動かす時に渡す）。label は `org.opencontainers.image.source`・`version`・`revision` だけ。開ける port は 8080 だけ | `ci/check-image.sh` の頭 |
| binary の中の字 | home の path・mail の形・秘密の鍵や token の頭が無い。gitleaks も掛ける（source にも） | `ci/scan-binary.sh`・`ci/strings-deny.txt`・`ci/strings-allow.txt` |
| 動くか | 空の image の中で起動し、外の Host と browser からの書き込みを断り（断る答えは restJson1 の形）、出した版の castlist と pagetray の image に名で届き、画面（相関図も）と CSS と script が CSP の決まりどおりに出て、取り込んだ script の許しの文が `/licenses/` で読めて、相関図の材料の道（`/api/network/lanes`）が本物の castlist に聞いて答え、止める合図で終わって再起動できる | `ci/smoke-image.sh <image>` |

- binary には、画面の template・CSS・script・tab の印と、取り込んだ i18next（MIT。`static/vendor/`）と、束ねた network3d（相関図の 3D の library。`vendor/network3d/`）が埋め込まれる。i18next は npm の物と同じかを `ci/check-vendor.sh` が、network3d は lock から束ね直した物と同じかを `ci/check-bundle.sh` が見る。
- 許しの文の一覧は、build の段で `cargo about generate --frozen --fail` が作る（cargo-about は release の binary を digest で確かめて取る）。許しの式を読めない crate・`about.toml` の clarify の checksum と違う file があれば、build が落ちる。`ci/check-licenses.sh` が落ちたら、その crate の LICENSE の file が crate の中に在れば `about.toml` に clarify を足し、無ければ upstream の LICENSE の著作権の行を `licenses/third-party-holders.txt` に足す。`deny.toml` に許しを足したら、`about.toml` の `accepted` にも足す。
- static に入る musl libc は、Rust の self-contained の musl（Rust の版で決まる。Rust の source の `src/ci/docker/scripts/musl.sh` の `MUSL=`。今は 1.2.5）で、build の段の image（Alpine）の musl は link されない。Rust の版（`rust-toolchain.toml` と build の段の image）を替える時は、その版の `musl.sh` を見るか、build の段で `cargo rustc --release --locked … -- --print link-args` を 1 度流して `crt1.o`・`-lc` が `…/lib/self-contained/` から来るのを見て、版が替わっていれば `licenses/musl-COPYRIGHT` をその版の COPYRIGHT に替える。
- build に秘密は要らない。`Containerfile` に `ARG` を書かず、`--build-arg`・`--secret` を使わない。label は、release の workflow が `--label` で付ける 3 つだけ。
- 出どころの記録（provenance・SBOM）は付けない。付ける時は、中身を見てから。
- release の workflow は、確かめる job（書き込みの権限が無い）と、置く job（`packages: write`・`contents: write`）に分かれている。置く job は、確かめた image の file を受け取り、checksum を見てから、そのまま置く。
- 決まりを変える時（file を足す・通す字を足す）は、PR で見える形で上の file を直す。
