// 使用量（/usage/）を、本物の castlist（2.1.0 から）を相手に、本物の browser で見る。数の行は seed.setup.ts が castlist の API
// （PutUsage）で置く: se.1 の main（Opus。3 リクエスト・$1.50。段 1 に 1 リクエスト・段 9 に 2 リクエスト）と subagent（Opus。Explore 1 リクエスト・$0.10 と
// general-purpose 1 リクエスト・$0.15）、other.1 の main（Haiku。1 リクエスト・$0.01）。main の行の effort と、セッションの最新の effort は、se.1 が high・other.1 が low
// （subagent の行は effort を持たない）。セッションはみな claude.session の鍵で置くので、CLI はみな claude（castlist 6.1.0 が鍵の種類から引く）。
// 見本のセッションに役割のラベル（tpm.role）は無いので、役割は「（無し）」の 1 行。課題は tpm.key（t-23zs・t-99）。
import { expect, test, type Page } from '@playwright/test';
import { collectProblems } from './helpers';

/** 表（effort ごと `efforts`・役割ごと `roles`・役割ごとの total input tokens `role-contexts`・課題ごと `subjects`）の、名の行の、数の欄。 */
const cells = (page: Page, section: string, name: string) =>
  page
    .locator(`#${section} tbody tr`)
    .filter({ has: page.locator('td:first-child', { hasText: name }) })
    .locator('td.num');

