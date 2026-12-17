//! Four Keys（`GET /four-keys/`）: 開発の 4 つの数（デプロイの頻度・変更のリードタイム・変更障害率・復元時間）を、
//! 週ごとの棒・repo ごとの表・今の状態で出す（t-9gxu）。数は four-keys の API を、週の額は castlist の使用量を、開くたびに読む
//! （callboard は覚えない）。script は使わない。
//!
//! - 窓は [`summary::window`]（今の週を含む直近 4 週。月曜 0 時 UTC から）を 1 度決め、下の問いのみなに同じ from・to を渡す
//!   （ListChanges だけは from を [`summary::changes_from`] に広げる）。「今」は [`crate::Config::now`] で固められる（試験）。
//! - 並べて読む（どれも 1 度に [`crate::upstream::TIMEOUT`]）: four-keys の GetMetrics（既定）・GetMetrics（`recordedOnly=true`）・
//!   ListChanges・ListIncidents（`open=true`）・ListGaps・ListRepos と repo ごとの GetSyncState（ListRepos の後に並べて。
//!   2 つを合わせて [`crate::upstream::TIMEOUT`] まで。[`FourKeys::sync_states`]）と、castlist の使用量（ListUsage）。
//! - 数の計算は [`summary`]（外に触らない純な計算）。図は、サーバーが組む固定の大きさの SVG（棒の座標をここで出す）。
//! - 「記した物だけ」（`?recorded=true`）の時は、`recordedOnly=true` の答えで同じ物を描く（推し量りの印を出さない）。
//! - 頁は、上流が落ちても 200 で返し、落ちた上流の所にだけ訳を書く。four-keys の聞く先が無ければ、どこにも聞かずに
//!   「設定がありません」と設定の名を書く（404 にしない）。
use std::sync::Arc;

use askama::Template;
use aws_smithy_types::DateTime;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use time::OffsetDateTime;

use super::four_keys_summary::{self as summary, Window};
use super::i18n::{Text, filters};
use super::params::{self, PageError, Params};
use super::time::{Time, local, stamp};
use super::usage::{count, dollars};
use super::usage_chart::{self as chart, Axis};
use super::{CSS_HREF, NavAt, Screen, error_page, render};
use crate::App;
use crate::upstream::Failure;
use crate::upstream::castlist::{Cut, UsageSearch};
use crate::upstream::four_keys::{FOUR_KEYS, FourKeys, GetMetricsOutput};

/// Four Keys の道。
pub const PATH: &str = "/four-keys/";

/// 引数の名。
const PARAMS: &[&str] = &["recorded"];

/// four-keys の聞く先の設定の名（設定が無い時に、頁に書く）。
const SETTING: &str = "CALLBOARD_FOUR_KEYS_URL";

// --- 図（SVG。座標は整数の px） ---

/// 図の幅と高さ、描く所の左・右・上・下の余白（上は棒の上の字、下は週の名の分）。
const WIDTH: u32 = 720;
const HEIGHT: u32 = 230;
const LEFT: u32 = 48;
const RIGHT: u32 = 16;
const TOP: u32 = 28;
const BOTTOM: u32 = 28;
const PLOT_W: u32 = WIDTH - LEFT - RIGHT;
const PLOT_H: u32 = HEIGHT - TOP - BOTTOM;
const BASE: u32 = TOP + PLOT_H;
/// 棒の幅（週の幅に対する割合の分子。分母は 5）。
const BAR_SHARE: u32 = 3;

/// 値の y（0 は [`BASE`]、いちばん上は [`TOP`]）。
fn y_of(axis: Axis, value: i64) -> u32 {
    let top = axis.top.max(1);
    let up = i128::from(value.clamp(0, top)) * i128::from(PLOT_H) / i128::from(top);
    BASE - u32::try_from(up).unwrap_or(PLOT_H)
}

/// 縦の目盛り 1 つ。
struct TickView {
    y: u32,
    label: String,
}

