//! Novanner by TonyMorony — Rendimiento/Gaming.
//!
//! Contador de FPS sin inyección ni hooks, basado en Bear Performance
//! 0.5.3, de Bear Client y Saayk (MIT); ver `LICENSE-BEAR`. Una sesión
//! ETW en tiempo real escucha los eventos «Present» que DirectX emite
//! por fotograma (la misma fuente que PresentMon): Microsoft-Windows-DXGI
//! cubre Direct3D 10/11/12 (y Vulkan/OpenGL cuando el driver presenta vía
//! DXGI); Microsoft-Windows-D3D9, los juegos viejos. Cuenta *presents*,
//! no fotogramas en pantalla, y no cubre GL/Vulkan sin DXGI.
//!
//! La sesión ETW exige administrador (status 5 sin elevación), así que
//! corre en el helper elevado (`fps-session`, un solo UAC al activar) y
//! escribe el estado en `performance/ipc/fps-state.json`; el overlay del
//! shell solo lee ese archivo. Se para con `fps-stop` o sola tras 60 s
//! sin que nadie la use (`fps-touch` renovado por Configuración/shell).
#![allow(non_snake_case)]

use crate::native;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

pub const SESSION: &str = "Novanner-FPS";

pub fn state_path(dir: &Path) -> PathBuf {
    dir.join("ipc").join("fps-state.json")
}

pub fn stop_path(dir: &Path) -> PathBuf {
    dir.join("ipc").join("fps-stop")
}

pub fn touch_path(dir: &Path) -> PathBuf {
    dir.join("ipc").join("fps-touch")
}

pub fn read_state(dir: &Path) -> Value {
    std::fs::read_to_string(state_path(dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({ "running": false, "apps": [] }))
}

fn write_state(dir: &Path, value: &Value) {
    let ipc = dir.join("ipc");
    let _ = std::fs::create_dir_all(&ipc);
    let tmp = ipc.join("fps-state.json.tmp");
    if std::fs::write(&tmp, value.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, state_path(dir));
    }
}

/// Media y mínimos 1 % / 0,1 % (FPS equivalente al percentil 99 / 99,9
/// del tiempo de fotograma). `freq` = ticks QPC por segundo; puro para
/// poder probarlo en Linux.
pub fn stats_with_freq(stamps: &[i64], freq: i64) -> Value {
    if stamps.len() < 10 || freq <= 0 {
        return json!({ "frames": stamps.len(), "avg": null, "low1": null, "low01": null, "seconds": 0 });
    }
    let f = freq as f64;
    let seconds = (stamps[stamps.len() - 1] - stamps[0]) as f64 / f;
    let mut times: Vec<f64> = stamps
        .windows(2)
        .map(|w| (w[1] - w[0]) as f64 / f)
        .filter(|t| *t > 0.0)
        .collect();
    if times.is_empty() || seconds <= 0.0 {
        return json!({ "frames": stamps.len(), "avg": null, "low1": null, "low01": null, "seconds": 0 });
    }
    times.sort_by(|a, b| b.total_cmp(a));
    let pct = |p: f64| {
        let n = ((times.len() as f64 * p).ceil() as usize).clamp(1, times.len());
        let slow = &times[..n];
        1.0 / (slow.iter().sum::<f64>() / n as f64)
    };
    let round = |x: f64| (x * 10.0).round() / 10.0;
    json!({
        "frames": stamps.len(),
        "seconds": round(seconds),
        "avg": round((stamps.len() - 1) as f64 / seconds.max(1e-6)),
        "low1": round(pct(0.01)),
        "low01": round(pct(0.001)),
    })
}

pub fn stats(stamps: &[i64]) -> Value {
    stats_with_freq(stamps, native::qpc_frequency())
}

/// FPS en vivo (presents del último segundo), tiempo de fotograma medio
/// de ese segundo en ms y mínimo 1 % de la ventana de 3 s. Puro.
pub fn live_rate(stamps: &VecDeque<i64>, now: i64, freq: i64) -> (f64, Option<f64>, Option<f64>) {
    if freq <= 0 {
        return (0.0, None, None);
    }
    let last_second: Vec<i64> = stamps.iter().copied().filter(|t| now - *t <= freq).collect();
    let fps = last_second.len() as f64;
    let frame_ms = if last_second.len() >= 2 {
        let span = (last_second[last_second.len() - 1] - last_second[0]) as f64 / freq as f64;
        Some((span / (last_second.len() - 1) as f64) * 1000.0)
    } else {
        None
    };
    let window: Vec<i64> = stamps.iter().copied().collect();
    let low1 = stats_with_freq(&window, freq)["low1"].as_f64();
    (fps, frame_ms, low1)
}

