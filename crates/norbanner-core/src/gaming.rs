//! Pure geometry/parsing for the FPS and crosshair overlays (Novanner
//! 0.3.0), so it is unit-tested without Windows. The shell draws with
//! GDI layered windows; Bear Performance 0.5.3 (MIT) is the reference
//! for the crosshair keeper behaviour.

use crate::geom::Rect;

/// `#rrggbb` (or `rrggbb`) to (r, g, b); None when malformed.
#[must_use]
pub fn parse_color(text: &str) -> Option<(u8, u8, u8)> {
    let hex = text.trim().strip_prefix('#').unwrap_or(text.trim());
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// Where the FPS box goes inside a monitor rect for a corner choice.
#[must_use]
pub fn fps_position(
    corner: &str,
    monitor: Rect,
    box_w: f32,
    box_h: f32,
    offset_x: f32,
    offset_y: f32,
) -> Rect {
    let x = match corner {
        "top-right" | "bottom-right" => monitor.right() - offset_x - box_w,
        _ => monitor.x + offset_x,
    };
    let y = match corner {
        "bottom-left" | "bottom-right" => monitor.bottom() - offset_y - box_h,
        _ => monitor.y + offset_y,
    };
    Rect::new(x, y, box_w, box_h)
}

/// One drawn segment of the crosshair, in window-local coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

/// Crosshair drawing plan for a `size`×`size` window centred at
/// (cx, cy): line segments for cross/dot, or a circle radius.
#[derive(Clone, Debug, PartialEq)]
pub enum CrosshairPlan {
    Lines(Vec<Segment>),
    Circle { cx: f32, cy: f32, radius: f32 },
    Dot { cx: f32, cy: f32, radius: f32 },
}

#[must_use]
pub fn crosshair_plan(style: &str, cx: f32, cy: f32, size: f32, gap: f32) -> CrosshairPlan {
    let half = size / 2.0;
    match style {
        "dot" => CrosshairPlan::Dot {
            cx,
            cy,
            radius: (size / 6.0).max(1.5),
        },
        "circle" => CrosshairPlan::Circle {
            cx,
            cy,
            radius: half,
        },
        _ => {
            let g = gap.min(half);
            CrosshairPlan::Lines(vec![
                Segment { x1: cx - half, y1: cy, x2: cx - g, y2: cy },
                Segment { x1: cx + g, y1: cy, x2: cx + half, y2: cy },
                Segment { x1: cx, y1: cy - half, x2: cx, y2: cy - g },
                Segment { x1: cx, y1: cy + g, x2: cx, y2: cy + half },
            ])
        }
    }
}

/// Parsed show/hide hotkey: modifier mask (MOD_ALT=1, MOD_CONTROL=2,
/// MOD_SHIFT=4, MOD_WIN=8, as RegisterHotKey wants) and virtual key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub modifiers: u32,
    pub vk: u32,
}

/// Parses "ctrl+alt+f", "alt+shift+f9", "win+c"…; None when empty or
/// malformed (the overlay then simply has no hotkey).
#[must_use]
pub fn parse_hotkey(text: &str) -> Option<Hotkey> {
    let mut modifiers = 0u32;
    let mut vk = None;
    for part in text.split('+').map(|p| p.trim().to_lowercase()) {
        match part.as_str() {
            "" => return None,
            "alt" => modifiers |= 0x0001,
            "ctrl" | "control" => modifiers |= 0x0002,
            "shift" => modifiers |= 0x0004,
            "win" | "meta" | "super" => modifiers |= 0x0008,
            key => {
                if vk.is_some() {
                    return None;
                }
                vk = Some(match key {
                    k if k.len() == 1 => {
                        let c = k.chars().next()?;
                        if c.is_ascii_alphanumeric() {
                            c.to_ascii_uppercase() as u32
                        } else {
                            return None;
                        }
                    }
                    k if k.starts_with('f') && k[1..].parse::<u32>().is_ok_and(|n| (1..=24).contains(&n)) => {
                        0x70 + k[1..].parse::<u32>().ok()? - 1
                    }
                    "space" => 0x20,
                    "tab" => 0x09,
                    "insert" => 0x2D,
                    "delete" => 0x2E,
                    "home" => 0x24,
                    "end" => 0x23,
                    "pageup" => 0x21,
                    "pagedown" => 0x22,
                    _ => return None,
                });
            }
        }
    }
    vk.map(|vk| Hotkey { modifiers, vk })
}

/// Is the foreground window fullscreen on its monitor (covering it
/// entirely)? The crosshair's fullscreen-only keeper and the FPS
/// overlay's "don't sample while fullscreen" checks share this.
#[must_use]
pub fn covers_monitor(window: Rect, monitor: Rect) -> bool {
    window.x <= monitor.x + 1.0
        && window.y <= monitor.y + 1.0
        && window.right() >= monitor.right() - 1.0
        && window.bottom() >= monitor.bottom() - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_parse() {
        assert_eq!(parse_color("#00BFFF"), Some((0, 191, 255)));
        assert_eq!(parse_color("ff0000"), Some((255, 0, 0)));
        assert_eq!(parse_color("#fff"), None);
        assert_eq!(parse_color("azul"), None);
    }

    #[test]
    fn fps_corners() {
        let monitor = Rect::new(1920.0, 0.0, 1920.0, 1080.0);
        let tl = fps_position("top-left", monitor, 200.0, 60.0, 16.0, 16.0);
        assert_eq!((tl.x, tl.y), (1936.0, 16.0));
        let br = fps_position("bottom-right", monitor, 200.0, 60.0, 16.0, 16.0);
        assert_eq!((br.x, br.y), (3624.0, 1004.0));
        // Unknown corner falls back to top-left, never off-screen.
        assert_eq!(fps_position("???", monitor, 200.0, 60.0, 16.0, 16.0), tl);
    }

    #[test]
    fn crosshair_segments_respect_gap() {
        let CrosshairPlan::Lines(lines) = crosshair_plan("cross", 100.0, 100.0, 24.0, 4.0) else {
            panic!("cross must be lines");
        };
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].x2, 96.0);
        assert_eq!(lines[1].x1, 104.0);
        assert!(matches!(crosshair_plan("dot", 0.0, 0.0, 24.0, 4.0), CrosshairPlan::Dot { .. }));
        assert!(matches!(crosshair_plan("circle", 0.0, 0.0, 24.0, 4.0), CrosshairPlan::Circle { radius: 12.0, .. }));
    }

    #[test]
    fn hotkeys_parse() {
        assert_eq!(parse_hotkey("ctrl+alt+f"), Some(Hotkey { modifiers: 0x0003, vk: 'F' as u32 }));
        assert_eq!(parse_hotkey("alt+shift+f9"), Some(Hotkey { modifiers: 0x0005, vk: 0x78 }));
        assert_eq!(parse_hotkey(""), None);
        assert_eq!(parse_hotkey("ctrl+alt"), None);
        assert_eq!(parse_hotkey("ctrl+tecla-inventada"), None);
    }

    #[test]
    fn fullscreen_detection() {
        let monitor = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        assert!(covers_monitor(monitor, monitor));
        assert!(!covers_monitor(Rect::new(0.0, 0.0, 1280.0, 720.0), monitor));
    }
}
