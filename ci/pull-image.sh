#!/usr/bin/env bash
# file に書いた image（<registry>/<名>@sha256:<digest>）を、先に手元（runner）に取る。取り損ねたら、取りだけをやり直す。
# 後の docker build・docker run は、取ってある物を使う。
# 訳: registry（Docker Hub・ghcr.io）との通信は、たまに切れる。2026-12-16 は、docker build が元の image の層を取る途中で
# 4 分止まり、DNS も引けずに落ちた（AI-90）。build ごとやり直すと、本物の落ちも 2 度流れて見えにくくなるので、やり直すのは取りだけ。
# digest で固めてあるので、取り直しても中身は変わらない。
#   - 1 回の取りは PULL_IMAGE_TRY_SECONDS 秒で切る（止まったまま待たない。ふつうは 10 秒ほど）。
#   - 待ちは PULL_IMAGE_WAIT 秒から倍ずつ延ばし、始めから PULL_IMAGE_TOTAL_SECONDS 秒を越えるなら、あきらめて落ちる
#     （数分続く不調を越えられる長さ。回数で切ると、DNS の誤りはすぐ返るので、数十秒で尽きる）。
#   - 在らない image・digest（書き違い）は、待っても直らないので、やり直さずに落ちる。
# やり直したら warning を出す（通った回でも、起きたことが run の画面に残る）。
# 使い方: ci/pull-image.sh <file>…（例: ci/pull-image.sh Containerfile ci/upstream.env）
set -euo pipefail

if [ $# -eq 0 ]; then
  echo "使い方: ci/pull-image.sh <file>…" >&2
  exit 2
fi
try_seconds=${PULL_IMAGE_TRY_SECONDS:-120}
first_wait=${PULL_IMAGE_WAIT:-10}
total_seconds=${PULL_IMAGE_TOTAL_SECONDS:-480}

# 取る前に、どの file にも image が在るかを見る（黙って 0 個を取って通らない）。注の行は読まない。
refs=()
for file in "$@"; do
  found=$(sed '/^[[:space:]]*#/d' "$file" | grep -oE '[a-z0-9.-]+\.[a-z]+/[A-Za-z0-9._/:-]+@sha256:[0-9a-f]{64}') || {
    echo "NG: $file に、digest の付いた image が無い" >&2
    exit 1
  }
  while IFS= read -r ref; do refs+=("$ref"); done <<<"$found"
done

log=$(mktemp)
trap 'rm -f "$log"' EXIT
SECONDS=0
for ref in "${refs[@]}"; do
  wait=$first_wait
  until timeout "$try_seconds" docker pull --quiet "$ref" >"$log" 2>&1; do
    cat "$log" >&2
    if grep -qiE 'manifest unknown|not found|pull access denied|repository does not exist|invalid reference' "$log"; then
      echo "::error::$ref が registry に無い（名か digest の書き違い。やり直さない）"
      exit 1
    fi
    if [ $((SECONDS + wait)) -ge "$total_seconds" ]; then
      echo "::error::$ref を取れないまま ${SECONDS} 秒たった"
      exit 1
    fi
    echo "::warning::$ref を取り損ねた（始めから ${SECONDS} 秒）。${wait} 秒待って取り直す"
    sleep "$wait"
    wait=$((wait * 2))
  done
  echo "取った: $ref"
done
