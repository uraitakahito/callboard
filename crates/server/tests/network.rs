//! 相関図（`GET /graph/network`）の画面。castlist の画面の試験（castlist の tests/ui.rs の「相関図」と「期間の欄」）を移し、
//! AI-47 で「期間の筋」の時のトンネル（3D）にした物。材料の道（`GET /api/network/lanes`）は tests/network_lanes.rs、
//! 描いた絵は browser の試験（e2e/）で見る。
mod common;

use axum::http::{StatusCode, header};
use common::{App, get};

async fn start() -> App {
    App::start_with(
        common::castlist_routes(),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await
}

/// `#network` の data-src（HTML の逃がしを戻した字）。
fn data_src(body: &str) -> String {
    let at = body.find("data-src=\"").expect("data-src") + 10;
    let rest = &body[at..];
    unescape(&rest[..rest.find('"').unwrap()])
}

fn unescape(s: &str) -> String {
    s.replace("&#38;", "&")
        .replace("&#34;", "\"")
        .replace("&#60;", "<")
        .replace("&#62;", ">")
}

/// 名の付いた link の href（HTML の逃がしを戻した字）。
fn link_to(body: &str, name: &str) -> String {
    let end = body
        .find(&format!("\">{name}</a>"))
        .unwrap_or_else(|| panic!("{name} の link が無い: {body}"));
    let start = body[..end].rfind("href=\"").unwrap() + 6;
    // 字の鍵（data-i18n）が href の後に付くので、href の値は次の `"` まで。
    let end = start + body[start..end].find('"').unwrap_or(end - start);
    unescape(&body[start..end])
}

/// `name` の欄（`<input … name="…" …>`）。
fn input<'a>(body: &'a str, name: &str) -> &'a str {
    let at = body
        .find(&format!("name=\"{name}\""))
        .unwrap_or_else(|| panic!("{name} の欄が無い"));
    let start = body[..at].rfind("<input").unwrap();
    &body[start..start + body[start..].find('>').unwrap()]
}

/// `?v=` の付いた href（`<prefix>?v=` で始まる所から `"` まで）。
fn href<'a>(body: &'a str, prefix: &str) -> &'a str {
    let at = body
        .find(&format!("{prefix}?v="))
        .unwrap_or_else(|| panic!("{prefix} の href が無い"));
    &body[at..at + body[at..].find('"').unwrap()]
}

#[tokio::test]
async fn 相関図は_callboard_が配る_script_と_css_だけを_v_の付いた_href_で読み_inline_の_script_と_style_が無く_castlist_に聞かない()
 {
    let app = start().await;
    let (status, headers, body) = app.send(get("/graph/network")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(headers.get(header::CONTENT_SECURITY_POLICY).is_some());
    assert!(
        body.contains("<title data-i18n=\"network.title\">相関図 ・ callboard</title>"),
        "{body}"
    );
    for inline in ["<style", "style="] {
        assert!(!body.contains(inline), "{inline}");
    }
    // script は src で読む 2 つだけ（束ねた 3D の library と network.js。どちらの path にも中身の写しの頭が付く。
    // 束ねた物は名に版が入らず、長く持たせて配るので、素の path で読まない）。
    let page = common::without_i18n_scripts(&body);
    let scripts: Vec<&str> = page
        .match_indices("<script")
        .map(|(at, _)| &page[at..at + page[at..].find('>').unwrap() + 1])
        .collect();
    assert_eq!(scripts.len(), 2, "{scripts:?}");
    assert!(
        scripts[0].starts_with("<script src=\"/static/vendor/network3d.min.js?v=")
            && scripts[0].len() == 61,
        "{}",
        scripts[0]
    );
    assert!(
        scripts[1].starts_with("<script src=\"/static/network.js?v=") && scripts[1].len() == 48,
        "{}",
        scripts[1]
    );
    assert_eq!(page.matches("</script>").count(), 2);
    assert!(!body.contains("\"/static/vendor/network3d.min.js\""));
    // 束ねた library の CSS も、`?v=` の付いた href で読む。
    assert!(
        body.contains(&format!(
            "<link rel=\"stylesheet\" href=\"{}\">",
            href(&body, "/static/vendor/network3d.css")
        )),
        "{body}"
    );
    assert!(!body.contains("\"/static/vendor/network3d.css\""));
    // 材料は、callboard の材料の道から引く。
    assert_eq!(data_src(&body), "/api/network/lanes");
    // 画面を組む時は castlist に聞かない（図の材料は script が後で引く）。
    assert!(app.castlist.seen().is_empty(), "{:?}", app.castlist.seen());
}

#[tokio::test]
async fn 相関図の_v_の_href_は_束ねた_library_と_css_と_network_js_を配る() {
    let app = start().await;
    let body = app.html("/graph/network").await;
    common::assert_here(&body, "/graph/network");
    for (prefix, content_type) in [
        (
            "/static/vendor/network3d.min.js",
            "application/javascript; charset=utf-8",
        ),
        ("/static/vendor/network3d.css", "text/css; charset=utf-8"),
        (
            "/static/network.js",
            "application/javascript; charset=utf-8",
        ),
    ] {
        let path = href(&body, prefix);
        let (status, headers, served) = app.send(get(path)).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap(),
            content_type,
            "{path}"
        );
        assert!(headers.get(header::CONTENT_SECURITY_POLICY).is_none());
        assert!(served.len() > 500, "{path}");
    }
    // network.js は、材料を data-src から引き、押したセッションはパネルの断片（/graph/network/session/<id>）を DOMParser で読んで出し、
    // 課題の名は課題のパネルの断片（/graph/network/task/<Key>）を同じく読んで出し（t-fg7q。前は課題のやりとりの画面へ移った）、字を innerHTML で
    // 置かず、library の nodeLabel（innerHTML に入る）に名を渡さない。
    let (_, _, script) = app.send(get(href(&body, "/static/network.js"))).await;
    assert!(script.contains("container.dataset.src"), "data-src を読む");
    assert!(script.contains(
        "const PANEL_PATHS = { session: '/graph/network/session/', task: '/graph/network/task/' };"
    ));
    assert!(script.contains("new DOMParser().parseFromString("));
    assert!(!script.contains("window.location.assign(`/actors/"));
    assert!(!script.contains("window.location.assign("));
    assert!(script.contains("{ kind: 'task', value: n.key }"));
    assert!(!script.contains(".innerHTML"));
    assert!(script.contains(".nodeLabel(() => '')"));
}

