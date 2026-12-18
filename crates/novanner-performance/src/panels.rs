//! Novanner by TonyMorony — subpestañas Memoria, Inicio, Procesos y
//! Mi PC de Rendimiento/Gaming.
//!
//! Basado en las páginas Memory/Startup/Processes/System de Bear
//! Performance, de Bear Client y Saayk (MIT); ver `LICENSE-BEAR`.
//! Diferencias deliberadas con Bear: nada se refresca ni se purga solo
//! (la UI solo pide datos con la subpestaña visible), Inicio usa el
//! mismo interruptor del Administrador de tareas pero pasando por el
//! motor (historial SQLite antes de escribir, reversible, sin borrar
//! entradas), y terminar un proceso exige confirmación con su nombre,
//! nunca toca procesos críticos del sistema ni el helper, y Novanner
//! pide un aviso extra. Sin red, sin telemetría, sin cuentas.

use crate::engine::Engine;
use crate::sys::{self, reg, Res};
use crate::{native, network};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;

/// Paneles de solo lectura que Configuración puede pedir. Lista
/// cerrada: cualquier otro nombre se rechaza sin tocar el sistema.
pub const PANEL_KINDS: &[&str] = &["memory", "startup", "processes", "system", "network"];

pub fn snapshot(kind: &str) -> Res<Value> {
    match kind {
        "memory" => Ok(memory_snapshot()),
        "startup" => Ok(json!({ "entries": startup_list() })),
        "processes" => processes_snapshot(),
        "system" => system_snapshot(),
        "network" => Ok(network::adapters_snapshot()),
        _ => Err("unknown-panel".into()),
    }
}

// --- Memoria ---------------------------------------------------------------

/// RAM en vivo: total/disponible siempre; las listas standby/modificada/
/// libre solo si Windows deja leerlas sin elevar (si no, `listsAvailable`
/// es false y la UI lo dice en vez de inventar cifras).
pub fn memory_snapshot() -> Value {
    let (total, available, load) = native::memory_status();
    let lists = native::memory_lists();
    json!({
        "total": total,
        "available": available,
        "load": load,
        "free": lists.map(|l| l[0]),
        "standby": lists.map(|l| l[1]),
        "modified": lists.map(|l| l[2]),
        "listsAvailable": lists.is_some(),
    })
}

// --- Inicio de Windows ------------------------------------------------------

const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\";
const FLAG_ENABLED: &str = "020000000000000000000000";
const FLAG_DISABLED: &str = "030000000000000000000000";
/// Ámbitos de inicio conocidos (lista cerrada, como Bear).
pub const STARTUP_SCOPES: &[&str] = &["HKCU", "HKLM", "HKLM32", "user-folder", "all-folder"];

struct Source {
    scope: &'static str,
    run: Option<String>,
    folder: Option<PathBuf>,
    approved: String,
}

fn sources() -> Vec<Source> {
    let appdata = PathBuf::from(std::env::var("APPDATA").unwrap_or_default());
    let program_data =
        PathBuf::from(std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into()));
    vec![
        Source {
            scope: "HKCU",
            run: Some("HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run".into()),
            folder: None,
            approved: format!("HKCU\\{APPROVED}Run"),
        },
        Source {
            scope: "HKLM",
            run: Some("HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Run".into()),
            folder: None,
            approved: format!("HKLM\\{APPROVED}Run"),
        },
        Source {
            scope: "HKLM32",
            run: Some(
                "HKLM\\Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run".into(),
            ),
            folder: None,
            approved: format!("HKLM\\{APPROVED}Run32"),
        },
        Source {
            scope: "user-folder",
            run: None,
            folder: Some(appdata.join("Microsoft\\Windows\\Start Menu\\Programs\\Startup")),
            approved: format!("HKCU\\{APPROVED}StartupFolder"),
        },
        Source {
            scope: "all-folder",
            run: None,
            folder: Some(program_data.join("Microsoft\\Windows\\Start Menu\\Programs\\StartUp")),
            approved: format!("HKLM\\{APPROVED}StartupFolder"),
        },
    ]
}

