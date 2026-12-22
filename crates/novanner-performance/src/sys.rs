//! Novanner by TonyMorony — Rendimiento/Gaming.
//!
//! Capa de sistema basada en Bear Performance, de Bear Client y Saayk
//! (MIT); ver `LICENSE-BEAR`.
//! The only layer that touches the registry, powercfg.exe and PowerShell (rule: nothing else calls
//! those tools). Registry values use the same JSON shapes the Electron version stored, so changes it
//! saved can still be restored: { exists, type: dword|qword|sz|expand|binary|multi, value }.

use serde_json::{json, Value};
use std::borrow::Cow;
use std::io::Read;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
#[cfg(windows)]
use winreg::enums::*;
#[cfg(windows)]
use winreg::{RegKey, RegValue};

pub type Res<T> = Result<T, String>;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(not(windows))]
mod reg_consts_early {
    pub const REG_NONE: u32 = 0;
    pub const REG_SZ: u32 = 1;
    pub const REG_EXPAND_SZ: u32 = 2;
    pub const REG_BINARY: u32 = 3;
    pub const REG_DWORD: u32 = 4;
    pub const REG_MULTI_SZ: u32 = 7;
    pub const REG_QWORD: u32 = 11;
}
#[cfg(not(windows))]
use reg_consts_early::*;

pub fn system32() -> PathBuf {
    PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())).join("System32")
}

pub fn powershell_exe() -> PathBuf {
    system32().join("WindowsPowerShell").join("v1.0").join("powershell.exe")
}

pub struct Output {
    pub code: i32,
    pub stdout: String,
}

/// Runs a program without a console window; kills it after `timeout`.
pub fn exec(file: &std::path::Path, args: &[&str], timeout: Duration) -> Output {
    let mut cmd = Command::new(file);
    cmd.args(args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else { return Output { code: -1, stdout: String::new() } };
    let mut stdout = child.stdout.take().expect("piped stdout");
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        bytes
    });
    let deadline = Instant::now() + timeout;
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code().unwrap_or(1),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break -2;
            }
        }
    };
    let bytes = reader.join().unwrap_or_default();
    Output { code, stdout: String::from_utf8_lossy(&bytes).into_owned() }
}

pub fn run(file: &std::path::Path, args: &[&str], timeout: Duration) -> Res<String> {
    let out = exec(file, args, timeout);
    if out.code != 0 {
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        return Err(format!("{name} exited with {}", out.code));
    }
    Ok(out.stdout)
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

/// Runs a PowerShell script (UTF-8 output) and parses the JSON it prints (empty output = null).
pub fn ps(script: &str, timeout_secs: u64) -> Res<Value> {
    #[cfg(not(windows))]
    {
        let _ = (script, timeout_secs);
        return Err("windows-only".into());
    }
    #[cfg(windows)]
    {
        let full = format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8; $ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; {script}");
        let utf16: Vec<u8> = full.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let encoded = base64(&utf16);
        let out = run(&powershell_exe(), &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand", &encoded], Duration::from_secs(timeout_secs))?;
        let text = out.trim().trim_start_matches('\u{feff}');
        if text.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(text).map_err(|e| format!("powershell-json: {e}"))
    }
}

/// A PowerShell single-quoted string literal.
pub fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

// --- registry -------------------------------------------------------------------------------------

/// Splits "HKLM\\path" into its root hive and subpath; refuses anything else.
#[cfg(windows)]
fn split_key(key: &str) -> Res<(RegKey, &str)> {
    let (root, path) = key.split_once('\\').ok_or("invalid-key")?;
    if path.is_empty() || path.len() > 512 || path.chars().any(|c| c.is_control() || c == '"') {
        return Err("invalid-key".into());
    }
    let hive = match root.to_ascii_uppercase().as_str() {
        "HKCU" => HKEY_CURRENT_USER,
        "HKLM" => HKEY_LOCAL_MACHINE,
        "HKU" => HKEY_USERS,
        "HKCR" => HKEY_CLASSES_ROOT,
        _ => return Err("invalid-key".into()),
    };
    Ok((RegKey::predef(hive), path))
}

#[cfg(windows)]
fn open(key: &str, access: u32) -> Option<RegKey> {
    let (root, path) = split_key(key).ok()?;
    root.open_subkey_with_flags(path, access).ok()
}

fn utf16_string(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()
}

fn utf16_bytes(text: &str, nul: bool) -> Vec<u8> {
    let mut units: Vec<u16> = text.encode_utf16().collect();
    if nul {
        units.push(0);
    }
    units.iter().flat_map(|u| u.to_le_bytes()).collect()
}

#[cfg(windows)]
fn kind_of(vtype: &RegType) -> &'static str {
    match vtype {
        REG_DWORD => "dword",
        REG_QWORD => "qword",
        REG_EXPAND_SZ => "expand",
        REG_BINARY => "binary",
        REG_MULTI_SZ => "multi",
        _ => "sz",
    }
}

#[cfg(windows)]
fn reg_type_name(vtype: &RegType) -> &'static str {
    match vtype {
        REG_DWORD => "REG_DWORD",
        REG_QWORD => "REG_QWORD",
        REG_EXPAND_SZ => "REG_EXPAND_SZ",
        REG_BINARY => "REG_BINARY",
        REG_MULTI_SZ => "REG_MULTI_SZ",
        REG_NONE => "REG_NONE",
        _ => "REG_SZ",
    }
}

