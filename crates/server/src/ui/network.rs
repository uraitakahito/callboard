//! 相関図（`GET /graph/network`）と、その script が材料を引く道（`GET /api/network/lanes`）。AI-47 で「期間の筋」の時のトンネル（3D）にした。
//!
//! HTML は枠だけで、絵は `static/network.js` が、束ねた 3D の library（`static/vendor/network3d.min.js`）で描く。材料（課題ごとの筋・
//! 真ん中の軸のセッション・目盛り・線と、CI の記録）は、callboard が castlist と actions-stopwatch から組んで [`LANES_PATH`] で返す
//! （browser は castlist にも actions-stopwatch にも直には聞かない。CSP の `connect-src 'self'`）。期間は「稼働した期間」（既定は直近 24 時間）。
//!
//! 点を押すと、図の横に選んだセッションのパネル（[`super::session_panel`]）を出す（t-q7bu）。頁は `?session=<id>` で
//! パネルごと出し、script は断片の道（[`PANEL_ROUTE`]）からパネルだけを引いて差し替える。
use std::collections::BTreeMap;
use std::sync::Arc;

use askama::Template;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::i18n::{Text, filters};
use super::network_ci::{self, Ci};
use super::network_lanes::{self, Line, Session, Spend};
use super::params::{self, GraphForm, PageError, Pairs, bad_request};
use super::presence::{self, Presence};
use super::session_panel::{self, Hrefs, Loaded, SessionPanel};
use super::session_table::{self, SessionTable, TableForm};
use super::task_panel::{self, TaskPanel};
use super::thread;
use super::time::OFFSET;
use super::usage::{self, MAX_DAYS, Misfit, Read};
use super::usage_summary;
use super::{
    CSS_HREF, NETWORK_JS_HREF, NETWORK3D_CSS_HREF, NETWORK3D_JS_HREF, NavAt, Screen, error_page,
    render,
};
use crate::App;
use crate::errors::reply;
use crate::upstream::actions_stopwatch::Span;
use crate::upstream::castlist::{Cut, SessionEvent, SessionSearch};

/// 下の表を待つ長さ。表は図の脇なので短く待ち、過ぎたら表の所に訳を書く（頁は出す）。パネルを先に待った時は、パネルと合わせて
/// [`crate::upstream::TIMEOUT`] の内に収める（callboard 自身の時間切れ [`crate::REQUEST_TIMEOUT`] より先に頁を返す）。
const TABLE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

/// 相関図の期間の欄（稼働した期間）の名と、見出しの字の鍵（読めない値の 400 の画面に書く）。
const PERIOD: [(&str, &str); 2] = [
    ("from", "network.filters.activeFrom"),
    ("to", "network.filters.activeTo"),
];

#[derive(Template)]
#[template(path = "network.html")]
struct NetworkPage<'a> {
    css: &'static str,
    nav: NavAt<'a>,
    /// 束ねた 3D の library と、その CSS（`?v=` の付いた href）。
    network3d_js: &'static str,
    network3d_css: &'static str,
    script: &'static str,
    form: GraphForm,
    quick: Vec<(Text, String)>,
    /// network.js が材料を引く URL（同じ絞りの [`LANES_PATH`]）。
    data_src: String,
    /// 図の絞りの form が hidden で持ち回す物: 重ねた 2 つ目からの label・表の絞り・選んだセッション（無いセッションは持ち回さない）。
    graph_hidden: Pairs,
    /// label を重ねたか（図は初めの 1 つで絞る、の注を出す）。
    stacked: bool,
    /// 選んだセッションのパネル。
    panel: Option<NetworkPanel>,
    /// 図の下のセッションの表（3D を描けない browser にも読める。同じラベルと同じ「稼働した期間」で絞る）と、その絞りの form。
    table: SessionTable,
    table_form: TableForm,
    /// 表の form が、欄の前に hidden で持つ図のラベル（初めの label。図の form の欄と対で、表の form では書き替えさせない。
    /// 欄より前に置き、送り直した後も初めの label のままにする）。
    table_graph_label: Option<String>,
    /// 表の絞りを消す link（図の絞りと選んだセッションは残す）。
    table_clear: String,
}

/// 相関図のパネル（[`NetworkPage`] の横と、断片の道の答え）。選んだセッションの `panel`・選んだ課題の `task`・出せない訳の `message` の
/// どれか 1 つを出す。
#[derive(Template)]
#[template(path = "network_panel.html")]
struct NetworkPanel {
    /// 選んだ物の引数の名（`session` か `task`）。枠の `data-` 属性の名にもなり、script はそれでパネルの種類を読む。
    kind: &'static str,
    /// セッションの id か、課題の Key（URL の字のまま）。
    id: String,
    /// 閉じる link（今の絞りのままの、パネルの無い相関図）。
    close: String,
    panel: Option<SessionPanel>,
    task: Option<TaskPanel>,
    /// パネルを出せない訳（無いセッション・無い課題・castlist に聞けない・引数の誤り）。
    message: Option<Text>,
}

/// パネルで選んだ物（パネルは 1 つなので、セッションか課題のどちらか）。
#[derive(Clone)]
enum Pick {
    Session(String),
    Task(String),
}

impl Pick {
    /// 相関図の頁の引数（`session=<id>` か `task=<Key>`）。
    fn pair(&self) -> (String, String) {
        match self {
            Pick::Session(id) => ("session".to_owned(), id.clone()),
            Pick::Task(key) => ("task".to_owned(), key.clone()),
        }
    }
}

