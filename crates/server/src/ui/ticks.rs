//! 時刻の横の目盛りを選ぶ（純な計算）。セッションのパネルの使用量の図（[`super::usage`]）が使う（前はタイムラインの並べ方の中に在った。AI-47 で
//! タイムラインを消した時に移した）。
//!
//! - 時刻は UNIX の時からのミリ秒。横の置き場は、窓 [`start`, `end`] を、描く所 [`plot_x`, `plot_x + plot_w`] に等しく割った px。

/// 目盛りの間の狭さの下限（px。字が重ならないように）。
pub const MIN_TICK_PX: u32 = 100;

/// 目盛り: 横の置き場と字。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tick {
    pub x: u32,
    pub label: String,
}

const SEC: i64 = 1000;
const MINUTE: i64 = 60 * SEC;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// 目盛りの間の候補（ミリ秒。短い方から）。
const STEPS: [i64; 21] = [
    10 * SEC,
    15 * SEC,
    30 * SEC,
    MINUTE,
    2 * MINUTE,
    5 * MINUTE,
    10 * MINUTE,
    15 * MINUTE,
    30 * MINUTE,
    HOUR,
    2 * HOUR,
    3 * HOUR,
    6 * HOUR,
    12 * HOUR,
    DAY,
    2 * DAY,
    7 * DAY,
    14 * DAY,
    30 * DAY,
    90 * DAY,
    365 * DAY,
];

/// 目盛り: 窓の長さに合わせて、秒・分・時・日の切りのよい間（`offset_s` だけずらした時刻で）を選ぶ。
/// 間は `MIN_TICK_PX` より狭くしない。字は、間が 1 日より短ければ `時:分`（秒の間なら `時:分:秒`）で、
/// 初めの目盛りと日が替わった目盛りには `月-日` を前に付ける。1 日より長ければ `月-日`。
pub fn ticks(start: i64, end: i64, plot_x: u32, plot_w: u32, offset_s: i64) -> Vec<Tick> {
    if end <= start || plot_w == 0 {
        return Vec::new();
    }
    let span = i128::from(end - start);
    let wide = |step: i64| i128::from(step) * i128::from(plot_w) >= i128::from(MIN_TICK_PX) * span;
    let step = STEPS.iter().copied().find(|&s| wide(s)).unwrap_or_else(|| {
        let years = span * i128::from(MIN_TICK_PX) / i128::from(plot_w) / i128::from(365 * DAY);
        i64::try_from(years + 1).unwrap_or(1) * 365 * DAY
    });
    let shift = offset_s * SEC;
    let offset = time::UtcOffset::from_whole_seconds(i32::try_from(offset_s).unwrap_or(0))
        .unwrap_or(time::UtcOffset::UTC);
    let local = start + shift;
    let mut t = local.div_euclid(step) * step - shift;
    if t < start {
        t += step;
    }
    let mut out = Vec::new();
    let mut day = None;
    while t <= end {
        let Ok(at) = time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(t) * 1_000_000)
        else {
            break;
        };
        let at = at.to_offset(offset);
        let date = format!("{:02}-{:02}", u8::from(at.month()), at.day());
        let label = if step >= DAY {
            date
        } else {
            let clock = if step < MINUTE {
                format!("{:02}:{:02}:{:02}", at.hour(), at.minute(), at.second())
            } else {
                format!("{:02}:{:02}", at.hour(), at.minute())
            };
            if day.as_ref() == Some(&date) {
                clock
            } else {
                day = Some(date.clone());
                format!("{date} {clock}")
            }
        };
        out.push(Tick {
            x: x_in(start, end, plot_x, plot_w, t),
            label,
        });
        t += step;
    }
    out
}

/// 時刻 `t` の横の置き場（窓の外は端に寄せる）。
fn x_in(start: i64, end: i64, plot_x: u32, plot_w: u32, t: i64) -> u32 {
    let span = i128::from((end - start).max(1));
    let off = i128::from(t.clamp(start, end) - start) * i128::from(plot_w) / span;
    plot_x + u32::try_from(off).unwrap_or(plot_w)
}

#[cfg(test)]
mod tests {
    use super::{MIN_TICK_PX, ticks};

