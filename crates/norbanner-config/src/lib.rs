//! Novanner's configuration, `%APPDATA%\Novanner\shell.json`.
//!
//! Every field has a default and missing fields take it, so a file only has
//! to name what it changes:
//!
//! ```json
//! { "border": { "thickness": 14 }, "bar": { "clock": { "showDate": true } } }
//! ```
//!
//! The running shell watches the file and applies changes live; Settings
//! writes it through [`update`].

use std::{
    env,
    fs::{self, File, TryLockError},
    io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod exportar;
pub mod menu_contextual;
pub mod modo_ligero;
pub mod quota;

pub use modo_ligero::LightMode;

pub const CURRENT_VERSION: u32 = 4;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("could not access `{path}`")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("`{path}` is not a valid configuration")]
    Parse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("could not serialize the configuration")]
    Serialize(#[from] serde_json::Error),
}

macro_rules! section {
    ($(#[$meta:meta])* $name:ident { $($(#[$fmeta:meta])* $field:ident : $ty:ty = $default:expr),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        pub struct $name {
            $($(#[$fmeta])* pub $field: $ty,)*
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $default,)* }
            }
        }
    };
}

/// One entry of an ordered, switchable list (bar entries, status icons).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    #[serde(default = "yes")]
    pub enabled: bool,
}

const fn yes() -> bool {
    true
}

/// Swaps where the bar's app icons (`workspaces`) and the app's name
/// (`activeWindow`) sit, whatever edge the bar is on. Returns whether both
/// were there to swap.
pub fn swap_apps_and_name(entries: &mut [Entry]) -> bool {
    let apps = entries.iter().position(|e| e.id == "workspaces");
    let name = entries.iter().position(|e| e.id == "activeWindow");
    match (apps, name) {
        (Some(a), Some(n)) => {
            entries.swap(a, n);
            true
        }
        _ => false,
    }
}

fn entries(list: &[(&str, bool)]) -> Vec<Entry> {
    list.iter()
        .map(|&(id, enabled)| Entry {
            id: id.to_string(),
            enabled,
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    #[default]
    System,
    En,
    Es,
    Fr,
    Pt,
    Zh,
    Hi,
    Ar,
    Bn,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    Dark,
    Light,
    /// Follow Windows' app mode.
    System,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SchemeSource {
    /// Material You from the current wallpaper.
    #[default]
    Wallpaper,
    /// Windows' accent colour.
    Accent,
    /// `theme.sourceColor`.
    Custom,
}

/// The screen edge something sits on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GalleryStyle {
    #[default]
    Cinematic,
    Minimal,
    Neon,
}

section!(
    /// Colours.
    ThemeConfig {
        source: SchemeSource = SchemeSource::Custom,
        /// `#rrggbb`, used when `source` is `custom`.
        source_color: String = "#00BFFF".into(),
        /// More `#rrggbb` colours for the `custom` source; empty ones come
        /// from `source_color`.
        custom_secondary: String = String::new(),
        custom_tertiary: String = String::new(),
        custom_surface: String = String::new(),
        custom_text: String = String::new(),
        mode: Mode = Mode::Dark,
        /// Material scheme variant: tonalSpot, vibrant, expressive, neutral,
        /// monochrome, fidelity, content, rainbow, fruitSalad.
        variant: String = "vibrant".into(),
        /// Liquid glass: the whole shell as clear glass that bends what is
        /// behind it, over the light or the dark mode.
        liquid_glass: bool = false,
        /// How much the glass is coloured, so words on it read: 0 is clear.
        glass_tint: f32 = 0.22,
        /// The glass around the windows: "soft" (it blurs and bends what is
        /// behind), "clear" (only its edge shows) or "pane" (clear, with the
        /// bar and its groups as panes of the menus' glass).
        glass_frame: String = "soft".into(),
        /// How much shows through the glass of the bar and the frame: 1 is
        /// all of it, 0 the theme's solid colour.
        frame_transparency: f32 = 1.0,
    }
);

section!(Transparency {
    enabled: bool = false,
    /// Opacity of the frame and drawers.
    base: f32 = 0.85,
    /// Opacity of the cards inside drawers.
    layers: f32 = 0.4,
});

section!(Scale { scale: f32 = 1.0 });

section!(FontFamily {
    sans: String = "Rubik".into(),
    mono: String = "Cascadia Code".into(),
    material: String = "Material Symbols Rounded".into(),
});

section!(FontConfig {
    family: FontFamily = FontFamily::default(),
    size: Scale = Scale::default(),
});

section!(
    /// Global looks.
    Appearance {
        rounding: Scale = Scale::default(),
        spacing: Scale = Scale::default(),
        padding: Scale = Scale::default(),
        font: FontConfig = FontConfig::default(),
        /// Multiplies every animation duration; 0 turns animations off.
        anim_scale: f32 = 1.0,
        /// Star Play, the arcade start screen, while the shell starts.
        startup_animation: bool = true,
        /// The "Game Over" screens before shutting down, restarting,
        /// signing out or sleeping.
        shutdown_animation: bool = true,
        /// A soft neon light around the windows' area, in the playing
        /// song's cover colour, beating with the music.
        neon_frame: bool = true,
        /// How fast the neon wave travels (1 = the design's rhythm).
        neon_speed: f32 = 1.0,
        /// Thickness multiplier of the neon tube (1 = the design's width).
        neon_width: f32 = 1.0,
        /// How far the neon glow reaches inward (1 = the design's reach).
        neon_height: f32 = 1.0,
        /// How strongly the music expands the neon glow (0 = none).
        neon_expand: f32 = 1.0,
        /// Brightness multiplier of the neon light (1 = the design's).
        neon_intensity: f32 = 1.0,
        /// How hard the shell works for its looks: `max` (performance
        /// first), `balanced` or `visual` (looks first). See
        /// `Appearance::performance`.
        performance: String = "balanced".into(),
        /// Novanner 0.7.6: modo ligero para PCs sin GPU dedicada o
        /// poco potentes: `auto` (según el hardware, ver
        /// `modo_ligero`), `ligero` o `completo`. Una configuración
        /// vieja sin el campo queda en `auto`.
        light_mode: String = "auto".into(),
        /// Si el modo ligero está activo de verdad ahora mismo. Lo
        /// calcula la shell al arrancar y al cambiar la
        /// configuración; nunca se guarda en el archivo, así que
        /// volver a Completo restaura los efectos tal cual estaban.
        #[serde(skip)]
        ligero_efectivo: bool = false,
        transparency: Transparency = Transparency::default(),
    }
);

section!(General {
    language: Language = Language::System,
    /// Hide the Windows taskbar while the shell runs.
    replace_taskbar: bool = true,
    /// Keep maximized windows inside the frame.
    reserve_space: bool = true,
    /// Look for a newer version while Settings is open, and once a day in
    /// the background (the shell shows a bubble when there is one).
    check_updates: bool = false,
    /// Install updates in the background, once a day.
    auto_update: bool = false,
});

section!(
    /// The frame drawn around every screen.
    Border {
        thickness: f32 = 10.0,
        rounding: f32 = 25.0,
        /// How softly drawers melt into the frame.
        smoothing: f32 = 20.0,
    }
);

section!(Workspaces {
    shown: u32 = 3,
    active_indicator: bool = true,
    show_windows: bool = true,
    max_window_icons: u32 = 10,
    /// With several monitors, each bar shows the apps open on its own (and
    /// the pins); otherwise every bar shows them all.
    per_monitor: bool = false,
});

section!(BarClock {
    show_icon: bool = true,
    show_date: bool = false,
    show_seconds: bool = false,
});

section!(ScrollActions {
    workspaces: bool = true,
    volume: bool = true,
    brightness: bool = true,
});

section!(BarPopouts {
    active_window: bool = true,
    tray: bool = true,
    status_icons: bool = true,
});

section!(
    /// The bar along one screen edge.
    Bar {
        /// The edge it sits on: left (the default), right, top or bottom.
        side: Side = Side::Left,
        /// Its items gathered in the middle on a soft glass island (as a
        /// dock) instead of spread along the edge.
        centered: bool = false,
        /// Always shown and reserved; otherwise it slides out on hover.
        persistent: bool = true,
        /// Size of the bar, 1 = normal.
        scale: f32 = 1.0,
        /// How large its app icons are: `small`, `medium`, `large` or
        /// `custom` (`custom_icon_size`).
        icon_size: String = "medium".into(),
        /// 20 to 100; 50 is `medium`.
        custom_icon_size: u32 = 50,
        /// An image file for the logo at the top (PNG with transparency
        /// works best); empty uses Norbanner's.
        logo: String = String::new(),
        /// How that image sits in its square: `cover` fills it, cropping
        /// what is left over; `contain` shows it whole. (Norbanner
        /// 0.2.23; en Novanner el defecto es `contain`, el aspecto
        /// de siempre, no llenar/recortar.)
        logo_fit: String = "contain".into(),
        /// How round its corners are: 0 is a square, 100 a circle.
        /// (Norbanner 0.2.23; defecto 0 en Novanner, como siempre.)
        logo_rounding: u32 = 0,
        show_on_hover: bool = true,
        drag_threshold: f32 = 20.0,
        entries: Vec<Entry> = entries(&[
            ("logo", true),
            ("workspaces", true),
            ("spacer", true),
            ("activeWindow", true),
            ("spacer", true),
            // The song playing: its cover, title, play/pause and progress.
            ("music", true),
            ("tray", true),
            // Off until switched on: it looks the weather up by the
            // machine's address.
            ("weather", false),
            ("claudeQuota", false),
            ("clock", true),
            ("statusIcons", true),
            // The user's picture: the control centre comes out of it.
            ("power", true),
        ]),
        status_icons: Vec<Entry> = entries(&[
            // Only the battery: the rest is in the control centre.
            ("lockStatus", false),
            ("audio", false),
            ("microphone", false),
            // Only shows with two or more keyboard layouts installed.
            ("kbLayout", true),
            ("network", false),
            ("bluetooth", false),
            ("battery", true),
        ]),
        workspaces: Workspaces = Workspaces::default(),
        clock: BarClock = BarClock::default(),
        scroll_actions: ScrollActions = ScrollActions::default(),
        popouts: BarPopouts = BarPopouts::default(),
        /// Fork ft TonyMorony: what the open-app preview panel shows per
        /// window: `ambas` (thumbnail and title), `texto` or `miniatura`.
        window_preview: String = "ambas".into(),
        /// Novanner: hide this monitor's frame and bar while a video or
        /// game is full screen on it (the other monitors stay normal).
        hide_in_fullscreen: bool = true,
        /// Apps pinned to the bar, in order (`shell:AppsFolder\…` ids or
        /// program paths). Unset, the bar shows Windows' taskbar pins; the
        /// first pin or unpin in the bar starts this list from them.
        #[serde(skip_serializing_if = "Option::is_none")]
        pins: Option<Vec<String>> = None,
        /// The user's app folders beside the pins (Games, Office…), each
        /// opening as a bubble of its apps.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        folders: Vec<BarFolder> = Vec::new(),
    }
);

impl Bar {
    /// Whether the logo's image fills its square (else it shows whole).
    #[must_use]
    pub fn logo_covers(&self) -> bool {
        self.logo_fit == "cover"
    }

    /// How large the app icons are, from 20 to 100.
    #[must_use]
    pub fn icon_step(&self) -> u32 {
        match self.icon_size.as_str() {
            "small" => 35,
            "large" => 75,
            "custom" => self.custom_icon_size,
            _ => 50,
        }
    }
}

/// An app folder in the bar: a name the user gave it and its apps' ids.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarFolder {
    pub name: String,
    pub apps: Vec<String>,
}

/// 0.8.1: las tarjetas del panel/dashboard, en su orden de
/// siempre. `dashboard.cards` guarda el orden elegido y
/// `dashboard.hidden_cards` las apagadas; vacío en ambas =
/// todo visible en este orden, el aspecto de siempre sin
/// tocar nada. La mascota vive dentro de la tarjeta de
/// perfil; apagarla solo la quita de ahí.
pub const DASHBOARD_CARDS: [&str; 8] = [
    "weather", "profile", "clock", "calendar", "resources", "media", "shelf", "mascot",
];

section!(
    /// The drawer at the top: date, calendar, media, resources.
    Dashboard {
        enabled: bool = true,
        show_on_hover: bool = true,
        drag_threshold: f32 = 50.0,
        /// The edge it opens from: top (the default), bottom, left or right.
        side: Side = Side::Top,
        /// Refresh interval of the resource meters, in milliseconds.
        resource_update_interval: u32 = 1000,
        /// A small island at the top shows the playing song's synced lyrics.
        /// Off by default: it looks the song up on lrclib.net and on
        /// Better Lyrics (Unison and its API).
        lyrics: bool = false,
        /// How the lyrics move: `sweep` (colour fills word by word), `word`
        /// (the word being sung stands out), `line` (whole lines slide in)
        /// or `fade` (lines fade into each other).
        lyrics_animation: String = "sweep".into(),
        /// How the playing song looks: `front` (the cover fills the card,
        /// the title over it) or `classic` (a round cover in a progress arc).
        media_style: String = "front".into(),
        /// Performance page arrangement: `rings`, `tiles` or `caelestia`.
        performance_style: String = "rings".into(),
        /// Local image/GIF path or an HTTPS URL for the Dashboard mascot
        /// (kept by the fork; upstream removed it in 0.1.94).
        mascot: String = String::new(),
        /// Size of the dashboard, 1 = normal.
        scale: f32 = 1.0,
        /// 0.8.1: orden de las tarjetas del panel (ids de
        /// `DASHBOARD_CARDS`); vacío = el orden de siempre.
        /// Aditivo: viaja en exportar/importar dentro de
        /// shell.json, como el resto.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        cards: Vec<String> = Vec::new(),
        /// 0.8.1: tarjetas apagadas (ids de
        /// `DASHBOARD_CARDS`); una apagada no se dibuja ni
        /// muestrea (clima sin red, medidores sin muestrear
        /// si nadie los ve).
        #[serde(skip_serializing_if = "Vec::is_empty")]
        hidden_cards: Vec<String> = Vec::new(),
    }
);

impl Dashboard {
    /// Las tarjetas en el orden elegido (las que falten, al
    /// final en su orden de siempre; ids desconocidos o
    /// repetidos no cuentan).
    #[must_use]
    pub fn ordered_cards(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for id in &self.cards {
            if let Some(card) = DASHBOARD_CARDS.iter().find(|c| *c == id)
                && !out.contains(card)
            {
                out.push(card);
            }
        }
        for card in DASHBOARD_CARDS {
            if !out.contains(&card) {
                out.push(card);
            }
        }
        out
    }

    /// Si una tarjeta se muestra (apagada = ni se dibuja ni
    /// muestrea).
    #[must_use]
    pub fn card_visible(&self, id: &str) -> bool {
        !self.hidden_cards.iter().any(|hidden| hidden == id)
    }

    /// Las tarjetas visibles, en orden.
    #[must_use]
    pub fn visible_cards(&self) -> Vec<&'static str> {
        self.ordered_cards()
            .into_iter()
            .filter(|id| self.card_visible(id))
            .collect()
    }
}

