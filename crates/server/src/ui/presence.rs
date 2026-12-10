//! セッションの居る・居ないと、稼働した期間（帯）の決め方（純な計算。castlist に触らない）。タイムラインの帯と、相関図の筋の上のセッションごとの帯
//! （AI-47）が、同じ決め方を使う。
//!
//! - 出来事を居る・居ないに振り分ける（[`of_event`]）: 登場・再登場・分身は居る。推しの幕引き（送り手の roster が、落ちたと推して
//!   後から送った幕引き）は推しの退場。交代・退場・幕引きは居ない。ほかの出来事は替えない。
//! - 帯（[`stays`]）は、居る出来事から居ない出来事まで。退いた後にまた来れば、帯は別になる。居る間の登場と、居ない間の退場は、
//!   何もしない。居るままなら、終わりは無し。

/// 居る・居ないを替える出来事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// 登場・再登場・分身。
    In,
    /// 交代・退場・幕引き。
    Out,
    /// 推しの幕引き: 送り手（roster）が、落ちたと推して後から送った幕引き。
    Lost,
}

/// 出来事の種類（castlist の `type`）と、推しの印から、居る・居ないの替わり。替えない出来事は None。
pub fn of_event(kind: &str, inferred: bool) -> Option<Presence> {
    match kind {
        "entered" | "reentered" | "forked" => Some(Presence::In),
        "closed" if inferred => Some(Presence::Lost),
        "cleared" | "exited" | "closed" => Some(Presence::Out),
        _ => None,
    }
}

/// 稼働した期間（初め・終わり・推しの幕引きで終わったか。居るままなら終わりは None）。出来事は受けた順に与える。
pub fn stays(presence: &[(i64, Presence)]) -> Vec<(i64, Option<i64>, bool)> {
    let mut out = Vec::new();
    let mut open: Option<i64> = None;
    for &(t, p) in presence {
        match (p, open) {
            (Presence::In, None) => open = Some(t),
            (Presence::Out | Presence::Lost, Some(s)) => {
                out.push((s, Some(t.max(s)), p == Presence::Lost));
                open = None;
            }
            _ => {}
        }
    }
    if let Some(s) = open {
        out.push((s, None, false));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Presence, of_event, stays};

    #[test]
    fn 出来事の振り分け() {
        for kind in ["entered", "reentered", "forked"] {
            assert_eq!(of_event(kind, false), Some(Presence::In), "{kind}");
        }
        for kind in ["cleared", "exited", "closed"] {
            assert_eq!(of_event(kind, false), Some(Presence::Out), "{kind}");
        }
        assert_eq!(of_event("closed", true), Some(Presence::Lost));
        for kind in ["compacted", "reported_in", "model_unreadable", "registered"] {
            assert_eq!(of_event(kind, false), None, "{kind}");
        }
    }

    #[test]
    fn 停止と再入で帯は_2_本_居るままなら終わりは無し() {
        use Presence::{In, Out};
        assert_eq!(
            stays(&[(10, In), (20, Out), (30, In)]),
            vec![(10, Some(20), false), (30, None, false)]
        );
    }

    #[test]
    fn 居る間の登場と居ない間の退場は何もしない() {
        use Presence::{In, Out};
        assert_eq!(
            stays(&[(5, Out), (10, In), (15, In), (20, Out), (25, Out)]),
            vec![(10, Some(20), false)]
        );
    }

    #[test]
    fn 推しの幕引きで終わった帯は印を付ける_終わりは初めより前にしない() {
        use Presence::{In, Lost};
        assert_eq!(stays(&[(10, In), (40, Lost)]), vec![(10, Some(40), true)]);
        assert_eq!(stays(&[(10, In), (8, Lost)]), vec![(10, Some(10), true)]);
    }

    #[test]
    fn 出来事が無ければ帯も無い() {
        assert!(stays(&[]).is_empty());
    }
}
