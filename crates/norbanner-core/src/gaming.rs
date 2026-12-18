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

/// Empaqueta un píxel premultiplicado `[r, g, b, a]` (0..1) en el
/// `u32` de un DIB 32bpp de Windows: en memoria los bytes quedan
/// B, G, R, A (little-endian), así que el rojo va en el byte alto de
/// color. Novanner 0.4.0 lo escribía al revés y el rojo salía azul.
#[must_use]
pub fn pack_premultiplied_bgra(px: [f32; 4]) -> u32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (byte(px[3]) << 24) | (byte(px[0]) << 16) | (byte(px[1]) << 8) | byte(px[2])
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
                Segment {
                    x1: cx - half,
                    y1: cy,
                    x2: cx - g,
                    y2: cy,
                },
                Segment {
                    x1: cx + g,
                    y1: cy,
                    x2: cx + half,
                    y2: cy,
                },
                Segment {
                    x1: cx,
                    y1: cy - half,
                    x2: cx,
                    y2: cy - g,
                },
                Segment {
                    x1: cx,
                    y1: cy + g,
                    x2: cx,
                    y2: cy + half,
                },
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
                    k if k.starts_with('f')
                        && k[1..].parse::<u32>().is_ok_and(|n| (1..=24).contains(&n)) =>
                    {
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

// ---------------------------------------------------------------------
// Diseñador de miras por capas (Novanner 0.4.0): tipos puros propios,
// sin depender de norbanner-config (sin ciclos). El shell convierte las
// capas de la config a esta misma forma para dibujarlas, y los presets
// integrados viven aquí para poder probarlos sin Windows.
//
// Convenciones de capa (píxeles lógicos, origen en el centro de la mira):
// - `x`/`y`: desplazamiento del centro de la capa desde el centro.
// - `rotation`: grados en sentido horario (eje Y hacia abajo); 0 = +X.
// - `width`/`height`: extensión de la forma. Línea: segmento local de
//   x=`gap` a x=`gap+width` (rotar apunta el brazo; así nacen los
//   radiales). Arco: elipse width×height con `gap` = apertura en
//   grados centrada arriba (0 = elipse completa).
// - `thickness`: grosor del trazo (línea/círculo/arco/chevron/forma en T).
// - `glow`: radio en píxeles del halo translúcido; 0 = sin halo.
// ---------------------------------------------------------------------

/// Una capa de mira, forma pura compartida por presets y render.
#[derive(Clone, Debug, PartialEq)]
pub struct CrosshairLayerSpec {
    pub id: String,
    pub name: String,
    /// line|rect|triangle|chevron|arc|circle|dot|tshape|text|image
    pub kind: String,
    pub visible: bool,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub scale: f32,
    pub opacity: f32,
    pub color: String,
    pub outline_color: String,
    pub outline_width: f32,
    pub glow: f32,
    pub width: f32,
    pub height: f32,
    pub thickness: f32,
    pub gap: f32,
    pub text: String,
    pub font_size: f32,
    pub asset_name: String,
    pub asset_data: String,
}

impl Default for CrosshairLayerSpec {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            kind: "line".into(),
            visible: true,
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            scale: 1.0,
            opacity: 1.0,
            color: "#00FF66".into(),
            outline_color: "#000000".into(),
            outline_width: 1.0,
            glow: 0.0,
            width: 16.0,
            height: 16.0,
            thickness: 2.0,
            gap: 4.0,
            text: String::new(),
            font_size: 24.0,
            asset_name: String::new(),
            asset_data: String::new(),
        }
    }
}

/// Un preset de mira (integrado o del usuario, misma forma).
#[derive(Clone, Debug, PartialEq)]
pub struct CrosshairPresetSpec {
    pub id: String,
    pub name: String,
    pub layers: Vec<CrosshairLayerSpec>,
}

/// Asignación mira-por-juego, forma pura para resolver sin config.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrosshairPerGameSpec {
    pub exe: String,
    pub preset_id: String,
}

fn layer(id: &str, name: &str, kind: &str, color: &str) -> CrosshairLayerSpec {
    CrosshairLayerSpec {
        id: id.into(),
        name: name.into(),
        kind: kind.into(),
        color: color.into(),
        ..CrosshairLayerSpec::default()
    }
}

