//! 画面: 入口（`/`）・
//! 相関図（`/graph/network`。前のタイムライン `/graph/timeline` と、前のセッションの一覧 `/actors/`・プロフィール `/actors/{id}` は、ここへ送る）・使用量（`/usage/`）・Four Keys（`/four-keys/`）・メッセージの一覧（`/messages`）・課題の一覧（`/messages/tasks`）・課題のやりとり（`/messages/tasks/{key}`）・
//! ページの一覧（`/pages/`）と、それが読む CSS（`/static/site.css`）と script（`/static/network.js` と束ねた network3d、
//! `/static/messages.js`、`/static/tasks.js`、`/static/pages.js`、取り込んだ i18next）。
//!
//! - サーバーが HTML を組んで返す（askama。`templates/`）。字はみな HTML として逃がす。
//!   script を使うのは相関図・メッセージの一覧・課題の一覧と課題のやりとり・ページの一覧だけで、callboard が配る file だけを読む（inline の script は無い）。
//! - CSP（[`crate::CSP`]）が inline の script と style を断るので、style は callboard が配る CSS の file だけ。
//! - ページの本文と file の中身は pagetray が持つ。ページの一覧の、本文の枠と file の link は、pagetray の link の頭
//!   （[`crate::config`]）で組む（[`pages`]）。
mod exchanges;
mod four_keys;
mod four_keys_summary;
pub(crate) mod i18n;
mod messages;
mod network;
mod network_ci;
mod network_lanes;
mod pages;
mod params;
mod presence;
mod session_panel;
mod task_panel;
mod tasks;
mod thread;
mod ticks;
mod time;
mod usage;
mod usage_chart;
mod usage_labels;
mod usage_summary;

use std::sync::{Arc, LazyLock};

use askama::Template;
use axum::Router;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use sha2::{Digest, Sha256};

use crate::App;
use crate::upstream::Health;
use crate::upstream::artifact_shelf::ARTIFACT_SHELF;
use crate::upstream::four_keys::FOUR_KEYS;
use crate::upstream::pagetray::PAGETRAY;
use i18n::{Text, filters};

pub use pages::csp as pages_csp;

// --- CSS と script ---

// 配る file は repo の static/ の物を、binary に埋め込む。
const SITE_CSS: &str = include_str!("../../../static/site.css");

/// 中身の写しの頭を `?v=` に付けた path。中身が替われば browser は読み直す（長く持たせてよい）。
pub(crate) fn versioned(path: &str, body: &str) -> String {
    let digest = Sha256::digest(body.as_bytes());
    let v: String = digest.iter().take(6).map(|b| format!("{b:02x}")).collect();
    format!("{path}?v={v}")
}

/// browser の tab に出す印（掲示の板）。画面が名指すので、browser は `/favicon.ico` を取りに来ない。
const ICON_SVG: &str = include_str!("../../../static/icon.svg");

/// 画面が browser に配る、取り込んだ script（i18next・束ねた network3d）の許しの文（static/vendor の LICENSE。
/// i18next の min.js は頭に許しの文を持たないので、ここで別に読めるようにする）。image の /licenses にも同じ file を置く。
/// 道と中身。画面の足（templates/base.html）が名指す。
pub(crate) const I18NEXT_LICENSE_PATH: &str = "/licenses/i18next-LICENSE";
pub(crate) const NETWORK3D_LICENSE_PATH: &str = "/licenses/network3d-LICENSES.txt";
const LICENSES: [(&str, &str); 2] = [
    (
        I18NEXT_LICENSE_PATH,
        include_str!("../../../static/vendor/i18next-LICENSE"),
    ),
    (
        NETWORK3D_LICENSE_PATH,
        include_str!("../../../static/vendor/network3d-LICENSES.txt"),
    ),
];

