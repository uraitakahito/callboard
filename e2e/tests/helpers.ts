// 試験の道具。
import { expect, type APIRequestContext, type Frame, type Page, type Request } from '@playwright/test';

/** 試験の castlist（playwright.config.ts が起こす）。見本の記録を置く時と、古い画面・API と比べる時に、直に聞く。 */
export const CASTLIST = `http://127.0.0.1:${process.env.CALLBOARD_E2E_CASTLIST_PORT}`;

// --- pagetray（メッセージの一覧）と artifact-shelf（ページの一覧） ---

/** 試験の pagetray（playwright.config.ts が起こす。メッセージの記録だけを持つ。3.0.0 から）。記録を置く時に、直に聞く。 */
export const PAGETRAY = `http://127.0.0.1:${process.env.CALLBOARD_E2E_PAGETRAY_PORT}`;

/** 試験の artifact-shelf（playwright.config.ts が起こす。ページと file を持つ。AI-59）。ページと file を置く時に、直に聞く。 */
export const SHELF = `http://127.0.0.1:${process.env.CALLBOARD_E2E_ARTIFACT_SHELF_PORT}`;

/** 試験の four-keys（playwright.config.ts が起こす。t-9gxu）。repo とデプロイを置く時に、直に聞く。 */
export const FOUR_KEYS = `http://127.0.0.1:${process.env.CALLBOARD_E2E_FOUR_KEYS_PORT}`;

export type Message = {
  key?: string;
  heading: string;
  from: string;
  to: string;
  text: string;
  sentAt: string;
  state: 'waiting' | 'delivered' | 'undeliverable' | 'expired' | 'carried';
  deliveredAt?: string;
  via?: string;
  deliveries?: number;
  replyTo?: string;
};

/** pagetray の API で、メッセージの記録を 1 件置く・書き足す（browser の外から、pagetray に直に送る。callboard は書く道を持たない）。 */
export async function putMessage(request: APIRequestContext, project: string, id: string, message: Message): Promise<void> {
  const response = await request.put(`${PAGETRAY}/api/projects/${project}/messages/${id}`, { data: message });
  expect(response.ok(), await response.text()).toBeTruthy();
}

/** artifact-shelf の API で、ページを 1 枚置き、置き場の中の path（`/<project>/<key>/<kind>-<n>.html`）を返す。 */
export async function placePage(request: APIRequestContext, project: string, key: string, kind: string, html: string, role = 'tpm', workspace = ''): Promise<string> {
  const query = new URLSearchParams({ role, ...(workspace ? { workspace } : {}) });
  const response = await request.post(`${SHELF}/api/projects/${project}/keys/${key}/kinds/${kind}/pages?${query}`, {
    data: html,
    headers: { 'content-type': 'text/html' },
  });
  expect(response.ok(), await response.text()).toBeTruthy();
  return (await response.json()).path;
}

/** ページ 1 枚の API の道（`/api/projects/{p}/keys/{k}/kinds/{kind}/pages/{n}`）。`path` は `placePage` が返した物。 */
const pageApi = (path: string) => {
  const [, project, key, kind, n] = /^\/([^/]+)\/([^/]+)\/(.+)-(\d+)\.html$/.exec(path)!;
  return `${SHELF}/api/projects/${project}/keys/${key}/kinds/${kind}/pages/${n}`;
};

/** artifact-shelf の API で、ページ 1 枚の返事の状態を書く。 */
export async function reply(request: APIRequestContext, path: string, state: 'waiting' | 'answered', on?: 'review' | 'tpm'): Promise<void> {
  const response = await request.put(`${pageApi(path)}/reply`, { data: on ? { state, on } : { state } });
  expect(response.ok(), await response.text()).toBeTruthy();
}

/** artifact-shelf の API で、レビューのページに印（判定・見た物）を書く。 */
export async function reviewMarks(request: APIRequestContext, path: string, marks: { verdict?: string; targets?: string[] }): Promise<void> {
  const response = await request.post(`${pageApi(path)}/review`, { data: marks });
  expect(response.ok(), await response.text()).toBeTruthy();
}

/** artifact-shelf の API で、file を 1 つ置く。 */
export async function placeFile(request: APIRequestContext, project: string, key: string, name: string, type: string, body: Buffer | string): Promise<void> {
  const response = await request.post(`${SHELF}/api/projects/${project}/keys/${key}/files?name=${name}&role=tpm`, {
    data: body,
    headers: { 'content-type': type },
  });
  expect(response.ok(), await response.text()).toBeTruthy();
}

/** 1×1 の PNG。 */
export const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==', 'base64');

