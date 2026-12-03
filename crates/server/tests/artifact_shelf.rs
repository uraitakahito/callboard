//! ページと file は artifact-shelf に、メッセージの記録は pagetray に聞く呼び分け（AI-59。設定 `CALLBOARD_ARTIFACT_SHELF_URL`。
//! 2.0.0 から要る）。
//! - ページと file（一覧・候補・レビュー・file の枠・上げる道）は artifact-shelf に、メッセージの記録は pagetray に聞く。
//! - 新着の知らせの中継（`GET /api/pagetray/events`）は、2 つの流れを知らせ 1 つずつ混ぜる。
//! - 2 つに同じ所を書けば、起きない（1.12.0 までの「分けない」の形は無くした）。
//!
//! 画面の中身と、1 つの呼ぶ先の時の誤りの扱いは、pages.rs・messages.rs・home.rs が見る。
mod common;

use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Request, StatusCode, header};
use axum::routing::{get as route_get, post as route_post};
use callboard::config::Settings;
use common::{Fake, get};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tower::ServiceExt;

/// 決めた JSON を返す道。
fn answer(value: Value) -> axum::routing::MethodRouter {
    route_get(move || {
        let value = value.clone();
        async move { common::json(StatusCode::OK, &value.to_string()) }
    })
}

/// 版 `version` で、ページと file に答える偽の artifact-shelf。
fn shelf_upstream(version: &'static str) -> Router {
    Router::new()
        .route(
            "/healthz",
            route_get(move || async move { common::pagetray_health(version) }),
        )
        // ページが有れば、それを見たレビューも聞く（ListReviews）。
        .route(
            "/api/pages",
            answer(json!({ "pages": [{
                "project": "p", "key": "A-1", "kind": "plan", "n": "1", "title": "題", "role": "tpm",
                "workspace": "workspace:1", "createdAt": "2026-11-24T00:00:00Z", "size": 10,
                "path": "/p/A-1/plan-1.html",
            }] })),
        )
        .route(
            "/api/pages/facets",
            answer(json!({
                "waiting": 0, "answered": 0, "reviewWaiting": 0, "escalated": 0, "senders": [], "roles": [],
                "workspaces": [], "kinds": [], "keys": [], "projects": [], "verdicts": [],
            })),
        )
        .route("/api/reviews", answer(json!({ "reviews": [] })))
        .route("/api/files", answer(json!({ "files": [] })))
        .route(
            "/api/files/rules",
            answer(json!({ "types": [{ "ext": "png", "type": "image/png" }], "maxBytes": 16 })),
        )
        .route(
            "/api/projects/{project}/keys/{key}/files",
            route_post(|| async { common::json(StatusCode::CREATED, "{}") }),
        )
}

/// 版 `version` で、メッセージの記録に答える偽の pagetray（3.0.0 から、ページと file の道は無い）。
fn pagetray_upstream(version: &'static str) -> Router {
    Router::new()
        .route(
            "/healthz",
            route_get(move || async move { common::pagetray_health(version) }),
        )
        .route("/api/messages", answer(json!({ "messages": [] })))
        .route(
            "/api/messages/facets",
            answer(json!({ "states": [], "to": [], "from": [], "keys": [], "projects": [] })),
        )
}

/// 知らせも流す偽の server。`tx` に送った字が、そのまま流れる。`tx` を落とすと、流れが終わる。つなげるのは 1 度だけ。
fn with_events(routes: Router) -> (Router, mpsc::UnboundedSender<&'static str>) {
    let (tx, rx) = mpsc::unbounded_channel::<&'static str>();
    let rx = Arc::new(Mutex::new(Some(rx)));
    let routes = routes.route(
        "/api/events",
        route_get(move || {
            let rx = rx.lock().unwrap().take().expect("1 度だけつなぐ");
            async move {
                let stream = futures_util::stream::unfold(rx, |mut rx| async move {
                    rx.recv()
                        .await
                        .map(|chunk| (Ok::<_, Infallible>(Bytes::from(chunk)), rx))
                });
                (
                    [(header::CONTENT_TYPE, "text/event-stream")],
                    Body::from_stream(stream),
                )
            }
        }),
    );
    (routes, tx)
}

/// castlist・pagetray・artifact-shelf。
struct Split {
    _castlist: Fake,
    pagetray: Fake,
    shelf: Fake,
    router: Router,
}

impl Split {
    async fn start(pagetray: Router, shelf: Router) -> Self {
        let castlist = Fake::start(common::castlist_routes()).await;
        let pagetray = Fake::start(pagetray).await;
        let shelf = Fake::start(shelf).await;
        let settings = common::settings_split(&castlist.url(), &pagetray.url(), &shelf.url());
        let router = callboard::app(&settings);
        Self {
            _castlist: castlist,
            pagetray,
            shelf,
            router,
        }
    }

    async fn send(&self, request: Request<Body>) -> (StatusCode, String) {
        let (status, _, body) = common::send(&self.router, request).await;
        (status, body)
    }
}

