//! Novanner by TonyMorony — Rendimiento/Gaming.
//!
//! Limpieza de disco basada en Bear Performance, de Bear Client y Saayk
//! (MIT); ver `LICENSE-BEAR`. Vacía carpetas, nunca las carpetas mismas;
//! salta archivos en uso y enlaces/junctions. Es IRREVERSIBLE: la UI
//! escanea primero, el usuario marca categorías y confirma explícito.
/// Papelera y caché de shaders nunca van marcados por defecto.

use crate::store::{now_iso, Db};
use crate::sys;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const HOUR: Duration = Duration::from_secs(3600);

pub struct Place {
    pub id: &'static str,
    pub risk: &'static str,
    pub keep_recent: bool,
    pub recycle: bool,
    pub paths: Vec<PathBuf>,
    /// (base, profile-folder matcher, subfolders) for browser profiles.
    pub globs: Vec<(PathBuf, fn(&str) -> bool, Vec<&'static str>)>,
    pub es: [&'static str; 2],
    pub en: [&'static str; 2],
}

fn env(name: &str, fallback: &str) -> PathBuf {
    PathBuf::from(std::env::var(name).unwrap_or_else(|_| fallback.into()))
}

fn chromium_profile(name: &str) -> bool {
    name == "Default" || name.strip_prefix("Profile ").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

pub fn places() -> Vec<Place> {
    let local = env("LOCALAPPDATA", "");
    let windows = env("SystemRoot", "C:\\Windows");
    let program_data = env("ProgramData", "C:\\ProgramData");
    let temp = std::env::var("TEMP").ok().map(PathBuf::from);
    let mut browser_globs: Vec<(PathBuf, fn(&str) -> bool, Vec<&'static str>)> = ["Google\\Chrome", "Microsoft\\Edge", "BraveSoftware\\Brave-Browser", "Vivaldi"]
        .iter()
        .map(|b| (local.join(b).join("User Data"), chromium_profile as fn(&str) -> bool, vec!["Cache\\Cache_Data", "Code Cache", "GPUCache"]))
        .collect();
    browser_globs.push((local.join("Mozilla\\Firefox\\Profiles"), |_| true, vec!["cache2"]));
    vec![
        Place { id: "user-temp", risk: "safe", keep_recent: true, recycle: false, paths: temp.into_iter().collect(), globs: vec![],
            es: ["Temporales de tu usuario", "Archivos que los programas dejan en %TEMP%."], en: ["Your temporary files", "Files programs leave in %TEMP%."] },
        Place { id: "windows-temp", risk: "safe", keep_recent: true, recycle: false, paths: vec![windows.join("Temp")], globs: vec![],
            es: ["Temporales de Windows", "Restos de instalaciones y actualizaciones en Windows\\Temp."], en: ["Windows temporary files", "Installer and update leftovers in Windows\\Temp."] },
        Place { id: "recycle", risk: "safe", keep_recent: false, recycle: true, paths: vec![], globs: vec![],
            es: ["Papelera de reciclaje", "Vacía la papelera. Lo que hay en ella ya no se podrá recuperar."], en: ["Recycle Bin", "Empties the Recycle Bin. Its contents cannot be recovered afterwards."] },
        Place { id: "crash-dumps", risk: "safe", keep_recent: false, recycle: false,
            paths: vec![local.join("CrashDumps"), windows.join("Minidump"), program_data.join("Microsoft\\Windows\\WER\\ReportArchive"), program_data.join("Microsoft\\Windows\\WER\\ReportQueue"), local.join("Microsoft\\Windows\\WER\\ReportArchive")], globs: vec![],
            es: ["Volcados y reportes de errores", "Informes de cuelgues que Windows ya envió o no va a usar."], en: ["Crash dumps and error reports", "Crash reports Windows already sent or will not use."] },
        Place { id: "update-cache", risk: "safe", keep_recent: false, recycle: false, paths: vec![windows.join("SoftwareDistribution\\Download")], globs: vec![],
            es: ["Descargas de Windows Update", "Instaladores de actualizaciones ya aplicadas. Windows vuelve a bajar lo que necesite."], en: ["Windows Update downloads", "Installers of updates already applied. Windows downloads again whatever it needs."] },
        Place { id: "browser-cache", risk: "safe", keep_recent: false, recycle: false, paths: vec![], globs: browser_globs,
            es: ["Caché de navegadores", "Chrome, Edge, Brave, Vivaldi y Firefox. No borra contraseñas, historial ni sesiones."], en: ["Browser cache", "Chrome, Edge, Brave, Vivaldi and Firefox. Passwords, history and sessions stay."] },
        Place { id: "shader-cache", risk: "advanced", keep_recent: false, recycle: false,
            paths: ["D3DSCache", "NVIDIA\\DXCache", "NVIDIA\\GLCache", "AMD\\DxCache", "AMD\\DxcCache", "AMD\\VkCache", "Intel\\ShaderCache"].iter().map(|p| local.join(p)).collect(), globs: vec![],
            es: ["Caché de shaders de la GPU", "Úsalo tras actualizar drivers o si un juego da errores gráficos. Los juegos recompilan sus shaders la próxima vez (las primeras partidas pueden tironear)."],
            en: ["GPU shader cache", "Use it after a driver update or graphics glitches. Games rebuild their shaders next time (the first matches may stutter)."] },
    ]
}

fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        // Symlinks and junctions are reparse points (FILE_ATTRIBUTE_REPARSE_POINT = 0x400).
        use std::os::windows::fs::MetadataExt;
        meta.file_type().is_symlink() || meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

/// (bytes, files) under a folder; links are not followed; stops after `budget` entries.
fn measure(path: &Path, budget: &mut u32) -> (u64, u64) {
    let (mut bytes, mut files) = (0, 0);
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            if *budget == 0 {
                return (bytes, files);
            }
            *budget -= 1;
            let Ok(meta) = entry.path().symlink_metadata() else { continue };
            if is_link(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                bytes += meta.len();
                files += 1;
            }
        }
    }
    (bytes, files)
}

/// Deletes what a folder holds (not the folder). With keep_recent, anything changed in the last hour
/// stays, also inside older subfolders (the Electron version deleted those whole).
fn empty(path: &Path, keep_recent: bool) {
    let Ok(entries) = fs::read_dir(path) else { return };
    let cutoff = SystemTime::now() - HOUR;
    for entry in entries.flatten() {
        let full = entry.path();
        let Ok(meta) = full.symlink_metadata() else { continue };
        if is_link(&meta) {
            continue;
        }
        if meta.is_dir() {
            if keep_recent {
                empty(&full, true);
                let _ = fs::remove_dir(&full); // only succeeds when nothing recent was left
            } else if fs::remove_dir_all(&full).is_err() {
                empty(&full, false);
            }
        } else {
            let recent = meta.modified().map(|m| m > cutoff).unwrap_or(false);
            if !(keep_recent && recent) {
                let _ = fs::remove_file(&full);
            }
        }
    }
}

fn expand(place: &Place) -> Vec<PathBuf> {
    let mut out = place.paths.clone();
    for (base, matcher, subs) in &place.globs {
        let Ok(entries) = fs::read_dir(base) else { continue };
        for entry in entries.flatten() {
            if entry.path().is_dir() && matcher(&entry.file_name().to_string_lossy()) {
                out.extend(subs.iter().map(|s| entry.path().join(s)));
            }
        }
    }
    out
}

fn recycle_size() -> (u64, u64) {
    let reading = sys::ps("$s=0; $n=0; foreach ($i in (New-Object -ComObject Shell.Application).NameSpace(10).Items()) { $s += [long]$i.ExtendedProperty('Size'); $n++ }; ConvertTo-Json -Compress @{ bytes = $s; files = $n }", 60);
    match reading {
        Ok(v) => (v["bytes"].as_u64().unwrap_or(0), v["files"].as_u64().unwrap_or(0)),
        Err(_) => (0, 0),
    }
}

fn measure_place(place: &Place) -> (u64, u64) {
    if place.recycle {
        return recycle_size();
    }
    let mut budget = 200_000;
    expand(place).iter().filter(|p| p.exists()).fold((0, 0), |(b, f), p| {
        let (b2, f2) = measure(p, &mut budget);
        (b + b2, f + f2)
    })
}

pub struct Cleaner {
    db: Db,
}

impl Cleaner {
    pub fn new(db: Db) -> Self {
        db.lock()
            .unwrap()
            .execute_batch("CREATE TABLE IF NOT EXISTS cleanup_runs (id INTEGER PRIMARY KEY, created TEXT NOT NULL, bytes INTEGER NOT NULL, categories TEXT NOT NULL, automatic INTEGER NOT NULL DEFAULT 0)")
            .expect("cleanup table");
        Cleaner { db }
    }

    pub fn is_place(id: &str) -> bool {
        places().iter().any(|p| p.id == id)
    }

    fn history(&self) -> Vec<Value> {
        let c = self.db.lock().unwrap();
        let mut stmt = c.prepare("SELECT id, created, bytes, categories, automatic FROM cleanup_runs ORDER BY id DESC LIMIT 15").unwrap();
        stmt.query_map([], |r| {
            Ok(json!({ "id": r.get::<_, i64>(0)?, "created": r.get::<_, String>(1)?, "bytes": r.get::<_, i64>(2)?,
                "categories": serde_json::from_str::<Value>(&r.get::<_, String>(3)?).unwrap_or(json!([])), "automatic": r.get::<_, i64>(4)? == 1 }))
        })
        .unwrap()
        .flatten()
        .collect()
    }

    pub fn last_automatic(&self) -> Option<String> {
        let c = self.db.lock().unwrap();
        c.query_row("SELECT created FROM cleanup_runs WHERE automatic = 1 ORDER BY id DESC LIMIT 1", [], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn scan(&self) -> Value {
        let all = places();
        let sizes: Vec<(u64, u64)> = std::thread::scope(|s| {
            let handles: Vec<_> = all.iter().map(|p| s.spawn(move || measure_place(p))).collect();
            handles.into_iter().map(|h| h.join().unwrap_or((0, 0))).collect()
        });
        let categories: Vec<Value> = all
            .iter()
            .zip(sizes)
            .map(|(p, (bytes, files))| json!({ "id": p.id, "risk": p.risk, "es": p.es, "en": p.en, "bytes": bytes, "files": files,
                "default_selected": p.risk == "safe" && p.id != "recycle" && p.id != "shader-cache" }))
            .collect();
        json!({ "categories": categories, "history": self.history() })
    }

    pub fn clean(&self, ids: &[String], automatic: bool) -> Value {
        let mut freed = 0u64;
        let mut done = Vec::new();
        for place in places().iter().filter(|p| ids.iter().any(|i| i == p.id)) {
            let (before, _) = measure_place(place);
            let mut error: Option<String> = None;
            if place.recycle {
                if let Err(e) = sys::ps("Clear-RecycleBin -Force -ErrorAction Stop; ConvertTo-Json $true", 60) {
                    error = Some(e);
                }
            } else {
                // Windows Update keeps its downloads open while it runs: pause it (and BITS) first.
                let paused = if place.id == "update-cache" { crate::boost::pause_listed(&["wuauserv", "BITS"]) } else { Vec::new() };
                for path in expand(place).iter().filter(|p| p.exists()) {
                    empty(path, place.keep_recent);
                }
                crate::boost::resume_listed(&paused);
            }
            let (after, _) = measure_place(place);
            let bytes = before.saturating_sub(after);
            freed += bytes;
            if error.is_none() && after > 0 && before > 0 && bytes == 0 {
                error = Some("no se pudo borrar (archivos en uso o sin permiso)".into());
            }
            done.push(json!({ "id": place.id, "bytes": bytes, "left": after, "error": error }));
        }
        let categories: Vec<&Value> = done.iter().map(|d| &d["id"]).collect();
        let _ = self.db.lock().unwrap().execute(
            "INSERT INTO cleanup_runs (created, bytes, categories, automatic) VALUES (?1, ?2, ?3, ?4)",
            params![now_iso(), freed as i64, serde_json::to_string(&categories).unwrap(), automatic as i64],
        );
        json!({ "freed": freed, "done": done, "history": self.history() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_recent_spares_new_files_inside_old_folders() {
        let root = std::env::temp_dir().join(format!("bear-clean-test-{}", std::process::id()));
        let inner = root.join("old-folder");
        fs::create_dir_all(&inner).unwrap();
        fs::write(inner.join("new.txt"), b"x").unwrap();
        fs::write(root.join("new-top.txt"), b"x").unwrap();
        empty(&root, true);
        assert!(inner.join("new.txt").exists());
        assert!(root.join("new-top.txt").exists());
        empty(&root, false);
        assert!(!inner.exists() && !root.join("new-top.txt").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
