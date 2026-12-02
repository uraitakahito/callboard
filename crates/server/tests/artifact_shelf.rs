//! ページと file を artifact-shelf に分けた時の呼び分け（AI-59。設定 `CALLBOARD_ARTIFACT_SHELF_URL`）。
//! - 分けなければ（書かない・空・pagetray と同じ所）、どの問いも pagetray に聞く（分ける前と同じ）。
//! - 分ければ、ページと file（一覧・候補・レビュー・file の枠・上げる道）は artifact-shelf に、メッセージの記録は pagetray に聞く。
//! - 新着の知らせの中継（`GET /api/pagetray/events`）は、分ければ 2 つの流れを知らせ 1 つずつ混ぜ、分けなければ 1 度だけつなぐ。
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

/// 版 `version` で、ページと file・メッセージの記録の両方に答える偽の server（分ける前の pagetray と同じ道）。
fn upstream(version: &'static str) -> Router {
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
        .route("/api/messages", answer(json!({ "messages": [] })))
        .route(
            "/api/messages/facets",
            answer(json!({ "states": [], "to": [], "from": [], "keys": [], "projects": [] })),
        )
        .route(
            "/api/projects/{project}/keys/{key}/files",
            route_post(|| async { common::json(StatusCode::CREATED, "{}") }),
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

/// castlist・pagetray と、分けていれば artifact-shelf。
struct Split {
    _castlist: Fake,
    pagetray: Fake,
    shelf: Option<Fake>,
    router: Router,
}

impl Split {
    /// `shelf` が有れば、ページと file をそこに分ける。
    async fn start(pagetray: Router, shelf: Option<Router>) -> Self {
        let castlist = Fake::start(common::castlist_routes()).await;
        let pagetray = Fake::start(pagetray).await;
        let shelf = match shelf {
            Some(routes) => Some(Fake::start(routes).await),
            None => None,
        };
        let settings = Settings {
            artifact_shelf: shelf.as_ref().map(Fake::url),
            ..common::settings(&castlist.url(), &pagetray.url())
        };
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

/// 分けなければ（`CALLBOARD_PAGETRAY_URL` だけ）、ページと file もメッセージも pagetray に聞く。入口は pagetray の節 1 つ。
#[tokio::test]
async fn 分けなければ_どの問いも_pagetray_に聞く() {
    let app = Split::start(upstream("1.1.1"), None).await;
    open_all(&app).await;
    let mut want: Vec<String> = SHELF_PATHS.iter().map(|p| (*p).to_owned()).collect();
    want.extend([
        "/api/messages".to_owned(),
        "/api/messages/facets".to_owned(),
    ]);
    want.sort();
    assert_eq!(paths(&app.pagetray), want);

    let (_, body) = app.send(get("/")).await;
    let pagetray = section(&body, "pagetray").expect("pagetray の節");
    assert!(pagetray.contains("<code>1.1.1</code>"), "{pagetray}");
    assert!(pagetray.contains("href=\"/pages/\""), "{pagetray}");
    assert!(pagetray.contains("href=\"/messages\""), "{pagetray}");
    assert_eq!(section(&body, "artifact-shelf"), None, "{body}");
}

/// 設定を読む所から: `CALLBOARD_ARTIFACT_SHELF_URL` が空か、pagetray と同じ所なら、分けない。
#[test]
fn 空か_pagetray_と同じ所なら_分けない() {
    for shelf in [None, Some(""), Some("http://pagetray.box:8080/")] {
        let settings = Settings::read(|name| match name {
            "CALLBOARD_CASTLIST_URL" => Some("http://castlist.box:8080".to_owned()),
            "CALLBOARD_PAGETRAY_URL" => Some("http://pagetray.box:8080".to_owned()),
            "CALLBOARD_ARTIFACT_SHELF_URL" => shelf.map(str::to_owned),
            _ => None,
        })
        .unwrap();
        assert_eq!(settings.artifact_shelf, None, "{shelf:?}");
    }
}

/// 分ければ、ページと file（上げる道も）は artifact-shelf に、メッセージの記録は pagetray に聞く。入口は 2 つの節に分け、
/// それぞれの版を出す。本文の link の頭は替わらない（`CALLBOARD_PAGETRAY_LINK_URL`）。
#[tokio::test]
async fn 分ければ_ページと_file_は_artifact_shelf_に_メッセージは_pagetray_に聞く() {
    let app = Split::start(upstream("3.0.0"), Some(upstream("1.0.0"))).await;
    open_all(&app).await;
    let shelf = app.shelf.as_ref().unwrap();
    assert_eq!(paths(shelf), SHELF_PATHS);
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

/// 分けた時、artifact-shelf が止まっていれば、ページの画面と上げる道は artifact-shelf の名で 503 を返し、メッセージの画面は
/// 動く。入口は artifact-shelf だけを届かないと書く。
#[tokio::test]
async fn 分けた時_artifact_shelf_が止まっても_メッセージは見られる() {
    let castlist = Fake::start(common::castlist_routes()).await;
    let pagetray = Fake::start(upstream("3.0.0")).await;
    let settings = Settings {
        artifact_shelf: Some(common::nowhere().await),
        ..common::settings(&castlist.url(), &pagetray.url())
    };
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

/// 分ければ、pagetray（message-record）と artifact-shelf（ページ・file・返事・レビュー）の両方につなぎ、知らせ 1 つずつ
/// 届いた順に混ぜる。塊の途中で切れた知らせに、もう一方の知らせは割り込まない。どちらかが閉じれば、流れも終わる。
#[tokio::test]
async fn 分ければ_2_つの知らせを_1_つずつ混ぜる() {
    let (pagetray, to_pagetray) = with_events(upstream("3.0.0"));
    let (shelf, to_shelf) = with_events(upstream("1.0.0"));
    let app = Split::start(pagetray, Some(shelf)).await;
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
    assert_eq!(events_seen(app.shelf.as_ref().unwrap()), 1);

    // artifact-shelf が閉じれば（起こし直しなど）、pagetray が開いていても流れは終わる（browser が両方につなぎ直す）。
    drop(to_shelf);
    assert_eq!(chunk(&mut body).await, None);
    drop(to_pagetray);
}

/// 分けなければ（書かない・pagetray と同じ所）、pagetray に 1 度だけつなぎ、届いた塊をそのまま流す（同じ知らせを 2 度流さない）。
#[tokio::test]
async fn 分けなければ_知らせには_1_度だけつなぐ() {
    let (routes, tx) = with_events(upstream("1.1.1"));
    let castlist = Fake::start(common::castlist_routes()).await;
    let pagetray = Fake::start(routes).await;
    // pagetray と同じ所を artifact-shelf に書いても、分けない。
    let settings = Settings::read(|name| match name {
        "CALLBOARD_CASTLIST_URL" => Some(castlist.url()),
        "CALLBOARD_PAGETRAY_URL" | "CALLBOARD_ARTIFACT_SHELF_URL" => Some(pagetray.url()),
        _ => None,
    })
    .unwrap();
    let router = callboard::app(&settings);
    let (status, mut body) = listen(&router).await;
    assert_eq!(status, StatusCode::OK);
    for sent in [
        "data: {\"path\":\"/p/A-1/plan-1.html\"}\n\n",
        "event: message-record\ndata: {}\n\n",
        // 分けなければ切り直さない（塊のまま流す）。
        "event: file\ndata: {",
    ] {
        tx.send(sent).unwrap();
        assert_eq!(chunk(&mut body).await.as_deref(), Some(sent));
    }
    quiet(&mut body).await;
    assert_eq!(events_seen(&pagetray), 1);
    drop(tx);
    assert_eq!(chunk(&mut body).await, None);
}

/// 分けた時、どちらかにつなげなければ、503 `Unavailable`（つなげなかった方の名を書く。1 つの時と同じ扱い。browser は
/// 少し待ってつなぎ直す）。
#[tokio::test]
async fn 分けた時_どちらかにつなげなければ_503() {
    // artifact-shelf が止まっている。
    let castlist = Fake::start(common::castlist_routes()).await;
    let (routes, _to_pagetray) = with_events(upstream("3.0.0"));
    let pagetray = Fake::start(routes).await;
    let settings = Settings {
        artifact_shelf: Some(common::nowhere().await),
        ..common::settings(&castlist.url(), &pagetray.url())
    };
    let (status, headers, body) =
        common::send(&callboard::app(&settings), get("/api/pagetray/events")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(common::error_type(&headers), "Unavailable");
    assert!(
        body.contains("artifact-shelf に聞けません（つながりません）"),
        "{body}"
    );

    // pagetray に知らせの道が無い（404）。
    let (shelf, _to_shelf) = with_events(upstream("1.0.0"));
    let app = Split::start(upstream("3.0.0"), Some(shelf)).await;
    let (status, headers, body) = common::send(&app.router, get("/api/pagetray/events")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(common::error_type(&headers), "Unavailable");
    assert!(body.contains("pagetray に聞けません"), "{body}");
}
