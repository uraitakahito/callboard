//! 相関図のパネルの中身（断片の道 `GET /graph/network/session/{id}` と、相関図の頁の `?session=<id>`）。前のプロフィール（`GET /actors/{id}`。
//! 5.0.0 で消し、相関図へ 308 で送る）の試験を、同じ中身を出すパネルに移した物。castlist の画面の試験（castlist の tests/ui.rs の
//! 「プロフィール」）を、castlist の API の答え（偽の castlist）から組む形に移したのが元。
mod common;

use axum::Router;
use axum::http::{Request, StatusCode, header};
use axum::routing::get as route_get;
use common::castlist::{MISSING, PM, SE1, SE2, SUB, TPM, se1_lineage, se1_session};
use common::{App, get};
use serde_json::json;

/// 偽の castlist（se.1 の答え）で起こす。
async fn start() -> App {
    start_with(se1_session(), se1_lineage()).await
}

async fn start_with(session: serde_json::Value, lineage: serde_json::Value) -> App {
    App::start_with(
        common::castlist::routes(session, lineage),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await
}

/// `id` のパネルの断片の道（今の絞りの無い物）。
fn fragment(id: &str) -> String {
    format!("/graph/network/session/{id}")
}

/// `id` の `<section>` の中身。
fn section<'a>(body: &'a str, id: &str) -> &'a str {
    let open = format!("<section id=\"{id}\">");
    let start = body
        .find(&open)
        .unwrap_or_else(|| panic!("{id} の節が無い: {body}"));
    let rest = &body[start..];
    &rest[..rest.find("</section>").expect("節の終わり")]
}

/// 時刻の字（`<time>`。ISO の字を datetime と title に、日本の時刻を中に）。
fn time(iso: &str, local: &str) -> String {
    format!("<time datetime=\"{iso}\" title=\"{iso}\">{local}</time>")
}

#[tokio::test]
async fn パネルは_名_id_issuer_ラベル_今の状態を出す() {
    let app = start().await;
    let body = app.html(&fragment(SE1)).await;
    common::check_i18n("panel.rs:44", &body);
    // パネルの見出しは名（AI には種類の印を付けない）。
    assert!(
        body.contains("<h2 id=\"session-panel-name\">se.1</h2>"),
        "{body}"
    );
    assert!(body.contains(&format!("<dt>id</dt><dd><code>{SE1}</code></dd>")));
    assert!(body.contains(
        "<dt data-i18n=\"profile.issuer\">発行元（issuer）</dt><dd><code>tpm</code></dd>"
    ));
    // 時刻は castlist が受けた時刻を、日本の時刻で（ISO の字は UTC のミリ秒まで）。
    assert!(body.contains(&format!(
        "<dt data-i18n=\"profile.registered\">登録した時刻</dt><dd>{}</dd>",
        time("2026-11-22T01:00:00.500Z", "2026-11-22 10:00:00")
    )));

    let state = section(&body, "state");
    assert!(
        state.contains("<span class=\"state off\" data-i18n=\"common.state.stopped\">停止</span>"),
        "{state}"
    );
    assert!(!state.contains("推し"), "{state}");
    // 稼働を替えた最新の出来事（日本語の名。id は title に）。
    assert!(
        state.contains(
            "<span class=\"event\" title=\"cleared\" data-i18n=\"events.cleared\">交代</span>"
        ),
        "{state}"
    );
    assert!(
        state.contains("<code>claude-sonnet-5</code> · <code>high</code>"),
        "{state}"
    );
    // セッションを動かす CLI（castlist 6.1.0 の GetSession の cli。AI-82）。
    assert!(
        state.contains("<dt>CLI</dt><dd><code>claude</code></dd>"),
        "{state}"
    );
    assert!(state.contains(&format!(
        "（<span data-i18n=\"profile.source.observed\">実際</span>・{}）",
        time("2026-11-22T02:30:00.000Z", "2026-11-22 11:30:00")
    )));
    assert!(state.contains(&format!(
        "<dt data-i18n=\"list.col.firstEntered\">最初の登場</dt><dd>{}</dd>",
        time("2026-11-22T01:00:01.000Z", "2026-11-22 10:00:01")
    )));
    assert!(state.contains(&format!(
        "<dt data-i18n=\"list.col.lastExited\">最後の退場</dt><dd>{}</dd>",
        time("2026-11-22T04:00:00.000Z", "2026-11-22 13:00:00")
    )));
    // 出来事に時刻ずれの行があるので、状態に印が付く。
    assert!(state.contains("class=\"skew\""), "{state}");

    // ラベルは鍵の順。
    let labels = section(&body, "labels");
    let at = |key: &str| {
        labels
            .find(&format!("<span class=\"muted\">{key}</span>"))
            .unwrap()
    };
    assert!(
        at("note") < at("tpm.key") && at("tpm.key") < at("tpm.role"),
        "{labels}"
    );
    assert!(
        labels.contains("<span class=\"muted\">tpm.key</span> t-23zs"),
        "{labels}"
    );

    // 表示した時刻は、castlist の答えの時刻。
    assert!(body.contains(&format!(
        "<span data-i18n=\"common.asOf\">表示した時刻:</span> {}",
        time("2026-11-22T06:00:00.000Z", "2026-11-22 15:00:00")
    )));
}

