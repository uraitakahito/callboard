#!/usr/bin/env bash
# ci/release.sh の試験。一時の folder に repo の Cargo.toml・Cargo.lock・docs/src/index.md と、`## Unreleased` の節を見本の節に
# 替えた CHANGELOG.md を写し、prepare を通る形と落ちる形で打つ。tag は引数の誤りだけを見る。check は、引数の誤りと、偽の gh と curl で、
# ghcr.io の答え（在る・無い・聞けない）を読み分けるかを見る（網と本物の gh には触らない）。
# 期待と違えば、その場合を出して exit 1。CI の job `test` が流す。
# 使い方: ci/test-release.sh
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(dirname "$here")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail=0
current=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)
new=999.0.0

# 写しの repo を作る: $1 は folder。CHANGELOG.md は、初めの `## ` の節の前に `## Unreleased` の節を足す
# （$2 が空でなければ、それを節の本文にする。既定は要る版を書いた本文）。
repo() {
  local dir=$1 text=${2:-呼ぶ先の要る版は前の版と同じ。}
  rm -rf "$dir"
  mkdir -p "$dir/ci" "$dir/docs/src"
  cp "$here/release.sh" "$here/check-release-version.sh" "$dir/ci/"
  cp "$root/Cargo.toml" "$root/Cargo.lock" "$dir/"
  cp "$root/docs/src/index.md" "$dir/docs/src/"
  # repo の CHANGELOG.md に Unreleased の節が既にあれば、それを除いてから足す（出す前の変更を書いている間も試験が通るように）。
  awk -v t="$text" '
    $0 == "## Unreleased" { skip = 1; next }
    skip && /^## / { skip = 0 }
    skip { next }
    !done && /^## / { print "## Unreleased"; print ""; print t; print ""; done = 1 }
    { print }' "$root/CHANGELOG.md" >"$dir/CHANGELOG.md"
}
# $1 は場合の名、$2 は期待する exit（0 か 1）、$3 は写しの repo、残りは script の引数。
# 落ちる場合は、exit 1 に加えて、script 自身の「NG: 」の行を求める（script が無くて落ちたのを、通ったと見ない）。
expect() {
  local name=$1 want=$2 dir=$3 got=0
  shift 3
  "$dir/ci/release.sh" "$@" >"$work/out.txt" 2>&1 || got=$?
  if [ "$got" = 1 ] && ! grep '^NG: ' "$work/out.txt" >/dev/null; then got="1（NG: の行が無い）"; fi
  if [ "$got" = "$want" ]; then
    echo "ok: ${name}（exit ${got}）"
  else
    echo "NG: ${name}: exit ${got}（期待は ${want}）" >&2
    sed 's/^/  /' "$work/out.txt" >&2
    fail=1
  fi
}
# $1 は場合の名。残りは、通るべき確かめの命令。
assert() {
  local name=$1
  shift
  if "$@" >/dev/null 2>&1; then
    echo "ok: ${name}"
  else
    echo "NG: ${name}" >&2
    fail=1
  fi
}
# $1 と $2 の file の、違う行の数（diff の < の行の数）。
changed() {
  diff "$1" "$2" | grep -c '^<' || true
}

# 通る形: 4 つの file の、決めた行だけが替わる。
repo "$work/a"
cp -R "$work/a" "$work/a.before"
expect "版を上げる" 0 "$work/a" prepare "$new"
assert "Cargo.toml の初めの version が新しい版" grep -qxF "version = \"$new\"" "$work/a/Cargo.toml"
assert "Cargo.toml で替わったのは 1 行" test "$(changed "$work/a.before/Cargo.toml" "$work/a/Cargo.toml")" = 1
assert "Cargo.lock の callboard の版が新しい版" sh -c "grep -A1 -xF 'name = \"callboard\"' '$work/a/Cargo.lock' | grep -qxF 'version = \"$new\"'"
assert "Cargo.lock で替わったのは 1 行" test "$(changed "$work/a.before/Cargo.lock" "$work/a/Cargo.lock")" = 1
assert "CHANGELOG.md に新しい版の節" grep -qxF "## $new" "$work/a/CHANGELOG.md"
assert "CHANGELOG.md に Unreleased の節が残らない" sh -c "! grep -qxF '## Unreleased' '$work/a/CHANGELOG.md'"
assert "CHANGELOG.md で替わったのは 1 行" test "$(changed "$work/a.before/CHANGELOG.md" "$work/a/CHANGELOG.md")" = 1
assert "docs/src/index.md の版と image の tag が新しい版" \
  grep -qF "v$new を出した（image は \`ghcr.io/uraitakahito/callboard:v$new\`）" "$work/a/docs/src/index.md"
assert "docs/src/index.md で替わったのは 1 行" test "$(changed "$work/a.before/docs/src/index.md" "$work/a/docs/src/index.md")" = 1
assert "要る版を書いた節では注意を出さない" sh -c "! grep -q '^注意: ' '$work/out.txt'"

repo "$work/rc"
expect "rc の版" 0 "$work/rc" prepare "$new-rc.1"
assert "rc の版の節" grep -qxF "## $new-rc.1" "$work/rc/CHANGELOG.md"