/// Brazos radiales: `count` líneas (3–8) que apuntan hacia fuera,
/// la primera a la derecha (0°) y repartidas en círculo en sentido
/// horario. Cada brazo es una capa `line` en el origen con
/// `gap`/`width` = hueco/largo; fuera de 3–8 se acota al rango.
#[must_use]
pub fn radial_layers(
    count: usize,
    gap: f32,
    length: f32,
    thickness: f32,
    color: &str,
) -> Vec<CrosshairLayerSpec> {
    let count = count.clamp(3, 8);
    let gap = if gap.is_finite() { gap.max(0.0) } else { 0.0 };
    let length = if length.is_finite() { length.max(1.0) } else { 1.0 };
    (0..count)
        .map(|i| {
            let mut arm = layer(
                &format!("brazo-{}", i + 1),
                &format!("Brazo {}", i + 1),
                "line",
                color,
            );
            arm.rotation = 360.0 * i as f32 / count as f32;
            arm.width = length;
            arm.height = thickness;
            arm.thickness = thickness;
            arm.gap = gap;
            arm
        })
        .collect()
}

/// Cruz clásica de 4 brazos con hueco central, como capas `line`.
fn cross_layers(gap: f32, length: f32, thickness: f32, color: &str) -> Vec<CrosshairLayerSpec> {
    radial_layers(4, gap, length, thickness, color)
}

fn dot_layer(diameter: f32, color: &str) -> CrosshairLayerSpec {
    let mut dot = layer("punto", "Punto", "dot", color);
    dot.width = diameter;
    dot.height = diameter;
    dot
}

fn ring_layer(diameter: f32, thickness: f32, color: &str) -> CrosshairLayerSpec {
    let mut ring = layer("circulo", "Círculo", "circle", color);
    ring.width = diameter;
    ring.height = diameter;
    ring.thickness = thickness;
    ring
}

/// Presets integrados originales de Novanner (ids estables `builtin-*`).
#[must_use]
pub fn builtin_crosshair_presets() -> Vec<CrosshairPresetSpec> {
    let green = "#00FF66";
    let mut clasica = cross_layers(4.0, 10.0, 2.0, green);
    clasica.push(dot_layer(3.0, green));

    let mut nova_ring = ring_layer(30.0, 2.0, "#00BFFF");
    nova_ring.gap = 90.0;
    nova_ring.rotation = 45.0;
    nova_ring.glow = 6.0;
    let mut nova = vec![nova_ring];
    nova.extend(cross_layers(4.0, 10.0, 2.0, "#00BFFF").into_iter().map(|mut arm| {
        arm.glow = 6.0;
        arm
    }));
    let mut nova_dot = dot_layer(3.0, "#00BFFF");
    nova_dot.glow = 6.0;
    nova.push(nova_dot);

    let mut mrny = cross_layers(4.0, 10.0, 2.0, "#E61414");
    mrny.push(dot_layer(4.0, "#E61414"));

    let mut chevron = layer("chevron", "Chevron", "chevron", green);
    chevron.y = 6.0;
    chevron.width = 22.0;
    chevron.height = 14.0;
    chevron.thickness = 3.0;
    let mut chevron_dot = dot_layer(3.0, green);
    chevron_dot.y = -4.0;

    let mut tshape = layer("forma-t", "Forma en T", "tshape", green);
    tshape.width = 30.0;
    tshape.height = 24.0;
    tshape.thickness = 2.0;

    let preset = |id: &str, name: &str, layers: Vec<CrosshairLayerSpec>| CrosshairPresetSpec {
        id: id.into(),
        name: name.into(),
        layers,
    };
    vec![
        preset("builtin-clasica", "Clásica", clasica),
        preset("builtin-punto", "Punto", vec![dot_layer(5.0, green)]),
        preset(
            "builtin-circulo",
            "Círculo",
            vec![ring_layer(28.0, 2.0, green), dot_layer(3.0, green)],
        ),
        preset("builtin-t", "Forma en T", vec![tshape]),
        preset("builtin-chevron", "Chevron", vec![chevron, chevron_dot]),
        preset("builtin-radial3", "Radial 3", radial_layers(3, 5.0, 11.0, 2.0, green)),
        preset("builtin-radial5", "Radial 5", radial_layers(5, 5.0, 11.0, 2.0, green)),
        preset("builtin-radial6", "Radial 6", radial_layers(6, 5.0, 11.0, 2.0, green)),
        preset("builtin-nova", "Nova azul", nova),
        preset("builtin-mrny", "MRNY rojo", mrny),
    ]
}

