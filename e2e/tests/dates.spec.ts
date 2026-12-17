// 期間の欄（browser の日時の欄 `datetime-local`）と、期間をすぐ選ぶ link を、本物の browser で見る（castlist の e2e/tests/dates.spec.ts を移した物）。
// 見本の記録は seed.setup.ts が置く（どれも今の記録で、Key t-23zs のセッションは tpm.1・se.1・se.2）。
// 画面の時刻は日本時間（playwright.config.ts の timezoneId も Asia/Tokyo）。
import { expect, test, type Page } from '@playwright/test';

/** ラベル `tpm.key:t-23zs` で絞った図のセッション。人の pm.1 はラベルを持たないが、tpm.1 を起こした線の端として材料に入る。 */
const MATCHED = ['pm.1', 'se.1', 'se.2', 'tpm.1'];

/** 相関図が引いた材料（図と同じ絞り）の、セッションの名（字の順）。 */
async function names(page: Page): Promise<string[]> {
  const src = await page.locator('#network').getAttribute('data-src');
  const answer = await page.request.get(src!);
  expect(answer.status(), src!).toBe(200);
  return (await answer.json()).sessions.map((s: { name: string }) => s.name).sort();
}

/** 相関図を開き、描き終わる（見本の出る期間は ready、出ない期間は empty）まで待つ。途中で次の頁へ移らないため。 */
async function open(page: Page, path: string, state = 'ready'): Promise<void> {
  await page.goto(path);
  await expect(page.locator('#network')).toHaveAttribute('data-state', state);
}

/** console の誤り・page の誤り（相関図の script も、何も出さないはず）。 */
function watch(page: Page): string[] {
  const problems: string[] = [];
  page.on('console', (m) => {
    if (m.type() === 'error') problems.push(`console: ${m.text()}`);
  });
  page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`));
  return problems;
}

test('期間の欄は日時の欄で、入れた日本時間で図を絞り、送った後も同じ値を出す', async ({ page }) => {
  const problems = watch(page);
  await open(page, '/graph/network?label=tpm.key:t-23zs');
  const graph = page.locator('form[action="/graph/network"]');
  const from = graph.locator('input[name="from"]');
  const to = graph.locator('input[name="to"]');
  await expect(from).toHaveAttribute('type', 'datetime-local');
  await expect(to).toHaveAttribute('type', 'datetime-local');
  expect(await names(page)).toEqual(MATCHED);

  // 昔の期間: 条件に合うセッションはない。browser は日本時間の字を送り、欄にはその値が戻る。
  await to.fill('2000-01-01T09:00');
  await graph.getByRole('button', { name: '絞り込む' }).click();
  await expect(page).toHaveURL(/to=2000-01-01T09%3A00/);
  await expect(page.locator('#network')).toHaveAttribute('data-state', 'empty');
  await expect(to).toHaveValue('2000-01-01T09:00');
  await expect(graph.locator('input[name="label"]')).toHaveValue('tpm.key:t-23zs');
  expect(problems).toEqual([]);
});

test('RFC 3339 の期間の link は、日本時間の欄の値で出し、そのまま送り直せる', async ({ page }) => {
  await page.goto('/graph/network?from=2000-01-01T00:00:00Z&to=2030-01-01T00:00:07.120%2B09:00');
  const graph = page.locator('form[action="/graph/network"]');
  const from = graph.locator('input[name="from"]');
  const to = graph.locator('input[name="to"]');
  await expect(from).toHaveValue('2000-01-01T09:00');
  // callboard は 3 桁で出す。browser は、終わりの 0 を落とした字（.12）を値にする（送るのもその字で、callboard は読める）。
  await expect(to).toHaveValue('2030-01-01T00:00:07.12');
  // 秒やミリ秒の付いた値でも、browser は送るのを断らない。
  expect(await to.evaluate((e: HTMLInputElement) => e.checkValidity())).toBe(true);
  await graph.getByRole('button', { name: '絞り込む' }).click();
  await expect(page).toHaveURL(/to=2030-01-01T00%3A00%3A07\.12(&|$)/);
  await expect(to).toHaveValue('2030-01-01T00:00:07.12');
  await expect(to).toHaveAttribute('value', '2030-01-01T00:00:07.120');
  await expect(page.locator('#network')).toHaveAttribute('data-state', 'ready');
});

test('期間をすぐ選ぶ link は、ほかの条件のまま期間だけを替えて絞る', async ({ page }) => {
  const problems = watch(page);
  await open(page, '/graph/network?label=tpm.key:t-23zs');
  expect(await names(page)).toEqual(MATCHED);

  // 見本は今の記録なので、昨日には稼働していない。
  await page.getByRole('link', { name: '昨日', exact: true }).click();
  await expect(page).toHaveURL(/label=tpm\.key:t-23zs/);
  await expect(page).toHaveURL(/from=\d{4}-\d\d-\d\dT00:00:00%2B09:00&to=\d{4}-\d\d-\d\dT00:00:00%2B09:00/);
  await expect(page.locator('#network')).toHaveAttribute('data-state', 'empty');
  // 図の欄には、その期間の日本時間の 0 時。
  await expect(page.locator('form[action="/graph/network"] input[name="from"]')).toHaveValue(/T00:00$/);

  // 直近 1 時間なら、初めと同じセッション。
  await page.getByRole('link', { name: '直近 1 時間', exact: true }).click();
  await expect(page).toHaveURL(/label=tpm\.key:t-23zs/);
  await expect(page.locator('#network')).toHaveAttribute('data-state', 'ready');
  expect(await names(page)).toEqual(MATCHED);
  expect(problems).toEqual([]);
});
