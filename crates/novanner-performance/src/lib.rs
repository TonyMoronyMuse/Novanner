//! Novanner by TonyMorony — motor Rendimiento/Gaming.
//!
//! Basado en Bear Performance, de Bear Client y Saayk (MIT); ver
//! `LICENSE-BEAR` en este crate. Sin autoactualización, sin cuentas, sin
//! telemetría y sin red: todo es local.
//!
//! Privilegios: el shell y Configuración corren sin administrador. Lo que
//! necesita elevación lo hace `novanner-performance-helper.exe`, que solo
//! acepta comandos de una lista cerrada (ids de tweak/categoría/resolutor
//! conocidos) y devuelve JSON estructurado.

pub mod boost;
pub mod catalog;
pub mod cleaner;
pub mod engine;
pub mod native;
pub mod network;
pub mod store;
pub mod sys;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub use boost::{BoostOptions, BoostTarget};
pub use sys::Res;

/// Comandos que el helper elevado acepta. Nada fuera de esta lista: ni
/// rutas de registro libres, ni shell arbitrario desde la UI.
#[derive(Debug, Clone, PartialEq)]
pub enum HelperCommand {
    ApplyTweaks { ids: Vec<String> },
    RestoreTweak { id: String },
    RestoreAll,
    ApplyDns { resolver: String },
    RestoreDns,
    Clean { ids: Vec<String> },
    RestorePoint,
    Boost { target: BoostTarget, options: BoostOptions },
    PurgeStandby,
}

fn string_list(v: &Value, max: usize) -> Res<Vec<String>> {
    let arr = v.as_array().ok_or("invalid-request")?;
    if arr.is_empty() || arr.len() > max {
        return Err("invalid-request".into());
    }
    arr.iter()
        .map(|x| x.as_str().map(String::from).ok_or_else(|| "invalid-request".to_string()))
        .collect()
}

/// Valida una petición JSON contra la lista cerrada. Es la puerta del
/// helper: cualquier id desconocido se rechaza entero.
pub fn parse_helper_request(req: &Value) -> Res<HelperCommand> {
    let known_tweak = |id: &str| catalog::tweaks().iter().any(|t| t.id == id);
    match req["command"].as_str().unwrap_or("") {
        "apply-tweaks" => {
            let ids = string_list(&req["ids"], 64)?;
            if !ids.iter().all(|id| known_tweak(id)) {
                return Err("unknown-tweak".into());
            }
            Ok(HelperCommand::ApplyTweaks { ids })
        }
        "restore-tweak" => {
            let id = req["id"].as_str().ok_or("invalid-request")?;
            // También ids de historial ad-hoc conocidos: dns y game:<ruta>.
            if !(known_tweak(id) || id == "dns" || id.starts_with("game:")) {
                return Err("unknown-tweak".into());
            }
            Ok(HelperCommand::RestoreTweak { id: id.into() })
        }
        "restore-all" => Ok(HelperCommand::RestoreAll),
        "apply-dns" => {
            let resolver = req["resolver"].as_str().ok_or("invalid-request")?;
            if !network::RESOLVERS.iter().any(|r| r.id == resolver) {
                return Err("unknown-resolver".into());
            }
            Ok(HelperCommand::ApplyDns { resolver: resolver.into() })
        }
        "restore-dns" => Ok(HelperCommand::RestoreDns),
        "clean" => {
            let ids = string_list(&req["ids"], 16)?;
            if !ids.iter().all(|id| cleaner::Cleaner::is_place(id)) {
                return Err("unknown-category".into());
            }
            Ok(HelperCommand::Clean { ids })
        }
        "restore-point" => Ok(HelperCommand::RestorePoint),
        "purge-standby" => Ok(HelperCommand::PurgeStandby),
        "boost" => {
            let target: BoostTarget =
                serde_json::from_value(req["target"].clone()).map_err(|_| "invalid-target".to_string())?;
            match &target {
                BoostTarget::Pid { pid } if *pid == 0 => return Err("invalid-target".into()),
                BoostTarget::Exe { path } => {
                    let p = Path::new(path);
                    let is_exe = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
                    if !is_exe || path.contains('"') || path.len() > 512 {
                        return Err("invalid-target".into());
                    }
                }
                _ => {}
            }
            let options: BoostOptions =
                serde_json::from_value(req["options"].clone()).unwrap_or_default();
            Ok(HelperCommand::Boost { target, options })
        }
        _ => Err("unknown-command".into()),
    }
}

