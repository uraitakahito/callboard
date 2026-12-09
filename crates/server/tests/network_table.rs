//! 相関図の下のアクターの表（`GET /graph/network` の `#actors`。t-q7bu）。表の部品は一覧（tests/list.rs）と同じ物なので、
//! ここは、図と同じラベルと期間で聞くこと・表の絞りを castlist の API に渡すこと・行と次の頁の link が相関図を指すこと・
//! 聞けない時も頁を出すことを見る。行の中身が一覧と同じことも、ここで見る。
mod common;

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get as route_get;
use common::castlist::{PM, SE1, row, with_actors, with_actors_down};
use common::{App, get};
use serde_json::{Value, json};

/// 見本の 2 行: 人の pm.1 と、退いた se.1（tests/list.rs の見本と同じ）。
fn rows() -> Vec<Value> {
    let mut pm = row(PM, "pm.1", "human");
    pm["firstEnteredAt"] = json!("2026-11-22T00:30:00Z");
    let mut se = row(SE1, "se.1", "ai");
    se["labels"] = json!({"tpm.key": "t-23zs", "tpm.role": "software-engineer", "project": "x"});
    se["present"] = json!(false);
    se["inferred"] = json!(true);
    se["presence"] = json!("closed");
    se["skewed"] = json!(true);
    se["model"] = json!("claude-opus-5-5");
    se["effort"] = json!("high");
    se["firstEnteredAt"] = json!("2026-11-22T01:00:01Z");
    se["lastExitedAt"] = json!("2026-11-22T04:00:00.5Z");
    vec![pm, se]
}

async fn start_with(routes: Router) -> App {
    App::start_with(
        routes,
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await
}

/// 次の頁の印（castlist の印の形: actors・entered・desc・並べる値・seq を改行で繋いだ 16 進）。
fn token() -> String {
    "actors\nentered\ndesc\n2026-11-22T01:00:01.000Z\n5"
        .bytes()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// [`rows`] に、次の頁の印を付けて返す castlist。
fn with_more() -> Router {
    let page = json!({"asOf": "2026-11-22T06:00:00Z", "actors": rows(), "nextToken": token()});
    common::castlist_routes().route(
        "/api/actors",
        route_get(move || {
            let page = page.clone();
            async move { common::json(StatusCode::OK, &page.to_string()) }
        }),
    )
}

async fn start() -> App {
    start_with(with_actors(common::castlist_routes(), rows())).await
}

/// castlist に送った、一覧の問い（`/api/actors?…` の引数。% の包みは戻す）。1 度だけのはず。
fn asked(app: &App) -> Vec<(String, String)> {
    let seen: Vec<common::Seen> = app
        .castlist
        .seen()
        .into_iter()
        .filter(|s| s.uri.split('?').next() == Some("/api/actors"))
        .collect();
    assert_eq!(seen.len(), 1, "{seen:?}");
    let (_, query) = seen[0].uri.split_once('?').unwrap_or((&seen[0].uri, ""));
    query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (name, value) = p.split_once('=').unwrap();
            (name.to_owned(), percent(value))
        })
        .collect()
}

fn percent(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

fn all<'a>(pairs: &'a [(String, String)], name: &str) -> Vec<&'a str> {
    pairs
        .iter()
        .filter(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
        .collect()
}

fn html(s: &str) -> String {
    s.replace("&#38;", "&")
        .replace("&#34;", "\"")
        .replace("&#60;", "<")
        .replace("&#62;", ">")
}

/// 表の節（`<section id="actors">` の中）。
fn section(body: &str) -> &str {
    let at = body
        .find("<section id=\"actors\">")
        .unwrap_or_else(|| panic!("表が無い: {body}"));
    &body[at..at + body[at..].find("</section>").unwrap()]
}

/// 表（`<table class="actors">` から `</table>` まで）。
fn table(body: &str) -> &str {
    let at = body.find("<table class=\"actors\">").expect("table");
    &body[at..at + body[at..].find("</table>").unwrap()]
}

const PAGE: &str = "/graph/network?label=tpm.key:t-23zs&from=2026-11-22T13:00&to=2026-11-22T15:00";
/// [`PAGE`] の期間を明示した字（日本時間の RFC 3339。URL の包み）。
const WINDOW: &str = "from=2026-11-22T13:00:00%2B09:00&to=2026-11-22T15:00:00%2B09:00";

