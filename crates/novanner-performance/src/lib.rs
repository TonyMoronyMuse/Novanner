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

pub mod advisor;
pub mod boost;
pub mod catalog;
pub mod debloat;
pub mod cleaner;
pub mod engine;
pub mod explain;
pub mod fps;
pub mod games;
pub mod native;
pub mod network;
pub mod panels;
pub mod profiles;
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
    /// Habilitar servicios de restauración deshabilitados (srservice/
    /// VSS/swprv a Manual + arrancar), activar Protección del sistema
    /// en C: y crear el punto. Solo por clic expreso de Tony (0.5.5).
    RestorePointFix,
    Boost { target: BoostTarget, options: BoostOptions },
    PurgeStandby,
    /// Perfil completo en UN viaje al helper: tweaks del perfil +
    /// opcionales elegidos + juegos de la biblioteca que pertenecen al
    /// perfil. `dscp` es opt-in (defecto apagado).
    ApplyProfile { id: String, extra: Vec<String>, games: Vec<String>, dscp: bool },
    RestoreProfile { id: String },
    /// Sesión ETW de FPS larga (escribe ipc/fps-state.json).
    FpsSession,
    /// Medición FPS de un proceso (10–120 s), devuelve estadísticas.
    FpsMeasure { pid: u32, seconds: u64 },
    /// Optimizar un juego de la biblioteca (game_ops condicional).
    ApplyGame { path: String, dscp: bool },
    /// Activar/desactivar un programa de inicio (bandera
    /// StartupApproved por el motor; la entrada nunca se borra).
    StartupToggle { id: String, enabled: bool },
    /// Terminar un proceso nombrado; el helper revalida que el PID
    /// sigue siendo ese proceso y que no es crítico ni el helper.
    KillProcess { pid: u32, name: String, confirm_own: bool },
    /// 0.7.4 debloat: desinstalar apps preinstaladas de la lista
    /// cerrada curada (`debloat::APPS`), por id exacto.
    DebloatRemove { ids: Vec<String> },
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
            // También ids de historial ad-hoc conocidos: dns, game:<ruta>
            // y startup:<ámbito>:<nombre> (validado contra la lista cerrada).
            let startup_ok = id
                .strip_prefix("startup:")
                .is_some_and(|rest| panels::parse_startup_id(rest).is_some());
            if !(known_tweak(id) || id == "dns" || id.starts_with("game:") || startup_ok) {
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
        "restore-point-fix" => Ok(HelperCommand::RestorePointFix),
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
        "apply-profile" => {
            let id = req["id"].as_str().ok_or("invalid-request")?;
            let profile = profiles::find(id).ok_or("unknown-profile")?;
            // Sin opcionales marcados es el caso normal: `extra: []`
            // debe valer. (string_list rechaza vacíos; usarlo aquí hacía
            // que aplicar cualquier perfil sin opcionales fallara con
            // «invalid-request» antes del UAC — bug de la 0.5.1.)
            let extra = match req["extra"].as_array() {
                Some(a) if !a.is_empty() => string_list(&req["extra"], 16)?,
                _ => Vec::new(),
            };
            if !extra.iter().all(|e| profile.optional.contains(&e.as_str())) {
                return Err("unknown-optional".into());
            }
            let games = match req["games"].as_array() {
                Some(a) if !a.is_empty() => string_list(&req["games"], 32)?,
                _ => Vec::new(),
            };
            for path in &games {
                let p = Path::new(path);
                let is_exe = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
                if !is_exe || path.contains('"') || path.len() > 512 {
                    return Err("invalid-game".into());
                }
                if profile.kind == "game" && !profiles::matches_game(profile, path) {
                    return Err("game-not-in-profile".into());
                }
            }
            Ok(HelperCommand::ApplyProfile {
                id: id.into(),
                extra,
                games,
                dscp: req["dscp"].as_bool().unwrap_or(false),
            })
        }
        "restore-profile" => {
            let id = req["id"].as_str().ok_or("invalid-request")?;
            if profiles::find(id).is_none() {
                return Err("unknown-profile".into());
            }
            Ok(HelperCommand::RestoreProfile { id: id.into() })
        }
        "fps-session" => Ok(HelperCommand::FpsSession),
        "fps-measure" => {
            let pid = req["pid"].as_u64().ok_or("invalid-request")? as u32;
            let seconds = req["seconds"].as_u64().unwrap_or(30);
            if pid == 0 || !(10..=120).contains(&seconds) {
                return Err("invalid-request".into());
            }
            Ok(HelperCommand::FpsMeasure { pid, seconds })
        }
        "apply-game" => {
            let path = req["path"].as_str().ok_or("invalid-request")?;
            let p = Path::new(path);
            let is_exe = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
            if !is_exe || path.contains('"') || path.len() > 512 {
                return Err("invalid-game".into());
            }
            Ok(HelperCommand::ApplyGame {
                path: path.into(),
                dscp: req["dscp"].as_bool().unwrap_or(false),
            })
        }
        "startup-toggle" => {
            let id = req["id"].as_str().ok_or("invalid-request")?;
            if panels::parse_startup_id(id).is_none() {
                return Err("unknown-startup".into());
            }
            let enabled = req["enabled"].as_bool().ok_or("invalid-request")?;
            Ok(HelperCommand::StartupToggle { id: id.into(), enabled })
        }
        "kill-process" => {
            let pid = req["pid"].as_u64().ok_or("invalid-request")? as u32;
            let name = req["name"].as_str().ok_or("invalid-request")?;
            if pid <= 4
                || name.is_empty()
                || name.len() > 260
                || name.chars().any(|c| c.is_control() || c == '\\' || c == '/')
            {
                return Err("invalid-request".into());
            }
            // Críticos y el helper se rechazan ya al validar (en
            // Configuración y otra vez en el helper), antes de pedir UAC.
            match panels::classify_process(name, pid) {
                panels::ProcessClass::Critical => return Err("critical-process".into()),
                panels::ProcessClass::Helper => return Err("helper-process".into()),
                _ => {}
            }
            Ok(HelperCommand::KillProcess {
                pid,
                name: name.into(),
                confirm_own: req["confirmOwn"].as_bool().unwrap_or(false),
            })
        }
        "debloat-remove" => {
            let ids = string_list(&req["ids"], 32)?;
            if !ids.iter().all(|id| debloat::find(id).is_some()) {
                return Err("unknown-app".into());
            }
            Ok(HelperCommand::DebloatRemove { ids })
        }
        _ => Err("unknown-command".into()),
    }
}