/// 引いたパネルの答えの status と中身か訳（パネルが在れば 200、無い物は 404、聞けなければ 503）。
fn outcome<T>(loaded: Loaded<T>, not_found: &'static str) -> (StatusCode, Option<T>, Option<Text>) {
    match loaded {
        Loaded::Found(panel) => (StatusCode::OK, Some(*panel), None),
        Loaded::NotFound => (StatusCode::NOT_FOUND, None, Some(Text::new(not_found))),
        Loaded::Unavailable(why) => (StatusCode::SERVICE_UNAVAILABLE, None, Some(why)),
    }
}

impl NetworkPanel {
    fn frame(kind: &'static str, id: &str, pairs: &Pairs) -> Self {
        let close = match params::query(pairs) {
            q if q.is_empty() => "/graph/network".to_owned(),
            q => format!("/graph/network?{q}"),
        };
        Self {
            kind,
            id: id.to_owned(),
            close,
            panel: None,
            task: None,
            message: None,
        }
    }

    /// 引いたセッションのパネルから組む。答えの status も返す（[`outcome`]）。
    fn session(id: &str, pairs: &Pairs, loaded: Loaded) -> (StatusCode, Self) {
        let mut frame = Self::frame("session", id, pairs);
        let (status, panel, message) = outcome(loaded, "profile.notFound");
        frame.panel = panel;
        frame.message = message;
        (status, frame)
    }

    /// 引いた課題のパネルから組む。答えの status も返す（[`outcome`]）。
    fn task(key: &str, pairs: &Pairs, loaded: Loaded<TaskPanel>) -> (StatusCode, Self) {
        let mut frame = Self::frame("task", key, pairs);
        let (status, task, message) = outcome(loaded, "network.panel.taskNotFound");
        frame.task = task;
        frame.message = message;
        (status, frame)
    }
}

/// `GET /graph/network?label=…&from=…&to=…&session=…`: 相関図（空の値は付けなかったのと同じ）。
/// ここでは引数を確かめ（誤りは 400 の画面）、同じ絞りの材料の道の URL を `data-src` に置く。`session` があれば、そのセッションのパネルを
/// castlist から引いて図の横に出す（無いセッション・castlist に聞けない時は、パネルにその訳を書く。頁は 200）。期間を書かずに `session` を
/// 名指した時は、期間をそのセッションから決める（[`session_panel::window`]）。
pub async fn network(
    State(app): State<Arc<App>>,
    q: Result<Query<Pairs>, QueryRejection>,
) -> Response {
    if let Ok(Query(pairs)) = &q
        && let Some(to) =
            params::renamed_link("/graph/network", pairs, OLD_SESSION_PARAM, "session")
    {
        return axum::response::Redirect::permanent(&to).into_response();
    }
    match network_page(&app, q).await {
        Ok(page) => render(StatusCode::OK, &page),
        Err(PageError(status, message)) => error_page(&app.nav, status, &message),
    }
}

/// 相関図の頁の引数の名: 図の絞り（材料の道の引数 [`LANES_PARAMS`]）・選んだセッション（`session`）か課題（`task`）・表の絞り
/// （[`session_table::PARAMS`]。`label` は両方に在る）。`label` だけ重ねて書け、重ねは表だけに効く（図は初めの 1 つで絞る）。
fn page_params() -> Vec<&'static str> {
    let mut names: Vec<&str> = LANES_PARAMS.to_vec();
    names.push("session");
    names.push("task");
    for name in session_table::PARAMS {
        if !names.contains(name) {
            names.push(name);
        }
    }
    names
}

/// 相関図の絞り（label・from・to と、頁では表の絞り）を読んで確かめる（`names` に無い名・2 つ書いた名は 400。`label` は
/// `repeatable` に在れば重ねて書ける）。空の値は付けなかったのと同じ。
fn graph_pairs(
    q: Result<Query<Pairs>, QueryRejection>,
    names: &[&str],
    repeatable: &[&str],
) -> Result<(Pairs, params::Params), PageError> {
    let mut pairs = params::pairs(q)?;
    pairs.retain(|(_, v)| !v.is_empty());
    params::period_named(&mut pairs, PERIOD)?;
    let p = params::Params::new(pairs.clone(), names, repeatable)?;
    for label in p.all("label") {
        params::pair("label", label, params::LABEL_SHAPE)?;
    }
    Ok((pairs, p))
}

/// 図の絞り（初めの `label`・`from`・`to`。並びは元のまま）。材料の道と、図の form の欄に渡す。
fn graph_only(pairs: &Pairs) -> Pairs {
    let mut first = true;
    pairs
        .iter()
        .filter(|(n, _)| match n.as_str() {
            "label" => std::mem::replace(&mut first, false),
            "from" | "to" => true,
            _ => false,
        })
        .cloned()
        .collect()
}

