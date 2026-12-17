#!/usr/bin/env bash
# image が、空の image の中で起き、/healthz に答え、外の Host と browser からの書き込みを断り、
# 入口の画面と CSS が CSP の決まりどおりに出て、取り込んだ script の許しの文が /licenses/ で読めて、castlist・artifact-shelf・pagetray・four-keys に名で届き、
# 一覧・タイムライン・相関図・プロフィール・使用量が castlist の API を、メッセージの一覧が pagetray の API を、ページの一覧・file を上げる道が
# artifact-shelf の API を、Four Keys の頁が four-keys の API を、新着の知らせの中継が artifact-shelf と pagetray の流れを通して動き、止める合図で（流れを開いたままでも）自分から終わり、
# 起こし直しても答えるかを見る。
# 呼ぶ先は、出した版の castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch の image（ghcr.io の物を digest で取る）を、同じ network に起こす。
# 使い方: ci/smoke-image.sh <image>
# container の名は smoke-callboard で始める（callboard・castlist・artifact-shelf・pagetray の設定の守りの match（--name callboard など）に当てないため）。
# 手元で流す時は、名と port を SMOKE_NAME・SMOKE_PORT で替えられる（既定は smoke-callboard と 18813。
# 動いている pagetray・castlist・callboard の port（8801・8802・8803）とは別の port にする）。
set -euo pipefail

