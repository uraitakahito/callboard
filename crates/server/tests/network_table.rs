//! 相関図の下のセッションの表（`GET /graph/network` の `#sessions`。t-q7bu）。前のセッションの一覧（`GET /actors/`。5.0.0 で消し、
//! ここへ 308 で送る）の試験も、ここへ移した。castlist の API（ListSessions と、額の ListUsage。偽の castlist）に聞く形で、
//! 絞りの中身（どのセッションが当たるか）は castlist の試験が見る。ここは、図と同じラベルと期間で聞くこと・表の絞りを castlist の
//! API に渡すこと・行の中身・行と次の頁の link が相関図を指すこと・表の引数の誤りの画面・額の列・聞けない時も頁を出すことを見る。
//! 図の引数の誤りと、期間をすぐ選ぶ link は tests/network.rs が見る。
mod common;

use axum::Router;
use axum::http::{StatusCode, header};
use axum::routing::get as route_get;
use common::castlist::{
    PM, SE1, SE2, row, usage_buckets, usage_page, usage_row, usage_session, with_sessions,
    with_sessions_down, with_usage,
};
use common::{App, get};
use serde_json::{Value, json};

/// 見本の 2 行: 人の pm.1（登場の記録だけ）と、退いた se.1（時刻ずれあり）。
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
    // castlist の印の頭は `actors`（castlist の字。呼び名を替えても替わらない）。
    "actors\nentered\ndesc\n2026-11-22T01:00:01.000Z\n5"
        .bytes()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// [`rows`] に、次の頁の印を付けて返す castlist。
fn with_more() -> Router {
    let page = json!({"asOf": "2026-11-22T06:00:00Z", "sessions": rows(), "nextToken": token()});
    common::castlist_routes().route(
        "/api/sessions",
        route_get(move || {
            let page = page.clone();
            async move { common::json(StatusCode::OK, &page.to_string()) }
        }),
    )
}

async fn start() -> App {
    start_with(with_sessions(common::castlist_routes(), rows())).await
}

/// castlist に送った、一覧の問い（`/api/sessions?…` の引数。% の包みは戻す）。1 度だけのはず。数の問いは [`usage_asked`]。
fn asked(app: &App) -> Vec<(String, String)> {
    asked_at(app, "/api/sessions").expect("一覧の問いが無い")
}

/// castlist に送った、数の問い（`/api/usage?…`）。聞かなければ無い。
fn usage_asked(app: &App) -> Option<Vec<(String, String)>> {
    asked_at(app, "/api/usage")
}

/// castlist に送った、`path` への問い（1 度だけのはず）の引数。
fn asked_at(app: &App, path: &str) -> Option<Vec<(String, String)>> {
    let seen: Vec<common::Seen> = app
        .castlist
        .seen()
        .into_iter()
        .filter(|s| s.uri.split('?').next() == Some(path))
        .collect();
    assert!(seen.len() <= 1, "{seen:?}");
    let seen = seen.first()?;
    assert_eq!(seen.method, "GET");
    assert_eq!(seen.header("host"), Some("127.0.0.1"));
    let (_, query) = seen.uri.split_once('?').unwrap_or((&seen.uri, ""));
    let pairs = query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (name, value) = p.split_once('=').unwrap();
            (name.to_owned(), percent(value))
        })
        .collect();
    Some(pairs)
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

/// 表の節（`<section id="sessions">` の中）。
fn section(body: &str) -> &str {
    let at = body
        .find("<section id=\"sessions\">")
        .unwrap_or_else(|| panic!("表が無い: {body}"));
    &body[at..at + body[at..].find("</section>").unwrap()]
}

/// id のセッションの行（`<tr>` の中身。名の link の `session=<id>` で探す）。
fn tr<'a>(body: &'a str, id: &str) -> &'a str {
    let at = body
        .find(&format!("session={id}\">"))
        .unwrap_or_else(|| panic!("{id} の行が無い"));
    let start = body[..at].rfind("<tr>").unwrap();
    &body[start..start + body[start..].find("</tr>").unwrap()]
}