async fn network_page(
    app: &App,
    q: Result<Query<Pairs>, QueryRejection>,
) -> Result<NetworkPage<'_>, PageError> {
    let nav = app.nav.at(Screen::Network);
    let started = tokio::time::Instant::now();
    let (mut pairs, p) = graph_pairs(q, &page_params(), &["label"])?;
    let session = p.one("session").map(str::to_owned);
    // パネルは 1 つ。セッションと課題を両方書いた URL は、セッションのパネルを出し、課題は持ち回さない。
    let task = p
        .one("task")
        .filter(|_| session.is_none())
        .map(str::to_owned);
    // 選んだセッション・課題はパネルのための引数で、絞りでない（材料の道・すぐ選ぶ期間の元の引数には付けず、持ち回す時に足す）。
    pairs.retain(|(n, _)| n != "session" && n != "task");
    // 表の引数を、先に確かめる（誤りは 400 の画面。castlist に聞かない）。期間は、図の期間を後で入れる。
    let mut table_pairs = pairs.clone();
    session_table::defaults(&mut table_pairs);
    let mut search = session_table::search(&params::Params::new(
        table_pairs.clone(),
        &page_params(),
        &["label"],
    )?)?;
    let now = OffsetDateTime::now_utc();
    let mut loaded = match &session {
        Some(id) => Some(session_panel::load(app, id, Hrefs(pairs.clone())).await),
        None => None,
    };
    // 期間を書かずにセッションを名指した時（前のプロフィールの頁 /actors/<id> から送られて来た時）は、期間をそのセッションから決め、
    // 明示して付ける（図・form・閉じる link が同じ窓になる）。パネルが無ければ、ふだんの既定（直近 24 時間）。
    if p.one("from").is_none()
        && p.one("to").is_none()
        && let Some(Loaded::Found(panel)) = &mut loaded
    {
        let (from, to) = session_panel::window(panel.span, now);
        pairs.push(("from".to_owned(), iso_floor(from)));
        pairs.push(("to".to_owned(), iso_ceil(to)));
        panel.hrefs = Hrefs(pairs.clone());
    }
    let names = PERIOD.map(|(name, _)| name);
    // 期間や絞りを替えてもパネルは残す（絞りの form の hidden と、すぐ選ぶ期間の link が session・task を持ち回す）。無いセッション・形の違う
    // Key は持ち回さない（絞りを替えるたびに「見つからない」のパネルが出続けないように。castlist に聞けなかった時は、次に読めるかもしれないので
    // 持ち回す）。
    let kept = match (&loaded, &session, &task) {
        (Some(Loaded::NotFound), _, _) => None,
        (_, Some(id), _) => Some(Pick::Session(id.clone())),
        (_, None, Some(key)) if thread::is_task_key(key) => Some(Pick::Task(key.clone())),
        _ => None,
    };
    // すぐ選ぶ期間: 相関図だけ、頭に「直近 24 時間」（既定の期間）を足す（ほかの 4 つは一覧・使用量と同じ）。表の絞りも残し、次の頁の
    // after は落とす。
    let mut linked = pairs.clone();
    linked.extend(kept.iter().map(Pick::pair));
    let mut quick = vec![params::recent_link(
        "/graph/network",
        &linked,
        names,
        now,
        Text::new("network.quickRange.day"),
        time::Duration::milliseconds(network_lanes::DEFAULT_SPAN_MS),
    )];
    quick.extend(params::quick_links("/graph/network", &linked, names, now));
    let with = |pairs: &[(String, String)]| match params::query(pairs) {
        q if q.is_empty() => q,
        q => format!("?{q}"),
    };
    // 表も図と同じ「稼働した期間」で絞る。効いている期間（書かなければ既定の 24 時間）を、表の中の link（名・次の頁）に明示して
    // 付ける（押した後も、同じ窓の図と表になる）。
    let at = |name: &str| {
        pairs
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, v)| OffsetDateTime::parse(v, &Rfc3339).ok())
    };
    let (from, to) = lanes_window(at("from"), at("to"), now)?;
    let api = |t: OffsetDateTime| {
        aws_smithy_types::DateTime::from_secs_and_nanos(t.unix_timestamp(), t.nanosecond())
    };
    search.active_from = Some(api(from));
    search.active_to = Some(api(to));
    let iso = |t: OffsetDateTime| t.format(&Rfc3339).unwrap_or_default();
    let mut fixed: Pairs = pairs
        .iter()
        .filter(|(n, _)| n != "from" && n != "to")
        .cloned()
        .collect();
    fixed.push(("from".to_owned(), iso(from)));
    fixed.push(("to".to_owned(), iso(to)));
    let mut effective = fixed.clone();
    session_table::defaults(&mut effective);
    effective.extend(kept.iter().map(Pick::pair));
    // 表もパネルも、待つのは上流の待ちの上限（upstream::TIMEOUT）の内（表はさらに TABLE_TIMEOUT まで）。castlist に聞けない・時間内に
    // 答えが無くても、頁は出す（表・パネルの所に訳を書く。図の材料は別の道）。
    let budget = || crate::upstream::TIMEOUT.saturating_sub(started.elapsed());
    let wait = TABLE_TIMEOUT.min(budget());
    let hrefs = Hrefs(fixed);
    let load = session_table::load(
        app,
        &search,
        &effective,
        |q| format!("/graph/network?{q}#sessions"),
        &hrefs,
        now,
    );
    let table = async {
        match tokio::time::timeout(wait, load).await {
            Ok(Ok(table)) => table,
            Ok(Err(e)) => SessionTable::failed(params::failed("castlist", e).1),
            Err(_) => SessionTable::failed(Text::new("network.table.slow")),
        }
    };
    // 課題のパネルは、図と同じ期間と label で引く（期間を書かなければ、既定の直近 24 時間のまま。筋から期間を決めない）。表の窓を
    // 決めないので、表と並べて読む（セッションのパネルは表の窓を決めることがあるので、上で先に読む）。パネルの中のセッションへの link は、
    // 効いている期間を明示して持つ（script の無い時も、押した先の図が同じ窓になる）。
    let label = graph_label(&pairs);
    let task_load = async {
        let key = task.as_deref()?;
        let load = task_panel::load(
            app,
            key,
            label.as_deref(),
            (from, to),
            now,
            Hrefs(hrefs.0.clone()),
        );
        Some(match tokio::time::timeout(budget(), load).await {
            Ok(loaded) => loaded,
            Err(_) => Loaded::Unavailable(Text::new("network.task.slow")),
        })
    };
    let (task_loaded, table) = tokio::join!(task_load, table);
    let panel = match (&session, loaded, &task, task_loaded) {
        (Some(id), Some(loaded), _, _) => Some(NetworkPanel::session(id, &pairs, loaded).1),
        (_, _, Some(key), Some(loaded)) => Some(NetworkPanel::task(key, &pairs, loaded).1),
        _ => None,
    };
    let graph = graph_only(&pairs);
    // 図の form は、図の絞りのほか（重ねた 2 つ目からの label・表の絞り・選んだセッション）を hidden で持つ。表の form は、表の絞りの
    // ほか（期間・選んだセッション）を hidden で持つ。どちらも次の頁の after は落とす。
    let mut graph_hidden = linked.clone();
    if let Some(i) = graph_hidden.iter().position(|(n, _)| n == "label") {
        graph_hidden.remove(i);
    }
    graph_hidden.retain(|(n, _)| !matches!(n.as_str(), "from" | "to" | "after"));
    // 表の form の欄は、2 つ目からの label（初めの 1 つは図の絞りで、hidden で持つ）。
    let mut table_linked = linked.clone();
    let table_graph_label = table_linked
        .iter()
        .position(|(n, _)| n == "label")
        .map(|i| table_linked.remove(i).1);
    let mut clear = graph.clone();
    clear.extend(kept.iter().map(Pick::pair));
    Ok(NetworkPage {
        css: &CSS_HREF,
        nav,
        network3d_js: &NETWORK3D_JS_HREF,
        network3d_css: &NETWORK3D_CSS_HREF,
        script: &NETWORK_JS_HREF,
        data_src: format!("{LANES_PATH}{}", with(&graph)),
        form: GraphForm::new(&graph),
        graph_hidden,
        stacked: p.all("label").nth(1).is_some(),
        quick,
        table_form: TableForm::new(&table_linked),
        table_graph_label,
        table_clear: format!("/graph/network{}#sessions", with(&clear)),
        table,
        panel,
    })
}