test('使用量は、見本の数の行を、全体・役割ごと・課題ごとの表で出す（script は使わない）', async ({ page }) => {
  const problems = collectProblems(page);
  // 頭の帯の link から開く。期間が無いので、直近 7 日。
  await page.goto('/');
  await page.locator('header nav a', { hasText: '使用量' }).click();
  await expect(page).toHaveURL(/\/usage\/$/);
  await expect(page).toHaveTitle('使用量 ・ callboard');
  await expect(page.locator('#window')).toContainText('期間が無いので、直近 7 日');
  // 全体: セッション・リクエスト・額・1 リクエストあたりの額（$1.76 ÷ 6）・subagent のリクエスト。下に「API リクエスト」の説明 1 行（t-jyst の B2）。
  await expect(page.locator('#total dd')).toHaveText(['2', '6', '$1.76', '$0.293', '2（額 $0.25。全体の額の 14.2%）']);
  await expect(page.locator('#total p.legend')).toContainText('API リクエスト: CLI が AI（model）にリクエストを送り、返事（レスポンス）を 1 つ受け取った数です（Claude Code は応答 1 つ、Codex CLI は使った量の記録 1 つを 1 リクエストと数えます）。');
  // effort ごと（額の大きい順）: セッション・リクエスト・total input tokens・出力のトークン（どれも main と subagent。見本の行のトークンは小さいので 0k）・額・比・1 リクエストあたり。subagent の 2 行は「記録なし」（AI-82）。
  await expect(page.locator('#efforts tbody tr td:first-child')).toHaveText(['high', '記録なし', 'low']);
  await expect(cells(page, 'efforts', 'high')).toHaveText(['1', '3', '0k', '0k', '$1.50', '85.2%', '$0.500']);
  await expect(cells(page, 'efforts', '記録なし')).toHaveText(['1', '2', '0k', '0k', '$0.25', '14.2%', '$0.125']);
  await expect(cells(page, 'efforts', 'low')).toHaveText(['1', '1', '0k', '0k', '$0.01', '0.6%', '$0.010']);
  // 役割ごとは 2 つの表（t-jyst の W3）。上: セッション・リクエスト（main）・額（main）・比・1 リクエストあたり（main。$1.51 ÷ 4）・subagent の額。
  await expect(page.locator('#roles tbody tr')).toHaveCount(1);
  await expect(cells(page, 'roles', '（無し）')).toHaveText(['2', '4', '$1.51', '85.8%', '$0.378', '$0.25']);
  // 下: 中央・上から 1 割・最大の total input tokens・200k 以上のリクエスト・その割合・200k 以上のリクエストの額・その割合。
  // main の段は 0 に 1 リクエスト・1 に 1 リクエスト・9 に 2 リクエスト（subagent の段は混ぜない）。2 番目は段 1、4 番目は段 9。200k 以上は段 9 の 2 リクエスト・$1.00。
  await expect(page.locator('#role-contexts tbody tr')).toHaveCount(1);
  await expect(cells(page, 'role-contexts', '（無し）')).toHaveText(['25k〜', '225k〜', '230k', '2', '50.0%', '$1.00', '66.2%']);
  // 課題ごと（額の大きい順）: セッション・リクエスト（main と subagent）・額・1 リクエストあたり・最大の total input tokens。
  await expect(page.locator('#subjects tbody tr td:first-child')).toHaveText(['t-23zs', 't-99']);
  await expect(cells(page, 'subjects', 't-23zs')).toHaveText(['1', '5', '$1.75', '$0.350', '230k']);
  await expect(cells(page, 'subjects', 't-99')).toHaveText(['1', '1', '$0.01', '$0.010', '10k']);
  await expect(page.locator('main')).toContainText('額は、使った量を API の値段に直した目安で、払う額ではありません。');
  expect(await page.locator('body script').count()).toBe(0);

  // ラベルで絞る（castlist が絞る）。form から送る。
  await page.locator('input[name="label"]').first().fill('tpm.key:t-99');
  await page.getByRole('button', { name: '絞り込む' }).click();
  await expect(page).toHaveURL(/label=tpm\.key(:|%3A)t-99/);
  await expect(page.locator('#total dd').first()).toHaveText('1');
  await expect(page.locator('#subjects tbody tr td:first-child')).toHaveText(['t-99']);

  // CLI で絞る（callboard が絞る。AI-82）。見本はみな claude なので、claude は絞らない時と同じで、codex は一覧に無い。分からない行は無い。
  await page.goto('/usage/');
  await expect(page.locator('select[name="cli"] option')).toHaveText(['すべて', 'claude（2 セッション）']);
  await page.locator('select[name="cli"]').selectOption('claude');
  await page.getByRole('button', { name: '絞り込む' }).click();
  await expect(page).toHaveURL(/cli=claude/);
  await expect(page.locator('#total dd').first()).toHaveText('2');
  await expect(page.locator('#cli-unknown')).toHaveCount(0);
  await page.goto('/usage/?cli=codex');
  await expect(page.locator('.empty')).toHaveText('この期間に、数の記録はありません。');
  expect((await page.request.get('/usage/?cli=Codex!')).status()).toBe(400);

  // 期間の外には、記録が無い。31 日を越える期間は 400。
  await page.goto('/usage/?from=2000-01-01T00:00&to=2000-01-02T00:00');
  await expect(page.locator('.empty')).toHaveText('この期間に、数の記録はありません。');
  await expect(page.locator('#window')).toContainText('2000-01-01 00:00:00');
  const long = await page.request.get('/usage/?from=2026-01-01T00:00&to=2026-03-01T00:00');
  expect(long.status()).toBe(400);
  expect(await long.text()).toContain('期間は 31 日までです');
  expect(problems).toEqual([]);
});

