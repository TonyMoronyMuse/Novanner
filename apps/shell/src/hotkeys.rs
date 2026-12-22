//! Global shortcuts.
//!
//! Tapping the Windows key on its own toggles the launcher, as tapping
//! Super does on Caelestia. A low-level keyboard hook sees the key go down
//! and up with nothing in between; it then holds the release back and sends
//! an unassigned key and only then the release, so Explorer sees "Windows +
//! something" and does not open Start. Sent after the real release, the
//! unassigned key came too late in some apps: Start showed for a moment.
//! Every other Windows shortcut keeps working.
//!
//! Other shortcuts (`alt+space`, `ctrl+alt+end` …) use `RegisterHotKey`.
//!
//! Windows' own taskbar stays hidden while Norbanner runs, but it can still
//! end up with the keyboard focus (after a click on the desktop, Win+D, or
//! when the window in front closes), with its Start button selected: Enter
//! or Space then "pressed" that button and opened Start. Those two keys are
//! kept from the hidden taskbar.
//!
//! Win+1 … Win+9 open the bar's apps, as Windows' taskbar would if it
//! showed; Ctrl+Win+digit goes to a workspace.
//!
//! Win+Space goes to the shell while it shows the keyboard language, for its
//! own switcher to answer instead of Windows'.
//!
//! 0.7.7: the hook lives on its own thread. On the main thread, a long
//! render, a modal menu or a plugin sync could keep it from answering
//! within Windows' low-level-hook timeout; Windows then skipped the
//! callback for that key, the real Win release reached Explorer
//! unmasked and its Start flashed for a second before the shell
//! replaced it. The hook thread only runs this callback and a
//! watchdog that reinstalls the hook every 30 s (Windows can drop a
//! low-level hook silently after timeouts, with no way to ask).
//!
//! While Norbanner's sliders are on, the volume keys go to the shell, not
//! to Windows: Windows would show its own indicator for a frame or two
//! before the shell could hide it.

use std::{
    env,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS,
            KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
            MOD_SHIFT, MOD_WIN, RegisterHotKey, SendInput, UnregisterHotKey, VIRTUAL_KEY,
            VK_CAPITAL, VK_CONTROL, VK_DOWN, VK_LEFT, VK_LWIN, VK_MENU, VK_NUMLOCK, VK_RETURN,
            VK_RIGHT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_UP, VK_VOLUME_DOWN, VK_VOLUME_MUTE,
            VK_VOLUME_UP,
        },
        WindowsAndMessaging::{
            CallNextHookEx, GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowTextW,
            GetWindowThreadProcessId, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG,
            MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, PostThreadMessageW, QS_ALLINPUT,
            SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT,
            WM_SYSKEYDOWN, WM_SYSKEYUP,
        },
    },
};

use crate::events::{self, Event};

/// An unassigned virtual key that masks the Windows key's release.
const MASK_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

static SUPER_TAP: AtomicBool = AtomicBool::new(false);
/// Star Play waits for PLAY: Enter and Space press it.
static STAR_PLAY: AtomicBool = AtomicBool::new(false);

/// Whether Enter and Space press Star Play's PLAY.
pub fn set_star_play(waiting: bool) {
    STAR_PLAY.store(waiting, Ordering::Relaxed);
}
/// The volume keys change the volume through the shell (see the top).
static VOLUME_KEYS: AtomicBool = AtomicBool::new(false);
/// Win+Space changes the keyboard language through the shell.
static LANGUAGE_KEY: AtomicBool = AtomicBool::new(false);
/// See [`set_numbers_shown`].
static NUMBERS_SHOWN: AtomicBool = AtomicBool::new(false);
/// Which Windows keys are down: bit 0 = left, bit 1 = right. Tracked
/// apart so pressing both and letting one go is not a tap, and a
/// release whose press was never seen can be told from a real tap.
static WIN_KEYS: AtomicU8 = AtomicU8::new(0);

fn win_down() -> bool {
    WIN_KEYS.load(Ordering::Relaxed) != 0
}
static TRACE_ARROW_DOWN: AtomicBool = AtomicBool::new(false);
static WIN_ALONE: AtomicBool = AtomicBool::new(false);
/// Workspace (1-based) asked for with Ctrl+Win+digit, switched to once Windows
/// key is released (switching sends Ctrl+Win+arrows, which must not mix
/// with the Win key still held). 0 = none.
static PENDING_WORKSPACE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// The digit key whose release must be swallowed too.
static SWALLOWED: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