/// 相関図の 3D の library（three・3d-force-graph・three-spritetext・UnrealBloomPass を esbuild で束ねた物。vendor/network3d/）。
/// 名は版で替えないので、画面は中身の写しを付けた href（`?v=`）で読む。
const NETWORK3D_JS: &str = include_str!("../../../static/vendor/network3d.min.js");
const NETWORK3D_JS_PATH: &str = "/static/vendor/network3d.min.js";
/// 束ねた library が `<style>` で差し込む決まりを抜き出した CSS（CSP の `style-src 'self'` が差し込みを断るので、file で配る）。
const NETWORK3D_CSS: &str = include_str!("../../../static/vendor/network3d.css");
const NETWORK3D_CSS_PATH: &str = "/static/vendor/network3d.css";
static NETWORK3D_JS_HREF: LazyLock<String> =
    LazyLock::new(|| versioned(NETWORK3D_JS_PATH, NETWORK3D_JS));
static NETWORK3D_CSS_HREF: LazyLock<String> =
    LazyLock::new(|| versioned(NETWORK3D_CSS_PATH, NETWORK3D_CSS));

/// 相関図を描く、callboard の script。
const NETWORK_JS: &str = include_str!("../../../static/network.js");

/// メッセージの一覧（`/messages`）の、新着の知らせの script。
const MESSAGES_JS: &str = include_str!("../../../static/messages.js");

static MESSAGES_JS_HREF: LazyLock<String> =
    LazyLock::new(|| versioned("/static/messages.js", MESSAGES_JS));
/// ページの一覧（`/pages/`）の script（新着の知らせ・未読の印・file を上げる枠）。
const PAGES_JS: &str = include_str!("../../../static/pages.js");

static PAGES_JS_HREF: LazyLock<String> = LazyLock::new(|| versioned("/static/pages.js", PAGES_JS));
/// 課題の一覧（`/messages/tasks`）と課題のやりとり（`/messages/tasks/{key}`）の、新着の知らせの script。
const TASKS_JS: &str = include_str!("../../../static/tasks.js");

static TASKS_JS_HREF: LazyLock<String> = LazyLock::new(|| versioned("/static/tasks.js", TASKS_JS));
static CSS_HREF: LazyLock<String> = LazyLock::new(|| versioned("/static/site.css", SITE_CSS));
static NETWORK_JS_HREF: LazyLock<String> =
    LazyLock::new(|| versioned("/static/network.js", NETWORK_JS));

/// binary に埋め込んだ file を、長く持たせてよい答えで返す（path が中身ごとに替わるので）。
fn asset(content_type: &'static str, body: &'static str) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        body,
    )
        .into_response()
}

/// `GET /static/site.css`: 画面の CSS。
async fn site_css() -> Response {
    asset("text/css; charset=utf-8", SITE_CSS)
}

