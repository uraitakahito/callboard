//! actions-stopwatch（GitHub Actions の run が、いつ待ち、いつ動いたかの記録）を呼ぶ所（決まりは [`super`]）。
//! 聞く先は任意（`CALLBOARD_ACTIONS_STOPWATCH_URL`）。相関図が、期間の試みと収集の様子を読んで帯を描く（ACTSW-1）。
use std::collections::HashSet;
use std::time::Duration;

use actions_stopwatch_client::Client;
use actions_stopwatch_client::config::retry::RetryConfig;
use actions_stopwatch_client::config::timeout::TimeoutConfig;
use actions_stopwatch_client::config::{BehaviorVersion, Config};
pub use actions_stopwatch_client::operation::get_collector_state::GetCollectorStateOutput;
pub use actions_stopwatch_client::types::{Repo, RunTimeline, Span};
use aws_smithy_types::DateTime;
use tokio::time::Instant;

use super::{SLOW, TIMEOUT, ask, http_client, reason};
use crate::ui::i18n::Text;

/// 呼ぶ先の名（記録と、画面の訳に書く）。
pub const ACTIONS_STOPWATCH: &str = "actions-stopwatch";

/// 相関図が待つ長さ（3 つの読みと、その頁の全部で）。CI の帯が無くても図は読めるので、図を長く待たせない。
pub const DRAW_TIMEOUT: Duration = Duration::from_secs(1);

/// 試みを引く 1 頁の数（actions-stopwatch の上限）と、引く試みの上限。越えたら、そこで止める（[`Reading::truncated`]）。
const PAGE_SIZE: i32 = 1000;
const MAX_ATTEMPTS: usize = 10_000;
/// 期間を分けて読む長さ（1 日）。
const SLICE_SECS: i64 = 24 * 60 * 60;

/// 期間の記録（ListRunTimelines の全部の頁・GetCollectorState・ListRepos）。
#[derive(Clone, Debug)]
pub struct Reading {
    pub state: GetCollectorStateOutput,
    pub repos: Vec<Repo>,
    pub timelines: Vec<RunTimeline>,
    pub truncated: bool,
}

/// actions-stopwatch の聞く先と、呼ぶ client。
#[derive(Clone, Debug)]
pub struct ActionsStopwatch {
    api: String,
    client: Client,
    /// 引く試みの上限（[`MAX_ATTEMPTS`]。試験では小さくする）。
    max_attempts: usize,
}

impl ActionsStopwatch {
    /// `api` は聞く先（`http://<host>:<port>`）。
    pub fn new(api: &str) -> Self {
        let config = Config::builder()
            .behavior_version(BehaviorVersion::latest())
            .endpoint_url(api)
            .http_client(http_client())
            .retry_config(RetryConfig::disabled())
            .timeout_config(TimeoutConfig::builder().operation_timeout(TIMEOUT).build())
            .build();
        Self {
            api: api.to_owned(),
            client: Client::from_conf(config),
            max_attempts: MAX_ATTEMPTS,
        }
    }

    /// 期間の記録を、合わせて [`DRAW_TIMEOUT`] まで待って読む。1 つでも聞けなければ、その訳。
    pub async fn read(&self, from: DateTime, to: DateTime) -> Result<Reading, Text> {
        let deadline = Instant::now() + DRAW_TIMEOUT;
        let (state, repos, (timelines, truncated)) = tokio::try_join!(
            self.in_time(deadline, self.state()),
            self.in_time(deadline, self.repos()),
            self.timelines(from, to, deadline),
        )?;
        Ok(Reading {
            state,
            repos,
            timelines,
            truncated,
        })
    }

    /// `ask` を `deadline` まで待つ。過ぎれば、その訳（記録にも残す）。
    async fn in_time<T>(
        &self,
        deadline: Instant,
        ask: impl Future<Output = Result<T, Text>>,
    ) -> Result<T, Text> {
        tokio::time::timeout_at(deadline, ask)
            .await
            .unwrap_or_else(|_| {
                tracing::warn!(
                    upstream = ACTIONS_STOPWATCH,
                    api = self.api,
                    error = "read timeout",
                    "呼ぶ先に聞けない"
                );
                Err(Text::new(SLOW))
            })
    }

