//! Fork ft TonyMorony: installing a single web-widget plugin from a `.zip`
//! package or a folder, without updating the whole program.
//!
//! A package is a zip (or folder) with `manifest.json` at its root, or
//! inside one single root folder. The manifest is validated before anything
//! is copied, entries that would escape the plugin folder are rejected
//! (zip-slip), and installing over an existing plugin keeps its
//! `config.json` and `instancias/` (the per-card settings).

use std::{
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

use serde::Serialize;

/// What a package holds, shown to the user (with its permissions) before
/// installing it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginPackage {
    pub path: String,
    pub id: String,
    pub nombre: String,
    pub descripcion: String,
    pub version: String,
    pub autor: String,
    pub tipo: String,
    pub permisos: Vec<String>,
    /// A plugin with this id is already installed (installing updates it).
    pub existe: bool,
    pub version_instalada: String,
}

const KNOWN_PERMISSIONS: [&str; 5] = [
    "lanzar-app",
    "leer-archivo",
    "escribir-archivo",
    "abrir-url",
    // Fork ft.11: tipo "app" plugins embed an installed app's window.
    "incrustar-app",
];

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !id.starts_with('-')
        && !id.ends_with('-')
}

/// A relative path inside the package that cannot escape it.
fn safe_relative(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

struct Package {
    manifest: serde_json::Value,
    /// (relative path, bytes) for every file, manifest included.
    files: Vec<(PathBuf, Vec<u8>)>,
}

fn read_folder(root: &Path) -> Result<Package, String> {
    // The manifest at the root, or inside one single root folder.
    let base = if root.join("manifest.json").is_file() {
        root.to_path_buf()
    } else {
        let mut dirs: Vec<PathBuf> = fs::read_dir(root)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.retain(|d| d.join("manifest.json").is_file());
        if dirs.len() == 1 {
            dirs.remove(0)
        } else {
            return Err("sin-manifest".into());
        }
    };
    let mut files = Vec::new();
    let mut stack = vec![base.clone()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file() {
                let rel = path
                    .strip_prefix(&base)
                    .ok()
                    .and_then(safe_relative)
                    .ok_or("ruta-invalida")?;
                files.push((rel, fs::read(&path).map_err(|e| e.to_string())?));
            }
        }
    }
    finish(files)
}

fn read_zip(path: &Path) -> Result<Package, String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|_| "zip-invalido".to_string())?;
    let mut raw: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|_| "zip-invalido".to_string())?;
        if entry.is_dir() {
            continue;
        }
        // `enclosed_name` already refuses paths that escape; double-check.
        let Some(name) = entry.enclosed_name() else {
            return Err("ruta-invalida".into());
        };
        let Some(rel) = safe_relative(&name) else {
            return Err("ruta-invalida".into());
        };
        if entry.size() > 64 * 1024 * 1024 {
            return Err("demasiado-grande".into());
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        raw.push((rel, bytes));
    }
    // Manifest at the root, or inside one single root folder: strip it.
    if raw.iter().any(|(p, _)| p == Path::new("manifest.json")) {
        return finish(raw);
    }
    let roots: Vec<PathBuf> = raw
        .iter()
        .filter(|(p, _)| {
            p.file_name().is_some_and(|n| n == "manifest.json") && p.components().count() == 2
        })
        .filter_map(|(p, _)| p.parent().map(Path::to_path_buf))
        .collect();
    if roots.len() != 1 {
        return Err("sin-manifest".into());
    }
    let root = &roots[0];
    let files = raw
        .into_iter()
        .filter_map(|(p, bytes)| {
            p.strip_prefix(root)
                .ok()
                .and_then(safe_relative)
                .map(|rel| (rel, bytes))
        })
        .collect();
    finish(files)
}

