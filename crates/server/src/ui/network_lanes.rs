//! 相関図の「期間の筋」の並べ方（純な計算。castlist に触らない。AI-47）: 期間に稼働したアクターと線から、課題ごとの筋・真ん中の軸に
//! 置くアクター・目盛りを出す。描くのは browser の script（`static/network.js`）で、ここは置き場を決める材料だけを作る。
//!
//! - 時刻は UNIX の時からのミリ秒（castlist が受けた時刻）。
//! - アクターは、castlist の `ListActors` を稼働した期間の窓で引いた物（最初の登場から最後の退場まで、退場が無ければ今まで、が窓に掛かるアクター）と、
//!   人のアクター（登場の出来事を持たないことがあり、稼働の窓に入らないので、GetTimeline が線の端として返す点から足す。期間に稼働したアクターと線で
//!   結ばれていない人は入らない）。稼働した間（稼働中なら今まで）が窓に掛からないアクターは落とす（castlist は稼働中のアクターを先の窓にも入れる）。
//! - 置き場（[`Place`]）: 人と、課題をまたぐアクター（役割が `tpm`・`auditor`・`devops-engineer`）は真ん中の軸。ほかのアクターは、課題の Key
//!   （ラベル `tpm.subject`、無ければ `tpm.key`）の筋。役割はラベル `tpm.role`。ラベルの無いアクター（前の版の roster が起こしたアクターなど）
//!   だけ、名の決まり `<Key>-<役>.<番号>` を控えに使う。Key も役割も取れないアクターは、筋に乗せず数だけを返す。
//! - 筋は Key の大小をそろえて 1 つにまとめる（`AI-47` と、名の決まりから取った `ai-47`）。見せる字は、ラベルから取った物を先に使う。
//!   `tpm.subject` の無い前の版のアクターの `tpm.key`（`t-m4pw.staff` のような名簿の Key）は、`.` の前（親の課題）を取る。
//! - 筋の始めと終わりは、その課題のアクターの最初の登場と最後の退場（稼働中のアクターがあれば今）。終わりは窓の終わりで切る。
//! - 筋のアクターごとの帯（`spans`）は、アクターの出来事から、タイムラインと同じ決め方（[`super::presence`]）で作る。停止の後にまた来れば帯は別、
//!   稼働中なら今まで（`open`）、推しの幕引きで終わった帯は `inferred`。窓の外は切る。出来事を与えないアクター（GetTimeline の点に
//!   無いアクター: 窓の始め [`events_from`] より前に登録され、窓の中のアクターと線で結ばれないアクター）は、最初の登場から最後の退場までの 1 本。
//!   軸のアクターは帯を持たない（空）。
//! - 「動いている」（`live`）は、窓が今まで届いていて（窓の終わりが今かそれより後）、アクターが今稼働中の時だけ。過去の窓では光らない。
//! - 線は、両端がアクターに在る物だけ（種類 `launched`・`continued` を残す）。
//! - 同じ入力からは、いつも同じ答え（筋は始めの順、同じなら Key の字の順。アクターは、与えた順（castlist の最初の登場の順））。
use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Value, json};

use super::presence::{Presence, stays};

/// 役割の鍵・課題の鍵・名簿の Key の鍵（roster がアクターに付けるラベル）。
pub const ROLE: &str = "tpm.role";
pub const SUBJECT: &str = "tpm.subject";
pub const KEY: &str = "tpm.key";

/// 真ん中の軸に置く役割（課題をまたぐアクター）。
const AXIS_ROLES: &[&str] = &["tpm", "auditor", "devops-engineer"];

/// 名の決まりの役の略（`ai-47-swe.1` の `swe`）と、役割の名（`tpm.role` の値）。
const SHORT_ROLES: &[(&str, &str)] = &[
    ("swe", "software-engineer"),
    ("staff", "staff-engineer"),
    ("lead", "tech-lead"),
    ("sustaining", "sustaining-engineer"),
    ("devops", "devops-engineer"),
    ("audit", "auditor"),
    ("tpm", "tpm"),
];

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// 目盛りを揃える時差（日本時間）。
const JST: i64 = 9 * HOUR;

/// 期間を引数で書かなかった時の長さ（直近 24 時間）。
pub const DEFAULT_SPAN_MS: i64 = DAY;

/// 線と出来事を引く窓の始めを、期間の始めより前に延ばす上限（7 日）。castlist の GetTimeline は頁を分けないので、何週も前に登録され、
/// まだ動いているアクターが 1 つ在っても、窓に登録される組が延びないように（答えの大きさは、点のアクターの出来事の全部でも決まるので、
/// 長く動く軸のアクターが点に入れば、その歴史の分は延びる）。
pub const EVENTS_LOOKBACK_MS: i64 = 7 * DAY;