/// パネルのセッションから決めた期間の端の字（秒に丸める。始めは切り下げ、終わりは切り上げて、窓を狭めない）。
fn iso_floor(t: OffsetDateTime) -> String {
    t.truncate_to_second()
        .to_offset(OFFSET)
        .format(&Rfc3339)
        .unwrap_or_default()
}

fn iso_ceil(t: OffsetDateTime) -> String {
    let s = t.truncate_to_second();
    let s = if s == t {
        s
    } else {
        s.checked_add(time::Duration::SECOND).unwrap_or(s)
    };
    s.to_offset(OFFSET).format(&Rfc3339).unwrap_or_default()
}

/// 相関図のパネルだけを返す道（network.js が点を押した時に引く）。
pub const PANEL_ROUTE: &str = "/graph/network/session/{id}";

/// 前のパネルの道（5.0.0 まで。t-2gjz で [`PANEL_ROUTE`] に替えた）。[`old_panel`] が今の道へ送る。308 は browser が覚えるので、
/// この道の名は別の物に使い直さない。
pub const OLD_PANEL_ROUTE: &str = "/graph/network/actor/{id}";

/// 選んだセッションの前の引数の名（5.0.0 まで。t-2gjz で `session` に替えた）。相関図の頁（[`network`]）とページの一覧
/// （`/pages/`）は、この名で来たら `session` に替えた URL へ 308 で送る。
pub const OLD_SESSION_PARAM: &str = "actor";

/// `GET /graph/network/actor/{id}`（前のパネルの道）: 今のパネルの道（`/graph/network/session/{id}`）へ 308 で送る。引数は並びを保って
/// 運び、前の名 `actor` は `session` に替える（両方あれば `session` を取る）。読めない引数は落とす（送り先のパネルが残りを確かめる）。
pub async fn old_panel(
    Path(id): Path<String>,
    q: Result<Query<Pairs>, QueryRejection>,
) -> Response {
    let path = format!("/graph/network/session/{}", params::strict(&id));
    let pairs = q.map(|Query(pairs)| pairs).unwrap_or_default();
    let to =
        params::renamed_link(&path, &pairs, OLD_SESSION_PARAM, "session").unwrap_or_else(|| {
            match params::query(&pairs) {
                q if q.is_empty() => path.clone(),
                q => format!("{path}?{q}"),
            }
        });
    axum::response::Redirect::permanent(&to).into_response()
}

/// `GET /graph/network/session/{id}?label=…&from=…&to=…`: 選んだセッションのパネル（HTML の断片 `<aside id="session-panel">`）。引数は、
/// パネルの中の link（ほかのセッション・閉じる）が持ち回す今の図の絞り。パネルが在れば 200、無いセッションは 404、castlist に聞けなければ
/// 503、引数の誤りは 400 で、どれも同じ形の断片に訳を書いて返す（script は status を見ずに差し替える）。
pub async fn panel(
    State(app): State<Arc<App>>,
    Path(id): Path<String>,
    q: Result<Query<Pairs>, QueryRejection>,
) -> Response {
    let (status, panel) = match graph_pairs(q, &page_params(), &["label"]) {
        Ok((pairs, _)) => {
            let loaded = session_panel::load(&app, &id, Hrefs(pairs.clone())).await;
            NetworkPanel::session(&id, &pairs, loaded)
        }
        Err(PageError(status, message)) => {
            let mut panel = NetworkPanel::frame("session", &id, &Pairs::new());
            panel.message = Some(message);
            (status, panel)
        }
    };
    render(status, &panel)
}