fn approvals(key: &str) -> HashMap<String, String> {
    reg::values(key)
        .into_iter()
        .map(|v| (v.name.to_lowercase(), v.data.trim().to_string()))
        .collect()
}

/// Activado salvo que el primer byte de la bandera StartupApproved sea
/// impar (el mismo criterio del Administrador de tareas).
pub fn startup_enabled(flag: Option<&str>) -> bool {
    flag.and_then(|f| u8::from_str_radix(f.get(..2)?, 16).ok())
        .is_none_or(|b| b & 1 == 0)
}

/// Bandera StartupApproved para un estado (hex, como la guarda el motor).
pub fn startup_flag(enabled: bool) -> &'static str {
    if enabled {
        FLAG_ENABLED
    } else {
        FLAG_DISABLED
    }
}

/// Valida un id de inicio `ámbito:nombre` contra la lista cerrada de
/// ámbitos. La comprobación de verdad es que la entrada exista al
/// re-listar en el helper; esto solo descarta basura antes.
pub fn parse_startup_id(id: &str) -> Option<(&str, &str)> {
    let (scope, name) = id.split_once(':')?;
    if !STARTUP_SCOPES.contains(&scope)
        || name.is_empty()
        || name.len() > 260
        || name.chars().any(|c| c.is_control() || c == '\\')
    {
        return None;
    }
    Some((scope, name))
}

/// Programas de inicio (Run de usuario/equipo/32 bits y carpetas
/// Inicio), con el estado del interruptor del Administrador de tareas.
pub fn startup_list() -> Vec<Value> {
    let mut rows = Vec::new();
    for source in sources() {
        let approved = approvals(&source.approved);
        if let Some(run) = &source.run {
            for v in reg::values(run).into_iter().filter(|v| !v.name.is_empty()) {
                rows.push(json!({
                    "id": format!("{}:{}", source.scope, v.name),
                    "name": v.name,
                    "command": v.data,
                    "scope": source.scope,
                    "enabled": startup_enabled(approved.get(&v.name.to_lowercase()).map(String::as_str)),
                }));
            }
        }
        if let Some(folder) = &source.folder {
            let Ok(entries) = std::fs::read_dir(folder) else {
                continue;
            };
            for entry in entries.flatten().filter(|e| e.path().is_file()) {
                let file = entry.file_name().to_string_lossy().into_owned();
                if file.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let name = file
                    .strip_suffix(".lnk")
                    .or_else(|| file.strip_suffix(".LNK"))
                    .unwrap_or(&file)
                    .to_string();
                rows.push(json!({
                    "id": format!("{}:{}", source.scope, file),
                    "name": name,
                    "command": entry.path().to_string_lossy(),
                    "scope": source.scope,
                    "enabled": startup_enabled(approved.get(&file.to_lowercase()).map(String::as_str)),
                }));
            }
        }
    }
    rows
}

/// Qué hacer para dejar una entrada en el estado pedido sin perder la
/// reversibilidad: si Novanner ya la cambió, deshacer por historial
/// devuelve el valor exacto anterior; si no, aplicar por el motor
/// guarda ese valor antes de escribir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TogglePlan {
    Noop,
    Restore,
    Apply,
}

pub fn toggle_plan(current: bool, desired: bool, applied_by_us: bool) -> TogglePlan {
    if current == desired {
        TogglePlan::Noop
    } else if applied_by_us {
        TogglePlan::Restore
    } else {
        TogglePlan::Apply
    }
}