pub const HOTKEY_LAUNCHER: i32 = 1;
pub const HOTKEY_SESSION: i32 = 2;
/// Shortcuts of launcher commands have ids from here on, in the order they
/// were given to [`Hooks::configure`].
pub const HOTKEY_COMMANDS: i32 = 100;

/// Whether the shell takes the volume keys from Windows.
pub fn set_volume_keys(enabled: bool) {
    VOLUME_KEYS.store(enabled, Ordering::Relaxed);
}

/// Whether the shell answers Win+Space instead of Windows.
pub fn set_language_key(enabled: bool) {
    LANGUAGE_KEY.store(enabled, Ordering::Relaxed);
}

/// See [`set_language_key`].
pub fn language_key() -> bool {
    LANGUAGE_KEY.load(Ordering::Relaxed)
}

/// Whether the Windows key alone opens the shell's launcher.
pub fn super_opens_launcher() -> bool {
    SUPER_TAP.load(Ordering::Relaxed)
}

/// The bar's apps show their numbers: the Windows key was held to see them,
/// so letting go of it opens nothing.
pub fn set_numbers_shown(shown: bool) {
    NUMBERS_SHOWN.store(shown, Ordering::Relaxed);
}

/// Whether a Windows key is down: its real state, not what the hook
/// remembers, as it can miss a release.
pub fn win_held() -> bool {
    // SAFETY: Reads key states.
    [VK_LWIN, VK_RWIN]
        .into_iter()
        .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}

/// The volume step a key asks for: +1, −1, or 0 for mute.
fn volume_key(vk: VIRTUAL_KEY) -> Option<i32> {
    match vk {
        VK_VOLUME_UP => Some(1),
        VK_VOLUME_DOWN => Some(-1),
        VK_VOLUME_MUTE => Some(0),
        _ => None,
    }
}

/// Logs an anomaly at most once every 10 s per slot, so a stuck
/// condition cannot fill `novanner.log`. No window titles or other
/// personal data: only what the hook itself saw.
fn log_anomaly(slot: usize, message: &str) {
    static LAST: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let last = LAST[slot].load(Ordering::Relaxed);
    if now.saturating_sub(last) < 10_000 {
        return;
    }
    if LAST[slot]
        .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
        .is_ok()
    {
        norbanner_shell::log::line(message);
    }
}

/// What a Windows key release means.
#[derive(Debug, PartialEq, Eq)]
enum WinUp {
    /// Let Explorer see it: a chord (Win+letter…) or the launcher is
    /// not on the Windows key.
    Pass,
    /// Mask it so Start does not open, but open nothing: the other
    /// Windows key is still down, the numbers were showing, or the
    /// press was never seen (it may have been a chord whose press
    /// another hook ate; masking keeps Start from flashing and the
    /// user can tap again).
    MaskOnly,
    /// Mask it and toggle the launcher: a tap on its own.
    MaskTap,
    /// Mask it and switch to this workspace (0-based).
    MaskWorkspace(usize),
}

/// The release decision, pure so it can be tested without Windows.
/// `keys_before` is [`WIN_KEYS`] before this release, `bit` the key
/// released (1 = left, 2 = right).
fn win_up_decision(
    keys_before: u8,
    bit: u8,
    alone: bool,
    super_tap: bool,
    numbers_shown: bool,
    pending_workspace: usize,
) -> WinUp {
    if keys_before & bit == 0 {
        // A release with no press seen. A workspace asked for with
        // Ctrl+Win+digit still goes through; a bare tap does not,
        // because it may have been a chord.
        if pending_workspace > 0 {
            return WinUp::MaskWorkspace(pending_workspace - 1);
        }
        return if super_tap {
            WinUp::MaskOnly
        } else {
            WinUp::Pass
        };
    }
    if keys_before & !bit != 0 {
        // The other Windows key is still down: not the end of the
        // press yet, and Explorer must not see a lone release.
        return WinUp::MaskOnly;
    }
    if pending_workspace > 0 {
        return WinUp::MaskWorkspace(pending_workspace - 1);
    }
    if alone && super_tap {
        return if numbers_shown {
            WinUp::MaskOnly
        } else {
            WinUp::MaskTap
        };
    }
    WinUp::Pass
}

pub struct Hooks {
    hwnd: HWND,
    registered: Vec<i32>,
    /// The keyboard hook's own thread (see the module docs) and its
    /// id, to ask it to stop.
    hook_thread: Option<thread::JoinHandle<()>>,
    hook_thread_id: u32,
}

fn send_mask() {
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: MASK_KEY,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    // SAFETY: The array lives for the duration of the call.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent != inputs.len() as u32 {
        log_anomaly(
            1,
            &format!(
                "tecla Windows: la máscara se envió a medias ({sent}/{}); Inicio puede destellar",
                inputs.len()
            ),
        );
    }
}

