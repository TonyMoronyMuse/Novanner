//! Novanner by TonyMorony — Rendimiento/Gaming.
//!
//! Llamadas Win32/NT directas, basadas en Bear Performance, de Bear
//! Client y Saayk (MIT); ver `LICENSE-BEAR`: purga de standby, temporizador
//! de 0,5 ms, prioridades de proceso, lista de procesos y elevación UAC
//! del helper. Sin inyección en ningún juego.
#![allow(non_snake_case, clippy::upper_case_acronyms)]

#[cfg(windows)]
use std::ffi::c_void;

#[cfg(windows)]
type HANDLE = *mut c_void;
#[cfg(windows)]
const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;

#[cfg(windows)]
#[repr(C)]
struct PROCESSENTRY32W {
    dwSize: u32,
    cntUsage: u32,
    th32ProcessID: u32,
    th32DefaultHeapID: usize,
    th32ModuleID: u32,
    cntThreads: u32,
    th32ParentProcessID: u32,
    pcPriClassBase: i32,
    dwFlags: u32,
    szExeFile: [u16; 260],
}

#[cfg(windows)]
#[repr(C)]
struct LUID {
    low: u32,
    high: i32,
}

#[cfg(windows)]
#[repr(C)]
struct TOKEN_PRIVILEGES {
    count: u32,
    luid: LUID,
    attributes: u32,
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> HANDLE;
    fn CloseHandle(h: HANDLE) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> HANDLE;
    fn TerminateProcess(h: HANDLE, exit_code: u32) -> i32;
    fn GetPriorityClass(h: HANDLE) -> u32;
    fn SetPriorityClass(h: HANDLE, class: u32) -> i32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> HANDLE;
    fn Process32FirstW(snap: HANDLE, entry: *mut PROCESSENTRY32W) -> i32;
    fn Process32NextW(snap: HANDLE, entry: *mut PROCESSENTRY32W) -> i32;
    fn QueryFullProcessImageNameW(process: HANDLE, flags: u32, name: *mut u16, size: *mut u32) -> i32;
    fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
    fn GlobalMemoryStatusEx(status: *mut MemoryStatusEx) -> i32;
    fn QueryPerformanceCounter(count: *mut i64) -> i32;
    fn QueryPerformanceFrequency(freq: *mut i64) -> i32;
}

#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
struct SystemPowerStatus {
    ac_line: u8,
    battery_flag: u8,
    battery_percent: u8,
    system_flag: u8,
    life_time: u32,
    full_life_time: u32,
}

#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
struct MemoryStatusEx {
    length: u32,
    memory_load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page_file: u64,
    avail_page_file: u64,
    total_virtual: u64,
    avail_virtual: u64,
    avail_extended_virtual: u64,
}

#[cfg(windows)]
#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenProcessToken(process: HANDLE, access: u32, token: *mut HANDLE) -> i32;
    fn LookupPrivilegeValueW(system: *const u16, name: *const u16, luid: *mut LUID) -> i32;
    fn AdjustTokenPrivileges(token: HANDLE, disable_all: i32, state: *const TOKEN_PRIVILEGES, len: u32, prev: *mut c_void, ret: *mut u32) -> i32;
    fn GetTokenInformation(token: HANDLE, class: u32, info: *mut c_void, len: u32, ret: *mut u32) -> i32;
}

#[cfg(windows)]
#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtSetTimerResolution(desired: u32, set: u8, current: *mut u32) -> i32;
    fn NtQuerySystemInformation(class: i32, info: *mut c_void, len: u32, ret: *mut u32) -> i32;
    fn NtSetSystemInformation(class: i32, info: *mut c_void, len: u32) -> i32;
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(callback: unsafe extern "system" fn(HANDLE, isize) -> i32, lparam: isize) -> i32;
    fn IsWindowVisible(hwnd: HANDLE) -> i32;
    fn GetWindow(hwnd: HANDLE, cmd: u32) -> HANDLE;
    fn GetWindowTextLengthW(hwnd: HANDLE) -> i32;
    fn GetWindowTextW(hwnd: HANDLE, text: *mut u16, max: i32) -> i32;
    fn GetWindowThreadProcessId(hwnd: HANDLE, pid: *mut u32) -> u32;
    fn GetForegroundWindow() -> HANDLE;
}

#[cfg(windows)]
#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(hwnd: HANDLE, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
}

