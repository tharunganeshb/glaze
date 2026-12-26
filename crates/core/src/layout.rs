//! OS-free floating island bar layout engine.
//!
//! Computes exact positions for every visible island centered along the chosen
//! monitor edge (Bottom, Top, Left, or Right), respecting island gaps, edge
//! margins, and DPI scale.

use crate::config::{BarEdge, BarGeometry, IslandId};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonitorRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IslandSize {
    pub id: IslandId,
    pub width: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IslandRect {
    pub id: IslandId,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BarLayout {
    pub bar_x: f32,
    pub bar_y: f32,
    pub bar_width: f32,
    pub bar_height: f32,
    pub islands: Vec<IslandRect>,
}

/// Computes centered island rectangles in logical coordinates relative to `monitor`.
/// If `try_mode_offset_y` is non-zero (e.g. `48.0` when sitting above the real Win10 taskbar),
/// the bar shifts inward by that amount so it never overlaps the Windows taskbar in `--try` mode.
pub fn compute_bar_layout(
    monitor: MonitorRect,
    geom: &BarGeometry,
    items: &[IslandSize],
    try_mode_offset: f32,
) -> BarLayout {
    if items.is_empty() {
        return BarLayout {
            bar_x: monitor.x,
            bar_y: monitor.y,
            bar_width: 0.0,
            bar_height: 0.0,
            islands: Vec::new(),
        };
    }

    let gap = geom.island_gap;
    let margin = geom.edge_margin + try_mode_offset;

    match geom.edge {
        BarEdge::Bottom | BarEdge::Top => {
            let total_w: f32 = items.iter().map(|i| i.width).sum::<f32>()
                + gap * (items.len().saturating_sub(1) as f32);
            let max_w = (monitor.width - 24.0).max(120.0);
            let scale_down = if total_w > max_w {
                max_w / total_w
            } else {
                1.0
            };
            let used_w = total_w * scale_down;
            let bar_x = monitor.x + (monitor.width - used_w) * 0.5;
            let bar_y = match geom.edge {
                BarEdge::Bottom => monitor.y + monitor.height - geom.height - margin,
                BarEdge::Top => monitor.y + margin,
                _ => unreachable!(),
            };

            let mut cursor_x = bar_x;
            let mut islands = Vec::with_capacity(items.len());
            for item in items {
                let w = item.width * scale_down;
                islands.push(IslandRect {
                    id: item.id.clone(),
                    x: cursor_x,
                    y: bar_y,
                    width: w,
                    height: geom.height,
                });
                cursor_x += w + gap * scale_down;
            }

            BarLayout {
                bar_x,
                bar_y,
                bar_width: used_w,
                bar_height: geom.height,
                islands,
            }
        }
        BarEdge::Left | BarEdge::Right => {
            let bar_w = geom.height.max(48.0);
            let item_h = geom.height;
            let total_h: f32 =
                item_h * (items.len() as f32) + gap * (items.len().saturating_sub(1) as f32);
            let max_h = (monitor.height - 24.0).max(120.0);
            let scale_down = if total_h > max_h {
                max_h / total_h
            } else {
                1.0
            };
            let used_h = total_h * scale_down;
            let bar_y = monitor.y + (monitor.height - used_h) * 0.5;
            let bar_x = match geom.edge {
                BarEdge::Left => monitor.x + margin,
                BarEdge::Right => monitor.x + monitor.width - bar_w - margin,
                _ => unreachable!(),
            };

            let mut cursor_y = bar_y;
            let mut islands = Vec::with_capacity(items.len());
            for item in items {
                let h = item_h * scale_down;
                islands.push(IslandRect {
                    id: item.id.clone(),
                    x: bar_x,
                    y: cursor_y,
                    width: bar_w,
                    height: h,
                });
                cursor_y += h + gap * scale_down;
            }

            BarLayout {
                bar_x,
                bar_y,
                bar_width: bar_w,
                bar_height: used_h,
                islands,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_horizontally_on_bottom_with_try_offset() {
        let mon = MonitorRect {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
            scale: 1.0,
        };
        let geom = BarGeometry::default();
        let items = vec![
            IslandSize {
                id: IslandId::Start,
                width: 46.0,
            },
            IslandSize {
                id: IslandId::Pill,
                width: 220.0,
            },
            IslandSize {
                id: IslandId::Clock,
                width: 110.0,
            },
        ];
        let layout = compute_bar_layout(mon, &geom, &items, 44.0);
        // total = 46 + 220 + 110 + 2*10 = 396
        assert!((layout.bar_width - 396.0).abs() < 0.01);
        assert!((layout.bar_x - (1920.0 - 396.0) / 2.0).abs() < 0.01);
        assert!((layout.bar_y - (1080.0 - 46.0 - 54.0)).abs() < 0.01);
        assert_eq!(layout.islands.len(), 3);
    }

    #[test]
    fn compresses_cleanly_when_overflowing_small_monitor() {
        let mon = MonitorRect {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 800.0,
            scale: 1.0,
        };
        let geom = BarGeometry::default();
        let items = vec![
            IslandSize {
                id: IslandId::Apps,
                width: 500.0,
            },
            IslandSize {
                id: IslandId::Pill,
                width: 300.0,
            },
        ];
        let layout = compute_bar_layout(mon, &geom, &items, 0.0);
        assert!(layout.bar_width <= 376.0 + 0.1);
        assert!(layout.bar_x >= 11.9);
    }
}