/// `GET /static/icon.svg`: browser の tab に出す印。path に中身の写しを付けないので、長くは持たせない。
async fn icon_svg() -> Response {
    (
        [
            (header::CONTENT_TYPE, "image/svg+xml"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        ICON_SVG,
    )
        .into_response()
}

/// `GET /licenses/<名>`: 取り込んだ script の許しの文（text）。path に中身の写しを付けないので、長くは持たせない。
fn license(body: &'static str) -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        body,
    )
        .into_response()
}

/// `GET /static/vendor/network3d.min.js`: 相関図の 3D の library（束ねた物）。
async fn network3d_js() -> Response {
    asset("application/javascript; charset=utf-8", NETWORK3D_JS)
}

/// `GET /static/vendor/network3d.css`: 束ねた library の CSS。
async fn network3d_css() -> Response {
    asset("text/css; charset=utf-8", NETWORK3D_CSS)
}

/// `GET /static/vendor/i18next-27.2.9.min.js`: 画面の字を差し替える i18next。
async fn i18next_js() -> Response {
    asset("application/javascript; charset=utf-8", i18n::I18NEXT_JS)
}

/// `GET /static/i18n.js`: 画面の字を差し替える script。
async fn i18n_js() -> Response {
    asset("application/javascript; charset=utf-8", i18n::I18N_JS)
}

/// `GET /static/locales/ja.js`: 日本語の字（i18next の JSON を、script に包んだ物）。
async fn locales_ja_js() -> Response {
    asset(
        "application/javascript; charset=utf-8",
        i18n::JA_JS.as_str(),
    )
}

/// `GET /static/locales/en.js`: 英語の字。
async fn locales_en_js() -> Response {
    asset(
        "application/javascript; charset=utf-8",
        i18n::EN_JS.as_str(),
    )
}

/// `GET /static/messages.js`: メッセージの一覧の、新着の知らせの script。
async fn messages_js() -> Response {
    asset("application/javascript; charset=utf-8", MESSAGES_JS)
}

/// `GET /static/pages.js`: ページの一覧の script。
async fn pages_js() -> Response {
    asset("application/javascript; charset=utf-8", PAGES_JS)
}

/// `GET /static/tasks.js`: 課題の一覧と課題のやりとりの script。
async fn tasks_js() -> Response {
    asset("application/javascript; charset=utf-8", TASKS_JS)
}

/// `GET /static/network.js`: 相関図を描く script。
async fn network_js() -> Response {
    asset("application/javascript; charset=utf-8", NETWORK_JS)
}

// --- 画面に出す形 ---

/// 種類の印。人（Product Manager）にだけ「人」を付け、AI には付けない（セッションはほとんど AI なので。Product Manager の頼み）。
fn kind_name(kind: &str) -> Option<Text> {
    (kind == "human").then(|| Text::new("common.kind.human"))
}

/// どの画面の頭にも出す、画面の間の link。castlist と pagetray の画面は、みな callboard に移した。
pub struct Nav {
    network: String,
    usage: String,
    /// Four Keys（開発の 4 つの数。four-keys の API から。t-9gxu）。
    four_keys: String,
    pages: String,
    messages: String,
    /// callboard の外の画面（頭の帯の右の「ほかの画面」。新しい tab で開く）。どれも入口（`<頭>/`）を指す。
    heptascope: String,
    authzdesk: String,
}

impl Nav {
    pub fn new(apps: &crate::config::Apps) -> Self {
        Self {
            // 相関図は callboard に移した。前のセッションの一覧とプロフィールの道は、相関図へ送る（t-q7bu）。
            network: "/graph/network".to_owned(),
            // 使用量（トークンの数と額。castlist 2.1.0 の ListUsage から）。
            usage: usage::PATH.to_owned(),
            // Four Keys（four-keys の聞く先が無くても、頁は「設定がありません」と出すので、いつも出す）。
            four_keys: four_keys::PATH.to_owned(),
            // ページの一覧も callboard に移した。
            pages: pages::PATH.to_owned(),
            // メッセージの一覧は callboard に移した。
            messages: messages::PATH.to_owned(),
            heptascope: format!("{}/", apps.heptascope),
            // authzdesk は入口を指す（深い link は、サインインで入口に落ちて行き先を失う）。
            authzdesk: format!("{}/", apps.authzdesk),
        }
    }

    /// 画面 1 つで使う頭の帯。`here` の項目に、今の画面の印（`aria-current="page"` と色の塊）を付ける（t-u84a）。
    pub fn at(&self, here: Screen) -> NavAt<'_> {
        NavAt {
            nav: self,
            here: Some(here),
        }
    }

    /// 頭の帯のどの項目でもない画面（入口・誤りの画面）。印を付けない。
    pub fn nowhere(&self) -> NavAt<'_> {
        NavAt {
            nav: self,
            here: None,
        }
    }
}

/// 頭の帯の、callboard の中の画面（印を付ける項目）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Network,
    Usage,
    FourKeys,
    Pages,
    /// メッセージの一覧と、その下の課題の一覧・課題のやりとり。
    Messages,
}