usage='使い方: ci/smoke-image.sh <image>'
image=${1:?$usage}
if [ $# -ne 1 ]; then
  echo "$usage" >&2
  exit 2
fi
name=${SMOKE_NAME:-smoke-callboard}
port=${SMOKE_PORT:-18813}
url=http://127.0.0.1:$port
tmp=${RUNNER_TEMP:-/tmp}
here=$(cd "$(dirname "$0")" && pwd)
# 呼ぶ先（出した版の image と版。ci/upstream.env）。版は、定義を取った tag（ci/gen.sh）と同じにする（下で突き合わせる）。
# shellcheck source=ci/upstream.env
. "$here/upstream.env"
castlist=$CASTLIST_IMAGE
castlist_version=$CASTLIST_VERSION
shelf=$ARTIFACT_SHELF_IMAGE
shelf_version=$ARTIFACT_SHELF_VERSION
pagetray=$PAGETRAY_IMAGE
pagetray_version=$PAGETRAY_VERSION
four_keys=$FOUR_KEYS_IMAGE
four_keys_version=$FOUR_KEYS_VERSION
stopwatch=$ACTIONS_STOPWATCH_IMAGE
stopwatch_version=$ACTIONS_STOPWATCH_VERSION
# 定義を取った版と、ここで起こす image の版がずれていないか（片方だけ上げると、古い image を相手に通ってしまう）。
for pair in "CASTLIST_TAG:$castlist_version" "ARTIFACT_SHELF_TAG:$shelf_version" "PAGETRAY_TAG:$pagetray_version" "FOURKEYS_TAG:$four_keys_version" \
  "ACTIONS_STOPWATCH_TAG:$stopwatch_version"; do
  tag=$(sed -n "s/^${pair%%:*}=v\(.*\)\$/\1/p" "$here/gen.sh")
  if [ "$tag" != "${pair#*:}" ]; then
    echo "NG: ci/gen.sh の ${pair%%:*}（v${tag}）と、ci/upstream.env の版（${pair#*:}）が違う" >&2
    exit 1
  fi
done

up() {
  for _ in $(seq 1 40); do
    if curl -fsS "$url/healthz"; then return; fi
    sleep 0.5
  done
  return 1
}
# 後片付け: container と network を消す（落ちた時は、消す前に log を出す）。
cleanup() {
  for c in "$name" "$name-castlist" "$name-shelf" "$name-pagetray" "$name-four-keys" "$name-stopwatch"; do
    if docker inspect "$c" >/dev/null 2>&1; then docker logs "$c" || true; fi
    docker rm -f -v "$c" >/dev/null 2>&1 || true
  done
  docker network rm "$name-net" >/dev/null 2>&1 || true
}
trap cleanup EXIT

# 同じ network の container は、名で引ける。呼ぶ先は host に出さない（callboard だけが聞く）。
docker network create "$name-net" >/dev/null
docker run -d --name "$name-castlist" --network "$name-net" "$castlist"
docker run -d --name "$name-shelf" --network "$name-net" "$shelf"
docker run -d --name "$name-pagetray" --network "$name-net" "$pagetray"
docker run -d --name "$name-four-keys" --network "$name-net" "$four_keys"
# token は使われない字（測る repo を登録しないので、収集は GitHub に聞かない）。
docker run -d --name "$name-stopwatch" --network "$name-net" -e ACTIONS_STOPWATCH_TOKEN=smoke "$stopwatch"
docker run -d --name "$name" --network "$name-net" -p "127.0.0.1:$port:8080" \
  -e "CALLBOARD_CASTLIST_URL=http://$name-castlist:8080" \
  -e "CALLBOARD_ARTIFACT_SHELF_URL=http://$name-shelf:8080" \
  -e "CALLBOARD_PAGETRAY_URL=http://$name-pagetray:8080" \
  -e "CALLBOARD_FOUR_KEYS_URL=http://$name-four-keys:8080" \
  -e "CALLBOARD_ACTIONS_STOPWATCH_URL=http://$name-stopwatch:8809" \
  "$image"
up | tee "$tmp/healthz.json"
jq -e '.status == "ok" and (.version | length > 0) and (.now | length > 0)' "$tmp/healthz.json" >/dev/null
code() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
test "$(code -H 'Host: evil.example' "$url/healthz")" = 403
test "$(code -X POST -H 'Origin: https://evil.example' --data '{}' "$url/")" = 403
# 断る答えは、castlist・artifact-shelf・pagetray の誤りと同じ restJson1 の形（header に型の名・本文は JSON の message）。
for header in 'Host: evil.example' 'Origin: https://evil.example'; do
  curl -s -D "$tmp/forbidden-head.txt" -o "$tmp/forbidden.json" -X POST -H "$header" --data '{}' "$url/"
  tr -d '\r' <"$tmp/forbidden-head.txt" | grep -qix 'x-amzn-errortype: forbidden'
  jq -e '.message | length > 0' "$tmp/forbidden.json" >/dev/null
done
# どの画面も <head> で読む、字の差し替えの script 4 つ（AI-50。この順。?v= は外して比べる）。
i18n_scripts='<script src="/static/vendor/i18next-27.2.9.min.js">
<script src="/static/locales/ja.js">
<script src="/static/locales/en.js">
<script src="/static/i18n.js">'
# 画面の script が、字の差し替えの 4 つ（と、引数の物）とちょうど同じで、どれも src で読むだけ（中身の無い tag）か。
# 使い方: scripts_are <file> <名> [<4 つの後に続く script の tag>…]
scripts_are() {
  local file=$1 label=$2 want=$i18n_scripts got
  shift 2
  for extra in "$@"; do want="$want"$'\n'"$extra"; done
  got=$(grep -oiE '<script[^>]*>' "$file" | sed -E 's/\?v=[0-9a-f]+"/"/')
  if [ "$got" != "$want" ]; then
    echo "NG: $label の script が、字の差し替えの 4 つと決まった物でない: $got" >&2
    exit 1
  fi
  if [ "$(grep -oiE '<script[^>]*></script>' "$file" | grep -c '')" != "$(grep -oiE '<script' "$file" | grep -c '')" ]; then
    echo "NG: $label に中身のある（inline の）script がある" >&2
    exit 1
  fi
}
# 入口: CSP が付き（crates/server/src/lib.rs の CSP と同じ字）、inline の script と style が無く（script は字の差し替えの 4 つだけ）、
# callboard の CSS を読む。
csp="default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
# 呼ぶ先が起きるまで、少し待つ（入口は、呼ぶ先が答えなくても 200 で「届きません」と出す）。
for _ in $(seq 1 40); do
  curl -fsS -D "$tmp/head.txt" -o "$tmp/index.html" "$url/"
  if ! grep -qF '届きません' "$tmp/index.html"; then break; fi
  sleep 0.5
done
tr -d '\r' <"$tmp/head.txt" | grep -qixF "content-security-policy: $csp"
if grep -qiE '<style|style=' "$tmp/index.html"; then
  echo "NG: 入口に inline の style がある" >&2
  exit 1
fi
scripts_are "$tmp/index.html" 入口
grep -qF '<link rel="stylesheet" href="/static/site.css' "$tmp/index.html"
# castlist・artifact-shelf・pagetray・four-keys に、container の名で届き、Host: 127.0.0.1 で聞けている（どれも、ほかの Host を断る）。
if grep -qF '届きません' "$tmp/index.html"; then
  echo "NG: 入口が、呼ぶ先に届かないと出した" >&2
  cat "$tmp/index.html" >&2
  exit 1
fi
# four-keys の聞く先は任意（3.2.0 から）。ここでは書くので、4 つが「つながっています」（書かない時の「設定がありません」は、
# crates/server/tests/home.rs が見る）。
test "$(grep -cF 'つながっています' "$tmp/index.html")" = 4
if grep -qF '設定がありません' "$tmp/index.html"; then
  echo "NG: four-keys の聞く先を書いたのに、入口が「設定がありません」と出した" >&2
  exit 1
fi
grep -qF "<code>$castlist_version</code>" "$tmp/index.html"
grep -qF "<code>$shelf_version</code>" "$tmp/index.html"
grep -qF "<code>$pagetray_version</code>" "$tmp/index.html"
grep -qF "<code>$four_keys_version</code>" "$tmp/index.html"
curl -fsS -D "$tmp/css-head.txt" -o "$tmp/site.css" "$url/static/site.css"
tr -d '\r' <"$tmp/css-head.txt" | grep -qi '^content-type: text/css'
tr -d '\r' <"$tmp/css-head.txt" | grep -qix 'x-content-type-options: nosniff'
test -s "$tmp/site.css"
test "$(code "$url/no/such")" = 404
# 相関図: 同じ CSP が付き、inline の style が無く、script は callboard が配る物を src で読むだけ（どの画面も読む字の差し替えの 4 つ
# （i18next・訳 2 つ・i18n.js。AI-50）と、束ねた 3D の library と network.js。AI-47）。束ねた library の CSS も callboard の file で読む。
curl -fsS -D "$tmp/network-head.txt" -o "$tmp/network.html" "$url/graph/network"
tr -d '\r' <"$tmp/network-head.txt" | grep -qixF "content-security-policy: $csp"
if grep -qiE '<style|style=' "$tmp/network.html"; then
  echo "NG: 相関図に inline の style がある" >&2
  exit 1
fi
scripts_are "$tmp/network.html" 相関図 '<script src="/static/vendor/network3d.min.js">' '<script src="/static/network.js">'
grep -qE '<link rel="stylesheet" href="/static/vendor/network3d\.css\?v=[0-9a-f]+">' "$tmp/network.html"
grep -qF 'data-src="/api/network/lanes"' "$tmp/network.html"
# 知らない引数は 400。図の下に在ったセッションの表（t-5r6d で消した）の引数は、落として 308 で送る。
test "$(code "$url/graph/network?nope=1")" = 400
test "$(curl -s -o /dev/null -w '%{http_code} %{redirect_url}' "$url/graph/network?label=tpm.key:x&kind=ai&limit=2")" = "308 $url/graph/network?label=tpm.key:x"
# 相関図の script・字の差し替えの script と、取り込んだ i18next: JavaScript の型で、static/ の物と同じ字。
for path in static/network.js static/i18n.js static/vendor/i18next-27.2.9.min.js; do
  curl -fsS -D "$tmp/js-head.txt" -o "$tmp/got.js" "$url/$path"
  tr -d '\r' <"$tmp/js-head.txt" | grep -qi '^content-type: application/javascript'
  tr -d '\r' <"$tmp/js-head.txt" | grep -qix 'x-content-type-options: nosniff'
  cmp -s "$tmp/got.js" "$here/../$path" || {
    echo "NG: 配る $path が repo の物と違う" >&2
    exit 1
  }
done
# 訳の 2 つ: JavaScript の型で、訳の JSON を callboardLocales に置く script（画面が読む ?v= の付いた path で）。
for lang in ja en; do
  href=$(grep -oE "/static/locales/$lang\.js\?v=[0-9a-f]+" "$tmp/network.html")
  curl -fsS -D "$tmp/js-head.txt" -o "$tmp/got.js" "$url$href"
  tr -d '\r' <"$tmp/js-head.txt" | grep -qi '^content-type: application/javascript'
  tr -d '\r' <"$tmp/js-head.txt" | grep -qix 'x-content-type-options: nosniff'
  grep -qF "(window.callboardLocales ??= {}).$lang = {" "$tmp/got.js"
done
curl -fsS -D "$tmp/icon-head.txt" -o /dev/null "$url/static/icon.svg"
tr -d '\r' <"$tmp/icon-head.txt" | grep -qi '^content-type: image/svg+xml'
# 束ねた 3D の library（相関図が読む。vendor/network3d/）と、その CSS: 型どおりで、static/vendor/ の物と同じ字。
for path in static/vendor/network3d.min.js static/vendor/network3d.css; do
  curl -fsS -D "$tmp/asset-head.txt" -o "$tmp/got.asset" "$url/$path"
  case $path in
    *.js) tr -d '\r' <"$tmp/asset-head.txt" | grep -qi '^content-type: application/javascript' ;;
    *.css) tr -d '\r' <"$tmp/asset-head.txt" | grep -qi '^content-type: text/css' ;;
  esac
  tr -d '\r' <"$tmp/asset-head.txt" | grep -qix 'x-content-type-options: nosniff'
  cmp -s "$tmp/got.asset" "$here/../$path" || {
    echo "NG: 配る $path が repo の物と違う" >&2
    exit 1
  }