/// Whether the window in front runs as administrator, cached by
/// process: opening its token on every Windows key release was work
/// the hook callback should not do.
fn foreground_elevated() -> bool {
    static CACHE: Mutex<(u32, bool)> = Mutex::new((0, false));
    // SAFETY: Read-only queries on the foreground window.
    let pid = unsafe {
        let window = GetForegroundWindow();
        if window.is_invalid() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(window, Some(&mut pid));
        pid
    };
    if pid == 0 {
        return false;
    }
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if cache.0 != pid {
        *cache = (pid, norbanner_shell::launcher::process_is_elevated(pid));
    }
    cache.1
}

/// Ends a Windows key press without opening Start: the unassigned key, then
/// the release (`vk`, `scan`) held back from Explorer, in that order.
/// `false` when that cannot be done and the real release must go on: input
/// sent to a program running as administrator is dropped (UIPI), and the
/// Windows key would stay down.
fn release_masked(vk: VIRTUAL_KEY, scan: u32) -> bool {
    static ELEVATED: OnceLock<bool> = OnceLock::new();
    let elevated = *ELEVATED
        .get_or_init(|| norbanner_shell::launcher::process_is_elevated(std::process::id()));
    if !elevated && foreground_elevated() {
        // UIPI drops the injected release: the real one must go on
        // or the key would stay down. Start may flash; the shell
        // watches for it and replaces it (see `replace_start_menu`).
        log_anomaly(
            0,
            "tecla Windows: la ventana del frente es de administrador y no se pudo enmascarar la liberación; Inicio puede destellar",
        );
        send_mask();
        return false;
    }
    let key = |vk: VIRTUAL_KEY, scan: u32, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan as u16,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [
        key(MASK_KEY, 0, KEYBD_EVENT_FLAGS(0)),
        key(MASK_KEY, 0, KEYEVENTF_KEYUP),
        key(vk, scan, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY),
    ];
    // SAFETY: The array lives for the duration of the call.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent != inputs.len() as u32 {
        log_anomaly(
            1,
            &format!(
                "tecla Windows: la liberación enmascarada se envió a medias ({sent}/{}); Inicio puede destellar",
                inputs.len()
            ),
        );
    }
    sent == inputs.len() as u32
}

/// Whether the window in front is Windows' (hidden) taskbar.
fn taskbar_in_front() -> bool {
    let mut name = [0u16; 32];
    // SAFETY: Read-only queries into a bounded local buffer.
    let len = unsafe { GetClassNameW(GetForegroundWindow(), &mut name) }.max(0) as usize;
    let name = String::from_utf16_lossy(&name[..len]);
    name == "Shell_TrayWnd" || name == "Shell_SecondaryTrayWnd"
}

fn key_trace_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| env::var("NORBANNER_KEY_TRACE").is_ok_and(|value| value == "1"))
}

fn is_trace_key(vk: u16) -> bool {
    matches!(vk, 0x5B | 0x5C | 0x25..=0x28 | 0x10..=0x12 | 0xA0..=0xA5)
}

/// Captures the foreground window and its monitor work area. Called only
/// when key tracing is explicitly enabled.
fn foreground_snapshot() -> String {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return "foreground=none".to_string();
    }

    let mut class = [0u16; 128];
    let class_len = unsafe { GetClassNameW(hwnd, &mut class) }.max(0) as usize;
    let mut title = [0u16; 512];
    let title_len = unsafe { GetWindowTextW(hwnd, &mut title) }.max(0) as usize;
    let mut rect = RECT::default();
    let rect_text = if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
        format!("{},{},{},{}", rect.left, rect.top, rect.right, rect.bottom)
    } else {
        "unavailable".to_string()
    };

    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let work_text = if monitor.is_invalid() {
        "unavailable".to_string()
    } else {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            format!(
                "{},{},{},{}",
                info.rcWork.left, info.rcWork.top, info.rcWork.right, info.rcWork.bottom
            )
        } else {
            "unavailable".to_string()
        }
    };

    format!(
        "hwnd={} class={:?} title={:?} rect={} work={}",
        hwnd.0 as isize,
        String::from_utf16_lossy(&class[..class_len]),
        String::from_utf16_lossy(&title[..title_len]),
        rect_text,
        work_text
    )
}

