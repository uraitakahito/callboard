//! 設定（環境変数）。起きる時に 1 度読み、形が違えば起きない。
//!
//! | 名 | 中身 | 既定 |
//! |---|---|---|
//! | `CALLBOARD_LISTEN` | 待ち受ける所 | `0.0.0.0:8080` |
//! | `CALLBOARD_CASTLIST_URL` | castlist に聞く先 | 無い（要る） |
//! | `CALLBOARD_PAGETRAY_URL` | pagetray に聞く先（メッセージの記録） | 無い（要る） |
//! | `CALLBOARD_ARTIFACT_SHELF_URL` | artifact-shelf に聞く先（ページと file） | 無い（要る） |
//! | `CALLBOARD_FOUR_KEYS_URL` | four-keys に聞く先（4 つの数。入口の four-keys の節と Four Keys の頁） | 無い（任意。無ければ入口の four-keys の節と Four Keys の頁は「設定がありません」で、聞かない） |
//! | `CALLBOARD_ACTIONS_STOPWATCH_URL` | actions-stopwatch に聞く先（GitHub Actions の待ちと実行の時間。相関図の CI の帯） | 無い（任意。無ければ相関図は CI の帯を出さず、聞かない） |
//! | `CALLBOARD_ARTIFACT_SHELF_LINK_URL` | browser がページの本文と file を開く URL の頭（artifact-shelf の口） | `http://127.0.0.1:8801` |
//! | `CALLBOARD_HEPTASCOPE_LINK_URL` | 頭の帯の link で、browser が heptascope を開く URL の頭 | `http://127.0.0.1:8804` |
//! | `CALLBOARD_AUTHZDESK_LINK_URL` | 頭の帯の link で、browser が authzdesk を開く URL の頭 | `http://127.0.0.1:8805` |
//! | `CALLBOARD_EXCHANGES_SINCE` | メッセージを送る側が、返事の先（`replyTo`）を付け始めた時刻（RFC 3339） | 無い |
//!
//! 聞く先と link の頭は別に持つ。callboard は container の中から聞き（`http://castlist.box:8080` など）、link は人が host の
//! browser で開く（`http://127.0.0.1:8801` など）ので、届く所が違う。どれも `http://<host>:<port>` の形だけを受ける。
//! castlist の link の頭（`CALLBOARD_CASTLIST_LINK_URL`。0.1.0 にあった）は、castlist の画面をみな callboard に移したので無くした
//! （書いてあっても読まない）。
//!
//! heptascope と authzdesk は、callboard が聞かない画面（頭の帯から移るだけ）なので、link の頭だけを持つ。既定があるので、
//! 書かなくても帯にいつも出る。heptascope の link の頭は、6.0.0 で `CALLBOARD_HEXASCOPE_LINK_URL` から名を替えた（画面の改名に
//! 合わせた）。前の名が書いてあれば、下の artifact-shelf の link の頭と同じ訳で、起きない。
//!
//! ページと file（ページの一覧・file の枠・上げる form・その新着の知らせ）は artifact-shelf に、メッセージの記録は
//! pagetray（3.0.0 から、メッセージの記録だけを持つ）に聞く（AI-59）。どちらも要る（2.0.0 から。1.12.0 までの「無ければ
//! pagetray に聞く」は外した）。2 つは別の server なので、同じ値（字の大小だけが違う物も）を書けば起きない。本文と file を
//! browser が開く link の頭は `CALLBOARD_ARTIFACT_SHELF_LINK_URL`（3.0.0 で `CALLBOARD_PAGETRAY_LINK_URL` から名を替えた。AI-63）。
//! 前の名が書いてあれば、起きない。前の改名（castlist の link の頭・`CALLBOARD_USAGESCOPE_LINK_URL`）は前の名を黙って読まなかったが、
//! この名は既定と違う値を書いた時だけ要る物なので、黙って既定に戻ると、書いた値が効いていないことに気づけないため。
//!
//! four-keys は、ほかの聞く先と違って任意（t-9gxu）。`roster setup` は four-keys を起こさないので、書かなくても起きる。
//! 書かなければ、入口の four-keys の節と Four Keys の頁（`/four-keys/`）に「設定がありません」と出し、four-keys には聞かない。
//! actions-stopwatch も同じ訳で任意（ACTSW-1）。書かなければ、相関図に CI の帯を出さず、図の端に設定が無いことを出す。
//!
//! `CALLBOARD_EXCHANGES_SINCE` は、課題のやりとり（`/messages/tasks/{key}`）が読む。それより前に送った頼みは、返事が無くても待ちにしない
//! （返事の先を付ける前の記録は、頼みと返事がつながっていない）。無ければ、どの頼みも数える。

