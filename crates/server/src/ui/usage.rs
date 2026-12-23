//! 使用量（`GET /usage/`）: セッションごとのトークンの数と額を、全体・model と役割ごと・役割ごと・課題ごとの表で出す。
//! 相関図の額とセッションのパネルの節「使用量」（total input tokens の段々の線の図。座標は [`super::usage_chart`]）も、ここの決め方（期間・数の字）を使う。
//!
//! castlist の API の `ListUsage`（castlist 2.1.0 から。セッション 1 人の、同じ種類の API リクエストのまとめの行。区間は UTC の時の内で、長さは送り手が
//! 決める: roster は UTC の 10 分の枠ごと。roster の PR #302 より前の行は 1 時間の枠ごと）を、
//! 期間の内でみな引き、まとめる計算（[`super::usage_summary`]。外に触らない純な計算）で数を出す。script は使わない。
//!
//! - 期間（`from`・`to`）は、時の境に揃えてから castlist に送る（始めは時の初めに切り下げ、終わりは時の境に切り上げる）。
//!   行が期間に入るかは、行の終わりの時刻で決まるので、時の途中で切ると、端の 1 時間の行が欠けたり余ったりする。
//!   日本時間（UTC+9）と UTC は、時の境が同じ。送った期間を、画面に出す。
//! - まとめる計算と HTML を組むのは、タイムラインと同じく `spawn_blocking` の糸で行う（行は 5 万まで在りうる）。
use std::sync::Arc;

use askama::Template;
use aws_smithy_types::DateTime;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::i18n::{Text, filters};
use super::params::{self, PageError, Pairs, Params, bad_request};
use super::ticks;
use super::time::{OFFSET, Time, local, stamp, time};
use super::usage_chart::{self as chart, Axis};
use super::usage_labels::{self as labels, Choice, Choices, Picked};
use super::usage_summary::{self as summary, BUCKET_WIDTH, HEAT, Matrix, OVER_BUCKET, Summary};
use super::{CSS_HREF, NavAt, Screen, error_page, render};
use crate::App;
use crate::upstream::Failure;
use crate::upstream::castlist::{Cut, SessionSearch, SessionUsage, UsageAnswer, UsageSearch};

/// 使用量の道。
pub const PATH: &str = "/usage/";

/// 引数の名。`label` は何度でも。
const USAGE_PARAMS: &[&str] = &["label", "cli", "from", "to"];

/// 期間の欄の引数の名と、画面の見出しの字の鍵（読めない値の 400 の画面に書く）。
const PERIOD: [&str; 2] = ["from", "to"];
const PERIOD_FIELDS: [(&str, &str); 2] =
    [("from", "usage.filters.from"), ("to", "usage.filters.to")];

/// 期間が無い時の長さ（直近の日数）と、castlist が受ける期間の上限（日数）。
const DEFAULT_DAYS: i64 = 7;
pub(super) const MAX_DAYS: i64 = 31;

/// 時の初めに切り下げる。
fn floor_hour(t: OffsetDateTime) -> OffsetDateTime {
    let seconds = t.unix_timestamp();
    OffsetDateTime::from_unix_timestamp(seconds - seconds.rem_euclid(3600)).unwrap_or(t)
}

/// 時の境に切り上げる（ちょうどの時は、そのまま）。
fn ceil_hour(t: OffsetDateTime) -> OffsetDateTime {
    let floor = floor_hour(t);
    if floor == t {
        t
    } else {
        floor + time::Duration::HOUR
    }
}

/// 期間を castlist に送れない訳。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Misfit {
    /// 終わりが始めより後でない。
    NotAfter,
    /// 揃えた後で [`MAX_DAYS`] 日を越える。
    TooLong,
    /// 終わりを打たずに、始めだけを先の時刻にした。
    StartsLater,
}

