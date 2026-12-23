//! 使用量（`GET /usage/`）。castlist の API（ListUsage。偽の castlist）の行を、全体・役割ごと・課題ごとにまとめて出す所を見る。
//! まとめる計算の細かい決まり（中央・上から 1 割・200k 以上のリクエスト）は、単体の試験（`src/ui/usage_summary.rs`）が見る。
//! ここは、引数を API にどう渡すか（時の境に揃えた期間・頁をまたいで引くこと）・答えをどう出すか・誤りの画面を見る。
mod common;

use axum::http::{StatusCode, header};
use common::castlist::{
    PM, SE1, SE2, TPM, session_row, usage_buckets, usage_page, usage_routes, usage_routes_slow,
    usage_row, usage_session, with_sessions, with_sessions_down, with_sessions_more,
    with_sessions_slow,
};
use common::{App, get};
use serde_json::{Value, json};

/// 見本のセッション。se.1 は課題のラベルが 2 つ（`tpm.subject` を先に見る）、se.2 は `tpm.key` だけ、tpm.1 は役割だけ、pm.1 は無し。
fn sessions() -> Vec<Value> {
    vec![
        usage_session(
            SE1,
            "se.1",
            json!({"tpm.role": "software-engineer", "tpm.subject": "t-j4pp", "tpm.key": "t-old"}),
        ),
        usage_session(
            SE2,
            "se.2",
            json!({"tpm.role": "software-engineer", "tpm.key": "t-23zs"}),
        ),
        usage_session(
            TPM,
            "tpm.1",
            json!({"tpm.role": "technical-program-manager"}),
        ),
        usage_session(PM, "pm.1", json!({})),
    ]
}

fn counts(turns: i64, cost: i64, max_context: i64, buckets: &[(i32, i64, i64)]) -> Value {
    json!({"apiRequestCount": turns, "costMicroUsd": cost, "peakTotalInputTokens": max_context, "buckets": usage_buckets(buckets)})
}

/// 見本の行。額の計は $7.26。
/// - se.1 の main: 同じ時・同じ種類の行が 2 つ（足す。最大の total input tokens は大きい方の 230k）。
/// - se.1 の subagent（Explore）: 4 リクエスト・$0.25。
/// - se.2 の main・tpm.1 の main（975k〜の段に 1 リクエスト）・pm.1 の main。
fn rows() -> Vec<Value> {
    let hour = "2026-11-22T01:40:00Z";
    vec![
        usage_row(
            "u-1",
            SE1,
            None,
            hour,
            counts(3, 1_500_000, 61_000, &[(1, 1, 500_000), (2, 2, 1_000_000)]),
        ),
        usage_row(
            "u-2",
            SE1,
            None,
            hour,
            counts(2, 500_000, 230_000, &[(9, 2, 500_000)]),
        ),
        usage_row(
            "u-3",
            SE1,
            Some("Explore"),
            hour,
            counts(4, 250_000, 30_000, &[(1, 4, 250_000)]),
        ),
        usage_row(
            "u-4",
            SE2,
            None,
            "2026-11-22T02:10:00Z",
            counts(5, 2_000_000, 120_000, &[(0, 1, 100_000), (4, 4, 1_900_000)]),
        ),
        usage_row(
            "u-5",
            TPM,
            None,
            hour,
            counts(1, 3_000_000, 990_000, &[(39, 1, 3_000_000)]),
        ),
        usage_row(
            "u-6",
            PM,
            None,
            hour,
            counts(1, 10_000, 10_000, &[(0, 1, 10_000)]),
        ),
    ]
}

/// 期間に稼働したセッション（ListSessions の答え。絞りの候補の元）。役割は se 2 人・tpm 1 人、課題は t-j4pp に 2 人・t-23zs に 1 人。
/// 起こした回の id（`tpm.launch`）は候補に出ない。
fn active() -> Vec<Value> {
    vec![
        session_row(
            SE1,
            "se.1",
            json!({"tpm.role": "software-engineer", "tpm.subject": "t-j4pp", "tpm.key": "t-j4pp", "tpm.launch": "0f8f5700-639d-411f-b170-b4346dfcebff"}),
        ),
        session_row(
            SE2,
            "se.2",
            json!({"tpm.role": "software-engineer", "tpm.subject": "t-23zs", "tpm.key": "t-23zs"}),
        ),
        session_row(
            TPM,
            "tpm.1",
            json!({"tpm.role": "tpm", "tpm.subject": "t-j4pp", "tpm.key": "t-j4pp.staff"}),
        ),
        session_row(PM, "pm.1", json!({})),
    ]
}

async fn start(pages: Vec<Value>) -> App {
    App::start_with(
        with_sessions(usage_routes(pages), active()),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await
}

async fn sample() -> App {
    start(vec![usage_page(rows(), sessions(), None)]).await
}

/// 期間を決めた見本の URL（日本時間の 10:30〜12:10）。
const WINDOW: &str = "/usage/?from=2026-11-22T10:30&to=2026-11-22T12:10";

/// castlist に送った問い（`/api/usage?…` の引数。名と値の並び。% の包みは戻す）を、問いごとに。
fn asked(app: &App) -> Vec<Vec<(String, String)>> {
    asked_at(app, "/api/usage")
}

/// castlist の `path` に送った問いの引数を、問いごとに（[`asked`] と同じ形）。
fn asked_at(app: &App, at: &str) -> Vec<Vec<(String, String)>> {
    app.castlist
        .seen()
        .iter()
        .filter(|seen| {
            seen.uri
                .split_once('?')
                .map_or(seen.uri.as_str(), |(p, _)| p)
                == at
        })
        .map(|seen| {
            assert_eq!(seen.method, "GET");
            assert_eq!(seen.header("host"), Some("127.0.0.1"));
            let (_, query) = seen.uri.split_once('?').unwrap_or((&seen.uri, ""));
            query
                .split('&')
                .filter(|p| !p.is_empty())
                .map(|p| {
                    let (name, value) = p.split_once('=').unwrap();
                    (name.to_owned(), unescape(value))
                })
                .collect()
        })
        .collect()
}

fn unescape(s: &str) -> String {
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

/// 画面の節（`<section id="…">` の中身）。
fn section<'a>(body: &'a str, id: &str) -> &'a str {
    let start = body
        .find(&format!("<section id=\"{id}\">"))
        .unwrap_or_else(|| panic!("{id} の節が無い: {body}"));
    &body[start..start + body[start..].find("</section>").unwrap()]
}

/// 表の、名（役割・課題）の行の、数の欄（`<td class="num">` の中身を、左から）。
fn cells(section: &str, name: &str) -> Vec<String> {
    let at = section
        .find(&format!(">{name}</span></td>"))
        .unwrap_or_else(|| panic!("{name} の行が無い: {section}"));
    let start = section[..at].rfind("<tr>").unwrap();
    let row = &section[start..start + section[start..].find("</tr>").unwrap()];
    row.split("<td class=\"num\">")
        .skip(1)
        .map(|cell| common::unwrap_text(&cell[..cell.find("</td>").unwrap()]).to_owned())
        .collect()
}

/// 表の行の名（上から）。
fn names(section: &str) -> Vec<String> {
    section
        .split("<tr><td><span class=\"")
        .skip(1)
        .map(|row| {
            let start = row.find('>').unwrap() + 1;
            row[start..start + row[start..].find("</span>").unwrap()].to_owned()
        })
        .collect()
}

/// 全体の数（`<dt>名</dt><dd>値</dd>` の値。`<dt>` には字の鍵の属性が付く）。
fn fact<'a>(body: &'a str, name: &str) -> &'a str {
    let total = section(body, "total");
    let at = total
        .find(&format!("\">{name}</dt><dd>"))
        .unwrap_or_else(|| panic!("{name} が無い: {total}"));
    let start = at + format!("\">{name}</dt><dd>").len();
    &total[start..start + total[start..].find("</dd>").unwrap()]
}

