//! What the shell shows about the system, gathered from the services and
//! refreshed when they report a change. Drawing only reads this.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use norbanner_shell::{
    apps::App,
    desktops::Desktops,
    icons::IconImage,
    status::{Network, Volume},
    sysinfo::Usage,
    system::Battery,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, SYSTEMTIME, WPARAM},
        Globalization::{GetDateFormatEx, GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            SystemInformation::GetLocalTime,
        },
        UI::WindowsAndMessaging::PostMessageW,
    },
    core::{HSTRING, PCWSTR},
};

use crate::media::Track;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    /// 0 = Sunday.
    pub weekday: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl Clock {
    pub fn now() -> Self {
        Self::now_ms().0
    }

    /// Now, and the milliseconds into its second (for what moves within a
    /// second, as a flip clock's cards).
    pub fn now_ms() -> (Self, u32) {
        // SAFETY: Read-only.
        let t = unsafe { GetLocalTime() };
        (
            Self {
                year: i32::from(t.wYear),
                month: u32::from(t.wMonth),
                day: u32::from(t.wDay),
                weekday: u32::from(t.wDayOfWeek),
                hour: u32::from(t.wHour),
                minute: u32::from(t.wMinute),
                second: u32::from(t.wSecond),
            },
            u32::from(t.wMilliseconds),
        )
    }

    pub fn hour_text(&self, twelve: bool) -> String {
        let hour = if twelve {
            match self.hour % 12 {
                0 => 12,
                h => h,
            }
        } else {
            self.hour
        };
        format!("{hour:02}")
    }
}

/// Formats a date with a Windows date picture ("dddd", "d MMMM", "MMMM yyyy")
/// in the user's locale.
pub fn format_date(year: i32, month: u32, day: u32, picture: &str) -> String {
    let date = SYSTEMTIME {
        wYear: year as u16,
        wMonth: month as u16,
        wDay: day as u16,
        wDayOfWeek: norbanner_core::calendar::weekday(year, month, day) as u16,
        ..Default::default()
    };
    let mut buffer = [0u16; 128];
    // SAFETY: The buffer and picture live for the call.
    let len = unsafe {
        GetDateFormatEx(
            None,
            Default::default(),
            Some(&date),
            &HSTRING::from(picture),
            Some(&mut buffer),
            None,
        )
    };
    String::from_utf16_lossy(&buffer[..(len - 1).max(0) as usize])
}

/// The user's first day of the week, 0 = Sunday.
pub fn first_weekday() -> u32 {
    let mut buffer = [0u16; 4];
    // SAFETY: The buffer is valid for its length.
    let len = unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK, Some(&mut buffer)) };
    if len <= 1 {
        return 1;
    }
    // Windows: 0 = Monday … 6 = Sunday.
    let windows_day = u32::from(buffer[0].saturating_sub(u16::from(b'0'))).min(6);
    (windows_day + 1) % 7
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActiveWindow {
    pub hwnd: isize,
    pub title: String,
    pub app_id: String,
}

/// An app with windows on one virtual desktop.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DesktopApp {
    pub app_id: String,
    pub windows: Vec<isize>,
    /// Its windows on other monitors, when the bar shows only its own.
    pub elsewhere: Vec<isize>,
    /// Pinned to the bar: it shows with no window too.
    pub pinned: bool,
}

impl DesktopApp {
    /// What a click on it does: its windows forward (those of another
    /// monitor when it has none here), or opens it.
    #[must_use]
    pub fn action(&self, desktop: usize) -> crate::actions::Action {
        let windows = if self.windows.is_empty() {
            &self.elsewhere
        } else {
            &self.windows
        };
        if windows.is_empty() {
            crate::actions::Action::Launch(self.app_id.clone())
        } else {
            crate::actions::Action::ActivateApp {
                desktop,
                windows: windows.clone(),
            }
        }
    }
}

