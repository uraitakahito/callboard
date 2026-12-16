// ページの一覧（/pages/）を、本物の artifact-shelf（AI-59 で pagetray から分けた）を相手に、本物の browser で見る。pagetray の e2e の list・reply・review・files の
// 試験から、browser でしか見えない物（script の動き・本文の枠・file を上げる枠）と、人が押してたどる道を移した物。
// HTML の字は crates/server/tests/pages.rs（Rust）が見る。
// 待ちの数（返事待ち・レビュー待ち・上げた）は置き場の全部を数えるので、待ちにしたページは、試験の終わりまでに答えたにする。
import { expect, test } from '@playwright/test';
import { SHELF, PNG, bandBottom, choice, choose, collectProblems, fileRows, fresh, openLive, pageRow, pageRows, placeFile, placePage, reply, reviewMarks, scrollListDown, uploadBox, viewer, waitingCount } from './helpers';

const html = (title: string, body = '<p>本文</p>') => `<!doctype html><title>${title}</title><h1>${title}</h1>${body}`;

test('頭の帯の「ページ」は callboard の一覧を開き、メッセージの一覧と行き来できる', async ({ page, request }) => {
  await placePage(request, 'pg-link', 'K-1', 'plan', html('一枚目'));
  await page.goto('/');
  await page.locator('header.bar').getByRole('link', { name: 'ページ', exact: true }).click();
  await expect(page).toHaveURL(/\/pages\/$/);
  await expect(page).toHaveTitle(/ページの置き場（artifact-shelf） ・ callboard$/);
  await expect(pageRow(page, '/pg-link/K-1/plan-1.html')).toBeVisible();
  await page.locator('#toolbar').getByRole('link', { name: 'メッセージ', exact: true }).click();
  await expect(page).toHaveURL(/\/messages$/);
  await page.locator('#toolbar').getByRole('link', { name: 'ページ', exact: true }).click();
  await expect(page).toHaveURL(/\/pages\/$/);
});

test('行を押すと本文の枠に 1 枚だけ出る。絞り込み・検索・並びが動く。console の誤りも CSP の違反も無い', async ({ page, request }) => {
  const problems = collectProblems(page);
  const plan = await placePage(request, 'pg-rows', 'A-1', 'plan', html('計画の題', '<p id="mark">みかんの本文</p>'), 'software-engineer', 'workspace:1');
  const result = await placePage(request, 'pg-rows', 'A-1', 'result', html('結果の題', '<p>りんご</p>'), 'software-engineer', 'workspace:1');
  const brief = await placePage(request, 'pg-rows', 'B-2', 'brief', html('依頼書の題'), 'tpm');

  await page.goto('/pages/?project=pg-rows');
  await expect(pageRows(page)).toHaveCount(3);
  await expect(pageRows(page).locator('.name')).toHaveText(['brief-1', 'result-1', 'plan-1']);
  const row = pageRow(page, plan);
  await expect(row.locator('.title')).toHaveText('計画の題');
  await expect(row.locator('.who')).toHaveText('software-engineer ・ workspace:1');
  await expect(viewer(page)).toContainText('ページを選ぶと、ここに 1 枚だけ出る');

  // 行を押すと、本文の枠に artifact-shelf のページが出る（URL に open が付く。枠の中身は artifact-shelf から直に読む）。
  await row.locator(':scope > a').click();
  await expect(page).toHaveURL(/open=%2Fpg-rows%2FA-1%2Fplan-1\.html/);
  await expect(viewer(page).locator('iframe')).toHaveAttribute('src', `${SHELF}${plan}`);
  await expect(page.frameLocator('#viewer iframe').locator('#mark')).toHaveText('みかんの本文');
  await expect(viewer(page).getByRole('link', { name: '別の tab で開く' })).toHaveAttribute('href', `${SHELF}${plan}`);
  await expect(pageRow(page, plan).locator(':scope > a')).toHaveAttribute('aria-current', 'true');

  // 絞り込み: 候補を押すと合う行だけになり、もう一度押すと外れる。本文の枠は、そのまま。
  await choose(page, 'Key', 'B-2');
  await expect(pageRows(page)).toHaveCount(1);
  await expect(pageRow(page, brief)).toBeVisible();
  await expect(viewer(page).locator('iframe')).toHaveAttribute('src', `${SHELF}${plan}`);
  await choose(page, 'Key', 'B-2');
  await expect(pageRows(page)).toHaveCount(3);
  // 検索: 題と本文。
  await page.getByRole('searchbox').fill('りんご');
  await page.getByRole('button', { name: '探す' }).click();
  await expect(page).toHaveURL(/[?&]q=/);
  await expect(pageRows(page)).toHaveCount(1);
  await expect(pageRow(page, result)).toBeVisible();
  await page.locator('#toolbar').getByRole('link', { name: '絞り込みを外す' }).click();
  // 並び。
  await page.goto('/pages/?project=pg-rows');
  await page.locator('#toolbar').getByRole('link', { name: '並び: 新しい順' }).click();
  await expect(page).toHaveURL(/sort=created_at/);
  await expect(pageRows(page).locator('.name')).toHaveText(['plan-1', 'result-1', 'brief-1']);
  expect(problems).toEqual([]);
});

