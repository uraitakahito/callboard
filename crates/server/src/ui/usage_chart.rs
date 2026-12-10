//! 使用量の図（セッションの頁の、total input tokens の段々の線）の置き場の計算。外に触らない純な計算（横の目盛りを選ぶ [`super::ticks`] と同じく、
//! 単体の試験を持つ）。座標は SVG の px（整数）、時刻は UNIX の時からの秒。
//!
//! - 図の大きさは決まった物（[`WIDTH`]×[`HEIGHT`]）。左に縦の目盛りの字、下に横の目盛りの字の余白を取る。
//! - 縦の目盛りは 0 から、1・2・5 × 10 の冪の刻みで 4 つほど（[`axis`]）。いちばん上は、いちばん大きい値を刻みに切り上げた物。
//! - 段々の線（[`steps`]）は、時ごとの値を、その時の初めから終わりまでの横の線にし、続く時は縦の線でつなぐ。

/// 図の幅と高さ。
pub const WIDTH: u32 = 720;
pub const HEIGHT: u32 = 220;
/// 描く所の左（縦の目盛りの字の分）・右・上・下（横の目盛りの字の分）の余白。
pub const LEFT: u32 = 64;
pub const RIGHT: u32 = 16;
pub const TOP: u32 = 16;
pub const BOTTOM: u32 = 28;
/// 描く所の幅と高さと、0 の線の y。
pub const PLOT_W: u32 = WIDTH - LEFT - RIGHT;
pub const PLOT_H: u32 = HEIGHT - TOP - BOTTOM;
pub const BASE: u32 = TOP + PLOT_H;

/// 1 時間（秒）。
pub const HOUR: i64 = 3600;

/// 縦の目盛り: 刻みと、いちばん上の値（刻みの倍数）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axis {
    pub step: i64,
    pub top: i64,
}

impl Axis {
    /// 目盛りの値（0 から、いちばん上まで）と、その y。
    pub fn ticks(&self) -> Vec<(i64, u32)> {
        let n = self.top / self.step.max(1);
        (0..=n)
            .map(|i| (i * self.step, self.y(i * self.step)))
            .collect()
    }

    /// 値の y（0 は [`BASE`]、いちばん上は [`TOP`]。外の値は端に寄せる。切り捨て）。
    pub fn y(&self, value: i64) -> u32 {
        let top = self.top.max(1);
        let up = i128::from(value.clamp(0, top)) * i128::from(PLOT_H) / i128::from(top);
        BASE - u32::try_from(up).unwrap_or(PLOT_H)
    }
}

/// いちばん大きい値 `max` から、縦の目盛りを決める。刻みは 1・2・5 × 10 の冪で、`max` の 4 分の 1 以上の
/// いちばん小さい物（`min_step` より細かくしない。`min_step` は 10 の冪）。値が 0 なら、0 から `min_step` まで。
pub fn axis(max: i64, min_step: i64) -> Axis {
    let min_step = min_step.max(1);
    if max <= 0 {
        return Axis {
            step: min_step,
            top: min_step,
        };
    }
    // 目盛りを 4 つほどに（刻みは max の 4 分の 1 以上）。
    let want = ceil_div(max, 4).max(min_step);
    let mut unit = 1i64;
    loop {
        for m in [1, 2, 5] {
            let step = unit.saturating_mul(m);
            if step >= want {
                return Axis {
                    step,
                    top: ceil_div(max, step).saturating_mul(step),
                };
            }
        }
        if unit > i64::MAX / 10 {
            return Axis {
                step: max,
                top: max,
            };
        }
        unit *= 10;
    }
}

/// 正の数の割り算の切り上げ（i64 の `div_ceil` は、まだ使えない）。
fn ceil_div(a: i64, b: i64) -> i64 {
    a / b + i64::from(a % b != 0)
}

/// 時刻の窓 [`start`, `end`] の中の時刻の x（外は端に寄せる。切り捨て）。
pub fn x_at(start: i64, end: i64, t: i64) -> u32 {
    let span = i128::from((end - start).max(1));
    let off = i128::from(t.clamp(start, end.max(start)) - start) * i128::from(PLOT_W) / span;
    LEFT + u32::try_from(off).unwrap_or(PLOT_W)
}