/// アクター 1 つ（`ListActors` の行から、要る欄だけ）。
#[derive(Clone, Debug, Default)]
pub struct Seat {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub labels: HashMap<String, String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub present: bool,
    pub inferred: bool,
    /// 登録を受けた時刻。
    pub received: i64,
    /// 最初の登場・最後の退場を受けた時刻。
    pub entered: Option<i64>,
    pub exited: Option<i64>,
    /// 居る・居ないを替える出来事（受けた順。GetTimeline の点に在るアクターの、出来事の全部）。与えなければ（点に無いアクター）、帯は最初の
    /// 登場から最後の退場までの 1 本。
    pub presence: Vec<(i64, Presence)>,
}

/// 線 1 つ（`GetTimeline` の線から）。
#[derive(Clone, Debug)]
pub struct Line {
    pub id: String,
    /// `launched`（起こした）か `continued`（後を継いだ）。
    pub kind: String,
    pub from: String,
    pub to: String,
}

/// アクターの置き場。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// 真ん中の軸（人と、課題をまたぐアクター）。
    Axis,
    /// 課題の筋（Key）。
    Lane(String),
    /// 筋に乗らない（Key も役割も取れない）。
    Unplaced,
}

/// 名の決まり `<Key>-<役>.<番号>` から、Key と役割の名を取る（`ai-tpm.13` は Key `ai`・役割 `tpm`）。
/// `<役>.<番号>`（`tpm.1`）は Key 無しで役割だけ。役の略が決まりに無い名は、どちらも無し。
pub fn from_name(name: &str) -> (Option<String>, Option<&'static str>) {
    let Some((head, number)) = name.rsplit_once('.') else {
        return (None, None);
    };
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return (None, None);
    }
    let (key, short) = match head.rsplit_once('-') {
        Some((key, short)) if !key.is_empty() => (Some(key), short),
        _ => (None, head),
    };
    match SHORT_ROLES.iter().find(|(s, _)| *s == short) {
        Some((_, role)) => (key.map(str::to_owned), Some(role)),
        None => (None, None),
    }
}

/// アクターの役割（ラベル `tpm.role`、無ければ名の決まり）。
pub fn role_of(seat: &Seat) -> Option<String> {
    seat.labels
        .get(ROLE)
        .filter(|r| !r.is_empty())
        .cloned()
        .or_else(|| from_name(&seat.name).1.map(str::to_owned))
}

/// 筋の Key と、ラベルから取ったか（見せる字は、ラベルから取った物を先に使う）。
/// `tpm.key` から取る時、名簿の Key の印（`t-m4pw.staff` の `.staff`）は落とす（`tpm.subject` の無い前の版のアクター）。
pub fn lane_key(seat: &Seat) -> Option<(String, bool)> {
    let label = |k: &str| seat.labels.get(k).filter(|v| !v.is_empty()).cloned();
    if let Some(subject) = label(SUBJECT) {
        return Some((subject, true));
    }
    if let Some(key) = label(KEY) {
        let base = match key.rsplit_once('.') {
            Some((base, mark))
                if !base.is_empty()
                    && !mark.is_empty()
                    && mark
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') =>
            {
                base.to_owned()
            }
            _ => key,
        };
        return Some((base, true));
    }
    from_name(&seat.name).0.map(|k| (k, false))
}

/// アクターの置き場。
pub fn place(seat: &Seat) -> Place {
    if seat.kind == "human" {
        return Place::Axis;
    }
    if role_of(seat).is_some_and(|r| AXIS_ROLES.contains(&r.as_str())) {
        return Place::Axis;
    }
    match lane_key(seat) {
        Some((key, _)) => Place::Lane(key),
        None => Place::Unplaced,
    }
}

/// 目盛りの間（期間の長さで替える）: 2 時間まで 15 分・2 日まで 3 時間・14 日まで 1 日・それより長ければ 7 日。
pub fn tick_step(span_ms: i64) -> i64 {
    match span_ms {
        s if s <= 2 * HOUR => 15 * MINUTE,
        s if s <= 2 * DAY => 3 * HOUR,
        s if s <= 14 * DAY => DAY,
        _ => 7 * DAY,
    }
}

/// 窓の中の目盛り（日本時間の切りのよい時刻。両端を含む）。
pub fn ticks(from: i64, to: i64) -> Vec<i64> {
    let step = tick_step(to - from);
    let first = (from + JST).div_euclid(step) * step - JST;
    let first = if first < from { first + step } else { first };
    let mut out = Vec::new();
    let mut t = first;
    while t <= to {
        out.push(t);
        t += step;
    }
    out
}