#[tokio::test]
async fn 使用量は_全体の数を出し_main_と_subagent_を分ける() {
    let app = sample().await;
    let body = app.html(WINDOW).await;
    common::assert_here(&body, "/usage/");
    assert!(
        body.contains("<title data-i18n=\"usage.title\">使用量 ・ callboard</title>"),
        "{body}"
    );
    assert_eq!(fact(&body, "セッション"), "4");
    // リクエストの数は、同じ時の 2 行（3 リクエストと 2 リクエスト）も足す: 3 + 2 + 4 + 5 + 1 + 1。
    assert_eq!(fact(&body, "API リクエスト"), "16");
    assert_eq!(fact(&body, "額"), "$7.26");
    // 1 リクエストあたりは、main と subagent の額 ÷ リクエストの数（$7.26 ÷ 16 = $0.45375）。
    assert_eq!(
        fact(&body, "1 リクエストあたりの額（main と subagent）"),
        "$0.454"
    );
    // subagent のリクエストは 4 リクエスト・$0.25（全体の 3.4%）。
    assert_eq!(
        fact(&body, "subagent のリクエスト"),
        r#"4<span data-i18n="usage.total.helperCostShare" data-i18n-options="{&#34;cost&#34;:&#34;$0.25&#34;,&#34;share&#34;:&#34;3.4%&#34;}">（額 $0.25。全体の額の 3.4%）</span>"#
    );
    assert!(
        body.contains("<span data-i18n=\"common.asOf\">表示した時刻:</span> <time datetime=\"2026-11-22T06:00:00.000Z\""),
        "{body}"
    );
    // 「API リクエスト」が何の数かの説明 1 行（t-jyst の B2）。
    assert!(
        section(&body, "total").contains("<p class=\"legend\" data-i18n=\"usage.total.requestsNote\">API リクエスト: CLI が AI（model）にリクエストを送り、返事（レスポンス）を 1 つ受け取った数です（Claude Code は応答 1 つ、Codex CLI は使った量の記録 1 つを 1 リクエストと数えます）。"),
        "{body}"
    );
}

#[tokio::test]
async fn 役割ごとの表は_main_のリクエストの数と額と_段から出した数を_額の大きい順に出す() {
    let app = sample().await;
    let body = app.html(WINDOW).await;
    common::check_i18n("usage.rs:223", &body);
    // 役割は 2 つの表に分ける（t-jyst の W3）: 額とリクエストの表（#roles）と、total input tokens の表（#role-contexts）。
    let roles = section(&body, "roles");
    let contexts = section(&body, "role-contexts");
    for table in [roles, contexts] {
        assert_eq!(
            names(table),
            ["software-engineer", "technical-program-manager", "（無し）"]
        );
    }
    // 上の表: セッション・リクエスト（main）・額（main）・全体の額に対する比・1 リクエストあたり（main）・subagent の額。
    // se.1 の同じ時の 2 行を足す（リクエストは 3 + 2 + 5 = 10、額は $4.00。1 リクエストあたりは $0.400）。
    assert_eq!(
        cells(roles, "software-engineer"),
        ["2", "10", "$4.00", "55.1%", "$0.400", "$0.25"]
    );
    assert_eq!(
        cells(roles, "technical-program-manager"),
        ["1", "1", "$3.00", "41.3%", "$3.000", "$0.00"]
    );
    assert_eq!(
        cells(roles, "（無し）"),
        ["1", "1", "$0.01", "0.1%", "$0.010", "$0.00"]
    );
    // 下の表: 中央・上から 1 割・最大の total input tokens・200k 以上のリクエスト・その割合・200k 以上のリクエストの額・その割合。
    // 段: 0 に 1・1 に 1・2 に 2・4 に 4・9 に 2。5 番目は段 4（100k〜）、9 番目は段 9（225k〜）。subagent の段は混ぜない。
    // 200k 以上（段 8 から）は、段 9 の 2 リクエスト（10 リクエストの 20.0%）と、その額 $0.50（$4.00 の 12.5%）。
    assert_eq!(
        cells(contexts, "software-engineer"),
        ["100k〜", "225k〜", "230k", "2", "20.0%", "$0.50", "12.5%"]
    );
    assert_eq!(
        cells(contexts, "technical-program-manager"),
        ["975k〜", "975k〜", "990k", "1", "100.0%", "$3.00", "100.0%"]
    );
    assert_eq!(
        cells(contexts, "（無し）"),
        ["0k〜", "0k〜", "10k", "0", "0.0%", "$0.00", "0.0%"]
    );
    for table in [roles, contexts] {
        assert!(
            table.contains(
                "data-i18n-attr=\"title:usage.about.role.softwareEngineer\">software-engineer</span>"
            ),
            "{table}"
        );
        assert!(
            table.contains("<span class=\"none\" data-i18n=\"usage.noName\">（無し）</span>"),
            "{table}"
        );
    }
    assert!(
        roles.contains(
            "<th class=\"num\" data-i18n=\"usage.col.mainPerRequest\">1 リクエストあたり（main）</th>"
        ),
        "{roles}"
    );
    assert!(
        contexts.contains(
            "<h2 data-i18n=\"usage.roleContexts.heading\">役割ごとの total input tokens（main）</h2>"
        ),
        "{contexts}"
    );
    // 200k の段（8 段目）から数えるので、見出しは「以上」（review-9 の #4）。数と割合を別の列に並べる（t-jyst の A3）。
    assert!(
        contexts.contains(
            "<th class=\"num\" data-i18n=\"usage.col.overRequests\">200k 以上のリクエスト</th><th class=\"num\" aria-label=\"200k 以上のリクエストの割合\" data-i18n-attr=\"aria-label:usage.col.overRequestsShareLabel\" data-i18n=\"usage.col.overShare\">その割合</th><th class=\"num\" data-i18n=\"usage.col.overCost\">200k 以上のリクエストの額</th><th class=\"num\" aria-label=\"200k 以上のリクエストの額の割合\" data-i18n-attr=\"aria-label:usage.col.overCostShareLabel\" data-i18n=\"usage.col.overShare\">その割合</th>"
        ),
        "{contexts}"
    );
}

#[tokio::test]
async fn 課題ごとの表は_tpm_subject_を先に見て_main_と_subagent_の計を_額の大きい順に出す() {
    let app = sample().await;
    let body = app.html(WINDOW).await;
    let subjects = section(&body, "subjects");
    assert_eq!(names(subjects), ["（無し）", "t-j4pp", "t-23zs"]);
    // セッション・リクエスト（main と subagent の計）・額（計）・1 リクエストあたり（計 ÷ リクエストの数）・最大の total input tokens（main）。
    assert_eq!(
        cells(subjects, "t-j4pp"),
        ["1", "9", "$2.25", "$0.250", "230k"]
    );
    assert_eq!(
        cells(subjects, "t-23zs"),
        ["1", "5", "$2.00", "$0.400", "120k"]
    );
    // $3.01 ÷ 2 = $1.505。
    assert_eq!(
        cells(subjects, "（無し）"),
        ["2", "2", "$3.01", "$1.505", "990k"]
    );
    // `tpm.subject` が在れば、`tpm.key` は見ない。
    assert!(!body.contains("t-old"), "{body}");
    assert!(
        subjects.contains("<span class=\"chip\">t-j4pp</span>"),
        "{subjects}"
    );
}

#[tokio::test]
async fn subagent_のリクエストだけの役割は_total_input_tokens_の欄を出さない() {
    let app = start(vec![usage_page(
        vec![usage_row(
            "u-1",
            SE1,
            Some("Explore"),
            "2026-11-22T01:40:00Z",
            counts(4, 250_000, 30_000, &[(1, 4, 250_000)]),
        )],
        sessions(),
        None,
    )])
    .await;
    let body = app.html(WINDOW).await;
    let none = "<span class=\"none\">—</span>";
    // main の API リクエストが無いので、1 リクエストあたり（main）も、total input tokens の表の数も「—」。
    assert_eq!(
        cells(section(&body, "roles"), "software-engineer"),
        ["1", "0", "$0.00", "0.0%", none, "$0.25"]
    );
    assert_eq!(
        cells(section(&body, "role-contexts"), "software-engineer"),
        [none, none, none, none, none, none, none]
    );
    // 課題ごとは subagent も数えるので、1 リクエストあたりは $0.25 ÷ 4 = $0.0625（四捨五入で $0.063）。
    assert_eq!(
        cells(section(&body, "subjects"), "t-j4pp"),
        ["1", "4", "$0.25", "$0.063", none]
    );
}

