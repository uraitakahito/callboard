//! artifact-shelf（ページと file の置き場。pagetray から分けた server。AI-59）を呼ぶ所（決まりは [`super`]）。
//! ページの一覧・file の枠・上げる form は、ここに聞く。新着の知らせは [`super::events`]。
use artifact_shelf_client::Client;
use artifact_shelf_client::config::retry::RetryConfig;
use artifact_shelf_client::config::timeout::TimeoutConfig;
use artifact_shelf_client::config::{BehaviorVersion, Config};
pub use artifact_shelf_client::operation::get_file_rules::GetFileRulesOutput;
pub use artifact_shelf_client::operation::get_page_facets::GetPageFacetsOutput;
pub use artifact_shelf_client::operation::list_pages::ListPagesOutput;
pub use artifact_shelf_client::types::{FacetCount, File, Page, ReviewOf, Sender};
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use axum::response::Response;

use super::events::Feed;
use super::{Failure, Health, TIMEOUT, UNREACHABLE, ask, http_client, reason, unreadable, within};
use crate::errors::{reply, with_code};
use crate::ui::i18n::Text;

/// 呼ぶ先の名（記録と、画面の訳に書く）。
pub const ARTIFACT_SHELF: &str = "artifact-shelf";

/// artifact-shelf の居場所と、呼ぶ client。
#[derive(Clone, Debug)]
pub struct ArtifactShelf {
    /// 名・聞く先と、生の HTTP の client（新着の知らせと、file を上げる道が使う）。
    feed: Feed,
    /// browser が artifact-shelf を開く URL の頭（`http://<host>:<port>`。ページの本文と file の中身）。
    link: String,
    client: Client,
}

impl ArtifactShelf {
    /// `api` は聞く先、`link` は browser が開く URL の頭（どちらも `http://<host>:<port>`）。
    pub fn new(api: &str, link: &str) -> Self {
        let config = Config::builder()
            .behavior_version(BehaviorVersion::latest())
            .endpoint_url(api)
            .http_client(http_client())
            .retry_config(RetryConfig::disabled())
            .timeout_config(TimeoutConfig::builder().operation_timeout(TIMEOUT).build())
            .build();
        Self {
            feed: Feed::new(ARTIFACT_SHELF, api),
            link: link.to_owned(),
            client: Client::from_conf(config),
        }
    }

    /// browser が artifact-shelf を開く URL の頭（`http://<host>:<port>`）。
    pub fn link(&self) -> &str {
        &self.link
    }

    /// 呼ぶ先の名（[`ARTIFACT_SHELF`]）。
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
}

/// ページを探す条件（ListPages の引数。画面が、確かめた値だけを入れる）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageSearch {
    pub project: Option<String>,
    pub key: Option<String>,
    pub kind: Option<String>,
    pub role: Option<String>,
    /// workspace の ID。空の字も条件（書かずに置いたページ）。
    pub workspace: Option<String>,
    pub q: Option<String>,
    /// 返事の状態（`waiting`・`answered`）と、待ちの相手（`review`・`tpm`。Product Manager は書かない）。
    pub reply: Option<String>,
    pub on: Option<String>,
    pub verdict: Option<String>,
    /// 送り手（castlist のセッションの id）。
    pub session: Option<String>,
    /// 古い順に並べるか。
    pub oldest: bool,
    /// 前の頁の答えの `nextToken`。
    pub after: Option<String>,
    /// 1 頁の数。
    pub limit: i32,
}

/// 呼べなかった訳にする: artifact-shelf が引数を断った物は [`Failure::Rejected`]、ほかは [`Failure::Unavailable`]。
macro_rules! failed {
    ($self:ident) => {
        |e| match e.as_service_error() {
            Some(e) if e.is_validation_error() => {
                Failure::Rejected(e.meta().message().unwrap_or_default().to_owned())
            }
            _ => Failure::Unavailable(reason($self.feed.name, &$self.feed.api, &e)),
        }
    };
}

