#!/usr/bin/env bash
# 字の見張り（ci/check-wording.sh）が、悪い例を「当たった」訳で落とすかを見る（当てなければ落とす）。
# 終了コードだけでなく、当たった file と行と NG の行が stderr に出ることまで見る（script が壊れて落ちただけ、を通さない）。
# 空白を含む path も見る: 名指した file と、空白を含む folder に clone した repo を既定の見る所のまま流した時（t-5w6b）。
# macOS の bash（3.2）でも動く書き方にする。
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)

fail() {
  echo "NG: $*" >&2
  exit 1
}

# 悪い例 1 つ: exit 1 で、stderr に「<file>:<行>:」と「NG: <NG の文の頭>」が出る。
# 使い方: expect_hit <file> <行> [<script>]（script の既定は、この folder の check-wording.sh に file を名指して流す）
expect_hit() {
  local file=$1 line=$2 script=${3-} err status=0
  if [ -n "$script" ]; then
    err=$("$script" 2>&1 >/dev/null) || status=$?
  else
    err=$("$here/check-wording.sh" "$file" 2>&1 >/dev/null) || status=$?
  fi
  [ "$status" -eq 1 ] || fail "$file: exit 1 でない（${status}）: $err"
  printf '%s\n' "$err" | grep -qF "$file:$line:" || fail "$file: 当たった file と行が出ない: $err"
  printf '%s\n' "$err" | grep -q '^NG: 公開する字' || fail "$file: NG の行が出ない: $err"
}

# 名指した悪い例（3 つの見張りのどれにも、1 つ以上ある）。
expect_hit "$here/testdata/bad-wording.md" 3
expect_hit "$here/testdata/bad-label.md" 2
expect_hit "$here/testdata/bad-words.md" 3
expect_hit "$here/testdata/bad-usage.md" 3
expect_hit "$here/testdata/bad-context.md" 3
expect_hit "$here/testdata/bad-agent-type.md" 3
expect_hit "$here/testdata/bad-agent-type.md" 5
expect_hit "$here/testdata/bad-seat.md" 3
expect_hit "$here/testdata/bad-old-names.md" 3
expect_hit "$here/testdata/bad-old-names.md" 5
expect_hit "$here/testdata/bad-machine.md" 3
expect_hit "$here/testdata/bad-machine.md" 5
expect_hit "$here/testdata/bad-machine.md" 7
expect_hit "$here/testdata/bad-panel.md" 3
expect_hit "$here/testdata/bad-panel.md" 5

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# 空白を含む folder に置いた悪い例を名指す。
mkdir "$tmp/with space"
for name in bad-wording bad-words bad-usage; do
  cp "$here/testdata/$name.md" "$tmp/with space/$name.md"
done
expect_hit "$tmp/with space/bad-wording.md" 3
expect_hit "$tmp/with space/bad-words.md" 3
expect_hit "$tmp/with space/bad-usage.md" 3
# folder を名指しても、中の file の名が空白で割れない。
status=0
err=$("$here/check-wording.sh" "$tmp/with space" 2>&1 >/dev/null) || status=$?
[ "$status" -eq 1 ] || fail "空白を含む folder を名指して exit 1 でない（${status}）: $err"
printf '%s\n' "$err" | grep -qF "$tmp/with space/bad-wording.md:3:" || fail "空白を含む folder の中の file が当たらない: $err"