/// Tracing wraps the real callback so timing and decisions include every
/// early-return path without changing the hook's input handling.
unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if !key_trace_enabled() {
        // SAFETY: Tracing is disabled; use the original callback directly.
        let started = Instant::now();
        let result = unsafe { keyboard_inner(code, wparam, lparam).0 };
        // A slow callback is what makes Windows skip the hook (see
        // the module docs): leave a trace in the log if it happens.
        let took = started.elapsed();
        if took > Duration::from_millis(50) {
            log_anomaly(
                3,
                &format!(
                    "tecla Windows: el hook tardó {} ms en responder; Windows puede saltárselo",
                    took.as_millis()
                ),
            );
        }
        return result;
    }
    let started = std::time::Instant::now();
    let trace = if code == HC_ACTION as i32 {
        // SAFETY: For HC_ACTION, lparam points to a KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let vk = info.vkCode as u16;
        is_trace_key(vk).then(|| {
            let message = wparam.0 as u32;
            let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            let up = message == WM_KEYUP || message == WM_SYSKEYUP;
            let win_before = win_down();
            let async_key = unsafe { GetAsyncKeyState(i32::from(vk)) };
            let async_left = unsafe { GetAsyncKeyState(i32::from(VK_LWIN.0)) };
            let async_right = unsafe { GetAsyncKeyState(i32::from(VK_RWIN.0)) };
            let arrow_with_win =
                matches!(vk, 0x25..=0x28) && (win_before || async_left < 0 || async_right < 0);
            let snapshot = if matches!(vk, 0x25..=0x28) && up {
                TRACE_ARROW_DOWN.store(false, Ordering::Relaxed);
                None
            } else if arrow_with_win && down && !TRACE_ARROW_DOWN.swap(true, Ordering::Relaxed) {
                Some(foreground_snapshot())
            } else {
                None
            };
            (
                vk,
                info.flags.0,
                down,
                up,
                win_before,
                async_key,
                async_left,
                async_right,
                snapshot,
            )
        })
    } else {
        None
    };

    // SAFETY: The original callback owns the hook event and handles all
    // existing shortcut behavior unchanged.
    let (result, swallowed) = unsafe { keyboard_inner(code, wparam, lparam) };

    if let Some((vk, flags, down, up, win_before, async_key, async_left, async_right, snapshot)) =
        trace
    {
        let win_after = win_down();
        let decision = if swallowed { "swallow" } else { "pass" };
        norbanner_shell::log::line(&format!(
            "key-trace vk=0x{vk:02X} flags=0x{flags:02X} injected={} extended={} action={} WIN_DOWN={win_before}->{win_after} async_vk=0x{:04X} async_lwin=0x{:04X} async_rwin=0x{:04X} decision={decision} callback_us={}",
            flags & LLKHF_INJECTED.0 != 0,
            flags & 0x01 != 0,
            if down {
                "down"
            } else if up {
                "up"
            } else {
                "other"
            },
            async_key as u16,
            async_left as u16,
            async_right as u16,
            started.elapsed().as_micros()
        ));
        if let Some(before) = snapshot {
            norbanner_shell::log::line(&format!("key-trace snap-before {before}"));
            let _ = thread::Builder::new()
                .name("norbanner-key-trace".into())
                .spawn(|| {
                    thread::sleep(Duration::from_millis(300));
                    norbanner_shell::log::line(&format!(
                        "key-trace snap-after {}",
                        foreground_snapshot()
                    ));
                });
        }
    }

    result
}

