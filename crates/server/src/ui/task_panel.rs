//! 相関図の課題のパネル（t-fg7q）: 課題の名（筋の手前の端）を押した時に図の横に出す、その課題の期間の中の動きとメッセージの数。
//!
//! - 筋は、相関図の材料と同じ読み（[`super::network::read_sessions`]。castlist の `ListSessions` を稼働の窓で）と同じ決まり
//!   （[`network_lanes::build`]）で組み、Key を [`network_lanes::fold`] でそろえて探す（`?task=ai-47` と `?task=AI-47` は同じパネル）。
//!   見せる Key は、図の課題の名と同じく build が選んだ字（ラベルから取った字を先に使う）。人と帯のための `GetTimeline` は読まない。
//! - メッセージの数は、課題のやりとりの画面（[`super::thread`]）と同じ読み（`<Key>` と `<Key>.*` の記録を、みなの project で）と同じ往復の決め方
//!   （[`exchanges::build`]）で数える（2 つの画面の数が食い違わない）。
//! - castlist と pagetray は並べて読む。pagetray に聞けない時は、メッセージの欄に訳を書き、ほかの欄は出す。
use time::OffsetDateTime;

use askama::Template;
use serde_json::Value;

use super::exchanges::{self, Close};
use super::i18n::{Text, filters};
use super::network::read_sessions;
use super::network_lanes;
use super::params;
use super::session_panel::{Hrefs, Loaded};
use super::thread;
use super::time::{Time, time};
use crate::App;

/// 課題のパネルの中身（名の見出しと閉じる link は、読む側の枠 `network_panel.html` が出す）。
#[derive(Template)]
#[template(path = "task_panel.html")]
pub struct TaskPanel {
    /// 見せる Key（期間に筋があれば筋の字、無ければ URL の字）。
    pub key: String,
    /// 課題のやりとりの画面（`/messages/tasks/<Key>`）。
    thread: String,
    /// 期間の中の筋（無ければ「この期間に、この課題のセッションはありません」）。
    lane: Option<Lane>,
    /// 期間のセッションを読み切れていない（castlist の頁の上限を越えた）。
    truncated: bool,
    /// メッセージの数（`Ok(None)` は記録が 1 通も無い、`Err` は pagetray に聞けない訳）。
    messages: Result<Option<Summary>, Text>,
    pub as_of: Time,
    /// セッションの名の link の行き先（相関図の、そのセッションのパネル）。
    hrefs: Hrefs,
}

/// 期間の中の筋。
struct Lane {
    start: Time,
    end: Time,
    live: bool,
    sessions: Vec<Member>,
}

/// 筋のセッション 1 つ（登場の順）。
struct Member {
    id: String,
    name: String,
    role: Text,
    /// パネルの状態の字（`macros.html` の presence）に要る欄。
    present: bool,
    inferred: bool,
    presence: Option<(Text, String)>,
}

/// メッセージの数（課題のやりとりの画面の頭と同じ数え方）。
struct Summary {
    count: usize,
    exchanges: usize,
    waiting: usize,
    last: Time,
    /// 読み切れていないかもしれない（課題のやりとりの画面と同じ印）。
    partial: bool,
}

