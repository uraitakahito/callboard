//! アクターの表: 一覧の頁（`GET /actors/`）と、相関図の下（`GET /graph/network` の `id="actors"`）が読む部品（t-q7bu）。
//!
//! 絞りは、castlist の API の `ListActors`（監査の検索）と同じ条件を、画面の引数の名（snake_case。`activeFrom` は `active_from`、
//! `launchedBy` は `launched_by`、`maxResults` は `limit`、`nextToken` は `after`）で URL に置く。引数は画面が確かめ（誤りは、引数の名を
//! 書いた 400 の画面。castlist の画面と同じ字）、確かめた物を API に渡す。稼働した期間は、置き場の頁が決める（一覧は `active_from`・
//! `active_to`、相関図は図と同じ `from`・`to`）。
use std::collections::BTreeMap;

use askama::Template;
use aws_smithy_types::DateTime;
use aws_smithy_types::date_time::Format;
use castlist_client::types::ActorRow;
use time::OffsetDateTime;

use super::actor_panel::Hrefs;
use super::actor_panel::event_name;
use super::i18n::{Text, filters};
use super::kind_name;
use super::params::{self, BINDING_SHAPE, LABEL_SHAPE, PageError, Pairs, Params, bad_request};
use super::time::{Time, local, stamp, time};
use super::usage::{self, MAX_DAYS, Misfit};
use super::usage_summary::{self as summary, Seat};
use crate::App;
use crate::upstream::Failure;
use crate::upstream::castlist::ActorSearch;

/// 表の 1 頁の数（引数の `limit` が無い時）と、上限。
const PAGE_SIZE: &str = "100";
const MAX_LIMIT: i32 = 1000;

/// 表の引数の名（ListActors と同じ条件の、画面の名。snake_case）。稼働した期間は、置き場の頁が足す。`label` だけ重ねて書ける。
pub const PARAMS: &[&str] = &[
    "label",
    "binding",
    "at",
    "kind",
    "model",
    "effort",
    "active",
    "launched_by",
    "skewed",
    "sort",
    "order",
    "limit",
    "after",
];

/// 表の頁の印（`after`）の頭（castlist の ListActors の nextToken の形: 種類・sort・order・並べる値・seq を改行で繋いだ 16 進）。
const TOKEN_KIND: &str = "actors";

/// 16 進を戻し、改行で分ける。崩れていれば（空の物も）None（castlist の `token::decode` と同じ）。
fn decode(token: &str) -> Option<Vec<String>> {
    if token.is_empty()
        || !token.len().is_multiple_of(2)
        || !token.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let bytes = (0..token.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16))
        .collect::<Result<Vec<u8>, _>>()
        .ok()?;
    let text = String::from_utf8(bytes).ok()?;
    Some(text.split('\n').map(str::to_owned).collect())
}

fn broken_after() -> PageError {
    bad_request(Text::new("list.errors.brokenAfter"))
}

/// 既定の並べ（新しい順）と 1 頁の数を、書いていなければ足す（次の頁の link も、同じ並べで続ける）。
pub fn defaults(pairs: &mut Pairs) {
    if !pairs.iter().any(|(n, _)| n == "order") {
        pairs.push(("order".to_owned(), "desc".to_owned()));
    }
    if !pairs.iter().any(|(n, _)| n == "limit") {
        pairs.push(("limit".to_owned(), PAGE_SIZE.to_owned()));
    }
}

/// 表の引数を確かめ、castlist の API（ListActors）に渡す条件にする。誤りの字は、castlist の画面と同じ。稼働した期間は
/// `active_from`・`active_to` の名で読む（無ければ無い。相関図は、図の期間を後で入れる）。
pub fn search(p: &Params) -> Result<ActorSearch, PageError> {
    let api_time = |name: &str| -> Result<Option<DateTime>, PageError> {
        Ok(p.time(name)?
            .and_then(|t| DateTime::from_str(&t, Format::DateTime).ok()))
    };
    let labels = p
        .all("label")
        .map(|v| params::pair("label", v, LABEL_SHAPE).map(|()| v.to_owned()))
        .collect::<Result<Vec<_>, _>>()?;
    let at = api_time("at")?;
    let binding = match p.one("binding") {
        Some(v) => {
            params::pair("binding", v, BINDING_SHAPE)?;
            Some(v.to_owned())
        }
        None if at.is_some() => {
            return Err(bad_request(Text::new("list.errors.atWithoutBinding")));
        }
        None => None,
    };
    let sort = p
        .choice("sort", &["entered", "exited"])?
        .unwrap_or("entered");
    let order = p.choice("order", &["asc", "desc"])?.unwrap_or("asc");
    let after = match p.one("after") {
        None => None,
        Some(v) => {
            let parts = decode(v).ok_or_else(broken_after)?;
            let [kind, token_sort, token_order, _value, seq] = &parts[..] else {
                return Err(bad_request(Text::new("list.errors.foreignAfter")));
            };
            if kind != TOKEN_KIND {
                return Err(bad_request(Text::new("list.errors.foreignAfter")));
            }
            if token_sort != sort || token_order != order {
                return Err(bad_request(Text::new("list.errors.afterOrder")));
            }
            seq.parse::<i64>().map_err(|_| broken_after())?;
            Some(v.to_owned())
        }
    };
    let limit = match p.one("limit") {
        None => None,
        Some(v) => Some(
            v.parse()
                .ok()
                .filter(|n| (1..=MAX_LIMIT).contains(n))
                .ok_or_else(|| {
                    bad_request(Text::new("list.errors.limit").with_num("max", MAX_LIMIT))
                })?,
        ),
    };
    Ok(ActorSearch {
        labels,
        binding,
        at,
        active_from: api_time("active_from")?,
        active_to: api_time("active_to")?,
        kind: p.choice("kind", &["ai", "human"])?.map(str::to_owned),
        model: p.name("model")?,
        effort: p.name("effort")?,
        active: p.flag("active")?,
        launched_by: p.value("launched_by")?,
        skewed: p.only_true("skewed")?,
        sort: sort.to_owned(),
        order: order.to_owned(),
        limit,
        after,
    })
}

