// 画面の browser の試験の設定。出した版の castlist-server・artifact-shelf-server・pagetray-server・four-keys-server と、同じ commit の callboard-server を、
// それぞれが自分で取った port（127.0.0.1:0）で起こして向ける。
//   CALLBOARD_E2E_CASTLIST  起こす castlist-server の binary（必ず書く。ci/castlist-binary.sh が、出した版の image から取り出す。
//                           手元では、castlist の同じ版の tag を build した物）
//   CALLBOARD_E2E_ARTIFACT_SHELF  起こす artifact-shelf-server の binary（必ず書く。ci/artifact-shelf-binary.sh が、出した版の
//                           image から取り出す。手元では、artifact-shelf の同じ版の tag を build した物）
//   CALLBOARD_E2E_PAGETRAY  起こす pagetray-server の binary（必ず書く。ci/pagetray-binary.sh が、出した版の image から取り出す。
//                           手元では、pagetray の同じ版の tag を build した物）
//   CALLBOARD_E2E_FOUR_KEYS 起こす four-keys-server の binary（必ず書く。ci/four-keys-binary.sh が、出した版の image から取り出す。
//                           手元では、four-keys の同じ版の tag を build した物）
//   CALLBOARD_E2E_SERVER    起こす callboard-server の binary（既定は ../target/debug/callboard-server を cargo build してから）
//   CALLBOARD_E2E_CHANNEL   この機械に入っている browser を使う時の名（chrome など）。無ければ Playwright の Chromium
// castlist は一時の DB で起こし、見本の記録は tests/seed.setup.ts が castlist の API で置く（ほかの試験より先に 1 度だけ）。
// artifact-shelf と pagetray も一時の DB で起こし、ページと file は試験が artifact-shelf の API で、メッセージの記録は pagetray の
// API で置く（tests/pages.spec.ts・tests/messages.spec.ts）。four-keys も一時の DB で起こし、repo とデプロイは試験が four-keys の
// API で置く（tests/four-keys.spec.ts）。
import { defineConfig } from '@playwright/test';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

// port は、server が 127.0.0.1:0 で待ち受けて自分で取り、起きた行（listen=127.0.0.1:<port>）で知らせる。webServer の wait が
// その行から port を読み、環境変数（名は wait の組の名を大文字にした物）に置く。後に起こす server と、試験を流す worker は、
// その環境変数を読む（webServer は並びの順に 1 つずつ起き、worker はみな起きた後に起きる）。
// 試験の側で空いた port を取って放してから渡すと、渡すまでの間に、ほかの物に同じ port が渡ることがある（t-x36a）。
// castlist は 2.2.1 から、pagetray は 2.1.1 から（artifact-shelf は 1.0.0 から）、取った port を自分で起きた行に出す。
// port の後に、空白か行の終わりが要る（届きかけの行の頭の数字だけを port と読まないため）。:0 の行（取った port でなく
// 設定の字を出す古い版の行）には当たらない。
const listening = (name: string) => ({ stdout: new RegExp(` listen=127\\.0\\.0\\.1:(?<${name}>[1-9][0-9]*)\\s`) });
// 設定は、試験を流す worker の中でも読み直される。DB は初めの 1 度だけ決め、環境変数で worker に渡す。
process.env.CALLBOARD_E2E_DB ??= join(mkdtempSync(join(tmpdir(), 'callboard-e2e-')), 'castlist.db');
// pagetray と artifact-shelf は、DB の隣に記録の folder（logs/）を作るので、DB ごとに folder を分ける。
process.env.CALLBOARD_E2E_PAGETRAY_DB ??= join(mkdtempSync(join(tmpdir(), 'callboard-e2e-pagetray-')), 'pages.db');
process.env.CALLBOARD_E2E_SHELF_DB ??= join(mkdtempSync(join(tmpdir(), 'callboard-e2e-shelf-')), 'pages.db');
process.env.CALLBOARD_E2E_FOUR_KEYS_DB ??= join(mkdtempSync(join(tmpdir(), 'callboard-e2e-four-keys-')), 'four-keys.db');
const db = process.env.CALLBOARD_E2E_DB;
const pagetrayDb = process.env.CALLBOARD_E2E_PAGETRAY_DB;
const shelfDb = process.env.CALLBOARD_E2E_SHELF_DB;
const fourKeysDb = process.env.CALLBOARD_E2E_FOUR_KEYS_DB;
const castlist = process.env.CALLBOARD_E2E_CASTLIST;
if (!castlist) throw new Error('CALLBOARD_E2E_CASTLIST に、起こす castlist-server の binary を書く（docs/src/development.md）');
const shelf = process.env.CALLBOARD_E2E_ARTIFACT_SHELF;
if (!shelf) throw new Error('CALLBOARD_E2E_ARTIFACT_SHELF に、起こす artifact-shelf-server の binary を書く（docs/src/development.md）');
const pagetray = process.env.CALLBOARD_E2E_PAGETRAY;
if (!pagetray) throw new Error('CALLBOARD_E2E_PAGETRAY に、起こす pagetray-server の binary を書く（docs/src/development.md）');
const fourKeys = process.env.CALLBOARD_E2E_FOUR_KEYS;
if (!fourKeys) throw new Error('CALLBOARD_E2E_FOUR_KEYS に、起こす four-keys-server の binary を書く（docs/src/development.md）');
const server = process.env.CALLBOARD_E2E_SERVER;
const build = server ? `exec "${server}"` : 'cargo build --locked --bin callboard-server && exec ../target/debug/callboard-server';
// 先に起きた castlist・artifact-shelf・pagetray・four-keys の port（wait が置いた環境変数）は、起こす時の shell が読む。
// ページの本文と file を browser が開く link の頭（CALLBOARD_ARTIFACT_SHELF_LINK_URL）は、artifact-shelf の口。
const upstream = [
  'export CALLBOARD_CASTLIST_URL="http://127.0.0.1:$CALLBOARD_E2E_CASTLIST_PORT"',
  'CALLBOARD_ARTIFACT_SHELF_URL="http://127.0.0.1:$CALLBOARD_E2E_ARTIFACT_SHELF_PORT"',
  'CALLBOARD_PAGETRAY_URL="http://127.0.0.1:$CALLBOARD_E2E_PAGETRAY_PORT"',
  'CALLBOARD_ARTIFACT_SHELF_LINK_URL="http://127.0.0.1:$CALLBOARD_E2E_ARTIFACT_SHELF_PORT"',
  'CALLBOARD_FOUR_KEYS_URL="http://127.0.0.1:$CALLBOARD_E2E_FOUR_KEYS_PORT"',
].join(' ');

