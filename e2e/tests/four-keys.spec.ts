// Four Keys の頁（/four-keys/。t-9gxu）を、本物の four-keys（出した版）を相手に、本物の browser で見る。
// 見本は、この試験が four-keys の API で置く: container の repo「e2e/demo」（PutRepo）と、違う版のデプロイ 2 つ（PutDeployment。
// 今の週の中の時刻）。roster が送るデプロイなので、推し量りは無い。
import { expect, test } from '@playwright/test';
import { FOUR_KEYS, collectProblems } from './helpers';

test('Four Keys の頁は、four-keys の数を読んで、週の棒と repo の行を出す（script は使わない）', async ({ page, request }) => {
  const problems = collectProblems(page);
  const repo = await request.put(`${FOUR_KEYS}/api/repos/e2e/demo`, {
    data: { deployFrom: 'container', image: 'ghcr.io/e2e/demo' },
  });
  expect(repo.ok(), await repo.text()).toBeTruthy();
  // 今の時刻の少し前（窓は今の週を含む 4 週なので、月曜 0 時の直後に流しても窓に入る）。
  const now = Date.now();
  for (const [id, version, ago] of [
    ['e2e-1', 'v1.0.0', 120_000],
    ['e2e-2', 'v1.1.0', 60_000],
  ] as const) {
    const deployment = await request.put(`${FOUR_KEYS}/api/deployments/${id}`, {
      data: { repo: 'e2e/demo', version, startedAt: new Date(now - ago).toISOString(), source: 'roster' },
    });
    expect(deployment.ok(), await deployment.text()).toBeTruthy();
  }

  // 頭の帯の link から開く。
  await page.goto('/');
  await expect(page.locator('#four-keys')).toContainText('つながっています');
  await page.locator('header nav.screens a', { hasText: 'Four Keys' }).click();
  await expect(page).toHaveURL(/\/four-keys\/$/);
  await expect(page).toHaveTitle('Four Keys ・ callboard');
  // 週の棒: 4 週。デプロイの在る週は 1 つで、記したデプロイ 2（推し量りは無い）。
  await expect(page.locator('#weeks svg.chart g.week')).toHaveCount(4);
  await expect(page.locator('#weeks svg.chart rect.deploy')).toHaveCount(1);
  await expect(page.locator('#weeks svg.chart rect.inferred')).toHaveCount(0);
  await expect(page.locator('#weeks svg.chart text.value', { hasText: /^2$/ })).toHaveCount(1);
  await expect(page.locator('#weeks tbody tr')).toHaveCount(4);
  await expect(page.locator('#weeks tbody tr').last()).toContainText('途中');
  // repo の行。
  const row = page.locator('#repos tbody tr').filter({ has: page.locator('td:first-child', { hasText: 'demo' }) });
  await expect(row).toHaveCount(1);
  await expect(row.locator('td.num').first()).toContainText('2');
  // 今の状態: 開いた障害は無い。
  await expect(page.locator('#now dd').first()).toHaveText('0');
  await expect(page.locator('a', { hasText: 'heptascope で課題ごとに調べる' })).toHaveAttribute('target', '_blank');
  expect(await page.locator('body script').count()).toBe(0);
  // 記した物だけ（four-keys の recordedOnly=true）でも、同じ 2。
  await page.locator('a', { hasText: '記した物だけを出す' }).click();
  await expect(page).toHaveURL(/\/four-keys\/\?recorded=true$/);
  await expect(page.locator('#weeks svg.chart text.value', { hasText: /^2$/ })).toHaveCount(1);
  expect(problems).toEqual([]);
});