/// 受けた要求の path（`/healthz` を除く。重ねない。名の順）。
fn paths(fake: &Fake) -> Vec<String> {
    let mut paths: Vec<String> = fake
        .seen()
        .into_iter()
        .map(|s| s.uri.split('?').next().unwrap().to_owned())
        .filter(|p| p != "/healthz")
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

/// 一覧の画面の form からの上げ。
fn upload() -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/api/pagetray/projects/p/keys/A-1/files?name=a.png")
        .header(header::HOST, "127.0.0.1:8803")
        .header(header::ORIGIN, "http://127.0.0.1:8803")
        .header("sec-fetch-site", "same-origin")
        .header(header::CONTENT_TYPE, "image/png")
        .body(Body::from("x"))
        .unwrap()
}

/// どの画面も開き、ファイルも上げる（どれも 2xx のはず）。
async fn open_all(app: &Split) {
    for path in ["/pages/?project=p&key=A-1", "/messages"] {
        let (status, body) = app.send(get(path)).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
    }
    let (status, body) = app.send(upload()).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}

const SHELF_PATHS: [&str; 6] = [
    "/api/files",
    "/api/files/rules",
    "/api/pages",
    "/api/pages/facets",
    "/api/projects/p/keys/A-1/files",
    "/api/reviews",
];

/// `id` の `<section>` の中身（無ければ None）。
fn section<'a>(body: &'a str, id: &str) -> Option<&'a str> {
    let start = body.find(&format!("<section id=\"{id}\">"))?;
    let rest = &body[start..];
    Some(&rest[..rest.find("</section>").expect("節の終わり")])
}

/// 設定を読む所から: `CALLBOARD_ARTIFACT_SHELF_URL` が無い・空・pagetray と同じ所なら、起きない（2.0.0 から）。
#[test]
fn 無いか_空か_pagetray_と同じ所なら_起きない() {
    for shelf in [None, Some(""), Some("http://pagetray.box:8080/")] {
        let error = Settings::read(|name| match name {
            "CALLBOARD_CASTLIST_URL" => Some("http://castlist.box:8080".to_owned()),
            "CALLBOARD_PAGETRAY_URL" => Some("http://pagetray.box:8080".to_owned()),
            "CALLBOARD_ARTIFACT_SHELF_URL" => shelf.map(str::to_owned),
            _ => None,
        })
        .unwrap_err();
        assert!(
            error.contains("CALLBOARD_ARTIFACT_SHELF_URL"),
            "{shelf:?}: {error}"
        );
    }
}

/// ページと file（上げる道も）は artifact-shelf に、メッセージの記録は pagetray に聞く。入口は 2 つの節に分け、
/// それぞれの版を出す。本文の link の頭は `CALLBOARD_PAGETRAY_LINK_URL`（artifact-shelf の口）。
#[tokio::test]
async fn ページと_file_は_artifact_shelf_に_メッセージは_pagetray_に聞く() {
    let app = Split::start(pagetray_upstream("3.0.0"), shelf_upstream("1.0.0")).await;
    open_all(&app).await;
    assert_eq!(paths(&app.shelf), SHELF_PATHS);
    assert_eq!(
        paths(&app.pagetray),
        ["/api/messages", "/api/messages/facets"]
    );

    let (_, headers, _) = common::send(&app.router, get("/pages/")).await;
    let csp = headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(
        csp.contains(&format!("frame-src {}", common::PAGETRAY_LINK)),
        "{csp}"
    );

    let (_, body) = app.send(get("/")).await;
    let shelf_section = section(&body, "artifact-shelf").expect("artifact-shelf の節");
    assert!(
        shelf_section.contains("<code>1.0.0</code>"),
        "{shelf_section}"
    );
    assert!(
        shelf_section.contains("href=\"/pages/\""),
        "{shelf_section}"
    );
    assert!(
        !shelf_section.contains("href=\"/messages\""),
        "{shelf_section}"
    );
    let pagetray = section(&body, "pagetray").expect("pagetray の節");
    assert!(pagetray.contains("<code>3.0.0</code>"), "{pagetray}");
    assert!(pagetray.contains("href=\"/messages\""), "{pagetray}");
    assert!(!pagetray.contains("href=\"/pages/\""), "{pagetray}");
}

/// artifact-shelf が止まっていれば、ページの画面と上げる道は artifact-shelf の名で 503 を返し、メッセージの画面は
/// 動く。入口は artifact-shelf だけを届かないと書く。
#[tokio::test]
async fn artifact_shelf_が止まっても_メッセージは見られる() {
    let castlist = Fake::start(common::castlist_routes()).await;
    let pagetray = Fake::start(pagetray_upstream("3.0.0")).await;
    let settings =
        common::settings_split(&castlist.url(), &pagetray.url(), &common::nowhere().await);
    let router = callboard::app(&settings);
    let (status, _, body) = common::send(&router, get("/pages/")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(
        body.contains("artifact-shelf に聞けません（つながりません）"),
        "{body}"
    );
    let (status, _, body) = common::send(&router, upload()).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body.contains("artifact-shelf"), "{body}");
    let (status, _, body) = common::send(&router, get("/messages")).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (_, _, body) = common::send(&router, get("/")).await;
    assert!(
        section(&body, "artifact-shelf")
            .unwrap()
            .contains("届きません")
    );
    assert!(
        section(&body, "pagetray")
            .unwrap()
            .contains("つながっています")
    );
}