/// Activa/desactiva un programa de inicio SIN borrar su entrada: solo
/// escribe la bandera StartupApproved, por el motor (historial SQLite
/// con el valor anterior antes de escribir). Reversible desde aquí o
/// desde Restaurar, y visible igual en el Administrador de tareas.
pub fn startup_toggle(engine: &Engine, id: &str, desired: bool) -> Res<Value> {
    let (scope, rest) = parse_startup_id(id).ok_or("unknown-startup")?;
    let rows = startup_list();
    let row = rows
        .iter()
        .find(|r| r["id"] == id)
        .ok_or("unknown-startup")?;
    let current = row["enabled"].as_bool().unwrap_or(true);
    let history_id = format!("startup:{id}");
    let source = sources()
        .into_iter()
        .find(|s| s.scope == scope)
        .ok_or("unknown-startup")?;
    let value_name = if source.folder.is_some() {
        rest.to_string()
    } else {
        row["name"].as_str().unwrap_or(rest).to_string()
    };
    let apply = |engine: &Engine| -> Res<()> {
        let ops = vec![json!({
            "kind": "reg",
            "key": source.approved,
            "name": value_name,
            "type": "binary",
            "value": startup_flag(desired),
        })];
        engine.apply_custom(&history_id, &ops, "none").map(|_| ())
    };
    match toggle_plan(current, desired, engine.is_applied(&history_id)) {
        TogglePlan::Noop => {}
        TogglePlan::Restore => {
            engine.restore(&history_id)?;
            // Si alguien lo cambió por fuera (Administrador de tareas),
            // el valor anterior ya no es el pedido: aplicar de nuevo.
            let after = startup_list()
                .iter()
                .find(|r| r["id"] == id)
                .and_then(|r| r["enabled"].as_bool());
            if after != Some(desired) {
                apply(engine)?;
            }
        }
        TogglePlan::Apply => apply(engine)?,
    }
    let entries = startup_list();
    let enabled = entries
        .iter()
        .find(|r| r["id"] == id)
        .and_then(|r| r["enabled"].as_bool())
        .unwrap_or(desired);
    Ok(json!({ "id": id, "enabled": enabled, "entries": entries }))
}

// --- Procesos ---------------------------------------------------------------

/// Procesos que nunca se terminan desde aquí: matar cualquiera de
/// estos tumba Windows o la sesión.
const CRITICAL: &[&str] = &[
    "system",
    "registry",
    "memory compression",
    "secure system",
    "idle",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "dwm.exe",
    "fontdrvhost.exe",
    "sihost.exe",
    "ctfmon.exe",
    "spoolsv.exe",
    "wmiprvse.exe",
    "trustedinstaller.exe",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessClass {
    Critical,
    Helper,
    Own,
    Normal,
}

impl ProcessClass {
    pub fn as_str(self) -> &'static str {
        match self {
            ProcessClass::Critical => "critical",
            ProcessClass::Helper => "helper",
            ProcessClass::Own => "own",
            ProcessClass::Normal => "normal",
        }
    }
}

/// Clasifica un proceso por nombre/PID: crítico del sistema, el helper
/// elevado (nunca), Novanner (aviso extra) o normal.
pub fn classify_process(name: &str, pid: u32) -> ProcessClass {
    let lower = name.to_lowercase();
    if pid <= 4 || CRITICAL.contains(&lower.as_str()) {
        ProcessClass::Critical
    } else if lower == "novanner-performance-helper.exe" {
        ProcessClass::Helper
    } else if lower.starts_with("novanner") || lower.starts_with("norbanner") {
        ProcessClass::Own
    } else {
        ProcessClass::Normal
    }
}