// --- sesión ETW (solo Windows; en Linux, stubs honestos) -------------------

struct Frames {
    recent: HashMap<u32, VecDeque<i64>>,
    recording: Option<(u32, Vec<i64>)>,
}

static FRAMES: Mutex<Option<Frames>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
static LAST_USE: Mutex<Option<std::time::Instant>> = Mutex::new(None);

pub fn touch_use() {
    if let Ok(mut t) = LAST_USE.lock() {
        *t = Some(std::time::Instant::now());
    }
}

pub fn idle_secs() -> u64 {
    LAST_USE
        .lock()
        .ok()
        .and_then(|t| *t)
        .map(|t| t.elapsed().as_secs())
        .unwrap_or(u64::MAX)
}

fn recording_now() -> bool {
    FRAMES
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|f| f.recording.is_some()))
        .unwrap_or(false)
}

/// Para la sesión si nadie la usó en `max_secs` y no hay medición en
/// curso: ningún flujo de eventos DirectX queda abierto sin necesidad.
pub fn stop_if_idle(max_secs: u64) -> bool {
    if RUNNING.load(Ordering::SeqCst) && !recording_now() && idle_secs() >= max_secs {
        stop();
        return true;
    }
    false
}

#[cfg(windows)]
mod etw {
    use super::*;
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub struct GUID(pub u32, pub u16, pub u16, pub [u8; 8]);

    pub const DXGI: GUID = GUID(0xCA11C036, 0x0102, 0x4A2D, [0xA6, 0xAD, 0xF0, 0x3C, 0xFE, 0xD5, 0xD3, 0xC9]);
    pub const D3D9: GUID = GUID(0x783ACA0A, 0x790E, 0x4D7F, [0x84, 0x51, 0xAA, 0x85, 0x05, 0x11, 0xC6, 0xB9]);
    const DXGI_PRESENT_START: u16 = 42;
    const D3D9_PRESENT_START: u16 = 1;

    const WNODE_FLAG_TRACED_GUID: u32 = 0x0002_0000;
    const EVENT_TRACE_REAL_TIME_MODE: u32 = 0x0000_0100;
    const EVENT_TRACE_CONTROL_STOP: u32 = 1;
    const EVENT_CONTROL_CODE_ENABLE_PROVIDER: u32 = 1;
    const PROCESS_TRACE_MODE_REAL_TIME: u32 = 0x0000_0100;
    const PROCESS_TRACE_MODE_EVENT_RECORD: u32 = 0x1000_0000;
    const ERROR_ALREADY_EXISTS: u32 = 183;
    const INVALID_PROCESSTRACE_HANDLE: u64 = u64::MAX;
    /// EVENT_HEADER mide 80 bytes; los offsets que leemos llegan a 42.
    const EVENT_HEADER_MIN: usize = 80;

    #[repr(C)]
    struct WNODE_HEADER {
        BufferSize: u32,
        ProviderId: u32,
        HistoricalContext: u64,
        TimeStamp: i64,
        Guid: GUID,
        ClientContext: u32,
        Flags: u32,
    }

    #[repr(C)]
    struct EVENT_TRACE_PROPERTIES {
        Wnode: WNODE_HEADER,
        BufferSize: u32,
        MinimumBuffers: u32,
        MaximumBuffers: u32,
        MaximumFileSize: u32,
        LogFileMode: u32,
        FlushTimer: u32,
        EnableFlags: u32,
        AgeLimit: i32,
        NumberOfBuffers: u32,
        FreeBuffers: u32,
        EventsLost: u32,
        BuffersWritten: u32,
        LogBuffersLost: u32,
        RealTimeBuffersLost: u32,
        LoggerThreadId: *mut c_void,
        LogFileNameOffset: u32,
        LoggerNameOffset: u32,
    }

    #[repr(C)]
    struct Properties {
        p: EVENT_TRACE_PROPERTIES,
        name: [u16; 64],
    }

    type RecordCallback = unsafe extern "system" fn(*const u8);