    /// 収集の様子（GetCollectorState）。
    async fn state(&self) -> Result<GetCollectorStateOutput, Text> {
        self.client
            .get_collector_state()
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| reason(ACTIONS_STOPWATCH, &self.api, &e))
    }

    /// 測る repo（ListRepos）。
    async fn repos(&self) -> Result<Vec<Repo>, Text> {
        self.client
            .list_repos()
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map(|output| output.repos)
            .map_err(|e| reason(ACTIONS_STOPWATCH, &self.api, &e))
    }

    /// 期間に掛かる試み（ListRunTimelines）と、途中で止めたか。
    ///
    /// 答えは古い順なので、期間を [`SLICE_SECS`] ごとに分けて新しい方から読み、数か時間の上限で止めた時は新しい方を残す
    /// （CI の待ちに気づくための図なので、欠けてよいのは古い方）。読み終えていない分は、間が抜けるので捨てる。
    /// 1 つでも読み終えた後（試みが無い日でも）は、その先が聞けなくても、読み終えた分を返す。
    /// いちばん新しい 1 日だけで数の上限を越えた時だけは、その日の古い方が残る。
    async fn timelines(
        &self,
        from: DateTime,
        to: DateTime,
        deadline: Instant,
    ) -> Result<(Vec<RunTimeline>, bool), Text> {
        let mut timelines = Vec::new();
        let mut seen = HashSet::new();
        let mut any_read = false;
        for (start, end) in slices(from, to) {
            let room = self.max_attempts.saturating_sub(timelines.len());
            let (slice, whole) = match self.in_time(deadline, self.slice(start, end, room)).await {
                Ok(slice) => slice,
                Err(_) if any_read => return Ok((timelines, true)),
                Err(why) => return Err(why),
            };
            if !whole && !timelines.is_empty() {
                return Ok((timelines, true));
            }
            // 境をまたぐ試みは、両方の分に入る。
            timelines.extend(
                slice
                    .into_iter()
                    .filter(|t| seen.insert((t.repo.clone(), t.run_id, t.attempt))),
            );
            if !whole {
                return Ok((timelines, true));
            }
            any_read = true;
        }
        Ok((timelines, false))
    }

    /// 期間の 1 つの分に掛かる試みを、`room` を越えない頁まで。みな読めたかも返す。
    async fn slice(
        &self,
        from: DateTime,
        to: DateTime,
        room: usize,
    ) -> Result<(Vec<RunTimeline>, bool), Text> {
        let mut timelines = Vec::new();
        let mut next = None;
        while timelines.len() < room {
            let page = self
                .client
                .list_run_timelines()
                .from(from)
                .to(to)
                .max_results(PAGE_SIZE)
                .set_next_token(next)
                .customize()
                .mutate_request(ask())
                .send()
                .await
                .map_err(|e| reason(ACTIONS_STOPWATCH, &self.api, &e))?;
            timelines.extend(page.timelines);
            next = page.next_token;
            if next.is_none() {
                return Ok((timelines, true));
            }
        }
        Ok((timelines, false))
    }
}

/// 期間を、終わりから [`SLICE_SECS`] ごとに分ける（新しい方から。最後の分は短いことがある）。
fn slices(from: DateTime, to: DateTime) -> impl Iterator<Item = (DateTime, DateTime)> {
    let mut end = to;
    std::iter::from_fn(move || {
        (end > from).then(|| {
            let start = DateTime::from_secs_and_nanos(end.secs() - SLICE_SECS, end.subsec_nanos());
            let slice = (start.max(from), end);
            end = slice.0;
            slice
        })
    })
}

#[cfg(test)]
mod tests {
    use axum::extract::RawQuery;
    use axum::http::{StatusCode, header::CONTENT_TYPE};
    use axum::response::IntoResponse;
    use axum::{Router, routing::get};
    use serde_json::{Value, json};

    use super::*;

    const DAY: i64 = SLICE_SECS;

    /// 古い日を聞かれた時の、偽の server の応え方。
    #[derive(Clone, Copy)]
    enum Old {
        /// 応えない。
        Silent,
        /// 500 を返す。
        Broken,
    }

