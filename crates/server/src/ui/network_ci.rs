//! 相関図の CI の帯の並べ方（純な計算。actions-stopwatch に触らない。ACTSW-1）: GitHub Actions の run の試みから、どの課題の筋に
//! 添えるか・どの間を実線と破線で描くか・図の端の 1 行の材料を出す。描くのと字にするのは browser の script（`static/network.js`）。
//!
//! - 時刻は UNIX の時からのミリ秒。
//! - 課題の Key は、branch の名（`<Key の小文字>/<段>`。roster の決まり）から読む。push の run は、merge の commit の 1 行目
//!   （`Merge pull request #12 from <owner>/<branch>`）の branch から読む。定期の run と手で起こした run は、どの課題の
//!   物でもないので読まない。push でない run の題には、その時の main の頭の merge が載るので、題は読まない。読めない試みと、Key の筋がこの図に無い試みは、
//!   `lane` を空で返す（課題に結べない CI。Key が読めていれば `key` に残す）。
//! - 実行の間は、どれかの job が動いていた間。runner 待ちは、どの job も動かずに待った間のうち、[`LONG_WAIT`] より長い物だけ
//!   （ほかの job が動いていた間は、実行として描く）。長さは、窓で切る前の物で判じる。
//! - 終わっていない試みと区間は、その試みを最後に見た時刻（`seen`）で切る。「今」まで伸ばさない（収集が止まっている間に終わったかもしれない）。
//!   「今走っている」（`live`）と言うのも、最後に見てから [`FRESH`] までの試みだけ（認証が通らない間や、その repo だけ読めない間は、
//!   収集が止まっていなくても `seen` が進まない）。
//! - job の中身がまだ無い試みは、試みの状態から 1 本の間にする（終わった物と動いている物は実行、`queued`・`requested` は runner 待ち。
//!   承認や並びを待つ `waiting`・`pending` は、runner の待ちではないので描かない）。
//! - 落ちた印（`failed`）は、落ちて終わった試みと、時間の上限で切れた job が在る試みに付ける。ほかの取り消しには付けない。
//! - 描く物が何も無い試み（窓に掛からない・短い待ちだけ・job がみな飛ばされた）は返さない。
//! - 端の 1 行の時刻は、repo ごとに違えば最も古い物（みなの repo がそこまでは読めている）。記録の始まりは、最も新しい物
//!   （みなの repo の記録が在るのはそこから）で、窓がそれより前から始まる時だけ返す。過ぎた再開の時刻は返さない。
use std::collections::HashMap;

use serde_json::{Value, json};

/// これより長い runner 待ちだけを描く（3 分）。
const LONG_WAIT: i64 = 3 * 60_000;

/// 最後に見てからこれまでの試みを、今も走っているとみなす（10 分。actions-stopwatch が一覧を取る間は、既定で 2 分）。
const FRESH: i64 = 10 * 60_000;

/// merge の commit の 1 行目の頭（GitHub が作る字）。
const MERGE: &str = "Merge pull request #";

/// どの課題の物でもない run の起こされ方（定期・手）。
const UNBOUND: [&str; 2] = ["schedule", "workflow_dispatch"];

/// 始まりと終わり（続いていれば、終わりは無い）。
type Open = (i64, Option<i64>);
/// 始まりと終わり。
type Span = (i64, i64);

/// run の試み 1 つ。
#[derive(Clone, Debug, Default)]
pub struct Attempt {
    pub repo: String,
    pub run: i64,
    pub number: i32,
    /// workflow の file の path。
    pub workflow: String,
    pub event: String,
    pub branch: Option<String>,
    /// commit の 1 行目。
    pub title: Option<String>,
    /// GitHub の語（`queued`・`in_progress`・`completed` など）。
    pub status: String,
    /// 終わった試みの結び（`success`・`failure`・`cancelled` など）。
    pub conclusion: Option<String>,
    /// GitHub の画面。
    pub url: String,
    pub started: i64,
    pub ended: Option<i64>,
    /// 時間の上限で切れた job が在るか。
    pub hit_time_limit: bool,
    /// job の中身を読めているか（読めていない間は、区間が空か前の物）。
    pub jobs_known: bool,
    /// 最後に見た時刻。
    pub seen: i64,
    pub waiting: Vec<Open>,
    pub running: Vec<Open>,
}