const PAGE: &str = "/graph/network?label=tpm.key:t-23zs&from=2026-11-22T13:00&to=2026-11-22T15:00";
/// [`PAGE`] の期間を明示した字（日本時間の RFC 3339。URL の包み）。
const WINDOW: &str = "from=2026-11-22T13:00:00%2B09:00&to=2026-11-22T15:00:00%2B09:00";

#[tokio::test]
async fn 表は図と同じラベルと稼働した期間で聞き_名は相関図のパネルを開く() {
    let app = start().await;
    let body = app.html(PAGE).await;
    common::check_i18n("network_table.rs:表", &body);
    let query = asked(&app);
    assert_eq!(all(&query, "label"), ["tpm.key:t-23zs"]);
    assert_eq!(all(&query, "activeFrom"), ["2026-11-22T04:00:00Z"]);
    assert_eq!(all(&query, "activeTo"), ["2026-11-22T06:00:00Z"]);
    assert_eq!(all(&query, "order"), ["desc"]);
    assert_eq!(all(&query, "maxResults"), ["100"]);
    assert_eq!(all(&query, "sort"), ["entered"]);
    assert_eq!(query.len(), 6, "{query:?}");
    let part = section(&body);
    assert!(
        part.contains("<h2 data-i18n=\"network.table.heading\">セッションの表</h2>"),
        "{part}"
    );
    assert!(
        part.contains("<form class=\"filters\" method=\"get\" action=\"/graph/network#sessions\">"),
        "{part}"
    );
    // 名は、同じ絞りと期間の相関図で、そのセッションのパネルを開く（script があれば、頁を替えずにパネルだけを替える）。
    let want = format!(
        "<a class=\"name\" href=\"/graph/network?label=tpm.key:t-23zs&{WINDOW}&session={SE1}\">se.1</a>"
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
        rows.contains(&format!("&session={SE1}\">se.1</a>"))
            && rows.contains("<a class=\"name\" href=\"/graph/network?from="),
        "{rows}"
    );
}

#[tokio::test]
async fn 表の行は_名_種類_状態_最後の出来事_課題の_key_と役割_model_と_effort_時刻_時刻ずれを答えの順に出す()
 {
    let app = start().await;
    let body = app.html(PAGE).await;
    let link = |id: &str| format!("/graph/network?label=tpm.key:t-23zs&{WINDOW}&session={id}");
    let pm = html(tr(&body, PM));
    assert!(
        pm.contains(&format!("<a class=\"name\" href=\"{}\">pm.1</a>", link(PM))),
        "{pm}"
    );
    assert!(
        pm.contains("<td><span data-i18n=\"common.kind.human\">人</span></td>"),
        "{pm}"
    );
    assert!(pm.contains("<span class=\"state on\" data-i18n=\"common.state.running\">稼働中</span> <span class=\"event\" title=\"entered\" data-i18n=\"events.entered\">登場</span>"), "{pm}");
    assert!(pm.contains("2026-11-22 09:30:00"), "{pm}");
    assert!(
        !pm.contains("class=\"chip") && !pm.contains("class=\"skew\""),
        "{pm}"
    );
    let se = html(tr(&body, SE1));
    assert!(
        se.contains(&format!(
            "<a class=\"name\" href=\"{}\">se.1</a>",
            link(SE1)
        )),
        "{se}"
    );
    // AI には種類の印を付けない。
    assert!(se.contains("<td></td>"), "{se}");
    assert!(se.contains("<span class=\"state off\" data-i18n=\"common.state.stoppedInferred\">停止（推し）</span> <span class=\"event\" title=\"closed\" data-i18n=\"events.closed\">幕引き</span>"), "{se}");
    assert!(
        se.contains(
            "<span class=\"chip\">t-23zs</span> <span class=\"chip role\">software-engineer</span>"
        ),
        "{se}"
    );
    assert!(
        se.contains("<code>claude-opus-5-5</code> · <code>high</code>"),
        "{se}"
    );
    assert!(se.contains("<time datetime=\"2026-11-22T04:00:00.500Z\" title=\"2026-11-22T04:00:00.500Z\">2026-11-22 13:00:00</time>"), "{se}");
    assert!(
        se.contains("class=\"skew\"") && se.contains("時刻ずれ"),
        "{se}"
    );
    // 答えの順のまま。
    let table = section(&body);
    assert!(table.find(PM).unwrap() < table.find(SE1).unwrap());
}