/**
 * 一覧（メッセージの一覧か、ページの一覧）を開き、新着の知らせ（callboard が流す道）につながり、つながった時の読み直しが
 * 済むまで待つ。つながる前に置いた記録の知らせは届かない。
 * 待つのは、開いた画面が出した要求だけ。前に開いていた一覧も、画面が替わるまでは知らせにつながっていて、置かれるたびに
 * 同じ path を読み直す。その読み直しを開いた画面の物と取り違えると、画面が替わる時に断ち切られた答えの終わりを待ち続ける
 * （AI-71。pages.spec の狭い幅の回が 30 秒で落ちた）。開いた画面の要求は、どれも画面が替わった（main frame が移った）後に
 * 出るので、移った後に出た要求だけを集めて、その中から選ぶ（ここを呼ぶ前に出た前の画面の要求も、みな外れる）。
 * 移ったかは main frame の初めの移りで決めるので、前の画面の移り（goto・goBack・click で始めた物）は、済ませてから呼ぶ。
 */
export async function openLive(page: Page, url: string): Promise<void> {
  const path = new URL(url, 'http://x').pathname;
  const ours = new Set<Request>();
  let moved = false;
  const onNavigated = (frame: Frame) => {
    if (frame === page.mainFrame()) moved = true;
  };
  const onRequest = (request: Request) => {
    if (moved) ours.add(request);
  };
  page.on('framenavigated', onNavigated);
  page.on('request', onRequest);
  const live = page.waitForResponse((r) => ours.has(r.request()) && r.url().endsWith('/api/events') && r.status() === 200);
  const pulled = page.waitForResponse((r) => ours.has(r.request()) && new URL(r.url()).pathname === path && r.request().resourceType() === 'fetch');
  // goto が投げた時に、待ちの promise が受け手の無い誤りを重ねないように。
  live.catch(() => {});
  pulled.catch(() => {});
  try {
    await page.goto(url);
    await live;
    await (await pulled).finished();
  } finally {
    page.off('framenavigated', onNavigated);
    page.off('request', onRequest);
  }
}

/** console の誤り・script の例外・CSP の違反を集める。 */
export function collectProblems(page: Page): string[] {
  const problems: string[] = [];
  page.on('console', (message) => {
    if (message.type() === 'error') problems.push(`console: ${message.text()}`);
  });
  page.on('pageerror', (error) => problems.push(`pageerror: ${error.message}`));
  void page.addInitScript(() => {
    document.addEventListener('securitypolicyviolation', (e) => console.error(`csp: ${e.violatedDirective} ${e.blockedURI}`));
  });
  return problems;
}

// メッセージの一覧の区画: 行（`li[data-id]`。値は `<project>/<id>`）・まだ届いていない数・新着の印・絞り込みの列の候補。
export const messageRows = (page: Page) => page.locator('#list li[data-id]');
export const messageRow = (page: Page, project: string, id: string) => page.locator(`#list li[data-id="${project}/${id}"]`);
export const undelivered = (page: Page) => page.locator('#undelivered');
export const fresh = (page: Page) => page.locator('#fresh');

// トレイの画面（メッセージの一覧・ページの一覧）の送り。
/** 操作の帯の下の端（画面の中の y）。狭い幅では帯が画面の頭に留まるので、その下が見えている所の頭。 */
export const bandBottom = async (page: Page): Promise<number> => {
  const band = (await page.locator('#toolbar').boundingBox())!;
  return band.y + band.height;
};
/** 一覧の列を `by` px 下へ送る（広い幅では一覧の列の枠、狭い幅では画面全体）。 */
export const scrollListDown = (page: Page, by: number) =>
  page.evaluate((by) => {
    const list = document.getElementById('list')!;
    const box = list.parentElement!;
    if (box.scrollHeight > box.clientHeight) box.scrollTop = by;
    else window.scrollTo(0, list.getBoundingClientRect().top + window.scrollY + by);
  }, by);
const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
/** 絞り込みの列の候補。見出し（状態・project など）と、候補の名で選ぶ。畳みの中（「ほか N 件を表示」）の候補も当たる（字は畳まれたまま読める。押すなら `choose`）。 */
export const choice = (page: Page, heading: string, label: string) =>
  page
    .locator('#filters')
    .locator(`h2:text-is("${heading}") + ul a, h2:text-is("${heading}") + ul + details.rest a`)
    .filter({ has: page.locator('span:first-child', { hasText: new RegExp(`^${escape(label)}`) }) });
/** 絞り込みの列の候補を押す。畳まれていれば、人と同じように畳みを開いてから押す（候補の数は、先に流れた試験が置いた物で変わる）。 */
export async function choose(page: Page, heading: string, label: string): Promise<void> {
  const target = choice(page, heading, label);
  await expect(target).toHaveCount(1);
  const closed = target.locator('xpath=ancestor::details[not(@open)]');
  if (await closed.count()) await closed.locator('summary').click();
  await target.click();
}

// ページの一覧の区画: 行（`li[data-path]`）・待ちの数の釦・本文の枠・Key の画面の file の枠と上げる枠。
export const pageRows = (page: Page) => page.locator('#list li[data-path]');
export const pageRow = (page: Page, path: string) => page.locator(`#list li[data-path="${path}"]`);
export const waitingCount = (page: Page) => page.locator('#waiting');
export const viewer = (page: Page) => page.locator('#viewer');
export const fileRows = (page: Page) => page.locator('#files li[data-file]');
export const uploadBox = (page: Page) => page.locator('#upload');
