//! Fork ft TonyMorony: the rename dialog for category groups, drawn as
//! one of Norbanner's own cards (ft.8).
//!
//! Renaming used to go through the launcher (`>grupo <name>`, ft.5),
//! which did not work on Tony's PC; ft.6 made it a plain native dialog,
//! which worked from ft.7 but looked like classic Windows next to the
//! shell. Now the card is owner-drawn with the active theme's palette
//! (surface, containers, primary, outline — the same Material roles the
//! menus and panels use), so changing the theme recolours the dialog
//! with everything else. The edit box and the buttons stay real Win32
//! controls (keyboard, selection, Tab), painted over by hand.
//!
//! The message pump is ft.7's, unchanged: no `PostQuitMessage`, a
//! `WM_QUIT` is re-posted for the shell's main loop, and the loop ends
//! on `state.done`. That is what fixed the ft.6 "crash".

use std::sync::atomic::{AtomicU32, Ordering};

use norbanner_theme::{Color, Palette};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, CreateFontW, CreatePen, CreateRoundRectRgn, CreateSolidBrush,
            DeleteObject, DrawTextW, DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER, Ellipse,
            EndPaint, GetMonitorInfoW, HFONT, HBRUSH, MONITOR_DEFAULTTONEAREST, MONITORINFO,
            MonitorFromPoint, PAINTSTRUCT, PS_SOLID, RoundRect, ScreenToClient, SelectObject,
            SetBkColor, SetWindowRgn,
            SetBkMode, SetTextColor, TRANSPARENT,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED},
            Input::KeyboardAndMouse::{EnableWindow, SetFocus},
            WindowsAndMessaging::{
                BS_DEFPUSHBUTTON, BS_OWNERDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow,
                DispatchMessageW, GWLP_USERDATA, GetClientRect,
                GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, IDC_ARROW,
                IsDialogMessageW, LoadCursorW, MSG, PM_REMOVE,
                PeekMessageW, PostQuitMessage, RegisterClassW, SendMessageW,
                SetForegroundWindow, SetWindowLongPtrW, ShowWindow, SW_SHOW,
                TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND,
                WM_DESTROY, WM_QUIT, WNDCLASSW, WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
                WS_POPUP, WS_TABSTOP, WS_VISIBLE, WaitMessage,
            },
        },
    },
    core::{HSTRING, PCWSTR, w},
};

const CLASS: PCWSTR = w!("NorbannerFtRename");
const EDIT_ID: usize = 101;
const EM_SETSEL: u32 = 0x00B1;
const OK_ID: usize = 1; // IDOK: Enter in the edit box lands here.
const CANCEL_ID: usize = 2; // IDCANCEL: Esc lands here.
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_NCHITTEST: u32 = 0x0084;
const WM_DRAWITEM: u32 = 0x002B;
const WM_CTLCOLOREDIT: u32 = 0x0133;
const HTCAPTION: isize = 2;
const CS_DROPSHADOW: u32 = 0x0002_0000;

static REGISTERED: AtomicU32 = AtomicU32::new(0);

/// How the dialog looks: the theme as it is when it opens.
#[derive(Clone)]
pub struct Look {
    pub palette: Palette,
    /// Liquid glass tint (0–1) while that theme is on.
    pub glass_tint: Option<f32>,
    /// Corner radius in logical pixels, after the user's rounding scale.
    pub radius: f32,
    /// The shell's sans font family.
    pub font: String,
}

/// The palette resolved to solid colours GDI can paint. Translucent
/// roles (liquid glass containers) are blended over the card first, so
/// the card reads as the same glass the menus draw.
#[derive(Clone, Copy)]
struct Colours {
    card: COLORREF,
    border: COLORREF,
    title: COLORREF,
    field: COLORREF,
    field_border: COLORREF,
    field_text: COLORREF,
    accent: COLORREF,
    on_accent: COLORREF,
    button: COLORREF,
    button_text: COLORREF,
}

fn blend(fg: Color, bg: Color) -> Color {
    bg.mix(fg.with_alpha(1.0), fg.a.clamp(0.0, 1.0))
}

fn colorref(c: Color) -> COLORREF {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    COLORREF(byte(c.r) | (byte(c.g) << 8) | (byte(c.b) << 16))
}