/// 待ち受ける所の既定（container の中）。
pub const DEFAULT_LISTEN: &str = "0.0.0.0:8080";
/// link の頭の既定。artifact-shelf（ページの本文と file）を、host の browser から開く所。
pub const DEFAULT_ARTIFACT_SHELF_LINK: &str = "http://127.0.0.1:8801";
/// 名を替えた、前の link の頭の名（前の名・今の名・替えた版）。前の名が書いてあれば起きない。
pub const OLD_LINKS: [(&str, &str, &str); 2] = [
    (
        "CALLBOARD_PAGETRAY_LINK_URL",
        "CALLBOARD_ARTIFACT_SHELF_LINK_URL",
        "3.0.0",
    ),
    (
        "CALLBOARD_HEXASCOPE_LINK_URL",
        "CALLBOARD_HEPTASCOPE_LINK_URL",
        "6.0.0",
    ),
];
/// link の頭の既定。heptascope を、host の browser から開く所。
pub const DEFAULT_HEPTASCOPE_LINK: &str = "http://127.0.0.1:8804";
/// link の頭の既定。authzdesk を、host の browser から開く所（authzdesk の `AUTHZDESK_PUBLIC_URL` と同じ字。`localhost` に
/// すると、サインインの cookie の host が戻り先と食い違う）。
pub const DEFAULT_AUTHZDESK_LINK: &str = "http://127.0.0.1:8805";

/// 頭の帯から移る、callboard の外の画面の URL の頭（`http://<host>:<port>`。後ろの `/` は無い）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Apps {
    pub heptascope: String,
    pub authzdesk: String,
}

impl Default for Apps {
    fn default() -> Self {
        Self {
            heptascope: DEFAULT_HEPTASCOPE_LINK.to_owned(),
            authzdesk: DEFAULT_AUTHZDESK_LINK.to_owned(),
        }
    }
}

/// 呼ぶ先のうち、browser も直に開く物（artifact-shelf。ページの本文と file）の居場所。どちらも `http://<host>:<port>`（後ろの `/` は無い）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Base {
    /// 聞く先。
    pub api: String,
    /// browser が開く URL の頭。
    pub link: String,
}

/// 読んだ設定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub listen: String,
    /// castlist に聞く先（`http://<host>:<port>`）。
    pub castlist: String,
    /// pagetray（メッセージの記録）に聞く先（`http://<host>:<port>`）。
    pub pagetray: String,
    /// artifact-shelf（ページと file）の居場所（聞く先は pagetray と別の所）。
    pub artifact_shelf: Base,
    /// four-keys（4 つの数）に聞く先（`http://<host>:<port>`）。任意。
    pub four_keys: Option<String>,
    /// GitHub Actions の時間を聞く先（任意）。
    pub actions_stopwatch: Option<String>,
    /// 頭の帯から移る画面。
    pub apps: Apps,
    /// 送る側が返事の先を付け始めた時刻（UNIX のミリ秒）。
    pub exchanges_since: Option<i64>,
}

impl Settings {
    /// 環境変数から読む。形が違えば、その訳。
    pub fn from_env() -> Result<Self, String> {
        Self::read(|name| std::env::var(name).ok())
    }

