//! Helper elevado de Novanner by TonyMorony (Rendimiento/Gaming).
//!
//! Solo acepta comandos de la lista cerrada de `novanner_performance`
//! (ids conocidos de tweak/categoría/resolutor, boost a un proceso o
//! ejecutable). Lee la petición JSON de un archivo dentro de
//! `%APPDATA%\Novanner\performance\ipc\` y escribe la respuesta JSON en
//! otro archivo de la misma carpeta. Sin consola, sin red.

use novanner_performance::{parse_helper_request, run_helper_command, store, HelperCommand};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn arg_value(args: &[String], name: &str) -> Option<PathBuf> {
    args.windows(2).find(|w| w[0] == name).map(|w| PathBuf::from(&w[1]))
}

fn inside_ipc(path: &Path, ipc: &Path) -> bool {
    let (Ok(p), Ok(base)) = (path.canonicalize(), ipc.canonicalize()) else {
        // La respuesta aún no existe: basta el padre canónico.
        let Some(parent) = path.parent() else { return false };
        let (Ok(parent), Ok(base)) = (parent.canonicalize(), ipc.canonicalize()) else {
            return false;
        };
        return parent == base;
    };
    p.parent() == Some(base.as_path())
}

fn write_response(path: &Path, value: &Value) {
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, value.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = store::performance_dir();
    let ipc = dir.join("ipc");
    let _ = std::fs::create_dir_all(&ipc);
    let (Some(request), Some(response)) = (arg_value(&args, "--request"), arg_value(&args, "--response")) else {
        std::process::exit(2);
    };
    if !inside_ipc(&request, &ipc) || !inside_ipc(&response, &ipc) {
        std::process::exit(2);
    }
    let outcome = (|| -> Result<Value, String> {
        let text = std::fs::read_to_string(&request).map_err(|e| e.to_string())?;
        let req: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let cmd = parse_helper_request(&req)?;
        if matches!(cmd, HelperCommand::Boost { .. } | HelperCommand::FpsSession) {
            // Avisar que arrancó; el boost sigue hasta que el juego se
            // cierra y la sesión FPS hasta fps-stop o 60 s sin uso.
            write_response(&response, &json!({ "ok": true, "result": { "started": true } }));
        }
        run_helper_command(&dir, &cmd)
    })();
    match outcome {
        Ok(result) => {
            // Boost ya escribió su "started"; no pisarlo al terminar.
            if !response.exists() {
                write_response(&response, &json!({ "ok": true, "result": result }));
            }
        }
        Err(error) => write_response(&response, &json!({ "ok": false, "error": error })),
    }
}
