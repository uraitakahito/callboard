// 相関図（/graph/network）を、本物の browser で見る（castlist の e2e/tests/network.spec.ts を移し、AI-47 で「期間の筋」の時のトンネルにした物）。
// 見本の記録は seed.setup.ts が castlist に置く。材料は、callboard が castlist から組む道（/api/network/lanes）から引く。
// 3D は WebGL で描く（Chromium は playwright.config.ts の旗で、WebGL をソフトで描く）。
// どの試験も、console の誤り・page の誤り・CSP の違反が 1 つも無いことを、終わりに見る。
//
// 見本（直近 24 時間に、みな稼働した）: 課題の筋は 2 本（t-23zs: se.1・se.2、t-99: other.1）、真ん中の軸は 2 つ（人の pm.1、
// TPM メンバーの tpm.1。名の決まりで役割 tpm）。線は 4 本（起動した 3・引き継いだ 1）。
// 額（castlist の使用量の行。seed.setup.ts）は、se.1 に $1.75（同じ 1 時間）・other.1 に $0.01。se.2 と軸のセッションには無い。
import { expect, test, type Page } from '@playwright/test';
import { putMessage, type Message } from './helpers';

type Span = { start: number; end: number; open: boolean; inferred: boolean };
type Session = {
  id: string;
  name: string;
  kind: string;
  lane: string | null;
  axis: boolean;
  present: boolean;
  spans: Span[];
  /** 期間の額（マイクロドル）と、1 時間ごとの額。 */
  cost: number;
  spend: { start: number; end: number; cost: number }[];
  effort: string | null;
};
type Lanes = {
  lanes: { key: string; live: boolean; sessions: string[]; cost: number }[];
  sessions: Session[];
  cost: { window: { from: number; to: number } | null; total: number; note: { code: string } | null };
  edges: { id: string; type: string; from: string; to: string }[];
  unplaced: number;
};

/** 材料の道の答え（callboard に聞く。browser の外から）。 */
async function lanes(page: Page, query = ''): Promise<Lanes> {
  const response = await page.request.get(`/api/network/lanes${query}`);
  expect(response.ok(), await response.text()).toBeTruthy();
  return response.json();
}

function byName(answer: Lanes, name: string): Session {
  const session = answer.sessions.find((a) => a.name === name);
  expect(session, `${name} が無い`).toBeTruthy();
  return session!;
}

/**
 * 見張りを付ける。page を開く前に呼ぶ。返す関数は、それまでに出た誤りと CSP の違反を返す。
 * CSP の違反は、page の中の `securitypolicyviolation` を拾う（Playwright が CSP の外から差し込む script で聞く）。
 * three の「Multiple instances」の警告（three が 2 つ入った印）も、誤りに数える。
 */