section!(
    /// The app launcher at the bottom.
    Launcher {
        enabled: bool = true,
        show_on_hover: bool = false,
        drag_threshold: f32 = 50.0,
        /// The edge it opens from: bottom (the default), top, left or right.
        side: Side = Side::Bottom,
        action_prefix: String = ">".into(),
        /// `super` (tap the Windows key), `alt+space`, `ctrl+space`, or `none`.
        hotkey: String = "super".into(),
        /// Shortcuts that run a launcher command from anywhere: the
        /// command's id (`wallpaper`, `neon`…) and its keys
        /// (`ctrl+shift+w`).
        shortcuts: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new(),
        enable_calculator: bool = true,
        /// Wallpaper gallery selection style.
        gallery_style: GalleryStyle = GalleryStyle::Cinematic,
        /// Enables the gallery's selection animation and motion effects.
        gallery_animation: bool = true,
        /// Whether Settings has been opened: until then its button in the
        /// launcher glows, so it is found.
        settings_seen: bool = false,
    }
);

section!(
    /// Volume and brightness sliders on the right edge (the left one when
    /// the bar is on the right).
    Osd {
        enabled: bool = true,
        hide_delay: u32 = 2000,
        enable_brightness: bool = true,
        enable_microphone: bool = false,
        /// Each app's volume beside the main one, as Windows' mixer.
        enable_mixer: bool = true,
        /// Where along the edge they come out, and so where resting the
        /// pointer opens them: `top`, `center` or `bottom`.
        position: String = "center".into(),
    }
);

section!(
    /// The control centre beside the user's picture: Wi-Fi, music, sliders,
    /// tiles, the timer and the session buttons.
    Session {
        enabled: bool = true,
        drag_threshold: f32 = 30.0,
        /// `ctrl+alt+delete`-free shortcut for the session menu.
        hotkey: String = "ctrl+alt+end".into(),
    }
);

section!(Services {
    use_twelve_hour_clock: bool = false,
    /// Maximum volume the sliders reach, 1 = 100 %.
    max_volume: f32 = 1.0,
    audio_increment: f32 = 0.05,
    brightness_increment: f32 = 0.1,
    weather_location: String = String::new(),
    use_fahrenheit: bool = false,
});

section!(Paths {
    /// Folder the wallpaper switcher lists; empty means Pictures\Wallpapers.
    wallpaper_dir: String = String::new(),
});

section!(
    /// One widget on the desktop.
    Widget {
        /// `clock`, `music`, `lyrics`, `calendar`, `notes`, `system` or
        /// `claude` (Claude Code's tokens).
        kind: String = "clock".into(),
        /// How it looks; each kind has its own (see `WIDGET_STYLES`).
        style: String = String::new(),
        /// Theme colour it is drawn in: `primary`, `secondary` or `tertiary`.
        color: String = "primary".into(),
        /// Card behind it: `glass` (frosted wallpaper), `solid` or `none`.
        background: String = "glass".into(),
        /// Which screen: 0 is the main one, then the others left to right.
        screen: u32 = 0,
        /// Top-left corner as a fraction of the screen (0–1), so widgets keep
        /// their place when the resolution changes.
        x: f32 = 0.1,
        y: f32 = 0.1,
        /// Size in logical pixels.
        width: f32 = 300.0,
        height: f32 = 160.0,
        /// The text of a `notes` widget.
        text: String = String::new(),
        /// Which kept note a `notes` widget shows (the shell keeps every
        /// note apart from the widgets, in `notes\notes.json`); 0 = none yet.
        note: u64 = 0,
        /// The pieces it shows (see `WIDGET_PARTS`); empty shows its defaults.
        parts: Vec<String> = Vec::new(),
        /// The font of its main text (a clock's time): empty is the
        /// theme's; otherwise one of `WIDGET_FONTS`.
        font: String = String::new(),
        /// Turned in depth, in degrees: positive brings its left side
        /// closer and sends the right side back; 0 is flat.
        tilt: f32 = 0.0,
        /// Turned in depth around the horizontal axis, in degrees: positive
        /// brings its top closer and sends the bottom back. Combines with
        /// `tilt`.
        tilt_y: f32 = 0.0,
        /// Which widgets are drawn over which where they overlap: a higher
        /// layer is in front; equal layers keep the list's order.
        layer: i32 = 0,
        /// How fast a `drip` music widget drips:
        /// `slow`, `normal` or `fast`.
        drip: String = "normal".into(),
        /// Fork ft TonyMorony: which web plugin a `plugin` widget shows
        /// (the folder name under `plugins\` in the data directory).
        plugin: String = String::new(),
        /// Fork ft TonyMorony: which instance of that plugin this widget
        /// is. Each instance keeps its own plugin config
        /// (`plugins\<id>\instancias\<instancia>.json`), so several
        /// *Página web* cards can show different pages. Empty in files
        /// from before ft.4: the shell assigns ids on load, the first
        /// widget of each plugin becoming `principal` (it inherits the
        /// old per-plugin `config.json`).
        #[serde(skip_serializing_if = "String::is_empty")]
        instancia: String = String::new(),
        /// A clock behind what stands out in the wallpaper.
        depth: bool = false,
        /// A clock's date apart from it, to be moved on its own.
        date_free: bool = false,
        /// Where that date is (top-left corner, as a fraction of the
        /// screen); below 0, under the clock.
        date_x: f32 = -1.0,
        date_y: f32 = -1.0,
        /// The size of its letters, in logical pixels.
        date_size: f32 = 22.0,
    }
);

/// How hard the shell works for its looks (`appearance.performance`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Performance {
    /// Fewer frames, shorter animations, no glass blur and no neon frame.
    Max,
    Balanced,
    /// Every effect, at the smoothest rate.
    Visual,
}

impl Appearance {
    /// El modo ligero elegido (`auto` / `ligero` / `completo`);
    /// un valor desconocido cuenta como `auto`.
    #[must_use]
    pub fn light_mode(&self) -> LightMode {
        LightMode::parse(&self.light_mode)
    }

    /// Si el modo ligero está activo ahora (lo fijó la shell tras
    /// detectar el hardware; ver `modo_ligero`). En ligero no hay
    /// cristal ni blur, ni neón, ni animaciones: superficies
    /// sólidas del tema y fotogramas espaciados, sin tocar los
    /// ajustes guardados del usuario.
    #[must_use]
    pub const fn ligero(&self) -> bool {
        self.ligero_efectivo
    }

    #[must_use]
    pub fn performance(&self) -> Performance {
        if self.ligero_efectivo {
            return Performance::Max;
        }
        match self.performance.as_str() {
            "max" => Performance::Max,
            "visual" => Performance::Visual,
            _ => Performance::Balanced,
        }
    }

    /// The animation durations' multiplier, the profile's included: the
    /// performance profile shortens them. En ligero no hay
    /// animaciones: todo aparece en su sitio, sin moverse.
    #[must_use]
    pub fn anim(&self) -> f32 {
        if self.ligero_efectivo {
            return 0.0;
        }
        match self.performance() {
            Performance::Max => self.anim_scale * 0.6,
            _ => self.anim_scale,
        }
    }

    /// Milliseconds between frames of the desktop's moving widgets;
    /// `smooth` for the ones that move every frame (Beautiful lyrics).
    /// En ligero, 10 fotogramas por segundo bastan para lo que aún
    /// se mueve (un reloj, un progreso).
    #[must_use]
    pub fn frame_ms(&self, smooth: bool) -> u32 {
        if self.ligero_efectivo {
            return 100;
        }
        match (self.performance(), smooth) {
            (Performance::Max, true) => 33,
            (Performance::Max, false) => 50,
            (Performance::Balanced, true) | (Performance::Visual, _) => 16,
            (Performance::Balanced, false) => 33,
        }
    }

    /// Whether the neon frame shows (on, and not in the performance
    /// profile).
    #[must_use]
    pub fn neon(&self) -> bool {
        self.neon_frame && self.performance() != Performance::Max
    }

    /// Whether panels are frosted glass (the blurred wallpaper under them);
    /// the performance profile draws them plain.
    #[must_use]
    pub fn glass(&self) -> bool {
        self.performance() != Performance::Max
    }

    /// Si la transparencia de paneles se aplica: en ligero las
    /// superficies son sólidas del tema activo.
    #[must_use]
    pub const fn transparencia_activa(&self) -> bool {
        self.transparency.enabled && !self.ligero_efectivo
    }
}

/// Fonts a widget's main text can use besides the theme's (Windows ships
/// them all).
pub const WIDGET_FONTS: &[&str] = &[
    "Bahnschrift",
    "Segoe UI Variable Display",
    "Cascadia Code",
    "Georgia",
    "Impact",
    "Consolas",
    "Segoe Print",
    "Gabriola",
    "Ink Free",
    // Ships with Norbanner (see `assets/fonts/FaithCollapsing-READ-ME.txt`).
    "Faith Collapsing",
];

/// Styles each widget kind offers, the first being its default.
pub const WIDGET_STYLES: &[(&str, &[&str])] = &[
    (
        "clock",
        &[
            "digital", "analog", "stacked", "flip", "neon", "words", "rings", "dots", "orbit",
            "gradient", "lcd", "outline", "huge", "liquid",
        ],
    ),
    (
        "music",
        &[
            "crystal", "wave", "vinyl", "poster", "pill", "spectrum", "record", "front", "drip",
        ],
    ),
    ("claude", &["summary", "chart"]),
    (
        "lyrics",
        &[
            "beautiful",
            "karaoke",
            "pop",
            "wave",
            "neon",
            "typewriter",
            "lines",
        ],
    ),
    ("calendar", &["month"]),
    ("notes", &["paper", "list", "sticky", "terminal"]),
    ("system", &["rings", "bars"]),
    (
        "visualizer",
        &["bars", "wave", "circle", "fluid", "minimal", "pulse"],
    ),
    // Fork ft TonyMorony: web plugins (HTML/JS in a WebView2 card).
    ("plugin", &["web"]),
];

/// Pieces each widget kind can show or hide, and whether each shows by
/// default.
pub const WIDGET_PARTS: &[(&str, &[(&str, bool)])] = &[
    ("clock", &[("date", true), ("seconds", false)]),
    (
        "music",
        &[
            ("cover", true),
            ("title", true),
            ("artist", true),
            ("progress", true),
            ("time", true),
            ("controls", true),
        ],
    ),
    ("lyrics", &[("title", true)]),
];

impl Widget {
    /// Whether it goes behind the wallpaper's subject.
    #[must_use]
    pub fn in_depth(&self) -> bool {
        self.depth && self.kind == "clock"
    }

    /// Whether its date goes on its own.
    #[must_use]
    pub fn free_date(&self) -> bool {
        self.date_free && self.kind == "clock" && self.shows("date")
    }

    /// Whether it shows `part` (its own choice, or the kind's default).
    #[must_use]
    pub fn shows(&self, part: &str) -> bool {
        if self.parts.is_empty() {
            WIDGET_PARTS
                .iter()
                .find(|(kind, _)| *kind == self.kind)
                .and_then(|(_, parts)| parts.iter().find(|(p, _)| *p == part))
                .is_some_and(|(_, on)| *on)
        } else {
            self.parts.iter().any(|p| p == part)
        }
    }

    /// Shows or hides `part`, starting from the defaults.
    pub fn set_part(&mut self, part: &str, on: bool) {
        if self.parts.is_empty() {
            self.parts = WIDGET_PARTS
                .iter()
                .find(|(kind, _)| *kind == self.kind)
                .map(|(_, parts)| {
                    parts
                        .iter()
                        .filter(|(_, on)| *on)
                        .map(|(p, _)| (*p).to_string())
                        .collect()
                })
                .unwrap_or_default();
        }
        self.parts.retain(|p| p != part);
        if on {
            self.parts.push(part.to_string());
        }
        // Nothing left: a marker keeps "all hidden" from meaning defaults.
        if self.parts.is_empty() {
            self.parts.push("none".into());
        }
    }
}

/// Smallest size of each widget kind, in logical pixels.
#[must_use]
pub fn widget_min_size(kind: &str, style: &str) -> (f32, f32) {
    // Each style needs its own room: below it, its parts would overlap.
    match (kind, style) {
        ("clock", "analog") => (170.0, 170.0),
        ("clock", "stacked") => (160.0, 210.0),
        ("clock", "flip") => (250.0, 120.0),
        ("clock", "words") => (230.0, 220.0),
        ("clock", "rings") => (240.0, 140.0),
        ("clock", "orbit") => (180.0, 180.0),
        ("clock", "dots") => (250.0, 110.0),
        ("clock", _) => (230.0, 120.0),
        ("music", "wave") => (360.0, 160.0),
        ("music", "vinyl") => (400.0, 170.0),
        ("music", "poster") => (230.0, 320.0),
        ("music", "pill") => (280.0, 76.0),
        ("music", "spectrum") => (360.0, 150.0),
        ("music", "record") => (400.0, 170.0),
        ("music", "front") => (220.0, 320.0),
        ("music", "drip") => (240.0, 380.0),
        ("music", _) => (330.0, 150.0),
        ("lyrics", "lines") => (300.0, 140.0),
        ("lyrics", "beautiful") => (320.0, 200.0),
        ("lyrics", _) => (280.0, 100.0),
        ("calendar", _) => (240.0, 240.0),
        ("notes", "sticky") => (180.0, 180.0),
        ("notes", "terminal") => (220.0, 140.0),
        ("notes", _) => (190.0, 150.0),
        ("system", "bars") => (250.0, 160.0),
        ("system", _) => (270.0, 130.0),
        ("claude", "chart") => (270.0, 220.0),
        ("claude", _) => (270.0, 170.0),
        ("visualizer", "circle" | "pulse") => (150.0, 150.0),
        ("visualizer", _) => (160.0, 70.0),
        ("plugin", _) => (200.0, 140.0),
        _ => (120.0, 80.0),
    }
}

