#!/usr/bin/env bash
# 公開する字（README・CHANGELOG・本の docs/src・画面の templates）に、読む人の環境や、ある人の手元を前提にした言い方が無いかを見る。
# callboard はどの環境でも動かせる物として公開するので、「この Mac」のように 1 台を指す字や、ある人の home の path を書かない。
# 画面の字は、castlist の画面で Product Manager が決めた字にそろえる（castlist の ci/check-wording.sh と同じ決まり）:
# 鍵と値の組（labels）は「ラベル」（前の呼び方の「札」は書かない）、セッションの状態は「稼働中・停止」、図は「タイムライン・相関図」、
# 送り手の時計のずれは「時刻ずれ」、絞りの枠は「絞り込み」。
# 使用量の画面（/usage/）の名は「使用量」（前の「費え」は書かない。Product Manager の答え。t-5dhg）。「費え」は、出した版の記録
# （CHANGELOG.md の前の節と、替えたことを書く節）に残るので CHANGELOG.md では見ない。
# 量の名「文脈の長さ」（と「いちばん長い文脈」「入力トークンの合計」「入力の合計」）も書かない。1 つの API リクエストで送ったトークンの数は「total input tokens」（日本語でも
# 訳さない。業界の context length は model の上限を指すので取り違える。castlist の用語集と t-mhus の計画の字の決まり（1 章で使わないと決めた字）。t-by27）。
# 前の名は出した版の記録に残るので、「費え」と同じく CHANGELOG.md では見ない。
# 前の画面の字と「費え」は、画面の字を持つ code（Rust の crates/server/src と、callboard が配る script の static/*.js）でも見る
# （誤りの文に前の字「居た間」が残っていた。t-5dhg）。取り込んだ物（static/vendor）は見ない。
# 画面の日本語の字（static/locales/ja.json）では、数を「万」で書かない（トークンの数は「20 万」でなく「200k」。英語の画面と同じ形。
# Product Manager の言葉: 万という表現は不要。t-rhtq）。数の形は訳の file が持つので、ja.json だけを見る（docs の「100 万分の 1 ドル」
# などは当てない）。数の後の「万」のほか、差し込みの後（「{{man}} 万」）・全角の数字（「２０万」）・漢数字（「二十万」）の後も当てる。
# 全角の数字と漢数字は、範囲（[０-９]）でなく字を並べて書く（GNU grep は、locale が C.UTF-8 だと多バイトの字の範囲を「Invalid collation character」で読めずに落ちる。CI で落ちた）。
# Claude Code の subagent の種類は「agent type」、1 つずつの子は「subagent」、セッションの本体の回は「main」（日本語でも訳さない。t-6j58 の字の決まり）。
# 前の名「手伝い」「手伝いの種類」と、使わないと決めた字「agent の種類」は、「文脈の長さ」と同じく CHANGELOG.md では見ない。
# Claude Code の session 1 つは「セッション」。Claude Code が付ける id は「Claude Code の session id」（t-2gjz）。前の呼び方「席」（t-pmaz）と
# 「アクター」（t-2gjz）は書かない。課題を受け持つ者は「メンバー」（前の「担当」は書かない。t-2gjz）。前の名を名指す文は「」で包んで
# 書いてよい（例: 前の名は「アクター」）。前の名は出した版の記録に残るので、「費え」と同じく CHANGELOG.md では見ない。
# コンピューターを指す「機械」（を動かす機械・この機械・同じ機械・機械の中・外・負荷）も、「費え」と同じ所で見る。製品の動く所は「callboard を動かす環境」、
# loopback・起こし直しは「host」と書く（t-3xtr の語の表）。「機械で決まる」「機械的に」のような、コンピューターを指さない字は当てない。
# 相関図の図の横に出す、選んだセッションと課題の中身の枠は「パネル」（「セッションのパネル」「課題のパネル」。英語は panel）。前の呼び方「盤」は書かない。
# 前の名は出した版の記録に残るので、「費え」と同じく CHANGELOG.md では見ない。
# 見る形: 語の Mac（macOS は当てない）・/Users/<名>・札・上の前の字・費え・文脈の長さ・いちばん長い文脈・入力トークンの合計・入力の合計・手伝い・agent の種類・席・「」で包まないアクターと担当・コンピューターを指す機械・盤・ja.json の「<数> 万」
# 1 つでも当たれば、file と行を出して exit 1。見る path が無い時と、見る file や folder を読めない時も exit 1（黙って通さない）。
# 使い方: ci/check-wording.sh [path…]（既定は README.md・CHANGELOG.md・docs/src・templates・画面の日本語の字 static/locales/ja.json。前の画面の字と「費え」は crates/server/src と static/*.js も）
# file の名は配列で持ち、1 つずつ渡す（空白を含む path に clone しても当たる。字の列で持つと空白で割れ、割れた名を grep が
# 読めずに「当たらない」と同じ扱いになって、黙って通っていた）。macOS の bash（3.2）でも動く書き方にする。
set -euo pipefail

