//! 入口の画面（`GET /`）と、どの画面にも出す頭の link・誤りの画面・CSS。
mod common;

use std::time::Duration;

use axum::Router;
use axum::http::{Request, StatusCode, header};
use axum::routing::get as route_get;
use common::{ARTIFACT_SHELF_LINK, App, get};

/// `id` の `<section>` の中身。
fn section<'a>(body: &'a str, id: &str) -> &'a str {
    let open = format!("<section id=\"{id}\">");
    let start = body
        .find(&open)
        .unwrap_or_else(|| panic!("{id} の節が無い: {body}"));
    let rest = &body[start..];
    &rest[..rest.find("</section>").expect("節の終わり")]
}

#[tokio::test]
async fn 入口は_castlist_と_pagetray_がつながっていることと版を出す() {
    let app = App::start().await;
    let body = app.html("/").await;
    let castlist = section(&body, "castlist");
    assert!(castlist.contains("つながっています"), "{castlist}");
    assert!(castlist.contains("<code>1.0.0</code>"), "{castlist}");
    let pagetray = section(&body, "pagetray");
    assert!(pagetray.contains("つながっています"), "{pagetray}");
    assert!(pagetray.contains("<code>1.1.1</code>"), "{pagetray}");
    assert!(!body.contains("届きません"), "{body}");
}

#[tokio::test]
async fn 入口の説明の文は_four_keys_も挙げる() {
    let app = App::start().await;
    let body = app.html("/").await;
    let legend = body
        .split("<p class=\"legend\" data-i18n=\"home.legend\">")
        .nth(1)
        .and_then(|rest| rest.split("</p>").next())
        .unwrap_or_else(|| panic!("説明の文が無い: {body}"));
    assert!(legend.contains("開発の 4 つの数（four-keys）"), "{legend}");
    // 英語の訳も同じく挙げる。
    let en: serde_json::Value =
        serde_json::from_str(include_str!("../../../static/locales/en.json")).unwrap();
    let en = en["home"]["legend"].as_str().unwrap();
    assert!(en.contains("(four-keys)"), "{en}");
}

#[tokio::test]
async fn 呼ぶ先には_host_127_0_0_1_で聞き_browser_の_header_を渡さない() {
    let app = App::start_split(
        common::castlist_routes(),
        common::pagetray_routes(),
        common::shelf_routes(),
        callboard::Config::default(),
    )
    .await;
    let request = Request::get("/")
        .header(header::HOST, "localhost:8803")
        .header(header::ORIGIN, "http://localhost:8803")
        .header(header::COOKIE, "a=b")
        .header(header::REFERER, "http://localhost:8803/x")
        .body(axum::body::Body::empty())
        .unwrap();
    assert_eq!(app.send(request).await.0, StatusCode::OK);
    for fake in [&app.castlist, &app.pagetray, app.shelf.as_ref().unwrap()] {
        let seen = fake.seen();
        assert_eq!(seen.len(), 1, "{seen:?}");
        assert_eq!(seen[0].method, "GET");
        assert_eq!(seen[0].uri, "/healthz");
        assert_eq!(seen[0].header("host"), Some("127.0.0.1"));
        for name in ["origin", "cookie", "referer"] {
            assert_eq!(seen[0].header(name), None, "{name}");
        }
    }
}

