//! 偽の four-keys の答え（4 つの数・変更・開いた障害・記し忘れの候補・repo と取り込みの今）。形は four-keys の API（restJson1。
//! 欄は camelCase）の答えと同じ。窓は、今の時刻から callboard が決めるので、偽の server は時計を読まず、問いの引数から窓を知る:
//! GetMetrics の週と castlist の使用量の行は問いの `from` から、ListChanges は問いの `to` の 4 週前から作る（ListChanges の
//! `from` は窓より前に広げてあるので）。試験の期待も、試験が固めた「今」（[`callboard::Config::now`]）から出す。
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

/// 窓の週の数。
const WEEKS: i64 = 4;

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

fn change(
    number: i64,
    merged: OffsetDateTime,
    deployed: Option<OffsetDateTime>,
    hours: Option<f64>,
    bot: bool,
) -> Value {
    let mut c = json!({
        "repo": ROSTER, "number": number, "title": format!("変更 {number}"), "author": "a", "isBot": bot,
        "createdAt": iso(merged), "mergedAt": iso(merged),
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

/// ListChanges の答え（窓は `to` の 4 週前から。窓の初めを W0 とする）: W0 に 2.0 時間と、窓の前（W0 の 70 時間前）に merge
/// して W0 にデプロイした 72.0 時間（W0 の中央 37.0）、W1 に 4.0 と 6.0 時間（中央 5.0）と bot の 100 時間、デプロイ前の変更。
/// four-keys と同じく、merge の時が問いの `from`〜`to` に入る変更だけを返す。
pub fn changes(from: OffsetDateTime, to: OffsetDateTime) -> Value {
    let start = to - time::Duration::seconds(WEEKS * WEEK);
    let at = |week: i64, hours: i64| start + time::Duration::seconds(week * WEEK + hours * 3600);
    let all = [
        change(1, at(0, 1), Some(at(0, 3)), Some(2.0), false),
        change(6, at(0, -70), Some(at(0, 2)), Some(72.0), false),
        change(2, at(1, 1), Some(at(1, 5)), Some(4.0), false),
        change(3, at(1, 2), Some(at(1, 8)), Some(6.0), false),
        change(4, at(1, 3), Some(at(1, 103)), Some(100.0), true),
        change(5, at(3, 1), None, None, false),
    ];
    let merged =
        |c: &Value| OffsetDateTime::parse(c["mergedAt"].as_str().unwrap(), &Rfc3339).unwrap();
    let changes: Vec<Value> = all
        .into_iter()
        .filter(|c| (from..to).contains(&merged(c)))
        .collect();
    json!({ "changes": changes })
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
                answer(
                    StatusCode::OK,
                    &changes(time_of(&q, "from"), time_of(&q, "to")).to_string(),
                )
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

/// 窓（問いの `from` から）の W0 と W1 に額のある、castlist の使用量の答え（W0 に $1.00、W1 に $2.50）。
pub fn usage_page(from: OffsetDateTime) -> Value {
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
        vec![super::castlist::usage_session("a-1", "se.1", json!({}))],
        None,
    )
}

/// 生きている偽の castlist に、[`usage_page`] を問いの `from` から作って返す ListUsage の道を足した物（頁は 1 つ）。
pub fn castlist_routes() -> Router {
    super::castlist_routes().route(
        "/api/usage",
        get(|RawQuery(raw): RawQuery| async move {
            let q = query(raw.as_deref());
            answer(StatusCode::OK, &usage_page(time_of(&q, "from")).to_string())
        }),
    )
}
