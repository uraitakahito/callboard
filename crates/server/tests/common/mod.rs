//! 試験の道具: castlist・artifact-shelf・pagetray の代わりに、決めた答えを返す偽の server を process の中に立て、callboard の
//! Router を直に呼ぶ。
// 試験ごとに使う物が違う。
#![allow(dead_code)]

pub mod castlist;
pub mod four_keys;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get as route;
use callboard::config::{Apps, Base, Settings};
use http_body_util::BodyExt;
use tower::ServiceExt;

/// 偽の server が受けた要求 1 つ。
#[derive(Clone, Debug)]
pub struct Seen {
    pub method: String,
    /// path と引数（`/api/graph?label=…`）。
    pub uri: String,
    pub headers: HeaderMap,
}

impl Seen {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }
}

/// 偽の castlist か pagetray。127.0.0.1 の空いた port で待ち、受けた要求を残す。落とすと止まる。
pub struct Fake {
    pub addr: SocketAddr,
    seen: Arc<Mutex<Vec<Seen>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Fake {
    /// この道で起こす。
    pub async fn start(routes: Router) -> Self {
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let record = seen.clone();
        let routes = routes.layer(middleware::from_fn(move |request: Request, next: Next| {
            record.lock().unwrap().push(Seen {
                method: request.method().to_string(),
                uri: request.uri().to_string(),
                headers: request.headers().clone(),
            });
            next.run(request)
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            axum::serve(listener, routes).await.unwrap();
        });
        Self { addr, seen, task }
    }

    /// 聞く先（`http://127.0.0.1:<port>`）。
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// 受けた要求（受けた順）。
    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

/// だれも待っていない所（`127.0.0.1:1`）。
///
/// 空いた口を取って放した所にすると、並んで走る別の試験の偽の server が同じ口を取ることがあり、頼みがそこに届いて
/// 試験が揺れた（AI-56。Linux では手放した口がまた渡る）。番号 1 は、OS が `127.0.0.1:0` で渡す帯（既定で Linux は
/// 32768〜、macOS は 49152〜）の外なので、並ぶ試験の偽の server が取ることは無い。待ち受ける物が居れば、揺れでなく、
/// ここで落ちる。
pub const NOWHERE: &str = "127.0.0.1:1";

/// だれも待っていない所の URL（つなぐと、すぐ断られる）。
pub async fn nowhere() -> String {
    assert_refused(NOWHERE);
    format!("http://{NOWHERE}")
}

/// `addr` へつなぎ、すぐ断られる（ECONNREFUSED）ことを確かめる。つながった・待たされた時は、訳を書いて落ちる。
pub fn assert_refused(addr: &str) {
    let to = addr.parse().unwrap();
    match std::net::TcpStream::connect_timeout(&to, Duration::from_secs(2)) {
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => {}
        Ok(_) => panic!(
            "{addr} で何かが待ち受けている。だれも待っていない所の試験は、この環境では流せない"
        ),
        Err(e) => panic!(
            "{addr} へつなぐと、断られずに {e} になった。だれも待っていない所の試験は、この環境では流せない"
        ),
    }
}

pub fn json(status: StatusCode, body: &str) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "application/json")],
        body.to_owned(),
    )
        .into_response()
}

/// castlist の `/healthz` の答え。
pub fn castlist_health(version: &str) -> Response {
    json(
        StatusCode::OK,
        &serde_json::json!({"status": "ok", "version": version, "now": "2026-11-27T00:00:00Z"})
            .to_string(),
    )
}

/// pagetray の `/healthz` の答え。
pub fn pagetray_health(version: &str) -> Response {
    json(
        StatusCode::OK,
        &serde_json::json!({"status": "ok", "version": version}).to_string(),
    )
}

/// 生きている偽の castlist（版 1.0.0）と pagetray（版 1.1.1）の道。
pub fn castlist_routes() -> Router {
    Router::new().route("/healthz", route(|| async { castlist_health("1.0.0") }))
}

