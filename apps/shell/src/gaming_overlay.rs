//! Novanner 0.3.0: overlays de Rendimiento/Gaming dibujados por el
//! shell — FPS (lee `performance/ipc/fps-state.json`, que escribe la
//! sesión ETW del helper elevado) y mira (crosshair). Ventanas layered
//! transparentes, click-through, topmost, sin robar foco
//! (WS_EX_TOPMOST|TRANSPARENT|TOOLWINDOW|NOACTIVATE), GDI sin WebView,
//! en un hilo propio con su bucle de mensajes: si Configuración se
//! cierra, los overlays siguen; si el shell se cierra, se van con él.
//!
//! Apagados por defecto. En pantalla completa exclusiva no se ven (es
//! una limitación de Windows, la UI lo avisa), y pueden afectar a
//! independent flip/MPO: por eso nunca se activan solos.
#![allow(non_snake_case, clippy::upper_case_acronyms)]

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use norbanner_config::{Config, Gaming};
use norbanner_core::gaming::{covers_monitor, crosshair_plan, fps_position, parse_color, parse_hotkey, CrosshairPlan};
use norbanner_core::geom::Rect;

type HANDLE = *mut c_void;
type HWND = *mut c_void;
type HDC = *mut c_void;

const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_LAYERED: u32 = 0x0008_0000;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const SW_HIDE: i32 = 0;
const HWND_TOPMOST: isize = -1;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_SHOWWINDOW: u32 = 0x0040;
const WM_HOTKEY: u32 = 0x0312;
const PM_REMOVE: u32 = 0x0001;
const MONITOR_DEFAULTTONEAREST: u32 = 2;
const AC_SRC_OVER: u8 = 0;
const AC_SRC_ALPHA: u8 = 1;
const ULW_ALPHA: u32 = 2;
const TRANSPARENT_BK: i32 = 1;
const DT_LEFT: u32 = 0;
const DT_TOP: u32 = 0;
const DT_NOCLIP: u32 = 0x0100;
const PS_SOLID: i32 = 0;
const NULL_BRUSH: i32 = 5;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct SIZE {
    cx: i32,
    cy: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct RECTW {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MONITORINFO {
    cb_size: u32,
    rc_monitor: RECTW,
    rc_work: RECTW,
    flags: u32,
}

#[repr(C)]
#[derive(Default)]
struct BLENDFUNCTION {
    blend_op: u8,
    blend_flags: u8,
    source_constant_alpha: u8,
    alpha_format: u8,
}

#[repr(C)]
struct BITMAPINFOHEADER {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels: i32,
    y_pels: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: POINT,
}

type WndProc = unsafe extern "system" fn(HWND, u32, usize, isize) -> isize;

#[repr(C)]
struct WNDCLASSW {
    style: u32,
    wnd_proc: Option<WndProc>,
    cls_extra: i32,
    wnd_extra: i32,
    instance: HANDLE,
    icon: HANDLE,
    cursor: HANDLE,
    background: HANDLE,
    menu_name: *const u16,
    class_name: *const u16,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(class: *const WNDCLASSW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HANDLE,
        instance: HANDLE,
        param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn ShowWindow(hwnd: HWND, cmd: i32) -> i32;
    fn SetWindowPos(hwnd: HWND, after: isize, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn GetForegroundWindow() -> HWND;
    fn GetWindowRect(hwnd: HWND, rect: *mut RECTW) -> i32;
    fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut u32) -> u32;
    fn MonitorFromWindow(hwnd: HWND, flags: u32) -> HANDLE;
    fn GetMonitorInfoW(monitor: HANDLE, info: *mut MONITORINFO) -> i32;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, dc: HDC) -> i32;
    fn UpdateLayeredWindow(
        hwnd: HWND,
        dc_dst: HDC,
        ppt_dst: *const POINT,
        psize: *const SIZE,
        dc_src: HDC,
        ppt_src: *const POINT,
        color_key: u32,
        blend: *const BLENDFUNCTION,
        flags: u32,
    ) -> i32;
    fn RegisterHotKey(hwnd: HWND, id: i32, modifiers: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: HWND, id: i32) -> i32;
    fn PeekMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(msg: *const MSG) -> i32;
    fn DispatchMessageW(msg: *const MSG) -> isize;
    fn DrawTextW(dc: HDC, text: *const u16, len: i32, rect: *mut RECTW, format: u32) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: HDC) -> HDC;
    fn DeleteDC(dc: HDC) -> i32;
    fn CreateDIBSection(
        dc: HDC,
        info: *const BITMAPINFOHEADER,
        usage: u32,
        bits: *mut *mut c_void,
        section: HANDLE,
        offset: u32,
    ) -> HANDLE;
    fn SelectObject(dc: HDC, object: HANDLE) -> HANDLE;
    fn DeleteObject(object: HANDLE) -> i32;
    fn CreateFontW(
        height: i32, width: i32, escapement: i32, orientation: i32, weight: i32,
        italic: u32, underline: u32, strikeout: u32, charset: u32, out_precision: u32,
        clip_precision: u32, quality: u32, pitch_family: u32, face: *const u16,
    ) -> HANDLE;
    fn SetTextColor(dc: HDC, color: u32) -> u32;
    fn SetBkMode(dc: HDC, mode: i32) -> i32;
    fn CreatePen(style: i32, width: i32, color: u32) -> HANDLE;
    fn MoveToEx(dc: HDC, x: i32, y: i32, point: *mut POINT) -> i32;
    fn LineTo(dc: HDC, x: i32, y: i32) -> i32;
    fn Ellipse(dc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn GetStockObject(index: i32) -> HANDLE;
    fn CreateSolidBrush(color: u32) -> HANDLE;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HANDLE;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> HANDLE;
    fn QueryFullProcessImageNameW(process: HANDLE, flags: u32, name: *mut u16, size: *mut u32) -> i32;
    fn CloseHandle(handle: HANDLE) -> i32;
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    // SAFETY: reenvío estándar.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn colorref(rgb: (u8, u8, u8)) -> u32 {
    u32::from(rgb.0) | (u32::from(rgb.1) << 8) | (u32::from(rgb.2) << 16)
}

/// Superficie DIB 32bpp reutilizable para pintar un overlay.
struct Surface {
    dc: HDC,
    bitmap: HANDLE,
    bits: *mut u32,
    w: i32,
    h: i32,
}

impl Surface {
    fn new(w: i32, h: i32) -> Option<Self> {
        // SAFETY: DC de pantalla solo para crear el compatible; se suelta.
        unsafe {
            let screen = GetDC(std::ptr::null_mut());
            let dc = CreateCompatibleDC(screen);
            ReleaseDC(std::ptr::null_mut(), screen);
            if dc.is_null() {
                return None;
            }
            let info = BITMAPINFOHEADER {
                size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                width: w,
                height: -h, // top-down
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                x_pels: 0,
                y_pels: 0,
                clr_used: 0,
                clr_important: 0,
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            SelectObject(dc, bitmap);
            Some(Self { dc, bitmap, bits: bits as *mut u32, w, h })
        }
    }

    fn clear(&self) {
        // SAFETY: bits tiene w*h píxeles.
        unsafe { std::ptr::write_bytes(self.bits, 0, (self.w * self.h) as usize) };
    }

    /// GDI pinta RGB dejando alfa 0: todo píxel pintado recibe el alfa
    /// del overlay (premultiplicado de forma aproximada).
    fn apply_alpha(&self, opacity: f32) {
        let alpha = (opacity.clamp(0.0, 1.0) * 255.0) as u32;
        // SAFETY: bits tiene w*h píxeles.
        unsafe {
            for i in 0..(self.w * self.h) as usize {
                let px = *self.bits.add(i);
                if px & 0x00FF_FFFF != 0 {
                    let scale = |c: u32| (c * alpha) / 255;
                    let r = scale(px & 0xFF);
                    let g = scale((px >> 8) & 0xFF);
                    let b = scale((px >> 16) & 0xFF);
                    *self.bits.add(i) = (alpha << 24) | (b << 16) | (g << 8) | r;
                }
            }
        }
    }

    fn present(&self, hwnd: HWND, x: i32, y: i32) {
        let dst = POINT { x, y };
        let size = SIZE { cx: self.w, cy: self.h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            blend_op: AC_SRC_OVER,
            blend_flags: 0,
            source_constant_alpha: 255,
            alpha_format: AC_SRC_ALPHA,
        };
        // SAFETY: hwnd layered y DC con el DIB seleccionado.
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                std::ptr::null_mut(),
                &dst,
                &size,
                self.dc,
                &src,
                0,
                &blend,
                ULW_ALPHA,
            );
            SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: objetos creados en new(), borrados una vez.
        unsafe {
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn create_overlay_window(class: &[u16]) -> HWND {
    // SAFETY: clase registrada por este hilo.
    unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE,
            class.as_ptr(),
            wide("Novanner Gaming Overlay").as_ptr(),
            WS_POPUP,
            0,
            0,
            10,
            10,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            GetModuleHandleW(std::ptr::null()),
            std::ptr::null_mut(),
        )
    }
}

fn foreground() -> Option<(HWND, Rect, Rect, String)> {
    // SAFETY: consultas de solo lectura.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut rect = RECTW::default();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return None;
        }
        let window = Rect::new(
            rect.left as f32,
            rect.top as f32,
            (rect.right - rect.left) as f32,
            (rect.bottom - rect.top) as f32,
        );
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cb_size: std::mem::size_of::<MONITORINFO>() as u32,
            rc_monitor: RECTW::default(),
            rc_work: RECTW::default(),
            flags: 0,
        };
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        let m = info.rc_monitor;
        let monitor_rect = Rect::new(
            m.left as f32,
            m.top as f32,
            (m.right - m.left) as f32,
            (m.bottom - m.top) as f32,
        );
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let exe = process_exe(pid).unwrap_or_default();
        Some((hwnd, window, monitor_rect, exe))
    }
}