done
# 画面が browser に配る、取り込んだ script の許しの文（/licenses/<名>）: text で返り、入口の足が指す。決めた名のほかは 404。
for lic in i18next-LICENSE network3d-LICENSES.txt; do
  curl -fsS -D "$tmp/lic-head.txt" -o "$tmp/lic.txt" "$url/licenses/$lic"
  tr -d '\r' <"$tmp/lic-head.txt" | grep -qix 'content-type: text/plain; charset=utf-8'
  tr -d '\r' <"$tmp/lic-head.txt" | grep -qix 'x-content-type-options: nosniff'
  grep -q 'Permission is hereby granted' "$tmp/lic.txt"
  grep -qF "href=\"/licenses/$lic\"" "$tmp/index.html"
done
test "$(code "$url/licenses/musl-COPYRIGHT")" = 404
# 相関図の材料の道: 本物の castlist の ListSessions と GetTimeline に聞いて組んだ答え（空の台帳なので、筋もセッションも線も無い）。
curl -fsS -D "$tmp/lanes-head.txt" -o "$tmp/lanes.json" "$url/api/network/lanes"
tr -d '\r' <"$tmp/lanes-head.txt" | grep -qix 'content-type: application/json'
jq -e '.lanes == [] and .sessions == [] and .edges == [] and (.window.to - .window.from == 86400000) and (.ticks | length > 0)' "$tmp/lanes.json" >/dev/null
# CI の材料（ci）: 本物の actions-stopwatch に名で届き、収集が動いていると読める（測る repo が無いので、試みは無い）。
for _ in $(seq 1 40); do
  curl -fsS -o "$tmp/lanes.json" "$url/api/network/lanes"
  if jq -e '.ci.state == "running"' "$tmp/lanes.json" >/dev/null; then break; fi
  sleep 0.5
