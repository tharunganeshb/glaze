//! OS-free floating island bar layout engine.
//!
//! Computes exact positions for every visible island centered along the chosen
//! monitor edge (Bottom, Top, Left, or Right), respecting island gaps, edge
//! margins, DPI scale, and flexible compression so 150% DPI laptops never
//! clip fixed-width utility islands like Quick Settings or Clock.

use crate::config::{BarEdge, BarGeometry, IslandId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct IntRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl IntRect {
    pub fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }
}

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
/// When horizontal islands overflow `monitor.width - 24` (e.g., 1080p @ 150% DPI),
/// flexible islands (`Apps`, `Pill`) compress first before touching fixed utility islands.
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
            let max_w = (monitor.width - 24.0).max(120.0);
            let gap_total = gap * (items.len().saturating_sub(1) as f32);
            let mut widths: Vec<f32> = items.iter().map(|i| i.width).collect();
            let raw_sum: f32 = widths.iter().sum::<f32>() + gap_total;

            // Step 1: Compress flexible islands (Apps, Pill) first down to sensible minimums
            if raw_sum > max_w {
                let mut excess = raw_sum - max_w;
                let flex_indices: Vec<(usize, f32)> = items
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, it)| match it.id {
                        IslandId::Apps => Some((idx, 120.0)),
                        IslandId::Pill => Some((idx, 130.0)),
                        _ => None,
                    })
                    .collect();
                let slack_total: f32 = flex_indices
                    .iter()
                    .map(|&(idx, min_w)| (widths[idx] - min_w).max(0.0))
                    .sum();
                if slack_total > 0.5 {
                    let cut = excess.min(slack_total);
                    for (idx, min_w) in flex_indices {
                        let slack = (widths[idx] - min_w).max(0.0);
                        widths[idx] -= cut * (slack / slack_total);
                    }
                    excess -= cut;
                }
                let _ = excess;
            }

            // Step 2: Uniform fallback scale only if still overflowing after flexible shrink
            let post_sum: f32 = widths.iter().sum::<f32>() + gap_total;
            let scale_down = if post_sum > max_w && post_sum > 0.0 {
                max_w / post_sum
            } else {
                1.0
            };
            let used_w = post_sum * scale_down;
            let bar_x = monitor.x + (monitor.width - used_w) * 0.5;
            let bar_y = match geom.edge {
                BarEdge::Bottom => monitor.y + monitor.height - geom.height - margin,
                BarEdge::Top => monitor.y + margin,
                _ => unreachable!(),
            };

            let mut cursor_x = bar_x;
            let mut islands = Vec::with_capacity(items.len());
            for (idx, item) in items.iter().enumerate() {
                let w = widths[idx] * scale_down;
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
            // Vertical rail: keep uniform square-ish width with generous vertical slots per island
            let bar_w = geom.height.max(54.0);
            let heights: Vec<f32> = items
                .iter()
                .map(|it| match it.id {
                    IslandId::Apps => it.width.clamp(56.0, 280.0),
                    IslandId::Pill => 78.0,
                    IslandId::QuickSettings => 96.0,
                    _ => geom.height.max(46.0),
                })
                .collect();
            let total_h: f32 =
                heights.iter().sum::<f32>() + gap * (items.len().saturating_sub(1) as f32);
            let max_h = (monitor.height - 24.0).max(120.0);
            let scale_down = if total_h > max_h && total_h > 0.0 {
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
            for (idx, item) in items.iter().enumerate() {
                let h = heights[idx] * scale_down;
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
        assert!((layout.bar_width - 396.0).abs() < 0.01);
        assert!((layout.bar_x - (1920.0 - 396.0) / 2.0).abs() < 0.01);
        assert!((layout.bar_y - (1080.0 - 46.0 - (geom.edge_margin + 44.0))).abs() < 0.01);
        assert_eq!(layout.islands.len(), 3);
    }

    #[test]
    fn compresses_flexible_islands_before_utility_islands() {
        let mon = MonitorRect {
            x: 0.0,
            y: 0.0,
            width: 1280.0,
            height: 720.0,
            scale: 1.5,
        };
        let geom = BarGeometry::default();
        let items = vec![
            IslandSize { id: IslandId::Disks, width: 108.0 },
            IslandSize { id: IslandId::Memory, width: 112.0 },
            IslandSize { id: IslandId::Pill, width: 240.0 },
            IslandSize { id: IslandId::Apps, width: 620.0 },
            IslandSize { id: IslandId::QuickSettings, width: 190.0 },
        ];
        let layout = compute_bar_layout(mon, &geom, &items, 0.0);
        assert!(layout.bar_width <= 1256.1);
        // QuickSettings keeps its full 190 DIP width because Apps & Pill absorbed the overflow!
        let qs = layout.islands.iter().find(|i| i.id == IslandId::QuickSettings).unwrap();
        assert!((qs.width - 190.0).abs() < 0.1);
    }
}
