//! Novanner 0.3.0/0.4.0: overlays de Rendimiento/Gaming dibujados por el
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

use norbanner_config::{Config, Crosshair, CrosshairLayer, CrosshairPoint, Gaming};
use norbanner_core::gaming::{
    CrosshairLayerSpec, CrosshairPerGameSpec, CrosshairPointSpec, animation_scale,
    builtin_crosshair_presets, covers_monitor, cycle_next, flatten_path, fps_position,
    pack_premultiplied_bgra, parse_color, parse_hotkey, path_bounds_radius,
    polygon_signed_distance, polyline_distance, resolve_preset_id,
};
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
    fn GetAsyncKeyState(vk: i32) -> i16;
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
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_family: u32,
        face: *const u16,
    ) -> HANDLE;
    fn SetTextColor(dc: HDC, color: u32) -> u32;
    fn SetBkMode(dc: HDC, mode: i32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HANDLE;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> HANDLE;
    fn QueryFullProcessImageNameW(
        process: HANDLE,
        flags: u32,
        name: *mut u16,
        size: *mut u32,
    ) -> i32;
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
            Some(Self {
                dc,
                bitmap,
                bits: bits as *mut u32,
                w,
                h,
            })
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
                    // DIB en memoria: bytes B, G, R, A; cada canal se
                    // reescribe en su misma posición (solo escala).
                    let scale = |c: u32| (c * alpha) / 255;
                    let b = scale(px & 0xFF);
                    let g = scale((px >> 8) & 0xFF);
                    let r = scale((px >> 16) & 0xFF);
                    *self.bits.add(i) = (alpha << 24) | (r << 16) | (g << 8) | b;
                }
            }
        }
    }

    fn present(&self, hwnd: HWND, x: i32, y: i32) {
        let dst = POINT { x, y };
        let size = SIZE {
            cx: self.w,
            cy: self.h,
        };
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
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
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
        apps.iter()
            .find(|a| a["foreground"].as_bool() == Some(true))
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
    let Some(surface) = Surface::new(w.max(10), h.max(10)) else {
        return;
    };
    surface.clear();
    // SAFETY: DC del DIB; objetos GDI borrados tras pintar.
    unsafe {
        let font = CreateFontW(
            -(size as i32),
            0,
            0,
            0,
            700,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Segoe UI").as_ptr(),
        );
        let old_font = SelectObject(surface.dc, font);
        SetBkMode(surface.dc, TRANSPARENT_BK);
        let rgb = parse_color(&gaming.fps.color).unwrap_or((0, 191, 255));
        // Contorno: el texto en negro desplazado 1px en cruz, luego el
        // color encima. Legible sobre cualquier juego.
        for (dx, dy, color) in [
            (1, 0, 0u32),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, colorref(rgb)),
        ] {
            SetTextColor(surface.dc, if color == 0 { 0x00010101 } else { color });
            let mut rect = RECTW {
                left: 8 + dx,
                top: 6 + dy,
                right: w,
                bottom: h,
            };
            let text_w = wide(text);
            DrawTextW(
                surface.dc,
                text_w.as_ptr(),
                -1,
                &mut rect,
                DT_LEFT | DT_TOP | DT_NOCLIP,
            );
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

/// Capa de config -> forma pura del core (la que dibuja el render).
fn layer_spec(layer: &CrosshairLayer) -> CrosshairLayerSpec {
    CrosshairLayerSpec {
        id: layer.id.clone(),
        name: layer.name.clone(),
        kind: layer.kind.clone(),
        visible: layer.visible,
        x: layer.x,
        y: layer.y,
        rotation: layer.rotation,
        scale: layer.scale,
        opacity: layer.opacity,
        color: layer.color.clone(),
        outline_color: layer.outline_color.clone(),
        outline_width: layer.outline_width,
        glow: layer.glow,
        width: layer.width,
        height: layer.height,
        thickness: layer.thickness,
        gap: layer.gap,
        text: layer.text.clone(),
        font_size: layer.font_size,
        asset_name: layer.asset_name.clone(),
        asset_data: layer.asset_data.clone(),
        locked: layer.locked,
        closed: layer.closed,
        filled: layer.filled,
        points: layer
            .points
            .iter()
            .map(|point| CrosshairPointSpec {
                x: point.x,
                y: point.y,
                in_x: point.in_x,
                in_y: point.in_y,
                out_x: point.out_x,
                out_y: point.out_y,
            })
            .collect(),
    }
}

/// Forma pura -> capa de config (al ciclar presets se copia el diseño
/// para que el editor muestre lo que se está viendo).
fn config_layer(spec: &CrosshairLayerSpec) -> CrosshairLayer {
    CrosshairLayer {
        id: spec.id.clone(),
        name: spec.name.clone(),
        kind: spec.kind.clone(),
        visible: spec.visible,
        x: spec.x,
        y: spec.y,
        rotation: spec.rotation,
        scale: spec.scale,
        opacity: spec.opacity,
        color: spec.color.clone(),
        outline_color: spec.outline_color.clone(),
        outline_width: spec.outline_width,
        glow: spec.glow,
        width: spec.width,
        height: spec.height,
        thickness: spec.thickness,
        gap: spec.gap,
        text: spec.text.clone(),
        font_size: spec.font_size,
        asset_name: spec.asset_name.clone(),
        asset_data: spec.asset_data.clone(),
        locked: spec.locked,
        closed: spec.closed,
        filled: spec.filled,
        points: spec
            .points
            .iter()
            .map(|point| CrosshairPoint {
                x: point.x,
                y: point.y,
                in_x: point.in_x,
                in_y: point.in_y,
                out_x: point.out_x,
                out_y: point.out_y,
            })
            .collect(),
    }
}

fn builtin_presets_cached() -> &'static [norbanner_core::gaming::CrosshairPresetSpec] {
    static PRESETS: std::sync::OnceLock<Vec<norbanner_core::gaming::CrosshairPresetSpec>> =
        std::sync::OnceLock::new();
    PRESETS.get_or_init(builtin_crosshair_presets)
}

/// Capas que toca dibujar: preset por juego si el exe en primer plano
/// tiene uno; si no, el diseño editado cuando es el activo (legacy,
/// custom o copia editada de un preset), o el preset activo
/// (integrado o del usuario). Devuelve también el id resuelto.
fn resolve_crosshair_layers(
    cross: &Crosshair,
    foreground_exe: &str,
) -> (String, Vec<CrosshairLayerSpec>) {
    let per_game: Vec<CrosshairPerGameSpec> = cross
        .per_game
        .iter()
        .map(|entry| CrosshairPerGameSpec {
            exe: entry.exe.clone(),
            preset_id: entry.preset_id.clone(),
        })
        .collect();
    let resolved = resolve_preset_id(&per_game, foreground_exe, &cross.active_preset_id);
    let design_layers: Vec<CrosshairLayerSpec> =
        cross.design.layers.iter().map(layer_spec).collect();
    if resolved == cross.active_preset_id
        && (resolved == "legacy" || resolved == "custom" || resolved == cross.design.id)
    {
        return (resolved, design_layers);
    }
    if let Some(preset) = builtin_presets_cached()
        .iter()
        .find(|preset| preset.id == resolved)
    {
        return (resolved, preset.layers.clone());
    }
    if let Some(preset) = cross
        .presets
        .iter()
        .find(|preset| preset.id == resolved && !preset.layers.is_empty())
    {
        return (resolved, preset.layers.iter().map(layer_spec).collect());
    }
    (resolved, design_layers)
}

/// Raster premultiplicado (RGBA 0..1) de una imagen o máscara de texto.
struct Raster {
    w: i32,
    h: i32,
    px: Vec<[f32; 4]>,
}

/// Cachés del hilo de overlays: imagen/texto decodificados una vez.
/// `None` = falló antes; no se reintenta ni se repite el log.
#[derive(Default)]
struct CrosshairCaches {
    images: std::collections::HashMap<String, Option<std::rc::Rc<Raster>>>,
    texts: std::collections::HashMap<String, Option<std::rc::Rc<Raster>>>,
}

fn base64_decode(text: &str) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u32> {
        match byte {
            b'A'..=b'Z' => Some(u32::from(byte - b'A')),
            b'a'..=b'z' => Some(u32::from(byte - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(byte - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks_exact(4) {
        let padding = chunk.iter().filter(|b| **b == b'=').count();
        if padding > 2 {
            return None;
        }
        let mut acc = 0u32;
        for (i, byte) in chunk.iter().enumerate() {
            let digit = if *byte == b'=' {
                if i < 2 {
                    return None;
                }
                0
            } else {
                value(*byte)?
            };
            acc = (acc << 6) | digit;
        }
        out.push((acc >> 16) as u8);
        if padding < 2 {
            out.push((acc >> 8) as u8);
        }
        if padding < 1 {
            out.push(acc as u8);
        }
    }
    Some(out)
}

/// Materializa el asset en `%APPDATA%\Novanner\crosshairs\assets\`
/// con nombre por hash del contenido, validando magic PNG/GIF y
/// tamaño. GDI+ decodifica desde archivo; el GIF se queda en su
/// primer cuadro (animarlo complicaría el bucle sin aportar a la mira).
fn materialize_asset(asset_data: &str) -> Result<PathBuf, String> {
    let (ext, payload) = if let Some(payload) = asset_data.strip_prefix("data:image/png;base64,") {
        ("png", payload)
    } else if let Some(payload) = asset_data.strip_prefix("data:image/gif;base64,") {
        ("gif", payload)
    } else {
        return Err("assetData no es PNG/GIF en base64".into());
    };
    let bytes = base64_decode(payload).ok_or("base64 inválido")?;
    if bytes.len() > 2_100_000 {
        return Err(format!("imagen demasiado grande ({} bytes)", bytes.len()));
    }
    let magic_ok = match ext {
        "png" => bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
        _ => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
    };
    if !magic_ok {
        return Err(format!("el contenido no es un {ext} válido"));
    }
    // FNV-1a 64: nombre estable por contenido, sin dependencias.
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in &bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let dir = norbanner_config::data_dir()
        .join("crosshairs")
        .join("assets");
    std::fs::create_dir_all(&dir).map_err(|e| format!("sin carpeta de assets: {e}"))?;
    let path = dir.join(format!("{hash:016x}-{}.{ext}", bytes.len()));
    let fresh = std::fs::metadata(&path).is_ok_and(|m| m.len() == bytes.len() as u64);
    if !fresh {
        let tmp = path.with_extension(format!("{ext}.tmp"));
        std::fs::write(&tmp, &bytes).map_err(|e| format!("no se pudo guardar el asset: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("no se pudo guardar el asset: {e}"))?;
    }
    Ok(path)
}

#[repr(C)]
struct GdiplusStartupInput {
    version: u32,
    debug_event_callback: *mut c_void,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[repr(C)]
struct GdipRect {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

#[repr(C)]
struct GdipBitmapData {
    width: u32,
    height: u32,
    stride: i32,
    pixel_format: i32,
    scan0: *mut c_void,
    reserved: usize,
}

#[link(name = "gdiplus")]
unsafe extern "system" {
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipLoadImageFromFile(filename: *const u16, image: *mut *mut c_void) -> i32;
    fn GdipGetImageWidth(image: *mut c_void, width: *mut u32) -> i32;
    fn GdipGetImageHeight(image: *mut c_void, height: *mut u32) -> i32;
    fn GdipCreateBitmapFromScan0(
        width: i32,
        height: i32,
        stride: i32,
        format: i32,
        scan0: *mut u8,
        bitmap: *mut *mut c_void,
    ) -> i32;
    fn GdipGetImageGraphicsContext(image: *mut c_void, graphics: *mut *mut c_void) -> i32;
    fn GdipDrawImageRectI(
        graphics: *mut c_void,
        image: *mut c_void,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> i32;
    fn GdipBitmapLockBits(
        bitmap: *mut c_void,
        rect: *const GdipRect,
        flags: u32,
        format: i32,
        locked: *mut GdipBitmapData,
    ) -> i32;
    fn GdipBitmapUnlockBits(bitmap: *mut c_void, locked: *mut GdipBitmapData) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
    fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
}

/// Decodifica PNG/GIF (primer cuadro) a raster premultiplicado con la
/// API plana de GDI+. Solo se llama en fallo de caché.
fn decode_image(path: &std::path::Path) -> Result<Raster, String> {
    // PixelFormat32bppPARGB: BGRA premultiplicado en memoria.
    const FORMAT_PARGB: i32 = 0x000E_200B;
    const LOCK_READ: u32 = 1;
    // SAFETY: GDI+ se arranca y apaga en esta llamada; cada objeto
    // creado se libera antes de volver, también en los errores.
    unsafe {
        let input = GdiplusStartupInput {
            version: 1,
            debug_event_callback: std::ptr::null_mut(),
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        let mut token = 0usize;
        if GdiplusStartup(&mut token, &input, std::ptr::null_mut()) != 0 {
            return Err("GDI+ no arrancó".into());
        }
        let result = (|| {
            let mut image: *mut c_void = std::ptr::null_mut();
            let wide_path = wide(&path.to_string_lossy());
            if GdipLoadImageFromFile(wide_path.as_ptr(), &mut image) != 0 || image.is_null() {
                return Err("GDI+ no pudo leer la imagen".into());
            }
            let decoded = (|| {
                let (mut w, mut h) = (0u32, 0u32);
                if GdipGetImageWidth(image, &mut w) != 0
                    || GdipGetImageHeight(image, &mut h) != 0
                    || w == 0
                    || h == 0
                    || w > 2048
                    || h > 2048
                    || u64::from(w) * u64::from(h) > 4_000_000
                {
                    return Err(format!("dimensiones no válidas ({w}x{h})"));
                }
                let mut bitmap: *mut c_void = std::ptr::null_mut();
                if GdipCreateBitmapFromScan0(
                    w as i32,
                    h as i32,
                    0,
                    FORMAT_PARGB,
                    std::ptr::null_mut(),
                    &mut bitmap,
                ) != 0
                    || bitmap.is_null()
                {
                    return Err("GDI+ no creó el bitmap".into());
                }
                let raster = (|| {
                    let mut graphics: *mut c_void = std::ptr::null_mut();
                    if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null()
                    {
                        return Err("GDI+ no creó el contexto".into());
                    }
                    let drawn = GdipDrawImageRectI(graphics, image, 0, 0, w as i32, h as i32);
                    GdipDeleteGraphics(graphics);
                    if drawn != 0 {
                        return Err("GDI+ no dibujó la imagen".into());
                    }
                    let rect = GdipRect {
                        x: 0,
                        y: 0,
                        width: w as i32,
                        height: h as i32,
                    };
                    let mut locked = GdipBitmapData {
                        width: 0,
                        height: 0,
                        stride: 0,
                        pixel_format: 0,
                        scan0: std::ptr::null_mut(),
                        reserved: 0,
                    };
                    if GdipBitmapLockBits(bitmap, &rect, LOCK_READ, FORMAT_PARGB, &mut locked) != 0
                        || locked.scan0.is_null()
                        || locked.stride < (w * 4) as i32
                    {
                        return Err("GDI+ no bloqueó los píxeles".into());
                    }
                    let mut px = Vec::with_capacity((w * h) as usize);
                    for row in 0..h as i32 {
                        let line = (locked.scan0 as *const u8).add((row * locked.stride) as usize);
                        for col in 0..w as usize {
                            let p = line.add(col * 4);
                            px.push([
                                f32::from(*p.add(2)) / 255.0,
                                f32::from(*p.add(1)) / 255.0,
                                f32::from(*p) / 255.0,
                                f32::from(*p.add(3)) / 255.0,
                            ]);
                        }
                    }
                    GdipBitmapUnlockBits(bitmap, &mut locked);
                    Ok(Raster {
                        w: w as i32,
                        h: h as i32,
                        px,
                    })
                })();
                GdipDisposeImage(bitmap);
                raster
            })();
            GdipDisposeImage(image);
            decoded
        })();
        GdiplusShutdown(token);
        result
    }
}

fn image_raster(
    caches: &mut CrosshairCaches,
    layer: &CrosshairLayerSpec,
) -> Option<std::rc::Rc<Raster>> {
    if layer.asset_data.is_empty() {
        return None;
    }
    // Clave por hash del data URL sin copiarlo entero en cada frame.
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in layer.asset_data.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let key = format!("{hash:016x}-{}", layer.asset_data.len());
    if let Some(cached) = caches.images.get(&key) {
        return cached.clone();
    }
    let decoded = materialize_asset(&layer.asset_data)
        .and_then(|path| decode_image(&path))
        .map(std::rc::Rc::new)
        .map_err(|error| {
            norbanner_shell::log::line(&format!(
                "mira: imagen '{}' no usable: {error}",
                layer.asset_name
            ));
            error
        })
        .ok();
    caches.images.insert(key, decoded.clone());
    decoded
}

/// Máscara alfa del texto (blanco sobre transparente con GDI), para
/// teñirla, rotarla y escalarla como cualquier otra capa.
fn text_raster(
    caches: &mut CrosshairCaches,
    layer: &CrosshairLayerSpec,
) -> Option<std::rc::Rc<Raster>> {
    if layer.text.trim().is_empty() {
        return None;
    }
    let key = format!("{}|{}", layer.text, layer.font_size.round() as i32);
    if let Some(cached) = caches.texts.get(&key) {
        return cached.clone();
    }
    let size = layer.font_size.max(6.0);
    let w = ((layer.text.chars().count() as f32 * size * 0.8) + 8.0).ceil() as i32;
    let h = (size * 1.5 + 8.0).ceil() as i32;
    let raster = Surface::new(w.clamp(8, 1024), h.clamp(8, 256)).map(|surface| {
        surface.clear();
        // SAFETY: DC del DIB; fuente borrada tras pintar.
        unsafe {
            let font = CreateFontW(
                -(size as i32),
                0,
                0,
                0,
                700,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide("Segoe UI").as_ptr(),
            );
            let old_font = SelectObject(surface.dc, font);
            SetBkMode(surface.dc, TRANSPARENT_BK);
            SetTextColor(surface.dc, 0x00FF_FFFF);
            let mut rect = RECTW {
                left: 4,
                top: 4,
                right: surface.w,
                bottom: surface.h,
            };
            let text_w = wide(&layer.text);
            DrawTextW(
                surface.dc,
                text_w.as_ptr(),
                -1,
                &mut rect,
                DT_LEFT | DT_TOP | DT_NOCLIP,
            );
            SelectObject(surface.dc, old_font);
            DeleteObject(font);
            let mut px = Vec::with_capacity((surface.w * surface.h) as usize);
            for i in 0..(surface.w * surface.h) as usize {
                let bits = *surface.bits.add(i);
                let alpha = f32::from(
                    (bits & 0xFF)
                        .max((bits >> 8) & 0xFF)
                        .max((bits >> 16) & 0xFF) as u8,
                ) / 255.0;
                px.push([alpha, alpha, alpha, alpha]);
            }
            Raster {
                w: surface.w,
                h: surface.h,
                px,
            }
        }
    });
    let raster = raster.map(std::rc::Rc::new);
    caches.texts.insert(key, raster.clone());
    raster
}

/// Lienzo premultiplicado donde se componen las capas por software:
/// rotación/escala/opacidad/contorno/glow exactos sin depender de las
/// transformaciones de GDI. Solo se recorre la caja de cada capa.
struct Canvas {
    side: i32,
    px: Vec<[f32; 4]>,
}

impl Canvas {
    fn blend(&mut self, x: i32, y: i32, rgb: (f32, f32, f32), alpha: f32) {
        if x < 0 || y < 0 || x >= self.side || y >= self.side || alpha <= 0.0 {
            return;
        }
        let a = alpha.clamp(0.0, 1.0);
        let dst = &mut self.px[(y * self.side + x) as usize];
        let keep = 1.0 - a;
        dst[0] = rgb.0 * a + dst[0] * keep;
        dst[1] = rgb.1 * a + dst[1] * keep;
        dst[2] = rgb.2 * a + dst[2] * keep;
        dst[3] = a + dst[3] * keep;
    }
}

fn rgb_f32(color: &str, fallback: (u8, u8, u8)) -> (f32, f32, f32) {
    let (r, g, b) = parse_color(color).unwrap_or(fallback);
    (
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    )
}

fn segment_distance(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (cx, cy) = (ax + dx * t, ay + dy * t);
    ((px - cx) * (px - cx) + (py - cy) * (py - cy)).sqrt()
}

fn box_sdf(px: f32, py: f32, cx: f32, cy: f32, half_w: f32, half_h: f32) -> f32 {
    let dx = (px - cx).abs() - half_w;
    let dy = (py - cy).abs() - half_h;
    let outside = (dx.max(0.0) * dx.max(0.0) + dy.max(0.0) * dy.max(0.0)).sqrt();
    outside + dx.max(dy).min(0.0)
}

/// Distancia con signo a la forma de la capa en coordenadas locales
/// (sin escalar): negativo dentro. `None` para texto/imagen (máscara).
fn shape_sdf(layer: &CrosshairLayerSpec, lx: f32, ly: f32) -> Option<f32> {
    let (w, h, t) = (layer.width, layer.height, layer.thickness);
    let sdf = match layer.kind.as_str() {
        "line" => box_sdf(lx, ly, layer.gap + w / 2.0, 0.0, w / 2.0, t / 2.0),
        "rect" => box_sdf(lx, ly, 0.0, 0.0, w / 2.0, h / 2.0),
        "triangle" => {
            let pts = [(0.0, -h / 2.0), (-w / 2.0, h / 2.0), (w / 2.0, h / 2.0)];
            let dist = (0..3)
                .map(|i| {
                    let (ax, ay) = pts[i];
                    let (bx, by) = pts[(i + 1) % 3];
                    segment_distance(lx, ly, ax, ay, bx, by)
                })
                .fold(f32::INFINITY, f32::min);
            // Dentro si está bajo las dos aristas inclinadas y sobre la base.
            let inside = ly <= h / 2.0
                && (h <= 0.0 || ly >= -h / 2.0 + (lx.abs() / (w / 2.0).max(0.001)) * h);
            if inside { -dist } else { dist }
        }
        "chevron" => {
            let left = segment_distance(lx, ly, -w / 2.0, h / 2.0, 0.0, -h / 2.0);
            let right = segment_distance(lx, ly, 0.0, -h / 2.0, w / 2.0, h / 2.0);
            left.min(right) - t / 2.0
        }
        "arc" => {
            let (rx, ry) = ((w / 2.0).max(0.001), (h / 2.0).max(0.001));
            let q = ((lx / rx) * (lx / rx) + (ly / ry) * (ly / ry)).sqrt();
            let ring = ((q - 1.0) * rx.min(ry)).abs() - t / 2.0;
            let opening = layer.gap.clamp(0.0, 350.0);
            if opening <= 0.0 {
                ring
            } else {
                // Apertura centrada arriba (-90°), como el editor.
                let angle = (ly / ry).atan2(lx / rx).to_degrees();
                let mut diff = (angle + 90.0).abs() % 360.0;
                if diff > 180.0 {
                    diff = 360.0 - diff;
                }
                if diff > opening / 2.0 {
                    ring
                } else {
                    let end = |sign: f32| {
                        let a = (-90.0 + sign * opening / 2.0).to_radians();
                        (rx * a.cos(), ry * a.sin())
                    };
                    let (ax, ay) = end(1.0);
                    let (bx, by) = end(-1.0);
                    segment_distance(lx, ly, ax, ay, ax, ay)
                        .min(segment_distance(lx, ly, bx, by, bx, by))
                        - t / 2.0
                }
            }
        }
        "circle" | "dot" => {
            let (rx, ry) = ((w / 2.0).max(0.001), (h / 2.0).max(0.001));
            let q = ((lx / rx) * (lx / rx) + (ly / ry) * (ly / ry)).sqrt();
            let dist = (q - 1.0) * rx.min(ry);
            if layer.kind == "dot" {
                dist
            } else {
                dist.abs() - t / 2.0
            }
        }
        "tshape" => {
            let t = t.min(w).min(h);
            let top = box_sdf(lx, ly, 0.0, -h / 2.0 + t / 2.0, w / 2.0, t / 2.0);
            let stem = box_sdf(lx, ly, 0.0, 0.0, t / 2.0, h / 2.0);
            top.min(stem)
        }
        _ => return None,
    };
    Some(sdf)
}

/// Muestra bilineal de un raster en coordenadas locales de la capa,
/// donde la capa mide `disp_w`×`disp_h`. Devuelve RGBA premultiplicado.
fn sample_raster(raster: &Raster, lx: f32, ly: f32, disp_w: f32, disp_h: f32) -> [f32; 4] {
    if disp_w <= 0.0 || disp_h <= 0.0 {
        return [0.0; 4];
    }
    let u = (lx / disp_w + 0.5) * raster.w as f32 - 0.5;
    let v = (ly / disp_h + 0.5) * raster.h as f32 - 0.5;
    if u < -1.0 || v < -1.0 || u > raster.w as f32 || v > raster.h as f32 {
        return [0.0; 4];
    }
    let (x0, y0) = (u.floor() as i32, v.floor() as i32);
    let (fx, fy) = (u - x0 as f32, v - y0 as f32);
    let at = |x: i32, y: i32| -> [f32; 4] {
        if x < 0 || y < 0 || x >= raster.w || y >= raster.h {
            [0.0; 4]
        } else {
            raster.px[(y * raster.w + x) as usize]
        }
    };
    let mut out = [0.0; 4];
    for (dx, dy, weight) in [
        (0, 0, (1.0 - fx) * (1.0 - fy)),
        (1, 0, fx * (1.0 - fy)),
        (0, 1, (1.0 - fx) * fy),
        (1, 1, fx * fy),
    ] {
        let px = at(x0 + dx, y0 + dy);
        for channel in 0..4 {
            out[channel] += px[channel] * weight;
        }
    }
    out
}

/// Radio de la forma local (sin grosor/contorno/glow): la línea se
/// extiende desde el hueco, el path hasta su ancla/tirador más lejano
/// y el resto es la semidiagonal de su caja. Lo comparten la caja de
/// dibujo de `draw_layer` y el lado de ventana de `crosshair_side`.
fn layer_shape_radius(layer: &CrosshairLayerSpec, disp_w: f32, disp_h: f32) -> f32 {
    match layer.kind.as_str() {
        "line" => layer.gap + disp_w,
        "path" => path_bounds_radius(&layer.points),
        _ => (disp_w * disp_w + disp_h * disp_h).sqrt() / 2.0,
    }
}

/// Capa `path` (0.6.0), paridad con el lienzo SVG del editor:
/// relleno `color` si `filled` (cerrando implícito recto aunque
/// `closed` sea false, como el fill de SVG; con `closed` el cierre
/// es la curva Bézier de vuelta), trazo `outline_color` de grosor
/// `thickness` centrado con uniones/extremos redondos (distancia a
/// la polilínea aplanada), glow como el resto de capas (silueta
/// expandida translúcida en `color`) y contorno extra expandiendo
/// la silueta `outline_width` en `outline_color` — en path ese color
/// ya es el trazo, así que el contorno extra lo engorda y bordea el
/// relleno con el mismo color (aceptado y documentado). `cx`/`cy`,
/// `scale` y `opacity` ya traen posición, rotación inversa,
/// animación y opacidad de capa aplicadas por `draw_layer`.
#[allow(clippy::too_many_arguments)]
fn draw_path_layer(
    canvas: &mut Canvas,
    layer: &CrosshairLayerSpec,
    cx: f32,
    cy: f32,
    scale: f32,
    opacity: f32,
    color: (f32, f32, f32),
    outline: (f32, f32, f32),
) {
    // Un path a medio dibujar (<2 puntos) se conserva pero no dibuja.
    if layer.points.len() < 2 {
        return;
    }
    let flat = flatten_path(&layer.points, layer.closed);
    let extent = (path_bounds_radius(&layer.points)
        + layer.thickness
        + layer.outline_width
        + layer.glow
        + 2.0)
        * scale;
    let (x0, x1) = (
        ((cx - extent).floor() as i32).max(0),
        ((cx + extent).ceil() as i32).min(canvas.side - 1),
    );
    let (y0, y1) = (
        ((cy - extent).floor() as i32).max(0),
        ((cy + extent).ceil() as i32).min(canvas.side - 1),
    );
    let rad = layer.rotation.to_radians();
    let (sin, cos) = (rad.sin(), rad.cos());

    // Campo de distancias una sola vez por píxel (relleno con signo y
    // trazo ya restado medio grosor), reusado por todas las pasadas:
    // aplanar y medir contra cada segmento por pasada sería repetir
    // el trabajo caro. Fuera de la silueta expandida no hay cobertura.
    let reach = layer.glow.max(layer.outline_width) + 1.0 / scale;
    let mut field: Vec<(i32, i32, f32, f32)> = Vec::new();
    for py in y0..=y1 {
        for px in x0..=x1 {
            let (dx, dy) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
            // Inversa de la rotación horaria y desescalado, como el resto.
            let lx = (dx * cos + dy * sin) / scale;
            let ly = (-dx * sin + dy * cos) / scale;
            let fill_sdf = if layer.filled {
                polygon_signed_distance(&flat, lx, ly)
            } else {
                f32::INFINITY
            };
            let stroke_sdf = if layer.thickness > 0.0 {
                polyline_distance(&flat, layer.closed, lx, ly) - layer.thickness / 2.0
            } else {
                f32::INFINITY
            };
            if fill_sdf.min(stroke_sdf) <= reach {
                field.push((px, py, fill_sdf, stroke_sdf));
            }
        }
    }

    #[derive(Clone, Copy)]
    enum Pass {
        Silhouette,
        Fill,
        Stroke,
    }
    // (expansión, color, alfa, qué distancia manda)
    type PassSpec = (f32, (f32, f32, f32), f32, Pass);
    // Pasadas en orden de pintado SVG: halo, contorno extra, relleno
    // y trazo encima (centrado, mitad sobre el relleno).
    let mut passes: Vec<PassSpec> = Vec::new();
    if layer.glow > 0.0 {
        passes.push((layer.glow, color, opacity * 0.16, Pass::Silhouette));
        passes.push((layer.glow / 2.0, color, opacity * 0.22, Pass::Silhouette));
    }
    if layer.outline_width > 0.0 {
        passes.push((layer.outline_width, outline, opacity, Pass::Silhouette));
    }
    if layer.filled {
        passes.push((0.0, color, opacity, Pass::Fill));
    }
    if layer.thickness > 0.0 {
        passes.push((0.0, outline, opacity, Pass::Stroke));
    }
    for (expand, pass_color, pass_alpha, pass) in passes {
        for &(px, py, fill_sdf, stroke_sdf) in &field {
            let sdf = match pass {
                Pass::Silhouette => fill_sdf.min(stroke_sdf),
                Pass::Fill => fill_sdf,
                Pass::Stroke => stroke_sdf,
            };
            let coverage = (0.5 - (sdf - expand) * scale).clamp(0.0, 1.0);
            if coverage > 0.0 {
                canvas.blend(px, py, pass_color, coverage * pass_alpha);
            }
        }
    }
}

fn draw_layer(
    canvas: &mut Canvas,
    caches: &mut CrosshairCaches,
    layer: &CrosshairLayerSpec,
    centre: f32,
    global_opacity: f32,
    anim_scale: f32,
    anim_opacity: f32,
) {
    if !layer.visible {
        return;
    }
    let scale = (layer.scale * anim_scale).max(0.01);
    let cx = centre + layer.x * anim_scale;
    let cy = centre + layer.y * anim_scale;
    let opacity = (global_opacity * layer.opacity * anim_opacity).clamp(0.0, 1.0);
    if opacity <= 0.0 {
        return;
    }
    let color = rgb_f32(&layer.color, (0, 255, 102));
    let outline = rgb_f32(&layer.outline_color, (0, 0, 0));

    if layer.kind == "path" {
        draw_path_layer(canvas, layer, cx, cy, scale, opacity, color, outline);
        return;
    }

    // Raster para texto/imagen y su tamaño de presentación.
    let (raster, disp_w, disp_h) = match layer.kind.as_str() {
        "image" => match image_raster(caches, layer) {
            Some(raster) => {
                let disp_w = if layer.width > 0.0 {
                    layer.width
                } else {
                    raster.w as f32
                };
                let disp_h = if layer.height > 0.0 {
                    layer.height
                } else {
                    disp_w * raster.h as f32 / raster.w.max(1) as f32
                };
                (Some(raster), disp_w, disp_h)
            }
            None => return,
        },
        "text" => match text_raster(caches, layer) {
            Some(raster) => {
                let (w, h) = (raster.w as f32, raster.h as f32);
                (Some(raster), w, h)
            }
            None => return,
        },
        _ => (None, layer.width, layer.height),
    };

    let shape_radius = layer_shape_radius(layer, disp_w, disp_h);
    let extent = (shape_radius + layer.thickness + layer.outline_width + layer.glow + 2.0)
        * scale;
    let (x0, x1) = (
        ((cx - extent).floor() as i32).max(0),
        ((cx + extent).ceil() as i32).min(canvas.side - 1),
    );
    let (y0, y1) = (
        ((cy - extent).floor() as i32).max(0),
        ((cy + extent).ceil() as i32).min(canvas.side - 1),
    );
    let rad = layer.rotation.to_radians();
    let (sin, cos) = (rad.sin(), rad.cos());

    // Pasadas: halo translúcido, contorno expandido y forma. En
    // máscaras (texto/imagen) expandir = muestrear desplazado.
    let mut passes: Vec<(f32, (f32, f32, f32), f32)> = Vec::new();
    if layer.glow > 0.0 {
        passes.push((layer.glow, color, opacity * 0.16));
        passes.push((layer.glow / 2.0, color, opacity * 0.22));
    }
    if layer.outline_width > 0.0 {
        let expand = if matches!(layer.kind.as_str(), "chevron" | "circle" | "arc") {
            layer.outline_width
        } else {
            layer.outline_width / 2.0
        };
        passes.push((expand, outline, opacity));
    }
    passes.push((0.0, color, opacity));

    for (expand, pass_color, pass_alpha) in passes {
        for py in y0..=y1 {
            for px in x0..=x1 {
                let (dx, dy) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
                // Inversa de la rotación horaria y desescalado.
                let lx = (dx * cos + dy * sin) / scale;
                let ly = (-dx * sin + dy * cos) / scale;
                if let Some(raster) = &raster {
                    let sample = if expand <= 0.0 {
                        sample_raster(raster, lx, ly, disp_w, disp_h)
                    } else {
                        let mut best = [0.0; 4];
                        for (ox, oy) in [
                            (expand, 0.0),
                            (-expand, 0.0),
                            (0.0, expand),
                            (0.0, -expand),
                            (expand * 0.7, expand * 0.7),
                            (expand * 0.7, -expand * 0.7),
                            (-expand * 0.7, expand * 0.7),
                            (-expand * 0.7, -expand * 0.7),
                        ] {
                            let s = sample_raster(raster, lx + ox, ly + oy, disp_w, disp_h);
                            if s[3] > best[3] {
                                best = s;
                            }
                        }
                        best
                    };
                    if sample[3] <= 0.0 {
                        continue;
                    }
                    if layer.kind == "image" && expand <= 0.0 {
                        // La imagen manda: su color, solo opacidad global.
                        let a = sample[3] * pass_alpha;
                        if a > 0.0 {
                            canvas.blend(
                                px,
                                py,
                                (
                                    sample[0] / sample[3].max(0.001),
                                    sample[1] / sample[3].max(0.001),
                                    sample[2] / sample[3].max(0.001),
                                ),
                                a,
                            );
                        }
                    } else {
                        canvas.blend(px, py, pass_color, sample[3] * pass_alpha);
                    }
                } else if let Some(sdf) = shape_sdf(layer, lx, ly) {
                    let coverage = (0.5 - (sdf - expand) * scale).clamp(0.0, 1.0);
                    if coverage > 0.0 {
                        canvas.blend(px, py, pass_color, coverage * pass_alpha);
                    }
                }
            }
        }
    }
}

/// Lado de la ventana de la mira: lo que ocupan las capas visibles
/// (con la expansión de la animación), acotado.
fn crosshair_side(
    caches: &mut CrosshairCaches,
    layers: &[CrosshairLayerSpec],
    anim_scale: f32,
) -> i32 {
    let mut extent = 24.0f32;
    for layer in layers.iter().filter(|l| l.visible) {
        let (disp_w, disp_h) = match layer.kind.as_str() {
            "text" => text_raster(caches, layer).map_or(
                (
                    layer.text.chars().count() as f32 * layer.font_size * 0.8,
                    layer.font_size * 1.5,
                ),
                |raster| (raster.w as f32, raster.h as f32),
            ),
            "image" if layer.width <= 0.0 || layer.height <= 0.0 => {
                image_raster(caches, layer).map_or((layer.width, layer.height), |raster| {
                    let disp_w = if layer.width > 0.0 {
                        layer.width
                    } else {
                        raster.w as f32
                    };
                    let disp_h = if layer.height > 0.0 {
                        layer.height
                    } else {
                        disp_w * raster.h as f32 / raster.w.max(1) as f32
                    };
                    (disp_w, disp_h)
                })
            }
            _ => (layer.width, layer.height),
        };
        let shape_radius = layer_shape_radius(layer, disp_w, disp_h);
        let radius = (shape_radius + layer.thickness + layer.outline_width + layer.glow + 2.0)
            * layer.scale;
        let offset = (layer.x * layer.x + layer.y * layer.y).sqrt();
        extent = extent.max((offset + radius) * anim_scale);
    }
    let side = (extent * 2.0).ceil() as i32 + 4;
    (side.clamp(48, 1024) + 1) & !1
}

fn draw_crosshair(
    hwnd: HWND,
    caches: &mut CrosshairCaches,
    cross: &Crosshair,
    layers: &[CrosshairLayerSpec],
    monitor: Rect,
    anim: (f32, f32),
) {
    let side = crosshair_side(caches, layers, anim.0);
    let mut canvas = Canvas {
        side,
        px: vec![[0.0; 4]; (side * side) as usize],
    };
    for layer in layers {
        // La opacidad legacy ya vive en cada capa (migración); aquí
        // solo manda la opacidad por capa y la de la animación.
        draw_layer(&mut canvas, caches, layer, side as f32 / 2.0, 1.0, anim.0, anim.1);
    }
    let Some(surface) = Surface::new(side, side) else {
        return;
    };
    // SAFETY: bits tiene side*side píxeles; el lienzo es RGBA
    // premultiplicado y el DIB espera bytes B, G, R, A en memoria
    // (pack_premultiplied_bgra, testeado en norbanner-core).
    unsafe {
        for (i, px) in canvas.px.iter().enumerate() {
            *surface.bits.add(i) = pack_premultiplied_bgra(*px);
        }
    }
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
    // Generación de config en memoria: forma parte de la firma de la
    // mira para no repintar si nada cambió (sin animación).
    let mut config_generation = 0u64;
    let mut fps_visible = true;
    let mut cross_visible = true;
    let mut registered: Vec<(i32, String)> = Vec::new();
    let mut last_touch = Instant::now() - Duration::from_secs(60);
    let mut caches = CrosshairCaches::default();
    let mut last_preset_id = String::new();
    let mut drawn_signature: Option<(u64, String, i32, i32, u32)> = None;
    let mut anim_started: Option<Instant> = None;
    let mut button_was_down = false;
    let mut last_fps_draw = Instant::now() - Duration::from_secs(60);

    loop {
        // Mensajes (hotkeys) sin bloquear.
        let mut cycle_requested = false;
        // SAFETY: MSG propio.
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_HOTKEY {
                    match msg.wparam {
                        1 => fps_visible = !fps_visible,
                        2 => cross_visible = !cross_visible,
                        3 => cycle_requested = true,
                        _ => {}
                    }
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        // Config en vivo (mtime), como el resto del shell.
        let mtime = std::fs::metadata(&config_path)
            .and_then(|m| m.modified())
            .ok();
        if mtime != config_mtime {
            config_mtime = mtime;
            config = norbanner_config::load_or_default(&config_path)
                .0
                .sanitized();
            config_generation += 1;
            config_changed_at = Instant::now();
            // Re-registrar hotkeys si cambiaron.
            let wanted = vec![
                (1, config.gaming.fps.hotkey.clone()),
                (2, config.gaming.crosshair.hotkey.clone()),
                (3, config.gaming.crosshair.cycle_hotkey.clone()),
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

        // Ciclar presets: integrados + del usuario. Se persiste con
        // update() (misma cerradura que Configuración: no se pisan) y
        // el diseño se copia para que el editor vea lo activo. Si el
        // archivo no se puede tocar, queda solo en memoria y se loguea.
        if cycle_requested && config.gaming.crosshair.enabled {
            let cross = &config.gaming.crosshair;
            let mut ids: Vec<String> = builtin_presets_cached()
                .iter()
                .map(|preset| preset.id.clone())
                .collect();
            ids.extend(cross.presets.iter().map(|preset| preset.id.clone()));
            if let Some(next) = cycle_next(&ids, &cross.active_preset_id) {
                let layers = builtin_presets_cached()
                    .iter()
                    .find(|preset| preset.id == next)
                    .map(|preset| preset.layers.clone())
                    .or_else(|| {
                        cross
                            .presets
                            .iter()
                            .find(|preset| preset.id == next)
                            .map(|preset| preset.layers.iter().map(layer_spec).collect())
                    })
                    .unwrap_or_default();
                let name = builtin_presets_cached()
                    .iter()
                    .find(|preset| preset.id == next)
                    .map(|preset| preset.name.clone())
                    .or_else(|| {
                        cross
                            .presets
                            .iter()
                            .find(|preset| preset.id == next)
                            .map(|preset| preset.name.clone())
                    })
                    .unwrap_or_else(|| next.clone());
                let apply = |mut cfg: Config| {
                    cfg.gaming.crosshair.active_preset_id = next.clone();
                    cfg.gaming.crosshair.design.id = next.clone();
                    cfg.gaming.crosshair.design.name = name.clone();
                    cfg.gaming.crosshair.design.layers = layers.iter().map(config_layer).collect();
                    cfg
                };
                match norbanner_config::update(&config_path, apply) {
                    Ok(updated) => {
                        config = updated;
                        config_mtime = std::fs::metadata(&config_path)
                            .and_then(|m| m.modified())
                            .ok();
                    }
                    Err(error) => {
                        norbanner_shell::log::line(&format!(
                            "mira: preset {next} solo en memoria, no se pudo guardar: {error}"
                        ));
                        config = apply(config.clone()).sanitized();
                    }
                }
                config_generation += 1;
                config_changed_at = Instant::now();
                norbanner_shell::log::line(&format!("mira: preset activo {next} ({name})"));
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
            if last_fps_draw.elapsed() < Duration::from_millis(100) {
                // En bucle rápido (animación/preview) el FPS no necesita
                // repintarse a 60 Hz; su ventana ya está presentada.
            } else if let (Some((_, _, monitor, _)), Some(text)) = (&front, fps_text(gaming)) {
                last_fps_draw = Instant::now();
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

        // Animación al clic: solo se mira el botón con la mira visible
        // y la animación activa. Pulso = se repite mientras se mantiene.
        let animation = &gaming.crosshair.animation;
        let mut anim = (1.0f32, 1.0f32);
        let mut anim_bucket = 0u32;
        if cross_show && animation.enabled {
            let vk = match animation.button.as_str() {
                "right" => 0x02,
                "middle" => 0x04,
                _ => 0x01,
            };
            // SAFETY: consulta de solo lectura del estado del botón.
            let down = unsafe { GetAsyncKeyState(vk) } < 0;
            if down && !button_was_down {
                anim_started = Some(Instant::now());
            }
            button_was_down = down;
            if let Some(started) = anim_started {
                let elapsed = started.elapsed().as_millis() as u32;
                let duration = animation.duration_ms.max(1);
                if animation.pulse && down {
                    let phase = elapsed % duration;
                    anim = animation_scale(phase, duration, animation.expand, true);
                    anim_bucket = elapsed / 16 + 1;
                } else if elapsed < duration {
                    anim = animation_scale(elapsed, duration, animation.expand, animation.pulse);
                    anim_bucket = elapsed / 16 + 1;
                } else {
                    anim_started = None;
                }
            }
        } else {
            button_was_down = false;
            anim_started = None;
        }
        let animating = anim_bucket > 0;

        if cross_show {
            if let Some((_, _, monitor, exe)) = &front {
                let (preset_id, layers) = resolve_crosshair_layers(&gaming.crosshair, exe);
                if preset_id != last_preset_id {
                    if !last_preset_id.is_empty() || preset_id != gaming.crosshair.active_preset_id
                    {
                        norbanner_shell::log::line(&format!("mira: preset {preset_id} para {exe}"));
                    }
                    last_preset_id = preset_id.clone();
                }
                let (mcx, mcy) = monitor.center();
                let signature = (
                    config_generation,
                    preset_id,
                    mcx as i32,
                    mcy as i32,
                    anim_bucket,
                );
                // Sin animación y con la misma firma no se repinta: la
                // ventana layered ya está topmost con ese contenido.
                if drawn_signature.as_ref() != Some(&signature) {
                    draw_crosshair(
                        cross_hwnd,
                        &mut caches,
                        &gaming.crosshair,
                        &layers,
                        *monitor,
                        anim,
                    );
                    drawn_signature = Some(signature);
                } else {
                    // Keeper topmost sin repintar el contenido.
                    // SAFETY: ventana propia.
                    unsafe {
                        SetWindowPos(
                            cross_hwnd,
                            HWND_TOPMOST,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                        );
                    }
                }
            }
        } else {
            // SAFETY: ventana propia.
            unsafe { ShowWindow(cross_hwnd, SW_HIDE) };
            drawn_signature = None;
        }

        // 16 ms solo animando o en vista previa; 250 ms en reposo.
        let fast = animating || (preview && gaming.crosshair.enabled);
        std::thread::sleep(Duration::from_millis(if fast { 16 } else { 250 }));
    }
}