/// Punto de restauración de verdad: se intenta y se dice si se creó o por
/// qué falló. Nada de best-effort silencioso.
pub fn create_restore_point() -> Value {
    // ¿Está activada la protección del sistema en C:?
    let enabled = sys::ps(
        "$v = Get-ItemProperty -Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\SystemRestore' -Name RPSessionInterval -ErrorAction SilentlyContinue; \
         $drives = @(Get-ComputerRestorePoint -ErrorAction SilentlyContinue).Count; \
         ConvertTo-Json -Compress @{ session_interval = $v.RPSessionInterval; points = $drives }",
        60,
    );
    match sys::ps(
        "Checkpoint-Computer -Description 'Novanner by TonyMorony' -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop; ConvertTo-Json $true",
        180,
    ) {
        Ok(_) => json!({ "ok": true, "message": "Punto de restauración creado." }),
        Err(e) => {
            let hint = if e.contains("disabled") || e.contains("desactivad") {
                "La protección del sistema está desactivada en Windows: actívala en Configuración → Sistema → Acerca de → Protección del sistema."
            } else if e.contains("already") || e.contains("24") {
                "Windows solo permite un punto de restauración cada 24 horas por defecto; puede que ya exista uno reciente."
            } else {
                "Windows rechazó crear el punto de restauración."
            };
            json!({ "ok": false, "error": e, "message": hint, "probe": enabled.unwrap_or(Value::Null) })
        }
    }
}

/// Ejecuta un comando validado (en el helper elevado).
pub fn run_helper_command(dir: &Path, cmd: &HelperCommand) -> Res<Value> {
    let db = store::open(dir)?;
    let engine = engine::Engine::new(db.clone());
    match cmd {
        HelperCommand::ApplyTweaks { ids } => Ok(engine.apply(ids)),
        HelperCommand::RestoreTweak { id } => engine.restore(id).map(|done| json!({ "restored": done })),
        HelperCommand::RestoreAll => Ok(engine.restore_all()),
        HelperCommand::ApplyDns { resolver } => {
            let r = network::RESOLVERS.iter().find(|r| r.id == resolver).ok_or("unknown-resolver")?;
            let _ = engine.restore("dns");
            let ops = network::dns_ops(&r.servers)?;
            engine.apply_custom("dns", &ops, "none").map(|done| json!({ "applied": done, "resolver": resolver }))
        }
        HelperCommand::RestoreDns => engine.restore("dns").map(|done| json!({ "restored": done })),
        HelperCommand::Clean { ids } => Ok(cleaner::Cleaner::new(db).clean(ids, false)),
        HelperCommand::RestorePoint => Ok(create_restore_point()),
        HelperCommand::PurgeStandby => {
            let status = native::purge_standby();
            Ok(json!({ "ok": status == 0, "status": status }))
        }
        HelperCommand::Boost { target, options } => Ok(boost::run_boost(&engine, dir, target, options)),
    }
}

/// Estado completo para la página (lectura, sin administrador).
pub fn status(dir: &Path) -> Res<Value> {
    let db = store::open(dir)?;
    let engine = engine::Engine::new(db.clone());
    let mut out = engine.status();
    out["dns"] = json!({
        "applied": engine.is_applied("dns"),
        "resolvers": network::RESOLVERS.iter().map(|r| json!({ "id": r.id, "name": r.name, "servers": r.servers })).collect::<Vec<_>>(),
    });
    out["boost"] = boost::read_state(dir);
    out["cleaner_history"] = cleaner::Cleaner::new(db).scan()["history"].clone();
    Ok(out)
}

pub fn clean_scan(dir: &Path) -> Res<Value> {
    let db = store::open(dir)?;
    Ok(cleaner::Cleaner::new(db).scan())
}

/// Procesos en ejecución para elegir el juego (pid, exe, ruta si se puede).
pub fn process_list() -> Value {
    let mut seen = std::collections::HashSet::new();
    let mut rows: Vec<Value> = native::processes()
        .into_iter()
        .filter(|(pid, name)| *pid > 4 && seen.insert(name.to_lowercase()))
        .map(|(pid, name)| json!({ "pid": pid, "name": name, "path": native::process_path(pid) }))
        .collect();
    rows.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    json!(rows)
}

/// Ruta del helper junto al exe actual (Configuración).
pub fn helper_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let helper = exe.parent()?.join("novanner-performance-helper.exe");
    helper.exists().then_some(helper)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_rejects_anything_outside_the_closed_list() {
        assert!(parse_helper_request(&json!({ "command": "apply-tweaks", "ids": ["game-mode"] })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "apply-tweaks", "ids": ["rm-rf"] })).is_err());
        assert!(parse_helper_request(&json!({ "command": "shell", "cmd": "calc" })).is_err());
        assert!(parse_helper_request(&json!({ "command": "clean", "ids": ["C:\\\\Windows"] })).is_err());
        assert!(parse_helper_request(&json!({ "command": "apply-dns", "resolver": "evil" })).is_err());
        assert!(parse_helper_request(&json!({ "command": "boost", "target": { "kind": "exe", "path": "C:\\\\juego.bat" } })).is_err());
        assert!(parse_helper_request(&json!({ "command": "boost", "target": { "kind": "pid", "pid": 1234 }, "options": {} })).is_ok());
    }
}