/// The value as JSON, in the form reg.exe printed it (binary = hex, multi = parts joined by "\0").
fn decode(raw: &RegValue) -> Value {
    let b = &raw.bytes;
    match raw.vtype {
        REG_DWORD => json!(u32::from_le_bytes(b.get(..4).and_then(|s| s.try_into().ok()).unwrap_or([0; 4]))),
        REG_QWORD => json!(u64::from_le_bytes(b.get(..8).and_then(|s| s.try_into().ok()).unwrap_or([0; 8]))),
        REG_BINARY => json!(b.iter().map(|x| format!("{x:02X}")).collect::<String>()),
        REG_MULTI_SZ => {
            let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let parts: Vec<String> = units.split(|&u| u == 0).filter(|p| !p.is_empty()).map(String::from_utf16_lossy).collect();
            json!(parts.join("\\0"))
        }
        _ => json!(utf16_string(b)),
    }
}

/// Text of a value as `reg query` listed it (dwords as 0x… hex).
fn as_text(raw: &RegValue) -> String {
    match decode(raw) {
        Value::Number(n) => format!("0x{:x}", n.as_u64().unwrap_or(0)),
        Value::String(s) => s,
        other => other.to_string(),
    }
}

pub fn number_of(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let s = s.trim();
            match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
                Some(hex) => u64::from_str_radix(hex, 16).ok().map(|n| n as f64),
                None => s.parse().ok(),
            }
        }
        _ => None,
    }
}

fn encode(kind: &str, value: &Value) -> Res<RegValue<'static>> {
    let text = || match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    Ok(match kind {
        "dword" => RegValue { vtype: REG_DWORD, bytes: Cow::Owned(((number_of(value).ok_or("invalid-value")? as i64) as u32).to_le_bytes().to_vec()) },
        "qword" => RegValue { vtype: REG_QWORD, bytes: Cow::Owned(((number_of(value).ok_or("invalid-value")? as i128) as u64).to_le_bytes().to_vec()) },
        "sz" => RegValue { vtype: REG_SZ, bytes: Cow::Owned(utf16_bytes(&text(), true)) },
        "expand" => RegValue { vtype: REG_EXPAND_SZ, bytes: Cow::Owned(utf16_bytes(&text(), true)) },
        "binary" => {
            let hex = text();
            let clean: String = hex.chars().filter(|c| c.is_ascii_hexdigit()).collect();
            let bytes = (0..clean.len() / 2).map(|i| u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).unwrap_or(0)).collect();
            RegValue { vtype: REG_BINARY, bytes: Cow::Owned(bytes) }
        }
        "multi" => {
            let mut bytes = Vec::new();
            for part in text().split("\\0").filter(|p| !p.is_empty()) {
                bytes.extend(utf16_bytes(part, true));
            }
            bytes.extend([0, 0]);
            RegValue { vtype: REG_MULTI_SZ, bytes: Cow::Owned(bytes) }
        }
        _ => return Err("invalid-key".into()),
    })
}

