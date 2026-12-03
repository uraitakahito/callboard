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

/// `GET /api/network/lanes?label=…&from=…&to=…`: 期間に稼働した席を、課題ごとの筋と真ん中の軸に分けた物（JSON。
/// 形は [`network_lanes::build`]）。期間を書かなければ直近 24 時間。`from` だけなら今まで（24 時間に満たなければ `from` から
/// 24 時間）、`to` だけなら `to` の 24 時間前から。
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
    let (rows, as_of, truncated) = seats.await.map_err(|e| params::failed("castlist", e))?;

    let mut seats: Vec<Seat> = rows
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
    // 線は GetGraph の「登録の窓」で引く。窓の始めは、筋に置く席の最も古い登録（期間より前に登録され、期間の中も動いた席の線も拾う）。
    // 軸の席（長く動く TPM 担当など）と人は数えない（窓が延びすぎないように。軸の席と筋の席の線は、筋の席が窓に入るので拾える）。
    let lines_from = seats
        .iter()
        .filter(|s| matches!(network_lanes::place(s), network_lanes::Place::Lane(_)))
        .map(|s| s.received)
        .min()
        .map_or(from, |ms| {
            OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
                .map_or(from, |t| t.min(from))
        });
    let lines = app
        .castlist
        .graph_of(label.as_deref(), smithy(lines_from), smithy(to))
        .await
        .map_err(|e| params::failed("castlist", e))?;
    // 人の席は、登場の出来事を持たないと稼働の窓に入らない（castlist の決まり）。線の端として GetGraph が返す点から足す。
    // 足すのは、もう一方の端が期間に稼働した席の線を持つ人だけ（期間に誰も起こしていない人は出さない）。
    let known: std::collections::HashSet<String> = seats.iter().map(|s| s.id.clone()).collect();
    let linked: std::collections::HashSet<&str> = lines
        .edges
        .iter()
        .flat_map(|l| {
            [
                known.contains(&l.to).then_some(l.from.as_str()),
                known.contains(&l.from).then_some(l.to.as_str()),
            ]
        })
        .flatten()
        .collect();
    for node in &lines.nodes {
        if node.kind == "human" && !known.contains(&node.id) && linked.contains(node.id.as_str()) {
            seats.push(Seat {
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
    Ok(network_lanes::build(
        &seats,
        &lines,
        (millis(from), millis(to)),
        millis(now),
        as_of.as_ref().map_or(millis(now), smithy_millis),
        truncated,
    ))
}