fn process_exe(pid: u32) -> Option<String> {
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    // SAFETY: handle cerrado antes de volver.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) != 0;
        CloseHandle(handle);
        ok.then(|| {
            let path = String::from_utf16_lossy(&buf[..size as usize]);
            path.rsplit('\\').next().unwrap_or(&path).to_lowercase()
        })
    }
}

fn performance_ipc() -> PathBuf {
    let appdata = std::env::var_os("APPDATA").unwrap_or_default();
    PathBuf::from(appdata)
        .join("Novanner")
        .join("performance")
        .join("ipc")
}

fn fps_text(gaming: &Gaming) -> Option<String> {
    let text = std::fs::read_to_string(performance_ipc().join("fps-state.json")).ok()?;
    let state: serde_json::Value = serde_json::from_str(&text).ok()?;
    if state["running"].as_bool() != Some(true) {
        return Some("FPS — (sin sesión)".into());
    }
    let apps = state["apps"].as_array()?;
    let target = gaming.fps.target.trim().to_lowercase();
    let app = if target.is_empty() || target == "foreground" {
        apps.iter().find(|a| a["foreground"].as_bool() == Some(true))
            .or_else(|| apps.first())
    } else {
        apps.iter().find(|a| {
            a["exe"].as_str().unwrap_or("").to_lowercase() == target
                || a["name"].as_str().unwrap_or("").to_lowercase() == target
        })
    };
    let Some(app) = app else {
        return Some("FPS —".into());
    };
    let fps = app["fps"].as_f64().unwrap_or(0.0);
    let mut lines = vec![format!("{fps:.0} FPS")];
    if gaming.fps.show_frame_time {
        if let Some(ms) = app["frameMs"].as_f64() {
            lines.push(format!("{ms:.1} ms"));
        }
    }
    if gaming.fps.show_low1 {
        if let Some(low) = app["low1"].as_f64() {
            lines.push(format!("1% {low:.0}"));
        }
    }
    Some(lines.join("\n"))
}