/// 索引で引ける条件があるか（castlist の検索が、条件の無い問いを断るのと同じ決め方。`kind` と `active=false` は数えない）。
pub fn narrowed(search: &ActorSearch) -> bool {
    !search.labels.is_empty()
        || search.binding.is_some()
        || search.active_from.is_some()
        || search.active_to.is_some()
        || search.active == Some(true)
        || search.model.is_some()
        || search.effort.is_some()
        || search.launched_by.is_some()
        || search.skewed
}

/// 表の行。
struct Row {
    href: String,
    name: String,
    kind: Option<Text>,
    present: bool,
    /// 今の状態を決めた出来事が、推しの幕引き（「停止（推し）」と書く）。
    inferred: bool,
    /// 稼働を替える出来事の最新（名・id）。
    presence: Option<(Text, String)>,
    key: Option<String>,
    role: Option<String>,
    /// 最新の model と effort。
    setting: Option<(String, String)>,
    first_entered: Option<Time>,
    last_exited: Option<Time>,
    skewed: bool,
    /// 表の期間の、アクターの額（main と subagent の計）と、最大の total input tokens（main）。数が無ければ無い（「—」）。
    cost: Option<String>,
    context: Option<Text>,
}

fn row(item: &ActorRow, seats: &BTreeMap<String, Seat>, hrefs: &Hrefs) -> Row {
    let seat = seats.get(&item.id);
    Row {
        href: hrefs.of(&item.id),
        name: item.name.clone(),
        kind: kind_name(&item.kind),
        present: item.present,
        inferred: item.inferred,
        presence: item
            .presence
            .as_deref()
            .map(|p| (event_name(p), p.to_owned())),
        key: item.labels.get("tpm.key").cloned(),
        role: item.labels.get("tpm.role").cloned(),
        setting: item.model.clone().zip(item.effort.clone()),
        first_entered: item.first_entered_at.as_ref().map(time),
        last_exited: item.last_exited_at.as_ref().map(time),
        skewed: item.skewed.unwrap_or(false),
        cost: seat.map(|s| usage::dollars(s.cost)),
        context: seat.and_then(|s| usage::longest(s.peak_total_input_tokens)),
    }
}

/// 表の額の列: 数を聞いた期間（時の境に揃えた物）と、アクターごとの数か、出さない訳。
struct Costs {
    window: Option<(Time, Time)>,
    seats: BTreeMap<String, Seat>,
    /// 列を空けた訳（表の下の注）。
    note: Option<Text>,
}

fn time_of(t: OffsetDateTime) -> Time {
    Time {
        iso: stamp(t),
        local: local(t),
    }
}

/// 表の、使用量を待つ長さ（使用量の画面とアクターの頁は、castlist の口の期限のまま）。
const COST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(1);