impl Colours {
    fn of(look: &Look) -> Self {
        let p = &look.palette;
        // The card: the menus' container over the surface; with liquid
        // glass the surface itself, tinted towards the primary as the
        // glass tint asks, so it sits with the other panes.
        let mut card = blend(p.surface_container_high, p.surface);
        if let Some(tint) = look.glass_tint {
            card = card.mix(p.primary, tint.clamp(0.0, 1.0) * 0.35);
        }
        let field = blend(p.surface_container_highest, card);
        Self {
            card: colorref(card),
            border: colorref(blend(p.outline_variant, card)),
            title: colorref(p.on_surface),
            field: colorref(field),
            field_border: colorref(blend(p.outline, card)),
            field_text: colorref(p.on_surface),
            accent: colorref(p.primary),
            on_accent: colorref(p.on_primary),
            button: colorref(field),
            button_text: colorref(p.on_surface),
        }
    }
}

struct State {
    edit: HWND,
    result: Option<String>,
    done: bool,
    title: String,
    colours: Colours,
    scale: f32,
    radius: i32,
    field_rect: RECT,
    title_font: HFONT,
    font: HFONT,
    field_brush: HBRUSH,
}

impl State {
    fn px(&self, v: f32) -> i32 {
        (v * self.scale).round() as i32
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: GWLP_USERDATA holds the State pointer set right after the
    // window is created, and cleared before it is destroyed.
    let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut State;
    match msg {
        WM_COMMAND if !state.is_null() => {
            let id = wparam.0 & 0xffff;
            // SAFETY: `state` outlives the window (see `ask`).
            let state = unsafe { &mut *state };
            match id {
                OK_ID => {
                    state.result = Some(read_text(state.edit));
                    state.done = true;
                    // SAFETY: Destroys our own dialog.
                    let _ = unsafe { DestroyWindow(hwnd) };
                    LRESULT(0)
                }
                CANCEL_ID => {
                    state.done = true;
                    // SAFETY: Destroys our own dialog.
                    let _ = unsafe { DestroyWindow(hwnd) };
                    LRESULT(0)
                }
                _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
            }
        }
        WM_CLOSE => {
            if !state.is_null() {
                // SAFETY: `state` outlives the window (see `ask`).
                unsafe { (*state).done = true };
            }
            // SAFETY: Destroys our own dialog.
            let _ = unsafe { DestroyWindow(hwnd) };
            LRESULT(0)
        }
        // No PostQuitMessage here (ft.7): the dialog runs on the shell's
        // own thread, and a WM_QUIT left in the queue made the shell's
        // main loop quit right after renaming — the "crash" Tony saw.
        // The loop in `ask` ends on `state.done` instead.
        WM_DESTROY => LRESULT(0),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT if !state.is_null() => {
            // SAFETY: `state` outlives the window (see `ask`).
            paint(hwnd, unsafe { &*state });
            LRESULT(0)
        }
        WM_DRAWITEM if !state.is_null() => {
            // SAFETY: lparam points at the DRAWITEMSTRUCT Windows filled
            // in for this message; `state` outlives the window.
            let item = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
            draw_button(item, unsafe { &*state });
            LRESULT(1)
        }
        WM_CTLCOLOREDIT if !state.is_null() => {
            // SAFETY: wparam is the edit control's device context.
            let state = unsafe { &*state };
            unsafe {
                SetTextColor(
                    windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut core::ffi::c_void),
                    state.colours.field_text,
                );
                SetBkColor(
                    windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut core::ffi::c_void),
                    state.colours.field,
                );
            }
            LRESULT(state.field_brush.0 as isize)
        }
        WM_NCHITTEST => {
            // Dragging by the title strip moves the card, like a panel.
            let mut point = POINT {
                x: (lparam.0 & 0xffff) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xffff) as i16 as i32,
            };
            // SAFETY: Converts the cursor point to our client area.
            let _ = unsafe { ScreenToClient(hwnd, &mut point) };
            if !state.is_null() && point.y < unsafe { (*state).px(52.0) } {
                return LRESULT(HTCAPTION);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        // SAFETY: Default handling for everything else.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Paints the card: rounded surface, hairline border, accent dot and
/// title, and the field's rounded well behind the edit control.
fn paint(hwnd: HWND, state: &State) {
    // SAFETY: Painting our own window between BeginPaint/EndPaint; every
    // GDI object created here is deleted before returning.
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);
        let c = &state.colours;
        let card_brush = CreateSolidBrush(c.card);
        let border_pen = CreatePen(PS_SOLID, 1, c.border);
        let old_brush = SelectObject(hdc, card_brush.into());
        let old_pen = SelectObject(hdc, border_pen.into());
        let _ = RoundRect(
            hdc,
            client.left,
            client.top,
            client.right,
            client.bottom,
            state.radius * 2,
            state.radius * 2,
        );
        // Accent dot, like the plugin cards' grip strip.
        let dot_brush = CreateSolidBrush(c.accent);
        let null_pen = CreatePen(PS_SOLID, 1, c.accent);
        SelectObject(hdc, dot_brush.into());
        SelectObject(hdc, null_pen.into());
        let (dx, dy, d) = (state.px(20.0), state.px(22.0), state.px(9.0));
        let _ = Ellipse(hdc, dx, dy, dx + d, dy + d);
        // Title.
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, c.title);
        let old_font = SelectObject(hdc, state.title_font.into());
        let mut title_rect = RECT {
            left: dx + d + state.px(10.0),
            top: state.px(14.0),
            right: client.right - state.px(20.0),
            bottom: state.px(52.0),
        };
        let mut title: Vec<u16> = state.title.encode_utf16().collect();
        DrawTextW(
            hdc,
            &mut title,
            &mut title_rect,
            DT_LEFT | DT_SINGLELINE | DT_VCENTER,
        );
        // The field's well.
        let field_brush = CreateSolidBrush(c.field);
        let field_pen = CreatePen(PS_SOLID, 1, c.field_border);
        SelectObject(hdc, field_brush.into());
        SelectObject(hdc, field_pen.into());
        let f = state.field_rect;
        let fr = state.px(12.0);
        let _ = RoundRect(hdc, f.left, f.top, f.right, f.bottom, fr * 2, fr * 2);
        SelectObject(hdc, old_font);
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        let _ = DeleteObject(field_pen.into());
        let _ = DeleteObject(field_brush.into());
        let _ = DeleteObject(null_pen.into());
        let _ = DeleteObject(dot_brush.into());
        let _ = DeleteObject(border_pen.into());
        let _ = DeleteObject(card_brush.into());
        let _ = EndPaint(hwnd, &ps);
    }
}