/// 収集の様子。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Running,
    /// 要求の上限などで待っている。
    Waiting,
    Stopped,
}

/// 測っている repo 1 つ。
#[derive(Clone, Debug, Default)]
pub struct Repo {
    pub name: String,
    /// 一覧を最後に取り終えた時刻。
    pub until: Option<i64>,
    /// 記録の始まり。
    pub since: Option<i64>,
    /// 一覧を続けて取り損ねた数。
    pub failures: i32,
}

/// actions-stopwatch から読んだ物。
#[derive(Clone, Debug)]
pub struct Record {
    pub state: State,
    /// 今の様子になった時刻。
    pub state_since: Option<i64>,
    /// 待ちから再開する時刻。
    pub resumes: Option<i64>,
    pub repos: Vec<Repo>,
    pub attempts: Vec<Attempt>,
    /// 試みを、途中で止めたか（数か時間の上限・古い日が聞けない。新しい方だけが入っている）。
    pub truncated: bool,
}

/// CI の欄の材料。
#[derive(Clone, Debug)]
pub enum Ci {
    /// 聞く先の設定が無い。
    Unset,
    /// 読めない（訳）。
    Unreadable(Value),
    Read(Record),
}

/// branch の名から、課題の Key（`<Key>/<段>` の `<Key>`。`t-x7k2`・`ai-47`・`gh-12` の形）。
fn key_of_branch(branch: &str) -> Option<&str> {
    let (key, stage) = branch.split_once('/')?;
    let (space, number) = key.split_once('-')?;
    let local = space.eq_ignore_ascii_case("t")
        && number.len() == 4
        && number.bytes().all(|b| b.is_ascii_alphanumeric());
    let tracked = space.len() >= 2
        && space.starts_with(|c: char| c.is_ascii_alphabetic())
        && space.bytes().all(|b| b.is_ascii_alphanumeric())
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit());
    (!stage.is_empty() && (local || tracked)).then_some(key)
}

/// 試みの課題の Key。
fn key_of(attempt: &Attempt) -> Option<&str> {
    if UNBOUND.contains(&attempt.event.as_str()) {
        return None;
    }
    let merged = || {
        if attempt.event != "push" {
            return None;
        }
        let (_, from) = attempt
            .title
            .as_deref()?
            .strip_prefix(MERGE)?
            .split_once(" from ")?;
        let (_, branch) = from.split_once('/')?;
        key_of_branch(branch)
    };
    attempt
        .branch
        .as_deref()
        .and_then(key_of_branch)
        .or_else(merged)
}

/// 続いている区間を `seen` で閉じ、始めの順に並べ、重なりと続きを 1 つにまとめる。
fn merged(spans: &[Open], seen: i64) -> Vec<Span> {
    let mut closed: Vec<Span> = spans
        .iter()
        .map(|&(start, end)| (start, end.unwrap_or(seen)))
        .filter(|(start, end)| end > start)
        .collect();
    closed.sort_unstable();
    let mut out: Vec<Span> = Vec::new();
    for (start, end) in closed {
        match out.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => out.push((start, end)),
        }
    }
    out
}

/// `spans` から `cut` と重なる間を除く（どちらも始めの順で、重なりが無い）。
fn without(spans: &[Span], cut: &[Span]) -> Vec<Span> {
    let mut out = Vec::new();
    for &(start, end) in spans {
        let mut at = start;
        for &(from, to) in cut.iter().filter(|(from, to)| *to > start && *from < end) {
            if from > at {
                out.push((at, from));
            }
            at = at.max(to);
        }
        if at < end {
            out.push((at, end));
        }
    }
    out
}