/// The size each style is designed at, in logical pixels: a widget takes it
/// when added or when its style changes (the user may resize it after).
#[must_use]
pub fn widget_size(kind: &str, style: &str) -> (f32, f32) {
    match (kind, style) {
        ("clock", "analog") => (240.0, 240.0),
        ("clock", "stacked") => (220.0, 300.0),
        ("clock", "flip") => (380.0, 180.0),
        ("clock", "neon") => (360.0, 170.0),
        ("clock", "words") => (300.0, 290.0),
        ("clock", "rings") => (340.0, 200.0),
        ("clock", "dots") => (380.0, 160.0),
        ("clock", "orbit") => (260.0, 260.0),
        ("clock", "gradient") => (380.0, 190.0),
        ("clock", "lcd") => (340.0, 150.0),
        ("clock", "outline") => (380.0, 190.0),
        ("clock", "huge") => (680.0, 300.0),
        ("clock", "liquid") => (460.0, 220.0),
        ("clock", _) => (340.0, 160.0),
        ("music", "wave") => (420.0, 180.0),
        ("music", "vinyl") => (480.0, 200.0),
        ("music", "poster") => (260.0, 380.0),
        ("music", "pill") => (360.0, 84.0),
        ("music", "spectrum") => (420.0, 170.0),
        ("music", "record") => (480.0, 200.0),
        ("music", "front") => (260.0, 380.0),
        ("music", "drip") => (300.0, 540.0),
        ("music", _) => (380.0, 180.0),
        ("lyrics", "lines") => (480.0, 180.0),
        ("lyrics", "beautiful") => (520.0, 320.0),
        ("lyrics", _) => (480.0, 130.0),
        ("calendar", _) => (280.0, 280.0),
        ("notes", "sticky") => (240.0, 240.0),
        ("notes", "terminal") => (320.0, 200.0),
        ("notes", _) => (260.0, 220.0),
        ("system", "bars") => (300.0, 180.0),
        ("system", _) => (330.0, 150.0),
        ("claude", "chart") => (330.0, 230.0),
        ("claude", _) => (330.0, 180.0),
        ("visualizer", "circle" | "pulse") => (240.0, 240.0),
        ("visualizer", "minimal") => (220.0, 100.0),
        ("visualizer", _) => (380.0, 160.0),
        ("plugin", _) => (360.0, 280.0),
        _ => (240.0, 160.0),
    }
}

fn plugin_widget(plugin: &str, x: f32, y: f32, width: f32, height: f32) -> Widget {
    Widget {
        kind: "plugin".into(),
        style: "web".into(),
        plugin: plugin.into(),
        instancia: "principal".into(),
        x,
        y,
        width,
        height,
        ..Widget::default()
    }
}

fn widget(kind: &str, x: f32, y: f32, width: f32, height: f32) -> Widget {
    Widget {
        kind: kind.into(),
        x,
        y,
        width,
        height,
        ..Widget::default()
    }
}

section!(
    /// A category box on the desktop, as the user left it.
    FenceSetting {
        /// Top-left corner as a fraction of the screen; below 0 the shell
        /// places it.
        x: f32 = -1.0,
        y: f32 = -1.0,
        /// Columns of icons; 0 picks them from how many there are.
        columns: u32 = 0,
        /// Only the title shows.
        collapsed: bool = false,
        /// Kept where it is: no dragging.
        locked: bool = false,
        /// Rows of icons shown before it scrolls; 0 fits the content.
        rows: u32 = 0,
        /// What its surface looks like: `glass`, `liquid`, `solid` or `none`.
        background: String = "glass".into(),
        /// Rolls up to its title unless the pointer is over it.
        auto_hide: bool = false,
        /// 0.7.9: how its icons flow: `vertical` (the box as
        /// always, a column that grows down) or `horizontal`
        /// (a row that grows wide). Per category.
        orientation: String = "vertical".into(),
        /// 0.7.9: which way an auto-hide box expands from its
        /// tab: `down` (as always), `up`, `left` or `right`.
        /// Per category, next to `orientation`.
        expand: String = "down".into(),
    }
);

section!(
    /// A saved arrangement of the desktop, applied from Settings.
    DesktopTheme {
        name: String = String::new(),
        widgets: Vec<Widget> = Vec::new(),
        arrange: String = "free".into(),
        hover_effect: String = "lift".into(),
    }
);

section!(
    /// Norbanner's own desktop: widgets over the wallpaper, behind windows.
    Desktop {
        /// Norbanner's own desktop in place of Windows': the wallpaper, the
        /// Desktop folder's icons and widgets.
        enabled: bool = true,
        /// Draw the wallpaper behind the desktop. Off, the real one shows
        /// through (Wallpaper Engine's included).
        wallpaper: bool = true,
        /// Take the colours and the glass from the screen itself, so they
        /// match what a wallpaper program draws; off, from the wallpaper
        /// file (cheaper, but only as faithful as its preview).
        sample_screen: bool = true,
        /// Show the Desktop folder's files and shortcuts.
        icons: bool = true,
        /// Desktop icon size preset: `small`, `medium`, `large` or `custom`.
        icon_size: String = "medium".into(),
        /// Custom desktop icon size, in logical pixels (16–64).
        custom_icon_size: u32 = 46,
        /// What an icon does under the pointer: `lift`, `glow`, `tile` or
        /// `none`.
        hover_effect: String = "lift".into(),
        /// Folders drawn in the theme's colours instead of Windows' yellow.
        themed_folders: bool = true,
        /// Those folders as panes of glass: the wallpaper, blurred, shows
        /// through them.
        glass_folders: bool = true,
        /// Where each desktop item sits: its id (path, lowercase) and its
        /// cell (column, row). Unknown items fill the first free cells; at
        /// first the layout comes from Windows' desktop.
        icon_cells: std::collections::BTreeMap<String, [u32; 2]> = std::collections::BTreeMap::new(),
        /// How icons are laid out: `free` (where the user puts them) or
        /// `categories` (grouped in a box per category, placed by the shell).
        arrange: String = "free".into(),
        /// Categories the user gave items (id, lowercase → category key),
        /// over the ones guessed from their names.
        icon_categories: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new(),
        /// Each category box's place, columns and state, by category key.
        fences: std::collections::BTreeMap<String, FenceSetting> = std::collections::BTreeMap::new(),
        /// Fork ft TonyMorony: names the user gave the category groups
        /// (category key → name), over the built-in labels. Renaming a
        /// group in the launcher or on the desktop writes here; an empty
        /// name removes the entry and the built-in label returns.
        #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        group_names: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new(),
        /// An animated wallpaper behind the icons and widgets: a GIF or a
        /// video file. Empty: Windows' wallpaper shows. Wallpaper Engine,
        /// while it runs, always comes first.
        #[serde(skip_serializing_if = "String::is_empty")]
        live_wallpaper: String = String::new(),
        /// Arrangements the user saved as themes.
        themes: Vec<DesktopTheme> = Vec::new(),
        /// The widgets of each arrangement of screens (keyed by their sizes,
        /// main screen first: `1536x864+1920x1080`), so the laptop alone
        /// and the laptop with a monitor each keep their own desk.
        layouts: std::collections::BTreeMap<String, Vec<Widget>> = std::collections::BTreeMap::new(),
        /// Widgets may be dropped on or against each other; off, one let go
        /// on another moves to the nearest free place.
        overlap: bool = false,
        /// The arrangement `widgets` belongs to.
        layout_key: String = String::new(),
        widgets: Vec<Widget> = vec![
            widget("clock", 0.68, 0.05, 420.0, 180.0),
            plugin_widget("pagina-web", 0.68, 0.53, 420.0, 400.0),
        ],
    }
);

impl FenceSetting {
    /// 0.7.9: si la categoría fluye en horizontal (fila que
    /// crece a lo ancho); cualquier otro valor es vertical.
    #[must_use]
    pub fn horizontal(&self) -> bool {
        self.orientation == "horizontal"
    }

    /// 0.7.9: hacia qué lado se expande al pasar el ratón
    /// (`down` si el valor no es uno de los cuatro).
    #[must_use]
    pub fn expand_dir(&self) -> &str {
        match self.expand.as_str() {
            "up" | "left" | "right" => self.expand.as_str(),
            _ => "down",
        }
    }
}

impl Desktop {
    /// The desktop icon image size selected by the user, in logical pixels.
    #[must_use]
    pub fn icon_size_px(&self) -> u32 {
        match self.icon_size.as_str() {
            "small" => 32,
            "large" => 64,
            "custom" => self.custom_icon_size,
            _ => 46,
        }
    }
}

section!(
    /// Novanner 0.3.0: FPS overlay (ETW session in the elevated helper,
    /// drawn by the shell). Off by default; never auto-started.
    FpsOverlay {
        enabled: bool = false,
        /// Corner: "top-left" | "top-right" | "bottom-left" | "bottom-right".
        corner: String = "top-left".into(),
        /// Offset from the corner, logical pixels.
        offset_x: f32 = 16.0,
        offset_y: f32 = 16.0,
        /// Font size, logical pixels.
        size: f32 = 20.0,
        /// `#rrggbb`.
        color: String = "#00BFFF".into(),
        /// 0.2–1.0.
        opacity: f32 = 0.95,
        /// "foreground" (the focused app) or an exe name to follow.
        target: String = "foreground".into(),
        /// Show/hide hotkey, e.g. "ctrl+alt+f"; empty = none.
        hotkey: String = "ctrl+alt+f".into(),
        show_frame_time: bool = true,
        show_low1: bool = true,
    }
);

/// `glow` acepta número (radio en px) o booleano de clientes viejos
/// (`true` = halo de 6 px), para que un JSON ajeno no tumbe la config.
fn de_glow<'de, D>(deserializer: D) -> Result<f32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Glow {
        Px(f32),
        On(bool),
    }
    Ok(match Glow::deserialize(deserializer)? {
        Glow::Px(px) => px,
        Glow::On(true) => 6.0,
        Glow::On(false) => 0.0,
    })
}

/// Novanner 0.6.0: un punto de ancla de una capa `path` (Bézier
/// cúbico). Todo en coordenadas locales absolutas de la capa, como
/// el lienzo SVG (`C out, in, ancla`): `x`/`y` el ancla y
/// `in_x`/`in_y`, `out_x`/`out_y` los tiradores de entrada y
/// salida; sin curva en un lado = tirador igual al ancla. Campos
/// ausentes = 0.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CrosshairPoint {
    pub x: f32,
    pub y: f32,
    pub in_x: f32,
    pub in_y: f32,
    pub out_x: f32,
    pub out_y: f32,
}

section!(
    /// Novanner 0.4.0: una capa del diseñador de miras. Origen en el
    /// centro de la mira, píxeles lógicos; `rotation` en grados horario.
    /// `kind`: line|rect|triangle|chevron|arc|circle|dot|tshape|text|image|path.
    /// En `arc`, `gap` es el barrido en grados (90 si es 0). En `path`
    /// (0.6.0) la forma vive en `points`; `closed` une el último punto
    /// con el primero con curva y `filled` rellena con `color` (como
    /// SVG, el relleno cierra implícito aunque `closed` sea false);
    /// el trazo es `outline_color` con grosor `thickness` centrado.
    /// `locked` es solo del editor (no se puede mover ni borrar).
    CrosshairLayer {
        id: String = String::new(),
        name: String = String::new(),
        kind: String = "line".into(),
        visible: bool = true,
        x: f32 = 0.0,
        y: f32 = 0.0,
        rotation: f32 = 0.0,
        scale: f32 = 1.0,
        opacity: f32 = 1.0,
        /// `#rrggbb`.
        color: String = "#00FF66".into(),
        /// `#rrggbb`.
        outline_color: String = "#000000".into(),
        outline_width: f32 = 1.0,
        /// Radio del halo translúcido en px; 0 = sin halo.
        #[serde(deserialize_with = "de_glow")]
        glow: f32 = 0.0,
        width: f32 = 16.0,
        height: f32 = 16.0,
        thickness: f32 = 2.0,
        gap: f32 = 4.0,
        text: String = String::new(),
        font_size: f32 = 24.0,
        asset_name: String = String::new(),
        /// Data URL `data:image/png|gif;base64,…` (solo capas image).
        asset_data: String = String::new(),
        /// Novanner 0.6.0: capa bloqueada en el editor.
        locked: bool = false,
        /// Solo `path`: cierra la curva del último punto al primero.
        closed: bool = false,
        /// Solo `path`: rellena la forma con `color`.
        filled: bool = true,
        /// Solo `path`: anclas Bézier (máx. 128 al sanitizar).
        points: Vec<CrosshairPoint> = Vec::new(),
    }
);

section!(
    /// Un diseño de mira por capas; también es la forma de un preset
    /// del usuario en `crosshair.presets`.
    CrosshairDesign {
        id: String = String::new(),
        name: String = String::new(),
        layers: Vec<CrosshairLayer> = Vec::new(),
    }
);

section!(
    /// Animación de la mira al clic: expansión breve al pulsar el botón.
    CrosshairAnimation {
        enabled: bool = false,
        /// "left" | "right" | "middle".
        button: String = "left".into(),
        /// Píxeles que se expande la mira en el pico (0–40).
        expand: f32 = 6.0,
        /// Sube y baja (y se repite mientras se mantiene el botón).
        pulse: bool = false,
        duration_ms: u32 = 160,
    }
);

section!(
    /// Preset automático para un ejecutable en primer plano.
    CrosshairPerGame {
        /// Nombre del ejecutable, p. ej. "valorant.exe".
        exe: String = String::new(),
        preset_id: String = String::new(),
    }
);

section!(
    /// Novanner 0.3.0: crosshair overlay drawn by the shell (GDI,
    /// click-through, no focus). Off by default. Los campos legacy
    /// (style/color/size/…) se conservan: alimentan la migración a
    /// capas y siguen siendo el estilo simple.
    Crosshair {
        enabled: bool = false,
        /// "dot" | "cross" | "circle".
        style: String = "cross".into(),
        /// `#rrggbb`.
        color: String = "#00FF66".into(),
        /// Overall size 6–128 logical pixels.
        size: f32 = 24.0,
        /// Line thickness 1–8.
        thickness: f32 = 2.0,
        /// Centre gap 0–24 (cross style).
        gap: f32 = 4.0,
        /// 0.2–1.0.
        opacity: f32 = 0.9,
        outline: bool = true,
        offset_x: f32 = 0.0,
        offset_y: f32 = 0.0,
        /// Only over a fullscreen app; hidden over the desktop.
        fullscreen_only: bool = true,
        /// Show/hide hotkey, e.g. "ctrl+alt+c"; empty = none.
        hotkey: String = "ctrl+alt+c".into(),
        /// Novanner 0.4.0: diseño por capas activo (el que se edita).
        design: CrosshairDesign = CrosshairDesign::default(),
        /// Presets guardados por el usuario (los integrados viven en
        /// norbanner-core, ids `builtin-*`).
        presets: Vec<CrosshairDesign> = Vec::new(),
        /// Preset activo: `builtin-*`, id de `presets`, "legacy" (el
        /// estilo simple anterior) o el id del diseño editado.
        active_preset_id: String = String::new(),
        /// Tecla para ciclar presets; vacía = ninguna.
        cycle_hotkey: String = "ctrl+alt+shift+c".into(),
        animation: CrosshairAnimation = CrosshairAnimation::default(),
        per_game: Vec<CrosshairPerGame> = Vec::new(),
    }
);

/// Subpestañas de Rendimiento/Gaming, en el orden del Bear original
/// (Resumen … Ajustes al final). La última abierta se recuerda en
/// `gaming.lastTab` si `gaming.rememberTab` está activo.
pub const GAMING_TABS: &[&str] = &[
    "resumen",
    "optimizar",
    "juegos",
    "fps",
    "mira",
    "red",
    "limpieza",
    "memoria",
    "inicio",
    "procesos",
    "mipc",
    "restaurar",
    "ajustes",
];