#[tokio::test]
async fn パネルの外部の_id_は_受けた順に出し_鍵と今の物に印を付ける() {
    let app = start().await;
    let body = app.html(&fragment(SE1)).await;
    let bindings = section(&body, "bindings");
    let rows: Vec<&str> = bindings.split("<tr").skip(2).collect();
    assert_eq!(rows.len(), 3, "{bindings}");
    assert!(
        rows[0].contains("<code>s-se1</code>")
            && rows[0].contains("キー")
            && rows[0].contains(">今<")
    );
    // 替わる前の値は、過ぎた行。
    assert!(rows[1].starts_with(" class=\"past\"") && rows[1].contains("<code>workspace:1</code>"));
    assert!(!rows[1].contains(">今<") && !rows[1].contains("キー"));
    assert!(rows[2].contains("<code>workspace:2</code>") && rows[2].contains(">今<"));
}

#[tokio::test]
async fn パネルは_起動した人を人の起点まで_起動したセッション_引き継ぎを出し_ほかのセッションへは今の絞りの相関図のパネルで行く()
 {
    let app = start().await;
    let body = app
        .html(&format!("{}?label=tpm.key:AI-47", fragment(SE1)))
        .await;
    // ほかのセッションへの link は、今の絞りのままの相関図のパネル（HTML の属性の `&` は `&#38;`）。
    let to = |id: &str| format!("/graph/network?label=tpm.key:AI-47&#38;session={id}");
    assert!(!body.contains("href=\"/actors/"), "{body}");
    let chain = section(&body, "launched-by");
    let pm = format!(
        "<a href=\"{}\">pm.1</a> <span class=\"muted\"><span data-i18n=\"common.kind.human\">人</span>・<span data-i18n=\"profile.chain.launched\">起動した</span></span>",
        to(PM)
    );
    let tpm = format!(
        "<a href=\"{}\">tpm.1</a> <span class=\"muted\"><span data-i18n=\"profile.chain.launched\">起動した</span></span>",
        to(TPM)
    );
    assert!(chain.contains(&pm), "{chain}");
    assert!(chain.contains(&tpm), "{chain}");
    assert!(
        chain.find(&pm).unwrap() < chain.find(&tpm).unwrap(),
        "{chain}"
    );
    assert!(chain.contains("<li><strong>se.1</strong></li>"), "{chain}");

    let children = section(&body, "children");
    assert!(
        children.contains(&format!("<a href=\"{}\">sub.1</a>", to(SUB))),
        "{children}"
    );
    assert!(!children.contains("se.2"), "{children}");

    let continued = section(&body, "continued");
    assert!(
        continued.contains("<dt data-i18n=\"profile.continued.before\">引き継ぎ元</dt><dd><span class=\"none\">—</span></dd>"),
        "{continued}"
    );
    assert!(
        continued.contains(&format!("<a href=\"{}\">se.2</a>", to(SE2))),
        "{continued}"
    );
}

#[tokio::test]
async fn 起点のセッションは_起動した人が無いと書き_人には種類の印を付ける() {
    // pm.1（人。起点）。辿った先は自分だけ。
    let mut session = se1_session();
    session["id"] = json!(SE1);
    session["name"] = json!("pm.1");
    session["kind"] = json!("human");
    session["linksIn"] = json!([]);
    session["linksOut"] = json!([]);
    session["settings"] = json!([]);
    session.as_object_mut().unwrap().remove("currentSettings");
    session.as_object_mut().unwrap().remove("cli");
    session["events"] = json!([]);
    session["state"] = json!({"present": false, "inferred": false});
    let mut me = common::castlist::row(SE1, "pm.1", "human");
    me["present"] = json!(false);
    me.as_object_mut().unwrap().remove("presence");
    let lineage = json!({
        "asOf": "2026-11-22T06:00:00Z", "sessionId": SE1, "nodes": [me], "edges": [],
    });
    let app = start_with(session, lineage).await;
    let body = app.html(&fragment(SE1)).await;
    assert!(
        body.contains(
            "<h2 id=\"session-panel-name\">pm.1 <span class=\"kind\" data-i18n=\"common.kind.human\">人</span></h2>"
        ),
        "{body}"
    );
    assert!(section(&body, "launched-by").contains("ありません（起点）。"));
    assert!(section(&body, "children").contains("ありません。"));
    assert!(section(&body, "settings").contains("ありません。"));
    assert!(section(&body, "events").contains("ありません。"));
    let state = section(&body, "state");
    // 稼働を替える出来事も、model と effort も、登場も無い。
    assert!(!state.contains("class=\"event\""), "{state}");
    assert!(
        state.contains("<dt>model · effort</dt><dd><span class=\"none\">—</span></dd>"),
        "{state}"
    );
    // cli の無い答え（前の castlist）では、CLI は — にする。
    assert!(
        state.contains("<dt>CLI</dt><dd><span class=\"none\">—</span></dd>"),
        "{state}"
    );
    assert!(
        state.contains("<dt data-i18n=\"list.col.firstEntered\">最初の登場</dt><dd><span class=\"none\">—</span></dd>"),
        "{state}"
    );
    assert!(!state.contains("class=\"skew\""), "{state}");
}