#[cfg(not(windows))]
pub struct RegValue<'a> {
    pub vtype: u32,
    pub bytes: Cow<'a, [u8]>,
}

pub struct RegEntry {
    pub name: String,
    pub reg_type: &'static str,
    pub data: String,
}

#[cfg(windows)]
pub mod reg {
    use super::*;

    /// { exists:false } or { exists:true, type, value }.
    pub fn get(key: &str, name: &str) -> Res<Value> {
        split_key(key)?;
        let Some(k) = open(key, KEY_READ) else { return Ok(json!({ "exists": false })) };
        Ok(match k.get_raw_value(name) {
            Ok(raw) => json!({ "exists": true, "type": kind_of(&raw.vtype), "value": decode(&raw) }),
            Err(_) => json!({ "exists": false }),
        })
    }

    pub fn exists(key: &str, name: &str) -> bool {
        get(key, name).ok().and_then(|v| v["exists"].as_bool()).unwrap_or(false)
    }

    pub fn set(key: &str, name: &str, kind: &str, value: &Value) -> Res<()> {
        // 0.7.1: el tipo de inicio de un servicio se cambia por el
        // Service Control Manager (sc.exe config), que es la vía
        // soportada; el registro directo queda solo como respaldo si
        // el SCM lo rechaza. Aplica igual al aplicar y al restaurar
        // (mismo reg::set), y la verificación relee el valor después.
        // Nunca se borra el servicio ni se mata su proceso.
        if let (Some(svc), Some(start)) = (service::name_of(key, name), number_of(value)) {
            if start >= 0.0 {
                match service::set_start(&svc, start as u64) {
                    Ok(()) => return Ok(()),
                    Err(scm_error) => {
                        let (root, path) = split_key(key)?;
                        let raw = encode(kind, value)?;
                        return write_value(key, &root, path, name, &raw)
                            .map_err(|registry_error| format!("{scm_error}; {registry_error}"));
                    }
                }
            }
        }
        let (root, path) = split_key(key)?;
        let raw = encode(kind, value)?;
        write_value(key, &root, path, name, &raw)
    }

    /// Opens the key asking only for the right to set a value (a
    /// full-access open is refused on keys whose permissions Windows
    /// trimmed, even to administrators), creating it when missing.
    fn write_value(key: &str, root: &RegKey, path: &str, name: &str, raw: &RegValue) -> Res<()> {
        let k = match root.open_subkey_with_flags(path, KEY_SET_VALUE) {
            Ok(k) => k,
            Err(_) => root
                .create_subkey_with_flags(path, KEY_SET_VALUE)
                .map(|(k, _)| k)
                // 0.7.3: la clave exacta en el error/log, para saber
                // qué denegó Windows sin adivinar (Widgets 0.7.2 no la
                // decía). Sin datos personales: solo la ruta de la clave.
                .map_err(|e| format!("reg-open {key} \\{name}: {e}"))?,
        };
        k.set_raw_value(name, raw)
            .map_err(|e| format!("reg-write {key} \\{name}: {e}"))
    }

    pub fn remove(key: &str, name: &str) -> Res<()> {
        split_key(key)?;
        let Some(k) = open(key, KEY_READ | KEY_SET_VALUE) else { return Ok(()) };
        if k.delete_value(name).is_err() && exists(key, name) {
            return Err(format!("reg-delete-failed {key} \\{name}"));
        }
        Ok(())
    }

    /// Deletes a key only when it has no named values and no subkeys left.
    pub fn drop_if_empty(key: &str) -> Res<()> {
        let (root, path) = split_key(key)?;
        let Some(k) = open(key, KEY_READ) else { return Ok(()) };
        if k.enum_values().flatten().any(|(n, _)| !n.is_empty()) || k.enum_keys().next().is_some() {
            return Ok(());
        }
        drop(k);
        let (parent, child) = path.rsplit_once('\\').unwrap_or(("", path));
        // Removing a leftover empty key is tidiness only: never fail an
        // undo because the parent refuses KEY_ALL_ACCESS.
        let parent_key = if parent.is_empty() {
            Some(root)
        } else {
            root.open_subkey_with_flags(parent, KEY_ALL_ACCESS).ok()
        };
        if let Some(parent_key) = parent_key {
            let _ = parent_key.delete_subkey(child);
        }
        Ok(())
    }