/// castlist に送る期間（時の境に揃えた始めと終わり）。終わりが無ければ今まで、始めが無ければ、揃えた終わりの
/// [`DEFAULT_DAYS`] 日前から（どちらも無ければ、直近 [`DEFAULT_DAYS`] 日）。相関図の額も、この決め方で図の期間を揃える。
pub(super) fn align(
    from: Option<OffsetDateTime>,
    to: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> Result<(OffsetDateTime, OffsetDateTime), Misfit> {
    let end = to.unwrap_or(now);
    // 終わりを打たずに、始めだけを先の時刻にした時は、打っていない「期間（まで）」の名を出さない。
    if to.is_none() && from.is_some_and(|from| from >= now) {
        return Err(Misfit::StartsLater);
    }
    let to = ceil_hour(end);
    // 始めが無ければ、揃えた終わりから、ちょうど DEFAULT_DAYS 日前。
    let start = from.unwrap_or(to - time::Duration::days(DEFAULT_DAYS));
    if end <= start {
        return Err(Misfit::NotAfter);
    }
    let from = floor_hour(start);
    if to - from > time::Duration::days(MAX_DAYS) {
        return Err(Misfit::TooLong);
    }
    Ok((from, to))
}

/// 使用量の画面の期間（[`align`]）。送れない期間は 400。
fn window(
    from: Option<OffsetDateTime>,
    to: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> Result<(OffsetDateTime, OffsetDateTime), PageError> {
    align(from, to, now).map_err(|misfit| match misfit {
        Misfit::NotAfter => bad_request(Text::new("usage.errors.notAfter")),
        Misfit::TooLong => {
            bad_request(Text::new("usage.errors.tooLong").with_num("days", MAX_DAYS))
        }
        // 打っていない「期間（まで）」の名を出さない。
        Misfit::StartsLater => bad_request(Text::new("usage.errors.startsLater")),
    })
}

/// 直近 [`MAX_DAYS`] 日（今を時の境に切り上げた時刻まで。セッションの頁の節「使用量」）。
pub(super) fn recent(now: OffsetDateTime) -> (OffsetDateTime, OffsetDateTime) {
    let to = ceil_hour(now);
    (to - time::Duration::days(MAX_DAYS), to)
}

/// 絞りの候補を作るセッションの条件: 期間に稼働したセッションを、新しく登場した順に 1 頁（[`CANDIDATE_LIMIT`] まで）。ラベルの絞りは付けない。
fn candidates((from, to): (OffsetDateTime, OffsetDateTime)) -> SessionSearch {
    SessionSearch {
        active_from: Some(DateTime::from_secs(from.unix_timestamp())),
        active_to: Some(DateTime::from_secs(to.unix_timestamp())),
        sort: "entered".to_owned(),
        order: "desc".to_owned(),
        limit: Some(CANDIDATE_LIMIT),
        ..SessionSearch::default()
    }
}

/// 絞りの候補を作るセッションの数の上限（castlist の 1 頁の上限）。越えた分の、古く登場したセッションのラベルは候補に出ない（log に 1 行）。
const CANDIDATE_LIMIT: i32 = 1000;

/// 絞りの候補を待つ長さ。候補は飾りで、使用量の数は ListUsage だけで決まるので、短く切る。
const CANDIDATE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(1);

/// 揃えた期間の、castlist への条件。
pub(super) fn search(
    (from, to): (OffsetDateTime, OffsetDateTime),
    labels: Vec<String>,
    session_id: Option<String>,
) -> UsageSearch {
    UsageSearch {
        from: DateTime::from_secs(from.unix_timestamp()),
        to: DateTime::from_secs(to.unix_timestamp()),
        labels,
        session_id,
    }
}

/// 途中で止めたか（行が多すぎた・時間内に読み切れなかった）。
pub(super) fn cut(answer: &UsageAnswer) -> bool {
    answer.truncated.is_some()
}

/// 数を読めなかった訳（相関図の額の注とセッションのパネルの節に、頁を落とさずに書く）。
pub(super) fn unreadable(failure: Failure) -> Text {
    match failure {
        Failure::Rejected(message) => Text::new("errors.rejected")
            .with("service", "castlist")
            .with("detail", message),
        // この操作に名指す物は無いので、古い castlist の 404 と同じ。
        Failure::NotFound => Text::new("upstream.returned").with_num("status", 404),
        Failure::Unavailable(why) => why,
    }
}

/// 窓の使用量の行か、出せない訳（相関図の帯の太さと額）。
pub(super) enum Read {
    Rows(Vec<summary::Row>),
    /// 途中で止まった（行が多すぎた・時間内に読み切れなかった）。そこまでの行は使わない（額が欠ける）。
    Cut(Cut),
    Unreadable(Text),
}

/// 揃えた期間（[`align`]）の使用量の行を読む（ListUsage を 1 度。頁はみな引く）。待つ長さは、castlist の口の期限のまま。
pub(super) async fn read(
    app: &App,
    window: (OffsetDateTime, OffsetDateTime),
    labels: Vec<String>,
) -> Read {
    match app.castlist.usage(&search(window, labels, None)).await {
        Ok(answer) => match answer.truncated {
            Some(cut) => Read::Cut(cut),
            None => Read::Rows(rows_of(answer.rows)),
        },
        Err(e) => Read::Unreadable(unreadable(e)),
    }
}

// --- 数の字 ---

/// 数を 3 桁ごとに区切る（`12,345`）。
pub(super) fn count(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    if n < 0 {
        out.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 額（100 万分の 1 ドル）を、ドルの小数 2 桁にする（`$1,234.56`。四捨五入）。
pub(super) fn dollars(micro: i64) -> String {
    let cents = micro.max(0).saturating_add(5_000) / 10_000;
    format!("${}.{:02}", count(cents / 100), cents % 100)
}

/// 1 リクエストあたりの額を、ドルの小数 3 桁にする（`$0.093`。四捨五入）。リクエストが無ければ無い。
fn per_request(micro: i64, api_request_count: i64) -> Option<String> {
    if api_request_count <= 0 {
        return None;
    }
    let api_request_count = i128::from(api_request_count);
    let mills = (i128::from(micro.max(0)) + api_request_count * 500) / (api_request_count * 1_000);
    let mills = i64::try_from(mills).unwrap_or(i64::MAX);
    Some(format!("${}.{:03}", count(mills / 1_000), mills % 1_000))
}

/// 比を % の小数 1 桁にする（`12.5%`。四捨五入）。元が 0 なら無い。
fn percent(part: i64, whole: i64) -> Option<String> {
    if whole <= 0 {
        return None;
    }
    let tenths = (i128::from(part.max(0)) * 2_000 + i128::from(whole)) / (i128::from(whole) * 2);
    Some(format!("{}.{}%", tenths / 10, tenths % 10))
}

/// トークンの数を千（k）の単位にする（`225k`・`1,000k`。千に四捨五入し、3 桁ごとに `,`）。どの言語でも同じ形（日本語の画面でも
/// 「万」を使わない。Product Manager の言葉。t-rhtq）。値は数の部分だけ（`k`）で、形（「{{k}}k」）は訳の file の `common.tokens`。
pub(super) fn kilo(tokens: i64) -> Text {
    let k = tokens.max(0).saturating_add(500) / 1_000;
    Text::new("common.tokens").with("k", count(k))
}

/// 段の下の端を、「225k〜」の形にする。
fn from_kilo(tokens: i64) -> Text {
    Text::new("common.tokensFrom").with_text("low", &kilo(tokens))
}

/// 最大の total input tokens。main の API リクエストが無ければ（0 なら）無い。
pub(super) fn longest(tokens: i64) -> Option<Text> {
    (tokens > 0).then(|| kilo(tokens))
}

// --- 画面に出す形 ---

/// 全体の数。
struct TotalView {
    sessions: String,
    api_request_count: String,
    cost: String,
    /// 1 リクエストあたりの額（main と subagent の額 ÷ リクエストの数。リクエストが無ければ無い）。
    per_request: Option<String>,
    helper_requests: String,
    helper_cost: String,
    /// subagent の額の、全体の額に対する比。
    helper_share: Option<String>,
}

/// 役割ごとの表の行。無い値（main の API リクエストが無い時の、total input tokens の数）は「—」。
struct RoleView {
    /// 名にマウスを重ねた時の説明（名が無ければ無い）。
    about: Option<Text>,
    /// 説明を書いた名か（点線の下線を引く）。
    described: bool,
    name: Option<String>,
    sessions: String,
    api_request_count: String,
    cost: String,
    /// main の額の、全体の額に対する比。
    share: Option<String>,
    /// 1 リクエストあたりの額（main の額 ÷ main の API リクエスト。main の API リクエストが無ければ無い）。
    per_request: Option<String>,
    median: Option<Text>,
    p90: Option<Text>,
    peak_total_input_tokens: Option<Text>,
    /// 200k 以上の段のリクエストの数と額、と、その割合（分母は段を持つ main の API リクエストと額）。段を持つ main の API リクエストが無ければ、みな無い。
    over_requests: Option<String>,
    over_requests_share: Option<String>,
    over_cost: Option<String>,
    over_cost_share: Option<String>,
    helper_cost: String,
}

/// 課題ごとの表の行。
struct SubjectView {
    name: Option<String>,
    sessions: String,
    api_request_count: String,
    cost: String,
    /// 1 リクエストあたりの額（main と subagent の額 ÷ リクエストの数）。
    per_request: Option<String>,
    peak_total_input_tokens: Option<Text>,
}

/// 行列の升 1 つ。
struct CellView {
    cost: String,
    /// 「5 リクエスト」。
    api_request_count: Text,
    /// 地の色の class（`heat-1`〜`heat-3`。額が 0 なら空）。
    heat: &'static str,
    /// マウスを重ねた時の 1 リクエストあたりの額。
    per_request: Text,
}

/// 役割の名（castlist のセッションのラベル `tpm.role`）と、その説明の鍵（t-3jkq）。役割を足したら、ここと訳の file（ja・en）に足す。
const ROLE_ABOUT: &[(&str, &str)] = &[
    ("tpm", "usage.about.role.tpm"),
    ("software-engineer", "usage.about.role.softwareEngineer"),
    ("staff-engineer", "usage.about.role.staffEngineer"),
    ("tech-lead", "usage.about.role.techLead"),
    ("devops-engineer", "usage.about.role.devopsEngineer"),
    ("sustaining-engineer", "usage.about.role.sustainingEngineer"),
    ("auditor", "usage.about.role.auditor"),
];

/// agent type の名（castlist の行の `agent`）と、その説明の鍵（t-3jkq）。
const HELPER_ABOUT: &[(&str, &str)] = &[
    ("general-purpose", "usage.about.helper.generalPurpose"),
    ("Explore", "usage.about.helper.explore"),
    ("Plan", "usage.about.helper.plan"),
    ("web-fetch", "usage.about.helper.webFetch"),
    ("claude-code-guide", "usage.about.helper.claudeCodeGuide"),
    ("statusline-setup", "usage.about.helper.statuslineSetup"),
    ("audit-reader", "usage.about.helper.auditReader"),
    ("figure-fixer", "usage.about.helper.figureFixer"),
];

/// 役割（`helper` が false）か agent type（true）の名の説明。名にマウスを重ねると出す（`title`）。
/// 書いていない名は「説明はまだありません」。
fn about(name: &str, helper: bool) -> Text {
    let table = if helper { HELPER_ABOUT } else { ROLE_ABOUT };
    let key = table
        .iter()
        .find(|(n, _)| *n == name)
        .map_or("usage.about.none", |(_, key)| key);
    Text::new(key)
}

/// 説明を書いた名か（[`about`] が「説明はまだありません」でない）。
fn described(name: &str, helper: bool) -> bool {
    about(name, helper).key() != "usage.about.none"
}

/// 行列の行。上の組は役割（`role`。ラベルが無ければ無い）、下の組は subagent（`helper` に「subagent: 種類」）。
struct MatrixRowView {
    /// 名にマウスを重ねた時の説明（名が無ければ無い）。
    about: Option<Text>,
    /// 説明を書いた名か（点線の下線を引く。書いていない名は「説明はまだありません」だけ）。
    described: bool,
    helper: Option<Text>,
    role: Option<String>,
    /// 行の main の API リクエストの effort（行の値を先に、無い行だけセッションの最新の値で補う。1 種類なら名だけ、2 種類以上なら「medium（76 セッション）」の形を、セッションの多い順に）。
    efforts: Vec<Text>,
    cells: Vec<Option<CellView>>,
    total: String,
}

/// 行列の下の行の、列ごとの値（最後は計の列）。
struct FootView {
    costs: Vec<String>,
    shares: Vec<Option<String>>,
    per_requests: Vec<Option<String>>,
}

/// model と役割ごとの行列。
struct MatrixView {
    models: Vec<String>,
    rows: Vec<MatrixRowView>,
    foot: FootView,
    /// 地の色の凡例（段の境の数を値で）と、段ごとの色見本の字（濃い順）。
    legend: Text,
    keys: Vec<(&'static str, Text)>,
    /// 補いに使うセッションの最新の effort を、引けなかった・一部だけ引けた時の注（行に記録された effort は、どちらでも出す）。
    effort_note: Option<Text>,
}

/// セッションの最新の effort を引けたか（絞りの候補と同じ `ListSessions` の答えから）。
pub(super) enum Efforts {
    /// 引けた。`partial` は、セッションが 1 頁の上限を越え、新しく登場したセッションの分だけの時。
    Read {
        efforts: std::collections::HashMap<String, String>,
        partial: bool,
    },
    /// 引けなかった（断られた・時間内に来なかった）。
    Unread,
}

fn matrix(matrix: Matrix, efforts: &Efforts) -> MatrixView {
    let whole = matrix.total.cost;
    let cell = |c: summary::Cell| CellView {
        cost: dollars(c.cost),
        api_request_count: Text::new("usage.models.apiRequestCount")
            .with("apiRequestCount", count(c.api_request_count))
            .with_num("count", c.api_request_count),
        heat: match summary::heat(c.cost, whole) {
            Some(3) => "heat-3",
            Some(2) => "heat-2",
            Some(_) => "heat-1",
            None => "",
        },
        per_request: Text::new("usage.models.perRequest").with(
            "cost",
            per_request(c.cost, c.api_request_count).unwrap_or_else(|| "—".to_owned()),
        ),
    };
    let row = |r: summary::MatrixRow, helper: bool| MatrixRowView {
        // 1 種類で、行のセッションがみな数えられた時だけ名だけにする（effort の分からないセッションがあれば、数を添える）。
        efforts: match r.efforts.as_slice() {
            [(effort, n)] if *n == r.sessions => vec![Text::plain(effort.clone())],
            many => many
                .iter()
                .map(|(effort, n)| {
                    Text::new("usage.models.effortSessions")
                        .with("effort", effort)
                        .with_num("count", *n)
                })
                .collect(),
        },
        about: r.name.as_deref().map(|name| about(name, helper)),
        described: r
            .name
            .as_deref()
            .is_some_and(|name| described(name, helper)),
        helper: helper.then(|| {
            Text::new("usage.models.helper").with("name", r.name.as_deref().unwrap_or_default())
        }),
        role: if helper { None } else { r.name },
        cells: r.cells.into_iter().map(|c| c.map(cell)).collect(),
        total: dollars(r.total.cost),
    };
    let columns: Vec<summary::Cell> = matrix
        .models
        .iter()
        .map(|(_, c)| *c)
        .chain([matrix.total])
        .collect();
    MatrixView {
        foot: FootView {
            costs: columns.iter().map(|c| dollars(c.cost)).collect(),
            shares: columns.iter().map(|c| percent(c.cost, whole)).collect(),
            per_requests: columns
                .iter()
                .map(|c| per_request(c.cost, c.api_request_count))
                .collect(),
        },
        models: matrix.models.into_iter().map(|(m, _)| m).collect(),
        rows: matrix
            .roles
            .into_iter()
            .map(|r| row(r, false))
            .chain(matrix.helpers.into_iter().map(|r| row(r, true)))
            .collect(),
        legend: Text::new("usage.models.legend")
            .with_num("high", HEAT[0])
            .with_num("low", HEAT[1]),
        keys: vec![
            (
                "heat-3",
                Text::new("usage.models.key.high").with_num("high", HEAT[0]),
            ),
            (
                "heat-2",
                Text::new("usage.models.key.mid")
                    .with_num("high", HEAT[0])
                    .with_num("low", HEAT[1]),
            ),
            (
                "heat-1",
                Text::new("usage.models.key.low").with_num("low", HEAT[1]),
            ),
        ],
        effort_note: match efforts {
            Efforts::Read { partial: false, .. } => None,
            Efforts::Read { partial: true, .. } => Some(
                Text::new("usage.models.effortPartial")
                    .with("sessions", count(i64::from(CANDIDATE_LIMIT))),
            ),
            Efforts::Unread => Some(Text::new("usage.models.effortUnread")),
        },
    }
}

/// effort ごとの表の行（行の値で数える。行に effort が無ければ `name` が無く、「記録なし」と出す）。
struct EffortView {
    name: Option<String>,
    sessions: String,
    api_request_count: String,
    /// total input tokens の和と、出力のトークンの和（千の単位）。
    total_input_tokens: Text,
    output_tokens: Text,
    cost: String,
    share: Option<String>,
    per_request: Option<String>,
}

struct Tables {
    total: TotalView,
    matrix: MatrixView,
    efforts: Vec<EffortView>,
    roles: Vec<RoleView>,
    subjects: Vec<SubjectView>,
}

fn tables(summary: Summary, matrix: MatrixView, efforts: Vec<summary::EffortLine>) -> Tables {
    let whole = summary.total.cost;
    let sessions = |n: usize| count(i64::try_from(n).unwrap_or(i64::MAX));
    Tables {
        total: TotalView {
            sessions: sessions(summary.total.sessions),
            api_request_count: count(summary.total.api_request_count),
            cost: dollars(whole),
            per_request: per_request(whole, summary.total.api_request_count),
            helper_requests: count(summary.total.helper_requests),
            helper_cost: dollars(summary.total.helper_cost),
            helper_share: percent(summary.total.helper_cost, whole),
        },
        matrix,
        efforts: efforts
            .into_iter()
            .map(|e| EffortView {
                sessions: sessions(e.sessions),
                api_request_count: count(e.api_request_count),
                total_input_tokens: kilo(e.total_input_tokens),
                output_tokens: kilo(e.output_tokens),
                cost: dollars(e.cost),
                share: percent(e.cost, whole),
                per_request: per_request(e.cost, e.api_request_count),
                name: e.name,
            })
            .collect(),
        roles: summary
            .roles
            .into_iter()
            .map(|r| RoleView {
                sessions: sessions(r.sessions),
                api_request_count: count(r.api_request_count),
                cost: dollars(r.cost),
                share: percent(r.cost, whole),
                per_request: per_request(r.cost, r.api_request_count),
                median: r.median.map(from_kilo),
                p90: r.p90.map(from_kilo),
                peak_total_input_tokens: longest(r.peak_total_input_tokens),
                over_requests: (r.bucket_requests > 0).then(|| count(r.over_requests)),
                over_requests_share: percent(r.over_requests, r.bucket_requests),
                over_cost: (r.bucket_requests > 0).then(|| dollars(r.over_cost)),
                over_cost_share: percent(r.over_cost, r.bucket_cost),
                helper_cost: dollars(r.helper_cost),
                about: r.name.as_deref().map(|name| about(name, false)),
                described: r.name.as_deref().is_some_and(|name| described(name, false)),
                name: r.name,
            })
            .collect(),
        subjects: summary
            .subjects
            .into_iter()
            .map(|s| SubjectView {
                sessions: sessions(s.sessions),
                api_request_count: count(s.api_request_count),
                cost: dollars(s.cost),
                per_request: per_request(s.cost, s.api_request_count),
                peak_total_input_tokens: longest(s.peak_total_input_tokens),
                name: s.name,
            })
            .collect(),
    }
}

/// castlist の行を、まとめる計算に渡す形にする。
pub(super) fn rows_of(usage: Vec<SessionUsage>) -> Vec<summary::Row> {
    usage
        .into_iter()
        .map(
            |SessionUsage {
                 session_id,
                 usage: u,
             }| summary::Row {
                from_at: u.from_at.secs(),
                to_at: u.to_at.secs(),
                session_id,
                model: u.model,
                agent: u.agent,
                effort: u.effort,
                api_request_count: u.api_request_count,
                cost: u.cost_micro_usd,
                // castlist 2.4.0 からはいつも在る。無ければ、castlist と同じく入力と cache の読みと書きを足す。
                total_input_tokens: u.total_input_tokens.unwrap_or_else(|| {
                    u.input_tokens
                        .saturating_add(u.cache_read_tokens)
                        .saturating_add(u.cache_write5m_tokens)
                        .saturating_add(u.cache_write1h_tokens)
                }),
                output_tokens: u.output_tokens,
                peak_total_input_tokens: u.peak_total_input_tokens,
                buckets: u
                    .buckets
                    .into_iter()
                    .map(|b| summary::Bucket {
                        bucket: b.bucket,
                        api_request_count: b.api_request_count,
                        cost: b.cost_micro_usd,
                    })
                    .collect(),
            },
        )
        .collect()
}

/// castlist の答えを、まとめる。
fn sessions_of(
    answer_sessions: Vec<castlist_client::types::UsageSession>,
) -> Vec<summary::Session> {
    answer_sessions
        .into_iter()
        .map(|a| summary::Session {
            id: a.id,
            labels: a.labels,
            cli: a.cli,
        })
        .collect()
}

// --- 図（SVG。座標は [`chart`] が出す） ---

/// 目盛り 1 つ（置き場と字）。
pub(super) struct TickView {
    pub at: u32,
    pub label: Text,
}

/// 棒 1 本（と、段々の線の時ごとの、マウスを重ねる所）。
pub(super) struct BarView {
    pub class: &'static str,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub title: Text,
}

/// 200k の点線と、その字の置き場。
pub(super) struct LimitView {
    pub x1: u32,
    pub y1: u32,
    pub x2: u32,
    pub y2: u32,
    pub text_x: u32,
    pub text_y: u32,
    pub anchor: &'static str,
}

/// 縦の印（圧縮）。
pub(super) struct MarkView {
    pub x: u32,
    pub title: Text,
}

/// 図 1 つ（`templates/macros.html` の `chart`）。
pub(super) struct ChartView {
    /// 図の名（`aria-label`）。
    pub label: Text,
    pub width: u32,
    pub height: u32,
    pub left: u32,
    pub right: u32,
    pub top: u32,
    pub base: u32,
    /// 縦の目盛りの字の右の端と、横の目盛りの字の下の線。
    pub tick_x: u32,
    pub label_y: u32,
    pub y_ticks: Vec<TickView>,
    pub x_ticks: Vec<TickView>,
    pub bars: Vec<BarView>,
    pub limit: Option<LimitView>,
    /// 段々の線の path。
    pub line: Option<String>,
    pub marks: Vec<MarkView>,
}

/// 200k（段 8 の下の端）。
const LIMIT: i64 = OVER_BUCKET as i64 * BUCKET_WIDTH;

/// 目盛りと縁だけの図。
fn frame(label: Text, axis: Axis, y_label: impl Fn(i64) -> Text) -> ChartView {
    ChartView {
        label,
        width: chart::WIDTH,
        height: chart::HEIGHT,
        left: chart::LEFT,
        right: chart::LEFT + chart::PLOT_W,
        top: chart::TOP,
        base: chart::BASE,
        tick_x: chart::LEFT - 6,
        label_y: chart::BASE + 16,
        y_ticks: axis
            .ticks()
            .into_iter()
            .map(|(value, at)| TickView {
                at,
                label: y_label(value),
            })
            .collect(),
        x_ticks: Vec::new(),
        bars: Vec::new(),
        limit: None,
        line: None,
        marks: Vec::new(),
    }
}

/// 縦の目盛りの total input tokens の字（0 は単位を書かない）。
fn token_tick(value: i64) -> Text {
    if value == 0 {
        Text::plain("0")
    } else {
        kilo(value)
    }
}

/// total input tokens の段々の線（1 時間ごとの、main の API リクエストの最大の total input tokens）と、縦の印（時刻・字）。main の API リクエストが無ければ無い。
/// 横は、記録の在る初めの時から終わりの時まで（その外の印は描かない。横を印まで延ばさない）。
pub(super) fn line_chart(rows: &[summary::Row], marks: &[(i64, Text)]) -> Option<ChartView> {
    let points = summary::context_by_hour(rows);
    let (first, last) = (points.first()?.0, points.last()?.0 + chart::HOUR);
    // 横は、数の記録の在る時の内だけ（その外の印は描かない。取り込みの始まる前の印で、線が端に縮まないように）。
    let (start, end) = (first, last);
    let max = points.iter().map(|p| p.1).max().unwrap_or(0);
    let axis = chart::axis(max.max(LIMIT), 10_000);
    let mut view = frame(
        Text::new("usage.line.chartLabel").with_text("max", &kilo(max)),
        axis,
        token_tick,
    );
    view.x_ticks = ticks::ticks(
        start * 1000,
        end * 1000,
        chart::LEFT,
        chart::PLOT_W,
        i64::from(OFFSET.whole_seconds()),
    )
    .into_iter()
    .map(|t| TickView {
        at: t.x,
        label: Text::plain(t.label),
    })
    .collect();
    let clock = |t: i64| {
        OffsetDateTime::from_unix_timestamp(t)
            .map(local)
            .unwrap_or_default()
    };
    for &(t, value) in &points {
        let (x0, x1) = (
            chart::x_at(start, end, t),
            chart::x_at(start, end, t + chart::HOUR),
        );
        let (from, to) = (clock(t), clock(t + chart::HOUR));
        view.bars.push(BarView {
            class: "hit",
            x: x0,
            y: chart::TOP,
            w: (x1 - x0).max(1),
            h: chart::PLOT_H,
            title: Text::new("usage.line.hit")
                .with("from", from.get(..16).unwrap_or(&from))
                .with("to", to.get(11..16).unwrap_or(&to))
                .with_text("value", &kilo(value)),
        });
    }
    view.line = Some(chart::steps(&points, start, end, axis));
    view.marks = marks
        .iter()
        .filter(|(t, _)| (start..=end).contains(t))
        .map(|(t, title)| MarkView {
            x: chart::x_at(start, end, *t),
            title: title.clone(),
        })
        .collect();
    let y = axis.y(LIMIT);
    view.limit = Some(LimitView {
        x1: chart::LEFT,
        y1: y,
        x2: chart::LEFT + chart::PLOT_W,
        y2: y,
        text_x: chart::LEFT + chart::PLOT_W - 4,
        text_y: y.saturating_sub(4),
        anchor: "end",
    });
    Some(view)
}

/// 絞りの form に、今の値を入れて出す。ラベルは、役割と課題の一覧と「ほかのラベル」の欄に振り分ける（[`labels::pick`]）。
#[derive(Default)]
struct Form {
    picked: Picked,
    /// 選んだ CLI の名（「すべて」なら無い）。
    cli: Option<String>,
    from: String,
    to: String,
}

impl Form {
    fn new(pairs: &Pairs) -> Self {
        let mut form = Self::default();
        let mut given = Vec::new();
        for (name, value) in pairs {
            match name.as_str() {
                "label" => given.push(value.clone()),
                "cli" => form.cli = Some(value.clone()),
                "from" => form.from = params::to_local(value),
                "to" => form.to = params::to_local(value),
                _ => {}
            }
        }
        form.picked = labels::pick(&given);
        form
    }
}

/// 一覧と欄の候補 1 つ（値・字・選んであるか）。
struct ChoiceView {
    value: String,
    /// 一覧では「名（N セッション）」、欄の候補では「鍵:値（N セッション）」。セッションの数が無ければ（候補に無かった今の値）名だけ。
    text: Text,
    selected: bool,
}

/// 絞りの候補（役割と課題の一覧・「ほかのラベル」の欄の候補）。
struct ChoicesView {
    roles: Vec<ChoiceView>,
    subjects: Vec<ChoiceView>,
    others: Vec<ChoiceView>,
}

impl ChoicesView {
    fn new(mut choices: Choices, picked: &Picked) -> Self {
        choices.keep(picked);
        let listed = |list: Vec<Choice>, chosen: &Option<String>| -> Vec<ChoiceView> {
            list.into_iter()
                .map(|c| ChoiceView {
                    selected: chosen.as_deref() == Some(c.value.as_str()),
                    text: match c.sessions {
                        Some(n) => Text::new("usage.filters.choice")
                            .with("name", &c.name)
                            .with_num("count", n),
                        None => Text::plain(c.name),
                    },
                    value: c.value,
                })
                .collect()
        };
        Self {
            roles: listed(choices.roles, &picked.role),
            subjects: listed(choices.subjects, &picked.subject),
            others: choices
                .others
                .into_iter()
                // 字にも値を書く（Firefox は、候補に値の代わりに字を出す）。
                .map(|c| ChoiceView {
                    text: Text::new("usage.filters.choice")
                        .with("name", &c.value)
                        .with_num("count", c.sessions.unwrap_or(0)),
                    value: c.value,
                    selected: false,
                })
                .collect(),
        }
    }
}

/// CLI の一覧（名の順。セッションの数を添える）。選んだ名が行に出てこなければ、名だけで足す（選んだままに見せる）。
fn cli_choices(clis: &[(String, usize)], chosen: Option<&str>) -> Vec<ChoiceView> {
    let mut list: Vec<ChoiceView> = clis
        .iter()
        .map(|(name, n)| ChoiceView {
            selected: chosen == Some(name.as_str()),
            text: Text::new("usage.filters.choice")
                .with("name", name)
                .with_num("count", *n),
            value: name.clone(),
        })
        .collect();
    if let Some(chosen) = chosen
        && !clis.iter().any(|(name, _)| name == chosen)
    {
        list.push(ChoiceView {
            value: chosen.to_owned(),
            text: Text::plain(chosen),
            selected: true,
        });
    }
    list
}

#[derive(Template)]
#[template(path = "usage.html")]
struct UsagePage<'a> {
    css: &'static str,
    nav: NavAt<'a>,
    form: Form,
    /// 絞りの候補（表示と同じ期間に稼働したセッションのラベル）。
    choices: ChoicesView,
    /// CLI の絞りの候補（使用量の行のセッションの `cli` から。名の順）。
    clis: Vec<ChoiceView>,
    /// CLI の分からない行がある時の注（「すべて」にだけ入る）。
    unknown_cli: Option<Text>,
    /// 期間をすぐ選ぶ link（名と URL）。
    quick: Vec<(Text, String)>,
    /// 集めた期間（時の境に揃えた後）。
    from: Time,
    to: Time,
    /// 期間が無かったので、直近の日数で出したか。
    defaulted: bool,
    days: i64,
    /// 途中で止めたか（行が多すぎた・時間内に読み切れなかった）。その時に読んだ行の数。
    too_many: bool,
    too_slow: bool,
    read: String,
    /// 行が 1 つも無ければ無い。
    tables: Option<Tables>,
    /// 段の幅（「25k」）を入れた、表の注。
    bands: Text,
    as_of: Time,
}

fn time_of(t: OffsetDateTime) -> Time {
    Time {
        iso: stamp(t),
        local: local(t),
    }
}

/// `GET /usage/?label=…&from=…&to=…`: 使用量。空の値は付けなかったのと同じ（form は空の欄も送る）。
pub async fn usage(
    State(app): State<Arc<App>>,
    q: Result<Query<Pairs>, QueryRejection>,
) -> Response {
    match usage_page(app.clone(), q).await {
        Ok(response) => response,
        Err(PageError(status, message)) => error_page(&app.nav, status, &message),
    }
}

async fn usage_page(
    app: Arc<App>,
    q: Result<Query<Pairs>, QueryRejection>,
) -> Result<Response, PageError> {
    let mut pairs = params::pairs(q)?;
    pairs.retain(|(_, v)| !v.is_empty());
    params::period_named(&mut pairs, PERIOD_FIELDS)?;
    let p = Params::new(pairs.clone(), USAGE_PARAMS, &["label"])?;
    let labels = p
        .all("label")
        .map(|v| params::label(v).map(|()| v.to_owned()))
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(v) = p.one("cli") {
        params::cli(v)?;
    }
    // 期間の欄の値は、上で RFC 3339 にそろえてある。
    let at = |name: &str| {
        p.one(name)
            .and_then(|v| OffsetDateTime::parse(v, &Rfc3339).ok())
    };
    let now = OffsetDateTime::now_utc();
    let defaulted = PERIOD.iter().all(|name| p.one(name).is_none());
    let (from, to) = window(at("from"), at("to"), now)?;
    let form = Form::new(&pairs);
    let quick = params::quick_links(PATH, &pairs, PERIOD, now);
    let search = search((from, to), labels, None);
    // 絞りの候補は、同じ期間に稼働したセッションから（ラベルの絞りは付けない。絞っても候補が減らないように）。使用量の行と並べて聞く。
    let active = candidates((from, to));
    let (answer, active) = tokio::join!(
        app.castlist.usage(&search),
        tokio::time::timeout(CANDIDATE_TIMEOUT, app.castlist.sessions(&active))
    );
    // castlist が引数を断った時（callboard の確かめを通った物なので、ふつうは起きない）は、castlist の訳を、そのまま書く。
    let answer = answer.map_err(|e| params::failed("castlist", e))?;
    // 候補を引けなくても（断られた・期限を過ぎた）、使用量の数は出す（一覧は今の値だけ、欄は候補無し）。
    // 同じ答えから、行列の役割の行のセッションの最新の effort も引く（castlist への問いは増やさない）。
    let (choices, efforts) = match active {
        Ok(Ok(output)) => {
            let partial = output.next_token.is_some();
            if partial {
                tracing::warn!(
                    "使用量の絞りの候補と effort は、新しく登場した {CANDIDATE_LIMIT} セッションの分だけです（期間に稼働したセッションが、それより多い）"
                );
            }
            let efforts = output
                .sessions
                .iter()
                .filter_map(|a| a.effort.clone().map(|e| (a.id.clone(), e)))
                .collect();
            (
                labels::choices(output.sessions.iter().map(|a| &a.labels)),
                Efforts::Read { efforts, partial },
            )
        }
        Ok(Err(e)) => {
            tracing::warn!("使用量の絞りの候補を引けません: {e:?}");
            (Choices::default(), Efforts::Unread)
        }
        Err(_) => {
            tracing::warn!(
                "使用量の絞りの候補を、{} ms の内に引けませんでした",
                CANDIDATE_TIMEOUT.as_millis()
            );
            (Choices::default(), Efforts::Unread)
        }
    };
    let choices = ChoicesView::new(choices, &form.picked);
    tokio::task::spawn_blocking(move || {
        let no_efforts = std::collections::HashMap::new();
        let as_of = time(&answer.as_of);
        let too_many = answer.truncated == Some(Cut::Pages);
        let too_slow = answer.truncated == Some(Cut::Time);
        let read = count(i64::try_from(answer.rows.len()).unwrap_or(i64::MAX));
        let sessions = sessions_of(answer.sessions);
        // CLI の絞りは、使用量の答えのセッションの cli で、callboard の側でする（castlist には送らない。絞りの候補の
        // ListSessions は 1,000 件で切れ、引けないこともあるので頼らない）。
        let picked = summary::pick_cli(rows_of(answer.rows), &sessions, form.cli.as_deref());
        let clis = cli_choices(&picked.clis, form.cli.as_deref());
        let unknown_cli = (picked.unknown_rows > 0).then(|| {
            Text::new("usage.filters.cliUnknown")
                .with(
                    "rows",
                    count(i64::try_from(picked.unknown_rows).unwrap_or(i64::MAX)),
                )
                .with_num("count", picked.unknown_rows)
        });
        let rows = picked.rows;
        let tables = (!rows.is_empty()).then(|| {
            let by_model = summary::by_model(
                &rows,
                &sessions,
                match &efforts {
                    Efforts::Read { efforts, .. } => efforts,
                    Efforts::Unread => &no_efforts,
                },
            );
            tables(
                summary::summarize(&rows, &sessions),
                matrix(by_model, &efforts),
                summary::by_effort(&rows),
            )
        });
        let page = UsagePage {
            css: &CSS_HREF,
            nav: app.nav.at(Screen::Usage),
            form,
            choices,
            clis,
            unknown_cli,
            quick,
            from: time_of(from),
            to: time_of(to),
            defaulted,
            days: DEFAULT_DAYS,
            too_many,
            too_slow,
            read,
            tables,
            bands: Text::new("usage.notes.bands").with_text("width", &kilo(BUCKET_WIDTH)),
            as_of,
        };
        render(StatusCode::OK, &page)
    })
    .await
    .map_err(|e| {
        tracing::error!("使用量を表示できません: {e}");
        PageError(
            StatusCode::INTERNAL_SERVER_ERROR,
            Text::new("usage.errors.render"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(iso: &str) -> OffsetDateTime {
        OffsetDateTime::parse(iso, &Rfc3339).unwrap()
    }

    /// 説明を書く名（t-3jkq の confirm-1 の 14 名）。役割 7 つと agent type 7 つ。
    const ROLES_WITH_ABOUT: [&str; 7] = [
        "tpm",
        "software-engineer",
        "staff-engineer",
        "tech-lead",
        "devops-engineer",
        "sustaining-engineer",
        "auditor",
    ];
    const HELPERS_WITH_ABOUT: [&str; 7] = [
        "general-purpose",
        "Explore",
        "Plan",
        "web-fetch",
        "claude-code-guide",
        "statusline-setup",
        "audit-reader",
    ];

    #[test]
    fn 役割と_agent_type_の説明は_名から引き_書いていない名は_説明はまだありません() {
        assert_eq!(
            about("software-engineer", false).key(),
            "usage.about.role.softwareEngineer"
        );
        assert_eq!(
            about("software-engineer", false),
            "課題 1 つを受け持ち、調べ・提案・計画・実装・試験をする。セッションがいちばん多く、長い文脈で実装と試験を回すので、額が大きくなりやすい。"
        );
        assert_eq!(about("Explore", true).key(), "usage.about.helper.explore");
        // 書いていない名・大文字と小文字の違う名・役割の名を agent type として引いた時は、説明が無い。
        assert_eq!(
            about("technical-program-manager", false).key(),
            "usage.about.none"
        );
        assert_eq!(about("explore", true).key(), "usage.about.none");
        assert_eq!(about("tpm", true).key(), "usage.about.none");
        assert_eq!(about("Explore", false).key(), "usage.about.none");
        assert_eq!(about("tpm", true), "説明はまだありません");
        // 点線の下線は、説明を書いた名だけ。
        assert!(described("software-engineer", false));
        assert!(described("Explore", true));
        assert!(!described("technical-program-manager", false));
        assert!(!described("tpm", true));
    }

    #[test]
    fn 説明を書く_14_名には_日本語と英語の説明がみなある() {
        let ja = super::super::i18n::table(super::super::i18n::JA_JSON);
        let en = super::super::i18n::table(super::super::i18n::EN_JSON);
        let names = ROLES_WITH_ABOUT
            .iter()
            .map(|n| (n, false))
            .chain(HELPERS_WITH_ABOUT.iter().map(|n| (n, true)));
        for (name, helper) in names {
            let key = about(name, helper).key();
            assert_ne!(key, "usage.about.none", "{name} の説明が無い");
            assert!(ja.contains_key(key), "{name} の日本語の説明 {key} が無い");
            assert!(en.contains_key(key), "{name} の英語の説明 {key} が無い");
        }
    }

    #[test]
    fn 期間は_始めを時の初めに切り下げ_終わりを時の境に切り上げる() {
        let now = at("2026-11-28T03:20:15Z");
        let got = window(
            Some(at("2026-11-22T10:30:00+09:00")),
            Some(at("2026-11-22T12:10:00.250+09:00")),
            now,
        );
        assert_eq!(
            got.ok(),
            Some((at("2026-11-22T01:00:00Z"), at("2026-11-22T04:00:00Z")))
        );
        // ちょうどの時は、そのまま。
        let got = window(
            Some(at("2026-11-22T01:00:00Z")),
            Some(at("2026-11-22T03:00:00Z")),
            now,
        );
        assert_eq!(
            got.ok(),
            Some((at("2026-11-22T01:00:00Z"), at("2026-11-22T03:00:00Z")))
        );
        // 期間が無ければ、今を切り上げた時刻までの 7 日。
        assert_eq!(
            window(None, None, now).ok(),
            Some((at("2026-11-21T04:00:00Z"), at("2026-11-28T04:00:00Z")))
        );
        // 始めだけなら、今まで。
        assert_eq!(
            window(Some(at("2026-11-27T00:10:00Z")), None, now).ok(),
            Some((at("2026-11-27T00:00:00Z"), at("2026-11-28T04:00:00Z")))
        );
    }

    #[test]
    fn 期間は_揃えた後で_31_日まで_終わりは始めより後() {
        let now = at("2026-11-28T03:20:15Z");
        let ok = |from: &str, to: &str| window(Some(at(from)), Some(at(to)), now).is_ok();
        assert!(ok("2026-10-01T00:00:00Z", "2026-11-01T00:00:00Z"));
        assert!(!ok("2026-10-01T00:00:00Z", "2026-11-01T00:00:01Z"));
        assert!(!ok("2026-09-30T23:59:59Z", "2026-11-01T00:00:00Z"));
        assert!(!ok("2026-11-22T03:00:00Z", "2026-11-22T03:00:00Z"));
        // 同じ時の内でも、終わりが前なら断る（揃えると 1 時間の期間に見えてしまう）。
        assert!(!ok("2026-11-22T03:30:00Z", "2026-11-22T03:10:00Z"));
        assert!(ok("2026-11-22T03:10:00Z", "2026-11-22T03:30:00Z"));
        // 始めだけで、31 日より前。
        assert!(window(Some(at("2026-10-01T00:00:00Z")), None, now).is_err());
    }

    #[test]
    fn 額はドルの小数_2_桁_比は小数_1_桁_トークンは千の単位() {
        assert_eq!(dollars(0), "$0.00");
        assert_eq!(dollars(4_999), "$0.00");
        assert_eq!(dollars(5_000), "$0.01");
        assert_eq!(dollars(7_260_000), "$7.26");
        assert_eq!(dollars(1_234_567_890_000), "$1,234,567.89");
        assert_eq!(count(0), "0");
        assert_eq!(count(999), "999");
        assert_eq!(count(1_000), "1,000");
        assert_eq!(count(50_000), "50,000");
        assert_eq!(percent(1, 8).as_deref(), Some("12.5%"));
        assert_eq!(percent(250_000, 7_260_000).as_deref(), Some("3.4%"));
        assert_eq!(percent(1, 2_000).as_deref(), Some("0.1%"));
        assert_eq!(percent(0, 5).as_deref(), Some("0.0%"));
        assert_eq!(percent(5, 5).as_deref(), Some("100.0%"));
        assert_eq!(percent(0, 0), None);
        assert_eq!(kilo(225_000), "225k");
        assert_eq!(kilo(970_000), "970k");
        assert_eq!(kilo(1_000_000), "1,000k");
        assert_eq!(kilo(121_499), "121k");
        assert_eq!(kilo(121_500), "122k");
        assert_eq!(kilo(0), "0k");
        assert_eq!(from_kilo(975_000), "975k〜");
        assert_eq!(longest(0), None);
        assert_eq!(
            longest(230_000).map(|t| t.to_string()).as_deref(),
            Some("230k")
        );
        // 値は数の部分だけ（形は訳の file）。
        assert_eq!(kilo(225_000).values(), serde_json::json!({"k": "225"}));
        assert_eq!(kilo(1_000_000).values()["k"], "1,000");
        assert_eq!(
            from_kilo(975_000).values()["low"],
            serde_json::json!({"$t": "common.tokens", "values": {"k": "975"}})
        );
    }
}
