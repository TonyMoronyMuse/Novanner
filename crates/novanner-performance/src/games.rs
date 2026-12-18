//! Novanner by TonyMorony — Rendimiento/Gaming.
//!
//! Biblioteca de juegos del usuario, basada en Bear Performance 0.5.3,
//! de Bear Client y Saayk (MIT); ver `LICENSE-BEAR`. Añadir por ruta
//! (.exe, acceso directo .lnk o carpeta), arrastrar y soltar, o elegir
//! una app abierta. Sin lanzamiento por launcher: Novanner no abre
//! juegos, solo los optimiza.

use crate::store::Db;
use rusqlite::params;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Game {
    pub path: String,
    pub name: String,
}

fn ensure_table(db: &Db) {
    let c = db.lock().unwrap();
    let _ = c.execute_batch(
        "CREATE TABLE IF NOT EXISTS games (path TEXT PRIMARY KEY COLLATE NOCASE, name TEXT NOT NULL, added_at TEXT NOT NULL);",
    );
}

pub fn list(db: &Db) -> Vec<Game> {
    ensure_table(db);
    let c = db.lock().unwrap();
    let Ok(mut stmt) = c.prepare("SELECT path, name FROM games ORDER BY name COLLATE NOCASE") else {
        return Vec::new();
    };
    stmt.query_map([], |r| Ok(Game { path: r.get(0)?, name: r.get(1)? }))
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
}

/// True si se añadió; false si ya estaba (duplicado, sin importar mayúsculas).
pub fn add(db: &Db, path: &str, name: &str) -> bool {
    ensure_table(db);
    let c = db.lock().unwrap();
    c.execute(
        "INSERT OR IGNORE INTO games (path, name, added_at) VALUES (?1, ?2, ?3)",
        params![path, name, crate::store::now_iso()],
    )
    .map(|n| n > 0)
    .unwrap_or(false)
}

pub fn remove(db: &Db, path: &str) -> bool {
    ensure_table(db);
    let c = db.lock().unwrap();
    c.execute("DELETE FROM games WHERE path = ?1 COLLATE NOCASE", params![path])
        .map(|n| n > 0)
        .unwrap_or(false)
}

/// Ejecutables de una carpeta de juego que nunca son el juego.
fn helper_exe(name: &str) -> bool {
    [
        "unins", "crash", "report", "redist", "setup", "install", "prereq", "dxweb", "vc_",
        "vcredist", "dotnet", "easyanticheat", "battleye", "be_service", "updater", "cefprocess",
        "helper", "unitycrashhandler",
    ]
    .iter()
    .any(|w| name.contains(w))
}

/// El ejecutable más grande de la carpeta o un nivel debajo (bin\,
/// Binaries\…): el juego.
pub fn main_exe(root: &Path) -> Option<PathBuf> {
    let mut best: Option<(u64, PathBuf)> = None;
    let mut look = |dir: &Path| {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_lowercase();
            if !name.ends_with(".exe") || helper_exe(&name) {
                continue;
            }
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            if best.as_ref().is_none_or(|(b, _)| size > *b) {
                best = Some((size, p));
            }
        }
    };
    look(root);
    for e in fs::read_dir(root).into_iter().flatten().flatten() {
        if e.path().is_dir() {
            look(&e.path());
        }
    }
    best.map(|(_, p)| p)
}

/// El destino de un acceso directo (.lnk), o None si no se puede leer.
/// PowerShell COM con la ruta entrecomillada (`sys::quote`), elegida por
/// el usuario en el selector o al soltar el archivo.
pub fn resolve_lnk(path: &str) -> Option<String> {
    let script = format!(
        "ConvertTo-Json ((New-Object -ComObject WScript.Shell).CreateShortcut({}).TargetPath)",
        crate::sys::quote(path)
    );
    crate::sys::ps(&script, 20)
        .ok()?
        .as_str()
        .map(str::to_string)
        .filter(|t| !t.is_empty())
}

/// Programas que dibujan a pantalla completa sin ser juegos.
const NOT_GAMES: &[&str] = &[
    "explorer", "dwm", "applicationframehost", "searchhost", "startmenuexperiencehost",
    "shellexperiencehost", "textinputhost", "lockapp", "chrome", "msedge", "msedgewebview2",
    "firefox", "opera", "opera_gx", "brave", "vivaldi", "iexplore", "arc", "discord",
    "discordptb", "discordcanary", "slack", "teams", "ms-teams", "zoom", "skype", "whatsapp",
    "telegram", "signal", "spotify", "vlc", "mpc-hc64", "mpc-hc", "mpc-be64", "potplayermini64",
    "potplayermini", "wmplayer", "video.ui", "microsoft.media.player", "mpv", "kmplayer",
    "obs64", "obs32", "streamlabs obs", "streamlabs desktop", "xsplit.core", "nvidia share",
    "nvcontainer", "radeonsoftware", "amdrsserv", "gamebar", "gamebarftserver", "steam",
    "steamwebhelper", "epicgameslauncher", "riotclientux", "riotclientservices", "battle.net",
    "eadesktop", "origin", "ubisoftconnect", "upc", "galaxyclient", "code", "devenv", "idea64",
    "pycharm64", "rider64", "unity", "unity hub", "unrealeditor", "godot", "blender",
    "photoshop", "illustrator", "afterfx", "adobe premiere pro", "resolve", "davinci resolve",
    "figma", "notion", "obsidian", "winword", "excel", "powerpnt", "outlook", "acrobat",
    "acrord32", "mspaint", "photos", "snippingtool", "taskmgr", "mmc", "cmd", "powershell",
    "pwsh", "windowsterminal", "conhost", "novanner", "novanner-settings",
    "novanner-performance-helper",
];

