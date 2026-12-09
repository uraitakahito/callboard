//! プロフィール（`GET /actors/{id}`）。中身は選んだアクターの盤（[`super::actor_panel`]）で、相関図の盤と同じ部品を描く。
use std::sync::Arc;

use askama::Template;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;

use super::actor_panel::{self, ActorPanel, Hrefs, Loaded};
use super::i18n::{Text, filters};
use super::{CSS_HREF, Nav, error_page, render};
use crate::App;

#[derive(Template)]
#[template(path = "profile.html")]
struct ProfilePage<'a> {
    css: &'static str,
    nav: &'a Nav,
    panel: ActorPanel,
}

/// `GET /actors/{id}`: 1 つのアクターのプロフィール。無いアクターは 404 の画面。castlist に聞けなければ 503 の画面。
pub async fn profile(State(app): State<Arc<App>>, Path(id): Path<String>) -> Response {
    let nav = &app.nav;
    match actor_panel::load(&app, &id, Hrefs::Profile).await {
        Loaded::Found(panel) => render(
            StatusCode::OK,
            &ProfilePage {
                css: &CSS_HREF,
                nav,
                panel: *panel,
            },
        ),
        Loaded::NotFound => error_page(nav, StatusCode::NOT_FOUND, &Text::new("profile.notFound")),
        Loaded::Unavailable(message) => error_page(nav, StatusCode::SERVICE_UNAVAILABLE, &message),
    }
}