/// 生きている偽の artifact-shelf（版 1.0.0）。新着の知らせ（`/api/events`）は、つないだまま何も流さない。
pub fn shelf_routes() -> Router {
    Router::new()
        .route("/healthz", route(|| async { pagetray_health("1.0.0") }))
        .route(
            "/api/events",
            route(|| async {
                (
                    [
                        (header::CONTENT_TYPE, "text/event-stream"),
                        (header::CACHE_CONTROL, "no-cache"),
                    ],
                    Body::from_stream(futures_util::stream::pending::<
                        Result<axum::body::Bytes, std::convert::Infallible>,
                    >()),
                )
            }),
        )
}

/// 生きている偽の four-keys（版 0.1.1）。`/healthz` の答えは castlist と同じ形（status・version・now）。
pub fn four_keys_routes() -> Router {
    Router::new().route("/healthz", route(|| async { castlist_health("0.1.1") }))
}

pub fn pagetray_routes() -> Router {
    Router::new().route("/healthz", route(|| async { pagetray_health("1.1.1") }))
}

/// メッセージを返す偽の pagetray（tests/thread.rs と tests/network.rs の課題のパネル）。ListMessages は Key の完全一致（`key`）で絞って
/// 新しい順に返し、候補（GetMessageFacets）は `keys`。
pub fn pagetray_messages(records: Vec<serde_json::Value>, keys: &[&str]) -> Router {
    pagetray_messages_slow(records, keys, Duration::ZERO)
}

/// [`pagetray_messages`] と同じだが、記録の道（`/api/messages`）が `delay` だけ待ってから答える（遅い pagetray）。
pub fn pagetray_messages_slow(
    records: Vec<serde_json::Value>,
    keys: &[&str],
    delay: Duration,
) -> Router {
    use axum::extract::RawQuery;
    use serde_json::{Value, json};
    let facets = json!({
        "states": [], "to": [], "from": [], "projects": [],
        "keys": keys.iter().map(|k| json!({ "value": k, "count": 1 })).collect::<Vec<_>>(),
    });
    pagetray_routes()
        .route(
            "/api/messages",
            route(move |RawQuery(query): RawQuery| {
                let records = records.clone();
                async move {
                    tokio::time::sleep(delay).await;
                    let query = query.unwrap_or_default();
                    let key = query
                        .split('&')
                        .find_map(|p| p.strip_prefix("key="))
                        .unwrap_or_default()
                        .to_owned();
                    let mut found: Vec<Value> =
                        records.into_iter().filter(|m| m["key"] == key).collect();
                    found.reverse();
                    json(StatusCode::OK, &json!({ "messages": found }).to_string())
                }
            }),
        )
        .route(
            "/api/messages/facets",
            route(move || {
                let facets = facets.clone();
                async move { json(StatusCode::OK, &facets.to_string()) }
            }),
        )
}

/// link の頭（試験の値。聞く先と違う所にして、取り違えを見分ける）。
pub const ARTIFACT_SHELF_LINK: &str = "http://127.0.0.1:18801";

/// 設定。ページと file（artifact-shelf）も `pagetray` に聞く（偽の server 1 つで、両方の道を答える。本物の設定では断る形だが、
/// 道と JSON が同じなので、一覧やメッセージの試験はこれで足りる）。分ける試験は [`settings_split`]。
pub fn settings(castlist: &str, pagetray: &str) -> Settings {
    settings_split(castlist, pagetray, pagetray)
}

/// 設定（artifact-shelf と pagetray を別の偽の server に聞く）。
pub fn settings_split(castlist: &str, pagetray: &str, shelf: &str) -> Settings {
    Settings {
        listen: "127.0.0.1:0".to_owned(),
        castlist: castlist.to_owned(),
        pagetray: pagetray.to_owned(),
        artifact_shelf: Base {
            api: shelf.to_owned(),
            link: ARTIFACT_SHELF_LINK.to_owned(),
        },
        four_keys: None,
        actions_stopwatch: None,
        apps: Apps::default(),
        exchanges_since: None,
    }
}

/// 偽の castlist と pagetray（と、分けた時の artifact-shelf）と、それを呼ぶ callboard の Router。
pub struct App {
    pub castlist: Fake,
    /// メッセージの記録の偽の server。[`App::start_with`] では、ページと file もここが答える。
    pub pagetray: Fake,
    /// ページと file の偽の server（[`App::start_split`] の時だけ）。
    pub shelf: Option<Fake>,
    pub router: Router,
}

