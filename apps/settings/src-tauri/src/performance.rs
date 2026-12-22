//! Rendimiento / Gaming en Configuración: lectura sin administrador y
//! operaciones elevadas solo a través del helper con lista cerrada
//! (`novanner-performance-helper.exe`, UAC bajo demanda).

use novanner_performance::{boost, fps, games, native, network, panels, parse_helper_request, store};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

fn dir() -> std::path::PathBuf {
    store::performance_dir()
}

#[tauri::command]
pub async fn performance_status() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| novanner_performance::status(&dir()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn performance_clean_scan() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| novanner_performance::clean_scan(&dir()))
        .await
        .map_err(|e| e.to_string())?
}

/// 0.7.4 debloat: apps preinstaladas de la lista curada y si están
/// instaladas (lectura sin elevar; desinstalar va por el helper).
#[tauri::command]
pub async fn performance_debloat_status() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| novanner_performance::debloat_status(&dir()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn performance_processes() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| Ok(novanner_performance::process_list()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn performance_boost_state() -> Value {
    boost::read_state(&dir())
}

#[tauri::command]
pub fn performance_boost_stop() -> Result<(), String> {
    let d = dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    std::fs::write(boost::stop_path(&d), "stop").map_err(|e| e.to_string())
}

/// Envía un comando de la lista cerrada al helper elevado y espera su JSON.
/// La validación se hace aquí y otra vez dentro del helper.
#[tauri::command]
pub async fn performance_helper(request: Value) -> Result<Value, String> {
    parse_helper_request(&request)?;
    tauri::async_runtime::spawn_blocking(move || run_helper(request))
        .await
        .map_err(|e| e.to_string())?
}

fn run_helper(request: Value) -> Result<Value, String> {
    let helper = novanner_performance::helper_path()
        .ok_or("No se encontró novanner-performance-helper.exe junto a Configuración.")?;
    let ipc = dir().join("ipc");
    std::fs::create_dir_all(&ipc).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let req_path = ipc.join(format!("req-{stamp}.json"));
    let res_path = ipc.join(format!("res-{stamp}.json"));
    std::fs::write(&req_path, request.to_string()).map_err(|e| e.to_string())?;
    let params = format!("--request \"{}\" --response \"{}\"", req_path.display(), res_path.display());
    store::diag_log(&format!(
        "gaming: pidiendo UAC para el helper ({})",
        request["command"].as_str().unwrap_or("?")
    ));
    if !native::run_elevated(&helper.to_string_lossy(), &params) {
        store::diag_log("gaming: UAC cancelado o elevación rechazada; no se aplicó nada");
        let _ = std::fs::remove_file(&req_path);
        return Err("UAC cancelado o Windows rechazó elevar el helper. No se aplicó nada.".into());
    }
    store::diag_log("gaming: helper elevado lanzado, esperando respuesta");
    // La limpieza y el punto de restauración pueden tardar; el boost
    // responde "started" de inmediato y sigue en segundo plano.
    let deadline = Instant::now() + Duration::from_secs(600);
    loop {
        if let Ok(text) = std::fs::read_to_string(&res_path) {
            let _ = std::fs::remove_file(&req_path);
            let _ = std::fs::remove_file(&res_path);
            let value: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            return if value["ok"].as_bool() == Some(true) {
                Ok(value["result"].clone())
            } else {
                Err(value["error"].as_str().unwrap_or("error del helper").to_string())
            };
        }
        if Instant::now() > deadline {
            return Err("El helper no respondió a tiempo. Revisa el historial antes de reintentar.".into());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Análisis del PC (sin elevar): gather + advise, guardado en
/// engine_memory con marca first/changed.
#[tauri::command]
pub async fn performance_analyze() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| novanner_performance::analyze(&dir()))
        .await
        .map_err(|e| e.to_string())?
}

/// Añade juegos por ruta (.exe/.lnk/carpeta), máx. 20 (drag & drop).
#[tauri::command]
pub async fn performance_games_add(paths: Vec<String>) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = store::open(&dir())?;
        let results: Vec<Value> = paths
            .iter()
            .take(20)
            .map(|p| games::add_path(&db, p))
            .collect();
        Ok(json!({ "results": results }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn performance_game_remove(path: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = store::open(&dir())?;
        Ok(json!({ "removed": games::remove(&db, &path) }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Apps abiertas que podrían ser juegos («elegir una app abierta»).
#[tauri::command]
pub async fn performance_running_apps() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let db = store::open(&dir())?;
        Ok(games::running_apps(&db))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Preferencia guardada (gameDscp, apagada por defecto).
#[tauri::command]
pub fn performance_set_pref(name: String, value: bool) -> Result<Value, String> {
    novanner_performance::set_pref(&dir(), &name, value)
}

/// Para la sesión FPS del helper (archivo fps-stop) y renueva su uso.
#[tauri::command]
pub fn performance_fps_stop() -> Result<(), String> {
    let d = dir();
    std::fs::create_dir_all(d.join("ipc")).map_err(|e| e.to_string())?;
    std::fs::write(fps::stop_path(&d), "stop").map_err(|e| e.to_string())
}

#[tauri::command]
pub fn performance_fps_touch() -> Result<(), String> {
    let d = dir();
    std::fs::create_dir_all(d.join("ipc")).map_err(|e| e.to_string())?;
    std::fs::write(fps::touch_path(&d), "touch").map_err(|e| e.to_string())
}

/// Subpestañas Bear de solo lectura (Memoria/Inicio/Procesos/Mi PC/Red):
/// lista cerrada de paneles en el crate; la UI solo pide el visible.
#[tauri::command]
pub async fn performance_panel(kind: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || panels::snapshot(&kind))
        .await
        .map_err(|e| e.to_string())?
}

/// Ping solo al pulsar, a un host de la lista cerrada del crate
/// (router / 1.1.1.1 / 8.8.8.8), anunciado en el botón antes.
#[tauri::command]
pub async fn performance_ping(target: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || network::ping(&target))
        .await
        .map_err(|e| e.to_string())?
}

pub fn _unused() -> Value {
    json!(null)
}