/// The apps a bar shows on `monitor`: those with a window on it, and the
/// pinned ones. A window whose monitor is not known shows on every bar.
fn on_monitor(
    apps: &[DesktopApp],
    monitors: &HashMap<isize, isize>,
    monitor: isize,
) -> Vec<DesktopApp> {
    apps.iter()
        .filter_map(|app| {
            let (windows, elsewhere): (Vec<isize>, Vec<isize>) = app
                .windows
                .iter()
                .partition(|hwnd| monitors.get(hwnd).is_none_or(|&m| m == monitor));
            (app.pinned || !windows.is_empty()).then(|| DesktopApp {
                app_id: app.app_id.clone(),
                windows,
                elsewhere,
                pinned: app.pinned,
            })
        })
        .collect()
}

/// The keyboard layouts the user can change between.
#[derive(Default)]
pub struct KeyboardView {
    pub layouts: Vec<norbanner_shell::keyboard::Layout>,
    /// The handle of the one the window in front uses.
    pub current: isize,
}

impl KeyboardView {
    /// What the bar shows; nothing with a single layout, as there is no
    /// choice to show.
    #[must_use]
    pub fn code(&self) -> Option<&str> {
        if self.layouts.len() < 2 {
            return None;
        }
        self.layouts
            .iter()
            .find(|l| l.handle == self.current)
            .or(self.layouts.first())
            .map(|l| l.code.as_str())
    }

    /// The one of the installed layouts an app using `layout` types with:
    /// some report the same keyboard under another country (Mexico for the
    /// Latin American one).
    #[must_use]
    pub fn installed(&self, layout: isize) -> isize {
        let has = |same: &dyn Fn(isize) -> bool| {
            self.layouts
                .iter()
                .map(|l| l.handle)
                .find(|&handle| same(handle))
        };
        has(&|h| h == layout)
            .or_else(|| has(&|h| h as u32 >> 16 == layout as u32 >> 16))
            // The same language: the low ten bits.
            .or_else(|| has(&|h| h as u32 & 0x3FF == layout as u32 & 0x3FF))
            .unwrap_or(layout)
    }

    /// The layout `by` places from the current one, going around.
    #[must_use]
    pub fn step(&self, by: i32) -> Option<isize> {
        let n = self.layouts.len() as i32;
        if n < 2 {
            return None;
        }
        let at = self.layouts.iter().position(|l| l.handle == self.current);
        let next = at.map_or(0, |at| (at as i32 + by).rem_euclid(n));
        self.layouts.get(next as usize).map(|l| l.handle)
    }
}

/// The control centre's timer, running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Countdown {
    pub ends: Instant,
    /// How long it was asked for, with the minutes added since.
    pub total: Duration,
}

