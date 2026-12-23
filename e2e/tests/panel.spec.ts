// 選んだセッションのパネル（t-q7bu）を、本物の castlist を相手に見る。見本の記録は seed.setup.ts が castlist に置く。
// パネルは、相関図の頁（/graph/network?session=<id>）の図の横と、断片の道（/graph/network/session/<id>）が出す。前のプロフィールの頁
// （/actors/<id>）は 5.0.0 で消し、相関図のパネルへ 308 で送る。ここは、そのプロフィールの試験が見ていた中身を、パネルで見る。
// castlist の画面（古い画面）と中身を比べる試験は、castlist が画面を外した 2.0.0 で、比べる相手が無くなったので外した
// （外す前の比べの結果は、AI-32 の成果のページと、callboard の PR #2・#4 にある）。
// パネルを出した相関図の頁の console の誤りと CSP の違反は、network.spec.ts の afterEach の見張りが見る（?session= で開く試験など）。
import { expect, test, type APIRequestContext, type Page } from '@playwright/test';
import { CASTLIST } from './helpers';

type Node = { id: string; name: string };

async function nodes(request: APIRequestContext): Promise<Node[]> {
  const response = await request.get(`${CASTLIST}/api/graph`);
  expect(response.ok()).toBeTruthy();
  return (await response.json()).nodes;
}

async function byName(request: APIRequestContext, name: string): Promise<Node> {
  const node = (await nodes(request)).find((n) => n.name === name);
  expect(node, `${name} が無い`).toBeTruthy();
  return node!;
}

/** そのセッションを選んだ相関図を開き、図を描き終わる（パネルの link を script が受ける）まで待つ。 */
async function openPanel(page: Page, id: string): Promise<void> {
  await page.goto(`/graph/network?session=${id}`);
  await expect(page.locator('#network')).toHaveAttribute('data-state', 'ready');
  await expect(page.locator('#session-panel')).toHaveAttribute('data-session', id);
}

test('どのセッションのパネルも断片の道で引け、無いセッションと id の形でない物は 404 のパネル', async ({ request }) => {
  const all = await nodes(request);
  expect(all).toHaveLength(5);
  for (const node of all) {
    const panel = await request.get(`/graph/network/session/${node.id}`);
    expect(panel.status(), node.name).toBe(200);
    const body = await panel.text();
    expect(body.trimStart(), node.name).toMatch(/^<aside id="session-panel"/);
    expect(body, node.name).toContain(`<code>${node.id}</code>`);
  }
  for (const id of ['019a0000-0000-7000-8000-0000000000ff', 'no-such']) {
    const panel = await request.get(`/graph/network/session/${id}`);
    expect(panel.status(), id).toBe(404);
    expect(await panel.text()).toContain('そのセッションは無い');
  }
});

test('パネルは、起動した人・引き継ぎ・食い違いを出し、link で次のセッションのパネルへ替わる', async ({ page, request }) => {
  const se1 = await byName(request, 'se.1');
  const se2 = await byName(request, 'se.2');
  await openPanel(page, se1.id);
  const panel = page.locator('#session-panel');
  await expect(panel.locator('#session-panel-name')).toHaveText('se.1');
  // 起動した人: 人の起点（pm.1）から。
  await expect(panel.locator('#launched-by li')).toHaveText([/^pm\.1 人・起動した$/, /^tpm\.1 起動した$/, 'se.1']);
  // /clear で退いた。
  await expect(panel.locator('#state')).toContainText('停止');
  await expect(panel.locator('#state .event')).toHaveText('交代');
  // CLI（castlist 6.1.0 から。見本は claude.session の鍵で置いたので、castlist が鍵の種類から claude と引く。AI-82）。
  await expect(panel.locator('#state dt:text-is("CLI") + dd')).toHaveText('claude');
  // 指定は opus、実際は sonnet。
  await expect(panel.locator('#settings .mismatch')).toHaveCount(1);
  // 引き継ぎ先へ（頁は替わらず、パネルと URL の session が替わる）。
  await panel.locator('#continued').getByRole('link', { name: 'se.2' }).click();
  await expect(panel).toHaveAttribute('data-session', se2.id);
  expect(new URL(page.url()).searchParams.get('session')).toBe(se2.id);
  await expect(panel.locator('#session-panel-name')).toHaveText('se.2');
  await expect(panel.locator('#state')).toContainText('稼働中');
  await expect(panel.locator('#continued')).toContainText('se.1');
});

