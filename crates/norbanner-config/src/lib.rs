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
        /// An image file for the logo at the top (PNG with transparency
        /// works best); empty uses Norbanner's.
        logo: String = String::new(),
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

/// An app folder in the bar: a name the user gave it and its apps' ids.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarFolder {
    pub name: String,
    pub apps: Vec<String>,
}

section!(
    /// The drawer at the top: date, calendar, media, resources.
    Dashboard {
        enabled: bool = true,
        /// Ordered dashboard tabs. `terminal` is available but hidden by default.
        sections: Vec<String> = vec!["dashboard".into(), "media".into(), "performance".into(), "weather".into(), "workspaces".into()],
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
    }
);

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
        /// How fast a `drip` music widget drips and fills the desktop:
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
    #[must_use]
    pub fn performance(&self) -> Performance {
        match self.performance.as_str() {
            "max" => Performance::Max,
            "visual" => Performance::Visual,
            _ => Performance::Balanced,
        }
    }

    /// The animation durations' multiplier, the profile's included: the
    /// performance profile shortens them.
    #[must_use]
    pub fn anim(&self) -> f32 {
        match self.performance() {
            Performance::Max => self.anim_scale * 0.6,
            _ => self.anim_scale,
        }
    }

    /// Milliseconds between frames of the desktop's moving widgets;
    /// `smooth` for the ones that move every frame (Beautiful lyrics).
    #[must_use]
    pub fn frame_ms(&self, smooth: bool) -> u32 {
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
            "gradient", "lcd", "outline", "huge",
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
        ("claude", "chart") => (270.0, 200.0),
        ("claude", _) => (270.0, 160.0),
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
        ("clock", _) => (340.0, 160.0),
        ("music", "wave") => (420.0, 180.0),
        ("music", "vinyl") => (480.0, 200.0),
        ("music", "poster") => (260.0, 380.0),
        ("music", "pill") => (360.0, 84.0),
        ("music", "spectrum") => (420.0, 170.0),
        ("music", "record") => (480.0, 200.0),
        ("music", "front") => (260.0, 380.0),
        ("music", "drip") => (300.0, 470.0),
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
        /// The arrangement `widgets` belongs to.
        layout_key: String = String::new(),
        widgets: Vec<Widget> = vec![
            widget("clock", 0.68, 0.05, 420.0, 180.0),
            plugin_widget("agrupacionia", 0.68, 0.27, 380.0, 240.0),
            plugin_widget("pagina-web", 0.68, 0.53, 420.0, 400.0),
        ],
    }
);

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

section!(
    /// Novanner 0.3.0: crosshair overlay drawn by the shell (GDI,
    /// click-through, no focus). Off by default.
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
    }
);

/// Subpestañas de Rendimiento/Gaming, en el orden del Bear original
/// (Resumen … Ajustes al final). La última abierta se recuerda en
/// `gaming.lastTab` si `gaming.rememberTab` está activo.
pub const GAMING_TABS: &[&str] = &[
    "resumen", "optimizar", "juegos", "fps", "mira", "red", "limpieza",
    "memoria", "inicio", "procesos", "mipc", "restaurar", "ajustes",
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
        /// Fork ft TonyMorony: plugin ids switched off in Settings →
        /// Plugins. Their widgets stay placed but do not render.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        plugins_desactivados: Vec<String> = Vec::new(),
    }
);

impl Config {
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
        self.bar.workspaces.shown = self.bar.workspaces.shown.clamp(1, 20);
        if !matches!(self.bar.window_preview.as_str(), "ambas" | "texto" | "miniatura") {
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
        cross.size = cross.size.clamp(6.0, 128.0);
        cross.thickness = cross.thickness.clamp(1.0, 8.0);
        cross.gap = cross.gap.clamp(0.0, 24.0);
        cross.opacity = cross.opacity.clamp(0.2, 1.0);
        cross.offset_x = cross.offset_x.clamp(-60.0, 60.0);
        cross.offset_y = cross.offset_y.clamp(-60.0, 60.0);
        if !GAMING_TABS.contains(&self.gaming.last_tab.as_str()) {
            self.gaming.last_tab = "resumen".into();
        }
        // Lists saved before an item existed lack it: it joins, switched off,
        // before the clock (or last), so Settings offers it.
        if !self.bar.entries.iter().any(|e| e.id == "weather") {
            let at = self
                .bar
                .entries
                .iter()
                .position(|e| e.id == "clock")
                .unwrap_or(self.bar.entries.len());
            self.bar.entries.insert(
                at,
                Entry {
                    id: "weather".to_string(),
                    enabled: false,
                },
            );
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
        }
        self.dashboard.scale = self.dashboard.scale.clamp(0.7, 1.5);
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
        (
            local_dir("NorbannerFtTonyMorony"),
            local_dir("Novanner"),
        ),
    ];
    for (legacy, dest) in pairs {
        if let Err(error) = migrate_dir(&legacy, &dest) {
            eprintln!("novanner: migración desde {} pendiente: {error}", legacy.display());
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
                copy_missing(&instances, &backup.join("plugins").join(entry.file_name()).join("instancias"))?;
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
                    "another Norbanner process is saving the configuration",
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
    fn partial_files_take_defaults() -> Result<(), serde_json::Error> {
        let config: Config = serde_json::from_str(
            r#"{"border":{"thickness":14},"bar":{"clock":{"showDate":true}}}"#,
        )?;
        assert_eq!(config.border.thickness, 14.0);
        assert_eq!(config.border.rounding, 25.0);
        assert!(config.bar.clock.show_date);
        assert!(config.bar.clock.show_icon);
        assert_eq!(config.desktop.icon_size, "medium");
        assert_eq!(config.desktop.icon_size_px(), 46);
        assert_eq!(config.bar.entries.len(), 11);
        assert_eq!(config.dashboard.sections.len(), 5);
        assert!(!config.dashboard.sections.iter().any(|id| id == "terminal"));
        Ok(())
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
        assert_eq!(ids, ["logo", "music", "weather", "clock", "power"]);
        assert!(config.bar.entries[1].enabled);
        assert!(!config.bar.entries[2].enabled);
        // Once there, it stays where the user put it.
        config.bar.entries.swap(2, 0);
        let config = config.sanitized();
        assert_eq!(config.bar.entries.len(), 5);
        assert_eq!(config.bar.entries[0].id, "weather");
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
        fs::write(legacy.join("shell.json"), r#"{"ruta":"%APPDATA%\\NorbannerFtTonyMorony","exe":"norbanner-ft.exe"}"#)?;
        fs::write(legacy.join("plugins/pagina-web/config.json"), "{}")?;
        fs::write(legacy.join("plugins/pagina-web/instancias/principal.json"), "{}")?;
        migrate_dir(&legacy, &dest)?;
        let shell = fs::read_to_string(dest.join("shell.json"))?;
        assert!(shell.contains("Novanner") && shell.contains("novanner.exe"));
        assert!(!shell.contains("NorbannerFtTonyMorony"));
        assert!(dest.join("respaldo-migracion-ft/shell.json").is_file());
        assert!(dest.join("plugins/pagina-web/instancias/principal.json").is_file());
        // A live Novanner config is never overwritten by a second run.
        fs::write(dest.join("shell.json"), "vivo")?;
        migrate_dir(&legacy, &dest)?;
        assert_eq!(fs::read_to_string(dest.join("shell.json"))?, "vivo");
        let _ = fs::remove_dir_all(base);
        Ok(())
    }
}