#[tokio::test]
async fn 相関図は前の一覧の頁を指さず_3d_を描けない_browser_に_要る物だけを書く() {
    let app = start().await;
    let body = app
        .html("/graph/network?label=tpm.key:t-23zs&from=2026-11-22T13:00&to=2026-11-22T15:00")
        .await;
    // 前の一覧の頁（t-q7bu の 5.0.0 で消した）への link は無い。
    assert!(!body.contains("/actors"), "{body}");
    // タイムライン（AI-47 で消した）への link は無い。
    assert!(!body.contains("/graph/timeline"), "{body}");
    assert!(!body.contains("toTimeline"), "{body}");
    // 3D を描けない browser（script を切った時・WebGL の無い時。後の物は script が出すので、初めは隠してある）には、要る物だけを書く。
    let needs = "相関図を表示するには、WebGL と JavaScript が必要です。";
    for note in [
        format!(
            "<noscript><p class=\"noscript note\" data-i18n=\"network.needs\">{needs}</p></noscript>"
        ),
        format!(
            "<p id=\"network-nowebgl\" class=\"note\" hidden data-i18n=\"network.needs\">{needs}</p>"
        ),
    ] {
        assert!(body.contains(&note), "{note}: {body}");
    }
    // 図の下に在ったセッションの表（5.8.1 まで）と、そこへの link は無い。
    assert!(!body.contains("<table"), "{body}");
    assert!(!body.contains("#sessions"), "{body}");
    let body = app.html("/graph/network").await;
    // 絞り込みの form は、callboard の相関図へ送る。
    assert!(
        body.contains("<form class=\"filters\" method=\"get\" action=\"/graph/network\">"),
        "{body}"
    );
    assert_eq!(link_to(&body, "条件を消す"), "/graph/network");
}

#[tokio::test]
async fn 相関図は_絞りを材料の道へ渡し_期間は日本時間の_rfc_3339_にそろえる() {
    let app = start().await;
    for (uri, want) in [
        (
            "/graph/network?label=tpm.key:t-23zs",
            "?label=tpm.key:t-23zs",
        ),
        // 空の値は、付けなかったのと同じ（form は空の欄も送る）。
        ("/graph/network?label=&from=&to=", ""),
        // 日時の欄の値（日本時間）は、時差を付けた RFC 3339 に。RFC 3339 の値は、そのまま。
        (
            "/graph/network?from=2026-11-22T13:00&to=2026-11-22T14:00",
            "?from=2026-11-22T13:00:00%2B09:00&to=2026-11-22T14:00:00%2B09:00",
        ),
        (
            "/graph/network?to=2026-11-22T05:00:00Z&label=a:b%20c",
            "?to=2026-11-22T05:00:00Z&label=a:b%20c",
        ),
    ] {
        let body = app.html(uri).await;
        assert_eq!(
            data_src(&body),
            format!("/api/network/lanes{want}"),
            "{uri}"
        );
    }
}

#[tokio::test]
async fn 期間の欄は_稼働した期間で_今の期間を日本時間で出し_直近_24_時間を頭に期間をすぐ選ぶ_link_を出す()
 {
    let app = start().await;
    let body = app
        .html("/graph/network?label=tpm.key:t-23zs&from=2026-11-22T04:00:00Z&to=2026-11-22T05:00:30.500Z")
        .await;
    let from = input(&body, "from");
    assert!(
        from.contains("type=\"datetime-local\"") && from.contains("value=\"2026-11-22T13:00\""),
        "{from}"
    );
    assert!(input(&body, "to").contains("value=\"2026-11-22T14:00:30.500\""));
    assert!(input(&body, "label").contains("value=\"tpm.key:t-23zs\""));
    assert!(
        body.contains("<span data-i18n=\"network.filters.activeFrom\">稼働した期間（から）</span>")
    );
    assert!(
        body.contains("<span data-i18n=\"network.filters.activeTo\">稼働した期間（まで）</span>")
    );
    // 期間をすぐ選ぶ link は、今の条件のまま、期間だけを日本時間の RFC 3339 で替える。相関図だけ、頭に直近 24 時間。
    let names = ["直近 24 時間", "直近 1 時間", "今日", "昨日", "直近 7 日"];
    let mut ats = Vec::new();
    for name in names {
        let href = link_to(&body, name);
        ats.push(body.find(&format!(">{name}</a>")).unwrap());
        let (path, query) = href.split_once('?').expect("引数");
        assert_eq!(path, "/graph/network", "{name}");
        let pairs: Vec<(&str, &str)> = query
            .split('&')
            .map(|p| p.split_once('=').unwrap())
            .collect();
        assert_eq!(pairs.len(), 3, "{href}");
        assert_eq!(pairs[0], ("label", "tpm.key:t-23zs"));
        assert_eq!(pairs[1].0, "from");
        assert_eq!(pairs[2].0, "to");
        for (_, value) in &pairs[1..] {
            assert!(value.ends_with("%2B09:00") && value.len() == 27, "{value}");
        }
    }
    assert!(ats.windows(2).all(|w| w[0] < w[1]), "並びの順: {ats:?}");
    // 直近 24 時間は、今から 24 時間前から今まで（時刻の字の日付が 1 日違い、時刻は同じ）。
    let day = link_to(&body, "直近 24 時間");
    let from = &day[day.find("from=").unwrap() + 5..day.find("&to=").unwrap()];
    let to = &day[day.find("&to=").unwrap() + 4..];
    assert_eq!(from[10..], to[10..], "{day}");
}