section!(
    /// Rendimiento/Gaming overlays (Novanner).
    Gaming {
        fps: FpsOverlay = FpsOverlay::default(),
        crosshair: Crosshair = Crosshair::default(),
        /// Última subpestaña de Rendimiento/Gaming abierta (una de
        /// `GAMING_TABS`); cualquier otro valor vuelve a "resumen".
        last_tab: String = "resumen".into(),
        /// Recordar la última subpestaña entre visitas a Configuración.
        remember_tab: bool = true,
    }
);

/// Subpestañas de Rendimiento (0.7.5), mismo estilo que Gaming.
pub const RENDIMIENTO_TABS: &[&str] = &["general", "reemplaza", "nova", "ram", "debloat"];

/// Novanner 0.7.7: subpestañas de las secciones largas de
/// Configuración, mismo estilo/componente que Gaming/Rendimiento.
/// La última abierta de cada sección se recuerda en `settingsTabs`
/// (sección → subpestaña); una sección o subpestaña desconocida se
/// descarta al cargar. Las secciones cortas (Sonido, General,
/// Plugins, Desinstalar, Acerca de) no llevan subpestañas.
pub const SETTINGS_TABS: &[(&str, &[&str])] = &[
    ("wallpaper", &["galeria", "animado", "estilo"]),
    ("style", &["color", "cristal", "fuentes", "escala"]),
    ("look", &["marco", "neon", "animaciones"]),
    ("desktop", &["escritorio", "temas", "menu"]),
    (
        "bar",
        &["posicion", "elementos", "estado", "escritorios", "reloj"],
    ),
    ("panels", &["sesion", "panel", "musica", "lanzador"]),
    ("shortcuts", &["principales", "comandos"]),
];

section!(
    /// Where the Settings window was when it closed (physical pixels),
    /// so it reopens there, on the same monitor. `width`/`height` 0 =
    /// never saved; the window then opens centred at its default size.
    SettingsWindow {
        x: i32 = 0,
        y: i32 = 0,
        width: i32 = 0,
        height: i32 = 0,
        maximized: bool = false,
    }
);

/// Keeps a restored window reachable: if at least a grabbable strip of
/// it (120×40) intersects some monitor, its position stands; otherwise
/// (that monitor is gone, or the saved spot is off-screen) it moves to
/// the first monitor's top-left with a small margin. Monitors are
/// `(x, y, width, height)` in physical pixels. Pure, so it is tested
/// without a desktop.
pub fn clamp_window_to_monitors(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    monitors: &[(i32, i32, i32, i32)],
) -> (i32, i32) {
    let reachable = monitors.iter().any(|&(mx, my, mw, mh)| {
        let visible_w = (x + width).min(mx + mw) - x.max(mx);
        let visible_h = (y + height.min(40)).min(my + mh) - y.max(my);
        visible_w >= 120 && visible_h >= 40
    });
    if reachable {
        return (x, y);
    }
    match monitors.first() {
        Some(&(mx, my, _, _)) => (mx + 40, my + 40),
        None => (x, y),
    }
}

section!(
    /// The whole configuration.
    Config {
        version: u32 = CURRENT_VERSION,
        appearance: Appearance = Appearance::default(),
        theme: ThemeConfig = ThemeConfig::default(),
        general: General = General::default(),
        border: Border = Border::default(),
        bar: Bar = Bar::default(),
        dashboard: Dashboard = Dashboard::default(),
        launcher: Launcher = Launcher::default(),
        osd: Osd = Osd::default(),
        session: Session = Session::default(),
        services: Services = Services::default(),
        paths: Paths = Paths::default(),
        desktop: Desktop = Desktop::default(),
        gaming: Gaming = Gaming::default(),
        /// Novanner 0.7.5: última subpestaña de Rendimiento abierta
        /// (general/reemplaza/nova/ram/debloat); otro valor -> general.
        rendimiento_last_tab: String = "general".into(),
        settings_window: SettingsWindow = SettingsWindow::default(),
        /// Fork ft TonyMorony: plugin ids switched off in Settings →
        /// Plugins. Their widgets stay placed but do not render.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        plugins_desactivados: Vec<String> = Vec::new(),
        /// Novanner 0.7.7: entradas del menú contextual propio
        /// apagadas en Configuración › Escritorio › Menú contextual
        /// (ids de `menu_contextual::GRUPOS`). Vacío o ausente =
        /// todo visible, como siempre.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        menu_ocultas: Vec<String> = Vec::new(),
        /// Novanner 0.7.7: última subpestaña abierta de cada sección
        /// larga de Configuración (ver `SETTINGS_TABS`).
        #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        settings_tabs: std::collections::BTreeMap<String, String> =
            std::collections::BTreeMap::new(),
    }
);

/// Clamp que además domestica NaN/infinitos (un JSON editado a mano o un
/// cliente con un bug no debe propagar NaN al render).
fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

fn bounded_text(text: &str, max_chars: usize) -> String {
    text.trim().chars().take(max_chars).collect()
}

/// `#rrggbb` válido (con o sin `#`, se normaliza con `#`); si no, el
/// color por defecto de ese campo.
fn sane_color(text: &str, fallback: &str) -> String {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        format!("#{hex}")
    } else {
        fallback.to_string()
    }
}

/// Data URL de imagen aceptable: PNG o GIF en base64, acotado a
/// ~2.8 M caracteres (≈2 MB binarios). Cualquier otra cosa se vacía:
/// ni SVG (script), ni URLs remotas, ni base64 roto.
fn sane_asset_data(text: &str) -> String {
    const MAX_CHARS: usize = 2_800_000;
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    let Some(payload) = text
        .strip_prefix("data:image/png;base64,")
        .or_else(|| text.strip_prefix("data:image/gif;base64,"))
    else {
        return String::new();
    };
    if text.len() > MAX_CHARS || payload.is_empty() || payload.len() % 4 != 0 {
        return String::new();
    }
    let padding = payload.bytes().rev().take_while(|b| *b == b'=').count();
    let body_ok = padding <= 2
        && payload[..payload.len() - padding]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/');
    if body_ok {
        text.to_string()
    } else {
        String::new()
    }
}

const CROSSHAIR_KINDS: &[&str] = &[
    "line", "rect", "triangle", "chevron", "arc", "circle", "dot", "tshape", "text", "image",
    "path",
];

fn sanitize_crosshair_layer(layer: &mut CrosshairLayer, index: usize) {
    layer.id = bounded_text(&layer.id, 64);
    if layer.id.is_empty() {
        layer.id = format!("capa-{}", index + 1);
    }
    layer.name = bounded_text(&layer.name, 80);
    if layer.name.is_empty() {
        layer.name = format!("Capa {}", index + 1);
    }
    layer.kind = layer.kind.trim().to_lowercase();
    if !CROSSHAIR_KINDS.contains(&layer.kind.as_str()) {
        layer.kind = "line".into();
    }
    layer.x = clamp_finite(layer.x, -512.0, 512.0, 0.0);
    layer.y = clamp_finite(layer.y, -512.0, 512.0, 0.0);
    layer.rotation = if layer.rotation.is_finite() {
        layer.rotation.rem_euclid(360.0)
    } else {
        0.0
    };
    layer.scale = clamp_finite(layer.scale, 0.1, 8.0, 1.0);
    layer.opacity = clamp_finite(layer.opacity, 0.0, 1.0, 1.0);
    layer.color = sane_color(&layer.color, "#00FF66");
    layer.outline_color = sane_color(&layer.outline_color, "#000000");
    layer.outline_width = clamp_finite(layer.outline_width, 0.0, 16.0, 1.0);
    layer.glow = clamp_finite(layer.glow, 0.0, 32.0, 0.0);
    layer.width = clamp_finite(layer.width, 0.0, 512.0, 16.0);
    layer.height = clamp_finite(layer.height, 0.0, 512.0, 16.0);
    layer.thickness = clamp_finite(layer.thickness, 0.0, 64.0, 2.0);
    layer.gap = clamp_finite(layer.gap, 0.0, 350.0, 4.0);
    layer.text = layer
        .text
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    layer.font_size = clamp_finite(layer.font_size, 6.0, 128.0, 24.0);
    // Solo el nombre, nunca una ruta: el asset vive en assetData.
    layer.asset_name = bounded_text(
        layer
            .asset_name
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or_default(),
        128,
    );
    layer.asset_data = sane_asset_data(&layer.asset_data);
    // Puntos Bézier: solo viven en capas `path` (en cualquier otro
    // tipo se limpian para no arrastrar geometría muerta en el JSON).
    // Un `path` con menos de 2 puntos se conserva tal cual (el editor
    // puede estar a mitad de dibujarlo); simplemente no se dibuja.
    if layer.kind == "path" {
        layer.points.truncate(128);
        for point in &mut layer.points {
            for coord in [
                &mut point.x,
                &mut point.y,
                &mut point.in_x,
                &mut point.in_y,
                &mut point.out_x,
                &mut point.out_y,
            ] {
                *coord = clamp_finite(*coord, -512.0, 512.0, 0.0);
            }
        }
    } else {
        layer.points.clear();
    }
}

fn sanitize_crosshair_design(design: &mut CrosshairDesign) {
    design.id = bounded_text(&design.id, 64);
    design.name = bounded_text(&design.name, 80);
    design.layers.truncate(64);
    let mut seen: Vec<String> = Vec::new();
    for (index, layer) in design.layers.iter_mut().enumerate() {
        sanitize_crosshair_layer(layer, index);
        if seen.contains(&layer.id) {
            let mut suffix = 2;
            while seen.contains(&format!("{}-{suffix}", layer.id)) {
                suffix += 1;
            }
            layer.id = format!("{}-{suffix}", layer.id);
        }
        seen.push(layer.id.clone());
    }
}

/// Capas equivalentes al estilo legacy (cross/dot/circle), para migrar
/// configs anteriores al diseñador sin cambiar lo que se ve. La
/// opacidad legacy pasa a las capas (el render por capas no vuelve a
/// multiplicarla).
fn legacy_crosshair_layers(cross: &Crosshair) -> Vec<CrosshairLayer> {
    let base = CrosshairLayer {
        color: cross.color.clone(),
        opacity: cross.opacity,
        outline_width: if cross.outline { 1.0 } else { 0.0 },
        thickness: cross.thickness,
        ..CrosshairLayer::default()
    };
    match cross.style.as_str() {
        "dot" => vec![CrosshairLayer {
            id: "punto".into(),
            name: "Punto".into(),
            kind: "dot".into(),
            width: cross.size,
            height: cross.size,
            ..base
        }],
        "circle" => vec![CrosshairLayer {
            id: "circulo".into(),
            name: "Círculo".into(),
            kind: "circle".into(),
            width: cross.size,
            height: cross.size,
            ..base
        }],
        _ => {
            let length = (cross.size / 2.0 - cross.gap).max(1.0);
            (0..4)
                .map(|i| CrosshairLayer {
                    id: format!("brazo-{}", i + 1),
                    name: format!("Brazo {}", i + 1),
                    kind: "line".into(),
                    rotation: 90.0 * i as f32,
                    width: length,
                    height: cross.thickness,
                    gap: cross.gap,
                    ..base.clone()
                })
                .collect()
        }
    }
}

impl Config {
    /// Si el cristal líquido se dibuja de verdad: encendido en el
    /// tema y fuera del modo ligero (en ligero, superficies
    /// sólidas; el ajuste del tema no se toca).
    #[must_use]
    pub const fn liquid_glass_activo(&self) -> bool {
        self.theme.liquid_glass && !self.appearance.ligero()
    }

    /// Whether the bar shows the keyboard language, and so the shell (not
    /// Windows) answers Win+Space.
    #[must_use]
    pub fn keyboard_switcher(&self) -> bool {
        self.bar
            .status_icons
            .iter()
            .any(|e| e.id == "kbLayout" && e.enabled)
    }