ng() {
  echo "NG: $*" >&2
  exit 1
}

code=()
if [ "$#" -eq 0 ]; then
  root=$(cd "$(dirname "$0")/.." && pwd)
  set -- "$root/README.md" "$root/CHANGELOG.md" "$root/docs/src" "$root/templates" "$root/static/locales/ja.json"
  for dir in "$root/crates/server/src" "$root/static"; do
    [ -d "$dir" ] || ng "見る folder が無い: $dir"
  done
  # find は <(…) の中で流すので、落ちても止まらない（読めない folder を黙って飛ばす）。先に 1 度、外で流して見る。
  { find "$root/crates/server/src" -type f && find "$root/static" -maxdepth 1 -type f -name '*.js'; } >/dev/null ||
    ng "見る folder の中を読めない（上の行）"
  while IFS= read -r -d '' f; do
    code+=("$f")
  done < <({ find "$root/crates/server/src" -type f -print0; find "$root/static" -maxdepth 1 -type f -name '*.js' -print0; } | LC_ALL=C sort -z)
fi

# find は <(…) の中で流すので、落ちても止まらない。見る path が在るか・中を読めるかは先に見る。
for path in "$@"; do
  [ -e "$path" ] || ng "見る path が無い: $path"
done
find "$@" -type f >/dev/null || ng "見る folder の中を読めない（上の行）"
files=()
while IFS= read -r -d '' f; do
  files+=("$f")
done < <(find "$@" -type f -print0 | LC_ALL=C sort -z)
[ "${#files[@]}" -gt 0 ] || ng "見る file が無い: $*"

# 当たれば、その行と NG の文を出して exit 1。grep が file を読めない時（終了コード 2 以上）も exit 1。
# 使い方: hit "<NG の文>" <grep の引数…>
hit() {
  local message=$1 status=0
  shift
  grep -H "$@" >&2 || status=$?
  [ "$status" -ne 0 ] || ng "$message"
  [ "$status" -eq 1 ] || ng "見る file を読めなかった（grep の終了コード ${status}）"
}

hit "公開する字に、1 台の環境やある人の手元を指す言い方か、前の呼び方「札」がある（上の行）。「callboard を動かす環境」「host」のように、どの環境でも通じる言い方にし、鍵と値の組は「ラベル」と書く" \
  -nE '(^|[^A-Za-z])Mac([^A-Za-z]|$)|/Users/[A-Za-z]|札' "${files[@]}"
# 前の画面の字と「費え」を見る file（既定の時は、画面の字を持つ code も足す）。
screen=("${files[@]}" ${code[@]+"${code[@]}"})
hit "公開する字に、前の画面の字がある（上の行）。状態は「稼働中・停止」「稼働した期間」、図は「タイムライン・相関図」（まとめは「図 B・C」）、ずれは「時刻ずれ」、絞りは「絞り込み」「条件に合うセッションはありません」と書く" \
  -nE '居るか|居た間|>いる<|>いない<|時間の帯|関係の網|相関図 ?[A-C]|時計のずれた行|絞る（|当たるセッションはいない' "${screen[@]}"