# 空白を含む folder に clone した repo を、既定の見る所のまま流す。見る所をみな作り、悪い字を 1 か所ずつ入れる。
# 使い方: fresh_repo <folder>（当たらない repo を作る）
fresh_repo() {
  local repo=$1
  rm -rf "$repo"
  mkdir -p "$repo/ci" "$repo/docs/src" "$repo/templates" "$repo/static/locales" "$repo/crates/server/src"
  cp "$here/check-wording.sh" "$repo/ci/"
  printf '# 試し\n\nmacOS でも動く。\n' >"$repo/README.md"
  # CHANGELOG.md の前の節には「費え」「席」「盤」が残ってよい。
  printf '# 変わったこと\n\n費え の画面を足した。いちばん長い文脈の列を足した。席ごとの帯を足した。アクターの表と担当の色を足した。callboard を動かす機械の外からは届かない。図の横にセッションの盤を足した。\n' >"$repo/CHANGELOG.md"
  printf '# 本\n\nラベルで絞り込む。\n' >"$repo/docs/src/index.md"
  printf '<p>稼働中</p>\n' >"$repo/templates/index.html"
  printf '{"state": "稼働中"}\n' >"$repo/static/locales/ja.json"
  printf 'fn main() {}\n' >"$repo/crates/server/src/main.rs"
  printf 'const a = 1;\n' >"$repo/static/app.js"
}
repo="$tmp/clone with space/callboard"
fresh_repo "$repo"
"$repo/ci/check-wording.sh" >/dev/null 2>&1 || fail "空白を含む folder の、当たらない repo で落ちた"
printf '# 本\n\nこの Mac で動かす。\n' >"$repo/docs/src/index.md"
expect_hit "$repo/docs/src/index.md" 3 "$repo/ci/check-wording.sh"
fresh_repo "$repo"
printf 'fn main() {\n    // 居た間\n}\n' >"$repo/crates/server/src/main.rs"
expect_hit "$repo/crates/server/src/main.rs" 2 "$repo/ci/check-wording.sh"
fresh_repo "$repo"
printf 'const a = "費え";\n' >"$repo/static/app.js"
expect_hit "$repo/static/app.js" 1 "$repo/ci/check-wording.sh"
fresh_repo "$repo"
printf '{"median": "文脈の長さの中央"}\n' >"$repo/static/locales/ja.json"
expect_hit "$repo/static/locales/ja.json" 1 "$repo/ci/check-wording.sh"
fresh_repo "$repo"
printf 'fn main() {\n    // いちばん長い文脈\n}\n' >"$repo/crates/server/src/main.rs"
expect_hit "$repo/crates/server/src/main.rs" 2 "$repo/ci/check-wording.sh"
fresh_repo "$repo"
printf 'fn main() {\n    // 席ごとの帯\n}\n' >"$repo/crates/server/src/main.rs"
expect_hit "$repo/crates/server/src/main.rs" 2 "$repo/ci/check-wording.sh"
fresh_repo "$repo"
printf 'const a = "アクターの表";\n' >"$repo/static/app.js"
expect_hit "$repo/static/app.js" 1 "$repo/ci/check-wording.sh"
fresh_repo "$repo"
printf '{"holder": "担当"}\n' >"$repo/static/locales/ja.json"
expect_hit "$repo/static/locales/ja.json" 1 "$repo/ci/check-wording.sh"
fresh_repo "$repo"
printf 'fn main() {\n    // 同じ機械の中の http://\n}\n' >"$repo/crates/server/src/main.rs"
expect_hit "$repo/crates/server/src/main.rs" 2 "$repo/ci/check-wording.sh"
fresh_repo "$repo"
printf 'fn main() {\n    // セッションの盤\n}\n' >"$repo/crates/server/src/main.rs"
expect_hit "$repo/crates/server/src/main.rs" 2 "$repo/ci/check-wording.sh"
fresh_repo "$repo"
printf '{"task": "課題 {{key}}（課題の盤へ）"}\n' >"$repo/static/locales/ja.json"
expect_hit "$repo/static/locales/ja.json" 1 "$repo/ci/check-wording.sh"
fresh_repo "$repo"
printf '{"limit": "20 万"}\n' >"$repo/static/locales/ja.json"
expect_hit "$repo/static/locales/ja.json" 1 "$repo/ci/check-wording.sh"
# 名指した ja.json も見る（万の字の無い数は通す）。
mkdir -p "$tmp/locales"
printf '{"limit": "200k",\n "tokens": "{{k}}k",\n "x": "2.5万"}\n' >"$tmp/locales/ja.json"
expect_hit "$tmp/locales/ja.json" 3
# 差し込みの後・全角の数字・漢数字の後の「万」も当てる。
for bad in '{{man}} 万' '２０万' '二十万'; do
  printf '{"limit": "200k",\n "x": "%s"}\n' "$bad" >"$tmp/locales/ja.json"
  expect_hit "$tmp/locales/ja.json" 2
done

# 当たらない file は exit 0。
printf '# 見張りの試し\n\nmacOS でも動く。ラベルで絞り込む。\n' >"$tmp/good.md"
"$here/check-wording.sh" "$tmp/good.md" >/dev/null 2>&1 || fail "当たらない file で落ちた"
# コンピューターを指さない「機械」（機械で決まる・機械的に）は通す。
"$here/check-wording.sh" "$here/testdata/good-machine.md" >/dev/null 2>&1 || fail "コンピューターを指さない「機械」で落ちた"
# 前の名「アクター」「担当」を「」で包んで名指す文は通す（locale が C でも）。
"$here/check-wording.sh" "$here/testdata/good-old-names.md" >/dev/null 2>&1 || fail "「」で包んだ前の名で落ちた"
LC_ALL=C "$here/check-wording.sh" "$here/testdata/good-old-names.md" >/dev/null 2>&1 || fail "locale が C の時、「」で包んだ前の名で落ちた"
LC_ALL=C expect_hit "$here/testdata/bad-old-names.md" 3

# 見る path が無ければ exit 1（ほかの path が在っても）。
status=0
"$here/check-wording.sh" "$tmp/nothing-here" >/dev/null 2>&1 || status=$?
[ "$status" -eq 1 ] || fail "見る path が無いのに exit 1 でない（${status}）"
status=0
"$here/check-wording.sh" "$tmp/good.md" "$tmp/nothing-here" >/dev/null 2>&1 || status=$?
[ "$status" -eq 1 ] || fail "在る file と無い path を並べて exit 1 でない（${status}）"

# 読めない file と、中を読めない folder は、当たらないと同じに扱わず exit 1（root は読めるので、root でない時だけ見る）。
if [ "$(id -u)" -ne 0 ]; then
  printf 'ok\n' >"$tmp/unreadable.md"
  chmod 000 "$tmp/unreadable.md"
  status=0
  "$here/check-wording.sh" "$tmp/unreadable.md" >/dev/null 2>&1 || status=$?
  chmod 600 "$tmp/unreadable.md"
  [ "$status" -eq 1 ] || fail "読めない file で exit 1 でない（${status}）"
  mkdir -p "$tmp/docs/locked"
  cp "$here/testdata/bad-wording.md" "$tmp/docs/locked/bad.md"
  # 読める file も並べる（無いと「見る file が無い」で落ち、読めない folder を飛ばしたかを見ない）。
  cp "$tmp/good.md" "$tmp/docs/good.md"
  chmod 000 "$tmp/docs/locked"
  status=0
  "$here/check-wording.sh" "$tmp/docs" >/dev/null 2>&1 || status=$?
  chmod 700 "$tmp/docs/locked"
  [ "$status" -eq 1 ] || fail "中を読めない folder で exit 1 でない（${status}）"
fi

echo "ok: 字の見張りは、悪い例（「」で包まない前の名「アクター」「担当」・コンピューターを指す「機械」・前の呼び方「盤」も）と、空白を含む path（名指した file・folder・clone した repo の既定の見る所）を当て、当たらない file と「」で包んだ前の名を通し、無い path と読めない file・folder で落ちる"
