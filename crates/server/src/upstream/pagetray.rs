//! pagetray（メッセージの記録。3.0.0 から、ページと file を artifact-shelf に分けた。AI-59）を呼ぶ所（決まりは [`super`]）。
//! 新着の知らせは [`super::events`]。
use pagetray_client::Client;
use pagetray_client::config::retry::RetryConfig;
use pagetray_client::config::timeout::TimeoutConfig;
use pagetray_client::config::{BehaviorVersion, Config};
pub use pagetray_client::operation::get_message_facets::GetMessageFacetsOutput;
pub use pagetray_client::operation::list_messages::ListMessagesOutput;
pub use pagetray_client::types::{FacetCount, Message};

use super::events::Feed;
use super::{Failure, Health, TIMEOUT, ask, http_client, reason, unreadable, within};
use crate::ui::i18n::Text;

/// 呼ぶ先の名（記録と、画面の訳に書く）。
pub const PAGETRAY: &str = "pagetray";

/// pagetray の居場所と、呼ぶ client。
#[derive(Clone, Debug)]
pub struct Pagetray {
    /// 名・聞く先と、生の HTTP の client（新着の知らせが使う）。
    feed: Feed,
    client: Client,
}

/// メッセージの記録を探す条件（ListMessages の引数。画面が、空でない値だけを入れる）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MessageSearch {
    pub project: Option<String>,
    pub key: Option<String>,
    pub to: Option<String>,
    pub from: Option<String>,
    pub state: Option<String>,
    /// 探す字（本文・送り手・受け手に含む物）。
    pub q: Option<String>,
    /// 前の頁の答えの `nextToken`。
    pub after: Option<String>,
    /// 1 頁の数。
    pub limit: i32,
}

impl Pagetray {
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
            feed: Feed::new(PAGETRAY, api),
            client: Client::from_conf(config),
        }
    }

    /// 呼ぶ先の名（[`PAGETRAY`]）。
    pub fn name(&self) -> &'static str {
        self.feed.name
    }

    /// 新着の知らせを聞く所。
    pub fn feed(&self) -> &Feed {
        &self.feed
    }

    /// 生きているかを聞く（GetHealth）。聞けなければ、その訳。
    pub async fn health(&self) -> Result<Health, Text> {
        within(self.feed.name, &self.feed.api, async {
            let output = self
                .client
                .get_health()
                .customize()
                .mutate_request(ask())
                .send()
                .await
                .map_err(|e| reason(self.feed.name, &self.feed.api, &e))?;
            // 生成した client は、答えに無い `@required` の欄を既定の値（空の字）で埋める。status が ok でない答えは、読めない物とする。
            if output.status() != "ok" || output.version().is_empty() {
                return Err(unreadable(self.feed.name, &self.feed.api));
            }
            Ok(Health {
                version: output.version().to_owned(),
            })
        })
        .await
    }

    /// メッセージの記録を探す（ListMessages。送った時刻の新しい順）。pagetray が引数を断れば [`Failure::Rejected`]。
    pub async fn messages(&self, search: &MessageSearch) -> Result<ListMessagesOutput, Failure> {
        self.client
            .list_messages()
            .set_project(search.project.clone())
            .set_key(search.key.clone())
            .set_to(search.to.clone())
            .set_from(search.from.clone())
            .set_state(search.state.clone())
            .set_q(search.q.clone())
            .set_next_token(search.after.clone())
            .max_results(search.limit)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| match e.as_service_error() {
                Some(e) if e.is_validation_error() => {
                    Failure::Rejected(e.meta().message().unwrap_or_default().to_owned())
                }
                _ => Failure::Unavailable(reason(self.feed.name, &self.feed.api, &e)),
            })
    }

    /// メッセージの記録の、絞り込みの候補と件数（GetMessageFacets。pagetray 1.2.0 から）。数は置き場の全部。
    /// `to`・`from`・`key` は、今絞っている値（絞らない。候補に必ず入る）。
    pub async fn message_facets(
        &self,
        to: Option<&str>,
        from: Option<&str>,
        key: Option<&str>,
    ) -> Result<GetMessageFacetsOutput, Failure> {
        self.client
            .get_message_facets()
            .set_to(to.map(str::to_owned))
            .set_from(from.map(str::to_owned))
            .set_key(key.map(str::to_owned))
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| match e.as_service_error() {
                Some(e) if e.is_validation_error() => {
                    Failure::Rejected(e.meta().message().unwrap_or_default().to_owned())
                }
                _ => Failure::Unavailable(reason(self.feed.name, &self.feed.api, &e)),
            })
    }
}
