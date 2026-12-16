//! actions-stopwatch（GitHub Actions の run が、いつ待ち、いつ動いたかの記録）を呼ぶ所（決まりは [`super`]）。
//! 聞く先は任意（`CALLBOARD_ACTIONS_STOPWATCH_URL`）。相関図が、期間の試みと収集の様子を読んで帯を描く（ACTSW-1）。
use std::time::Duration;

use actions_stopwatch_client::Client;
use actions_stopwatch_client::config::retry::RetryConfig;
use actions_stopwatch_client::config::timeout::TimeoutConfig;
use actions_stopwatch_client::config::{BehaviorVersion, Config};
pub use actions_stopwatch_client::operation::get_collector_state::GetCollectorStateOutput;
pub use actions_stopwatch_client::types::{Repo, RunTimeline, Span};
use aws_smithy_types::DateTime;

use super::{SLOW, TIMEOUT, ask, http_client, reason};
use crate::ui::i18n::Text;

/// 呼ぶ先の名（記録と、画面の訳に書く）。
pub const ACTIONS_STOPWATCH: &str = "actions-stopwatch";

/// 相関図が待つ長さ（3 つの読みと、その頁の全部で）。CI の帯が無くても図は読めるので、図を長く待たせない。
pub const DRAW_TIMEOUT: Duration = Duration::from_secs(1);

/// 試みを引く 1 頁の数（actions-stopwatch の上限）と、引く頁の上限。越えたら、そこで止める（[`Reading::truncated`]）。
const PAGE_SIZE: i32 = 1000;
const MAX_PAGES: usize = 10;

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
        }
    }

    /// 期間の記録を、合わせて [`DRAW_TIMEOUT`] まで待って読む。1 つでも聞けなければ、その訳。
    pub async fn read(&self, from: DateTime, to: DateTime) -> Result<Reading, Text> {
        let all = async {
            let (state, repos, (timelines, truncated)) =
                tokio::try_join!(self.state(), self.repos(), self.timelines(from, to))?;
            Ok(Reading {
                state,
                repos,
                timelines,
                truncated,
            })
        };
        match tokio::time::timeout(DRAW_TIMEOUT, all).await {
            Ok(reading) => reading,
            Err(_) => {
                tracing::warn!(
                    upstream = ACTIONS_STOPWATCH,
                    api = self.api,
                    error = "read timeout",
                    "呼ぶ先に聞けない"
                );
                Err(Text::new(SLOW))
            }
        }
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

    /// 期間に掛かる試み（ListRunTimelines）と、頁の上限で止めたか。
    async fn timelines(
        &self,
        from: DateTime,
        to: DateTime,
    ) -> Result<(Vec<RunTimeline>, bool), Text> {
        let mut timelines = Vec::new();
        let mut next = None;
        for _ in 0..MAX_PAGES {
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
                return Ok((timelines, false));
            }
        }
        Ok((timelines, true))
    }
}