fn finish(files: Vec<(PathBuf, Vec<u8>)>) -> Result<Package, String> {
    let manifest_bytes = files
        .iter()
        .find(|(p, _)| p == Path::new("manifest.json"))
        .map(|(_, bytes)| bytes)
        .ok_or("sin-manifest")?;
    let manifest: serde_json::Value =
        serde_json::from_slice(manifest_bytes).map_err(|_| "manifest-invalido".to_string())?;
    validate(&manifest, &files)?;
    Ok(Package { manifest, files })
}

fn validate(manifest: &serde_json::Value, files: &[(PathBuf, Vec<u8>)]) -> Result<(), String> {
    let text = |key: &str| manifest[key].as_str().unwrap_or_default();
    if !valid_id(text("id")) {
        return Err("id-invalido".into());
    }
    if text("nombre").trim().is_empty() {
        return Err("sin-nombre".into());
    }
    let tipo = if text("tipo").is_empty() {
        "html"
    } else {
        text("tipo")
    };
    if tipo != "html" && tipo != "web" && tipo != "app" {
        return Err("tipo-invalido".into());
    }
    if tipo == "app"
        && !manifest["permisos"]
            .as_array()
            .is_some_and(|p| p.iter().any(|v| v.as_str() == Some("incrustar-app")))
    {
        return Err("app-sin-permiso-incrustar".into());
    }
    // ft.15: tipo "app" is native (no HTML entry at all).
    if tipo != "app" {
        let entrada = if text("entrada").is_empty() {
            "index.html"
        } else {
            text("entrada")
        };
        let entrada = safe_relative(Path::new(entrada)).ok_or("ruta-invalida")?;
        if !files.iter().any(|(p, _)| *p == entrada) {
            return Err("sin-entrada".into());
        }
    }
    if tipo == "web" && text("url").trim().is_empty() {
        return Err("sin-url".into());
    }
    if let Some(permisos) = manifest["permisos"].as_array() {
        for permiso in permisos {
            let Some(permiso) = permiso.as_str() else {
                return Err("permiso-invalido".into());
            };
            if !KNOWN_PERMISSIONS.contains(&permiso) {
                return Err(format!("permiso-desconocido:{permiso}"));
            }
        }
    }
    Ok(())
}

fn read_package(path: &Path) -> Result<Package, String> {
    if path.is_dir() {
        read_folder(path)
    } else if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
    {
        read_zip(path)
    } else {
        Err("formato-invalido".into())
    }
}

