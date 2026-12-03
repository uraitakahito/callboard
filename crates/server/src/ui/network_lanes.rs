//! 相関図の「期間の筋」の並べ方（純な計算。castlist に触らない。AI-47）: 期間に稼働した席と線から、課題ごとの筋・真ん中の軸に
//! 置く席・目盛りを出す。描くのは browser の script（`static/network.js`）で、ここは置き場を決める材料だけを作る。
//!
//! - 時刻は UNIX の時からのミリ秒（castlist が受けた時刻）。
//! - 席は、castlist の `ListActors` を稼働した期間の窓で引いた物（最初の登場から最後の退場まで、退場が無ければ今まで、が窓に掛かる席）。
//! - 置き場（[`Place`]）: 人と、課題をまたぐ席（役割が `tpm`・`auditor`・`devops-engineer`）は真ん中の軸。ほかの席は、課題の Key
//!   （ラベル `tpm.subject`、無ければ `tpm.key`）の筋。役割はラベル `tpm.role`。ラベルの無い席（前の版の roster が起こした席など）
//!   だけ、名の決まり `<Key>-<役>.<番号>` を控えに使う。Key も役割も取れない席は、筋に乗せず数だけを返す。
//! - 筋の始めと終わりは、その課題の席の最初の登場と最後の退場（稼働中の席があれば今）。間の停止と再入は描かない（一続き）。
//! - 線は、両端が席に在る物だけ（種類 `launched`・`continued` を残す）。
//! - 同じ入力からは、いつも同じ答え（筋は始めの順、同じなら Key の字の順。席は受けた順）。
use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Value, json};

/// 役割の鍵・課題の鍵・名簿の Key の鍵（roster が席に付けるラベル）。
pub const ROLE: &str = "tpm.role";
pub const SUBJECT: &str = "tpm.subject";
pub const KEY: &str = "tpm.key";

/// 真ん中の軸に置く役割（課題をまたぐ席）。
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

/// 席 1 つ（`ListActors` の行から、要る欄だけ）。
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
}

/// 線 1 つ（`GetGraph` の線から）。
#[derive(Clone, Debug)]
pub struct Line {
    pub id: String,
    /// `launched`（起こした）か `continued`（後を継いだ）。
    pub kind: String,
    pub from: String,
    pub to: String,
}

/// 席の置き場。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// 真ん中の軸（人と、課題をまたぐ席）。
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

/// 席の役割（ラベル `tpm.role`、無ければ名の決まり）。
pub fn role_of(seat: &Seat) -> Option<String> {
    seat.labels
        .get(ROLE)
        .filter(|r| !r.is_empty())
        .cloned()
        .or_else(|| from_name(&seat.name).1.map(str::to_owned))
}

/// 席の置き場。
pub fn place(seat: &Seat) -> Place {
    if seat.kind == "human" {
        return Place::Axis;
    }
    if role_of(seat).is_some_and(|r| AXIS_ROLES.contains(&r.as_str())) {
        return Place::Axis;
    }
    let label = |k: &str| seat.labels.get(k).filter(|v| !v.is_empty()).cloned();
    match label(SUBJECT)
        .or_else(|| label(KEY))
        .or_else(|| from_name(&seat.name).0)
    {
        Some(key) => Place::Lane(key),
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

/// 席の稼働した間（最初の登場、無ければ登録。最後の退場、稼働中なら今、退場も無ければ登場）。
fn span(seat: &Seat, now: i64) -> (i64, i64) {
    let start = seat.entered.unwrap_or(seat.received);
    let end = if seat.present {
        now
    } else {
        seat.exited.unwrap_or(start).max(start)
    };
    (start, end)
}

/// 期間の筋の答え（`GET /api/network/lanes` の本文）。`from`・`to` は窓、`now` は今、`as_of` は castlist が読み始めた時刻。
/// `truncated` は、席を頁の上限まで引いて止めたか。
pub fn build(
    seats: &[Seat],
    lines: &[Line],
    (from, to): (i64, i64),
    now: i64,
    as_of: i64,
    truncated: bool,
) -> Value {
    let mut lanes: BTreeMap<String, (i64, i64, bool, Vec<&str>)> = BTreeMap::new();
    let mut actors = Vec::new();
    let mut placed: HashSet<&str> = HashSet::new();
    let mut unplaced = 0;
    for seat in seats {
        let where_ = place(seat);
        if where_ == Place::Unplaced {
            unplaced += 1;
            continue;
        }
        let (start, end) = span(seat, now);
        let lane = match &where_ {
            Place::Lane(key) => {
                let entry = lanes
                    .entry(key.clone())
                    .or_insert((start, end, false, Vec::new()));
                entry.0 = entry.0.min(start);
                entry.1 = entry.1.max(end);
                entry.2 |= seat.present;
                entry.3.push(&seat.id);
                Value::String(key.clone())
            }
            _ => Value::Null,
        };
        placed.insert(&seat.id);
        actors.push(json!({
            "id": seat.id,
            "name": seat.name,
            "kind": seat.kind,
            "role": role_of(seat),
            "lane": lane,
            "axis": where_ == Place::Axis,
            "model": seat.model,
            "effort": seat.effort,
            "present": seat.present,
            "inferred": seat.inferred,
            "start": start,
            "end": end,
        }));
    }
    let mut lanes: Vec<_> = lanes.into_iter().collect();
    lanes.sort_by(|(ka, a), (kb, b)| a.0.cmp(&b.0).then_with(|| ka.cmp(kb)));
    let lanes: Vec<Value> = lanes
        .into_iter()
        .map(|(key, (start, end, live, ids))| {
            json!({"key": key, "start": start, "end": end, "live": live, "actors": ids})
        })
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
        // Staff Engineer 担当の席は、名簿の Key（t-m4pw.staff）でなく、親の課題（t-m4pw）の筋に入る。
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
        // ラベルの無い席は、名の決まりで。
        assert_eq!(
            place(&seat("b", "ai-47-swe.1", &[])),
            Place::Lane("ai-47".to_owned())
        );
        // 役割のラベルが無くても、Key のラベルがあれば筋（e2e の見本の席の形）。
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
    fn 人と_課題をまたぐ席は_軸_取れない席は筋に乗らない() {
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
        // Key も役割も取れない席（ラベルの無い手伝いなど）。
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
        // 稼働中の席があれば、筋の終わりは今で、光る筋。
        staff.present = true;
        let answer = build(&[swe, staff], &[], (T0, now), now, now, false);
        assert_eq!(answer["lanes"][0]["end"], now);
        assert_eq!(answer["lanes"][0]["live"], true);
        assert_eq!(answer["actors"][1]["end"], now);
    }

    #[test]
    fn 登場の記録の無い席は登録の時刻_退場の記録の無い停止は登場の時刻で終わる() {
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
    fn 線は両端が席に在る物だけ_種類を残す() {
        let mut tpm = seat("t", "ai-tpm.13", &[(ROLE, "tpm")]);
        tpm.present = true;
        let swe = seat("a", "ai-47-swe.1", &[(KEY, "AI-47")]);
        let next = seat("n", "ai-47-swe.2", &[(KEY, "AI-47")]);
        let stray = seat("x", "se.1", &[]);
        let lines = [
            line("l1", "launched", "t", "a"),
            line("l2", "continued", "a", "n"),
            // 片方の端が窓の外の席（答えに無い）・筋に乗らない席。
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
        // 筋は軸の席を数えない。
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
}
