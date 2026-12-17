#!/usr/bin/env bash
# callboard の release を出す。手順と、それぞれの段の訳は、この注に書く（docs の「release を出す」は、ここへの案内だけ）。
#
# 使い方:
#   ci/release.sh prepare <版>          版を上げる file を書き替える（commit・PR・merge は人がする）
#   ci/release.sh tag [--no-push] <版>  origin の main に tag v<版> を打ち、push する
#   ci/release.sh check <版>            release の run を待ち、image・latest・release の中身の一覧・本が出たかを見る
# <版> には v を付けない（例: 5.8.0・5.8.0-rc.1）。tag は v<版>。
# 要る物: git・gh（tag と check。gh auth login を済ませておく）・curl。macOS の bash（3.2）でも動く書き方にする。
# 試験は ci/test-release.sh（prepare と、引数の誤りと、check が ghcr.io の答えを読み分けるか。CI の job test）。
#
# ■ 出すのは release の workflow だけ
# image は public で、だれでも取って中を見られる。出すのは release の workflow（.github/workflows/release.yml）だけで、
# 手元から image を push しない（手元の build には、commit していない file と、自分の home の path が入りうる）。
# この script も image を作らず、置かない。打つのは tag だけで、その先は workflow がする。
# callboard に CLI は無いので、release に付ける file も無い。
#
# ■ 置いた時から public
# この repo は public で、image に repo を指す label を付けて置くので、package は初めの release から、だれでも pull できる
# （castlist・pagetray はそうだった）。人が見られるのは tag を打つ前だけ。だから、workflow の確かめ（job check）を置く前に置いてあり、
# 決まりを緩める PR（ci/ の file・.dockerignore・Containerfile）は、よく見てから merge する。
#
# ■ 流れ
#   1. ci/release.sh prepare <版>
#      Cargo.toml の [workspace.package] の version を上げ（Cargo.lock の callboard の版も替える）、CHANGELOG.md の
#      `## Unreleased` の節を `## <版>` にし、docs/src/index.md の「v<版> を出した」の行を替える。README.md は本への link だけで、
#      版を書かない。英語の本も版を書かない（日本語の本の概要を指す）。
#      本は、release の workflow が image を置けた時に tag の commit から出て、tag は打ち直さないので、tag の前に替える。
#      CHANGELOG.md の節には、呼ぶ先（castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch）の要る版を書く（無ければ prepare が注意を出す）。
#   2. 書き替えた file を commit し、PR を出して merge する（CI が通ってから）。
#   3. ci/release.sh tag <版>
#      origin の main の先に tag を打って push する。打つ前に、main の Cargo.toml・CHANGELOG.md・docs/src/index.md が版に合うかと、
#      前の release の run が終わっているかを見る（本は release の run の終わりに出るので、先に打った版の run が後で終わると、
#      古い版の本が残る。だから、続けて打たない）。
#      roster のメンバーは素の git push を打たないので、--no-push を付けて tag だけを打ち、roster push --tag v<版> で push する
#      （roster push --tag は、tag の commit が origin の main に在る時だけ push する）。Product Manager が自分の terminal で打つ時は、
#      --no-push を付けない（この script が git push origin v<版> を打つ）。
#   4. release の workflow が動く（ここは人の手が要らない）:
#      - check（書き込みの権限が無い）: tag が Cargo.toml の初めの `version = "…"` と合い、CHANGELOG.md にその節があるか
#        （ci/check-release-version.sh）・tag が main の上にあるか・image の中身の一覧・設定・秘密の走査（ci/check-image.sh。
#        docs の「release を出す」の「image に入る物」）・動くか（ci/smoke-image.sh）を見る。1 つでも落ちれば、push は動かず、image は出ない。
#      - push（packages: write と、release を書くための contents: write）: 確かめたその image を、作り直さずに
#        ghcr.io/uraitakahito/callboard:v<版> に置き、release に digest と中身の一覧を書く。
#        置くのは、同じ tag が ghcr.io に無いと確かに分かった時だけ（ci/check-image-absent.sh）。もうあれば止め、あるか無いかを聞けない時も、
#        3 度聞いてから何も置かずに止める。
#      - latest: tag が rc を除いていちばん新しい版の時だけ（ci/is-newest-release.sh）、置いたその image（同じ digest）に tag latest も
#        付ける（docs の「起動と運用」の命令は latest を取る）。rc と、新しい版の後に出した古い版の直しは、latest を動かさない。
#      - docs: push が通った時だけ、docs の workflow（.github/workflows/docs.yml）を呼び、tag の commit の本を
#        GitHub Pages（https://uraitakahito.github.io/callboard/）に出す。check か push が落ちれば docs は動かず、公開した本は
#        前の版を指したまま（出ていない image の版を書いた概要を出さない）。tag の push だけでは、docs の workflow は本を出さない。
#   5. ci/release.sh check <版>
#      run を待ち、次を見る。どれかが違えば、何をするかを出して exit 1。
#      - job が通ったか。落ちた job に合わせて、打つ命令を出す（下の「落ちた時」）。
#      - job docs / deploy が skipped でなく通ったか（結びが誤って deploy の if が偽になると、job は skipped で run は緑になる）。
#      - release の中身の一覧が ci/image-contents.txt と同じか（callboard-server と licenses だけ）。この時、image はもう public。
#        違っていたら、下の「決まり」の「機微な物が出てしまった時」をする。
#      - ghcr.io の v<版> の digest が release の digest と同じか。latest を付ける版なら、latest も同じ digest か。
#      - 公開した本の概要の頁に「v<版> を出した」があるか（GitHub Pages の配りの cache で遅れるので、しばらく待って見直す）。
#   6. roster で、.callboard-version を新しい版にする PR を出す（DevOps Engineer メンバーが、この版で起動する。roster の docs の「開発」）。
#   7. DevOps Engineer メンバーに、docs の「起動と運用」の「停止・再起動・バージョンアップ」を頼む（roster では roster ask devops）。
#      castlist・pagetray の版も上げる release なら、先に castlist・pagetray を上げてから callboard を上げる（新しい操作を呼ぶ callboard を、
#      古い castlist・pagetray に向けると、その画面が 503 になる）。
#   6・7 は別の repo と別のメンバーの手なので、この script はしない（check の終わりに出す）。
#
# ■ 落ちた時（check が、落ち方に合わせて命令を出す。流し直しは人が打つ）
# - check が落ちた: image も本も出ていない。gh run view <id> --log-failed で訳を見て直し、次の版で出す（出した tag は打ち直さない）。
# - push が、同じ tag の image が「在るか無いかを決められない」で落ちた: まだ何も置いていない。ghcr.io が戻ってから、
#   gh run rerun <release の run の id> --failed で落ちた job から流し直す。
# - image を ghcr.io に置けたのに本が出なかった（docs だけが落ちた・push が image を置いた後の段（digest で取り直す・release を書く）で落ちた）:
#   - 落ちたのが docs だけなら、gh run rerun <release の run の id> --failed で、落ちた job だけを流し直す（通った push は流し直されず、
#     どの run で本を出したかが run に残る）。
#   - 落ちたのが latest だけの時も、gh run rerun <id> --failed で流し直す（latest だけが落ちても、本は出ている。流し直すまで、
#     latest は前の版を指す）。
#   - image を置いた後に push が落ちた時は、run を流し直さない（push は「同じ tag がもうある」で必ず落ちる）。本は gh workflow run docs.yml --ref v<版> で
#     tag の本を出す（日が経って run を流し直せない時も、これ）。release を書けていなければ、書くのは別の手（Product Manager に知らせる）。
#   - GitHub Pages の環境は、main と tag v* からの公開を許している。--ref main で出すと、tag の後に main へ入った文も出る。
#
# ■ 決まり
# - 出した tag は打ち直さない（digest が変わり、書き留めた値と合わなくなる）。直す時は、次の版を出す。
# - rc: tag に -rc. の付く物（v<版>-rc.<n>。Cargo.toml の版も CHANGELOG.md の節も <版>-rc.<n>）は、GitHub の pre-release にする。
#   作り方と確かめは、ほかの tag と同じ。
# - image は Containerfile で作る（server の crate crates/server（package callboard）の binary callboard-server を /callboard-server に置く）。
#   確かめは ci/smoke-image.sh <image>。
# - 戻す時: 前の版の image で再起動するだけ（data を持たないので、戻す物は無い）。roster の .callboard-version を先に戻す（新しい版のままだと、
#   次に再起動する時に、また新しい版で起動してしまう）。
# - 機微な物が出てしまった時: GitHub の package の画面で、その版を消す。秘密なら、すぐ替える（消しても、pull した人の手元には残る前提で動く）。
#   直して次の版を出し、ci/ の決まりに、同じ物を止める形を足す。
set -euo pipefail

