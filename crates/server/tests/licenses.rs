//! 画面が browser に配る、取り込んだ script（cytoscape・i18next・束ねた network3d）の許しの文: `GET /licenses/<名>`。
//! - `static/vendor/` の LICENSE の写しを、text で返す。
//! - どの画面の足にも、この 3 つへの link がある。
//! - 決めた名のほかは 404。
mod common;

use axum::http::{StatusCode, header};
use common::{App, get};

const FILES: [(&str, &str); 3] = [
    (
        "/licenses/cytoscape-LICENSE",
        include_str!("../../../static/vendor/cytoscape-LICENSE"),
    ),
    (
        "/licenses/i18next-LICENSE",
        include_str!("../../../static/vendor/i18next-LICENSE"),
    ),
    (
        "/licenses/network3d-LICENSES.txt",
        include_str!("../../../static/vendor/network3d-LICENSES.txt"),
    ),
];

#[tokio::test]
async fn 取り込んだ_script_の許しの文を_text_で返す() {
    let app = App::start().await;
    for (path, want) in FILES {
        let (status, headers, body) = app.send(get(path)).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        assert_eq!(body, want, "{path}");
        assert!(body.contains("Permission is hereby granted"), "{path}");
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap(),
            "text/plain; charset=utf-8",
            "{path}"
        );
        assert_eq!(
            headers.get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
            "nosniff",
            "{path}"
        );
        // HTML でないので、画面の CSP は付かない。
        assert!(
            headers.get(header::CONTENT_SECURITY_POLICY).is_none(),
            "{path}"
        );
    }
}

#[tokio::test]
async fn どの画面の足にも_許しの文への_link_がある() {
    let app = App::start().await;
    // 足は templates/base.html にあり、どの画面（誤りの画面も）に出る。呼ぶ先の偽の答えに依らず見る（状態は見ない）。
    for page in [
        "/",
        "/actors/",
        "/graph/network",
        "/messages",
        "/pages/",
        "/no/such",
    ] {
        let (_, _, body) = app.send(get(page)).await;
        let foot = &body[body
            .find("<footer>")
            .unwrap_or_else(|| panic!("{page}: 足が無い"))..];
        for (path, _) in FILES {
            assert!(foot.contains(&format!("href=\"{path}\"")), "{page}: {foot}");
        }
        assert!(
            foot.contains("data-i18n=\"common.licenses\""),
            "{page}: {foot}"
        );
    }
}

#[tokio::test]
async fn 決めた名のほかは_404() {
    let app = App::start().await;
    for path in [
        "/licenses/",
        "/licenses/musl-COPYRIGHT",
        "/licenses/callboard-server.third-party.txt",
        "/licenses/cytoscape-LICENSE/",
        "/licenses/network3d-LICENSES",
    ] {
        let (status, _, body) = app.send(get(path)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}: {body}");
    }
}