    /// Clamps values the shell cannot draw sensibly.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        // 0.7.4: el plugin incluido AgrupacionIA se retiró (pedido de
        // Tony). Sus tarjetas se quitan de la config al cargar — en el
        // escritorio actual, en cada layout por pantallas y en los
        // temas guardados — sin tocar ningún otro widget ni config.
        // La app AgrupacionIA standalone no se toca: esto solo filtra
        // tarjetas `plugin` con ese id exacto.
        fn sin_agrupacionia(widgets: &mut Vec<Widget>) {
            widgets.retain(|w| {
                !(w.kind == "plugin" && w.plugin.eq_ignore_ascii_case("agrupacionia"))
            });
        }
        sin_agrupacionia(&mut self.desktop.widgets);
        for layout in self.desktop.layouts.values_mut() {
            sin_agrupacionia(layout);
        }
        for theme in &mut self.desktop.themes {
            sin_agrupacionia(&mut theme.widgets);
        }
        let b = &mut self.border;
        b.thickness = b.thickness.clamp(2.0, 60.0);
        b.rounding = b.rounding.clamp(0.0, 80.0);
        b.smoothing = b.smoothing.clamp(0.0, 80.0);
        let a = &mut self.appearance;
        a.anim_scale = a.anim_scale.clamp(0.0, 5.0);
        a.neon_speed = a.neon_speed.clamp(0.25, 4.0);
        a.neon_width = a.neon_width.clamp(0.25, 4.0);
        a.neon_height = a.neon_height.clamp(0.25, 4.0);
        a.neon_expand = a.neon_expand.clamp(0.0, 3.0);
        a.neon_intensity = a.neon_intensity.clamp(0.2, 2.0);
        for scale in [
            &mut a.rounding,
            &mut a.spacing,
            &mut a.padding,
            &mut a.font.size,
        ] {
            scale.scale = scale.scale.clamp(0.25, 4.0);
        }
        a.transparency.base = a.transparency.base.clamp(0.0, 1.0);
        a.transparency.layers = a.transparency.layers.clamp(0.0, 1.0);
        // 0.7.6: el modo ligero solo admite sus tres valores; lo
        // demás (o un campo ausente en config vieja) es Auto. El
        // efectivo nunca viene del archivo.
        a.light_mode = a.light_mode().as_str().to_string();
        a.ligero_efectivo = false;
        self.bar.workspaces.shown = self.bar.workspaces.shown.clamp(1, 20);
        if !matches!(
            self.bar.window_preview.as_str(),
            "ambas" | "texto" | "miniatura"
        ) {
            self.bar.window_preview = "ambas".into();
        }
        let fps = &mut self.gaming.fps;
        if !matches!(
            fps.corner.as_str(),
            "top-left" | "top-right" | "bottom-left" | "bottom-right"
        ) {
            fps.corner = "top-left".into();
        }
        fps.offset_x = fps.offset_x.clamp(0.0, 2000.0);
        fps.offset_y = fps.offset_y.clamp(0.0, 2000.0);
        fps.size = fps.size.clamp(10.0, 72.0);
        fps.opacity = fps.opacity.clamp(0.2, 1.0);
        let cross = &mut self.gaming.crosshair;
        if !matches!(cross.style.as_str(), "dot" | "cross" | "circle") {
            cross.style = "cross".into();
        }
        cross.color = sane_color(&cross.color, "#00FF66");
        cross.size = clamp_finite(cross.size, 6.0, 128.0, 24.0);
        cross.thickness = clamp_finite(cross.thickness, 1.0, 8.0, 2.0);
        cross.gap = clamp_finite(cross.gap, 0.0, 24.0, 4.0);
        cross.opacity = clamp_finite(cross.opacity, 0.2, 1.0, 0.9);
        cross.offset_x = clamp_finite(cross.offset_x, -200.0, 200.0, 0.0);
        cross.offset_y = clamp_finite(cross.offset_y, -200.0, 200.0, 0.0);
        cross.hotkey = bounded_text(&cross.hotkey, 64);
        cross.cycle_hotkey = bounded_text(&cross.cycle_hotkey, 64);
        cross.active_preset_id = bounded_text(&cross.active_preset_id, 64);
        // Animación al clic.
        cross.animation.button = cross.animation.button.trim().to_lowercase();
        if !matches!(cross.animation.button.as_str(), "left" | "right" | "middle") {
            cross.animation.button = "left".into();
        }
        cross.animation.expand = clamp_finite(cross.animation.expand, 0.0, 40.0, 6.0);
        cross.animation.duration_ms = cross.animation.duration_ms.clamp(16, 2000);
        // Presets del usuario: acotados, sin ids vacíos ni repetidos.
        cross.presets.truncate(64);
        let mut preset_ids: Vec<String> = Vec::new();
        cross.presets.retain_mut(|preset| {
            sanitize_crosshair_design(preset);
            if preset.id.is_empty() || preset_ids.contains(&preset.id) {
                return false;
            }
            preset_ids.push(preset.id.clone());
            true
        });
        // Mira por juego: acotada, exe sin carpeta, sin repetidos.
        cross.per_game.truncate(32);
        let mut game_exes: Vec<String> = Vec::new();
        cross.per_game.retain_mut(|entry| {
            entry.exe = bounded_text(
                entry.exe.rsplit(['\\', '/']).next().unwrap_or_default(),
                128,
            );
            entry.preset_id = bounded_text(&entry.preset_id, 64);
            let key = entry.exe.to_lowercase();
            if entry.exe.is_empty() || entry.preset_id.is_empty() || game_exes.contains(&key) {
                return false;
            }
            game_exes.push(key);
            true
        });
        // Diseño por capas; si viene vacío (config anterior al
        // diseñador) se deriva del estilo legacy, sin cambiar la mira.
        if cross.design.layers.is_empty() {
            cross.design.layers = legacy_crosshair_layers(cross);
            if cross.design.id.is_empty() {
                cross.design.id = "design-legacy".into();
            }
            if cross.design.name.is_empty() {
                cross.design.name = "Mira clásica (migrada)".into();
            }
        }
        sanitize_crosshair_design(&mut cross.design);
        if cross.active_preset_id.is_empty() {
            cross.active_preset_id = "legacy".into();
        }
        if !GAMING_TABS.contains(&self.gaming.last_tab.as_str()) {
            self.gaming.last_tab = "resumen".into();
        }
        if !RENDIMIENTO_TABS.contains(&self.rendimiento_last_tab.as_str()) {
            self.rendimiento_last_tab = "general".into();
        }
        // 0.7.7: menú contextual configurable y subpestañas de
        // Configuración: solo ids conocidos, sin repetidos.
        self.menu_ocultas = menu_contextual::sanitizar(&self.menu_ocultas);
        // 0.7.9: orientación por categoría, solo sus dos valores;
        // lo demás (o config vieja sin el campo) es vertical, el
        // layout de siempre.
        for fence in self.desktop.fences.values_mut() {
            if fence.orientation != "horizontal" {
                fence.orientation = "vertical".into();
            }
            fence.expand = fence.expand_dir().to_string();
        }
        self.settings_tabs.retain(|section, tab| {
            SETTINGS_TABS
                .iter()
                .any(|(known, tabs)| *known == section && tabs.contains(&tab.as_str()))
        });
        self.bar.custom_icon_size = self.bar.custom_icon_size.clamp(20, 100);
        self.bar.logo_rounding = self.bar.logo_rounding.min(100);
        // Settings window memory: sizes are physical pixels; 0 = unset.
        // A minimised window's -32000 parking spot is never a real place.
        let win = &mut self.settings_window;
        if win.width > 0 {
            win.width = win.width.clamp(480, 16_384);
        }
        if win.height > 0 {
            win.height = win.height.clamp(360, 16_384);
        }
        if win.x <= -30_000 || win.y <= -30_000 {
            *win = SettingsWindow::default();
        }
        // Lists saved before an item existed lack it: it joins, switched off,
        // before the clock (or last), so Settings offers it.
        for id in ["weather", "claudeQuota"] {
            if !self.bar.entries.iter().any(|e| e.id == id) {
                let at = self
                    .bar
                    .entries
                    .iter()
                    .position(|e| e.id == "clock")
                    .unwrap_or(self.bar.entries.len());
                self.bar.entries.insert(
                    at,
                    Entry {
                        id: id.to_string(),
                        enabled: false,
                    },
                );
            }
        }
        // The bar's music item, new: before the tray (or the weather, or
        // the clock), on, since it only shows while something plays.
        if !self.bar.entries.iter().any(|e| e.id == "music") {
            let at = ["tray", "weather", "clock"]
                .iter()
                .find_map(|id| self.bar.entries.iter().position(|e| e.id == *id))
                .unwrap_or(self.bar.entries.len());
            self.bar.entries.insert(
                at,
                Entry {
                    id: "music".to_string(),
                    enabled: true,
                },
            );
        }
        // Version 3: the language indicator became the keyboard switcher,
        // on by default; before, it did nothing and was off.
        if self.version < 3 {
            match self
                .bar
                .status_icons
                .iter_mut()
                .find(|e| e.id == "kbLayout")
            {
                Some(entry) => entry.enabled = true,
                None => self.bar.status_icons.insert(
                    0,
                    Entry {
                        id: "kbLayout".to_string(),
                        enabled: true,
                    },
                ),
            }
        }
        if self.launcher.action_prefix.trim().is_empty() {
            self.launcher.action_prefix = ">".into();
        }
        // Settings clears a shortcut by leaving it empty.
        self.launcher.shortcuts = std::mem::take(&mut self.launcher.shortcuts)
            .into_iter()
            .map(|(id, keys)| (id.trim().to_lowercase(), keys.trim().to_lowercase()))
            .filter(|(id, keys)| !id.is_empty() && !keys.is_empty())
            .collect();
        // Version 4: the control centre, beside the user's picture, took over
        // what the status icons did: only the battery stays in the bar (and
        // the keyboard's language, which is more than an icon).
        if self.version < 4 && self.session.enabled {
            for entry in &mut self.bar.status_icons {
                if !matches!(entry.id.as_str(), "battery" | "kbLayout") {
                    entry.enabled = false;
                }
            }
            match self.bar.entries.iter_mut().find(|e| e.id == "power") {
                Some(entry) => entry.enabled = true,
                None => self.bar.entries.push(Entry {
                    id: "power".to_string(),
                    enabled: true,
                }),
            }
        }
        // 0.1.96 had depth as a style of its own, always without a card and
        // white unless given a colour.
        let desktop = &mut self.desktop;
        for w in desktop
            .widgets
            .iter_mut()
            .chain(desktop.layouts.values_mut().flatten())
            .chain(desktop.themes.iter_mut().flat_map(|t| &mut t.widgets))
        {
            w.date_size = w.date_size.clamp(10.0, 160.0);
            if w.kind == "clock" && w.style == "depth" {
                w.style = "huge".into();
                w.depth = true;
                w.background = "none".into();
                if parse_hex(&w.color).is_none() {
                    w.color = "#ffffff".into();
                }
            }
            if w.kind == "claude" && w.style == "limits" {
                w.style = "summary".into();
            }
        }
        self.dashboard.scale = self.dashboard.scale.clamp(0.7, 1.5);
        self.bar.scale = self.bar.scale.clamp(0.7, 1.5);
        if !matches!(
            self.dashboard.lyrics_animation.as_str(),
            "beautiful" | "sweep" | "word" | "line" | "fade"
        ) {
            self.dashboard.lyrics_animation = "sweep".into();
        }
        if !matches!(self.osd.position.as_str(), "top" | "center" | "bottom") {
            self.osd.position = "center".into();
        }
        if !matches!(self.dashboard.media_style.as_str(), "front" | "classic") {
            self.dashboard.media_style = "front".into();
        }
        self.dashboard.mascot = self.dashboard.mascot.trim().chars().take(2048).collect();
        // 0.8.1: orden/visibilidad de tarjetas del panel:
        // solo ids conocidos, sin repetidos.
        for list in [&mut self.dashboard.cards, &mut self.dashboard.hidden_cards] {
            let mut seen: Vec<String> = Vec::new();
            list.retain(|id| {
                DASHBOARD_CARDS.contains(&id.as_str()) && !seen.contains(id) && {
                    seen.push(id.clone());
                    true
                }
            });
        }
        if !matches!(
            self.desktop.hover_effect.as_str(),
            "lift" | "glow" | "tile" | "none"
        ) {
            self.desktop.hover_effect = "lift".into();
        }
        if !matches!(
            self.desktop.icon_size.as_str(),
            "small" | "medium" | "large" | "custom"
        ) {
            self.desktop.icon_size = "medium".into();
        }
        self.desktop.custom_icon_size = self.desktop.custom_icon_size.clamp(16, 64);
        if !matches!(self.desktop.arrange.as_str(), "free" | "categories") {
            self.desktop.arrange = "free".into();
        }
        for w in &mut self.desktop.widgets {
            let styles = WIDGET_STYLES
                .iter()
                .find(|(kind, _)| *kind == w.kind)
                .map_or(&[][..], |(_, styles)| *styles);
            if !styles.contains(&w.style.as_str()) {
                w.style = styles.first().copied().unwrap_or_default().into();
            }
            if !matches!(w.color.as_str(), "primary" | "secondary" | "tertiary")
                && parse_hex(&w.color).is_none()
            {
                w.color = "primary".into();
            }
            if !matches!(w.background.as_str(), "glass" | "liquid" | "solid" | "none") {
                w.background = "glass".into();
            }
            let (min_w, min_h) = widget_min_size(&w.kind, &w.style);
            w.width = w.width.clamp(min_w, 2000.0);
            w.height = w.height.clamp(min_h, 2000.0);
            w.x = w.x.clamp(0.0, 0.98);
            w.y = w.y.clamp(0.0, 0.98);
            w.tilt = w.tilt.clamp(-35.0, 35.0);
        }
        let s = &mut self.services;
        s.max_volume = s.max_volume.clamp(0.1, 1.0);
        s.audio_increment = s.audio_increment.clamp(0.01, 0.5);
        s.brightness_increment = s.brightness_increment.clamp(0.01, 0.5);
        self.version = CURRENT_VERSION;
        self
    }
}

/// `%APPDATA%\Novanner\shell.json`, or `NOVANNER_CONFIG` when set (handy for
/// trying settings without touching the real file). The old
/// `NORBANNER_FT_CONFIG` name still works.
#[must_use]
pub fn default_path() -> PathBuf {
    env::var_os("NOVANNER_CONFIG")
        .or_else(|| env::var_os("NORBANNER_FT_CONFIG"))
        .map(PathBuf::from)
        .unwrap_or_else(|| data_dir().join("shell.json"))
}

/// `%APPDATA%\Novanner` (Novanner's own folder, beside the original
/// Norbanner's).
#[must_use]
pub fn data_dir() -> PathBuf {
    PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join("Novanner")
}

/// `%APPDATA%\Novanner\plugins`: one folder per web plugin.
#[must_use]
pub fn plugins_dir() -> PathBuf {
    data_dir().join("plugins")
}

/// `%APPDATA%\NorbannerFtTonyMorony`: where the previous app kept everything.
#[must_use]
pub fn legacy_data_dir() -> PathBuf {
    PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join("NorbannerFtTonyMorony")
}

fn local_dir(name: &str) -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join(name)
}

/// First-run safety net: if Novanner has no configuration yet but the
/// previous Norbanner ft TonyMorony does, copy it over (theme, widgets,
/// plugins, instances, WebView2 profiles, local state) so the user never
/// has to reconfigure. The installer does this first; this covers an
/// installer migration that somehow did not run. Never overwrites a file
/// Novanner already has, and never deletes the legacy folder.
pub fn migrate_legacy_if_needed() {
    let pairs = [
        (legacy_data_dir(), data_dir()),
        (local_dir("NorbannerFtTonyMorony"), local_dir("Novanner")),
    ];
    for (legacy, dest) in pairs {
        if let Err(error) = migrate_dir(&legacy, &dest) {
            eprintln!(
                "novanner: migración desde {} pendiente: {error}",
                legacy.display()
            );
        }
    }
}

fn migrate_dir(legacy: &Path, dest: &Path) -> io::Result<()> {
    if !legacy.is_dir() {
        return Ok(());
    }
    // Only migrate into a fresh Novanner folder, or complete what is
    // missing; a live Novanner configuration always wins.
    let fresh = !dest.join("shell.json").exists();
    if !fresh && dest.is_dir() {
        // Still complete missing files (plugins, profiles) without
        // touching anything Novanner already wrote.
    }
    backup_critical(legacy, dest)?;
    copy_missing(legacy, dest)?;
    rewrite_legacy_refs(dest)?;
    Ok(())
}

/// Copies `shell.json` and plugin/instance configs into
/// `respaldo-migracion-ft` inside the new folder, before any rewriting.
fn backup_critical(legacy: &Path, dest: &Path) -> io::Result<()> {
    let backup = dest.join("respaldo-migracion-ft");
    let shell = legacy.join("shell.json");
    if shell.is_file() && !backup.join("shell.json").exists() {
        fs::create_dir_all(&backup)?;
        fs::copy(&shell, backup.join("shell.json"))?;
    }
    let plugins = legacy.join("plugins");
    if plugins.is_dir() {
        for entry in fs::read_dir(&plugins)?.flatten() {
            let config = entry.path().join("config.json");
            if config.is_file() {
                let target = backup.join("plugins").join(entry.file_name());
                if !target.join("config.json").exists() {
                    fs::create_dir_all(&target)?;
                    fs::copy(&config, target.join("config.json"))?;
                }
            }
            let instances = entry.path().join("instancias");
            if instances.is_dir() {
                copy_missing(
                    &instances,
                    &backup
                        .join("plugins")
                        .join(entry.file_name())
                        .join("instancias"),
                )?;
            }
        }
    }
    Ok(())
}

