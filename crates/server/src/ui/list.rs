//! アクターの一覧（`GET /actors/`）。castlist の画面（castlist の `/`）から移した物。
//!
//! 表と、その引数の確かめ・castlist への問いは [`super::actor_table`]（相関図の下の表と同じ部品）。ここは、稼働した期間の欄
//! （`active_from`・`active_to`）と、条件が無い時の既定の窓を足す。
use std::sync::Arc;

use askama::Template;
use aws_smithy_types::DateTime;
use aws_smithy_types::date_time::Format;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use time::OffsetDateTime;

use super::actor_panel::Hrefs;
use super::actor_table::{self, ActorTable, TableForm};
use super::i18n::{Text, filters};
use super::params::{self, LIST_PERIOD, PageError, Pairs, Params};
use super::time::{Time, stamp};
use super::{CSS_HREF, Nav, error_page, render};
use crate::App;

/// 一覧の道。
pub const PATH: &str = "/actors/";

/// 条件が無い時の一覧: この日数の間に稼働した者（`active_from` を今からこの日数前にする）。
const DEFAULT_DAYS: i64 = 7;

#[derive(Template)]
#[template(path = "list.html")]
struct ListPage<'a> {
    css: &'static str,
    nav: &'a Nav,
    table: ActorTable,
    /// 条件が無かったので、既定の窓（この 7 日）で出したか。
    defaulted: bool,
    days: i64,
    form: Form,
    /// 期間をすぐ選ぶ link（名と URL）。
    quick: Vec<(Text, String)>,
    as_of: Option<Time>,
}

/// 絞りの form に、今の値を入れて出す: 表の絞り（[`TableForm`]）と、稼働した期間の欄。
struct Form {
    table: TableForm,
    active_from: String,
    active_to: String,
}

impl Form {
    fn new(pairs: &Pairs) -> Self {
        let value = |name: &str| {
            pairs
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| params::to_local(v))
                .unwrap_or_default()
        };
        let rest: Pairs = pairs
            .iter()
            .filter(|(n, _)| !LIST_PERIOD.contains(&n.as_str()))
            .cloned()
            .collect();
        Self {
            table: TableForm::new(&rest),
            active_from: value("active_from"),
            active_to: value("active_to"),
        }
    }
}

/// `GET /actors/`: アクターの一覧。空の値は付けなかったのと同じ（form は空の欄も送る）。
/// 既定は新しい順（`order=desc`）。絞る条件が無ければ、この 7 日に稼働した者を出す。
pub async fn list(
    State(app): State<Arc<App>>,
    q: Result<Query<Pairs>, QueryRejection>,
) -> Response {
    match list_page(&app, q).await {
        Ok(page) => render(StatusCode::OK, &page),
        Err(PageError(status, message)) => error_page(&app.nav, status, &message),
    }
}

async fn list_page(
    app: &App,
    q: Result<Query<Pairs>, QueryRejection>,
) -> Result<ListPage<'_>, PageError> {
    let mut pairs = params::pairs(q)?;
    pairs.retain(|(_, v)| !v.is_empty());
    params::period(&mut pairs, LIST_PERIOD)?;
    let form = Form::new(&pairs);
    let now = OffsetDateTime::now_utc();
    let quick = params::quick_links(PATH, &pairs, LIST_PERIOD, now);
    let mut effective = pairs.clone();
    actor_table::defaults(&mut effective);
    // 引数の名は、期間を絞りの「at」の後に並べる（知らない引数の 400 の画面に、この順で書く）。
    let at = actor_table::PARAMS
        .iter()
        .position(|n| *n == "at")
        .map_or(0, |i| i + 1);
    let (head, tail) = actor_table::PARAMS.split_at(at);
    let names: Vec<&str> = head
        .iter()
        .chain(&LIST_PERIOD)
        .chain(tail)
        .copied()
        .collect();
    let p = Params::new(effective.clone(), &names, &["label"])?;
    let mut search = actor_table::search(&p)?;
    let defaulted = !actor_table::narrowed(&search);
    if defaulted {
        let from = stamp(now - time::Duration::days(DEFAULT_DAYS));
        search.active_from = DateTime::from_str(&from, Format::DateTime).ok();
        // 次の頁も、同じ窓で続ける。
        effective.push(("active_from".to_owned(), from));
    }
    // castlist が引数を断った時（callboard の確かめを通った物なので、ふつうは起きない）は、castlist の訳を、そのまま書く。
    let mut table = actor_table::load(
        app,
        &search,
        &effective,
        |q| format!("{PATH}?{q}"),
        &Hrefs::Profile,
        now,
    )
    .await
    .map_err(|e| params::failed("castlist", e))?;
    Ok(ListPage {
        css: &CSS_HREF,
        nav: &app.nav,
        as_of: table.as_of.take(),
        table,
        defaulted,
        days: DEFAULT_DAYS,
        form,
        quick,
    })
}
