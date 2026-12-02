//! pagetray を呼ぶ所（決まりは [`super`]）。
//!
//! artifact-shelf（pagetray から、ページと file を分けた server。AI-59）も、同じ道と JSON なので、この client で呼ぶ
//! （[`Pagetray::new`] に渡す名だけが違う）。画面は、メッセージの記録を pagetray に、ページと file を artifact-shelf に聞く。
use std::time::Duration;

use axum::body::Body;
use axum::body::Bytes;
use axum::http::{Request, StatusCode, header};
use axum::response::Response;
use futures_util::StreamExt;
use futures_util::stream::{self, BoxStream};
use pagetray_client::Client;
use pagetray_client::config::retry::RetryConfig;
use pagetray_client::config::timeout::TimeoutConfig;
use pagetray_client::config::{BehaviorVersion, Config};
pub use pagetray_client::operation::get_file_rules::GetFileRulesOutput;
pub use pagetray_client::operation::get_message_facets::GetMessageFacetsOutput;
pub use pagetray_client::operation::get_page_facets::GetPageFacetsOutput;
pub use pagetray_client::operation::list_messages::ListMessagesOutput;
pub use pagetray_client::operation::list_pages::ListPagesOutput;
pub use pagetray_client::types::{FacetCount, File, Message, Page, ReviewOf, Sender};

use super::{
    Failure, Health, Raw, SLOW, TIMEOUT, UNREACHABLE, UNREADABLE, ask, http_client, raw_client,
    reason, returned, unreadable, within,
};
use crate::Closing;
use crate::errors::{reply, with_code};
use crate::ui::i18n::Text;

/// 呼ぶ先の名（記録と、画面の訳に書く）: メッセージの記録を持つ pagetray。
pub const PAGETRAY: &str = "pagetray";
/// 呼ぶ先の名: ページと file を持つ artifact-shelf（`CALLBOARD_ARTIFACT_SHELF_URL` を書いた時）。
pub const ARTIFACT_SHELF: &str = "artifact-shelf";

/// pagetray（か artifact-shelf）の居場所と、呼ぶ client。
#[derive(Clone, Debug)]
pub struct Pagetray {
    /// 呼ぶ先の名（[`PAGETRAY`] か [`ARTIFACT_SHELF`]）。
    name: &'static str,
    /// 聞く先（`http://<host>:<port>`）。
    api: String,
    /// browser が pagetray を開く URL の頭（`http://<host>:<port>`）。
    link: String,
    client: Client,
    /// 新着の知らせを、そのまま browser に流す道（[`events`]）が使う。
    raw: Raw,
}

/// メッセージの記録を探す条件（ListMessages の引数。画面が、空でない値だけを入れる）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MessageSearch {
    pub project: Option<String>,
    pub key: Option<String>,
    pub to: Option<String>,
    pub from: Option<String>,
    pub state: Option<String>,
    /// 前の頁の答えの `nextToken`。
    pub after: Option<String>,
    /// 1 頁の数。
    pub limit: i32,
}

impl Pagetray {
    /// `name` は呼ぶ先の名、`api` は聞く先、`link` は browser が開く URL の頭（どちらも `http://<host>:<port>`）。
    pub fn new(name: &'static str, api: &str, link: &str) -> Self {
        let config = Config::builder()
            .behavior_version(BehaviorVersion::latest())
            .endpoint_url(api)
            .http_client(http_client())
            .retry_config(RetryConfig::disabled())
            .timeout_config(TimeoutConfig::builder().operation_timeout(TIMEOUT).build())
            .build();
        Self {
            name,
            api: api.to_owned(),
            link: link.to_owned(),
            client: Client::from_conf(config),
            raw: raw_client(),
        }
    }

    /// browser が pagetray を開く URL の頭（`http://<host>:<port>`）。
    pub fn link(&self) -> &str {
        &self.link
    }