#[tokio::test]
async fn 期間は時の境に揃えて_castlist_に送り_送った期間を日本時間で出す() {
    let app = sample().await;
    let body = app
        .html("/usage/?from=2026-11-22T10:30&to=2026-11-22T03:10:00Z&label=tpm.role:software-engineer&label=project:x&empty=")
        .await;
    let asked = asked(&app);
    assert_eq!(asked.len(), 1, "{asked:?}");
    // 日本時間の 10:30 は時の初めに切り下げ、12:10 は時の境に切り上げる（UTC の字で送る）。
    assert_eq!(all(&asked[0], "from"), ["2026-11-22T01:00:00Z"]);
    assert_eq!(all(&asked[0], "to"), ["2026-11-22T04:00:00Z"]);
    assert_eq!(
        all(&asked[0], "label"),
        ["tpm.role:software-engineer", "project:x"]
    );
    assert_eq!(all(&asked[0], "maxResults"), ["1000"]);
    assert!(all(&asked[0], "nextToken").is_empty());
    assert!(all(&asked[0], "sessionId").is_empty());
    // 送った期間（揃えた後）を、日本時間で出す。
    let at = body.find("<p class=\"note\" id=\"window\">").expect("期間");
    let window = &body[at..at + body[at..].find("</p>").unwrap()];
    assert!(
        window.contains("<time datetime=\"2026-11-22T01:00:00.000Z\" title=\"2026-11-22T01:00:00.000Z\">2026-11-22 10:00:00</time><span data-i18n=\"list.costs.middle\"> から"),
        "{window}"
    );
    assert!(
        window.contains("<time datetime=\"2026-11-22T04:00:00.000Z\" title=\"2026-11-22T04:00:00.000Z\">2026-11-22 13:00:00</time><span data-i18n=\"usage.window.after\"> まで"),
        "{window}"
    );
    assert!(window.contains("時の境に揃えて"), "{window}");
    // form に今の値（期間は、入れたとおりの日本時間の字）。役割は一覧で選び、ほかのラベルは付けた数と、空の 1 つ。
    assert!(body.contains("<form class=\"filters\" method=\"get\" action=\"/usage/\">"));
    assert!(body.contains("name=\"from\" value=\"2026-11-22T10:30\""));
    assert!(body.contains("name=\"to\" value=\"2026-11-22T12:10\""));
    assert_eq!(
        selected(&select(&body, "role")),
        Some("tpm.role:software-engineer".to_owned())
    );
    assert_eq!(fields(&body), ["project:x", ""]);
    assert!(body.contains("<a href=\"/usage/\" data-i18n=\"filters.clear\">条件を消す</a>"));
    // 期間をすぐ選ぶ link は、ラベルを残して、この画面を指す。
    let at = body.find(">今日</a>").unwrap();
    let start = body[..at].rfind("href=\"").unwrap() + 6;
    let href = body[start..at - 1].replace("&#38;", "&");
    assert!(
        href.starts_with("/usage/?label=tpm.role:software-engineer&label=project:x&from=20")
            && href.contains("&to=20"),
        "{href}"
    );

    // 時の境ちょうどの期間は、そのまま送る。
    let app = sample().await;
    app.html("/usage/?from=2026-11-22T10:00&to=2026-11-22T12:00")
        .await;
    let asked = self::asked(&app);
    assert_eq!(all(&asked[0], "from"), ["2026-11-22T01:00:00Z"]);
    assert_eq!(all(&asked[0], "to"), ["2026-11-22T03:00:00Z"]);
}