#[tokio::test]
async fn 表の絞りは_castlist_の_api_に渡し_図は初めのラベルだけで絞る() {
    let app = start().await;
    let body = app
        .html(&format!("{PAGE}&label=tpm.role:se&kind=human&active=true&model=claude-opus-5-5&effort=high&skewed=true&sort=exited&order=asc&limit=7&launched_by=x1&binding=claude.session:s%201&at=2026-11-22T00:00:00%2B09:00&session={SE1}"))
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
        ("launchedBy", "x1"),
        ("binding", "claude.session:s 1"),
        // 日時の値（日本時間）は、UTC の字にして渡す。
        ("at", "2026-11-21T15:00:00Z"),
        ("activeFrom", "2026-11-22T04:00:00Z"),
        ("activeTo", "2026-11-22T06:00:00Z"),
    ] {
        assert_eq!(all(&asked, name), [value], "{name}: {asked:?}");
    }
    assert!(all(&asked, "nextToken").is_empty(), "{asked:?}");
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
    // 図の form は、図の欄のほか（2 つ目のラベル・表の絞り・選んだセッション）を hidden で持ち回す。
    let graph = &body[body.find("action=\"/graph/network\">").unwrap()..];
    let graph = &graph[..graph.find("</form>").unwrap()];
    for (name, value) in [
        ("label", "tpm.role:se"),
        ("kind", "human"),
        ("limit", "7"),
        ("session", SE1),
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
    // 表の form は、今の値を欄に出し、期間と選んだセッションを hidden で持ち回す。消す link は、図の絞りと選んだセッションを残す。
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
    // 欄のラベルは、2 つ目からの数と、空の 1 つ。
    assert_eq!(
        section
            .matches("<label><span data-i18n=\"filters.label\">ラベル</span> <input name=\"label\"")
            .count(),
        2,
        "{section}"
    );
    assert!(
        section.contains(
            "<option value=\"human\" selected data-i18n=\"common.kind.human\">人</option>"
        ),
        "{section}"
    );
    assert!(
        section.contains(
            "<option value=\"true\" selected data-i18n=\"common.state.running\">稼働中</option>"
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
        ("session", SE1),
        ("launched_by", "x1"),
        ("binding", "claude.session:s 1"),
        ("sort", "exited"),
        ("order", "asc"),
        ("limit", "7"),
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
            "<a href=\"/graph/network?label=tpm.key:t-23zs&{WINDOW}&session={SE1}#sessions\" data-i18n=\"filters.clear\">"
        )),
        "{section}"
    );
    // ラベルが 1 つなら、注は出さない。
    let body = start().await.html(PAGE).await;
    assert!(!body.contains("network.firstLabel"), "{body}");
}