/// Clasifica por qué Windows rechazó el punto de restauración, con la
/// sonda real (registro + último punto + servicio) y el texto de error
/// de Checkpoint-Computer. Función pura, testeada: si no se puede
/// distinguir, "unknown" — nunca se inventa un motivo (0.5.3; antes el
/// error de PowerShell se perdía porque `ps` descarta stderr y el
/// mensaje salía siempre genérico).
pub fn classify_restore_point(probe: &Value, error: &str) -> &'static str {
    let lower = error.to_lowercase();
    // Servicio deshabilitado (0.5.5, caso real de Tony): el error de
    // Checkpoint-Computer dice «no se puede iniciar el servicio porque
    // está deshabilitado…» y antes caía en «unknown» (el texto en
    // español no casaba con ningún patrón y el genérico "disabled" en
    // inglés se confundía con protección apagada). Va PRIMERO.
    if lower.contains("0x80070422")
        || lower.contains("deshabilitad")
        || lower.contains("no se puede iniciar el servicio")
        || lower.contains("cannot be started, either because it is disabled")
        || lower.contains("service is disabled")
        || lower.contains("service cannot be started")
        || probe["startType"].as_str() == Some("Disabled")
        || probe["vssStartType"].as_str() == Some("Disabled")
        || probe["swprvStartType"].as_str() == Some("Disabled")
    {
        return "service-disabled";
    }
    if probe["disableSr"].as_i64() == Some(1)
        || lower.contains("system restore is turned off")
        || lower.contains("restore is disabled on")
        || lower.contains("protección del sistema está desactivada")
        || lower.contains("proteccion del sistema esta desactivada")
    {
        return "protection-off";
    }
    // Frecuencia: SystemRestorePointCreationFrequency en minutos; sin
    // valor, Windows usa 1440 (24 h). 0 = sin límite.
    let freq = probe["frequencyMinutes"].as_i64().unwrap_or(1440);
    let age = probe["lastAgeMinutes"].as_f64();
    if (freq > 0 && age.is_some_and(|a| a >= 0.0 && a < freq as f64))
        || lower.contains("already")
        || lower.contains("1440")
        || lower.contains("past 24")
        || lower.contains("últimas 24")
        || lower.contains("ultimas 24")
    {
        return "frequency";
    }
    if lower.contains("srservice") || lower.contains("shadow copy") {
        return "service";
    }
    "unknown"
}