done
if ! jq -e '.ci | .state == "running" and .repos == [] and .attempts == []' "$tmp/lanes.json" >/dev/null; then
  echo "NG: 相関図の材料の ci が、本物の actions-stopwatch を読めていない: $(jq -c .ci "$tmp/lanes.json")" >&2
  exit 1
fi
# 誤った引数は、誤りの JSON（型の名と訳の鍵）で断る。中継の道（/api/castlist/graph）はもう無い。
test "$(curl -s -D "$tmp/lanes-head.txt" -o "$tmp/lanes.json" -w '%{http_code}' "$url/api/network/lanes?label=x")" = 400
tr -d '\r' <"$tmp/lanes-head.txt" | grep -qix 'x-amzn-errortype: ValidationException'
jq -e '.code == "params.pair"' "$tmp/lanes.json" >/dev/null
test "$(code "$url/api/castlist/graph")" = 404
# 前のセッションの一覧とプロフィール（t-q7bu の 5.0.0 で消した）は、相関図とそのパネルへ 308 で送る。
test "$(curl -s -o /dev/null -w '%{http_code} %{redirect_url}' "$url/actors/?label=tpm.key:x&active_from=2026-11-22T13:00&active_to=2026-11-22T15:00&nope=1")" = "308 $url/graph/network?label=tpm.key:x&from=2026-11-22T13:00&to=2026-11-22T15:00"
test "$(curl -s -o /dev/null -w '%{http_code} %{redirect_url}' "$url/actors/019a0000-0000-7000-8000-0000000000ff")" = "308 $url/graph/network?session=019a0000-0000-7000-8000-0000000000ff"
# 前のタイムライン（AI-47 で消した）は、相関図へ 308 で送る。
test "$(curl -s -o /dev/null -w '%{http_code} %{redirect_url}' "$url/graph/timeline?label=tpm.key:x")" = "308 $url/graph/network?label=tpm.key:x"
# 使用量: 同じ CSP が付き、inline の script と style が無く、本物の castlist（2.1.0 からの ListUsage。空の台帳）に聞いた答えを出す。
curl -fsS -D "$tmp/page-head.txt" -o "$tmp/page.html" "$url/usage/"
tr -d '\r' <"$tmp/page-head.txt" | grep -qixF "content-security-policy: $csp"
if grep -qiE '<style|style=' "$tmp/page.html"; then
  echo "NG: usage/ に inline の style がある" >&2
  exit 1
