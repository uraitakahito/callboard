//! Four Keys の頁（[`super::four_keys`]）の数の計算。外に触らない純な計算（HTTP を触らない。単体の試験を持つ）。
//! 時刻は UNIX の時からの秒（UTC）。
//!
//! - **窓**（[`window`]）: 今の時刻から 1 度だけ決める。今の週（ISO の週・UTC。月曜 0 時から）を含む直近 [`WEEKS`] 週で、
//!   from は 3 週前の月曜 0 時、to は次の月曜 0 時（28 日）。four-keys の 2 度の GetMetrics と castlist の使用量に、
//!   同じ from・to を渡す（読みの間に月曜 0 時をまたいでも、窓がずれない）。ListChanges は from だけを [`changes_from`] に広げる。
//! - **週の数**（[`weeks`]）は、repo の和。デプロイ・障害・推し量りの障害は足す。変更障害率は、足した障害 ÷ 足したデプロイで出し直す。
//!   リードタイムは repo をまたいで中央を足せないので、その週に起こした変更（`deployedAt` がその週）の `leadTimeHours` の中央を取る
//!   （bot の変更と、まだデプロイに入っていない変更は除く）。復元時間は週の数に出さない（repo ごとの表だけ）。
//! - **推し量りのデプロイ**（[`inferred`]）: four-keys の答えは推し量りの障害の数しか持たないので、既定の答えと記した物だけ
//!   （`recordedOnly=true`）の答えの差を取る。差が負なら 0 にして、記録（tracing）に残す。
//! - **週の額**: castlist の使用量の行の `costMicroUsd` を、行の `toAt` の ISO の週（UTC）に足す（すべての行。使用量の画面と同じ）。
use std::collections::HashMap;

use time::OffsetDateTime;

/// 窓の週の数（今の週を含む）。
pub const WEEKS: i64 = 4;
/// 1 日と 1 週（秒）。
pub const DAY: i64 = 86_400;
pub const WEEK: i64 = 7 * DAY;

/// 数を読む窓（`from` を含み `to` を含まない。どちらも月曜 0 時 UTC）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub from: i64,
    pub to: i64,
}

/// 今の時刻から窓を決める（今の週の月曜 0 時から 3 週前〜次の月曜 0 時）。
pub fn window(now: i64) -> Window {
    // UNIX の時の初め（1970-01-01）は木曜なので、初めの月曜 0 時は 4 日後。
    const FIRST_MONDAY: i64 = 4 * DAY;
    let monday = (now - FIRST_MONDAY).div_euclid(WEEK) * WEEK + FIRST_MONDAY;
    Window {
        from: monday - (WEEKS - 1) * WEEK,
        to: monday + WEEK,
    }
}

/// `ListChanges` の from を、窓の初めより前に広げる長さ。`ListChanges` は merge の時で切るので、窓の前に merge して
/// 初めの週にデプロイした変更も読むため（週に入れるのは、`deployedAt` が窓の内の変更だけのまま）。
pub const CHANGES_BEFORE: i64 = 4 * WEEK;

/// `ListChanges` に渡す from（窓の初めの [`CHANGES_BEFORE`] 前）。to は窓の to のまま。
pub fn changes_from(window: Window) -> i64 {
    window.from - CHANGES_BEFORE
}

/// 月曜 0 時の、ISO の週の名（`2026-W49`）と、four-keys の答えの週の初めの字（`2026-11-30`）。
pub fn week_names(monday: i64) -> (String, String) {
    let date = OffsetDateTime::from_unix_timestamp(monday)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
        .date();
    let (year, week, _) = date.to_iso_week_date();
    (
        format!("{year}-W{week:02}"),
        format!(
            "{:04}-{:02}-{:02}",
            date.year(),
            u8::from(date.month()),
            date.day()
        ),
    )
}

/// four-keys の数（週 1 つ、か窓の全体）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Numbers {
    pub deployments: i64,
    /// 障害が結ばれたデプロイ（推し量りの障害も含む）。
    pub failed: i64,
    /// `failed` のうち、推し量りの障害だけが結ばれた物。
    pub inferred_failed: i64,
    /// リードタイムの中央（時間）。
    pub lead_time: Option<f64>,
    /// 復元時間を数えた障害（閉じた物）の数と、その中央（時間）。
    pub recoveries: i64,
    pub recovery: Option<f64>,
}