fn draw_fps(hwnd: HWND, gaming: &Gaming, monitor: Rect, text: &str) {
    let size = gaming.fps.size;
    let lines: Vec<&str> = text.lines().collect();
    let longest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
    let w = (longest * size * 0.62 + 16.0).ceil() as i32;
    let h = (lines.len() as f32 * size * 1.25 + 12.0).ceil() as i32;
    let Some(surface) = Surface::new(w.max(10), h.max(10)) else { return };
    surface.clear();
    // SAFETY: DC del DIB; objetos GDI borrados tras pintar.
    unsafe {
        let font = CreateFontW(
            -(size as i32),
            0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0,
            wide("Segoe UI").as_ptr(),
        );
        let old_font = SelectObject(surface.dc, font);
        SetBkMode(surface.dc, TRANSPARENT_BK);
        let rgb = parse_color(&gaming.fps.color).unwrap_or((0, 191, 255));
        // Contorno: el texto en negro desplazado 1px en cruz, luego el
        // color encima. Legible sobre cualquier juego.
        for (dx, dy, color) in [
            (1, 0, 0u32), (-1, 0, 0), (0, 1, 0), (0, -1, 0),
            (0, 0, colorref(rgb)),
        ] {
            SetTextColor(surface.dc, if color == 0 { 0x00010101 } else { color });
            let mut rect = RECTW { left: 8 + dx, top: 6 + dy, right: w, bottom: h };
            let text_w = wide(text);
            DrawTextW(surface.dc, text_w.as_ptr(), -1, &mut rect, DT_LEFT | DT_TOP | DT_NOCLIP);
        }
        SelectObject(surface.dc, old_font);
        DeleteObject(font);
    }
    surface.apply_alpha(gaming.fps.opacity);
    let pos = fps_position(
        &gaming.fps.corner,
        monitor,
        w as f32,
        h as f32,
        gaming.fps.offset_x,
        gaming.fps.offset_y,
    );
    surface.present(hwnd, pos.x as i32, pos.y as i32);
}