/// 画面 1 つの頭の帯: 画面の間の link（`Nav`）と、今の画面。template は `nav.pages` などの link を、`Deref` で `Nav` から読む。
pub struct NavAt<'a> {
    nav: &'a Nav,
    here: Option<Screen>,
}

impl NavAt<'_> {
    /// `screen` が今の画面か（base.html が `aria-current` を付けるか決める）。
    pub fn is(&self, screen: Screen) -> bool {
        self.here == Some(screen)
    }
}

impl std::ops::Deref for NavAt<'_> {
    type Target = Nav;

    fn deref(&self) -> &Nav {
        self.nav
    }
}

/// 入口に出す、呼ぶ先 1 つ。
struct Service<'a> {
    /// 呼ぶ先の名（`castlist`・`pagetray`・`artifact-shelf`・`four-keys`）。
    id: &'static str,
    /// 聞く先を設定していない（任意の呼ぶ先の four-keys だけ）。版も訳も無い。
    unset: bool,
    title: Text,
    /// つながれば、呼ぶ先の版。
    version: Option<String>,
    /// つながらない訳。
    reason: Option<Text>,
    /// その呼ぶ先の画面（名と URL）。
    links: Vec<(Text, &'a str)>,
}

impl<'a> Service<'a> {
    /// 聞く先を設定していない呼ぶ先（入口に「設定がありません」と出す）。画面への link は出す（画面も「設定がありません」と書く）。
    fn unset(id: &'static str, title: &'static str, links: Vec<(&'static str, &'a str)>) -> Self {
        Self {
            id,
            unset: true,
            title: Text::new(title),
            version: None,
            reason: None,
            links: links
                .into_iter()
                .map(|(name, href)| (Text::new(name), href))
                .collect(),
        }
    }

    fn new(
        id: &'static str,
        title: &'static str,
        health: Result<Health, Text>,
        links: Vec<(&'static str, &'a str)>,
    ) -> Self {
        let (version, reason) = match health {
            Ok(health) => (Some(health.version), None),
            Err(reason) => (None, Some(reason)),
        };
        let title = Text::new(title);
        let links = links
            .into_iter()
            .map(|(name, href)| (Text::new(name), href))
            .collect();
        Self {
            id,
            unset: false,
            title,
            version,
            reason,
            links,
        }
    }
}

#[derive(Template)]
#[template(path = "home.html")]
struct HomePage<'a> {
    css: &'static str,
    nav: NavAt<'a>,
    services: Vec<Service<'a>>,
}

#[derive(Template)]
#[template(path = "error.html")]
struct ErrorPage<'a> {
    css: &'static str,
    nav: NavAt<'a>,
    status: u16,
    message: &'a Text,
}

fn render(status: StatusCode, page: &impl Template) -> Response {
    match page.render() {
        Ok(html) => (status, Html(html)).into_response(),
        Err(e) => {
            tracing::error!("画面を表示できません: {e}");
            (StatusCode::INTERNAL_SERVER_ERROR, "画面を表示できません").into_response()
        }
    }
}

/// 誤りの画面。
fn error_page(nav: &Nav, status: StatusCode, message: &Text) -> Response {
    render(
        status,
        &ErrorPage {
            css: &CSS_HREF,
            nav: nav.nowhere(),
            status: status.as_u16(),
            message,
        },
    )
}

// --- 道 ---