pub const PRIORITY_NORMAL: u32 = 0x20;
pub const PRIORITY_HIGH: u32 = 0x80;
pub const PRIORITY_BELOW_NORMAL: u32 = 0x4000;
#[cfg(windows)]
const PROCESS_SET_INFORMATION: u32 = 0x0200;
#[cfg(windows)]
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
#[cfg(windows)]
const TOKEN_ADJUST_PRIVILEGES: u32 = 0x20;
#[cfg(windows)]
const TOKEN_QUERY: u32 = 0x08;
#[cfg(windows)]
const SYSTEM_MEMORY_LIST_INFORMATION: i32 = 80;
#[cfg(windows)]
const MEMORY_PURGE_STANDBY_LIST: i32 = 4;
#[cfg(windows)]
const PAGE: u64 = 4096;

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// ¿Este proceso corre elevado (administrador)?
pub fn is_admin() -> bool {
    #[cfg(windows)]
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevated: u32 = 0;
        let mut ret = 0u32;
        let ok = GetTokenInformation(token, 20, &mut elevated as *mut u32 as *mut c_void, 4, &mut ret);
        CloseHandle(token);
        ok != 0 && elevated != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
fn enable_privilege(name: &str) -> bool {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut luid = LUID { low: 0, high: 0 };
        let name = wide(name);
        let ok = LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &mut luid) != 0
            && AdjustTokenPrivileges(token, 0, &TOKEN_PRIVILEGES { count: 1, luid, attributes: 2 }, 0, std::ptr::null_mut(), std::ptr::null_mut()) != 0;
        CloseHandle(token);
        ok
    }
}

/// [libre + cero, standby, modificada] en bytes, o None.
pub fn memory_lists() -> Option<[u64; 3]> {
    #[cfg(windows)]
    {
        enable_privilege("SeProfileSingleProcessPrivilege");
        for words in [22usize, 24, 32] {
            let mut buffer = vec![0usize; words];
            let mut ret = 0u32;
            let status = unsafe {
                NtQuerySystemInformation(SYSTEM_MEMORY_LIST_INFORMATION, buffer.as_mut_ptr() as *mut c_void, (words * std::mem::size_of::<usize>()) as u32, &mut ret)
            };
            if status != 0 {
                continue;
            }
            let v: Vec<u64> = buffer.iter().map(|&x| x as u64).collect();
            let standby: u64 = v[5..13].iter().sum();
            return Some([(v[0] + v[1]) * PAGE, standby * PAGE, v[2] * PAGE]);
        }
        None
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Vacía la lista standby. Devuelve el NTSTATUS (0 = hecho).
pub fn purge_standby() -> i32 {
    #[cfg(windows)]
    {
        enable_privilege("SeProfileSingleProcessPrivilege");
        let mut command = MEMORY_PURGE_STANDBY_LIST;
        unsafe { NtSetSystemInformation(SYSTEM_MEMORY_LIST_INFORMATION, &mut command as *mut i32 as *mut c_void, 4) }
    }
    #[cfg(not(windows))]
    {
        -1
    }
}

/// Pide (o suelta) una resolución de temporizador en unidades de 100 ns
/// (5000 = 0,5 ms); devuelve la vigente.
pub fn timer(resolution: u32, set: bool) -> u32 {
    #[cfg(windows)]
    {
        let mut current = 0;
        unsafe { NtSetTimerResolution(resolution, set as u8, &mut current) };
        current
    }
    #[cfg(not(windows))]
    {
        let _ = (resolution, set);
        0
    }
}

/// Prioridad actual de un proceso, o None si no se puede abrir.
pub fn priority(pid: u32) -> Option<u32> {
    #[cfg(windows)]
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let class = GetPriorityClass(h);
        CloseHandle(h);
        (class != 0).then_some(class)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

pub fn set_priority(pid: u32, class: u32) -> bool {
    #[cfg(windows)]
    unsafe {
        let h = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let ok = SetPriorityClass(h, class) != 0;
        CloseHandle(h);
        ok
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, class);
        false
    }
}

/// Procesos en ejecución: (pid, nombre del ejecutable).
pub fn processes() -> Vec<(u32, String)> {
    #[cfg(windows)]
    {
        let mut out = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(0x2, 0);
            if snap == INVALID_HANDLE_VALUE || snap.is_null() {
                return out;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(snap, &mut entry) != 0;
            while more {
                let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(260);
                out.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..len])));
                more = Process32NextW(snap, &mut entry) != 0;
            }
            CloseHandle(snap);
        }
        out
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Ruta completa del ejecutable de un proceso.
pub fn process_path(pid: u32) -> Option<String> {
    #[cfg(windows)]
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut size) != 0;
        CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..size as usize]))
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// Lanza `file` elevado (UAC, verbo runas) con parámetros ya construidos por
/// nosotros. False si el usuario cancela el UAC o Windows lo rechaza.
pub fn run_elevated(file: &str, params: &str) -> bool {
    #[cfg(windows)]
    {
        if file.contains('"') || params.contains('\n') {
            return false;
        }
        let (op, f, p) = (wide("runas"), wide(file), wide(params));
        unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), f.as_ptr(), p.as_ptr(), std::ptr::null(), 0) > 32 }
    }
    #[cfg(not(windows))]
    {
        let _ = (file, params);
        false
    }
}