impl App {
    /// 生きている偽の 2 つで起こす。
    pub async fn start() -> Self {
        Self::start_with(
            castlist_routes(),
            pagetray_routes(),
            callboard::Config::default(),
        )
        .await
    }

    /// ページと file も `pagetray` の偽の server に聞く。新着の知らせ（`/api/events`）は、同じ偽の server に 2 度つなぐので、
    /// 知らせの試験は [`App::start_split`] を使う。
    pub async fn start_with(castlist: Router, pagetray: Router, config: callboard::Config) -> Self {
        let castlist = Fake::start(castlist).await;
        let pagetray = Fake::start(pagetray).await;
        let router = callboard::app_with(&settings(&castlist.url(), &pagetray.url()), config);
        Self {
            castlist,
            pagetray,
            shelf: None,
            router,
        }
    }

    /// artifact-shelf を別の偽の server（`shelf`）に分けて起こす。
    pub async fn start_split(
        castlist: Router,
        pagetray: Router,
        shelf: Router,
        config: callboard::Config,
    ) -> Self {
        let castlist = Fake::start(castlist).await;
        let pagetray = Fake::start(pagetray).await;
        let shelf = Fake::start(shelf).await;
        let router = callboard::app_with(
            &settings_split(&castlist.url(), &pagetray.url(), &shelf.url()),
            config,
        );
        Self {
            castlist,
            pagetray,
            shelf: Some(shelf),
            router,
        }
    }

    /// 生きている偽の castlist と pagetray に、偽の four-keys（`four_keys`）を足して起こす。four-keys の偽の server も返す。
    pub async fn start_four_keys(four_keys: Router) -> (Self, Fake) {
        let castlist = Fake::start(castlist_routes()).await;
        let pagetray = Fake::start(pagetray_routes()).await;
        let four_keys = Fake::start(four_keys).await;
        let settings = Settings {
            four_keys: Some(four_keys.url()),
            ..settings(&castlist.url(), &pagetray.url())
        };
        let router = callboard::app_with(&settings, callboard::Config::default());
        (
            Self {
                castlist,
                pagetray,
                shelf: None,
                router,
            },
            four_keys,
        )
    }

    pub async fn send(&self, request: Request) -> (StatusCode, HeaderMap, String) {
        send(&self.router, request).await
    }

    /// `GET` の答えの本文（200 のはず）。
    pub async fn html(&self, path: &str) -> String {
        let (status, _, body) = self.send(get(path)).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        body
    }
}

pub async fn send(router: &Router, request: Request) -> (StatusCode, HeaderMap, String) {
    let response = router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

/// host の browser からの `GET`。
pub fn get(path: &str) -> Request {
    with_host("GET", path, "127.0.0.1:8803")
}

pub fn with_host(method: &str, path: &str, host: &str) -> Request {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, host)
        .body(Body::empty())
        .unwrap()
}

/// 誤りの答えの型の名（header `X-Amzn-Errortype`）。
pub fn error_type(headers: &HeaderMap) -> &str {
    headers
        .get("x-amzn-errortype")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}

/// 少し待ってから答える道（時間切れの試験）。
pub fn slow(wait: Duration, answer: fn() -> Response) -> Router {
    Router::new().route(
        "/healthz",
        route(move || async move {
            tokio::time::sleep(wait).await;
            answer()
        }),
    )
}