/// One owner-drawn button: a pill in the theme's colours — primary for
/// OK, the field's container for Cancel — pressed and focus states
/// included.
fn draw_button(item: &DRAWITEMSTRUCT, state: &State) {
    // SAFETY: item.hDC and item.rcItem are valid for this message; every
    // GDI object created here is deleted before returning.
    unsafe {
        let c = &state.colours;
        let primary = item.CtlID as usize == OK_ID;
        let (fill, ink) = if primary {
            (c.accent, c.on_accent)
        } else {
            (c.button, c.button_text)
        };
        let pressed = item.itemState.0 & ODS_SELECTED.0 != 0;
        let fill = if pressed { shade(fill, 0.82) } else { fill };
        let hdc = item.hDC;
        let r = item.rcItem;
        // Clear the corners with the card colour first.
        let card_brush = CreateSolidBrush(c.card);
        let card_pen = CreatePen(PS_SOLID, 1, c.card);
        let old_brush = SelectObject(hdc, card_brush.into());
        let old_pen = SelectObject(hdc, card_pen.into());
        let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 4, 4);
        let brush = CreateSolidBrush(fill);
        let edge = if item.itemState.0 & ODS_FOCUS.0 != 0 {
            c.accent
        } else {
            fill
        };
        let pen = CreatePen(PS_SOLID, 1, edge);
        SelectObject(hdc, brush.into());
        SelectObject(hdc, pen.into());
        let radius = (r.bottom - r.top) / 2;
        let _ = RoundRect(
            hdc,
            r.left,
            r.top,
            r.right,
            r.bottom,
            radius * 2,
            radius * 2,
        );
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, ink);
        let old_font = SelectObject(hdc, state.font.into());
        let mut label = read_text(item.hwndItem).encode_utf16().collect::<Vec<u16>>();
        let mut text_rect = r;
        DrawTextW(
            hdc,
            &mut label,
            &mut text_rect,
            DT_CENTER | DT_SINGLELINE | DT_VCENTER,
        );
        SelectObject(hdc, old_font);
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        let _ = DeleteObject(pen.into());
        let _ = DeleteObject(brush.into());
        let _ = DeleteObject(card_pen.into());
        let _ = DeleteObject(card_brush.into());
    }
}