    /// 呼ぶ先の名（[`PAGETRAY`] か [`ARTIFACT_SHELF`]）。
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// 生きているかを聞く（GetHealth）。聞けなければ、その訳。
    pub async fn health(&self) -> Result<Health, Text> {
        within(self.name, &self.api, async {
            let output = self
                .client
                .get_health()
                .customize()
                .mutate_request(ask())
                .send()
                .await
                .map_err(|e| reason(self.name, &self.api, &e))?;
            // 生成した client は、答えに無い `@required` の欄を既定の値（空の字）で埋める。status が ok でない答えは、読めない物とする。
            if output.status() != "ok" || output.version().is_empty() {
                return Err(unreadable(self.name, &self.api));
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
                _ => Failure::Unavailable(reason(self.name, &self.api, &e)),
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
                _ => Failure::Unavailable(reason(self.name, &self.api, &e)),
            })
    }

    /// 新着の知らせ（`GET /api/events`。SSE）につなぎ、流れの中身を返す。答えの頭を `wait` まで待ち、来なければ、聞けな
    /// かった訳。知らせの流れでない答え（200 でない・型が `text/event-stream` でない）も。渡すのは道だけで、browser の header
    /// は渡さない。
    async fn subscribe(&self, wait: Duration) -> Result<Events, Text> {
        let warn = |error: &str| {
            tracing::warn!(
                upstream = self.name,
                api = self.api,
                error,
                "呼ぶ先に聞けない"
            );
        };
        let request = match Request::get(format!("{}/api/events", self.api))
            .header(header::HOST, "127.0.0.1")
            .header(header::ACCEPT, EVENT_STREAM)
            .body(Body::empty())
        {
            Ok(request) => request,
            Err(e) => {
                warn(&e.to_string());
                return Err(Text::new(UNREACHABLE));
            }
        };
        let (parts, body) = match tokio::time::timeout(wait, self.raw.request(request)).await {
            Err(_) => {
                warn("timeout");
                return Err(Text::new(SLOW));
            }
            Ok(Err(e)) => {
                warn(&e.to_string());
                return Err(Text::new(UNREACHABLE));
            }
            Ok(Ok(response)) => response.into_parts(),
        };
        let stream = parts
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with(EVENT_STREAM));
        if parts.status != StatusCode::OK {
            warn(&format!("status {}", parts.status.as_u16()));
            return Err(returned(parts.status.as_u16()));
        }
        if !stream {
            warn("not an event stream");
            return Err(Text::new(UNREADABLE));
        }
        Ok(Body::new(body).into_data_stream().boxed())
    }
}

/// 呼ぶ先から来る、新着の知らせの流れの中身。
type Events = BoxStream<'static, Result<Bytes, axum::Error>>;