    pub fn subkeys(key: &str) -> Vec<String> {
        open(key, KEY_READ).map(|k| k.enum_keys().flatten().collect()).unwrap_or_default()
    }

    pub fn values(key: &str) -> Vec<RegEntry> {
        let Some(k) = open(key, KEY_READ) else { return Vec::new() };
        k.enum_values()
            .flatten()
            .map(|(name, raw)| RegEntry { name, reg_type: reg_type_name(&raw.vtype), data: as_text(&raw) })
            .collect()
    }
}

#[cfg(not(windows))]
pub mod reg {
    use super::*;
    pub fn get(_key: &str, _name: &str) -> Res<Value> { Ok(json!({ "exists": false })) }
    pub fn exists(_key: &str, _name: &str) -> bool { false }
    pub fn set(_key: &str, _name: &str, _kind: &str, _value: &Value) -> Res<()> { Err("windows-only".into()) }
    pub fn remove(_key: &str, _name: &str) -> Res<()> { Ok(()) }
    pub fn drop_if_empty(_key: &str) -> Res<()> { Ok(()) }
    pub fn subkeys(_key: &str) -> Vec<String> { Vec::new() }
    pub fn values(_key: &str) -> Vec<RegEntry> { Vec::new() }
}

/// Windows services through the Service Control Manager (sc.exe in
/// System32), for start types the registry refuses to change directly.
/// The service name is validated to a closed charset, so no subkeys or
/// shell tricks can reach sc.exe.
pub mod service {
    use super::*;

    const PREFIX: &str = "HKLM\\SYSTEM\\CurrentControlSet\\Services\\";

    /// The service whose start type a registry write targets:
    /// `HKLM\...\Services\<name>` + `Start`, name without subkeys.
    pub fn name_of(key: &str, value_name: &str) -> Option<String> {
        if !value_name.eq_ignore_ascii_case("Start")
            || key.len() <= PREFIX.len()
            || !key[..PREFIX.len()].eq_ignore_ascii_case(PREFIX)
        {
            return None;
        }
        let name = &key[PREFIX.len()..];
        (!name.is_empty()
            && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')))
        .then(|| name.to_string())
    }

    /// The `sc config start=` word for a registry Start value (2 is
    /// "delayed-auto" when the service is set so; preserved).
    pub fn start_word(value: u64, delayed: bool) -> Option<&'static str> {
        match value {
            0 => Some("boot"),
            1 => Some("system"),
            2 => Some(if delayed { "delayed-auto" } else { "auto" }),
            3 => Some("demand"),
            4 => Some("disabled"),
            _ => None,
        }
    }

    pub fn set_start(name: &str, value: u64) -> Res<()> {
        let delayed = reg::get(&format!("{PREFIX}{name}"), "DelayedAutoStart")
            .ok()
            .and_then(|v| number_of(&v["value"]))
            == Some(1.0);
        let word = start_word(value, delayed).ok_or("sc-config: unsupported start type")?;
        let out = exec(
            &system32().join("sc.exe"),
            &["config", name, "start=", word],
            Duration::from_secs(15),
        );
        if out.code == 0 {
            Ok(())
        } else {
            let detail = out.stdout.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
            Err(format!("sc-config {name}: exit {} {detail}", out.code))
        }
    }
}

// --- scheduled tasks (0.8.6 RAM: inicio oculto) -----------------------------------------------

/// Tareas programadas conocidas (lista cerrada del catálogo RAM):
/// deshabilitar/habilitar con schtasks.exe y leer el estado desde el
/// XML de la tarea (`<Enabled>`), que no depende del idioma de
/// Windows. Nunca se borra una tarea: deshabilitada sigue existiendo
/// y Restaurar la devuelve a su estado anterior exacto.
pub mod task {
    use super::*;

    /// Ruta de tarea válida: carpeta/nombre con caracteres seguros,
    /// sin comillas ni trucos de shell (schtasks recibe argv, no shell).
    pub fn valid_path(path: &str) -> bool {
        !path.is_empty()
            && path.len() <= 260
            && !path.starts_with('\\')
            && !path.ends_with('\\')
            && !path.contains("..")
            && path.chars().all(|c| {
                c.is_alphanumeric() || matches!(c, '\\' | ' ' | '.' | '_' | '-' | '(' | ')' | '$')
            })
    }