test('使用量の画面に図と幅の欄は無く（script も使わない）、相関図のパネルに使用量の節を出す', async ({ page, request }) => {
  const problems = collectProblems(page);
  // 使用量の画面の「total input tokens の段ごとの額」と「日ごとの額」の図と、幅の欄は外した（t-kd82）。
  await page.goto('/usage/');
  await expect(page.locator('#total')).toBeVisible();
  await expect(page.locator('svg.chart')).toHaveCount(0);
  await expect(page.locator('#by-context, #by-day, #by-role')).toHaveCount(0);
  await expect(page.locator('select[name="step"]')).toHaveCount(0);
  expect(await page.locator('body script').count()).toBe(0);

  // 相関図のパネルの使用量の節。要約の出来事（要約の前と後のトークン付き）は seed.setup.ts が置く。印の時刻は
  // castlist が受けた時刻で、図の横は数の行の在る時だけなので、試験の中で置くと、seed との間に UTC の時が替わった回だけ印が図の外に
  // 出る（AI-67）。
  const lanes = await (await request.get('/api/network/lanes?label=tpm.key:t-23zs')).json();
  const se1 = lanes.sessions.find((s: { name: string }) => s.name === 'se.1');
  await page.goto(`/graph/network?label=tpm.key:t-23zs&session=${se1.id}`);
  await expect(page.locator('#network')).toHaveAttribute('data-state', 'ready');
  const panel = page.locator('#session-panel');
  await expect(panel.locator('#session-panel-name')).toHaveText('se.1');
  const usage = panel.locator('#usage');
  await expect(usage.locator('h2')).toHaveText('使用量（直近 31 日）');
  await expect(usage.locator('dd').first()).toHaveText('$1.75（main $1.50・subagent $0.25）');
  const line = usage.locator('svg.chart');
  await expect(line).toHaveAttribute('aria-label', /^total input tokens の段々の線/);
  await expect(line.locator('path.context')).toHaveCount(1);
  await expect(line.locator('line.compact')).toHaveCount(1);
  await expect(line.locator('line.compact title')).toContainText('（180k → 30k）');
  expect(problems).toEqual([]);
});

// 絞りの候補（t-nd3w）: 役割と課題は選ぶ一覧、ほかのラベルは候補付きの欄。候補は、表示と同じ期間に稼働したセッション（castlist の
// ListSessions）のラベルから作る。見本のセッションのラベルは project と tpm.key だけなので、役割と課題の一覧は「すべて」だけ。
test('ラベルの絞りは、役割と課題の一覧と、候補付きの欄で選べる（script は使わない）', async ({ page }) => {
  const problems = collectProblems(page);
  await page.goto('/usage/');
  const role = page.getByLabel('役割');
  const subject = page.getByLabel('課題');
  await expect(role.locator('option')).toHaveText(['すべて']);
  await expect(subject.locator('option')).toHaveText(['すべて']);
  // ほかのラベルの欄の候補: セッションの多い順（pm.1・tpm.1・se.1・se.2・other.1 の 5 セッションが project:castlist、t-23zs は 3 セッション）。
  const field = page.getByLabel('ほかのラベル');
  await expect(field).toHaveAttribute('list', 'label-choices');
  const choices = page.locator('datalist#label-choices option');
  expect(await choices.evaluateAll((os) => os.map((o) => [(o as HTMLOptionElement).value, o.textContent]))).toEqual([
    ['project:castlist', 'project:castlist（5 セッション）'],
    ['tpm.key:t-23zs', 'tpm.key:t-23zs（3 セッション）'],
    ['tpm.key:t-99', 'tpm.key:t-99（1 セッション）'],
  ]);
  // 候補の値を欄に入れて送ると絞れる（castlist が絞る）。絞っても候補は減らない。
  await field.fill('tpm.key:t-99');
  await page.getByRole('button', { name: '絞り込む' }).click();
  await expect(page).toHaveURL(/label=tpm\.key(:|%3A)t-99/);
  await expect(page.locator('#subjects tbody tr td:first-child')).toHaveText(['t-99']);
  await expect(page.locator('datalist#label-choices option')).toHaveCount(3);
  await expect(page.getByLabel('ほかのラベル').first()).toHaveValue('tpm.key:t-99');

  // URL の役割は、一覧で選ばれている（候補に無い値も残す）。一覧の値を「すべて」に戻して送ると、その条件は外れる。
  await page.goto('/usage/?label=tpm.role:auditor&label=tpm.key:t-99');
  await expect(page.getByLabel('役割')).toHaveValue('tpm.role:auditor');
  await expect(page.locator('.empty')).toHaveText('この期間に、数の記録はありません。');
  await page.getByLabel('役割').selectOption('');
  await page.getByRole('button', { name: '絞り込む' }).click();
  await expect(page).not.toHaveURL(/tpm\.role/);
  await expect(page.locator('#subjects tbody tr td:first-child')).toHaveText(['t-99']);
  expect(await page.locator('body script').count()).toBe(0);
  expect(problems).toEqual([]);
});

