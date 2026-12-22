//! Window procedures and hooks only record what happened; the main loop
//! handles it afterwards. That keeps every handler free of re-entrancy:
//! Windows calls window procedures from inside many APIs the shell uses
//! (focusing, showing, resizing windows).

use std::{
    collections::VecDeque,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    MouseMove {
        hwnd: isize,
        x: i32,
        y: i32,
    },
    MouseDown {
        hwnd: isize,
        x: i32,
        y: i32,
        right: bool,
    },
    MouseUp {
        hwnd: isize,
        x: i32,
        y: i32,
        right: bool,
    },
    Wheel {
        hwnd: isize,
        x: i32,
        y: i32,
        delta: i32,
    },
    MouseLeave {
        hwnd: isize,
    },
    Key {
        vk: u16,
        ctrl: bool,
        shift: bool,
        win: bool,
    },
    Char(char),
    Deactivated {
        hwnd: isize,
    },
    Command(String),
    /// A service posted its message (see `app::WM_*`).
    Service(u32),
    SettingChange {
        action: u32,
        area: String,
    },
    DisplayChange,
    Timer(usize),
    /// The Windows key was tapped on its own.
    SuperTap,
    /// Ctrl+Win+digit: switch to this workspace (0-based).
    Workspace(usize),
    /// Win+digit: the bar's app with that place (0-based); with Shift,
    /// another window of it.
    AppKey {
        index: usize,
        new: bool,
    },
    /// The Windows key went down or up.
    WinKey(bool),
    /// Win+Space: the next keyboard language (+1), or the previous (−1).
    LanguageKey(i32),
    /// A volume key the shell took from Windows: +1, −1, or 0 for mute.
    VolumeKey(i32),
    Hotkey(i32),
    Foreground,
    /// The mouse moved somewhere on the screen (raw input): time to look
    /// where the pointer is.
    PointerMoved,
    /// Files dragged from another program are over the dashboard, or left.
    FilesOver(bool),
    /// Files, a picture or text were let go on the dashboard.
    FilesDropped(crate::draft::Taken),
    WindowsChanged,
    TaskbarCreated,
    /// Time to see whether the graphics card is still there.
    CheckGpu,
    Quit,
}

/// 0.7.7: la cola es global, no del hilo principal. El hook de
/// teclado vive en su propio hilo (ver `hotkeys`) para que un hilo
/// principal ocupado renderizando o en un menú modal no deje la
/// tecla Windows sin responder hasta que Windows se salte el hook
/// y Explorer abra su Inicio. Quien encola desde otro hilo
/// despierta al principal, que puede estar en `WaitMessage`.
static QUEUE: Mutex<VecDeque<Event>> = Mutex::new(VecDeque::new());
/// Hilo principal, al que hay que despertar (0 = aún no se sabe).
static WAKE_THREAD: AtomicU32 = AtomicU32::new(0);
/// Ya hay un aviso de despertar en camino: no inundar la cola de
/// mensajes del hilo principal con uno por evento.
static WAKE_PENDING: AtomicBool = AtomicBool::new(false);

/// Mensaje de despertar para el hilo principal. Va como mensaje de
/// hilo (sin ventana), así que ningún procedimiento lo ve: solo
/// saca al bucle principal de `WaitMessage` para drenar la cola.
pub const WM_WAKE: u32 = 0x8000 + 16;

/// Dice qué hilo es el principal, para despertarlo al encolar
/// desde otro hilo.
pub fn set_wake_thread(thread: u32) {
    WAKE_THREAD.store(thread, Ordering::Relaxed);
}

pub fn push(event: Event) {
    {
        let mut q = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        // Coalesce pointer motion: only the latest position matters.
        if let Event::MouseMove { hwnd, .. } = event
            && let Some(Event::MouseMove { hwnd: last, .. }) = q.back()
            && *last == hwnd
        {
            q.pop_back();
        }
        if matches!(event, Event::WindowsChanged | Event::Foreground) && q.contains(&event) {
            return;
        }
        q.push_back(event);
    }
    wake_main_thread();
}

/// Despierta al hilo principal si quien encoló fue otro hilo.
fn wake_main_thread() {
    let wake = WAKE_THREAD.load(Ordering::Relaxed);
    if wake == 0 {
        return;
    }
    // SAFETY: Reads this thread's id.
    let me = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };
    if me == wake || WAKE_PENDING.swap(true, Ordering::AcqRel) {
        return;
    }
    // SAFETY: Posts the wake message to the main thread's queue.
    let posted = unsafe {
        windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
            wake,
            WM_WAKE,
            windows::Win32::Foundation::WPARAM(0),
            windows::Win32::Foundation::LPARAM(0),
        )
    };
    if posted.is_err() {
        WAKE_PENDING.store(false, Ordering::Relaxed);
    }
}

pub fn pop() -> Option<Event> {
    let mut q = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(event) = q.pop_front() {
        return Some(event);
    }
    // Cola drenada: el próximo evento de otro hilo vuelve a
    // despertar. Se limpia el aviso y se mira otra vez, para que
    // un evento que entró entre la primera mirada y la limpieza
    // no se quede esperando un aviso que ya no vendrá.
    WAKE_PENDING.store(false, Ordering::Relaxed);
    q.pop_front()
}