rest=()
for f in "${screen[@]}"; do
  case "$f" in
    CHANGELOG.md | */CHANGELOG.md) ;;
    *) rest+=("$f") ;;
  esac
done
if [ "${#rest[@]}" -gt 0 ]; then
  hit "公開する字か画面の字に、前の画面の名「費え」がある（上の行）。画面の名は「使用量」、データの名は「トークンの使用量」、図の縦の軸は「額」と書く" \
    -n '費え' "${rest[@]}"
  hit "公開する字か画面の字に、前の量の名「文脈の長さ」「いちばん長い文脈」か、使わないと決めた字「入力トークンの合計」「入力の合計」がある（上の行）。1 つの API リクエストで送ったトークンの数は「total input tokens」（日本語でも訳さない）、行の中でいちばん大きい物は「最大の total input tokens」、要約の前と後の量は「要約の前と後のトークン」と書く" \
    -nE '文脈の長さ|いちばん長い文脈|入力トークンの合計|入力の合計' "${rest[@]}"
  hit "公開する字か画面の字に、前の名「手伝い」「手伝いの種類」か、使わないと決めた字「agent の種類」がある（上の行）。Claude Code の subagent の種類は「agent type」、1 つずつの子は「subagent」、セッションの本体の回は「main」と書く（日本語でも訳さない。t-6j58）" \
    -nE '手伝い|agent の種類' "${rest[@]}"
  hit "公開する字か画面の字に、コンピューターを指す「機械」がある（上の行）。「callboard を動かす環境」「host」のように、どの環境でも通じる言い方にする（t-3xtr）" \
    -nE 'を動かす機械|この機械|同じ機械|機械の(中|外|負荷)' "${rest[@]}"
  hit "公開する字か画面の字に、前の呼び方「盤」がある（上の行）。相関図の図の横に出す、選んだセッションと課題の中身の枠は「パネル」と書く（「セッションのパネル」「課題のパネル」。英語は panel）" \
    -n '盤' "${rest[@]}"
  old_names="公開する字か画面の字に、前の呼び方「席」か、「」で包まない前の呼び方「アクター」「担当」がある（上の行）。Claude Code の session 1 つは「セッション」、Claude Code が付ける id は「Claude Code の session id」、課題を受け持つ者は「メンバー」と書く（前の名を名指す時だけ「」で包む。t-2gjz）"
  hit "$old_names" -n '席' "${rest[@]}"
  # 「」で包んだ前の名を消してから見る（[^「] の形は、locale が C だと字でなく byte で読まれ、前の字の終わりの byte で外れる）。
  # file を読めるかは、上の hit が同じ file で見た。
  found=$(grep -Hn -E 'アクター|担当' "${rest[@]}" | sed -e 's/「アクター」//g' -e 's/「担当」//g' | grep -E 'アクター|担当' || true)
  if [ -n "$found" ]; then
    printf '%s\n' "$found" >&2
    ng "$old_names"
  fi
fi
locales=()
for f in "${files[@]}"; do
  case "$f" in
    ja.json | */ja.json) locales+=("$f") ;;
  esac
done
if [ "${#locales[@]}" -gt 0 ]; then
  hit "公開する字（画面の日本語の字）に、数を「万」で書いた所がある（上の行）。日本語の画面でも、数を「万」で書かない（トークンの数は英語の画面と同じ「200k」「121k」の形）" \
    -nE '([0-9]|０|１|２|３|４|５|６|７|８|９|一|二|三|四|五|六|七|八|九|十|百|千|\}\}) ?万' "${locales[@]}"
fi
echo "ok: 公開する字に、1 台の環境やある人の手元を指す言い方と「札」と、前の画面の字（「費え」「文脈の長さ」「いちばん長い文脈」「入力トークンの合計」「入力の合計」「手伝い」「agent の種類」「席」と「」で包まない「アクター」「担当」も）と、コンピューターを指す「機械」と、前の呼び方「盤」と、画面の日本語の字の「万」は無い"
