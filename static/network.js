// 相関図（/graph/network）を「期間の筋」の時のトンネルとして描く（AI-47）。callboard が /static/network.js で配る（CSP の script-src 'self'）。
// - 材料は、#network の data-src（同じ絞りの /api/network/lanes。callboard が castlist から組む。connect-src 'self'）から引く。
//   課題ごとの筋・真ん中の軸のセッション・目盛り・線は、callboard（crates/server/src/ui/network_lanes.rs）が決める。ここは 3D に置いて描くだけ。
// - 奥行きは時刻: 手前（z = 0）が期間の終わり（今）、奥（z = -DEPTH）が期間の始め。奥ほど古い。
// - 筋は周りに等しく並べ（角は筋の順）、課題の始めから終わりまでを細い案内の線にする。セッションは、筋の上の、最初の登場の時刻の所。
// - 筋のセッションごとに、稼働した間（callboard が返す spans。停止と再入で切れる）を細い管（帯）にする。同じ筋のセッションは、役割の位置から
//   少しずつ外へずらし、4 段を超えたら内へ折り返して畳む（セッションの多い筋が壁にならないように）。帯に重ねると、名と初めと終わりの時刻。
// - 帯の太さは、その 1 時間に使った額（callboard が返す spend。t-ktwr）。額の在る時の境で帯を切り、額の無い間は細いまま。点の上の灰の
//   小さな点の数は effort。帯を持たない軸のセッションは、期間の額の分だけ点を大きくする。課題の額は、名の札の上の回る金貨（AI-83）と、重ねた時の説明で出す。
// - CI（GitHub Actions の run の試み。callboard が actions-stopwatch から組む ci の欄）は、課題の筋の内側に細い線で添える（CI_* と ciBands）。
//   課題に結べない物は、筒の下の外の段に並べる。
// - 描くのは、束ねた 3D の library（static/vendor/network3d.min.js。window.CallboardNetwork3D）。WebGL が無ければ描かず、文を出す。
// - 点・帯・線の色は役割で、site.css の色（--r-tpm など）を読む。点の形も役割で分ける（色で分けにくい組も形で分かれる。t-ss4n）。
//   地はいつも暗い（光が映えるように）ので、役割の色は明るい画面と暗い画面で同じ。遠くの点は形だけを大きく描く（名の札は大きくしない）。
// - 字は DOM の textContent でだけ置く（innerHTML は使わない）。点に重ねた時の説明も、library の nodeLabel（innerHTML に入る）を使わない。
// - 点か帯を押すと、図の横に選んだセッションのパネル（t-q7bu）を出す。パネルは callboard が HTML の断片で返す
//   （/graph/network/session/<id>。DOMParser で読み、要素ごと差し替える）。URL は ?session=<id> と今の期間を持ち、戻る・進むでパネルも替わる。
(() => {
  'use strict';

  const container = document.getElementById('network');
  const status = document.getElementById('network-status');
  const controls = document.getElementById('network-controls');
  const nowebgl = document.getElementById('network-nowebgl');
  const tip = document.getElementById('network-tip');
  const modelSelect = document.getElementById('f-model');
  const effortSelect = document.getElementById('f-effort');
  const main = document.getElementById('network-main');
  const costLine = document.getElementById('network-cost');
  const ciLine = document.getElementById('network-ci');
  const ciCheck = document.getElementById('f-ci');
  if (!container || !status) return;

  const lib = window.CallboardNetwork3D;
  const T = (key, values) => window.callboardT(key, values);

  /** 時のトンネルの長さ・筋の輪の半径・目盛りの輪の半径。 */
  const DEPTH = 1400;
  const RADIUS = 360;
  const RING = RADIUS + 60;
  /** 地の色（明るい画面でも暗い。光が映えるように）。 */
  const BACKGROUND = '#020308';
  /** 動いている筋とセッションの色・粒子の色・後を継いだ線の色・止まった筋の色。 */
  const LIVE = '#6fd3a0';
  const SPARK = '#d6ffe9';
  const CONTINUED = '#9085e9';
  const LANE = '#2a4f75';
  const TICK = '#1b3550';
  const TICK_TEXT = '#6f9cc8';
  /** 選んだセッションの印の色。 */
  const SELECTED = '#ffffff';
  /** 角の線の色（光を当てない絵でも、面の向きの境が見えて形が分かる）。 */
  const EDGE = '#02030a';
  /** CI の帯の色: 実行・runner 待ち・走っている・落ちた印（凡例の色は site.css の .ci-*）。 */
  const CI_RUN = '#7c93ad';
  const CI_WAIT = '#f4f1de';
  const CI_LIVE = '#8fe0b0';
  const CI_FAILED = '#ff4fa3';
  /** CI の帯の段: 筋から内へ CI_IN、重なる試みは CI_STEP ずつずらす（CI_RAILS 段まで）。課題に結べない物は、軸の下 CI_BELOW から。 */
  const CI_IN = 56;
  const CI_STEP = 9;
  const CI_RAILS = 4;
  const CI_BELOW = RADIUS + 100;
  /** 破線の 1 節の長さと、その内の描く割合。短い物も見えるように、線は CI_SHORT より短くしない。 */
  const CI_DASH = 9;
  const CI_INK = 0.6;
  const CI_SHORT = 2;
  /** 遠くの点の形を大きくする: カメラとの道のりが NEAR を越えたら、道のり ÷ NEAR 倍（GROW 倍まで）。 */
  const NEAR = 700;
  const GROW = 2.5;

  /** 役割ごとの色の鍵（site.css の --r-<鍵>・字の鍵 network.roles.<鍵>）と形。 */
  const ROLES = {
    'tpm': { key: 'tpm', shape: 'cube' },
    'software-engineer': { key: 'swe', shape: 'sphere' },
    'staff-engineer': { key: 'staff', shape: 'pyramid' },
    'tech-lead': { key: 'lead', shape: 'disc' },
    'devops-engineer': { key: 'devops', shape: 'pillar' },
    'sustaining-engineer': { key: 'sustaining', shape: 'capsule' },
    'auditor': { key: 'auditor', shape: 'down' },
  };
  const HUMAN = { key: 'human', shape: 'diamond' };
  /** 役割の分からないセッション（ラベルも名の決まりも無い）。 */
  const NO_ROLE = { key: 'none', shape: 'sphere' };
  const roleOf = (session) => (session.kind === 'human' ? HUMAN : ROLES[session.role] ?? NO_ROLE);

  /** model と effort の絞りの「記録なし」の値。 */
  const NONE = '-';

  // --- 額と effort の描き方（t-ktwr。式は試験からも呼ぶ） ---

  /** 帯の半径: 額の無い間は BAND。1 時間の額（マイクロドル）が BAND_FULL で BAND_MAX になり、そこで止まる（額が大きいほど太く、伸びは根で抑える）。
   * 物差しは期間に依らず同じ（別の期間の図と太さを比べられる）。 */
  const BAND = 1.8;
  const BAND_MAX = 4;
  const BAND_FULL = 20_000_000;
  const bandRadius = (micro) => BAND + (BAND_MAX - BAND) * Math.sqrt(Math.min(Math.max(micro ?? 0, 0), BAND_FULL) / BAND_FULL);
  /** 太い帯ほど薄くする割合（いちばん太い帯で）。光の滲みで、近くの点と札が覆われないように。 */
  const BAND_FADE = 0.45;
  /** 軸のセッション（帯を持たない）の点の半径に足す分: 期間の額が AXIS_FULL で AXIS_GROW になり、そこで止まる。 */
  const AXIS_GROW = 5;
  const AXIS_FULL = 100_000_000;
  const axisGrow = (micro) => AXIS_GROW * Math.sqrt(Math.min(Math.max(micro ?? 0, 0), AXIS_FULL) / AXIS_FULL);
  /** effort の点の数（low 1 〜 max 5。記録なし・知らない値は 0）と、点の色。 */
  const EFFORTS = ['low', 'medium', 'high', 'xhigh', 'max'];
  const effortDots = (effort) => EFFORTS.indexOf(effort) + 1;
  const EFFORT_DOT = '#9aa7ba';
  /** 額の字（マイクロドル → `$47.2`。$1 に満たなければ 2 桁）。 */
  const money = (micro) => {
    const usd = micro / 1_000_000;
    const digits = usd >= 1 ? 1 : 2;
    return `$${usd.toLocaleString('en-US', { minimumFractionDigits: digits, maximumFractionDigits: digits })}`;
  };
  /** 稼働した間（span）を、額の在る時（spend。時の順）の境で切る。額の無い間は 1 つにまとめる（cost は 0）。帯の外の時の額は使わない。 */
  function pieces(span, spend) {
    const out = [];
    let at = span.start;
    for (const hour of spend ?? []) {
      const start = Math.max(hour.start, at);
      const end = Math.min(hour.end, span.end);
      if (hour.cost <= 0 || end <= start) continue;
      if (start > at) out.push({ start: at, end: start, cost: 0 });
      out.push({ start, end, cost: hour.cost });
      at = end;
    }
    if (at < span.end || out.length === 0) out.push({ start: at, end: span.end, cost: 0 });
    return out;
  }

  // --- 課題の額の金貨（AI-83。課題の名の札の上で回る。式は試験からも呼ぶ） ---

  /** 金貨の径と星の数: 図に出ている課題のうち、いちばん大きい額（most）との比の根で決める。額が無ければ null（金貨を出さない）。 */
  const COIN = 4;
  const COIN_GROW = 16;
  const STARS = 8;
  const coinLook = (micro, most) => {
    if (!(micro > 0)) return null;
    const share = Math.sqrt(micro / most);
    return { size: COIN + COIN_GROW * share, stars: Math.max(1, Math.round(STARS * share)) };
  };
  /** 金貨の回る速さと星のまたたく速さ（rad/秒。1 回りは約 3.9 秒、またたきは約 2.1 秒ごと）。 */
  const COIN_SPIN = 1.6;
  const STAR_PULSE = 3;
  /** 横を向いた金貨の幅の下限（径に対する割合）。 */
  const COIN_EDGE = 0.08;
  /** 金貨の絵の明るさ（落とさないと、光の滲みで $ が白く飛ぶ）。 */
  const COIN_SHADE = 0.72;
  /** 動きを減らす OS の設定。描くたびに読むので、開いたまま替えても効く。 */
  const calm = window.matchMedia('(prefers-reduced-motion: reduce)');

  // --- 選んだセッション・課題のパネル ---

  /** パネルの種類ごとの断片の道（種類は頁の引数の名で、パネルの枠の data- 属性の名でもある。t-fg7q）。 */
  const PANEL_PATHS = { session: '/graph/network/session/', task: '/graph/network/task/' };
  /** パネルの種類ごとの見出しの上の字。 */
  const PANEL_LABELS = { session: 'network.panel.label', task: 'network.panel.taskLabel' };
  /** URL が選んでいる物（`{ kind, value }`。無ければ null）。セッションと課題を両方書いた URL はセッション（server と同じ）。 */
  function pickOf(url) {
    const query = url.searchParams;
    if (query.get('session')) return { kind: 'session', value: query.get('session') };
    if (query.get('task')) return { kind: 'task', value: query.get('task') };
    return null;
  }
  const samePick = (a, b) => a?.kind === b?.kind && a?.value === b?.value;
  /** 選んでいる物（パネルの中身）と、選んだセッションの id（点の印。課題を選んでいる時は null）。 */
  let picked = pickOf(new URL(window.location.href));
  let selected = picked?.kind === 'session' ? picked.value : null;
  /** 描いた図の期間（ミリ秒。描く前は null）と、選んだ点の印を塗り直す手（描いた後に render が置く）。 */
  let drawnWindow = null;
  let repaint = () => {};

  /** 今の頁の絞り（図の label と期間・下の表の絞り。選んだセッション・課題は除く）。期間は描いた図の物を明示する（既定の 24 時間でも、
   * 読み直して同じ窓になるように）。描く前は、図の材料の道（data-src。server がセッションから決めた窓も、ここにだけ在る）の物を写す。 */
  function viewQuery() {
    const src = new URL(container.dataset.src || '', window.location.origin).searchParams;
    const query = new URLSearchParams(window.location.search);
    query.delete('session');
    query.delete('task');
    query.delete('from');
    query.delete('to');
    if (drawnWindow) {
      query.set('from', new Date(drawnWindow.from).toISOString());
      query.set('to', new Date(drawnWindow.to).toISOString());
    } else {
      for (const name of ['from', 'to']) if (src.get(name)) query.set(name, src.get(name));
    }
    return query;
  }

  /** 選んだ物を持ち回す: 図と表の絞りの form の hidden の欄と、すぐ選ぶ期間・表の次の頁・表の絞りを消す link（null なら外す。
   * server が頁を組む時と同じ）。 */
  function keep(pick) {
    for (const link of document.querySelectorAll('p.quick a[href], #sessions a[rel="next"], #sessions form a[href]')) {
      const url = new URL(link.href);
      if (url.pathname !== '/graph/network') continue;
      url.searchParams.delete('session');
      url.searchParams.delete('task');
      if (pick) url.searchParams.set(pick.kind, pick.value);
      link.href = `${url.pathname}${url.search}${url.hash}`;
    }
    for (const form of document.querySelectorAll('form.filters[action^="/graph/network"]')) {
      for (const field of form.querySelectorAll('input[name="session"], input[name="task"]')) {
        if (field.name !== pick?.kind) field.remove();
      }
      if (!pick) continue;
      let field = form.querySelector(`input[name="${pick.kind}"]`);
      if (!field) {
        field = Object.assign(document.createElement('input'), { type: 'hidden', name: pick.kind });
        form.querySelector('fieldset')?.append(field);
      }
      field.value = pick.value;
    }
  }

  function showPanel(panel) {
    const old = document.getElementById('session-panel');
    if (old) old.replaceWith(panel);
    else main?.append(panel);
    main?.classList.add('with-panel');
  }

  function closePanel() {
    document.getElementById('session-panel')?.remove();
    main?.classList.remove('with-panel');
  }

  /** パネルを引けなかった時のパネル（名の見出し・閉じる link・訳。server の断片と同じ形を DOM で組む）。 */
  function failedPanel(pick, why, close) {
    const el = (tag, props, ...children) => {
      const node = Object.assign(document.createElement(tag), props);
      node.append(...children);
      return node;
    };
    const panel = el('aside', { id: 'session-panel', className: 'session-panel' },
      el('header', { className: 'session-panel-head' },
        el('p', { className: 'muted', textContent: T(PANEL_LABELS[pick.kind]) }),
        el('h2', { id: 'session-panel-name' }, el('code', { textContent: pick.value })),
        el('a', { className: 'session-panel-close', href: close, textContent: T('network.panel.close') })),
      el('p', { className: 'error', textContent: T('network.js.panelFailed', { why }) }));
    panel.dataset[pick.kind] = pick.value;
    panel.setAttribute('data-failed', '');
    panel.setAttribute('aria-labelledby', 'session-panel-name');
    panel.querySelector('a').setAttribute('data-close', '');
    return panel;
  }

  /** セッションか課題を選ぶ（`{ kind, value }`。null ならパネルを閉じる）。push なら、履歴に URL を足す。 */
  async function select(pick, push) {
    // 選んでいる物をもう 1 度押した: 同じ URL を積まず、パネルも引き直さない。
    // 引けなかった訳のパネルなら、押し直しで引き直す。
    const shown = document.getElementById('session-panel');
    if (push && pick && samePick(pick, picked) && shown?.dataset[pick.kind] === pick.value && !shown.hasAttribute('data-failed')) return;
    picked = pick;
    selected = pick?.kind === 'session' ? pick.value : null;
    repaint();
    keep(pick);
    const query = viewQuery();
    if (push) {
      const url = new URL('/graph/network', window.location.origin);
      url.search = query.toString();
      if (pick) url.searchParams.set(pick.kind, pick.value);
      window.history.pushState({ [pick?.kind ?? 'session']: pick?.value ?? null }, '', url);
    }
    if (!pick) {
      closePanel();
      return;
    }
    try {
      const response = await fetch(`${PANEL_PATHS[pick.kind]}${encodeURIComponent(pick.value)}?${query}`, { headers: { accept: 'text/html' } });
      const doc = new DOMParser().parseFromString(await response.text(), 'text/html');
      const panel = doc.getElementById('session-panel');
      if (!panel) throw new Error(`${response.status} ${response.statusText}`.trim());
      if (!samePick(picked, pick)) return; // 待つ間に、ほかの物を選んだ。
      // 無いセッション・課題は持ち回さない（絞りを替えるたびに「見つからない」のパネルが出続けないように。server が頁を組む時と同じ）。
      if (response.status === 404) keep(null);
      const adopted = document.importNode(panel, true);
      window.callboardLocalize(adopted);
      showPanel(adopted);
    } catch (e) {
      // 訳はパネルの所に書く（前のパネルを残さない。図の状態の行は替えない）。
      if (samePick(picked, pick)) showPanel(failedPanel(pick, e.message, `/graph/network?${query}`));
    }
  }

  // パネルの中の link: 閉じる link と、ほかのセッション・課題のパネルへの link は、頁を読み直さずにパネルだけを替える（修飾の鍵を押した時は、ふつうに開く）。
  main?.addEventListener('click', (e) => {
    const link = e.target.closest?.('#session-panel a[href]');
    if (!link || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    if (link.hasAttribute('data-close')) {
      e.preventDefault();
      select(null, true);
      return;
    }
    const url = new URL(link.href);
    const pick = url.pathname === '/graph/network' ? pickOf(url) : null;
    if (pick) {
      e.preventDefault();
      select(pick, true);
    }
  });
  // 下の表の名: 頁を読み直さずに、図の横にそのセッションのパネルを出し、図の所へ戻る（script が無ければ、ふつうに開いて同じパネルになる）。
  document.getElementById('sessions')?.addEventListener('click', (e) => {
    const link = e.target.closest?.('a.name[href]');
    if (!link || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    const id = new URL(link.href).searchParams.get('session');
    if (!id) return;
    e.preventDefault();
    select({ kind: 'session', value: id }, true);
    main?.scrollIntoView({ block: 'start' });
  });
  window.addEventListener('popstate', () => {
    select(pickOf(new URL(window.location.href)), false);
  });

  const shortModel = (model) => model.replace(/^claude-/, '');

  /** site.css の役割の色（鍵ごと）。 */
  function palette() {
    const css = getComputedStyle(document.documentElement);
    const p = {};
    for (const { key } of [...Object.values(ROLES), HUMAN, NO_ROLE]) p[key] = css.getPropertyValue(`--r-${key}`).trim() || '#9aa1ad';
    return p;
  }

  function say(text) {
    status.textContent = text;
  }

  /** 図の上の、額の行: 額を数えた期間と計。額を出せない時は、その訳（図は、額なしの姿で描いてある）。 */
  function sayCost(cost) {
    if (!costLine || !cost) return;
    const text = cost.note
      ? T(cost.note.code, cost.note.values)
      : cost.window
        ? T('network.js.costWindow', { from: local(cost.window.from), to: local(cost.window.to), total: money(cost.total) })
        : '';
    costLine.textContent = text;
    costLine.hidden = text === '';
  }

  /** 図の上の、CI の記録の行: どこまで取れているか（repo ごとに違えば、最も古い時刻。重ねると repo ごと）。asOf と同じ日なら時刻だけ。 */
  function sayCi(ci, asOf) {
    if (!ciLine || !ci) return;
    const clock = (ms) => tickLabel(ms, 1, asOf);
    const repos = ci.repos ?? [];
    const until = () => {
      // 止まっていることを先に言う（初めて置いて収集が起きていない時は、repo も時刻も無い）。
      if (ci.state === 'stopped') return ci.until === null ? T('network.js.ciStoppedNone') : T('network.js.ciStopped', { until: clock(ci.until) });
      if (repos.length === 0) return T('network.js.ciNoRepos');
      if (ci.until === null) return T(ci.state === 'waiting' ? 'network.js.ciPartialWaiting' : 'network.js.ciPartial');
      const at = { until: clock(ci.until), count: repos.length };
      if (ci.resumes) return T('network.js.ciResumes', { ...at, resumes: clock(ci.resumes) });
      return T(ci.state === 'waiting' ? 'network.js.ciWaiting' : 'network.js.ciUntil', at);
    };
    let text = ci.state === 'unset' ? T('network.js.ciUnset') : ci.note ? T(ci.note.code, ci.note.values) : until();
    if (ci.since) text += T('network.js.ciSince', { since: clock(ci.since) });
    const failing = repos.filter((r) => r.failures > 0).map((r) => r.name);
    if (failing.length > 0) text += T('network.js.ciFailing', { repos: failing.join(', ') });
    if (ci.truncated) text += T('network.js.ciTruncated');
    ciLine.textContent = text;
    ciLine.title = repos
      .map((r) => (r.until === null ? T('network.js.ciRepoNone', { repo: r.name }) : T('network.js.ciRepo', { repo: r.name, until: clock(r.until) })))
      .join('\n');
    ciLine.hidden = false;
  }

  /** 日本時間の字（2026-11-23 09:00:00）。 */
  function local(ms) {
    return new Intl.DateTimeFormat('sv-SE', { timeZone: 'Asia/Tokyo', dateStyle: 'short', timeStyle: 'medium' }).format(new Date(ms));
  }

  /** 目盛りの字（日本時間）。1 日より細かい間は時刻、日が替わる目盛りと 1 日ごとの間は日付も。 */
  function tickLabel(ms, step, previous) {
    const parts = Object.fromEntries(
      new Intl.DateTimeFormat('en-GB', { timeZone: 'Asia/Tokyo', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hourCycle: 'h23' })
        .formatToParts(new Date(ms))
        .map((p) => [p.type, p.value]),
    );
    const day = `${parts.month}-${parts.day}`;
    if (step >= 86_400_000) return day;
    const time = `${parts.hour}:${parts.minute}`;
    return previous === undefined || tickLabel(previous, 86_400_000) !== day ? `${day} ${time}` : time;
  }

  function webgl() {
    try {
      const canvas = document.createElement('canvas');
      return Boolean(window.WebGLRenderingContext && (canvas.getContext('webgl2') || canvas.getContext('webgl')));
    } catch {
      return false;
    }
  }

  /** 帯に重ねた時の説明（名前・初めと終わりの日本時間。稼働中の帯は「稼働中」、推しの幕引きで終わった帯は「停止（推し）」）。
   * 重ねた所（piece）に額が在れば、その 1 時間の額を足す。 */
  function describeSpan(session, span, piece) {
    // 稼働中の帯: 窓が今まで届いていれば「（稼働中）」、過去の窓なら、窓の終わりで切っただけで、その後も稼働していると書く。
    const when = span.open && session.live
      ? T('network.js.spanOpen', { start: local(span.start) })
      : span.open
        ? T('network.js.spanOpenPast', { start: local(span.start), end: local(span.end) })
        : T('network.js.span', { start: local(span.start), end: local(span.end) });
    const lines = [session.name, when];
    if (span.inferred) lines.push(T('common.state.stoppedInferred'));
    if (piece?.cost > 0) lines.push(T('network.js.hourCost', { cost: money(piece.cost) }));
    return lines;
  }

  /** 名前に重ねた時の説明（名前・種類・役割・model · effort・状態。推しの幕引きで終わった者は「停止（推し）」。人は役割の行を出さない）。
   * 期間の額が在れば、終わりに足す。 */
  function describe(session) {
    const human = session.kind === 'human';
    const kind = human ? T('network.js.human') : '';
    const role = human ? [] : [T(`network.roles.${roleOf(session).key}`)];
    const setting = session.model ? `${shortModel(session.model)} · ${session.effort ?? NONE}` : T('network.js.noModel');
    const state = T(session.present ? 'common.state.running' : session.inferred ? 'common.state.stoppedInferred' : 'common.state.stopped');
    const cost = session.cost > 0 ? [T('network.js.cost', { cost: money(session.cost) })] : [];
    return [`${session.name}${kind}`, ...role, setting, state, ...cost];
  }

  /** 課題の名に重ねた時の説明（名。期間の額が在れば足す）。 */
  function describeLane(lane) {
    return lane.cost > 0 ? [lane.key, T('network.js.cost', { cost: money(lane.cost) })] : [lane.key];
  }

  /** CI の帯に重ねた時の説明（repo と workflow・題・始まりと終わり・結果・runner 待ち・図に無い課題の Key）。 */
  function describeCi(attempt) {
    const file = attempt.workflow.split('/').pop().replace(/\.ya?ml$/, '');
    const name = `${attempt.repo} · ${file}`;
    const lines = [attempt.attempt > 1 ? T('network.js.ciRerun', { name, n: attempt.attempt }) : name];
    if (attempt.title || attempt.branch) lines.push(attempt.title || attempt.branch);
    const start = local(attempt.start);
    if (attempt.live) lines.push(T('network.js.ciLive', { start }));
    else if (attempt.end !== null) lines.push(T('network.js.span', { start, end: local(attempt.end) }));
    else lines.push(T('network.js.ciSeen', { start, end: local(Math.max(...[...attempt.running, ...attempt.waiting].map((s) => s.end))) }));
    const known = { success: 'ciSuccess', failure: 'ciFailure', cancelled: 'ciCancelled' }[attempt.conclusion];
    if (attempt.hitTimeLimit) lines.push(T('network.js.ciTimeLimit'));
    else if (known) lines.push(T(`network.js.${known}`));
    // ほかの結果（startup_failure など）は、GitHub の語のまま出す。
    else if (attempt.conclusion) lines.push(attempt.conclusion);
    const waited = attempt.waiting.reduce((sum, s) => sum + s.end - s.start, 0);
    if (waited > 0) lines.push(T('network.js.ciWaited', { minutes: Math.round(waited / 60_000) }));
    if (!attempt.lane) lines.push(attempt.key ? T('network.js.ciOtherTask', { key: attempt.key }) : T('network.js.ciNoTask'));
    return lines;
  }

  function fillSelect(select, values) {
    for (const value of values) {
      const option = document.createElement('option');
      option.value = value;
      option.textContent = value === NONE ? T('common.noRecord') : value;
      select.append(option);
    }
  }

  /** 選べる値（名の順。記録なしは終わりに）。 */
  function choices(sessions, key) {
    const values = new Set(sessions.map((a) => a[key]));
    const named = [...values].filter((v) => v !== NONE).sort();
    return values.has(NONE) ? [...named, NONE] : named;
  }

  /**
   * 点を置き場に固める（fx・fy・fz）。x・y・z にも同じ値を入れる（力学の 1 回目が回る前から、library の箱（zoomToFit）と
   * 画面の位置が、置き場の値で決まるように）。
   */
  function pin(node, x, y, z) {
    return Object.assign(node, { fx: x, fy: y, fz: z, x, y, z });
  }

  /** 答えを、3D に置いた点（セッションと、筋の名の札）と線にする。 */
  function layout(answer) {
    const { from, to } = answer.window;
    const span = Math.max(to - from, 1);
    const z = (ms) => -DEPTH * (to - Math.min(Math.max(ms, from), to)) / span;
    const lanes = answer.lanes.map((lane, i) => {
      const angle = -Math.PI / 2 + (2 * Math.PI * i) / Math.max(answer.lanes.length, 1);
      return { ...lane, angle, x: RADIUS * Math.cos(angle), y: RADIUS * Math.sin(angle), z0: z(lane.start), z1: z(lane.end) };
    });
    const byKey = new Map(lanes.map((l) => [l.key, l]));
    // 筋の上のセッションは、役割で半径を少しずらす（メンバーは筋の上、レビューのセッションは外、ほかは内）。同じ筋・同じ役割の位置のセッションは、そこから
    // 1 段ずつ外へずらし、4 段（0〜3）を超えたら内へ折り返す（0, 1, 2, 3, 2, 1, 0, …）。段の幅（8）は、いちばん太い帯（半径 4）が
    // 隣り合っても重ならない幅。役割の位置の間（34）は、段の幅の合計（8 × 3 = 24）に両側の帯の半径（4 + 4）を足した 32 より広くし、
    // 隣の役割のセッションの帯と重ならないようにする。
    const shift = (role) => (role === 'staff-engineer' ? 34 : role === 'software-engineer' || role === null ? 0 : -34);
    const STEP = 8;
    const fold = (k) => {
      const m = k % 6;
      return (m <= 3 ? m : 6 - m) * STEP;
    };
    const seen = new Map();
    const offset = (a) => {
      const key = `${a.lane}\u0000${shift(a.role)}`;
      const k = seen.get(key) ?? 0;
      seen.set(key, k + 1);
      return shift(a.role) + fold(k);
    };
    // 軸のセッションは、役割で真ん中から少しずらす（TPM メンバーは真ん中、人は少し上、DevOps Engineer メンバーは下、Auditor は上）。
    const axisY = (session) =>
      session.kind === 'human' ? 60 : session.role === 'devops-engineer' ? -60 : session.role === 'auditor' ? 120 : 0;
    const nodes = answer.sessions.map((a) => {
      const session = { ...a, kind_: 'session', model: a.model ? shortModel(a.model) : null, modelKey: a.model ? shortModel(a.model) : NONE, effortKey: a.effort ?? NONE };
      const lane = a.lane ? byKey.get(a.lane) : null;
      const zAt = z(a.start);
      if (lane) {
        const r = RADIUS + offset(a);
        return pin({ ...session, id: a.id }, r * Math.cos(lane.angle), r * Math.sin(lane.angle), zAt);
      }
      return pin({ ...session, id: a.id }, 0, axisY(a), zAt);
    });
    // 筋の名の札（押すと課題のパネル。t-fg7q）。管の手前の端の少し外。
    const tags = lanes.map((l) =>
      pin(
        { id: `lane:${l.key}`, kind_: 'lane', key: l.key, live: l.live, cost: l.cost },
        l.x * 1.14,
        l.y * 1.14,
        l.z1 + 14,
      ),
    );
    const links = answer.edges.map((e) => ({ id: e.id, type: e.type, source: e.from, target: e.to }));
    return { lanes, nodes, tags, links, z };
  }

  /** CI の試みを段に置く（筋ごと。課題に結べない物は null の組）。始まりの順に、空いている段へ。みな塞がっていれば、最も早く空く段に重ねる。 */
  function placeCi(attempts, drawn) {
    const lanes = new Map(drawn.lanes.map((l) => [l.key, l]));
    const groups = new Map();
    for (const attempt of attempts) {
      const spans = [...attempt.running, ...attempt.waiting];
      if (attempt.failedAt !== null) spans.push({ start: attempt.failedAt, end: attempt.failedAt });
      const z0 = drawn.z(Math.min(...spans.map((s) => s.start)));
      const z1 = Math.max(drawn.z(Math.max(...spans.map((s) => s.end))), z0 + CI_SHORT);
      const lane = lanes.get(attempt.lane);
      const key = lane ? lane.key : null;
      if (!groups.has(key)) groups.set(key, { ends: [], items: [] });
      const { ends, items } = groups.get(key);
      let rail = ends.findIndex((end) => end <= z0);
      if (rail < 0) rail = ends.length < CI_RAILS ? ends.length : ends.indexOf(Math.min(...ends));
      ends[rail] = Math.max(z1, ends[rail] ?? z1);
      const r = RADIUS - CI_IN - CI_STEP * rail;
      const [x, y] = lane ? [r * Math.cos(lane.angle), r * Math.sin(lane.angle)] : [0, -CI_BELOW - CI_STEP * rail];
      items.push({ attempt, rail, x, y, z0, z1 });
    }
    return groups;
  }

  /**
   * CI の帯を scene に置く。試みは 1 日に数百になるので、筋ごとに、同じ見た目の線を 1 つの InstancedMesh にまとめる
   * （線 1 本ごとに mesh を作らない）。重ねた時に見つける物は、線より太い、描かない筒（試み 1 つに 1 本）。
   */
  function ciBands(ci, drawn, scene) {
    const { THREE, SpriteText } = lib;
    const rod = new THREE.CylinderGeometry(1, 1, 1, 8).rotateX(Math.PI / 2);
    const rods = (list, material) => {
      const mesh = new THREE.InstancedMesh(rod, material, list.length);
      const matrix = new THREE.Matrix4();
      list.forEach(({ x, y, z0, z1, radius }, i) => {
        const length = Math.max(CI_SHORT, z1 - z0);
        mesh.setMatrixAt(i, matrix.makeScale(radius, radius, length).setPosition(x, y, z0 + length / 2));
      });
      return mesh;
    };
    const line = (color, radius, opacity) => ({ radius, material: new THREE.MeshBasicMaterial({ color, transparent: true, opacity }) });
    const looks = {
      run: line(new THREE.Color(CI_RUN).multiplyScalar(0.8), 1.5, 0.85),
      live: line(CI_LIVE, 1.2, 0.9),
      waited: line(CI_WAIT, 1.8, 0.75),
      waiting: line(CI_WAIT, 1.8, 0.95),
    };
    const text = (value, size, color) => {
      const sprite = new SpriteText(value, size, color);
      sprite.fontWeight = '700';
      return sprite;
    };
    /** 同じ印を何度も置く（絵は 1 度だけ作る）。 */
    const stamp = (from, x, y, z) => {
      const sprite = new THREE.Sprite(from.material);
      sprite.scale.copy(from.scale);
      sprite.position.set(x, y, z);
      return sprite;
    };
    const failed = text('×', 13, CI_FAILED);
    const going = text('▸', 12, CI_LIVE);
    const dashes = (z0, z1) => {
      const n = Math.max(1, Math.round((z1 - z0) / CI_DASH));
      const step = (z1 - z0) / n;
      return Array.from({ length: n }, (_, i) => ({ z0: z0 + i * step, z1: z0 + (i + CI_INK) * step }));
    };

    const groups = [];
    const placed = [];
    for (const [lane, { items }] of placeCi(ci?.attempts ?? [], drawn)) {
      const group = new THREE.Group();
      const lines = { run: [], live: [], waited: [], waiting: [] };
      for (const item of items) {
        const { attempt, x, y, z1 } = item;
        const add = (look, z) => lines[look].push({ x, y, ...z, radius: looks[look].radius });
        const at = (s) => ({ z0: drawn.z(s.start), z1: drawn.z(s.end) });
        for (const s of attempt.running) add(attempt.live ? 'live' : 'run', at(s));
        for (const s of attempt.waiting) for (const dash of dashes(at(s).z0, at(s).z1)) add(attempt.live ? 'waiting' : 'waited', dash);
        if (attempt.live) group.add(stamp(going, x, y, z1 + 4));
        if (attempt.failedAt !== null) group.add(stamp(failed, x, y, drawn.z(attempt.failedAt)));
        placed.push({ ...item, group });
      }
      for (const [look, list] of Object.entries(lines)) if (list.length > 0) group.add(rods(list, looks[look].material));
      if (lane === null) {
        const label = text(T('network.js.ciNoTask'), 16, TICK_TEXT);
        label.position.set(0, -CI_BELOW - 62, Math.min(...items.map((i) => i.z0)));
        group.add(label);
      }
      scene.add(group);
      // 重ねて見つける筒。× の端も拾えるように、両端へ少し延ばす。scene には足さない（描かない）。
      const hits = rods(items.map(({ x, y, z0, z1 }) => ({ x, y, z0: z0 - 2, z1: z1 + 4, radius: CI_STEP / 2 })), looks.run.material);
      groups.push({ lane, group, items, hits });
    }
    return {
      placed,
      meshes: () => groups.reduce((sum, g) => sum + g.group.children.filter((c) => c.isInstancedMesh).length, 0),
      show: (visible) => {
        for (const { lane, group } of groups) group.visible = visible(lane);
      },
      hit: (raycaster) => {
        const shown = groups.filter((g) => g.group.visible);
        const found = raycaster.intersectObjects(shown.map((g) => g.hits), false)[0];
        if (!found) return null;
        return { distance: found.distance, attempt: shown.find((g) => g.hits === found.object).items[found.instanceId].attempt };
      },
    };
  }

  function render(answer) {
    const { ForceGraph3D, THREE, SpriteText, UnrealBloomPass } = lib;
    const drawn = layout(answer);
    const sessions = drawn.nodes;
    // 光らせるセッション: 窓が今まで届いていて、今稼働中のセッション（callboard が live で返す。過去の窓では光らない）。
    const present = new Set(sessions.filter((a) => a.live).map((a) => a.id));
    const colors = palette();
    const byId = new Map(sessions.map((a) => [a.id, a]));
    /** 線を起こした側のセッション（library が線の端を点に替える前は id）。 */
    const sourceOf = (l) => (typeof l.source === 'object' ? l.source : byId.get(l.source));
    const hidden = new Set();
    /** セッションが 1 つでも見えている筋の Key。 */
    const shownLanes = () => new Set(sessions.filter((a) => a.lane && !hidden.has(a.id)).map((a) => a.lane));

    const width = () => container.clientWidth || 800;
    const height = () => container.clientHeight || 560;
    const graph = new ForceGraph3D(container, { controlType: 'orbit' })
      .width(width())
      .height(height())
      .backgroundColor(BACKGROUND)
      .showNavInfo(false)
      .enableNodeDrag(false)
      .cooldownTicks(0)
      .warmupTicks(0)
      .nodeLabel(() => '')
      .linkLabel(() => '')
      .graphData({ nodes: [...sessions, ...drawn.tags], links: drawn.links })
      .nodeVisibility((n) => (n.kind_ === 'lane' ? shownLanes().has(n.key) : !hidden.has(n.id)))
      .linkVisibility((l) => !hidden.has(l.source.id ?? l.source) && !hidden.has(l.target.id ?? l.target))
      .linkColor((l) => (l.type === 'continued' ? CONTINUED : colors[roleOf(sourceOf(l) ?? {}).key]))
      .linkOpacity(0.7)
      .linkWidth((l) => (present.has(l.target.id ?? l.target) && l.type !== 'continued' ? 1.6 : 0.8))
      .linkCurvature(0.25)
      .linkDirectionalParticles((l) => (l.type !== 'continued' && present.has(l.target.id ?? l.target) ? 4 : 0))
      .linkDirectionalParticleWidth(2.6)
      .linkDirectionalParticleColor(() => SPARK)
      .nodeThreeObject((n) => (n.kind_ === 'lane' ? tagObject(n) : sessionObject(n)));

    /** canvas に 1 度だけ描く絵（課題の金貨で使い回す）。 */
    const picture = (size, draw) => {
      const canvas = document.createElement('canvas');
      canvas.width = canvas.height = size;
      draw(canvas.getContext('2d'));
      return new THREE.CanvasTexture(canvas);
    };
    const coinFace = picture(128, (pen) => {
      pen.fillStyle = '#ffcf3a';
      pen.beginPath();
      pen.arc(64, 64, 62, 0, Math.PI * 2);
      pen.fill();
      pen.strokeStyle = '#b8860b';
      pen.lineWidth = 8;
      pen.beginPath();
      pen.arc(64, 64, 50, 0, Math.PI * 2);
      pen.stroke();
      pen.fillStyle = '#9a6a00';
      pen.font = 'bold 76px sans-serif';
      pen.textAlign = 'center';
      pen.textBaseline = 'middle';
      pen.fillText('$', 64, 68);
    });
    const coinGlow = picture(128, (pen) => {
      const fade = pen.createRadialGradient(64, 64, 0, 64, 64, 64);
      fade.addColorStop(0, 'rgba(255,220,120,1)');
      fade.addColorStop(0.35, 'rgba(255,180,40,0.45)');
      fade.addColorStop(1, 'rgba(255,160,0,0)');
      pen.fillStyle = fade;
      pen.fillRect(0, 0, 128, 128);
    });
    const starFace = picture(64, (pen) => {
      const fade = pen.createRadialGradient(32, 32, 0, 32, 32, 32);
      fade.addColorStop(0, 'rgba(255,255,230,1)');
      fade.addColorStop(1, 'rgba(255,255,200,0)');
      pen.fillStyle = fade;
      pen.fillRect(30, 0, 4, 64);
      pen.fillRect(0, 30, 64, 4);
      pen.beginPath();
      pen.arc(32, 32, 6, 0, Math.PI * 2);
      pen.fill();
    });
    /** 金貨の札 1 枚。既定では pointer に当てない（光と星は広がるので、隣の点や帯に重ねるのを横取りしないように）。 */
    const coinSprite = (material, hit = false) => {
      const sprite = new THREE.Sprite(new THREE.SpriteMaterial({ transparent: true, depthWrite: false, ...material }));
      if (!hit) sprite.raycast = () => {};
      return sprite;
    };
    const shine = (map, opacity) => coinSprite({ map, opacity, blending: THREE.AdditiveBlending });
    /** 札を大きさ（width × height）にし、置き場から画面の向きに (x, y) だけずらす（どちらから見ても同じ並びになるように）。 */
    const pin = (sprite, width, height, x, y) => {
      sprite.scale.set(width, height, 1);
      sprite.center.set(0.5 - x / width, 0.5 - y / height);
      // 描いている途中（onBeforeRender）に替えるので、自分で行列に移す（移さないと、大きさだけが 1 こま遅れる）。
      sprite.updateMatrixWorld();
    };
    const mostCost = Math.max(...drawn.lanes.map((l) => l.cost ?? 0));

    /** 課題の額の金貨（まわりの光と星も）。above は名の真ん中から金貨の下の端まで、phase は課題ごとにずらす角（みながそろって回らないように）。額が無ければ null。 */
    function coinObject(cost, above, phase) {
      const look = coinLook(cost, mostCost);
      if (!look) return null;
      const { size } = look;
      const middle = above + size / 2;
      const group = new THREE.Group();
      const glow = shine(coinGlow, 0.45);
      pin(glow, size * 2.4, size * 2.4, 0, middle);
      // 光は名の下に描く（上に足すと、稼働中の明るい名が白く飛んで読みにくくなる）。
      glow.renderOrder = -1;
      const coin = coinSprite({ map: coinFace, color: new THREE.Color().setScalar(COIN_SHADE) });
      // 回る金貨の代わりに pointer に当てる、回らない見えない札（横を向いた時も、重ねた説明が消えず、押せるように）。
      const target = coinSprite({ opacity: 0 }, true);
      pin(target, size, size, 0, middle);
      const stars = Array.from({ length: look.stars }, () => shine(starFace, 1));
      /** 時刻（秒）の絵にする。動きを減らす設定なら、金貨は正面のまま、星は半分の大きさのまま。 */
      const pose = (seconds) => {
        const still = calm.matches;
        const turn = still ? 1 : Math.max(COIN_EDGE, Math.abs(Math.cos(seconds * COIN_SPIN + phase)));
        pin(coin, size * turn, size, 0, middle);
        stars.forEach((star, i) => {
          const lit = still ? 0.5 : Math.max(0, Math.sin(seconds * STAR_PULSE + i * 2.1 + phase));
          const width = (3 + size * 0.35) * lit;
          star.visible = width > 0.01;
          if (!star.visible) return;
          const angle = (i / stars.length) * Math.PI * 2 + 0.4;
          pin(star, width, width, Math.cos(angle) * size * 0.85, middle + Math.sin(angle) * size * 0.85);
        });
      };
      pose(performance.now() / 1000);
      // 図を描く輪に乗せる（tab が隠れている間は動かない）。
      coin.onBeforeRender = () => pose(performance.now() / 1000);
      group.add(glow, coin, ...stars, target);
      group.userData.coin = { ...look, middle, coin, starSprites: stars };
      return group;
    }

    function tagObject(n) {
      const group = new THREE.Group();
      const text = new SpriteText(n.key, 11, n.live ? '#d2f5e3' : '#8fb3d6');
      text.backgroundColor = 'rgba(2,3,8,0.7)';
      text.padding = 1;
      text.fontWeight = n.live ? '700' : '400';
      group.add(text);
      const coin = coinObject(n.cost, text.scale.y / 2 + 2, drawn.tags.indexOf(n) * 2.4);
      if (coin) group.add(coin);
      return group;
    }

    /** 役割の形（大きさ r の球と同じほどの大きさ）。 */
    const shapes = {
      sphere: (r) => new THREE.SphereGeometry(r, 14, 10),
      cube: (r) => new THREE.BoxGeometry(r * 1.8, r * 1.8, r * 1.8),
      pyramid: (r) => new THREE.ConeGeometry(r * 1.4, r * 2.6, 3),
      down: (r) => new THREE.ConeGeometry(r * 1.3, r * 2.4, 4).rotateX(Math.PI),
      disc: (r) => new THREE.CylinderGeometry(r * 1.4, r * 1.4, r * 0.7, 6),
      pillar: (r) => new THREE.CylinderGeometry(r * 0.6, r * 0.6, r * 2.8, 8),
      capsule: (r) => new THREE.CapsuleGeometry(r * 0.6, r * 1.8, 4, 8).rotateZ(Math.PI / 2),
      diamond: (r) => new THREE.OctahedronGeometry(r * 1.3),
    };
    const where = new THREE.Vector3();

    function sessionObject(a) {
      const group = new THREE.Group();
      const base = a.live || a.kind === 'human' ? 8 : a.axis ? 6 : 4.5;
      // 軸のセッションは帯を持たないので、期間の額の分だけ点を大きくする。
      const r = base + (a.axis ? axisGrow(a.cost) : 0);
      // 形と角の線と輪を 1 つの塊（body）にし、遠くではこの塊だけを大きくする（名の札は大きくしない）。
      const body = new THREE.Group();
      body.userData.body = true;
      group.add(body);
      // 選んだセッションには、白い輪を 2 つ（どちらから見ても分かるように、向きを替えて）。
      if (a.id === selected) {
        for (const turn of [0, Math.PI / 2]) {
          const ring = new THREE.Mesh(new THREE.TorusGeometry(r * 2.4, 0.7, 8, 40), new THREE.MeshBasicMaterial({ color: SELECTED }));
          ring.rotation.y = turn;
          body.add(ring);
        }
      }
      const role = roleOf(a);
      const color = new THREE.Color(colors[role.key]);
      // 止まったセッションは、古いほど暗く（奥の霧の代わり）。動いているセッションも少し落とし、光の滲みで形が潰れないようにする
      // （動いている印は緑の輪）。
      const age = (answer.window.to - Math.max(a.start, answer.window.from)) / Math.max(answer.window.to - answer.window.from, 1);
      // 額で大きくした点は、大きくした分だけ色を落とす（大きな面が光の滲みで潰れないように）。
      const shade = (a.live ? 0.7 : Math.max(0.3, 0.75 - age * 0.45)) * (base / r);
      const geometry = shapes[role.shape](r);
      const shape = new THREE.Mesh(geometry, new THREE.MeshBasicMaterial({ color: color.multiplyScalar(shade) }));
      shape.userData.shape = role.shape;
      // 動いているセッションの名の字（塊の外。下で作る）と、塊の下の端（倍率 1 の時。形と輪の低い方）。
      let name = null;
      let low = 0;
      // 描くたびに、カメラとの道のりで塊の大きさを決める（カメラの動き・作り直した点のどちらにも効く）。
      // 名の字は大きくせず、塊の下の端が下がった分だけ下げる（大きくした形に隠れないように）。
      shape.onBeforeRender = (_renderer, _scene, camera) => {
        const k = Math.min(GROW, Math.max(1, camera.position.distanceTo(body.getWorldPosition(where)) / NEAR));
        if (body.scale.x === k) return;
        body.scale.setScalar(k);
        body.updateMatrixWorld(true);
        if (name) name.position.y = -(r + 8) - (k - 1) * low;
      };
      body.add(shape);
      if (role.shape !== 'sphere') {
        body.add(new THREE.LineSegments(new THREE.EdgesGeometry(geometry, 20), new THREE.LineBasicMaterial({ color: EDGE, transparent: true, opacity: 0.8 })));
      }
      if (a.live) body.add(new THREE.Mesh(new THREE.TorusGeometry(r * 1.9, 0.6, 8, 40), new THREE.MeshBasicMaterial({ color: LIVE })));
      const box = new THREE.Box3().setFromObject(body);
      low = -box.min.y;
      // effort の点（形と輪の上。塊と一緒に大きくなる）。人には付けない。
      const dots = a.kind === 'human' ? 0 : effortDots(a.effort);
      body.userData.effort = dots;
      if (dots > 0) {
        const mark = new SpriteText('●'.repeat(dots), 2.6, EFFORT_DOT);
        mark.position.y = box.max.y + 3;
        body.add(mark);
      }
      if (a.live) {
        name = new SpriteText(a.name, 9, '#d2f5e3');
        name.fontWeight = '700';
        name.backgroundColor = 'rgba(2,3,8,0.75)';
        name.padding = 1.2;
        name.position.y = -(r + 8);
        group.add(name);
      }
      return group;
    }

    // 筋の案内の線と、セッションごとの帯と、目盛りの輪。案内の線は、絞りで筋のセッションがみな隠れたら隠す（筋の名の札も。nodeVisibility）。
    // 帯は、絞りで隠したセッションの物を隠す。
    const scene = graph.scene();
    /** 奥行きの間（z0 から z1）を、(x, y) を通る細い管にする。 */
    const tubeAt = (x, y, z0, z1, radius, material) => {
      const tube = new THREE.Mesh(new THREE.CylinderGeometry(radius, radius, Math.max(2, z1 - z0), 8, 1, true), material);
      tube.rotation.x = Math.PI / 2;
      tube.position.set(x, y, (z0 + z1) / 2);
      scene.add(tube);
      return tube;
    };
    const tubes = new Map();
    for (const lane of drawn.lanes) {
      const material = new THREE.MeshBasicMaterial({ color: lane.live ? LIVE : LANE, transparent: true, opacity: lane.live ? 0.45 : 0.3 });
      tubes.set(lane.key, tubeAt(lane.x, lane.y, lane.z0, lane.z1, 1, material));
    }
    // 帯（稼働した間ごと）と、帯を額の在る時の境で切った管（parts）。色は役割の色（動いている帯は緑）。太さは、その 1 時間の額。
    const bands = [];
    const parts = [];
    for (const session of sessions) {
      for (const span of session.spans ?? []) {
        const live = span.open && session.live;
        const color = live ? LIVE : colors[roleOf(session).key];
        const opacity = span.inferred ? 0.3 : live ? 0.95 : 0.75;
        const band = { session, span, color: new THREE.Color(color), parts: [] };
        for (const piece of pieces(span, session.spend)) {
          const radius = bandRadius(piece.cost);
          const material = new THREE.MeshBasicMaterial({
            transparent: true,
            color,
            opacity: opacity * (1 - (BAND_FADE * (radius - BAND)) / (BAND_MAX - BAND)),
          });
          const part = tubeAt(session.fx, session.fy, drawn.z(piece.start), drawn.z(piece.end), radius, material);
          part.userData = { session, span, piece, radius };
          band.parts.push(part);
          parts.push(part);
        }
        bands.push(band);
      }
    }
    const ci = ciBands(answer.ci, drawn, scene);
    /** 帯の真ん中（奥行きの間の中ほど）。 */
    const middle = (band) => ({ x: band.session.fx, y: band.session.fy, z: (drawn.z(band.span.start) + drawn.z(band.span.end)) / 2 });
    const tickLabels = [];
    answer.ticks.forEach((ms, i) => {
      const zAt = drawn.z(ms);
      const ring = new THREE.Mesh(new THREE.TorusGeometry(RING, 0.8, 6, 128), new THREE.MeshBasicMaterial({ color: TICK }));
      ring.position.z = zAt;
      scene.add(ring);
      const label = new SpriteText(tickLabel(ms, answer.step, i > 0 ? answer.ticks[i - 1] : undefined), 18, TICK_TEXT);
      // 目盛りの字は、手前の筋の名の札と重ならない高さに（t-ss4n）。
      label.position.set(0, RING + 75, zAt);
      scene.add(label);
      tickLabels.push(label);
    });
    graph.postProcessingComposer().addPass(new UnrealBloomPass(new THREE.Vector2(width(), height()), 0.8, 0.5, 0.35));

    // カメラは横から（筋の並びと奥行きの時刻が見える向き）。後はドラッグで回し、ホイールで寄る。
    graph.cameraPosition({ x: RING * 3.5, y: RING * 0.9, z: -DEPTH * 0.45 }, { x: 0, y: 0, z: -DEPTH * 0.5 }, 0);

    // 数。見えている数は、絞りで隠したセッションを除いて数える。
    const lanesOf = (ids) => new Set(sessions.filter((a) => ids.has(a.id) && a.lane).map((a) => a.lane)).size;
    const at = local(answer.asOf);
    sayCost(answer.cost);
    sayCi(answer.ci, answer.asOf);
    const update = () => {
      const shown = new Set(sessions.filter((a) => !hidden.has(a.id)).map((a) => a.id));
      const edges = drawn.links.filter((l) => shown.has(l.source.id ?? l.source) && shown.has(l.target.id ?? l.target)).length;
      const total = T('network.js.total', { lanes: drawn.lanes.length, sessions: sessions.length, edges: drawn.links.length, at });
      let text = shown.size === sessions.length ? total : T('network.js.shown', { total, lanes: lanesOf(shown), sessions: shown.size, edges });
      if (answer.unplaced > 0) text += T('network.js.unplaced', { count: answer.unplaced });
      if (answer.truncated) text += T('network.js.truncated');
      say(text);
    };
    update();

    controls.hidden = false;
    fillSelect(modelSelect, choices(sessions, 'modelKey'));
    fillSelect(effortSelect, choices(sessions, 'effortKey'));
    const apply = () => {
      hidden.clear();
      for (const a of sessions) {
        const ok = (modelSelect.value === '' || a.modelKey === modelSelect.value) && (effortSelect.value === '' || a.effortKey === effortSelect.value);
        if (!ok) hidden.add(a.id);
      }
      graph.nodeVisibility(graph.nodeVisibility());
      graph.linkVisibility(graph.linkVisibility());
      const lanes = shownLanes();
      for (const [key, tube] of tubes) tube.visible = lanes.has(key);
      for (const part of parts) part.visible = !hidden.has(part.userData.session.id);
      // 課題に結べない CI は、セッションの絞りでは隠さない。
      ci.show((lane) => Boolean(ciCheck?.checked) && (lane === null || lanes.has(lane)));
      update();
    };
    modelSelect.addEventListener('change', apply);
    effortSelect.addEventListener('change', apply);
    ciCheck?.addEventListener('change', apply);
    // browser は、読み直しの時に押した印を戻すことがある。
    if (ciCheck && !ciCheck.checked) apply();

    // 押した点: セッションはそのパネルを、筋の名の札は課題のパネルを、図の横に出す（t-fg7q。課題のやりとりの画面へは、パネルの中の link で行く）。
    drawnWindow = answer.window;
    repaint = () => graph.nodeThreeObject(graph.nodeThreeObject());
    const go = (n) => select(n.kind_ === 'lane' ? { kind: 'task', value: n.key } : { kind: 'session', value: n.id }, true);
    graph.onNodeClick(go);
    // 帯を押すと、そのセッションのパネルを出す（帯は library の点でないので、地を押した時に、重ねている帯を見る）。
    graph.onBackgroundClick(() => {
      if (overBand) go(overBand.userData.session);
    });

    // 重ねた時の説明（字は textContent で置く）。点は library が見る。帯は、点に重ねていない時に、ここで光線を当てて見る。
    let pointer = { x: 0, y: 0 };
    let overNode = null;
    let overBand = null;
    const raycaster = new THREE.Raycaster();
    const show = (lines) => {
      tip.replaceChildren(...lines.map((line) => Object.assign(document.createElement('div'), { textContent: line })));
      tip.hidden = false;
      place();
    };
    /** (x, y) の下の、いちばん手前のセッションの帯（part）と CI の試み（run）。 */
    const hitsAt = (x, y) => {
      const ndc = new THREE.Vector2((x / width()) * 2 - 1, -(y / height()) * 2 + 1);
      raycaster.setFromCamera(ndc, graph.camera());
      return { part: raycaster.intersectObjects(parts.filter((b) => b.visible), false)[0], run: ci.hit(raycaster) };
    };
    /** (x, y) の下の物。CI の線が手前に重なっていても、セッションの帯を先にする（押して開けるのは帯だけなので、CI で塞がない）。 */
    const bandAt = (x, y) => {
      const { part, run } = hitsAt(x, y);
      return part ? { part: part.object } : { attempt: run?.attempt };
    };
    /** 今の pointer の下の帯を見て、説明と pointing を替える（点に重ねている間は、library に任せる）。 */
    const hoverBand = () => {
      const under = bandAt(pointer.x, pointer.y);
      overBand = under.part ?? null;
      container.classList.toggle('pointing', Boolean(overBand));
      if (overBand) show(describeSpan(overBand.userData.session, overBand.userData.span, overBand.userData.piece));
      else if (under.attempt) show(describeCi(under.attempt));
      else tip.hidden = true;
    };
    container.addEventListener('pointermove', (e) => {
      const box = container.getBoundingClientRect();
      pointer = { x: e.clientX - box.left, y: e.clientY - box.top };
      if (!overNode) hoverBand();
      if (!tip.hidden) place();
    });
    // 容れ物の外へ出たら、帯の重ねを消す（速く出ると、外で pointermove が来ないので）。
    container.addEventListener('pointerleave', () => {
      overBand = null;
      if (!overNode) {
        container.classList.remove('pointing');
        tip.hidden = true;
      }
    });
    const place = () => {
      tip.style.left = `${pointer.x + 14}px`;
      tip.style.top = `${pointer.y + 14}px`;
    };
    graph.onNodeHover((n) => {
      overNode = n;
      overBand = null;
      // 点から外れた時は、同じ所に帯があれば、その帯の説明に替える（library の知らせは、pointer が止まった後に来ることがある）。
      if (!n) {
        hoverBand();
        return;
      }
      container.classList.add('pointing');
      show(n.kind_ === 'lane' ? describeLane(n) : describe(n));
    });

    // 大きさの替わり（役割の色は明るい画面と暗い画面で同じなので、塗り直さない）。
    new ResizeObserver(() => graph.width(width()).height(height())).observe(container);

    // 試験と調べ物のため（browser の console から見られる）。
    /** 点の描き方（試験の口 node・sample の答え）。 */
    const looks = (session, object) => {
      const body = object.children.find((c) => c.userData.body);
      const shape = body?.children.find((c) => c.userData.shape);
      if (!shape) return null;
      const role = roleOf(session);
      return {
        role: role.key,
        shape: shape.userData.shape,
        geometry: shape.geometry.type,
        roleColor: colors[role.key],
        color: `#${shape.material.color.getHexString()}`,
        edges: body.children.some((c) => c.isLineSegments),
        scale: body.scale.x,
        // 形の下の端（倍率を掛けた後）と、名の字の上の端（名の字が無ければ null）。どちらも点の中心からの高さ。
        shapeBottom: (shape.geometry.boundingBox ?? (shape.geometry.computeBoundingBox(), shape.geometry.boundingBox)).min.y * body.scale.x,
        labelTop: (() => {
          const name = object.children.find((c) => c.isSprite);
          return name ? name.position.y + name.scale.y / 2 : null;
        })(),
      };
    };
    /** 課題の名の札の物（試験の口 tag・coin の答え）。 */
    const tagOf = (key) => graph.graphData().nodes.find((x) => x.id === `lane:${key}`)?.__threeObj;
    window.callboardNetwork = {
      graph,
      answer,
      lanes: drawn.lanes,
      sessions,
      /** 見えているセッション・筋・線の数。 */
      counts: () => {
        const shown = new Set(sessions.filter((a) => !hidden.has(a.id)).map((a) => a.id));
        return {
          lanes: drawn.lanes.length,
          sessions: sessions.length,
          edges: drawn.links.length,
          visibleSessions: shown.size,
          visibleEdges: drawn.links.filter((l) => shown.has(l.source.id ?? l.source) && shown.has(l.target.id ?? l.target)).length,
        };
      },
      /** セッションごとの帯（セッションの id と、帯の初めと終わり）。 */
      bands: () => bands.map((b) => ({ id: b.session.id, ...b.span, visible: b.parts.every((p) => p.visible) })),
      /** セッションの i 本目の帯の真ん中の、容れ物の中の画面の位置。 */
      bandScreen: (id, i) => {
        const band = bands.filter((b) => b.session.id === id)[i];
        if (!band) return null;
        const at = middle(band);
        return graph.graph2ScreenCoords(at.x, at.y, at.z);
      },
      /** セッションの i 本目の帯に重ねた時の説明の行。 */
      describeBand: (id, i) => {
        const band = bands.filter((b) => b.session.id === id)[i];
        return band ? describeSpan(band.session, band.span) : null;
      },
      /** CI の帯（試みごとの筋・段・説明の行・見えているか・画面の位置）と、置いた mesh の数。 */
      ci: () => ci.placed.map((p) => ({
        run: p.attempt.run,
        lane: p.attempt.lane,
        rail: p.rail,
        lines: describeCi(p.attempt),
        visible: p.group.visible,
        z: (p.z0 + p.z1) / 2,
        screen: graph.graph2ScreenCoords(p.x, p.y, (p.z0 + p.z1) / 2),
      })),
      ciMeshes: () => ci.meshes(),
      /** 容れ物の中の (x, y) で、CI の試みがセッションの帯より手前に重なっていれば、その帯のセッションの id。 */
      ciOver: (x, y) => {
        const { part, run } = hitsAt(x, y);
        return part && run && run.distance < part.distance ? part.object.userData.session.id : null;
      },
      /** 帯を額の在る時の境で切った管（セッションの id・初めと終わり・その 1 時間の額・半径・不透明の度合い・重ねた時の説明の行）。 */
      bandParts: () =>
        parts.map((p) => ({
          id: p.userData.session.id,
          ...p.userData.piece,
          radius: p.userData.radius,
          opacity: p.material.opacity,
          lines: describeSpan(p.userData.session, p.userData.span, p.userData.piece),
        })),
      /** 額と effort の描き方の式（帯の半径・軸の点の半径に足す分・effort の点の数）。額はマイクロドル。 */
      bandRadius,
      axisGrow,
      effortDots,
      /** セッションの点に描いた effort の点の数（点がまだ作られていなければ null）。 */
      dots: (id) => {
        const n = graph.graphData().nodes.find((x) => x.id === id);
        return n?.__threeObj?.children.find((c) => c.userData.body)?.userData.effort ?? null;
      },
      /** 課題の名の札の字（札がまだ作られていなければ null）。 */
      tag: (key) => tagOf(key)?.children.find((c) => c.isSprite)?.text ?? null,
      /** 課題の金貨の径と星の数の式（額・図に出ている課題のうち、いちばん大きい額。マイクロドル）。 */
      coinLook,
      /** 課題の金貨の径と星の数と、今の絵の金貨の幅・星ごとの大きさ（消えている星は 0）。額が無いか、札がまだ作られていなければ null。 */
      coin: (key) => {
        const found = tagOf(key)?.children.find((c) => c.userData.coin)?.userData.coin;
        if (!found) return null;
        const { size, stars, coin, starSprites } = found;
        return { size, stars, width: coin.scale.x, glints: starSprites.map((s) => (s.visible ? s.scale.x : 0)) };
      },
      /** 課題の金貨の、容れ物の中の画面の位置と半径。金貨が無ければ null。 */
      coinScreen: (key) => {
        const object = tagOf(key);
        const found = object?.children.find((c) => c.userData.coin)?.userData.coin;
        if (!found) return null;
        const [right, up] = [0, 1].map((i) => new THREE.Vector3().setFromMatrixColumn(graph.camera().matrixWorld, i));
        const at = object.getWorldPosition(new THREE.Vector3()).addScaledVector(up, found.middle);
        const { x, y } = graph.graph2ScreenCoords(at.x, at.y, at.z);
        at.addScaledVector(right, found.size / 2);
        return { x, y, radius: graph.graph2ScreenCoords(at.x, at.y, at.z).x - x };
      },
      /** 課題の名に重ねた時の説明の行。 */
      describeLane: (key) => {
        const lane = drawn.lanes.find((l) => l.key === key);
        return lane ? describeLane(lane) : null;
      },
      /** セッションの点に重ねた時の説明の行。 */
      describe: (id) => {
        const session = byId.get(id);
        return session ? describe(session) : null;
      },
      /** 点（セッションの id か `lane:<Key>`）の、容れ物の中の画面の位置。 */
      screen: (id) => {
        const n = graph.graphData().nodes.find((x) => x.id === id);
        return n ? graph.graph2ScreenCoords(n.fx, n.fy, n.fz) : null;
      },
      /**
       * セッションの点の描き方: 役割の鍵・形・色（#rrggbb。暗くする前の役割の色と、描いた色）・角の線の有無・形の塊の倍率。
       * 点がまだ作られていなければ null。
       */
      node: (id) => {
        const n = graph.graphData().nodes.find((x) => x.id === id);
        return n?.__threeObj ? looks(n, n.__threeObj) : null;
      },
      /** 役割 role の、筋の上の止まったセッションの点を、図に置かずに作って、node と同じ形で返す（見本に無い役割の形を見る）。 */
      sample: (role) =>
        looks({ role, kind: 'ai' }, sessionObject({ id: 'sample', name: 'sample', kind: 'ai', role, start: answer.window.to, live: false, axis: false })),
      /** 線ごとの色（起こした側・受けた側の id・種類・#rrggbb）。 */
      linkColors: () => {
        const color = graph.linkColor();
        return drawn.links.map((l) => ({
          source: l.source.id ?? l.source,
          target: l.target.id ?? l.target,
          type: l.type,
          color: `#${new THREE.Color(color(l)).getHexString()}`,
        }));
      },
      /** 帯ごとの色（#rrggbb）。 */
      bandColors: () => bands.map((b) => ({ id: b.session.id, color: `#${b.color.getHexString()}` })),
      /** 目盛りの字の高さ（輪の半径からの上げ幅）。 */
      tickLift: () => tickLabels.map((l) => l.position.y - RING),
      /** 役割の鍵ごとの、site.css の色。 */
      roleColors: () => ({ ...colors }),
      /** 選んだセッションの id（無ければ null。課題を選んでいる時も null）。 */
      selected: () => selected,
      /** 選んでいる物（`{ kind, value }`。無ければ null）。 */
      picked: () => picked,
    };
    container.dataset.state = 'ready';
  }

  // 描く library が読めない（配る道の誤り・CSP など）時と、WebGL が無い時は、訳を分けて出す。
  if (!lib) {
    container.hidden = true;
    container.dataset.state = 'error';
    say(T('network.js.nolib'));
    return;
  }
  if (!webgl()) {
    container.hidden = true;
    container.dataset.state = 'nowebgl';
    if (nowebgl) nowebgl.hidden = false;
    return;
  }

  fetch(container.dataset.src, { headers: { accept: 'application/json' } })
    .then(async (response) => {
      const body = (await response.json().catch(() => null)) ?? {};
      if (!response.ok) {
        // 断った訳は message に入る。code（字の鍵）と values があれば、選んだ言語の字で組む（日本語の字は message と同じ）。
        // 無ければ、ページの一覧の上げる道（pages.js）と同じく message・error・状態の字の順。
        const why = body.code ? T(body.code, body.values) : body.message || body.error || response.statusText;
        throw new Error(`${response.status} ${why}`.trim());
      }
      return body;
    })
    .then((answer) => {
      if (answer.sessions.length === 0) {
        container.hidden = true;
        container.dataset.state = 'empty';
        say(T('network.js.empty'));
        return;
      }
      render(answer);
    })
    .catch((e) => {
      container.hidden = true;
      container.dataset.state = 'error';
      say(T('network.js.failed', { why: e.message }));
    });
})();
