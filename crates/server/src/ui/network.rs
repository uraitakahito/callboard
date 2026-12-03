//! 相関図（`GET /graph/network`）と、その script が点と線を引く道（`GET /api/castlist/graph`）。castlist の画面から移した物。
//!
//! script を使う唯一の画面。HTML は枠だけで、点と線は `static/network.js` が、castlist の図の API（GetGraph）を
//! callboard が中継する道から引いて描く（browser は castlist に直には聞かない。CSP の `connect-src 'self'`）。
use std::sync::Arc;

use askama::Template;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, RawQuery, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use time::OffsetDateTime;

use super::i18n::{Text, filters};
use super::network_lanes::{self, Line, Seat};
use super::params::{self, GRAPH_PERIOD, GraphForm, PageError, Pairs, bad_request};
use super::{CSS_HREF, CYTOSCAPE_PATH, NETWORK_JS_HREF, Nav, error_page, render};
use crate::App;
use crate::errors::reply;
use crate::upstream::castlist::ActorSearch;

/// script が点と線を引く道。castlist の `GET /api/graph` を、引数ごと中継する。
pub const DATA_PATH: &str = "/api/castlist/graph";

#[derive(Template)]
#[template(path = "network.html")]
struct NetworkPage<'a> {
    css: &'static str,
    nav: &'a Nav,
    cytoscape: &'static str,
    script: &'static str,
    form: GraphForm,
    quick: Vec<(Text, String)>,
    /// network.js が点と線を引く URL（同じ絞りの [`DATA_PATH`]）。
    data_src: String,
    /// script を切った browser に勧める、同じ絞りのタイムライン。
    timeline: String,
}

/// `GET /graph/network?label=…&from=…&to=…`: 相関図（空の値は付けなかったのと同じ）。
/// ここでは引数を確かめ（誤りは 400 の画面）、同じ絞りの中継の道の URL を `data-src` に置く。castlist には聞かない。
pub async fn network(
    State(app): State<Arc<App>>,
    q: Result<Query<Pairs>, QueryRejection>,
) -> Response {
    match network_page(&app.nav, q) {
        Ok(page) => render(StatusCode::OK, &page),
        Err(PageError(status, message)) => error_page(&app.nav, status, &message),
    }
}

fn network_page(
    nav: &Nav,
    q: Result<Query<Pairs>, QueryRejection>,
) -> Result<NetworkPage<'_>, PageError> {
    let mut pairs = params::pairs(q)?;
    pairs.retain(|(_, v)| !v.is_empty());
    params::period(&mut pairs, GRAPH_PERIOD)?;
    let form = GraphForm::new(&pairs);
    let quick = params::quick_links(
        "/graph/network",
        &pairs,
        GRAPH_PERIOD,
        OffsetDateTime::now_utc(),
    );
    // 確かめた引数を、そのままの順でタイムラインと中継の道の URL に付ける（中継の道には、期間を UTC の字にして）。
    let with = |pairs: &[(String, String)]| match params::query(pairs) {
        q if q.is_empty() => q,
        q => format!("?{q}"),
    };
    let api = params::graph_query(&pairs)?;
    Ok(NetworkPage {
        css: &CSS_HREF,
        nav,
        cytoscape: CYTOSCAPE_PATH,
        script: &NETWORK_JS_HREF,
        data_src: format!("{DATA_PATH}{}", with(&api)),
        timeline: format!("{}{}", nav.timeline, with(&pairs)),
        form,
        quick,
    })
}

/// `GET /api/castlist/graph?…`: castlist の図の点と線（GetGraph）の答えを、そのまま返す。引数は castlist が確かめる。
pub async fn graph(State(app): State<Arc<App>>, RawQuery(query): RawQuery) -> Response {
    app.castlist.graph(query.as_deref()).await
}

// --- 期間の筋（AI-47） ---

/// 相関図の「期間の筋」の材料を引く道（[`lanes`]）。
pub const LANES_PATH: &str = "/api/network/lanes";