test('英語の画面では、絞りの欄の名と「すべて」とセッションの数を英語で出す', async ({ browser }) => {
  const context = await browser.newContext({ locale: 'en-US', baseURL: test.info().project.use.baseURL });
  const page = await context.newPage();
  const problems = collectProblems(page);
  await page.goto('/usage/?label=tpm.role:auditor');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await expect(page.getByLabel('Role')).toHaveValue('tpm.role:auditor');
  await expect(page.getByLabel('Role').locator('option')).toHaveText(['All', 'auditor']);
  await expect(page.getByLabel('Issue').locator('option')).toHaveText(['All']);
  await expect(page.getByLabel('Other label')).toHaveAttribute('list', 'label-choices');
  // 数は 1 と 2 以上で言い分ける。値（ラベル）は訳さない。
  await expect(page.locator('datalist#label-choices option')).toHaveText([
    'project:castlist (5 sessions)',
    'tpm.key:t-23zs (3 sessions)',
    'tpm.key:t-99 (1 session)',
  ]);
  expect(problems).toEqual([]);
  await context.close();
});

/** model と役割ごとの行列（`#models`）の、`part`（thead・tbody・tfoot）の行ごとの欄の字。 */
const grid = (page: Page, part: string) =>
  page.locator(`#models ${part} tr`).evaluateAll((rows) =>
    rows.map((row) =>
      [...row.querySelectorAll('th, td')].map((cell) => {
        const copy = cell.cloneNode(true) as HTMLElement;
        copy.querySelectorAll('br').forEach((br) => br.replaceWith(' '));
        return (copy.textContent ?? '').replace(/\s+/g, ' ').trim();
      }),
    ),
  );

test('model と役割ごとの行列は、役割と agent type を行に、model を額の大きい順の列に出す（script は使わない）', async ({ page }) => {
  const problems = collectProblems(page);
  await page.goto('/usage/');
  await expect(page.locator('#models h2')).toHaveText('model と役割ごと');
  expect(await grid(page, 'thead')).toEqual([['役割・agent type', 'claude-opus-5-5', 'claude-haiku-5-5', '計']]);
  expect(await grid(page, 'tbody')).toEqual([
    ['（無し） high（1 セッション）・low（1 セッション）', '$1.50 3 リクエスト', '$0.01 1 リクエスト', '$1.51'],
    ['subagent: general-purpose', '$0.15 1 リクエスト', '—', '$0.15'],
    ['subagent: Explore', '$0.10 1 リクエスト', '—', '$0.10'],
  ]);
  expect(await grid(page, 'tfoot')).toEqual([
    ['計', '$1.75', '$0.01', '$1.76'],
    ['全体の額に対する比', '99.4%', '0.6%', '100.0%'],
    ['1 リクエストあたり', '$0.350', '$0.010', '$0.293'],
  ]);
  await expect(page.locator('#models tbody td.heat-3')).toHaveCount(1);
  await expect(page.locator('#models tbody td.heat-2')).toHaveCount(2);
  await expect(page.locator('#models tbody td.heat-1')).toHaveCount(1);
  await expect(page.locator('#models tbody td.heat-3')).toHaveAttribute('title', '1 リクエストあたり $0.500');
  // agent type の名にマウスを重ねると、何をする物かの説明（t-3jkq）。説明のある名には点線の下線。
  const explore = page.locator('#models tbody .helper', { hasText: 'Explore' });
  await expect(explore).toHaveAttribute('title', 'file や字を探して、在り処と抜き書きを返す、読むだけの subagent。探しを何度も繰り返すので、リクエストが多くなりやすい。');
  expect(await explore.evaluate((el) => getComputedStyle(el).textDecorationStyle)).toBe('dotted');
  // 名の無い行には説明を付けない。
  await expect(page.locator('#models tbody td:first-child [title]')).toHaveCount(2);
  // 絞ると、行列も同じ行から作る（other.1 の main だけ）。
  await page.goto('/usage/?label=tpm.key:t-99');
  expect(await grid(page, 'tbody')).toEqual([['（無し） low', '$0.01 1 リクエスト', '$0.01']]);
  expect(await page.locator('body script').count()).toBe(0);
  expect(problems).toEqual([]);
});