/// 棒の一切れ（記したデプロイか、推し量りのデプロイ）。
struct RectView {
    class: &'static str,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

/// 週 1 つの棒と字。
struct BarView {
    rects: Vec<RectView>,
    /// 棒の真ん中の x と、棒の上の字の y。
    mid: u32,
    label_y: u32,
    /// 棒の上の字（「147（推 13）」）と、マウスを重ねた時の字。
    label: Text,
    title: Text,
    /// 週の名（「W49」「W49 途中」）。
    week: Text,
}

/// 週の棒の図。
struct ChartView {
    label: Text,
    ticks: Vec<TickView>,
    bars: Vec<BarView>,
}

impl ChartView {
    const WIDTH: u32 = WIDTH;
    const HEIGHT: u32 = HEIGHT;
    const LEFT: u32 = LEFT;
    const RIGHT: u32 = LEFT + PLOT_W;
    const BASE: u32 = BASE;
    const TICK_X: u32 = LEFT - 6;
    const WEEK_Y: u32 = BASE + 18;
}

/// 週ごとの数から、棒の図を組む。棒は、下に記したデプロイ、上に推し量りのデプロイを積む。
fn chart(weeks: &[summary::WeekSum]) -> ChartView {
    let max = weeks.iter().map(|w| w.deployments).max().unwrap_or(0);
    let axis = chart::axis(max, 1);
    let slot = PLOT_W / u32::try_from(weeks.len().max(1)).unwrap_or(1);
    let width = slot * BAR_SHARE / 5;
    let bars = weeks
        .iter()
        .zip(0u32..)
        .map(|(w, i)| {
            let x = LEFT + slot * i + (slot - width) / 2;
            let inferred = w.inferred.unwrap_or(0).clamp(0, w.deployments);
            let recorded = w.deployments - inferred;
            let (y_recorded, y_total) = (y_of(axis, recorded), y_of(axis, w.deployments));
            let mut rects = Vec::new();
            if recorded > 0 {
                rects.push(RectView {
                    class: "deploy",
                    x,
                    y: y_recorded,
                    w: width,
                    h: BASE - y_recorded,
                });
            }
            if inferred > 0 {
                rects.push(RectView {
                    class: "inferred",
                    x,
                    y: y_total,
                    w: width,
                    h: y_recorded - y_total,
                });
            }
            BarView {
                rects,
                mid: x + width / 2,
                label_y: y_total.saturating_sub(6),
                label: with_inferred(w.deployments, w.inferred, true),
                title: Text::new("fourKeys.chart.title")
                    .with("week", &w.name)
                    .with_text(
                        "deployments",
                        &with_inferred(w.deployments, w.inferred, false),
                    ),
                week: week_name(w),
            }
        })
        .collect();
    ChartView {
        label: Text::new("fourKeys.chart.label"),
        ticks: axis
            .ticks()
            .into_iter()
            .map(|(value, _)| TickView {
                y: y_of(axis, value),
                label: count(value),
            })
            .collect(),
        bars,
    }
}

// --- 数の字 ---

/// 数に推し量りの分を添える（「147（推し量り 13）」。`short` なら「147（推 13）」）。推し量りが無い・0 なら数だけ。
fn with_inferred(n: i64, inferred: Option<i64>, short: bool) -> Text {
    match inferred {
        Some(i) if i > 0 => Text::new(if short {
            "fourKeys.inferredShort"
        } else {
            "fourKeys.inferred"
        })
        .with("count", count(n))
        .with("inferred", count(i)),
        _ => Text::plain(count(n)),
    }
}

/// 週の名（「W49」。今の週は「W49 途中」）。
fn week_name(w: &summary::WeekSum) -> Text {
    let short = w.name.split_once('-').map_or(w.name.as_str(), |(_, w)| w);
    Text::new(if w.current {
        "fourKeys.week.current"
    } else {
        "fourKeys.week.done"
    })
    .with("week", short)
}

/// 比を整数の % にする（`5%`。四捨五入）。
fn percent(rate: f64) -> String {
    format!("{}%", (rate * 100.0).round())
}

/// 変更障害率（「5%（推し量り 7）」。推し量りの障害が無ければ % だけ）。デプロイが無ければ無い。
fn failure_rate(rate: Option<f64>, inferred_failed: i64) -> Option<Text> {
    let rate = rate?;
    Some(if inferred_failed > 0 {
        Text::new("fourKeys.inferredShort")
            .with("count", percent(rate))
            .with("inferred", count(inferred_failed))
    } else {
        Text::plain(percent(rate))
    })
}

/// 長さ（時間）の字。丸めた後の値で単位を決める: 1 時間未満は分（「29 分」。0 分なら「1 分未満」）、48 時間未満は時間
/// （「1.5 時間」。小数 1 桁）、その先は日（「3.6 日」。小数 1 桁）。heptascope も同じ決まりに揃える（heptascope の側の直しは別の PR。docs/src/ui.md）。
fn duration(hours: f64) -> Text {
    // 丸めた分・時間の 10 分の 1・日の 10 分の 1（`as` は f64 の大きな値を飽和させる）。
    let round = |x: f64| x.max(0.0).round() as i64;
    let tenths = |n: i64| format!("{}.{}", n / 10, n % 10);
    let minutes = round(hours * 60.0);
    let hour_tenths = round(hours * 10.0);
    if minutes == 0 {
        Text::new("fourKeys.duration.underMinute")
    } else if minutes < 60 {
        Text::new("fourKeys.duration.minutes").with("n", minutes)
    } else if hour_tenths < 480 {
        Text::new("fourKeys.duration.hours").with("n", tenths(hour_tenths))
    } else {
        Text::new("fourKeys.duration.days").with("n", tenths(round(hours / 24.0 * 10.0)))
    }
}

/// 長さ（時間）があれば、その字（[`duration`]）。
fn hours(h: Option<f64>) -> Option<Text> {
    h.map(duration)
}

/// 段の字（four-keys の答えの字。知らない字はそのまま）。
fn level(name: Option<&str>) -> Option<Text> {
    Some(match name? {
        "elite" => Text::new("fourKeys.level.elite"),
        "high" => Text::new("fourKeys.level.high"),
        "medium" => Text::new("fourKeys.level.medium"),
        "low" => Text::new("fourKeys.level.low"),
        other => Text::plain(other),
    })
}

/// 上流（`service`）に聞けなかった訳（頁の該当の所に書く）。
fn failed(service: &str, failure: Failure) -> Text {
    match failure {
        Failure::Rejected(detail) => Text::new("errors.rejected")
            .with("service", service)
            .with("detail", detail),
        Failure::NotFound => Text::new("errors.unreachable")
            .with("service", service)
            .with_text(
                "why",
                &Text::new("upstream.returned").with_num("status", 404),
            ),
        Failure::Unavailable(why) => Text::new("errors.unreachable")
            .with("service", service)
            .with_text("why", &why),
    }
}

fn time_of(secs: i64) -> Time {
    let t = OffsetDateTime::from_unix_timestamp(secs).unwrap_or(OffsetDateTime::UNIX_EPOCH);
    Time {
        iso: stamp(t),
        local: local(t),
    }
}

/// repo の短い名（`owner/name` の name）。
fn short_name(repo: &str) -> &str {
    repo.split_once('/').map_or(repo, |(_, name)| name)
}

// --- four-keys の答えを、計算の形にする ---

fn numbers(n: &four_keys_client::types::Numbers) -> summary::Numbers {
    summary::Numbers {
        deployments: i64::from(n.deployments),
        failed: i64::from(n.failed_deployments),
        inferred_failed: i64::from(n.inferred_failed_deployments),
        lead_time: n.lead_time_median_hours,
        recoveries: i64::from(n.recoveries),
        recovery: n.recovery_median_hours,
    }
}

fn repos_of(output: &GetMetricsOutput) -> Vec<summary::Repo> {
    output
        .repos
        .iter()
        .map(|r| summary::Repo {
            name: r.repo.clone(),
            weeks: r
                .weeks
                .iter()
                .map(|w| (w.monday.clone(), numbers(&w.numbers)))
                .collect(),
            total: numbers(&r.total),
            levels: summary::Levels {
                deployment_frequency: r.levels.deployment_frequency.clone(),
                lead_time: r.levels.lead_time.clone(),
                change_failure_rate: r.levels.change_failure_rate.clone(),
                recovery_time: r.levels.recovery_time.clone(),
            },
        })
        .collect()
}

// --- 画面に出す形 ---

/// 週の表の行。
struct WeekView {
    week: Text,
    deployments: Text,
    failure_rate: Option<Text>,
    lead_time: Option<Text>,
    /// 額。castlist を読めなければ無い（表の下に訳）。
    cost: Option<String>,
    /// デプロイ・障害率が推し量りを含むか（黄の地を付ける）。
    deployments_inferred: bool,
    failures_inferred: bool,
}

/// repo の表の行。
struct RepoView {
    name: String,
    deployments: Text,
    lead_time: Option<Text>,
    failure_rate: Option<Text>,
    recovery: Option<Text>,
    /// 段（デプロイの頻度・リードタイム・変更障害率・復元時間）。
    levels: [Option<Text>; 4],
    /// デプロイ・障害率が推し量りを含むか（黄の地を付ける）。
    deployments_inferred: bool,
    failures_inferred: bool,
}

/// 開いた障害 1 つ。
struct IncidentView {
    repo: String,
    title: String,
    started: Time,
}

/// 記し忘れの候補 1 つ。
struct GapView {
    repo: String,
    kind: Text,
    /// 版か digest（あれば）。
    what: Option<String>,
    at: Time,
}

/// 取り込みの今。
struct SyncView {
    /// いちばん古い取り込みの終わりと、その repo（短い名）。
    oldest: Option<(Time, String)>,
    /// 取り込みの記録の無い repo。
    never: Vec<String>,
}

/// four-keys を読んだ頁の中身（聞く先の設定が在る時）。
struct Body {
    /// 週の数・repo の表。GetMetrics に聞けなければ、その訳。
    weeks: Result<(ChartView, Vec<WeekView>, Vec<RepoView>), Text>,
    /// 推し量りの分を出せなかった訳（既定を出す時に、記した物だけの答えを読めなかった）。
    inferred_note: Option<Text>,
    /// 週のリードタイムを出せなかった訳（ListChanges）。
    changes_note: Option<Text>,
    /// 週の額を出せなかった訳（castlist）か、途中で止めた注。
    cost_note: Option<Text>,
    incidents: Result<Vec<IncidentView>, Text>,
    gaps: Result<Vec<GapView>, Text>,
    /// 取り込みの時刻（いちばん古い repo）と、取り込みの記録の無い repo。聞けなければ、その訳。
    synced: Result<SyncView, Text>,
}

#[derive(Template)]
#[template(path = "four_keys.html")]
struct FourKeysPage<'a> {
    css: &'static str,
    nav: NavAt<'a>,
    /// 記した物だけを出しているか。
    recorded: bool,
    from: Time,
    to: Time,
    /// 窓の週の名（「W46〜W49」の初めと終わり）。
    first_week: String,
    last_week: String,
    /// 聞く先の設定が無ければ無い。
    body: Option<Body>,
    /// 設定の名。
    setting: &'static str,
    /// heptascope の入口。
    heptascope: &'a str,
}

