//! Window Snap Zone geometry calculator (Win10 lacks Win11 Snap Layouts).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapZone {
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftThird,
    CenterThird,
    RightThird,
    CenterFocus,
    Maximize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl IntRect {
    pub fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }
    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }
}

/// Computes target window rect inside `work_area` with configurable `outer_gap` and `inner_gap`.
pub fn compute_snap_rect(work_area: IntRect, zone: SnapZone, outer_gap: i32, inner_gap: i32) -> IntRect {
    let l = work_area.left + outer_gap;
    let t = work_area.top + outer_gap;
    let r = work_area.right - outer_gap;
    let b = work_area.bottom - outer_gap;
    let w = (r - l).max(200);
    let h = (b - t).max(200);
    let half_w = (w - inner_gap) / 2;
    let half_h = (h - inner_gap) / 2;
    let third_w = (w - inner_gap * 2) / 3;

    match zone {
        SnapZone::LeftHalf => IntRect { left: l, top: t, right: l + half_w, bottom: b },
        SnapZone::RightHalf => IntRect { left: l + half_w + inner_gap, top: t, right: r, bottom: b },
        SnapZone::TopHalf => IntRect { left: l, top: t, right: r, bottom: t + half_h },
        SnapZone::BottomHalf => IntRect { left: l, top: t + half_h + inner_gap, right: r, bottom: b },
        SnapZone::TopLeft => IntRect { left: l, top: t, right: l + half_w, bottom: t + half_h },
        SnapZone::TopRight => IntRect { left: l + half_w + inner_gap, top: t, right: r, bottom: t + half_h },
        SnapZone::BottomLeft => IntRect { left: l, top: t + half_h + inner_gap, right: l + half_w, bottom: b },
        SnapZone::BottomRight => IntRect { left: l + half_w + inner_gap, top: t + half_h + inner_gap, right: r, bottom: b },
        SnapZone::LeftThird => IntRect { left: l, top: t, right: l + third_w, bottom: b },
        SnapZone::CenterThird => IntRect {
            left: l + third_w + inner_gap,
            top: t,
            right: l + third_w * 2 + inner_gap,
            bottom: b,
        },
        SnapZone::RightThird => IntRect { left: l + third_w * 2 + inner_gap * 2, top: t, right: r, bottom: b },
        SnapZone::CenterFocus => {
            let cw = (w as f32 * 0.72) as i32;
            let ch = (h as f32 * 0.84) as i32;
            let cx = l + (w - cw) / 2;
            let cy = t + (h - ch) / 2;
            IntRect { left: cx, top: cy, right: cx + cw, bottom: cy + ch }
        }
        SnapZone::Maximize => IntRect { left: l, top: t, right: r, bottom: b },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_respect_outer_and_inner_gaps() {
        let wa = IntRect { left: 0, top: 0, right: 1920, bottom: 1020 };
        let left = compute_snap_rect(wa, SnapZone::LeftHalf, 10, 8);
        let right = compute_snap_rect(wa, SnapZone::RightHalf, 10, 8);
        assert_eq!(left.left, 10);
        assert_eq!(right.right, 1910);
        assert_eq!(right.left - left.right, 8);
        assert_eq!(left.height(), 1000);
    }

    #[test]
    fn center_focus_is_centered() {
        let wa = IntRect { left: 0, top: 0, right: 2000, bottom: 1000 };
        let c = compute_snap_rect(wa, SnapZone::CenterFocus, 0, 0);
        assert_eq!(c.left, 2000 - c.right);
        assert_eq!(c.top, 1000 - c.bottom);
    }
}