    /// `<Enabled>` del XML de schtasks; ausente = habilitada (defecto
    /// de Windows). Función pura, testeada.
    pub fn parse_enabled_xml(xml: &str) -> Option<bool> {
        if !xml.contains("<Task") {
            return None;
        }
        match xml.split("<Enabled>").nth(1) {
            Some(rest) => {
                let value = rest.split('<').next().unwrap_or("").trim();
                match value {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => None,
                }
            }
            None => Some(true),
        }
    }

    /// Estado real de la tarea, o None si no existe en esta PC.
    pub fn enabled(path: &str) -> Option<bool> {
        if !valid_path(path) {
            return None;
        }
        let out = exec(
            &system32().join("schtasks.exe"),
            &["/Query", "/TN", path, "/XML"],
            Duration::from_secs(15),
        );
        if out.code != 0 {
            return None;
        }
        parse_enabled_xml(&out.stdout)
    }

    pub fn set_enabled(path: &str, enabled: bool) -> Res<()> {
        if !valid_path(path) {
            return Err("invalid-task".into());
        }
        #[cfg(not(windows))]
        {
            let _ = enabled;
            return Err("windows-only".into());
        }
        #[cfg(windows)]
        {
            let flag = if enabled { "/Enable" } else { "/Disable" };
            let out = exec(
                &system32().join("schtasks.exe"),
                &["/Change", "/TN", path, flag],
                Duration::from_secs(15),
            );
            if out.code == 0 {
                Ok(())
            } else {
                Err(format!("schtasks {path}: exit {}", out.code))
            }
        }
    }
}

// --- power plans ----------------------------------------------------------------------------------

#[cfg(test)]
pub const PLAN_BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
pub const PLAN_HIGH: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
pub const PLAN_ULTIMATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

/// The first GUID in a line of text, lowercased.
pub fn find_guid(text: &str) -> Option<String> {
    let b = text.as_bytes();
    let shape = [8, 4, 4, 4, 12];
    'outer: for start in 0..b.len() {
        let mut i = start;
        for (n, len) in shape.iter().enumerate() {
            if i + len > b.len() || !b[i..i + len].iter().all(u8::is_ascii_hexdigit) {
                continue 'outer;
            }
            i += len;
            if n < 4 {
                if b.get(i) != Some(&b'-') {
                    continue 'outer;
                }
                i += 1;
            }
        }
        if start > 0 && b[start - 1].is_ascii_hexdigit() || b.get(i).is_some_and(u8::is_ascii_hexdigit) {
            continue;
        }
        return Some(text[start..i].to_ascii_lowercase());
    }
    None
}

pub mod power {
    use super::*;

    fn powercfg() -> PathBuf {
        system32().join("powercfg.exe")
    }
    const T: Duration = Duration::from_secs(20);

    pub struct Plan {
        pub id: String,
    }

    pub fn plans() -> Res<Vec<Plan>> {
        let out = run(&powercfg(), &["/list"], T)?;
        Ok(out.lines().filter_map(|l| find_guid(l).map(|id| Plan { id })).collect())
    }

    pub fn active() -> Res<String> {
        find_guid(&run(&powercfg(), &["/getactivescheme"], T)?).ok_or_else(|| "power-unavailable".into())
    }

    pub fn activate(id: &str) -> Res<()> {
        if find_guid(id).as_deref() != Some(id) {
            return Err("invalid-plan".into());
        }
        run(&powercfg(), &["/setactive", id], T).map(|_| ())
    }

    /// Copies a built-in scheme and returns the new GUID.
    pub fn duplicate(id: &str) -> Option<String> {
        let out = exec(&powercfg(), &["-duplicatescheme", id], T);
        (out.code == 0).then(|| find_guid(&out.stdout)).flatten()
    }

    pub fn remove(id: &str) {
        if find_guid(id).as_deref() == Some(id) {
            exec(&powercfg(), &["-delete", id], T);
        }
    }