#[tokio::test]
async fn 入口と頭の_link_は_どの画面も_callboard_の道で指す() {
    let app = App::start().await;
    let body = app.html("/").await;
    // castlist の 4 つの画面は callboard に移したので、callboard の中の道を指す。
    let castlist = section(&body, "castlist");
    for (name, path, key) in [
        ("相関図", "/graph/network", "nav.network"),
        ("使用量", "/usage/", "nav.usage"),
    ] {
        let link = format!("<a href=\"{path}\" data-i18n=\"{key}\">{name}</a>");
        assert!(castlist.contains(&link), "{link}: {castlist}");
    }
    assert!(!body.contains(":8802"), "{body}");
    // ページの一覧は artifact-shelf の節、メッセージは pagetray の節（どちらの画面も callboard にある）。
    let shelf = section(&body, "artifact-shelf");
    let link = "<a href=\"/pages/\" data-i18n=\"home.artifactShelf.pages\">ページの一覧</a>";
    assert!(shelf.contains(link), "{link}: {shelf}");
    let pagetray = section(&body, "pagetray");
    let link = "<a href=\"/messages\" data-i18n=\"nav.messages\">メッセージ</a>";
    assert!(pagetray.contains(link), "{link}: {pagetray}");
    assert!(!body.contains(ARTIFACT_SHELF_LINK), "{body}");
    // 前のセッションの頁（t-q7bu の 5.0.0 で消した）は、入口にも頭の帯にも出さない。
    assert!(!body.contains("/actors"), "{body}");
    // 頭の link（どの画面にも出す）。無い道の画面にも出る。
    let (_, _, missing) = app.send(get("/no/such")).await;
    for page in [&body, &missing] {
        let nav = &page[page.find("<nav").unwrap()..page.find("</nav>").unwrap()];
        for link in [
            "<a href=\"/graph/network\" data-i18n=\"nav.network\">相関図</a>",
            "<a href=\"/usage/\" data-i18n=\"nav.usage\">使用量</a>",
            "<a href=\"/pages/\" data-i18n=\"nav.pages\">ページ</a>",
            "<a href=\"/messages\" data-i18n=\"nav.messages\">メッセージ</a>",
        ] {
            assert!(nav.contains(link), "{link}: {nav}");
        }
        assert!(page.contains("<a class=\"home\" href=\"/\">callboard</a>"));
    }
    // タイムライン（AI-47 で消した）は、入口にも頭の帯にも出さない。
    assert!(!body.contains("/graph/timeline"), "{body}");
    assert!(!body.contains("nav.timeline"), "{body}");
    // 聞く先（container の中の名）は、画面に出さない。
    for fake in [&app.castlist, &app.pagetray] {
        assert!(!body.contains(&fake.url()), "{body}");
    }
}

#[tokio::test]
async fn 入口と誤りの画面は_頭の帯のどの項目にも今の画面の印を付けない() {
    // 印の付く画面は、画面ごとの試験が common::assert_here で見る（t-u84a）。
    let app = App::start().await;
    let (_, _, missing) = app.send(get("/no/such")).await;
    for page in [app.html("/").await, missing] {
        assert!(!page.contains("aria-current"), "{page}");
    }
}

/// 頭の帯の右の「ほかの画面」（`<nav class="apps">`）の中身。
fn apps_nav(page: &str) -> &str {
    let start = page
        .find("<nav class=\"apps\"")
        .unwrap_or_else(|| panic!("ほかの画面の帯が無い: {page}"));
    let rest = &page[start..];
    &rest[..rest.find("</nav>").expect("帯の終わり")]
}