fn draw_crosshair(hwnd: HWND, gaming: &Gaming, monitor: Rect) {
    let cross = &gaming.crosshair;
    let side = 200i32;
    let Some(surface) = Surface::new(side, side) else { return };
    surface.clear();
    let cx = side as f32 / 2.0;
    let cy = side as f32 / 2.0;
    let rgb = parse_color(&cross.color).unwrap_or((0, 255, 102));
    let plan = crosshair_plan(&cross.style, cx, cy, cross.size, cross.gap);
    // SAFETY: DC del DIB; plumas/cepillos borrados tras pintar.
    unsafe {
        let passes: [(i32, u32); 2] = if cross.outline {
            [((cross.thickness as i32 + 2).max(1), 0x00010101), (cross.thickness as i32, colorref(rgb))]
        } else {
            [(cross.thickness as i32, colorref(rgb)), (0, 0)]
        };
        for (width, color) in passes {
            if width <= 0 {
                continue;
            }
            let pen = CreatePen(PS_SOLID, width, color);
            let old_pen = SelectObject(surface.dc, pen);
            match &plan {
                CrosshairPlan::Lines(segments) => {
                    for seg in segments {
                        MoveToEx(surface.dc, seg.x1 as i32, seg.y1 as i32, std::ptr::null_mut());
                        LineTo(surface.dc, seg.x2 as i32, seg.y2 as i32);
                    }
                }
                CrosshairPlan::Circle { cx, cy, radius } => {
                    let old_brush = SelectObject(surface.dc, GetStockObject(NULL_BRUSH));
                    Ellipse(
                        surface.dc,
                        (cx - radius) as i32,
                        (cy - radius) as i32,
                        (cx + radius) as i32,
                        (cy + radius) as i32,
                    );
                    SelectObject(surface.dc, old_brush);
                }
                CrosshairPlan::Dot { cx, cy, radius } => {
                    let brush = CreateSolidBrush(color);
                    let old_brush = SelectObject(surface.dc, brush);
                    Ellipse(
                        surface.dc,
                        (cx - radius) as i32,
                        (cy - radius) as i32,
                        (cx + radius) as i32,
                        (cy + radius) as i32,
                    );
                    SelectObject(surface.dc, old_brush);
                    DeleteObject(brush);
                }
            }
            SelectObject(surface.dc, old_pen);
            DeleteObject(pen);
        }
    }
    surface.apply_alpha(cross.opacity);
    let (mcx, mcy) = monitor.center();
    let x = mcx + cross.offset_x - side as f32 / 2.0;
    let y = mcy + cross.offset_y - side as f32 / 2.0;
    surface.present(hwnd, x as i32, y as i32);
}

static STARTED: AtomicBool = AtomicBool::new(false);

/// Arranca el hilo de overlays (una sola vez). Solo dibuja cuando la
/// config los activa; en reposo despierta 4 veces por segundo a mirar
/// la config y el primer plano, sin tocar la GPU del shell.
pub fn start() {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::Builder::new()
        .name("gaming-overlay".into())
        .spawn(run)
        .ok();
}