/// `colour` scaled towards black (pressed buttons).
fn shade(colour: COLORREF, by: f32) -> COLORREF {
    let ch = |shift: u32| (((colour.0 >> shift) & 0xff) as f32 * by) as u32;
    COLORREF(ch(0) | (ch(8) << 8) | (ch(16) << 16))
}

fn read_text(edit: HWND) -> String {
    // SAFETY: `edit` is our edit control; the buffer is sized from its
    // own reported length.
    unsafe {
        let len = GetWindowTextLengthW(edit).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let copied = GetWindowTextW(edit, &mut buf).max(0) as usize;
        String::from_utf16_lossy(&buf[..copied.min(len)])
    }
}

fn register_class() {
    if REGISTERED.swap(1, Ordering::Relaxed) == 1 {
        return;
    }
    // SAFETY: Registers a class with a static name and procedure. The
    // drop shadow is the one the menus get from the shell's renderer,
    // approximated by the system's.
    unsafe {
        if let Ok(instance) = GetModuleHandleW(None) {
            RegisterClassW(&WNDCLASSW {
                style: windows::Win32::UI::WindowsAndMessaging::WNDCLASS_STYLES(CS_DROPSHADOW),
                lpfnWndProc: Some(proc),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            });
        }
    }
}

fn make_font(family: &str, height: i32, weight: i32) -> HFONT {
    let family = HSTRING::from(family);
    // SAFETY: Creates a font; Windows substitutes when the family is
    // missing, so this never fails in practice.
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            windows::Win32::Graphics::Gdi::FONT_CHARSET(1), // DEFAULT
            windows::Win32::Graphics::Gdi::FONT_OUTPUT_PRECISION(0),
            windows::Win32::Graphics::Gdi::FONT_CLIP_PRECISION(0),
            windows::Win32::Graphics::Gdi::FONT_QUALITY(5), // CLEARTYPE
            0,
            &family,
        )
    }
}