/// 画面の道。file を上げる道（`pages::UPLOAD_ROUTE`）だけ `POST`、ほかはどれも `GET`（`HEAD` も受ける）。無い道は 404 の画面。
pub fn routes(app: Arc<App>) -> Router {
    Router::new()
        .route("/", get(home))
        .route(network::OLD_LIST_PATH, get(network::old_list))
        .route("/actors", get(network::old_list))
        .route("/actors/{id}", get(network::old_profile))
        .route("/graph/timeline", get(network::old_timeline))
        .route("/graph/network", get(network::network))
        .route(network::PANEL_ROUTE, get(network::panel))
        .route(network::TASK_PANEL_ROUTE, get(network::task_panel))
        .route(network::OLD_PANEL_ROUTE, get(network::old_panel))
        .route(network::LANES_PATH, get(network::lanes))
        .route(usage::PATH, get(usage::usage))
        .route(four_keys::PATH, get(four_keys::four_keys))
        .route(messages::PATH, get(messages::messages))
        .route(messages::EVENTS_PATH, get(messages::events))
        .route(tasks::PATH, get(tasks::tasks))
        .route(thread::ROUTE, get(thread::thread))
        .route(pages::PATH, get(pages::pages))
        .route("/pages", get(pages::redirect))
        .route(pages::UPLOAD_ROUTE, axum::routing::post(pages::upload))
        .route("/static/site.css", get(site_css))
        .route("/static/icon.svg", get(icon_svg))
        .route("/static/network.js", get(network_js))
        .route("/static/messages.js", get(messages_js))
        .route("/static/pages.js", get(pages_js))
        .route("/static/tasks.js", get(tasks_js))
        .route(NETWORK3D_JS_PATH, get(network3d_js))
        .route(NETWORK3D_CSS_PATH, get(network3d_css))
        .route(i18n::I18NEXT_PATH, get(i18next_js))
        .route("/static/i18n.js", get(i18n_js))
        .route("/static/locales/ja.js", get(locales_ja_js))
        .route("/static/locales/en.js", get(locales_en_js))
        .route(LICENSES[0].0, get(|| async { license(LICENSES[0].1) }))
        .route(LICENSES[1].0, get(|| async { license(LICENSES[1].1) }))
        .fallback(not_found)
        .with_state(app)
}

/// `GET /`: 入口。castlist・artifact-shelf・pagetray・four-keys が生きているか（版）と、それぞれの画面への link。
/// 呼ぶ先が答えなくても 200 で返し、届かないことと訳を書く。four-keys の聞く先が無ければ、その節に「設定がありません」。
async fn home(State(app): State<Arc<App>>) -> Response {
    let nav = &app.nav;
    let four_keys = async {
        match &app.four_keys {
            Some(four_keys) => Some(four_keys.health().await),
            None => None,
        }
    };
    let (castlist, shelf, pagetray, four_keys) = tokio::join!(
        app.castlist.health(),
        app.shelf.health(),
        app.pagetray.health(),
        four_keys
    );
    // ページと file は artifact-shelf が、メッセージの記録は pagetray が持つ（AI-59）。
    let services = vec![
        Service::new(
            "castlist",
            "nav.sessions",
            castlist,
            vec![("nav.network", &nav.network), ("nav.usage", &nav.usage)],
        ),
        Service::new(
            ARTIFACT_SHELF,
            "nav.pages",
            shelf,
            vec![("home.artifactShelf.pages", &nav.pages)],
        ),
        Service::new(
            PAGETRAY,
            "nav.messages",
            pagetray,
            vec![("nav.messages", &nav.messages)],
        ),
        match four_keys {
            Some(health) => Service::new(
                FOUR_KEYS,
                "home.fourKeys.title",
                health,
                vec![("nav.fourKeys", &nav.four_keys)],
            ),
            None => Service::unset(
                FOUR_KEYS,
                "home.fourKeys.title",
                vec![("nav.fourKeys", &nav.four_keys)],
            ),
        },
    ];
    let page = HomePage {
        css: &CSS_HREF,
        nav: nav.nowhere(),
        services,
    };
    render(StatusCode::OK, &page)
}

async fn not_found(State(app): State<Arc<App>>) -> Response {
    error_page(
        &app.nav,
        StatusCode::NOT_FOUND,
        &Text::new("error.noSuchScreen"),
    )
}
