//! four-keys（開発の 4 つの数: デプロイの頻度・変更のリードタイム・変更障害率・復元時間）を呼ぶ所（決まりは [`super`]）。
//! 聞く先は任意（`CALLBOARD_FOUR_KEYS_URL`）。four-keys は画面を持たず、callboard と hexascope が API を読んで描く（t-9gxu）。
use four_keys_client::Client;
use four_keys_client::config::retry::RetryConfig;
use four_keys_client::config::timeout::TimeoutConfig;
use four_keys_client::config::{BehaviorVersion, Config};
use four_keys_client::error::{ProvideErrorMetadata, SdkError};
pub use four_keys_client::operation::get_metrics::GetMetricsOutput;
pub use four_keys_client::operation::get_sync_state::GetSyncStateOutput;
pub use four_keys_client::operation::list_changes::ListChangesOutput;
pub use four_keys_client::operation::list_gaps::ListGapsOutput;
pub use four_keys_client::operation::list_incidents::ListIncidentsOutput;
pub use four_keys_client::operation::list_repos::ListReposOutput;

use super::{Failure, Health, SLOW, TIMEOUT, ask, http_client, reason, unreadable, within};
use crate::ui::i18n::Text;

/// repo 1 つの取り込みの回（repo の名と、回ごとの種類・終わりの時）。
pub type SyncStates = (String, Vec<(String, i64)>);

/// 呼ぶ先の名（記録と、画面の訳に書く）。
pub const FOUR_KEYS: &str = "four-keys";

/// four-keys の聞く先と、呼ぶ client。
#[derive(Clone, Debug)]
pub struct FourKeys {
    api: String,
    client: Client,
}

impl FourKeys {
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

    /// 生きているかを聞く（GetHealth）。聞けなければ、その訳。
    pub async fn health(&self) -> Result<Health, Text> {
        within(FOUR_KEYS, &self.api, async {
            let output = self
                .client
                .get_health()
                .customize()
                .mutate_request(ask())
                .send()
                .await
                .map_err(|e| reason(FOUR_KEYS, &self.api, &e))?;
            // 生成した client は、答えに無い `@required` の欄を既定の値（空の字）で埋める。status が ok でない答えは、読めない物とする。
            if output.status() != "ok" || output.version().is_empty() {
                return Err(unreadable(FOUR_KEYS, &self.api));
            }
            Ok(Health {
                version: output.version().to_owned(),
            })
        })
        .await
    }

    /// 4 つの数（GetMetrics。repo を付けないので、みなの repo）。`from`・`to` は窓（[`crate::ui`] の Four Keys の頁が 1 度決めた物）。
    /// `recorded_only` なら、推し量りを使わない答え（`recordedOnly=true`）。既定の時は引数を付けない。
    pub async fn metrics(
        &self,
        from: aws_smithy_types::DateTime,
        to: aws_smithy_types::DateTime,
        recorded_only: bool,
    ) -> Result<GetMetricsOutput, Failure> {
        self.client
            .get_metrics()
            .set_recorded_only(recorded_only.then_some(true))
            .from(from)
            .to(to)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// merge した変更とリードタイム（ListChanges。窓は merge の時）。
    pub async fn changes(
        &self,
        from: aws_smithy_types::DateTime,
        to: aws_smithy_types::DateTime,
    ) -> Result<ListChangesOutput, Failure> {
        self.client
            .list_changes()
            .from(from)
            .to(to)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// 開いている障害（ListIncidents の `open=true`）。
    pub async fn open_incidents(&self) -> Result<ListIncidentsOutput, Failure> {
        self.client
            .list_incidents()
            .open(true)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// 記し忘れの候補（ListGaps）。
    pub async fn gaps(&self) -> Result<ListGapsOutput, Failure> {
        self.client
            .list_gaps()
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// 測る repo（ListRepos）。
    pub async fn repos(&self) -> Result<ListReposOutput, Failure> {
        self.client
            .list_repos()
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// repo 1 つの取り込みの今（GetSyncState）。`repo` は `owner/name`（ListRepos の答えの名）。
    pub async fn sync_state(&self, repo: &str) -> Result<GetSyncStateOutput, Failure> {
        let (owner, name) = repo.split_once('/').unwrap_or((repo, ""));
        self.client
            .get_sync_state()
            .owner(owner)
            .name(name)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// 測る repo を読み（ListRepos）、repo ごとの取り込みの今（GetSyncState）を並べて読む。合わせて [`TIMEOUT`] まで待つ
    /// （2 度続けて読むので、1 つの問いの時間切れだけでは、callboard 自身の時間切れを越えうる）。1 つでも聞けなければ、その訳。
    /// 答えは repo の名（`owner/name`）と、その取り込みの回の種類と終わりの時（UNIX の秒）。
    pub async fn sync_states(&self) -> Result<Vec<SyncStates>, Failure> {
        let all = async {
            let repos = self.repos().await?;
            futures_util::future::join_all(repos.repos.iter().map(|r| async {
                self.sync_state(&r.name).await.map(|state| {
                    let runs = state
                        .runs
                        .iter()
                        .map(|run| (run.kind.clone(), run.finished_at.secs()))
                        .collect();
                    (r.name.clone(), runs)
                })
            }))
            .await
            .into_iter()
            .collect()
        };
        match tokio::time::timeout(TIMEOUT, all).await {
            Ok(states) => states,
            Err(_) => {
                tracing::warn!(
                    upstream = FOUR_KEYS,
                    api = self.api,
                    error = "sync-state timeout",
                    "呼ぶ先に聞けない"
                );
                Err(Failure::Unavailable(Text::new(SLOW)))
            }
        }
    }

    /// 聞けなかった訳。four-keys の操作の誤りの型は、検査の誤り（400 `ValidationException`）を持たない（生成した client では
    /// `Unhandled`）ので、誤りの code で見て [`Failure::Rejected`] に写す。404 `NotFound` は [`Failure::NotFound`]。
    fn failure<E>(&self, e: &SdkError<E, four_keys_client::config::http::HttpResponse>) -> Failure
    where
        E: ProvideErrorMetadata + std::error::Error + Send + Sync + 'static,
    {
        match e.as_service_error() {
            Some(service) if service.code() == Some("ValidationException") => {
                Failure::Rejected(service.message().unwrap_or_default().to_owned())
            }
            Some(service) if service.code() == Some("NotFound") => Failure::NotFound,
            _ => Failure::Unavailable(reason(FOUR_KEYS, &self.api, e)),
        }
    }
}