/// Puerta de terminar un proceso, pura y testeable: el PID debe seguir
/// siendo el proceso que la UI nombró (si Windows reutilizó el PID, se
/// rechaza), nunca crítico ni el helper, y Novanner exige el aviso
/// extra ya confirmado (`confirm_own`).
pub fn validate_kill(
    pid: u32,
    name: &str,
    confirm_own: bool,
    actual_name: Option<&str>,
    self_pid: u32,
) -> Res<ProcessClass> {
    if pid <= 4 {
        return Err("critical-process".into());
    }
    if pid == self_pid {
        return Err("helper-process".into());
    }
    let actual = actual_name.ok_or("process-gone")?;
    if !actual.eq_ignore_ascii_case(name) {
        return Err("process-changed".into());
    }
    match classify_process(actual, pid) {
        ProcessClass::Critical => Err("critical-process".into()),
        ProcessClass::Helper => Err("helper-process".into()),
        ProcessClass::Own if !confirm_own => Err("needs-own-confirm".into()),
        class => Ok(class),
    }
}

/// Termina un proceso tras validar contra la lista real. El intento
/// queda en SQLite (engine_memory, últimos 20) ANTES de terminarlo;
/// terminar no es reversible y la UI lo dice con el nombre delante.
pub fn kill_process(engine: &Engine, pid: u32, name: &str, confirm_own: bool) -> Res<Value> {
    let actual = native::processes()
        .into_iter()
        .find(|(p, _)| *p == pid)
        .map(|(_, n)| n);
    let class = validate_kill(
        pid,
        name,
        confirm_own,
        actual.as_deref(),
        std::process::id(),
    )?;
    let mut log: Vec<Value> = engine
        .recall("process-kill-log")
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    log.push(json!({
        "pid": pid, "name": actual, "class": class.as_str(),
        "at": crate::store::now_iso(), "status": "pending",
    }));
    if log.len() > 20 {
        log.drain(..log.len() - 20);
    }
    engine.remember("process-kill-log", Some(&json!(log).to_string()));
    let done = native::terminate(pid);
    if let Some(last) = log.last_mut() {
        last["status"] = json!(if done { "done" } else { "failed" });
    }
    engine.remember("process-kill-log", Some(&json!(log).to_string()));
    if done {
        Ok(json!({ "killed": true, "pid": pid, "name": actual }))
    } else {
        Err("kill-failed".into())
    }
}

/// Procesos con CPU/RAM/prioridad (contadores de Windows, como Bear:
/// dos muestras de 350 ms). Solo se pide con la subpestaña visible.
pub fn processes_snapshot() -> Res<Value> {
    let rows = sys::ps(
        r#"
    function Get-ProcessCounters { Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess,ElapsedTime,PercentProcessorTime,Timestamp_Sys100NS }
    $percent = @{}
    try {
      $previous = @{}
      foreach ($sample in Get-ProcessCounters) { if ($sample.IDProcess -gt 0) { $previous[[int]$sample.IDProcess] = $sample } }
      Start-Sleep -Milliseconds 350
      foreach ($sample in Get-ProcessCounters) {
        $id = [int]$sample.IDProcess
        $before = $previous[$id]
        if (-not $before -or $sample.ElapsedTime -ne $before.ElapsedTime) { continue }
        $elapsed = [decimal]$sample.Timestamp_Sys100NS - [decimal]$before.Timestamp_Sys100NS
        $used = [decimal]$sample.PercentProcessorTime - [decimal]$before.PercentProcessorTime
        if ($elapsed -gt 0 -and $used -ge 0) { $percent[$id] = [Math]::Round([Math]::Min(100, 100 * $used / $elapsed / [Environment]::ProcessorCount), 1) }
      }
    } catch { $percent.Clear() }
    $rows = Get-CimInstance Win32_Process | Select-Object Name,ProcessId,ExecutablePath,WorkingSetSize,Priority, @{Name='Cpu';Expression={$percent[[int]$_.ProcessId]}}
    ConvertTo-Json -Compress -InputObject @($rows)"#,
        60,
    )?;
    let mut out: Vec<Value> = rows
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|r| {
            let pid = r["ProcessId"].as_u64()? as u32;
            let name = r["Name"].as_str()?.to_string();
            Some(json!({
                "pid": pid,
                "name": name,
                "path": r["ExecutablePath"],
                "cpu": r["Cpu"],
                "memBytes": r["WorkingSetSize"].as_u64().unwrap_or(0),
                "priority": r["Priority"],
                "class": classify_process(&name, pid).as_str(),
            }))
        })
        .collect();
    out.sort_by(|a, b| {
        b["cpu"]
            .as_f64()
            .unwrap_or(0.0)
            .total_cmp(&a["cpu"].as_f64().unwrap_or(0.0))
    });
    Ok(json!({ "processes": out }))
}