#[tokio::test]
async fn パネルの_model_と_effort_の履歴は_指定と違う実際の行に食い違いの印を付ける() {
    let app = start().await;
    let body = app.html(&fragment(SE1)).await;
    let settings = section(&body, "settings");
    let rows: Vec<&str> = settings.split("<tr>").skip(2).collect();
    assert_eq!(rows.len(), 4, "{settings}");
    assert!(
        rows[0].contains("<td data-i18n=\"profile.source.requested\">指定</td>")
            && !rows[0].contains("class=\"mismatch\"")
    );
    // 指定は opus、実際は sonnet。
    assert!(
        rows[1].contains("<td data-i18n=\"profile.source.observed\">実際</td>")
            && rows[1].contains("class=\"mismatch\""),
        "{}",
        rows[1]
    );
    // 指定し直した後の実際は、合っている。
    assert!(rows[2].contains("<td data-i18n=\"profile.source.requested\">指定</td>"));
    assert!(
        rows[3].contains("<td data-i18n=\"profile.source.observed\">実際</td>")
            && !rows[3].contains("class=\"mismatch\""),
        "{}",
        rows[3]
    );
}

#[tokio::test]
async fn パネルの出来事は_日本語の名と理由ときっかけと送り手の時刻と_時刻ずれの印を出す() {
    let app = start().await;
    let body = app.html(&fragment(SE1)).await;
    let events = section(&body, "events");
    let rows: Vec<&str> = events.split("<tr>").skip(2).collect();
    assert_eq!(rows.len(), 3, "{events}");
    assert!(rows[0].contains(
        "<span class=\"event\" title=\"entered\" data-i18n=\"events.entered\">登場</span>"
    ));
    assert!(!rows[0].contains("<code"), "{}", rows[0]);
    // reason と source は欄に分け、残りの detail は鍵の順の JSON の字。
    assert!(rows[1].contains(
        "<span class=\"event\" title=\"compacted\" data-i18n=\"events.compacted\">要約</span>"
    ));
    assert!(rows[1].contains("<code>context_full</code>"), "{}", rows[1]);
    assert!(rows[1].contains("<code>auto</code>"), "{}", rows[1]);
    assert!(
        rows[1].contains("<code class=\"muted\">{&#34;ok&#34;:true,&#34;tokens&#34;:1200}</code>"),
        "{}",
        rows[1]
    );
    // 送り手の時刻は別の欄。ずれた行に印。
    assert!(rows[2].contains(
        "<span class=\"event\" title=\"cleared\" data-i18n=\"events.cleared\">交代</span>"
    ));
    assert!(rows[2].contains(&time("2026-11-22T04:00:00.000Z", "2026-11-22 13:00:00")));
    assert!(rows[2].contains(&time("2026-11-22T05:00:00.000Z", "2026-11-22 14:00:00")));
    assert!(rows[2].contains("class=\"skew\"") && rows[2].contains("時刻ずれ"));
    assert!(!rows[1].contains("class=\"skew\""));
}

#[tokio::test]
async fn 時刻ずれの印と_稼働を替えた出来事は_辿った先の自分の行から読む() {
    // castlist 1.1.0 から、辿った先の行（SessionRow）に skewed と presence がある（一覧の行と同じ値）。
    let state = |lineage: serde_json::Value| async move {
        let app = start_with(se1_session(), lineage).await;
        let body = app.html(&fragment(SE1)).await;
        section(&body, "state").to_owned()
    };
    let with = |skewed: Option<bool>, presence: Option<&str>| {
        let mut lineage = se1_lineage();
        let me = lineage["nodes"][2].as_object_mut().unwrap();
        match skewed {
            Some(v) => me.insert("skewed".to_owned(), json!(v)),
            None => me.remove("skewed"),
        };
        match presence {
            Some(v) => me.insert("presence".to_owned(), json!(v)),
            None => me.remove("presence"),
        };
        lineage
    };
    let on = state(with(Some(true), Some("exited"))).await;
    assert!(on.contains("class=\"skew\""), "{on}");
    assert!(
        on.contains(
            "<span class=\"event\" title=\"exited\" data-i18n=\"events.exited\">退場</span>"
        ),
        "{on}"
    );
    let off = state(with(Some(false), Some("cleared"))).await;
    assert!(!off.contains("class=\"skew\""), "{off}");
    // 欄が無い答え（castlist が 1.1.0 より古い）では、印も出来事も出さない（出来事の行にずれがあっても）。
    let old = state(with(None, None)).await;
    assert!(
        !old.contains("class=\"skew\"") && !old.contains("class=\"event\""),
        "{old}"
    );
}

