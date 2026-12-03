//! 画面の字で、持ち主の名を取り違えない（AI-63）。
//!
//! ページと file は artifact-shelf が持ち、pagetray はメッセージの記録だけを持つ（AI-59）。前は、ページの画面の字が
//! 「pagetray」と書いていて、読む人が「ページ＝pagetray」と取り違えた。ページの画面（`pages`）の字に pagetray の名が戻って
//! 来ないことと、題に持ち主の名が付いていることを見る。

use serde_json::Value;

fn locale(lang: &str) -> Value {
    let text = match lang {
        "ja" => include_str!("../../../static/locales/ja.json"),
        "en" => include_str!("../../../static/locales/en.json"),
        _ => unreachable!("{lang}"),
    };
    serde_json::from_str(text).unwrap()
}

/// 字の木の葉（字）をみな集める。
fn strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) => out.push(s.clone()),
        Value::Object(map) => map.values().for_each(|v| strings(v, out)),
        Value::Array(items) => items.iter().for_each(|v| strings(v, out)),
        _ => {}
    }
}

#[test]
fn ページの画面の字に_pagetray_の名が無い() {
    for lang in ["ja", "en"] {
        let mut texts = Vec::new();
        strings(&locale(lang)["pages"], &mut texts);
        assert!(!texts.is_empty(), "{lang}");
        let found: Vec<_> = texts.iter().filter(|t| t.contains("pagetray")).collect();
        assert!(found.is_empty(), "{lang}: {found:?}");
    }
}

#[test]
fn 題に持ち主の名が付く() {
    for lang in ["ja", "en"] {
        let l = locale(lang);
        for key in ["title", "titleWaiting", "heading"] {
            let pages = l["pages"][key].as_str().unwrap();
            assert!(
                pages.contains("(artifact-shelf)") || pages.contains("（artifact-shelf）"),
                "{lang} pages.{key}: {pages}"
            );
            let messages = l["messages"][key].as_str().unwrap();
            assert!(
                messages.contains("(pagetray)") || messages.contains("（pagetray）"),
                "{lang} messages.{key}: {messages}"
            );
        }
        let legend = l["home"]["legend"].as_str().unwrap();
        assert!(
            legend.contains("artifact-shelf") && legend.contains("pagetray"),
            "{lang}: {legend}"
        );
    }
}