/// Punto de restauración de verdad: sonda + intento en un solo script
/// que SIEMPRE devuelve JSON (el error de Checkpoint-Computer viaja en
/// el JSON, no por stderr), y se dice si se creó o el motivo real.
pub fn create_restore_point() -> Value {
    let script = "\
        $sr = Get-ItemProperty -Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\SystemRestore' -ErrorAction SilentlyContinue; \
        $last = Get-ComputerRestorePoint -ErrorAction SilentlyContinue | Sort-Object CreationTime -Descending | Select-Object -First 1; \
        $age = $null; \
        if ($last) { try { $age = [Math]::Round(((Get-Date) - [Management.ManagementDateTimeConverter]::ToDateTime($last.CreationTime)).TotalMinutes, 1) } catch {} }; \
        $svc = Get-Service srservice -ErrorAction SilentlyContinue; \
        $vss = Get-Service VSS -ErrorAction SilentlyContinue; \
        $swprv = Get-Service swprv -ErrorAction SilentlyContinue; \
        $ok = $false; $err = $null; $errId = $null; \
        try { Checkpoint-Computer -Description 'Novanner by TonyMorony' -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop; $ok = $true } \
        catch { $err = $_.Exception.Message; $errId = $_.FullyQualifiedErrorId }; \
        ConvertTo-Json -Compress @{ ok = $ok; disableSr = $sr.DisableSR; \
          frequencyMinutes = $sr.SystemRestorePointCreationFrequency; \
          lastAgeMinutes = $age; srService = if ($svc) { [string]$svc.Status } else { $null }; \
          startType = if ($svc) { [string]$svc.StartType } else { $null }; \
          vssStartType = if ($vss) { [string]$vss.StartType } else { $null }; \
          swprvStartType = if ($swprv) { [string]$swprv.StartType } else { $null }; \
          error = $err; errorId = $errId }";
    match sys::ps(script, 180) {
        Ok(v) if v["ok"].as_bool() == Some(true) => {
            json!({ "ok": true, "message": "Punto de restauración creado." })
        }
        Ok(v) => {
            let error = v["error"].as_str().unwrap_or_default().to_string();
            let reason = classify_restore_point(&v, &error);
            let message = match reason {
                "protection-off" => "La Protección del sistema está desactivada en C:. Actívala en «Crear un punto de restauración» → Configurar → Activar protección del sistema.",
                "frequency" => "Windows solo permite un punto de restauración cada 24 horas por defecto y ya hay uno reciente.",
                "service-disabled" => "El servicio de restauración de Windows está deshabilitado en esta PC, por eso no se puede crear el punto. En Restaurar tienes «Habilitar servicio y crear punto».",
                "service" => "El servicio de restauración de Windows (srservice) no respondió.",
                _ => "Windows rechazó crear el punto de restauración (motivo no distinguible; ver novanner.log).",
            };
            json!({
                "ok": false, "reason": reason, "message": message,
                "error": error, "errorId": v["errorId"],
                "frequencyMinutes": v["frequencyMinutes"].as_i64().unwrap_or(1440),
                "lastAgeMinutes": v["lastAgeMinutes"],
                "probe": v,
            })
        }
        Err(e) => json!({
            "ok": false, "reason": "unknown",
            "message": "Windows rechazó crear el punto de restauración (motivo no distinguible; ver novanner.log).",
            "error": e,
        }),
    }
}