REPO=${RELEASE_REPO:-uraitakahito/callboard}
IMAGE_PATH=uraitakahito/callboard
PAGES_URL=https://uraitakahito.github.io/callboard/
here=$(cd "$(dirname "$0")" && pwd)
root=$(dirname "$here")

ng() {
  echo "NG: $*" >&2
  exit 1
}
usage() {
  echo "NG: 命令か引数が違う。使い方:" >&2
  sed -n 's/^#   ci\/release.sh/ci\/release.sh/p' "$0" >&2
  exit 1
}
need() {
  local c
  for c in "$@"; do
    command -v "$c" >/dev/null 2>&1 || ng "$c が無い（ci/release.sh の頭の「要る物」）"
  done
}

# <版> が、数 3 つ（と -rc.<n>）か。v を付けた物は断る（tag と取り違えないため）。
check_version() {
  local v=$1
  [ -n "$v" ] || usage
  case "$v" in v*) ng "版に v を付けない（例: ${v#v}）。tag は v${v#v}" ;; esac
  grep -qE '^[0-9]+\.[0-9]+\.[0-9]+(-rc\.[0-9]+)?$' <<<"$v" ||
    ng "版「${v}」の形が違う（<数>.<数>.<数> か <数>.<数>.<数>-rc.<数>）"
}