/// 新着の知らせ（`sources` の `GET /api/events`。SSE）を、1 つの流れにして browser に流す（一覧の script が browser から聞く）。
/// `sources` は聞く先の違う物だけを渡す（同じ所を 2 度渡すと、同じ知らせが 2 度流れる）。
/// - 呼ぶ先が 1 つなら、届いた塊をそのまま流す（分ける前と同じ）。
/// - 2 つ（pagetray と artifact-shelf）なら、どちらにも同時につなぎ、知らせ 1 つ（空の行まで）ずつに切って、届いた順に混ぜる
///   （塊の途中で、もう一方の知らせが割り込まない）。
/// - どれか 1 つにつなげなければ、ほかにつながっても 503（その呼ぶ先の訳。browser の script は少し待ってつなぎ直す）。
///   1 つの呼ぶ先だけの時と同じ扱いにして、止まっていた方の知らせを、つなぎ直すまで取りこぼし続けないようにする。
/// - 流れには時間切れを付けない（つなぎっぱなし）。どれかの呼ぶ先が閉じれば（起こし直しなど）、この流れも終わる
///   （browser の `EventSource` が、全部につなぎ直す）。browser が切れば、呼ぶ先へのつなぎも切れる。
/// - 止める合図（`closing`）を受けたら、流れを閉じる。
pub async fn events(sources: &[&Pagetray], wait: Duration, closing: Closing) -> Response {
    let connected = futures_util::future::join_all(sources.iter().map(|s| s.subscribe(wait))).await;
    let mut streams = Vec::with_capacity(connected.len());
    for (source, answer) in sources.iter().zip(connected) {
        match answer {
            Ok(stream) => streams.push(stream),
            Err(why) => {
                return reply(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Unavailable",
                    &Text::new("errors.unreachable")
                        .with("service", source.name)
                        .with_text("why", &why),
                );
            }
        }
    }
    let body: Events = if streams.len() == 1 {
        streams.pop().expect("1 つ")
    } else {
        // どれかが終われば終わる: 終わりの印（None）を後ろに足して混ぜ、初めの印で止める。
        stream::select_all(
            streams
                .into_iter()
                .map(|s| split(s).map(Some).chain(stream::iter([None]))),
        )
        .take_while(|item| std::future::ready(item.is_some()))
        .filter_map(std::future::ready)
        .boxed()
    };
    let mut response = Response::new(Body::from_stream(
        body.take_until(closing.cancelled_owned()),
    ));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static(EVENT_STREAM),
    );
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-cache"),
    );
    response
}

/// 知らせの流れを、知らせ 1 つ（空の行で終わる所まで。注釈の行も 1 つ）ずつの塊にする。終わりの空の行の無い残りは捨てる
/// （browser も、流れが終われば、終わっていない知らせを捨てる）。読む誤りは渡して終える。
fn split(events: Events) -> Events {
    stream::unfold(
        (events, Vec::new(), false),
        |(mut events, mut buf, done)| async move {
            loop {
                if let Some(end) = event_end(&buf) {
                    let rest = buf.split_off(end);
                    let event = std::mem::replace(&mut buf, rest);
                    return Some((Ok(Bytes::from(event)), (events, buf, done)));
                }
                if done {
                    return None;
                }
                match events.next().await {
                    Some(Ok(bytes)) => buf.extend_from_slice(&bytes),
                    Some(Err(e)) => return Some((Err(e), (events, Vec::new(), true))),
                    None => return None,
                }
            }
        },
    )
    .boxed()
}

/// `buf` の頭の知らせ 1 つの終わり（空の行の後ろ）。行の終わりは `\r\n`・`\n`・`\r`（SSE の決まり）。まだ空の行が来て
/// いなければ None（末尾の `\r` は、次の塊の `\n` と組むかもしれないので、まだ行の終わりと見ない）。
fn event_end(buf: &[u8]) -> Option<usize> {
    let mut empty_line = true;
    let mut i = 0;
    while i < buf.len() {
        let len = match buf[i] {
            b'\n' => 1,
            b'\r' => match buf.get(i + 1) {
                Some(b'\n') => 2,
                Some(_) => 1,
                None => return None,
            },
            _ => {
                empty_line = false;
                i += 1;
                continue;
            }
        };
        if empty_line {
            return Some(i + len);
        }
        empty_line = true;
        i += len;
    }
    None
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
    /// 送り手（castlist のアクターの id）。
    pub actor: Option<String>,
    /// 古い順に並べるか。
    pub oldest: bool,
    /// 前の頁の答えの `nextToken`。
    pub after: Option<String>,
    /// 1 頁の数。
    pub limit: i32,
}

/// 呼べなかった訳にする: pagetray が引数を断った物は [`Failure::Rejected`]、ほかは [`Failure::Unavailable`]。
macro_rules! failed {
    ($self:ident) => {
        |e| match e.as_service_error() {
            Some(e) if e.is_validation_error() => {
                Failure::Rejected(e.meta().message().unwrap_or_default().to_owned())
            }
            _ => Failure::Unavailable(reason($self.name, &$self.api, &e)),
        }
    };
}