    /// (ac, dc) indexes: the last two hex values of `powercfg /q` (labels are localized).
    pub fn get_setting(scheme: &str, sub: &str, setting: &str) -> Option<(u64, u64)> {
        let out = exec(&powercfg(), &["/q", scheme, sub, setting], T);
        if out.code != 0 {
            return None;
        }
        let values: Vec<u64> = out
            .stdout
            .lines()
            .filter_map(|l| {
                let l = l.trim_end();
                let (_, hex) = l.rsplit_once(':')?;
                let hex = hex.trim();
                let hex = hex.strip_prefix("0x").or_else(|| hex.strip_prefix("0X"))?;
                u64::from_str_radix(hex, 16).ok()
            })
            .collect();
        (values.len() >= 2).then(|| (values[values.len() - 2], values[values.len() - 1]))
    }

    pub fn set_setting(scheme: &str, sub: &str, setting: &str, ac: u64, dc: u64) -> Res<()> {
        run(&powercfg(), &["/setacvalueindex", scheme, sub, setting, &ac.to_string()], T)?;
        run(&powercfg(), &["/setdcvalueindex", scheme, sub, setting, &dc.to_string()], T)?;
        if active()? == scheme.to_ascii_lowercase() {
            run(&powercfg(), &["/setactive", scheme], T)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_parsing() {
        assert_eq!(find_guid("GUID: 381B4222-F694-41F0-9685-FF5BB260DF2E  (Equilibrado) *").as_deref(), Some(PLAN_BALANCED));
        assert_eq!(find_guid("nothing here"), None);
    }

    #[test]
    fn base64_matches_reference() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }

    #[test]
    fn service_start_keys_are_recognised() {
        let key = "HKLM\\SYSTEM\\CurrentControlSet\\Services\\WSearch";
        assert_eq!(service::name_of(key, "Start").as_deref(), Some("WSearch"));
        assert_eq!(service::name_of(key, "DelayedAutoStart"), None);
        assert_eq!(service::name_of("HKLM\\SYSTEM\\CurrentControlSet\\Services\\Tcpip\\QoS", "Start"), None);
        assert_eq!(service::name_of("HKCU\\Software\\X", "Start"), None);
        assert_eq!(service::name_of("HKLM\\SYSTEM\\CurrentControlSet\\Services\\", "Start"), None);
        assert_eq!(service::name_of("HKLM\\SYSTEM\\CurrentControlSet\\Services\\a b", "Start"), None);
    }

    #[test]
    fn service_start_words() {
        assert_eq!(service::start_word(4, false), Some("disabled"));
        assert_eq!(service::start_word(3, false), Some("demand"));
        assert_eq!(service::start_word(2, false), Some("auto"));
        assert_eq!(service::start_word(2, true), Some("delayed-auto"));
        assert_eq!(service::start_word(9, false), None);
    }

    #[test]
    fn task_paths_and_enabled_xml() {
        assert!(task::valid_path("AdobeGCInvoker-1.0"));
        assert!(task::valid_path("PowerToys\\Autorun for Tony"));
        assert!(!task::valid_path(""));
        assert!(!task::valid_path("..\\evil"));
        assert!(!task::valid_path("x\" /Delete"));
        assert_eq!(task::parse_enabled_xml("<Task><Settings><Enabled>false</Enabled></Settings></Task>"), Some(false));
        assert_eq!(task::parse_enabled_xml("<Task><Settings><Enabled>true</Enabled></Settings></Task>"), Some(true));
        assert_eq!(task::parse_enabled_xml("<Task><Settings/></Task>"), Some(true));
        assert_eq!(task::parse_enabled_xml("ERROR: no existe"), None);
    }

    #[test]
    fn registry_values_round_trip() {
        let multi = encode("multi", &json!("a\\0b")).unwrap();
        assert_eq!(decode(&multi), json!("a\\0b"));
        let bin = encode("binary", &json!("030000000000000000000000")).unwrap();
        assert_eq!(decode(&bin), json!("030000000000000000000000"));
        let dword = encode("dword", &json!(4294967295u64)).unwrap();
        assert_eq!(decode(&dword), json!(4294967295u64));
        assert_eq!(number_of(&json!("0x6")), Some(6.0));
    }
}