# 1. 版を上げる file を書き替える。commit はしない（差分を見てから、人が PR にする）。
prepare() {
  [ "$#" -eq 1 ] || usage
  local version=$1 current tmp n
  check_version "$version"
  current=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)
  [ -n "$current" ] || ng "Cargo.toml に \`version = \"…\"\` の行が無い"
  [ "$version" != "$current" ] || ng "Cargo.toml はもう ${version}"
  ! grep -qxF "## $version" "$root/CHANGELOG.md" || ng "CHANGELOG.md に ${version} の節がもうある"
  if git -C "$root" rev-parse --git-dir >/dev/null 2>&1; then
    [ -z "$(git -C "$root" tag -l "v$version")" ] || ng "tag v${version} はもうある（出した tag は打ち直さない。次の版にする）"
  fi
  # 書き替える前に、みな替えられるかを見る（途中で落ちて、半分だけ替わった形にしない）。
  n=$(grep -cxF '## Unreleased' "$root/CHANGELOG.md" || true)
  [ "$n" = 1 ] || ng "CHANGELOG.md に \`## Unreleased\` の節が 1 つでない（${n} 個）。出す前の変更は、この節に書いておく"
  # shellcheck disable=SC2016 # ` は字のまま当てる。
  n=$(grep -cE '^v[0-9][^ ]* を出した（image は `ghcr\.io/uraitakahito/callboard:v[^`]*`）' "$root/docs/src/index.md" || true)
  [ "$n" = 1 ] || ng "docs/src/index.md に「v<版> を出した（image は …）」の行が 1 つでない（${n} 個）"
  n=$(grep -cxF 'name = "callboard"' "$root/Cargo.lock" || true)
  [ "$n" = 1 ] || ng "Cargo.lock に callboard の package が 1 つでない（${n} 個）"

  tmp=$(mktemp)
  # Cargo.toml: 初めの `version = "…"` の行（[workspace.package] の版。release の workflow が tag と突き合わせる行）。
  awk -v v="$version" '!done && /^version = "[^"]*"$/ { print "version = \"" v "\""; done = 1; next } { print }' \
    "$root/Cargo.toml" >"$tmp" && cat "$tmp" >"$root/Cargo.toml"
  # Cargo.lock: name = "callboard" の次の version の行（cargo を通さずに替える。cargo update は ほかの crate の版も動かしうる）。
  awk -v v="$version" 'prev == "name = \"callboard\"" && /^version = / { print "version = \"" v "\""; prev = $0; next } { print; prev = $0 }' \
    "$root/Cargo.lock" >"$tmp" && cat "$tmp" >"$root/Cargo.lock"
  # CHANGELOG.md: `## Unreleased` を `## <版>` に。
  awk -v v="$version" '$0 == "## Unreleased" { print "## " v; next } { print }' \
    "$root/CHANGELOG.md" >"$tmp" && cat "$tmp" >"$root/CHANGELOG.md"
  # docs/src/index.md: 「v<版> を出した（image は `…:v<版>`）」の版の 2 か所。
  sed -E "s/^v[0-9][^ ]* を出した（image は \`ghcr\\.io\\/uraitakahito\\/callboard:v[^\`]*\`）/v$version を出した（image は \`ghcr.io\\/uraitakahito\\/callboard:v$version\`）/" \
    "$root/docs/src/index.md" >"$tmp" && cat "$tmp" >"$root/docs/src/index.md"
  rm -f "$tmp"

  # 替わったかを見直す（workflow の check と同じ突き合わせ）。
  "$here/check-release-version.sh" "v$version" "$root" >/dev/null
  grep -A1 -xF 'name = "callboard"' "$root/Cargo.lock" | grep -xF "version = \"$version\"" >/dev/null || ng "Cargo.lock の callboard の版を替えられなかった"
  grep -qF "v$version を出した（image は \`ghcr.io/uraitakahito/callboard:v$version\`）" "$root/docs/src/index.md" ||
    ng "docs/src/index.md の版を替えられなかった"

  # 節に、呼ぶ先の要る版が書いてあるか（書き方は決まっていないので、字だけ見て、無ければ注意を出す）。
  if ! awk -v h="## $version" '$0 == h { on = 1; next } on && /^## / { exit } on' "$root/CHANGELOG.md" | grep '要る版' >/dev/null; then
    echo "注意: CHANGELOG.md の ${version} の節に、呼ぶ先（castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch）の要る版が書いてない。足してから PR にする" >&2
  fi
  echo "${current} → ${version} に書き替えた（Cargo.toml・Cargo.lock・CHANGELOG.md・docs/src/index.md）。"
  echo "次: 差分を commit して PR を出し、CI が通ったら merge する。その後 ci/release.sh tag ${version}"
}