/// 相関図の課題のパネルだけを返す道（network.js が課題の名を押した時に引く。t-fg7q）。
pub const TASK_PANEL_ROUTE: &str = "/graph/network/task/{key}";

/// `GET /graph/network/task/{key}?label=…&from=…&to=…`: 選んだ課題のパネル（HTML の断片。枠はセッションのパネルと同じ `<aside id="session-panel">`）。
/// 引数は今の図の絞りで、パネルの筋もその期間と label で組む（期間を書かなければ直近 24 時間）。パネルが在れば 200、形の違う Key は 404、
/// castlist に聞けなければ 503、引数の誤りは 400 で、どれも同じ形の断片に訳を書いて返す（pagetray に聞けないだけなら、パネルは 200 で出す）。
pub async fn task_panel(
    State(app): State<Arc<App>>,
    Path(key): Path<String>,
    q: Result<Query<Pairs>, QueryRejection>,
) -> Response {
    let (status, panel) = match task_window(q) {
        Ok((pairs, window)) => {
            let label = graph_label(&pairs);
            let loaded = task_panel::load(
                &app,
                &key,
                label.as_deref(),
                window,
                OffsetDateTime::now_utc(),
                Hrefs(pairs.clone()),
            )
            .await;
            NetworkPanel::task(&key, &pairs, loaded)
        }
        Err(PageError(status, message)) => {
            let mut panel = NetworkPanel::frame("task", &key, &Pairs::new());
            panel.message = Some(message);
            (status, panel)
        }
    };
    render(status, &panel)
}

/// 課題のパネルの断片の道の引数（頁と同じ名を受け、選んだ物の `session`・`task` は落とす）と、期間。
fn task_window(
    q: Result<Query<Pairs>, QueryRejection>,
) -> Result<(Pairs, (OffsetDateTime, OffsetDateTime)), PageError> {
    let (mut pairs, _) = graph_pairs(q, &page_params(), &["label"])?;
    pairs.retain(|(n, _)| n != "session" && n != "task");
    let at = |name: &str| {
        pairs
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, v)| OffsetDateTime::parse(v, &Rfc3339).ok())
    };
    let window = lanes_window(at("from"), at("to"), OffsetDateTime::now_utc())?;
    Ok((pairs, window))
}

/// 図の label（初めの 1 つ。図は初めの 1 つで絞る）。
fn graph_label(pairs: &Pairs) -> Option<String> {
    pairs
        .iter()
        .find(|(n, _)| n == "label")
        .map(|(_, v)| v.clone())
}

/// `GET /graph/timeline`（前のタイムライン。AI-47 で消した）: 相関図へ 308 で送る。`label`・`from`・`to` はそのまま渡し、ほかの引数は
/// 落とす（台帳・ページ・前の記録に残る link が、相関図で開くように）。期間の意味は「登録した期間」から「稼働した期間」に替わる。
/// 308 は browser が覚えるので、この道の名は別の物に使い直さない。
pub async fn old_timeline(q: Result<Query<Pairs>, QueryRejection>) -> Response {
    // 読めない引数は落とす（送り先の相関図が、残りを確かめる）。
    let kept: Pairs = q
        .map(|Query(pairs)| pairs)
        .unwrap_or_default()
        .into_iter()
        .filter(|(n, _)| matches!(n.as_str(), "label" | "from" | "to"))
        .collect();
    let to = match params::query(&kept) {
        q if q.is_empty() => "/graph/network".to_owned(),
        q => format!("/graph/network?{q}"),
    };
    axum::response::Redirect::permanent(&to).into_response()
}

// --- 前のセッションの頁（t-q7bu の 5.0.0 で消した）。ページ・台帳・前の記録に残る link が開くように、転送は消さずに残す ---
// 308 は browser が覚えるので、`/actors` の道の名は別の物に使い直さない。

/// 前のセッションの一覧の道。
pub const OLD_LIST_PATH: &str = "/actors/";

/// 前の一覧に期間が無い時に、相関図へ明示して付ける期間の日数（絞りの無い一覧の既定と同じ）。
const OLD_LIST_DAYS: i64 = 7;

/// `GET /actors/`・`/actors`（前のセッションの一覧）: 相関図の下の表（`/graph/network?…#sessions`）へ 308 で送る。`label`（重ねも）と
/// 表の絞り・並べ・頁の引数（[`session_table::PARAMS`]）は同じ名で、期間 `active_from`・`active_to` は図の `from`・`to` の名で渡し、
/// ほかの引数と空の値は落とす（値は送り先の相関図が確かめる）。期間が無ければ直近 7 日（今まで）を明示して付ける: 絞りの無い一覧の
/// 既定と同じ組になる（絞りがあって期間の無い一覧は期間を切らなかったが、図は窓が要るので 7 日に縮む。次の頁の `after` は落とす）。
pub async fn old_list(q: Result<Query<Pairs>, QueryRejection>) -> Response {
    let kept: Pairs = q
        .map(|Query(pairs)| pairs)
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .filter_map(|(n, v)| {
            let n = match n.as_str() {
                "active_from" => "from".to_owned(),
                "active_to" => "to".to_owned(),
                name if session_table::PARAMS.contains(&name) => n,
                _ => return None,
            };
            Some((n, v))
        })
        .collect();
    let to = if kept.iter().any(|(n, _)| n == "from" || n == "to") {
        format!("/graph/network?{}#sessions", params::query(&kept))
    } else {
        let (_, link) = params::recent_link(
            "/graph/network",
            &kept,
            PERIOD.map(|(name, _)| name),
            OffsetDateTime::now_utc(),
            Text::plain(""),
            time::Duration::days(OLD_LIST_DAYS),
        );
        format!("{link}#sessions")
    };
    axum::response::Redirect::permanent(&to).into_response()
}