/// 時ごとの値（時の初めの時刻と値。時の順）の、段々の線の SVG の path（`d`）。時の初めから 1 時間の横の線にし、
/// 前の時に続く時は縦の線でつなぐ。記録の無い時は、線を切る。
pub fn steps(points: &[(i64, i64)], start: i64, end: i64, axis: Axis) -> String {
    let mut d = String::new();
    let mut last: Option<i64> = None;
    for &(t, value) in points {
        let y = axis.y(value);
        let x1 = x_at(start, end, t + HOUR);
        if last == Some(t) {
            d.push_str(&format!("V{y}H{x1}"));
        } else {
            d.push_str(&format!("M{},{y}H{x1}", x_at(start, end, t)));
        }
        last = Some(t + HOUR);
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 縦の目盛りは_1_2_5_の刻みで_いちばん大きい値を刻みに切り上げる() {
        // $7.26 → 刻み $2・上は $8。
        let a = axis(7_260_000, 10_000);
        assert_eq!(
            a,
            Axis {
                step: 2_000_000,
                top: 8_000_000
            }
        );
        let values: Vec<i64> = a.ticks().iter().map(|t| t.0).collect();
        assert_eq!(values, [0, 2_000_000, 4_000_000, 6_000_000, 8_000_000]);
        // ちょうど刻みの倍数なら、そのまま。
        assert_eq!(
            axis(3_000_000, 10_000),
            Axis {
                step: 1_000_000,
                top: 3_000_000
            }
        );
        assert_eq!(
            axis(8_000_000, 10_000),
            Axis {
                step: 2_000_000,
                top: 8_000_000
            }
        );
        // 5 の刻み。
        assert_eq!(axis(45, 1), Axis { step: 20, top: 60 });
        assert_eq!(axis(18, 1), Axis { step: 5, top: 20 });
        // total input tokens（230k）: 刻み 100k・上は 300k。
        assert_eq!(
            axis(230_000, 10_000),
            Axis {
                step: 100_000,
                top: 300_000
            }
        );
    }

    #[test]
    fn 値が_0_か_とても小さい時は_いちばん細かい刻みの_1_つ分() {
        let a = axis(0, 10_000);
        assert_eq!(
            a,
            Axis {
                step: 10_000,
                top: 10_000
            }
        );
        assert_eq!(a.ticks(), [(0, BASE), (10_000, TOP)]);
        assert_eq!(
            axis(1, 10_000),
            Axis {
                step: 10_000,
                top: 10_000
            }
        );
        assert_eq!(
            axis(-5, 10_000),
            Axis {
                step: 10_000,
                top: 10_000
            }
        );
    }

    #[test]
    fn 値の_y_は_0_が下の線_いちばん上が上の端で_外は端に寄せる() {
        let a = Axis {
            step: 1_000_000,
            top: 3_000_000,
        };
        assert_eq!((TOP, PLOT_H, BASE), (16, 176, 192));
        assert_eq!(a.y(0), BASE);
        assert_eq!(a.y(3_000_000), TOP);
        assert_eq!(a.y(1_500_000), 104);
        assert_eq!(a.y(-5), BASE);
        assert_eq!(a.y(4_000_000), TOP);
        assert_eq!(
            a.ticks(),
            [(0, 192), (1_000_000, 134), (2_000_000, 75), (3_000_000, 16)]
        );
    }

    #[test]
    fn 段々の線は_続く時を縦の線でつなぎ_記録の無い時は切る() {
        let a = Axis {
            step: 100_000,
            top: 300_000,
        };
        assert_eq!(x_at(0, 4 * HOUR, 0), LEFT);
        assert_eq!(x_at(0, 4 * HOUR, 2 * HOUR), LEFT + PLOT_W / 2);
        assert_eq!(x_at(0, 4 * HOUR, 4 * HOUR), LEFT + PLOT_W);
        // 外は端に寄せる。
        assert_eq!(x_at(0, 4 * HOUR, -HOUR), LEFT);
        assert_eq!(x_at(0, 4 * HOUR, 9 * HOUR), LEFT + PLOT_W);
        // 0 時と 1 時は続き、2 時は記録が無く、3 時から。y は 100k が 134・200k が 75・50k が 163。
        let points = [(0, 100_000), (HOUR, 200_000), (3 * HOUR, 50_000)];
        assert_eq!(
            steps(&points, 0, 4 * HOUR, a),
            "M64,134H224V75H384M544,163H704"
        );
        // 1 つだけ。
        assert_eq!(steps(&[(HOUR, 300_000)], 0, 4 * HOUR, a), "M224,16H384");
        assert_eq!(steps(&[], 0, 4 * HOUR, a), "");
    }
}