async function watch(page: Page): Promise<() => Promise<string[]>> {
  const problems: string[] = [];
  page.on('console', (m) => {
    if (m.type() === 'error') problems.push(`console: ${m.text()}`);
    if (m.text().includes('Multiple instances of Three.js')) problems.push(`console: ${m.text()}`);
  });
  page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`));
  await page.addInitScript(() => {
    const seen: string[] = [];
    (window as unknown as { __csp: string[] }).__csp = seen;
    document.addEventListener('securitypolicyviolation', (e) => {
      seen.push(`csp: ${e.violatedDirective} ${e.blockedURI} ${e.sourceFile}:${e.lineNumber}`);
    });
  });
  return async () => {
    const csp = page.isClosed() ? [] : await page.evaluate(() => (window as unknown as { __csp: string[] }).__csp ?? []);
    return [...problems, ...csp];
  };
}

/** 相関図を開き、描き終わるまで待つ。 */
async function open(page: Page, path = '/graph/network', state = 'ready'): Promise<void> {
  await page.goto(path);
  await expect(page.locator('#network')).toHaveAttribute('data-state', state);
}

type Counts = { lanes: number; sessions: number; edges: number; visibleSessions: number; visibleEdges: number };

/** 描いた筋・セッション・線の数（network.js が window.callboardNetwork に置く）。 */
function counts(page: Page): Promise<Counts> {
  return page.evaluate(() => (window as unknown as { callboardNetwork: { counts: () => Counts } }).callboardNetwork.counts());
}

/**
 * 点（セッションの id か `lane:<Key>`）を押す。library は、ポインタを動かした後の描く回で重なった点を決め、押した時はその点を使うので、
 * 重なりが決まる（容れ物に pointing が付く）のを待ってから押す。
 */
async function press(page: Page, id: string): Promise<void> {
  await page.locator('#network').scrollIntoViewIfNeeded();
  const at = await point(page, id);
  await page.mouse.move(at.x - 2, at.y - 2);
  await page.mouse.move(at.x, at.y);
  await expect(page.locator('#network')).toHaveClass(/pointing/);
  await page.mouse.click(at.x, at.y);
  // 図の library は、押しを pointerup の次の描きの回（requestAnimationFrame）で渡す。その回を待ってから返す（待たないと、遅い
  // runner では、押しが後の戻る・進むより後に効き、選び直してしまう）。後に積んだ回は、先に積んだ回の後に動く。
  // 課題の筋の点は、押しで頁を替える。待つ間に頁が替われば、押しは渡されているので、文脈が消えた誤りは待ち終えたと読む。
  await page
    .evaluate(() => new Promise((done) => requestAnimationFrame(() => done(null))))
    .catch((e: unknown) => {
      if (!String(e).includes('Execution context was destroyed')) throw e;
    });
}

/** 点（セッションの id か `lane:<Key>`）の、page の中の位置。 */
async function point(page: Page, id: string): Promise<{ x: number; y: number }> {
  return page.evaluate((nodeId) => {
    const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
    const p = net.screen(nodeId);
    const box = document.getElementById('network')!.getBoundingClientRect();
    return { x: box.left + p.x, y: box.top + p.y };
  }, id);
}

let check: () => Promise<string[]>;

test.beforeEach(async ({ page }) => {
  check = await watch(page);
});

test.afterEach(async () => {
  expect(await check()).toEqual([]);
});

test('筋は課題の数、セッションはセッションの数、線は線の数だけ描き、人と TPM メンバーは真ん中の軸', async ({ page }) => {
  const answer = await lanes(page);
  expect(answer.lanes.map((l) => l.key).sort()).toEqual(['t-23zs', 't-99']);
  expect(answer.sessions.filter((a) => a.axis).map((a) => a.name).sort()).toEqual(['pm.1', 'tpm.1']);
  expect(answer.sessions).toHaveLength(5);
  expect(answer.edges.map((e) => e.type).sort()).toEqual(['continued', 'launched', 'launched', 'launched']);
  await open(page);
  expect(await counts(page)).toEqual({ lanes: 2, sessions: 5, edges: 4, visibleSessions: 5, visibleEdges: 4 });
  // 軸のセッションは真ん中（x = 0）、筋のセッションは筋の上（真ん中から離れた所）。奥行きは時刻で、期間の中（手前が 0、奥が負）。
  const placed = await page.evaluate(() => {
    const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
    return net.sessions.map((a: any) => ({ name: a.name, r: Math.hypot(a.fx, a.fy), z: a.fz }));
  });
  for (const p of placed) {
    // 軸のセッションは真ん中の近く（人は少し上）。
    if (['pm.1', 'tpm.1'].includes(p.name)) expect(p.r).toBeLessThan(70);
    else expect(p.r).toBeGreaterThan(300);
    expect(p.z).toBeLessThanOrEqual(0);
    expect(p.z).toBeGreaterThanOrEqual(-1400);
  }
  await expect(page.locator('#network-status')).toContainText('2 の課題・5 のセッション・4 の線');
  // カメラの釦（横から・正面から・動いている課題へ）は無い（5.5.0 まで。t-tqgp）。
  await expect(page.locator('#network-views')).toHaveCount(0);
});

test('筋のセッションごとに、稼働した間を帯に描く。停止と再入で 2 本に切れ、推しの幕引きで終わった帯は印を持つ。軸のセッションは帯を持たない', async ({ page }) => {
  const answer = await lanes(page);
  for (const a of answer.sessions) {
    if (a.axis) expect(a.spans, a.name).toEqual([]);
    else expect(a.spans.length, a.name).toBeGreaterThan(0);
  }
  // other.1: 登場 → 退場 → 再入 → 推しの幕引き（seed.setup.ts）。
  const other = byName(answer, 'other.1');
  expect(other.spans).toHaveLength(2);
  expect(other.spans.map((s) => [s.open, s.inferred])).toEqual([[false, false], [false, true]]);
  expect(other.spans[0].end).toBeLessThanOrEqual(other.spans[1].start);
  // se.2 は稼働中で、帯は今まで開いている。
  expect(byName(answer, 'se.2').spans.map((s) => s.open)).toEqual([true]);
  await open(page);
  // 開いた帯の終わりは「今」なので、画面が聞き直した答えとは少しずれる。開いた帯は終わりを比べない。
  const shape = (b: Span & { id: string }) => ({ id: b.id, start: b.start, end: b.open ? 'now' : b.end, open: b.open, inferred: b.inferred });
  const drawn = await page.evaluate(() => (window as unknown as { callboardNetwork: any }).callboardNetwork.bands());
  expect(drawn.every((b: { visible: boolean }) => b.visible)).toBe(true);
  expect(drawn.map(shape)).toEqual(answer.sessions.flatMap((a) => a.spans.map((s) => shape({ id: a.id, ...s }))));
});

test('帯に重ねると、名と、帯の初めと終わりの日本時間を出す。稼働中の帯は「稼働中」、推しで終わった帯は「停止（推し）」', async ({ page }) => {
  const se2 = byName(await lanes(page), 'se.2');
  // 見本の出来事は数秒の間に並ぶので、se.2 の登場の少し前から今の少し先までに期間を狭め、se.2 の帯（今まで開いている）を長くする。
  const from = new Date(se2.spans[0].start - 1000).toISOString();
  const to = new Date(Date.now() + 60_000).toISOString();
  const query = `from=${encodeURIComponent(from)}&to=${encodeURIComponent(to)}`;
  const answer = await lanes(page, `?${query}`);
  const other = byName(answer, 'other.1');
  await open(page, `/graph/network?${query}`);
  const local = (ms: number) =>
    new Intl.DateTimeFormat('sv-SE', { timeZone: 'Asia/Tokyo', dateStyle: 'short', timeStyle: 'medium' }).format(new Date(ms));
  await page.locator('#network').scrollIntoViewIfNeeded();
  const at = await page.evaluate((id) => {
    const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
    const p = net.bandScreen(id, 0);
    const box = document.getElementById('network')!.getBoundingClientRect();
    return { x: box.left + p.x, y: box.top + p.y };
  }, se2.id);
  await page.mouse.move(at.x - 2, at.y - 2);
  await page.mouse.move(at.x, at.y);
  const tip = page.locator('#network-tip');
  await expect(tip).toBeVisible();
  await expect(page.locator('#network')).toHaveClass(/pointing/);
  await expect(tip.locator('div')).toHaveText(['se.2', `${local(se2.spans[0].start)} から（稼働中）`]);
  // 推しの幕引きで終わった帯の字（other.1 の 2 本目。見本では短すぎて重ねにくいので、説明を組む所を直に見る）。
  const lines = await page.evaluate((id) => (window as unknown as { callboardNetwork: any }).callboardNetwork.describeBand(id, 1), other.id);
  expect(lines).toEqual(['other.1', `${local(other.spans[1].start)} から ${local(other.spans[1].end)} まで`, '停止（推し）']);
});

test('絵は空でない（WebGL で描けている）。横から・24 時間の写しを報告に付ける', async ({ page }, info) => {
  await open(page);
  // 描いた直後の画素を読む（preserveDrawingBuffer が無いので、同じ回の中で描き直してから写す）。地と違う色の画素を数える。
  const lit = await page.evaluate(() => {
    const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
    net.graph.postProcessingComposer().render();
    const source = net.graph.renderer().domElement as HTMLCanvasElement;
    const copy = document.createElement('canvas');
    copy.width = source.width;
    copy.height = source.height;
    const ctx = copy.getContext('2d')!;
    ctx.drawImage(source, 0, 0);
    const data = ctx.getImageData(0, 0, copy.width, copy.height).data;
    let n = 0;
    for (let i = 0; i < data.length; i += 4) if (data[i] + data[i + 1] + data[i + 2] > 120) n += 1;
    return n;
  });
  expect(lit).toBeGreaterThan(500);
  await info.attach('相関図（横から・直近 24 時間）', { body: await page.locator('#network').screenshot(), contentType: 'image/png' });
});

type Looks = {
  role: string;
  shape: string;
  geometry: string;
  roleColor: string;
  color: string;
  edges: boolean;
  scale: number;
  /** 形の下の端（倍率を掛けた後。点の中心からの高さ）。 */
  shapeBottom: number;
  /** 名の字の上の端（点の中心からの高さ。名の字が無ければ null）。 */
  labelTop: number | null;
};

/** 役割の鍵 9 つ（site.css の --r-<鍵>）。 */
const ROLE_KEYS = ['tpm', 'swe', 'staff', 'lead', 'devops', 'sustaining', 'auditor', 'human', 'none'];

/** セッションの点の描き方（network.js の node）。 */
function looks(page: Page, id: string): Promise<Looks> {
  return page.evaluate((nodeId) => (window as unknown as { callboardNetwork: any }).callboardNetwork.node(nodeId), id);
}

/** site.css の役割の色（--r-<鍵>）を #rrggbb の字で（CSSOM で読む。inline の style の属性は使わない）。 */
function cssColours(page: Page, keys: string[]): Promise<Record<string, string>> {
  return page.evaluate(
    (names) =>
      Object.fromEntries(names.map((k) => [k, getComputedStyle(document.documentElement).getPropertyValue(`--r-${k}`).trim().toLowerCase()])),
    keys,
  );
}

test('セッションの色と形は役割で決まり、色は site.css の --r-* を読む（明るい色と暗い色で同じ）', async ({ page }) => {
  const answer = await lanes(page);
  const tpm = byName(answer, 'tpm.1');
  const pm = byName(answer, 'pm.1');
  const se1 = byName(answer, 'se.1');
  await page.emulateMedia({ colorScheme: 'light' });
  await open(page);
  const css = await cssColours(page, ['tpm', 'human', 'none']);
  // 見本の役割: tpm.1 は名の決まりで tpm、pm.1 は人、se.1 は略 se が決まりに無いので役割なし。
  expect(await looks(page, tpm.id)).toMatchObject({ role: 'tpm', shape: 'cube', geometry: 'BoxGeometry', roleColor: css.tpm, edges: true });
  expect(await looks(page, pm.id)).toMatchObject({ role: 'human', shape: 'diamond', geometry: 'OctahedronGeometry', roleColor: css.human, edges: true });
  expect(await looks(page, se1.id)).toMatchObject({ role: 'none', shape: 'sphere', geometry: 'SphereGeometry', roleColor: css.none, edges: false });
  const light = await page.evaluate(() => (window as unknown as { callboardNetwork: any }).callboardNetwork.roleColors());
  expect(Object.keys(light).sort()).toEqual(['auditor', 'devops', 'human', 'lead', 'none', 'staff', 'sustaining', 'swe', 'tpm']);
  // 地はいつも暗いので、役割の色は暗い画面でも同じ。
  await page.emulateMedia({ colorScheme: 'dark' });
  await open(page);
  expect(await page.evaluate(() => (window as unknown as { callboardNetwork: any }).callboardNetwork.roleColors())).toEqual(light);
  // 描いた色は役割の色を暗くした物（明るさだけを落とし、色相は替えない）: 赤・緑・青の比が役割の色と同じ。
  const drawn = await looks(page, tpm.id);
  const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  const [r, g] = rgb(drawn.color);
  const [wr, wg] = rgb(drawn.roleColor);
  expect(r).toBeLessThan(wr);
  expect(Math.abs(r / g - wr / wg)).toBeLessThan(0.08);
});

test('役割ごとの形は分かれ、球のほかには角の線を引く', async ({ page }) => {
  await open(page);
  const sample = (role: string | null) =>
    page.evaluate((r) => (window as unknown as { callboardNetwork: any }).callboardNetwork.sample(r), role);
  const want: [string | null, string, string, string][] = [
    ['tpm', 'tpm', 'cube', 'BoxGeometry'],
    ['software-engineer', 'swe', 'sphere', 'SphereGeometry'],
    ['staff-engineer', 'staff', 'pyramid', 'ConeGeometry'],
    ['tech-lead', 'lead', 'disc', 'CylinderGeometry'],
    ['devops-engineer', 'devops', 'pillar', 'CylinderGeometry'],
    ['sustaining-engineer', 'sustaining', 'capsule', 'CapsuleGeometry'],
    ['auditor', 'auditor', 'down', 'ConeGeometry'],
    [null, 'none', 'sphere', 'SphereGeometry'],
    ['someone-new', 'none', 'sphere', 'SphereGeometry'],
  ];
  const css = await cssColours(page, ROLE_KEYS);
  const shapes = new Set<string>();
  for (const [role, key, shape, geometry] of want) {
    const got = await sample(role);
    // 色は site.css の --r-<鍵>（鍵を書き違えると灰に落ちるので、9 つとも比べる）。
    expect(got, String(role)).toMatchObject({ role: key, shape, geometry, edges: shape !== 'sphere', roleColor: css[key] });
    if (key !== 'none') shapes.add(shape);
  }
  // 7 つの役割は、みな違う形。
  expect(shapes.size).toBe(7);
  // 人の色も --r-human。
  expect(await page.evaluate(() => (window as unknown as { callboardNetwork: any }).callboardNetwork.roleColors())).toEqual(css);
});

test('起動した線は起こした側の役割の色、引き継いだ線は紫、帯は役割の色（動いている帯は緑）', async ({ page }) => {
  const answer = await lanes(page);
  await open(page);
  const net = await page.evaluate(() => {
    const n = (window as unknown as { callboardNetwork: any }).callboardNetwork;
    return { links: n.linkColors(), bands: n.bandColors(), colours: n.roleColors() };
  });
  const roleOf = new Map<string, string>();
  for (const s of answer.sessions) roleOf.set(s.id, (await looks(page, s.id)).role);
  expect(net.links).toHaveLength(4);
  for (const link of net.links) {
    if (link.type === 'continued') expect(link.color).toBe('#9085e9');
    else expect(link.color, `${link.source} → ${link.target}`).toBe(net.colours[roleOf.get(link.source)!]);
  }
  // pm.1（人）が起こした線は白、tpm.1 が起こした線は黄。
  const pm = byName(answer, 'pm.1');
  const tpm = byName(answer, 'tpm.1');
  expect(net.links.find((l: any) => l.source === pm.id).color).toBe(net.colours.human);
  expect(net.links.filter((l: any) => l.source === tpm.id).map((l: any) => l.color)).toEqual([net.colours.tpm, net.colours.tpm]);
  // 帯: 窓が今まで届く稼働中の帯は緑、ほかは役割の色。
  const spans = answer.sessions.flatMap((s) => s.spans.map((span) => ({ s, span })));
  expect(net.bands).toHaveLength(spans.length);
  net.bands.forEach((band: { id: string; color: string }, i: number) => {
    const { s, span } = spans.filter((x) => x.s.id === band.id)[net.bands.slice(0, i).filter((b: any) => b.id === band.id).length];
    expect(band.color).toBe(span.open && s.present ? '#6fd3a0' : net.colours[roleOf.get(s.id)!]);
  });
});

test('遠くの点は形を大きく描き（2.5 倍まで）、名の札は大きくせず形の下へずらす。寄ると元の大きさ', async ({ page }) => {
  const tpm = byName(await lanes(page), 'tpm.1');
  await open(page);
  const at = (z: number) =>
    page.evaluate((zz) => {
      const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
      net.graph.cameraPosition({ x: 0, y: 0, z: zz }, { x: 0, y: 0, z: -700 }, 0);
    }, z);
  const scale = () => looks(page, tpm.id).then((l) => l.scale);
  // 名の札（動いているセッションの SpriteText）は、形の塊の外に置き、大きさを替えない。
  const labelHeight = () =>
    page.evaluate((id) => {
      const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
      const obj = net.graph.graphData().nodes.find((n: any) => n.id === id).__threeObj;
      return obj.children.find((c: any) => c.isSprite).scale.y;
    }, tpm.id);
  // 名の字は、大きくした形の下の端より下に置く（形に隠れない）。
  const clear = async () => {
    const l = await looks(page, tpm.id);
    expect(l.labelTop).not.toBeNull();
    expect(l.labelTop!).toBeLessThan(l.shapeBottom);
  };
  const near = await labelHeight();
  await at(6000);
  await expect.poll(scale).toBe(2.5);
  expect(await labelHeight()).toBe(near);
  await clear();
  await at(1500);
  // 倍率は次に描く時（形の onBeforeRender）に替わるので、カメラを寄せた直後は 6000 の時の 2.5 が残っている。
  // 2.5 から下がるのを待ってから、1 倍より大きいことを見る（逆の順では、待ちが 2.5 ですぐ抜け、次の読みが描く前だと落ちる。t-gvvn）。
  await expect.poll(scale).toBeLessThan(2.5);
  expect(await scale()).toBeGreaterThan(1);
  await clear();
  // 点の近く（道のり 700 より内）では 1 倍。
  const node = await page.evaluate((id) => {
    const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
    const n = net.graph.graphData().nodes.find((x: any) => x.id === id);
    return { x: n.fx, y: n.fy, z: n.fz };
  }, tpm.id);
  await page.evaluate((n) => {
    const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
    net.graph.cameraPosition({ x: n.x + 200, y: n.y, z: n.z + 200 }, n, 0);
  }, node);
  await expect.poll(scale).toBe(1);
  await clear();
});

test('凡例は役割ごとの印（形の SVG）と名を並べ、model の名を出さない。目盛りの字は輪の上 75', async ({ page }) => {
  await open(page);
  const keys = page.locator('#legend svg.role-key');
  await expect(keys).toHaveCount(9);
  await expect(page.locator('#legend li:has(svg.role-key)')).toHaveText([
    '立方体: TPM',
    '球: Software Engineer',
    '三角錐: Staff Engineer',
    '六角の板: Tech Lead',
    '柱: DevOps Engineer',
    '横の錠剤: Sustaining Engineer',
    '逆さの四角錐: Auditor',
    '八面体: 人',
    '灰の球: 役割の分からないセッション',
  ]);
  // 印の色は site.css の役割の色（class で塗る）。
  const fills = await keys.evaluateAll((els) => els.map((el) => getComputedStyle(el).fill));
  expect(new Set(fills).size).toBe(9);
  await expect(page.locator('#legend .keys')).not.toContainText(/opus|sonnet|haiku/);
  const lifts = await page.evaluate(() => (window as unknown as { callboardNetwork: any }).callboardNetwork.tickLift());
  expect(lifts.length).toBeGreaterThan(0);
  for (const lift of lifts) expect(lift).toBe(75);
});

/** すぐ選ぶ期間の link が持ち回す session（link ごと。無ければ null）。 */
async function quickSessions(page: Page): Promise<(string | null)[]> {
  const hrefs = await page.locator('p.quick a').evaluateAll((as) => as.map((a) => (a as HTMLAnchorElement).href));
  expect(hrefs.length).toBeGreaterThan(0);
  return hrefs.map((href) => new URL(href).searchParams.get('session'));
}

test('セッションを押すと、図の横にそのセッションのパネルを出し、URL に session と期間を足す。戻るとパネルを閉じる', async ({ page }) => {
  // 筋の上の稼働中のセッション（軸のセッションと重ならない所）。
  const se2 = byName(await lanes(page), 'se.2');
  await open(page);
  await press(page, se2.id);
  const panel = page.locator('#session-panel');
  await expect(panel).toHaveAttribute('data-session', se2.id);
  await expect(panel.locator('#session-panel-name')).toContainText('se.2');
  // 中身は前のプロフィールと同じ部品（事実の表）。
  await expect(panel.locator('dl.facts').first()).toBeVisible();
  await expect(page.locator('#network-main')).toHaveClass(/with-panel/);
  // 頁は替わらず、URL が session と、描いた図の期間を持つ。
  const url = new URL(page.url());
  expect(url.pathname).toBe('/graph/network');
  expect(url.searchParams.get('session')).toBe(se2.id);
  expect(url.searchParams.get('from')).toBeTruthy();
  expect(url.searchParams.get('to')).toBeTruthy();
  expect(await page.evaluate(() => (window as unknown as { callboardNetwork: { selected: () => string | null } }).callboardNetwork.selected())).toBe(se2.id);
  // 図と下の表の絞りの form も、選んだセッションを持ち回す。
  await expect(page.locator('form.filters input[name="session"]')).toHaveCount(2);
  for (const field of await page.locator('form.filters input[name="session"]').all()) await expect(field).toHaveValue(se2.id);
  // すぐ選ぶ期間の link も持ち回す。
  expect(new Set(await quickSessions(page))).toEqual(new Set([se2.id]));
  // 選んでいる点をもう 1 度押しても、履歴を積まない（パネルが出て図の幅が替わったのを、図が受けてから押す）。
  await expect
    .poll(() =>
      page.evaluate(() => {
        const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
        return net.graph.width() === document.getElementById('network')!.clientWidth;
      }),
    )
    .toBe(true);
  const depth = await page.evaluate(() => history.length);
  await press(page, se2.id);
  expect(await page.evaluate(() => history.length)).toBe(depth);

  // 戻ると、パネルを閉じる。
  await page.goBack();
  await expect(page).toHaveURL('/graph/network');
  await expect(panel).toHaveCount(0);
  await expect(page.locator('#network-main')).not.toHaveClass(/with-panel/);
  await expect(page.locator('form.filters input[name="session"]')).toHaveCount(0);
  expect(new Set(await quickSessions(page))).toEqual(new Set([null]));
  await expect(page.locator('#sessions form a[href]')).not.toHaveAttribute('href', /session=/);
  // 進むと、また開く。
  await page.goForward();
  await expect(panel).toHaveAttribute('data-session', se2.id);
});

test('?session= で開くと、パネルを出したまま描く。閉じる link でパネルを閉じ、URL から session を外す', async ({ page }) => {
  const se2 = byName(await lanes(page), 'se.2');
  await open(page, `/graph/network?session=${se2.id}`);
  const panel = page.locator('#session-panel');
  await expect(panel.locator('#session-panel-name')).toContainText('se.2');
  await panel.getByRole('link', { name: '閉じる' }).click();
  await expect(panel).toHaveCount(0);
  const url = new URL(page.url());
  expect(url.pathname).toBe('/graph/network');
  expect(url.searchParams.get('session')).toBeNull();
  // 閉じた後のすぐ選ぶ期間の link は、前のセッションを持ち回さない（server が頁を組んだ時は持っていた）。
  expect(new Set(await quickSessions(page))).toEqual(new Set([null]));
});

test('パネルの中の、ほかのセッションへの link は、頁を読み直さずにパネルを替える', async ({ page }) => {
  const answer = await lanes(page);
  const se2 = byName(answer, 'se.2');
  await open(page, `/graph/network?session=${se2.id}`);
  const panel = page.locator('#session-panel');
  await expect(panel).toHaveAttribute('data-session', se2.id);
  // 読み直したら消える印を置いておく。
  await page.evaluate(() => ((window as unknown as { __same: boolean }).__same = true));
  const other = panel.locator('a[href*="session="]').first();
  const href = await other.getAttribute('href');
  const id = new URL(href!, page.url()).searchParams.get('session')!;
  expect(id).not.toBe(se2.id);
  await other.click();
  await expect(panel).toHaveAttribute('data-session', id);
  expect(new URL(page.url()).searchParams.get('session')).toBe(id);
  expect(await page.evaluate(() => (window as unknown as { __same?: boolean }).__same)).toBe(true);
  // 選び替えた後のすぐ選ぶ期間の link は、新しいセッションを持ち回す。
  expect(new Set(await quickSessions(page))).toEqual(new Set([id]));
});

test('下のセッションの表の名を押すと、頁を読み直さずに図の横にそのセッションのパネルを出し、図の所へ戻る', async ({ page }) => {
  const se2 = byName(await lanes(page), 'se.2');
  await open(page);
  await page.evaluate(() => ((window as unknown as { __same: boolean }).__same = true));
  const name = page.locator('#sessions table.sessions a.name', { hasText: 'se.2' });
  await name.scrollIntoViewIfNeeded();
  await name.click();
  await expect(page.locator('#session-panel')).toHaveAttribute('data-session', se2.id);
  expect(new URL(page.url()).searchParams.get('session')).toBe(se2.id);
  expect(await page.evaluate(() => (window as unknown as { __same?: boolean }).__same)).toBe(true);
  await expect(page.locator('#network')).toBeInViewport();
});

test('課題の名を押すと、図の横に課題のパネルを出し、パネルの link でセッションのパネルと課題のやりとりの画面へ行ける。戻ると前のパネル、閉じるとパネルが消える', async ({ page, request }) => {
  // t-99 のメッセージ（依頼書と、それに返した【done】の往復 1 つ）を、この試験の project に置く。
  const at = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();
  const message = (heading: string, from: string, to: string, sentAt: string, change: Partial<Message> = {}): Message => ({
    key: 't-99', heading, from, to, text: `【${heading}】`, sentAt, state: 'delivered', deliveredAt: sentAt, ...change,
  });
  await putMessage(request, 'net-fg7q', 'b1', message('brief', 'tpm', 't-99', at(120)));
  await putMessage(request, 'net-fg7q', 'd1', message('done', 't-99', 'tpm', at(60), { replyTo: 'b1' }));
  const answer = await lanes(page);
  const other = byName(answer, 'other.1');
  await open(page);
  await press(page, 'lane:t-99');
  // 頁は替えず、URL に task を足してパネルを出す。
  await expect(page).toHaveURL(/[?&]task=t-99(&|$)/);
  const panel = page.locator('#session-panel');
  await expect(panel).toHaveAttribute('data-task', 't-99');
  await expect(panel.locator('#session-panel-name')).toHaveText('t-99');
  await expect(panel.locator('#task-messages dd').first()).toHaveText('2');
  await expect(panel.locator('#task-lane dt')).toHaveText(['始め', '終わり']);
  await expect(panel.locator('#task-sessions li')).toHaveCount(1);

  // 筋のセッションの名: 頁を読み直さずに、そのセッションのパネルへ替わる。
  await panel.locator('#task-sessions').getByRole('link', { name: 'other.1' }).click();
  await expect(panel).toHaveAttribute('data-session', other.id);
  await expect(page).toHaveURL(new RegExp(`[?&]session=${other.id}(&|$)`));
  // セッションのパネルの「課題とメッセージ」から、課題のパネルへ戻れる。
  await expect(panel.locator('#related')).toContainText('課題 t-99（課題のパネルへ）');
  // 戻る: 前の課題のパネル。
  await page.goBack();
  await expect(panel).toHaveAttribute('data-task', 't-99');
  // 閉じる: パネルが消え、URL から task が外れる。
  await panel.getByRole('link', { name: '閉じる' }).click();
  await expect(page.locator('#session-panel')).toHaveCount(0);
  expect(new URL(page.url()).searchParams.has('task')).toBe(false);

  // 課題のやりとりの画面へは、パネルの link で行く。
  await open(page, '/graph/network?task=t-99');
  await page.locator('#session-panel').getByRole('link', { name: 'この課題のやりとりを見る' }).click();
  await expect(page).toHaveURL('/messages/tasks/t-99');
});

test('課題のパネルと、筋・軸のセッションのパネルを、明るい色と暗い色で撮って報告に付ける', async ({ page, request }, info) => {
  // t-99 に記録を置く（課題のパネルの数の節を埋める。同じ id で置き直すので、ほかの試験と重ねても数は同じ）。
  const at = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();
  const message = (heading: string, from: string, to: string, sentAt: string, change: Partial<Message> = {}): Message => ({
    key: 't-99', heading, from, to, text: `【${heading}】`, sentAt, state: 'delivered', deliveredAt: sentAt, ...change,
  });
  await putMessage(request, 'net-fg7q', 'b1', message('brief', 'tpm', 't-99', at(120)));
  await putMessage(request, 'net-fg7q', 'd1', message('done', 't-99', 'tpm', at(60), { replyTo: 'b1' }));
  const answer = await lanes(page);
  const shots: [string, string, string][] = [
    ['課題のパネル（t-99）', '/graph/network?task=t-99', 'data-task'],
    ['筋のセッションのパネル（se.1）', `/graph/network?session=${byName(answer, 'se.1').id}`, 'data-session'],
    ['軸のセッションのパネル（tpm.1）', `/graph/network?session=${byName(answer, 'tpm.1').id}`, 'data-session'],
  ];
  for (const scheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: scheme });
    for (const [name, path, attribute] of shots) {
      await open(page, path);
      const panel = page.locator('#session-panel');
      await expect(panel).toHaveAttribute(attribute, /.+/);
      // 字の色と地の色が、画面の色に合わせて替わっている（暗い画面で、明るい地に明るい字にならない）。
      const colours = await panel.evaluate((e) => ({ fg: getComputedStyle(e).color, bg: getComputedStyle(document.body).backgroundColor }));
      expect(colours.fg, `${name} ${scheme}`).not.toBe(colours.bg);
      await info.attach(`${name}・${scheme === 'light' ? '明るい色' : '暗い色'}`, { body: await panel.screenshot(), contentType: 'image/png' });
    }
  }
});

test('セッションのパネルの「課題とメッセージ」の課題の link は、頁を読み直さずに課題のパネルへ替える', async ({ page }) => {
  const se2 = byName(await lanes(page), 'se.2');
  await open(page, `/graph/network?session=${se2.id}`);
  // 頁を読み直したら消える印を置いておく。
  await page.evaluate(() => ((window as unknown as { marker: number }).marker = 1));
  const panel = page.locator('#session-panel');
  await panel.locator('#related').getByRole('link', { name: '課題 t-23zs（課題のパネルへ）' }).click();
  await expect(panel).toHaveAttribute('data-task', 't-23zs');
  await expect(page).toHaveURL(/[?&]task=t-23zs(&|$)/);
  expect(await page.evaluate(() => (window as unknown as { marker?: number }).marker)).toBe(1);
  // 記録の無い課題: 数の代わりにそう書き、課題のやりとりの画面への link は出さない。
  await expect(panel.locator('#task-messages')).toContainText('メッセージの記録はありません');
  await expect(panel.getByRole('link', { name: 'この課題のやりとりを見る' })).toHaveCount(0);
});

test('セッションに重ねた時の説明は、人にだけ種類（人）を付け、人のほかには役割の名を出し、状態は稼働中・停止・停止（推し）と書く', async ({ page }) => {
  const answer = await lanes(page);
  await open(page);
  // library の重ねた時の知らせ（onNodeHover）を、描いた点で呼ぶ。説明の字を、行ごとに返す。
  const tip = (id: string) =>
    page.evaluate((nodeId) => {
      const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
      const node = net.graph.graphData().nodes.find((n: any) => n.id === nodeId);
      net.graph.onNodeHover()(node);
      const el = document.getElementById('network-tip')!;
      return { hidden: el.hidden, lines: [...el.children].map((c) => c.textContent) };
    }, id);
  const se1 = await tip(byName(answer, 'se.1').id);
  expect(se1.hidden).toBe(false);
  expect(se1.lines[0]).toBe('se.1');
  expect(se1.lines.join('\n')).not.toContain('AI');
  // 額の在るセッションは、終わりに期間の額の行を足す（状態の行はその前）。
  expect(se1.lines.at(-1)).toBe('額 $1.8（この期間）');
  expect(se1.lines.at(-2)).toBe('停止');
  // 2 行目は役割の名（役割の分からないセッションは「役割なし」）。人には役割の行を出さない。
  expect(se1.lines[1]).toBe('役割なし');
  const pm = await tip(byName(answer, 'pm.1').id);
  expect(pm.lines[0]).toBe('pm.1（人）');
  expect(pm.lines).not.toContain('人');
  expect(pm.lines).toHaveLength(3);
  const tpm = await tip(byName(answer, 'tpm.1').id);
  expect(tpm.lines[1]).toBe('TPM');
  expect(tpm.lines.at(-1)).toBe('稼働中');
  const other = await tip(byName(answer, 'other.1').id);
  expect(other.lines.at(-1)).toBe('額 $0.01（この期間）');
  expect(other.lines.at(-2)).toBe('停止（推し）');
  // 英語の頁でも、役割の行を選んだ言語の字で出す。
  await page.context().addCookies([{ name: 'callboard-lang', value: 'en', url: test.info().project.use.baseURL! }]);
  await open(page);
  expect((await tip(byName(answer, 'tpm.1').id)).lines[1]).toBe('TPM');
  const se1En = await tip(byName(answer, 'se.1').id);
  expect(se1En.lines[1]).toBe('No role');
  expect(se1En.lines.at(-1)).toBe('Cost $1.8 (this period)');
});

test('管の太さ・軸の点の大きさ・effort の点の数の式は、額と effort で決まり、上限で止まる', async ({ page }) => {
  await open(page);
  const got = await page.evaluate(() => {
    const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
    const usd = (n: number) => n * 1_000_000;
    return {
      band: [0, 5, 20, 50].map((n) => net.bandRadius(usd(n))),
      axis: [0, 25, 100, 500].map((n) => net.axisGrow(usd(n))),
      dots: ['low', 'medium', 'high', 'xhigh', 'max', null, 'unknown'].map((e) => net.effortDots(e)),
    };
  });
  // 管: $0 は 1.8、1 時間 $20 から上は 4.0（面積が額に沿うように、平方根で太らせる）。
  expect(got.band[0]).toBe(1.8);
  expect(got.band[1]).toBeCloseTo(2.9, 5);
  expect(got.band[2]).toBe(4);
  expect(got.band[3]).toBe(4);
  // 軸の点に足す分: $0 は 0、$100 から上は 5。
  expect(got.axis[0]).toBe(0);
  expect(got.axis[1]).toBeCloseTo(2.5, 5);
  expect(got.axis[2]).toBe(5);
  expect(got.axis[3]).toBe(5);
  expect(got.dots).toEqual([1, 2, 3, 4, 5, 0, 0]);
});

test('額を使った 1 時間の管は太く薄く描き、額の無い管は元の太さ。点の上に effort の点、課題の名の札と重ねた説明に額を出す', async ({ page }) => {
  const answer = await lanes(page);
  const se1 = byName(answer, 'se.1');
  const se2 = byName(answer, 'se.2');
  const other = byName(answer, 'other.1');
  expect(se1.cost).toBe(1_750_000);
  expect(se2.cost).toBe(0);
  expect(answer.lanes.find((l) => l.key === 't-23zs')!.cost).toBe(1_750_000);
  expect(answer.cost.note).toBeNull();
  expect(answer.cost.total).toBe(1_760_000);
  await open(page);
  type Part = { id: string; start: number; end: number; cost: number; radius: number; opacity: number; lines: string[] };
  const drawn: { parts: Part[]; want: number } = await page.evaluate(() => {
    const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
    return { parts: net.bandParts(), want: net.bandRadius(1_750_000) };
  });
  // se.1 の管は、$1.75 を使った 1 時間の所が太い（1.8 より太く、式の値）。その所に重ねると、その 1 時間の額を出す。
  const paid = drawn.parts.filter((p) => p.id === se1.id && p.cost > 0);
  expect(paid.length).toBeGreaterThan(0);
  for (const p of paid) {
    expect(p.cost).toBe(1_750_000);
    expect(p.radius).toBeCloseTo(drawn.want, 5);
    expect(p.radius).toBeGreaterThan(1.8);
    expect(p.lines.at(-1)).toBe('この 1 時間 $1.8');
  }
  // 額の無い se.2 の管は元の太さ・元の濃さ（稼働中の帯は 0.95、停止した帯は 0.75）で、額の行を出さない。
  const free = drawn.parts.filter((p) => p.id === se2.id);
  expect(free.length).toBeGreaterThan(0);
  for (const p of free) {
    expect(p.cost).toBe(0);
    expect(p.radius).toBe(1.8);
    expect(p.lines.join('\n')).not.toContain('$');
  }
  for (const p of free) expect([0.95, 0.75]).toContain(p.opacity);
  // 太い管は薄くする（光で点と札を覆わないように。いちばん太い管で 45% 落とす）。se.1 は停止した帯（元は 0.75）。
  for (const p of paid) expect(p.opacity).toBeCloseTo(0.75 * (1 - (0.45 * (p.radius - 1.8)) / (4 - 1.8)), 5);
  // effort の点: 材料の effort の段の数（low 1 〜 max 5）。人には付けない。
  const steps = ['low', 'medium', 'high', 'xhigh', 'max'];
  const dots = (id: string) => page.evaluate((nodeId) => (window as unknown as { callboardNetwork: any }).callboardNetwork.dots(nodeId), id);
  expect(other.effort).toBe('low');
  expect(await dots(other.id)).toBe(1);
  for (const a of answer.sessions) {
    expect(await dots(a.id), a.name).toBe(a.kind === 'human' ? 0 : steps.indexOf(a.effort ?? '') + 1);
  }
  expect(await dots(byName(answer, 'pm.1').id)).toBe(0);
  // 課題の名の札は名だけ。期間の額は、札の上の金貨（大きさと星の数）と、重ねた説明で出す（AI-83）。
  const tag = (key: string) => page.evaluate((k) => (window as unknown as { callboardNetwork: any }).callboardNetwork.tag(k), key);
  expect(await tag('t-23zs')).toBe('t-23zs');
  expect(await tag('t-99')).toBe('t-99');
  const coin = (key: string) => page.evaluate((k) => (window as unknown as { callboardNetwork: any }).callboardNetwork.coin(k), key);
  // いちばん額の大きい課題は径 20・星 8。ほかは、その課題との比の根（$0.01 ÷ $1.75）。
  expect(await coin('t-23zs')).toMatchObject({ size: 20, stars: 8 });
  const small = await coin('t-99');
  expect(small.size).toBeCloseTo(4 + 16 * Math.sqrt(0.01 / 1.75), 5);
  expect(small.stars).toBe(1);
  // 額の無い課題には金貨を出さない。
  const look = (cost: number) => page.evaluate((c) => (window as unknown as { callboardNetwork: any }).callboardNetwork.coinLook(c, 1_750_000), cost);
  expect(await look(0)).toBeNull();
  const describeLane = (key: string) => page.evaluate((k) => (window as unknown as { callboardNetwork: any }).callboardNetwork.describeLane(k), key);
  expect(await describeLane('t-23zs')).toEqual(['t-23zs', '額 $1.8（この期間）']);
  expect(await describeLane('t-99')).toEqual(['t-99', '額 $0.01（この期間）']);
  // セッションに重ねた説明: 額の在るセッションは終わりに期間の額、無いセッションには出さない。
  const describe = (id: string) => page.evaluate((nodeId) => (window as unknown as { callboardNetwork: any }).callboardNetwork.describe(nodeId), id);
  expect((await describe(se1.id)).at(-1)).toBe('額 $1.8（この期間）');
  expect((await describe(se2.id)).join('\n')).not.toContain('$');
});

test('課題の金貨は回って星がまたたき、動きを減らす設定では止まる', async ({ page }) => {
  const coin = () => page.evaluate(() => (window as unknown as { callboardNetwork: any }).callboardNetwork.coin('t-23zs'));
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await open(page);
  // 札は、図を描き終えた知らせの少し後に作られる。
  await expect.poll(coin).not.toBeNull();
  const first = await coin();
  await expect.poll(async () => (await coin()).width).not.toBe(first.width);
  await expect.poll(async () => (await coin()).glints).not.toEqual(first.glints);
  // 開いたまま設定を替えても止まる: 金貨は正面（幅＝径）、星はみな半分の大きさ。
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const still = { size: 20, stars: 8, width: 20, glints: Array(8).fill((3 + 20 * 0.35) / 2) };
  await expect.poll(coin).toEqual(still);
  await page.waitForTimeout(500);
  expect(await coin()).toEqual(still);
});

test('課題の名と金貨に重ねると期間の額が出る。横を向いた金貨でも消えず、まわりの光では出ない', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await open(page);
  const net = <T>(get: string) => page.evaluate((g) => (window as unknown as { callboardNetwork: any }).callboardNetwork[g]('t-23zs'), get) as Promise<T>;
  await expect.poll(() => net('coin')).not.toBeNull();
  // 金貨が大きく写り、ほかの点や帯と重ならないように、課題の名へ正面から寄る。
  await page.evaluate(() => {
    const { graph } = (window as unknown as { callboardNetwork: any }).callboardNetwork;
    const n = graph.graphData().nodes.find((x: any) => x.id === 'lane:t-23zs');
    const { x, y, z } = n.__threeObj.position;
    graph.cameraPosition({ x, y, z: z + 150 }, { x, y, z }, 0);
  });
  await page.locator('#network').scrollIntoViewIfNeeded();
  const box = (await page.locator('#network').boundingBox())!;
  // カメラの向きは、次に描く時に替わる。
  const where = () => net<{ x: number; y: number; radius: number }>('coinScreen');
  await expect.poll(async () => (await where()).radius).toBeGreaterThan(20);
  const at = await where();
  const tip = page.locator('#network-tip');
  /** 金貨の真ん中から、半径の何倍か右・上へ pointer を置く。 */
  const point = async (right: number, up: number) => {
    const [x, y] = [box.x + at.x + at.radius * right, box.y + at.y - at.radius * up];
    await page.mouse.move(x - 2, y - 2);
    await page.mouse.move(x, y);
  };
  // 縁寄りに置いたまま、金貨が横を向く間（半回りは約 2 秒）も、説明は消えない。
  await point(0.8, 0);
  await expect(tip).toBeVisible();
  await expect(tip.locator('> div')).toHaveText(['t-23zs', '額 $1.8（この期間）']);
  for (let i = 0; i < 25; i++) {
    expect(await tip.isVisible()).toBe(true);
    await page.waitForTimeout(100);
  }
  // 光だけの所（光の半径は、金貨の 2.4 倍）では出ない。真上には後ろの点と帯が写るので、横に置く。
  await point(1.8, 0);
  await expect(tip).toBeHidden();
  // 名。
  const name = await page.evaluate(() => (window as unknown as { callboardNetwork: any }).callboardNetwork.screen('lane:t-23zs'));
  await page.mouse.move(box.x + name.x, box.y + name.y);
  await expect(tip).toBeVisible();
});

test('図の上に額の期間と計を書き、凡例に管の太さと金貨と effort の点の行を出す（日本語と英語）。31 日を越える期間は、額を出さない訳を書く', async ({ page }) => {
  const answer = await lanes(page);
  await open(page);
  const local = (ms: number) =>
    new Intl.DateTimeFormat('sv-SE', { timeZone: 'Asia/Tokyo', dateStyle: 'short', timeStyle: 'medium' }).format(new Date(ms));
  const line = page.locator('#network-cost');
  await expect(line).toBeVisible();
  const { from, to } = answer.cost.window!;
  // 額の期間は、UTC の時の境に揃える。
  expect(from % 3_600_000).toBe(0);
  expect(to % 3_600_000).toBe(0);
  await expect(line).toHaveText(`額の期間: ${local(from)} から ${local(to)}（UTC の時の境に揃えています）。計 $1.8`);
  await expect(page.locator('#legend li:has(.key.band.spend)')).toHaveText('管の太さ: その 1 時間に使った額（1 時間 $20 で上限）');
  await expect(page.locator('#legend li:has(.coin-key) [data-i18n]')).toHaveText('課題の名の上の金貨: 課題の期間の額（大きいほど金貨が大きく、星が多い。名に重ねると額）');
  await expect(page.locator('#legend li:has(.effort-key)')).toHaveText('点の上の小さな点: effort（low 1 〜 max 5。記録なしは点なし）');
  // 31 日を越える期間: 額を読まず、訳を書く。管はどれも元の太さ。
  const long = `from=${encodeURIComponent(new Date(Date.now() - 40 * 86_400_000).toISOString())}&to=${encodeURIComponent(new Date(Date.now() + 60_000).toISOString())}`;
  const wide = await lanes(page, `?${long}`);
  expect(wide.cost.note?.code).toBe('network.costNote.tooLong');
  expect(wide.cost.window).toBeNull();
  await open(page, `/graph/network?${long}`);
  await expect(line).toHaveText('期間が 31 日を越えるので、額は出しません（管はどれも同じ太さで描いています）。');
  const radii: number[] = await page.evaluate(() =>
    (window as unknown as { callboardNetwork: any }).callboardNetwork.bandParts().map((p: { radius: number }) => p.radius),
  );
  expect(radii.length).toBeGreaterThan(0);
  expect(new Set(radii)).toEqual(new Set([1.8]));
  // 英語の頁。
  await page.context().addCookies([{ name: 'callboard-lang', value: 'en', url: test.info().project.use.baseURL! }]);
  await open(page, `/graph/network?${long}`);
  await expect(line).toHaveText('The period is longer than 31 days, so cost is not shown (all tubes are drawn at the same width).');
  await open(page);
  await expect(line).toContainText('Cost period: ');
  await expect(line).toContainText('(aligned to UTC hour boundaries). Total $1.8');
  await expect(page.locator('#legend li:has(.key.band.spend)')).toHaveText('Tube width: cost in that hour (capped at $20 per hour)');
  await expect(page.locator('#legend li:has(.coin-key) [data-i18n]')).toHaveText("Coin above an issue name: the issue's cost in this period (more cost, a bigger coin and more stars; hover over the name for the amount)");
  await expect(page.locator('#legend li:has(.effort-key)')).toHaveText('Small dots above a node: effort (low 1 to max 5; none when not recorded)');
});

test('額を使ったセッションの所へ寄った写しを、明るい色と暗い色で報告に付ける', async ({ page }, info) => {
  const answer = await lanes(page);
  const se1 = byName(answer, 'se.1');
  for (const scheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: scheme });
    await open(page);
    await page.evaluate((id) => {
      const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
      const n = net.graph.graphData().nodes.find((x: any) => x.id === id);
      net.graph.cameraPosition({ x: n.fx * 1.5, y: n.fy * 1.5 + 40, z: n.fz + 90 }, { x: n.fx, y: n.fy, z: n.fz }, 0);
    }, se1.id);
    await page.locator('#network').scrollIntoViewIfNeeded();
    // カメラを動かした後の絵が描かれるのを待つ。
    await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(null)))));
    await info.attach(`相関図（額を使ったセッションの所・${scheme === 'light' ? '明るい色' : '暗い色'}）`, { body: await page.locator('#network').screenshot(), contentType: 'image/png' });
  }
});

test('説明の字は字のまま置き、HTML として読まない', async ({ page }) => {
  await open(page);
  const got = await page.evaluate(() => {
    const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
    net.graph.onNodeHover()({ kind_: 'session', id: 'x', name: '<b>x</b><img src=x>', kind: 'ai', model: null, present: false, inferred: false });
    const el = document.getElementById('network-tip')!;
    return { text: el.children[0].textContent, tags: el.querySelectorAll('b, img').length };
  });
  expect(got).toEqual({ text: '<b>x</b><img src=x>', tags: 0 });
});

test('model と effort の絞りは、合わないセッションとその線を隠し、外すと戻す', async ({ page }) => {
  await open(page);
  // 出てくる model（短い名）と effort が選べる。
  await expect(page.locator('#f-model option')).toHaveText(['すべて', 'haiku-5', 'opus-5-5', 'sonnet-5', '記録なし']);
  await expect(page.locator('#f-effort option')).toHaveText(['すべて', 'high', 'low', '記録なし']);

  await page.selectOption('#f-model', 'haiku-5');
  expect(await counts(page)).toMatchObject({ sessions: 5, edges: 4, visibleSessions: 1, visibleEdges: 0 });
  await expect(page.locator('#network-status')).toContainText('見えているのは 1 の課題・1 のセッション');
  // セッションがみな隠れた筋（t-23zs）は、名の札も隠れる。セッションの残る筋（t-99）の札は見える。
  const tags = () =>
    page.evaluate(() => {
      const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
      // 隠した点は、library が 3D の物を外す（__threeObj が無い）か、見えなくする。
      const visible = (id: string) => {
        const o = net.graph.graphData().nodes.find((n: any) => n.id === id).__threeObj;
        return Boolean(o && o.visible && o.parent);
      };
      return { busy: visible('lane:t-23zs'), other: visible('lane:t-99') };
    });
  await expect.poll(tags).toEqual({ busy: false, other: true });

  await page.selectOption('#f-model', '');
  await page.selectOption('#f-effort', 'high');
  // tpm.1・se.1・se.2 と、その間の線（tpm.1 → se.1・se.1 → se.2）。
  expect(await counts(page)).toMatchObject({ visibleSessions: 3, visibleEdges: 2 });

  await page.selectOption('#f-model', 'opus-5-5');
  expect(await counts(page)).toMatchObject({ visibleSessions: 2, visibleEdges: 0 });

  await page.selectOption('#f-model', '-');
  await page.selectOption('#f-effort', '-');
  // 記録なし: 人の pm.1 だけ。
  expect(await counts(page)).toMatchObject({ visibleSessions: 1, visibleEdges: 0 });

  await page.selectOption('#f-model', '');
  await page.selectOption('#f-effort', '');
  expect(await counts(page)).toMatchObject({ visibleSessions: 5, visibleEdges: 4 });
});

test('ラベルの絞りは材料の道に渡し、その答えだけを描く', async ({ page }) => {
  const answer = await lanes(page, '?label=tpm.key:t-99');
  // other.1 だけ（ListSessions のラベルの絞り。起こした tpm.1 は別の Key なので入らず、線も無い）。
  expect(answer.sessions.map((a) => a.name)).toEqual(['other.1']);
  await open(page, '/graph/network?label=tpm.key:t-99&from=&to=');
  expect(await counts(page)).toEqual({ lanes: 1, sessions: 1, edges: 0, visibleSessions: 1, visibleEdges: 0 });
  await expect(page.locator('form[action="/graph/network"] input[name="label"]')).toHaveValue('tpm.key:t-99');
});

test('期間に稼働したセッションがなければ、そう書く', async ({ page }) => {
  await open(page, '/graph/network?from=9000-01-01T00:00:00Z', 'empty');
  await expect(page.locator('#network-status')).toContainText('この期間に稼働したセッションはありません');
});

test('材料は callboard の道から引き、browser は castlist に直には聞かない', async ({ page }) => {
  const asked: string[] = [];
  page.on('request', (r) => asked.push(r.url()));
  await open(page, '/graph/network?label=tpm.key:t-99');
  const origin = new URL(page.url()).origin;
  expect(asked.filter((u) => !u.startsWith(origin))).toEqual([]);
  expect(asked.filter((u) => u.includes('/api/'))).toEqual([`${origin}/api/network/lanes?label=tpm.key:t-99`]);
});

test('相関図から、頭の link と下の表で行き来できる。前のセッションの頁への link は無い。前のタイムラインの道は相関図へ送る', async ({ page }) => {
  await open(page);
  // 頭の link: castlist の画面は、みな callboard の中。セッションの一覧とプロフィールは、下の表とパネルにした（t-q7bu）ので、頭にも
  // 見出しにも、前の頁への link は無い。
  const nav = page.locator('header nav');
  await expect(nav.getByRole('link', { name: '相関図' })).toHaveAttribute('href', '/graph/network');
  await expect(nav.getByRole('link', { name: 'セッション' })).toHaveCount(0);
  await expect(page.getByRole('link', { name: '一覧へ' })).toHaveCount(0);
  await expect(page.locator('a[href^="/actors"]')).toHaveCount(0);
  await expect(page.getByRole('link', { name: 'タイムラインへ' })).toHaveCount(0);
  await expect(nav.getByRole('link', { name: 'タイムライン' })).toHaveCount(0);
  const name = page.locator('#sessions table.sessions').getByRole('link', { name: 'se.2' });
  await name.scrollIntoViewIfNeeded();
  await name.click();
  await expect(page.locator('#session-panel-name')).toHaveText('se.2');
  await page.getByRole('link', { name: 'callboard', exact: true }).click();
  await expect(page).toHaveURL('/');
  await expect(page.locator('#castlist')).toContainText('つながっています');
  // 入口も、前のセッションの頁を指さない。
  await expect(page.locator('a[href^="/actors"]')).toHaveCount(0);
  await page.locator('#castlist').getByRole('link', { name: '相関図' }).click();
  await expect(page).toHaveURL('/graph/network');
  // 前のタイムラインの道（台帳や前の記録に残る link）は、ラベルと期間のまま相関図で開く。
  await page.goto('/graph/timeline?label=tpm.key:t-99&kind=ai');
  await expect(page).toHaveURL('/graph/network?label=tpm.key:t-99');
  await expect(page.locator('#network')).toHaveAttribute('data-state', 'ready');
  expect((await counts(page)).sessions).toBeGreaterThan(0);
});

test('見張りは、CSP の違反を本当に当てる', async ({ page }) => {
  await open(page);
  // inline の style の属性は CSP が断る。その違反を拾えなければ、ほかの試験の「違反が無い」は当てにならない。
  await page.evaluate(() => {
    const div = document.createElement('div');
    div.innerHTML = '<span style="color: red">x</span>';
    document.body.append(div);
  });
  await expect.poll(async () => (await check()).filter((p) => p.startsWith('csp: style-src')).length).toBeGreaterThan(0);
  // この試験の違反は、わざと起こした物。終わりの見張りには数えない。
  check = async () => [];
});

test.describe('JavaScript を切った browser', () => {
  test.use({ javaScriptEnabled: false });

  test('下のセッションの表を使うよう書き、図の絞りの欄は出さない', async ({ page }) => {
    await page.goto('/graph/network?label=tpm.key:t-23zs&from=2026-11-22T13:00&to=2026-11-22T15:00');
    const note = page.locator('.noscript');
    await expect(note).toBeVisible();
    await expect(note).toContainText('JavaScript と WebGL');
    await expect(note.locator('a[href="#sessions"]')).toBeVisible();
    await expect(page.locator('#sessions')).toBeVisible();
    await expect(page.locator('#network-controls')).toBeHidden();
  });
});

test.describe('WebGL の無い browser', () => {
  test('3D を描かず、WebGL が使えないことと、下のセッションの表への link を書く。表の名からパネルを読める', async ({ page }) => {
    // WebGL の無い browser に見せる（canvas が WebGL の文脈を返さない。launch の旗は describe の中で替えられないので、page の前に替える）。
    await page.addInitScript(() => {
      const original = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, type: string, ...rest: unknown[]) {
        return /^(webgl|webgl2|experimental-webgl)$/.test(type) ? null : (original as any).call(this, type, ...rest);
      } as typeof original;
    });
    await open(page, '/graph/network?label=tpm.key:t-23zs', 'nowebgl');
    const note = page.locator('#network-nowebgl');
    await expect(note).toBeVisible();
    await expect(note).toContainText('WebGL が使えません');
    await expect(note.locator('a[href="#sessions"]')).toBeVisible();
    await expect(page.locator('#network')).toBeHidden();
    await expect(page.locator('#network-controls')).toBeHidden();
    // 表とパネルは WebGL に依らない。
    const name = page.locator('#sessions table.sessions a.name', { hasText: 'se.2' });
    await expect(name).toBeVisible();
    await name.click();
    await expect(page.locator('#session-panel #session-panel-name')).toContainText('se.2');
  });

  test('?task= で開くと、図を描かずに課題のパネルを出し、パネルの link でセッションのパネルを読める', async ({ page }) => {
    await page.addInitScript(() => {
      const original = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, type: string, ...rest: unknown[]) {
        return /^(webgl|webgl2|experimental-webgl)$/.test(type) ? null : (original as any).call(this, type, ...rest);
      } as typeof original;
    });
    await open(page, '/graph/network?task=t-23zs', 'nowebgl');
    await expect(page.locator('#network-nowebgl')).toBeVisible();
    const panel = page.locator('#session-panel');
    await expect(panel).toHaveAttribute('data-task', 't-23zs');
    await expect(panel.locator('#session-panel-name')).toHaveText('t-23zs');
    await expect(panel.locator('#task-sessions li a')).toHaveText(['se.1', 'se.2']);
    await panel.locator('#task-sessions').getByRole('link', { name: 'se.2' }).click();
    await expect(page.locator('#session-panel #session-panel-name')).toContainText('se.2');
  });
});

// CI の帯（ACTSW-1）。材料の ci の欄は、callboard の答えの上に置き換える（何を返すかは crates/server/tests/network_ci.rs と
// src/ui/network_ci.rs の試験が見る。ここは、その材料をどう描くかだけを見る）。
test.describe('CI の帯', () => {
  type Placed = { run: string; lane: string | null; rail: number; lines: string[]; visible: boolean; screen: { x: number; y: number } };
  const MINUTE = 60_000;
  const placed = (page: Page): Promise<Placed[]> => page.evaluate(() => (window as unknown as { callboardNetwork: any }).callboardNetwork.ci());
  /** 期間の終わりから `from` 分前に始まり `to` 分前に終わった、通った試み。 */
  const attempt = (now: number, run: string, lane: string | null, from: number, to: number, more: Record<string, unknown> = {}) => ({
    repo: 'octo/hello',
    run,
    attempt: 1,
    workflow: '.github/workflows/ci.yml',
    event: 'pull_request',
    branch: lane ? `${lane}/impl` : 'main',
    title: null,
    key: lane,
    lane,
    status: 'completed',
    conclusion: 'success',
    hitTimeLimit: false,
    url: 'https://github.com/octo/hello/actions/runs/1',
    start: now - from * MINUTE,
    end: now - to * MINUTE,
    live: false,
    failedAt: null,
    running: [{ start: now - from * MINUTE, end: now - to * MINUTE }],
    waiting: [],
    ...more,
  });
  const record = (now: number, attempts: unknown[], more: Record<string, unknown> = {}) => ({
    state: 'running',
    stateSince: now - 600 * MINUTE,
    until: now - MINUTE,
    since: null,
    resumes: null,
    repos: [
      { name: 'octo/hello', until: now - MINUTE, since: null, failures: 0 },
      { name: 'octo/world', until: now, since: null, failures: 0 },
    ],
    attempts,
    truncated: false,
    ...more,
  });
  async function withCi(page: Page, make: (now: number) => unknown): Promise<void> {
    await page.route('**/api/network/lanes*', async (route) => {
      const response = await route.fetch();
      const body = await response.json();
      await route.fulfill({ response, json: { ...body, ci: make(body.window.to) } });
    });
  }
  /** 図の端の行と同じ書き方の時刻（答えの時点と同じ日なら時刻だけ）。 */
  const clock = (ms: number, asOf: number) => {
    const [day, time] = new Intl.DateTimeFormat('sv-SE', { timeZone: 'Asia/Tokyo', dateStyle: 'short', timeStyle: 'short' }).format(new Date(ms)).split(' ');
    const today = new Intl.DateTimeFormat('sv-SE', { timeZone: 'Asia/Tokyo', dateStyle: 'short' }).format(new Date(asOf));
    return day === today ? time : `${day.slice(5)} ${time}`;
  };
  const asOf = (page: Page): Promise<number> => page.evaluate(() => (window as unknown as { callboardNetwork: any }).callboardNetwork.answer.asOf);

  test('課題の筋に添え、結べない物は別の段に置く。重なる試みは段をずらし、重ねると説明を出す', async ({ page }) => {
    await withCi(page, (now) =>
      record(now, [
        attempt(now, '1', 't-23zs', 300, 240),
        attempt(now, '2', 't-23zs', 280, 200, { attempt: 2, conclusion: 'cancelled', hitTimeLimit: true, failedAt: now - 200 * MINUTE }),
        attempt(now, '3', 't-23zs', 180, 170),
        attempt(now, '4', null, 400, 100, { title: '毎晩の確かめ', conclusion: 'failure', failedAt: now - 100 * MINUTE }),
        attempt(now, '5', null, 60, 0, {
          key: 't-none',
          status: 'in_progress',
          conclusion: null,
          end: null,
          live: true,
          running: [{ start: now - 20 * MINUTE, end: now }],
          waiting: [{ start: now - 60 * MINUTE, end: now - 20 * MINUTE }],
        }),
      ]),
    );
    await open(page);
    const ci = await placed(page);
    expect(ci.map((c) => [c.run, c.lane, c.rail])).toEqual([
      ['1', 't-23zs', 0],
      ['2', 't-23zs', 1],
      ['3', 't-23zs', 0],
      ['4', null, 0],
      ['5', null, 0],
    ]);
    const lines = new Map(ci.map((c) => [c.run, c.lines]));
    expect(lines.get('1')).toEqual(['octo/hello · ci', 't-23zs/impl', expect.stringMatching(/ から .* まで$/), '通った']);
    expect(lines.get('2')![0]).toBe('octo/hello · ci（2 回目）');
    expect(lines.get('2')!.at(-1)).toBe('時間の上限で切れた');
    expect(lines.get('4')).toEqual(['octo/hello · ci', '毎晩の確かめ', expect.stringMatching(/ まで$/), '落ちた', '課題に結べない CI']);
    expect(lines.get('5')!.slice(2)).toEqual([expect.stringMatching(/から（走っています）$/), 'runner 待ち 40 分（この期間の分）', '課題 t-none（この図には出ていません）']);
    // 重ねる（課題に結べない段は、ほかの物と重ならない）。
    await page.locator('#network').scrollIntoViewIfNeeded();
    const box = (await page.locator('#network').boundingBox())!;
    const at = ci.find((c) => c.run === '4')!.screen;
    await page.mouse.move(box.x + at.x - 3, box.y + at.y);
    await page.mouse.move(box.x + at.x, box.y + at.y);
    await expect(page.locator('#network-tip')).toContainText('毎晩の確かめ');
    // 押しても、パネルは出ない（CI の帯に、押した時の手は無い）。
    await page.mouse.click(box.x + at.x, box.y + at.y);
    await expect(page.locator('#session-panel')).toHaveCount(0);
  });

  test('CI の線が手前に重なっていても、セッションの帯の説明が出て、押すとパネルが開く', async ({ page }) => {
    // 見本の帯は短いので、点と離して当てられる長さに延ばす。
    await page.route('**/api/network/lanes*', async (route) => {
      const response = await route.fetch();
      const body = await response.json();
      const now = body.window.to;
      const [start, end] = [now - 900 * MINUTE, now - 10 * MINUTE];
      const long = (s: any) => (s.lane === 't-23zs' ? { ...s, start, spend: [], spans: [{ start, end, open: false, inferred: false }] } : s);
      const lanes = body.lanes.map((l: any) => (l.key === 't-23zs' ? { ...l, start } : l));
      await route.fulfill({ response, json: { ...body, lanes, sessions: body.sessions.map(long), ci: record(now, [attempt(now, '1', 't-23zs', 900, 10)]) } });
    });
    await open(page);
    // 筒の軸の側から筋を見る（CI は筋の内側なので、帯の手前に重なる。筒の向こう側の筋を見る時と同じ）。
    const id = await page.evaluate(() => {
      const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
      const session = net.sessions.find((s: any) => s.lane === 't-23zs');
      const run = net.ci()[0];
      const at = { x: session.fx, y: session.fy, z: run.z };
      net.graph.cameraPosition({ x: at.x * 0.4, y: at.y * 0.4, z: at.z }, at, 0);
      return session.id;
    });
    const spot = () =>
      page.evaluate((id) => {
        const net = (window as unknown as { callboardNetwork: any }).callboardNetwork;
        const { x, y } = net.bandScreen(id, 0);
        return { x, y, over: net.ciOver(x, y) };
      }, id);
    await expect.poll(async () => (await spot()).over, { message: 'CI が帯の手前に重なる' }).not.toBeNull();
    const { x, y, over } = await spot();
    await page.locator('#network').scrollIntoViewIfNeeded();
    const box = (await page.locator('#network').boundingBox())!;
    await page.mouse.move(box.x + x - 1, box.y + y);
    await page.mouse.move(box.x + x, box.y + y);
    await expect(page.locator('#network')).toHaveClass(/pointing/);
    await expect(page.locator('#network-tip')).not.toContainText('octo/hello');
    await page.mouse.click(box.x + x, box.y + y);
    await expect(page.locator('#session-panel')).toHaveAttribute('data-session', over!);
  });

  test('「CI を出す」で隠せ、筋が絞りで消えればその CI も消える（課題に結べない CI は残る）', async ({ page }) => {
    await withCi(page, (now) => record(now, [attempt(now, '1', 't-23zs', 300, 240), attempt(now, '2', 't-99', 300, 240), attempt(now, '3', null, 300, 240)]));
    await open(page);
    const shown = async () => (await placed(page)).filter((c) => c.visible).map((c) => c.run);
    await expect(page.getByLabel('CI を出す')).toBeChecked();
    expect(await shown()).toEqual(['1', '2', '3']);
    // haiku-5 は t-99 の other.1 だけ。
    await page.selectOption('#f-model', 'haiku-5');
    expect(await shown()).toEqual(['2', '3']);
    await page.getByLabel('CI を出す').uncheck();
    expect(await shown()).toEqual([]);
    await page.selectOption('#f-model', '');
    expect(await shown()).toEqual([]);
    await page.getByLabel('CI を出す').check();
    expect(await shown()).toEqual(['1', '2', '3']);
  });

  /** 図の端の行が、答え（ci）を替えるごとに書く字を見る命令を返す。 */
  async function sayer(page: Page) {
    const line = page.locator('#network-ci');
    let ci: (now: number) => unknown = () => ({ state: 'unset', attempts: [] });
    await withCi(page, (now) => ci(now));
    const says = async (make: typeof ci, text: (at: (minutes: number) => string) => string) => {
      ci = make;
      let now = 0;
      ci = (to) => ((now = to), make(to));
      await open(page);
      const when = await asOf(page);
      await expect(line).toHaveText(text((minutes) => clock(now - minutes * MINUTE, when)));
    };
    return { line, says };
  }

  test('図の端の行に、どこまで取れているかと、読めない訳を書く', async ({ page }) => {
    const { line, says } = await sayer(page);
    await says(() => ({ state: 'unset', attempts: [] }), () => 'CI の記録: 設定がありません');
    expect(await placed(page)).toEqual([]);
    await says(
      () => ({ state: 'unreadable', note: { code: 'network.ciNote.unreadable', values: { why: '応えない' } }, attempts: [] }),
      () => 'CI の記録を読めません（応えない）。CI の帯は出していません。',
    );
    await says((now) => record(now, []), (at) => `CI の記録: ${at(1)} まで（2 repo）`);
    expect((await line.getAttribute('title'))!.split('\n')).toHaveLength(2);
    await says(
      (now) => record(now, [], { state: 'waiting', resumes: now + 5 * MINUTE }),
      (at) => `CI の記録: ${at(1)} まで。${at(-5)} に再開`,
    );
    await says((now) => record(now, [], { state: 'stopped', until: now - 90 * MINUTE }), (at) => `CI の記録: ${at(90)} で止まっています`);
  });

  test('図の端の行に、収集が止まっている・待っている・取れていない repo が在ることを書く（英語も）', async ({ page }) => {
    const { says } = await sayer(page);
    // 初めて置いて収集が起きていない時は、repo も時刻も無い。止まっていることを先に言う。
    await says((now) => record(now, [], { state: 'stopped', until: null, repos: [] }), () => 'CI の記録: 収集が止まっています');
    await says((now) => record(now, [], { state: 'waiting' }), (at) => `CI の記録: ${at(1)} まで。収集は待っています（再開の時刻は分かりません）`);
    await says((now) => record(now, [], { since: now - 60 * MINUTE }), (at) => `CI の記録: ${at(1)} まで（2 repo）。記録は ${at(60)} からです`);
    await says(
      (now) => record(now, [], { until: null, repos: [{ name: 'octo/hello', until: null, since: null, failures: 3 }] }),
      () => 'CI の記録: まだ 1 度も取れていない repo があります。読めていない repo: octo/hello',
    );
    await says(
      (now) => record(now, [], { state: 'waiting', until: null, repos: [{ name: 'octo/hello', until: null, since: null, failures: 0 }] }),
      () => 'CI の記録: まだ 1 度も取れていない repo があります。収集は待っています',
    );
    await page.context().addCookies([{ name: 'callboard-lang', value: 'en', url: test.info().project.use.baseURL! }]);
    await says((now) => record(now, []), (at) => `CI record: up to ${at(1)} (2 repos)`);
    await expect(page.getByLabel('Show CI')).toBeChecked();
    await expect(page.locator('#legend li:has(.ci-failed-key) [data-i18n]')).toContainText('cut off by a time limit');
  });

  test('CI が 1 日に 1500 回在っても、置く mesh は筋の数と種類で決まり、重なりは 4 段までに収まる', async ({ page }) => {
    await withCi(page, (now) =>
      record(
        now,
        Array.from({ length: 1500 }, (_, i) => {
          const from = 1430 - (i * 1400) / 1500;
          return attempt(now, String(i), [null, 't-23zs', 't-99'][i % 3], from, from - 12);
        }),
      ),
    );
    await open(page);
    const ci = await placed(page);
    expect(ci).toHaveLength(1500);
    expect(Math.max(...ci.map((c) => c.rail))).toBeLessThan(4);
    expect(await page.evaluate(() => (window as unknown as { callboardNetwork: any }).callboardNetwork.ciMeshes())).toBe(3);
  });
});
