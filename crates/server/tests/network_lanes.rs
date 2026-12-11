//! 相関図の「期間の筋」の材料を引く道（`GET /api/network/lanes`。AI-47）。
//! - castlist の `ListSessions` を稼働した期間の窓で頁をみな引き、`GetTimeline` を筋のセッションの最も古い登録（期間の 7 日前まで）から引く。
//!   人のセッションは、GetTimeline が線の端として返す点から足す。筋のセッションごとの帯（`spans`）は、GetTimeline の出来事から作る。
//! - 答えは、課題ごとの筋・真ん中の軸のセッション・目盛り・線（並べ方の細かい決まりは、src/ui/network_lanes.rs の単体の試験）。
//! - 期間を書かなければ直近 24 時間。誤った引数は 400、castlist に聞けなければ 503（`reply` の形）。
mod common;

use axum::Router;
use axum::extract::RawQuery;
use axum::http::{StatusCode, header};
use axum::routing::get as route_get;
use common::{App, error_type, get};
use serde_json::{Value, json};

fn row(id: &str, name: &str, labels: Value, present: bool) -> Value {
    json!({
        "id": id, "name": name, "kind": "ai", "issuer": "tpm",
        "sentAt": "2026-12-03T00:00:00Z", "receivedAt": "2026-12-03T00:00:00Z", "clockSkew": false,
        "labels": labels,
        "firstEnteredAt": "2026-12-03T01:00:00Z",
        "lastExitedAt": if present { Value::Null } else { json!("2026-12-03T02:00:00Z") },
        "present": present, "inferred": false,
        "model": "claude-opus-5-5", "effort": "high",
        "url": format!("http://127.0.0.1/actors/{id}"),
    })
}

/// 偽の castlist: セッションは 2 頁（`nextToken` で続く）。GetTimeline は、線の端の人のセッション（h1）を点に持ち、線は 4 本（1 本は片方の端がセッションに無い）。
/// SWE のセッション（w1）は、期間の 7 日前より前（11-20）に登録され、停止と再入の出来事を持つ（点に入るので、GetTimeline は出来事を全部返す）。
fn castlist() -> Router {
    castlist_naming("sessionId")
}

/// [`castlist`] と同じだが、GetTimeline の出来事のセッションの欄の名を `key` にする（`actorId` は 4.1.0 より古い castlist の答え）。
fn castlist_naming(key: &'static str) -> Router {
    common::castlist_routes()
        .route(
            "/api/sessions",
            route_get(|RawQuery(q): RawQuery| async move {
                let q = q.unwrap_or_default();
                let body = if q.contains("nextToken=p2") {
                    json!({
                        "asOf": "2026-12-03T12:00:00Z",
                        "sessions": [
                            row("s1", "ai-47-staff.1", json!({"tpm.subject": "AI-47", "tpm.key": "AI-47.staff", "tpm.role": "staff-engineer"}), true),
                            row("x1", "se.1", json!({}), false),
                        ],
                    })
                } else {
                    let mut w1 = row("w1", "ai-47-swe.1", json!({"tpm.key": "AI-47", "tpm.role": "software-engineer"}), false);
                    w1["receivedAt"] = json!("2026-11-20T00:00:00Z");
                    json!({
                        "asOf": "2026-12-03T12:00:00Z",
                        "sessions": [
                            row("t1", "ai-tpm.13", json!({"tpm.role": "tpm"}), true),
                            w1,
                        ],
                        "nextToken": "p2",
                    })
                };
                common::json(StatusCode::OK, &body.to_string())
            }),
        )
        .route(
            "/api/timeline",
            route_get(move || async move {
                let ev = |session: &str, ty: &str, at: &str| json!({key: session, "type": ty, "receivedAt": at, "inferred": false});
                let edge = |id: &str, ty: &str, from: &str, to: &str| {
                    json!({"id": id, "type": ty, "from": from, "to": to,
                           "sentAt": "2026-12-03T00:00:00Z", "receivedAt": "2026-12-03T00:00:00Z", "clockSkew": false})
                };
                let body = json!({
                    "asOf": "2026-12-03T12:00:00Z",
                    "nodes": [{
                        "id": "h1", "name": "product-manager.1", "kind": "human", "issuer": "tpm",
                        "sentAt": "2026-11-20T00:00:00Z", "receivedAt": "2026-11-20T00:00:00Z", "clockSkew": false,
                        "state": {"present": false, "inferred": false},
                    }],
                    "edges": [
                        edge("l1", "launched", "t1", "w1"),
                        edge("l2", "launched", "w1", "s1"),
                        edge("l3", "launched", "t1", "gone"),
                        edge("l4", "launched", "h1", "t1"),
                    ],
                    "events": [
                        ev("t1", "entered", "2026-12-03T01:00:00Z"),
                        ev("w1", "entered", "2026-12-03T01:00:00Z"),
                        ev("w1", "compacted", "2026-12-03T01:10:00Z"),
                        ev("w1", "cleared", "2026-12-03T01:20:00Z"),
                        ev("w1", "reentered", "2026-12-03T01:40:00Z"),
                        ev("w1", "exited", "2026-12-03T02:00:00Z"),
                        ev("s1", "entered", "2026-12-03T01:00:00Z"),
                    ],
                    "settings": [],
                });
                common::json(StatusCode::OK, &body.to_string())
            }),
        )
}