    /// 始まりと終わり（日）が `runs` の試みを、聞かれた期間に掛かる物だけ、古い順に 2 つずつの頁で返す。
    /// 期間の始めが `until` 日より前なら、`old` のとおりにする。
    async fn fake(runs: &'static [(f64, f64)], until: i64, old: Old) -> ActionsStopwatch {
        let answer = move |RawQuery(q): RawQuery| async move {
            let q = q.unwrap_or_default();
            let of = |name: &str| {
                q.split('&')
                    .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
            };
            let day = |name: &str| {
                let text = of(name).unwrap().replace("%3A", ":");
                let at = DateTime::from_str(&text, aws_smithy_types::date_time::Format::DateTime);
                at.unwrap().secs() as f64 / DAY as f64
            };
            let (from, to) = (day("from"), day("to"));
            if from < until as f64 {
                match old {
                    Old::Silent => std::future::pending::<()>().await,
                    Old::Broken => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            }
            let hits: Vec<Value> = (1..)
                .zip(runs)
                .filter(|(_, (start, end))| *start < to && *end > from)
                .map(|(id, (start, _))| {
                    json!({
                        "repo": "octo/hello", "runId": id, "attempt": 1, "runNumber": id,
                        "workflow": "ci", "event": "push", "status": "completed", "url": "https://example.com/",
                        "startedAt": DateTime::from_secs((start * DAY as f64) as i64).to_string(),
                        "hitTimeLimit": false, "jobsKnown": true, "seenAt": "1970-01-09T00:00:00Z",
                        "waiting": [], "running": [],
                    })
                })
                .collect();
            let skip: usize = of("nextToken").map_or(0, |t| t.parse().unwrap());
            let mut body = json!({"timelines": hits.iter().skip(skip).take(2).collect::<Vec<_>>()});
            if hits.len() > skip + 2 {
                body["nextToken"] = json!((skip + 2).to_string());
            }
            ([(CONTENT_TYPE, "application/json")], body.to_string()).into_response()
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = format!("http://{}", listener.local_addr().unwrap());
        let router = Router::new().route("/api/run-timelines", get(answer));
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        ActionsStopwatch::new(&api)
    }

    /// 0 日から 3 日までを読んだ、試みの id（小さい順）と、途中で止めたか。
    async fn read(stopwatch: &ActionsStopwatch) -> (Vec<i64>, bool) {
        let (from, to) = (DateTime::from_secs(0), DateTime::from_secs(3 * DAY));
        let deadline = Instant::now() + DRAW_TIMEOUT;
        let (timelines, truncated) = stopwatch.timelines(from, to, deadline).await.unwrap();
        let mut ids: Vec<i64> = timelines.iter().map(|t| t.run_id).collect();
        ids.sort_unstable();
        (ids, truncated)
    }

    /// 1 日目に 1〜3、2 日目に 4・5、2 日目と 3 日目をまたぐ 6、3 日目に 7。
    const RUNS: &[(f64, f64)] = &[
        (0.1, 0.2),
        (0.3, 0.4),
        (0.5, 0.6),
        (1.1, 1.2),
        (1.3, 1.4),
        (1.9, 2.1),
        (2.5, 2.6),
    ];

    #[test]
    fn 期間を_終わりから_1_日ごとに分ける() {
        let at = DateTime::from_secs;
        let days: Vec<_> = slices(at(DAY / 2), at(2 * DAY)).collect();
        assert_eq!(days, [(at(DAY), at(2 * DAY)), (at(DAY / 2), at(DAY))]);
        assert_eq!(slices(at(5), at(5)).count(), 0);
    }

    #[tokio::test]
    async fn 境をまたぐ試みも_1_度だけ入れて_みな読む() {
        let all = (vec![1, 2, 3, 4, 5, 6, 7], false);
        assert_eq!(read(&fake(RUNS, 0, Old::Silent).await).await, all);
    }

    #[tokio::test]
    async fn 数の上限で止めたら_新しい日を残し_読み終えていない日は捨てる() {
        let mut stopwatch = fake(RUNS, 0, Old::Silent).await;
        stopwatch.max_attempts = 6;
        assert_eq!(read(&stopwatch).await, (vec![4, 5, 6, 7], true));
    }

    #[tokio::test]
    async fn 古い日が聞けなければ_読めた新しい日を残す() {
        for old in [Old::Silent, Old::Broken] {
            let stopwatch = fake(RUNS, 1, old).await;
            assert_eq!(read(&stopwatch).await, (vec![4, 5, 6, 7], true));
        }
    }

    #[tokio::test]
    async fn 読めた新しい日に試みが無くても_読めたとみなす() {
        let stopwatch = fake(&RUNS[..3], 1, Old::Silent).await;
        assert_eq!(read(&stopwatch).await, (vec![], true));
    }

    #[tokio::test]
    async fn いちばん新しい日が聞けなければ_訳を返す() {
        let stopwatch = fake(RUNS, 3, Old::Broken).await;
        let (from, to) = (DateTime::from_secs(0), DateTime::from_secs(3 * DAY));
        let deadline = Instant::now() + DRAW_TIMEOUT;
        assert!(stopwatch.timelines(from, to, deadline).await.is_err());
    }
}