test('新着の知らせ: 置かれると押さずに頭に入り、tab の題に数が付き、未読の印が付く。開くと未読が消える', async ({ page, request }) => {
  const problems = collectProblems(page);
  const first = await placePage(request, 'pg-live', 'K-1', 'plan', html('一枚目'));
  await openLive(page, '/pages/?project=pg-live');
  await expect(pageRows(page)).toHaveCount(1);
  // 開いた時より前に置いたページに、未読の印は無い。
  await expect(pageRow(page, first)).not.toHaveClass(/unread/);
  await page.evaluate(() => ((window as any).__kept = true));

  // ほかの project のページは、一覧の列に入らず、新着にも数えない。
  await placePage(request, 'other-pg-live', 'K-1', 'plan', html('ほか'));
  const second = await placePage(request, 'pg-live', 'K-1', 'plan', html('二枚目'));
  await expect(pageRows(page)).toHaveCount(2);
  await expect(pageRows(page).first().locator('.title')).toHaveText('二枚目');
  await expect(page).toHaveTitle('(1) ページの置き場（artifact-shelf） ・ callboard');
  await expect(pageRow(page, second)).toHaveClass(/unread/);
  // 絞り込みの列の数も新しくなる。
  await expect(choice(page, 'project', 'pg-live').locator('.n')).toHaveText('2');
  expect(await page.evaluate(() => (window as any).__kept)).toBe(true);

  // 開くと（本文の枠に出すと）、読んだ物になる。
  await pageRow(page, second).locator(':scope > a').click();
  await expect(viewer(page).locator('iframe')).toHaveAttribute('src', `${SHELF}${second}`);
  await expect(pageRow(page, second)).not.toHaveClass(/unread/);
  expect(problems).toEqual([]);
});

// 候補が 10 件を超える組は、頭の 5 件だけを出して残りを畳む（t-rb62）。Key の候補は置き場の全部から出るので、ここで置く 12 の Key で必ず 10 件を超える。
test('絞り込みの列: 候補の多い組は畳まれ、開いた畳みは、ページが置かれて差し替わった後も開いたまま', async ({ page, request }) => {
  const problems = collectProblems(page);
  for (let n = 1; n <= 12; n++) await placePage(request, 'pg-fold', `FOLD-${n}`, 'plan', html(`畳み ${n}`));
  await openLive(page, '/pages/?project=pg-fold');
  await expect(pageRows(page)).toHaveCount(12);
  const rest = page.locator('#filters details.rest[data-group="filters.key"]');
  const shown = page.locator('#filters h2:text-is("Key") + ul > li');
  await expect(shown).toHaveCount(5);
  await expect(rest.locator('summary')).toHaveText(/^ほか \d+ 件を表示$/);
  expect(await rest.evaluate((d) => (d as HTMLDetailsElement).open)).toBe(false);
  await expect(rest.locator('li').first()).toBeHidden();

  await rest.locator('summary').click();
  await expect(rest.locator('li').first()).toBeVisible();
  // 新しいページが置かれると、列が差し替わる（project の数が増える）。開いた畳みは開いたまま。
  await placePage(request, 'pg-fold', 'FOLD-13', 'plan', html('畳み 13'));
  await expect(pageRows(page)).toHaveCount(13);
  await expect(choice(page, 'project', 'pg-fold').locator('.n')).toHaveText('13');
  expect(await rest.evaluate((d) => (d as HTMLDetailsElement).open)).toBe(true);
  await expect(shown).toHaveCount(5);

  // 畳む側の候補を選ぶと、出す側の終わり（6 行目）に印を付けて出る。
  await rest.locator('li a').last().click();
  await expect(shown).toHaveCount(6);
  await expect(shown.last().locator('a')).toHaveClass(/on/);

  // 試験の道具の choose は、畳まれた候補も選べる（開き直すと畳みは閉じている。新しい順なので、FOLD-7 は頭の 5 件に入らない）。
  await page.goto('/pages/?project=pg-fold');
  await expect(choice(page, 'Key', 'FOLD-7')).toBeHidden();
  await choose(page, 'Key', 'FOLD-7');
  await expect(pageRows(page)).toHaveCount(1);
  await expect(shown.last().locator('a')).toHaveClass(/on/);
  expect(problems).toEqual([]);
});