/// 課題のパネルを引く。期間（`from`・`to`）と図の label は、相関図と同じ物を渡す。`hrefs` はパネルの中のセッションへの link が持ち回す今の絞り。
/// 形の違う Key は無い課題、castlist に聞けなければ訳（pagetray に聞けないだけならパネルは出す）。
pub async fn load(
    app: &App,
    key: &str,
    label: Option<&str>,
    (from, to): (OffsetDateTime, OffsetDateTime),
    now: OffsetDateTime,
    hrefs: Hrefs,
) -> Loaded<TaskPanel> {
    if !thread::is_task_key(key) {
        return Loaded::NotFound;
    }
    let (sessions, messages) = tokio::join!(
        read_sessions(app, label, from, to),
        thread::read(app, key, None)
    );
    let (sessions, as_of, truncated) = match sessions {
        Ok(read) => read,
        Err(e) => return Loaded::Unavailable(params::failed("castlist", e).1),
    };
    let now_ms = millis(now);
    let as_of = as_of.unwrap_or(now_ms);
    let built = network_lanes::build(
        &sessions,
        &[],
        (millis(from), millis(to)),
        now_ms,
        as_of,
        truncated,
        // パネルは、筋のセッションと期間だけを使う（額は載せない）。
        &network_lanes::Spend::default(),
    );
    let lane = find_lane(&built, key);
    let shown = lane
        .as_ref()
        .map_or_else(|| key.to_owned(), |(k, _)| k.clone());
    // 筋の字が URL の字と違えば（大小の違い）、見せる字でメッセージを読み直す（メッセージの Key は字のまま比べる）。
    let messages = if shown == key {
        messages
    } else {
        thread::read(app, &shown, None).await
    };
    let messages = match messages {
        Ok((found, partial)) => Ok(summary(app, &found, partial)),
        // pagetray に聞けない・断られた: 訳を添えて、メッセージの欄だけに書く（パネルは 200 で出す）。
        Err(params::PageError(_, why)) => {
            Err(Text::new("network.task.messages.unreadable").with_text("why", &why))
        }
    };
    Loaded::Found(Box::new(TaskPanel {
        thread: thread::href(&shown, None),
        key: shown,
        lane: lane.map(|(_, lane)| lane),
        truncated,
        messages,
        as_of: time(&aws_smithy_types::DateTime::from_millis(as_of)),
        hrefs,
    }))
}

fn millis(t: OffsetDateTime) -> i64 {
    i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap_or(0)
}

fn at(ms: i64) -> Time {
    time(&aws_smithy_types::DateTime::from_millis(ms))
}

/// build の答えから、Key をそろえて筋を探す（見せる Key と筋）。
fn find_lane(built: &Value, key: &str) -> Option<(String, Lane)> {
    let fold = network_lanes::fold(key);
    let lane = built["lanes"].as_array()?.iter().find(|l| {
        l["key"]
            .as_str()
            .is_some_and(|k| network_lanes::fold(k) == fold)
    })?;
    let nodes = built["sessions"].as_array()?;
    let sessions = lane["sessions"]
        .as_array()?
        .iter()
        .filter_map(|id| {
            let id = id.as_str()?;
            let node = nodes.iter().find(|n| n["id"] == id)?;
            let role = node["role"].as_str();
            Some(Member {
                id: id.to_owned(),
                name: node["name"].as_str().unwrap_or(id).to_owned(),
                role: role_name(role),
                present: node["present"].as_bool().unwrap_or(false),
                inferred: node["inferred"].as_bool().unwrap_or(false),
                presence: None,
            })
        })
        .collect();
    Some((
        lane["key"].as_str()?.to_owned(),
        Lane {
            start: at(lane["start"].as_i64().unwrap_or(0)),
            end: at(lane["end"].as_i64().unwrap_or(0)),
            live: lane["live"].as_bool().unwrap_or(false),
            sessions,
        },
    ))
}

/// 役割の名（図の凡例と同じ字 `network.roles.<略>`）。決まりに無い役割は字のまま、無ければ「役割なし」。
fn role_name(role: Option<&str>) -> Text {
    const KEYS: &[(&str, &str)] = &[
        ("tpm", "network.roles.tpm"),
        ("swe", "network.roles.swe"),
        ("staff", "network.roles.staff"),
        ("lead", "network.roles.lead"),
        ("devops", "network.roles.devops"),
        ("sustaining", "network.roles.sustaining"),
        ("audit", "network.roles.auditor"),
    ];
    match role {
        None => Text::new("network.roles.none"),
        Some(role) => network_lanes::role_short(role)
            .and_then(|short| KEYS.iter().find(|(s, _)| *s == short))
            .map_or_else(|| Text::plain(role), |(_, key)| Text::new(key)),
    }
}

/// メッセージの数（課題のやりとりの画面と同じ数え方）。記録が無ければ無し。
fn summary(
    app: &App,
    found: &[crate::upstream::pagetray::Message],
    partial: bool,
) -> Option<Summary> {
    let last = found.last()?;
    let notes = thread::notes(found);
    let built = exchanges::build(&notes, app.exchanges_since);
    Some(Summary {
        count: found.len(),
        exchanges: built.exchanges.len(),
        waiting: built
            .exchanges
            .iter()
            .filter(|e| e.close == Close::Waiting)
            .count(),
        last: time(&last.sent_at),
        partial,
    })
}