    #[repr(C)]
    struct EVENT_TRACE_LOGFILEW {
        LogFileName: *mut u16,
        LoggerName: *mut u16,
        CurrentTime: i64,
        BuffersRead: u32,
        ProcessTraceMode: u32,
        CurrentEvent: [u64; 11],
        LogfileHeader: [u64; 35],
        BufferCallback: *mut c_void,
        BufferSize: u32,
        Filled: u32,
        EventsLost: u32,
        EventRecordCallback: Option<RecordCallback>,
        IsKernelTrace: u32,
        Context: *mut c_void,
    }

    const _: () = assert!(std::mem::size_of::<EVENT_TRACE_PROPERTIES>() == 120);
    const _: () = assert!(std::mem::size_of::<EVENT_TRACE_LOGFILEW>() == 448);

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn StartTraceW(handle: *mut u64, name: *const u16, props: *mut EVENT_TRACE_PROPERTIES) -> u32;
        fn ControlTraceW(handle: u64, name: *const u16, props: *mut EVENT_TRACE_PROPERTIES, code: u32) -> u32;
        fn EnableTraceEx2(handle: u64, provider: *const GUID, code: u32, level: u8, any: u64, all: u64, timeout: u32, params: *const c_void) -> u32;
        fn OpenTraceW(logfile: *mut EVENT_TRACE_LOGFILEW) -> u64;
        fn ProcessTrace(handles: *const u64, count: u32, start: *const c_void, end: *const c_void) -> u32;
        fn CloseTrace(handle: u64) -> u32;
    }

    static WORKER: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);

    unsafe extern "system" fn on_event(record: *const u8) {
        if record.is_null() {
            return;
        }
        // EVENT_RECORD: EventHeader.Size @0 (u16), ProcessId @12,
        // TimeStamp @16, ProviderId @24, Id @40. Validar la longitud
        // antes de tocar offsets unsafe: un registro truncado no debe
        // leerse fuera de su buffer.
        // SAFETY: Size es el primer campo; si ni eso cabe, el puntero
        // no es un EVENT_RECORD válido y ETW no lo entrega así.
        let size = unsafe { std::ptr::read_unaligned(record as *const u16) } as usize;
        if size < EVENT_HEADER_MIN {
            return;
        }
        // SAFETY: size >= 80 garantiza los offsets 12..42 dentro del registro.
        let (pid, stamp, provider, id) = unsafe {
            (
                std::ptr::read_unaligned(record.add(12) as *const u32),
                std::ptr::read_unaligned(record.add(16) as *const i64),
                std::ptr::read_unaligned(record.add(24) as *const GUID),
                std::ptr::read_unaligned(record.add(40) as *const u16),
            )
        };
        let present = (provider == DXGI && id == DXGI_PRESENT_START)
            || (provider == D3D9 && id == D3D9_PRESENT_START);
        if !present {
            return;
        }
        if let Ok(mut guard) = FRAMES.lock() {
            let Some(frames) = guard.as_mut() else { return };
            let keep = native::qpc_frequency() * 3;
            let list = frames.recent.entry(pid).or_default();
            list.push_back(stamp);
            while list.front().is_some_and(|t| stamp - t > keep) {
                list.pop_front();
            }
            if let Some((target, stamps)) = frames.recording.as_mut() {
                if *target == pid && stamps.len() < 2_000_000 {
                    stamps.push(stamp);
                }
            }
        }
    }

    fn properties() -> Properties {
        // SAFETY: estructura POD a cero, campos rellenados abajo.
        let mut props: Properties = unsafe { std::mem::zeroed() };
        props.p.Wnode.BufferSize = std::mem::size_of::<Properties>() as u32;
        props.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        props.p.Wnode.ClientContext = 1; // QPC timestamps
        props.p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        props.p.FlushTimer = 1;
        props.p.LoggerNameOffset = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        props
    }

    fn name() -> Vec<u16> {
        SESSION.encode_utf16().chain(Some(0)).collect()
    }

    pub fn stop_session() {
        let mut props = properties();
        // SAFETY: nombre y props viven durante la llamada.
        unsafe { ControlTraceW(0, name().as_ptr(), &mut props.p, EVENT_TRACE_CONTROL_STOP) };
    }

    pub fn start() -> Result<(), String> {
        touch_use();
        if RUNNING.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        *FRAMES.lock().unwrap() = Some(Frames { recent: HashMap::new(), recording: None });
        let session_name = name();
        let mut handle = 0u64;
        let mut props = properties();
        // SAFETY: handle/props/nombre viven durante la llamada.
        let mut status = unsafe { StartTraceW(&mut handle, session_name.as_ptr(), &mut props.p) };
        if status == ERROR_ALREADY_EXISTS {
            // Sesión huérfana de una corrida que no cerró limpio: pararla
            // y reintentar una vez.
            stop_session();
            props = properties();
            // SAFETY: como arriba.
            status = unsafe { StartTraceW(&mut handle, session_name.as_ptr(), &mut props.p) };
        }
        if status != 0 {
            RUNNING.store(false, Ordering::SeqCst);
            *FRAMES.lock().unwrap() = None;
            return Err(if status == 5 {
                "fps-admin".into()
            } else {
                format!("fps-start-{status}")
            });
        }
        for provider in [DXGI, D3D9] {
            // SAFETY: handle de sesión válido, GUID estático.
            let enabled = unsafe {
                EnableTraceEx2(handle, &provider, EVENT_CONTROL_CODE_ENABLE_PROVIDER, 4, 0, 0, 0, std::ptr::null())
            };
            if enabled != 0 {
                // Sin proveedor no hay eventos: error honesto, nunca FPS
                // inventados. Parar la sesión recién creada.
                stop_session();
                RUNNING.store(false, Ordering::SeqCst);
                *FRAMES.lock().unwrap() = None;
                return Err(format!("fps-provider-{enabled}"));
            }
        }
        let worker = std::thread::spawn(move || {
            let mut logger = session_name.clone();
            // SAFETY: estructura POD a cero; LoggerName apunta a logger,
            // que vive hasta que ProcessTrace vuelve.
            let mut logfile: EVENT_TRACE_LOGFILEW = unsafe { std::mem::zeroed() };
            logfile.LoggerName = logger.as_mut_ptr();
            logfile.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
            logfile.EventRecordCallback = Some(on_event);
            // SAFETY: logfile vive durante OpenTrace/ProcessTrace.
            let trace = unsafe { OpenTraceW(&mut logfile) };
            if trace != INVALID_PROCESSTRACE_HANDLE {
                // Bloquea hasta que la sesión se para.
                // SAFETY: trace válido de OpenTraceW.
                unsafe { ProcessTrace(&trace, 1, std::ptr::null(), std::ptr::null()) };
                // SAFETY: cierre único del handle.
                unsafe { CloseTrace(trace) };
            }
            RUNNING.store(false, Ordering::SeqCst);
        });
        *WORKER.lock().unwrap() = Some(worker);
        Ok(())
    }

    pub fn stop() {
        if RUNNING.load(Ordering::SeqCst) {
            stop_session();
        }
        // Esperar al hilo consumidor y limpiar los fotogramas: nada de
        // estado viejo para la próxima sesión.
        if let Some(worker) = WORKER.lock().unwrap().take() {
            let _ = worker.join();
        }
        RUNNING.store(false, Ordering::SeqCst);
        *FRAMES.lock().unwrap() = None;
    }
}