fn installed_version(id: &str) -> Option<String> {
    let text = fs::read_to_string(
        norbanner_config::plugins_dir()
            .join(id)
            .join("manifest.json"),
    )
    .ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some(
        manifest["version"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
    )
}

/// Reads and validates a package without installing it, so Settings can
/// show what it is and what permissions it asks for.
#[tauri::command]
pub async fn inspect_plugin_ft(path: String) -> Result<PluginPackage, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let package = read_package(Path::new(&path))?;
        let m = &package.manifest;
        let text = |key: &str| m[key].as_str().unwrap_or_default().to_string();
        let id = text("id");
        let version_instalada = installed_version(&id);
        Ok(PluginPackage {
            path,
            existe: version_instalada.is_some(),
            version_instalada: version_instalada.unwrap_or_default(),
            id,
            nombre: text("nombre"),
            descripcion: text("descripcion"),
            version: text("version"),
            autor: text("autor"),
            tipo: if text("tipo").is_empty() {
                "html".into()
            } else {
                text("tipo")
            },
            permisos: m["permisos"]
                .as_array()
                .map(|list| {
                    list.iter()
                        .filter_map(|p| p.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Installs (or updates) the plugin at `path`, keeping the installed
/// plugin's `config.json` and `instancias/`. The shell's plugin scan picks
/// it up within a couple of seconds: no restart, no full update.
#[tauri::command]
pub async fn install_plugin_ft(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let package = read_package(Path::new(&path))?;
        let id = package.manifest["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let dir = norbanner_config::plugins_dir().join(&id);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for (rel, bytes) in &package.files {
            // The user's settings are never overwritten by a package.
            if rel == Path::new("config.json")
                || rel.starts_with("instancias")
            {
                continue;
            }
            let target = dir.join(rel);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if rel == Path::new("manifest.json") {
                // A user-installed plugin is not a bundled one: the
                // versioned sync of bundled plugins must not overwrite it.
                let mut manifest = package.manifest.clone();
                manifest["incluido"] = serde_json::Value::Bool(false);
                let text = serde_json::to_string_pretty(&manifest)
                    .map_err(|e| e.to_string())?;
                fs::write(&target, text).map_err(|e| e.to_string())?;
            } else {
                fs::write(&target, bytes).map_err(|e| e.to_string())?;
            }
        }
        Ok(id)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Exports an installed plugin as `<id>-<version>.zip` into `folder`,
/// without its `config.json` or `instancias/` (shareable, reinstallable
/// with "Agregar plugin…").
#[tauri::command]
pub async fn export_plugin_ft(id: String, folder: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if !valid_id(&id) {
            return Err("id-invalido".into());
        }
        let dir = norbanner_config::plugins_dir().join(&id);
        let manifest_text =
            fs::read_to_string(dir.join("manifest.json")).map_err(|_| "sin-manifest".to_string())?;
        let manifest: serde_json::Value =
            serde_json::from_str(&manifest_text).map_err(|_| "manifest-invalido".to_string())?;
        let version = manifest["version"].as_str().unwrap_or("0.0.0");
        let target = Path::new(&folder).join(format!("{id}-{version}.zip"));
        let file = fs::File::create(&target).map_err(|e| e.to_string())?;
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut stack = vec![dir.clone()];
        while let Some(current) = stack.pop() {
            for entry in fs::read_dir(&current).map_err(|e| e.to_string())?.flatten() {
                let path = entry.path();
                let rel = path
                    .strip_prefix(&dir)
                    .ok()
                    .and_then(safe_relative)
                    .ok_or("ruta-invalida")?;
                if rel == Path::new("config.json") || rel.starts_with("instancias") {
                    continue;
                }
                if path.is_dir() {
                    stack.push(path);
                } else if path.is_file() {
                    writer
                        .start_file(rel.to_string_lossy().replace('\\', "/"), options)
                        .map_err(|e| e.to_string())?;
                    writer
                        .write_all(&fs::read(&path).map_err(|e| e.to_string())?)
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        writer.finish().map_err(|e| e.to_string())?;
        Ok(target.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 0.7.0: quita un plugin añadido por el usuario: su carpeta entera
/// (manifest, `config.json` e `instancias/` van con ella; para
/// conservarlo está Exportar antes). Los incluidos de fábrica no se
/// desinstalan — solo se desactivan — porque el shell los resincroniza
/// desde junto al exe y volverían solos. La pestaña quita también sus
/// tarjetas del escritorio y su marca de desactivado en la config.
#[tauri::command]
pub async fn uninstall_plugin_ft(id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if !valid_id(&id) {
            return Err("id-invalido".into());
        }
        let dir = norbanner_config::plugins_dir().join(&id);
        let manifest_text =
            fs::read_to_string(dir.join("manifest.json")).map_err(|_| "sin-manifest".to_string())?;
        let manifest: serde_json::Value =
            serde_json::from_str(&manifest_text).map_err(|_| "manifest-invalido".to_string())?;
        if manifest["incluido"].as_bool().unwrap_or(false) {
            return Err("incluido-no-desinstalable".into());
        }
        // La carpeta debe ser exactamente plugins/<id>, sin enlaces
        // que apunten fuera: canonicalizar y comprobar el padre.
        let canonica = dir.canonicalize().map_err(|e| e.to_string())?;
        let padre = norbanner_config::plugins_dir()
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if canonica.parent() != Some(padre.as_path()) {
            return Err("ruta-invalida".into());
        }
        fs::remove_dir_all(&canonica).map_err(|e| e.to_string())?;
        Ok(id)
    })
    .await
    .map_err(|e| e.to_string())?
}