#[tokio::test]
async fn 推しの幕引きで終わった者は_停止_推しと書く() {
    let mut session = se1_session();
    session["state"] = json!({"presence": "closed", "present": false, "inferred": true});
    let mut lineage = se1_lineage();
    lineage["nodes"][2]["inferred"] = json!(true);
    lineage["nodes"][2]["presence"] = json!("closed");
    let app = start_with(session, lineage).await;
    let body = app.html(&fragment(SE1)).await;
    let state = section(&body, "state");
    assert!(
        state.contains("<span class=\"state off\" data-i18n=\"common.state.stoppedInferred\">停止（推し）</span>"),
        "{state}"
    );
    assert!(
        state.contains(
            "<span class=\"event\" title=\"closed\" data-i18n=\"events.closed\">幕引き</span>"
        ),
        "{state}"
    );
}

#[tokio::test]
async fn 稼働中の者は_稼働中と書く() {
    let mut session = se1_session();
    session["state"] = json!({"presence": "entered", "present": true, "inferred": false});
    let mut lineage = se1_lineage();
    lineage["nodes"][2]["present"] = json!(true);
    let app = start_with(session, lineage).await;
    let body = app.html(&fragment(SE1)).await;
    assert!(
        section(&body, "state")
            .contains("<span class=\"state on\" data-i18n=\"common.state.running\">稼働中</span>")
    );
}

#[tokio::test]
async fn 名を引けないセッションは_id_のまま出す() {
    // 辿った先に、線の向こうの端がいない（2 つの読みの間に足された線）。
    let mut lineage = se1_lineage();
    lineage["nodes"]
        .as_array_mut()
        .unwrap()
        .retain(|n| n["id"] != SUB);
    let app = start_with(se1_session(), lineage).await;
    let body = app.html(&fragment(SE1)).await;
    let children = section(&body, "children");
    assert!(
        children.contains(&format!(
            "<a href=\"/graph/network?session={SUB}\">{SUB}</a>"
        )),
        "{children}"
    );
}

#[tokio::test]
async fn 利用者の字は_html_で逃がす() {
    let mut session = se1_session();
    session["issuer"] = json!("<i>x</i>");
    session["events"][1]["detail"] = json!({"reason": "<script>alert(1)</script>", "x": "<b>"});
    session["bindings"][0]["value"] = json!("<img src=x>");
    let mut lineage = se1_lineage();
    lineage["nodes"][2]["name"] = json!("<u>se</u>.1");
    lineage["nodes"][1]["name"] = json!("<u>tpm</u>.1");
    let app = start_with(session, lineage).await;
    // 断片の道はパネルだけ（頁の頭の script も無い）。
    let body = app.html(&fragment(SE1)).await;
    for raw in ["<script", "<b>", "<i>", "<u>", "<img"] {
        assert!(!body.contains(raw), "{raw}: {body}");
    }
    assert!(body.contains("&#60;u&#62;se&#60;/u&#62;.1"), "{body}");
    assert!(
        body.contains("&#60;b&#62;太字&#60;/b&#62; &#38; &#34;引用&#34;"),
        "{body}"
    );
}