unsafe fn keyboard_inner(code: i32, wparam: WPARAM, lparam: LPARAM) -> (LRESULT, bool) {
    if code == HC_ACTION as i32 {
        // SAFETY: For HC_ACTION, lparam points to a KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let injected = info.flags.0 & LLKHF_INJECTED.0 != 0;
        let vk = VIRTUAL_KEY(info.vkCode as u16);
        let message = wparam.0 as u32;
        let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
        let up = message == WM_KEYUP || message == WM_SYSKEYUP;
        // Windows owns Win+Arrow (Snap) and Ctrl+Win+Arrow (virtual
        // desktops). Let those chords pass before any of our shortcut
        // bookkeeping so they cannot be swallowed by stale hook state.
        let win_held_now = win_down()
            // Recover if another low-level hook consumed the Win key-up before
            // our hook saw it; otherwise Win+Arrow handling becomes stateful.
            || unsafe { GetAsyncKeyState(i32::from(VK_LWIN.0)) < 0 }
            || unsafe { GetAsyncKeyState(i32::from(VK_RWIN.0)) < 0 };
        if matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) && win_held_now {
            WIN_ALONE.store(false, Ordering::Relaxed);
            // SAFETY: The system chord is forwarded unchanged.
            return (unsafe { CallNextHookEx(None, code, wparam, lparam) }, false);
        }
        // Injected ones too: many keyboards' media keys arrive that way
        // (translated by a driver or Windows' HID service, scan code 0).
        // The shell never injects volume keys itself.
        if VOLUME_KEYS.load(Ordering::Relaxed)
            && let Some(step) = volume_key(vk)
        {
            // Held down, the key repeats: one step per repeat.
            if down {
                events::push(Event::VolumeKey(step));
            }
            return (LRESULT(1), true);
        }
        if !injected && STAR_PLAY.load(Ordering::Relaxed) && (vk == VK_RETURN || vk == VK_SPACE) {
            if down {
                events::push(Event::Service(crate::app::WM_STAR_PLAY));
            }
            return (LRESULT(1), true);
        }
        // Star Play's arrows move between YES and NO.
        if !injected
            && STAR_PLAY.load(Ordering::Relaxed)
            && matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN)
        {
            if down {
                events::push(Event::Service(crate::app::WM_STAR_TOGGLE));
            }
            return (LRESULT(1), true);
        }
        if !injected {
            // Enter and Space never reach the hidden taskbar (see the top).
            // Injected ones still do: opening the hidden icons sends Enter.
            if (vk == VK_RETURN || vk == VK_SPACE) && !win_down() && taskbar_in_front() {
                return (LRESULT(1), true);
            }
            let is_win = vk == VK_LWIN || vk == VK_RWIN;
            if is_win && down {
                let bit = if vk == VK_LWIN { 1 } else { 2 };
                let before = WIN_KEYS.fetch_or(bit, Ordering::Relaxed);
                if before == 0 {
                    WIN_ALONE.store(true, Ordering::Relaxed);
                    events::push(Event::WinKey(true));
                }
            } else if is_win && up {
                let bit = if vk == VK_LWIN { 1 } else { 2 };
                let before = WIN_KEYS.fetch_and(!bit, Ordering::Relaxed);
                if before & !bit == 0 {
                    events::push(Event::WinKey(false));
                }
                let workspace = PENDING_WORKSPACE.load(Ordering::Relaxed);
                let decision = win_up_decision(
                    before,
                    bit,
                    WIN_ALONE.load(Ordering::Relaxed),
                    SUPER_TAP.load(Ordering::Relaxed),
                    NUMBERS_SHOWN.load(Ordering::Relaxed),
                    workspace,
                );
                if before & bit == 0 && decision == WinUp::MaskOnly {
                    log_anomaly(
                        2,
                        "tecla Windows: liberación sin pulsación vista; se enmascara para que Inicio no destelle",
                    );
                }
                match decision {
                    WinUp::Pass => {
                        WIN_ALONE.store(false, Ordering::Relaxed);
                    }
                    WinUp::MaskOnly => {
                        if before & !bit == 0 {
                            WIN_ALONE.store(false, Ordering::Relaxed);
                            PENDING_WORKSPACE.store(0, Ordering::Relaxed);
                        }
                        if release_masked(vk, info.scanCode) {
                            return (LRESULT(1), true);
                        }
                    }
                    WinUp::MaskTap => {
                        WIN_ALONE.store(false, Ordering::Relaxed);
                        events::push(Event::SuperTap);
                        if release_masked(vk, info.scanCode) {
                            return (LRESULT(1), true);
                        }
                    }
                    WinUp::MaskWorkspace(index) => {
                        WIN_ALONE.store(false, Ordering::Relaxed);
                        PENDING_WORKSPACE.store(0, Ordering::Relaxed);
                        events::push(Event::Workspace(index));
                        if release_masked(vk, info.scanCode) {
                            return (LRESULT(1), true);
                        }
                    }
                }
            } else if down {
                WIN_ALONE.store(false, Ordering::Relaxed);
                if vk == VK_SPACE && LANGUAGE_KEY.load(Ordering::Relaxed) {
                    // The key's real state, not what the hook remembers: a
                    // release it missed must not eat the spaces typed later.
                    // SAFETY: Reads key states.
                    let held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
                    let win = win_held();
                    let repeat = SWALLOWED.load(Ordering::Relaxed) == vk.0;
                    // Held down it repeats: one step per press.
                    if win && !repeat {
                        SWALLOWED.store(vk.0, Ordering::Relaxed);
                        // Explorer never sees the space: without another key
                        // it would open Start on the release.
                        send_mask();
                        let step = if held(VK_SHIFT) { -1 } else { 1 };
                        events::push(Event::LanguageKey(step));
                    }
                    if win || repeat {
                        return (LRESULT(1), true);
                    }
                }
                // Win+1 … Win+9: the bar's apps, as on Windows' taskbar, which
                // is hidden. With Ctrl, workspaces.
                if (0x31..=0x39).contains(&vk.0) {
                    let repeat = SWALLOWED.load(Ordering::Relaxed) == vk.0;
                    // SAFETY: Reads key states.
                    let held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
                    if win_held() && !held(VK_MENU) {
                        if !repeat {
                            let number = usize::from(vk.0 - 0x30);
                            SWALLOWED.store(vk.0, Ordering::Relaxed);
                            if held(VK_CONTROL) {
                                PENDING_WORKSPACE.store(number, Ordering::Relaxed);
                            } else {
                                // Explorer never sees the digit: the release
                                // would open Start.
                                send_mask();
                                events::push(Event::AppKey {
                                    index: number - 1,
                                    new: held(VK_SHIFT),
                                });
                            }
                        }
                        return (LRESULT(1), true);
                    }
                    if repeat {
                        return (LRESULT(1), true);
                    }
                }
            } else if up && vk.0 != 0 && SWALLOWED.load(Ordering::Relaxed) == vk.0 {
                SWALLOWED.store(0, Ordering::Relaxed);
                return (LRESULT(1), true);
            }
            if up && (vk == VK_CAPITAL || vk == VK_NUMLOCK) {
                events::push(Event::Service(crate::app::WM_LOCK_KEYS));
            }
        }
    }
    // SAFETY: Passes the event on unchanged.
    (unsafe { CallNextHookEx(None, code, wparam, lparam) }, false)
}

