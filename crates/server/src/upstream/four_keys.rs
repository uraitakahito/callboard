//! four-keys（開発の 4 つの数: デプロイの頻度・変更のリードタイム・変更障害率・復元時間）を呼ぶ所（決まりは [`super`]）。
//! 聞く先は任意（`CALLBOARD_FOUR_KEYS_URL`）。four-keys は画面を持たず、callboard と hexascope が API を読んで描く（t-9gxu）。
use four_keys_client::Client;
use four_keys_client::config::retry::RetryConfig;
use four_keys_client::config::timeout::TimeoutConfig;
use four_keys_client::config::{BehaviorVersion, Config};

use super::{Health, TIMEOUT, ask, http_client, reason, unreadable, within};
use crate::ui::i18n::Text;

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
}
