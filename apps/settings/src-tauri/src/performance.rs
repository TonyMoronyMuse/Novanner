//! Rendimiento / Gaming en Configuración: lectura sin administrador y
//! operaciones elevadas solo a través del helper con lista cerrada
//! (`novanner-performance-helper.exe`, UAC bajo demanda).

use novanner_performance::{boost, native, parse_helper_request, store};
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
    if !native::run_elevated(&helper.to_string_lossy(), &params) {
        let _ = std::fs::remove_file(&req_path);
        return Err("UAC cancelado o Windows rechazó elevar el helper. No se aplicó nada.".into());
    }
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

pub fn _unused() -> Value {
    json!(null)
}