export default defineConfig({
  testDir: 'tests',
  // 見本の記録を数える試験があるので、1 本ずつ順に流す。
  fullyParallel: false,
  workers: 1,
  // やり直さない（時々落ちる試験を隠さない）。
  retries: 0,
  forbidOnly: !!process.env.CI,
  outputDir: 'test-results',
  reporter: process.env.CI ? [['list'], ['html', { open: 'never', outputFolder: 'playwright-report' }]] : 'list',
  use: {
    // main の process で読む時は、まだ port が無い（使うのは、port を受けた後に起きる worker）。
    baseURL: `http://127.0.0.1:${process.env.CALLBOARD_E2E_PORT}`,
    channel: process.env.CALLBOARD_E2E_CHANNEL,
    timezoneId: 'Asia/Tokyo',
    locale: 'ja-JP',
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
    // 相関図（AI-47）は WebGL で描く。GPU の無い runner でも描けるよう、WebGL をソフト（SwiftShader）で描かせる。
    launchOptions: { args: ['--enable-unsafe-swiftshader', '--use-angle=swiftshader', '--ignore-gpu-blocklist'] },
  },
  projects: [
    { name: 'seed', testMatch: /seed\.setup\.ts/ },
    { name: 'chromium', testMatch: /\.spec\.ts/, dependencies: ['seed'] },
  ],
  webServer: [
    {
      // 前の回の DB を消してから起こす（試験は、いつも空の台帳から始まる）。
      // castlist-server は、取った port を自分で起きた行に出す（2.2.1 から）。
      command: `rm -f "${db}" "${db}-wal" "${db}-shm" && exec "${castlist}"`,
      env: { CASTLIST_LISTEN: '127.0.0.1:0', CASTLIST_DB: db },
      wait: listening('callboard_e2e_castlist_port'),
      timeout: 60_000,
      reuseExistingServer: false,
    },
    {
      // 前の回の DB を消してから起こす（試験は、いつも空の置き場から始まる）。
      // artifact-shelf-server は、取った port を自分で起きた行に出す（1.0.0 から）。
      command: `rm -f "${shelfDb}" "${shelfDb}-wal" "${shelfDb}-shm" && exec "${shelf}"`,
      env: { ARTIFACT_SHELF_LISTEN: '127.0.0.1:0', ARTIFACT_SHELF_DB: shelfDb },
      wait: listening('callboard_e2e_artifact_shelf_port'),
      timeout: 60_000,
      reuseExistingServer: false,
    },
    {
      // 前の回の DB を消してから起こす（試験は、いつも空の記録から始まる）。
      // pagetray-server は、取った port を自分で起きた行に出す（2.1.1 から）。
      command: `rm -f "${pagetrayDb}" "${pagetrayDb}-wal" "${pagetrayDb}-shm" && exec "${pagetray}"`,
      env: { PAGETRAY_LISTEN: '127.0.0.1:0', PAGETRAY_DB: pagetrayDb },
      wait: listening('callboard_e2e_pagetray_port'),
      timeout: 60_000,
      reuseExistingServer: false,
    },
    {
      // 前の回の DB を消してから起こす（試験は、いつも空の記録から始まる）。
      // four-keys-server は、取った port を自分で起きた行に出す（0.1.0 から。`four-keys <版> listen=<所> db=<path>`）。
      command: `rm -f "${fourKeysDb}" "${fourKeysDb}-wal" "${fourKeysDb}-shm" && exec "${fourKeys}"`,
      env: { FOUR_KEYS_LISTEN: '127.0.0.1:0', FOUR_KEYS_DB: fourKeysDb },
      wait: listening('callboard_e2e_four_keys_port'),
      timeout: 60_000,
      reuseExistingServer: false,
    },
    {
      // callboard-server は、取った port を自分で起きた行に出す。
      command: `${upstream} && ${build}`,
      env: { CALLBOARD_LISTEN: '127.0.0.1:0' },
      wait: listening('callboard_e2e_port'),
      // cargo build の分も待つ。
      timeout: 600_000,
      reuseExistingServer: false,
    },
  ],
});
