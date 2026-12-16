# release を出す

release は [`ci/release.sh`](https://github.com/uraitakahito/callboard/blob/main/ci/release.sh) で出す。手順と、それぞれの段の訳（落ちた時・rc・戻す時・機微な物が出てしまった時）は、script の頭の注に書いてある。

```sh
ci/release.sh prepare <版>   # 版を上げる（Cargo.toml・Cargo.lock・CHANGELOG.md の Unreleased の節・概要の版）。差分を PR にして merge する
ci/release.sh tag <版>       # origin の main に tag v<版> を打って push する
ci/release.sh check <版>     # release の run を待ち、image・latest・release の中身の一覧・本が出たかを見る
```

- image は public。出すのは release の workflow（`.github/workflows/release.yml`）だけで、手元から image を push しない。script も tag を打つだけ。
- roster のメンバーは `tag --no-push` で tag だけを打ち、`roster push --tag v<版>` で push する。
- 出た後に、roster の `.callboard-version` を上げる PR を出し、DevOps Engineer メンバーに[起動と運用](run.md)の「停止・再起動・バージョンアップ」を頼む（`check` の終わりにも出る）。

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
- 決まりを変える時（file を足す・通す字を足す）は、PR で見える形で上の file を直す。許しの文の直し方・musl の版・build に秘密を使わないこと・release の job の分け方は、それぞれの file（`ci/check-licenses.sh`・`about.toml`・`Containerfile`・`.github/workflows/release.yml`）の注にある。