/// Prioridad que hay que restaurar al terminar el boost: la anterior exacta,
/// solo si el proceso sigue en la prioridad que pusimos nosotros.
pub fn priority_to_restore(prior: Option<u32>, current: Option<u32>, boosted: u32) -> Option<u32> {
    match (prior, current) {
        (Some(before), Some(now)) if now == boosted && before != boosted => Some(before),
        _ => None,
    }
}

/// ¿Este PC tiene batería (portátil o tablet)? Los de sobremesa dicen
/// «sin batería del sistema» (128). Cacheado: no cambia en caliente.
pub fn has_battery() -> bool {
    #[cfg(windows)]
    {
        static CACHE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *CACHE.get_or_init(|| {
            let mut status = SystemPowerStatus::default();
            // SAFETY: struct sized as documented.
            unsafe { GetSystemPowerStatus(&mut status) != 0 && status.battery_flag != 128 && status.battery_flag != 255 }
        })
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// RAM física total en bytes (GlobalMemoryStatusEx), 0 si no se sabe.
pub fn ram_bytes() -> u64 {
    #[cfg(windows)]
    {
        let mut status = MemoryStatusEx { length: std::mem::size_of::<MemoryStatusEx>() as u32, ..Default::default() };
        // SAFETY: length set as documented.
        if unsafe { GlobalMemoryStatusEx(&mut status) } != 0 {
            return status.total_phys;
        }
        0
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// (total, disponible, carga %) de la RAM física
/// (GlobalMemoryStatusEx); ceros si no se sabe.
pub fn memory_status() -> (u64, u64, u32) {
    #[cfg(windows)]
    {
        let mut status = MemoryStatusEx { length: std::mem::size_of::<MemoryStatusEx>() as u32, ..Default::default() };
        // SAFETY: length set as documented.
        if unsafe { GlobalMemoryStatusEx(&mut status) } != 0 {
            return (status.total_phys, status.avail_phys, status.memory_load);
        }
        (0, 0, 0)
    }
    #[cfg(not(windows))]
    {
        (0, 0, 0)
    }
}

/// Energía: (¿enchufado?, % de batería, ¿cargando?, ¿hay batería?).
/// `None` cuando Windows no lo sabe (255) o no hay batería (128).
pub fn power_status() -> (Option<bool>, Option<u8>, bool, bool) {
    #[cfg(windows)]
    {
        let mut status = SystemPowerStatus::default();
        // SAFETY: struct sized as documented.
        if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
            return (None, None, false, false);
        }
        let has_battery = status.battery_flag != 128 && status.battery_flag != 255;
        let ac = match status.ac_line {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        };
        let percent = (has_battery && status.battery_percent != 255).then_some(status.battery_percent);
        (ac, percent, status.battery_flag & 8 != 0, has_battery)
    }
    #[cfg(not(windows))]
    {
        (None, None, false, false)
    }
}

/// Termina un proceso (TerminateProcess). La validación de qué se puede
/// terminar vive en `panels::validate_kill`, no aquí.
pub fn terminate(pid: u32) -> bool {
    #[cfg(windows)]
    unsafe {
        const PROCESS_TERMINATE: u32 = 0x0001;
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if h.is_null() {
            return false;
        }
        let ok = TerminateProcess(h, 1) != 0;
        CloseHandle(h);
        ok
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

/// Build de Windows (CurrentBuildNumber del registro), 0 si no se sabe.
pub fn windows_build() -> u32 {
    crate::sys::reg::get("HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "CurrentBuildNumber")
        .ok()
        .and_then(|v| v["value"].as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0)
}

/// QPC: frecuencia y valor actual (timestamps de los eventos ETW de FPS).
pub fn qpc_frequency() -> i64 {
    #[cfg(windows)]
    {
        let mut freq = 0i64;
        // SAFETY: plain query.
        unsafe { QueryPerformanceFrequency(&mut freq) };
        if freq > 0 { freq } else { 10_000_000 }
    }
    #[cfg(not(windows))]
    {
        10_000_000
    }
}

pub fn qpc_now() -> i64 {
    #[cfg(windows)]
    {
        let mut now = 0i64;
        // SAFETY: plain query.
        unsafe { QueryPerformanceCounter(&mut now) };
        now
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// PID de la ventana en primer plano, si hay una.
pub fn foreground_pid() -> Option<u32> {
    #[cfg(windows)]
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        (pid > 0).then_some(pid)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
unsafe extern "system" fn collect_window(hwnd: HANDLE, lparam: isize) -> i32 {
    const GW_OWNER: u32 = 4;
    // SAFETY: lparam is the Vec app_windows passes, alive for the call.
    unsafe {
        if IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() && GetWindowTextLengthW(hwnd) > 0 {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let mut buf = [0u16; 256];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
            let title = String::from_utf16_lossy(&buf[..len.min(buf.len())]);
            (*(lparam as *mut Vec<(u32, String)>)).push((pid, title));
        }
    }
    1
}

/// Programas con ventana visible de nivel superior: (pid, título). La
/// lista de «elegir una app abierta» al añadir un juego.
pub fn app_windows() -> Vec<(u32, String)> {
    #[cfg(windows)]
    {
        let mut found: Vec<(u32, String)> = Vec::new();
        // SAFETY: callback only pushes into found, which outlives the call.
        unsafe { EnumWindows(collect_window, &mut found as *mut Vec<(u32, String)> as isize) };
        found
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}


/// 0.8.7: la ventana «Buscar» de Windows es SearchHost.exe (UI),
/// distinta del indexador WSearch. Solo ese nombre exacto, nunca
/// Explorer ni ningún otro proceso.
pub fn is_search_host_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("SearchHost.exe")
}

/// PIDs de SearchHost.exe vivos ahora (sin el propio proceso).
pub fn search_host_pids() -> Vec<u32> {
    let me = std::process::id();
    processes()
        .into_iter()
        .filter(|(pid, name)| *pid > 4 && *pid != me && is_search_host_name(name))
        .map(|(pid, _)| pid)
        .collect()
}

/// ¿Existe SearchHost en esta PC? Proceso vivo o el ejecutable del
/// sistema en SystemApps (CBS en Windows 11, Windows.Search antes).
/// Si no existe, el ajuste sale «no existe en esta PC» y no se aplica.
pub fn search_host_present() -> bool {
    if !search_host_pids().is_empty() {
        return true;
    }
    #[cfg(windows)]
    {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        [
            "SystemApps\\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\\SearchHost.exe",
            "SystemApps\\Microsoft.Windows.Search_cw5n1h2txyewy\\SearchHost.exe",
        ]
        .iter()
        .any(|rel| std::path::Path::new(&root).join(rel).is_file())
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Termina SOLO SearchHost.exe (verificando nombre y, si la ruta se
/// puede leer, que vive en SystemApps: un impostor con ese nombre en
/// otra carpeta no se toca). Dos pasadas con una pausa corta por si
/// Windows lo relanza al instante. Devuelve (terminados, sigue vivo).
/// Restaurar no lo relanza a la fuerza: Windows lo abre al invocar
/// la búsqueda o al iniciar sesión.
pub fn terminate_search_host() -> (usize, bool) {
    let mut killed = 0usize;
    for pass in 0..2 {
        if pass > 0 {
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        let pids = search_host_pids();
        if pids.is_empty() {
            break;
        }
        for pid in pids {
            if let Some(path) = process_path(pid) {
                let lower = path.to_ascii_lowercase();
                if !lower.contains("\\systemapps\\") || !lower.ends_with("\\searchhost.exe") {
                    continue;
                }
            }
            if terminate(pid) {
                killed += 1;
            }
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(150));
    (killed, !search_host_pids().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_host_solo_ese_nombre_exacto() {
        assert!(is_search_host_name("SearchHost.exe"));
        assert!(is_search_host_name("searchhost.EXE"));
        assert!(!is_search_host_name("explorer.exe"));
        assert!(!is_search_host_name("SearchIndexer.exe"));
        assert!(!is_search_host_name("SearchHost.exe.bak"));
        #[cfg(not(windows))]
        assert!(!search_host_present());
    }

    #[test]
    fn boost_restores_prior_priority() {
        // El hueco de Bear: el juego quedaba en High. Aquí se restaura Normal.
        assert_eq!(priority_to_restore(Some(PRIORITY_NORMAL), Some(PRIORITY_HIGH), PRIORITY_HIGH), Some(PRIORITY_NORMAL));
        // Si el usuario/juego cambió la prioridad por su cuenta, no se pisa.
        assert_eq!(priority_to_restore(Some(PRIORITY_NORMAL), Some(PRIORITY_BELOW_NORMAL), PRIORITY_HIGH), None);
        // Sin dato anterior no se inventa nada.
        assert_eq!(priority_to_restore(None, Some(PRIORITY_HIGH), PRIORITY_HIGH), None);
    }
}