/// アクターの稼働した間（最初の登場、無ければ登録。最後の退場、稼働中なら今、退場も無ければ登場）。終わりは窓の終わり（`to`）で切る。
fn span(seat: &Seat, now: i64, to: i64) -> (i64, i64) {
    let (start, end) = lived(seat, now);
    (start, end.min(to).max(start.min(to)))
}

/// 線と出来事を引く窓の始め: 筋のアクターの最も古い登録（無ければ期間の始め）。ただし期間の始めの [`EVENTS_LOOKBACK_MS`] 前より前にしない。
pub fn events_from(oldest_lane_seat: Option<i64>, from: i64) -> i64 {
    oldest_lane_seat
        .map_or(from, |t| t.min(from))
        .max(from.saturating_sub(EVENTS_LOOKBACK_MS))
}

/// 筋のアクターごとの帯（窓 [`from`, `to`] で切る。窓の外の帯は落とす）。出来事が無ければ、稼働した間の 1 本。
fn spans(seat: &Seat, now: i64, (from, to): (i64, i64)) -> Vec<Value> {
    let (lived_from, lived_to) = lived(seat, now);
    let raw: Vec<(i64, i64, bool, bool)> = if seat.presence.is_empty() {
        vec![(
            lived_from,
            lived_to,
            seat.present,
            seat.inferred && !seat.present,
        )]
    } else {
        stays(&seat.presence)
            .into_iter()
            .map(|(s, e, lost)| match e {
                Some(e) => (s, e, false, lost),
                // 居るままの帯は、今まで（アクターが今は止まっていれば、最後の退場まで）。
                None => (s, lived_to.max(s), seat.present, false),
            })
            .collect()
    };
    raw.into_iter()
        .filter(|&(s, e, _, _)| e >= from && s <= to)
        .map(|(s, e, open, inferred)| {
            json!({"start": s.max(from), "end": e.min(to), "open": open, "inferred": inferred})
        })
        .collect()
}

/// アクターの稼働した間（窓で切る前）。
fn lived(seat: &Seat, now: i64) -> (i64, i64) {
    let start = seat.entered.unwrap_or(seat.received);
    let end = if seat.present {
        now
    } else {
        seat.exited.unwrap_or(start).max(start)
    };
    (start, end)
}