repo "$work/note" "画面を替えた。"
expect "要る版を書いていない節" 0 "$work/note" prepare "$new"
assert "要る版を書いていない節では注意を出す" grep -q '^注意: ' "$work/out.txt"

# 落ちる形: どれも file を替えない。
repo "$work/b"
cp -R "$work/b" "$work/b.before"
expect "版に v が付いている" 1 "$work/b" prepare "v$new"
expect "版の数が 2 つ" 1 "$work/b" prepare 999.0
expect "版の後ろに字が足してある" 1 "$work/b" prepare "${new}rc1"
expect "今と同じ版" 1 "$work/b" prepare "$current"
expect "版が無い" 1 "$work/b" prepare
assert "落ちた時は file を替えない" diff -r "$work/b.before" "$work/b"

repo "$work/c"
awk '$0 != "## Unreleased"' "$work/c/CHANGELOG.md" >"$work/c.tmp" && mv "$work/c.tmp" "$work/c/CHANGELOG.md"
cp "$work/c/Cargo.toml" "$work/c.toml"
expect "Unreleased の節が無い" 1 "$work/c" prepare "$new"
assert "Unreleased の節が無い時は Cargo.toml を替えない" diff "$work/c.toml" "$work/c/Cargo.toml"

repo "$work/d"
printf '\n## %s\n' "$new" >>"$work/d/CHANGELOG.md"
expect "その版の節がもうある" 1 "$work/d" prepare "$new"

repo "$work/e"
grep -v 'を出した（image は' "$work/e/docs/src/index.md" >"$work/e.tmp" && mv "$work/e.tmp" "$work/e/docs/src/index.md"
expect "docs/src/index.md に版の行が無い" 1 "$work/e" prepare "$new"

# tag と check は、網と gh に触る前に、版の形で落ちる。
repo "$work/f"
expect "tag の版に v が付いている" 1 "$work/f" tag "v$new"
expect "tag --no-push の版の形が違う" 1 "$work/f" tag --no-push 999.0
expect "check の版の形が違う" 1 "$work/f" check "$new-rc1"

# check: job push が落ちた release で、ghcr.io の答えを読み分ける。gh と curl は偽物で、curl は FAKE_CODE の状態を返す
# （000 は網の落ち、token は token を取れない時、nodigest は 200 なのに digest が無い時）。状態の行は、-w を渡された時だけ出す。
mkdir "$work/bin"
cat >"$work/bin/gh" <<'EOF'
#!/bin/sh
case "$2" in
  */jobs\?*) printf 'check\tsuccess\npush\tfailure\n' ;;
  */runs\?*) echo 1 ;;
  */runs/1) echo completed ;;
  *) echo "偽の gh が知らない引数: $*" >&2; exit 1 ;;
esac
EOF
cat >"$work/bin/curl" <<'EOF'
#!/bin/sh
status=0
for url in "$@"; do [ "$url" != -w ] || status=1; done
code=$FAKE_CODE
[ "$code" != nodigest ] || code=200
case "$url" in
  */token\?*)
    [ "$FAKE_CODE" != token ] || exit 22
    echo '{"token":"t"}'
    ;;
  */manifests/*)
    if [ "$code" != 000 ]; then printf 'HTTP/2 %s\r\n' "$code"; fi
    [ "$FAKE_CODE" != 200 ] || printf 'docker-content-digest: sha256:abc\r\n'
    printf '\r\n'
    [ "$status" = 0 ] || printf 'code: %s\n' "$code"
    [ "$code" != 000 ] || exit 6
    ;;
  *) echo "偽の curl が知らない引数: $*" >&2; exit 1 ;;
esac
EOF
chmod +x "$work/bin/gh" "$work/bin/curl"
# $1 は curl の答え、$2 は出るべき字。「置く前に落ちた」「置いた後で落ちた」は、$2 の時だけ出る。
expect_registry() {
  local word
  FAKE_CODE=$1 PATH="$work/bin:$PATH" expect "check: ghcr.io の答えが $1" 1 "$work/f" check "$new"
  assert "check: 答えが $1 なら「$2」と出す" grep -F "$2" "$work/out.txt"
  for word in 置く前に落ちた 置いた後で落ちた; do
    [ "$word" = "$2" ] || assert "check: 答えが $1 なら「${word}」と出さない" sh -c "! grep -F '$word' '$work/out.txt'"
  done
}
expect_registry 200 置いた後で落ちた
expect_registry 404 置く前に落ちた
for code in 429 503 000; do
  expect_registry "$code" "digest を聞けない（状態 ${code}）"
done
expect_registry nodigest "digest を聞けない（状態 200）"
expect_registry token "token を取れない"

# 命令が無い・知らない命令は、使い方を出して exit 1。
for args in "" "publish $new"; do
  # shellcheck disable=SC2086 # 引数を語に割る。
  if "$work/f/ci/release.sh" $args >"$work/out.txt" 2>&1 || [ "$?" != 1 ] || ! grep -q '^ci/release.sh prepare' "$work/out.txt"; then
    echo "NG: 「${args}」で使い方を出して exit 1 しない" >&2
    fail=1
  else
    echo "ok: 「${args}」で使い方を出す"
  fi
done

[ "$fail" = 0 ] || exit 1
echo "ci/release.sh の試験はみな通った"