/// Recursive copy that only creates files missing at the destination.
fn copy_missing(from: &Path, to: &Path) -> io::Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)?.flatten() {
        let source = entry.path();
        let target = to.join(entry.file_name());
        if source.is_dir() {
            // Our own backup must not be copied into itself.
            if entry.file_name() == "respaldo-migracion-ft" {
                continue;
            }
            copy_missing(&source, &target)?;
        } else if !target.exists() {
            fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

/// Points absolute references in migrated text configs at the new folders
/// and executables. WebView2 profiles and the backup are left untouched.
fn rewrite_legacy_refs(dest: &Path) -> io::Result<()> {
    if !dest.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dest)?.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name != "webview" && name != "respaldo-migracion-ft" {
                rewrite_legacy_refs(&path)?;
            }
            continue;
        }
        let text_ext = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e, "json" | "txt" | "html" | "md" | "ini" | "cfg" | "xml"));
        if !text_ext || fs::metadata(&path).map_or(true, |m| m.len() > 2_000_000) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let rewritten = text
            .replace("NorbannerFtTonyMorony", "Novanner")
            .replace("norbanner-ft-settings.exe", "novanner-settings.exe")
            .replace("norbanner-ft.exe", "novanner.exe");
        if rewritten != text {
            fs::write(&path, rewritten)?;
        }
    }
    Ok(())
}

/// Reads the configuration; `None` when the file does not exist yet.
pub fn load(path: &Path) -> Result<Option<Config>, ConfigError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ConfigError::Io {
                path: path.to_owned(),
                source,
            });
        }
    };
    // Tolerate a byte-order mark left by editors such as Notepad.
    let text = text.trim_start_matches('\u{feff}');
    serde_json::from_str(text)
        .map(|config: Config| Some(config.sanitized()))
        .map_err(|source| ConfigError::Parse {
            path: path.to_owned(),
            source,
        })
}

/// Reads the configuration, falling back to defaults when it is missing or
/// broken (a broken file is reported, never overwritten).
#[must_use]
pub fn load_or_default(path: &Path) -> (Config, Option<ConfigError>) {
    match load(path) {
        Ok(config) => (config.unwrap_or_default(), None),
        Err(error) => (Config::default(), Some(error)),
    }
}

pub fn save(path: &Path, config: &Config) -> Result<(), ConfigError> {
    let _lock = lock_for_write(path)?;
    write_config(path, config)
}

/// Reads, edits and writes the configuration under a lock, so Settings and
/// the shell never overwrite each other's changes.
pub fn update(path: &Path, edit: impl FnOnce(Config) -> Config) -> Result<Config, ConfigError> {
    let _lock = lock_for_write(path)?;
    let config = edit(load(path)?.unwrap_or_default()).sanitized();
    write_config(path, &config)?;
    Ok(config)
}

/// Merges a JSON patch (as Settings sends it) into the saved configuration.
/// Objects merge recursively; any other value replaces the saved one.
pub fn patch(path: &Path, patch: serde_json::Value) -> Result<Config, ConfigError> {
    let _lock = lock_for_write(path)?;
    let saved = load(path)?.unwrap_or_default();
    let mut value = serde_json::to_value(saved)?;
    merge(&mut value, patch);
    let config: Config = serde_json::from_value(value).map_err(|source| ConfigError::Parse {
        path: path.to_owned(),
        source,
    })?;
    let config = config.sanitized();
    write_config(path, &config)?;
    Ok(config)
}

fn merge(into: &mut serde_json::Value, from: serde_json::Value) {
    match (into, from) {
        (serde_json::Value::Object(into), serde_json::Value::Object(from)) => {
            for (key, value) in from {
                merge(into.entry(key).or_insert(serde_json::Value::Null), value);
            }
        }
        (into, from) => *into = from,
    }
}

fn lock_for_write(path: &Path) -> Result<File, ConfigError> {
    let io_error = |source| ConfigError::Io {
        path: path.to_owned(),
        source,
    };
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(io_error)?;
    }
    // Lock a separate file so the atomic rename cannot replace the lock.
    // Closing the handle releases it, including when a process exits.
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("json.lock"))
        .map_err(io_error)?;
    let start = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(lock),
            Err(TryLockError::WouldBlock) if start.elapsed() < Duration::from_millis(200) => {
                thread::sleep(Duration::from_millis(4));
            }
            Err(TryLockError::WouldBlock) => {
                return Err(io_error(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "another Novanner process is saving the configuration",
                )));
            }
            Err(TryLockError::Error(error)) => return Err(io_error(error)),
        }
    }
}

fn write_config(path: &Path, config: &Config) -> Result<(), ConfigError> {
    let io_error = |source| ConfigError::Io {
        path: path.to_owned(),
        source,
    };
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_string_pretty(config)?).map_err(io_error)?;
    fs::rename(&temporary, path).map_err(io_error)
}

