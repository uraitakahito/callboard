//! Four Keys の頁（`GET /four-keys/`。t-9gxu）: 偽の four-keys と偽の castlist を読んで、週の棒・repo の表・今の状態を出す。
mod common;

use axum::Router;
use axum::http::{StatusCode, header};
use common::four_keys as fk;
use common::{Fake, get};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// 試験が固める「今」（木曜。窓は W46〜W49 で、W49 が途中）。
const NOW: &str = "2026-12-03T12:00:00Z";

fn at(iso: &str) -> OffsetDateTime {
    OffsetDateTime::parse(iso, &Rfc3339).unwrap()
}

/// 偽の castlist（`castlist`）と pagetray と、偽の four-keys（`four_keys`。無ければ設定しない）で、今を [`NOW`] に固めて起こす。
async fn start(castlist: Router, four_keys: Option<Router>) -> (Router, Fake, Option<Fake>) {
    start_at(castlist, four_keys, at(NOW)).await
}

/// [`start`] と同じだが、今を `now` に固める。
async fn start_at(
    castlist: Router,
    four_keys: Option<Router>,
    now: OffsetDateTime,
) -> (Router, Fake, Option<Fake>) {
    let castlist = Fake::start(castlist).await;
    let pagetray = Fake::start(common::pagetray_routes()).await;
    let four_keys = match four_keys {
        Some(routes) => Some(Fake::start(routes).await),
        None => None,
    };
    let settings = callboard::config::Settings {
        four_keys: four_keys.as_ref().map(Fake::url),
        ..common::settings(&castlist.url(), &pagetray.url())
    };
    let config = callboard::Config {
        now: Some(now),
        ..callboard::Config::default()
    };
    (callboard::app_with(&settings, config), castlist, four_keys)
}

/// 生きている偽の castlist（使用量の答えつき）と four-keys（今は [`NOW`]）。
async fn live() -> (Router, Fake, Fake) {
    live_at(at(NOW)).await
}

/// [`live`] と同じだが、今を `now` に固める。
async fn live_at(now: OffsetDateTime) -> (Router, Fake, Fake) {
    let (router, castlist, four_keys) =
        start_at(fk::castlist_routes(), Some(fk::routes()), now).await;
    (router, castlist, four_keys.unwrap())
}

async fn page(router: &Router, path: &str) -> String {
    let (status, headers, body) = common::send(router, get(path)).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    assert_eq!(
        headers.get(header::CONTENT_SECURITY_POLICY).unwrap(),
        callboard::CSP,
        "{path}"
    );
    body
}

fn section<'a>(body: &'a str, id: &str) -> &'a str {
    let open = format!("<section id=\"{id}\">");
    let start = body
        .find(&open)
        .unwrap_or_else(|| panic!("{id} の節が無い: {body}"));
    let rest = &body[start..];
    &rest[..rest.find("</section>").expect("節の終わり")]
}

/// 表の行（`<tr…>…</tr>`）のうち、`needle` を含む物。
fn row<'a>(table: &'a str, needle: &str) -> &'a str {
    table
        .split("<tr")
        .find(|r| r.contains(needle))
        .unwrap_or_else(|| panic!("{needle} の行が無い: {table}"))
}

/// 問いの引数の値。
fn arg(uri: &str, name: &str) -> Option<String> {
    let (_, q) = uri.split_once('?')?;
    fk::query(Some(q))
        .into_iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v)
}

