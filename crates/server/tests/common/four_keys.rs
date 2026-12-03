//! 偽の four-keys の答え（4 つの数・変更・開いた障害・記し忘れの候補・repo と取り込みの今）。形は four-keys の API（restJson1。
//! 欄は camelCase）の答えと同じ。GetMetrics の週は、問いの `from` から 4 週を作る（窓は、今の時刻から callboard が決めるので）。
//!
//! 見本（repo 2 つ。週は窓の初めから W0〜W3）:
//!
//! | repo | 既定のデプロイ | 記した物だけ | 障害（うち推し量り） |
//! |---|---|---|---|
//! | roster | 10・20・30・5 | 同じ | 0 |
//! | pagetray | 3・4・0・2 | 1・4・0・2 | 1(1)・2(0)・0・1(1)（記した物だけは 0・2・0・0） |
use axum::Router;
use axum::extract::{Path, RawQuery};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::json as answer;

pub const ROSTER: &str = "uraitakahito/roster";
pub const PAGETRAY: &str = "uraitakahito/pagetray";

/// 1 週（秒）。
const WEEK: i64 = 7 * 86_400;

/// 今の窓（callboard と同じ決め方: 今の週の月曜 0 時 UTC から 3 週前〜次の月曜 0 時）。
pub fn window_now() -> (OffsetDateTime, OffsetDateTime) {
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let monday = (now - 4 * 86_400).div_euclid(WEEK) * WEEK + 4 * 86_400;
    (
        OffsetDateTime::from_unix_timestamp(monday - 3 * WEEK).unwrap(),
        OffsetDateTime::from_unix_timestamp(monday + WEEK).unwrap(),
    )
}

/// RFC 3339 の字（秒まで）。
pub fn iso(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap()
}

/// 問いの引数（名と値。`%3A` などは戻す）。
pub fn query(raw: Option<&str>) -> Vec<(String, String)> {
    raw.unwrap_or_default()
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (name, value) = p.split_once('=').unwrap_or((p, ""));
            (name.to_owned(), decode(value))
        })
        .collect()
}