/// どの画面も `<head>` で読む、字の差し替えの script 4 つ（AI-50。i18next・訳 2 つ・i18n.js）を外した HTML。
/// 4 つが `<head>` に、この順で 1 つずつ、属性は src だけで中身の無い tag（`<script src="…"></script>`）であることも見る
/// （無ければ落とす）。画面の中の script を数える試験が使う。
#[allow(dead_code)]
pub fn without_i18n_scripts(body: &str) -> String {
    let head = &body[..body.find("</head>").expect("</head> が無い")];
    let mut out = body.to_owned();
    let mut last = 0;
    // (src の頭, ?v= の後に 12 桁の 16 進が続くか)
    for (src, versioned) in [
        ("/static/vendor/i18next-27.2.9.min.js", false),
        ("/static/locales/ja.js?v=", true),
        ("/static/locales/en.js?v=", true),
        ("/static/i18n.js?v=", true),
    ] {
        let prefix = format!("<script src=\"{src}");
        let at = head
            .find(&prefix)
            .unwrap_or_else(|| panic!("{prefix} が head に無い: {head}"));
        assert!(at >= last, "{prefix} の順が違う: {head}");
        last = at;
        assert_eq!(body.matches(&prefix).count(), 1, "{prefix} が 1 つでない");
        let rest = &head[at + prefix.len()..];
        let digits = if versioned { 12 } else { 0 };
        assert!(
            rest[..digits].bytes().all(|b| b.is_ascii_hexdigit()),
            "{}",
            &rest[..digits]
        );
        assert!(
            rest[digits..].starts_with("\"></script>"),
            "{prefix} の tag が src だけの中身の無い形でない: {}",
            &rest[..rest.len().min(80)]
        );
        let tag = format!("{prefix}{}\"></script>", &rest[..digits]);
        let start = out.find(&tag).unwrap();
        out.replace_range(start..start + tag.len(), "");
    }
    out
}

/// 鍵の日本語の字（`static/locales/ja.json`。数で言い分ける鍵は `_other`）に、`values` の `{{名}}` を入れた物。
pub fn ja_text(key: &str, values: &serde_json::Value) -> String {
    let ja: serde_json::Value =
        serde_json::from_str(include_str!("../../../../static/locales/ja.json")).unwrap();
    let mut node = &ja;
    for part in key.split('.') {
        node = &node[part];
    }
    let text = node
        .as_str()
        .or_else(|| {
            let (head, last) = key.rsplit_once('.')?;
            let mut node = &ja;
            for part in head.split('.') {
                node = &node[part];
            }
            node[format!("{last}_other")].as_str()
        })
        .unwrap_or_else(|| panic!("{key} が ja.json に無い"))
        .to_owned();
    // 元の字を 1 度だけ走って {{名}} を引く（サーバーの fill と同じ引き方。入れた値の中の {{…}} は置き換えない）。
    let values = values.as_object();
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("{{") {
        out.push_str(&rest[..at]);
        let Some(end) = rest[at + 2..].find("}}") else {
            out.push_str(&rest[at..]);
            rest = "";
            break;
        };
        let name = &rest[at + 2..at + 2 + end];
        match values.and_then(|v| v.get(name)) {
            Some(value) => out.push_str(&ja_value(value)),
            None => out.push_str(&rest[at..at + 4 + end]),
        }
        rest = &rest[at + 4 + end..];
    }
    out.push_str(rest);
    out
}

/// 差し込む値の日本語の字。入れ子の字（`{"$t":…,"values":…}`）と名の並び（`{"$join":[…],"sep":…}`）は、日本語で組む。
fn ja_value(value: &serde_json::Value) -> String {
    if let Some(key) = value.get("$t").and_then(serde_json::Value::as_str) {
        return ja_text(key, value.get("values").unwrap_or(&serde_json::json!({})));
    }
    if let Some(items) = value.get("$join").and_then(serde_json::Value::as_array) {
        let sep = ja_text(value["sep"].as_str().unwrap(), &serde_json::json!({}));
        return items.iter().map(ja_value).collect::<Vec<_>>().join(&sep);
    }
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

/// 鍵を付けた `<span data-i18n="…" …>字</span>` だけの字なら、中の字を返す（ほかは、そのまま）。数の字（`230k` など）の
/// 鍵と値は、[`tokens`] の試験が見る。
pub fn unwrap_text(cell: &str) -> &str {
    match cell.strip_prefix("<span data-i18n=\"") {
        Some(rest) if cell.ends_with("</span>") && cell.matches("<span").count() == 1 => {
            let start = rest.find('>').unwrap() + 1;
            &rest[start..rest.len() - "</span>".len()]
        }
        _ => cell,
    }
}

/// トークンの数の字（`common.tokens`）の要素。`{k}k`（日本語も英語も同じ形）。値は数の部分だけ（`k` は千の数）。
pub fn tokens(k: &str) -> String {
    format!(
        "<span data-i18n=\"common.tokens\" data-i18n-options=\"{{&#34;k&#34;:&#34;{k}&#34;}}\">{k}k</span>"
    )
}

/// askama と callboard が数字の形で逃がした字（`&#60;` など）を戻す。
pub fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("&#") {
        out.push_str(&rest[..at]);
        let end = rest[at..].find(';').unwrap();
        let code: u32 = rest[at + 2..at + end].parse().unwrap();
        out.push(char::from_u32(code).unwrap());
        rest = &rest[at + end + 1..];
    }
    out.push_str(rest);
    out
}