    /// 名から値を引く関数で読む（試験は環境変数を使わずに呼ぶ）。空の値は、無いのと同じ。
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let get = |name: &str| get(name).filter(|v| !v.is_empty());
        if let Some((old, new, version)) = OLD_LINKS.iter().find(|(old, ..)| get(old).is_some()) {
            return Err(format!(
                "{old} は {version} で {new} に名を替えた（前の名は読まない。新しい名で書く）"
            ));
        }
        let api = |name: &str| -> Result<String, String> {
            let name = format!("CALLBOARD_{name}_URL");
            let value = get(&name).ok_or_else(|| {
                format!("{name} が無い（聞く先を http://<host>:<port> の形で書く）")
            })?;
            parse_base(&value).map_err(|rule| format!("{name} は {rule}"))
        };
        let link_or = |name: &str, default: &str| -> Result<String, String> {
            let name = format!("CALLBOARD_{name}_LINK_URL");
            let value = get(&name).unwrap_or_else(|| default.to_owned());
            parse_base(&value).map_err(|rule| format!("{name} は {rule}"))
        };
        let exchanges_since = get("CALLBOARD_EXCHANGES_SINCE")
            .map(|value| {
                time::OffsetDateTime::parse(
                    &value,
                    &time::format_description::well_known::Rfc3339,
                )
                .map(|t| i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap_or(i64::MAX))
                .map_err(|_| {
                    format!(
                        "CALLBOARD_EXCHANGES_SINCE は RFC 3339 の時刻（2026-11-28T08:00:00Z の形。{value}）"
                    )
                })
            })
            .transpose()?;
        let pagetray = api("PAGETRAY")?;
        let artifact_shelf = Base {
            api: api("ARTIFACT_SHELF")?,
            link: link_or("ARTIFACT_SHELF", DEFAULT_ARTIFACT_SHELF_LINK)?,
        };
        // scheme と host は字の大小を見ない（port は数）。localhost と 127.0.0.1 のような別の字の同じ所は見分けない。
        if artifact_shelf.api.eq_ignore_ascii_case(&pagetray) {
            return Err(format!(
                "CALLBOARD_ARTIFACT_SHELF_URL は CALLBOARD_PAGETRAY_URL と別の server を書く（どちらも {pagetray}。ページと file は artifact-shelf、メッセージの記録は pagetray）"
            ));
        }
        Ok(Self {
            exchanges_since,
            listen: get("CALLBOARD_LISTEN").unwrap_or_else(|| DEFAULT_LISTEN.to_owned()),
            castlist: api("CASTLIST")?,
            pagetray,
            artifact_shelf,
            four_keys: get("CALLBOARD_FOUR_KEYS_URL")
                .map(|value| {
                    parse_base(&value).map_err(|rule| format!("CALLBOARD_FOUR_KEYS_URL は {rule}"))
                })
                .transpose()?,
            actions_stopwatch: get("CALLBOARD_ACTIONS_STOPWATCH_URL")
                .map(|value| {
                    parse_base(&value)
                        .map_err(|rule| format!("CALLBOARD_ACTIONS_STOPWATCH_URL は {rule}"))
                })
                .transpose()?,
            apps: Apps {
                heptascope: link_or("HEPTASCOPE", DEFAULT_HEPTASCOPE_LINK)?,
                authzdesk: link_or("AUTHZDESK", DEFAULT_AUTHZDESK_LINK)?,
            },
        })
    }
}