// --- Mi PC ------------------------------------------------------------------

/// Inventario local (CPU, GPU, RAM, discos, Windows, batería/cargador,
/// dispositivos con problemas). Nada sale del equipo; sin drivers ni
/// exportar informe (Bear los tenía; aquí no hacen falta para jugar).
pub fn system_snapshot() -> Res<Value> {
    let hw = sys::ps(
        r#"
    ConvertTo-Json -Compress -Depth 4 -InputObject @{
      gpus = @(Get-CimInstance Win32_VideoController -ErrorAction SilentlyContinue | Select-Object Name,DriverVersion)
      volumes = @(Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=3' -ErrorAction SilentlyContinue | Select-Object DeviceID,Size,FreeSpace)
      system = @(Get-CimInstance Win32_OperatingSystem -ErrorAction SilentlyContinue | Select-Object Caption,Version,BuildNumber,OSArchitecture)
      boards = @(Get-CimInstance Win32_BaseBoard -ErrorAction SilentlyContinue | Select-Object Manufacturer,Product)
      bios = @(Get-CimInstance Win32_BIOS -ErrorAction SilentlyContinue | Select-Object Manufacturer,SMBIOSBIOSVersion)
      memory = @(Get-CimInstance Win32_PhysicalMemory -ErrorAction SilentlyContinue | Select-Object Manufacturer,Capacity,ConfiguredClockSpeed)
      disks = @(Get-PhysicalDisk -ErrorAction SilentlyContinue | Select-Object FriendlyName,MediaType,Size,HealthStatus)
      issues = @(Get-CimInstance Win32_PnPEntity -Filter 'Present=True AND ConfigManagerErrorCode<>0' -ErrorAction SilentlyContinue | Select-Object Name,PNPClass,ConfigManagerErrorCode)
    }"#,
        60,
    )?;
    let cpu = reg::get(
        "HKLM\\HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0",
        "ProcessorNameString",
    )
    .ok()
    .and_then(|v| v["value"].as_str().map(|s| s.trim().to_string()))
    .unwrap_or_default();
    let (ac, percent, charging, has_battery) = native::power_status();
    let mut out = if hw.is_object() { hw } else { json!({}) };
    out["cpuModel"] = json!(cpu);
    out["cores"] = json!(std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(0));
    out["ramBytes"] = json!(native::ram_bytes());
    out["windowsBuild"] = json!(native::windows_build());
    out["battery"] = json!({
        "hasBattery": has_battery,
        "ac": ac,
        "percent": percent,
        "charging": charging,
    });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_flag_roundtrip_and_task_manager_criterion() {
        assert!(startup_enabled(None));
        assert!(startup_enabled(Some(startup_flag(true))));
        assert!(!startup_enabled(Some(startup_flag(false))));
        // Banderas reales del Administrador de tareas: 02 activado, 03 no.
        assert!(startup_enabled(Some("020000000000000000000000")));
        assert!(!startup_enabled(Some("030000000000000000000000")));
        assert!(startup_enabled(Some("basura")));
    }

    #[test]
    fn startup_ids_are_a_closed_list() {
        assert_eq!(parse_startup_id("HKCU:Discord"), Some(("HKCU", "Discord")));
        assert_eq!(
            parse_startup_id("user-folder:Mi App.lnk"),
            Some(("user-folder", "Mi App.lnk"))
        );
        assert!(parse_startup_id("HKCR:Discord").is_none());
        assert!(parse_startup_id("HKCU:").is_none());
        assert!(parse_startup_id("HKCU:..\\..\\evil").is_none());
        assert!(parse_startup_id("sin-ambito").is_none());
    }

    #[test]
    fn startup_toggle_is_reversible_in_logic() {
        // Ciclo completo desactivar → reactivar → desactivar simulando
        // el motor: aplicar guarda el anterior, restaurar lo devuelve.
        let mut current = true;
        let mut applied_by_us = false;
        let mut prior = None;
        for desired in [false, true, false, true] {
            match toggle_plan(current, desired, applied_by_us) {
                TogglePlan::Noop => {}
                TogglePlan::Apply => {
                    prior = Some(current);
                    current = desired;
                    applied_by_us = true;
                }
                TogglePlan::Restore => {
                    current = prior.expect("restaurar exige valor guardado");
                    applied_by_us = false;
                }
            }
            assert_eq!(current, desired);
        }
        assert_eq!(toggle_plan(true, true, false), TogglePlan::Noop);
        assert_eq!(toggle_plan(false, false, true), TogglePlan::Noop);
    }

    #[test]
    fn startup_list_is_empty_off_windows() {
        // En Linux el registro es un stub y las carpetas no existen:
        // lista vacía, nunca entradas inventadas.
        #[cfg(not(windows))]
        assert!(startup_list().is_empty());
    }

    #[test]
    fn process_classification_protects_system_and_novanner() {
        assert_eq!(classify_process("System", 4), ProcessClass::Critical);
        assert_eq!(classify_process("lsass.exe", 900), ProcessClass::Critical);
        assert_eq!(
            classify_process("svchost.exe", 1200),
            ProcessClass::Critical
        );
        assert_eq!(
            classify_process("novanner-performance-helper.exe", 5000),
            ProcessClass::Helper
        );
        assert_eq!(classify_process("novanner.exe", 5001), ProcessClass::Own);
        assert_eq!(
            classify_process("novanner-settings.exe", 5002),
            ProcessClass::Own
        );
        assert_eq!(classify_process("cs2.exe", 5003), ProcessClass::Normal);
    }

    #[test]
    fn kill_validation_rejects_critical_helper_and_reused_pids() {
        // Crítico aunque la UI lo nombre bien.
        assert!(validate_kill(900, "lsass.exe", true, Some("lsass.exe"), 1).is_err());
        assert!(validate_kill(4, "System", true, Some("System"), 1).is_err());
        // El helper nunca, ni a sí mismo.
        assert!(validate_kill(
            5000,
            "novanner-performance-helper.exe",
            true,
            Some("novanner-performance-helper.exe"),
            1
        )
        .is_err());
        assert!(validate_kill(777, "loquesea.exe", true, Some("loquesea.exe"), 777).is_err());
        // PID reutilizado: el proceso ya no es el nombrado.
        assert!(validate_kill(5003, "cs2.exe", false, Some("chrome.exe"), 1).is_err());
        assert!(validate_kill(5003, "cs2.exe", false, None, 1).is_err());
        // Novanner solo con el aviso extra confirmado.
        assert!(validate_kill(5001, "novanner.exe", false, Some("novanner.exe"), 1).is_err());
        assert_eq!(
            validate_kill(5001, "novanner.exe", true, Some("novanner.exe"), 1),
            Ok(ProcessClass::Own)
        );
        assert_eq!(
            validate_kill(5003, "cs2.exe", false, Some("cs2.exe"), 1),
            Ok(ProcessClass::Normal)
        );
    }

    #[test]
    fn panel_kinds_are_a_closed_list() {
        assert!(snapshot("shell").is_err());
        assert!(snapshot("").is_err());
        let memory = snapshot("memory").unwrap();
        assert!(memory["total"].is_number());
        assert!(memory["listsAvailable"].is_boolean());
    }
}
