//! callboard の server を起こす binary（image の中の /callboard-server）。
//! - 設定は環境変数（[`callboard::config`]）。形が違えば、訳を出して起きない。
//! - 記録は stdout だけ（callboard は data も volume も持たない）。
//! - 止める合図（SIGTERM・SIGINT）で新しい問い合わせを断り、走っている物を終えてから閉じる（新着の知らせの流れは、合図で閉じる）。
use std::process::ExitCode;

use callboard::config::Settings;
use tokio::signal::unix::{SignalKind, signal};

#[tokio::main]
async fn main() -> ExitCode {
    if std::env::args().len() > 1 {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    tracing_subscriber::fmt().with_ansi(false).init();
    match serve().await {
        Ok(()) => {
            tracing::info!("callboard stopped");
            ExitCode::SUCCESS
        }
        Err(e) => {
            tracing::error!("callboard: {e}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "使い方: callboard-server（環境変数 CALLBOARD_LISTEN・CALLBOARD_CASTLIST_URL・CALLBOARD_ARTIFACT_SHELF_URL・CALLBOARD_PAGETRAY_URL・CALLBOARD_FOUR_KEYS_URL・CALLBOARD_ACTIONS_STOPWATCH_URL・CALLBOARD_ARTIFACT_SHELF_LINK_URL・CALLBOARD_HEPTASCOPE_LINK_URL・CALLBOARD_AUTHZDESK_LINK_URL・CALLBOARD_EXCHANGES_SINCE で起きる）";

/// 起きて、止める合図まで受け続ける。
async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let settings = Settings::from_env()?;
    // container の中では PID 1 になる。PID 1 は、受け口を作らないと止める合図を無視する。
    // 合図が来たら新しい問い合わせを断り、走っている物を終えてから閉じる。
    // 受け口は、待ち受ける前に作る。起きた行を見てすぐ合図を送る物（試験など）の合図も、受けてから閉じる（受け口の無い
    // 間に来ると、合図の既定のとおり殺される。pagetray の t-x36a・t-q4kd）。待ち受ける間に来た合図は、待ち受けた後に受けて、すぐ閉じる。
    let mut term = signal(SignalKind::terminate())?;
    let mut int = signal(SignalKind::interrupt())?;
    let listener = tokio::net::TcpListener::bind(&settings.listen).await?;
    // 待ち受けた所を出す（port を 0 にして空いた port を取らせた時も、取れた port が読める）。
    tracing::info!(
        "callboard {} listen={} castlist={} pagetray={} artifact-shelf={} four-keys={} actions-stopwatch={}",
        env!("CARGO_PKG_VERSION"),
        listener.local_addr()?,
        settings.castlist,
        settings.pagetray,
        settings.artifact_shelf.api,
        // 任意の聞く先。無ければ「-」。
        settings.four_keys.as_deref().unwrap_or("-"),
        settings.actions_stopwatch.as_deref().unwrap_or("-"),
    );
    // 流し続ける答え（新着の知らせの中継）は、合図で閉じる（閉じないと、browser が切るまで終われない）。
    let closing = callboard::Closing::new();
    let config = callboard::Config {
        closing: closing.clone(),
        ..callboard::Config::default()
    };
    axum::serve(listener, callboard::app_with(&settings, config))
        .with_graceful_shutdown(async move {
            let name = tokio::select! {
                _ = term.recv() => "SIGTERM",
                _ = int.recv() => "SIGINT",
            };
            tracing::info!("signal {name}");
            closing.cancel();
        })
        .await?;
    Ok(())
}
