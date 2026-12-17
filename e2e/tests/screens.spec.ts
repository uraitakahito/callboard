// 画面の道と引数（誤りの画面・前の道の転送・頭の帯）を、本物の castlist・artifact-shelf・pagetray を相手に見る。見本の記録は
// seed.setup.ts が castlist に置く（どれも今の記録で、相関図の既定の期間「直近 24 時間」に入る）。
import { expect, test } from '@playwright/test';
import { CASTLIST, PAGETRAY, SHELF } from './helpers';

test('引数の誤りは、引数の名を書いた 400 の画面', async ({ request }) => {
  for (const [path, word] of [
    ['/graph/network?nope=1', '知らない引数: nope（使えるのは label・from・to・session・task）'],
    ['/graph/network?label=x', 'label は「鍵:値」の形（x）'],
    ['/graph/network?from=yesterday', '「稼働した期間（から）」の日時を読めません。'],
  ]) {
    const page = await request.get(path);
    expect(page.status(), path).toBe(400);
    expect(await page.text(), path).toContain(word);
  }
});

test('前の一覧の道（/actors/）は、308 で相関図へ送り、期間の名を替えて運ぶ', async ({ page, request }) => {
  const moved = await request.get('/actors/?label=tpm.key:t-23zs&kind=ai&nope=1', { maxRedirects: 0 });
  expect(moved.status()).toBe(308);
  // 期間が無ければ、前の既定の直近 7 日を明示して付ける。消した表の引数と知らない引数は落とす。
  expect(moved.headers()['location']).toMatch(/^\/graph\/network\?label=tpm\.key:t-23zs&from=[^&]+&to=[^&#]+$/);
  await page.goto('/actors/?label=tpm.key:t-23zs');
  const url = new URL(page.url());
  expect(url.pathname).toBe('/graph/network');
  expect(url.searchParams.get('label')).toBe('tpm.key:t-23zs');
  expect(url.searchParams.get('from')).toBeTruthy();
  expect(url.searchParams.get('to')).toBeTruthy();
  await expect(page.locator('#network')).toHaveAttribute('data-state', 'ready');
  // active_from・active_to は from・to の名で運ぶ。
  await page.goto('/actors?label=tpm.key:t-23zs&active_from=2000-01-01T00:00&active_to=2000-01-02T00:00');
  const old = new URL(page.url()).searchParams;
  expect([...old.keys()]).toEqual(['label', 'from', 'to']);
  expect([old.get('from'), old.get('to')]).toEqual(['2000-01-01T00:00', '2000-01-02T00:00']);
  await expect(page.locator('#network')).toHaveAttribute('data-state', 'empty');
});

test('消したセッションの表の絞り・次の頁の URL は、誤りの画面でなく、表の引数を落とした相関図で開く', async ({ page }) => {
  await page.goto('/graph/network?label=tpm.key:t-23zs&label=project:castlist&kind=ai&sort=entered&limit=2&after=x#sessions');
  const url = new URL(page.url());
  expect(url.pathname + url.search).toBe('/graph/network?label=tpm.key:t-23zs');
  await expect(page.locator('#network')).toHaveAttribute('data-state', 'ready');
  await expect(page.locator('#sessions')).toHaveCount(0);
});

test('相手の castlist は画面を持たない（2.0.0 から）。前の画面の道は 404', async ({ request }) => {
  for (const path of ['/', '/graph/timeline', '/graph/network', '/static/site.css']) {
    expect((await request.get(`${CASTLIST}${path}`)).status(), path).toBe(404);
  }
  expect((await request.get(`${CASTLIST}/api/timeline`)).status()).toBe(200);
});

test('相手の artifact-shelf と pagetray は画面を持たない。前の画面の道は 404 で、API はそれぞれの受け持ちだけ（AI-59）', async ({ request }) => {
  for (const base of [SHELF, PAGETRAY]) {
    for (const path of ['/', '/?project=x', '/x/', '/x/K-1/', '/messages']) {
      const answer = await request.get(`${base}${path}`);
      expect(answer.status(), `${base}${path}`).toBe(404);
      expect(answer.headers()['content-type'] ?? '', path).not.toContain('text/html');
    }
  }
  for (const path of ['/api/pages', '/api/pages/facets', '/api/files/rules']) {
    expect((await request.get(`${SHELF}${path}`)).status(), path).toBe(200);
    expect((await request.get(`${PAGETRAY}${path}`)).status(), path).toBe(404);
  }
  expect((await request.get(`${PAGETRAY}/api/messages`)).status()).toBe(200);
  expect((await request.get(`${SHELF}/api/messages`)).status()).toBe(404);
});

// 頭の帯の右の「ほかの画面」（t-f97g）。callboard の外の heptascope・authzdesk を、新しい tab で開く。
// e2e は口の設定を書かないので、既定（127.0.0.1:8804・8805）を指す。
test('どの画面の頭の帯にも、heptascope と authzdesk を新しい tab で開く link があり、英語でも名は替わらない', async ({ browser, baseURL }) => {
  for (const locale of ['ja-JP', 'en-US']) {
    const context = await browser.newContext({ locale, baseURL });
    const page = await context.newPage();
    for (const path of ['/', '/graph/network', '/usage/', '/pages/', '/messages']) {
      await page.goto(path);
      const apps = page.locator('header.bar nav.apps a');
      await expect(apps, `${locale} ${path}`).toHaveText(['heptascope', 'authzdesk']);
      for (const [name, href] of [['heptascope', 'http://127.0.0.1:8804/'], ['authzdesk', 'http://127.0.0.1:8805/']]) {
        const link = page.locator('header.bar nav.apps a', { hasText: name });
        await expect(link).toHaveAttribute('href', href);
        await expect(link).toHaveAttribute('target', '_blank');
        await expect(link).toHaveAttribute('rel', 'noopener');
      }
    }
    const label = locale === 'en-US' ? 'heptascope (opens in a new tab)' : 'heptascope（新しいタブで開く）';
    await expect(page.locator('header.bar nav.apps a').first()).toHaveAttribute('aria-label', label);
    await context.close();
  }
});

test('狭い画面（375px）でも、頭の帯は行ごとに折り返し、横にはみ出さず、語の中で折れない', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 800 });
  // 今の画面の印（t-u84a）は項目を左右に広げるので、印の付く画面（/usage/）も見る。印は帯の高さを変えない。
  const heights: number[] = [];
  for (const path of ['/', '/usage/']) {
    await page.goto(path);
    await expect(page.locator('header.bar nav.apps a')).toHaveCount(2);
    await expect(page.locator('header.bar nav.screens a[aria-current="page"]')).toHaveCount(path === '/' ? 0 : 1);
    const bar = await page.locator('header.bar').evaluate((el) => ({ scroll: el.scrollWidth, client: el.clientWidth }));
    expect(bar.scroll, `${path}: ${JSON.stringify(bar)}`).toBeLessThanOrEqual(bar.client);
    for (const link of await page.locator('header.bar a').all()) {
      const box = (await link.boundingBox())!;
      const name = `${path}: ${await link.textContent() ?? ''}`;
      expect(box.x + box.width, name).toBeLessThanOrEqual(375);
      // 語の中で折れず、↗ も名と同じ行（link は 1 行の高さ）。
      expect(box.height, name).toBeLessThan(30);
    }
    // nav の中だけで折ると、今の画面の link が 1 列に積まれて 200px を越えた（review-4）。行ごとに折れば 120px ほど。
    const height = (await page.locator('header.bar').boundingBox())!.height;
    expect(height, path).toBeLessThanOrEqual(160);
    heights.push(await page.locator('header.bar nav.screens').evaluate((el) => el.getBoundingClientRect().height));
  }
  expect(heights[1], JSON.stringify(heights)).toBe(heights[0]);
});