fi
scripts_are "$tmp/page.html" usage/
grep -qF 'この期間に、数の記録はありません' "$tmp/page.html"
test "$(code "$url/usage/?nope=1")" = 400
# Four Keys の頁: 同じ CSP が付き、inline の script と style が無く、本物の four-keys（空の記録）の API（GetMetrics・ListChanges・
# ListIncidents・ListGaps・ListRepos）と castlist の使用量に聞いた答えを出す（4 週の棒と、空の repo の表。どこにも訳が出ない）。
curl -fsS -D "$tmp/page-head.txt" -o "$tmp/page.html" "$url/four-keys/"
tr -d '\r' <"$tmp/page-head.txt" | grep -qixF "content-security-policy: $csp"
if grep -qiE '<style|style=' "$tmp/page.html"; then
  echo "NG: four-keys/ に inline の style がある" >&2
  exit 1
fi
scripts_are "$tmp/page.html" four-keys/
test "$(grep -oF '<g class="week">' "$tmp/page.html" | grep -c '')" = 4
if grep -qF '聞けません' "$tmp/page.html"; then
  echo "NG: Four Keys の頁が、呼ぶ先に聞けないと出した" >&2
  cat "$tmp/page.html" >&2
  exit 1
fi
test "$(code "$url/four-keys/?recorded=1")" = 400
# セッションのパネルの断片: castlist に無いセッションは 404 で、訳をパネルに書く（castlist に聞いた答え）。
test "$(curl -s -o "$tmp/panel.html" -w '%{http_code}' "$url/graph/network/session/019a0000-0000-7000-8000-0000000000ff")" = 404
grep -qF 'そのセッションは無い' "$tmp/panel.html"
# メッセージの一覧: 同じ CSP が付き、inline の style が無く、script は callboard が配る 1 つを src で読むだけ。本物の pagetray（空の置き場）の
# API（ListMessages と、1.2.0 からの GetMessageFacets）に聞いた答えを出す。
curl -fsS -D "$tmp/messages-head.txt" -o "$tmp/messages.html" "$url/messages"
tr -d '\r' <"$tmp/messages-head.txt" | grep -qixF "content-security-policy: $csp"
if grep -qiE '<style|style=' "$tmp/messages.html"; then
  echo "NG: メッセージの一覧に inline の style がある" >&2
  exit 1
fi
scripts_are "$tmp/messages.html" メッセージの一覧 '<script src="/static/messages.js">'
grep -qF '合うメッセージは無い' "$tmp/messages.html"
grep -qF 'data-events="/api/events"' "$tmp/messages.html"
curl -fsS -D "$tmp/js-head.txt" -o "$tmp/got.js" "$url/static/messages.js"
tr -d '\r' <"$tmp/js-head.txt" | grep -qi '^content-type: application/javascript'
cmp -s "$tmp/got.js" "$here/../static/messages.js" || {
  echo "NG: 配る static/messages.js が repo の物と違う" >&2
  exit 1
}
# pagetray が断る引数は、pagetray の訳を書いた 400 の画面。
test "$(curl -s -o "$tmp/messages.html" -w '%{http_code}' "$url/messages?at=zz")" = 400
grep -qF 'pagetray が引数を断りました' "$tmp/messages.html"
# 課題の一覧: 空の置き場なので、行が無い（同じ CSP・inline の style が無い・script は callboard が配る 1 つ）。
curl -fsS -D "$tmp/tasks-head.txt" -o "$tmp/tasks.html" "$url/messages/tasks"
tr -d '\r' <"$tmp/tasks-head.txt" | grep -qixF "content-security-policy: $csp"
if grep -qiE '<style|style=' "$tmp/tasks.html"; then
  echo "NG: 課題の一覧に inline の style がある" >&2
  exit 1