# 2. origin の main の先に tag を打ち、push する。
tag() {
  local push=1
  if [ "${1-}" = --no-push ]; then
    push=0
    shift
  fi
  [ "$#" -eq 1 ] || usage
  local version=$1 tag commit work running
  check_version "$version"
  tag=v$version
  need git gh
  git -C "$root" fetch --quiet origin main
  git -C "$root" fetch --quiet --tags origin
  ! git -C "$root" rev-parse -q --verify "refs/tags/$tag" >/dev/null || ng "tag $tag はもうある（出した tag は打ち直さない。次の版にする）"
  commit=$(git -C "$root" rev-parse origin/main)

  # main の file が、出す版に合うか（release の workflow の check と同じ突き合わせを、tag を打つ前に手元でする）。
  work=$(mktemp -d)
  # shellcheck disable=SC2064 # work は local で、EXIT の時にはもう無い。今の値を書き込む。
  trap "rm -rf '$work'" EXIT
  git -C "$root" show "$commit:Cargo.toml" >"$work/Cargo.toml"
  git -C "$root" show "$commit:CHANGELOG.md" >"$work/CHANGELOG.md"
  "$here/check-release-version.sh" "$tag" "$work" >/dev/null ||
    ng "origin の main（${commit}）が ${version} に合わない。先に ci/release.sh prepare ${version} の PR を merge する"
  git -C "$root" show "$commit:docs/src/index.md" | grep -F "$tag を出した" >/dev/null ||
    ng "origin の main の docs/src/index.md が「${tag} を出した」でない（本は tag の commit から出るので、tag の前に替える）"

  # 前の release の run が終わっているか（続けて打つと、古い版の本が後から出て残りうる）。
  running=$(gh api "repos/$REPO/actions/workflows/release.yml/runs?per_page=20" \
    --jq '[.workflow_runs[] | select(.status != "completed")] | length')
  [ "$running" = 0 ] || ng "release の run が ${running} 個、まだ終わっていない。終わってから打つ"

  git -C "$root" tag "$tag" "$commit"
  echo "tag ${tag} を ${commit} に打った。"
  if [ "$push" = 1 ]; then
    git -C "$root" push origin "refs/tags/$tag"
    echo "次: ci/release.sh check ${version}"
  else
    echo "次: roster push --tag ${tag} で push し、ci/release.sh check ${version}"
  fi
}