/// `GET /four-keys/?recorded=true`: Four Keys の頁。
pub async fn four_keys(
    State(app): State<Arc<App>>,
    q: Result<Query<params::Pairs>, QueryRejection>,
) -> Response {
    match page(app.clone(), q).await {
        Ok(response) => response,
        Err(PageError(status, message)) => error_page(&app.nav, status, &message),
    }
}

async fn page(
    app: Arc<App>,
    q: Result<Query<params::Pairs>, QueryRejection>,
) -> Result<Response, PageError> {
    let p = Params::new(params::pairs(q)?, PARAMS, &[])?;
    let recorded = p.only_true("recorded")?;
    let now = app.now().unix_timestamp();
    let window = summary::window(now);
    let body = match &app.four_keys {
        Some(four_keys) => Some(read(&app, four_keys, window, now, recorded).await),
        None => None,
    };
    let page = FourKeysPage {
        css: &CSS_HREF,
        nav: app.nav.at(Screen::FourKeys),
        recorded,
        from: time_of(window.from),
        to: time_of(window.to),
        first_week: summary::week_names(window.from).0,
        last_week: summary::week_names(window.to - summary::WEEK).0,
        body,
        setting: SETTING,
        heptascope: &app.nav.heptascope,
    };
    Ok(render(StatusCode::OK, &page))
}