/// Animación al clic: escala y opacidad según el tiempo transcurrido.
/// `expand` son los píxeles que se expande la mira en el pico,
/// referidos a un diseño nominal de 24 px (6 px = escala 1.25).
/// Sin pulso: arranca expandida y vuelve a 1 con ease-out cúbico.
/// Con pulso: sube y baja una vez (seno) y la opacidad respira un poco.
/// Fuera de la duración (o duración 0) devuelve el reposo (1, 1).
#[must_use]
pub fn animation_scale(elapsed_ms: u32, duration_ms: u32, expand: f32, pulse: bool) -> (f32, f32) {
    if duration_ms == 0 || elapsed_ms >= duration_ms {
        return (1.0, 1.0);
    }
    let expand = if expand.is_finite() {
        expand.clamp(0.0, 40.0) / 24.0
    } else {
        0.0
    };
    let t = elapsed_ms as f32 / duration_ms as f32;
    if pulse {
        let wave = (std::f32::consts::PI * t).sin();
        (1.0 + expand * wave, 1.0 - 0.2 * wave)
    } else {
        // Ease-out cúbico de la expansión hacia el reposo.
        let rest = 1.0 - t;
        (1.0 + expand * rest * rest * rest, 1.0)
    }
}

/// Preset que toca para el ejecutable en primer plano: la asignación
/// por juego si la hay (sin distinguir mayúsculas ni carpeta), si no el
/// activo. Nunca devuelve vacío si `active` no lo es.
#[must_use]
pub fn resolve_preset_id(per_game: &[CrosshairPerGameSpec], exe: &str, active: &str) -> String {
    let wanted = exe
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(exe)
        .trim()
        .to_lowercase();
    if !wanted.is_empty() {
        for entry in per_game {
            let entry_exe = entry
                .exe
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or(&entry.exe)
                .trim()
                .to_lowercase();
            if entry_exe == wanted && !entry.preset_id.trim().is_empty() {
                return entry.preset_id.clone();
            }
        }
    }
    active.to_string()
}