/// Arreglo expreso (0.5.5): servicios de restauración a Manual +
/// arrancarlos, Protección del sistema en C: y crear el punto, paso a
/// paso con resultado honesto de cada paso. Solo lo llama el botón
/// «Habilitar servicio y crear punto» tras confirmación de Tony;
/// nunca automático.
pub fn fix_restore_point() -> Value {
    let script = "        $steps = @();         foreach ($name in @('srservice','VSS','swprv')) {           try { Set-Service -Name $name -StartupType Manual -ErrorAction Stop;                 Start-Service -Name $name -ErrorAction Stop;                 $steps += @{ name = $name; ok = $true; error = $null } }           catch { $steps += @{ name = $name; ok = $false; error = $_.Exception.Message } } };         try { Enable-ComputerRestore -Drive 'C:\\' -ErrorAction Stop;               $steps += @{ name = 'proteccion-c'; ok = $true; error = $null } }         catch { $steps += @{ name = 'proteccion-c'; ok = $false; error = $_.Exception.Message } };         $ok = $false; $err = $null; $errId = $null;         try { Checkpoint-Computer -Description 'Novanner by TonyMorony' -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop; $ok = $true }         catch { $err = $_.Exception.Message; $errId = $_.FullyQualifiedErrorId };         ConvertTo-Json -Compress -Depth 4 @{ ok = $ok; steps = $steps; error = $err; errorId = $errId }";
    match sys::ps(script, 240) {
        Ok(v) => {
            let ok = v["ok"].as_bool() == Some(true);
            let error = v["error"].as_str().unwrap_or_default().to_string();
            let reason = if ok { "created" } else { classify_restore_point(&json!({}), &error) };
            json!({
                "ok": ok, "reason": reason, "steps": v["steps"],
                "error": error, "errorId": v["errorId"],
                "message": if ok {
                    "Servicio habilitado y punto de restauración creado.".to_string()
                } else {
                    format!("Se intentó habilitar el servicio, pero el punto no se creó: {error}")
                },
            })
        }
        Err(e) => json!({
            "ok": false, "reason": "unknown", "steps": [],
            "error": e,
            "message": "No se pudo ejecutar el arreglo del servicio de restauración (ver novanner.log).",
        }),
    }
}

/// Ejecuta un comando validado (en el helper elevado).
pub fn run_helper_command(dir: &Path, cmd: &HelperCommand) -> Res<Value> {
    store::diag_log(&format!("gaming: helper elevado arrancó: {}", match cmd {
        HelperCommand::ApplyTweaks { ids } => format!("apply-tweaks {}", ids.join(",")),
        HelperCommand::ApplyProfile { id, extra, games, .. } =>
            format!("apply-profile {id} extra={} juegos={}", extra.join(","), games.len()),
        HelperCommand::RestoreProfile { id } => format!("restore-profile {id}"),
        HelperCommand::RestorePoint => "restore-point".into(),
        HelperCommand::RestorePointFix => "restore-point-fix".into(),
        HelperCommand::RestoreAll => "restore-all".into(),
        HelperCommand::RestoreTweak { id } => format!("restore-tweak {id}"),
        _ => "otro comando".into(),
    }));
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
        HelperCommand::RestorePoint => {
            let result = create_restore_point();
            store::diag_log(&format!(
                "gaming: punto de restauración: ok={} motivo={} error={} id={}",
                result["ok"].as_bool().unwrap_or(false),
                result["reason"].as_str().unwrap_or("-"),
                result["error"].as_str().unwrap_or(""),
                result["errorId"].as_str().unwrap_or("")
            ));
            Ok(result)
        }
        HelperCommand::RestorePointFix => {
            let result = fix_restore_point();
            store::diag_log(&format!(
                "gaming: arreglo servicio restauración: ok={} motivo={} pasos={} error={}",
                result["ok"].as_bool().unwrap_or(false),
                result["reason"].as_str().unwrap_or("-"),
                result["steps"],
                result["error"].as_str().unwrap_or("")
            ));
            Ok(result)
        }
        HelperCommand::PurgeStandby => {
            let status = native::purge_standby();
            Ok(json!({ "ok": status == 0, "status": status }))
        }
        HelperCommand::Boost { target, options } => Ok(boost::run_boost(&engine, dir, target, options)),
        HelperCommand::ApplyProfile { id, extra, games, dscp } => {
            Ok(apply_profile(&engine, id, extra, games, *dscp))
        }
        HelperCommand::RestoreProfile { id } => Ok(restore_profile(&engine, id)),
        HelperCommand::FpsSession => fps::run_session(dir),
        HelperCommand::FpsMeasure { pid, seconds } => fps::record(*pid, *seconds),
        HelperCommand::ApplyGame { path, dscp } => {
            let exe = path.rsplit('\\').next().unwrap_or(path);
            let ifeo = !catalog::anti_cheat(exe);
            let ops = catalog::game_ops(path, *dscp, ifeo);
            engine
                .apply_custom(&format!("game:{path}"), &ops, "none")
                .map(|done| json!({ "applied": done, "antiCheat": !ifeo }))
        }
        HelperCommand::StartupToggle { id, enabled } => {
            panels::startup_toggle(&engine, id, *enabled)
        }
        HelperCommand::KillProcess { pid, name, confirm_own } => {
            panels::kill_process(&engine, *pid, name, *confirm_own)
        }
        HelperCommand::DebloatRemove { ids } => Ok(debloat::remove(&engine, ids)),
    }
}

