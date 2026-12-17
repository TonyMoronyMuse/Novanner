//! Novanner by TonyMorony — Rendimiento/Gaming.
//!
//! Game Boost basado en Bear Performance, de Bear Client y Saayk (MIT);
//! ver `LICENSE-BEAR`. Diferencias: el juego lo elige el usuario (proceso
//! en ejecución o ejecutable), corre en el helper elevado y al desactivar
//! o cerrar el juego se restaura TODO, incluida la prioridad del juego
//! (el hueco de Bear). Sin inyección en el juego: solo prioridad, timer,
//! plan de energía, servicios pausados y purga standby opcional.

use crate::engine::Engine;
use crate::native::{self, PRIORITY_BELOW_NORMAL, PRIORITY_HIGH, PRIORITY_NORMAL};
use crate::sys::power;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const BACKGROUND: &[&str] = &[
    "chrome", "msedge", "firefox", "opera", "opera_gx", "brave", "onedrive", "dropbox", "teams", "ms-teams", "epicgameslauncher",
    "steamwebhelper", "eadesktop", "widgets", "widgetservice", "phoneexperiencehost", "searchapp", "searchhost", "yourphone",
    "googledrivefs", "adobecollabsync", "ccxprocess", "creative cloud", "skype", "whatsapp", "telegram", "spotify",
];