/// `http://<host>:<port>`（後ろの `/` は無くてよい）を、後ろの `/` の無い形にそろえる。path・利用者の名・`https://` は受けない
/// （pagetray が castlist の居場所を読む決まりと同じ）。
fn parse_base(url: &str) -> Result<String, String> {
    let rule = || format!("http://<host>:<port> の形（{url}）");
    let addr = url
        .strip_prefix("http://")
        .map(|rest| rest.strip_suffix('/').unwrap_or(rest))
        .ok_or_else(rule)?;
    let (host, port) = addr.rsplit_once(':').ok_or_else(rule)?;
    let host_ok = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'));
    let port_ok =
        port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok_and(|p| p > 0);
    if !host_ok || !port_ok {
        return Err(rule());
    }
    Ok(format!("http://{addr}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pairs: &[(&str, &str)]) -> Result<Settings, String> {
        Settings::read(|name| {
            pairs
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    const BOTH: [(&str, &str); 3] = [
        ("CALLBOARD_CASTLIST_URL", "http://castlist.box:8080"),
        ("CALLBOARD_PAGETRAY_URL", "http://pagetray:8080/"),
        (
            "CALLBOARD_ARTIFACT_SHELF_URL",
            "http://artifact-shelf.box:8080/",
        ),
    ];

    #[test]
    fn 聞く先だけを書けば_ほかは既定() {
        let settings = read(&BOTH).unwrap();
        assert_eq!(settings.listen, "0.0.0.0:8080");
        assert_eq!(settings.castlist, "http://castlist.box:8080");
        // 後ろの / は落とす。
        assert_eq!(settings.pagetray, "http://pagetray:8080");
        assert_eq!(settings.artifact_shelf.link, "http://127.0.0.1:8801");
        assert_eq!(
            settings.artifact_shelf.api,
            "http://artifact-shelf.box:8080"
        );
        assert_eq!(settings.apps.heptascope, "http://127.0.0.1:8804");
        assert_eq!(settings.apps.authzdesk, "http://127.0.0.1:8805");
        assert_eq!(settings.apps, Apps::default());
    }

    #[test]
    fn 書いた値を使い_空の値は無いのと同じ() {
        let mut pairs = BOTH.to_vec();
        pairs.push(("CALLBOARD_LISTEN", "127.0.0.1:18813"));
        // 0.1.0 にあった castlist の link の頭は、書いてあっても読まない（形が違っても断らない）。
        pairs.push(("CALLBOARD_CASTLIST_LINK_URL", "なんでも"));
        pairs.push((
            "CALLBOARD_ARTIFACT_SHELF_LINK_URL",
            "http://localhost:18801",
        ));
        pairs.push(("CALLBOARD_HEPTASCOPE_LINK_URL", "http://127.0.0.1:18834/"));
        pairs.push(("CALLBOARD_AUTHZDESK_LINK_URL", ""));
        let settings = read(&pairs).unwrap();
        assert_eq!(settings.listen, "127.0.0.1:18813");
        assert_eq!(settings.artifact_shelf.link, "http://localhost:18801");
        assert_eq!(settings.apps.heptascope, "http://127.0.0.1:18834");
        assert_eq!(settings.apps.authzdesk, "http://127.0.0.1:8805");
    }

    #[test]
    fn artifact_shelf_に_pagetray_と同じ所を書けば起きない() {
        let with = |value: &'static str| {
            let mut pairs: Vec<_> = BOTH
                .iter()
                .filter(|(n, _)| *n != "CALLBOARD_ARTIFACT_SHELF_URL")
                .copied()
                .collect();
            pairs.push(("CALLBOARD_ARTIFACT_SHELF_URL", value));
            read(&pairs)
        };
        // 後ろの / の有る無しと、字の大小は問わない（1.12.0 までは、同じ値は「分けない」の印だった）。
        for value in [
            "http://pagetray:8080",
            "http://pagetray:8080/",
            "http://PageTray:8080",
        ] {
            let error = with(value).unwrap_err();
            assert!(
                error.contains("CALLBOARD_ARTIFACT_SHELF_URL")
                    && error.contains("CALLBOARD_PAGETRAY_URL"),
                "{value}: {error}"
            );
        }
        // 別の所なら、そのまま。
        assert_eq!(
            with("http://pagetray:8081").unwrap().artifact_shelf.api,
            "http://pagetray:8081"
        );
    }

    #[test]
    fn 前の_link_の頭の名が書いてあれば起きない() {
        // 3.0.0・6.0.0 で名を替えた。既定と同じ値でも断る（書いた人に、名が替わったことを知らせる）。
        // 新しい名と並べて書いても断る。空は、無いのと同じ。
        for (old, new, values) in [
            (
                "CALLBOARD_PAGETRAY_LINK_URL",
                "CALLBOARD_ARTIFACT_SHELF_LINK_URL",
                ["http://127.0.0.1:8801", "http://localhost:18801"],
            ),
            (
                "CALLBOARD_HEXASCOPE_LINK_URL",
                "CALLBOARD_HEPTASCOPE_LINK_URL",
                ["http://127.0.0.1:8804", "http://localhost:18834"],
            ),
        ] {
            for value in values {
                for with_new in [false, true] {
                    let mut pairs = BOTH.to_vec();
                    pairs.push((old, value));
                    if with_new {
                        pairs.push((new, value));
                    }
                    let error = read(&pairs).unwrap_err();
                    assert!(error.contains(old) && error.contains(new), "{error}");
                }
            }
            let mut empty = BOTH.to_vec();
            empty.push((old, ""));
            assert!(read(&empty).is_ok(), "{old}");
        }
    }

    #[test]
    fn 聞く先が無ければ_名を書いて断る() {
        // 空も、無いのと同じ（1.12.0 までは、artifact-shelf が無ければ pagetray に聞いた）。
        for missing in [
            "CALLBOARD_CASTLIST_URL",
            "CALLBOARD_PAGETRAY_URL",
            "CALLBOARD_ARTIFACT_SHELF_URL",
        ] {
            let pairs: Vec<_> = BOTH
                .iter()
                .filter(|(n, _)| *n != missing)
                .copied()
                .collect();
            let error = read(&pairs).unwrap_err();
            assert!(error.contains(missing), "{error}");
            let mut empty = pairs.clone();
            empty.push((missing, ""));
            let error = read(&empty).unwrap_err();
            assert!(error.contains(missing), "{error}");
        }
    }

    #[test]
    fn 形の違う値は_名と値を書いて断る() {
        for (name, value) in [
            ("CALLBOARD_CASTLIST_URL", "https://castlist.box:8080"),
            ("CALLBOARD_CASTLIST_URL", "http://castlist.box"),
            ("CALLBOARD_CASTLIST_URL", "http://castlist.box:8080/api"),
            ("CALLBOARD_CASTLIST_URL", "http://user@castlist.box:8080"),
            ("CALLBOARD_PAGETRAY_URL", "http://pagetray:0"),
            ("CALLBOARD_PAGETRAY_URL", "pagetray:8080"),
            (
                "CALLBOARD_ARTIFACT_SHELF_URL",
                "https://artifact-shelf.box:8080",
            ),
            ("CALLBOARD_ARTIFACT_SHELF_URL", "artifact-shelf.box:8080"),
            (
                "CALLBOARD_ARTIFACT_SHELF_LINK_URL",
                "http://127.0.0.1:8801/x",
            ),
            ("CALLBOARD_ARTIFACT_SHELF_LINK_URL", "http://:8801"),
            ("CALLBOARD_HEPTASCOPE_LINK_URL", "https://127.0.0.1:8804"),
            ("CALLBOARD_AUTHZDESK_LINK_URL", "http://127.0.0.1:8805/area"),
        ] {
            let mut pairs: Vec<_> = BOTH.iter().filter(|(n, _)| *n != name).copied().collect();
            pairs.push((name, value));
            let error = read(&pairs).unwrap_err();
            assert!(error.contains(name) && error.contains(value), "{error}");
        }
    }

    #[test]
    fn 任意の聞く先は_書けば形を見て読む() {
        type Field = fn(&Settings) -> Option<&str>;
        let fields: [(&'static str, Field); 2] = [
            ("CALLBOARD_FOUR_KEYS_URL", |s| s.four_keys.as_deref()),
            ("CALLBOARD_ACTIONS_STOPWATCH_URL", |s| {
                s.actions_stopwatch.as_deref()
            }),
        ];
        for (name, field) in fields {
            // 書かなければ無い（起きる）。空も、無いのと同じ。
            assert_eq!(field(&read(&BOTH).unwrap()), None, "{name}");
            let with = |value: &'static str| {
                let mut pairs = BOTH.to_vec();
                pairs.push((name, value));
                read(&pairs)
            };
            assert_eq!(field(&with("").unwrap()), None, "{name}");
            // 後ろの / は落とす。
            assert_eq!(
                field(&with("http://upstream.box:8080/").unwrap()),
                Some("http://upstream.box:8080"),
                "{name}"
            );
            // 形が違えば、名と値を書いて起きない。
            for value in [
                "https://upstream.box:8080",
                "upstream.box:8080",
                "http://upstream.box:8080/api",
            ] {
                let error = with(value).unwrap_err();
                assert!(error.contains(name) && error.contains(value), "{error}");
            }
        }
    }

    #[test]
    fn 返事の先を付け始めた時刻は_rfc_3339_で読み_無ければ無い_形が違えば起きない() {
        let base = [
            ("CALLBOARD_CASTLIST_URL", "http://c:1"),
            ("CALLBOARD_PAGETRAY_URL", "http://p:2"),
            ("CALLBOARD_ARTIFACT_SHELF_URL", "http://a:3"),
        ];
        assert_eq!(read(&base).unwrap().exchanges_since, None);
        let with = |value: &'static str| {
            let mut pairs = base.to_vec();
            pairs.push(("CALLBOARD_EXCHANGES_SINCE", value));
            read(&pairs)
        };
        // 2026-11-28T04:00:00Z（日本の時刻で書いても同じ時）。
        assert_eq!(
            with("2026-11-28T04:00:00Z").unwrap().exchanges_since,
            Some(1_795_838_400_000)
        );
        assert_eq!(
            with("2026-11-28T13:00:00+09:00").unwrap().exchanges_since,
            Some(1_795_838_400_000)
        );
        assert_eq!(with("").unwrap().exchanges_since, None);
        assert_eq!(
            with("2026-11-28 04:00").unwrap_err(),
            "CALLBOARD_EXCHANGES_SINCE は RFC 3339 の時刻（2026-11-28T08:00:00Z の形。2026-11-28 04:00）"
        );
    }
}