/// 上流を並べて読み、頁の中身を組む。
async fn read(app: &App, four_keys: &FourKeys, window: Window, now: i64, recorded: bool) -> Body {
    let (from, to) = (
        DateTime::from_secs(window.from),
        DateTime::from_secs(window.to),
    );
    let usage = UsageSearch {
        from,
        to,
        labels: Vec::new(),
        session_id: None,
    };
    let (default, recorded_only, changes, incidents, gaps, synced, usage) = tokio::join!(
        four_keys.metrics(from, to, false),
        four_keys.metrics(from, to, true),
        four_keys.changes(DateTime::from_secs(summary::changes_from(window)), to),
        four_keys.open_incidents(),
        four_keys.gaps(),
        sync_states(four_keys),
        app.castlist.usage(&usage),
    );
    // 出す答えと、推し量りの差を取る答え。
    let (shown, other) = if recorded {
        (recorded_only, None)
    } else {
        (default, Some(recorded_only))
    };
    let (other, inferred_note) = match other {
        None => (None, None),
        Some(Ok(other)) => (Some(repos_of(&other)), None),
        Some(Err(e)) => (
            None,
            Some(
                Text::new("fourKeys.notes.inferredUnread").with_text("why", &failed(FOUR_KEYS, e)),
            ),
        ),
    };
    let (changes, changes_note) = match changes {
        Ok(out) => (
            Some(
                out.changes
                    .iter()
                    .map(|c| summary::Change {
                        deployed_at: c.deployed_at.map(|t| t.secs()),
                        lead_time: c.lead_time_hours,
                        bot: c.is_bot,
                    })
                    .collect::<Vec<_>>(),
            ),
            None,
        ),
        Err(e) => (
            None,
            Some(
                Text::new("fourKeys.notes.leadTimeUnread").with_text("why", &failed(FOUR_KEYS, e)),
            ),
        ),
    };
    let (costs, cost_note) = match usage {
        Ok(answer) => {
            let note = answer.truncated.map(|cut| {
                let read = count(i64::try_from(answer.rows.len()).unwrap_or(i64::MAX));
                match cut {
                    Cut::Pages => Text::new("fourKeys.notes.costTooMany").with("read", &read),
                    Cut::Time => Text::new("fourKeys.notes.costTooSlow").with("read", &read),
                }
            });
            let costs: Vec<summary::Cost> = answer
                .rows
                .iter()
                .map(|r| summary::Cost {
                    to_at: r.usage.to_at.secs(),
                    micro_usd: r.usage.cost_micro_usd,
                })
                .collect();
            (Some(costs), note)
        }
        Err(e) => (
            None,
            Some(Text::new("fourKeys.notes.costUnread").with_text("why", &failed("castlist", e))),
        ),
    };
    let weeks = shown.map_err(|e| failed(FOUR_KEYS, e)).map(|shown| {
        let shown = repos_of(&shown);
        let sums = summary::weeks(
            window,
            now,
            &shown,
            other.as_deref(),
            changes.as_deref(),
            costs.as_deref(),
        );
        let rows = summary::repos(&shown, other.as_deref());
        (chart(&sums), week_views(&sums), repo_views(&rows))
    });
    Body {
        weeks,
        inferred_note,
        changes_note,
        cost_note,
        incidents: incidents.map_err(|e| failed(FOUR_KEYS, e)).map(|out| {
            out.incidents
                .iter()
                .map(|i| IncidentView {
                    repo: short_name(&i.repo).to_owned(),
                    title: i.title.clone(),
                    started: time_of(i.started_at.secs()),
                })
                .collect()
        }),
        gaps: gaps.map_err(|e| failed(FOUR_KEYS, e)).map(|out| {
            out.gaps
                .iter()
                .map(|g| GapView {
                    repo: short_name(&g.repo).to_owned(),
                    kind: match g.kind.as_str() {
                        "fix-without-incident" => Text::new("fourKeys.gap.fixWithoutIncident"),
                        "open-too-long" => Text::new("fourKeys.gap.openTooLong"),
                        "unknown-version" => Text::new("fourKeys.gap.unknownVersion"),
                        other => Text::plain(other),
                    },
                    what: g.what.clone(),
                    at: time_of(g.at.secs()),
                })
                .collect()
        }),
        synced,
    }
}