#[tokio::test]
async fn 表の次のページの_link_は_相関図の表を指し_答えの印を_after_に付け_選んだセッションを持ち回す()
 {
    let app = start_with(with_more()).await;
    let body = app.html(&format!("{PAGE}&limit=2&session={SE1}")).await;
    let at = body.find("rel=\"next\" href=\"").expect("次のページ") + 17;
    let href = html(&body[at..at + body[at..].find('"').unwrap()]);
    assert_eq!(
        href,
        format!(
            "/graph/network?label=tpm.key:t-23zs&limit=2&{WINDOW}&order=desc&session={SE1}&after={}#sessions",
            token()
        )
    );
    assert!(body.contains(">次のページ</a>"), "{body}");
    // 期間を書かずに出した時は、次の頁も同じ窓（既定の直近 24 時間）を明示して続ける。
    let app = start_with(with_more()).await;
    let body = app.html("/graph/network").await;
    let at = body.find("rel=\"next\" href=\"").expect("次のページ") + 17;
    let next = html(&body[at..at + body[at..].find('"').unwrap()]);
    assert!(
        next.starts_with("/graph/network?from=20")
            && next.contains("&to=20")
            && next.ends_with(&format!("&order=desc&limit=100&after={}#sessions", token())),
        "{next}"
    );
    // 印が無ければ、link は出さない。
    let body = start().await.html(PAGE).await;
    assert!(!body.contains("rel=\"next\""), "{body}");
    // 次の頁を開いても、図・すぐ選ぶ期間の link・図の form は、頁の印（after）を持たない。
    let app = start_with(with_more()).await;
    let body = app.html(&href.replace("#sessions", "")).await;
    assert_eq!(all(&asked(&app), "nextToken"), [token().as_str()]);
    let graph = &body[body.find("action=\"/graph/network\">").unwrap()..];
    let graph = &graph[..graph.find("</fieldset>").unwrap()];
    assert!(!graph.contains("after"), "{graph}");
}