#[cfg(windows)]
pub fn start() -> Result<(), String> {
    etw::start()
}

#[cfg(not(windows))]
pub fn start() -> Result<(), String> {
    Err("windows-only".into())
}

#[cfg(windows)]
pub fn stop() {
    etw::stop()
}

#[cfg(not(windows))]
pub fn stop() {
    RUNNING.store(false, Ordering::SeqCst);
    *FRAMES.lock().unwrap() = None;
}

pub fn running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}

/// Procesos presentando fotogramas ahora, con FPS del último segundo,
/// tiempo de fotograma y mínimo 1 % de la ventana de 3 s.
pub fn live() -> Value {
    touch_use();
    let now = native::qpc_now();
    let freq = native::qpc_frequency();
    let rates: Vec<(u32, f64, Option<f64>, Option<f64>)> = {
        let guard = FRAMES.lock().unwrap();
        let Some(frames) = guard.as_ref() else {
            return json!({ "running": false, "apps": [] });
        };
        frames
            .recent
            .iter()
            .map(|(pid, stamps)| {
                let (fps, frame_ms, low1) = live_rate(stamps, now, freq);
                (*pid, fps, frame_ms, low1)
            })
            .filter(|(_, fps, _, _)| *fps >= 1.0)
            .collect()
    };
    let names: HashMap<u32, String> = native::processes().into_iter().collect();
    let front = native::foreground_pid();
    let own = std::process::id();
    let mut apps: Vec<Value> = rates
        .into_iter()
        .filter(|(pid, ..)| *pid != own && names.contains_key(pid))
        .map(|(pid, fps, frame_ms, low1)| {
            let exe = names.get(&pid).cloned().unwrap_or_default();
            json!({
                "pid": pid, "exe": exe,
                "name": exe.trim_end_matches(".exe").trim_end_matches(".EXE"),
                "fps": (fps * 10.0).round() / 10.0,
                "frameMs": frame_ms.map(|v| (v * 100.0).round() / 100.0),
                "low1": low1,
                "foreground": front == Some(pid),
            })
        })
        .collect();
    apps.sort_by(|a, b| {
        b["fps"].as_f64().unwrap_or(0.0).total_cmp(&a["fps"].as_f64().unwrap_or(0.0))
    });
    json!({ "running": running(), "apps": apps })
}