/// Everything the modules draw.
#[derive(Default)]
pub struct SystemState {
    pub clock: Clock,
    pub volume: Option<Volume>,
    pub network: Option<Network>,
    pub bluetooth: Option<bool>,
    pub battery: Option<Battery>,
    /// The charger was just plugged in (`true`) or out, and when: the
    /// battery's short animation and notice. Only real changes set it.
    pub plug: Option<(bool, Instant)>,
    pub timer: Option<Countdown>,
    /// The timer ended: when, and how many minutes it was.
    pub timer_done: Option<(Instant, u64)>,
    pub weather: WeatherView,
    pub caps_lock: bool,
    pub num_lock: bool,
    /// The keyboard layouts installed, and the one in use.
    pub keyboard: KeyboardView,
    pub desktops: Desktops,
    /// App ids of the windows on each desktop, in `desktops.list` order.
    pub desktop_apps: Vec<Vec<DesktopApp>>,
    /// The monitor each app window is on (`HMONITOR`).
    pub window_monitors: HashMap<isize, isize>,
    /// The monitors and the number Windows gives each, in that order.
    pub monitors: Vec<(isize, u32)>,
    /// The Windows key is held: the bar's apps show their numbers.
    pub app_numbers: bool,
    /// The only monitor whose bar shows them; `None` for every bar.
    pub numbers_on: Option<isize>,
    pub active: Option<ActiveWindow>,
    pub media: Option<Track>,
    /// Apps running in the background with a tray icon, for the bubble.
    pub tray: Vec<TrayEntry>,
    /// Apps with sound on the default speakers, for the mixer.
    pub mixer: Vec<MixerEntry>,
    /// The speakers and microphones, for the mixer (default first).
    pub outputs: Vec<norbanner_shell::audio_devices::Device>,
    pub inputs: Vec<norbanner_shell::audio_devices::Device>,
    /// The microphone's level while the mixer's test runs.
    pub mic_level: Option<f32>,
    /// The liquid the drip music widgets leave on the desktop.
    pub drip: crate::modules::drip::Liquid,
    /// Every kept note, also those no widget shows.
    pub notes: crate::notes::Notes,
    /// The files kept at hand in the dashboard.
    pub shelf: crate::shelf::Shelf,
    /// The intro or the Game Over, while one fills the screens.
    pub overlay: Option<crate::modules::overlay::Overlay>,
    /// The Wi-Fi panel.
    pub wifi: WifiView,
    /// The Bluetooth panel.
    pub bt_panel: BluetoothView,
    /// Pictures of windows for the windows panel: the image cache key and
    /// the picture, per window handle.
    pub previews: HashMap<isize, (u64, Arc<IconImage>)>,
    /// The playing song's synced lyrics, while the lyrics island is on.
    pub lyrics: Option<LyricsView>,
    pub usage: Usage,
    pub user_name: String,
    pub avatar: Option<Arc<IconImage>>,
    /// The bar's logo; the number changes with each new one (its frames'
    /// image cache keys).
    pub logo: Option<(u32, Arc<Logo>)>,
    /// The currently selected dashboard mascot animation (fork ft
    /// TonyMorony keeps the mascot upstream removed in 0.1.94),
    /// bounded to a few dozen decoded frames and shared across screens.
    pub dashboard_mascot: Vec<Arc<IconImage>>,
    pub dashboard_mascot_version: u64,
    /// The wallpaper, small and blurred, for frosted panels; the number
    /// changes with each new one (the image cache key).
    pub backdrop: Option<(u32, Arc<IconImage>)>,
    /// The wallpaper at the screen's size, for Norbanner's own desktop; the
    /// number changes with each new one.
    pub wallpaper: Option<(u32, Arc<IconImage>)>,
    /// The one it took the place of, while it fades in over it.
    pub wallpaper_before: Option<(u32, Arc<IconImage>, Instant)>,
    /// What stands out in that wallpaper, for the depth clock, with the
    /// wallpaper's number; none when nothing does.
    pub subject: Option<(u32, Option<Arc<norbanner_shell::subject::Subject>>)>,
    /// The playing song's cover as a soft wash of colour, for the music
    /// widgets' backgrounds: the cover's identity and the wash.
    pub ambient: Option<(usize, Arc<IconImage>)>,
    /// The playing song's cover's liveliest colour: the drip, the audio
    /// visualizer and the neon frame take it.
    pub cover_color: Option<norbanner_theme::Color>,
    /// The sound playing, analysed, while something shows it (an audio
    /// visualizer or the neon frame).
    pub spectrum: norbanner_shell::spectrum::Frame,
    /// Claude Code's tokens, for the desktop's Claude widget.
    pub claude: Option<norbanner_shell::claude_usage::Usage>,
    /// Claude Code's plan quota, as its status line last saved it.
    pub claude_quota: Option<norbanner_config::quota::Quota>,
    pub apps: Arc<Vec<App>>,
    pub icons: Icons,
    /// Brightness per HMONITOR, 0–1, for screens that support DDC/CI.
    pub brightness: HashMap<isize, f32>,
    pub started: Option<Instant>,
    /// A newer Norbanner on GitHub (its version), until the user opens
    /// Settings to install it or closes the bubble.
    pub update: Option<String>,
    /// Wallpaper Engine shows one: its (moving) wallpaper has priority and shows
    /// through Norbanner's desktop.
    pub engine: bool,
    /// The animated wallpaper (a GIF, a video) has a frame on the desktop:
    /// the still one is not drawn under it.
    pub live: bool,
    /// What was just done, or why it could not be.
    pub notice: Option<crate::modules::notice::Notice>,
    /// How that update is going.
    pub update_status: crate::modules::update::UpdateStatus,
}