fn run() {
    let class = wide("NovannerGamingOverlay");
    // SAFETY: clase propia de este hilo.
    unsafe {
        let wc = WNDCLASSW {
            style: 0,
            wnd_proc: Some(wnd_proc),
            cls_extra: 0,
            wnd_extra: 0,
            instance: GetModuleHandleW(std::ptr::null()),
            icon: std::ptr::null_mut(),
            cursor: std::ptr::null_mut(),
            background: std::ptr::null_mut(),
            menu_name: std::ptr::null(),
            class_name: class.as_ptr(),
        };
        RegisterClassW(&wc);
    }
    let fps_hwnd = create_overlay_window(&class);
    let cross_hwnd = create_overlay_window(&class);
    if fps_hwnd.is_null() || cross_hwnd.is_null() {
        norbanner_shell::log::line("gaming overlay: no se pudieron crear las ventanas");
        return;
    }

    let config_path = norbanner_config::default_path();
    let mut config = Config::default();
    let mut config_mtime: Option<SystemTime> = None;
    let mut config_changed_at = Instant::now() - Duration::from_secs(60);
    let mut fps_visible = true;
    let mut cross_visible = true;
    let mut registered: Vec<(i32, String)> = Vec::new();
    let mut last_touch = Instant::now() - Duration::from_secs(60);

    loop {
        // Mensajes (hotkeys) sin bloquear.
        // SAFETY: MSG propio.
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_HOTKEY {
                    match msg.wparam {
                        1 => fps_visible = !fps_visible,
                        2 => cross_visible = !cross_visible,
                        _ => {}
                    }
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        // Config en vivo (mtime), como el resto del shell.
        let mtime = std::fs::metadata(&config_path).and_then(|m| m.modified()).ok();
        if mtime != config_mtime {
            config_mtime = mtime;
            config = norbanner_config::load_or_default(&config_path).0.sanitized();
            config_changed_at = Instant::now();
            // Re-registrar hotkeys si cambiaron.
            let wanted = vec![
                (1, config.gaming.fps.hotkey.clone()),
                (2, config.gaming.crosshair.hotkey.clone()),
            ];
            if wanted != registered {
                // SAFETY: hotkeys de esta ventana.
                unsafe {
                    for (id, _) in &registered {
                        UnregisterHotKey(fps_hwnd, *id);
                    }
                    for (id, text) in &wanted {
                        if let Some(hotkey) = parse_hotkey(text) {
                            RegisterHotKey(fps_hwnd, *id, hotkey.modifiers, hotkey.vk);
                        }
                    }
                }
                registered = wanted;
            }
        }

        let gaming = &config.gaming;
        let front = foreground();
        let settings_front = front
            .as_ref()
            .map(|(_, _, _, exe)| exe.contains("novanner-settings"))
            .unwrap_or(false);

        // FPS.
        if gaming.fps.enabled && fps_visible {
            if last_touch.elapsed() >= Duration::from_secs(10) {
                last_touch = Instant::now();
                let ipc = performance_ipc();
                let _ = std::fs::create_dir_all(&ipc);
                let _ = std::fs::write(ipc.join("fps-touch"), "touch");
            }
            if let (Some((_, _, monitor, _)), Some(text)) = (&front, fps_text(gaming)) {
                draw_fps(fps_hwnd, gaming, *monitor, &text);
            } else {
                // SAFETY: ventana propia.
                unsafe { ShowWindow(fps_hwnd, SW_HIDE) };
            }
        } else {
            // SAFETY: ventana propia.
            unsafe { ShowWindow(fps_hwnd, SW_HIDE) };
        }

        // Mira: keeper que la centra en el monitor del primer plano.
        // Pausa mientras Configuración está delante (no taparla), con
        // vista previa de 3 s tras cambiar su config para ver el estilo.
        let preview = config_changed_at.elapsed() < Duration::from_secs(3);
        let cross_show = gaming.crosshair.enabled
            && cross_visible
            && front.as_ref().is_some_and(|(_, window, monitor, _)| {
                (!gaming.crosshair.fullscreen_only || covers_monitor(*window, *monitor) || preview)
                    && (!settings_front || preview)
            });
        if cross_show {
            if let Some((_, _, monitor, _)) = &front {
                draw_crosshair(cross_hwnd, gaming, *monitor);
            }
        } else {
            // SAFETY: ventana propia.
            unsafe { ShowWindow(cross_hwnd, SW_HIDE) };
        }

        std::thread::sleep(Duration::from_millis(250));
    }
}