/// 窓の全体の段（DORA 2023。four-keys の答えの字: `elite`・`high`・`medium`・`low`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Levels {
    pub deployment_frequency: Option<String>,
    pub lead_time: Option<String>,
    pub change_failure_rate: Option<String>,
    pub recovery_time: Option<String>,
}

/// repo 1 つの数（GetMetrics の答えの 1 行）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Repo {
    /// `owner/name`。
    pub name: String,
    /// 週の初めの字（`2026-11-30`）と、その週の数。
    pub weeks: Vec<(String, Numbers)>,
    pub total: Numbers,
    pub levels: Levels,
}

/// merge した変更 1 つ（ListChanges の答えの 1 行の、要る所）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    /// その変更を含むデプロイの時（まだなら無い）。
    pub deployed_at: Option<i64>,
    /// リードタイム（時間）。
    pub lead_time: Option<f64>,
    pub bot: bool,
}

/// castlist の使用量の行 1 つの、要る所。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    pub to_at: i64,
    pub micro_usd: i64,
}

/// 週 1 つの数（repo の和）。
#[derive(Clone, Debug, PartialEq)]
pub struct WeekSum {
    /// 週の初めの月曜 0 時と、ISO の週の名（`2026-W49`）。
    pub monday: i64,
    pub name: String,
    /// 今の週（途中）。
    pub current: bool,
    /// 出す答え（既定か、記した物だけ）のデプロイ。
    pub deployments: i64,
    /// そのうち推し量りのデプロイ。記した物だけを出す時と、記した物だけの答えを読めなかった時は無い。
    pub inferred: Option<i64>,
    pub failed: i64,
    pub inferred_failed: i64,
    /// 障害 ÷ デプロイ（0〜1）。デプロイが無ければ無い。
    pub failure_rate: Option<f64>,
    /// その週に起こした変更のリードタイムの中央。変更を読めなかった・無かった時は無い。
    pub lead_time: Option<f64>,
    /// 額（100 万分の 1 ドル）。castlist を読めなかった時は無い。
    pub cost: Option<i64>,
}

/// 週ごとの数。`shown` は出す答え（既定か記した物だけ）、`recorded` は既定を出す時の、記した物だけの答え（推し量りの差を取る）。
/// 答えに無い週（repo の答えの欠け）は 0 とする。
pub fn weeks(
    window: Window,
    now: i64,
    shown: &[Repo],
    recorded: Option<&[Repo]>,
    changes: Option<&[Change]>,
    costs: Option<&[Cost]>,
) -> Vec<WeekSum> {
    let shown: Vec<(&str, HashMap<&str, &Numbers>)> = shown
        .iter()
        .map(|r| (r.name.as_str(), by_monday(r)))
        .collect();
    let recorded: Option<HashMap<&str, HashMap<&str, &Numbers>>> = recorded.map(|repos| {
        repos
            .iter()
            .map(|r| (r.name.as_str(), by_monday(r)))
            .collect()
    });
    (0..WEEKS)
        .map(|i| {
            let monday = window.from + i * WEEK;
            let end = monday + WEEK;
            let (name, day) = week_names(monday);
            let mut sum = WeekSum {
                monday,
                name,
                current: (monday..end).contains(&now),
                deployments: 0,
                inferred: recorded.as_ref().map(|_| 0),
                failed: 0,
                inferred_failed: 0,
                failure_rate: None,
                lead_time: None,
                cost: None,
            };
            for (repo, weeks) in &shown {
                let Some(n) = weeks.get(day.as_str()) else {
                    continue;
                };
                sum.deployments += n.deployments;
                sum.failed += n.failed;
                sum.inferred_failed += n.inferred_failed;
                if let (Some(inferred_sum), Some(recorded)) = (sum.inferred.as_mut(), &recorded) {
                    let kept = recorded
                        .get(repo)
                        .and_then(|weeks| weeks.get(day.as_str()))
                        .map_or(0, |r| r.deployments);
                    *inferred_sum += inferred(n.deployments, kept, &format!("{repo} {day}"));
                }
            }
            sum.failure_rate = rate(sum.failed, sum.deployments);
            sum.lead_time = changes.and_then(|changes| {
                median(
                    changes
                        .iter()
                        .filter(|c| {
                            !c.bot && c.deployed_at.is_some_and(|t| (monday..end).contains(&t))
                        })
                        .filter_map(|c| c.lead_time)
                        .collect(),
                )
            });
            sum.cost = costs.map(|costs| {
                costs
                    .iter()
                    .filter(|c| (monday..end).contains(&c.to_at))
                    .map(|c| c.micro_usd)
                    .sum()
            });
            sum
        })
        .collect()
}