fi
scripts_are "$tmp/tasks.html" 課題の一覧 '<script src="/static/tasks.js">'
grep -qF '合う課題は無い' "$tmp/tasks.html"
# 課題のやりとり: 空の置き場には記録が無いので、同じ CSP の付いた 404 の画面（pagetray の API に聞いた答え）。配る script は repo の物。
test "$(curl -s -D "$tmp/thread-head.txt" -o "$tmp/thread.html" -w '%{http_code}' "$url/messages/tasks/K-1")" = 404
tr -d '\r' <"$tmp/thread-head.txt" | grep -qixF "content-security-policy: $csp"
grep -qF 'その Key のメッセージの記録はありません' "$tmp/thread.html"
curl -fsS -D "$tmp/js-head.txt" -o "$tmp/got.js" "$url/static/tasks.js"
tr -d '\r' <"$tmp/js-head.txt" | grep -qi '^content-type: application/javascript'
cmp -s "$tmp/got.js" "$here/../static/tasks.js" || {
  echo "NG: 配る static/tasks.js が repo の物と違う" >&2
  exit 1
}
# ページの一覧: この画面だけの CSP（本文の枠と図に、pagetray の link の頭を足した物。設定を書いていないので、既定の
# http://127.0.0.1:8801）が付き、inline の style が無く、script は字の差し替えの 4 つと、callboard が配る 1 つ。本物の artifact-shelf（空の置き場）の
# API（ListPages と、1.3.0 からの GetPageFacets）に聞いた答えを出す。
pages_csp="default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' blob: http://127.0.0.1:8801; connect-src 'self'; frame-src http://127.0.0.1:8801; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
curl -fsS -D "$tmp/pages-head.txt" -o "$tmp/pages.html" "$url/pages/"
tr -d '\r' <"$tmp/pages-head.txt" | grep -qixF "content-security-policy: $pages_csp"
if grep -qiE '<style|style=' "$tmp/pages.html"; then
  echo "NG: ページの一覧に inline の style がある" >&2
  exit 1