// メッセージの一覧（messages.spec.ts）と同じ形。ページの一覧の操作の帯は、探す form・並び・待ちの釦が在って高い（AI-67）。
test('新着の知らせ: 下へ送って見ている時は、頭に入った数を印に出し、押すと頭へ戻る（広い幅と狭い幅）', async ({ page, request }) => {
  const problems = collectProblems(page);
  for (const [width, project] of [
    [1280, 'pg-down-wide'],
    [800, 'pg-down-narrow'],
    [375, 'pg-down-phone'],
  ] as const) {
    await page.setViewportSize({ width, height: 600 });
    const placed: string[] = [];
    for (let i = 0; i < 40; i += 1) placed.push(await placePage(request, project, 'K-1', 'plan', html(`計画 ${i}`)));
    await openLive(page, `/pages/?project=${project}`);
    await expect(pageRows(page)).toHaveCount(40);
    await scrollListDown(page, 600);
    // 見えている所の頭（操作の帯の下の端）から、見ていた行の頭までの距離。
    const seen = pageRow(page, placed[20]);
    const gap = async () => (await seen.boundingBox())!.y - (await bandBottom(page));
    const before = await gap();
    await placePage(request, project, 'K-1', 'plan', html('新しい 1'));
    const newest = await placePage(request, project, 'K-1', 'plan', html('新しい 2'));
    await expect(fresh(page)).toHaveText('● 新着 2 件（上へ）');
    await expect(pageRows(page)).toHaveCount(42);
    // 見ていた行は、見えている所の頭から同じ所にある。印は、下へ送ったままで見えている（帯が画面の頭に留まる）。
    expect(Math.abs((await gap()) - before)).toBeLessThanOrEqual(2);
    await expect(fresh(page)).toBeInViewport();
    await fresh(page).click();
    await expect(fresh(page)).toBeHidden();
    // 頭へ戻した一覧の頭の行は、操作の帯の下に出る（帯に隠れない）。
    await expect(pageRow(page, newest)).toBeInViewport();
    expect((await pageRow(page, newest).boundingBox())!.y).toBeGreaterThanOrEqual((await bandBottom(page)) - 1);
  }
  expect(problems).toEqual([]);
});