#[tokio::test]
async fn パネルは_inline_の_script_と_style_が無く_断片は頁の枠を持たず_頁のパネルは頭の_link_の下に出す()
 {
    let app = start().await;
    // 断片の道は、パネルだけ（頭の link も nav も無い）。
    let (status, headers, body) = app.send(get(&fragment(SE1))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    for inline in ["<script", "<style", "style="] {
        assert!(!body.contains(inline), "{inline}: {body}");
    }
    assert!(headers.get(header::CONTENT_SECURITY_POLICY).is_some());
    assert!(
        body.trim_start().starts_with("<aside id=\"session-panel\""),
        "{body}"
    );
    assert!(!body.contains("<html") && !body.contains("<nav"), "{body}");

    // 相関図の頁の ?session= は、頭の link と nav のある頁にパネルを出す。
    let (status, headers, body) = app
        .send(get(&format!("/graph/network?session={SE1}")))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // script は src で読む物だけ（数と行き先は network.rs の試験が見る）。
    let page = common::without_i18n_scripts(&body);
    assert_eq!(
        page.matches("<script").count(),
        page.matches("<script src=\"/static/").count(),
        "{page}"
    );
    for inline in ["<style", "style="] {
        assert!(!page.contains(inline), "{inline}");
    }
    assert!(headers.get(header::CONTENT_SECURITY_POLICY).is_some());
    assert!(body.contains("<a class=\"home\" href=\"/\">callboard</a>"));
    assert!(body.contains("<nav"), "{body}");
    assert!(
        body.contains("<h2 id=\"session-panel-name\">se.1</h2>"),
        "{body}"
    );
}

#[tokio::test]
async fn castlist_には_host_127_0_0_1_で_3_つを聞き_browser_の_header_を渡さない() {
    let app = start().await;
    // パネルだけを引く断片の道で数える。
    let request = Request::get(fragment(SE1))
        .header(header::HOST, "localhost:8803")
        .header(header::COOKIE, "a=b")
        .header(header::REFERER, "http://localhost:8803/graph/network")
        .body(axum::body::Body::empty())
        .unwrap();
    assert_eq!(app.send(request).await.0, StatusCode::OK);
    let seen = app.castlist.seen();
    let mut uris: Vec<&str> = seen.iter().map(|s| s.uri.as_str()).collect();
    uris.sort_unstable();
    // 3 つ目は、使用量の節の数（ListUsage）。
    let uris: Vec<&str> = uris.iter().map(|u| u.split('?').next().unwrap()).collect();
    assert_eq!(
        uris,
        [
            format!("/api/sessions/{SE1}"),
            format!("/api/sessions/{SE1}/lineage"),
            "/api/usage".to_owned(),
        ]
    );
    for s in &seen {
        assert_eq!(s.method, "GET");
        assert_eq!(s.header("host"), Some("127.0.0.1"));
        for name in ["origin", "cookie", "referer"] {
            assert_eq!(s.header(name), None, "{name}");
        }
    }
    assert!(app.pagetray.seen().is_empty());
}

#[tokio::test]
async fn 知らない_id_のパネルは_断片の道は_404_で訳を書き_頁は_200_でパネルに訳を書く() {
    let not_found = "<p class=\"error\" data-i18n=\"profile.notFound\">そのセッションは無い</p>";
    let app = start().await;
    let (status, _, body) = app.send(get(&fragment(MISSING))).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(
        body.trim_start().starts_with("<aside id=\"session-panel\""),
        "{body}"
    );
    assert!(body.contains(not_found), "{body}");
    // セッション 1 つ・辿った先・数の 3 つを、一緒に聞く。
    assert_eq!(app.castlist.seen().len(), 3);

    // 相関図の頁は 200 で、パネルに訳を書く。
    let body = app.html(&format!("/graph/network?session={MISSING}")).await;
    assert!(body.contains(not_found), "{body}");

    // id の形でない物は、castlist に聞かずに 404。
    let app = start().await;
    for id in ["no-such", "019A0000-0000-7000-8000-000000000003", "..%2Fx"] {
        let (status, _, body) = app.send(get(&fragment(id))).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{id}: {body}");
        assert!(body.contains(not_found), "{body}");
    }
    assert!(app.castlist.seen().is_empty());
}

#[tokio::test]
async fn 辿った先に自分がいなければ_断片の道は_404() {
    let mut lineage = se1_lineage();
    lineage["nodes"]
        .as_array_mut()
        .unwrap()
        .retain(|n| n["id"] != SE1);
    let app = start_with(se1_session(), lineage).await;
    let (status, _, body) = app.send(get(&fragment(SE1))).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(body.contains("そのセッションは無い"), "{body}");
}

#[tokio::test]
async fn castlist_に聞けなければ_断片の道は_503_でパネルに訳を書き_聞く先を出さない() {
    // 止まっている。
    let down = common::nowhere().await;
    let pagetray = common::Fake::start(common::pagetray_routes()).await;
    let router = callboard::app(&common::settings(&down, &pagetray.url()));
    let (status, headers, body) = common::send(&router, get(&fragment(SE1))).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "text/html; charset=utf-8"
    );
    assert!(
        body.trim_start().starts_with("<aside id=\"session-panel\""),
        "{body}"
    );
    assert!(
        body.contains("castlist に聞けません（つながりません）"),
        "{body}"
    );
    assert!(!body.contains(&down), "{body}");

    // 中で失敗した（500）。castlist の誤りの字は出さない。
    let failing = || async {
        common::castlist::error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "InternalError",
            "秘密の訳",
        )
    };
    let app = App::start_with(
        Router::new()
            .route("/api/sessions/{id}", route_get(failing))
            .route("/api/sessions/{id}/lineage", route_get(failing)),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let (status, _, body) = app.send(get(&fragment(SE1))).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert!(
        body.contains("castlist に聞けません（500 が返りました）"),
        "{body}"
    );
    assert!(!body.contains("秘密の訳"), "{body}");
    // 相関図の頁は 200 で、パネルに同じ訳を書く。
    let body = app.html(&format!("/graph/network?session={SE1}")).await;
    assert!(
        body.contains("castlist に聞けません（500 が返りました）"),
        "{body}"
    );
    assert!(!body.contains("秘密の訳"), "{body}");
}