/// Siguiente id al ciclar presets con la tecla rápida: el que sigue a
/// `current` en `ids` (con vuelta al primero); si `current` no está,
/// el primero. `None` solo si no hay ids.
#[must_use]
pub fn cycle_next(ids: &[String], current: &str) -> Option<String> {
    if ids.is_empty() {
        return None;
    }
    let next = ids
        .iter()
        .position(|id| id == current)
        .map_or(0, |i| (i + 1) % ids.len());
    Some(ids[next].clone())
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
    fn dib_packing_keeps_red_red_and_blue_blue() {
        // Píxel opaco desde el color elegido: el u32 del DIB debe ser
        // 0xAARRGGBB y sus bytes en memoria B, G, R, A.
        let opaque = |hex: &str| {
            let (r, g, b) = parse_color(hex).unwrap();
            pack_premultiplied_bgra([
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                1.0,
            ])
        };
        assert_eq!(opaque("#E61414"), 0xFFE6_1414); // rojo Tony
        assert_eq!(opaque("#E61414").to_le_bytes(), [0x14, 0x14, 0xE6, 0xFF]);
        assert_eq!(opaque("#00BFFF"), 0xFF00_BFFF); // azul Nova
        assert_eq!(opaque("#00BFFF").to_le_bytes(), [0xFF, 0xBF, 0x00, 0xFF]);
        assert_eq!(opaque("#123456"), 0xFF12_3456); // asimétrico
        // Premultiplicado a media opacidad: rojo y alfa a la mitad.
        assert_eq!(
            pack_premultiplied_bgra([0.5, 0.0, 0.0, 0.5]),
            0x8080_0000
        );
        assert_eq!(pack_premultiplied_bgra([0.0; 4]), 0);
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
        assert!(matches!(
            crosshair_plan("dot", 0.0, 0.0, 24.0, 4.0),
            CrosshairPlan::Dot { .. }
        ));
        assert!(matches!(
            crosshair_plan("circle", 0.0, 0.0, 24.0, 4.0),
            CrosshairPlan::Circle { radius: 12.0, .. }
        ));
    }

    #[test]
    fn hotkeys_parse() {
        assert_eq!(
            parse_hotkey("ctrl+alt+f"),
            Some(Hotkey {
                modifiers: 0x0003,
                vk: 'F' as u32
            })
        );
        assert_eq!(
            parse_hotkey("alt+shift+f9"),
            Some(Hotkey {
                modifiers: 0x0005,
                vk: 0x78
            })
        );
        assert_eq!(parse_hotkey(""), None);
        assert_eq!(parse_hotkey("ctrl+alt"), None);
        assert_eq!(parse_hotkey("ctrl+tecla-inventada"), None);
    }

    #[test]
    fn radial_arms_point_outward_and_clamp_count() {
        let arms = radial_layers(3, 4.0, 10.0, 2.0, "#00FF66");
        assert_eq!(arms.len(), 3);
        // Primer brazo a la derecha desde el origen, con hueco 4.
        assert_eq!((arms[0].x, arms[0].y, arms[0].rotation), (0.0, 0.0, 0.0));
        assert_eq!(arms[0].gap, 4.0);
        assert_eq!(arms[1].rotation, 120.0);
        assert!(arms.iter().all(|a| a.kind == "line" && a.width == 10.0));
        assert_eq!(radial_layers(1, 4.0, 10.0, 2.0, "#fff").len(), 3);
        assert_eq!(radial_layers(99, 4.0, 10.0, 2.0, "#fff").len(), 8);
        // NaN no se propaga a la geometría.
        let arms = radial_layers(5, f32::NAN, f32::INFINITY, 2.0, "#00FF66");
        assert!(arms.iter().all(|a| a.gap.is_finite() && a.width.is_finite()));
    }

    #[test]
    fn builtin_presets_are_the_agreed_set() {
        let presets = builtin_crosshair_presets();
        let ids: Vec<&str> = presets.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "builtin-clasica",
                "builtin-punto",
                "builtin-circulo",
                "builtin-t",
                "builtin-chevron",
                "builtin-radial3",
                "builtin-radial5",
                "builtin-radial6",
                "builtin-nova",
                "builtin-mrny",
            ]
        );
        assert!(
            presets
                .iter()
                .all(|p| !p.layers.is_empty() && !p.name.is_empty())
        );
        let nova = &presets[8];
        assert!(nova.layers.iter().all(|l| l.color == "#00BFFF"));
        let mrny = &presets[9];
        assert!(mrny.layers.iter().all(|l| l.color == "#E61414"));
        assert_eq!(presets[5].layers.len(), 3);
        assert_eq!(presets[6].layers.len(), 5);
        assert_eq!(presets[7].layers.len(), 6);
    }

    #[test]
    fn animation_expands_then_eases_back() {
        // Sin pulso: pico al instante, reposo al final, monótona.
        let (start, opacity) = animation_scale(0, 200, 9.6, false);
        assert!((start - 1.4).abs() < 0.001 && opacity == 1.0);
        let (mid, _) = animation_scale(100, 200, 9.6, false);
        assert!(mid > 1.0 && mid < start);
        assert_eq!(animation_scale(200, 200, 9.6, false), (1.0, 1.0));
        assert_eq!(animation_scale(10, 0, 9.6, false), (1.0, 1.0));
        // Con pulso: reposo en los extremos, pico a mitad, opacidad baja.
        assert_eq!(animation_scale(0, 200, 9.6, true), (1.0, 1.0));
        let (peak, dim) = animation_scale(100, 200, 9.6, true);
        assert!((peak - 1.4).abs() < 0.001 && dim < 1.0);
        // Expand absurdo se acota, NaN no rompe.
        assert!(animation_scale(0, 200, 99.0, false).0 <= 1.0 + 40.0 / 24.0 + 0.001);
        assert_eq!(animation_scale(0, 200, f32::NAN, false), (1.0, 1.0));
    }

    #[test]
    fn per_game_preset_wins_over_active() {
        let per_game = vec![CrosshairPerGameSpec {
            exe: "Valorant.exe".into(),
            preset_id: "builtin-punto".into(),
        }];
        assert_eq!(
            resolve_preset_id(&per_game, r"C:\Riot\VALORANT.EXE", "builtin-clasica"),
            "builtin-punto"
        );
        assert_eq!(
            resolve_preset_id(&per_game, "otro.exe", "builtin-clasica"),
            "builtin-clasica"
        );
        assert_eq!(
            resolve_preset_id(&per_game, "", "builtin-clasica"),
            "builtin-clasica"
        );
        assert_eq!(resolve_preset_id(&[], "valorant.exe", "custom"), "custom");
    }

    #[test]
    fn cycling_wraps_and_recovers_from_unknown() {
        let ids: Vec<String> = ["a", "b", "c"].iter().map(|s| (*s).to_string()).collect();
        assert_eq!(cycle_next(&ids, "a").as_deref(), Some("b"));
        assert_eq!(cycle_next(&ids, "c").as_deref(), Some("a"));
        assert_eq!(cycle_next(&ids, "inventado").as_deref(), Some("a"));
        assert_eq!(cycle_next(&[], "a"), None);
    }

    #[test]
    fn fullscreen_detection() {
        let monitor = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        assert!(covers_monitor(monitor, monitor));
        assert!(!covers_monitor(Rect::new(0.0, 0.0, 1280.0, 720.0), monitor));
    }
}