/// Servicios que leen disco/red en segundo plano; se pausan solo si el
/// usuario lo activa (por defecto no).
pub const PAUSABLE: &[&str] = &["WSearch", "wuauserv", "BITS", "DoSvc"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoostOptions {
    pub priority: bool,
    pub lower_background: bool,
    pub timer: bool,
    /// Purga standby: por defecto APAGADO (con 32 GB es contraproducente).
    pub standby: bool,
    pub plan: bool,
    /// Pausar servicios: por defecto APAGADO.
    pub services: bool,
}

impl Default for BoostOptions {
    fn default() -> Self {
        BoostOptions { priority: true, lower_background: true, timer: true, standby: false, plan: true, services: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum BoostTarget {
    Pid { pid: u32 },
    Exe { path: String },
}

fn sc(args: &[&str]) -> String {
    crate::sys::run(&crate::sys::system32().join("sc.exe"), args, Duration::from_secs(10)).unwrap_or_default()
}

/// Detiene los servicios en ejecución de la lista y devuelve los detenidos,
/// para volver a arrancarlos después.
pub fn pause_listed(names: &[&str]) -> Vec<String> {
    let stopped: Vec<String> = names
        .iter()
        .filter(|name| sc(&["query", name]).contains("RUNNING"))
        .filter(|name| {
            let out = sc(&["stop", name]);
            out.contains("STOP_PENDING") || out.contains("STOPPED")
        })
        .map(|n| n.to_string())
        .collect();
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until && stopped.iter().any(|n| !sc(&["query", n]).contains("STOPPED")) {
        std::thread::sleep(Duration::from_millis(250));
    }
    stopped
}

pub fn resume_listed(names: &[String]) {
    for name in names {
        sc(&["start", name]);
    }
}

fn stem(file: &str) -> String {
    let base = file.rsplit(['\\', '/']).next().unwrap_or(file);
    let lower = base.to_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

pub fn state_path(dir: &Path) -> PathBuf {
    dir.join("boost-state.json")
}

pub fn stop_path(dir: &Path) -> PathBuf {
    dir.join("boost-stop")
}

pub fn read_state(dir: &Path) -> Value {
    std::fs::read_to_string(state_path(dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({ "running": false, "session": null, "purges": 0, "last_game": null }))
}

fn write_state(dir: &Path, value: &Value) {
    let _ = std::fs::create_dir_all(dir);
    let tmp = dir.join("boost-state.json.tmp");
    if std::fs::write(&tmp, value.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, state_path(dir));
    }
}

fn begin_plan(engine: &Engine) {
    let Ok(before) = power::active() else { return };
    if engine.is_performance_plan(&before) {
        return;
    }
    let Ok((id, created)) = engine.performance_plan() else { return };
    if let Some(c) = &created {
        engine.remember("performance-plan", Some(c));
    }
    if power::activate(&id).is_ok() {
        engine.remember("boost-plan", Some(&json!({ "before": before, "after": id }).to_string()));
    }
}

fn end_plan(engine: &Engine) {
    let Some(saved) = engine.recall("boost-plan") else { return };
    if let Ok(v) = serde_json::from_str::<Value>(&saved) {
        if power::active().ok().as_deref() == v["after"].as_str() {
            if let Some(before) = v["before"].as_str() {
                let _ = power::activate(before);
            }
        }
    }
    engine.remember("boost-plan", None);
}

/// Si un boost anterior murió a mitad (crash), devuelve plan y servicios.
pub fn recover(engine: &Engine, dir: &Path) {
    end_plan(engine);
    if let Some(saved) = engine.recall("boost-services") {
        resume_listed(&serde_json::from_str::<Vec<String>>(&saved).unwrap_or_default());
        engine.remember("boost-services", None);
    }
    let state = read_state(dir);
    if state["running"].as_bool() == Some(true) {
        write_state(dir, &json!({ "running": false, "session": null, "purges": 0, "last_game": state["last_game"] }));
    }
}

struct Session {
    pid: u32,
    name: String,
    prior_priority: Option<u32>,
    timer: bool,
    paused: Vec<String>,
    last_purge: Option<Instant>,
    purges: u32,
}

/// Corre el boost hasta que el juego se cierra o aparece el archivo de
/// parada. Bloquea: lo ejecuta el helper elevado.
pub fn run_boost(engine: &Engine, dir: &Path, target: &BoostTarget, options: &BoostOptions) -> Value {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::remove_file(stop_path(dir));
    recover(engine, dir);
    let background: HashSet<&str> = BACKGROUND.iter().copied().collect();
    let mut lowered: HashMap<u32, u32> = HashMap::new();
    let mut session: Option<Session> = None;
    let mut last_game: Option<String> = None;
    write_state(dir, &json!({ "running": true, "waiting": true, "session": null, "purges": 0, "last_game": null }));

    let find_game = |procs: &[(u32, String)]| -> Option<(u32, String)> {
        match target {
            BoostTarget::Pid { pid } => procs.iter().find(|(p, _)| p == pid).cloned(),
            BoostTarget::Exe { path } => {
                let want = stem(path);
                procs.iter().find(|(_, f)| stem(f) == want).cloned()
            }
        }
    };

    loop {
        if stop_path(dir).exists() {
            break;
        }
        let procs = native::processes();
        match &mut session {
            None => {
                if let Some((pid, file)) = find_game(&procs) {
                    let name = file.strip_suffix(".exe").or_else(|| file.strip_suffix(".EXE")).unwrap_or(&file).to_string();
                    // Guardar la prioridad ANTES de tocarla: se restaura al salir.
                    let prior_priority = native::priority(pid);
                    if options.priority {
                        native::set_priority(pid, PRIORITY_HIGH);
                    }
                    if options.lower_background {
                        lower_background(&procs, &background, &mut lowered);
                    }
                    let timer = options.timer && native::timer(5000, true) != 0;
                    let paused = if options.services { pause_listed(PAUSABLE) } else { Vec::new() };
                    if !paused.is_empty() {
                        engine.remember("boost-services", Some(&json!(paused).to_string()));
                    }
                    if options.plan {
                        begin_plan(engine);
                    }
                    last_game = Some(name.clone());
                    write_state(dir, &json!({
                        "running": true, "waiting": false,
                        "session": { "game": name, "pid": pid, "since": crate::store::now_iso(), "lowered": lowered.len(), "timer": timer },
                        "purges": 0, "last_game": name,
                    }));
                    session = Some(Session { pid, name, prior_priority, timer, paused, last_purge: None, purges: 0 });
                }
            }
            Some(s) => {
                if !procs.iter().any(|(pid, _)| *pid == s.pid) {
                    break; // el juego se cerró: restaurar todo
                }
                if options.lower_background {
                    lower_background(&procs, &background, &mut lowered);
                }
                let due = s.last_purge.is_none_or(|t| t.elapsed() >= Duration::from_secs(45));
                if options.standby && due {
                    if let Some([free, standby, _]) = native::memory_lists() {
                        if standby >= 1 << 30 && free < 1024 << 20 {
                            native::purge_standby();
                            s.last_purge = Some(Instant::now());
                            s.purges += 1;
                        }
                    }
                }
            }
        }
        for _ in 0..20 {
            if stop_path(dir).exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    // Restaurar TODO: fondo, prioridad del juego, timer, servicios y plan.
    for (pid, before) in lowered.drain() {
        if native::priority(pid) == Some(PRIORITY_BELOW_NORMAL) {
            native::set_priority(pid, before);
        }
    }
    let mut purges = 0;
    if let Some(s) = session.take() {
        purges = s.purges;
        if let Some(before) = native::priority_to_restore(s.prior_priority, native::priority(s.pid), PRIORITY_HIGH) {
            native::set_priority(s.pid, before);
        }
        if s.timer {
            native::timer(5000, false);
        }
        resume_listed(&s.paused);
        if !s.paused.is_empty() {
            engine.remember("boost-services", None);
        }
        if options.plan {
            end_plan(engine);
        }
        last_game = Some(s.name);
    }
    let _ = std::fs::remove_file(stop_path(dir));
    let state = json!({ "running": false, "waiting": false, "session": null, "purges": purges, "last_game": last_game });
    write_state(dir, &state);
    state
}

fn lower_background(procs: &[(u32, String)], background: &HashSet<&str>, lowered: &mut HashMap<u32, u32>) {
    for (pid, file) in procs {
        if lowered.contains_key(pid) || !background.contains(stem(file).as_str()) {
            continue;
        }
        if native::priority(*pid) == Some(PRIORITY_NORMAL) && native::set_priority(*pid, PRIORITY_BELOW_NORMAL) {
            lowered.insert(*pid, PRIORITY_NORMAL);
        }
    }
}