impl ArtifactShelf {
    /// ページを探す（ListPages。置いた時刻の新しい順が既定）。
    pub async fn pages(&self, search: &PageSearch) -> Result<ListPagesOutput, Failure> {
        self.client
            .list_pages()
            .set_project(search.project.clone())
            .set_key(search.key.clone())
            .set_kind(search.kind.clone())
            .set_role(search.role.clone())
            .set_workspace(search.workspace.clone())
            .set_q(search.q.clone())
            .set_reply(search.reply.clone())
            .set_on(search.on.clone())
            .set_verdict(search.verdict.clone())
            .set_session(search.session.clone())
            .set_sort(search.oldest.then(|| "createdAt".to_owned()))
            .set_next_token(search.after.clone())
            .max_results(search.limit)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(failed!(self))
            .and_then(|output| {
                self.check_senders(output.pages.iter().map(|p| p.sender.as_ref()))?;
                Ok(output)
            })
    }

    /// 送り手のセッション（artifact-shelf 1.1.0 で足した `session`。2.0.0 で前の名 `actor` を消した後も任意の欄）を確かめる。
    /// `session` は castlist の答えの無い送り手には無いので、無いのは誤りにしない（画面は「未確認」と出す）。在るのに id か名が空なら、
    /// 読めない答えとする。
    /// 生成した client は、`session` の中の `@required` の欄（id・名）が答えに無くても、空の字で埋めるため
    /// （castlist の新しい名の欄と同じ扱い。既定の値のまま使わない）。
    fn check_senders<'a>(
        &self,
        senders: impl IntoIterator<Item = Option<&'a Sender>>,
    ) -> Result<(), Failure> {
        let broken = senders
            .into_iter()
            .filter_map(|sender| sender?.session.as_ref())
            .any(|session| session.id.is_empty() || session.name.is_empty());
        if broken {
            return Err(Failure::Unavailable(unreadable(
                self.feed.name,
                &self.feed.api,
            )));
        }
        Ok(())
    }

    /// ページの、絞り込みの候補と件数・待ちの数（GetPageFacets。pagetray 1.3.0 から）。数は置き場の全部。
    pub async fn page_facets(&self) -> Result<GetPageFacetsOutput, Failure> {
        self.client
            .get_page_facets()
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| Failure::Unavailable(reason(self.feed.name, &self.feed.api, &e)))
    }

    /// 名指したページ（path）を見たレビューのページ（ListReviews。pagetray 1.3.0 から）。名指す物が無ければ、聞かずに空。
    pub async fn reviews(&self, targets: Vec<String>) -> Result<Vec<ReviewOf>, Failure> {
        if targets.is_empty() {
            return Ok(Vec::new());
        }
        self.client
            .list_reviews()
            .set_target(Some(targets))
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map(|output| output.reviews)
            .map_err(failed!(self))
    }

    /// Key の file（ListFiles。新しい順に `limit` まで）。
    pub async fn files(&self, project: &str, key: &str, limit: i32) -> Result<Vec<File>, Failure> {
        self.client
            .list_files()
            .project(project)
            .key(key)
            .max_results(limit)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(failed!(self))
            .and_then(|output| {
                self.check_senders(output.files.iter().map(|f| f.sender.as_ref()))?;
                Ok(output.files)
            })
    }

    /// 受ける file の種類と、大きさの上限（GetFileRules。pagetray 1.3.0 から）。
    pub async fn file_rules(&self) -> Result<GetFileRulesOutput, Failure> {
        self.client
            .get_file_rules()
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| Failure::Unavailable(reason(self.feed.name, &self.feed.api, &e)))
    }

    /// 画面の form が上げた file を、artifact-shelf に置く（CreateFile。`POST /api/projects/{project}/keys/{key}/files`）。
    /// - 役割は [`UPLOAD_ROLE`] に決める。browser からは名（`name`）・中身の種類・中身だけを渡し、workspace・番号・時刻・
    ///   付随する id は渡さない（browser からメンバーを名乗らせない・取り込ませない。分ける前の pagetray の画面の form と同じ決まり）。
    /// - `project`・`key` は、呼ぶ側が形（URL の 1 段になる字）を見てある。
    /// - 返すのは、artifact-shelf の答えの状態・本文の型・誤りの型の名・本文（置いた記録か、断った訳）。artifact-shelf が要求の `Host` から
    ///   組んだ URL の header（`Location`）は返さない。聞けなければ（つながらない・答えを読み終えるまで [`TIMEOUT`]）503。
    ///   時間切れの時は、artifact-shelf が置き終えているかもしれないので、訳にそう書く（画面は、file の枠を読み直す）。
    pub async fn upload(
        &self,
        project: &str,
        key: &str,
        name: &str,
        content_type: Option<header::HeaderValue>,
        body: Body,
    ) -> Response {
        let unavailable = |why: Text| {
            reply(
                StatusCode::SERVICE_UNAVAILABLE,
                "Unavailable",
                &Text::new("errors.unreachable")
                    .with("service", self.feed.name)
                    .with_text("why", &why),
            )
        };
        let uri = format!(
            "{}/api/projects/{project}/keys/{key}/files?name={}&role={UPLOAD_ROLE}",
            self.feed.api,
            escape(name)
        );
        let mut request = Request::post(&uri)
            .header(header::HOST, "127.0.0.1")
            // artifact-shelf が断った訳の字の言語（[`crate::lang`]）。
            .header(header::ACCEPT_LANGUAGE, crate::lang::asked().code());
        if let Some(content_type) = content_type {
            request = request.header(header::CONTENT_TYPE, content_type);
        }
        let Ok(request) = request.body(body) else {
            return reply(
                StatusCode::BAD_REQUEST,
                "ValidationException",
                &Text::new("errors.badArguments"),
            );
        };
        let answer = tokio::time::timeout(TIMEOUT, async {
            let (parts, body) = self
                .feed
                .raw
                .request(request)
                .await
                .map_err(|e| e.to_string())?
                .into_parts();
            let body = http_body_util::BodyExt::collect(body)
                .await
                .map_err(|e| e.to_string())?;
            Ok::<_, String>((parts, body.to_bytes()))
        })
        .await;
        match answer {
            Err(_) => {
                tracing::warn!(
                    upstream = self.feed.name,
                    api = self.feed.api,
                    error = "timeout",
                    "呼ぶ先に聞けない"
                );
                // 本文は渡し終えているかもしれない（artifact-shelf が置き終えた後に、答えだけが間に合わなかった時）。
                unavailable(Text::new("upstream.slowMaybePlaced"))
            }
            Ok(Err(error)) => {
                tracing::warn!(
                    upstream = self.feed.name,
                    api = self.feed.api,
                    error,
                    "呼ぶ先に聞けない"
                );
                unavailable(Text::new(UNREACHABLE))
            }
            Ok(Ok((parts, body))) => {
                // 断った答えには、型の名の鍵（`code`）を足す（ブラウザーが、選んだ言語の字で出せるように）。
                let body = if parts.status.is_success() {
                    body.to_vec()
                } else {
                    let kind = parts
                        .headers
                        .get("x-amzn-errortype")
                        .and_then(|v| v.to_str().ok());
                    with_code(kind, &body).unwrap_or_else(|| body.to_vec())
                };
                let mut response = Response::new(Body::from(body));
                *response.status_mut() = parts.status;
                for name in [header::CONTENT_TYPE.as_str(), "x-amzn-errortype"] {
                    if let Some(value) = parts.headers.get(name) {
                        response.headers_mut().insert(
                            header::HeaderName::from_bytes(name.as_bytes()).expect("header の名"),
                            value.clone(),
                        );
                    }
                }
                response
            }
        }
    }
}

/// 画面の form から上げた file の役割（pagetray の画面の form と同じ）。
pub const UPLOAD_ROLE: &str = "product-manager";

/// URL の引数の値を % で包む（英数字と `-._~` の外）。
fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