#[tokio::test]
async fn 相関図の引数の誤りは_引数の名を書いた_400_の画面で_castlist_に聞かない() {
    let app = start().await;
    for (uri, word) in [
        (
            "/graph/network?nope=1",
            "知らない引数: nope（使えるのは label・from・to・session・task）",
        ),
        (
            "/graph/network?label=nocolon",
            "label は「鍵:値」の形（nocolon）",
        ),
        ("/graph/network?label=UPPER:x", "label は「鍵:値」の形"),
        // 日時の欄の読めない値は、欄の見出し（稼働した期間）と直し方を、です・ます で。
        (
            "/graph/network?from=yesterday",
            "「稼働した期間（から）」の日時を読めません。日時の欄で選ぶか、2026-11-22T13:00 の形で入れてください。",
        ),
        (
            "/graph/network?to=2026-13-01T00:00",
            "「稼働した期間（まで）」の日時を読めません。",
        ),
        (
            "/graph/network?from=2026-11-22T15:00&to=2026-11-22T13:00",
            "「稼働した期間（まで）」は、「稼働した期間（から）」より後にしてください。",
        ),
    ] {
        let (status, headers, body) = app.send(get(uri)).await;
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
async fn 相関図も利用者の字を_html_で逃がす() {
    let app = start().await;
    let body = app
        .html("/graph/network?label=a:%3Cscript%3Ealert(1)%3C/script%3E%22")
        .await;
    assert!(!body.contains("<script>alert"), "{body}");
    assert!(
        input(&body, "label")
            .contains("value=\"a:&#60;script&#62;alert(1)&#60;/script&#62;&#34;\""),
        "{body}"
    );
    // URL の引数としても包む。
    assert_eq!(
        data_src(&body),
        "/api/network/lanes?label=a:%3Cscript%3Ealert%281%29%3C%2Fscript%3E%22"
    );
    // 誤りの画面でも。
    let (_, _, body) = app.send(get("/graph/network?label=%3Cb%3E")).await;
    assert!(
        !body.contains("<b>") && body.contains("&#60;b&#62;"),
        "{body}"
    );
}

#[tokio::test]
async fn 相関図は_見出しと行き来と説明と凡例を決めた字で書き_カメラの釦は無い() {
    let app = start().await;
    let body = app.html("/graph/network").await;
    for word in [
        "<legend data-i18n=\"filters.legend\">絞り込み</legend>",
        "<span data-i18n=\"filters.label\">ラベル</span> <input",
        "稼働した期間（から）",
        "期間（今の条件のまま、期間だけを替えます）",
        "<button type=\"submit\" data-i18n=\"filters.submit\">絞り込む</button>",
        "<legend data-i18n=\"network.controls.legend\">表示する点を選ぶ</legend>",
        // 説明の文は図の線から始める（奥行きの文は、見れば分かるので消した。t-hars）。
        "<p data-i18n=\"network.legend\">周りに並ぶ細い線は課題の筋で",
        "<svg class=\"role-key r-tpm\" viewBox=\"0 0 14 14\" aria-hidden=\"true\">",
        "<span data-i18n=\"network.keys.role.tpm\">立方体: TPM</span>",
        "三角錐: Staff Engineer",
        "逆さの四角錐: Auditor",
        "八面体: 人",
        "灰の球: 役割の分からないセッション",
        "緑の輪と光: 稼働中のセッション・課題",
        "線の色: 起こした側の役割",
        "太い線と流れる粒: 起動した",
        "紫の線: 引き継いだ",
        "時刻は日本時間（UTC+9）で、castlist が受け取った時刻です。",
    ] {
        assert!(body.contains(word), "{word}: {body}");
    }
    // 凡例は役割の印で、model の色の丸（5.2.0 まで）は出さない。説明の文に奥行きの文（5.4.0 まで）は無い。
    for gone in [
        "node-key m-opus",
        "network.keys.otherModel",
        "色は最新の model",
        "奥行きは時刻",
        // カメラの釦（横から・正面から・動いている課題へ）は 5.5.0 まで。消した（t-tqgp）。
        "network-views",
        "data-view=",
        "network.views",
    ] {
        assert!(!body.contains(gone), "{gone}: {body}");
    }
}

#[tokio::test]
async fn 前の中継の道は無い() {
    let app = start().await;
    let (status, _, _) = app.send(get("/api/castlist/graph")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(app.castlist.seen().is_empty());
}

#[tokio::test]
async fn 束ねた_3d_の_library_と_その_css_を_callboard_が配る() {
    let app = start().await;
    for (path, content_type, vendored) in [
        (
            "/static/vendor/network3d.min.js",
            "application/javascript; charset=utf-8",
            include_str!("../../../static/vendor/network3d.min.js"),
        ),
        (
            "/static/vendor/network3d.css",
            "text/css; charset=utf-8",
            include_str!("../../../static/vendor/network3d.css"),
        ),
    ] {
        let (status, headers, body) = app.send(get(path)).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(headers.get(header::CONTENT_TYPE).unwrap(), content_type);
        assert_eq!(
            headers.get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
            "nosniff"
        );
        assert_eq!(
            headers.get(header::CACHE_CONTROL).unwrap(),
            "public, max-age=31536000, immutable"
        );
        // repo に commit した file と同じ字（lock から束ね直した物と同じかは ci/check-bundle.sh が見る）。
        assert!(body == vendored, "{path}");
    }
    // 束ねた script は、相関図の script が読む 1 つの名を置き、<style> を差し込まない（CSP が断るので、CSS は file で配る）。
    let script = include_str!("../../../static/vendor/network3d.min.js");
    assert!(script.contains("CallboardNetwork3D"));
    assert!(!script.contains("createElement(\"style\")"));
}

#[tokio::test]
async fn 前のタイムラインの道は_相関図へ_308_で送り_ラベルと期間だけを運ぶ() {
    let app = start().await;
    for (from, to) in [
        ("/graph/timeline", "/graph/network"),
        (
            "/graph/timeline?label=tpm.key:t-23zs&from=2026-11-22T13:00&to=2026-11-22T15:00",
            "/graph/network?label=tpm.key:t-23zs&from=2026-11-22T13:00&to=2026-11-22T15:00",
        ),
        // ほかの引数は落とす。
        (
            "/graph/timeline?kind=ai&label=project:x",
            "/graph/network?label=project:x",
        ),
    ] {
        let (status, headers, _) = app.send(get(from)).await;
        assert_eq!(status, StatusCode::PERMANENT_REDIRECT, "{from}");
        assert_eq!(headers.get(header::LOCATION).unwrap(), to, "{from}");
    }
}

#[tokio::test]
async fn 前の引数_actor_で来たら_session_に替えた相関図へ_308_で送り_ほかの引数は並びを保つ() {
    use common::castlist::SE1;
    let app = start().await;
    for (from, to) in [
        (
            format!("/graph/network?actor={SE1}"),
            format!("/graph/network?session={SE1}"),
        ),
        // ほかの引数は、並びを保って残す。
        (
            format!(
                "/graph/network?label=tpm.key:t-23zs&actor={SE1}&from=2026-11-22T13:00&to=2026-11-22T15:00"
            ),
            format!(
                "/graph/network?label=tpm.key:t-23zs&session={SE1}&from=2026-11-22T13:00&to=2026-11-22T15:00"
            ),
        ),
        // 両方あれば session を取り、actor を落とす。
        (
            format!("/graph/network?actor=x&label=a:b&session={SE1}"),
            format!("/graph/network?label=a:b&session={SE1}"),
        ),
    ] {
        let (status, headers, _) = app.send(get(&from)).await;
        assert_eq!(status, StatusCode::PERMANENT_REDIRECT, "{from}");
        assert_eq!(headers.get(header::LOCATION).unwrap(), &to, "{from}");
    }
}

#[tokio::test]
async fn 前のパネルの道は_今のパネルの道へ_308_で送り_引数を運ぶ() {
    use common::castlist::SE1;
    let app = start().await;
    for (from, to) in [
        (
            format!("/graph/network/actor/{SE1}"),
            format!("/graph/network/session/{SE1}"),
        ),
        (
            format!("/graph/network/actor/{SE1}?label=tpm.key:t-23zs&from=2026-11-22T13:00"),
            format!("/graph/network/session/{SE1}?label=tpm.key:t-23zs&from=2026-11-22T13:00"),
        ),
        // 前の名の引数（actor）は session に替える。
        (
            format!("/graph/network/actor/{SE1}?actor={SE1}&label=a:b"),
            format!("/graph/network/session/{SE1}?session={SE1}&label=a:b"),
        ),
    ] {
        let (status, headers, _) = app.send(get(&from)).await;
        assert_eq!(status, StatusCode::PERMANENT_REDIRECT, "{from}");
        assert_eq!(headers.get(header::LOCATION).unwrap(), &to, "{from}");
    }
}

#[tokio::test]
async fn 前のプロフィールの道は_相関図のパネルへ_308_で送り_期間を付けない() {
    use common::castlist::SE1;
    let app = start().await;
    for (from, to) in [
        (
            format!("/actors/{SE1}"),
            format!("/graph/network?session={SE1}"),
        ),
        // 引数は運ばない。id の字は逃がす。
        (
            "/actors/a%20b?label=x:y".to_owned(),
            "/graph/network?session=a%20b".to_owned(),
        ),
    ] {
        let (status, headers, _) = app.send(get(&from)).await;
        assert_eq!(status, StatusCode::PERMANENT_REDIRECT, "{from}");
        assert_eq!(headers.get(header::LOCATION).unwrap(), &to, "{from}");
    }
    // 送った先は、期間をセッションから決めてパネルを出す（下の「期間を書かずにセッションを名指すと」）。
    let app = start_panel().await;
    let body = app.html(&format!("/graph/network?session={SE1}")).await;
    assert!(aside(&body).contains("se.1"), "{body}");
}

#[tokio::test]
async fn 消した表の引数の付いた相関図の_url_は_今の引数だけの_url_へ_308_で送る() {
    use common::castlist::SE1;
    let app = start().await;
    for (from, to) in [
        // 表の絞り・並べ・頁の引数は落とし、図の絞りと選んだセッション・課題は運ぶ。
        (
            "/graph/network?label=a:b&binding=x:y&at=2026-11-22T13:00&kind=ai&model=m&effort=e&active=true\
             &launched_by=z&skewed=true&sort=entered&order=asc&limit=2&after=c&from=2026-11-22T13:00&task=AI-47"
                .to_owned(),
            "/graph/network?label=a:b&from=2026-11-22T13:00&task=AI-47".to_owned(),
        ),
        ("/graph/network?kind=ai".to_owned(), "/graph/network".to_owned()),
        // 空の欄ごと送った表の form の URL も同じ。
        (
            "/graph/network?kind=&label=a:b".to_owned(),
            "/graph/network?label=a:b".to_owned(),
        ),
        // 2 つ目からの label は表だけに効いた（図は初めの 1 つだけで絞っていた）。
        (
            "/graph/network?label=a:b&label=c:d".to_owned(),
            "/graph/network?label=a:b".to_owned(),
        ),
        // 前の名 actor と一緒でも、1 度で送る。
        (
            format!("/graph/network?kind=ai&actor={SE1}&label=a:b"),
            format!("/graph/network?session={SE1}&label=a:b"),
        ),
    ] {
        let (status, headers, _) = app.send(get(&from)).await;
        assert_eq!(status, StatusCode::PERMANENT_REDIRECT, "{from}");
        assert_eq!(
            headers.get(header::LOCATION).unwrap().to_str().unwrap(),
            to,
            "{from}"
        );
    }
    assert!(app.castlist.seen().is_empty());
    // 空の label の重なりは、付けなかったのと同じ（送らない）。
    app.html("/graph/network?label=a:b&label=").await;
}

#[tokio::test]
async fn 前の一覧の道は_相関図へ_308_で送り_期間の名を替えて_初めの_label_と期間だけを運ぶ() {
    let app = start().await;
    for from in ["/actors/", "/actors"] {
        let query = "label=tpm.key:t-23zs&label=role:swe&active_from=2026-11-22T13:00\
                     &active_to=2026-11-22T15:00&kind=ai&sort=name&order=asc&after=x&nope=1&at=";
        let (status, headers, _) = app.send(get(&format!("{from}?{query}"))).await;
        assert_eq!(status, StatusCode::PERMANENT_REDIRECT, "{from}");
        // 消した表の引数（kind・sort・order・after）と 2 つ目の label・知らない引数（nope）・空の値（at）は落とす。
        assert_eq!(
            headers.get(header::LOCATION).unwrap(),
            "/graph/network?label=tpm.key:t-23zs&from=2026-11-22T13:00&to=2026-11-22T15:00",
            "{from}"
        );
    }
    // 片方の端だけでも、書いた期間のまま運ぶ。
    let (_, headers, _) = app.send(get("/actors/?active_to=2026-11-22T15:00")).await;
    assert_eq!(
        headers.get(header::LOCATION).unwrap(),
        "/graph/network?to=2026-11-22T15:00"
    );
}

#[tokio::test]
async fn 前の一覧の道は_期間が無ければ_前の既定の直近_7_日を書いて送る() {
    use time::OffsetDateTime;
    use time::format_description::well_known::Rfc3339;
    let app = start().await;
    let before = OffsetDateTime::now_utc();
    let (status, headers, _) = app.send(get("/actors/?label=a:b&kind=ai")).await;
    let after = OffsetDateTime::now_utc();
    assert_eq!(status, StatusCode::PERMANENT_REDIRECT);
    let location = headers.get(header::LOCATION).unwrap().to_str().unwrap();
    let rest = location
        .strip_prefix("/graph/network?label=a:b&from=")
        .unwrap_or_else(|| panic!("{location}"));
    let (from, to) = rest.split_once("&to=").expect(location);
    let at = |s: &str| OffsetDateTime::parse(&s.replace("%2B", "+"), &Rfc3339).unwrap();
    let (from, to) = (at(from), at(to));
    // 終わりは今（秒に切り上げ。日本の時刻）、始めはその 7 日前。
    assert_eq!(to.offset().whole_hours(), 9, "{location}");
    assert!(to >= before.replace_nanosecond(0).unwrap(), "{location}");
    assert!(to <= after + time::Duration::seconds(1), "{location}");
    assert_eq!(to - from, time::Duration::days(7), "{location}");
}

// --- 選んだセッションのパネル（t-q7bu） ---

/// 偽の castlist（se.1 の答え。ほかの id は 404）で起こす。
async fn start_panel() -> App {
    App::start_with(
        common::castlist::routes(
            common::castlist::se1_session(),
            common::castlist::se1_lineage(),
        ),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await
}

/// パネル（`<aside id="session-panel">` から `</aside>` まで）。
fn aside(body: &str) -> &str {
    let start = body
        .find("<aside id=\"session-panel\"")
        .unwrap_or_else(|| panic!("パネルが無い: {body}"));
    &body[start..start + body[start..].find("</aside>").expect("パネルの終わり") + 8]
}

const SE1_FROM: &str = "2026-11-21T13:00:00%2B09:00";
const SE1_TO: &str = "2026-11-22T13:00:00%2B09:00";

#[tokio::test]
async fn 期間を書かずにセッションを名指すと_期間をセッションから決め_パネルを図の横に出す() {
    use common::castlist::{SE1, TPM};
    let app = start_panel().await;
    let body = app.html(&format!("/graph/network?session={SE1}")).await;
    common::check_i18n("network.rs:panel", &body);
    // se.1 は 10:00 に登場し 13:00 に退場した（24 時間に満たない）ので、退場から 24 時間前までの窓。
    let window = format!("from={SE1_FROM}&to={SE1_TO}");
    assert_eq!(data_src(&body), format!("/api/network/lanes?{window}"));
    assert!(
        input(&body, "from").contains("value=\"2026-11-21T13:00\""),
        "{body}"
    );
    assert!(
        input(&body, "to").contains("value=\"2026-11-22T13:00\""),
        "{body}"
    );
    // 選んだセッションは form が hidden で持ち回し、すぐ選ぶ期間の link も残す。材料の道には付けない。
    assert!(
        input(&body, "session")
            .contains(&format!("type=\"hidden\" name=\"session\" value=\"{SE1}\""))
    );
    assert!(link_to(&body, "直近 24 時間").contains(&format!("session={SE1}")));
    assert!(body.contains("class=\"network-main with-panel\""), "{body}");

    let panel = aside(&body);
    assert!(
        panel.contains(&format!("data-session=\"{SE1}\"")),
        "{panel}"
    );
    assert!(
        panel.contains("<h2 id=\"session-panel-name\">se.1</h2>"),
        "{panel}"
    );
    assert!(
        panel.contains(&format!(
            "href=\"/graph/network?{}\" data-close",
            unescape_amp(&window)
        )),
        "{panel}"
    );
    // パネルの中の、ほかのセッションへの link は相関図のパネルを指す（今の絞りのまま）。
    assert!(
        panel.contains(&format!(
            "href=\"/graph/network?{}&#38;session={TPM}\"",
            unescape_amp(&window)
        )),
        "{panel}"
    );
    assert!(!panel.contains("href=\"/actors/"), "{panel}");
    assert!(panel.contains("<section id=\"usage\">"), "{panel}");
}

/// HTML の属性の `&`（askama は `&#38;` に逃がす）。
fn unescape_amp(query: &str) -> String {
    query.replace('&', "&#38;")
}

#[tokio::test]
async fn 期間を書いてセッションを名指すと_期間はそのまま() {
    use common::castlist::SE1;
    let app = start_panel().await;
    let body = app
        .html(&format!(
            "/graph/network?label=tpm.key:AI-47&from=2026-11-22T09:00&to=2026-11-22T12:00&session={SE1}"
        ))
        .await;
    let src = data_src(&body);
    assert!(
        src.starts_with("/api/network/lanes?label=tpm.key:AI-47&from=2026-11-22T09:00:00%2B09:00"),
        "{src}"
    );
    assert!(!src.contains("session"), "{src}");
    assert!(aside(&body).contains("<h2 id=\"session-panel-name\">se.1</h2>"));
}

#[tokio::test]
async fn 無いセッションを名指すと_パネルにその訳を書き_期間は既定のまま() {
    use common::castlist::MISSING;
    let app = start_panel().await;
    for id in [MISSING, "nope"] {
        let body = app.html(&format!("/graph/network?session={id}")).await;
        assert_eq!(data_src(&body), "/api/network/lanes", "{id}");
        let panel = aside(&body);
        assert!(
            panel.contains("<p class=\"error\" data-i18n=\"profile.notFound\">"),
            "{panel}"
        );
        assert!(
            panel.contains("href=\"/graph/network\" data-close"),
            "{panel}"
        );
        // 無いセッションは持ち回さない（絞りの form の hidden にも、すぐ選ぶ期間の link にも付けない）。
        assert!(!body.contains("name=\"session\""), "{body}");
        assert!(!body.contains(&format!("session={id}")), "{body}");
    }
}

#[tokio::test]
async fn castlist_に聞けなければ_頁は_200_で図の枠を出し_パネルに訳を書き_断片の道は_503() {
    use common::castlist::SE1;
    // 止まっている。
    let down = common::nowhere().await;
    let pagetray = common::Fake::start(common::pagetray_routes()).await;
    let router = callboard::app(&common::settings(&down, &pagetray.url()));

    let (status, _, body) =
        common::send(&router, get(&format!("/graph/network?session={SE1}"))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // 図の枠は出す（期間はセッションから決められないので、既定のまま）。
    assert_eq!(data_src(&body), "/api/network/lanes");
    let panel = aside(&body);
    assert!(
        panel.contains("castlist に聞けません（つながりません）"),
        "{panel}"
    );
    assert!(!panel.contains(&down), "{panel}");
    // 次に読めるかもしれないので、選んだセッションは持ち回す。
    assert!(
        input(&body, "session").contains(&format!("value=\"{SE1}\"")),
        "{body}"
    );

    let (status, _, body) =
        common::send(&router, get(&format!("/graph/network/session/{SE1}"))).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert!(
        body.trim_start().starts_with("<aside id=\"session-panel\""),
        "{body}"
    );
    assert!(
        body.contains("castlist に聞けません（つながりません）"),
        "{body}"
    );
    assert!(!body.contains(&down), "{body}");
}

#[tokio::test]
async fn パネルの断片の道はパネルだけを返し_中身は頁のパネルと同じ() {
    use common::castlist::{MISSING, SE1};
    let app = start_panel().await;
    let query = "label=tpm.key:AI-47&from=2026-11-22T09:00&to=2026-11-22T12:00";
    let (status, headers, fragment) = app
        .send(get(&format!("/graph/network/session/{SE1}?{query}")))
        .await;
    assert_eq!(status, StatusCode::OK, "{fragment}");
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "text/html; charset=utf-8"
    );
    assert!(headers.get(header::CONTENT_SECURITY_POLICY).is_some());
    assert!(
        fragment
            .trim_start()
            .starts_with("<aside id=\"session-panel\""),
        "{fragment}"
    );
    assert!(!fragment.contains("<html"), "{fragment}");
    common::check_i18n("network.rs:fragment", &fragment);
    // 頁の ?session= と同じパネル。
    let page = app
        .html(&format!("/graph/network?{query}&session={SE1}"))
        .await;
    assert_eq!(aside(&page), aside(&fragment));
    // ほかのセッションへの link は、今の絞りのまま相関図のパネルを指す（前のプロフィールの頁は指さない）。
    let link = "/graph/network?label=tpm.key:AI-47&#38;from=2026-11-22T09:00:00%2B09:00&#38;to=2026-11-22T12:00:00%2B09:00&#38;session=";
    assert!(fragment.contains(link), "{fragment}");
    assert!(!fragment.contains("/actors/"), "{fragment}");

    for (path, status, word) in [
        (
            format!("/graph/network/session/{MISSING}"),
            StatusCode::NOT_FOUND,
            "profile.notFound",
        ),
        (
            "/graph/network/session/nope".to_owned(),
            StatusCode::NOT_FOUND,
            "profile.notFound",
        ),
        (
            format!("/graph/network/session/{SE1}?nope=1"),
            StatusCode::BAD_REQUEST,
            "知らない引数: nope",
        ),
    ] {
        let (got, _, body) = app.send(get(&path)).await;
        assert_eq!(got, status, "{path}: {body}");
        assert!(
            body.trim_start().starts_with("<aside id=\"session-panel\""),
            "{body}"
        );
        assert!(body.contains(word), "{path}: {body}");
    }
}

// ---- 課題のパネル（t-fg7q）: 筋の名の札を押すと図の横に出す、課題の期間の中の動きとメッセージの数。 ----

/// 課題のパネルの試験の期間（日本時間の 2026-12-03 09:00〜21:00。UTC で 00:00〜12:00）。
const TASK_WINDOW: &str = "from=2026-12-03T09:00&to=2026-12-03T21:00";

/// 期間に稼働したセッション（ListSessions の行）。
fn task_row(id: &str, name: &str, labels: serde_json::Value, present: bool) -> serde_json::Value {
    serde_json::json!({
        "id": id, "name": name, "kind": "ai", "issuer": "tpm",
        "sentAt": "2026-12-03T00:00:00Z", "receivedAt": "2026-12-03T00:00:00Z", "clockSkew": false,
        "labels": labels,
        "firstEnteredAt": if id == "w1" { "2026-12-03T01:00:00Z" } else { "2026-12-03T03:00:00Z" },
        "lastExitedAt": if present { serde_json::Value::Null } else { serde_json::json!("2026-12-03T02:00:00Z") },
        "present": present, "inferred": false,
        "model": "claude-opus-5-5", "effort": "high",
        "url": format!("/graph/network?session={id}"),
    })
}

/// AI-47 の筋の 2 つ（SWE は名簿の Key だけ、Staff は課題の Key のラベルも持つ）と、軸の TPM。
fn task_sessions() -> Vec<serde_json::Value> {
    use serde_json::json;
    vec![
        task_row("t1", "ai-tpm.13", json!({"tpm.role": "tpm"}), true),
        task_row(
            "w1",
            "ai-47-swe.1",
            json!({"tpm.key": "AI-47", "tpm.role": "software-engineer"}),
            false,
        ),
        task_row(
            "s1",
            "ai-47-staff.1",
            json!({"tpm.subject": "AI-47", "tpm.key": "AI-47.staff", "tpm.role": "staff-engineer"}),
            true,
        ),
    ]
}

/// メッセージの記録 1 件（届いた物）。`at` は 2026-12-03 の UTC の時刻。
fn task_message(
    id: &str,
    key: &str,
    heading: &str,
    from: &str,
    to: &str,
    at: &str,
) -> serde_json::Value {
    serde_json::json!({
        "project": "p", "id": id, "key": key, "heading": heading, "from": from, "to": to,
        "text": format!("【{heading}】"), "sentAt": format!("2026-12-03T{at}Z"), "state": "delivered",
        "deliveredAt": format!("2026-12-03T{at}Z"),
        "createdAt": "2026-12-03T00:00:00Z", "updatedAt": "2026-12-03T00:00:00Z",
    })
}

/// AI-47 の記録: 依頼書 → 頼み（返事待ち）→ done（依頼書への返事）。
fn task_messages() -> Vec<serde_json::Value> {
    let mut done = task_message("d1", "AI-47", "done", "AI-47", "tpm", "05:00:00");
    done["replyTo"] = serde_json::json!("b1");
    vec![
        task_message("b1", "AI-47", "brief", "tpm", "AI-47", "01:00:00"),
        task_message(
            "r1",
            "AI-47",
            "ask-review",
            "AI-47",
            "AI-47.staff",
            "03:30:00",
        ),
        done,
    ]
}

async fn start_task(pagetray: axum::Router) -> App {
    App::start_with(
        common::castlist::with_sessions(common::castlist_routes(), task_sessions()),
        pagetray,
        callboard::Config::default(),
    )
    .await
}

#[tokio::test]
async fn 課題を名指すと_パネルに課題の期間_メッセージの数_この課題のセッションを出し_課題のやりとりの画面へ_link()
 {
    let app = start_task(common::pagetray_messages(task_messages(), &["AI-47"])).await;
    let body = app
        .html(&format!("/graph/network?{TASK_WINDOW}&task=AI-47"))
        .await;
    common::check_i18n("network.rs:task", &body);
    let panel = aside(&body);
    assert!(panel.contains("data-task=\"AI-47\""), "{panel}");
    assert!(
        panel.contains("data-i18n=\"network.panel.taskLabel\""),
        "{panel}"
    );
    assert!(
        panel.contains("<h2 id=\"session-panel-name\">AI-47</h2>"),
        "{panel}"
    );
    assert!(panel.contains("href=\"/messages/tasks/AI-47\""), "{panel}");
    // パネルの字は「筋」と言わない（t-hars）: link は「この課題のやりとりを見る」、見出しは「課題の期間」と「この課題のセッション」。
    for word in [
        ">この課題のやりとりを見る</a>",
        "<h2 data-i18n=\"network.task.lane.heading\">課題の期間</h2>",
        "<dt data-i18n=\"network.task.lane.start\">始め</dt>",
        "<dt data-i18n=\"network.task.lane.end\">終わり</dt>",
        "<h2 data-i18n=\"network.task.sessions\">この課題のセッション（登場の順）</h2>",
    ] {
        assert!(panel.contains(word), "{word}: {panel}");
    }
    assert!(!panel.contains("筋"), "{panel}");
    // 課題の期間: 最初の登場（w1 の 01:00Z）から。s1 が稼働中でも、過去の窓では「稼働中」にしない。
    let lane = &panel[panel.find("<section id=\"task-lane\">").unwrap()..];
    assert!(lane.contains(">2026-12-03 10:00:00</time>"), "{lane}");
    // 終わりは窓の終わり（s1 が稼働中）。
    assert!(lane.contains(">2026-12-03 21:00:00</time>"), "{lane}");
    assert!(!panel.contains("network.task.lane.live"), "{panel}");
    assert!(!panel.contains("network.task.lane.none"), "{panel}");
    // メッセージ: 3 通・往復 2（1 つは返事待ち）。
    let messages = &panel[panel.find("<section id=\"task-messages\">").unwrap()..];
    let dd: Vec<&str> = messages
        .match_indices("<dd>")
        .map(|(at, _)| &messages[at + 4..at + messages[at..].find("</dd>").unwrap()])
        .take(3)
        .collect();
    assert_eq!(dd, ["3", "2", "1"], "{messages}");
    // 最後のメッセージは d1（05:00Z）。
    assert!(
        messages.contains(">2026-12-03 14:00:00</time>"),
        "{messages}"
    );
    // この課題のセッション: 登場の順に、相関図のそのセッションのパネルへの link（今の絞りのまま）と役割。軸の TPM は入らない。
    let list = &panel[panel.find("<ol class=\"task-sessions\">").unwrap()..];
    let w1 = list.find(">ai-47-swe.1</a>").expect("w1");
    let s1 = list.find(">ai-47-staff.1</a>").expect("s1");
    assert!(w1 < s1, "{list}");
    assert!(!list.contains("ai-tpm.13"), "{list}");
    assert!(
        list.contains("href=\"/graph/network?from=2026-12-03T09:00:00%2B09:00&#38;to=2026-12-03T21:00:00%2B09:00&#38;session=w1\""),
        "{list}"
    );
    assert!(list.contains("data-i18n=\"network.roles.swe\""), "{list}");
    assert!(list.contains("data-i18n=\"network.roles.staff\""), "{list}");
    // 閉じる link は task を外した相関図。task は絞りの form が hidden で持ち回し、材料の道には付けない。
    assert!(
        panel.contains("href=\"/graph/network?from=2026-12-03T09:00:00%2B09:00&#38;to=2026-12-03T21:00:00%2B09:00\" data-close"),
        "{panel}"
    );
    assert!(
        input(&body, "task").contains("type=\"hidden\" name=\"task\" value=\"AI-47\""),
        "{body}"
    );
    assert!(!data_src(&body).contains("task"), "{body}");
    assert!(
        link_to(&body, "直近 24 時間").contains("task=AI-47"),
        "{body}"
    );

    // 断片の道も同じパネル。Key の大小は筋の字にそろえる（メッセージも筋の字で読む）。
    let (status, _, fragment) = app
        .send(get(&format!("/graph/network/task/ai-47?{TASK_WINDOW}")))
        .await;
    assert_eq!(status, StatusCode::OK, "{fragment}");
    assert!(
        fragment
            .trim_start()
            .starts_with("<aside id=\"session-panel\""),
        "{fragment}"
    );
    assert!(!fragment.contains("<html"), "{fragment}");
    common::check_i18n("network.rs:task-fragment", &fragment);
    assert!(
        fragment.contains("<h2 id=\"session-panel-name\">AI-47</h2>"),
        "{fragment}"
    );
    assert!(
        fragment.contains("href=\"/messages/tasks/AI-47\""),
        "{fragment}"
    );
    assert!(fragment.contains("<dd>3</dd>"), "{fragment}");
}

#[tokio::test]
async fn 期間に筋が無く記録も無い課題は_そう書き_課題のやりとりの画面への_link_を出さない() {
    let app = start_task(common::pagetray_messages(vec![], &[])).await;
    let body = app
        .html(&format!("/graph/network?{TASK_WINDOW}&task=T-x7k2"))
        .await;
    let panel = aside(&body);
    assert!(
        panel.contains("<h2 id=\"session-panel-name\">T-x7k2</h2>"),
        "{panel}"
    );
    assert!(
        panel.contains("data-i18n=\"network.task.lane.none\""),
        "{panel}"
    );
    assert!(
        panel.contains("data-i18n=\"network.task.messages.empty\""),
        "{panel}"
    );
    assert!(!panel.contains("/messages/tasks/"), "{panel}");
    assert!(!panel.contains("task-sessions"), "{panel}");
    // 在る課題（形の合う Key）なので持ち回す。
    assert!(input(&body, "task").contains("value=\"T-x7k2\""), "{body}");
}

#[tokio::test]
async fn pagetray_に聞けなければ_メッセージの欄に訳を書き_パネルは_200() {
    // pagetray が止まっている。
    let down = common::nowhere().await;
    let castlist = common::Fake::start(common::castlist::with_sessions(
        common::castlist_routes(),
        task_sessions(),
    ))
    .await;
    let router = callboard::app(&common::settings(&castlist.url(), &down));
    let (status, _, body) = common::send(
        &router,
        get(&format!("/graph/network/task/AI-47?{TASK_WINDOW}")),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body.contains("data-i18n=\"network.task.messages.unreadable\""),
        "{body}"
    );
    assert!(body.contains("メッセージの記録を読めません"), "{body}");
    assert!(!body.contains(&down), "{body}");
    // 筋は出す。記録を読めないので、課題のやりとりの画面への link は出さない。
    assert!(body.contains(">ai-47-swe.1</a>"), "{body}");
    assert!(!body.contains("/messages/tasks/"), "{body}");
}

#[tokio::test]
async fn castlist_に聞けなければ_課題のパネルに訳を書き_断片の道は_503_形の違う_key_は_404() {
    let down = common::nowhere().await;
    let pagetray = common::Fake::start(common::pagetray_routes()).await;
    let router = callboard::app(&common::settings(&down, &pagetray.url()));
    let (status, _, body) = common::send(&router, get("/graph/network?task=AI-47")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        aside(&body).contains("castlist に聞けません（つながりません）"),
        "{body}"
    );
    // 次に読めるかもしれないので持ち回す。
    assert!(input(&body, "task").contains("value=\"AI-47\""), "{body}");
    let (status, _, body) = common::send(&router, get("/graph/network/task/AI-47")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert!(body.contains("data-task=\"AI-47\""), "{body}");
    assert!(!body.contains(&down), "{body}");

    let app = start_task(common::pagetray_routes()).await;
    let bad = ["AI-47.staff", "AI-47%20x", "%E8%AA%B2%E9%A1%8C"];
    for key in bad {
        let (status, _, body) = app.send(get(&format!("/graph/network/task/{key}"))).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{key}: {body}");
        assert!(
            body.contains("data-i18n=\"network.panel.taskNotFound\""),
            "{body}"
        );
    }
    // 形の違う Key は castlist に聞かない。
    assert!(
        app.castlist
            .seen()
            .iter()
            .all(|s| !s.uri.starts_with("/api/sessions"))
    );
    for key in bad {
        // 頁ではパネルに訳を書き、Key は持ち回さない。
        let page = app.html(&format!("/graph/network?task={key}")).await;
        assert!(
            aside(&page).contains("network.panel.taskNotFound"),
            "{page}"
        );
        assert!(!page.contains("name=\"task\""), "{page}");
    }
    let (status, _, body) = app.send(get("/graph/network/task/AI-47?nope=1")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
}

#[tokio::test]
async fn session_と_task_の両方なら_セッションのパネルを出し_task_は持ち回さない() {
    use common::castlist::SE1;
    let app = start_panel().await;
    let body = app
        .html(&format!("/graph/network?session={SE1}&task=AI-47"))
        .await;
    let panel = aside(&body);
    assert!(
        panel.contains(&format!("data-session=\"{SE1}\"")),
        "{panel}"
    );
    assert!(!body.contains("name=\"task\""), "{body}");
    assert!(!body.contains("task=AI-47"), "{body}");
}

#[tokio::test]
async fn 期間なしの_task_は既定の_24_時間のままで_パネルのセッションの_link_は効いている期間を持つ()
{
    let app = start_task(common::pagetray_messages(task_messages(), &["AI-47"])).await;
    let body = app.html("/graph/network?task=AI-47").await;
    let panel = aside(&body);
    // 今の 24 時間の窓には、稼働中の s1 だけが入る。
    assert!(panel.contains(">ai-47-staff.1</a>"), "{panel}");
    // 図は課題から期間を決めない（材料の道に期間を付けない = 既定の直近 24 時間）。
    assert!(!data_src(&body).contains("from="), "{body}");
    // script の無い時も、押した先の図が同じ窓になるように、パネルのセッションの link は効いている期間を明示して持つ。
    let list = &panel[panel.find("<ol class=\"task-sessions\">").unwrap()..];
    let at = list.find("session=s1\"").expect("s1 の link");
    let link = &list[list[..at].rfind("href=\"").unwrap()..at];
    assert!(link.starts_with("href=\"/graph/network?from="), "{link}");
    assert!(link.contains("&#38;to="), "{link}");
}

#[tokio::test]
async fn 期間のセッションを読み切れない時と_メッセージを読み切れていない時は_パネルにそう書く() {
    // 候補が 100 を越える（pagetray が名指した Key を後ろに足した 101 個）。
    let mut keys: Vec<String> = (0..100).map(|i| format!("AI-47.m{i}")).collect();
    keys.push("AI-47".to_owned());
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let app = App::start_with(
        common::castlist::with_sessions_more(common::castlist_routes(), task_sessions()),
        common::pagetray_messages(task_messages(), &keys),
        callboard::Config::default(),
    )
    .await;
    let body = app
        .html(&format!("/graph/network?{TASK_WINDOW}&task=AI-47"))
        .await;
    let panel = aside(&body);
    assert!(
        panel.contains("data-i18n=\"network.task.truncated\""),
        "{panel}"
    );
    assert!(panel.contains("data-i18n=\"thread.partial\""), "{panel}");
    // 読めた分は出す。
    assert!(panel.contains(">ai-47-swe.1</a>"), "{panel}");
    assert!(panel.contains("<dd>3</dd>"), "{panel}");
}

#[tokio::test]
async fn いくつもの_project_の記録が当たる課題は_みなを合わせて数え_link_に_project_を付けない() {
    let mut records = task_messages();
    let mut other = task_message("b1", "AI-47", "brief", "tpm", "AI-47", "06:00:00");
    other["project"] = serde_json::json!("q");
    records.push(other);
    let app = start_task(common::pagetray_messages(records, &["AI-47"])).await;
    let body = app
        .html(&format!("/graph/network?{TASK_WINDOW}&task=AI-47"))
        .await;
    let panel = aside(&body);
    // p の 3 通と q の 1 通（id が同じでも project が違えば別の記録）。
    assert!(panel.contains("<dd>4</dd>"), "{panel}");
    assert!(panel.contains("href=\"/messages/tasks/AI-47\""), "{panel}");
    assert!(!panel.contains("project="), "{panel}");
    // pagetray には project を付けずに聞く。
    assert!(
        app.pagetray
            .seen()
            .iter()
            .filter(|s| s.uri.starts_with("/api/messages?"))
            .all(|s| !s.uri.contains("project=")),
        "{:?}",
        app.pagetray.seen()
    );
}

#[tokio::test]
async fn 名の決まりだけの筋は小文字の_key_で見出し_記録はその字で聞くので無いと書く() {
    use serde_json::json;
    // ラベルの無い前の版のセッション（Key は名の決まりから取った小文字）。記録は大文字の Key で在る。
    let sessions = vec![task_row("w1", "ai-48-swe.1", json!({}), false)];
    let records = vec![task_message(
        "b1", "AI-48", "brief", "tpm", "AI-48", "01:00:00",
    )];
    let app = App::start_with(
        common::castlist::with_sessions(common::castlist_routes(), sessions),
        common::pagetray_messages(records, &["AI-48"]),
        callboard::Config::default(),
    )
    .await;
    let body = app
        .html(&format!("/graph/network?{TASK_WINDOW}&task=AI-48"))
        .await;
    let panel = aside(&body);
    // 大小をそろえて筋を探し、見出しは筋の字。
    assert!(
        panel.contains("<h2 id=\"session-panel-name\">ai-48</h2>"),
        "{panel}"
    );
    assert!(panel.contains(">ai-48-swe.1</a>"), "{panel}");
    // 記録の Key は字のまま比べるので、筋の字（小文字）では記録が無い。課題のやりとりの画面への link も出さない。
    assert!(
        panel.contains("data-i18n=\"network.task.messages.empty\""),
        "{panel}"
    );
    assert!(!panel.contains("/messages/tasks/"), "{panel}");
    assert!(
        app.pagetray
            .seen()
            .iter()
            .any(|s| s.uri.starts_with("/api/messages?") && s.uri.contains("key=ai-48")),
        "{:?}",
        app.pagetray.seen()
    );
}

/// 課題のパネルの頁を開き、頁が REQUEST_TIMEOUT の内に 200 で出たのを見て、パネルを返す。
async fn task_page_in_time(app: &App) -> String {
    let started = std::time::Instant::now();
    let (status, _, body) = app
        .send(get(&format!("/graph/network?{TASK_WINDOW}&task=AI-47")))
        .await;
    assert!(
        started.elapsed() < callboard::REQUEST_TIMEOUT,
        "{:?}",
        started.elapsed()
    );
    assert_eq!(status, StatusCode::OK, "{body}");
    aside(&body).to_owned()
}

#[tokio::test]
async fn pagetray_が答えなくても_頁は待たずに出し_パネルのメッセージの節に訳を書く() {
    let app = start_task(common::pagetray_messages_slow(
        task_messages(),
        &["AI-47"],
        std::time::Duration::from_secs(30),
    ))
    .await;
    let panel = task_page_in_time(&app).await;
    // パネルの上限と上流の口の待ちは同じ長さ（upstream::TIMEOUT）なので、先に切れた方の訳になる: パネルごとの「時間内に終わらない」か、
    // メッセージの節だけの「時間内に答えがありません」（筋は出す）。どちらでも、頁は出ている。
    assert!(
        panel.contains("data-i18n=\"network.task.slow\"")
            || (panel.contains("upstream.slow") && panel.contains(">ai-47-swe.1</a>")),
        "{panel}"
    );
}

#[tokio::test]
async fn 期間のセッションの頁が続いて課題のパネルが読み終わらなくても_頁は出し_パネルに訳を書く() {
    // 1 頁は 1 秒で返るが、次の頁の印がいつも付くので、パネルは 10 頁を順に読み、上流の待ちの上限を越える。
    let app = App::start_with(
        common::castlist::with_sessions_more_slow(
            common::castlist_routes(),
            task_sessions(),
            std::time::Duration::from_millis(1000),
        ),
        common::pagetray_messages(task_messages(), &["AI-47"]),
        callboard::Config::default(),
    )
    .await;
    let panel = task_page_in_time(&app).await;
    assert!(panel.contains("data-task=\"AI-47\""), "{panel}");
    assert!(panel.contains("data-i18n=\"network.task.slow\""), "{panel}");
    assert!(
        panel.contains("課題のパネルの読みが時間内に終わりませんでした。"),
        "{panel}"
    );
}