// --- 節「使用量」（castlist の ListUsage。直近 31 日の、そのセッションの行） ---

use common::castlist::{usage_buckets, usage_page, usage_row, usage_session, with_usage};

/// se.1 の数の行: 01 時（UTC）に main が 2 行（$1.50 と $0.50。total input tokens は 61k と 230k）と subagent（$0.25。total input tokens 900k は数えない）、
/// 02 時は無し、03 時に main（$1.00。total input tokens 120k）。
fn usage() -> serde_json::Value {
    let counts = |turns: i64, cost: i64, max_context: i64| json!({"apiRequestCount": turns, "costMicroUsd": cost, "peakTotalInputTokens": max_context, "buckets": usage_buckets(&[(0, turns, cost)])});
    usage_page(
        vec![
            usage_row(
                "u-1",
                SE1,
                None,
                "2026-11-22T01:40:00Z",
                counts(3, 1_500_000, 61_000),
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
                SE1,
                None,
                "2026-11-22T03:20:00Z",
                counts(1, 1_000_000, 120_000),
            ),
        ],
        vec![usage_session(SE1, "se.1", json!({}))],
        None,
    )
}

/// 要約の出来事（03:00）の detail に、要約の前と後のトークンを足した se.1。
fn compacted_session() -> serde_json::Value {
    let mut session = se1_session();
    session["events"][1]["detail"]["preTokens"] = json!(180_000);
    session["events"][1]["detail"]["postTokens"] = json!(30_000);
    session
}

/// 節「使用量」の試験が固める「今」。直近 31 日の窓は時の境に切り上げるので、終わりは 07:00。固めないと、見本の出来事
/// （2026-11-22）が 31 日を過ぎた日から窓の外に出て、圧縮の印が消える。
const NOW: &str = "2026-11-22T06:20:00Z";

async fn start_with_usage(session: serde_json::Value, usage: serde_json::Value) -> App {
    App::start_with(
        with_usage(
            common::castlist::routes(session, se1_lineage()),
            vec![usage],
        ),
        common::pagetray_routes(),
        callboard::Config {
            now: Some(
                time::OffsetDateTime::parse(NOW, &time::format_description::well_known::Rfc3339)
                    .unwrap(),
            ),
            ..callboard::Config::default()
        },
    )
    .await
}

/// `<dt>名</dt><dd>値</dd>` の値（`<dt>` には字の鍵の属性が付く）。
fn fact<'a>(section: &'a str, name: &str) -> &'a str {
    let open = format!("\">{name}</dt><dd>");
    let start = section
        .find(&open)
        .unwrap_or_else(|| panic!("{name} が無い: {section}"))
        + open.len();
    &section[start..start + section[start..].find("</dd>").unwrap()]
}

