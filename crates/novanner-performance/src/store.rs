//! Novanner by TonyMorony — motor Rendimiento/Gaming.
//!
//! Basado en Bear Performance, de Bear Client y Saayk (MIT); ver
//! `LICENSE-BEAR` en este crate. Estado SQLite en
//! `%APPDATA%\Novanner\performance\performance.sqlite`.

use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub type Db = Arc<Mutex<Connection>>;

/// ISO 8601 UTC timestamp ("2026-12-17T16:30:00.000Z").
pub fn now_iso() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let (secs, millis) = (ms.div_euclid(1000), ms.rem_euclid(1000));
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

/// `%APPDATA%\Novanner\performance` (en Linux, solo para tests, un temporal).
pub fn performance_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("Novanner").join("performance");
        }
    }
    std::env::temp_dir().join("Novanner").join("performance")
}

pub fn open(dir: &Path) -> Result<Db, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let c = Connection::open(dir.join("performance.sqlite")).map_err(|e| e.to_string())?;
    c.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL;")
        .map_err(|e| e.to_string())?;
    Ok(Arc::new(Mutex::new(c)))
}

pub fn open_default() -> Result<Db, String> {
    open(&performance_dir())
}

/// Una línea en `%LOCALAPPDATA%\Novanner\novanner.log` (el mismo log del
/// shell), sin datos personales: solo ids de tweak/perfil y resultados,
/// para poder diagnosticar un «no se aplicó» sin adivinar. Best-effort:
/// si no se puede escribir, no pasa nada.
pub fn diag_log(text: &str) {
    let folder = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Novanner");
    let path = folder.join("novanner.log");
    let _ = std::fs::create_dir_all(&folder);
    if std::fs::metadata(&path).is_ok_and(|meta| meta.len() > 256 * 1024) {
        let _ = std::fs::rename(&path, folder.join("novanner.old.log"));
    }
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "{} {text}", now_iso());
    }
}
