//! 相関図の CI の材料（`GET /api/network/lanes` の `ci` の欄。ACTSW-1）。actions-stopwatch は任意で、設定が無い・応えない・
//! 止まっている・走っているの 4 つを分けて返す。どの時も、図のほかの材料は変わらずに 200（並べ方の細かい決まりは、
//! src/ui/network_ci.rs の単体の試験）。
mod common;

use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::RawQuery;
use axum::http::StatusCode;
use axum::routing::get as route_get;
use common::{Fake, get};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const DAY: &str =
    "/api/network/lanes?label=tpm.project:ai&from=2026-12-03T00:00:00Z&to=2026-12-04T00:00:00Z";

fn ms(t: &str) -> i64 {
    OffsetDateTime::parse(t, &Rfc3339).unwrap().unix_timestamp() * 1000
}

/// AI-47 の筋が 1 本在る castlist。
fn castlist() -> Router {
    common::castlist_routes()
        .route(
            "/api/sessions",
            route_get(|| async {
                let body = json!({
                    "asOf": "2026-12-03T12:00:00Z",
                    "sessions": [{
                        "id": "w1", "name": "ai-47-swe.1", "kind": "ai", "issuer": "tpm",
                        "sentAt": "2026-12-03T00:00:00Z", "receivedAt": "2026-12-03T00:00:00Z", "clockSkew": false,
                        "labels": {"tpm.key": "AI-47", "tpm.role": "software-engineer"},
                        "firstEnteredAt": "2026-12-03T01:00:00Z", "lastExitedAt": "2026-12-03T06:00:00Z",
                        "present": false, "inferred": false,
                        "url": "/graph/network?session=w1",
                    }],
                });
                common::json(StatusCode::OK, &body.to_string())
            }),
        )
        .route(
            "/api/timeline",
            route_get(|| async {
                let body = json!({
                    "asOf": "2026-12-03T12:00:00Z", "nodes": [], "edges": [], "settings": [],
                    "events": [
                        {"sessionId": "w1", "type": "entered", "receivedAt": "2026-12-03T01:00:00Z", "inferred": false},
                        {"sessionId": "w1", "type": "exited", "receivedAt": "2026-12-03T06:00:00Z", "inferred": false},
                    ],
                });
                common::json(StatusCode::OK, &body.to_string())
            }),
        )
}

fn timeline(run: i64, branch: &str, start: &str, end: Option<&str>) -> Value {
    let mut t = json!({
        "repo": "octo/hello", "runId": run, "attempt": 1, "runNumber": run,
        "workflow": ".github/workflows/ci.yml", "event": "pull_request", "branch": branch,
        "status": if end.is_some() { "completed" } else { "in_progress" },
        "url": format!("https://github.com/octo/hello/actions/runs/{run}"),
        "startedAt": start, "hitTimeLimit": false, "jobsKnown": true,
        "seenAt": end.unwrap_or("2026-12-03T12:00:00Z"),
        "waiting": [], "running": [{"start": start}],
    });
    if let Some(end) = end {
        t["endedAt"] = json!(end);
        t["conclusion"] = json!("success");
        t["running"][0]["end"] = json!(end);
    }
    t
}

/// 収集の様子 `state` を返す、生きている偽の actions-stopwatch。試みは 2 頁（`nextToken` で続く）。
fn stopwatch(state: Value) -> Router {
    Router::new()
        .route(
            "/api/collector",
            route_get(move || {
                let state = state.clone();
                async move { common::json(StatusCode::OK, &state.to_string()) }
            }),
        )
        .route(
            "/api/repos",
            route_get(|| async {
                let body = json!({"repos": [{"name": "octo/hello", "recordedSince": "2026-12-03T02:00:00Z"}]});
                common::json(StatusCode::OK, &body.to_string())
            }),
        )
        .route(
            "/api/run-timelines",
            route_get(|RawQuery(q): RawQuery| async move {
                let body = if q.unwrap_or_default().contains("nextToken=p2") {
                    json!({"timelines": [timeline(8, "main", "2026-12-03T05:00:00Z", None)]})
                } else {
                    json!({
                        "timelines": [timeline(7, "ai-47/impl", "2026-12-03T03:00:00Z", Some("2026-12-03T03:10:00Z"))],
                        "nextToken": "p2",
                    })
                };
                common::json(StatusCode::OK, &body.to_string())
            }),
        )
}

fn collector(state: &str) -> Value {
    json!({
        "state": state, "since": "2026-12-03T00:30:00Z",
        "repos": [{"name": "octo/hello", "listedAt": "2026-12-03T11:00:00Z", "failures": 0}],
    })
}