/// Parses `ctrl+alt+end` style shortcuts.
fn parse(spec: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut modifiers = MOD_NOREPEAT;
    let mut key = None;
    for part in spec.to_ascii_lowercase().split('+').map(str::trim) {
        match part {
            "ctrl" | "control" => modifiers |= MOD_CONTROL,
            "alt" => modifiers |= MOD_ALT,
            "shift" => modifiers |= MOD_SHIFT,
            "win" | "super" | "meta" => modifiers |= MOD_WIN,
            "space" => key = Some(0x20),
            "enter" | "return" => key = Some(0x0D),
            "end" => key = Some(0x23),
            "home" => key = Some(0x24),
            "delete" | "del" => key = Some(0x2E),
            "insert" | "ins" => key = Some(0x2D),
            "escape" | "esc" => key = Some(0x1B),
            "tab" => key = Some(0x09),
            "left" => key = Some(VK_LEFT.0 as u32),
            "right" => key = Some(VK_RIGHT.0 as u32),
            "up" => key = Some(VK_UP.0 as u32),
            "down" => key = Some(VK_DOWN.0 as u32),
            f if f.len() >= 2
                && f.starts_with('f')
                && f[1..].parse::<u32>().is_ok_and(|n| (1..=24).contains(&n)) =>
            {
                key = f[1..].parse::<u32>().ok().map(|n| 0x6F + n);
            }
            c if c.len() == 1 => {
                let ch = c.chars().next()?.to_ascii_uppercase();
                if ch.is_ascii_alphanumeric() {
                    key = Some(ch as u32);
                }
            }
            _ => return None,
        }
    }
    key.map(|key| (modifiers, key))
}

/// Windows' own window and desktop navigation must not be claimed by a
/// user-configured Norbanner shortcut.
fn is_windows_navigation(modifiers: HOT_KEY_MODIFIERS, key: u32) -> bool {
    modifiers.0 & MOD_WIN.0 != 0
        && matches!(
            VIRTUAL_KEY(key as u16),
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN
        )
}

impl Hooks {
    pub fn new(hwnd: HWND) -> Self {
        // Events the hook thread queues must wake the main thread,
        // which may be waiting in `WaitMessage`.
        // SAFETY: Reads this thread's id.
        events::set_wake_thread(unsafe { windows::Win32::System::Threading::GetCurrentThreadId() });
        let (id_tx, id_rx) = mpsc::channel();
        let hook_thread = thread::Builder::new()
            .name("novanner-teclado".into())
            .spawn(move || hook_thread_main(&id_tx))
            .map_err(|error| {
                norbanner_shell::log::line(&format!(
                    "tecla Windows: no se pudo crear el hilo del hook: {error}"
                ));
            })
            .ok();
        let hook_thread_id = if hook_thread.is_some() {
            id_rx.recv().unwrap_or(0)
        } else {
            0
        };
        Self {
            hwnd,
            registered: Vec::new(),
            hook_thread,
            hook_thread_id,
        }
    }