impl Pagetray {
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
            .set_actor(search.actor.clone())
            .set_sort(search.oldest.then(|| "createdAt".to_owned()))
            .set_next_token(search.after.clone())
            .max_results(search.limit)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(failed!(self))
    }

    /// ページの、絞り込みの候補と件数・待ちの数（GetPageFacets。pagetray 1.3.0 から）。数は置き場の全部。
    pub async fn page_facets(&self) -> Result<GetPageFacetsOutput, Failure> {
        self.client
            .get_page_facets()
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| Failure::Unavailable(reason(self.name, &self.api, &e)))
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
            .map(|output| output.files)
            .map_err(failed!(self))
    }

    /// 受ける file の種類と、大きさの上限（GetFileRules。pagetray 1.3.0 から）。
    pub async fn file_rules(&self) -> Result<GetFileRulesOutput, Failure> {
        self.client
            .get_file_rules()
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| Failure::Unavailable(reason(self.name, &self.api, &e)))
    }

    /// 画面の form が上げた file を、pagetray に置く（CreateFile。`POST /api/projects/{project}/keys/{key}/files`）。
    /// - 役割は [`UPLOAD_ROLE`] に決める。browser からは名（`name`）・中身の種類・中身だけを渡し、workspace・番号・時刻・
    ///   付随する id は渡さない（browser から担当を名乗らせない・取り込ませない。pagetray の画面の form と同じ決まり）。
    /// - `project`・`key` は、呼ぶ側が形（URL の 1 段になる字）を見てある。
    /// - 返すのは、pagetray の答えの状態・本文の型・誤りの型の名・本文（置いた記録か、断った訳）。pagetray が要求の `Host` から
    ///   組んだ URL の header（`Location`）は返さない。聞けなければ（つながらない・答えを読み終えるまで [`TIMEOUT`]）503。
    ///   時間切れの時は、pagetray が置き終えているかもしれないので、訳にそう書く（画面は、file の枠を読み直す）。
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
                    .with("service", self.name)
                    .with_text("why", &why),
            )
        };
        let uri = format!(
            "{}/api/projects/{project}/keys/{key}/files?name={}&role={UPLOAD_ROLE}",
            self.api,
            escape(name)
        );
        let mut request = Request::post(&uri)
            .header(header::HOST, "127.0.0.1")
            // pagetray が断った訳の字の言語（[`crate::lang`]）。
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
                    upstream = self.name,
                    api = self.api,
                    error = "timeout",
                    "呼ぶ先に聞けない"
                );
                // 本文は渡し終えているかもしれない（pagetray が置き終えた後に、答えだけが間に合わなかった時）。
                unavailable(Text::new("upstream.slowMaybePlaced"))
            }
            Ok(Err(error)) => {
                tracing::warn!(
                    upstream = self.name,
                    api = self.api,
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

/// 新着の知らせの答えの型。
const EVENT_STREAM: &str = "text/event-stream";

#[cfg(test)]
mod tests {
    use super::event_end;

    #[test]
    fn 知らせの終わりは_空の行の後ろ() {
        assert_eq!(event_end(b"data: a\n\ndata: b\n\n"), Some(9));
        assert_eq!(event_end(b"data: a\r\n\r\nx"), Some(11));
        assert_eq!(event_end(b"data: a\r\rx"), Some(9));
        assert_eq!(event_end(b": ping\n\n"), Some(8));
        // 頭の空の行は、それだけで 1 つ（中身の無い知らせ。browser は何もしない）。
        assert_eq!(event_end(b"\ndata: a\n\n"), Some(1));
        // まだ終わっていない。末尾の \r は、次の塊の \n と組むかもしれない。
        assert_eq!(event_end(b"data: a\n"), None);
        assert_eq!(event_end(b"data: a\r\n\r"), None);
        assert_eq!(event_end(b""), None);
    }
}