#[derive(Default)]
pub struct WeatherView {
    pub report: Option<crate::weather::Report>,
    pub loading: bool,
    pub error: Option<String>,
    /// When `report` was fetched, to look again once it is stale.
    pub fetched: Option<Instant>,
}

/// The Bluetooth panel's state.
#[derive(Default)]
pub struct BluetoothView {
    /// The last look: the radio, paired devices and those found nearby.
    pub report: Option<norbanner_shell::bluetooth::Report>,
    /// Looking for devices nearby.
    pub searching: bool,
    /// The device whose row is open.
    pub selected: Option<String>,
    /// The device being paired, unpaired, connected or disconnected.
    pub busy: Option<String>,
    /// What went wrong with a device (its id and the words' key).
    pub problem: Option<(String, &'static str)>,
}

/// The Wi-Fi panel's state.
#[derive(Default)]
pub struct WifiView {
    /// The last scan.
    pub report: Option<norbanner_shell::wifi::Report>,
    pub scanning: bool,
    /// The network whose row is open (its buttons, its password field).
    pub selected: Option<String>,
    /// The open row asks for a password.
    pub asks_password: bool,
    /// What is typed in the password field. It lives only while the panel
    /// is open (it is handed to Windows on connecting); never saved or
    /// logged.
    pub password: String,
    /// The password shows as text instead of dots.
    pub reveal: bool,
    /// The network being joined.
    pub joining: Option<String>,
    /// What went wrong joining the open row.
    pub problem: Option<norbanner_shell::wifi::Outcome>,
}

/// What the panel draws of `WifiView`: the password itself only when it
/// is shown, its length otherwise.
pub struct WifiLight {
    pub joining: Option<String>,
    pub asks_password: bool,
    pub problem: Option<norbanner_shell::wifi::Outcome>,
    pub reveal: bool,
    pub length: usize,
    pub shown: String,
}

impl WifiView {
    #[must_use]
    pub fn light(&self) -> WifiLight {
        WifiLight {
            joining: self.joining.clone(),
            asks_password: self.asks_password,
            problem: self.problem,
            reveal: self.reveal,
            length: self.password.chars().count(),
            shown: if self.reveal {
                self.password.clone()
            } else {
                String::new()
            },
        }
    }
}

/// An app in the volume mixer.
#[derive(Clone, Debug)]
pub struct MixerEntry {
    /// Stable id of the app (from its path), for sliders and clicks.
    pub id: u64,
    /// The program's full path.
    pub path: String,
    pub name: String,
    /// 0–1.
    pub level: f32,
    pub muted: bool,
    /// Whether the app is making sound now.
    pub active: bool,
    /// Image cache key of its icon.
    pub key: u64,
    pub icon: Option<Arc<IconImage>>,
}

/// An app in the background apps bubble.
#[derive(Clone)]
pub struct TrayEntry {
    /// The running program, opened again on a click.
    pub path: String,
    /// Image cache key of its icon.
    pub key: u64,
    pub icon: Option<Arc<IconImage>>,
}

/// The lyrics island's content: the song's lines, the one being sung and
/// the one before it, and when they last changed (for the slide between);
/// how many words of the line are sung (for the colour sweep) and since
/// when; and the user's timing correction for this song.
#[derive(Clone)]
pub struct LyricsView {
    pub lines: Arc<Vec<norbanner_core::lyrics::Line>>,
    pub current: Option<usize>,
    pub previous: Option<usize>,
    pub changed: Instant,
    pub words: usize,
    pub previous_words: usize,
    pub word_changed: Instant,
    /// Milliseconds added to the song's position (scroll on the island).
    pub offset_ms: i32,
    /// When the correction last changed: it shows for a moment.
    pub offset_changed: Option<Instant>,
}

/// What the icon worker sends back: the app id, the icon variant it
/// loaded ("" normally; the Recycle Bin's "vacia"/"llena"), where the
/// pixels came from (the bin's diagnostic log), and, if found, its
/// icon and display name.
type Loaded = (String, String, &'static str, Option<(IconImage, String)>);

/// App icons, loaded off the UI thread (the shell can take a quarter of a
/// second per app the first time).
#[derive(Default)]
pub struct Icons {
    loaded: RefCell<HashMap<String, Arc<IconImage>>>,
    names: RefCell<HashMap<String, String>>,
    requested: RefCell<HashSet<String>>,
    tx: Option<Sender<String>>,
    rx: Option<Receiver<Loaded>>,
    /// Fork ft.11: which Recycle Bin variant is current, and when its
    /// state was last checked. The bin's icon depends on empty vs
    /// full; without this it was cached (memory forever, disk for the
    /// day) and never updated after emptying. 0.3.1: the variant now
    /// also decides which pixels are loaded (explicit empty/full icon,
    /// never the generic item icon, which is always the full artwork)
    /// and which GPU cache key they paint under.
    recycle_variant: RefCell<Option<norbanner_core::recycle::Variant>>,
    recycle_checked: RefCell<Option<Instant>>,
    /// A failed bin query/load is logged once per streak, and a failed
    /// load is retried after a pause instead of every second.
    recycle_query_failed: RefCell<bool>,
    recycle_retry_at: RefCell<Option<Instant>>,
}

/// Message the icon worker posts to the control window when icons arrive.
pub const WM_ICONS: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 40;

impl Icons {
    pub fn start(&mut self, notify: HWND) {
        let (tx, worker_rx) = mpsc::channel::<String>();
        let (worker_tx, rx) = mpsc::channel();
        let notify = notify.0 as isize;
        let cache_dir = norbanner_config::data_dir().join("icons");
        let spawned = thread::Builder::new().name("icons".into()).spawn(move || {
            // SAFETY: Initializes COM for this worker thread only.
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            crate::pace::in_background();
            let cache = norbanner_shell::icon_cache::IconCache::new(cache_dir);
            while let Ok(request) = worker_rx.recv() {
                // "id\u{1}variant" asks for a state variant of the
                // icon (Recycle Bin empty/full); plain ids as before.
                let (id, variant) = match request.split_once('\u{1}') {
                    Some((id, variant)) => (id.to_string(), variant.to_string()),
                    None => (request, String::new()),
                };
                // The Recycle Bin is never disk-cached and never loaded
                // as the generic item icon: that artwork is always the
                // full bin (the DefaultIcon default value), whatever
                // the state, which is why 0.3.0 still showed full
                // after emptying with every cache invalidated. Load
                // the explicit empty/full icon for the variant asked
                // for; a variant-less request (raced ahead of the
                // first state query) resolves the state here and
                // answers with the variant it actually loaded.
                let (variant, source, icon) = if id == norbanner_shell::desktop_items::RECYCLE_BIN {
                    let variant =
                        norbanner_core::recycle::Variant::parse(&variant).unwrap_or_else(|| {
                            let query = norbanner_shell::desktop_items::recycle_bin_query();
                            norbanner_core::recycle::Variant::from_items(query.items)
                        });
                    let loaded = norbanner_shell::icons::recycle_bin_icon(variant, 64);
                    let (source, icon) = match loaded {
                        Some((mut icon, source)) => {
                            norbanner_shell::icons::tidy(&mut icon);
                            (
                                source,
                                Some((icon, norbanner_shell::names::display_name(&id))),
                            )
                        }
                        None => ("none", None),
                    };
                    (variant.as_str().to_string(), source, icon)
                } else {
                    let icon = cache.get_variant(&id, &variant, 64).ok().map(|mut visual| {
                        norbanner_shell::icons::tidy(&mut visual.icon);
                        (visual.icon, visual.name)
                    });
                    (variant, "", icon)
                };
                if worker_tx.send((id, variant, source, icon)).is_err() {
                    break;
                }
                // SAFETY: Posting to a window handle is safe even if it
                // has been destroyed meanwhile.
                unsafe {
                    let _ =
                        PostMessageW(Some(HWND(notify as *mut _)), WM_ICONS, WPARAM(0), LPARAM(0));
                }
            }
        });
        if spawned.is_ok() {
            self.tx = Some(tx);
            self.rx = Some(rx);
        }
    }

    /// The GPU image-cache key `app_id`'s icon paints under: the plain
    /// key, except the Recycle Bin, whose empty and full variants get
    /// different keys so no surface (desktop, bar, launcher, shelf,
    /// folder, window list) can repaint the other variant's bitmap.
    pub fn key(&self, app_id: &str) -> u64 {
        if app_id == norbanner_shell::desktop_items::RECYCLE_BIN {
            norbanner_core::recycle::image_key(app_id, *self.recycle_variant.borrow())
        } else {
            image_key(app_id)
        }
    }

    /// Asks the worker for `app_id`'s icon unless it is loaded or
    /// already on its way. The bin is always asked for by variant.
    fn request(&self, app_id: &str) {
        if self.loaded.borrow().contains_key(app_id)
            || !self.requested.borrow_mut().insert(app_id.to_string())
        {
            return;
        }
        if let Some(tx) = &self.tx {
            let request = if app_id == norbanner_shell::desktop_items::RECYCLE_BIN {
                match *self.recycle_variant.borrow() {
                    Some(variant) => format!("{app_id}\u{1}{}", variant.as_str()),
                    None => app_id.to_string(),
                }
            } else {
                app_id.to_string()
            };
            let _ = tx.send(request);
        }
    }

    /// The icon of `app_id`, asking the worker for it the first time.
    pub fn get(&self, app_id: &str) -> Option<Arc<IconImage>> {
        if app_id == norbanner_shell::desktop_items::RECYCLE_BIN {
            // At most one state query a second from the draw path; the
            // once-a-second tick also refreshes it (see `second`),
            // so the flip is seen even when nothing is being drawn.
            let stale = self
                .recycle_checked
                .borrow()
                .is_none_or(|at| at.elapsed() > Duration::from_secs(1));
            if stale {
                self.refresh_recycle_bin();
            }
        }
        if let Some(icon) = self.loaded.borrow().get(app_id) {
            return Some(icon.clone());
        }
        self.request(app_id);
        None
    }

    /// Re-checks empty vs full (all drives) and, when it flipped —
    /// including the first known state — drops the old variant's
    /// pixels and GPU bitmaps, requests the explicit icon of the new
    /// variant, and logs the transition. Returns whether the state
    /// changed; the caller then marks every surface dirty so the cell
    /// repaints at once (placeholder for a frame, then the worker's
    /// answer repaints again through WM_ICONS). Called once a second
    /// from the second tick whether or not the desktop layer exists,
    /// so emptying from Novanner or Explorer, or deleting a file,
    /// flips the icon everywhere within about a second.
    pub fn refresh_recycle_bin(&self) -> bool {
        *self.recycle_checked.borrow_mut() = Some(Instant::now());
        let id = norbanner_shell::desktop_items::RECYCLE_BIN;
        let query = norbanner_shell::desktop_items::recycle_bin_query();
        if !query.ok() {
            if !*self.recycle_query_failed.borrow() {
                *self.recycle_query_failed.borrow_mut() = true;
                norbanner_shell::log::line(&format!(
                    "recycle-bin: query failed hr={:#010x}; keeping variant={}",
                    query.hr,
                    self.recycle_variant
                        .borrow()
                        .map_or("none", |variant| variant.as_str())
                ));
            }
            return false;
        }
        *self.recycle_query_failed.borrow_mut() = false;
        let variant = norbanner_core::recycle::Variant::from_items(query.items);
        let current = *self.recycle_variant.borrow();
        if !norbanner_core::recycle::changed(current, variant) {
            // Same state: self-heal if the icon never arrived (a failed
            // load, a discarded stale answer) and no surface is drawing
            // to ask again, with a pause between retries.
            let retry_due = self
                .recycle_retry_at
                .borrow()
                .is_none_or(|at| Instant::now() >= at);
            if retry_due {
                self.request(id);
            }
            return false;
        }
        *self.recycle_variant.borrow_mut() = Some(variant);
        self.loaded.borrow_mut().remove(id);
        self.requested.borrow_mut().remove(id);
        *self.recycle_retry_at.borrow_mut() = None;
        // Every GPU key the bin could have painted under: plain (old
        // surfaces) and both variants. With per-variant keys a repaint
        // cannot reuse the old bitmap anyway; forgetting also frees it.
        crate::render::paint::forget_image(image_key(id));
        for other in [
            norbanner_core::recycle::Variant::Empty,
            norbanner_core::recycle::Variant::Full,
        ] {
            crate::render::paint::forget_image(norbanner_core::recycle::image_key(id, Some(other)));
        }
        norbanner_shell::log::line(&format!(
            "recycle-bin: state items={} size={} variant={} (was {});              invalidated memory+GPU, requesting explicit icon, repainting all surfaces",
            query.items,
            query.size,
            variant.as_str(),
            current.map_or("none", |variant| variant.as_str())
        ));
        self.request(id);
        true
    }

    /// The app's display name ("Google Chrome"), once its icon was loaded.
    pub fn name(&self, app_id: &str) -> Option<String> {
        let _ = self.get(app_id);
        self.names.borrow().get(app_id).cloned()
    }

    /// Takes in icons the worker finished. Returns whether any arrived
    /// (the caller then marks every surface dirty, desktop and bar).
    pub fn receive(&mut self) -> bool {
        let Some(rx) = &self.rx else { return false };
        let mut any = false;
        while let Ok((id, variant, source, icon)) = rx.try_recv() {
            if id == norbanner_shell::desktop_items::RECYCLE_BIN {
                let answer = norbanner_core::recycle::Variant::parse(&variant);
                let current = *self.recycle_variant.borrow();
                if current.is_none() {
                    // The worker resolved the state itself (the request
                    // raced ahead of the first query): adopt it, so
                    // this icon and its GPU key agree from the start.
                    *self.recycle_variant.borrow_mut() = answer;
                } else if !norbanner_core::recycle::accepts(current, answer) {
                    // A previous state's answer landing late (or a
                    // variant-less one) must not overwrite the current
                    // variant's icon and freeze it until the next flip.
                    norbanner_shell::log::line(&format!(
                        "recycle-bin: discarded stale icon answer variant={} current={}",
                        if variant.is_empty() { "none" } else { &variant },
                        current.map_or("none", |variant| variant.as_str())
                    ));
                    continue;
                }
                match &icon {
                    Some((image, _)) => norbanner_shell::log::line(&format!(
                        "recycle-bin: icon loaded variant={} source={} {}x{}; repainting all surfaces",
                        variant, source, image.width, image.height
                    )),
                    None => {
                        *self.recycle_retry_at.borrow_mut() =
                            Some(Instant::now() + Duration::from_secs(5));
                        norbanner_shell::log::line(&format!(
                            "recycle-bin: icon load failed variant={} source={}; retry in 5s",
                            variant, source
                        ));
                    }
                }
            }
            if let Some((icon, name)) = icon {
                if !name.is_empty() {
                    self.names.borrow_mut().insert(id.clone(), name);
                }
                self.loaded.borrow_mut().insert(id, Arc::new(icon));
                any = true;
            } else {
                // Failed load: allow a later get() to ask again instead
                // of leaving the id requested forever.
                self.requested.borrow_mut().remove(&id);
            }
        }
        any
    }
}

/// The bar's logo: a still picture, or the frames of an animated GIF.
pub struct Logo {
    /// The pictures, all of one size; a still logo has one.
    pub frames: Vec<IconImage>,
    /// How long each frame shows, in milliseconds; empty for a still logo.
    pub delays: Vec<u32>,
    /// When it started moving.
    pub start: Instant,
    /// The bundled logo, which is drawn as it is: only the user's image takes
    /// the corners chosen in Settings. (Norbanner 0.2.23.)
    pub own: bool,
}

impl Logo {
    /// The frame shown at `now`, and the milliseconds until the next one.
    pub fn frame(&self, now: Instant) -> (usize, u32) {
        let elapsed = now.saturating_duration_since(self.start).as_millis();
        norbanner_core::anim::frame_at(&self.delays, u64::try_from(elapsed).unwrap_or(u64::MAX))
    }
}

/// A stable cache key for an image identified by text.
pub fn image_key(text: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

impl SystemState {
    /// The apps on each desktop as the bar of `monitor` shows them.
    #[must_use]
    pub fn bar_apps(
        &self,
        config: &norbanner_config::Config,
        monitor: isize,
    ) -> Vec<Vec<DesktopApp>> {
        if !self.bars_differ(config) {
            return self.desktop_apps.clone();
        }
        self.desktop_apps
            .iter()
            .map(|apps| on_monitor(apps, &self.window_monitors, monitor))
            .collect()
    }

    /// Whether each monitor's bar shows its own apps.
    #[must_use]
    pub fn bars_differ(&self, config: &norbanner_config::Config) -> bool {
        config.bar.workspaces.per_monitor && self.monitors.len() > 1
    }

    /// The monitor after `monitor` and its number, going around; `None`
    /// with a single one.
    #[must_use]
    pub fn next_monitor(&self, monitor: isize) -> Option<(isize, u32)> {
        let at = self.monitors.iter().position(|(m, _)| *m == monitor)?;
        (self.monitors.len() > 1).then(|| self.monitors[(at + 1) % self.monitors.len()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_bar_shows_its_monitors_apps() {
        let app = |id: &str, windows: &[isize], pinned| DesktopApp {
            app_id: id.into(),
            windows: windows.to_vec(),
            pinned,
            ..Default::default()
        };
        let apps = [
            app("pin", &[], true),
            app("both", &[1, 2], false),
            app("second", &[3], false),
            app("pin-second", &[4], true),
            app("unknown", &[5], false),
        ];
        let monitors = HashMap::from([(1, 10), (2, 20), (3, 20), (4, 20)]);
        let ids = |list: &[DesktopApp]| -> Vec<String> {
            list.iter().map(|a| a.app_id.clone()).collect()
        };
        let first = on_monitor(&apps, &monitors, 10);
        assert_eq!(ids(&first), ["pin", "both", "pin-second", "unknown"]);
        assert_eq!(
            (&first[1].windows, &first[1].elsewhere),
            (&vec![1], &vec![2])
        );
        // Open on the other monitor only: a click goes to that window.
        assert!(first[2].windows.is_empty());
        assert_eq!(
            first[2].action(0),
            crate::actions::Action::ActivateApp {
                desktop: 0,
                windows: vec![4]
            }
        );
        let second = on_monitor(&apps, &monitors, 20);
        assert_eq!(
            ids(&second),
            ["pin", "both", "second", "pin-second", "unknown"]
        );
    }

    #[test]
    fn the_next_monitor_goes_around() {
        let mut state = SystemState {
            monitors: vec![(10, 1)],
            ..Default::default()
        };
        assert_eq!(state.next_monitor(10), None);
        state.monitors.push((20, 2));
        assert_eq!(state.next_monitor(10), Some((20, 2)));
        assert_eq!(state.next_monitor(20), Some((10, 1)));
        assert_eq!(state.next_monitor(99), None);
    }

    #[test]
    fn keyboards_step_around_and_match_other_countries() {
        let layout = |handle| norbanner_shell::keyboard::Layout {
            handle,
            name: String::new(),
            language: String::new(),
            code: String::new(),
        };
        let view = KeyboardView {
            layouts: vec![layout(0x080A_240A), layout(0x0409_0409)],
            current: 0x0409_0409,
        };
        assert_eq!(view.step(1), Some(0x080A_240A));
        assert_eq!(view.step(-1), Some(0x080A_240A));
        assert_eq!(view.installed(0x080A_080A), 0x080A_240A);
        assert_eq!(view.installed(0x040A_0C0A), 0x080A_240A);
        assert_eq!(view.installed(0x0409_0409), 0x0409_0409);
        assert_eq!(view.installed(0x0407_0407), 0x0407_0407);
    }
}