// --- 新着の知らせの中継 ---

/// 流れの次の塊（1 秒まで待つ）。流れが終われば None。
async fn chunk(body: &mut Body) -> Option<String> {
    let frame = tokio::time::timeout(Duration::from_secs(1), body.frame())
        .await
        .expect("1 秒の内に、次の塊か終わりが来る")?;
    let data = frame.expect("流れの誤り").into_data().expect("data の塊");
    Some(String::from_utf8(data.to_vec()).unwrap())
}

/// 次の塊が、少しの間は来ない。
async fn quiet(body: &mut Body) {
    assert!(
        tokio::time::timeout(Duration::from_millis(200), body.frame())
            .await
            .is_err(),
        "塊が来た"
    );
}

async fn listen(router: &Router) -> (StatusCode, Body) {
    let response = router
        .clone()
        .oneshot(get("/api/pagetray/events"))
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    (parts.status, body)
}

fn events_seen(fake: &Fake) -> usize {
    fake.seen()
        .iter()
        .filter(|s| s.uri == "/api/events")
        .count()
}

/// pagetray（message-record）と artifact-shelf（ページ・file・返事・レビュー）の両方につなぎ、知らせ 1 つずつ
/// 届いた順に混ぜる。塊の途中で切れた知らせに、もう一方の知らせは割り込まない。どちらかが閉じれば、流れも終わる。
#[tokio::test]
async fn 二つの知らせを_1_つずつ混ぜる() {
    let (pagetray, to_pagetray) = with_events(pagetray_upstream("3.0.0"));
    let (shelf, to_shelf) = with_events(shelf_upstream("1.0.0"));
    let app = Split::start(pagetray, shelf).await;
    let (status, mut body) = listen(&app.router).await;
    assert_eq!(status, StatusCode::OK);

    to_shelf
        .send("data: {\"path\":\"/p/A-1/plan-1.html\"}\n\n")
        .unwrap();
    assert_eq!(
        chunk(&mut body).await.as_deref(),
        Some("data: {\"path\":\"/p/A-1/plan-1.html\"}\n\n")
    );
    let record = "event: message-record\ndata: {\"project\":\"p\",\"id\":\"m-1\"}\n\n";
    to_pagetray.send(record).unwrap();
    assert_eq!(chunk(&mut body).await.as_deref(), Some(record));

    // artifact-shelf の知らせが 2 つの塊に分かれて届き、その間に pagetray の知らせが来ても、混ざらない。
    to_shelf.send("event: file\ndata: {\"project\":").unwrap();
    quiet(&mut body).await;
    to_pagetray.send(": keep-alive\n\n").unwrap();
    assert_eq!(chunk(&mut body).await.as_deref(), Some(": keep-alive\n\n"));
    to_shelf
        .send("\"p\",\"key\":\"A-1\"}\n\nevent: reply\r\ndata: {}\r\n\r\n")
        .unwrap();
    assert_eq!(
        chunk(&mut body).await.as_deref(),
        Some("event: file\ndata: {\"project\":\"p\",\"key\":\"A-1\"}\n\n")
    );
    assert_eq!(
        chunk(&mut body).await.as_deref(),
        Some("event: reply\r\ndata: {}\r\n\r\n")
    );

    // どちらにも 1 度ずつつないだ。
    assert_eq!(events_seen(&app.pagetray), 1);
    assert_eq!(events_seen(&app.shelf), 1);

    // artifact-shelf が閉じれば（起こし直しなど）、pagetray が開いていても流れは終わる（browser が両方につなぎ直す）。
    drop(to_shelf);
    assert_eq!(chunk(&mut body).await, None);
    drop(to_pagetray);
}

/// どちらかにつなげなければ、503 `Unavailable`（つなげなかった方の名を書く。browser は少し待ってつなぎ直す）。
#[tokio::test]
async fn どちらかにつなげなければ_503() {
    // artifact-shelf が止まっている。
    let castlist = Fake::start(common::castlist_routes()).await;
    let (routes, _to_pagetray) = with_events(pagetray_upstream("3.0.0"));
    let pagetray = Fake::start(routes).await;
    let settings =
        common::settings_split(&castlist.url(), &pagetray.url(), &common::nowhere().await);
    let (status, headers, body) =
        common::send(&callboard::app(&settings), get("/api/pagetray/events")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(common::error_type(&headers), "Unavailable");
    assert!(
        body.contains("artifact-shelf に聞けません（つながりません）"),
        "{body}"
    );

    // pagetray に知らせの道が無い（404）。
    let (shelf, _to_shelf) = with_events(shelf_upstream("1.0.0"));
    let app = Split::start(pagetray_upstream("3.0.0"), shelf).await;
    let (status, headers, body) = common::send(&app.router, get("/api/pagetray/events")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(common::error_type(&headers), "Unavailable");
    assert!(body.contains("pagetray に聞けません"), "{body}");
}
