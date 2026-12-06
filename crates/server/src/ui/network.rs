//! 相関図（`GET /graph/network`）と、その script が材料を引く道（`GET /api/network/lanes`）。AI-47 で「期間の筋」の時のトンネル（3D）にした。
//!
//! HTML は枠だけで、絵は `static/network.js` が、束ねた 3D の library（`static/vendor/network3d.min.js`）で描く。材料（課題ごとの筋・
//! 真ん中の軸のアクター・目盛り・線）は、callboard が castlist から組んで [`LANES_PATH`] で返す（browser は castlist に直には聞かない。
//! CSP の `connect-src 'self'`）。期間は「稼働した期間」（既定は直近 24 時間）。
use std::sync::Arc;

use askama::Template;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::i18n::{Text, filters};
use super::network_lanes::{self, Line, Seat};
use super::params::{self, GraphForm, PageError, Pairs, bad_request};
use super::presence::{self, Presence};
use super::{
    CSS_HREF, NETWORK_JS_HREF, NETWORK3D_CSS_HREF, NETWORK3D_JS_HREF, Nav, error_page, render,
};
use crate::App;
use crate::errors::reply;
use crate::upstream::castlist::ActorSearch;

/// 相関図の期間の欄（稼働した期間）の名と、見出しの字の鍵（読めない値の 400 の画面に書く）。
const PERIOD: [(&str, &str); 2] = [
    ("from", "network.filters.activeFrom"),
    ("to", "network.filters.activeTo"),
];

#[derive(Template)]
#[template(path = "network.html")]
struct NetworkPage<'a> {
    css: &'static str,
    nav: &'a Nav,
    /// 束ねた 3D の library と、その CSS（`?v=` の付いた href）。
    network3d_js: &'static str,
    network3d_css: &'static str,
    script: &'static str,
    form: GraphForm,
    quick: Vec<(Text, String)>,
    /// network.js が材料を引く URL（同じ絞りの [`LANES_PATH`]）。
    data_src: String,
    /// 3D を描けない browser（script を切った・WebGL が無い）に勧める、同じラベルと同じ「稼働した期間」で絞ったアクターの一覧。
    actors: String,
}

/// `GET /graph/network?label=…&from=…&to=…`: 相関図（空の値は付けなかったのと同じ）。
/// ここでは引数を確かめ（誤りは 400 の画面）、同じ絞りの材料の道の URL を `data-src` に置く。castlist には聞かない。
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
    params::period_named(&mut pairs, PERIOD)?;
    let p = params::Params::new(pairs.clone(), LANES_PARAMS, &[])?;
    if let Some(label) = p.one("label") {
        params::pair("label", label, params::LABEL_SHAPE)?;
    }
    let now = OffsetDateTime::now_utc();
    let names = PERIOD.map(|(name, _)| name);
    // すぐ選ぶ期間: 相関図だけ、頭に「直近 24 時間」（既定の期間）を足す（ほかの 4 つは一覧・使用量と同じ）。
    let mut quick = vec![params::recent_link(
        "/graph/network",
        &pairs,
        names,
        now,
        Text::new("network.quickRange.day"),
        time::Duration::milliseconds(network_lanes::DEFAULT_SPAN_MS),
    )];
    quick.extend(params::quick_links("/graph/network", &pairs, names, now));
    let with = |pairs: &[(String, String)]| match params::query(pairs) {
        q if q.is_empty() => q,
        q => format!("?{q}"),
    };
    // 描けない時の行き先のアクターの一覧も稼働の窓で絞るので、相関図と同じ組のアクターが出る。効いている期間（書かなければ既定の
    // 24 時間）を明示して付ける。
    let at = |name: &str| {
        p.one(name)
            .and_then(|v| OffsetDateTime::parse(v, &Rfc3339).ok())
    };
    let (from, to) = lanes_window(at("from"), at("to"), now)?;
    let iso = |t: OffsetDateTime| t.format(&Rfc3339).unwrap_or_default();
    let mut actors: Pairs = pairs
        .iter()
        .filter(|(n, _)| n == "label")
        .cloned()
        .collect();
    actors.push(("active_from".to_owned(), iso(from)));
    actors.push(("active_to".to_owned(), iso(to)));
    Ok(NetworkPage {
        css: &CSS_HREF,
        nav,
        network3d_js: &NETWORK3D_JS_HREF,
        network3d_css: &NETWORK3D_CSS_HREF,
        script: &NETWORK_JS_HREF,
        data_src: format!("{LANES_PATH}{}", with(&pairs)),
        actors: format!("{}{}", nav.actors, with(&actors)),
        form: GraphForm::new(&pairs),
        quick,
    })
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