/// repo ごとの表の行（窓の全体）。
#[derive(Clone, Debug, PartialEq)]
pub struct RepoRow {
    /// `owner/name`。
    pub name: String,
    pub deployments: i64,
    /// 推し量りのデプロイ（[`WeekSum::inferred`] と同じく、無い時がある）。
    pub inferred: Option<i64>,
    pub lead_time: Option<f64>,
    pub failure_rate: Option<f64>,
    pub inferred_failed: i64,
    /// 復元時間の中央。閉じた障害が無ければ無い。
    pub recovery: Option<f64>,
    pub levels: Levels,
}

/// repo ごとの表（デプロイの多い順、同じなら名の順）。
pub fn repos(shown: &[Repo], recorded: Option<&[Repo]>) -> Vec<RepoRow> {
    let recorded: Option<HashMap<&str, i64>> = recorded.map(|repos| {
        repos
            .iter()
            .map(|r| (r.name.as_str(), r.total.deployments))
            .collect()
    });
    let mut rows: Vec<RepoRow> = shown
        .iter()
        .map(|r| RepoRow {
            name: r.name.clone(),
            deployments: r.total.deployments,
            inferred: recorded.as_ref().map(|recorded| {
                inferred(
                    r.total.deployments,
                    recorded.get(r.name.as_str()).copied().unwrap_or(0),
                    &r.name,
                )
            }),
            lead_time: r.total.lead_time,
            failure_rate: rate(r.total.failed, r.total.deployments),
            inferred_failed: r.total.inferred_failed,
            recovery: (r.total.recoveries > 0)
                .then_some(r.total.recovery)
                .flatten(),
            levels: r.levels.clone(),
        })
        .collect();
    rows.sort_by(|a, b| {
        b.deployments
            .cmp(&a.deployments)
            .then_with(|| a.name.cmp(&b.name))
    });
    rows
}

/// 推し量りのデプロイ（既定 − 記した物）。負なら 0 にして、記録に残す（`what` は記録に書く所の名）。
pub fn inferred(default: i64, recorded: i64, what: &str) -> i64 {
    let diff = default - recorded;
    if diff < 0 {
        tracing::warn!(
            what,
            default,
            recorded,
            "記した物だけのデプロイが既定より多い（推し量りのデプロイを 0 にした）"
        );
        return 0;
    }
    diff
}

/// 障害 ÷ デプロイ。デプロイが無ければ無い。
pub fn rate(failed: i64, deployments: i64) -> Option<f64> {
    // 数はデプロイの数ほど（2^53 より小さい）なので、f64 で失わない。
    #[allow(clippy::cast_precision_loss)]
    (deployments > 0).then(|| failed as f64 / deployments as f64)
}

/// 中央（数が偶数なら、真ん中の 2 つの平均）。無ければ無い。
pub fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(values[n / 2]),
        _ => Some(f64::midpoint(values[n / 2 - 1], values[n / 2])),
    }
}

/// 取り込みの今（repo ごとの、種類 `changes` の最後の回の終わり）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Synced {
    /// いちばん古い終わりと、その repo。
    pub oldest: Option<(i64, String)>,
    /// `changes` の回の無い repo。
    pub never: Vec<String>,
}

/// repo ごとの取り込みの回（種類と終わりの時）から、いちばん古い `changes` の終わりを引く。
pub fn synced(states: &[(String, Vec<(String, i64)>)]) -> Synced {
    let mut synced = Synced::default();
    for (repo, runs) in states {
        let last = runs
            .iter()
            .filter(|(kind, _)| kind == "changes")
            .map(|(_, at)| *at)
            .max();
        match last {
            None => synced.never.push(repo.clone()),
            Some(at) => {
                if synced
                    .oldest
                    .as_ref()
                    .is_none_or(|(oldest, _)| at < *oldest)
                {
                    synced.oldest = Some((at, repo.clone()));
                }
            }
        }
    }
    synced
}