/// `GET /actors/{id}`（前のプロフィール）: そのセッションを選んだ相関図（`/graph/network?session=<id>`）へ 308 で送る。期間は付けない
/// （パネルがそのセッションの期間を決める。[`session_panel::window`]）。形の違う id も送る（相関図のパネルが「見つからない」と書く）。
pub async fn old_profile(Path(id): Path<String>) -> Response {
    let to = format!(
        "/graph/network?{}",
        params::query(&[("session".to_owned(), id)])
    );
    axum::response::Redirect::permanent(&to).into_response()
}

// --- 期間の筋（AI-47） ---

/// 相関図の「期間の筋」の材料を引く道（[`lanes`]）。
pub const LANES_PATH: &str = "/api/network/lanes";

/// 期間の筋の引数の名（どれも 1 つだけ）。期間は「稼働した期間」の窓。
const LANES_PARAMS: &[&str] = &["label", "from", "to"];

/// セッションを引く 1 頁の数（castlist の上限）と、引く頁の上限。越えたら、そこで止める（答えの `truncated`）。
const LANES_PAGE_SIZE: i32 = 1000;
const LANES_MAX_PAGES: usize = 10;

/// `GET /api/network/lanes?label=…&from=…&to=…`: 期間に稼働したセッションを、課題ごとの筋と真ん中の軸に分けた物（JSON。
/// 形は [`network_lanes::build`]。CI の記録は `ci` の欄で、形は [`network_ci::build`]）。期間を書かなければ直近 24 時間。`from` だけなら今まで（24 時間に満たなければ `from` から
/// 24 時間）、`to` だけなら `to` の 24 時間前から。
/// 引数の誤りは 400、castlist に聞けなければ 503（どちらも `reply` の形。browser が `code` で字を組む）。CI の記録を読めなくても 200。
pub async fn lanes(
    State(app): State<Arc<App>>,
    q: Result<Query<Pairs>, QueryRejection>,
) -> Response {
    match lanes_answer(&app, q).await {
        Ok(body) => (
            StatusCode::OK,
            [(axum::http::header::CONTENT_TYPE, "application/json")],
            body.to_string(),
        )
            .into_response(),
        Err(PageError(status, message)) => {
            let kind = if status == StatusCode::BAD_REQUEST {
                "ValidationException"
            } else {
                "Unavailable"
            };
            reply(status, kind, &message)
        }
    }
}