#[tokio::test]
async fn 表は図と同じラベルと稼働した期間で聞き_名は相関図の盤を開く() {
    let app = start().await;
    let body = app.html(PAGE).await;
    common::check_i18n("network_table.rs:表", &body);
    let query = asked(&app);
    assert_eq!(all(&query, "label"), ["tpm.key:t-23zs"]);
    assert_eq!(all(&query, "activeFrom"), ["2026-11-22T04:00:00Z"]);
    assert_eq!(all(&query, "activeTo"), ["2026-11-22T06:00:00Z"]);
    assert_eq!(all(&query, "order"), ["desc"]);
    assert_eq!(all(&query, "maxResults"), ["100"]);
    let part = section(&body);
    assert!(
        part.contains("<h2 data-i18n=\"network.table.heading\">アクターの表</h2>"),
        "{part}"
    );
    assert!(
        part.contains("<form class=\"filters\" method=\"get\" action=\"/graph/network#actors\">"),
        "{part}"
    );
    // 名は、同じ絞りと期間の相関図で、そのアクターの盤を開く（script があれば、頁を替えずに盤だけを替える）。
    let want = format!(
        "<a class=\"name\" href=\"/graph/network?label=tpm.key:t-23zs&{WINDOW}&actor={SE1}\">se.1</a>"
    );
    assert!(html(part).contains(&want), "{part}");
    // 期間を書かなければ、既定の直近 24 時間で聞き、名の link にも、その期間を明示して付ける。
    let app = start().await;
    let body = app.html("/graph/network").await;
    let window = asked(&app);
    let from = all(&window, "activeFrom")[0].to_owned();
    let to = all(&window, "activeTo")[0].to_owned();
    let parse = |s: &str| {
        time::OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339).unwrap()
    };
    assert_eq!(parse(&to) - parse(&from), time::Duration::hours(24));
    let rows = html(section(&body));
    assert!(
        rows.contains(&format!("&actor={SE1}\">se.1</a>"))
            && rows.contains("<a class=\"name\" href=\"/graph/network?from="),
        "{rows}"
    );
}

#[tokio::test]
async fn 表の行の中身は一覧と同じで_link_の行き先だけが違う() {
    let app = start().await;
    let network = app.html(PAGE).await;
    let list = app.html("/actors/?label=tpm.key:t-23zs").await;
    let link = format!(
        "/graph/network?label=tpm.key:t-23zs&#38;{}&#38;actor=",
        WINDOW.replace('&', "&#38;")
    );
    assert_eq!(
        table(&network).replace(&link, "/actors/"),
        table(&list),
        "{network}"
    );
}

#[tokio::test]
async fn 表の絞りは_castlist_の_api_に渡し_図は初めのラベルだけで絞る() {
    let app = start().await;
    let body = app
        .html(&format!("{PAGE}&label=tpm.role:se&kind=human&active=true&model=claude-opus-5-5&effort=high&skewed=true&sort=exited&order=asc&limit=7&actor={SE1}"))
        .await;
    let asked = asked(&app);
    assert_eq!(all(&asked, "label"), ["tpm.key:t-23zs", "tpm.role:se"]);
    for (name, value) in [
        ("kind", "human"),
        ("active", "true"),
        ("model", "claude-opus-5-5"),
        ("effort", "high"),
        ("skewed", "true"),
        ("sort", "exited"),
        ("order", "asc"),
        ("maxResults", "7"),
        ("activeFrom", "2026-11-22T04:00:00Z"),
    ] {
        assert_eq!(all(&asked, name), [value], "{name}: {asked:?}");
    }
    // 図の材料は、初めのラベルと期間だけで引き、ラベルを重ねたことを注に書く。
    let at = body.find("data-src=\"").unwrap() + 10;
    assert_eq!(
        html(&body[at..at + body[at..].find('"').unwrap()]),
        format!("/api/network/lanes?label=tpm.key:t-23zs&{WINDOW}")
    );
    assert!(
        body.contains("<p class=\"note\" data-i18n=\"network.firstLabel\">"),
        "{body}"
    );
    // 図の form は、図の欄のほか（2 つ目のラベル・表の絞り・選んだアクター）を hidden で持ち回す。
    let graph = &body[body.find("action=\"/graph/network\">").unwrap()..];
    let graph = &graph[..graph.find("</form>").unwrap()];
    for (name, value) in [
        ("label", "tpm.role:se"),
        ("kind", "human"),
        ("limit", "7"),
        ("actor", SE1),
    ] {
        assert!(
            graph.contains(&format!(
                "<input type=\"hidden\" name=\"{name}\" value=\"{value}\">"
            )),
            "{name}: {graph}"
        );
    }
    assert!(
        graph.contains("<input name=\"label\" value=\"tpm.key:t-23zs\""),
        "{graph}"
    );
    // 表の form は、今の値を欄に出し、期間と選んだアクターを hidden で持ち回す。消す link は、図の絞りと選んだアクターを残す。
    // 初めのラベル（図の絞り）は書き替えさせず、欄より前の hidden で持つ（送り直しても初めのまま）。
    let section = section(&body);
    let hidden = section
        .find("<input type=\"hidden\" name=\"label\" value=\"tpm.key:t-23zs\">")
        .unwrap_or_else(|| panic!("{section}"));
    let field = section
        .find("name=\"label\" value=\"tpm.role:se\"")
        .unwrap_or_else(|| panic!("{section}"));
    assert!(hidden < field, "{section}");
    assert!(
        !section.contains("<input name=\"label\" value=\"tpm.key:t-23zs\""),
        "{section}"
    );
    assert!(
        section.contains("name=\"label\" value=\"tpm.role:se\""),
        "{section}"
    );
    assert!(
        section.contains(
            "<option value=\"human\" selected data-i18n=\"common.kind.human\">人</option>"
        ),
        "{section}"
    );
    assert!(
        section.contains("name=\"skewed\" value=\"true\" checked"),
        "{section}"
    );
    for (name, value) in [
        ("from", "2026-11-22T13:00:00+09:00"),
        ("to", "2026-11-22T15:00:00+09:00"),
        ("actor", SE1),
        ("sort", "exited"),
    ] {
        assert!(
            section.contains(&format!(
                "<input type=\"hidden\" name=\"{name}\" value=\"{value}\">"
            )),
            "{name}: {section}"
        );
    }
    assert!(
        html(section).contains(&format!(
            "<a href=\"/graph/network?label=tpm.key:t-23zs&{WINDOW}&actor={SE1}#actors\" data-i18n=\"filters.clear\">"
        )),
        "{section}"
    );
    // ラベルが 1 つなら、注は出さない。
    let body = start().await.html(PAGE).await;
    assert!(!body.contains("network.firstLabel"), "{body}");
}