    /// 2026-11-22T04:00:00Z（日本の時刻で 13:00）。
    const T0: i64 = 1_795_320_000_000;
    const MIN: i64 = 60_000;
    const HOUR: i64 = 60 * MIN;
    const DAY: i64 = 24 * HOUR;
    const JST: i64 = 9 * 3600;
    /// 描く所の幅（前のタイムラインと同じ）と、字の大きさ（px）。
    const PLOT_W: u32 = 960;
    const LABEL_PX: u32 = 11;

    /// 字の幅（px）の見積もり。字の大きさ `px` に、ASCII は 0.62 字、ほか（漢字・仮名・記号）は 1 字を掛けて足し、切り上げる。
    fn text_width(s: &str, px: u32) -> u32 {
        // 百分の一の字で数える（小数を使わない）。
        let hundredths: u32 = s.chars().map(|c| if c.is_ascii() { 62 } else { 100 }).sum();
        (hundredths * px).div_ceil(100)
    }

    /// 目盛りを見る: 数は 2 から 10、間は等しく MIN_TICK_PX 以上、時刻の部分の中。
    fn check_ticks(t: &[super::Tick], plot_x: u32) {
        assert!((2..=10).contains(&t.len()), "{t:?}");
        let gap = t[1].x - t[0].x;
        assert!(gap >= MIN_TICK_PX, "{t:?}");
        for pair in t.windows(2) {
            let d = pair[1].x - pair[0].x;
            assert!(d.abs_diff(gap) <= 1, "{t:?}");
        }
        assert!(
            t.iter().all(|k| k.x >= plot_x && k.x <= plot_x + PLOT_W),
            "{t:?}"
        );
    }

    #[test]
    fn 目盛りは_分の窓なら_切りのよい分() {
        // 13:00:30 から 13:10:30（日本の時刻）。2 分ごと。
        let t = ticks(T0 + 30_000, T0 + 10 * MIN + 30_000, 100, PLOT_W, JST);
        check_ticks(&t, 100);
        let labels: Vec<&str> = t.iter().map(|k| k.label.as_str()).collect();
        assert_eq!(
            labels,
            vec!["11-22 13:02", "13:04", "13:06", "13:08", "13:10"]
        );
    }

    #[test]
    fn 目盛りは_時間の窓なら_切りのよい時() {
        // 13:00 から 19:00。1 時間ごと。
        let t = ticks(T0, T0 + 6 * HOUR, 100, PLOT_W, JST);
        check_ticks(&t, 100);
        let labels: Vec<&str> = t.iter().map(|k| k.label.as_str()).collect();
        assert_eq!(
            labels,
            vec![
                "11-22 13:00",
                "14:00",
                "15:00",
                "16:00",
                "17:00",
                "18:00",
                "19:00"
            ]
        );
        assert_eq!(t[0].x, 100);
        // 日を越えれば、日を付ける。
        let t = ticks(T0 + 9 * HOUR, T0 + 15 * HOUR, 100, PLOT_W, JST);
        let labels: Vec<&str> = t.iter().map(|k| k.label.as_str()).collect();
        assert!(labels.contains(&"11-23 00:00"), "{labels:?}");
    }

    #[test]
    fn 目盛りは_日の窓なら_日本の時刻の_0_時() {
        // 11-22 13:00 から 11-27 13:00。1 日ごと。初めは 11-23 の 0 時（UTC の 11-22 15:00）。
        let t = ticks(T0, T0 + 5 * DAY, 100, PLOT_W, JST);
        check_ticks(&t, 100);
        let labels: Vec<&str> = t.iter().map(|k| k.label.as_str()).collect();
        assert_eq!(labels, vec!["11-23", "11-24", "11-25", "11-26", "11-27"]);
        let first = (11 * HOUR) * i64::from(PLOT_W) / (5 * DAY);
        assert_eq!(t[0].x, 100 + u32::try_from(first).unwrap());
    }

    #[test]
    fn 目盛りの字は重ならない() {
        for span in [
            MIN,
            7 * MIN,
            50 * MIN,
            3 * HOUR,
            20 * HOUR,
            3 * DAY,
            40 * DAY,
        ] {
            let t = ticks(T0 + 7_777, T0 + 7_777 + span, 0, PLOT_W, JST);
            assert!(!t.is_empty(), "{span}");
            for pair in t.windows(2) {
                let w = text_width(&pair[0].label, LABEL_PX);
                // 字は目盛りの真ん中に置く。
                assert!(
                    pair[0].x + w / 2 + 8 <= pair[1].x - text_width(&pair[1].label, LABEL_PX) / 2,
                    "{span}: {pair:?}"
                );
            }
        }
    }
}