#[tokio::test]
async fn four_keys_の頁は_週の棒と_repo_の表と_今の状態を出す() {
    let (router, _castlist, _four_keys) = live().await;
    let body = page(&router, "/four-keys/").await;
    common::assert_here(&body, "/four-keys/");
    let weeks = section(&body, "weeks");
    // 図は、サーバーが組む SVG（script は使わない）。W0 は 13（推し量り 2）: 記した 11 の上に推し量りの 2 を積む。
    assert!(weeks.contains("<svg class=\"chart four-keys\""), "{weeks}");
    assert!(weeks.contains("<rect class=\"deploy\""), "{weeks}");
    assert!(weeks.contains("<rect class=\"inferred\""), "{weeks}");
    assert!(weeks.contains(">13（推 2）</text>"), "{weeks}");
    assert!(weeks.contains("途中"), "{weeks}");
    assert_eq!(
        common::without_i18n_scripts(&body)
            .matches("<script")
            .count(),
        0
    );
    // 週の表（窓は W46〜W49）: W46 は 13（推し量り 2）・障害率 8%（推 1）・リードタイム 37.0 時間（2.0 と、窓の前に merge
    // して W46 にデプロイした 72.0 の中央）・$1.00。W47 は 24・8%・中央 5.0 時間（bot を除く）・$2.50。今の W49 は途中。
    let r0 = row(weeks, ">W46</span>");
    assert!(weeks.contains(">W49 途中</span>"), "{weeks}");
    for cell in ["13（推し量り 2）", "8%（推 1）", "37.0 時間", "$1.00"] {
        assert!(r0.contains(cell), "{cell}: {r0}");
    }
    // 推し量りを含む数は黄の地（class）。含まない数には付けない。
    assert!(
        r0.contains("<span class=\"inferred\" data-i18n=\"fourKeys.inferred\""),
        "{r0}"
    );
    assert!(
        !row(weeks, "$2.50").contains("class=\"inferred\""),
        "{weeks}"
    );
    let r1 = row(weeks, "$2.50");
    for cell in [">24<", ">8%<", "5.0 時間"] {
        assert!(r1.contains(cell), "{cell}: {r1}");
    }
    // repo の表: デプロイの多い順。pagetray は 9（推し量り 2）・44%（推 2）・復元 2.5 時間。roster の復元は「-」。
    let repos = section(&body, "repos");
    assert!(
        repos.find("<td>roster</td>").unwrap() < repos.find("<td>pagetray</td>").unwrap(),
        "{repos}"
    );
    let pagetray = row(repos, "<td>pagetray</td>");
    for cell in [
        "9（推し量り 2）",
        "44%（推 2）",
        "5.9 時間",
        "2.5 時間",
        "エリート",
    ] {
        assert!(pagetray.contains(cell), "{cell}: {pagetray}");
    }
    let roster = row(repos, "<td>roster</td>");
    assert!(roster.contains(">65<"), "{roster}");
    // 1 時間未満のリードタイム（0.1 時間）は分で書く。
    assert!(roster.contains(">6 分<"), "{roster}");
    assert!(roster.contains("<span class=\"none\">-</span>"), "{roster}");
    // 今の状態: 開いた障害 1（題は HTML として逃がす）・記し忘れの候補 1・取り込みはいちばん古い pagetray の時刻（日本時間）。
    let now = section(&body, "now");
    assert!(!now.contains("<b>壊れた</b>"), "{now}");
    assert!(common::unescape(now).contains("<b>壊れた</b> 版"), "{now}");
    assert!(
        now.contains("直しの版のデプロイで、障害の記録が無い"),
        "{now}"
    );
    assert!(now.contains("<code>v3.0.1</code>"), "{now}");
    assert!(now.contains(">2026-12-04 05:35:02</time>"), "{now}");
    assert!(now.contains("(pagetray)"), "{now}");
    // heptascope への link（新しい tab）。
    assert!(
        body.contains(r#"<a href="http://127.0.0.1:8804/" target="_blank" rel="noopener" data-i18n="fourKeys.toHeptascope">heptascope で課題ごとに調べる</a>"#),
        "{body}"
    );
    common::check_i18n("four-keys", &body);
}

#[tokio::test]
async fn 問いはみな_同じ窓の_from_と_to_を_host_127_0_0_1_で送る() {
    let (router, castlist, four_keys) = live().await;
    page(&router, "/four-keys/").await;
    let seen = four_keys.seen();
    let metrics: Vec<&common::Seen> = seen
        .iter()
        .filter(|s| s.uri.starts_with("/api/metrics"))
        .collect();
    assert_eq!(metrics.len(), 2, "{seen:?}");
    let usage: Vec<common::Seen> = castlist
        .seen()
        .into_iter()
        .filter(|s| s.uri.starts_with("/api/usage"))
        .collect();
    assert_eq!(usage.len(), 1);
    // 窓は、固めた今（木曜）の週を含む 4 週（月曜 0 時 UTC から次の月曜 0 時まで）。GetMetrics の 2 度と使用量は同じ窓。
    let time_arg = |s: &common::Seen, name: &str| at(&arg(&s.uri, name).unwrap());
    let (from, to) = (at("2026-11-09T00:00:00Z"), at("2026-12-07T00:00:00Z"));
    for s in metrics.iter().copied().chain(usage.iter()) {
        assert_eq!(time_arg(s, "from"), from, "{}", s.uri);
        assert_eq!(time_arg(s, "to"), to, "{}", s.uri);
    }
    // ListChanges は、窓の前に merge して初めの週にデプロイした変更も読むため、from だけを 4 週前に広げる。
    let changes: Vec<&common::Seen> = seen
        .iter()
        .filter(|s| s.uri.starts_with("/api/changes"))
        .collect();
    assert_eq!(changes.len(), 1, "{seen:?}");
    assert_eq!(time_arg(changes[0], "from"), at("2026-10-12T00:00:00Z"));
    assert_eq!(time_arg(changes[0], "to"), to);
    // GetMetrics は、既定（引数なし）と recordedOnly=true の 2 度。開いた障害は open=true。repo ごとの取り込みの今。
    let recorded: Vec<Option<String>> = seen
        .iter()
        .filter(|s| s.uri.starts_with("/api/metrics"))
        .map(|s| arg(&s.uri, "recordedOnly"))
        .collect();
    assert_eq!(recorded.len(), 2);
    assert!(recorded.contains(&None) && recorded.contains(&Some("true".to_owned())));
    let incidents: Vec<&common::Seen> = seen
        .iter()
        .filter(|s| s.uri.starts_with("/api/incidents"))
        .collect();
    assert_eq!(incidents.len(), 1);
    assert_eq!(arg(&incidents[0].uri, "open").as_deref(), Some("true"));
    assert_eq!(seen.iter().filter(|s| s.uri == "/api/gaps").count(), 1);
    assert_eq!(seen.iter().filter(|s| s.uri == "/api/repos").count(), 1);
    let mut synced: Vec<&str> = seen
        .iter()
        .filter(|s| s.uri.ends_with("/sync-state"))
        .map(|s| s.uri.as_str())
        .collect();
    synced.sort_unstable();
    assert_eq!(
        synced,
        [
            "/api/repos/uraitakahito/pagetray/sync-state",
            "/api/repos/uraitakahito/roster/sync-state"
        ]
    );
    // どれも Host: 127.0.0.1 で、Origin は付けない。
    for s in &seen {
        assert_eq!(s.header("host"), Some("127.0.0.1"), "{}", s.uri);
        assert_eq!(s.header("origin"), None, "{}", s.uri);
    }
}

#[tokio::test]
async fn 窓は_固めた今から決め_月曜_0_時_utc_の直前と直後でも_数と額とリードタイムは同じ週に入る() {
    // 月曜 0 時ちょうど（窓は W47〜W50）と、その直前の日曜の終わり（窓は W46〜W49）。
    for (now, first, second, current, from) in [
        (
            "2026-12-07T00:00:00Z",
            "W47",
            "W48",
            "W50",
            "2026-11-16T00:00:00Z",
        ),
        (
            "2026-12-06T23:59:59Z",
            "W46",
            "W47",
            "W49",
            "2026-11-09T00:00:00Z",
        ),
    ] {
        let (router, castlist, four_keys) = live_at(at(now)).await;
        let body = page(&router, "/four-keys/").await;
        let weeks = section(&body, "weeks");
        let r0 = row(weeks, &format!(">{first}</span>"));
        for cell in ["13（推し量り 2）", "8%（推 1）", "37.0 時間", "$1.00"] {
            assert!(r0.contains(cell), "{now} {cell}: {r0}");
        }
        let r1 = row(weeks, &format!(">{second}</span>"));
        for cell in [">24<", "5.0 時間", "$2.50"] {
            assert!(r1.contains(cell), "{now} {cell}: {r1}");
        }
        assert!(
            weeks.contains(&format!(">{current} 途中</span>")),
            "{now}: {weeks}"
        );
        let usage = castlist.seen();
        let metrics = four_keys.seen();
        for s in usage
            .iter()
            .filter(|s| s.uri.starts_with("/api/usage"))
            .chain(metrics.iter().filter(|s| s.uri.starts_with("/api/metrics")))
        {
            assert_eq!(
                arg(&s.uri, "from").map(|v| at(&v)),
                Some(at(from)),
                "{now} {}",
                s.uri
            );
        }
    }
}

#[tokio::test]
async fn 記した物だけ_recorded_true_は_recordedonly_の答えで描き_推し量りを出さない() {
    let (router, _castlist, _four_keys) = live().await;
    let body = page(&router, "/four-keys/?recorded=true").await;
    let weeks = section(&body, "weeks");
    assert!(!weeks.contains("<rect class=\"inferred\""), "{weeks}");
    assert!(!weeks.contains("推"), "{weeks}");
    // W0 は記した物だけの 11（roster 10 + pagetray 1）。
    assert!(weeks.contains(">11</text>"), "{weeks}");
    let repos = section(&body, "repos");
    assert!(row(repos, "<td>pagetray</td>").contains(">7<"), "{repos}");
    assert!(!repos.contains("推"), "{repos}");
    // 推し量りも含める頁へ戻る link。
    assert!(
        body.contains(r#"<a href="/four-keys/" data-i18n="fourKeys.mode.toAll">"#),
        "{body}"
    );
    common::check_i18n("four-keys recorded", &body);
    // 既定の頁は、記した物だけの頁への link を出す。
    let body = page(&router, "/four-keys/").await;
    assert!(
        body.contains(
            r#"<a href="/four-keys/?recorded=true" data-i18n="fourKeys.mode.toRecorded">"#
        ),
        "{body}"
    );
}

#[tokio::test]
async fn recorded_は_true_だけを受け_知らない引数は_400() {
    let (router, _castlist, four_keys) = live().await;
    for path in [
        "/four-keys/?recorded=1",
        "/four-keys/?recorded=yes",
        "/four-keys/?week=1",
    ] {
        let (status, _, body) = common::send(&router, get(path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
    }
    // 断った問いでは、上流に聞かない。
    assert!(
        four_keys.seen().iter().all(|s| s.uri == "/healthz"),
        "{:?}",
        four_keys.seen()
    );
}

#[tokio::test]
async fn four_keys_が止まっていても_頁は_200_で_four_keys_の所に訳を書く() {
    let castlist = Fake::start(fk::castlist_routes()).await;
    let pagetray = Fake::start(common::pagetray_routes()).await;
    let down = common::nowhere().await;
    let settings = callboard::config::Settings {
        four_keys: Some(down.clone()),
        ..common::settings(&castlist.url(), &pagetray.url())
    };
    let router = callboard::app(&settings);
    let body = page(&router, "/four-keys/").await;
    let why = "four-keys に聞けません（つながりません）";
    for id in ["weeks", "repos", "now"] {
        assert!(section(&body, id).contains(why), "{id}: {body}");
    }
    assert!(!body.contains(&down), "{body}");
    // heptascope への link は出す。
    assert!(body.contains("heptascope で課題ごとに調べる"), "{body}");
    common::check_i18n("four-keys 止まった", &body);
}

#[tokio::test]
async fn castlist_だけが止まった時は_額の所だけに訳を書き_数は出す() {
    let down = common::nowhere().await;
    let pagetray = Fake::start(common::pagetray_routes()).await;
    let four_keys = Fake::start(fk::routes()).await;
    let settings = callboard::config::Settings {
        four_keys: Some(four_keys.url()),
        ..common::settings(&down, &pagetray.url())
    };
    let router = callboard::app(&settings);
    let body = page(&router, "/four-keys/").await;
    let weeks = section(&body, "weeks");
    assert!(weeks.contains(">13（推 2）</text>"), "{weeks}");
    assert!(
        weeks.contains("週の額を出せません: castlist に聞けません（つながりません）"),
        "{weeks}"
    );
    // 額の欄は「-」（訳の値の `$t` のほかに、ドルの字が無い）。
    assert!(!weeks.contains("$0.") && !weeks.contains("$1."), "{weeks}");
    assert!(!section(&body, "repos").contains("聞けません"), "{body}");
    assert!(!section(&body, "now").contains("聞けません"), "{body}");
    common::check_i18n("four-keys castlist 止まった", &body);
}

#[tokio::test]
async fn four_keys_の聞く先が無ければ_頁は_200_で設定が無いことと設定の名を書き_どこにも聞かない() {
    let (router, castlist, _) = start(fk::castlist_routes(), None).await;
    let body = page(&router, "/four-keys/").await;
    let unset = section(&body, "unset");
    assert!(unset.contains("設定がありません"), "{unset}");
    assert!(
        unset.contains("<code>CALLBOARD_FOUR_KEYS_URL</code>"),
        "{unset}"
    );
    assert!(!body.contains("<section id=\"weeks\">"), "{body}");
    assert!(
        !body.contains("届きません") && !body.contains("つながっています"),
        "{body}"
    );
    assert!(castlist.seen().is_empty(), "{:?}", castlist.seen());
    common::check_i18n("four-keys 設定なし", &body);
}

#[tokio::test]
async fn four_keys_が引数を断った_400_は_断った訳をそのまま書く() {
    let (router, _castlist, _four_keys) =
        start(fk::castlist_routes(), Some(fk::routes_rejecting_metrics())).await;
    let body = page(&router, "/four-keys/").await;
    let weeks = section(&body, "weeks");
    assert!(
        weeks.contains("four-keys が引数を断りました: from が to より前でない"),
        "{weeks}"
    );
    // 断られたのは GetMetrics だけなので、今の状態は出す。
    assert!(
        section(&body, "now").contains("<code>v3.0.1</code>"),
        "{body}"
    );
    common::check_i18n("four-keys 400", &body);
}

#[tokio::test]
async fn 頭の帯の_four_keys_は_使用量とページの間で_入口の_four_keys_の節からも_link_する() {
    for configured in [false, true] {
        let (router, _castlist, _four_keys) = start(
            common::castlist_routes(),
            configured.then(common::four_keys_routes),
        )
        .await;
        for path in ["/", "/four-keys/", "/no/such"] {
            let (_, _, body) = common::send(&router, get(path)).await;
            let nav = &body[body.find("<nav").unwrap()..body.find("</nav>").unwrap()];
            let usage = nav.find("data-i18n=\"nav.usage\"").unwrap();
            // four-keys の画面では、今の画面の印（t-u84a）が付く。
            let here = if path == "/four-keys/" {
                " aria-current=\"page\""
            } else {
                ""
            };
            let link = nav
                .find(&format!(
                    r#"<a href="/four-keys/" data-i18n="nav.fourKeys"{here}>Four Keys</a>"#
                ))
                .unwrap_or_else(|| panic!("{path}: {nav}"));
            let pages = nav.find("data-i18n=\"nav.pages\"").unwrap();
            assert!(usage < link && link < pages, "{path}: {nav}");
        }
        let home = page(&router, "/").await;
        let section = section(&home, "four-keys");
        assert!(
            section.contains(r#"<a href="/four-keys/" data-i18n="nav.fourKeys">Four Keys</a>"#),
            "{configured}: {section}"
        );
    }
}
