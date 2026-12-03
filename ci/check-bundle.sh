#!/usr/bin/env bash
# 束ねた 3D の library（static/vendor/network3d.*）が、vendor/network3d/ の lock から束ね直した物と同じかを見る。違えば exit 1。
#   1. vendor/network3d/ を一時の folder に写し、lock のとおりに入れる（pnpm install --frozen-lockfile。lock が package.json と
#      合わない・壊れた lock の物が registry の integrity と合わない時も、ここで落ちる）
#   2. build.mjs で束ね直す（three が 2 つ入った・styleInject を消せなかった・LICENSE の無い package がある、なら build.mjs が落とす）
#   3. 束ね直した 3 つ（network3d.min.js・network3d.css・network3d-LICENSES.txt）が、commit した物と byte で同じ
# Node（vendor/network3d/.node-version）と pnpm（package.json の packageManager）が要る。ci/check-vendor.sh（curl・jq・openssl だけ）とは分ける。
# 使い方: ci/check-bundle.sh [<出す file の名> <commit した file の代わりの写し>]
#   引数は、見張りが違いを本当に当てるかを見る時に、書き替えた写しを渡すため（その file の代わりに見る）。
#   束ねる元の folder は、環境変数 CHECK_BUNDLE_SOURCE で替えられる（壊した lock を当てるかを見る時のため。既定は vendor/network3d）。
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(dirname "$here")
source_dir=${CHECK_BUNDLE_SOURCE:-$root/vendor/network3d}
override_name=${1:-}
override_file=${2:-}
if [ -n "$override_name" ] && [ -z "$override_file" ]; then
  echo "使い方: ci/check-bundle.sh [<出す file の名> <写し>]" >&2
  exit 2
fi
# 出す file の名は vendor/network3d/OUTPUTS（1 行に 1 つ。ci/check-vendor.sh も、static/vendor/ の file の持ち主の確かめに読む）。
outputs=$(cat "$root/vendor/network3d/OUTPUTS")

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail=0
ng() {
  echo "NG: $*" >&2
  fail=1
}

[ -f "$source_dir/pnpm-lock.yaml" ] || { echo "NG: lock が無い: $source_dir/pnpm-lock.yaml" >&2; exit 1; }
mkdir "$work/src" "$work/out"
# node_modules は写さない（手元で入れた物でなく、lock から入れ直した物で束ねる）。
(cd "$source_dir" && tar --exclude=./node_modules -cf - .) | (cd "$work/src" && tar -xf -)

if ! (cd "$work/src" && pnpm install --frozen-lockfile >"$work/install.log" 2>&1); then
  cat "$work/install.log" >&2
  echo "NG: lock のとおりに入れられなかった（${source_dir}）" >&2
  exit 1
fi
if ! (cd "$work/src" && node build.mjs "$work/out"); then
  echo "NG: 束ね直せなかった（${source_dir}）" >&2
  exit 1
fi

for name in $outputs; do
  committed=$root/static/vendor/$name
  if [ "$name" = "$override_name" ]; then committed=$override_file; fi
  if [ ! -f "$committed" ]; then
    ng "commit した file が無い: $committed"
  elif ! cmp -s "$work/out/$name" "$committed"; then
    ng "$name: 束ね直した物と $committed が違う"
  else
    echo "見た: ${name}（束ね直した物と同じ）"
  fi
done
if [ -n "$override_name" ] && ! printf '%s\n' $outputs | grep -qxF "$override_name"; then
  ng "出す file に $override_name は無い"
fi

if [ "$fail" -ne 0 ]; then
  echo "束ねた file の確かめに落ちた" >&2
  exit 1
fi
echo "束ねた file は、みな lock から束ね直した物と同じ"