/// 窓の外を切る（長さの無くなった物は落とす）。
fn clip(spans: Vec<Span>, (from, to): Span) -> Vec<Span> {
    spans
        .into_iter()
        .map(|(start, end)| (start.max(from), end.min(to)))
        .filter(|(start, end)| end > start)
        .collect()
}

/// 試みの実行の間と、長い runner 待ちの間（窓で切った物）。
fn spans(attempt: &Attempt, window: Span) -> (Vec<Span>, Vec<Span>) {
    let end = attempt.ended.unwrap_or(attempt.seen);
    let whole = [(attempt.started, Some(end))];
    let blank = attempt.running.is_empty() && attempt.waiting.is_empty();
    let (running, waiting): (&[Open], &[Open]) = if attempt.jobs_known || !blank {
        (&attempt.running, &attempt.waiting)
    } else if attempt.ended.is_some() || attempt.status == "in_progress" {
        (&whole, &[])
    } else if matches!(attempt.status.as_str(), "queued" | "requested") {
        (&[], &whole)
    } else {
        (&[], &[])
    };
    let running = merged(running, attempt.seen);
    let mut waiting = without(&merged(waiting, attempt.seen), &running);
    waiting.retain(|(start, end)| end - start > LONG_WAIT);
    (clip(running, window), clip(waiting, window))
}

/// 落ちて終わったか（時間の上限で切れた物を含む）。
fn failed(attempt: &Attempt) -> bool {
    attempt.ended.is_some()
        && (attempt.hit_time_limit
            || matches!(
                attempt.conclusion.as_deref(),
                Some("failure" | "timed_out" | "startup_failure")
            ))
}

/// 試み 1 つの答え。描く物が無ければ無し。`live_from` は、終わっていない試みを「今走っている」と言える、最後に見た
/// 時刻の始め（言えない窓・様子なら無し）。
fn drawn(
    attempt: &Attempt,
    window: Span,
    live_from: Option<i64>,
    lanes: &HashMap<String, &str>,
) -> Option<Value> {
    let (running, waiting) = spans(attempt, window);
    let failed_at = attempt
        .ended
        .filter(|end| failed(attempt) && (window.0..=window.1).contains(end));
    if running.is_empty() && waiting.is_empty() && failed_at.is_none() {
        return None;
    }
    let key = key_of(attempt).map(str::to_ascii_lowercase);
    let lane = key.as_ref().and_then(|key| lanes.get(key));
    let list = |spans: Vec<Span>| -> Vec<Value> {
        spans
            .into_iter()
            .map(|(start, end)| json!({"start": start, "end": end}))
            .collect()
    };
    Some(json!({
        "repo": attempt.repo,
        "run": attempt.run.to_string(),
        "attempt": attempt.number,
        "workflow": attempt.workflow,
        "event": attempt.event,
        "branch": attempt.branch,
        "title": attempt.title,
        "key": key,
        "lane": lane,
        "status": attempt.status,
        "conclusion": attempt.conclusion,
        "hitTimeLimit": attempt.hit_time_limit,
        "url": attempt.url,
        "start": attempt.started,
        "end": attempt.ended,
        "live": attempt.ended.is_none() && live_from.is_some_and(|from| attempt.seen >= from),
        "failedAt": failed_at,
        "running": list(running),
        "waiting": list(waiting),
    }))
}