    /// Registers the launcher's and the session menu's shortcuts and those
    /// of `commands` (see [`HOTKEY_COMMANDS`]). Returns the ones that could
    /// not be: another program or Windows has them.
    pub fn configure(&mut self, launcher: &str, session: &str, commands: &[&str]) -> Vec<String> {
        for id in self.registered.drain(..) {
            // SAFETY: Unregisters a hotkey this window registered.
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), id);
            }
        }
        let launcher = launcher.trim().to_ascii_lowercase();
        SUPER_TAP.store(launcher == "super", Ordering::Relaxed);
        let mut taken = Vec::new();
        let commands = (HOTKEY_COMMANDS..).zip(commands.iter().copied());
        for (id, spec) in [
            (HOTKEY_LAUNCHER, launcher.as_str()),
            (HOTKEY_SESSION, session),
        ]
        .into_iter()
        .chain(commands)
        {
            if spec == "super" || spec == "none" || spec.is_empty() {
                continue;
            }
            let registered = match parse(spec) {
                // A key alone (or with Shift) would be taken from typing.
                Some((modifiers, key)) if !types_nothing(modifiers, key) => Err("types text"),
                Some((modifiers, key)) if is_windows_navigation(modifiers, key) => {
                    Err("is reserved for Windows window and desktop navigation")
                }
                // SAFETY: Registers a hotkey for this window.
                Some((modifiers, key)) => unsafe {
                    RegisterHotKey(Some(self.hwnd), id, modifiers, key)
                        .map_err(|_| "is taken by another app")
                },
                None => Err("could not be read"),
            };
            match registered {
                Ok(()) => self.registered.push(id),
                Err(why) => {
                    norbanner_shell::log::line(&format!("shortcut `{spec}` {why}"));
                    taken.push(spec.to_string());
                }
            }
        }
        taken
    }
}

/// Whether a chord writes nothing in a text: with Ctrl, Alt or Windows, or a
/// function key.
fn types_nothing(modifiers: HOT_KEY_MODIFIERS, key: u32) -> bool {
    modifiers.0 & (MOD_CONTROL.0 | MOD_ALT.0 | MOD_WIN.0) != 0 || (0x70..=0x87).contains(&key)
}

/// How often the hook is reinstalled. Windows can drop a low-level
/// hook silently (after callback timeouts) and offers no way to ask
/// whether it is still there; reinstalling bounds how long the
/// Windows key can go unanswered. Unhook-then-install leaves a gap
/// of microseconds, preferred over two live hooks answering the
/// same key twice.
const HOOK_REINSTALL: Duration = Duration::from_secs(30);