/// 偽の actions-stopwatch（無しなら、聞く先を設定しない）で、材料の答えを引く。
async fn lanes(stopwatch: Option<&str>) -> Value {
    let castlist = Fake::start(castlist()).await;
    let pagetray = Fake::start(common::pagetray_routes()).await;
    let mut settings = common::settings(&castlist.url(), &pagetray.url());
    settings.actions_stopwatch = stopwatch.map(str::to_owned);
    let router = callboard::app_with(&settings, callboard::Config::default());
    let (status, _, body) = common::send(&router, get(DAY)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let answer: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(answer["lanes"][0]["key"], "AI-47", "{answer}");
    answer
}

#[tokio::test]
async fn 設定が無ければ_設定なしと返す() {
    let answer = lanes(None).await;
    assert_eq!(answer["ci"], json!({"state": "unset", "attempts": []}));
}

#[tokio::test]
async fn 走っていれば_みなの頁の試みを_筋の_key_と合わせて返す() {
    let fake = Fake::start(stopwatch(collector("running"))).await;
    let answer = lanes(Some(&fake.url())).await;
    let ci = &answer["ci"];
    assert_eq!(ci["state"], "running", "{answer}");
    assert_eq!(ci["until"], ms("2026-12-03T11:00:00Z"));
    assert_eq!(ci["since"], ms("2026-12-03T02:00:00Z"));
    assert_eq!(ci["truncated"], false);
    let attempts = ci["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 2, "{ci}");
    assert_eq!(attempts[0]["lane"], "AI-47");
    assert_eq!(
        attempts[0]["running"],
        json!([{"start": ms("2026-12-03T03:00:00Z"), "end": ms("2026-12-03T03:10:00Z")}])
    );
    // 終わっていない試みは、動いていたと分かる時刻まで。課題に結べない。過ぎた日の窓なので、今走っているとは言わない。
    assert_eq!(attempts[1]["lane"], Value::Null);
    assert_eq!(attempts[1]["live"], false);
    assert_eq!(attempts[1]["running"][0]["end"], ms("2026-12-03T12:00:00Z"));
    // 図と同じ窓で、頁の上限まで聞く。`Host` は 127.0.0.1。
    let seen = fake.seen();
    let asked: Vec<_> = seen
        .iter()
        .filter(|s| s.uri.starts_with("/api/run-timelines"))
        .collect();
    assert_eq!(asked.len(), 2, "{seen:?}");
    for want in [
        "from=2026-12-03T00%3A00%3A00Z",
        "to=2026-12-04T00%3A00%3A00Z",
        "maxResults=1000",
    ] {
        assert!(asked[0].uri.contains(want), "{want}: {}", asked[0].uri);
    }
    assert!(seen.iter().all(|s| s.header("host") == Some("127.0.0.1")));
}

#[tokio::test]
async fn 止まっていれば_止まっていると返し_在る試みは載せる() {
    let fake = Fake::start(stopwatch(collector("stopped"))).await;
    let answer = lanes(Some(&fake.url())).await;
    assert_eq!(answer["ci"]["state"], "stopped", "{answer}");
    assert_eq!(answer["ci"]["stateSince"], ms("2026-12-03T00:30:00Z"));
    assert_eq!(answer["ci"]["attempts"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn 知らない様子の語は_止まっているとして返す() {
    let fake = Fake::start(stopwatch(collector("dreaming"))).await;
    assert_eq!(lanes(Some(&fake.url())).await["ci"]["state"], "stopped");
}

#[tokio::test]
async fn 応えなければ_図は出し_訳だけを返す() {
    let answer = lanes(Some(&common::nowhere().await)).await;
    let ci = &answer["ci"];
    assert_eq!(ci["state"], "unreadable", "{answer}");
    assert_eq!(ci["attempts"], json!([]));
    assert_eq!(ci["note"]["code"], "network.ciNote.unreadable");
    assert!(
        ci["note"]["message"]
            .as_str()
            .unwrap()
            .starts_with("CI の記録を読めません（"),
        "{ci}"
    );
}

#[tokio::test]
async fn 答えが遅ければ_1_秒ほどであきらめて_図を出す() {
    let slow = stopwatch(collector("running")).layer(axum::middleware::from_fn(
        |request: axum::extract::Request, next: axum::middleware::Next| async move {
            tokio::time::sleep(Duration::from_secs(30)).await;
            next.run(request).await
        },
    ));
    let fake = Fake::start(slow).await;
    let started = Instant::now();
    let answer = lanes(Some(&fake.url())).await;
    assert_eq!(answer["ci"]["state"], "unreadable", "{answer}");
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "{:?}",
        started.elapsed()
    );
}