test('行列の地の色は、明るい色と暗い色の両方で、site.css の変数の色', async ({ page }) => {
  const colours = () =>
    page.evaluate(() => {
      const css = (name: string) => {
        const probe = document.createElement('div');
        probe.style.color = `var(${name})`;
        document.body.append(probe);
        const rgb = getComputedStyle(probe).color;
        probe.remove();
        return rgb.replace(/\s/g, '');
      };
      const cell = (n: number) => getComputedStyle(document.querySelector(`#models tbody td.heat-${n}`)!).backgroundColor.replace(/\s/g, '');
      return { got: [cell(1), cell(2), cell(3)], want: [css('--heat-1'), css('--heat-2'), css('--heat-3')] };
    });
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto('/usage/');
  const light = await colours();
  expect(light.got).toEqual(light.want);
  await page.emulateMedia({ colorScheme: 'dark' });
  await expect.poll(async () => (await colours()).got).not.toEqual(light.got);
  const dark = await colours();
  expect(dark.got).toEqual(dark.want);
});

test('英語の画面では、行列の見出しと行の名と下の行と effort のセッションの数を英語で出す', async ({ browser }) => {
  const context = await browser.newContext({ locale: 'en-US', baseURL: test.info().project.use.baseURL });
  const page = await context.newPage();
  const problems = collectProblems(page);
  await page.goto('/usage/');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await expect(page.locator('#models h2')).toHaveText('By model and role');
  await expect.poll(() => grid(page, 'thead')).toEqual([['Role / agent type', 'claude-opus-5-5', 'claude-haiku-5-5', 'Total']]);
  await expect.poll(() => grid(page, 'tbody')).toEqual([
    ['(none) high (1 session), low (1 session)', '$1.50 3 requests', '$0.01 1 request', '$1.51'],
    ['Subagent: general-purpose', '$0.15 1 request', '—', '$0.15'],
    ['Subagent: Explore', '$0.10 1 request', '—', '$0.10'],
  ]);
  await expect.poll(() => grid(page, 'tfoot')).toEqual([
    ['Total', '$1.75', '$0.01', '$1.76'],
    ['Share of total cost', '99.4%', '0.6%', '100.0%'],
    ['Per request', '$0.350', '$0.010', '$0.293'],
  ]);
  await expect(page.locator('#models tbody td.heat-3')).toHaveAttribute('title', '$0.500 per request');
  // effort ごとの表の「記録なし」と、CLI の一覧の字（AI-82）。
  await expect(page.locator('#efforts h2')).toHaveText('By effort');
  await expect(page.locator('#efforts tbody tr td:first-child')).toHaveText(['high', 'Not recorded', 'low']);
  await expect(page.locator('select[name="cli"] option')).toHaveText(['All', 'claude (2 sessions)']);
  await expect(page.locator('#models tbody .helper', { hasText: 'general-purpose' })).toHaveAttribute(
    'title',
    'A catch-all subagent the main agent hands research or multi-step work to. The bigger the task handed over, the bigger the cost.',
  );
  expect(problems).toEqual([]);
  await context.close();
});