/// 期間の窓（引数の値は RFC 3339 か、画面の日時の欄の形。[`params::period_named`] がそろえた物）。
fn lanes_window(
    from: Option<OffsetDateTime>,
    to: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> Result<(OffsetDateTime, OffsetDateTime), PageError> {
    let span = time::Duration::milliseconds(network_lanes::DEFAULT_SPAN_MS);
    // 足し引きは範囲を確かめる（time は 9999 年を越えると panic し、release は panic = "abort" で process ごと止まる）。
    let range = || bad_request(Text::new("network.errors.range"));
    let (from, to) = match (from, to) {
        (Some(from), Some(to)) => (from, to),
        (Some(from), None) => (from, now.max(from.checked_add(span).ok_or_else(range)?)),
        (None, Some(to)) => (to.checked_sub(span).ok_or_else(range)?, to),
        (None, None) => (now.checked_sub(span).ok_or_else(range)?, now),
    };
    if from >= to {
        return Err(bad_request(Text::new("network.errors.notAfter")));
    }
    Ok((from, to))
}

fn millis(t: OffsetDateTime) -> i64 {
    i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap_or(i64::MAX)
}

fn smithy(t: OffsetDateTime) -> aws_smithy_types::DateTime {
    aws_smithy_types::DateTime::from_millis(millis(t))
}

fn smithy_millis(t: &aws_smithy_types::DateTime) -> i64 {
    t.to_millis().unwrap_or_default()
}

async fn lanes_answer(
    app: &App,
    q: Result<Query<Pairs>, QueryRejection>,
) -> Result<serde_json::Value, PageError> {
    let (_, p) = graph_pairs(q, LANES_PARAMS, &[])?;
    let label = p.one("label").map(str::to_owned);
    let at = |name: &str| {
        p.one(name).and_then(|v| {
            OffsetDateTime::parse(v, &time::format_description::well_known::Rfc3339).ok()
        })
    };
    let now = OffsetDateTime::now_utc();
    let (from, to) = lanes_window(at("from"), at("to"), now)?;

    // 額（使用量）と CI の記録は窓と絞りだけで決まるので、セッションと線を引くのと並べて聞く（待ちは、3 つの読みの最も遅い物）。
    let (drawn, spend, ci) = tokio::join!(
        lanes_drawn(app, label.as_deref(), from, to),
        lanes_spend(app, label.clone(), from, to, now),
        lanes_ci(app, from, to),
    );
    let (sessions, lines, as_of, truncated) = drawn?;
    let window = (millis(from), millis(to));
    let mut answer = network_lanes::build(
        &sessions,
        &lines,
        window,
        millis(now),
        as_of.unwrap_or(millis(now)),
        truncated,
        &spend,
    );
    let ci = network_ci::build(
        &ci,
        window,
        millis(now),
        answer["lanes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|lane| lane["key"].as_str()),
    );
    answer["ci"] = ci;
    Ok(answer)
}

/// 相関図の CI の材料。ラベルの絞りは掛けない（run はラベルを持たない。どの筋に添えるかは [`network_ci::build`] が決める）。
/// 読めない時は、帯を載せず訳だけを返す（図は出す）。
async fn lanes_ci(app: &App, from: OffsetDateTime, to: OffsetDateTime) -> Ci {
    let Some(stopwatch) = &app.actions_stopwatch else {
        return Ci::Unset;
    };
    let reading = match stopwatch.read(smithy(from), smithy(to)).await {
        Ok(reading) => reading,
        Err(why) => {
            return Ci::Unreadable(note(
                Text::new("network.ciNote.unreadable").with_text("why", &why),
            ));
        }
    };
    let state = match reading.state.state() {
        "running" => network_ci::State::Running,
        "waiting" => network_ci::State::Waiting,
        // 知らない語は、動いていると言い切れないので、止まっているとして扱う。
        _ => network_ci::State::Stopped,
    };
    let at = |t: &Option<aws_smithy_types::DateTime>| t.as_ref().map(smithy_millis);
    let spans = |spans: &[Span]| {
        spans
            .iter()
            .map(|s| (smithy_millis(&s.start), at(&s.end)))
            .collect()
    };
    Ci::Read(network_ci::Record {
        state,
        state_since: at(&reading.state.since),
        resumes: at(&reading.state.resumes_at),
        // 記録の始まりが無いのは、測っていない repo（1 度だけ取って残した物）。一覧を取らないので、どこまで届いているかが無い。
        repos: reading
            .repos
            .iter()
            .filter(|repo| repo.recorded_since.is_some())
            .map(|repo| {
                let listing = reading.state.repos.iter().find(|l| l.name == repo.name);
                network_ci::Repo {
                    name: repo.name.clone(),
                    until: listing.and_then(|l| at(&l.listed_at)),
                    since: at(&repo.recorded_since),
                    failures: listing.map_or(0, |l| l.failures),
                }
            })
            .collect(),
        attempts: reading
            .timelines
            .iter()
            .map(|t| network_ci::Attempt {
                repo: t.repo.clone(),
                run: t.run_id,
                number: t.attempt,
                workflow: t.workflow.clone(),
                event: t.event.clone(),
                branch: t.branch.clone(),
                title: t.commit_title.clone(),
                status: t.status.clone(),
                conclusion: t.conclusion.clone(),
                url: t.url.clone(),
                started: smithy_millis(&t.started_at),
                ended: at(&t.ended_at),
                hit_time_limit: t.hit_time_limit,
                jobs_known: t.jobs_known,
                seen: smithy_millis(&t.seen_at),
                waiting: spans(&t.waiting),
                running: spans(&t.running),
            })
            .collect(),
        truncated: reading.truncated,
    })
}

/// 材料の一部を出せない訳（browser が `code` で字を組む）。
fn note(text: Text) -> serde_json::Value {
    serde_json::json!({
        "message": text.to_string(),
        "code": text.key(),
        "values": text.values(),
    })
}

/// 相関図の額の材料: 期間を時の境に揃え（[`usage::align`]。一覧の額の列と同じ）、使用量を 1 度読む。待つ長さは castlist の口の期限の
/// まま（使用量の読みは、全部の頁の期限をその少し前に置き、過ぎたら「途中まで」を返す。外から短く切ると、それも捨てる）。
/// 出せない時は、額を載せず訳だけを返す（図は出す）。
async fn lanes_spend(
    app: &App,
    label: Option<String>,
    from: OffsetDateTime,
    to: OffsetDateTime,
    now: OffsetDateTime,
) -> Spend {
    let note = |text: Text| Some(note(text));
    let window = match usage::align(Some(from), Some(to), now) {
        Ok(window) => window,
        Err(Misfit::TooLong) => {
            return Spend {
                note: note(Text::new("network.costNote.tooLong").with_num("days", MAX_DAYS)),
                ..Spend::default()
            };
        }
        // 始めが終わりより前なのは、窓を決める時に確かめてある。
        Err(Misfit::NotAfter | Misfit::StartsLater) => return Spend::default(),
    };
    let shown = Some((millis(window.0), millis(window.1)));
    let (hours, note) = match usage::read(app, window, label.into_iter().collect(), None).await {
        Read::Rows(rows) => (
            usage_summary::cost_by_hour(&rows)
                .into_iter()
                .map(|(id, hours)| {
                    let hours = hours.into_iter().map(|(hour, cost)| (hour * 1000, cost));
                    (id, hours.collect())
                })
                .collect(),
            None,
        ),
        // 待つ長さは渡していないので、時間切れは castlist の口の締め（全部の頁を待つ時間）で来る。
        Read::Slow | Read::Cut(Cut::Time) => {
            (BTreeMap::new(), note(Text::new("network.costNote.slow")))
        }
        Read::Cut(Cut::Pages) => (BTreeMap::new(), note(Text::new("network.costNote.tooMany"))),
        Read::Unreadable(why) => (
            BTreeMap::new(),
            note(Text::new("network.costNote.unreadable").with_text("why", &why)),
        ),
    };
    Spend {
        window: shown,
        hours,
        note,
    }
}

/// 相関図に描くセッションと線（と、castlist の時点・読み切れなかったか）。
async fn lanes_drawn(
    app: &App,
    label: Option<&str>,
    from: OffsetDateTime,
    to: OffsetDateTime,
) -> Result<(Vec<Session>, Vec<Line>, Option<i64>, bool), PageError> {
    let (mut sessions, as_of, truncated) = read_sessions(app, label, from, to)
        .await
        .map_err(|e| params::failed("castlist", e))?;
    // 線と出来事は GetTimeline の「登録の窓」で引く。窓の始めは、筋に置くセッションの最も古い登録（期間より前に登録され、期間の中も動いた
    // セッションの線と出来事も拾う）。ただし期間の始めの 7 日前より前にしない（GetTimeline は頁を分けないので、窓に登録される組が延びない
    // ように。答えの大きさは、点のセッションの出来事の全部でも決まるので、長く動く軸のセッションが点に入れば、その歴史の分は延びる）。
    // 軸のセッション（長く動く TPM メンバーなど）と人は数えない（軸のセッションと筋のセッションの線は、筋のセッションが窓に入るので拾える）。
    let lines_from = network_lanes::events_from(
        sessions
            .iter()
            .filter(|s| matches!(network_lanes::place(s), network_lanes::Place::Lane(_)))
            .map(|s| s.received)
            .min(),
        millis(from),
    );
    let lines = app
        .castlist
        .timeline_of(
            label,
            aws_smithy_types::DateTime::from_millis(lines_from),
            smithy(to),
        )
        .await
        .map_err(|e| params::failed("castlist", e))?;
    // セッションごとの帯の出来事（受けた順）。GetTimeline の出来事は、点のセッション（窓に登録された組と、組に触れる線の向こうの端）の
    // 出来事の全部（窓で切られない）なので、点に在るセッションには、みな与える。点に無いセッション（窓の始めより前に登録され、窓の中のセッションと線で
    // 結ばれないセッション）は出来事が無く、帯は最初の登場から最後の退場までの 1 本。
    let mut events: std::collections::HashMap<&str, Vec<(i64, Presence)>> =
        std::collections::HashMap::new();
    for SessionEvent {
        session_id,
        event: e,
    } in &lines.events
    {
        if let Some(p) = presence::of_event(&e.r#type, e.inferred) {
            events
                .entry(session_id.as_str())
                .or_default()
                .push((smithy_millis(&e.received_at), p));
        }
    }
    for session in &mut sessions {
        if let Some(p) = events.remove(session.id.as_str()) {
            session.presence = p;
        }
    }
    // 人のセッションは、登場の出来事を持たないと稼働の窓に入らない（castlist の決まり）。線の端として GetTimeline が返す点から足す
    // （期間に稼働したセッションと線で結ばれた人だけを残すのは、[`network_lanes::build`]）。
    let known: std::collections::HashSet<String> = sessions.iter().map(|s| s.id.clone()).collect();
    for node in &lines.nodes {
        if node.kind == "human" && !known.contains(&node.id) {
            sessions.push(Session {
                id: node.id.clone(),
                name: node.name.clone(),
                kind: node.kind.clone(),
                labels: std::collections::HashMap::new(),
                model: node.current_settings.as_ref().map(|s| s.model.clone()),
                effort: node.current_settings.as_ref().map(|s| s.effort.clone()),
                present: node.state.present,
                inferred: node.state.inferred,
                received: smithy_millis(&node.received_at),
                entered: node.state.entered_at.as_ref().map(smithy_millis),
                exited: node.state.exited_at.as_ref().map(smithy_millis),
                presence: Vec::new(),
            });
        }
    }
    let lines: Vec<Line> = lines
        .edges
        .into_iter()
        .map(|l| Line {
            id: l.id,
            kind: l.r#type,
            from: l.from,
            to: l.to,
        })
        .collect();
    Ok((sessions, lines, as_of, truncated))
}

/// 期間に稼働したセッション（castlist の `ListSessions` を稼働の窓で、最初の登場の順に [`LANES_MAX_PAGES`] 頁まで）。返すのは、セッション
/// （出来事は持たない）・castlist の時点（ミリ秒）・読み切れなかったか。相関図の材料と課題のパネル（[`super::task_panel`]）が同じ読みを使う。
pub(super) async fn read_sessions(
    app: &App,
    label: Option<&str>,
    from: OffsetDateTime,
    to: OffsetDateTime,
) -> Result<(Vec<Session>, Option<i64>, bool), crate::upstream::Failure> {
    let mut search = SessionSearch {
        labels: label.iter().map(|l| (*l).to_owned()).collect(),
        active_from: Some(smithy(from)),
        active_to: Some(smithy(to)),
        sort: "entered".to_owned(),
        order: "asc".to_owned(),
        limit: Some(LANES_PAGE_SIZE),
        ..SessionSearch::default()
    };
    let mut rows = Vec::new();
    let mut as_of = None;
    let mut truncated = true;
    for _ in 0..LANES_MAX_PAGES {
        let page = app.castlist.sessions(&search).await?;
        as_of.get_or_insert(page.as_of);
        rows.extend(page.sessions);
        match page.next_token {
            Some(next) => search.after = Some(next),
            None => {
                truncated = false;
                break;
            }
        }
    }
    let sessions = rows
        .into_iter()
        .map(|row| Session {
            id: row.id,
            name: row.name,
            kind: row.kind,
            labels: row.labels,
            model: row.model,
            effort: row.effort,
            present: row.present,
            inferred: row.inferred,
            received: smithy_millis(&row.received_at),
            entered: row.first_entered_at.as_ref().map(smithy_millis),
            exited: row.last_exited_at.as_ref().map(smithy_millis),
            presence: Vec::new(),
        })
        .collect();
    Ok((sessions, as_of.as_ref().map(smithy_millis), truncated))
}
