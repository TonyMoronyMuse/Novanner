//! Fork ft TonyMorony: a small native rename dialog (an edit box with
//! OK/Cancel), shown modally from a right-click menu.
//!
//! Renaming a category group used to go through the launcher
//! (`>grupo <name>`), which did not work on Tony's PC: too many links
//! (menu, drawer opening, keyboard focus, query parsing, Enter picking
//! the row). This dialog is the whole path: right-click, type, Enter.

use std::sync::atomic::{AtomicU32, Ordering};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, GetStockObject, HBRUSH},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{EnableWindow, SetFocus},
            WindowsAndMessaging::{
                BS_DEFPUSHBUTTON, CreateWindowExW, DefWindowProcW, DestroyWindow,
                DispatchMessageW, GWLP_USERDATA, GetWindowLongPtrW, GetWindowTextLengthW,
                GetWindowTextW, IDC_ARROW, IsDialogMessageW, LoadCursorW, MSG, PM_REMOVE,
                PeekMessageW, PostQuitMessage, RegisterClassW, SendMessageW,
                SetForegroundWindow, SetWindowLongPtrW, TranslateMessage, WINDOW_EX_STYLE,
                WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_QUIT, WNDCLASSW, WS_CAPTION,
                WaitMessage,
                WS_CHILD, WS_EX_DLGMODALFRAME, WS_EX_TOPMOST, WS_POPUP, WS_SYSMENU, WS_TABSTOP,
                WS_VISIBLE,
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

static REGISTERED: AtomicU32 = AtomicU32::new(0);

struct State {
    edit: HWND,
    result: Option<String>,
    done: bool,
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
        // SAFETY: Default handling for everything else.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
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
    // SAFETY: Registers a class with a static name and procedure.
    unsafe {
        if let Ok(instance) = GetModuleHandleW(None) {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as *mut core::ffi::c_void),
                ..Default::default()
            });
        }
    }
}

/// Shows the dialog near (`x`, `y`) in screen pixels, owned by `owner`,
/// with `current` already typed and selected. `Some(name)` on OK (the
/// name may be empty), `None` on Cancel/Esc/close.
pub fn ask(
    owner: HWND,
    at: (i32, i32),
    title: &str,
    current: &str,
    ok_label: &str,
    cancel_label: &str,
) -> Option<String> {
    register_class();
    // SAFETY: Our own module handle.
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    // SAFETY: Reads the owner's DPI; 96 when it cannot.
    let dpi = unsafe { GetDpiForWindow(owner) };
    let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    let px = |v: f32| (v * scale).round() as i32;
    let (w, h) = (px(340.0), px(118.0));
    let title = HSTRING::from(title);
    // SAFETY: Creates our dialog window; every handle is checked.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_DLGMODALFRAME | WS_EX_TOPMOST,
            CLASS,
            &title,
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            at.0,
            at.1,
            w,
            h,
            Some(owner),
            None,
            Some(instance.into()),
            None,
        )
    }
    .ok()?;

    let mut state = Box::new(State {
        edit: HWND::default(),
        result: None,
        done: false,
    });
    // SAFETY: The pointer stays valid until the window is destroyed and
    // the loop below ends; it is cleared right after.
    unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, &raw mut *state as isize) };

    let pad = px(14.0);
    let edit_h = px(28.0);
    let btn_w = px(96.0);
    let btn_h = px(30.0);
    let client_w = w - px(16.0);
    let current = HSTRING::from(current);
    // SAFETY: Child controls of our dialog.
    let edit = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0x200), // WS_EX_CLIENTEDGE
            w!("EDIT"),
            &current,
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(0x80), // ES_AUTOHSCROLL
            pad,
            pad,
            client_w - pad * 2,
            edit_h,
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
            return None;
        }
    };
    state.edit = edit;
    let ok = HSTRING::from(ok_label);
    let cancel = HSTRING::from(cancel_label);
    // SAFETY: Child controls of our dialog.
    unsafe {
        let _ = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            &cancel,
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            client_w - pad - btn_w * 2 - px(8.0),
            pad + edit_h + px(12.0),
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
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
            client_w - pad - btn_w,
            pad + edit_h + px(12.0),
            btn_w,
            btn_h,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                OK_ID as *mut core::ffi::c_void,
            )),
            Some(instance.into()),
            None,
        );
        // The system font on every control, so it does not look like 1995.
        let font = GetStockObject(windows::Win32::Graphics::Gdi::DEFAULT_GUI_FONT);
        for child in [edit] {
            SendMessageW(
                child,
                windows::Win32::UI::WindowsAndMessaging::WM_SETFONT,
                Some(WPARAM(font.0 as usize)),
                Some(LPARAM(1)),
            );
        }
        // Modal: the owner waits, the dialog takes the keyboard with the
        // current name selected, ready to type over.
        let _ = EnableWindow(owner, false);
        let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::SW_SHOW,
        );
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
    state.result.take()
}