/// 表の期間（castlist に渡す `active_from`・`active_to`）を時の境に揃え、アクターごとの額を聞く（ListUsage を 1 度。頁はみな引く）。
/// 聞けない・期間が長すぎる時は、列を空ける（表は出す）。
async fn costs(app: &App, search: &ActorSearch, now: OffsetDateTime) -> Costs {
    let at = |t: Option<DateTime>| {
        t.and_then(|t| OffsetDateTime::from_unix_timestamp_nanos(t.as_nanos()).ok())
    };
    let empty = |note: Option<Text>| Costs {
        window: None,
        seats: BTreeMap::new(),
        note,
    };
    let window = match usage::align(at(search.active_from), at(search.active_to), now) {
        Ok(window) => window,
        // 終わりが始めより後でない・始めだけが先の時刻の期間（表にも、だれも出ない）。
        Err(Misfit::NotAfter | Misfit::StartsLater) => return empty(None),
        Err(Misfit::TooLong) => {
            return empty(Some(
                Text::new("list.costNote.tooLong").with_num("days", MAX_DAYS),
            ));
        }
    };
    // 表は人がいちばん開く画面なので、使用量は短い期限（COST_TIMEOUT）で待ち、過ぎたら列を空ける（表を遅らせない）。
    let found = tokio::time::timeout(
        COST_TIMEOUT,
        app.castlist
            .usage(&usage::search(window, search.labels.clone(), None)),
    )
    .await;
    let shown = Some((time_of(window.0), time_of(window.1)));
    let Ok(found) = found else {
        return Costs {
            window: shown,
            seats: BTreeMap::new(),
            note: Some(Text::new("list.costNote.slow")),
        };
    };
    match found {
        Ok(answer) if usage::cut(&answer) => Costs {
            window: shown,
            seats: BTreeMap::new(),
            note: Some(Text::new("list.costNote.tooMany")),
        },
        Ok(answer) => Costs {
            window: shown,
            seats: summary::by_seat(&usage::rows_of(answer.rows)),
            note: None,
        },
        Err(e) => Costs {
            window: shown,
            seats: BTreeMap::new(),
            note: Some(
                Text::new("list.costNote.unreadable").with_text("why", &usage::unreadable(e)),
            ),
        },
    }
}

/// 表（`templates/actor_table.html`。頁の中に `|safe` で埋める）。
#[derive(Template)]
#[template(path = "actor_table.html")]
pub struct ActorTable {
    rows: Vec<Row>,
    next: Option<String>,
    /// 額の列を出した期間（時の境に揃えた物）と、列を空けた訳。
    cost_window: Option<(Time, Time)>,
    cost_note: Option<Text>,
    /// castlist に聞けなかった訳（相関図の下の表。一覧の頁は、頁ごと誤りの画面にする）。
    failed: Option<Text>,
    /// castlist が答えた時刻。
    pub as_of: Option<Time>,
}

impl ActorTable {
    /// castlist に聞けなかった表（訳だけを書く）。
    pub fn failed(why: Text) -> Self {
        Self {
            rows: Vec::new(),
            next: None,
            cost_window: None,
            cost_note: None,
            failed: Some(why),
            as_of: None,
        }
    }
}

/// 表を castlist から引く（ListActors と、アクターごとの額の ListUsage を一緒に）。`effective` は次の頁の link に書く引数
/// （`after` を除いて書き直す）、`next` はその引数の字から link を組む。名の link の行き先は `hrefs`。
pub async fn load(
    app: &App,
    search: &ActorSearch,
    effective: &Pairs,
    next: impl Fn(String) -> String,
    hrefs: &Hrefs,
    now: OffsetDateTime,
) -> Result<ActorTable, Failure> {
    let (answer, costs) = tokio::join!(app.castlist.actors(search), costs(app, search, now));
    let answer = answer?;
    let next = answer.next_token.as_ref().map(|after| {
        let mut pairs: Pairs = effective
            .iter()
            .filter(|(n, _)| n != "after")
            .cloned()
            .collect();
        pairs.push(("after".to_owned(), after.clone()));
        next(params::query(&pairs))
    });
    Ok(ActorTable {
        rows: answer
            .actors
            .iter()
            .map(|a| row(a, &costs.seats, hrefs))
            .collect(),
        next,
        cost_window: costs.window,
        cost_note: costs.note,
        failed: None,
        as_of: Some(time(&answer.as_of)),
    })
}

/// 表の絞りの form に、今の値を入れて出す（`templates/macros.html` の `table_fields`）。
#[derive(Default)]
pub struct TableForm {
    pub labels: Vec<String>,
    pub active: String,
    pub kind: String,
    pub model: String,
    pub effort: String,
    pub skewed: bool,
    /// form に欄の無い引数（binding・at・launched_by・sort・order・limit と、置き場の頁の引数）。そのまま送り直す。次の頁の
    /// `after` は落とす（絞りを替えたら初めの頁から）。
    pub hidden: Vec<(String, String)>,
}

impl TableForm {
    pub fn new(pairs: &Pairs) -> Self {
        let mut form = Self::default();
        for (name, value) in pairs {
            let value = value.clone();
            match name.as_str() {
                "label" => form.labels.push(value),
                "active" => form.active = value,
                "kind" => form.kind = value,
                "model" => form.model = value,
                "effort" => form.effort = value,
                "skewed" => form.skewed = value == "true",
                "after" => {}
                _ => form.hidden.push((name.clone(), value)),
            }
        }
        form
    }
}