/// 期間の筋の答え（`GET /api/network/lanes` の本文）。`from`・`to` は窓、`now` は今、`as_of` は castlist が読み始めた時刻。
/// `truncated` は、アクターを頁の上限まで引いて止めたか。
pub fn build(
    seats: &[Seat],
    lines: &[Line],
    (from, to): (i64, i64),
    now: i64,
    as_of: i64,
    truncated: bool,
) -> Value {
    // 窓が今まで届いているか（届いていなければ、どのアクターも筋も光らせない）。
    let reaches_now = to >= now;
    // 筋は Key の小文字でまとめる。値は（見せる Key・ラベルから取ったか・始め・終わり・動いているか・アクター）。
    struct Lane<'a> {
        key: String,
        labelled: bool,
        start: i64,
        end: i64,
        live: bool,
        ids: Vec<&'a str>,
    }
    let mut lanes: BTreeMap<String, Lane> = BTreeMap::new();
    let mut lane_of: Vec<Option<String>> = Vec::new();
    let mut actors = Vec::new();
    let mut placed: HashSet<&str> = HashSet::new();
    let mut unplaced = 0;
    // castlist の稼働の窓は、稼働中のアクターを先の窓にも入れる。稼働した間（稼働中なら今まで）が窓に掛からないアクターは落とす。
    // 人のアクター（稼働の窓に入らないことがあり、線の端として与えられる）は、残した人でないアクターと線で結ばれた時だけ残す。
    let kept: HashSet<&str> = seats
        .iter()
        .filter(|s| s.kind != "human")
        .filter(|s| {
            let (lived_from, lived_to) = lived(s, now);
            lived_to >= from && lived_from <= to
        })
        .map(|s| s.id.as_str())
        .collect();
    let linked: HashSet<&str> = lines
        .iter()
        .flat_map(|l| {
            [
                kept.contains(l.to.as_str()).then_some(l.from.as_str()),
                kept.contains(l.from.as_str()).then_some(l.to.as_str()),
            ]
        })
        .flatten()
        .collect();
    for seat in seats {
        let keep = if seat.kind == "human" {
            linked.contains(seat.id.as_str())
        } else {
            kept.contains(seat.id.as_str())
        };
        if !keep {
            continue;
        }
        let where_ = place(seat);
        if where_ == Place::Unplaced {
            unplaced += 1;
            continue;
        }
        let (start, end) = span(seat, now, to);
        let live = reaches_now && seat.present;
        let lane = match &where_ {
            Place::Lane(_) => {
                let (key, labelled) = lane_key(seat).unwrap_or_default();
                let fold = key.to_lowercase();
                let entry = lanes.entry(fold.clone()).or_insert(Lane {
                    key: key.clone(),
                    labelled,
                    start,
                    end,
                    live: false,
                    ids: Vec::new(),
                });
                if labelled && !entry.labelled {
                    entry.key = key;
                    entry.labelled = true;
                }
                entry.start = entry.start.min(start);
                entry.end = entry.end.max(end);
                entry.live |= live;
                entry.ids.push(&seat.id);
                Some(fold)
            }
            _ => None,
        };
        lane_of.push(lane);
        placed.insert(&seat.id);
        actors.push(json!({
            "id": seat.id,
            "name": seat.name,
            "kind": seat.kind,
            "role": role_of(seat),
            "lane": Value::Null,
            "axis": where_ == Place::Axis,
            "model": seat.model,
            "effort": seat.effort,
            "present": seat.present,
            "live": live,
            "inferred": seat.inferred,
            "start": start,
            "end": end,
            "spans": if matches!(where_, Place::Lane(_)) { spans(seat, now, (from, to)) } else { Vec::new() },
        }));
    }
    // アクターの筋の字を、まとめた筋の見せる Key にする。
    for (actor, fold) in actors.iter_mut().zip(&lane_of) {
        if let Some(fold) = fold {
            actor["lane"] = Value::String(lanes[fold].key.clone());
        }
    }
    let mut lanes: Vec<Lane> = lanes.into_values().collect();
    lanes.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| a.key.cmp(&b.key)));
    let lanes: Vec<Value> = lanes
        .into_iter()
        .map(|l| json!({"key": l.key, "start": l.start, "end": l.end, "live": l.live, "actors": l.ids}))
        .collect();
    let edges: Vec<Value> = lines
        .iter()
        .filter(|l| placed.contains(l.from.as_str()) && placed.contains(l.to.as_str()))
        .map(|l| json!({"id": l.id, "type": l.kind, "from": l.from, "to": l.to}))
        .collect();
    json!({
        "asOf": as_of,
        "now": now,
        "window": {"from": from, "to": to},
        "step": tick_step(to - from),
        "ticks": ticks(from, to),
        "lanes": lanes,
        "actors": actors,
        "edges": edges,
        "unplaced": unplaced,
        "truncated": truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-03T00:00:00Z（日本時間 09:00）。
    const T0: i64 = 1_796_256_000_000;

    fn seat(id: &str, name: &str, labels: &[(&str, &str)]) -> Seat {
        Seat {
            id: id.to_owned(),
            name: name.to_owned(),
            kind: "ai".to_owned(),
            labels: labels
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            received: T0,
            entered: Some(T0),
            exited: Some(T0 + HOUR),
            ..Seat::default()
        }
    }

    fn line(id: &str, kind: &str, from: &str, to: &str) -> Line {
        Line {
            id: id.to_owned(),
            kind: kind.to_owned(),
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    #[test]
    fn 名の決まりから_key_と役割を取る() {
        assert_eq!(
            from_name("ai-47-swe.1"),
            (Some("ai-47".to_owned()), Some("software-engineer"))
        );
        assert_eq!(
            from_name("t-p39f-staff.1"),
            (Some("t-p39f".to_owned()), Some("staff-engineer"))
        );
        assert_eq!(
            from_name("hexascope-5-swe.12"),
            (Some("hexascope-5".to_owned()), Some("software-engineer"))
        );
        assert_eq!(from_name("ai-tpm.13"), (Some("ai".to_owned()), Some("tpm")));
        assert_eq!(
            from_name("devops-devops.29"),
            (Some("devops".to_owned()), Some("devops-engineer"))
        );
        assert_eq!(from_name("tpm.1"), (None, Some("tpm")));
        // 決まりに合わない名は、どちらも無し。
        for name in [
            "se.1",
            "product-manager.1",
            "ai-47-swe",
            "ai-47-swe.x",
            "x",
            "",
        ] {
            assert_eq!(from_name(name), (None, None), "{name}");
        }
    }

    #[test]
    fn 課題の_key_は_subject_を_key_より先に_ラベルを名の決まりより先に取る() {
        // Staff Engineer 担当のアクターは、名簿の Key（t-m4pw.staff）でなく、親の課題（t-m4pw）の筋に入る。
        let staff = seat(
            "s",
            "t-m4pw-staff.1",
            &[
                (SUBJECT, "t-m4pw"),
                (KEY, "t-m4pw.staff"),
                (ROLE, "staff-engineer"),
            ],
        );
        assert_eq!(place(&staff), Place::Lane("t-m4pw".to_owned()));
        // ラベルの Key（大文字の AI-57）は、名（ai-57-swe.1）より先。
        let swe = seat(
            "a",
            "ai-57-swe.1",
            &[(KEY, "AI-57"), (ROLE, "software-engineer")],
        );
        assert_eq!(place(&swe), Place::Lane("AI-57".to_owned()));
        // ラベルの無いアクターは、名の決まりで。
        assert_eq!(
            place(&seat("b", "ai-47-swe.1", &[])),
            Place::Lane("ai-47".to_owned())
        );
        // 役割のラベルが無くても、Key のラベルがあれば筋（e2e の見本のアクターの形）。
        assert_eq!(
            place(&seat("c", "se.1", &[(KEY, "t-23zs")])),
            Place::Lane("t-23zs".to_owned())
        );
        // 空のラベルは無いのと同じ。
        assert_eq!(
            place(&seat("d", "ai-47-swe.1", &[(KEY, "")])),
            Place::Lane("ai-47".to_owned())
        );
    }

    #[test]
    fn 人と_課題をまたぐアクターは_軸_取れないアクターは筋に乗らない() {
        let mut pm = seat("h", "product-manager.1", &[]);
        pm.kind = "human".to_owned();
        assert_eq!(place(&pm), Place::Axis);
        assert_eq!(
            place(&seat("t", "ai-tpm.13", &[(ROLE, "tpm")])),
            Place::Axis
        );
        assert_eq!(
            place(&seat(
                "d",
                "devops-devops.26",
                &[(KEY, "devops"), (ROLE, "devops-engineer")]
            )),
            Place::Axis
        );
        assert_eq!(
            place(&seat("u", "audit.1", &[(ROLE, "auditor")])),
            Place::Axis
        );
        // ラベルの無い TPM 担当・DevOps Engineer 担当も、名の決まりで軸。
        assert_eq!(place(&seat("t2", "tpm.1", &[(KEY, "t-23zs")])), Place::Axis);
        assert_eq!(place(&seat("d2", "devops-devops.29", &[])), Place::Axis);
        // Key も役割も取れないアクター（ラベルの無い subagent など）。
        assert_eq!(place(&seat("x", "se.1", &[])), Place::Unplaced);
    }

    #[test]
    fn 筋の始めと終わりは_最初の登場と最後の退場_稼働中なら今() {
        let now = T0 + 10 * HOUR;
        let mut swe = seat("a", "ai-47-swe.1", &[(KEY, "AI-47")]);
        swe.entered = Some(T0 + HOUR);
        swe.exited = Some(T0 + 3 * HOUR);
        let mut staff = seat("b", "ai-47-staff.1", &[(SUBJECT, "AI-47")]);
        staff.entered = Some(T0 + 2 * HOUR);
        staff.exited = Some(T0 + 4 * HOUR);
        let answer = build(
            &[swe.clone(), staff.clone()],
            &[],
            (T0, now),
            now,
            now,
            false,
        );
        let lane = &answer["lanes"][0];
        assert_eq!(lane["key"], "AI-47");
        assert_eq!(lane["start"], T0 + HOUR);
        assert_eq!(lane["end"], T0 + 4 * HOUR);
        assert_eq!(lane["live"], false);
        assert_eq!(lane["actors"], json!(["a", "b"]));
        // 稼働中のアクターがあれば、筋の終わりは今で、光る筋。
        staff.present = true;
        let answer = build(&[swe, staff], &[], (T0, now), now, now, false);
        assert_eq!(answer["lanes"][0]["end"], now);
        assert_eq!(answer["lanes"][0]["live"], true);
        assert_eq!(answer["actors"][1]["end"], now);
    }

    #[test]
    fn 登場の記録の無いアクターは登録の時刻_退場の記録の無い停止は登場の時刻で終わる() {
        let mut s = seat("a", "ai-47-swe.1", &[]);
        s.entered = None;
        s.exited = None;
        s.received = T0 + 5 * MINUTE;
        let answer = build(&[s], &[], (T0, T0 + DAY), T0 + DAY, T0 + DAY, false);
        assert_eq!(answer["actors"][0]["start"], T0 + 5 * MINUTE);
        assert_eq!(answer["actors"][0]["end"], T0 + 5 * MINUTE);
    }

    #[test]
    fn 筋は始めの順_同じなら_key_の字の順() {
        let mut a = seat("a", "t-b-swe.1", &[]);
        a.entered = Some(T0 + 2 * HOUR);
        let mut b = seat("b", "t-c-swe.1", &[]);
        b.entered = Some(T0 + HOUR);
        let mut c = seat("c", "t-a-swe.1", &[]);
        c.entered = Some(T0 + HOUR);
        let answer = build(&[a, b, c], &[], (T0, T0 + DAY), T0 + DAY, T0 + DAY, false);
        let keys: Vec<_> = answer["lanes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["key"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(keys, ["t-a", "t-c", "t-b"]);
    }

    #[test]
    fn 線は両端がアクターに在る物だけ_種類を残す() {
        let mut tpm = seat("t", "ai-tpm.13", &[(ROLE, "tpm")]);
        tpm.present = true;
        let swe = seat("a", "ai-47-swe.1", &[(KEY, "AI-47")]);
        let next = seat("n", "ai-47-swe.2", &[(KEY, "AI-47")]);
        let stray = seat("x", "se.1", &[]);
        let lines = [
            line("l1", "launched", "t", "a"),
            line("l2", "continued", "a", "n"),
            // 片方の端が窓の外のアクター（答えに無い）・筋に乗らないアクター。
            line("l3", "launched", "t", "gone"),
            line("l4", "launched", "t", "x"),
        ];
        let answer = build(
            &[tpm, swe, next, stray],
            &lines,
            (T0, T0 + DAY),
            T0 + DAY,
            T0 + DAY,
            false,
        );
        assert_eq!(
            answer["edges"],
            json!([
                {"id": "l1", "type": "launched", "from": "t", "to": "a"},
                {"id": "l2", "type": "continued", "from": "a", "to": "n"},
            ])
        );
        assert_eq!(answer["unplaced"], 1);
        assert_eq!(answer["actors"].as_array().unwrap().len(), 3);
        assert_eq!(answer["actors"][0]["axis"], true);
        assert_eq!(answer["actors"][0]["lane"], Value::Null);
        assert_eq!(answer["actors"][0]["role"], "tpm");
        assert_eq!(answer["actors"][1]["lane"], "AI-47");
        // 筋は軸のアクターを数えない。
        assert_eq!(answer["lanes"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn 空の答え() {
        let answer = build(&[], &[], (T0, T0 + DAY), T0 + DAY, T0 + DAY, true);
        assert_eq!(answer["lanes"], json!([]));
        assert_eq!(answer["actors"], json!([]));
        assert_eq!(answer["edges"], json!([]));
        assert_eq!(answer["unplaced"], 0);
        assert_eq!(answer["truncated"], true);
        assert_eq!(answer["window"], json!({"from": T0, "to": T0 + DAY}));
    }

    #[test]
    fn 目盛りの間は期間の長さで替わる() {
        assert_eq!(tick_step(HOUR), 15 * MINUTE);
        assert_eq!(tick_step(2 * HOUR), 15 * MINUTE);
        assert_eq!(tick_step(2 * HOUR + 1), 3 * HOUR);
        assert_eq!(tick_step(2 * DAY), 3 * HOUR);
        assert_eq!(tick_step(2 * DAY + 1), DAY);
        assert_eq!(tick_step(14 * DAY), DAY);
        assert_eq!(tick_step(14 * DAY + 1), 7 * DAY);
    }

    #[test]
    fn 目盛りは日本時間の切りのよい時刻で_両端を含む() {
        // 24 時間（3 時間ごと）。T0 は日本時間 09:00 で、3 時間の切り目に当たる。
        let got = ticks(T0, T0 + DAY);
        assert_eq!(got.len(), 9);
        assert_eq!(got[0], T0);
        assert_eq!(got[8], T0 + DAY);
        // 切り目でない始め（日本時間 09:10）は、次の切り目（12:00）から。
        let got = ticks(T0 + 10 * MINUTE, T0 + DAY);
        assert_eq!(got[0], T0 + 3 * HOUR);
        // 7 日（1 日ごと）は、日本時間の 0 時（UTC の 15 時）。
        let got = ticks(T0, T0 + 7 * DAY);
        assert_eq!(got.len(), 7);
        assert_eq!((got[0] + JST).rem_euclid(DAY), 0);
        assert_eq!(got[0], T0 + 15 * HOUR);
    }
    #[test]
    fn 筋は_key_の大小をそろえてまとめ_見せる字はラベルの物() {
        // 名の決まりから取った ai-47 と、ラベルの AI-47 は同じ筋。先に来たアクターが名の決まりでも、見せる字はラベルの物。
        let old = seat("o", "ai-47-swe.1", &[]);
        let new = seat("n", "ai-47-swe.2", &[(KEY, "AI-47")]);
        let answer = build(&[old, new], &[], (T0, T0 + DAY), T0 + DAY, T0 + DAY, false);
        assert_eq!(answer["lanes"].as_array().unwrap().len(), 1, "{answer}");
        assert_eq!(answer["lanes"][0]["key"], "AI-47");
        assert_eq!(answer["lanes"][0]["actors"], json!(["o", "n"]));
        assert_eq!(answer["actors"][0]["lane"], "AI-47");
        assert_eq!(answer["actors"][1]["lane"], "AI-47");
    }

    #[test]
    fn subject_の無い前の版の_staff_のアクターは_名簿の_key_の印を落として親の課題の筋() {
        let staff = seat(
            "s",
            "t-m4pw-staff.1",
            &[(KEY, "t-m4pw.staff"), (ROLE, "staff-engineer")],
        );
        assert_eq!(place(&staff), Place::Lane("t-m4pw".to_owned()));
        assert_eq!(lane_key(&staff), Some(("t-m4pw".to_owned(), true)));
        // 印でない `.`（大文字を含む）は落とさない。
        let odd = seat("x", "x.1", &[(KEY, "A.B")]);
        assert_eq!(lane_key(&odd), Some(("A.B".to_owned(), true)));
    }

    #[test]
    fn 過去の窓では今稼働中のアクターも筋も光らず_終わりは窓の終わりで切る() {
        let now = T0 + 30 * DAY;
        let mut swe = seat("a", "ai-47-swe.1", &[(KEY, "AI-47")]);
        swe.present = true;
        swe.exited = None;
        // 窓は T0 から 1 日（今より 29 日前に終わる）。
        let answer = build(&[swe.clone()], &[], (T0, T0 + DAY), now, now, false);
        assert_eq!(answer["lanes"][0]["live"], false);
        assert_eq!(answer["lanes"][0]["end"], T0 + DAY);
        assert_eq!(answer["actors"][0]["live"], false);
        assert_eq!(answer["actors"][0]["present"], true);
        assert_eq!(answer["actors"][0]["end"], T0 + DAY);
        // 今まで届く窓では光る。
        let answer = build(&[swe], &[], (now - DAY, now), now, now, false);
        assert_eq!(answer["lanes"][0]["live"], true);
        assert_eq!(answer["actors"][0]["live"], true);
        assert_eq!(answer["actors"][0]["end"], now);
    }

    #[test]
    fn 稼働した間が窓に掛からないアクターは落とす_先の窓の稼働中のアクターも() {
        let now = T0 + DAY;
        let mut running = seat("r", "ai-47-swe.1", &[(KEY, "AI-47")]);
        running.present = true;
        running.exited = None;
        let mut later = seat("l", "ai-48-swe.1", &[(KEY, "AI-48")]);
        later.entered = Some(T0 + 4 * DAY);
        // 先の窓（今より後）: 稼働中のアクターは今までしか稼働していないので、入らない。
        let answer = build(
            &[running.clone(), later.clone()],
            &[],
            (now + DAY, now + 2 * DAY),
            now,
            now,
            false,
        );
        assert_eq!(answer["actors"], json!([]), "{answer}");
        assert_eq!(answer["lanes"], json!([]));
        // 今を含む窓では入る（窓の後に登場したアクターは入らない）。
        let answer = build(&[running, later], &[], (T0, now), now, now, false);
        assert_eq!(answer["actors"].as_array().unwrap().len(), 1);
        assert_eq!(answer["actors"][0]["id"], "r");
    }

    #[test]
    fn 人のアクターは_残したアクターと線で結ばれた時だけ残す() {
        let now = T0 + DAY;
        let mut pm = seat("h", "product-manager.1", &[]);
        pm.kind = "human".to_owned();
        pm.entered = None;
        pm.received = T0 - 30 * DAY;
        let mut tpm = seat("t", "ai-tpm.13", &[(ROLE, "tpm")]);
        tpm.present = true;
        tpm.exited = None;
        let lines = [line("l1", "launched", "h", "t")];
        // 今を含む窓: TPM 担当が残り、線で結ばれた人も残る（登録が窓の前でも）。
        let answer = build(
            &[tpm.clone(), pm.clone()],
            &lines,
            (T0, now),
            now,
            now,
            false,
        );
        let names: Vec<_> = answer["actors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["ai-tpm.13", "product-manager.1"]);
        assert_eq!(answer["edges"].as_array().unwrap().len(), 1);
        // 先の窓: TPM 担当は落ち、結ばれるアクターの無い人も落ちる。
        let answer = build(
            &[tpm, pm],
            &lines,
            (now + DAY, now + 2 * DAY),
            now,
            now,
            false,
        );
        assert_eq!(answer["actors"], json!([]), "{answer}");
    }

    #[test]
    fn 筋のアクターの帯は停止と再入で_2_本_稼働中の帯は今まで() {
        use Presence::{In, Out};
        let now = T0 + 10 * HOUR;
        let mut s = seat("a", "ai-47-swe.1", &[(KEY, "AI-47")]);
        s.present = true;
        s.exited = Some(T0 + 2 * HOUR);
        s.presence = vec![(T0, In), (T0 + 2 * HOUR, Out), (T0 + 5 * HOUR, In)];
        let answer = build(&[s], &[], (T0 - HOUR, now), now, now, false);
        assert_eq!(
            answer["actors"][0]["spans"],
            json!([
                {"start": T0, "end": T0 + 2 * HOUR, "open": false, "inferred": false},
                {"start": T0 + 5 * HOUR, "end": now, "open": true, "inferred": false},
            ])
        );
    }

    #[test]
    fn 推しの幕引きで終わった帯は_inferred() {
        use Presence::{In, Lost};
        let now = T0 + 10 * HOUR;
        let mut s = seat("a", "ai-47-swe.1", &[(KEY, "AI-47")]);
        s.inferred = true;
        s.presence = vec![(T0, In), (T0 + HOUR, Lost)];
        let answer = build(&[s], &[], (T0 - HOUR, now), now, now, false);
        assert_eq!(
            answer["actors"][0]["spans"],
            json!([{"start": T0, "end": T0 + HOUR, "open": false, "inferred": true}])
        );
    }

    #[test]
    fn 帯は窓で切り_窓の外の帯は落とす() {
        use Presence::{In, Out};
        let now = T0 + DAY;
        let mut s = seat("a", "ai-47-swe.1", &[(KEY, "AI-47")]);
        s.exited = Some(T0 + 6 * HOUR);
        s.presence = vec![
            (T0, In),
            (T0 + HOUR, Out),
            (T0 + 2 * HOUR, In),
            (T0 + 4 * HOUR, Out),
            (T0 + 5 * HOUR, In),
            (T0 + 6 * HOUR, Out),
        ];
        let answer = build(
            &[s],
            &[],
            (T0 + 3 * HOUR, T0 + 5 * HOUR + 30 * MINUTE),
            now,
            now,
            false,
        );
        assert_eq!(
            answer["actors"][0]["spans"],
            json!([
                {"start": T0 + 3 * HOUR, "end": T0 + 4 * HOUR, "open": false, "inferred": false},
                {"start": T0 + 5 * HOUR, "end": T0 + 5 * HOUR + 30 * MINUTE, "open": false, "inferred": false},
            ])
        );
    }

    #[test]
    fn 出来事の無い筋のアクターは最初の登場から最後の退場までの_1_本_軸のアクターは帯を持たない() {
        let now = T0 + DAY;
        let old = seat("a", "ai-47-swe.1", &[(KEY, "AI-47")]);
        let mut running = seat("b", "ai-47-staff.1", &[(KEY, "AI-47")]);
        running.present = true;
        let mut tpm = seat("t", "ai-tpm.13", &[(ROLE, "tpm")]);
        tpm.presence = vec![(T0, Presence::In)];
        let answer = build(&[old, running, tpm], &[], (T0 - HOUR, now), now, now, false);
        assert_eq!(
            answer["actors"][0]["spans"],
            json!([{"start": T0, "end": T0 + HOUR, "open": false, "inferred": false}])
        );
        assert_eq!(
            answer["actors"][1]["spans"],
            json!([{"start": T0, "end": now, "open": true, "inferred": false}])
        );
        assert_eq!(answer["actors"][2]["axis"], true);
        assert_eq!(answer["actors"][2]["spans"], json!([]));
    }

    #[test]
    fn 線と出来事を引く窓の始めは_最も古い筋のアクターの登録_ただし期間の_7_日前まで() {
        // 筋のアクターが無ければ期間の始め。期間の中の登録なら期間の始め（後ろへは延ばさない）。
        assert_eq!(events_from(None, T0), T0);
        assert_eq!(events_from(Some(T0 + HOUR), T0), T0);
        // 期間より前の登録なら、その時刻から。ただし 7 日前より前にしない。
        assert_eq!(events_from(Some(T0 - 3 * DAY), T0), T0 - 3 * DAY);
        assert_eq!(events_from(Some(T0 - 30 * DAY), T0), T0 - 7 * DAY);
        assert_eq!(events_from(Some(i64::MIN), i64::MIN + 1), i64::MIN);
    }
}