// 一覧を開き直す時、前の一覧も、画面が替わるまでは知らせにつながっていて、置かれるたびに同じ path を読み直す。openLive は、
// その読み直しでなく、開いた一覧の読み直しを待つ（AI-71。取り違えると、断ち切られた前の読み直しの終わりを待ち続けて落ちた）。
// 前の一覧の読み直しの答えが、開く画面へ移る前に来る形を、時刻に頼らずに作る: 開く画面の要求（document）は、前の一覧の
// 読み直しが済むまで止める。前の一覧の読み直しは、openLive を呼んだ後に出る回（a）と、呼ぶ前に出て答えが呼んだ後に来る回
// （b。答えを 300ms 止める）の 2 つ。
for (const early of [false, true]) {
  test(`一覧を開き直す時は、前の一覧の読み直しでなく、開いた一覧の読み直しを待つ（試験の道具 openLive。前の読み直しが ${early ? 'openLive の前' : 'openLive の後'}）`, async ({ page, request }) => {
    const before = `pg-reopen-a-${early}`;
    const after = `pg-reopen-b-${early}`;
    await placePage(request, before, 'K-1', 'plan', html('前'));
    await placePage(request, after, 'K-1', 'plan', html('次'));
    await openLive(page, `/pages/?project=${before}`);
    const project = (r: { url(): string; resourceType(): string }) => {
      const u = new URL(r.url());
      return u.pathname === '/pages/' && r.resourceType() === 'fetch' ? u.searchParams.get('project') : null;
    };
    // 前の一覧の読み直しが済んだ（か断ち切られた）こと。開いた一覧の読み直しは「済んだ」ことを見る。
    let rereadDone!: () => void;
    const reread = new Promise<void>((resolve) => (rereadDone = resolve));
    const finished: string[] = [];
    page.on('requestfinished', (r) => {
      if (project(r) === before) rereadDone();
      if (project(r)) finished.push(project(r)!);
    });
    page.on('requestfailed', (r) => void (project(r) === before && rereadDone()));
    const listOf = (u: URL, name: string) => u.pathname === '/pages/' && u.searchParams.get('project') === name;
    await page.route(
      (u) => listOf(u, after),
      async (route) => {
        if (route.request().isNavigationRequest()) await reread;
        await route.continue();
      },
    );
    await page.route(
      (u) => listOf(u, before),
      async (route) => {
        await new Promise((r) => setTimeout(r, 300));
        await route.continue();
      },
    );
    let opening: Promise<void>;
    if (early) {
      const asked = page.waitForRequest((r) => project(r) === before);
      await placePage(request, before, 'K-1', 'plan', html('前 2'));
      await asked;
      opening = openLive(page, `/pages/?project=${after}`);
    } else {
      opening = openLive(page, `/pages/?project=${after}`);
      await placePage(request, before, 'K-1', 'plan', html('前 2'));
    }
    await opening;
    expect(finished).toContain(before);
    expect(finished).toContain(after);
  });
}

test('返事の状態とレビューの印: 書かれると、押さずに行の印と待ちの数が替わる', async ({ page, request }) => {
  const confirm = await placePage(request, 'pg-marks', 'K-1', 'confirm', html('確認'));
  const plan = await placePage(request, 'pg-marks', 'K-1', 'plan', html('計画'));
  const review = await placePage(request, 'pg-marks', 'K-1', 'review', html('レビュー'), 'staff-engineer');
  await openLive(page, '/pages/?project=pg-marks');
  await expect(pageRows(page)).toHaveCount(3);
  await expect(waitingCount(page)).toBeHidden();

  await reply(request, confirm, 'waiting');
  await expect(pageRow(page, confirm).locator('.reply')).toHaveText('返事待ち');
  await expect(waitingCount(page)).toHaveText('返事待ち 1 件');
  await expect(page).toHaveTitle('返事待ち 1 件 ・ ページの置き場（artifact-shelf） ・ callboard');
  await expect(choice(page, '返事', '返事待ち').locator('.n')).toHaveText('1');

  // 待ちの数の釦を押すと、返事待ちだけに絞る。
  await waitingCount(page).click();
  await expect(page).toHaveURL(/\/pages\/\?reply=waiting$/);
  await expect(pageRow(page, confirm)).toBeVisible();
  // 戻った画面も知らせにつないで読み直すが、openLive は開き直した画面の読み直しだけを待つ（AI-71）。
  await page.goBack();
  await openLive(page, '/pages/?project=pg-marks');

  await reply(request, confirm, 'answered');
  await expect(pageRow(page, confirm).locator('.reply')).toHaveText('答えた');
  await expect(waitingCount(page)).toBeHidden();
  await expect(page).toHaveTitle('ページの置き場（artifact-shelf） ・ callboard');

  // レビューの印: 判定と見た物。見られたページの行に、レビューの link と判定が出る。
  await reviewMarks(request, review, { verdict: 'concerns', targets: [plan, 'https://github.com/o/r/pull/7'] });
  await expect(pageRow(page, review).locator('.top .verdict')).toHaveText('気になる所あり');
  await expect(pageRow(page, review).locator('.links.targets')).toHaveText('見た物: plan-1 r#7');
  await expect(pageRow(page, plan).locator('.links.reviews')).toContainText('レビュー: review-1');
  await expect(pageRow(page, plan).locator('.links.reviews .verdict')).toHaveText('気になる所あり');
  // 見た物の link を押すと、本文の枠に、そのページが出る。
  await pageRow(page, review).locator('.links.targets a').first().click();
  await expect(viewer(page).locator('iframe')).toHaveAttribute('src', `${SHELF}${plan}`);
});