/// Graba los fotogramas de un proceso `seconds` y devuelve sus
/// estadísticas. Bloquea; lo ejecuta el helper elevado.
pub fn record(pid: u32, seconds: u64) -> Result<Value, String> {
    start()?;
    {
        let mut guard = FRAMES.lock().unwrap();
        let frames = guard.as_mut().ok_or("fps-not-running")?;
        frames.recording = Some((pid, Vec::with_capacity(seconds as usize * 400)));
    }
    std::thread::sleep(Duration::from_secs(seconds));
    let stamps = {
        let mut guard = FRAMES.lock().unwrap();
        guard
            .as_mut()
            .and_then(|f| f.recording.take())
            .map(|r| r.1)
            .unwrap_or_default()
    };
    if stamps.len() < 10 {
        return Err("fps-no-frames".into());
    }
    Ok(stats(&stamps))
}

/// Sesión larga del helper: escribe el estado en ipc cada 250 ms hasta
/// que aparece `fps-stop` o nadie renueva `fps-touch` en 60 s. Bloquea.
pub fn run_session(dir: &Path) -> Result<Value, String> {
    let ipc = dir.join("ipc");
    std::fs::create_dir_all(&ipc).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(stop_path(dir));
    let _ = std::fs::write(touch_path(dir), "touch");
    start()?;
    write_state(dir, &json!({ "running": true, "apps": [], "started": crate::store::now_iso() }));
    loop {
        if stop_path(dir).exists() {
            break;
        }
        // Uso = mtime de fps-touch (Configuración/shell lo renuevan
        // mientras el overlay está activo).
        let idle = std::fs::metadata(touch_path(dir))
            .and_then(|m| m.modified())
            .map(|t| t.elapsed().map(|d| d.as_secs()).unwrap_or(0))
            .unwrap_or(u64::MAX);
        if idle >= 60 && !recording_now() {
            break;
        }
        write_state(dir, &live());
        std::thread::sleep(Duration::from_millis(250));
    }
    stop();
    let _ = std::fs::remove_file(stop_path(dir));
    write_state(dir, &json!({ "running": false, "apps": [] }));
    Ok(json!({ "running": false }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: i64 = 10_000_000;

    #[test]
    fn stats_of_steady_60() {
        let stamps: Vec<i64> = (0..=600).map(|i| i * F / 60).collect();
        let s = stats_with_freq(&stamps, F);
        assert!((s["avg"].as_f64().unwrap() - 60.0).abs() < 0.2, "{s}");
        assert!((s["low1"].as_f64().unwrap() - 60.0).abs() < 0.5, "{s}");
    }

    #[test]
    fn stutter_lowers_the_1_percent_low() {
        let mut t = 0;
        let mut stamps = vec![0];
        for i in 0..1000 {
            t += if i % 100 == 0 { F / 10 } else { F / 120 };
            stamps.push(t);
        }
        let s = stats_with_freq(&stamps, F);
        assert!(s["low1"].as_f64().unwrap() < 15.0, "{s}");
        assert!(s["avg"].as_f64().unwrap() > 90.0, "{s}");
    }

    #[test]
    fn live_rate_counts_last_second() {
        let stamps: VecDeque<i64> = (0..=180).map(|i| i * F / 60).collect();
        let now = 180 * F / 60;
        let (fps, frame_ms, low1) = live_rate(&stamps, now, F);
        assert!((fps - 61.0).abs() < 1.5, "{fps}");
        assert!((frame_ms.unwrap() - 16.67).abs() < 0.5);
        assert!((low1.unwrap() - 60.0).abs() < 1.0);
    }

    #[test]
    fn idle_tracking() {
        touch_use();
        assert!(idle_secs() < 2);
        assert!(!stop_if_idle(0));
    }
}