fi
scripts_are "$tmp/pages.html" ページの一覧 '<script src="/static/pages.js">'
grep -qF '合うページは無い' "$tmp/pages.html"
curl -fsS -o "$tmp/got.js" "$url/static/pages.js"
cmp -s "$tmp/got.js" "$here/../static/pages.js" || {
  echo "NG: 配る static/pages.js が repo の物と違う" >&2
  exit 1
}
test "$(code "$url/pages/?kind=a&kind=b")" = 400
# file を上げる道: この callboard の画面の form からの要求（Origin が自分）だけを通し、本物の artifact-shelf に、役割 product-manager で置く
# （browser が書いた役割は読まない）。ほかの site・Origin の無い要求は 403 で、何も置かない。
printf 'hello' >"$tmp/upload.txt"
up_path='api/artifact-shelf/projects/smoke/keys/K-1/files?name=a.txt&role=tpm'
test "$(code -X POST -H 'Origin: https://evil.example' -H 'Content-Type: text/plain' --data-binary "@$tmp/upload.txt" "$url/$up_path")" = 403
test "$(code -X POST -H 'Content-Type: text/plain' --data-binary "@$tmp/upload.txt" "$url/$up_path")" = 403
test "$(curl -s -o "$tmp/uploaded.json" -w '%{http_code}' -X POST -H "Origin: $url" -H 'Content-Type: text/plain' --data-binary "@$tmp/upload.txt" "$url/$up_path")" = 201
jq -e '.role == "product-manager" and .workspace == "" and .name == "a" and .n == "1" and .size == 5' "$tmp/uploaded.json" >/dev/null
# 種類の合わない中身は、artifact-shelf が断った訳（415）が、そのまま返る。
test "$(code -X POST -H "Origin: $url" -H 'Content-Type: image/png' --data-binary "@$tmp/upload.txt" "$url/api/artifact-shelf/projects/smoke/keys/K-1/files?name=b.png")" = 415
# Key の画面に、上げた file が 1 つだけ出る。
curl -fsS -o "$tmp/key.html" "$url/pages/?project=smoke&key=K-1"
test "$(grep -c 'data-file=' "$tmp/key.html")" = 1
grep -qF 'data-file="/smoke/K-1/files/a-1.txt"' "$tmp/key.html"
grep -qF 'data-upload="/api/artifact-shelf/projects/smoke/keys/K-1/files"' "$tmp/key.html"
# 新着の知らせの中継: 本物の artifact-shelf と pagetray の流れ（SSE）につながる。流れは終わらないので、頭を見たら切る（curl は時間切れの 28 で終わる）。
curl -s -N -D "$tmp/events-head.txt" -o /dev/null --max-time 2 "$url/api/events" || test $? = 28
tr -d '\r' <"$tmp/events-head.txt" | grep -qi '^HTTP/1.1 200'
tr -d '\r' <"$tmp/events-head.txt" | grep -qix 'content-type: text/event-stream'
# 止める合図（SIGTERM）で、自分から終わるか（PID 1 は受け口が無いと合図を無視する）。新着の知らせの流れを開いたままでも、
# 流れを閉じて終わる（閉じないと、browser が切るまで終われず、docker が 10 秒後に SIGKILL で落とす: 終わりの code が 137 になる）。
curl -s -N -o /dev/null "$url/api/events" &
stream=$!
sleep 1
kill -0 "$stream"
docker stop "$name"
test "$(docker inspect -f '{{.State.ExitCode}}' "$name")" = 0
# 開いていた流れは、callboard が閉じる（流れを途中で壊さずに閉じれば、curl は 0 で終わる）。
wait "$stream"
docker start "$name"
up
# 起きた時の行に、版と聞く先が出る（grep -q に pipe でつながない: grep が先に終わると、書く側が SIGPIPE で落ちる）。
logs=$(mktemp)
docker logs "$name" >"$logs" 2>&1
grep -q "callboard .* listen=0.0.0.0:8080 castlist=http://$name-castlist:8080 pagetray=http://$name-pagetray:8080 artifact-shelf=http://$name-shelf:8080 four-keys=http://$name-four-keys:8080 actions-stopwatch=http://$name-stopwatch:8809" "$logs"
grep -q 'signal SIGTERM' "$logs"
rm -f "$logs"
# 呼ぶ先を止めても、callboard は生きていると答え、入口は届かないと出す。
# artifact-shelf を止める: ページの一覧・file を上げる道・新着の知らせの中継は 503（中継は、restJson1 の形の Unavailable）、
# メッセージの一覧は動く。
docker stop "$name-shelf" >/dev/null
curl -fsS "$url/healthz" >/dev/null
curl -fsS -o "$tmp/index.html" "$url/"
test "$(grep -cF 'つながっています' "$tmp/index.html")" = 3
test "$(grep -cF '届きません' "$tmp/index.html")" = 1
test "$(curl -s -o "$tmp/pages.html" -w '%{http_code}' "$url/pages/")" = 503
grep -qF 'artifact-shelf に聞けません' "$tmp/pages.html"
test "$(code -X POST -H "Origin: $url" -H 'Content-Type: text/plain' --data-binary "@$tmp/upload.txt" "$url/$up_path")" = 503
test "$(curl -s -D "$tmp/events-head.txt" -o "$tmp/events.json" -w '%{http_code}' --max-time 10 "$url/api/events")" = 503
tr -d '\r' <"$tmp/events-head.txt" | grep -qix 'x-amzn-errortype: unavailable'
grep -qF 'artifact-shelf' "$tmp/events.json"
test "$(code "$url/messages")" = 200
# pagetray も止める: メッセージの一覧も 503。
docker stop "$name-pagetray" >/dev/null
test "$(curl -s -o "$tmp/messages.html" -w '%{http_code}' "$url/messages")" = 503
grep -qF 'pagetray に聞けません' "$tmp/messages.html"
echo "image は動く: ${image}"