#[tokio::test]
async fn castlist_に一覧を聞けなくても_相関図は_200_で出し_表の所に訳を書く() {
    let app = start_with(with_sessions_down(common::castlist_routes())).await;
    let (status, _, body) = app.send(get(PAGE)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let part = section(&body);
    assert!(part.contains("<p class=\"error\""), "{part}");
    assert!(part.contains("castlist に聞けません"), "{part}");
    assert!(!part.contains("<table"), "{part}");
    // 図の材料の道は、そのまま置く。
    assert!(body.contains("data-src=\"/api/network/lanes?"), "{body}");

    // つながらない時も 200 で、表の所に訳を書き、聞く先は出さない。
    let down = common::nowhere().await;
    let pagetray = common::Fake::start(common::pagetray_routes()).await;
    let router = callboard::app(&common::settings(&down, &pagetray.url()));
    let (status, _, body) = common::send(&router, get(PAGE)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        section(&body).contains("castlist に聞けません（つながりません）"),
        "{body}"
    );
    assert!(!body.contains(&down), "{body}");

    // castlist が引数を断った時（callboard の確かめを通った物なので、ふつうは起きない）も、表の所に castlist の訳を書く
    // （送り直しても直らないので、「待って開き直す」とは書かない）。
    let app = start_with(Router::new().route(
        "/api/sessions",
        route_get(|| async {
            common::castlist::error(
                StatusCode::BAD_REQUEST,
                "ValidationException",
                "label は 3 つまで",
            )
        }),
    ))
    .await;
    let (status, _, body) = app.send(get(PAGE)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let section = section(&body);
    assert!(
        section.contains("castlist が引数を断りました: label は 3 つまで"),
        "{section}"
    );
    assert!(!section.contains("開き直して"), "{section}");
}

#[tokio::test]
async fn 表に当たるセッションがなければ_そう書き_表を出さない() {
    let app = start_with(with_sessions(common::castlist_routes(), vec![])).await;
    let body = app.html(PAGE).await;
    let section = section(&body);
    assert!(
        section.contains(
            "<p class=\"empty\" data-i18n=\"list.empty\">条件に合うセッションはありません。</p>"
        ),
        "{section}"
    );
    assert!(!section.contains("<table"), "{section}");
}

/// つながるが答えない castlist（パネルの 3 つの問いと、表の ListSessions・ListUsage）。
fn hanging() -> Router {
    async fn hang() -> axum::response::Response {
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        common::json(StatusCode::OK, "{}")
    }
    common::castlist_routes()
        .route("/api/sessions", route_get(hang))
        .route("/api/sessions/{id}", route_get(hang))
        .route("/api/sessions/{id}/lineage", route_get(hang))
        .route("/api/usage", route_get(hang))
}

#[tokio::test]
async fn castlist_が答えなくても_セッションを選んだ頁は時間切れの前に出し_パネルと表にそれぞれ訳を書く()
 {
    let app = start_with(hanging()).await;
    let started = std::time::Instant::now();
    // 期間を書かずにセッションを名指すと、表はパネルの後に引く（窓をパネルのセッションから決めるため）。合わせて upstream::TIMEOUT の内。
    let (status, _, body) = app
        .send(get(&format!("/graph/network?session={SE1}")))
        .await;
    assert!(
        started.elapsed() < callboard::REQUEST_TIMEOUT,
        "{:?}",
        started.elapsed()
    );
    assert_eq!(status, StatusCode::OK, "{body}");
    let panel = &body[body
        .find("id=\"session-panel\"")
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

#[tokio::test]
async fn 表の引数の誤りは_引数の名を書いた_400_の画面で_castlist_に聞かない() {
    // 知らない引数・ラベル・期間の誤りは tests/network.rs が見る。ここは、表だけの絞りの誤り。
    let app = start().await;
    let other: String = "settings\n5".bytes().map(|b| format!("{b:02x}")).collect();
    let asc: String = "actors\nentered\nasc\nx\n5"
        .bytes()
        .map(|b| format!("{b:02x}"))
        .collect();
    for (query, word) in [
        ("kind=ai&kind=human".to_owned(), "kind は 1 つだけ付ける"),
        ("binding=x".to_owned(), "binding は「種類:値」の形（x）"),
        (
            "at=2026-11-22T00:00:00Z".to_owned(),
            "at は binding と一緒に付ける",
        ),
        (
            "binding=a:b&at=きのう".to_owned(),
            "at は RFC 3339 の時刻（例 2026-11-22T13:00:00+09:00）",
        ),
        ("kind=robot".to_owned(), "kind は ai・human のどれか"),
        (
            "model=Opus".to_owned(),
            "model は英小文字・数字・- . で 64 字まで",
        ),
        ("active=yes".to_owned(), "active は true か false"),
        (
            "skewed=false".to_owned(),
            "skewed は true だけ（絞らないなら付けない）",
        ),
        ("sort=name".to_owned(), "sort は entered・exited のどれか"),
        ("order=up".to_owned(), "order は asc・desc のどれか"),
        ("limit=0".to_owned(), "limit は 1 から 1000 までの数"),
        ("limit=1001".to_owned(), "limit は 1 から 1000 までの数"),
        (
            "after=zz".to_owned(),
            "after が読めない（前の答えの next を、そのまま渡す）",
        ),
        (
            format!("after={other}"),
            "after が読めない（sessions の検索の next ではない）",
        ),
        (
            format!("after={asc}"),
            "after は、同じ sort と order の答えの next を渡す",
        ),
    ] {
        let uri = format!("/graph/network?{query}");
        let (status, headers, body) = app.send(get(&uri)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}: {body}");
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap(),
            "text/html; charset=utf-8"
        );
        assert!(body.contains("<h1>400</h1>"), "{body}");
        assert!(body.contains(word), "{uri}: {word}: {body}");
    }
    assert!(app.castlist.seen().is_empty());
}

#[tokio::test]
async fn 表も利用者の字を_html_で逃がす() {
    let mut rows = rows();
    rows[1]["name"] = json!("<b>se</b>.1");
    rows[1]["labels"]["tpm.key"] = json!("<i>k</i>");
    let body = start_with(with_sessions(common::castlist_routes(), rows))
        .await
        .html(PAGE)
        .await;
    let section = section(&body);
    for raw in ["<b>", "<i>"] {
        assert!(!section.contains(raw), "{raw}: {section}");
    }
    assert!(section.contains("&#60;b&#62;se&#60;/b&#62;.1"), "{section}");
    assert!(
        section.contains("<span class=\"chip\">&#60;i&#62;k&#60;/i&#62;</span>"),
        "{section}"
    );
}

// --- 行の額と、最大の total input tokens（castlist の ListUsage） ---

/// se.1 の数の行: main が同じ時に 2 行（$1.00 と $0.50。total input tokens は 61k と 230k）と、subagent（$0.25。total input tokens 900k は数えない）。
/// 表に居ない se.2 の行も在る（表には出ない）。pm.1 には行が無い。
fn usage() -> Value {
    let counts = |turns: i64, cost: i64, max_context: i64| json!({"apiRequestCount": turns, "costMicroUsd": cost, "peakTotalInputTokens": max_context, "buckets": usage_buckets(&[(0, turns, cost)])});
    usage_page(
        vec![
            usage_row(
                "u-1",
                SE1,
                None,
                "2026-11-22T01:40:00Z",
                counts(3, 1_000_000, 61_000),
            ),
            usage_row(
                "u-2",
                SE1,
                None,
                "2026-11-22T01:50:00Z",
                counts(2, 500_000, 230_000),
            ),
            usage_row(
                "u-3",
                SE1,
                Some("Explore"),
                "2026-11-22T01:40:00Z",
                counts(4, 250_000, 900_000),
            ),
            usage_row(
                "u-4",
                SE2,
                None,
                "2026-11-22T02:10:00Z",
                counts(1, 9_000_000, 500_000),
            ),
        ],
        vec![
            usage_session(SE1, "se.1", json!({})),
            usage_session(SE2, "se.2", json!({})),
        ],
        None,
    )
}

/// 一覧の答え（[`rows`]）と、数の答え（[`usage`]）を返す偽の castlist。
async fn start_with_usage() -> App {
    start_with(with_usage(
        with_sessions(common::castlist_routes(), rows()),
        vec![usage()],
    ))
    .await
}

/// 行の、数の欄（`<td class="num">` の中身を、左から）。
fn nums(tr: &str) -> Vec<&str> {
    tr.split("<td class=\"num\">")
        .skip(1)
        .map(|cell| &cell[..cell.find("</td>").unwrap()])
        .map(common::unwrap_text)
        .collect()
}

const NONE: &str = "<span class=\"none\">—</span>";

#[tokio::test]
async fn 表の行に_表の期間の_セッションの額と_最大の_total_input_tokens_を出す() {
    let app = start_with_usage().await;
    let body = app
        .html("/graph/network?label=project:x&from=2026-11-22T10:30&to=2026-11-22T12:10")
        .await;
    common::check_i18n("network_table.rs:額", &body);
    assert!(
        body.contains("<th class=\"num\" data-i18n=\"list.col.cost\">額</th><th class=\"num\" data-i18n=\"list.col.context\">最大の total input tokens</th>"),
        "{body}"
    );
    // se.1: 額は main と subagent の計（$1.75）、最大の total input tokens は main の API リクエストの大きい方（230k。subagent の 900k は数えない）。
    assert_eq!(nums(tr(&body, SE1)), ["$1.75", "230k"]);
    assert!(tr(&body, SE1).contains(&common::tokens("230")), "{body}");
    // 数の無いセッションは「—」。
    assert_eq!(nums(tr(&body, PM)), [NONE, NONE]);
    // 表に居ない se.2 の行は出さない。
    assert!(!body.contains("$9.00"), "{body}");
    // 期間は、表の期間を時の境に揃えた物（日本時間の 10:30〜12:10 → UTC の 01:00〜04:00）。ラベルも同じ物で絞る。
    let usage = usage_asked(&app).expect("数を聞いていない");
    assert_eq!(all(&usage, "from"), ["2026-11-22T01:00:00Z"]);
    assert_eq!(all(&usage, "to"), ["2026-11-22T04:00:00Z"]);
    assert_eq!(all(&usage, "label"), ["project:x"]);
    assert!(all(&usage, "sessionId").is_empty(), "{usage:?}");
    // 表の下に、列の訳。
    assert!(
        section(&body).contains("額は、額を数えた期間（時の境に揃えた "),
        "{body}"
    );
}

#[tokio::test]
async fn 期間が無ければ_数は既定の直近_24_時間を時の境に揃えて聞く() {
    let app = start_with_usage().await;
    let body = app.html("/graph/network").await;
    assert_eq!(nums(tr(&body, SE1)), ["$1.75", "230k"]);
    let usage = usage_asked(&app).expect("数を聞いていない");
    let at = |name: &str| {
        time::OffsetDateTime::parse(
            all(&usage, name)[0],
            &time::format_description::well_known::Rfc3339,
        )
        .unwrap()
    };
    let (from, to) = (at("from"), at("to"));
    let now = time::OffsetDateTime::now_utc();
    assert_eq!((from.minute(), from.second()), (0, 0));
    assert_eq!((to.minute(), to.second()), (0, 0));
    assert!(
        to >= now - time::Duration::seconds(5) && to - now <= time::Duration::HOUR,
        "{to}"
    );
    // 相関図の既定の窓（今から 24 時間前から）を、時の初めに切り下げた所から。
    let span = to - from;
    assert!(
        span > time::Duration::hours(24) && span <= time::Duration::hours(25),
        "{span}"
    );
    assert!(all(&usage, "label").is_empty(), "{usage:?}");
}

#[tokio::test]
async fn 表の期間が_31_日を越えれば_数を聞かずに_列を空けて注を書く() {
    let app = start_with_usage().await;
    let body = app
        .html("/graph/network?from=2026-10-01T00:00&to=2026-11-22T00:00")
        .await;
    assert!(usage_asked(&app).is_none());
    assert_eq!(nums(tr(&body, SE1)), [NONE, NONE]);
    assert!(
        section(&body)
            .contains("表の期間が 31 日を越えるので、額と最大の total input tokens は出しません"),
        "{body}"
    );
}

#[tokio::test]
async fn 数を聞けなくても_表は出し_列を空けて訳を書く() {
    // castlist が古い（ListUsage を持たない。404）。
    let app = start().await;
    let (status, _, body) = app.send(get(PAGE)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(nums(tr(&body, SE1)), [NONE, NONE]);
    assert_eq!(nums(tr(&body, PM)), [NONE, NONE]);
    assert!(
        section(&body).contains("額と最大の total input tokens を読めません（404 が返りました）"),
        "{body}"
    );
    assert!(usage_asked(&app).is_some());

    // 数の口が 503。
    let app = start_with(with_sessions(common::castlist_routes(), rows()).route(
        "/api/usage",
        route_get(|| async {
            common::castlist::error(
                StatusCode::SERVICE_UNAVAILABLE,
                "ServiceUnavailable",
                "秘密の訳",
            )
        }),
    ))
    .await;
    let (status, _, body) = app.send(get(PAGE)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        section(&body).contains("額と最大の total input tokens を読めません（503 が返りました）"),
        "{body}"
    );
    assert!(!body.contains("秘密の訳"), "{body}");
}

#[tokio::test]
async fn 数の口が遅くても_表は長く待たずに出し_列を空けて訳を書く() {
    // 数の口だけが 3 秒待たせる castlist（表の側の期限は 1 秒。review-13 の #1）。
    let app = start_with(with_sessions(common::castlist_routes(), rows()).route(
        "/api/usage",
        route_get(|| async {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            common::json(StatusCode::OK, &usage().to_string())
        }),
    ))
    .await;
    let started = std::time::Instant::now();
    let (status, _, body) = app.send(get(PAGE)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(nums(tr(&body, SE1)), [NONE, NONE]);
    assert!(
        section(&body).contains(
            "額と最大の total input tokens を、時間内に読めませんでした。表は、そのまま出しています。"
        ),
        "{body}"
    );
}