async fn start() -> App {
    App::start_with(
        castlist(),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await
}

#[tokio::test]
async fn 期間に稼働したセッションを頁をみな引き_筋と軸に分け_線は両端が在る物だけ() {
    let app = start().await;
    let path =
        "/api/network/lanes?label=tpm.project:ai&from=2026-12-03T00:00:00Z&to=2026-12-04T00:00:00Z";
    let (status, headers, body) = app.send(get(path)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert!(headers.get(header::CONTENT_SECURITY_POLICY).is_none());
    let answer: Value = serde_json::from_str(&body).unwrap();

    // 2026-12-03T00:00:00Z から 24 時間（3 時間ごとの目盛り）。
    assert_eq!(
        answer["window"],
        json!({"from": 1_796_256_000_000_i64, "to": 1_796_342_400_000_i64})
    );
    assert_eq!(answer["step"], 3 * 3_600_000);
    assert_eq!(answer["ticks"].as_array().unwrap().len(), 9);
    assert_eq!(answer["asOf"], 1_796_299_200_000_i64);
    assert_eq!(answer["truncated"], false);

    // 筋は課題 AI-47 の 1 本（SWE と、親の課題を subject に持つ Staff）。TPM と人は軸。se.1 は筋に乗らない。
    assert_eq!(answer["lanes"].as_array().unwrap().len(), 1, "{answer}");
    assert_eq!(answer["lanes"][0]["key"], "AI-47");
    // 窓（12-03 の 24 時間）は過去なので、稼働中のセッション（s1）が在っても光らない（2026-12-04 までは光っていた。今に依らないように過去の窓で見る）。
    assert_eq!(answer["lanes"][0]["live"], false);
    assert_eq!(answer["lanes"][0]["sessions"], json!(["w1", "s1"]));
    assert_eq!(answer["unplaced"], 1);
    let ids: Vec<_> = answer["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| (a["id"].as_str().unwrap(), a["axis"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        ids,
        [("t1", true), ("w1", false), ("s1", false), ("h1", true)]
    );
    assert_eq!(
        answer["edges"],
        json!([
            {"id": "l1", "type": "launched", "from": "t1", "to": "w1"},
            {"id": "l2", "type": "launched", "from": "w1", "to": "s1"},
            {"id": "l4", "type": "launched", "from": "h1", "to": "t1"}
        ])
    );

    // 筋のセッションごとの帯: w1 は停止（cleared）と再入で 2 本（窓の始めより前に登録されたセッションでも、答えに在る出来事はみな使う）。s1 は稼働中で今まで（窓の終わりで切る）。軸のセッションは帯を持たない。
    let spans = |id: &str| {
        answer["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == id)
            .unwrap()["spans"]
            .clone()
    };
    let ms = |t: &str| {
        time::OffsetDateTime::parse(t, &time::format_description::well_known::Rfc3339)
            .unwrap()
            .unix_timestamp()
            * 1000
    };
    assert_eq!(
        spans("w1"),
        json!([
            {"start": ms("2026-12-03T01:00:00Z"), "end": ms("2026-12-03T01:20:00Z"), "open": false, "inferred": false},
            {"start": ms("2026-12-03T01:40:00Z"), "end": ms("2026-12-03T02:00:00Z"), "open": false, "inferred": false},
        ])
    );
    let s1 = spans("s1");
    assert_eq!(s1.as_array().unwrap().len(), 1, "{s1}");
    assert_eq!(s1[0]["start"], ms("2026-12-03T01:00:00Z"));
    assert_eq!(s1[0]["open"], true);
    assert_eq!(spans("t1"), json!([]));
    assert_eq!(spans("h1"), json!([]));

    // castlist に聞いた引数: セッションは稼働の窓・1000 ずつ・登場の順・ラベル。2 頁目は nextToken。
    let seen = app.castlist.seen();
    let sessions: Vec<_> = seen
        .iter()
        .filter(|s| s.uri.starts_with("/api/sessions"))
        .collect();
    assert_eq!(sessions.len(), 2, "{seen:?}");
    for want in [
        "label=tpm.project%3Aai",
        "activeFrom=2026-12-03T00%3A00%3A00Z",
        "activeTo=2026-12-04T00%3A00%3A00Z",
        "sort=entered",
        "order=asc",
        "maxResults=1000",
    ] {
        assert!(
            sessions[0].uri.contains(want),
            "{want}: {}",
            sessions[0].uri
        );
    }
    assert!(
        sessions[1].uri.contains("nextToken=p2"),
        "{}",
        sessions[1].uri
    );
    // 線と出来事は、期間の 7 日前（11-26）から期間の終わりまで（筋のセッションの最も古い登録 w1 の 11-20 は、上限より前）。
    let graph: Vec<_> = seen
        .iter()
        .filter(|s| s.uri.starts_with("/api/timeline"))
        .collect();
    assert_eq!(graph.len(), 1, "{seen:?}");
    for want in [
        "label=tpm.project%3Aai",
        "from=2026-11-26T00%3A00%3A00Z",
        "to=2026-12-04T00%3A00%3A00Z",
    ] {
        assert!(graph[0].uri.contains(want), "{want}: {}", graph[0].uri);
    }
}

#[tokio::test]
async fn 人のセッションは_期間に稼働したセッションと線で結ばれた時だけ足す() {
    // セッションの無い窓（偽の castlist は窓を見ずに同じセッションを返すので、セッションの無い答えの castlist を立てる）。
    let app = App::start_with(
        common::castlist_routes()
            .route(
                "/api/sessions",
                route_get(|| async {
                    common::json(StatusCode::OK, r#"{"asOf":"2026-12-03T12:00:00Z","sessions":[]}"#)
                }),
            )
            .route(
                "/api/timeline",
                route_get(|| async {
                    let body = json!({
                        "asOf": "2026-12-03T12:00:00Z",
                        "nodes": [{
                            "id": "h1", "name": "product-manager.1", "kind": "human", "issuer": "tpm",
                            "sentAt": "2026-11-20T00:00:00Z", "receivedAt": "2026-11-20T00:00:00Z", "clockSkew": false,
                            "state": {"present": false, "inferred": false},
                        }],
                        "edges": [{"id": "l4", "type": "launched", "from": "h1", "to": "t1",
                                   "sentAt": "2026-12-03T00:00:00Z", "receivedAt": "2026-12-03T00:00:00Z", "clockSkew": false}],
                        "events": [],
                        "settings": [],
                    });
                    common::json(StatusCode::OK, &body.to_string())
                }),
            ),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let (status, _, body) = app.send(get("/api/network/lanes")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let answer: Value = serde_json::from_str(&body).unwrap();
    // 線の向こうの端（t1）が期間のセッションに無いので、人のセッションは出さない。
    assert_eq!(answer["sessions"], json!([]), "{answer}");
    assert_eq!(answer["edges"], json!([]));
}

#[tokio::test]
async fn 期間を書かなければ直近_24_時間() {
    let app = start().await;
    let (status, _, body) = app.send(get("/api/network/lanes")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let answer: Value = serde_json::from_str(&body).unwrap();
    let from = answer["window"]["from"].as_i64().unwrap();
    let to = answer["window"]["to"].as_i64().unwrap();
    assert_eq!(to - from, 24 * 3_600_000);
    assert_eq!(answer["now"].as_i64().unwrap(), to);
    // to だけなら、to の 24 時間前から。
    let (_, _, body) = app
        .send(get("/api/network/lanes?to=2026-12-04T00:00:00Z"))
        .await;
    let answer: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(answer["window"]["from"], 1_796_256_000_000_i64);
    // from だけなら今まで（24 時間に満たなければ from から 24 時間）。
    let (_, _, body) = app
        .send(get("/api/network/lanes?from=2026-11-01T00:00:00Z"))
        .await;
    let answer: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(answer["window"]["from"], 1_793_491_200_000_i64);
    assert_eq!(answer["window"]["to"], answer["now"]);
    let (_, _, body) = app
        .send(get("/api/network/lanes?from=2999-01-01T00:00:00Z"))
        .await;
    let answer: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        answer["window"]["to"].as_i64().unwrap() - answer["window"]["from"].as_i64().unwrap(),
        24 * 3_600_000
    );
}

#[tokio::test]
async fn 誤った引数は_400_の形で_訳の鍵を付けて返す() {
    let app = start().await;
    for (path, code) in [
        (
            "/api/network/lanes?from=2026-12-04T00:00:00Z&to=2026-12-03T00:00:00Z",
            "network.errors.notAfter",
        ),
        ("/api/network/lanes?from=x", "params.period"),
        ("/api/network/lanes?label=nocolon", "params.pair"),
        ("/api/network/lanes?step=1", "params.unknown"),
        // 24 時間を足すと扱える時刻（9999 年まで）を越える（足し引きで panic させない）。
        (
            "/api/network/lanes?from=9999-12-31T12:00:00Z",
            "network.errors.range",
        ),
        (
            "/api/network/lanes?to=2026-12-04T00:00:00Z&to=2026-12-05T00:00:00Z",
            "params.once",
        ),
    ] {
        let (status, headers, body) = app.send(get(path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
        assert_eq!(error_type(&headers), "ValidationException", "{path}");
        let answer: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(answer["code"], code, "{path}: {body}");
    }
    // 引数の誤りでは、castlist に聞かない。
    assert!(
        app.castlist
            .seen()
            .iter()
            .all(|s| !s.uri.starts_with("/api/sessions"))
    );
}

#[tokio::test]
async fn castlist_に聞けなければ_503() {
    let app = App::start_with(
        common::castlist_routes(),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let (status, headers, body) = app.send(get("/api/network/lanes")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(error_type(&headers), "Unavailable");
    let answer: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(answer["code"], "errors.unreachableRetry", "{body}");
}

#[tokio::test]
async fn 線の出来事に_sessionid_が無ければ_読めない答えとして_503() {
    // castlist 4.1.0 から、出来事のセッションは sessionId。前の名（actorId）だけの答えは、読めない答えとする（t-2gjz）。
    let app = App::start_with(
        castlist_naming("actorId"),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let path = "/api/network/lanes?from=2026-12-03T00:00:00Z&to=2026-12-04T00:00:00Z";
    let (status, headers, body) = app.send(get(path)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(error_type(&headers), "Unavailable");
    let answer: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(answer["code"], "errors.unreachableRetry", "{body}");
    assert!(body.contains("upstream.unreadable"), "{body}");
}
