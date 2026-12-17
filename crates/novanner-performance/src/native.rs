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
    fn GetPriorityClass(h: HANDLE) -> u32;
    fn SetPriorityClass(h: HANDLE, class: u32) -> i32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> HANDLE;
    fn Process32FirstW(snap: HANDLE, entry: *mut PROCESSENTRY32W) -> i32;
    fn Process32NextW(snap: HANDLE, entry: *mut PROCESSENTRY32W) -> i32;
    fn QueryFullProcessImageNameW(process: HANDLE, flags: u32, name: *mut u16, size: *mut u32) -> i32;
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

#[cfg(test)]
mod tests {
    use super::*;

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