#[tokio::test]
async fn 頭の帯に_heptascope_と_authzdesk_を_新しい_tab_で開く_link_を_どの画面にも出す() {
    let app = App::start().await;
    let home = app.html("/").await;
    let (_, _, missing) = app.send(get("/no/such")).await;
    for page in [&home, &missing] {
        // 今の画面の link（初めの nav）の後ろに、別の nav で出す。
        assert!(
            page.find("<nav class=\"screens\"").unwrap()
                < page.find("<nav class=\"apps\"").unwrap(),
            "{page}"
        );
        let apps = apps_nav(page);
        assert!(
            apps.contains(r#"aria-label="ほかの画面" data-i18n-attr="aria-label:nav.apps.label""#),
            "{apps}"
        );
        for link in [
            r#"<a href="http://127.0.0.1:8804/" target="_blank" rel="noopener" aria-label="heptascope（新しいタブで開く）" data-i18n-attr="aria-label:nav.apps.heptascope">heptascope</a>"#,
            r#"<a href="http://127.0.0.1:8805/" target="_blank" rel="noopener" aria-label="authzdesk（新しいタブで開く）" data-i18n-attr="aria-label:nav.apps.authzdesk">authzdesk</a>"#,
        ] {
            assert!(apps.contains(link), "{link}: {apps}");
        }
        common::check_i18n("頭の帯", page);
    }
}

#[tokio::test]
async fn 頭の帯の_heptascope_と_authzdesk_の_link_は_設定の頭を指す() {
    let castlist = common::Fake::start(common::castlist_routes()).await;
    let pagetray = common::Fake::start(common::pagetray_routes()).await;
    let settings = callboard::config::Settings {
        apps: callboard::config::Apps {
            heptascope: "http://127.0.0.1:18834".to_owned(),
            authzdesk: "http://localhost:18835".to_owned(),
        },
        ..common::settings(&castlist.url(), &pagetray.url())
    };
    let router = callboard::app(&settings);
    let (status, _, body) = common::send(&router, get("/")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let apps = apps_nav(&body);
    assert!(
        apps.contains(r#"<a href="http://127.0.0.1:18834/" target="_blank""#),
        "{apps}"
    );
    assert!(
        apps.contains(r#"<a href="http://localhost:18835/" target="_blank""#),
        "{apps}"
    );
    assert!(!body.contains(":8804") && !body.contains(":8805"), "{body}");
}

#[tokio::test]
async fn 呼ぶ先が止まっていても入口は_200_で_届かないことと訳を書く() {
    let down = common::nowhere().await;
    let pagetray = common::Fake::start(common::pagetray_routes()).await;
    let router = callboard::app(&common::settings(&down, &pagetray.url()));
    let (status, _, body) = common::send(&router, get("/")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let castlist = section(&body, "castlist");
    assert!(castlist.contains("届きません"), "{castlist}");
    assert!(castlist.contains("つながりません"), "{castlist}");
    assert!(
        castlist.contains(
            r#"<span class="muted" data-i18n="upstream.unreachable">つながりません</span>"#
        ),
        "{castlist}"
    );
    // 聞く先の URL は出さない。
    assert!(!body.contains(&down), "{body}");
    assert!(section(&body, "pagetray").contains("つながっています"));
}

#[tokio::test]
async fn 呼ぶ先の答えが_2xx_でない_読めない_遅い時は_それぞれの訳を書く() {
    let failing =
        || async { common::json(StatusCode::INTERNAL_SERVER_ERROR, r#"{"message":"x"}"#) };
    let app = App::start_with(
        Router::new().route("/healthz", route_get(failing)),
        Router::new().route(
            "/healthz",
            route_get(|| async { common::json(StatusCode::OK, "not json") }),
        ),
        callboard::Config::default(),
    )
    .await;
    let body = app.html("/").await;
    assert!(section(&body, "castlist").contains("500 が返りました"));
    assert!(section(&body, "pagetray").contains("答えを読めません"));

    // 形は JSON でも、status が ok でない・版が無い答えは、読めない物とする。
    let app = App::start_with(
        Router::new().route(
            "/healthz",
            route_get(|| async {
                common::json(StatusCode::OK, r#"{"status":"ng","version":"1"}"#)
            }),
        ),
        Router::new().route(
            "/healthz",
            route_get(|| async { common::json(StatusCode::OK, r#"{"status":"ok"}"#) }),
        ),
        callboard::Config::default(),
    )
    .await;
    let body = app.html("/").await;
    assert!(section(&body, "castlist").contains("答えを読めません"));
    assert!(section(&body, "pagetray").contains("答えを読めません"));

    // 1 秒で答えない呼ぶ先は、待たずに「時間内に答えがありません」と書く。
    let app = App::start_with(
        common::slow(Duration::from_secs(3), || common::castlist_health("1.0.0")),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let started = std::time::Instant::now();
    let body = app.html("/").await;
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(section(&body, "castlist").contains("時間内に答えがありません"));
    assert!(section(&body, "pagetray").contains("つながっています"));
}

#[tokio::test]
async fn 呼ぶ先の字は_html_で逃がす() {
    let app = App::start_with(
        Router::new().route(
            "/healthz",
            route_get(|| async { common::castlist_health("<script>alert(1)</script>&\"") }),
        ),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let body = app.html("/").await;
    assert!(
        !common::without_i18n_scripts(&body).contains("<script"),
        "{body}"
    );
    // askama は、数字の形で逃がす。
    assert!(
        body.contains("&#60;script&#62;alert(1)&#60;/script&#62;&#38;&#34;"),
        "{body}"
    );
}

#[tokio::test]
async fn 画面は_callboard_が配る_css_だけを読み_inline_の_script_と_style_が無い() {
    let app = App::start().await;
    let (_, _, missing) = app.send(get("/no/such")).await;
    for body in [app.html("/").await, missing] {
        let page = common::without_i18n_scripts(&body);
        for inline in ["<script", "<style", "style="] {
            assert!(!page.contains(inline), "{inline}: {body}");
        }
        // CSS の path には、中身の写しの頭が付く（中身が替われば path も替わる）。
        let at = body.find("<link rel=\"stylesheet\" href=\"").expect("CSS");
        let href = &body[at + 29..];
        let href = &href[..href.find('"').unwrap()];
        let (path, v) = href.split_once("?v=").expect("?v=");
        assert_eq!(path, "/static/site.css");
        assert!(
            v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()),
            "{v}"
        );
        let (status, headers, css) = app.send(get(href)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap(),
            "text/css; charset=utf-8"
        );
        assert_eq!(
            headers.get(header::CACHE_CONTROL).unwrap(),
            "public, max-age=31536000, immutable"
        );
        // 明るい色と暗い色の両方を持つ。
        assert!(css.contains("color-scheme: light dark"));
        assert!(css.contains("@media (prefers-color-scheme: dark)"));
    }
}

#[tokio::test]
async fn 画面は_tab_の印を名指し_callboard_が_svg_で配る() {
    let app = App::start().await;
    let (_, _, missing) = app.send(get("/no/such")).await;
    for body in [app.html("/").await, missing] {
        assert!(
            body.contains("<link rel=\"icon\" type=\"image/svg+xml\" href=\"/static/icon.svg\">"),
            "{body}"
        );
    }
    let (status, headers, body) = app.send(get("/static/icon.svg")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers.get(header::CONTENT_TYPE).unwrap(), "image/svg+xml");
    assert_eq!(
        headers.get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
        "nosniff"
    );
    // 絵だけ（script も、外の物を読む字も無い）。
    assert!(
        body.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""),
        "{body}"
    );
    for word in ["<script", "href", "url(", "style"] {
        assert!(!body.contains(word), "{word}");
    }
}

#[tokio::test]
async fn 無い道は_404_の画面で_入口への_link_を出す() {
    let app = App::start().await;
    for path in [
        "/no/such",
        "/actors/x/y",
        "/api/graph",
        "/api/castlist/actors",
        "/graph/tree",
        "/static/none.css",
    ] {
        let (status, headers, body) = app.send(get(path)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap(),
            "text/html; charset=utf-8",
            "{path}"
        );
        assert!(body.contains("<h1>404</h1>"), "{body}");
        assert!(body.contains("その画面はありません"), "{body}");
        assert!(
            body.contains("<a href=\"/\" data-i18n=\"error.home\">入口へ</a>"),
            "{body}"
        );
    }
    // 無い道では、呼ぶ先に聞かない。
    assert!(app.castlist.seen().is_empty());
}

#[tokio::test]
async fn four_keys_の聞く先が無ければ_入口の_four_keys_の節に設定が無いと書き_届かないとは書かない()
{
    let app = App::start().await;
    let body = app.html("/").await;
    let four_keys = section(&body, "four-keys");
    assert!(four_keys.contains("設定がありません"), "{four_keys}");
    assert!(!four_keys.contains("届きません"), "{four_keys}");
    assert!(!four_keys.contains("つながっています"), "{four_keys}");
    // 入口の「つながっています」は、castlist・artifact-shelf・pagetray の 3 つのまま（smoke の数え）。
    assert_eq!(body.matches("つながっています").count(), 3, "{body}");
    assert!(!body.contains("届きません"), "{body}");
    common::check_i18n("入口 four-keys 無し", &body);
}

#[tokio::test]
async fn four_keys_が生きていれば_入口に版を出し_host_127_0_0_1_で_healthz_を聞く() {
    let (app, four_keys) = App::start_four_keys(common::four_keys_routes()).await;
    let body = app.html("/").await;
    let section = section(&body, "four-keys");
    assert!(section.contains("つながっています"), "{section}");
    assert!(section.contains("<code>0.1.1</code>"), "{section}");
    assert!(!section.contains("設定がありません"), "{section}");
    let seen = four_keys.seen();
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0].uri, "/healthz");
    assert_eq!(seen[0].header("host"), Some("127.0.0.1"));
    assert_eq!(seen[0].header("origin"), None);
    common::check_i18n("入口 four-keys", &body);
}

#[tokio::test]
async fn four_keys_が答えなければ_入口は_200_で_four_keys_の節に届かないことと訳を書く() {
    let castlist = common::Fake::start(common::castlist_routes()).await;
    let pagetray = common::Fake::start(common::pagetray_routes()).await;
    let settings = callboard::config::Settings {
        four_keys: Some(common::nowhere().await),
        ..common::settings(&castlist.url(), &pagetray.url())
    };
    let router = callboard::app(&settings);
    let (status, _, body) = common::send(&router, get("/")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let four_keys = section(&body, "four-keys");
    assert!(four_keys.contains("届きません"), "{four_keys}");
    assert!(four_keys.contains("つながりません"), "{four_keys}");
    // ほかの呼ぶ先は、そのまま。
    assert!(section(&body, "castlist").contains("つながっています"));
}