/// Shows the dialog near (`x`, `y`) in screen pixels, owned by `owner`,
/// with `current` already typed and selected, in `look`'s colours.
/// `Some(name)` on OK (the name may be empty), `None` on Cancel/Esc.
pub fn ask(
    owner: HWND,
    at: (i32, i32),
    title: &str,
    current: &str,
    ok_label: &str,
    cancel_label: &str,
    look: &Look,
) -> Option<String> {
    register_class();
    // SAFETY: Our own module handle.
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    // SAFETY: Reads the owner's DPI; 96 when it cannot.
    let dpi = unsafe { GetDpiForWindow(owner) };
    let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    let px = |v: f32| (v * scale).round() as i32;
    let (w, h) = (px(360.0), px(168.0));
    // Keep the whole card on the monitor it opens on.
    let (mut x, mut y) = at;
    // SAFETY: The monitor nearest the opening point and its work area.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            let work = info.rcWork;
            x = x.clamp(work.left, (work.right - w).max(work.left));
            y = y.clamp(work.top, (work.bottom - h).max(work.top));
        }
    }
    let colours = Colours::of(look);
    let pad = px(20.0);
    let field_rect = RECT {
        left: pad,
        top: px(56.0),
        right: w - pad,
        bottom: px(56.0) + px(44.0),
    };
    let mut state = Box::new(State {
        edit: HWND::default(),
        result: None,
        done: false,
        title: title.to_string(),
        colours,
        scale,
        radius: px(look.radius.clamp(4.0, 28.0)),
        field_rect,
        title_font: make_font(&look.font, px(16.0), 600),
        font: make_font(&look.font, px(14.0), 500),
        // SAFETY: A brush in the field colour, deleted after the loop.
        field_brush: unsafe { CreateSolidBrush(colours.field) },
    });
    let title_w = HSTRING::from(title);
    // SAFETY: Creates our dialog window; every handle is checked.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            CLASS,
            &title_w,
            WS_POPUP,
            x,
            y,
            w,
            h,
            Some(owner),
            None,
            Some(instance.into()),
            None,
        )
    };
    let hwnd = match hwnd {
        Ok(hwnd) => hwnd,
        Err(_) => {
            cleanup(&state);
            return None;
        }
    };
    // SAFETY: The pointer stays valid until the window is destroyed and
    // the loop below ends; it is cleared right after.
    unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, &raw mut *state as isize) };
    // Rounded corners, the menus' radius after the user's scale.
    // SAFETY: A region shaped like the card; Windows owns it after.
    unsafe {
        let region = CreateRoundRectRgn(0, 0, w + 1, h + 1, state.radius * 2, state.radius * 2);
        if !region.is_invalid() {
            SetWindowRgn(hwnd, Some(region), true);
        }
    }

    let current = HSTRING::from(current);
    // SAFETY: Child controls of our dialog. The edit sits inside the
    // painted field well; the buttons are owner-drawn pills.
    let edit = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            &current,
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(0x80), // ES_AUTOHSCROLL
            field_rect.left + px(14.0),
            field_rect.top + px(11.0),
            field_rect.right - field_rect.left - px(28.0),
            px(22.0),
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                EDIT_ID as *mut core::ffi::c_void,
            )),
            Some(instance.into()),
            None,
        )
    };
    let edit = match edit {
        Ok(edit) => edit,
        Err(_) => {
            // SAFETY: Destroys our own dialog.
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(hwnd);
            }
            cleanup(&state);
            return None;
        }
    };
    state.edit = edit;
    let ok = HSTRING::from(ok_label);
    let cancel = HSTRING::from(cancel_label);
    let (btn_w, btn_h) = (px(104.0), px(38.0));
    let btn_y = h - pad - btn_h;
    // SAFETY: Child controls of our dialog.
    unsafe {
        let _ = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            &cancel,
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32),
            w - pad - btn_w * 2 - px(10.0),
            btn_y,
            btn_w,
            btn_h,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                CANCEL_ID as *mut core::ffi::c_void,
            )),
            Some(instance.into()),
            None,
        );
        let _ = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            &ok,
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | WINDOW_STYLE(BS_OWNERDRAW as u32 | BS_DEFPUSHBUTTON as u32),
            w - pad - btn_w,
            btn_y,
            btn_w,
            btn_h,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                OK_ID as *mut core::ffi::c_void,
            )),
            Some(instance.into()),
            None,
        );
        for child in [edit] {
            SendMessageW(
                child,
                windows::Win32::UI::WindowsAndMessaging::WM_SETFONT,
                Some(WPARAM(state.font.0 as usize)),
                Some(LPARAM(1)),
            );
        }
        // Modal: the owner waits, the dialog takes the keyboard with the
        // current name selected, ready to type over.
        let _ = EnableWindow(owner, false);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(edit));
        SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
    }

    // The dialog's own loop, shaped like the menu popup's (popup.rs):
    // peek, never block inside GetMessageW, and a WM_QUIT belongs to the
    // shell's main loop — re-post it and bail out. IsDialogMessageW
    // turns Enter into IDOK and Esc into IDCANCEL, and Tab moves
    // between the controls. The loop ends when the dialog is done
    // (OK/Cancel/close), never on a quit we posted ourselves.
    norbanner_shell::log::line("rename dialog: shown");
    let mut msg = MSG::default();
    // SAFETY: Standard message pump on this thread; every message is
    // either the dialog's, dispatched as usual, or the shell's quit.
    unsafe {
        while !state.done {
            let mut pumped = false;
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                pumped = true;
                if msg.message == WM_QUIT {
                    // Leave the quit for the shell's own loop.
                    PostQuitMessage(msg.wParam.0 as i32);
                    state.done = true;
                    break;
                }
                if !IsDialogMessageW(hwnd, &msg).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if state.done {
                    break;
                }
            }
            if !state.done && !pumped {
                // Blocks until a message arrives.
                let _ = WaitMessage();
            }
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let _ = EnableWindow(owner, true);
        let _ = SetForegroundWindow(owner);
    }
    norbanner_shell::log::line(&format!(
        "rename dialog: closed, result {:?}",
        state.result
    ));
    let result = state.result.take();
    cleanup(&state);
    result
}

fn cleanup(state: &State) {
    // SAFETY: Fonts and brush created in `ask`, no longer in use.
    unsafe {
        let _ = DeleteObject(state.title_font.into());
        let _ = DeleteObject(state.font.into());
        let _ = DeleteObject(state.field_brush.into());
    }
}