test('Key の画面: file の枠に file が出て、form から上げると、役割 product-manager で置かれて枠に入る', async ({ page, request }) => {
  const problems = collectProblems(page);
  await placePage(request, 'pg-files', 'K-1', 'plan', html('計画'));
  await placeFile(request, 'pg-files', 'K-1', 'before.png', 'image/png', PNG);
  // project だけでは、file の枠は出ない。
  await page.goto('/pages/?project=pg-files');
  await expect(uploadBox(page)).toHaveCount(0);

  await openLive(page, '/pages/?project=pg-files&key=K-1');
  await expect(fileRows(page)).toHaveCount(1);
  await expect(fileRows(page).first().locator('.name')).toHaveText('before-1.png');
  await expect(fileRows(page).first().locator('.ref')).toHaveText('files/before-1.png');
  // file の link と図の URL は、artifact-shelf の link の頭で組む。
  const shot = `${SHELF}/pg-files/K-1/files/before-1.png`;
  await expect(fileRows(page).first().locator('a.thumb')).toHaveAttribute('href', shot);
  await expect(fileRows(page).first().locator('a.name')).toHaveAttribute('href', shot);
  await expect(fileRows(page).first().locator('img')).toHaveAttribute('src', shot);
  // 図は、pagetray から直に読めている（CSP の img-src）。
  await expect.poll(() => fileRows(page).first().locator('img').evaluate((img: HTMLImageElement) => img.naturalWidth)).toBe(1);

  // 受けない拡張子は、送る前に断る。
  const box = uploadBox(page);
  await box.locator('input[type=file]').setInputFiles({ name: 'evil.exe', mimeType: 'application/octet-stream', buffer: Buffer.from('x') });
  await expect(box.locator('form > .say')).toContainText('.exe は上げられない');
  await expect(box.getByRole('button', { name: '送る' })).toBeDisabled();

  // 図を選ぶと見本が出て、秘密を見た印を付けるまで送れない。
  await box.locator('input[type=file]').setInputFiles({ name: 'My Shot 1.PNG', mimeType: 'image/png', buffer: PNG });
  await expect(box.locator('.preview')).toContainText('→ my-shot-1.png');
  await expect(box.locator('.preview img')).toBeVisible();
  await expect(box.getByRole('button', { name: '送る' })).toBeDisabled();
  await box.getByRole('checkbox').check();
  await box.getByRole('button', { name: '送る' }).click();
  await expect(box.locator('form > .say')).toContainText('上げた。ページからは files/my-shot-1-1.png で参照する');
  await expect(fileRows(page)).toHaveCount(2);
  await expect(fileRows(page).first().locator('.name')).toHaveText('my-shot-1-1.png');
  await expect(fileRows(page).first().locator('.who')).toContainText('product-manager');
  // 置き場の記録: 役割は product-manager、workspace は空、送り手は無い。
  const files = await (await request.get(`${SHELF}/api/files?project=pg-files&key=K-1`)).json();
  const placed = files.files.find((f: { name: string }) => f.name === 'my-shot-1');
  expect(placed).toMatchObject({ role: 'product-manager', workspace: '', ext: 'png', n: '1' });
  expect(placed.sender).toBeUndefined();

  // 中身が拡張子と合わない file は、pagetray が断り、その訳を出す。
  await box.locator('input[type=file]').setInputFiles({ name: 'fake.png', mimeType: 'image/png', buffer: Buffer.from('not a png') });
  await box.getByRole('checkbox').check();
  await box.getByRole('button', { name: '送る' }).click();
  await expect(box.locator('form > .say')).toContainText('上げられなかった（415）');
  // pagetray（2.1.0 から）は、言語を付けない頼みに英語で返す。callboard が画面の言語（日本語）を伝えるので、訳は日本語で届く（AI-48）。
  await expect(box.locator('form > .say')).toContainText('中身が .png の形でない');
  await expect(fileRows(page)).toHaveCount(2);

  // ほかの所（API）から、この Key に file が置かれると、押さずに枠に入る。
  await placeFile(request, 'pg-files', 'K-1', 'notes.txt', 'text/plain', 'hello');
  await expect(fileRows(page)).toHaveCount(3);
  // 415 は、browser が console に出す（network の誤り）。もう 1 組は、中身が図でない file（上の fake.png）を図の見本
  // （blob: の URL の <img>）に出した時に、Chrome が出す connect-src の違反（見本が出ないだけ。pagetray の画面の script と同じ
  // 作りで、試験で 1 手ずつ確かめた）。この 2 つのほかの誤りと CSP の違反は無い。
  const mine = problems.filter((p) => !p.includes('415') && !p.includes("Connecting to 'blob:") && p !== 'console: csp: connect-src blob');
  expect(mine).toEqual([]);
});