fn decode(value: &str) -> String {
    let mut out = Vec::new();
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(&value[i + 1..i + 3], 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

fn numbers(deployments: i64, failed: i64, inferred: i64) -> Value {
    json!({
        "deployments": deployments,
        "failedDeployments": failed,
        "inferredFailedDeployments": inferred,
        "changes": 0,
        "recoveries": 0,
    })
}

/// repo 1 つの答え。`weeks` は (デプロイ, 障害, 推し量りの障害)。
fn repo(name: &str, from: OffsetDateTime, weeks: [(i64, i64, i64); 4], total: Value) -> Value {
    let weeks: Vec<Value> = weeks
        .iter()
        .zip(0i64..)
        .map(|((d, f, i), n)| {
            let monday = from + time::Duration::seconds(n * WEEK);
            let (year, week, _) = monday.to_iso_week_date();
            json!({
                "week": format!("{year}-W{week:02}"),
                "monday": format!("{:04}-{:02}-{:02}", monday.year(), u8::from(monday.month()), monday.day()),
                "numbers": numbers(*d, *f, *i),
            })
        })
        .collect();
    json!({"repo": name, "deployFrom": "container", "weeks": weeks, "total": total, "levels": {"deploymentFrequency": "elite", "leadTime": "high", "changeFailureRate": "low"}})
}

/// GetMetrics の答え（`recordedOnly=true` なら記した物だけ）。
pub fn metrics(from: OffsetDateTime, to: OffsetDateTime, recorded: bool) -> Value {
    let mut roster_total = numbers(65, 0, 0);
    roster_total["leadTimeMedianHours"] = json!(0.1);
    let (pagetray_weeks, pagetray_total) = if recorded {
        (
            [(1, 0, 0), (4, 2, 0), (0, 0, 0), (2, 0, 0)],
            numbers(7, 2, 0),
        )
    } else {
        (
            [(3, 1, 1), (4, 2, 0), (0, 0, 0), (2, 1, 1)],
            numbers(9, 4, 2),
        )
    };
    let mut pagetray_total = pagetray_total;
    pagetray_total["leadTimeMedianHours"] = json!(5.94);
    pagetray_total["recoveries"] = json!(1);
    pagetray_total["recoveryMedianHours"] = json!(2.5);
    json!({
        "from": iso(from),
        "to": iso(to),
        "repos": [
            repo(ROSTER, from, [(10, 0, 0), (20, 0, 0), (30, 0, 0), (5, 0, 0)], roster_total),
            repo(PAGETRAY, from, pagetray_weeks, pagetray_total),
        ],
    })
}

fn change(number: i64, deployed: Option<OffsetDateTime>, hours: Option<f64>, bot: bool) -> Value {
    let mut c = json!({
        "repo": ROSTER, "number": number, "title": format!("変更 {number}"), "author": "a", "isBot": bot,
        "createdAt": "2026-11-01T00:00:00Z", "mergedAt": "2026-11-01T00:00:00Z",
        "mergeSha": "0123456789abcdef0123456789abcdef01234567",
    });
    if let Some(at) = deployed {
        c["deployedAt"] = json!(iso(at));
    }
    if let Some(h) = hours {
        c["leadTimeHours"] = json!(h);
    }
    c
}

/// ListChanges の答え: W0 に 2.0 時間、W1 に 4.0 と 6.0 時間（中央 5.0）と bot の 100 時間、デプロイ前の変更。
pub fn changes(from: OffsetDateTime) -> Value {
    let at =
        |week: i64, hours: i64| Some(from + time::Duration::seconds(week * WEEK + hours * 3600));
    json!({"changes": [
        change(1, at(0, 1), Some(2.0), false),
        change(2, at(1, 1), Some(4.0), false),
        change(3, at(1, 2), Some(6.0), false),
        change(4, at(1, 3), Some(100.0), true),
        change(5, None, None, false),
    ]})
}

/// 開いた障害 1 つ（題に HTML の字）。
pub fn incidents() -> Value {
    json!({"incidents": [{
        "number": 3, "repo": PAGETRAY, "title": "<b>壊れた</b> 版", "startedAt": "2026-12-02T00:00:00Z",
    }]})
}

/// 記し忘れの候補 1 つ。
pub fn gaps() -> Value {
    json!({"gaps": [{
        "repo": "uraitakahito/callboard", "kind": "fix-without-incident", "at": "2026-12-03T20:55:59.666Z",
        "deploymentId": "roster:2026-12-03T20:55:59.666Z:callboard", "what": "v3.0.1", "previousVersion": "v3.0.0",
    }]})
}

/// 測る repo。
pub fn repos() -> Value {
    json!({"repos": [
        {"name": ROSTER, "deployFrom": "merge", "updatedAt": "2026-12-03T19:42:37.726Z"},
        {"name": PAGETRAY, "deployFrom": "container", "image": "ghcr.io/uraitakahito/pagetray", "updatedAt": "2026-12-03T19:42:37.687Z"},
    ]})
}

/// repo の取り込みの今（roster は 20:35:28、pagetray は 20:35:02。commits の回は見ない）。
pub fn sync_state(name: &str) -> Value {
    let finished = if name == "roster" {
        "2026-12-03T20:35:28.386Z"
    } else {
        "2026-12-03T20:35:02.197Z"
    };
    json!({"runs": [
        {"kind": "changes", "startedAt": "2026-12-03T20:34:54.483Z", "finishedAt": finished, "summary": "3 件"},
        {"kind": "commits", "startedAt": "2026-12-01T00:00:00Z", "finishedAt": "2026-12-01T00:00:01Z", "summary": "x"},
    ]})
}

fn time_of(query: &[(String, String)], name: &str) -> OffsetDateTime {
    let value = query
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
        .unwrap_or_else(|| panic!("{name} が無い"));
    OffsetDateTime::parse(value, &Rfc3339).unwrap()
}

/// GetMetrics の道（[`metrics`] の答え）。
async fn get_metrics(RawQuery(raw): RawQuery) -> Response {
    let q = query(raw.as_deref());
    let recorded = q.iter().any(|(n, v)| n == "recordedOnly" && v == "true");
    answer(
        StatusCode::OK,
        &metrics(time_of(&q, "from"), time_of(&q, "to"), recorded).to_string(),
    )
}

/// GetMetrics のほかの、Four Keys の頁が読む道。
fn others() -> Router {
    super::four_keys_routes()
        .route(
            "/api/changes",
            get(|RawQuery(raw): RawQuery| async move {
                let q = query(raw.as_deref());
                answer(StatusCode::OK, &changes(time_of(&q, "from")).to_string())
            }),
        )
        .route(
            "/api/incidents",
            get(|| async { answer(StatusCode::OK, &incidents().to_string()) }),
        )
        .route(
            "/api/gaps",
            get(|| async { answer(StatusCode::OK, &gaps().to_string()) }),
        )
        .route(
            "/api/repos",
            get(|| async { answer(StatusCode::OK, &repos().to_string()) }),
        )
        .route(
            "/api/repos/{owner}/{name}/sync-state",
            get(|Path((_, name)): Path<(String, String)>| async move {
                answer(StatusCode::OK, &sync_state(&name).to_string())
            }),
        )
}

/// 生きている偽の four-keys（版 0.1.1）の、Four Keys の頁が読む道のみな。
pub fn routes() -> Router {
    others().route("/api/metrics", get(get_metrics))
}

/// [`routes`] と同じだが、GetMetrics が引数を断る（400 `ValidationException`。four-keys の client の誤りの型には無い）。
pub fn routes_rejecting_metrics() -> Router {
    others().route(
        "/api/metrics",
        get(|| async {
            let mut response = answer(
                StatusCode::BAD_REQUEST,
                r#"{"message":"from が to より前でない"}"#,
            );
            response
                .headers_mut()
                .insert("x-amzn-errortype", "ValidationException".parse().unwrap());
            response
        }),
    )
}

/// 窓の W0 と W1 に額のある、castlist の使用量の答え（W0 に $1.00、W1 に $2.50）。
pub fn usage_page() -> Value {
    let (from, _) = window_now();
    let at = |week: i64| iso(from + time::Duration::seconds(week * WEEK + 3600));
    super::castlist::usage_page(
        vec![
            super::castlist::usage_row(
                "u-1",
                "a-1",
                None,
                &at(0),
                json!({"costMicroUsd": 1_000_000}),
            ),
            super::castlist::usage_row(
                "u-2",
                "a-1",
                None,
                &at(1),
                json!({"costMicroUsd": 2_000_000}),
            ),
            super::castlist::usage_row(
                "u-3",
                "a-1",
                Some("Explore"),
                &at(1),
                json!({"costMicroUsd": 500_000}),
            ),
        ],
        vec![super::castlist::usage_actor("a-1", "se.1", json!({}))],
        None,
    )
}
