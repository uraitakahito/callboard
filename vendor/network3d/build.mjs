// 相関図の 3D の library を束ねる（node build.mjs [<出す folder>]。既定は repo の static/vendor/）。
// 出す物は 3 つ（名は変えない。callboard が ?v=<中身の写し> を付けて配るので、中身が替われば browser も取り直す）:
//   network3d.min.js        束ねた script（three・3d-force-graph・three-spritetext・UnrealBloomPass）
//   network3d.css           library が読んだ時に <style> で差し込む決まりを、抜き出した物（CSP の style-src 'self' が
//                           <style> の差し込みを断るので、差し込みを止め、callboard が file で配る）
//   network3d-LICENSES.txt  束ねに入った package の許しの文（package の名の順）
// 同じ lock から束ねれば、どの機械でも同じ byte になること（ci/check-bundle.sh が見る）。そのため、出す字に path・時刻を入れない。
import { build } from 'esbuild';
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const out = resolve(process.argv[2] ?? join(here, '../../static/vendor'));

function fail(message) {
  console.error(`NG: ${message}`);
  process.exit(1);
}

// library の dist は、rollup の styleInject で <style> を差し込む: `var css_248z = "…";` と `styleInject(css_248z);`。
// 差し込む行を消し、字を集める（file の path ごと。onLoad は並べて走るので、つなぐ時に path の順に並べ直す）。
// 差し込みの関数は呼ばれなくなり、minify が落とす。
const styles = new Map();
const noStyleInject = {
  name: 'no-style-inject',
  setup(b) {
    b.onLoad({ filter: /node_modules[\\/].*\.[cm]?js$/ }, (args) => {
      const source = readFileSync(args.path, 'utf8');
      if (!source.includes('styleInject(')) return undefined;
      const pkg = packageOf(args.path);
      let found = 0;
      const contents = source.replace(/^var (css_\w+) = ("(?:[^"\\\n]|\\.)*");\nstyleInject\(\1\);$/gm, (_, _name, literal) => {
        found += 1;
        styles.set(args.path, { pkg, css: (styles.get(args.path)?.css ?? '') + JSON.parse(literal) });
        return '';
      });
      // 差し込みの呼び出しが残れば、CSP の違反になる。形が替わった版は、ここで落とす。
      // 関数の定義（function styleInject(）のほかに styleInject( が残れば（字下げした呼び出しなど）、落とす。
      const left = contents.replace(/function styleInject\(/g, '').includes('styleInject(');
      if (found === 0 || left) fail(`${pkg}: styleInject の呼び出しを消せなかった（${args.path}）`);
      return { contents, loader: 'js' };
    });
  },
};

/** node_modules の中の path から、package の名（@scope/名 も）。pnpm の .pnpm/<名>@<版>/node_modules/<名>/… の形も読む。 */
function packageOf(path) {
  const parts = path.split(/[\\/]/);
  const i = parts.lastIndexOf('node_modules');
  if (i < 0) fail(`node_modules の外: ${path}`);
  return parts[i + 1].startsWith('@') ? `${parts[i + 1]}/${parts[i + 2]}` : parts[i + 1];
}

/** package の root（node_modules/<名>）。 */
function rootOf(path) {
  const parts = path.split(/[\\/]/);
  const i = parts.lastIndexOf('node_modules');
  return parts.slice(0, i + (parts[i + 1].startsWith('@') ? 3 : 2)).join('/');
}

const result = await build({
  // metafile の inputs の path は、この folder からの相対になる（下で resolve(here, …) で読む。どこから打っても同じ）。
  absWorkingDir: here,
  entryPoints: [join(here, 'entry.js')],
  bundle: true,
  minify: true,
  format: 'iife',
  target: 'es2022',
  legalComments: 'none',
  charset: 'utf8',
  write: false,
  metafile: true,
  logLevel: 'warning',
  plugins: [noStyleInject],
});

// 束ねに入った package（版ごと）。three が 2 つ（別の版・別の path）入れば落とす（bundle が膨れ、three が警告を出す）。
const packages = new Map();
for (const input of Object.keys(result.metafile.inputs)) {
  if (!input.includes('node_modules')) continue;
  const path = resolve(here, input);
  const root = rootOf(path);
  const meta = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
  const seen = packages.get(meta.name);
  if (seen && seen.root !== root) fail(`${meta.name} が 2 つ入った（${relative(here, seen.root)} と ${relative(here, root)}）`);
  packages.set(meta.name, { root, version: meta.version, license: meta.license });
}
if (!packages.has('three')) fail('three が入っていない');

// 許しの文: package ごとに、名・版・許しの式と、package の中の LICENSE の file の字。
const names = [...packages.keys()].sort();
const licenses = names.map((name) => {
  const { root, version, license } = packages.get(name);
  const file = readdirSync(root).filter((f) => /^(licen[cs]e|copying)(\.(md|txt))?$/i.test(f)).sort()[0];
  if (!file) fail(`${name}@${version}: LICENSE の file が無い`);
  const text = readFileSync(join(root, file), 'utf8').replace(/\r\n/g, '\n').trimEnd();
  return `${'='.repeat(72)}\n${name}@${version}（${license}）\n${'='.repeat(72)}\n\n${text}\n`;
});
// 許しを選べる package（「A OR B」）は、どれで使うかを頭に書く。決めていない package・式が替わった package が入れば落とす。
const CHOSEN = { dompurify: { expression: '(MPL-2.0 OR Apache-2.0)', use: 'Apache-2.0' } };
const choices = [];
for (const name of names) {
  const { license } = packages.get(name);
  if (!/\bOR\b/.test(String(license))) continue;
  const chosen = CHOSEN[name];
  if (!chosen || chosen.expression !== license) fail(`${name}: 許しの式 ${license} のどれで使うかを決めていない（build.mjs の CHOSEN）`);
  choices.push(`${name} は「${license.replace(/^\((.*)\)$/, '$1')}」のうち ${chosen.use} で使う。\n`);
}
const head = 'callboard の相関図が配る network3d.min.js に束ねた package の許しの文（package の名の順）。\n' + choices.join('') + '\n';

const js = result.outputFiles[0].contents;
const css = [...styles.keys()]
  .sort()
  .map((path) => `/* ${styles.get(path).pkg} */\n${styles.get(path).css.trimEnd()}\n`)
  .join('\n');
mkdirSync(out, { recursive: true });
writeFileSync(join(out, 'network3d.min.js'), js);
writeFileSync(join(out, 'network3d.css'), css);
writeFileSync(join(out, 'network3d-LICENSES.txt'), head + licenses.join('\n'));
console.log(`束ねた: ${names.length} package（${names.join(', ')}）・抜き出した style: ${[...styles.values()].map((s) => s.pkg).sort().join(', ')}`);