/// 週の初めの字ごとの数を引く表（答えに無い週は無い）。
fn by_monday(repo: &Repo) -> HashMap<&str, &Numbers> {
    repo.weeks.iter().map(|(m, n)| (m.as_str(), n)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::format_description::well_known::Rfc3339;

    fn at(iso: &str) -> i64 {
        OffsetDateTime::parse(iso, &Rfc3339)
            .unwrap()
            .unix_timestamp()
    }

    fn numbers(deployments: i64, failed: i64, inferred_failed: i64) -> Numbers {
        Numbers {
            deployments,
            failed,
            inferred_failed,
            ..Numbers::default()
        }
    }

    /// 窓の 4 週（2026-W46〜W49）の初めの字。
    const MONDAYS: [&str; 4] = ["2026-11-09", "2026-11-16", "2026-11-23", "2026-11-30"];

    fn repo(name: &str, weeks: [(i64, i64, i64); 4]) -> Repo {
        let total = weeks.iter().fold(Numbers::default(), |t, w| Numbers {
            deployments: t.deployments + w.0,
            failed: t.failed + w.1,
            inferred_failed: t.inferred_failed + w.2,
            ..t
        });
        Repo {
            name: name.to_owned(),
            weeks: MONDAYS
                .iter()
                .zip(weeks)
                .map(|(m, (d, f, i))| ((*m).to_owned(), numbers(d, f, i)))
                .collect(),
            total,
            levels: Levels::default(),
        }
    }

    const NOW: &str = "2026-12-03T21:44:33Z";

    fn window_now() -> Window {
        window(at(NOW))
    }

    #[test]
    fn 窓は_今の週を含む_4_週で_3_週前の月曜_0_時から次の月曜_0_時まで() {
        // 2026-12-03 は木曜（W49）。
        assert_eq!(
            window(at(NOW)),
            Window {
                from: at("2026-11-09T00:00:00Z"),
                to: at("2026-12-07T00:00:00Z"),
            }
        );
        // 月曜 0 時ちょうどは、その週に入る（週の境をまたぐ）。
        assert_eq!(
            window(at("2026-11-30T00:00:00Z")),
            window(at("2026-12-06T23:59:59Z"))
        );
        assert_eq!(
            window(at("2026-11-29T23:59:59Z")),
            Window {
                from: at("2026-11-02T00:00:00Z"),
                to: at("2026-11-30T00:00:00Z"),
            }
        );
        // 年をまたぐ週（2026-12-28 は 2026-W53。2027-01-03 は日曜で同じ週）。
        let w = window(at("2027-01-03T12:00:00Z"));
        assert_eq!(w.to, at("2027-01-04T00:00:00Z"));
        assert_eq!(w.to - w.from, 28 * DAY);
        // 日本時間の月曜の朝（UTC は日曜）は、まだ前の週。
        assert_eq!(
            window(at("2026-11-30T08:59:59+09:00")).to,
            at("2026-11-30T00:00:00Z")
        );
    }

    #[test]
    fn list_changes_の_from_は_窓の初めの_4_週前で_to_は窓のまま() {
        let w = window(at(NOW));
        assert_eq!(changes_from(w), at("2026-10-12T00:00:00Z"));
        assert_eq!(w.from - changes_from(w), 4 * WEEK);
    }

    #[test]
    fn 週の名は_iso_の週で_年の境は_iso_の年() {
        assert_eq!(
            week_names(at("2026-11-30T00:00:00Z")),
            ("2026-W49".to_owned(), "2026-11-30".to_owned())
        );
        assert_eq!(
            week_names(at("2026-12-28T00:00:00Z")),
            ("2026-W53".to_owned(), "2026-12-28".to_owned())
        );
        assert_eq!(
            week_names(at("2024-12-30T00:00:00Z")),
            ("2025-W01".to_owned(), "2024-12-30".to_owned())
        );
    }

    #[test]
    fn 推し量りのデプロイは_既定と記した物の差で_負なら_0() {
        assert_eq!(inferred(22, 15, "pagetray"), 7);
        assert_eq!(inferred(15, 15, "hexascope"), 0);
        // 2 度の読みの間に記録が増えた時など。
        assert_eq!(inferred(3, 5, "callboard"), 0);
    }

    #[test]
    fn 変更障害率は障害をデプロイで割り_デプロイが無ければ無い() {
        assert_eq!(rate(1, 4), Some(0.25));
        assert_eq!(rate(0, 3), Some(0.0));
        assert_eq!(rate(0, 0), None);
        assert_eq!(rate(2, 0), None);
    }

    #[test]
    fn 中央は_奇数なら真ん中_偶数なら真ん中の_2_つの平均() {
        assert_eq!(median(vec![]), None);
        assert_eq!(median(vec![5.0]), Some(5.0));
        assert_eq!(median(vec![9.0, 1.0, 3.0]), Some(3.0));
        assert_eq!(median(vec![4.0, 1.0, 3.0, 2.0]), Some(2.5));
    }

    #[test]
    fn 週の数は_repo_の和で_推し量りは既定と記した物の差_今の週は途中() {
        let w = window_now();
        let shown = [
            repo("o/roster", [(10, 0, 0), (20, 0, 0), (30, 0, 0), (5, 0, 0)]),
            repo("o/pagetray", [(3, 1, 1), (4, 2, 0), (0, 0, 0), (2, 1, 1)]),
        ];
        let recorded = [
            repo("o/roster", [(10, 0, 0), (20, 0, 0), (30, 0, 0), (5, 0, 0)]),
            // W48 は、記した物の方が多い（負の差は 0）。
            repo("o/pagetray", [(1, 0, 0), (6, 2, 0), (0, 0, 0), (1, 0, 0)]),
        ];
        let got = weeks(w, at(NOW), &shown, Some(&recorded), None, None);
        assert_eq!(got.len(), 4);
        let names: Vec<&str> = got.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["2026-W46", "2026-W47", "2026-W48", "2026-W49"]);
        assert_eq!(got[0].monday, at("2026-11-09T00:00:00Z"));
        assert_eq!(
            got.iter().map(|s| s.deployments).collect::<Vec<_>>(),
            [13, 24, 30, 7]
        );
        assert_eq!(
            got.iter().map(|s| s.inferred).collect::<Vec<_>>(),
            [Some(2), Some(0), Some(0), Some(1)]
        );
        assert_eq!(
            got.iter().map(|s| s.failed).collect::<Vec<_>>(),
            [1, 2, 0, 1]
        );
        assert_eq!(
            got.iter().map(|s| s.inferred_failed).collect::<Vec<_>>(),
            [1, 0, 0, 1]
        );
        // 障害率は、足した障害 ÷ 足したデプロイ（repo の率の平均ではない）。
        assert_eq!(got[0].failure_rate, Some(1.0 / 13.0));
        assert_eq!(got[2].failure_rate, Some(0.0));
        assert_eq!(
            got.iter().map(|s| s.current).collect::<Vec<_>>(),
            [false, false, false, true]
        );
        // 変更と額を読めなかった週は無い。
        assert!(
            got.iter()
                .all(|s| s.lead_time.is_none() && s.cost.is_none())
        );
        // 記した物だけを出す時（差を取らない）は、推し量りが無い。
        let only = weeks(w, at(NOW), &recorded, None, None, None);
        assert!(only.iter().all(|s| s.inferred.is_none()));
        assert_eq!(only[1].deployments, 26);
    }

    #[test]
    fn 答えに無い週と_答えに無い_repo_は_0_とする() {
        let w = window_now();
        let mut gap = repo("o/castlist", [(1, 0, 0), (2, 0, 0), (3, 0, 0), (4, 0, 0)]);
        // W47 が欠けた答え。
        gap.weeks.remove(1);
        let got = weeks(w, at(NOW), &[gap.clone()], Some(&[]), None, None);
        assert_eq!(
            got.iter().map(|s| s.deployments).collect::<Vec<_>>(),
            [1, 0, 3, 4]
        );
        // 記した物だけの答えに repo が無ければ、記した物は 0（みな推し量り）。
        assert_eq!(
            got.iter().map(|s| s.inferred).collect::<Vec<_>>(),
            [Some(1), Some(0), Some(3), Some(4)]
        );
        // repo が 1 つも無くても、窓の 4 週を出す。
        let empty = weeks(w, at(NOW), &[], None, None, None);
        assert_eq!(empty.len(), 4);
        assert!(
            empty
                .iter()
                .all(|s| s.deployments == 0 && s.failure_rate.is_none())
        );
    }

    #[test]
    fn 週のリードタイムは_その週にデプロイした変更の中央で_bot_とデプロイ前は除く() {
        let w = window_now();
        let change = |deployed: Option<&str>, hours: Option<f64>, bot: bool| Change {
            deployed_at: deployed.map(at),
            lead_time: hours,
            bot,
        };
        let changes = [
            change(Some("2026-11-09T00:00:00Z"), Some(1.0), false),
            change(Some("2026-11-15T23:59:59Z"), Some(3.0), false),
            change(Some("2026-11-12T00:00:00Z"), Some(100.0), true),
            // 週の境（月曜 0 時）は、次の週。
            change(Some("2026-11-16T00:00:00Z"), Some(8.0), false),
            change(None, None, false),
            change(Some("2026-11-30T01:00:00Z"), None, false),
            // 窓の外。
            change(Some("2026-12-07T00:00:00Z"), Some(50.0), false),
        ];
        let got = weeks(w, at(NOW), &[], None, Some(&changes), None);
        assert_eq!(
            got.iter().map(|s| s.lead_time).collect::<Vec<_>>(),
            [Some(2.0), Some(8.0), None, None]
        );
    }

    #[test]
    fn 週の額は_行の終わりの時刻の週に足す() {
        let w = window_now();
        let cost = |to: &str, micro: i64| Cost {
            to_at: at(to),
            micro_usd: micro,
        };
        let costs = [
            cost("2026-11-09T00:10:00Z", 1_000_000),
            cost("2026-11-15T23:59:59Z", 2_500_000),
            // 月曜 0 時に終わる行は、次の週（castlist の窓と同じく、終わりの時刻で決める）。
            cost("2026-11-16T00:00:00Z", 500_000),
            cost("2026-12-03T20:00:00Z", 7),
        ];
        let got = weeks(w, at(NOW), &[], None, None, Some(&costs));
        assert_eq!(
            got.iter().map(|s| s.cost).collect::<Vec<_>>(),
            [Some(3_500_000), Some(500_000), Some(0), Some(7)]
        );
    }

    #[test]
    fn repo_ごとの表は_窓の全体で_デプロイの多い順_復元は閉じた障害が無ければ無い() {
        let mut pagetray = repo("o/pagetray", [(3, 1, 1), (4, 2, 0), (0, 0, 0), (2, 1, 1)]);
        pagetray.total.lead_time = Some(5.9);
        pagetray.total.recoveries = 2;
        pagetray.total.recovery = Some(1.5);
        pagetray.levels.deployment_frequency = Some("elite".to_owned());
        let mut roster = repo("o/roster", [(10, 0, 0), (20, 0, 0), (30, 0, 0), (5, 0, 0)]);
        // 閉じた障害が無いのに中央が在る答えでも、出さない。
        roster.total.recovery = Some(9.0);
        let shown = [pagetray.clone(), roster.clone()];
        let mut recorded_pagetray = pagetray.clone();
        recorded_pagetray.total.deployments = 5;
        let got = repos(&shown, Some(&[recorded_pagetray, roster.clone()]));
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].name, "o/roster");
        assert_eq!(got[0].deployments, 65);
        assert_eq!(got[0].inferred, Some(0));
        assert_eq!(got[0].recovery, None);
        assert_eq!(got[0].failure_rate, Some(0.0));
        assert_eq!(got[1].name, "o/pagetray");
        assert_eq!(got[1].deployments, 9);
        assert_eq!(got[1].inferred, Some(4));
        assert_eq!(got[1].failure_rate, Some(4.0 / 9.0));
        assert_eq!(got[1].inferred_failed, 2);
        assert_eq!(got[1].lead_time, Some(5.9));
        assert_eq!(got[1].recovery, Some(1.5));
        assert_eq!(got[1].levels.deployment_frequency.as_deref(), Some("elite"));
        // 記した物だけを出す時は、推し量りが無い。
        assert!(repos(&shown, None).iter().all(|r| r.inferred.is_none()));
        // デプロイが同じなら名の順。
        let a = repo("o/b", [(1, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)]);
        let b = repo("o/a", [(0, 0, 0), (1, 0, 0), (0, 0, 0), (0, 0, 0)]);
        let names: Vec<String> = repos(&[a, b], None).into_iter().map(|r| r.name).collect();
        assert_eq!(names, ["o/a", "o/b"]);
    }

    #[test]
    fn 取り込みの時刻は_changes_の回のいちばん古い終わりで_回の無い_repo_を挙げる() {
        let states = vec![
            (
                "o/callboard".to_owned(),
                vec![
                    ("changes".to_owned(), at("2026-12-03T20:35:02Z")),
                    // changes でない回は見ない。
                    ("commits".to_owned(), at("2026-12-01T00:00:00Z")),
                ],
            ),
            (
                "o/roster".to_owned(),
                vec![("changes".to_owned(), at("2026-12-03T20:35:28Z"))],
            ),
            (
                "o/new".to_owned(),
                vec![("releases".to_owned(), at("2026-12-03T00:00:00Z"))],
            ),
        ];
        assert_eq!(
            synced(&states),
            Synced {
                oldest: Some((at("2026-12-03T20:35:02Z"), "o/callboard".to_owned())),
                never: vec!["o/new".to_owned()],
            }
        );
        assert_eq!(synced(&[]), Synced::default());
    }
}