# ghcr.io の image の tag の digest を出す（認証の要らない pull の token で、manifest の頭だけを読む）。
# 空を出すのは、無い（404）と答えた時だけ。ほかの答え（429・5xx・網の落ち）を「無い」と読むと、check の案内を誤るので、止める。
registry_digest() {
  local ref=$1 token head code digest
  local again="image が出ているかは分からない。ghcr.io が戻ってから ci/release.sh check を打ち直す"
  token=$(curl -fsS "https://ghcr.io/token?scope=repository:$IMAGE_PATH:pull" | sed -n 's/.*"token":"\([^"]*\)".*/\1/p') || true
  [ -n "$token" ] || ng "ghcr.io の token を取れない。$again"
  # 終わりの行に状態の code を足す（網が落ちたら 000）。
  head=$(curl -sS -I -w 'code: %{http_code}\n' -H "Authorization: Bearer $token" \
    -H 'Accept: application/vnd.docker.distribution.manifest.v2+json, application/vnd.docker.distribution.manifest.list.v2+json, application/vnd.oci.image.manifest.v1+json, application/vnd.oci.image.index.v1+json' \
    "https://ghcr.io/v2/$IMAGE_PATH/manifests/$ref" | tr -d '\r') || true
  code=$(sed -n 's/^code: //p' <<<"$head")
  [ "$code" != 404 ] || return 0
  digest=$(sed -n 's/^[Dd]ocker-[Cc]ontent-[Dd]igest: *//p' <<<"$head")
  if [ "$code" != 200 ] || [ -z "$digest" ]; then
    ng "ghcr.io に tag $ref の digest を聞けない（状態 ${code:-無し}）。$again"
  fi
  echo "$digest"
}