test('大きな file（15 MiB）も、上げられる（中継の時間内に置ける）', async ({ page, request }) => {
  await placePage(request, 'pg-big', 'K-1', 'plan', html('計画'));
  await openLive(page, '/pages/?project=pg-big&key=K-1');
  const box = uploadBox(page);
  await box.locator('input[type=file]').setInputFiles({ name: 'big.txt', mimeType: 'text/plain', buffer: Buffer.alloc(15 * 1024 * 1024, 'a') });
  await box.getByRole('checkbox').check();
  const started = Date.now();
  await box.getByRole('button', { name: '送る' }).click();
  await expect(box.locator('form > .say')).toContainText('上げた。', { timeout: 15_000 });
  console.log(`15 MiB の上げ: ${Date.now() - started} ms`);
  await expect(fileRows(page).first().locator('.who')).toContainText('15.0 MiB');
});

// --- 続きの頁 ---
// pagetray の画面（古い画面）と中身を比べていた試験は、pagetray が 2.0.0 で画面を外したので外した（比べる相手が無い。
// 外す前の比べの結果は、AI-32 の成果のページと、callboard の PR #8 にある）。比べていた事のうち、続きの頁を辿る事と、
// 1 頁 200 行の時に行の path を 200 並べて聞く ListReviews（14 KB ほどの URL）が通る事は残す。

test('続きの link を辿ると、201 枚が 200 枚と 1 枚の 2 頁に出る（新しい順と古い順。project の名は本物の長さ）', async ({ page, request }) => {
  const project = '-Users-someone-projects-more-many';
  for (let i = 0; i < 201; i += 1) {
    await placePage(request, project, `K-${i % 7}`, 'note', html(`記録 ${i}`), 'tpm', `workspace:${i % 3}`);
  }
  for (const sort of ['', '&sort=created_at']) {
    await page.goto(`/pages/?project=${project}${sort}`);
    await expect(pageRows(page)).toHaveCount(200);
    const seen = new Set(await pageRows(page).evaluateAll((rows) => rows.map((r) => r.getAttribute('data-path'))));
    await page.getByRole('link', { name: '続きを出す' }).click();
    await expect(page).toHaveURL(new RegExp(`/pages/\\?project=${project}(&sort=created_at)?&at=[0-9a-f]+$`));
    await expect(pageRows(page)).toHaveCount(1);
    const last = await pageRows(page).first().getAttribute('data-path');
    expect(seen.has(last), `${last} が 2 度出た`).toBe(false);
    await expect(page.getByRole('link', { name: '続きを出す' })).toHaveCount(0);
  }
});

test('同じ名の引数を 2 度書いた物と、値の形が違う引数は、400 の画面で訳を書く', async ({ request }) => {
  const twice = await request.get('/pages/?kind=a&kind=b');
  expect(twice.status()).toBe(400);
  expect(await twice.text()).toContain('引数を読めません（kind を 2 度書いています）');
  for (const query of ['?project=a%2Fb', '?kind=Plan', '?at=zz', '?session=not-a-uuid']) {
    const now = await request.get(`/pages/${query}`);
    expect(now.status(), query).toBe(400);
    expect(await now.text(), query).toContain('artifact-shelf が引数を断りました');
  }
});

test('上げる道は、ほかの site と、本文の枠の中のページからは使えない', async ({ request }) => {
  await placePage(request, 'pg-guard', 'K-1', 'plan', html('計画'));
  const path = '/api/artifact-shelf/projects/pg-guard/keys/K-1/files?name=a.png';
  for (const headers of [
    { origin: 'https://evil.example', 'sec-fetch-site': 'cross-site' },
    { origin: SHELF, 'sec-fetch-site': 'same-site' },
    { origin: 'null' },
    {},
  ]) {
    const response = await request.post(path, { data: PNG, headers: { 'content-type': 'image/png', ...headers } });
    expect(response.status(), JSON.stringify(headers)).toBe(403);
  }
  const files = await (await request.get(`${SHELF}/api/files?project=pg-guard`)).json();
  expect(files.files).toEqual([]);
});