/// 取り込みの時刻（いちばん古い repo）と、取り込みの記録の無い repo。聞けなければ、その訳。
async fn sync_states(four_keys: &FourKeys) -> Result<SyncView, Text> {
    let states = four_keys
        .sync_states()
        .await
        .map_err(|e| failed(FOUR_KEYS, e))?;
    let synced = summary::synced(&states);
    Ok(SyncView {
        oldest: synced
            .oldest
            .map(|(at, repo)| (time_of(at), short_name(&repo).to_owned())),
        never: synced
            .never
            .iter()
            .map(|r| short_name(r).to_owned())
            .collect(),
    })
}

fn week_views(weeks: &[summary::WeekSum]) -> Vec<WeekView> {
    weeks
        .iter()
        .map(|w| WeekView {
            week: week_name(w),
            deployments: with_inferred(w.deployments, w.inferred, false),
            failure_rate: failure_rate(w.failure_rate, w.inferred_failed),
            lead_time: hours(w.lead_time),
            cost: w.cost.map(dollars),
            deployments_inferred: w.inferred.unwrap_or(0) > 0,
            failures_inferred: w.failure_rate.is_some() && w.inferred_failed > 0,
        })
        .collect()
}

fn repo_views(rows: &[summary::RepoRow]) -> Vec<RepoView> {
    rows.iter()
        .map(|r| RepoView {
            name: short_name(&r.name).to_owned(),
            deployments: with_inferred(r.deployments, r.inferred, false),
            lead_time: hours(r.lead_time),
            failure_rate: failure_rate(r.failure_rate, r.inferred_failed),
            recovery: hours(r.recovery),
            levels: [
                level(r.levels.deployment_frequency.as_deref()),
                level(r.levels.lead_time.as_deref()),
                level(r.levels.change_failure_rate.as_deref()),
                level(r.levels.recovery_time.as_deref()),
            ],
            deployments_inferred: r.inferred.unwrap_or(0) > 0,
            failures_inferred: r.failure_rate.is_some() && r.inferred_failed > 0,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn week(deployments: i64, inferred: Option<i64>, current: bool) -> summary::WeekSum {
        summary::WeekSum {
            monday: 0,
            name: "2026-W49".to_owned(),
            current,
            deployments,
            inferred,
            failed: 0,
            inferred_failed: 0,
            failure_rate: None,
            lead_time: None,
            cost: None,
        }
    }

    #[test]
    fn 棒は_記したデプロイを下に_推し量りを上に積み_いちばん高い棒が上の目盛りに届く() {
        let view = chart(&[
            week(10, Some(2), false),
            week(20, Some(0), false),
            week(0, None, false),
            week(5, Some(5), true),
        ]);
        assert_eq!(view.bars.len(), 4);
        // 目盛りは 0・5・10・15・20。
        assert_eq!(
            view.ticks
                .iter()
                .map(|t| t.label.as_str())
                .collect::<Vec<_>>(),
            ["0", "5", "10", "15", "20"]
        );
        assert_eq!(view.ticks[0].y, BASE);
        assert_eq!(view.ticks[4].y, TOP);
        let b0 = &view.bars[0];
        assert_eq!(
            b0.rects.iter().map(|r| r.class).collect::<Vec<_>>(),
            ["deploy", "inferred"]
        );
        // 記した 8 の上に、推し量りの 2 を積む。
        assert_eq!(b0.rects[0].y + b0.rects[0].h, BASE);
        assert_eq!(b0.rects[1].y + b0.rects[1].h, b0.rects[0].y);
        assert_eq!(b0.rects[1].y, y_of(chart::axis(20, 1), 10));
        assert_eq!(b0.label, "10（推 2）");
        assert_eq!(b0.title, "2026-W49: デプロイ 10（推し量り 2）");
        // 推し量りが 0 なら、記した物だけで、字は数だけ。
        let b1 = &view.bars[1];
        assert_eq!(b1.rects.len(), 1);
        assert_eq!(b1.rects[0].y, TOP);
        assert_eq!(b1.label, "20");
        // デプロイが無い週は、棒が無い。
        assert!(view.bars[2].rects.is_empty());
        // みな推し量り。今の週は「途中」。
        assert_eq!(
            view.bars[3]
                .rects
                .iter()
                .map(|r| r.class)
                .collect::<Vec<_>>(),
            ["inferred"]
        );
        assert_eq!(view.bars[3].week, "W49 途中");
        assert_eq!(view.bars[0].week, "W49");
        // 棒は描く所の内で、週の順に左から並ぶ。
        let xs: Vec<u32> = view.bars.iter().map(|b| b.mid).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
        assert!(xs.iter().all(|x| (LEFT..LEFT + PLOT_W).contains(x)));
    }

    #[test]
    fn 数の字は_推し量りを添え_障害率は整数の_percent_時間は小数_1_桁() {
        assert_eq!(with_inferred(147, Some(13), true), "147（推 13）");
        assert_eq!(with_inferred(147, Some(13), false), "147（推し量り 13）");
        assert_eq!(with_inferred(1_234, Some(0), false), "1,234");
        assert_eq!(with_inferred(5, None, true), "5");
        assert_eq!(
            failure_rate(Some(0.05), 7)
                .map(|t| t.to_string())
                .as_deref(),
            Some("5%（推 7）")
        );
        assert_eq!(
            failure_rate(Some(0.364), 0)
                .map(|t| t.to_string())
                .as_deref(),
            Some("36%")
        );
        assert!(failure_rate(None, 3).is_none());
        assert_eq!(
            hours(Some(5.94)).map(|t| t.to_string()).as_deref(),
            Some("5.9 時間")
        );
        assert_eq!(
            hours(Some(0.476)).map(|t| t.to_string()).as_deref(),
            Some("29 分")
        );
        assert!(hours(None).is_none());
        assert_eq!(level(Some("elite")).unwrap(), "エリート");
        assert_eq!(level(Some("odd")).unwrap(), "odd");
        assert_eq!(short_name("uraitakahito/callboard"), "callboard");
    }

    /// 長さの字（日本語と英語）。
    fn both(hours: f64) -> (String, String) {
        let t = duration(hours);
        (t.to_string(), t.english())
    }

    #[test]
    fn 長さの字は_1_時間未満は分_48_時間未満は時間_その先は日で_境は丸めた後の値で決める() {
        let minute = 1.0 / 60.0;
        for (h, ja, en) in [
            // 1 分未満（丸めて 0 分）。
            (0.0, "1 分未満", "under 1 min"),
            (0.49 * minute, "1 分未満", "under 1 min"),
            // 分に四捨五入。
            (0.5 * minute, "1 分", "1 min"),
            (0.476, "29 分", "29 min"),
            (59.4 * minute, "59 分", "59 min"),
            // 丸めて 60 分なら時間。
            (59.6 * minute, "1.0 時間", "1.0 h"),
            (1.0, "1.0 時間", "1.0 h"),
            (1.5, "1.5 時間", "1.5 h"),
            (47.94, "47.9 時間", "47.9 h"),
            // 丸めて 48.0 時間なら日。
            (47.95, "2.0 日", "2.0 d"),
            (48.0, "2.0 日", "2.0 d"),
            (86.4, "3.6 日", "3.6 d"),
            (1000.0, "41.7 日", "41.7 d"),
        ] {
            assert_eq!(both(h), (ja.to_owned(), en.to_owned()), "{h}");
        }
    }
}