// --- 期間の筋（AI-47） ---

/// 相関図の「期間の筋」の材料を引く道（[`lanes`]）。
pub const LANES_PATH: &str = "/api/network/lanes";

/// 期間の筋の引数の名（どれも 1 つだけ）。期間は「稼働した期間」の窓。
const LANES_PARAMS: &[&str] = &["label", "from", "to"];

/// アクターを引く 1 頁の数（castlist の上限）と、引く頁の上限。越えたら、そこで止める（答えの `truncated`）。
const LANES_PAGE_SIZE: i32 = 1000;
const LANES_MAX_PAGES: usize = 10;

/// `GET /api/network/lanes?label=…&from=…&to=…`: 期間に稼働したアクターを、課題ごとの筋と真ん中の軸に分けた物（JSON。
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
    params::period_named(&mut pairs, PERIOD)?;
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
            presence: Vec::new(),
        })
        .collect();
    // 線と出来事は GetTimeline の「登録の窓」で引く。窓の始めは、筋に置くアクターの最も古い登録（期間より前に登録され、期間の中も動いた
    // アクターの線と出来事も拾う）。ただし期間の始めの 7 日前より前にしない（GetTimeline は頁を分けないので、窓に登録される組が延びない
    // ように。答えの大きさは、点のアクターの出来事の全部でも決まるので、長く動く軸のアクターが点に入れば、その歴史の分は延びる）。
    // 軸のアクター（長く動く TPM 担当など）と人は数えない（軸のアクターと筋のアクターの線は、筋のアクターが窓に入るので拾える）。
    let lines_from = network_lanes::events_from(
        seats
            .iter()
            .filter(|s| matches!(network_lanes::place(s), network_lanes::Place::Lane(_)))
            .map(|s| s.received)
            .min(),
        millis(from),
    );
    let lines = app
        .castlist
        .timeline_of(
            label.as_deref(),
            aws_smithy_types::DateTime::from_millis(lines_from),
            smithy(to),
        )
        .await
        .map_err(|e| params::failed("castlist", e))?;
    // アクターごとの帯の出来事（受けた順）。GetTimeline の出来事は、点のアクター（窓に登録された組と、組に触れる線の向こうの端）の
    // 出来事の全部（窓で切られない）なので、点に在るアクターには、みな与える。点に無いアクター（窓の始めより前に登録され、窓の中のアクターと線で
    // 結ばれないアクター）は出来事が無く、帯は最初の登場から最後の退場までの 1 本。
    let mut events: std::collections::HashMap<&str, Vec<(i64, Presence)>> =
        std::collections::HashMap::new();
    for e in &lines.events {
        if let Some(p) = presence::of_event(&e.r#type, e.inferred) {
            events
                .entry(e.actor_id.as_str())
                .or_default()
                .push((smithy_millis(&e.received_at), p));
        }
    }
    for seat in &mut seats {
        if let Some(p) = events.remove(seat.id.as_str()) {
            seat.presence = p;
        }
    }
    // 人のアクターは、登場の出来事を持たないと稼働の窓に入らない（castlist の決まり）。線の端として GetTimeline が返す点から足す
    // （期間に稼働したアクターと線で結ばれた人だけを残すのは、[`network_lanes::build`]）。
    let known: std::collections::HashSet<String> = seats.iter().map(|s| s.id.clone()).collect();
    for node in &lines.nodes {
        if node.kind == "human" && !known.contains(&node.id) {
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
    Ok(network_lanes::build(
        &seats,
        &lines,
        (millis(from), millis(to)),
        millis(now),
        as_of.as_ref().map_or(millis(now), smithy_millis),
        truncated,
    ))
}