#[tokio::test]
async fn 期間が無ければ_直近_7_日を_時の境に揃えて聞き_そう書く() {
    let app = sample().await;
    let body = app.html("/usage/").await;
    let asked = asked(&app);
    assert_eq!(asked.len(), 1, "{asked:?}");
    let time = |name: &str| {
        let value = all(&asked[0], name);
        assert_eq!(value.len(), 1, "{name}: {asked:?}");
        time::OffsetDateTime::parse(value[0], &time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    let (from, to) = (time("from"), time("to"));
    // 終わりは、今を時の境に切り上げた時刻。始めは、その 7 日前。
    let now = time::OffsetDateTime::now_utc();
    assert!(
        to >= now - time::Duration::seconds(5) && to - now <= time::Duration::HOUR,
        "{to}"
    );
    assert_eq!((to.minute(), to.second(), to.nanosecond()), (0, 0, 0));
    assert_eq!(to - from, time::Duration::days(7));
    assert!(body.contains("期間が無いので、直近 7 日"), "{body}");
    assert!(body.contains("name=\"from\" value=\"\""), "{body}");

    // 終わりだけなら、揃えた終わりの 7 日前から。
    let app = sample().await;
    app.html("/usage/?to=2026-11-22T12:10").await;
    let asked = self::asked(&app);
    assert_eq!(all(&asked[0], "from"), ["2026-11-15T04:00:00Z"]);
    assert_eq!(all(&asked[0], "to"), ["2026-11-22T04:00:00Z"]);
}

#[tokio::test]
async fn 行は_次の頁の印で_みな引き_セッションは頁をまたいで_1_人に数える() {
    let all_rows = rows();
    let app = start(vec![
        usage_page(all_rows[..2].to_vec(), sessions()[..1].to_vec(), Some("p1")),
        // 2 頁目にも se.1 の行が在り、セッションの並びにも、もう 1 度出る。
        usage_page(
            all_rows[2..4].to_vec(),
            sessions()[..2].to_vec(),
            Some("p2"),
        ),
        usage_page(all_rows[4..].to_vec(), sessions()[2..].to_vec(), None),
    ])
    .await;
    let body = app.html(WINDOW).await;
    let asked = asked(&app);
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert!(all(&asked[0], "nextToken").is_empty());
    assert_eq!(all(&asked[1], "nextToken"), ["p1"]);
    assert_eq!(all(&asked[2], "nextToken"), ["p2"]);
    // どの頁も、同じ期間と数で聞く。
    for page in &asked {
        assert_eq!(all(page, "from"), ["2026-11-22T01:00:00Z"]);
        assert_eq!(all(page, "to"), ["2026-11-22T04:00:00Z"]);
        assert_eq!(all(page, "maxResults"), ["1000"]);
    }
    // 1 頁で受けた時と同じ数。
    assert_eq!(fact(&body, "セッション"), "4");
    assert_eq!(fact(&body, "API リクエスト"), "16");
    assert_eq!(fact(&body, "額"), "$7.26");
    assert_eq!(
        cells(section(&body, "roles"), "software-engineer")[..3],
        ["2", "10", "$4.00"]
    );
    assert_eq!(
        cells(section(&body, "subjects"), "t-j4pp"),
        ["1", "9", "$2.25", "$0.250", "230k"]
    );
    assert!(!body.contains("多すぎて"), "{body}");
}

#[tokio::test]
async fn 頁が多すぎれば_50_頁で止め_誤りにせず_期間を狭めるように書く() {
    // どの問いにも、次の頁の印を付けて答える castlist。
    let pages: Vec<Value> = (0..60)
        .map(|n| {
            usage_page(
                vec![usage_row(
                    &format!("u-{n}"),
                    SE1,
                    None,
                    "2026-11-22T01:40:00Z",
                    counts(1, 1_000_000, 10_000, &[(0, 1, 1_000_000)]),
                )],
                sessions()[..1].to_vec(),
                Some(&format!("p{}", n + 1)),
            )
        })
        .collect();
    let app = start(pages).await;
    let body = app.html(WINDOW).await;
    assert_eq!(asked(&app).len(), 50);
    assert!(
        body.contains("<p class=\"error\" data-i18n=\"usage.tooMany\" data-i18n-options=\"{&#34;read&#34;:&#34;50&#34;}\">記録が多すぎて、全部を読めませんでした"),
        "{body}"
    );
    assert!(body.contains("期間を狭めてください"), "{body}");
    // 読めた分（50 行）は出す。
    assert_eq!(fact(&body, "API リクエスト"), "50");
    assert_eq!(fact(&body, "額"), "$50.00");
}

#[tokio::test]
async fn 行が無ければ_そう書き_表を出さない() {
    let app = start(vec![usage_page(vec![], vec![], None)]).await;
    let body = app.html(WINDOW).await;
    assert!(
        body.contains(
            "<p class=\"empty\" data-i18n=\"usage.empty\">この期間に、数の記録はありません。</p>"
        ),
        "{body}"
    );
    assert!(!body.contains("<table"), "{body}");
    assert!(!body.contains("<section id=\"total\">"), "{body}");
}

#[tokio::test]
async fn 表の下に_額と_近い値と_遅れの注を書く() {
    let app = sample().await;
    let body = app.html(WINDOW).await;
    for note in [
        "額は、使った量を API の値段に直した目安で、払う額ではありません。",
        "中央と上から 1 割は、25k 刻みの段から出した近い値です",
        "稼働中のセッションの数は、長くて 1 時間ほど遅れて出ます。",
    ] {
        assert!(body.contains(note), "{note}: {body}");
    }
}

#[tokio::test]
async fn 使用量の引数の誤りは_訳を書いた_400_の画面で_castlist_に聞かない() {
    let app = sample().await;
    for (uri, word) in [
        (
            "/usage/?nope=1",
            "知らない引数: nope（使えるのは label・cli・from・to）",
        ),
        // 幅の欄は、日ごとの額の図と一緒に外した（t-kd82）。
        ("/usage/?step=1h", "知らない引数: step"),
        (
            "/usage/?from=2026-11-22T10:00&from=2026-11-22T11:00",
            "from は 1 つだけ付ける",
        ),
        ("/usage/?label=nocolon", "label は「鍵:値」の形（nocolon）"),
        (
            "/usage/?cli=Codex",
            "cli は「英小文字・数字・.・- で 1〜64 字」の形（Codex）",
        ),
        ("/usage/?cli=a&cli=b", "cli は 1 つだけ付ける"),
        (
            "/usage/?from=yesterday",
            "「期間（から）」の日時を読めません。日時の欄で選ぶか、2026-11-22T13:00 の形で入れてください。",
        ),
        (
            "/usage/?to=2026-13-01T00:00",
            "「期間（まで）」の日時を読めません。",
        ),
        // 31 日を越える期間（時の境に揃えた後の長さで見る）。
        (
            "/usage/?from=2026-10-01T00:00&to=2026-11-01T01:00",
            "期間は 31 日までです",
        ),
        (
            "/usage/?from=2026-10-01T00:30&to=2026-11-01T00:10",
            "期間は 31 日までです",
        ),
        // 始めだけを、先の時刻にした（終わりは今）。打っていない「期間（まで）」の名を出さない（review-9 の #3）。
        (
            "/usage/?from=2099-01-01T00:00",
            "「期間（から）」が、先の時刻です。",
        ),
        // 終わりが始めより前。
        (
            "/usage/?from=2026-11-22T12:00&to=2026-11-22T10:00",
            "「期間（まで）」は、「期間（から）」より後にしてください。",
        ),
        (
            "/usage/?from=2026-11-22T12:30&to=2026-11-22T12:10",
            "「期間（まで）」は、「期間（から）」より後にしてください。",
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

    // ちょうど 31 日は通る。
    let (status, _, body) = app
        .send(get("/usage/?from=2026-10-01T00:00&to=2026-11-01T00:00"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn 使用量は_script_も_inline_の_style_も使わず_利用者の字を_html_で逃がす() {
    let mut sessions = sessions();
    sessions[0]["name"] = json!("<b>se</b>.1");
    sessions[0]["labels"]["tpm.role"] = json!("<i>role</i>");
    sessions[0]["labels"]["tpm.subject"] = json!("<u>subject</u> & \"x\"");
    let app = start(vec![usage_page(rows(), sessions, None)]).await;
    let (status, headers, body) = app
        .send(get(
            "/usage/?from=2026-11-22T10:30&to=2026-11-22T12:10&label=a:%3Cscript%3E",
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // CSP は、ほかの画面と同じ（変えない）。
    assert_eq!(
        headers.get(header::CONTENT_SECURITY_POLICY).unwrap(),
        "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
    );
    let page = common::without_i18n_scripts(&body);
    for raw in ["<script", "<style", "style=", "<b>", "<i>", "<u>"] {
        assert!(!page.contains(raw), "{raw}: {body}");
    }
    assert!(
        body.contains("<span class=\"chip role\" title=\"説明はまだありません\" data-i18n-attr=\"title:usage.about.none\">&#60;i&#62;role&#60;/i&#62;</span>"),
        "{body}"
    );
    assert!(
        body.contains("&#60;u&#62;subject&#60;/u&#62; &#38; &#34;x&#34;"),
        "{body}"
    );
    assert!(
        body.contains("name=\"label\" value=\"a:&#60;script&#62;\""),
        "{body}"
    );
}

#[tokio::test]
async fn 頭の帯に_使用量の_link_が在る() {
    let app = sample().await;
    let (_, _, missing) = app.send(get("/no/such")).await;
    // 使用量の画面では、今の画面の印（t-u84a）が付く。
    for (page, here) in [
        (app.html("/").await, ""),
        (app.html(WINDOW).await, " aria-current=\"page\""),
        (missing, ""),
    ] {
        let nav = &page[page.find("<nav").unwrap()..page.find("</nav>").unwrap()];
        let link = format!("<a href=\"/usage/\" data-i18n=\"nav.usage\"{here}>使用量</a>");
        assert!(nav.contains(&link), "{nav}");
    }
}

#[tokio::test]
async fn castlist_に聞けなければ_503_の画面で_訳を書き_聞く先を出さない() {
    let down = common::nowhere().await;
    let pagetray = common::Fake::start(common::pagetray_routes()).await;
    let router = callboard::app(&common::settings(&down, &pagetray.url()));
    let (status, _, body) = common::send(&router, get("/usage/")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert!(
        body.contains("<h1>503</h1>") && body.contains("castlist に聞けません（つながりません）"),
        "{body}"
    );
    assert!(!body.contains(&down), "{body}");

    // 2.1.0 より古い castlist（ListUsage を持たない。404）でも、503 の画面で訳を書く。
    let app = App::start().await;
    let (status, _, body) = app.send(get("/usage/")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert!(
        body.contains("castlist に聞けません（404 が返りました）"),
        "{body}"
    );

    // 2 頁目より後で castlist が頁の印を断った時は、人の打った問いの誤りでなく、人には直せないので、503 の画面にする（review-9 の #2）。
    let app = start(vec![usage_page(rows(), sessions(), Some("zz"))]).await;
    let (status, _, body) = app.send(get(WINDOW)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert!(
        body.contains("castlist に聞けません（次の頁を断られました: nextToken が読めない）"),
        "{body}"
    );
}

#[tokio::test]
async fn 答えに新しい名の欄が無ければ_読めない答えとして_503_の画面で訳を書く() {
    // castlist 4.1.0 から、行のセッションは sessionId、行に出てきたセッションは sessions。前の名（actorId・actors）だけの答え
    // （4.1.0 より古い castlist）は、既定の値で埋めずに、読めない答えとする（t-2gjz）。
    let old = |page: Value| {
        let mut page = page;
        for row in page["usage"].as_array_mut().unwrap() {
            let id = row.as_object_mut().unwrap().remove("sessionId").unwrap();
            row["actorId"] = id;
        }
        let sessions = page.as_object_mut().unwrap().remove("sessions").unwrap();
        page["actors"] = sessions;
        page
    };
    let mut no_row_id = usage_page(rows(), sessions(), None);
    no_row_id["usage"][2]
        .as_object_mut()
        .unwrap()
        .remove("sessionId");
    let mut no_sessions = usage_page(rows(), sessions(), None);
    no_sessions.as_object_mut().unwrap().remove("sessions");
    for page in [
        old(usage_page(rows(), sessions(), None)),
        no_row_id,
        no_sessions,
    ] {
        let app = start(vec![page]).await;
        let (status, _, body) = app.send(get(WINDOW)).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
        assert!(
            body.contains("castlist に聞けません（答えを読めません）"),
            "{body}"
        );
    }
}

#[tokio::test]
async fn 途中の頁で時間切れになっても_読めた分を出し_時間内に読めた分だと書く() {
    // 初めの頁はすぐ答え、2 頁目（p1）は、callboard の待つ時間（4 秒）より長く待たせる castlist。
    let pages = vec![
        usage_page(rows(), sessions(), Some("p1")),
        usage_page(rows(), sessions(), None),
    ];
    let app = App::start_with(
        usage_routes_slow(pages, 1, std::time::Duration::from_secs(8)),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let (status, _, body) = app.send(get(WINDOW)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body.contains("<p class=\"error\" data-i18n=\"usage.tooSlow\" data-i18n-options=\"{&#34;read&#34;:&#34;6&#34;}\">時間内に、全部を読めませんでした"),
        "{body}"
    );
    assert!(body.contains("期間を狭めてください"), "{body}");
    // 読めた分（初めの頁）だけを数える（見本の 1 頁は 16 リクエスト）。
    assert_eq!(fact(&body, "API リクエスト"), "16");
}

// --- 消した図（t-kd82。total input tokens の段ごとの額・日ごとの額と、その幅の欄） ---

#[tokio::test]
async fn 使用量の画面は_total_input_tokens_の段ごとの額と日ごとの額の図も_幅の欄も出さない() {
    let app = sample().await;
    let body = app.html(WINDOW).await;
    common::check_i18n("usage.rs:消した図", &body);
    // 表は今までどおり出す。
    for id in ["total", "models", "roles", "role-contexts", "subjects"] {
        assert!(
            body.contains(&format!("<section id=\"{id}\">")),
            "{id}: {body}"
        );
    }
    assert!(!body.contains("<svg"), "{body}");
    assert!(
        !body.contains("by-context") && !body.contains("by-day") && !body.contains("by-role"),
        "{body}"
    );
    assert!(!body.contains("name=\"step\""), "{body}");
    assert!(
        !common::without_i18n_scripts(&body).contains("<script"),
        "{body}"
    );
    assert!(!body.contains("style="), "{body}");
}

// --- 絞りの候補（t-nd3w。役割と課題は選ぶ一覧、ほかのラベルは候補付きの欄） ---

/// 一覧の option（値・字・選んであるか）。`key` は欄の名の鍵の末尾（`role`・`subject`）。
fn select(body: &str, key: &str) -> Vec<(String, String, bool)> {
    let at = body
        .find(&format!("data-i18n=\"usage.filters.{key}\""))
        .unwrap_or_else(|| panic!("{key} の一覧が無い: {body}"));
    let start = at + body[at..].find("<select").unwrap();
    let end = start + body[start..].find("</select>").unwrap();
    options(&body[start..end])
}

/// 選んである値（「すべて」なら無い）。
fn selected(options: &[(String, String, bool)]) -> Option<String> {
    let chosen: Vec<_> = options.iter().filter(|(_, _, s)| *s).collect();
    assert!(chosen.len() <= 1, "{options:?}");
    chosen
        .first()
        .map(|(v, _, _)| v.clone())
        .filter(|v| !v.is_empty())
}

/// 「ほかのラベル」の欄の値（上から）。
fn fields(body: &str) -> Vec<String> {
    body.split("<input name=\"label\" value=\"")
        .skip(1)
        .map(|rest| common::unwrap_text(&rest[..rest.find('"').unwrap()]).to_owned())
        .collect()
}

/// 「ほかのラベル」の欄の候補（値と字）。
fn datalist(body: &str) -> Vec<(String, String)> {
    let start = body
        .find("<datalist id=\"label-choices\">")
        .unwrap_or_else(|| panic!("候補が無い: {body}"));
    let end = start + body[start..].find("</datalist>").unwrap();
    options(&body[start..end])
        .into_iter()
        .map(|(v, t, _)| (v, t))
        .collect()
}

fn options(html: &str) -> Vec<(String, String, bool)> {
    html.split("<option value=\"")
        .skip(1)
        .map(|rest| {
            let value = rest[..rest.find('"').unwrap()].to_owned();
            let tag = &rest[..rest.find('>').unwrap()];
            let text = &rest[rest.find('>').unwrap() + 1..rest.find("</option>").unwrap()];
            (value, text.to_owned(), tag.contains(" selected"))
        })
        .collect()
}

fn texts(options: &[(String, String, bool)]) -> Vec<(&str, &str)> {
    options
        .iter()
        .map(|(v, t, _)| (v.as_str(), t.as_str()))
        .collect()
}

#[tokio::test]
async fn 役割と課題は_期間に稼働したセッションから_多い順の一覧で選び_ほかのラベルは欄の候補に出す()
{
    let app = sample().await;
    let body = app.html(WINDOW).await;
    let roles = select(&body, "role");
    assert_eq!(
        texts(&roles),
        [
            ("", "すべて"),
            (
                "tpm.role:software-engineer",
                "software-engineer（2 セッション）"
            ),
            ("tpm.role:tpm", "tpm（1 セッション）"),
        ]
    );
    assert_eq!(selected(&roles), None);
    assert_eq!(
        texts(&select(&body, "subject")),
        [
            ("", "すべて"),
            ("tpm.subject:t-j4pp", "t-j4pp（2 セッション）"),
            ("tpm.subject:t-23zs", "t-23zs（1 セッション）"),
        ]
    );
    // 一覧の名は label で、送る値は「鍵:値」（URL は欄に打った時と同じ形）。
    assert_eq!(body.matches("<select name=\"label\">").count(), 2, "{body}");
    // ほかの鍵は欄の候補。起こした回の id（tpm.launch）は出さない。字にも値を書く（Firefox は候補に値の代わりに字を出すため）。
    assert_eq!(
        datalist(&body),
        [
            (
                "tpm.key:t-23zs".to_owned(),
                "tpm.key:t-23zs（1 セッション）".to_owned()
            ),
            (
                "tpm.key:t-j4pp".to_owned(),
                "tpm.key:t-j4pp（1 セッション）".to_owned()
            ),
            (
                "tpm.key:t-j4pp.staff".to_owned(),
                "tpm.key:t-j4pp.staff（1 セッション）".to_owned()
            ),
        ]
    );
    assert!(!body.contains("tpm.launch"), "{body}");
    // 欄は候補を指し、空の 1 つだけ。
    assert_eq!(fields(&body), [""]);
    assert!(
        body.contains("<label><span data-i18n=\"usage.filters.otherLabel\">ほかのラベル</span> <input name=\"label\" value=\"\" list=\"label-choices\""),
        "{body}"
    );
    // 英語は、ブラウザーが同じ鍵と値で差し替える（数は count で言い分ける）。
    assert!(
        body.contains("data-i18n=\"usage.filters.choice\" data-i18n-options=\"{&#34;count&#34;:2,&#34;name&#34;:&#34;software-engineer&#34;}\""),
        "{body}"
    );
    assert!(
        body.contains(
            "data-i18n=\"usage.filters.choice\" data-i18n-options=\"{&#34;count&#34;:1,&#34;name&#34;:&#34;tpm.key:t-23zs&#34;}\""
        ),
        "{body}"
    );
    assert!(
        body.contains("<option value=\"\" data-i18n=\"filters.all\">すべて</option>"),
        "{body}"
    );
}

#[tokio::test]
async fn 候補は_表示と同じ期間で_ラベルの絞りを付けずに_listsessions_に_1_度聞く() {
    let app = sample().await;
    app.html(
        "/usage/?from=2026-11-22T10:30&to=2026-11-22T12:10&label=tpm.role:tpm&label=tpm.key:t-1",
    )
    .await;
    // castlist に聞くのは、使用量の行と候補の 2 つの道だけ。
    for seen in app.castlist.seen() {
        let path = seen
            .uri
            .split_once('?')
            .map_or(seen.uri.as_str(), |(p, _)| p);
        assert!(
            path == "/api/usage" || path == "/api/sessions",
            "{}",
            seen.uri
        );
    }
    let usage = asked(&app);
    let sessions = asked_at(&app, "/api/sessions");
    assert_eq!(sessions.len(), 1, "{sessions:?}");
    // 期間は、使用量の行を聞いた期間（時の境に揃えた物）と同じ。
    assert_eq!(all(&sessions[0], "activeFrom"), all(&usage[0], "from"));
    assert_eq!(all(&sessions[0], "activeTo"), all(&usage[0], "to"));
    assert_eq!(all(&sessions[0], "activeFrom"), ["2026-11-22T01:00:00Z"]);
    // 絞りは付けない（絞っても候補が減らない）。新しく登場したセッションから 1000 まで。
    assert!(all(&sessions[0], "label").is_empty(), "{sessions:?}");
    assert_eq!(all(&sessions[0], "maxResults"), ["1000"]);
    assert_eq!(all(&sessions[0], "sort"), ["entered"]);
    assert_eq!(all(&sessions[0], "order"), ["desc"]);
    // 使用量の行は、今までどおりラベルで絞る。
    assert_eq!(all(&usage[0], "label"), ["tpm.role:tpm", "tpm.key:t-1"]);
}

#[tokio::test]
async fn url_の初めの役割と課題を一覧で選び_残りは_url_の順に欄に出し_候補に無い値も残す() {
    let app = sample().await;
    let body = app
        .html("/usage/?from=2026-11-22T10:30&to=2026-11-22T12:10&label=tpm.key:t-1&label=tpm.subject:t-23zs&label=tpm.role:auditor&label=tpm.role:tpm")
        .await;
    let roles = select(&body, "role");
    assert_eq!(selected(&roles), Some("tpm.role:auditor".to_owned()));
    // 候補に無い今の値は、数を付けずに後ろに足す。
    assert_eq!(
        roles.last().map(|(v, t, _)| (v.as_str(), t.as_str())),
        Some(("tpm.role:auditor", "auditor"))
    );
    assert_eq!(
        selected(&select(&body, "subject")),
        Some("tpm.subject:t-23zs".to_owned())
    );
    assert_eq!(fields(&body), ["tpm.key:t-1", "tpm.role:tpm", ""]);
    // 送り直すと、同じ条件になる（一覧の値も欄の値も、名は label）。
    assert_eq!(
        all(&asked(&app)[0], "label"),
        [
            "tpm.key:t-1",
            "tpm.subject:t-23zs",
            "tpm.role:auditor",
            "tpm.role:tpm"
        ]
    );
}

#[tokio::test]
async fn 候補を引けなくても_使用量の画面は出し_一覧は今の値だけ() {
    let app = App::start_with(
        with_sessions_down(usage_routes(vec![usage_page(rows(), sessions(), None)])),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let (status, _, body) = app.send(get(&format!("{WINDOW}&label=tpm.role:tpm"))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("<section id=\"total\">"), "{body}");
    assert_eq!(
        texts(&select(&body, "role")),
        [("", "すべて"), ("tpm.role:tpm", "tpm")]
    );
    assert_eq!(texts(&select(&body, "subject")), [("", "すべて")]);
    assert!(datalist(&body).is_empty());
}

#[tokio::test]
async fn 候補の字は_html_で逃がす() {
    let app = App::start_with(
        with_sessions(
            usage_routes(vec![usage_page(rows(), sessions(), None)]),
            vec![session_row(
                SE1,
                "se.1",
                json!({"tpm.role": "<i>r</i>", "tpm.subject": "\"x\" & y", "a": "<b>"}),
            )],
        ),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let body = app.html(WINDOW).await;
    let page = common::without_i18n_scripts(&body);
    for raw in ["<script", "<i>", "<b>"] {
        assert!(!page.contains(raw), "{raw}: {body}");
    }
    assert!(
        body.contains("<option value=\"tpm.role:&#60;i&#62;r&#60;/i&#62;\""),
        "{body}"
    );
    assert!(
        body.contains("<option value=\"tpm.subject:&#34;x&#34; &#38; y\""),
        "{body}"
    );
    assert!(body.contains("<option value=\"a:&#60;b&#62;\""), "{body}");
}

#[tokio::test]
async fn 候補を引くのが遅くても_使用量の画面は待たせず_一覧は今の値だけ() {
    let app = App::start_with(
        with_sessions_slow(
            usage_routes(vec![usage_page(rows(), sessions(), None)]),
            active(),
            std::time::Duration::from_secs(3),
        ),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let started = std::time::Instant::now();
    let (status, _, body) = app.send(get(&format!("{WINDOW}&label=tpm.role:tpm"))).await;
    // 候補は 1 秒で切る（使用量の数は ListUsage だけで決まる）。
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("<section id=\"total\">"), "{body}");
    assert_eq!(
        texts(&select(&body, "role")),
        [("", "すべて"), ("tpm.role:tpm", "tpm")]
    );
    assert!(datalist(&body).is_empty());
}

// --- model と役割ごとの行列（t-dues） ---

/// 行列の見本の行: [`rows`] の se.2 の main の行だけを Fable にする（ほかは Opus）。額の計は $7.26 のまま。
fn model_rows() -> Vec<Value> {
    let mut rows = rows();
    rows[3]["model"] = json!("claude-fable-5-2");
    rows
}

/// [`active`] のセッションに、最新の effort を付けた物（se.1 は medium・se.2 は high・tpm.1 は medium。pm.1 は無し）。
fn active_efforts() -> Vec<Value> {
    let mut active = active();
    for (row, effort) in active.iter_mut().zip(["medium", "high", "medium"]) {
        row["model"] = json!("claude-opus-5-5");
        row["effort"] = json!(effort);
    }
    active
}

/// 表の行ごとの欄の字（`<td>`。`<br>` は空白にし、ほかの tag は外す）。`part` は `thead`・`tbody`・`tfoot`。
fn grid(section: &str, part: &str) -> Vec<Vec<String>> {
    let start = section
        .find(&format!("<{part}>"))
        .unwrap_or_else(|| panic!("{part} が無い: {section}"));
    let body = &section[start..start + section[start..].find(&format!("</{part}>")).unwrap()];
    body.split("<tr>")
        .skip(1)
        .map(|row| {
            row.split("<t")
                .skip(1)
                .filter(|cell| cell.starts_with('d') || cell.starts_with('h'))
                .map(|cell| {
                    let inner = &cell[cell.find('>').unwrap() + 1..];
                    let inner = &inner[..inner.find("</t").unwrap_or(inner.len())];
                    strip(&inner.replace("<br>", " "))
                })
                .collect()
        })
        .collect()
}

/// tag を外し、空白を 1 つにまとめる（字の実体参照は戻さない）。
fn strip(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 表の main の行ごとの、升の class（`heat-N` だけ。無ければ空の字）。
fn heats(section: &str) -> Vec<Vec<String>> {
    let start = section.find("<tbody>").unwrap();
    let body = &section[start..start + section[start..].find("</tbody>").unwrap()];
    body.split("<tr>")
        .skip(1)
        .map(|row| {
            row.split("<td class=\"num")
                .skip(1)
                .map(|cell| {
                    let class = &cell[..cell.find('"').unwrap()];
                    class
                        .split_whitespace()
                        .find(|c| c.starts_with("heat-"))
                        .unwrap_or("")
                        .to_owned()
                })
                .collect()
        })
        .collect()
}

async fn matrix_app(sessions_route: fn(axum::Router, Vec<Value>) -> axum::Router) -> App {
    App::start_with(
        sessions_route(
            usage_routes(vec![usage_page(model_rows(), sessions(), None)]),
            active_efforts(),
        ),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await
}

#[tokio::test]
async fn model_と役割ごとの行列は_役割と_agent_type_を行に_model_を額の大きい順の列に出す() {
    let app = matrix_app(with_sessions).await;
    let (status, _, body) = app.send(get(WINDOW)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // 節は「全体」と「役割ごと」の間。
    let at = |id: &str| body.find(&format!("<section id=\"{id}\">")).unwrap();
    assert!(
        at("total") < at("models") && at("models") < at("roles"),
        "{body}"
    );
    let models = section(&body, "models");
    assert!(models.contains(">model と役割ごと</h2>"), "{models}");
    assert_eq!(
        grid(models, "thead"),
        [[
            "役割・agent type",
            "claude-opus-5-5",
            "claude-fable-5-2",
            "計"
        ]]
    );
    // 上の組は役割ごとの表と同じ並び、effort はセッションの数の多い順（同じなら名の順）。下の組は agent type ごと。
    assert_eq!(
        grid(models, "tbody"),
        [
            vec![
                "software-engineer high（1 セッション）・medium（1 セッション）",
                "$2.00 5 リクエスト",
                "$2.00 5 リクエスト",
                "$4.00"
            ],
            vec![
                "technical-program-manager medium",
                "$3.00 1 リクエスト",
                "—",
                "$3.00"
            ],
            vec!["（無し）", "$0.01 1 リクエスト", "—", "$0.01"],
            vec!["subagent: Explore", "$0.25 4 リクエスト", "—", "$0.25"],
        ]
    );
    // 下の行: model ごとの計・全体の額に対する比・1 リクエストあたり（小数 3 桁）。
    assert_eq!(
        grid(models, "tfoot"),
        [
            ["計", "$5.26", "$2.00", "$7.26"],
            ["全体の額に対する比", "72.5%", "27.5%", "100.0%"],
            ["1 リクエストあたり", "$0.478", "$0.400", "$0.454"],
        ]
    );
    // 地の色: 全体の額 $7.26 に対して、10% 以上は 3・1% 以上は 2・それより下は 1。升の無い所は無し。
    assert_eq!(
        heats(models),
        [
            vec!["heat-3", "heat-3", ""],
            vec!["heat-3", "", ""],
            vec!["heat-1", "", ""],
            vec!["heat-2", "", ""],
        ]
    );
    // 升にマウスを重ねると 1 リクエストあたり（英語にも替わるよう、鍵と値を付ける）。
    assert!(
        models.contains(
            "title=\"1 リクエストあたり $0.400\" data-i18n-attr=\"title:usage.models.perRequest\""
        ),
        "{models}"
    );
    // 役割と agent type の名にマウスを重ねると、何をする物かの説明（t-3jkq）。英語にも替わるよう、鍵を付ける。
    // 説明を書いた名だけに点線の下線（class の about）。書いていない名は「説明はまだありません」だけで、下線は無い。
    // 名の無い行には付けない。
    assert!(
        models.contains(
            "<span class=\"chip role about\" title=\"課題 1 つを受け持ち、調べ・提案・計画・実装・試験をする。セッションがいちばん多く、長い文脈で実装と試験を回すので、額が大きくなりやすい。\" data-i18n-attr=\"title:usage.about.role.softwareEngineer\">software-engineer</span>"
        ),
        "{models}"
    );
    assert!(
        models.contains(
            "<span class=\"chip role\" title=\"説明はまだありません\" data-i18n-attr=\"title:usage.about.none\">technical-program-manager</span>"
        ),
        "{models}"
    );
    assert!(
        models.contains(
            " title=\"file や字を探して、在り処と抜き書きを返す、読むだけの subagent。探しを何度も繰り返すので、リクエストが多くなりやすい。\" data-i18n-attr=\"title:usage.about.helper.explore\">subagent: Explore</span>"
        ),
        "{models}"
    );
    assert!(
        models.contains("<span class=\"helper about\" data-i18n=\"usage.models.helper\""),
        "{models}"
    );
    assert!(
        models.contains("<span class=\"none\" data-i18n=\"usage.noName\">（無し）</span>"),
        "{models}"
    );
    // 役割ごとの表の名にも、同じ説明を付ける。
    let roles = section(&body, "roles");
    assert!(
        roles.contains(
            "<span class=\"chip role about\" title=\"課題 1 つを受け持ち、調べ・提案・計画・実装・試験をする。セッションがいちばん多く、長い文脈で実装と試験を回すので、額が大きくなりやすい。\" data-i18n-attr=\"title:usage.about.role.softwareEngineer\">software-engineer</span>"
        ),
        "{roles}"
    );
    // 凡例は、段の境の数を値で受ける。effort と subagent の model の注。
    assert!(models.contains("10% 以上"), "{models}");
    // 凡例は、名にマウスを重ねると説明が出ることも言う（t-3jkq）。
    assert!(
        models.contains("名にマウスを重ねると、何をする物かの説明を表示します。"),
        "{models}"
    );
    assert!(
        models.contains(
            "役割の行の下の effort は、その役割の main の API リクエストだけで、使用量の行に記録された値を先に使い、行に値が無い時だけセッションの今の値（最新）で補って数えます。"
        ),
        "{models}"
    );
    assert!(models.contains("main の model を受け継ぐ物"), "{models}");
    assert!(!models.contains("引けませんでした"), "{models}");
    // 凡例の色見本は、濃い順に 3 つ（段の境の数を値で）。
    assert!(
        models.contains(
            "<span class=\"swatch heat-3\"></span><span data-i18n=\"usage.models.key.high\""
        ),
        "{models}"
    );
    assert!(models.contains(">濃い: 10% 以上</span>"), "{models}");
    // 色は class で付け、inline の style は使わない。
    assert!(!models.contains("style="), "{models}");
}

#[tokio::test]
async fn effort_を引けなければ_effort_を出さず注を書き_ほかの数は出す() {
    let app = App::start_with(
        with_sessions_slow(
            usage_routes(vec![usage_page(model_rows(), sessions(), None)]),
            active_efforts(),
            std::time::Duration::from_secs(3),
        ),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let (status, _, body) = app.send(get(WINDOW)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let models = section(&body, "models");
    assert_eq!(
        grid(models, "tbody")[0],
        [
            "software-engineer",
            "$2.00 5 リクエスト",
            "$2.00 5 リクエスト",
            "$4.00"
        ]
    );
    assert!(
        models.contains("セッションの最新の effort を引けませんでした。行に effort の記録の無いリクエストは、最新の値で補っていません"),
        "{models}"
    );
}

#[tokio::test]
async fn 候補を引けなくても_行に記録された_effort_は役割の行に出す() {
    let mut rows = model_rows();
    // se.1 の main の 2 行だけに effort。se.2 の main は記録なし（最新の値で補えないので数えず、
    // 分からないセッションがあるので数を付ける）。
    for row in &mut rows[..2] {
        row["effort"] = json!("high");
    }
    let app = App::start_with(
        with_sessions_slow(
            usage_routes(vec![usage_page(rows, sessions(), None)]),
            active_efforts(),
            std::time::Duration::from_secs(3),
        ),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let (status, _, body) = app.send(get(WINDOW)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let models = section(&body, "models");
    assert_eq!(
        grid(models, "tbody")[0][0],
        "software-engineer high（1 セッション）"
    );
    assert!(
        models.contains("セッションの最新の effort を引けませんでした"),
        "{models}"
    );
}

#[tokio::test]
async fn セッションが_1_頁の上限を越えたら_effort_は新しく登場したセッションの分だけと書く() {
    let app = matrix_app(with_sessions_more).await;
    let (status, _, body) = app.send(get(WINDOW)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let models = section(&body, "models");
    // 引けた分の effort は出す。
    assert_eq!(
        grid(models, "tbody")[1][0],
        "technical-program-manager medium"
    );
    assert!(
        models.contains("行に effort の記録の無いリクエストを最新の値で補ったのは、新しく登場した 1,000 セッションの分だけです"),
        "{models}"
    );
}

#[tokio::test]
async fn 行が無ければ_行列の節も出さない() {
    let app = start(vec![usage_page(vec![], vec![], None)]).await;
    let (status, _, body) = app.send(get(WINDOW)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(!body.contains("<section id=\"models\">"), "{body}");
}

#[tokio::test]
async fn effort_の分からないセッションがあれば_1_種類でもセッションの数を添える() {
    // se.2 の effort を消す: software-engineer の行の 2 セッションのうち、分かるのは se.1（medium）だけ。
    let mut active = active_efforts();
    active[1].as_object_mut().unwrap().remove("effort");
    let app = App::start_with(
        with_sessions(
            usage_routes(vec![usage_page(model_rows(), sessions(), None)]),
            active,
        ),
        common::pagetray_routes(),
        callboard::Config::default(),
    )
    .await;
    let (status, _, body) = app.send(get(WINDOW)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = grid(section(&body, "models"), "tbody");
    assert_eq!(rows[0][0], "software-engineer medium（1 セッション）");
    // セッションがみな分かる行は、名だけ。
    assert_eq!(rows[1][0], "technical-program-manager medium");
}

// --- CLI の絞りと effort ごと（castlist 6.1.0 の欄。AI-82） ---

/// [`sessions`] に CLI を付けた物（se.1・tpm.1 は claude、se.2 は codex、pm.1 は分からない）。
fn sessions_with_cli() -> Vec<Value> {
    let mut sessions = sessions();
    for (row, cli) in sessions.iter_mut().zip(["claude", "codex", "claude"]) {
        row["cli"] = json!(cli);
    }
    sessions
}

/// [`rows`] に effort を付けた物（se.1 の 3 行は high、se.2 は medium、tpm.1 と pm.1 は記録なし）。
fn rows_with_effort() -> Vec<Value> {
    let mut rows = rows();
    for (row, effort) in rows.iter_mut().zip(["high", "high", "high", "medium"]) {
        row["effort"] = json!(effort);
    }
    rows
}

async fn cli_app() -> App {
    start(vec![usage_page(
        rows_with_effort(),
        sessions_with_cli(),
        None,
    )])
    .await
}

/// effort ごとの表の、名の行の数の欄（左から。名は `<code>` か「記録なし」）。
fn effort_cells(section: &str, name: &str) -> Vec<String> {
    let at = section
        .find(name)
        .unwrap_or_else(|| panic!("{name} の行が無い: {section}"));
    let start = section[..at].rfind("<tr>").unwrap();
    let row = &section[start..start + section[start..].find("</tr>").unwrap()];
    row.split("<td class=\"num\">")
        .skip(1)
        .map(|cell| common::unwrap_text(&cell[..cell.find("</td>").unwrap()]).to_owned())
        .collect()
}

#[tokio::test]
async fn cli_は使用量の答えのセッションから_名の順の一覧で選び_分からない行の数を絞りの下に出す() {
    let app = cli_app().await;
    let body = app.html(WINDOW).await;
    let clis = select(&body, "cli");
    assert_eq!(
        texts(&clis),
        [
            ("", "すべて"),
            ("claude", "claude（2 セッション）"),
            ("codex", "codex（1 セッション）"),
        ]
    );
    assert_eq!(selected(&clis), None);
    // pm.1 の行（u-6）は CLI が分からない。「すべて」の数は、絞らない時と同じ。
    assert!(
        body.contains(">CLI の分からない行 1（「すべて」にだけ入っています）</p>"),
        "{body}"
    );
    assert_eq!(fact(&body, "セッション"), "4");
    assert_eq!(fact(&body, "額"), "$7.26");
}

#[tokio::test]
async fn cli_で絞ると_その_cli_のセッションの行だけを数え_castlist_には送らない() {
    let app = cli_app().await;
    let claude = app.html(&format!("{WINDOW}&cli=claude")).await;
    // se.1（$2.25）と tpm.1（$3.00）。
    assert_eq!(fact(&claude, "セッション"), "2");
    assert_eq!(fact(&claude, "額"), "$5.25");
    assert_eq!(selected(&select(&claude, "cli")).as_deref(), Some("claude"));
    let codex = app.html(&format!("{WINDOW}&cli=codex")).await;
    // se.2（$2.00）。2 つと分からない行（$0.01）を足すと、「すべて」の $7.26 に合う。
    assert_eq!(fact(&codex, "セッション"), "1");
    assert_eq!(fact(&codex, "額"), "$2.00");
    // 分からない行の数は、選んだ時も「すべて」の数を出す。
    assert!(
        codex.contains(">CLI の分からない行 1（「すべて」にだけ入っています）</p>"),
        "{codex}"
    );
    // castlist には cli を送らない（絞りは callboard の側）。
    for asked in asked(&app) {
        assert!(all(&asked, "cli").is_empty(), "{asked:?}");
    }
    // 行に出てこない名を選ぶと、表は出さず、一覧には名だけで残す。
    let other = app.html(&format!("{WINDOW}&cli=other")).await;
    assert!(!other.contains("<section id=\"total\">"), "{other}");
    assert_eq!(selected(&select(&other, "cli")).as_deref(), Some("other"));
}

#[tokio::test]
async fn cli_の分からない行が無ければ_絞りの下に注を出さない() {
    let mut sessions = sessions_with_cli();
    sessions[3]["cli"] = json!("claude");
    let app = start(vec![usage_page(rows_with_effort(), sessions, None)]).await;
    let body = app.html(WINDOW).await;
    assert!(!body.contains("cli-unknown"), "{body}");
}

#[tokio::test]
async fn effort_ごとの表は_行の値で数え_無い行は記録なしにして_額の大きい順に出す() {
    let app = cli_app().await;
    let body = app.html(WINDOW).await;
    let efforts = section(&body, "efforts");
    assert!(
        efforts.contains("<h2 data-i18n=\"usage.efforts.heading\">effort ごと</h2>"),
        "{efforts}"
    );
    // 記録なし（tpm.1 と pm.1。$3.01）・high（se.1。main と subagent で 9 リクエスト・$2.25）・medium（se.2）の順。
    let at = |name: &str| {
        efforts
            .find(name)
            .unwrap_or_else(|| panic!("{name}: {efforts}"))
    };
    assert!(
        at(">記録なし</span>") < at("<code>high</code>"),
        "{efforts}"
    );
    assert!(
        at("<code>high</code>") < at("<code>medium</code>"),
        "{efforts}"
    );
    assert_eq!(
        effort_cells(efforts, ">記録なし</span>"),
        ["2", "2", "0k", "0k", "$3.01", "41.5%", "$1.505"]
    );
    assert_eq!(
        effort_cells(efforts, "<code>high</code>"),
        ["1", "9", "0k", "0k", "$2.25", "31.0%", "$0.250"]
    );
    assert_eq!(
        effort_cells(efforts, "<code>medium</code>"),
        ["1", "5", "0k", "0k", "$2.00", "27.5%", "$0.400"]
    );
    // CLI で絞ると、effort の表も絞った行で数える。
    let codex = app.html(&format!("{WINDOW}&cli=codex")).await;
    let efforts = section(&codex, "efforts");
    assert!(!efforts.contains("<code>high</code>"), "{efforts}");
    assert!(!efforts.contains("記録なし</span></td>"), "{efforts}");
}

#[tokio::test]
async fn effort_ごとの表は_トークンを足し_回数と額が同じ_codex_の行もトークンで比べられる() {
    // se.2（codex）の 3 行: 回数はどれも 3・額は 0（gpt-* は値段の表に無い）で、トークンだけが違う。
    let codex = |id: &str, effort: Option<&str>, input: i64, output: i64| {
        let mut row = usage_row(
            id,
            SE2,
            None,
            "2026-11-22T02:10:00Z",
            json!({"apiRequestCount": 3, "costMicroUsd": 0, "totalInputTokens": input, "outputTokens": output,
                   "buckets": usage_buckets(&[(0, 3, 0)])}),
        );
        row["model"] = json!("gpt-6.3-astra");
        if let Some(effort) = effort {
            row["effort"] = json!(effort);
        }
        row
    };
    let mut rows = rows_with_effort();
    rows.retain(|row| row["sessionId"] != json!(SE2));
    rows.extend([
        codex("c-1", Some("high"), 350_000, 10_000),
        codex("c-2", Some("medium"), 120_000, 2_000),
        codex("c-3", None, 10_000, 500),
    ]);
    let app = start(vec![usage_page(rows, sessions_with_cli(), None)]).await;
    let body = app.html(&format!("{WINDOW}&cli=codex")).await;
    let efforts = section(&body, "efforts");
    // 額が同じ（0）なので名の順、「記録なし」は後ろ。額の比は、全体が 0 なので「—」。
    let at = |name: &str| {
        efforts
            .find(name)
            .unwrap_or_else(|| panic!("{name}: {efforts}"))
    };
    assert!(
        at("<code>high</code>") < at("<code>medium</code>"),
        "{efforts}"
    );
    assert!(
        at("<code>medium</code>") < at(">記録なし</span>"),
        "{efforts}"
    );
    assert_eq!(
        effort_cells(efforts, "<code>high</code>"),
        [
            "1",
            "3",
            "350k",
            "10k",
            "$0.00",
            "<span class=\"none\">—</span>",
            "$0.000"
        ]
    );
    assert_eq!(
        effort_cells(efforts, "<code>medium</code>"),
        [
            "1",
            "3",
            "120k",
            "2k",
            "$0.00",
            "<span class=\"none\">—</span>",
            "$0.000"
        ]
    );
    assert_eq!(
        effort_cells(efforts, ">記録なし</span>"),
        [
            "1",
            "3",
            "10k",
            "1k",
            "$0.00",
            "<span class=\"none\">—</span>",
            "$0.000"
        ]
    );
    // 全体の数（総和）: 3 つの行を足した 9 リクエスト・$0.00。
    assert_eq!(fact(&body, "セッション"), "1");
    assert_eq!(fact(&body, "額"), "$0.00");
}

#[tokio::test]
async fn cli_の絞りは_使用量が何頁に渡っても_候補が_1_000_件で切れても_引けなくても_同じ数を出す() {
    let rows = rows_with_effort();
    let sessions = sessions_with_cli();
    // 使用量は 3 頁（se.1 の行とセッションは、頁をまたいで 2 度出る）。
    let pages = vec![
        usage_page(rows[..2].to_vec(), sessions[..1].to_vec(), Some("p1")),
        usage_page(rows[2..4].to_vec(), sessions[..2].to_vec(), Some("p2")),
        usage_page(rows[4..].to_vec(), sessions[2..].to_vec(), None),
    ];
    let config = || callboard::Config::default();
    let apps = [
        App::start_with(
            with_sessions(usage_routes(pages.clone()), active()),
            common::pagetray_routes(),
            config(),
        )
        .await,
        // 候補の ListSessions が 1,000 件を越えて切れた（次の頁の印が残る）。
        App::start_with(
            with_sessions_more(usage_routes(pages.clone()), active()[..1].to_vec()),
            common::pagetray_routes(),
            config(),
        )
        .await,
        // 候補を引けない。
        App::start_with(
            with_sessions_down(usage_routes(pages.clone())),
            common::pagetray_routes(),
            config(),
        )
        .await,
    ];
    for app in &apps {
        let all = app.html(WINDOW).await;
        assert_eq!(fact(&all, "セッション"), "4");
        assert_eq!(fact(&all, "額"), "$7.26");
        assert_eq!(
            texts(&select(&all, "cli")),
            [
                ("", "すべて"),
                ("claude", "claude（2 セッション）"),
                ("codex", "codex（1 セッション）"),
            ]
        );
        assert!(
            all.contains(">CLI の分からない行 1（「すべて」にだけ入っています）</p>"),
            "{all}"
        );
        let claude = app.html(&format!("{WINDOW}&cli=claude")).await;
        assert_eq!(fact(&claude, "額"), "$5.25");
        let codex = app.html(&format!("{WINDOW}&cli=codex")).await;
        assert_eq!(fact(&codex, "額"), "$2.00");
    }
}
