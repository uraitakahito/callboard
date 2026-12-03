//! 新着の知らせ（SSE）の中継: artifact-shelf（ページと file）と pagetray（メッセージの記録）の `GET /api/events` に同時に
//! つなぎ、1 つの流れにして browser に流す（一覧の script が browser から聞く）。
use std::time::Duration;

use axum::body::Body;
use axum::body::Bytes;
use axum::http::{Request, StatusCode, header};
use axum::response::Response;
use futures_util::StreamExt;
use futures_util::stream::{self, BoxStream};

use super::{Raw, SLOW, UNREACHABLE, UNREADABLE, raw_client, returned};
use crate::Closing;
use crate::errors::reply;
use crate::ui::i18n::Text;

/// 知らせ 1 つの大きさの上限。空の行が来ないまま、これを超えて bytes が来たら、その流れを誤りで終える
/// （空の行を送らない呼ぶ先で、溜める所が上限なく育たないように。AI-59 の review-8 の提案 2）。
/// 呼ぶ先の知らせ 1 つは、記録 1 件の JSON の 1 行（数 KiB）なので、十分に大きい。
pub const EVENT_LIMIT: usize = 1024 * 1024;

/// 新着の知らせを聞く所（呼ぶ先の名・聞く先と、生の HTTP の client）。
#[derive(Clone, Debug)]
pub struct Feed {
    /// 呼ぶ先の名（記録と、画面の訳に書く）。
    pub(crate) name: &'static str,
    /// 聞く先（`http://<host>:<port>`）。
    pub(crate) api: String,
    pub(crate) raw: Raw,
}

impl Feed {
    pub(crate) fn new(name: &'static str, api: &str) -> Self {
        Self {
            name,
            api: api.to_owned(),
            raw: raw_client(),
        }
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

/// 新着の知らせ（`sources` の `GET /api/events`。SSE）を、1 つの流れにして browser に流す。
/// - どれにも同時につなぎ、知らせ 1 つ（空の行まで）ずつに切って、届いた順に混ぜる（塊の途中で、ほかの知らせが割り込まない）。
/// - どれか 1 つにつなげなければ、ほかにつながっても 503（その呼ぶ先の訳。browser の script は少し待ってつなぎ直す）。
///   止まっていた方の知らせを、つなぎ直すまで取りこぼし続けないようにする。
/// - 流れには時間切れを付けない（つなぎっぱなし）。どれかの呼ぶ先が閉じれば（起こし直しなど）、この流れも終わる
///   （browser の `EventSource` が、全部につなぎ直す）。browser が切れば、呼ぶ先へのつなぎも切れる。
/// - どれかの流れの知らせ 1 つが [`EVENT_LIMIT`] を超えれば、誤りで終える（browser はつなぎ直す）。
/// - 止める合図（`closing`）を受けたら、流れを閉じる。
pub async fn events(sources: &[&Feed], wait: Duration, closing: Closing) -> Response {
    let connected = futures_util::future::join_all(sources.iter().map(|s| s.subscribe(wait))).await;
    let mut streams = Vec::with_capacity(connected.len());
    for (source, answer) in sources.iter().zip(connected) {
        match answer {
            Ok(stream) => streams.push(split(stream, source.name, EVENT_LIMIT)),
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
    // どれかが終われば終わる: 終わりの印（None）を後ろに足して混ぜ、初めの印で止める。
    let body: Events = stream::select_all(
        streams
            .into_iter()
            .map(|s| s.map(Some).chain(stream::iter([None]))),
    )
    .take_while(|item| std::future::ready(item.is_some()))
    .filter_map(std::future::ready)
    .boxed();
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

/// 知らせの流れを、知らせ 1 つ（空の行で終わる所まで。空の行で終わる注釈の知らせ（`: ping` と空の行）も 1 つ）ずつの塊に
/// する。終わりの空の行の無い残りは捨てる（browser も、流れが終われば、終わっていない知らせを捨てる）。読む誤りは渡して終える。
/// 空の行が来ないまま `limit` を超えて溜まれば、誤りを渡して終える（`name` は記録に書く呼ぶ先の名）。
fn split(events: Events, name: &'static str, limit: usize) -> Events {
    stream::unfold(
        (events, Vec::new(), false),
        move |(mut events, mut buf, done)| async move {
            loop {
                if let Some(end) = event_end(&buf) {
                    let rest = buf.split_off(end);
                    let event = std::mem::replace(&mut buf, rest);
                    return Some((Ok(Bytes::from(event)), (events, buf, done)));
                }
                if done {
                    return None;
                }
                if buf.len() > limit {
                    tracing::warn!(upstream = name, limit, "呼ぶ先の知らせが大きすぎる");
                    let error = axum::Error::new(std::io::Error::other(format!(
                        "{name} の知らせが {limit} bytes を超えた"
                    )));
                    return Some((Err(error), (events, Vec::new(), true)));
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

/// 新着の知らせの答えの型。
pub(crate) const EVENT_STREAM: &str = "text/event-stream";

#[cfg(test)]
mod tests {
    use super::{event_end, split};
    use axum::body::Bytes;
    use futures_util::StreamExt;
    use futures_util::stream;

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

    #[tokio::test]
    async fn 空の行の来ないまま上限を超えたら_誤りで終える() {
        // 上限 16 bytes。初めの知らせは通り、空の行の来ない 2 つ目が 16 bytes を超えたら誤りになり、流れが終わる。
        let chunks: Vec<Result<Bytes, axum::Error>> = vec![
            Ok(Bytes::from_static(b"data: a\n\n")),
            Ok(Bytes::from_static(b": keep-alive-without-end ")),
            Ok(Bytes::from_static(b"more bytes")),
            Ok(Bytes::from_static(b"\n\n")),
        ];
        let out: Vec<_> = split(stream::iter(chunks).boxed(), "artifact-shelf", 16)
            .collect()
            .await;
        assert_eq!(out.len(), 2, "{out:?}");
        assert_eq!(
            out[0].as_ref().unwrap(),
            &Bytes::from_static(b"data: a\n\n")
        );
        assert!(
            out[1]
                .as_ref()
                .unwrap_err()
                .to_string()
                .contains("artifact-shelf")
        );
    }

    #[tokio::test]
    async fn 上限の内なら_塊をまたいだ知らせも1つで流す() {
        let chunks: Vec<Result<Bytes, axum::Error>> = vec![
            Ok(Bytes::from_static(b"data: ")),
            Ok(Bytes::from_static(b"a\n")),
            Ok(Bytes::from_static(b"\n")),
        ];
        let out: Vec<_> = split(stream::iter(chunks).boxed(), "pagetray", 16)
            .collect()
            .await;
        assert_eq!(out.len(), 1);
        assert_eq!(
            out[0].as_ref().unwrap(),
            &Bytes::from_static(b"data: a\n\n")
        );
    }
}