/// HTML の 1 つの tag（`tag` は `<名 …>` の字）の、属性 `name` の値（逃がしたまま）。
fn attr_in<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!(" {name}=\"");
    let at = tag.find(&needle)? + needle.len();
    Some(&tag[at..at + tag[at..].find('"')?])
}

/// 画面の鍵の決まりを見る（`what` は落ちた時に出す名）:
/// - `data-i18n` の要素は子の要素を持たない（英語の時は textContent で丸ごと替えるので、子は消える）。
/// - サーバーが書いた字は、鍵の日本語の字に `data-i18n-options` の値を入れた物と同じ（ブラウザーは日本語の時に差し替えない）。
/// - `data-i18n` と `data-i18n-attr` の鍵は、みな `ja.json` にある。属性の字も、鍵の日本語の字に値を入れた物と同じ。
pub fn check_i18n(what: &str, body: &str) {
    let mut seen = 0;
    for (at, _) in body.match_indices(" data-i18n") {
        let open = body[..at].rfind('<').unwrap();
        let tag_end = at + body[at..].find('>').unwrap();
        let tag = &body[open..=tag_end];
        let values: serde_json::Value = attr_in(tag, "data-i18n-options").map_or_else(
            || serde_json::json!({}),
            |raw| {
                serde_json::from_str(&unescape(raw))
                    .unwrap_or_else(|e| panic!("{what}: {e}: {tag}"))
            },
        );
        if body[at..].starts_with(" data-i18n=\"") {
            seen += 1;
            let key = attr_in(tag, "data-i18n").unwrap();
            let text = &body[tag_end + 1..tag_end + 1 + body[tag_end + 1..].find('<').unwrap()];
            assert_eq!(
                unescape(text),
                ja_text(key, &values),
                "{what} の {key}: {tag}"
            );
            let name = &tag[1..tag.find([' ', '>']).unwrap()];
            let after = &body[tag_end + 1 + text.len()..];
            assert!(
                after.starts_with(&format!("</{name}>")),
                "{what} の {key} の要素（{name}）が子を持つ: {}",
                &after[..after.len().min(80)]
            );
        } else if body[at..].starts_with(" data-i18n-attr=\"") {
            seen += 1;
            for pair in attr_in(tag, "data-i18n-attr").unwrap().split(';') {
                let (name, key) = pair
                    .split_once(':')
                    .unwrap_or_else(|| panic!("{what}: {tag}"));
                let value = attr_in(tag, name.trim())
                    .unwrap_or_else(|| panic!("{what} の {name} が無い: {tag}"));
                assert_eq!(
                    unescape(value),
                    ja_text(key.trim(), &values),
                    "{what} の属性 {pair}: {tag}"
                );
            }
        }
    }
    assert!(seen > 0, "{what} に鍵が無い");
}

/// 頭の帯（`<nav class="screens">`）で、`href` の項目にだけ今の画面の印（`aria-current="page"`）が付いていること（t-u84a）。
pub fn assert_here(page: &str, href: &str) {
    let start = page
        .find("<nav class=\"screens\"")
        .unwrap_or_else(|| panic!("画面の帯が無い: {page}"));
    let nav = &page[start..];
    let nav = &nav[..nav.find("</nav>").expect("帯の終わり")];
    assert_eq!(nav.matches("aria-current").count(), 1, "{href}: {nav}");
    let at = nav
        .find(&format!("<a href=\"{href}\" "))
        .unwrap_or_else(|| panic!("{href}: {nav}"));
    let link = &nav[at..at + nav[at..].find('>').unwrap()];
    assert!(link.ends_with(" aria-current=\"page\""), "{link}");
}