test('パネルは、推しの幕引きで終わった者に停止（推し）と書き、人に種類の印を付ける', async ({ page, request }) => {
  const other = await byName(request, 'other.1');
  await openPanel(page, other.id);
  const panel = page.locator('#session-panel');
  await expect(panel.locator('#state .state')).toHaveText('停止（推し）');
  await expect(panel.locator('#events')).toContainText('workspace_gone');
  const pm = await byName(request, 'pm.1');
  await openPanel(page, pm.id);
  await expect(panel.locator('#session-panel-name')).toHaveText('pm.1 人');
  await expect(panel.locator('#launched-by')).toContainText('ありません（起点）。');
  await expect(panel.locator('#children')).toContainText('tpm.1');
});

test('時刻ずれの印は、登録・出来事・model と effort のどれがずれたセッションにも付き、ずれの無いセッションには付かない', async ({ request }) => {
  for (const [name, skewed] of [['pm.1', true], ['tpm.1', true], ['other.1', true], ['se.1', false], ['se.2', false]] as const) {
    const node = await byName(request, name);
    const panel = await request.get(`/graph/network/session/${node.id}`);
    expect(panel.status(), name).toBe(200);
    const state = /<section id="state">([\s\S]*?)<\/section>/.exec(await panel.text());
    expect(state, `${name} の節「今の状態」が無い`).toBeTruthy();
    expect(state![1].match(/class="skew"/g) ?? [], name).toHaveLength(skewed ? 1 : 0);
  }
});

test('前のプロフィールの道（/actors/<id>）は、308 で相関図へ送り、そのセッションのパネルを出す', async ({ page, request }) => {
  const se1 = await byName(request, 'se.1');
  const moved = await request.get(`/actors/${se1.id}`, { maxRedirects: 0 });
  expect(moved.status()).toBe(308);
  expect(moved.headers()['location']).toBe(`/graph/network?session=${se1.id}`);
  await page.goto(`/actors/${se1.id}`);
  const url = new URL(page.url());
  expect(url.pathname).toBe('/graph/network');
  expect(url.searchParams.get('session')).toBe(se1.id);
  await expect(page.locator('#session-panel')).toHaveAttribute('data-session', se1.id);
  await expect(page.locator('#session-panel-name')).toHaveText('se.1');
  await expect(page.locator('#network')).toHaveAttribute('data-state', 'ready');
});

test('パネルの「課題とメッセージ」は、筋のセッションに課題のパネルと名簿の Key のメッセージ、軸のセッションに送った・受けたメッセージへの link を出し、メッセージの画面へ移る', async ({ page, request }) => {
  const se1 = await byName(request, 'se.1');
  const tpm1 = await byName(request, 'tpm.1');
  // 筋（t-23zs）に乗る se.1: 課題のパネルと、名簿の Key のメッセージ。課題のやりとりの画面へは、課題のパネルから移る（t-fg7q）。
  await openPanel(page, se1.id);
  const related = page.locator('#session-panel #related');
  await expect(related.getByRole('link')).toHaveText(['課題 t-23zs（課題のパネルへ）', 'このセッションの Key のメッセージ']);
  await expect(related.locator('a[href^="/messages/tasks/"]')).toHaveCount(0);
  await related.getByRole('link', { name: 'このセッションの Key のメッセージ' }).click();
  await expect(page).toHaveURL('/messages?key=t-23zs');

  // 真ん中の軸の tpm.1: 名簿の Key が送った・受けたメッセージ。課題の link は出さない。
  await openPanel(page, tpm1.id);
  await expect(related.getByRole('link')).toHaveText(['このセッションの Key が送ったメッセージ', 'このセッションの Key が受けたメッセージ']);
  await related.getByRole('link', { name: 'このセッションの Key が受けたメッセージ' }).click();
  await expect(page).toHaveURL('/messages?to=t-23zs');
  await page.goBack();
  await related.getByRole('link', { name: 'このセッションの Key が送ったメッセージ' }).click();
  await expect(page).toHaveURL('/messages?from=t-23zs');
});