/// 相関図の答えの `ci` の欄。`lanes` は、この図に在る筋の Key（見せる字）。
pub fn build<'a>(
    ci: &Ci,
    window: (i64, i64),
    now: i64,
    lanes: impl IntoIterator<Item = &'a str>,
) -> Value {
    let record = match ci {
        Ci::Unset => return json!({"state": "unset", "attempts": []}),
        Ci::Unreadable(why) => {
            return json!({"state": "unreadable", "note": why, "attempts": []});
        }
        Ci::Read(record) => record,
    };
    let lanes: HashMap<String, &str> = lanes
        .into_iter()
        .map(|key| (key.to_ascii_lowercase(), key))
        .collect();
    // 「今走っている」と言えるのは、窓が今まで届いていて、収集が止まっておらず、近ごろ見た試みだけ。
    let live_from = (window.1 >= now && record.state != State::Stopped).then_some(now - FRESH);
    let mut attempts: Vec<&Attempt> = record.attempts.iter().collect();
    attempts.sort_by(|a, b| {
        (a.started, &a.repo, a.run, a.number).cmp(&(b.started, &b.repo, b.run, b.number))
    });
    // 1 度も取れていない repo が在れば、「どこまで」は言えない（repo ごとの時刻は返す）。
    let until = record
        .repos
        .iter()
        .map(|r| r.until)
        .collect::<Option<Vec<_>>>()
        .and_then(|all| all.into_iter().min());
    let since = record
        .repos
        .iter()
        .filter_map(|r| r.since)
        .max()
        .filter(|since| *since > window.0);
    json!({
        "state": match record.state {
            State::Running => "running",
            State::Waiting => "waiting",
            State::Stopped => "stopped",
        },
        "stateSince": record.state_since,
        "until": until,
        "since": since,
        "resumes": record.resumes.filter(|at| record.state == State::Waiting && *at > now),
        "repos": record
            .repos
            .iter()
            .map(|r| json!({"name": r.name, "until": r.until, "since": r.since, "failures": r.failures}))
            .collect::<Vec<_>>(),
        "attempts": attempts
            .into_iter()
            .filter_map(|a| drawn(a, window, live_from, &lanes))
            .collect::<Vec<_>>(),
        "truncated": record.truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-17T00:00:00Z。
    const T0: i64 = 1_797_465_600_000;
    const MINUTE: i64 = 60_000;
    const HOUR: i64 = 60 * MINUTE;
    const WINDOW: Span = (T0, T0 + 24 * HOUR);

    const fn m(minutes: i64) -> i64 {
        T0 + minutes * MINUTE
    }

    /// 10 分から 20 分まで動いて通った試み。
    fn attempt() -> Attempt {
        Attempt {
            repo: "o/r".to_owned(),
            run: 7,
            number: 1,
            workflow: ".github/workflows/ci.yml".to_owned(),
            event: "pull_request".to_owned(),
            branch: Some("ai-47/impl".to_owned()),
            status: "completed".to_owned(),
            conclusion: Some("success".to_owned()),
            started: m(10),
            ended: Some(m(20)),
            jobs_known: true,
            seen: m(20),
            running: vec![(m(10), Some(m(20)))],
            ..Attempt::default()
        }
    }

    fn record(attempts: Vec<Attempt>) -> Record {
        Record {
            state: State::Running,
            state_since: Some(T0),
            resumes: None,
            repos: vec![Repo {
                name: "o/r".to_owned(),
                until: Some(m(60)),
                since: Some(T0 - HOUR),
                failures: 0,
            }],
            attempts,
            truncated: false,
        }
    }

    fn answer(record: Record) -> Value {
        build(&Ci::Read(record), WINDOW, m(61), ["AI-47", "t-x7k2"])
    }

    fn one(attempt: Attempt) -> Value {
        let mut answer = answer(record(vec![attempt]));
        assert_eq!(answer["attempts"].as_array().unwrap().len(), 1);
        answer["attempts"][0].take()
    }

    fn span(start: i64, end: i64) -> Value {
        json!({"start": m(start), "end": m(end)})
    }

    #[test]
    fn branch_の名から_key_を読む() {
        for (branch, key) in [
            ("ai-47/impl", Some("ai-47")),
            ("AI-47/impl", Some("AI-47")),
            ("t-x7k2/a/b", Some("t-x7k2")),
            ("gh-12/fix", Some("gh-12")),
            ("hexascope-9/plan", Some("hexascope-9")),
            ("main", None),
            ("ai-47", None),
            ("ai-47/", None),
            ("t-x7k/impl", None),
            ("t-x7k22/impl", None),
            ("ai-/impl", None),
            ("a-1/impl", None),
            ("1a-1/impl", None),
            ("dependabot/npm_and_yarn/x-1", None),
            ("日本-1/impl", None),
        ] {
            assert_eq!(key_of_branch(branch), key, "{branch}");
        }
    }

    #[test]
    fn push_の試みは_merge_の_commit_の_1_行目から_key_を読む() {
        let on_main = |title: &str| Attempt {
            event: "push".to_owned(),
            branch: Some("main".to_owned()),
            title: Some(title.to_owned()),
            ..attempt()
        };
        let merged = one(on_main("Merge pull request #467 from owner/t-x7k2/rewait"));
        assert_eq!(merged["key"], "t-x7k2");
        assert_eq!(merged["lane"], "t-x7k2");
        for title in [
            "版を上げる (#12)",
            "Merge pull request #1 from owner/main",
            "Merge branch 'ai-47/impl'",
        ] {
            assert_eq!(one(on_main(title))["key"], Value::Null, "{title}");
        }
        // push でない run の題は、その時の main の頭の物で、その run の課題ではない。
        let other = one(Attempt {
            event: "workflow_run".to_owned(),
            ..on_main("Merge pull request #467 from owner/t-x7k2/rewait")
        });
        assert_eq!(other["key"], Value::Null);
    }

    #[test]
    fn 定期の_run_と手で起こした_run_は_課題に結ばない() {
        for event in ["schedule", "workflow_dispatch"] {
            for branch in ["main", "ai-47/impl"] {
                let unbound = one(Attempt {
                    event: event.to_owned(),
                    branch: Some(branch.to_owned()),
                    title: Some("Merge pull request #467 from owner/t-x7k2/rewait".to_owned()),
                    ..attempt()
                });
                assert_eq!(unbound["key"], Value::Null, "{event} {branch}");
                assert_eq!(unbound["lane"], Value::Null, "{event} {branch}");
            }
        }
    }

    #[test]
    fn 筋は大小を見ずに合わせ_図に無い課題は_key_だけを返す() {
        let known = one(attempt());
        assert_eq!(known["key"], "ai-47");
        assert_eq!(known["lane"], "AI-47");
        let absent = one(Attempt {
            branch: Some("ai-48/impl".to_owned()),
            ..attempt()
        });
        assert_eq!(absent["key"], "ai-48");
        assert_eq!(absent["lane"], Value::Null);
    }

    #[test]
    fn runner_待ちは_どの_job_も動かない_3_分より長い間だけを返す() {
        let waited = one(Attempt {
            started: m(0),
            ended: Some(m(40)),
            // 0〜3 分（ちょうど 3 分は描かない）・5〜20 分（うち 10〜12 分は動いていた）・30〜34 分（実行の中）。
            waiting: vec![
                (m(30), Some(m(34))),
                (m(0), Some(m(3))),
                (m(5), Some(m(20))),
            ],
            running: vec![
                (m(3), Some(m(5))),
                (m(10), Some(m(12))),
                (m(20), Some(m(40))),
            ],
            ..attempt()
        });
        assert_eq!(waited["waiting"], json!([span(5, 10), span(12, 20)]));
        assert_eq!(
            waited["running"],
            json!([span(3, 5), span(10, 12), span(20, 40)])
        );
    }

    #[test]
    fn 待ちの長さは_窓で切る前の物で判じる() {
        let before = one(Attempt {
            started: T0 - 10 * MINUTE,
            waiting: vec![(T0 - 10 * MINUTE, Some(m(1)))],
            running: vec![(m(1), Some(m(2)))],
            ended: Some(m(2)),
            ..attempt()
        });
        assert_eq!(before["waiting"], json!([span(0, 1)]));
    }

    #[test]
    fn 終わっていない試みは_最後に見た時刻で切る() {
        let live = one(Attempt {
            status: "in_progress".to_owned(),
            conclusion: None,
            ended: None,
            seen: m(55),
            running: vec![(m(10), None)],
            ..attempt()
        });
        assert_eq!(live["live"], true);
        assert_eq!(live["end"], Value::Null);
        assert_eq!(live["running"], json!([span(10, 55)]));
    }

    #[test]
    fn 収集が動いていても_しばらく見ていない試みは_走っているとしない() {
        let seen = |seen: i64, state: State| {
            let open = Attempt {
                status: "in_progress".to_owned(),
                conclusion: None,
                ended: None,
                seen,
                running: vec![(m(10), None)],
                ..attempt()
            };
            answer(Record {
                state,
                ..record(vec![open])
            })["attempts"][0]
                .take()
        };
        // 今は 61 分。境は 10 分前。
        for state in [State::Running, State::Waiting] {
            assert_eq!(seen(m(51), state)["live"], true, "{state:?}");
            let old = seen(m(51) - 1, state);
            assert_eq!(old["live"], false, "{state:?}");
            assert_eq!(old["end"], Value::Null);
        }
    }

    #[test]
    fn 過去の窓と_収集が止まっている時は_終わっていない試みを走っているとしない() {
        let open = || Attempt {
            status: "in_progress".to_owned(),
            conclusion: None,
            ended: None,
            seen: m(55),
            running: vec![(m(10), None)],
            ..attempt()
        };
        let past = build(
            &Ci::Read(record(vec![open()])),
            (T0, m(20)),
            m(61),
            ["AI-47"],
        );
        assert_eq!(past["attempts"][0]["live"], false);
        assert_eq!(past["attempts"][0]["running"], json!([span(10, 20)]));
        let stopped = answer(Record {
            state: State::Stopped,
            ..record(vec![open()])
        });
        assert_eq!(stopped["attempts"][0]["live"], false);
        assert_eq!(stopped["attempts"][0]["end"], Value::Null);
        assert_eq!(stopped["attempts"][0]["running"], json!([span(10, 55)]));
    }

    #[test]
    fn job_の中身がまだ無ければ_試みの状態から_1_本にする() {
        let bare = |status: &str, ended: Option<i64>| Attempt {
            status: status.to_owned(),
            conclusion: None,
            ended,
            jobs_known: false,
            seen: m(30),
            running: Vec::new(),
            ..attempt()
        };
        let running = one(bare("in_progress", None));
        assert_eq!(running["running"], json!([span(10, 30)]));
        assert_eq!(running["waiting"], json!([]));
        let queued = one(bare("queued", None));
        assert_eq!(queued["running"], json!([]));
        assert_eq!(queued["waiting"], json!([span(10, 30)]));
        assert_eq!(
            one(bare("requested", None))["waiting"],
            json!([span(10, 30)])
        );
        // 承認や並びの待ちは、runner の待ちではない。
        for other in ["waiting", "pending"] {
            let held = answer(record(vec![bare(other, None)]));
            assert_eq!(held["attempts"], json!([]), "{other}");
        }
        let ended = one(bare("completed", Some(m(20))));
        assert_eq!(ended["running"], json!([span(10, 20)]));
        // 待ち始めて 3 分までは、描く物が無い。
        let fresh = Attempt {
            seen: m(13),
            ..bare("queued", None)
        };
        assert_eq!(answer(record(vec![fresh]))["attempts"], json!([]));
    }

    #[test]
    fn 落ちた印は_落ちと時間の上限に付け_ほかの取り消しには付けない() {
        let ended = |conclusion: &str, hit_time_limit: bool| {
            one(Attempt {
                conclusion: Some(conclusion.to_owned()),
                hit_time_limit,
                ..attempt()
            })["failedAt"]
                .take()
        };
        for conclusion in ["failure", "timed_out", "startup_failure"] {
            assert_eq!(ended(conclusion, false), m(20), "{conclusion}");
        }
        assert_eq!(ended("cancelled", true), m(20));
        for conclusion in ["success", "cancelled", "skipped", "action_required"] {
            assert_eq!(ended(conclusion, false), Value::Null, "{conclusion}");
        }
    }

    #[test]
    fn 窓に掛からない試みと_job_がみな飛ばされた試みは返さず_区間の無い落ちは返す() {
        let outside = Attempt {
            started: T0 - 20 * MINUTE,
            ended: Some(T0 - 10 * MINUTE),
            running: vec![(T0 - 20 * MINUTE, Some(T0 - 10 * MINUTE))],
            conclusion: Some("failure".to_owned()),
            ..attempt()
        };
        let skipped = Attempt {
            conclusion: Some("skipped".to_owned()),
            running: Vec::new(),
            ..attempt()
        };
        assert_eq!(
            answer(record(vec![outside, skipped]))["attempts"],
            json!([])
        );
        let broken = one(Attempt {
            conclusion: Some("startup_failure".to_owned()),
            running: Vec::new(),
            ..attempt()
        });
        assert_eq!(broken["failedAt"], m(20));
        // 窓より後に落ちた試みは、窓の中の実行だけを返す。
        let later = one(Attempt {
            ended: Some(WINDOW.1 + HOUR),
            running: vec![(m(10), Some(WINDOW.1 + HOUR))],
            conclusion: Some("failure".to_owned()),
            ..attempt()
        });
        assert_eq!(later["failedAt"], Value::Null);
        assert_eq!(later["running"][0]["end"], WINDOW.1);
    }

    #[test]
    fn 端の_1_行は_最も古い取り終わりと_窓に掛かる記録の始まりを返す() {
        let mut two = record(Vec::new());
        two.repos.push(Repo {
            name: "o/late".to_owned(),
            until: Some(m(50)),
            since: Some(m(5)),
            failures: 2,
        });
        let both = answer(two.clone());
        assert_eq!(both["state"], "running");
        assert_eq!(both["until"], m(50));
        assert_eq!(both["since"], m(5));
        assert_eq!(both["repos"][1]["failures"], 2);
        // 1 度も取れていない repo が在れば、どこまでかは言わない。
        two.repos[1].until = None;
        assert_eq!(answer(two)["until"], Value::Null);
        // 記録の始まりが窓より前なら返さない。測る repo が無くても落ちない。
        assert_eq!(answer(record(Vec::new()))["since"], Value::Null);
        let mut none = record(Vec::new());
        none.repos.clear();
        assert_eq!(answer(none)["until"], Value::Null);
    }

    #[test]
    fn 再開の時刻は_待っていて_まだ来ていない時だけ返す() {
        let at = |state: State, resumes: i64| {
            answer(Record {
                state,
                resumes: Some(resumes),
                ..record(Vec::new())
            })["resumes"]
                .take()
        };
        assert_eq!(at(State::Waiting, m(80)), m(80));
        assert_eq!(at(State::Waiting, m(60)), Value::Null);
        assert_eq!(at(State::Stopped, m(80)), Value::Null);
    }

    #[test]
    fn 設定が無い時と読めない時は_試みを空で返す() {
        let of = |ci: &Ci| build(ci, WINDOW, m(61), []);
        assert_eq!(of(&Ci::Unset), json!({"state": "unset", "attempts": []}));
        let why = json!({"message": "m", "code": "network.ciNote.unreadable", "values": {}});
        assert_eq!(
            of(&Ci::Unreadable(why.clone())),
            json!({"state": "unreadable", "note": why, "attempts": []})
        );
    }

    #[test]
    fn 試みは始まりの順に並べ_与えた順に依らない() {
        let late = Attempt {
            run: 8,
            started: m(30),
            ended: Some(m(31)),
            running: vec![(m(30), Some(m(31)))],
            ..attempt()
        };
        let again = Attempt {
            number: 2,
            ..attempt()
        };
        let a = answer(record(vec![late.clone(), again.clone(), attempt()]));
        let b = answer(record(vec![attempt(), again, late]));
        assert_eq!(a, b);
        assert_eq!(a["attempts"][0]["attempt"], 1);
        assert_eq!(a["attempts"][2]["run"], "8");
    }
}
