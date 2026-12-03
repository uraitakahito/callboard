# network3d（相関図の 3D の library を束ねる）

相関図（`/graph/network`）が描く 3D の図の library を、esbuild で 1 つの file に束ねる所。束ねた物は `static/vendor/` に commit し、callboard が binary に埋め込んで配る（CDN から読まない）。この folder は image に入らない。

| 束ねる物 | 版 | 許し |
|---|---|---|
| `3d-force-graph` | 1.80.3 | MIT |
| `three` | 0.187.0 | MIT |
| `three-spritetext` | 1.10.0 | MIT |
| `three/examples/jsm/postprocessing/UnrealBloomPass.js` | `three` と同じ | MIT |

これらが引く package も入り、みなで 36（MIT・ISC・BSD-3-Clause と、`dompurify` の「MPL-2.0 OR Apache-2.0」。`dompurify` は Apache-2.0 で使う）。許しの文は `static/vendor/network3d-LICENSES.txt` に並べ、callboard が `/licenses/network3d-LICENSES.txt` で配り、image の `/licenses` にも置く。

## 出す物（`OUTPUTS`）

| file | 中身 |
|---|---|
| `static/vendor/network3d.min.js` | 束ねた script。`window.CallboardNetwork3D`（`ForceGraph3D`・`THREE`・`SpriteText`・`UnrealBloomPass`）を置く |
| `static/vendor/network3d.css` | library が読んだ時に `<style>` で差し込む決まりを、抜き出した物。画面の CSP（`style-src 'self'`）は `<style>` の差し込みを断るので、`build.mjs` が差し込みを消し、callboard が file で配る |
| `static/vendor/network3d-LICENSES.txt` | 束ねに入った package の許しの文（package の名の順） |

名は版で替えない。callboard が `?v=<中身の写し>` を付けて配るので、中身が替われば browser も取り直す。

## 束ねる

```sh
cd vendor/network3d
pnpm install --frozen-lockfile
node build.mjs            # static/vendor/ に 3 つを書く
```

- 同じ lock から束ねれば、どの機械でも同じ byte になる（出す字に path・時刻を入れない）。`ci/check-bundle.sh` が、一時の folder で lock から入れ直して束ね直し、commit した 3 つと同じかを見る（CI の job `test`）。
- `build.mjs` は、three が 2 つ（別の版・別の path）入った時・`styleInject` の呼び出しを消せなかった時・LICENSE の file の無い package がある時・許しを選べる package（「A OR B」）のどれで使うかを `CHOSEN` に決めていない時に落ちる。
- **CSP の下では、3d-force-graph の力学の engine（`forceEngine`）は既定の `d3` のままにする**。`ngraph` は `new Function` でコードを作り、画面の CSP（`script-src 'self'`。`'unsafe-eval'` が無い）が断る（EvalError）。
- Node は `.node-version`、pnpm は `package.json` の `packageManager` の版（e2e/ と同じ）。公開から 2 日たっていない版は入れない（`pnpm-workspace.yaml` の `minimumReleaseAge`）。

## 版を上げる

1. `pnpm add --save-exact <package>@<版>`（公開から 2 日たった版）。
2. `node build.mjs` で束ね直し、`ci/check-bundle.sh` を流す。
3. `static/vendor/` の 3 つと、この folder の `package.json`・`pnpm-lock.yaml` を同じ PR で commit する。上の表の版も直す。
4. 相関図を開いて、描けること・console に誤りが無いことを見る（e2e の `network.spec.ts`）。