/// 期間の筋の引数の名（どれも 1 つだけ）。期間は「稼働した期間」の窓。
const LANES_PARAMS: &[&str] = &["label", "from", "to"];

/// 席を引く 1 頁の数（castlist の上限）と、引く頁の上限。越えたら、そこで止める（答えの `truncated`）。
const LANES_PAGE_SIZE: i32 = 1000;
const LANES_MAX_PAGES: usize = 10;

/// 線を引く窓を、期間の始めより前に延ばす長さ（GetGraph は登録の時刻で絞るので、期間の前に登録された席の線も拾う）。
const LINES_LOOKBACK: time::Duration = time::Duration::days(7);

/// `GET /api/network/lanes?label=…&from=…&to=…`: 期間に稼働した席を、課題ごとの筋と真ん中の軸に分けた物（JSON。
/// 形は [`network_lanes::build`]）。期間を書かなければ直近 24 時間、片方だけなら、もう片方を 24 時間の幅で決める。
/// 引数の誤りは 400、castlist に聞けなければ 503（どちらも `reply` の形。browser が `code` で字を組む）。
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

/// 期間の窓（引数の値は RFC 3339 か、画面の日時の欄の形。[`params::period`] がそろえた物）。
fn lanes_window(
    from: Option<OffsetDateTime>,
    to: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> Result<(OffsetDateTime, OffsetDateTime), PageError> {
    let span = time::Duration::milliseconds(network_lanes::DEFAULT_SPAN_MS);
    let (from, to) = match (from, to) {
        (Some(from), Some(to)) => (from, to),
        (Some(from), None) => (from, now.max(from + span)),
        (None, Some(to)) => (to - span, to),
        (None, None) => (now - span, now),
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
    let mut pairs = params::pairs(q)?;
    pairs.retain(|(_, v)| !v.is_empty());
    params::period(&mut pairs, GRAPH_PERIOD)?;
    let p = params::Params::new(pairs.clone(), LANES_PARAMS, &[])?;
    let label = p.one("label").map(str::to_owned);
    if let Some(label) = &label {
        params::pair("label", label, params::LABEL_SHAPE)?;
    }
    let at = |name: &str| {
        p.one(name).and_then(|v| {
            OffsetDateTime::parse(v, &time::format_description::well_known::Rfc3339).ok()
        })
    };
    let now = OffsetDateTime::now_utc();
    let (from, to) = lanes_window(at("from"), at("to"), now)?;

    let seats = async {
        let mut search = ActorSearch {
            labels: label.iter().cloned().collect(),
            active_from: Some(smithy(from)),
            active_to: Some(smithy(to)),
            sort: "entered".to_owned(),
            order: "asc".to_owned(),
            limit: Some(LANES_PAGE_SIZE),
            ..ActorSearch::default()
        };
        let mut rows = Vec::new();
        let mut as_of = None;
        for _ in 0..LANES_MAX_PAGES {
            let page = app.castlist.actors(&search).await?;
            as_of.get_or_insert(page.as_of);
            rows.extend(page.actors);
            match page.next_token {
                Some(next) => search.after = Some(next),
                None => return Ok((rows, as_of, false)),
            }
        }
        Ok((rows, as_of, true))
    };
    let lines = app
        .castlist
        .graph_of(label.as_deref(), smithy(from - LINES_LOOKBACK), smithy(to));
    let (seats, lines) = tokio::join!(seats, lines);
    let (rows, as_of, truncated) = seats.map_err(|e| params::failed("castlist", e))?;
    let lines = lines.map_err(|e| params::failed("castlist", e))?;

    let seats: Vec<Seat> = rows
        .into_iter()
        .map(|row| Seat {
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
        })
        .collect();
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
    Ok(network_lanes::build(
        &seats,
        &lines,
        (millis(from), millis(to)),
        millis(now),
        as_of.as_ref().map_or(millis(now), smithy_millis),
        truncated,
    ))
}