fn stem(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path).to_lowercase();
    file.strip_suffix(".exe").unwrap_or(&file).to_string()
}

/// Programas que nunca son juegos: apps normales, launchers y todo lo
/// que vive dentro de la carpeta de Windows.
pub fn never_a_game(path: &str) -> bool {
    let windir = std::env::var("WINDIR")
        .unwrap_or_else(|_| "C:\\Windows".into())
        .to_lowercase();
    NOT_GAMES.contains(&stem(path).as_str())
        || path.to_lowercase().starts_with(&format!("{windir}\\"))
}

/// Añade un juego por ruta: un .exe, un acceso directo a uno, o una
/// carpeta de juego (su programa principal). Estado para la página:
/// added, duplicate, not-exe, missing o no-exe-in-folder.
pub fn add_path(db: &Db, raw: &str) -> Value {
    let mut path = raw.trim().trim_matches('"').to_string();
    #[cfg(windows)]
    {
        path = path.replace('/', "\\");
    }
    if path.to_lowercase().ends_with(".lnk") {
        match resolve_lnk(&path) {
            Some(target) => path = target,
            None => return json!({ "status": "missing", "path": raw }),
        }
    }
    let as_path = Path::new(&path);
    if as_path.is_dir() {
        match main_exe(as_path) {
            Some(exe) => path = exe.to_string_lossy().into_owned(),
            None => return json!({ "status": "no-exe-in-folder", "path": path }),
        }
    }
    if !path.to_lowercase().ends_with(".exe") {
        return json!({ "status": "not-exe", "path": path });
    }
    let file = Path::new(&path);
    if !file.is_file() {
        return json!({ "status": "missing", "path": path });
    }
    let name = file
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if add(db, &path, &name) {
        json!({ "status": "added", "path": path, "name": name })
    } else {
        json!({ "status": "duplicate", "path": path, "name": name })
    }
}

/// Programas abiertos ahora que podrían ser juegos («elegir una app
/// abierta»), con si ya están en la biblioteca.
pub fn running_apps(db: &Db) -> Value {
    let listed: Vec<String> = list(db).into_iter().map(|g| g.path.to_lowercase()).collect();
    let own = std::process::id();
    let mut seen = std::collections::HashSet::new();
    let rows: Vec<Value> = crate::native::app_windows()
        .into_iter()
        .filter(|(pid, _)| *pid != own)
        .filter_map(|(pid, title)| {
            let path = crate::native::process_path(pid)?;
            if never_a_game(&path) || !seen.insert(path.to_lowercase()) {
                return None;
            }
            let name = path
                .rsplit('\\')
                .next()
                .unwrap_or(&path)
                .trim_end_matches(".exe")
                .trim_end_matches(".EXE")
                .to_string();
            Some(json!({
                "pid": pid, "name": name,
                "title": title.chars().take(60).collect::<String>(),
                "path": path, "listed": listed.contains(&path.to_lowercase()),
            }))
        })
        .collect();
    Value::Array(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> Db {
        std::sync::Arc::new(std::sync::Mutex::new(
            rusqlite::Connection::open_in_memory().unwrap(),
        ))
    }

    #[test]
    fn library_adds_once_and_removes() {
        let db = test_db();
        assert!(add(&db, "C:\\G\\cs2.exe", "cs2"));
        assert!(!add(&db, "c:\\g\\CS2.EXE", "cs2"));
        assert_eq!(list(&db).len(), 1);
        assert!(remove(&db, "C:\\G\\cs2.exe"));
        assert!(list(&db).is_empty());
    }

    #[test]
    fn add_path_validates() {
        let db = test_db();
        assert_eq!(add_path(&db, "C:\\G\\readme.txt")["status"], "not-exe");
        assert_eq!(add_path(&db, "C:\\G\\no-existe.exe")["status"], "missing");
        let dir = std::env::temp_dir().join(format!("novanner-games-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        assert_eq!(
            add_path(&db, &dir.to_string_lossy())["status"],
            "no-exe-in-folder"
        );
        let exe = dir.join("juego.exe");
        fs::write(&exe, b"MZ").unwrap();
        fs::write(dir.join("setup.exe"), b"MZ").unwrap();
        let added = add_path(&db, &dir.to_string_lossy());
        assert_eq!(added["status"], "added");
        assert_eq!(add_path(&db, &exe.to_string_lossy())["status"], "duplicate");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn never_a_game_covers_browsers_and_windows() {
        assert!(never_a_game("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"));
        assert!(never_a_game("C:\\Windows\\System32\\notepad.exe"));
        assert!(!never_a_game("D:\\Juegos\\cs2.exe"));
    }
}