/// The keyboard hook's thread: installs the hook, pumps messages so
/// Windows delivers the callbacks here, and reinstalls it on a
/// watchdog. It does nothing else, so nothing can keep it from
/// answering within Windows' timeout.
fn hook_thread_main(id_tx: &mpsc::Sender<u32>) {
    // SAFETY: Reads this thread's id and raises its priority a notch:
    // answering keys on time matters more than background work.
    unsafe {
        let _ = id_tx.send(windows::Win32::System::Threading::GetCurrentThreadId());
        let _ = windows::Win32::System::Threading::SetThreadPriority(
            windows::Win32::System::Threading::GetCurrentThread(),
            windows::Win32::System::Threading::THREAD_PRIORITY_ABOVE_NORMAL,
        );
    }
    // Force the message queue into existence before the first wait.
    let mut message = MSG::default();
    // SAFETY: Standard message pump on this thread.
    unsafe {
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_REMOVE);
    }
    let mut hook: Option<HHOOK> = None;
    let mut reinstall_at = Instant::now() + HOOK_REINSTALL;
    loop {
        if hook.is_none() {
            // SAFETY: A low-level hook needs no module; it runs on
            // this thread, which pumps messages below.
            match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), None, 0) } {
                Ok(installed) => {
                    hook = Some(installed);
                    reinstall_at = Instant::now() + HOOK_REINSTALL;
                }
                Err(error) => {
                    log_anomaly(
                        4,
                        &format!(
                            "tecla Windows: no se pudo instalar el hook de teclado ({error}); se reintenta"
                        ),
                    );
                    reinstall_at = Instant::now() + Duration::from_secs(1);
                }
            }
        }
        let wait = reinstall_at.saturating_duration_since(Instant::now());
        // SAFETY: Waits for input or the watchdog, whichever first.
        // Input wakes it often (every key the hook sees); that only
        // drains the queue, the reinstall waits for its deadline.
        unsafe {
            MsgWaitForMultipleObjects(None, false, wait.as_millis() as u32, QS_ALLINPUT);
        }
        let mut quit = false;
        // SAFETY: Standard message pump on this thread.
        unsafe {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    quit = true;
                }
            }
        }
        if quit {
            break;
        }
        // The watchdog: reinstall (see `HOOK_REINSTALL`).
        if Instant::now() >= reinstall_at
            && let Some(installed) = hook.take()
        {
            // SAFETY: Removes the hook this thread installed; the
            // loop installs it again at once.
            unsafe {
                let _ = UnhookWindowsHookEx(installed);
            }
        }
    }
    if let Some(installed) = hook.take() {
        // SAFETY: Removes the hook this thread installed.
        unsafe {
            let _ = UnhookWindowsHookEx(installed);
        }
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        self.configure("none", "none", &[]);
        if self.hook_thread_id != 0 {
            // SAFETY: Asks the hook thread to stop and unhook.
            unsafe {
                let _ = PostThreadMessageW(self.hook_thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(thread) = self.hook_thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_release_decisions() {
        // Tap on its own: mask and toggle, every time.
        assert_eq!(win_up_decision(1, 1, true, true, false, 0), WinUp::MaskTap);
        assert_eq!(win_up_decision(2, 2, true, true, false, 0), WinUp::MaskTap);
        // Win+letter (alone cleared): Explorer sees the release.
        assert_eq!(win_up_decision(1, 1, false, true, false, 0), WinUp::Pass);
        // Launcher not on the Windows key: Windows keeps its Start.
        assert_eq!(win_up_decision(1, 1, true, false, false, 0), WinUp::Pass);
        // Held to show the bar numbers: mask, open nothing.
        assert_eq!(win_up_decision(1, 1, true, true, true, 0), WinUp::MaskOnly);
        // Both Windows keys: first release masks only, last one taps.
        assert_eq!(win_up_decision(3, 1, true, true, false, 0), WinUp::MaskOnly);
        assert_eq!(win_up_decision(2, 2, true, true, false, 0), WinUp::MaskTap);
        // Ctrl+Win+digit: workspace on release, masked.
        assert_eq!(
            win_up_decision(1, 1, false, true, false, 3),
            WinUp::MaskWorkspace(2)
        );
        // Release with no press seen: mask so Start cannot flash,
        // but do not toggle (it may have been a chord).
        assert_eq!(
            win_up_decision(0, 1, false, true, false, 0),
            WinUp::MaskOnly
        );
        assert_eq!(win_up_decision(0, 1, true, false, false, 0), WinUp::Pass);
        // …unless a workspace was asked for: that still switches.
        assert_eq!(
            win_up_decision(0, 1, false, true, false, 2),
            WinUp::MaskWorkspace(1)
        );
    }

    #[test]
    fn parses_shortcuts() {
        assert_eq!(parse("alt+space"), Some((MOD_NOREPEAT | MOD_ALT, 0x20)));
        assert_eq!(
            parse("ctrl+alt+end"),
            Some((MOD_NOREPEAT | MOD_CONTROL | MOD_ALT, 0x23))
        );
        assert_eq!(parse("win+f5"), Some((MOD_NOREPEAT | MOD_WIN, 0x74)));
        assert_eq!(
            parse("ctrl+x"),
            Some((MOD_NOREPEAT | MOD_CONTROL, u32::from(b'X')))
        );
        assert_eq!(parse("ctrl+banana"), None);
    }

    #[test]
    fn a_shortcut_never_takes_a_key_from_typing() {
        let ok = |spec| parse(spec).is_some_and(|(m, k)| types_nothing(m, k));
        assert!(ok("ctrl+shift+w") && ok("alt+k") && ok("f8") && ok("win+f5"));
        assert!(!ok("w") && !ok("shift+a") && !ok("space"));
    }

    #[test]
    fn key_trace_filter_covers_modifiers_and_navigation_keys_only() {
        for key in [
            0x5B, 0x5C, 0x25, 0x26, 0x27, 0x28, 0x10, 0x11, 0x12, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4,
            0xA5,
        ] {
            assert!(is_trace_key(key), "missing trace key 0x{key:02X}");
        }
        for key in [0x31, 0x41, 0x5A, 0x2D, 0x70] {
            assert!(!is_trace_key(key), "unexpected trace key 0x{key:02X}");
        }
    }

    #[test]
    fn keeps_windows_arrow_chords_for_windows() {
        for key in ["left", "right", "up", "down"] {
            let Some(chord) = parse(&format!("win+{key}")) else {
                panic!("known Windows navigation chord should parse: win+{key}");
            };
            assert!(is_windows_navigation(chord.0, chord.1));
        }
        let Some(plain) = parse("ctrl+alt+end") else {
            panic!("known shortcut should parse: ctrl+alt+end");
        };
        assert!(!is_windows_navigation(plain.0, plain.1));
    }
}