#[tokio::test]
async fn 表の次のページの_link_は_相関図の表を指し_選んだアクターを持ち回す() {
    let app = start_with(with_more()).await;
    let body = app.html(&format!("{PAGE}&limit=2&actor={SE1}")).await;
    let at = body.find("rel=\"next\" href=\"").expect("次のページ") + 17;
    let href = html(&body[at..at + body[at..].find('"').unwrap()]);
    assert_eq!(
        href,
        format!(
            "/graph/network?label=tpm.key:t-23zs&limit=2&{WINDOW}&order=desc&actor={SE1}&after={}#actors",
            token()
        )
    );
    // 次の頁を開いても、図・すぐ選ぶ期間の link・図の form は、頁の印（after）を持たない。
    let app = start_with(with_more()).await;
    let body = app.html(&href.replace("#actors", "")).await;
    assert_eq!(all(&asked(&app), "nextToken"), [token().as_str()]);
    let graph = &body[body.find("action=\"/graph/network\">").unwrap()..];
    let graph = &graph[..graph.find("</fieldset>").unwrap()];
    assert!(!graph.contains("after"), "{graph}");
}

#[tokio::test]
async fn castlist_に一覧を聞けなくても_相関図は_200_で出し_表の所に訳を書く() {
    let app = start_with(with_actors_down(common::castlist_routes())).await;
    let (status, _, body) = app.send(get(PAGE)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let section = section(&body);
    assert!(section.contains("<p class=\"error\""), "{section}");
    assert!(section.contains("castlist に聞けません"), "{section}");
    assert!(!section.contains("<table"), "{section}");
    // 図の材料の道は、そのまま置く。
    assert!(body.contains("data-src=\"/api/network/lanes?"), "{body}");
}

#[tokio::test]
async fn 表に当たるアクターがいなければ_そう書く() {
    let app = start_with(with_actors(common::castlist_routes(), vec![])).await;
    let body = app.html(PAGE).await;
    let section = section(&body);
    assert!(
        section.contains("<p class=\"empty\" data-i18n=\"list.empty\">"),
        "{section}"
    );
    assert!(!section.contains("<table"), "{section}");
}

/// つながるが答えない castlist（盤の 3 つの問いと、表の ListActors・ListUsage）。
fn hanging() -> Router {
    async fn hang() -> axum::response::Response {
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        common::json(StatusCode::OK, "{}")
    }
    common::castlist_routes()
        .route("/api/actors", route_get(hang))
        .route("/api/actors/{id}", route_get(hang))
        .route("/api/actors/{id}/lineage", route_get(hang))
        .route("/api/usage", route_get(hang))
}

#[tokio::test]
async fn castlist_が答えなくても_アクターを選んだ頁は時間切れの前に出し_盤と表にそれぞれ訳を書く() {
    let app = start_with(hanging()).await;
    let started = std::time::Instant::now();
    // 期間を書かずにアクターを名指すと、表は盤の後に引く（窓を盤のアクターから決めるため）。合わせて upstream::TIMEOUT の内。
    let (status, _, body) = app.send(get(&format!("/graph/network?actor={SE1}"))).await;
    assert!(
        started.elapsed() < callboard::REQUEST_TIMEOUT,
        "{:?}",
        started.elapsed()
    );
    assert_eq!(status, StatusCode::OK, "{body}");
    let panel = &body[body
        .find("id=\"actor-panel\"")
        .unwrap_or_else(|| panic!("{body}"))..];
    assert!(panel.contains("castlist"), "{panel}");
    let section = section(&body);
    assert!(
        section.contains("data-i18n=\"network.table.slow\""),
        "{section}"
    );
    assert!(!section.contains("<table"), "{section}");
}

#[tokio::test]
async fn castlist_が答えなくても_相関図は表を短く待って出す() {
    let app = start_with(hanging()).await;
    let started = std::time::Instant::now();
    let (status, _, body) = app.send(get(PAGE)).await;
    assert!(
        started.elapsed() < std::time::Duration::from_secs(3),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(status, StatusCode::OK, "{body}");
    let section = section(&body);
    assert!(
        section.contains("data-i18n=\"network.table.slow\""),
        "{section}"
    );
    assert!(body.contains("data-src=\"/api/network/lanes?"), "{body}");
}