/// Parses `#rrggbb` / `rrggbb`.
#[must_use]
pub fn parse_hex(text: &str) -> Option<u32> {
    let hex = text.trim().trim_start_matches('#');
    (hex.len() == 6)
        .then(|| u32::from_str_radix(hex, 16).ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    #[test]
    fn plugin_agrupacionia_se_retira_sin_tocar_el_resto() {
        // 0.7.4: tarjetas del plugin retirado fuera del escritorio,
        // de los layouts y de los temas; lo demás intacto, y el
        // escritorio por defecto ya no lo trae.
        let mut config = Config::default();
        assert!(config.desktop.widgets.iter()
            .all(|w| w.plugin != "agrupacionia"));
        let tarjeta = |plugin: &str| Widget {
            kind: "plugin".into(), plugin: plugin.into(),
            instancia: "principal".into(), ..Widget::default()
        };
        config.desktop.widgets.push(tarjeta("agrupacionia"));
        config.desktop.widgets.push(tarjeta("pagina-web"));
        config.desktop.layouts.insert(
            "1920x1080".into(),
            vec![tarjeta("AgrupacionIA"), tarjeta("aplicacion")],
        );
        config.desktop.themes.push(DesktopTheme {
            name: "mio".into(),
            widgets: vec![tarjeta("agrupacionia"), tarjeta("pagina-web")],
            ..DesktopTheme::default()
        });
        let config = config.sanitized();
        let plugins: Vec<&str> = config.desktop.widgets.iter()
            .map(|w| w.plugin.as_str()).collect();
        assert!(plugins.contains(&"pagina-web"), "{plugins:?}");
        assert!(!plugins.iter().any(|p| p.eq_ignore_ascii_case("agrupacionia")));
        assert_eq!(config.desktop.layouts["1920x1080"].len(), 1);
        assert_eq!(config.desktop.layouts["1920x1080"][0].plugin, "aplicacion");
        assert_eq!(config.desktop.themes[0].widgets.len(), 1);
        assert_eq!(config.desktop.themes[0].widgets[0].plugin, "pagina-web");
    }

    #[test]
    fn shortcuts_are_tidied_and_empty_ones_dropped() {
        let mut config = Config::default();
        for (id, keys) in [(" Wallpaper", "Ctrl+Shift+W "), ("next", ""), ("", "f8")] {
            config.launcher.shortcuts.insert(id.into(), keys.into());
        }
        let shortcuts = config.sanitized().launcher.shortcuts;
        assert_eq!(shortcuts.len(), 1);
        assert_eq!(shortcuts["wallpaper"], "ctrl+shift+w");
    }

    #[test]
    fn apps_and_name_swap_both_ways() {
        let mut entries = super::Bar::default().entries;
        let ids = |e: &[super::Entry]| e.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        let before = ids(&entries);
        assert!(super::swap_apps_and_name(&mut entries));
        let after = ids(&entries);
        let at = |v: &[String], id: &str| v.iter().position(|x| x == id);
        assert_eq!(at(&after, "activeWindow"), at(&before, "workspaces"));
        assert_eq!(at(&after, "workspaces"), at(&before, "activeWindow"));
        assert!(super::swap_apps_and_name(&mut entries));
        assert_eq!(ids(&entries), before);
        let mut none: Vec<super::Entry> = Vec::new();
        assert!(!super::swap_apps_and_name(&mut none));
    }

    use super::*;

    #[test]
    fn the_depth_style_becomes_the_switch() -> Result<(), serde_json::Error> {
        let config: Config = serde_json::from_str(
            r#"{"desktop":{"widgets":[{"kind":"clock","style":"depth","width":500}],
                "layouts":{"1x1":[{"kind":"clock","style":"depth"}]}}}"#,
        )?;
        let config = config.sanitized();
        for w in [
            &config.desktop.widgets[0],
            &config.desktop.layouts["1x1"][0],
        ] {
            assert!(w.in_depth());
            assert_eq!((w.style.as_str(), w.background.as_str()), ("huge", "none"));
        }
        assert_eq!(config.desktop.widgets[0].width, 500.0);
        Ok(())
    }

    #[test]
    fn the_limits_style_becomes_the_claude_summary() -> Result<(), serde_json::Error> {
        let config: Config = serde_json::from_str(
            r#"{"desktop":{"widgets":[{"kind":"claude","style":"limits","height":170}],
                "layouts":{"1x1":[{"kind":"claude","style":"limits"}]},
                "themes":[{"widgets":[{"kind":"claude","style":"limits"}]}]}}"#,
        )?;
        let config = config.sanitized();
        for w in [
            &config.desktop.widgets[0],
            &config.desktop.layouts["1x1"][0],
            &config.desktop.themes[0].widgets[0],
        ] {
            assert_eq!(w.style, "summary");
        }
        assert_eq!(config.desktop.widgets[0].height, 170.0);
        Ok(())
    }

    #[test]
    fn every_style_is_designed_at_least_at_its_minimum() {
        for (kind, styles) in WIDGET_STYLES {
            for style in *styles {
                let (w, h) = widget_size(kind, style);
                let (min_w, min_h) = widget_min_size(kind, style);
                assert!(w >= min_w && h >= min_h, "{kind}/{style}");
            }
        }
    }

    #[test]
    fn dashboard_cards_default_todo_visible_en_su_orden() {
        // Sin tocar nada: todo visible, orden de siempre.
        let config = Config::default();
        assert_eq!(config.dashboard.ordered_cards(), DASHBOARD_CARDS);
        assert_eq!(config.dashboard.visible_cards(), DASHBOARD_CARDS);
        // Aditivo: sin personalizar no se escribe nada nuevo.
        let json = serde_json::to_string(&config.dashboard).unwrap();
        assert!(!json.contains("cards"), "{json}");
    }

    #[test]
    fn dashboard_cards_orden_y_apagadas_se_sanean() -> Result<(), serde_json::Error> {
        let config: Config = serde_json::from_str(
            r#"{"dashboard":{"cards":["media","weather","media","inventada"],"hiddenCards":["weather","shelf","weather","nope"]}}"#,
        )?;
        let config = config.sanitized();
        assert_eq!(config.dashboard.cards, ["media", "weather"]);
        assert_eq!(config.dashboard.hidden_cards, ["weather", "shelf"]);
        // El orden elegido manda; las que faltan van detrás en
        // su orden de siempre y las apagadas no salen.
        assert_eq!(
            config.dashboard.visible_cards(),
            ["media", "profile", "clock", "calendar", "resources", "mascot"]
        );
        assert!(!config.dashboard.card_visible("weather"));
        assert!(config.dashboard.card_visible("media"));
        Ok(())
    }

    #[test]
    fn partial_files_take_defaults() -> Result<(), serde_json::Error> {
        let config: Config = serde_json::from_str(
            r#"{"border":{"thickness":14},"bar":{"clock":{"showDate":true}}}"#,
        )?;
        assert_eq!(config.border.thickness, 14.0);
        assert_eq!(config.border.rounding, 25.0);
        assert!(config.bar.clock.show_date);
        assert!(config.bar.clock.show_icon);
        assert_eq!(config.bar.scale, 1.0);
        assert_eq!(config.desktop.icon_size, "medium");
        assert_eq!(config.desktop.icon_size_px(), 46);
        assert_eq!(config.bar.entries.len(), 12);
        Ok(())
    }

    #[test]
    fn widgets_keep_apart_and_share_one_layer_unless_told() -> Result<(), serde_json::Error> {
        let config: Config = serde_json::from_str(r#"{"desktop":{"widgets":[{"kind":"clock"}]}}"#)?;
        assert!(!config.desktop.overlap);
        assert_eq!(config.desktop.widgets[0].layer, 0);
        let config: Config = serde_json::from_str(
            r#"{"desktop":{"overlap":true,"widgets":[{"kind":"clock","layer":-2}]}}"#,
        )?;
        assert!(config.desktop.overlap);
        assert_eq!(config.desktop.widgets[0].layer, -2);
        Ok(())
    }

    #[test]
    fn an_old_list_of_dashboard_sections_still_loads() -> Result<(), serde_json::Error> {
        let config: Config =
            serde_json::from_str(r#"{"dashboard":{"sections":["media"],"scale":1.2}}"#)?;
        assert_eq!(config.dashboard.scale, 1.2);
        Ok(())
    }

    #[test]
    fn bar_icons_have_three_sizes_or_one_from_20_to_100() {
        let step = |name: &str, custom| {
            let mut config = Config::default();
            config.bar.icon_size = name.into();
            config.bar.custom_icon_size = custom;
            config.sanitized().bar.icon_step()
        };
        let sizes = ["small", "medium", "large", "?"].map(|name| step(name, 90));
        assert_eq!(sizes, [35, 50, 75, 50]);
        assert_eq!(
            [5, 20, 64, 300].map(|n| step("custom", n)),
            [20, 20, 64, 100]
        );
        assert_eq!(Config::default().bar.icon_step(), 50);
    }

    #[test]
    fn el_logo_se_muestra_completo_por_defecto_y_llena_si_se_pide() {
        // Norbanner 0.2.23 trae cover+30 por defecto; Novanner
        // conserva el aspecto de siempre (completo, sin
        // redondear) hasta que Tony elija otra cosa.
        let mut config = Config::default();
        assert!(!config.bar.logo_covers());
        assert_eq!(config.bar.logo_rounding, 0);
        config.bar.logo_fit = "cover".into();
        config.bar.logo_rounding = 400;
        let config = config.sanitized();
        assert!(config.bar.logo_covers());
        assert_eq!(config.bar.logo_rounding, 100);
    }

    #[test]
    fn custom_desktop_icon_size_is_clamped_to_supported_range() {
        let mut config = Config::default();
        config.desktop.icon_size = "custom".into();
        config.desktop.custom_icon_size = 100;

        let config = config.sanitized();

        assert_eq!(config.desktop.icon_size_px(), 64);
    }

    #[test]
    fn desktop_icon_presets_resolve_to_their_sizes() {
        let small = Desktop {
            icon_size: "small".into(),
            ..Desktop::default()
        };
        assert_eq!(small.icon_size_px(), 32);
        let large = Desktop {
            icon_size: "large".into(),
            ..Desktop::default()
        };
        assert_eq!(large.icon_size_px(), 64);
    }

    #[test]
    fn unknown_desktop_icon_size_uses_the_legacy_medium_size() {
        let mut config = Config::default();
        config.desktop.icon_size = "unknown".into();
        config.desktop.custom_icon_size = 4;

        let config = config.sanitized();

        assert_eq!(config.desktop.icon_size, "medium");
        assert_eq!(config.desktop.icon_size_px(), 46);
        assert_eq!(config.desktop.custom_icon_size, 16);
    }

    #[test]
    fn old_bar_lists_gain_the_weather_item() -> Result<(), serde_json::Error> {
        let config: Config = serde_json::from_str(
            r#"{"bar":{"entries":[{"id":"logo"},{"id":"clock"},{"id":"power","enabled":false}]}}"#,
        )?;
        let mut config = config.sanitized();
        let ids: Vec<&str> = config.bar.entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(
            ids,
            ["logo", "music", "weather", "claudeQuota", "clock", "power"]
        );
        assert!(config.bar.entries[1].enabled);
        assert!(!config.bar.entries[2].enabled);
        // Once there, it stays where the user put it.
        config.bar.entries.swap(2, 0);
        let config = config.sanitized();
        assert_eq!(config.bar.entries.len(), 6);
        assert_eq!(config.bar.entries[0].id, "weather");
        Ok(())
    }

    #[test]
    fn old_bar_lists_gain_the_claude_quota_item() -> Result<(), serde_json::Error> {
        let config: Config = serde_json::from_str(
            r#"{"bar":{"entries":[{"id":"music"},{"id":"weather"},{"id":"clock"},{"id":"power"}]}}"#,
        )?;
        let mut config = config.sanitized();
        let ids: Vec<&str> = config.bar.entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["music", "weather", "claudeQuota", "clock", "power"]);
        assert!(config.bar.entries[1].enabled);
        assert!(!config.bar.entries[2].enabled);
        config.bar.entries.swap(2, 0);
        let config = config.sanitized();
        assert_eq!(config.bar.entries.len(), 5);
        assert_eq!(config.bar.entries[0].id, "claudeQuota");
        Ok(())
    }

    #[test]
    fn round_trips() -> Result<(), serde_json::Error> {
        let config = Config::default();
        let back: Config = serde_json::from_str(&serde_json::to_string(&config)?)?;
        assert_eq!(back, config);
        Ok(())
    }

    #[test]
    fn custom_desktop_icon_size_round_trips_through_shell_json() -> Result<(), serde_json::Error> {
        let mut config = Config::default();
        config.desktop.icon_size = "custom".into();
        config.desktop.custom_icon_size = 37;

        let saved = serde_json::to_value(&config)?;
        assert_eq!(saved["desktop"]["iconSize"], "custom");
        assert_eq!(saved["desktop"]["customIconSize"], 37);
        let loaded: Config = serde_json::from_value(saved)?;
        assert_eq!(loaded.desktop, config.desktop);
        Ok(())
    }

    #[test]
    fn sanitizes_out_of_range_values() {
        let mut config = Config::default();
        config.border.thickness = 500.0;
        config.appearance.anim_scale = -1.0;
        config.dashboard.scale = 9.0;
        config.dashboard.lyrics_animation = "spin".into();
        config.appearance.neon_speed = 99.0;
        config.appearance.neon_width = 0.0;
        config.appearance.neon_height = 99.0;
        config.appearance.neon_expand = -2.0;
        config.appearance.neon_intensity = 99.0;
        let config = config.sanitized();
        assert_eq!(config.border.thickness, 60.0);
        assert_eq!(config.appearance.anim_scale, 0.0);
        assert_eq!(config.dashboard.scale, 1.5);
        assert_eq!(config.dashboard.lyrics_animation, "sweep");
        assert_eq!(config.appearance.neon_speed, 4.0);
        assert_eq!(config.appearance.neon_width, 0.25);
        assert_eq!(config.appearance.neon_height, 4.0);
        assert_eq!(config.appearance.neon_expand, 0.0);
        assert_eq!(config.appearance.neon_intensity, 2.0);
    }

    #[test]
    fn the_bar_size_stays_between_seventy_and_a_hundred_and_fifty_percent() {
        assert_eq!(Bar::default().scale, 1.0);
        for (asked, kept) in [(0.1, 0.7), (0.7, 0.7), (1.2, 1.2), (1.5, 1.5), (9.0, 1.5)] {
            let mut config = Config::default();
            config.bar.scale = asked;
            assert_eq!(config.sanitized().bar.scale, kept, "{asked}");
        }
    }

    #[test]
    fn the_keyboard_switcher_turns_on_once() {
        let off = |version| {
            let mut config = Config {
                version,
                ..Config::default()
            };
            for entry in &mut config.bar.status_icons {
                entry.enabled = false;
            }
            config.sanitized()
        };
        // Saved by an older version: on, and saved as this one.
        let config = off(2);
        assert!(config.keyboard_switcher());
        assert_eq!(config.version, CURRENT_VERSION);
        // Turned off by the user since: it stays off.
        assert!(!off(CURRENT_VERSION).keyboard_switcher());
    }

    #[test]
    fn the_control_centre_takes_the_status_icons_once() {
        let saved = |version, session: bool| {
            let mut config = Config {
                version,
                ..Config::default()
            };
            config.session.enabled = session;
            for entry in &mut config.bar.status_icons {
                entry.enabled = true;
            }
            for entry in &mut config.bar.entries {
                entry.enabled = entry.id != "power";
            }
            config.sanitized()
        };
        let on = |config: &Config| {
            let icons = config.bar.status_icons.iter().filter(|e| e.enabled);
            icons.map(|e| e.id.clone()).collect::<Vec<_>>()
        };
        let power = |config: &Config| {
            let mut entries = config.bar.entries.iter();
            entries.any(|e| e.id == "power" && e.enabled)
        };
        let config = saved(3, true);
        assert_eq!(on(&config), ["kbLayout", "battery"]);
        assert!(power(&config));
        // Brought back by the user since: they stay. And without the control
        // centre they are the only way to the Wi-Fi.
        assert_eq!(on(&saved(CURRENT_VERSION, true)).len(), 7);
        let without = saved(3, false);
        assert_eq!(on(&without).len(), 7);
        assert!(!power(&without));
    }

    #[test]
    fn patch_merges_nested_objects() -> Result<(), ConfigError> {
        let dir = env::temp_dir().join(format!("norbanner-config-test-{}", std::process::id()));
        let path = dir.join("shell.json");
        let _ = fs::remove_file(&path);
        save(&path, &Config::default())?;
        let config = patch(
            &path,
            serde_json::json!({"bar": {"clock": {"showSeconds": true}}}),
        )?;
        assert!(config.bar.clock.show_seconds);
        assert!(config.bar.clock.show_icon);
        assert!(config.bar.persistent);
        let _ = fs::remove_dir_all(dir);
        Ok(())
    }

    #[test]
    fn old_config_gets_fullscreen_hide_on_and_per_monitor_off() {
        // shell.json de 0.4.1: sin hideInFullscreen ni perMonitor.
        let config: Config =
            serde_json::from_str(r#"{"bar":{"windowPreview":"miniatura"}}"#).unwrap();
        assert!(config.bar.hide_in_fullscreen);
        assert!(!config.bar.workspaces.per_monitor);
        assert_eq!(config.bar.window_preview, "miniatura");
        // Y el toggle apagado persiste tal cual.
        let config: Config =
            serde_json::from_str(r#"{"bar":{"hideInFullscreen":false}}"#).unwrap();
        assert!(!config.bar.hide_in_fullscreen);
    }

    #[test]
    fn patch_changes_the_bar_side_without_losing_the_rest() -> Result<(), ConfigError> {
        let dir =
            env::temp_dir().join(format!("norbanner-config-side-test-{}", std::process::id()));
        let path = dir.join("shell.json");
        let _ = fs::remove_file(&path);
        save(&path, &Config::default())?;
        let config = patch(&path, serde_json::json!({"bar": {"side": "bottom"}}))?;
        assert_eq!(config.bar.side, Side::Bottom);
        assert!(config.bar.persistent);
        let _ = fs::remove_dir_all(dir);
        Ok(())
    }

    #[test]
    fn old_crosshair_config_without_new_fields_migrates_to_layers() -> Result<(), serde_json::Error>
    {
        // shell.json anterior al diseñador: solo campos legacy.
        let config: Config = serde_json::from_str(
            r##"{"gaming":{"crosshair":{"enabled":true,"style":"cross","color":"#FF0000",
                "size":32,"thickness":3,"gap":6,"opacity":0.8,"outline":false}}}"##,
        )?;
        let cross = config.sanitized().gaming.crosshair;
        assert_eq!(cross.active_preset_id, "legacy");
        assert_eq!(cross.cycle_hotkey, "ctrl+alt+shift+c");
        assert_eq!(cross.design.id, "design-legacy");
        assert_eq!(cross.design.layers.len(), 4);
        assert!(cross.design.layers.iter().all(|l| {
            l.kind == "line"
                && l.color == "#FF0000"
                && l.thickness == 3.0
                && l.outline_width == 0.0
                && l.opacity == 0.8
        }));
        // Brazo derecho: desde el origen, hueco 6, largo 16-6=10.
        let right = &cross.design.layers[0];
        assert_eq!(
            (right.x, right.y, right.rotation, right.width, right.gap),
            (0.0, 0.0, 0.0, 10.0, 6.0)
        );
        assert!(!cross.animation.enabled);
        assert_eq!(cross.animation.button, "left");
        assert!(cross.presets.is_empty() && cross.per_game.is_empty());
        Ok(())
    }

    #[test]
    fn legacy_dot_and_circle_migrate_to_single_layers() -> Result<(), serde_json::Error> {
        for (style, kind) in [("dot", "dot"), ("circle", "circle")] {
            let json = format!(
                r##"{{"gaming":{{"crosshair":{{"style":"{style}","size":30,"color":"#00BFFF"}}}}}}"##
            );
            let config: Config = serde_json::from_str(&json)?;
            let layers = config.sanitized().gaming.crosshair.design.layers;
            assert_eq!(layers.len(), 1, "{style}");
            assert_eq!(layers[0].kind, kind);
            assert_eq!(layers[0].color, "#00BFFF");
            assert_eq!(layers[0].outline_width, 1.0);
        }
        Ok(())
    }

    #[test]
    fn crosshair_layers_presets_and_games_are_clamped() -> Result<(), serde_json::Error> {
        let layer = serde_json::json!({
            "id": "x", "kind": "inventada", "x": 99999, "y": -99999,
            "rotation": 725, "scale": 99, "opacity": 7, "color": "rojo",
            "outlineColor": "#12345", "outlineWidth": 99, "glow": true,
            "width": 99999, "height": -5, "thickness": 999, "gap": 9999,
            "text": "hola", "fontSize": 9999
        });
        let config: Config = serde_json::from_value(serde_json::json!({
            "gaming": {"crosshair": {
                "design": {"id": "mio", "name": "Mío", "layers": [layer.clone(), layer]},
                "presets": [
                    {"id": "p1", "name": "Uno", "layers": []},
                    {"id": "p1", "name": "Repetido", "layers": []},
                    {"id": "", "name": "Sin id", "layers": []}
                ],
                "activePresetId": "p1",
                "animation": {"enabled": true, "button": "pie", "expand": 99,
                              "pulse": true, "durationMs": 99999},
                "perGame": [
                    {"exe": "C:\\Juegos\\Valorant.exe", "presetId": "builtin-punto"},
                    {"exe": "valorant.exe", "presetId": "builtin-t"},
                    {"exe": "", "presetId": "builtin-t"}
                ]
            }}
        }))?;
        let cross = config.sanitized().gaming.crosshair;
        assert_eq!(cross.design.layers.len(), 2);
        let first = &cross.design.layers[0];
        assert_eq!(first.kind, "line");
        assert_eq!((first.x, first.y), (512.0, -512.0));
        assert_eq!(first.rotation, 5.0);
        assert_eq!((first.scale, first.opacity), (8.0, 1.0));
        assert_eq!(first.color, "#00FF66");
        assert_eq!(first.outline_color, "#000000");
        assert_eq!(first.outline_width, 16.0);
        assert_eq!(first.glow, 6.0); // booleano viejo -> halo de 6 px
        assert_eq!(
            (first.width, first.height, first.thickness),
            (512.0, 0.0, 64.0)
        );
        assert_eq!(first.gap, 350.0);
        assert_eq!(first.font_size, 128.0);
        // Ids de capa repetidos se desambiguan, no se pierden capas.
        assert_ne!(cross.design.layers[0].id, cross.design.layers[1].id);
        assert_eq!(cross.presets.len(), 1);
        assert_eq!(cross.animation.button, "left");
        assert_eq!(cross.animation.expand, 40.0);
        assert_eq!(cross.animation.duration_ms, 2000);
        assert_eq!(cross.per_game.len(), 1);
        assert_eq!(cross.per_game[0].exe, "Valorant.exe");
        assert_eq!(cross.active_preset_id, "p1");
        Ok(())
    }

    #[test]
    fn crosshair_asset_data_only_accepts_bounded_png_or_gif() -> Result<(), serde_json::Error> {
        let with_asset = |asset: String| -> Result<String, serde_json::Error> {
            let config: Config = serde_json::from_value(serde_json::json!({
                "gaming": {"crosshair": {"design": {"id": "mio", "layers": [
                    {"id": "img", "kind": "image", "assetName": "..\\..\\foto.png",
                     "assetData": asset}
                ]}}}
            }))?;
            let layer = &config.sanitized().gaming.crosshair.design.layers[0];
            assert_eq!(layer.asset_name, "foto.png");
            Ok(layer.asset_data.clone())
        };
        let png = "data:image/png;base64,iVBORw0KGgo=".to_string();
        assert_eq!(with_asset(png.clone())?, png);
        let gif = "data:image/gif;base64,R0lGODlh".to_string();
        assert_eq!(with_asset(gif.clone())?, gif);
        // SVG, URL remota, base64 roto y exceso de tamaño se vacían.
        assert_eq!(with_asset("data:image/svg+xml;base64,PHN2Zz4=".into())?, "");
        assert_eq!(with_asset("https://ejemplo.com/x.png".into())?, "");
        assert_eq!(with_asset("data:image/png;base64,@@@=".into())?, "");
        assert_eq!(with_asset("data:image/png;base64,abc".into())?, "");
        let huge = format!("data:image/png;base64,{}", "A".repeat(2_800_004));
        assert_eq!(with_asset(huge)?, "");
        Ok(())
    }

    #[test]
    fn crosshair_path_layer_defaults_and_camel_case_round_trip() -> Result<(), serde_json::Error> {
        // Capa vieja (0.5.x) sin locked/closed/filled/points: carga
        // con los defaults acordados y no inventa puntos.
        let config: Config = serde_json::from_str(
            r##"{"gaming":{"crosshair":{"design":{"id":"mio","layers":[
                {"id":"a","kind":"rect","color":"#E61414"}]}}}}"##,
        )?;
        let layer = &config.sanitized().gaming.crosshair.design.layers[0];
        assert!(!layer.locked && !layer.closed && layer.filled);
        assert!(layer.points.is_empty());

        // Capa path completa: sobrevive al viaje JSON en camelCase,
        // y un punto solo con x/y toma tiradores 0 por defecto.
        let config: Config = serde_json::from_str(
            r##"{"gaming":{"crosshair":{"design":{"id":"mio","layers":[
                {"id":"p","kind":"path","locked":true,"closed":true,
                 "filled":false,"color":"#00BFFF","outlineColor":"#E61414",
                 "thickness":3,"points":[
                   {"x":-10,"y":5,"inX":1,"inY":2,"outX":3,"outY":4},
                   {"x":10,"y":-5}]}]}}}}"##,
        )?;
        let config = config.sanitized();
        let layer = &config.gaming.crosshair.design.layers[0];
        assert_eq!(layer.kind, "path");
        assert!(layer.locked && layer.closed && !layer.filled);
        assert_eq!(
            layer.points[0],
            CrosshairPoint {
                x: -10.0,
                y: 5.0,
                in_x: 1.0,
                in_y: 2.0,
                out_x: 3.0,
                out_y: 4.0,
            }
        );
        assert_eq!(
            layer.points[1],
            CrosshairPoint {
                x: 10.0,
                y: -5.0,
                ..CrosshairPoint::default()
            }
        );
        let json = serde_json::to_string(&config)?;
        for needle in [
            r#""locked":true"#,
            r#""closed":true"#,
            r#""filled":false"#,
            r#""inX":1.0"#,
            r#""outY":4.0"#,
        ] {
            assert!(json.contains(needle), "falta {needle} en {json}");
        }
        Ok(())
    }

    #[test]
    fn crosshair_path_points_are_clamped_truncated_and_scoped() {
        // Path: máximo 128 puntos y cada coordenada a ±512 (NaN -> 0).
        let mut layer = CrosshairLayer {
            kind: "path".into(),
            points: (0..200)
                .map(|i| CrosshairPoint {
                    x: 9999.0 + i as f32,
                    y: -9999.0,
                    in_x: f32::NAN,
                    in_y: f32::INFINITY,
                    out_x: -600.0,
                    out_y: 600.0,
                })
                .collect(),
            ..CrosshairLayer::default()
        };
        sanitize_crosshair_layer(&mut layer, 0);
        assert_eq!(layer.kind, "path");
        assert_eq!(layer.points.len(), 128);
        assert!(layer.points.iter().all(|p| {
            p.x == 512.0
                && p.y == -512.0
                && p.in_x == 0.0
                && p.in_y == 0.0
                && p.out_x == -512.0
                && p.out_y == 512.0
        }));

        // Path con un solo punto: se conserva (no se convierte a line).
        let mut layer = CrosshairLayer {
            kind: "path".into(),
            points: vec![CrosshairPoint {
                x: 3.0,
                y: 4.0,
                ..CrosshairPoint::default()
            }],
            ..CrosshairLayer::default()
        };
        sanitize_crosshair_layer(&mut layer, 0);
        assert_eq!(layer.kind, "path");
        assert_eq!(layer.points.len(), 1);

        // Fuera de path los puntos se limpian, también si el kind era
        // inventado y cayó a line.
        for kind in ["rect", "inventada"] {
            let mut layer = CrosshairLayer {
                kind: kind.into(),
                points: vec![CrosshairPoint::default()],
                ..CrosshairLayer::default()
            };
            sanitize_crosshair_layer(&mut layer, 0);
            assert!(layer.points.is_empty(), "{kind}");
        }
    }

    #[test]
    fn gaming_last_tab_persists_and_unknown_tabs_fall_back() -> Result<(), serde_json::Error> {
        // Sin campo (shell.json anterior a las subpestañas): Resumen.
        let config: Config = serde_json::from_str(r#"{"gaming":{}}"#)?;
        assert_eq!(config.gaming.last_tab, "resumen");
        assert!(config.gaming.remember_tab);
        // La última subpestaña sobrevive al viaje JSON de shell.json.
        let config: Config =
            serde_json::from_str(r#"{"gaming":{"lastTab":"memoria","rememberTab":false}}"#)?;
        let config = config.sanitized();
        assert_eq!(config.gaming.last_tab, "memoria");
        assert!(!config.gaming.remember_tab);
        let json = serde_json::to_string(&config)?;
        assert!(json.contains(r#""lastTab":"memoria""#), "{json}");
        // Una pestaña inventada no deja la página en blanco.
        let config: Config = serde_json::from_str(r#"{"gaming":{"lastTab":"inventada"}}"#)?;
        assert_eq!(config.sanitized().gaming.last_tab, "resumen");
        assert_eq!(GAMING_TABS.len(), 13);
        assert_eq!(GAMING_TABS[0], "resumen");
        assert_eq!(GAMING_TABS[12], "ajustes");
        Ok(())
    }

    #[test]
    fn rendimiento_last_tab_persists_and_unknown_falls_back() -> Result<(), serde_json::Error> {
        let config: Config = serde_json::from_str("{}")?;
        assert_eq!(config.rendimiento_last_tab, "general");
        let config: Config = serde_json::from_str(r#"{"rendimientoLastTab":"debloat"}"#)?;
        let config = config.sanitized();
        assert_eq!(config.rendimiento_last_tab, "debloat");
        assert!(serde_json::to_string(&config)?.contains(r#""rendimientoLastTab":"debloat""#));
        let config: Config = serde_json::from_str(r#"{"rendimientoLastTab":"inventada"}"#)?;
        assert_eq!(config.sanitized().rendimiento_last_tab, "general");
        Ok(())
    }

    #[test]
    fn menu_ocultas_y_settings_tabs_persisten_y_se_sanean() -> Result<(), serde_json::Error> {
        // Config vieja sin los campos: menú completo, sin subpestañas
        // recordadas (cada sección abre en la primera).
        let config: Config = serde_json::from_str("{}")?;
        assert!(config.menu_ocultas.is_empty());
        assert!(config.settings_tabs.is_empty());
        // Y no ensucian el archivo mientras estén vacíos.
        let json = serde_json::to_string(&config.sanitized())?;
        assert!(!json.contains("menuOcultas"), "{json}");
        assert!(!json.contains("settingsTabs"), "{json}");
        // Valores guardados sobreviven al viaje JSON (export/import
        // lleva shell.json entero, así que viajan con él).
        let config: Config = serde_json::from_str(
            r#"{"menuOcultas":["widget.quitar","escritorio.editar","widget.quitar","no.existe",
                "anadir-widget.plugin-pagina-web","anadir-widget.clock","windows.new"],
                "settingsTabs":{"bar":"reloj","desktop":"menu","sound":"x","bar2":"y"}}"#,
        )?;
        let config = config.sanitized();
        // 0.7.9: también los de «Añadir widget» (propios y de
        // plugin) persisten saneados, en orden de catálogo.
        assert_eq!(
            config.menu_ocultas,
            [
                "escritorio.editar",
                "anadir-widget.clock",
                "widget.quitar",
                "anadir-widget.plugin-pagina-web",
                "windows.new",
            ]
        );
        assert_eq!(config.settings_tabs.len(), 2);
        assert_eq!(config.settings_tabs["bar"], "reloj");
        assert_eq!(config.settings_tabs["desktop"], "menu");
        let json = serde_json::to_string(&config)?;
        assert!(json.contains(r#""menuOcultas":["escritorio.editar","anadir-widget.clock","widget.quitar","anadir-widget.plugin-pagina-web","windows.new"]"#), "{json}");
        assert!(
            json.contains(r#""settingsTabs":{"bar":"reloj","desktop":"menu"}"#),
            "{json}"
        );
        Ok(())
    }

    #[test]
    fn orientacion_y_expansion_de_categoria_persisten_y_se_sanean()
    -> Result<(), serde_json::Error> {
        // Config vieja sin los campos: vertical y hacia abajo,
        // el comportamiento de siempre.
        let config: Config = serde_json::from_str("{}")?;
        assert!(config.desktop.fences.is_empty());
        let fence = FenceSetting::default();
        assert!(!fence.horizontal());
        assert_eq!(fence.expand_dir(), "down");
        // Valores guardados sobreviven (export/import lleva
        // shell.json entero); los inventados se sanean.
        let config: Config = serde_json::from_str(
            r#"{"desktop":{"fences":{
                "games":{"autoHide":true,"orientation":"horizontal","expand":"left"},
                "files":{"orientation":"diagonal","expand":"north"}}}}"#,
        )?;
        let config = config.sanitized();
        let games = &config.desktop.fences["games"];
        assert!(games.horizontal());
        assert_eq!(games.expand_dir(), "left");
        let files = &config.desktop.fences["files"];
        assert!(!files.horizontal());
        assert_eq!(files.expand_dir(), "down");
        let json = serde_json::to_string(&config)?;
        assert!(json.contains(r#""orientation":"horizontal""#), "{json}");
        assert!(json.contains(r#""expand":"left""#), "{json}");
        Ok(())
    }

    #[test]
    fn light_mode_defaults_to_auto_persists_and_sanitizes() -> Result<(), serde_json::Error> {
        // Config vieja sin el campo: Auto, y sin ligero efectivo.
        let config: Config = serde_json::from_str("{}")?;
        assert_eq!(config.appearance.light_mode(), LightMode::Auto);
        assert!(!config.appearance.ligero());
        // Cada valor válido sobrevive al viaje JSON.
        for value in ["auto", "ligero", "completo"] {
            let config: Config =
                serde_json::from_str(&format!(r#"{{"appearance":{{"lightMode":"{value}"}}}}"#))?;
            let config = config.sanitized();
            assert_eq!(config.appearance.light_mode.as_str(), value);
            assert!(serde_json::to_string(&config)?.contains(&format!(r#""lightMode":"{value}""#)));
        }
        // Basura: Auto. Y el efectivo nunca se escribe en el archivo.
        let mut config: Config = serde_json::from_str(r#"{"appearance":{"lightMode":"turbo"}}"#)?;
        config.appearance.ligero_efectivo = true;
        let config = config.sanitized();
        assert_eq!(config.appearance.light_mode(), LightMode::Auto);
        assert!(!config.appearance.ligero());
        assert!(!serde_json::to_string(&config)?.contains("ligeroEfectivo"));
        Ok(())
    }

    #[test]
    fn ligero_apaga_cristal_neon_y_animaciones_sin_tocar_ajustes() {
        let mut config = Config::default();
        config.theme.liquid_glass = true;
        config.appearance.transparency.enabled = true;
        config.appearance.performance = "visual".into();
        assert!(config.liquid_glass_activo());
        assert!(config.appearance.glass());
        assert!(config.appearance.neon());
        assert!(config.appearance.anim() > 0.0);
        // La shell marca el efectivo: todo se apaga en vivo…
        config.appearance.ligero_efectivo = true;
        assert!(!config.liquid_glass_activo());
        assert!(!config.appearance.glass());
        assert!(!config.appearance.neon());
        assert!(!config.appearance.transparencia_activa());
        assert_eq!(config.appearance.anim(), 0.0);
        assert_eq!(config.appearance.frame_ms(true), 100);
        assert_eq!(config.appearance.performance(), Performance::Max);
        // …y los ajustes guardados siguen como estaban.
        assert!(config.theme.liquid_glass);
        assert!(config.appearance.transparency.enabled);
        assert_eq!(config.appearance.performance, "visual");
    }

    #[test]
    fn settings_window_memory_round_trips_and_clamps_to_monitors()
    -> Result<(), serde_json::Error> {
        // Sin campo (shell.json anterior a la 0.5.2): sin memoria.
        let config: Config = serde_json::from_str("{}")?;
        assert_eq!(config.settings_window.width, 0);
        // La posición/tamaño sobreviven al viaje JSON.
        let config: Config = serde_json::from_str(
            r#"{"settingsWindow":{"x":2100,"y":120,"width":1100,"height":760,"maximized":true}}"#,
        )?;
        let config = config.sanitized();
        assert_eq!(config.settings_window.x, 2100);
        assert!(config.settings_window.maximized);
        let json = serde_json::to_string(&config)?;
        assert!(json.contains(r#""settingsWindow""#), "{json}");
        // La plaza de minimizado (-32000) nunca se restaura.
        let config: Config = serde_json::from_str(
            r#"{"settingsWindow":{"x":-32000,"y":-32000,"width":1100,"height":760}}"#,
        )?;
        assert_eq!(config.sanitized().settings_window.width, 0);
        // Clamp: en el monitor 2 se queda; sin ese monitor, al primero.
        let two = [(0, 0, 1920, 1080), (1920, 0, 1920, 1080)];
        assert_eq!(
            clamp_window_to_monitors(2100, 120, 1100, 760, &two),
            (2100, 120)
        );
        assert_eq!(
            clamp_window_to_monitors(2100, 120, 1100, 760, &two[..1]),
            (40, 40)
        );
        // Medio fuera pero agarrrable: se respeta; casi fuera: se trae.
        assert_eq!(
            clamp_window_to_monitors(1800, 100, 800, 600, &two[..1]),
            (1800, 100)
        );
        assert_eq!(
            clamp_window_to_monitors(1900, 100, 800, 600, &two[..1]),
            (40, 40)
        );
        assert_eq!(clamp_window_to_monitors(5, 6, 800, 600, &[]), (5, 6));
        Ok(())
    }

    #[test]
    fn parses_hex() {
        assert_eq!(parse_hex("#9ccbfb"), Some(0x9ccbfb));
        assert_eq!(parse_hex("zz"), None);
    }

    #[test]
    fn legacy_migration_copies_backs_up_and_rewrites() -> io::Result<()> {
        let base = env::temp_dir().join(format!("novanner-migration-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let legacy = base.join("NorbannerFtTonyMorony");
        let dest = base.join("Novanner");
        fs::create_dir_all(legacy.join("plugins/pagina-web/instancias"))?;
        fs::write(
            legacy.join("shell.json"),
            r#"{"ruta":"%APPDATA%\\NorbannerFtTonyMorony","exe":"norbanner-ft.exe"}"#,
        )?;
        fs::write(legacy.join("plugins/pagina-web/config.json"), "{}")?;
        fs::write(
            legacy.join("plugins/pagina-web/instancias/principal.json"),
            "{}",
        )?;
        migrate_dir(&legacy, &dest)?;
        let shell = fs::read_to_string(dest.join("shell.json"))?;
        assert!(shell.contains("Novanner") && shell.contains("novanner.exe"));
        assert!(!shell.contains("NorbannerFtTonyMorony"));
        assert!(dest.join("respaldo-migracion-ft/shell.json").is_file());
        assert!(
            dest.join("plugins/pagina-web/instancias/principal.json")
                .is_file()
        );
        // A live Novanner config is never overwritten by a second run.
        fs::write(dest.join("shell.json"), "vivo")?;
        migrate_dir(&legacy, &dest)?;
        assert_eq!(fs::read_to_string(dest.join("shell.json"))?, "vivo");
        let _ = fs::remove_dir_all(base);
        Ok(())
    }
}