# 3. release の run を待ち、出た物を見る。
check() {
  [ "$#" -eq 1 ] || usage
  local version=$1 tag id status jobs fail=0 latest want_latest digest got body seen also
  check_version "$version"
  tag=v$version
  need git gh curl

  # tag の push から run が見えるまで、少しかかる。
  id=
  for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
    id=$(gh api "repos/$REPO/actions/workflows/release.yml/runs?event=push&branch=$tag&per_page=1" --jq '.workflow_runs[0].id // empty')
    [ -z "$id" ] || break
    sleep 10
  done
  [ -n "$id" ] || ng "$tag の release の run が見えない（tag を push したか: git ls-remote --tags origin $tag）"
  echo "release の run: https://github.com/$REPO/actions/runs/$id"
  # ふだんは 5 分ほどで終わる。job ごとの上限（release.yml の timeout-minutes）があるので、ここでは区切らない。
  while :; do
    status=$(gh api "repos/$REPO/actions/runs/$id" --jq .status)
    [ "$status" != completed ] || break
    echo "待っている（${status}）…"
    sleep 30
  done

  jobs=$(gh api "repos/$REPO/actions/runs/$id/jobs?per_page=50" --jq '.jobs[] | "\(.name)\t\(.conclusion)"')
  result() { printf '%s\n' "$jobs" | awk -F'\t' -v n="$1" '$1 == n { print $2 }'; }
  echo "$jobs"

  if [ "$(result check)" != success ]; then
    ng "check が通らなかった。image も本も出ていない。gh run view $id --log-failed で訳を見て直し、次の版で出す（出した tag は打ち直さない）"
  fi

  digest=$(registry_digest "$tag")
  if [ "$(result push)" != success ]; then
    [ -n "$digest" ] || ng "push が image を置く前に落ちた。image も本も出ていない。gh run view $id --log-failed で訳を見る。「在るか無いかを決められない」なら、ghcr.io が戻ってから gh run rerun $id --failed で流し直す。ほかは直して、次の版で出す"
    echo "NG: push が、image を置いた後で落ちた（image は ${digest} で出ている）。run は流し直さない（「同じ tag がもうある」で必ず落ちる）。" >&2
    echo "    本は gh workflow run docs.yml --ref $tag で出す。release を書けていなければ（gh release view $tag）、Product Manager に知らせる。" >&2
    exit 1
  fi

  # release の digest と中身の一覧。
  body=$(gh api "repos/$REPO/releases/tags/$tag" --jq .body)
  # shellcheck disable=SC2016 # ` は字のまま当てる。
  got=$(printf '%s\n' "$body" | sed -n 's/^digest: `\(sha256:[0-9a-f]*\)`$/\1/p')
  if [ -z "$digest" ] || [ "$got" != "$digest" ]; then
    echo "NG: ghcr.io の $tag の digest（${digest:-無い}）が、release の digest（${got:-無い}）と違う" >&2
    fail=1
  fi
  if ! diff <(printf '%s\n' "$body" | grep -E '^[dfl] \./') "$here/image-contents.txt" >&2; then
    echo "NG: release の中身の一覧が ci/image-contents.txt と違う（上の差）。image はもう public。ci/release.sh の頭の注の「機微な物が出てしまった時」をする" >&2
    fail=1
  fi

  # latest。付ける版かは、workflow と同じ script で決める。
  git -C "$root" fetch --quiet --tags origin
  want_latest=$("$here/is-newest-release.sh" "$tag" "$root")
  if [ "$want_latest" = true ]; then
    latest=$(registry_digest latest)
    if [ "$(result latest)" != success ] || [ "$latest" != "$digest" ]; then
      echo "NG: latest（${latest:-無い}）が、この版の digest を指していない。gh run rerun $id --failed で job latest を流し直す（流し直すまで、latest は前の版を指す）" >&2
      fail=1
    fi
  fi

  # 本。deploy が skipped なら、run は緑でも本は出ていない。
  case "$(result 'docs / deploy')" in
    success) ;;
    skipped)
      echo "NG: job docs / deploy が skipped（deploy の if を見直す）。本は gh workflow run docs.yml --ref $tag で出す" >&2
      fail=1
      ;;
    *)
      echo "NG: 本が出ていない。gh run rerun $id --failed で、落ちた job だけを流し直す" >&2
      fail=1
      ;;
  esac
  if [ "$fail" = 0 ]; then
    # GitHub Pages の配りの cache で、出てから見えるまで数分かかることがある。
    seen=0
    for _ in 1 2 3 4 5 6 7 8 9 10; do
      if curl -fsS "$PAGES_URL" 2>/dev/null | grep -F "$tag を出した" >/dev/null; then
        seen=1
        break
      fi
      sleep 30
    done
    if [ "$seen" = 0 ]; then
      echo "NG: ${PAGES_URL} に 5 分待っても「${tag} を出した」が無い（deploy は通った。少し置いて開き直す）" >&2
      fail=1
    fi
  fi
  [ "$fail" = 0 ] || exit 1

  also=
  [ "$want_latest" != true ] || also='。latest も同じ'
  echo "${tag} を出した（${digest}${also}）。本も出た。"
  echo "次（この script はしない）:"
  echo "  - roster で .callboard-version を ${tag} にする PR を出す"
  echo "  - DevOps Engineer メンバーに、docs の「起動と運用」の「停止・再起動・バージョンアップ」を頼む（roster ask devops）。"
  echo "    castlist・pagetray の版も上げる release なら、先にそちらを上げる"
}

cmd=${1-}
[ "$#" -gt 0 ] && shift
case "$cmd" in
  prepare) prepare "$@" ;;
  tag) tag "$@" ;;
  check) check "$@" ;;
  *) usage ;;
esac