/// Aplica un perfil en un viaje: tweaks del perfil + opcionales elegidos
/// (engine.apply, historial pending-antes-de-escribir) y cada juego con
/// game_ops condicional (sin IFEO si anti-cheat, DSCP solo si opt-in).
/// Recuerda en `profile:<id>` SOLO lo recién aplicado, para que
/// restaurar el perfil deshaga exactamente eso y no lo que ya estaba.
pub fn apply_profile(
    engine: &engine::Engine,
    id: &str,
    extra: &[String],
    games: &[String],
    dscp: bool,
) -> Value {
    let Some(profile) = profiles::find(id) else {
        return json!({ "applied": [], "failed": [{ "id": id, "error": "unknown-profile" }] });
    };
    let mut ids: Vec<String> = profile.tweaks.iter().map(|t| t.to_string()).collect();
    for e in extra {
        if profile.optional.contains(&e.as_str()) && !ids.contains(e) {
            ids.push(e.clone());
        }
    }
    let mut result = engine.apply(&ids);
    let mut newly: Vec<String> = result["applied"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let mut game_results = Vec::new();
    for path in games {
        let exe = path.rsplit('\\').next().unwrap_or(path);
        let ifeo = !catalog::anti_cheat(exe);
        let ops = catalog::game_ops(path, dscp, ifeo);
        match engine.apply_custom(&format!("game:{path}"), &ops, "none") {
            Ok(true) => {
                newly.push(format!("game:{path}"));
                game_results.push(json!({ "path": path, "applied": true, "antiCheat": !ifeo }));
            }
            Ok(false) => game_results.push(json!({ "path": path, "applied": false, "antiCheat": !ifeo })),
            Err(error) => game_results.push(json!({ "path": path, "applied": false, "error": error })),
        }
    }
    // Fusionar con lo que el perfil ya recordaba (re-aplicar no pierde
    // lo aplicado la primera vez).
    let key = format!("profile:{id}");
    let mut remembered: Vec<String> = engine
        .recall(&key)
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    for item in newly {
        if !remembered.contains(&item) {
            remembered.push(item);
        }
    }
    engine.remember(&key, Some(&json!(remembered).to_string()));
    result["profile"] = json!(id);
    result["games"] = json!(game_results);
    result["remembered"] = json!(remembered);
    result
}

/// Restaura un perfil por su historial: solo lo que el perfil aplicó.
pub fn restore_profile(engine: &engine::Engine, id: &str) -> Value {
    let key = format!("profile:{id}");
    let remembered: Vec<String> = engine
        .recall(&key)
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut restored = Vec::new();
    let mut failed = Vec::new();
    for item in remembered.iter().rev() {
        match engine.restore(item) {
            Ok(_) => restored.push(item.clone()),
            Err(error) => failed.push(json!({ "id": item, "error": error })),
        }
    }
    if failed.is_empty() {
        engine.remember(&key, None);
    }
    json!({ "profile": id, "restored": restored, "failed": failed })
}

/// Análisis del PC sin elevar: gather + advise puros, guardado en
/// engine_memory (`pc_profile`) marcando si es el primero o si el
/// hardware cambió. `boostFreeMb` es solo recomendación mostrada: nunca
/// autoactiva la purga de standby.
pub fn analyze(dir: &Path) -> Res<Value> {
    let db = store::open(dir)?;
    let engine = engine::Engine::new(db);
    let specs = advisor::gather();
    let analysis = advisor::advise(&specs);
    let mut out = advisor::analysis_json(&specs, &analysis);
    let previous: Option<Value> = engine
        .recall("pc_profile")
        .and_then(|t| serde_json::from_str(&t).ok());
    let first = previous.is_none();
    let changed = previous
        .as_ref()
        .map(|p| p["fingerprint"].as_str() != Some(analysis.fingerprint.as_str()))
        .unwrap_or(false);
    out["first"] = json!(first);
    out["changed"] = json!(changed);
    out["at"] = json!(store::now_iso());
    engine.remember("pc_profile", Some(&out.to_string()));
    Ok(out)
}

/// Preferencias de Rendimiento guardadas en engine_memory. DSCP por
/// juego apagado por defecto (opt-in).
pub fn prefs(engine: &engine::Engine) -> Value {
    json!({
        "gameDscp": engine.recall("pref:game-dscp").as_deref() == Some("1"),
    })
}

pub fn set_pref(dir: &Path, name: &str, value: bool) -> Res<Value> {
    let db = store::open(dir)?;
    let engine = engine::Engine::new(db);
    match name {
        "gameDscp" => engine.remember("pref:game-dscp", Some(if value { "1" } else { "0" })),
        _ => return Err("unknown-pref".into()),
    }
    Ok(prefs(&engine))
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
    out["fps"] = fps::read_state(dir);
    out["prefs"] = prefs(&engine);
    out["pc_profile"] = engine
        .recall("pc_profile")
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .unwrap_or(Value::Null);
    let library = games::list(&db);
    out["games"] = json!(library
        .iter()
        .map(|g| {
            let exe = g.path.rsplit('\\').next().unwrap_or(&g.path);
            json!({
                "path": g.path, "name": g.name,
                "antiCheat": catalog::anti_cheat(exe),
                "optimized": engine.is_applied(&format!("game:{}", g.path)),
                "profile": profiles::PROFILES.iter()
                    .find(|p| p.kind == "game" && profiles::matches_game(p, &g.path))
                    .map(|p| p.id),
            })
        })
        .collect::<Vec<_>>());
    let suggested = out["pc_profile"]["profile"].as_str().map(String::from);
    out["profiles"] = json!(profiles::PROFILES
        .iter()
        .map(|p| {
            let remembered: Vec<String> = engine
                .recall(&format!("profile:{}", p.id))
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default();
            let applied_ids: Vec<&str> = p
                .tweaks
                .iter()
                .copied()
                .filter(|t| engine.is_applied(t))
                .collect();
            json!({
                "id": p.id, "kind": p.kind, "name": p.name,
                "es": p.es, "en": p.en,
                "whyEs": p.why_es, "whyEn": p.why_en,
                "tweaks": p.tweaks, "optional": p.optional,
                "gated": p.tweaks.iter().chain(p.optional.iter())
                    .filter(|t| catalog::is_gated(t)).collect::<Vec<_>>(),
                "effects": profiles::effects_of(p.tweaks),
                "advice": p.advice.iter().map(|a| json!({ "es": a.es, "en": a.en, "source": a.source })).collect::<Vec<_>>(),
                "applied": !remembered.is_empty(),
                "appliedIds": applied_ids,
                "remembered": remembered,
                "suggested": suggested.as_deref() == Some(p.id),
                "antiCheat": p.exes.iter().any(|e| catalog::anti_cheat(e)),
                "games": library.iter()
                    .filter(|g| p.kind == "game" && profiles::matches_game(p, &g.path))
                    .map(|g| g.path.clone()).collect::<Vec<_>>(),
            })
        })
        .collect::<Vec<_>>());
    out["cleaner_history"] = cleaner::Cleaner::new(db).scan()["history"].clone();
    Ok(out)
}

/// 0.7.4 debloat: estado de la lista curada (lectura, sin elevar;
/// la desinstalación va por el helper).
pub fn debloat_status(dir: &Path) -> Res<Value> {
    let db = store::open(dir)?;
    let engine = engine::Engine::new(db);
    Ok(debloat::status(&engine))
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
    fn restore_point_reason_is_classified_honestly() {
        // Protección apagada en el registro: manda sobre lo demás.
        assert_eq!(classify_restore_point(&json!({ "disableSr": 1, "lastAgeMinutes": 5.0 }), ""), "protection-off");
        assert_eq!(classify_restore_point(&json!({}), "System Restore is disabled on this drive"), "protection-off");
        // Último punto dentro de la ventana de frecuencia (defecto 24 h).
        assert_eq!(classify_restore_point(&json!({ "lastAgeMinutes": 60.0 }), "whatever"), "frequency");
        // Frecuencia personalizada: 0 = sin límite, no es el motivo.
        assert_eq!(classify_restore_point(&json!({ "frequencyMinutes": 0, "lastAgeMinutes": 5.0 }), "whatever"), "unknown");
        // Punto viejo: no es frecuencia.
        assert_eq!(classify_restore_point(&json!({ "lastAgeMinutes": 5000.0 }), "whatever"), "unknown");
        // Servicio deshabilitado (0.5.5): texto exacto de la PC de Tony.
        assert_eq!(classify_restore_point(&json!({}),
            "Este comando no se puede ejecutar debido al siguiente error: no se puede iniciar el servicio porque está deshabilitado o no tiene dispositivos habilitados asociados a él."),
            "service-disabled");
        assert_eq!(classify_restore_point(&json!({}),
            "The service cannot be started, either because it is disabled or because it has no enabled devices associated with it. (0x80070422)"),
            "service-disabled");
        assert_eq!(classify_restore_point(&json!({ "startType": "Disabled" }), ""), "service-disabled");
        assert_eq!(classify_restore_point(&json!({ "vssStartType": "Disabled" }), ""), "service-disabled");
        // Protección apagada no se confunde con servicio deshabilitado.
        assert_eq!(classify_restore_point(&json!({}), "System Restore is disabled on this drive"), "protection-off");
        // Sin datos: desconocido, nunca inventado.
        assert_eq!(classify_restore_point(&json!({}), "powershell.exe exited with 1"), "unknown");
    }

    #[test]
    fn helper_rejects_anything_outside_the_closed_list() {
        assert!(parse_helper_request(&json!({ "command": "apply-tweaks", "ids": ["game-mode"] })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "apply-tweaks", "ids": ["rm-rf"] })).is_err());
        // 0.8.6 RAM: ids del catálogo sí, inventados no (lista cerrada).
        assert!(parse_helper_request(&json!({ "command": "apply-tweaks", "ids": ["sql-server-manual", "powertoys-inicio-off"] })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "apply-tweaks", "ids": ["sql-server-manual", "windefend-off"] })).is_err());
        assert!(parse_helper_request(&json!({ "command": "restore-tweak", "id": "nvidia-app-manual" })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "shell", "cmd": "calc" })).is_err());
        assert!(parse_helper_request(&json!({ "command": "clean", "ids": ["C:\\\\Windows"] })).is_err());
        assert!(parse_helper_request(&json!({ "command": "apply-dns", "resolver": "evil" })).is_err());
        assert!(parse_helper_request(&json!({ "command": "boost", "target": { "kind": "exe", "path": "C:\\\\juego.bat" } })).is_err());
        assert!(parse_helper_request(&json!({ "command": "boost", "target": { "kind": "pid", "pid": 1234 }, "options": {} })).is_ok());
    }

    #[test]
    fn helper_validates_profiles_and_fps() {
        assert!(parse_helper_request(&json!({ "command": "apply-profile", "id": "seguro", "extra": ["menu-delay"], "games": [] })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "apply-profile", "id": "inventado" })).is_err());
        // Extra fuera de optional del perfil: rechazado entero.
        assert!(parse_helper_request(&json!({ "command": "apply-profile", "id": "seguro", "extra": ["sysmain"] })).is_err());
        // Juego que no pertenece al perfil: rechazado.
        assert!(parse_helper_request(&json!({ "command": "apply-profile", "id": "valorant", "games": ["C:\\G\\cs2.exe"] })).is_err());
        assert!(parse_helper_request(&json!({ "command": "apply-profile", "id": "valorant", "games": ["C:\\Riot\\VALORANT-Win64-Shipping.exe"] })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "apply-profile", "id": "seguro", "games": ["C:\\G\\juego.bat"] })).is_err());
        assert!(parse_helper_request(&json!({ "command": "restore-profile", "id": "portatil" })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "restore-point" })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "restore-point-fix" })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "fps-session" })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "fps-measure", "pid": 42, "seconds": 30 })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "fps-measure", "pid": 42, "seconds": 5 })).is_err());
        assert!(parse_helper_request(&json!({ "command": "fps-measure", "pid": 0, "seconds": 30 })).is_err());
        assert!(parse_helper_request(&json!({ "command": "apply-game", "path": "C:\\G\\cs2.exe" })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "apply-game", "path": "C:\\G\\cs2.dll" })).is_err());
    }

    #[test]
    fn helper_validates_startup_and_kill_commands() {
        // Inicio: ámbito de la lista cerrada y enabled obligatorio.
        assert!(parse_helper_request(&json!({ "command": "startup-toggle", "id": "HKCU:Discord", "enabled": false })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "startup-toggle", "id": "all-folder:Mi App.lnk", "enabled": true })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "startup-toggle", "id": "HKCR:Discord", "enabled": false })).is_err());
        assert!(parse_helper_request(&json!({ "command": "startup-toggle", "id": "HKCU:Discord" })).is_err());
        assert!(parse_helper_request(&json!({ "command": "startup-toggle", "id": "HKCU:..\\evil", "enabled": false })).is_err());
        // Restaurar el historial de Inicio también valida el id.
        assert!(parse_helper_request(&json!({ "command": "restore-tweak", "id": "startup:HKCU:Discord" })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "restore-tweak", "id": "startup:HKCR:Discord" })).is_err());
        // Terminar: nunca críticos, nunca el helper, nunca PID del sistema.
        assert!(parse_helper_request(&json!({ "command": "kill-process", "pid": 5003, "name": "cs2.exe" })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "kill-process", "pid": 5001, "name": "novanner.exe", "confirmOwn": true })).is_ok());
        assert!(parse_helper_request(&json!({ "command": "kill-process", "pid": 900, "name": "lsass.exe" })).is_err());
        assert!(parse_helper_request(&json!({ "command": "kill-process", "pid": 5000, "name": "novanner-performance-helper.exe" })).is_err());
        assert!(parse_helper_request(&json!({ "command": "kill-process", "pid": 4, "name": "System" })).is_err());
        assert!(parse_helper_request(&json!({ "command": "kill-process", "pid": 5003, "name": "C:\\\\cs2.exe" })).is_err());
        assert!(parse_helper_request(&json!({ "command": "kill-process", "pid": 5003 })).is_err());
    }

    #[test]
    fn helper_validates_debloat_closed_list() {
        assert!(parse_helper_request(&json!({
            "command": "debloat-remove", "ids": ["copilot", "clipchamp"]
        })).is_ok());
        // Fuera de la lista curada: rechazado entero, incl. protegidos.
        assert!(parse_helper_request(&json!({
            "command": "debloat-remove", "ids": ["Microsoft.WindowsStore"]
        })).is_err());
        assert!(parse_helper_request(&json!({
            "command": "debloat-remove", "ids": ["copilot", "inventada"]
        })).is_err());
        assert!(parse_helper_request(&json!({
            "command": "debloat-remove", "ids": []
        })).is_err());
    }

    #[test]
    fn profile_without_optionals_is_a_valid_request() {
        // Regresión 0.5.1: la UI manda extra: [] sin opcionales marcados
        // y string_list lo rechazaba («invalid-request») antes del UAC,
        // así que ningún perfil se aplicaba en el caso normal.
        assert!(parse_helper_request(&json!({
            "command": "apply-profile", "id": "seguro", "extra": [], "games": []
        })).is_ok());
        assert!(parse_helper_request(&json!({
            "command": "apply-profile", "id": "portatil", "extra": [], "games": [], "dscp": false
        })).is_ok());
    }

    #[test]
    fn every_profile_and_preset_id_exists_in_the_helper_catalog() {
        // Mapeo UI ↔ helper completo: ningún id de perfil, opcional o
        // preset puede quedar fuera de la lista cerrada del catálogo.
        let known: Vec<&str> = catalog::tweaks().iter().map(|t| t.id).collect();
        for profile in profiles::PROFILES {
            for id in profile.tweaks.iter().chain(profile.optional.iter()) {
                assert!(known.contains(id), "{}: {id} no está en el catálogo", profile.id);
            }
            // Y la petición tal como la manda la UI valida entera.
            assert!(parse_helper_request(&json!({
                "command": "apply-profile", "id": profile.id,
                "extra": profile.optional, "games": []
            })).is_ok(), "{}", profile.id);
        }
        for preset in ["seguro", "equilibrado", "extremo"] {
            let ids = catalog::preset_ids(preset);
            assert!(!ids.is_empty(), "{preset} vacío");
            assert!(parse_helper_request(&json!({
                "command": "apply-tweaks", "ids": ids
            })).is_ok(), "{preset}");
        }
    }

    #[test]
    fn profile_apply_remembers_only_newly_applied_and_restores_by_history() {
        // En Linux los tweaks de registro fallan al escribir: el perfil
        // no debe recordar nada como aplicado ni fingir éxito.
        let db: store::Db = std::sync::Arc::new(std::sync::Mutex::new(
            rusqlite::Connection::open_in_memory().unwrap(),
        ));
        let engine = engine::Engine::new(db);
        let result = apply_profile(&engine, "seguro", &[], &[], false);
        assert_eq!(result["remembered"], json!([]));
        let restored = restore_profile(&engine, "seguro");
        assert_eq!(restored["failed"], json!([]));
        assert!(engine.recall("profile:seguro").is_none());
    }
}