#[tokio::test]
async fn 使用量の節は_直近_31_日の_そのセッションの額とリクエストと_最大を出す() {
    let app = start_with_usage(compacted_session(), usage()).await;
    let body = app.html(&fragment(SE1)).await;
    common::check_i18n("panel.rs:580", &body);
    let usage = section(&body, "usage");
    assert!(
        usage.contains("<h2 data-i18n=\"profile.usage.heading\">使用量（直近 31 日）</h2>"),
        "{usage}"
    );
    assert_eq!(
        fact(usage, "額"),
        r#"$3.25<span data-i18n="profile.usage.costSplit" data-i18n-options="{&#34;helper&#34;:&#34;$0.25&#34;,&#34;main&#34;:&#34;$3.00&#34;}">（main $3.00・subagent $0.25）</span>"#
    );
    assert_eq!(
        fact(usage, "API リクエスト"),
        r#"10<span data-i18n="profile.usage.helperRequests" data-i18n-options="{&#34;n&#34;:&#34;4&#34;}">（subagent 4）</span>"#
    );
    assert_eq!(
        fact(usage, "最大の total input tokens"),
        common::tokens("230")
    );
    // castlist には、そのセッションの行を、今を時の境に切り上げた時刻までの 31 日で聞く。
    let seen = app.castlist.seen();
    let usage_uri = seen
        .iter()
        .find(|s| s.uri.starts_with("/api/usage?"))
        .map(|s| s.uri.clone())
        .expect("数を聞いていない");
    let query: Vec<(String, String)> = usage_uri
        .split_once('?')
        .unwrap()
        .1
        .split('&')
        .map(|p| {
            let (n, v) = p.split_once('=').unwrap();
            (n.to_owned(), v.replace("%3A", ":"))
        })
        .collect();
    let one = |name: &str| {
        query
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(one("sessionId"), Some(SE1));
    assert_eq!(one("label"), None);
    assert_eq!(one("to"), Some("2026-11-22T07:00:00Z"));
    assert_eq!(one("from"), Some("2026-10-22T07:00:00Z"));
}

#[tokio::test]
async fn 使用量の節の線は_時ごとの_main_の最大の_total_input_tokens_の段々で_圧縮の印を立てる() {
    let app = start_with_usage(compacted_session(), usage()).await;
    let body = app.html(&fragment(SE1)).await;
    common::check_i18n("panel.rs:640", &body);
    let usage = section(&body, "usage");
    let start = usage.find("<svg class=\"chart\"").expect("図が無い");
    let svg = &usage[start..start + usage[start..].find("</svg>").unwrap()];
    assert!(svg.contains("role=\"img\""), "{svg}");
    // 使用量の画面の額の棒と同じ macro で描くが、押す link（区切りに絞る）は、パネルの図には無い。
    assert!(!svg.contains("<a "), "{svg}");
    // 棒の下の升（区切りごと × 役割）も、パネルの図には無い。図の高さも今のまま。
    assert!(
        !svg.contains("class=\"role\"") && !svg.contains("class=\"cell"),
        "{svg}"
    );
    assert!(svg.contains("height=\"220\""), "{svg}");
    assert!(
        svg.contains(
            "aria-label=\"total input tokens の段々の線（1 時間ごとの、main の API リクエストの最大の total input tokens）。"
        ),
        "{svg}"
    );
    // 01 時（230k）と 03 時（120k）。02 時は記録が無いので、線を切る（M が 2 つ）。
    let at = svg.find("<path class=\"context\" d=\"").expect("線が無い") + 25;
    let d = &svg[at..at + svg[at..].find('"').unwrap()];
    assert_eq!(d.matches('M').count(), 2, "{d}");
    // 時にマウスを重ねると、時と値。
    assert!(
        svg.contains(r#"<title data-i18n="usage.line.hit" data-i18n-options="{&#34;from&#34;:&#34;2026-11-22 10:00&#34;,&#34;to&#34;:&#34;11:00&#34;,&#34;value&#34;:{&#34;$t&#34;:&#34;common.tokens&#34;,&#34;values&#34;:{&#34;k&#34;:&#34;230&#34;}}}">2026-11-22 10:00〜11:00: 230k</title>"#),
        "{svg}"
    );
    assert!(
        svg.contains(">2026-11-22 12:00〜13:00: 120k</title>"),
        "{svg}"
    );
    // 200k の点線（横）。
    assert_eq!(svg.matches("<line class=\"limit\"").count(), 1, "{svg}");
    // 圧縮（要約）の印は 1 つ。detail の要約の前と後のトークンを出す。
    assert_eq!(svg.matches("<line class=\"compact\"").count(), 1, "{svg}");
    assert!(
        svg.contains(r#"<title data-i18n="profile.compaction.tokens" data-i18n-options="{&#34;at&#34;:&#34;2026-11-22 12:00:00&#34;,&#34;name&#34;:{&#34;$t&#34;:&#34;events.compacted&#34;},&#34;post&#34;:{&#34;$t&#34;:&#34;common.tokens&#34;,&#34;values&#34;:{&#34;k&#34;:&#34;30&#34;}},&#34;pre&#34;:{&#34;$t&#34;:&#34;common.tokens&#34;,&#34;values&#34;:{&#34;k&#34;:&#34;180&#34;}}}">要約 · 2026-11-22 12:00:00（180k → 30k）</title>"#),
        "{svg}"
    );
    assert!(!body.contains("<script"), "{body}");

    // detail に前と後の長さが無ければ、時刻だけ。
    let app = start_with_usage(se1_session(), usage_answer_only_main()).await;
    let body = app.html(&fragment(SE1)).await;
    assert!(
        section(&body, "usage").contains(r#"<title data-i18n="common.eventAt" data-i18n-options="{&#34;at&#34;:&#34;2026-11-22 12:00:00&#34;,&#34;name&#34;:{&#34;$t&#34;:&#34;events.compacted&#34;}}">要約 · 2026-11-22 12:00:00</title>"#),
        "{body}"
    );
}

/// 03 時の main の行だけ（要約の出来事の時刻を含む）。
fn usage_answer_only_main() -> serde_json::Value {
    usage_page(
        vec![usage_row(
            "u-4",
            SE1,
            None,
            "2026-11-22T03:20:00Z",
            json!({"apiRequestCount": 1, "costMicroUsd": 1_000_000, "peakTotalInputTokens": 120_000, "buckets": usage_buckets(&[(4, 1, 1_000_000)])}),
        )],
        vec![usage_session(SE1, "se.1", json!({}))],
        None,
    )
}

#[tokio::test]
async fn 使用量の節は_行が無ければ_そう書く() {
    let app = start_with_usage(se1_session(), usage_page(vec![], vec![], None)).await;
    let body = app.html(&fragment(SE1)).await;
    common::check_i18n("panel.rs:704", &body);
    let usage = section(&body, "usage");
    assert!(
        usage.contains("<p class=\"empty\" data-i18n=\"profile.usage.empty\">この 31 日に、数の記録はありません。</p>"),
        "{usage}"
    );
    assert!(!usage.contains("<svg"), "{usage}");
}

#[tokio::test]
async fn 数を聞けなくても_パネルは_200_で出し_使用量の節だけに訳を書く() {
    // castlist が古い（ListUsage を持たない。404）。
    let app = start().await;
    let body = app.html(&fragment(SE1)).await;
    let usage = section(&body, "usage");
    assert!(
        usage.contains("<p class=\"error\" data-i18n=\"profile.usage.error\" data-i18n-options=\"{&#34;why&#34;:{&#34;$t&#34;:&#34;upstream.returned&#34;,&#34;values&#34;:{&#34;status&#34;:404}}}\">数を読めません（404 が返りました）。</p>"),
        "{usage}"
    );
    // ほかの節は、今までどおり。
    assert_eq!(section(&body, "events").matches("<tr>").count(), 4);

    // 数の口だけが 503。
    let app = App::start_with(
        common::castlist::routes(se1_session(), se1_lineage()).route(
            "/api/usage",
            route_get(|| async {
                common::castlist::error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "ServiceUnavailable",
                    "秘密の訳",
                )
            }),
        ),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let (status, _, body) = app.send(get(&fragment(SE1))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        section(&body, "usage").contains("数を読めません（503 が返りました）"),
        "{body}"
    );
    assert!(!body.contains("秘密の訳"), "{body}");
    assert!(
        body.contains("<h2 id=\"session-panel-name\">se.1</h2>"),
        "{body}"
    );
}

/// se.1 の辿った先の答えの、自分の行のラベルを替えた物（パネルはラベルを辿った先の自分の行から読む）。
fn lineage_labels(labels: serde_json::Value) -> serde_json::Value {
    let mut lineage = se1_lineage();
    let me = lineage["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|n| n["id"] == SE1)
        .unwrap();
    me["labels"] = labels;
    lineage
}

#[tokio::test]
async fn 筋に乗るセッションのパネルは_課題のパネルと名簿の_key_のメッセージへ_link_を出し_課題のやりとりの画面へは出さない()
 {
    let app = start().await;
    // se.1 は tpm.key が t-23zs（筋 t-23zs に乗る）。
    let query = "label=tpm.key:t-23zs&from=2026-11-22T09:00&to=2026-11-22T12:00";
    let body = app.html(&format!("{}?{query}", fragment(SE1))).await;
    common::check_i18n("panel.rs:related", &body);
    let related = section(&body, "related");
    // 課題のパネルは、今の絞りと期間のまま。
    assert!(
        related.contains("href=\"/graph/network?label=tpm.key:t-23zs&#38;from=2026-11-22T09:00:00%2B09:00&#38;to=2026-11-22T12:00:00%2B09:00&#38;task=t-23zs\""),
        "{related}"
    );
    assert!(
        related.contains(">課題 t-23zs（課題のパネルへ）</span>"),
        "{related}"
    );
    // 課題のやりとりの画面へは、課題のパネルから移る（パネルが記録の有無を見て link を出す。記録の無い課題で 404 へ行かないため）。
    assert!(!related.contains("/messages/tasks/"), "{related}");
    assert!(
        related.contains("href=\"/messages?key=t-23zs\""),
        "{related}"
    );
    assert!(!related.contains("from=t-23zs"), "{related}");
}

#[tokio::test]
async fn 軸のセッションのパネルは_名簿の_key_が送った_受けたメッセージへ_link_を出し_課題の_link_は出さない()
 {
    let app = start_with(
        se1_session(),
        lineage_labels(json!({"tpm.role": "tpm", "tpm.key": "ai"})),
    )
    .await;
    let body = app.html(&fragment(SE1)).await;
    let related = section(&body, "related");
    assert!(related.contains("href=\"/messages?from=ai\""), "{related}");
    assert!(related.contains("href=\"/messages?to=ai\""), "{related}");
    assert!(!related.contains("task="), "{related}");
    assert!(!related.contains("/messages/tasks/"), "{related}");
    assert!(!related.contains("key=ai"), "{related}");
}

#[tokio::test]
async fn 課題も名簿の_key_も無いセッションのパネルは_課題とメッセージの節を出さない() {
    let app = start_with(se1_session(), lineage_labels(json!({}))).await;
    let body = app.html(&fragment(SE1)).await;
    assert!(!body.contains("<section id=\"related\">"), "{body}");
}

#[tokio::test]
async fn castlist_が答えなくても_セッションを選んだ頁は時間切れの前に出し_パネルに訳を書く() {
    // つながるが答えない castlist（パネルの 3 つの問い）。
    async fn hang() -> axum::response::Response {
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        common::json(StatusCode::OK, "{}")
    }
    let app = App::start_with(
        common::castlist_routes()
            .route("/api/sessions/{id}", route_get(hang))
            .route("/api/sessions/{id}/lineage", route_get(hang))
            .route("/api/usage", route_get(hang)),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let started = std::time::Instant::now();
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
}
