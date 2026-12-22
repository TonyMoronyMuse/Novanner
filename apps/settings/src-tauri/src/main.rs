//! Novanner settings: a separate process that exists only while its window is
//! open. It edits `shell.json` and tells the running shell to reload it.
//!
//! With `--update` it opens no window: the shell starts it that way once a
//! day, while the user is away, to look for a newer version. It installs it
//! (automatic updates) or tells the shell, which shows a bubble. It exits as
//! soon as it is done.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desinstalar;
mod fonts;
mod menu_externo;
mod performance;
mod plugins;
mod plugins_ft;
mod updater;
mod wallpapers;

use std::{
    env, io,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use norbanner_config::{Config, SettingsWindow};
use norbanner_shell::{autostart, launcher, shell_link};
use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindowBuilder,
    WindowEvent, window::Color,
};

/// The shell is installed next to this app.
fn shell_exe() -> io::Result<PathBuf> {
    Ok(env::current_exe()?.with_file_name("novanner.exe"))
}

#[tauri::command]
fn get_config() -> Result<Config, String> {
    read_config(&norbanner_config::default_path())
}

fn read_config(path: &Path) -> Result<Config, String> {
    let (config, error) = norbanner_config::load_or_default(path);
    match error {
        Some(error) => Err(error.to_string()),
        None => Ok(config),
    }
}

/// The defaults live in `norbanner-config`; the window asks for them to reset.
#[tauri::command]
fn default_config() -> Config {
    Config::default()
}

/// Merges `patch` (nested objects merge) into `shell.json`.
#[tauri::command]
async fn set_config(patch: serde_json::Value) -> Result<Config, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let config = norbanner_config::patch(&norbanner_config::default_path(), patch)
            .map_err(|error| error.to_string())?;
        shell_link::notify_config_changed();
        Ok(config)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Fork ft TonyMorony: one installed web plugin, for the Plugins card.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PluginInfo {
    id: String,
    nombre: String,
    descripcion: String,
    version: String,
    ancho: f32,
    alto: f32,
    autor: String,
    tipo: String,
    incluido: bool,
}

#[tauri::command]
fn list_plugins_ft() -> Vec<PluginInfo> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(norbanner_config::plugins_dir()) else {
        return out;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let Ok(text) = std::fs::read_to_string(dir.join("manifest.json")) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let text_of = |key: &str| manifest[key].as_str().unwrap_or_default().to_string();
        let id = {
            let id = text_of("id");
            if id.is_empty() {
                entry.file_name().to_string_lossy().into_owned()
            } else {
                id
            }
        };
        out.push(PluginInfo {
            nombre: {
                let nombre = text_of("nombre");
                if nombre.is_empty() {
                    id.clone()
                } else {
                    nombre
                }
            },
            id,
            descripcion: text_of("descripcion"),
            version: text_of("version"),
            ancho: manifest["ancho"].as_f64().unwrap_or(360.0) as f32,
            alto: manifest["alto"].as_f64().unwrap_or(280.0) as f32,
            autor: text_of("autor"),
            tipo: {
                let tipo = text_of("tipo");
                if tipo.is_empty() { "html".into() } else { tipo }
            },
            incluido: manifest["incluido"].as_bool().unwrap_or(false),
        });
    }
    out.sort_by(|a, b| a.nombre.cmp(&b.nombre));
    out
}

#[tauri::command]
fn open_plugins_folder() -> Result<(), String> {
    let dir = norbanner_config::plugins_dir();
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    Command::new("explorer")
        .arg(&dir)
        .spawn()
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// Read-only animation preference for the Settings view. Windows remains
/// the source of truth; the shell owns status-item preference notifications.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WindowsPreferences {
    animations: bool,
}

#[tauri::command]
fn windows_preferences() -> WindowsPreferences {
    WindowsPreferences {
        animations: norbanner_shell::system::animations_enabled(),
    }
}

/// The page of Windows Settings with that switch: "Animation effects" on
/// Windows 11, "Show animations in Windows" on Windows 10.
#[tauri::command]
fn open_animation_settings() -> Result<(), String> {
    let page = if norbanner_shell::system::is_windows_11() {
        "ms-settings:easeofaccess-visualeffects"
    } else {
        "ms-settings:easeofaccess-display"
    };
    launcher::open(page).map_err(|error| error.to_string())
}

/// The Material You colours the shell would use with `theme`, as
/// `#rrggbb` per role, so the window can preview (and wear) them.
#[tauri::command]
async fn scheme_preview(
    theme: norbanner_config::ThemeConfig,
    live: String,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        // SAFETY: COM for this blocking worker thread only.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Ok(palette_roles(&theme, &live))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// 0.8.1: la paleta activa calculada en Rust, la misma que
/// `scheme_preview` devuelve a la página. `show_window` la
/// usa ANTES de crear la ventana (fondo de ventana + script
/// de inicialización con las variables `--m3-*`), así la
/// primera pintura ya lleva el tema activo y no se ve ~1 s
/// del color por defecto azul/gris mientras la página carga
/// la configuración y pide la paleta por IPC. Requiere COM
/// en el hilo (fondo de pantalla).
fn palette_roles(
    theme: &norbanner_config::ThemeConfig,
    live: &str,
) -> std::collections::BTreeMap<String, String> {
    use norbanner_config::{Mode, SchemeSource};
    let source = match theme.source {
        SchemeSource::Wallpaper => norbanner_shell::wallpaper::visible(live)
            .iter()
            .find_map(|path| norbanner_shell::wallpaper::pixels(path))
            .and_then(|pixels| norbanner_theme::source_from_pixels(&pixels)),
        SchemeSource::Accent => norbanner_shell::system::accent_color()
            .map(|[r, g, b]| (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)),
        SchemeSource::Custom => norbanner_config::parse_hex(&theme.source_color),
    }
    .unwrap_or(norbanner_theme::DEFAULT_SOURCE);
    let dark = match theme.mode {
        Mode::Dark => true,
        Mode::Light => false,
        Mode::System => !norbanner_shell::system::uses_light_theme(),
    };
    let variant = norbanner_theme::Variant::ALL
        .into_iter()
        .find(|v| v.id() == theme.variant)
        .unwrap_or_default();
    let custom = if theme.source == SchemeSource::Custom {
        norbanner_theme::Custom {
            primary: norbanner_config::parse_hex(&theme.source_color),
            secondary: norbanner_config::parse_hex(&theme.custom_secondary),
            tertiary: norbanner_config::parse_hex(&theme.custom_tertiary),
            surface: norbanner_config::parse_hex(&theme.custom_surface),
            text: norbanner_config::parse_hex(&theme.custom_text),
        }
    } else {
        norbanner_theme::Custom::default()
    };
    let p = norbanner_theme::Theme::from_source(source, dark, variant)
        .customized(&custom)
        .palette;
    let roles = [
        ("source", norbanner_theme::Color::from_u32(source)),
        ("primary", p.primary),
        ("onPrimary", p.on_primary),
        ("primaryContainer", p.primary_container),
        ("onPrimaryContainer", p.on_primary_container),
        ("secondary", p.secondary),
        ("secondaryContainer", p.secondary_container),
        ("onSecondaryContainer", p.on_secondary_container),
        ("tertiary", p.tertiary),
        ("tertiaryContainer", p.tertiary_container),
        ("error", p.error),
        ("onError", p.on_error),
        ("errorContainer", p.error_container),
        ("onErrorContainer", p.on_error_container),
        ("surface", p.surface),
        ("surfaceContainerLow", p.surface_container_low),
        ("surfaceContainer", p.surface_container),
        ("surfaceContainerHigh", p.surface_container_high),
        ("surfaceContainerHighest", p.surface_container_highest),
        ("onSurface", p.on_surface),
        ("onSurfaceVariant", p.on_surface_variant),
        ("outline", p.outline),
        ("outlineVariant", p.outline_variant),
    ];
    roles
        .into_iter()
        .map(|(name, colour)| (name.to_string(), format!("#{}", colour.hex())))
        .collect()
}

/// 0.8.1: script que corre antes que la página y deja la
/// paleta activa en `:root` (las mismas variables `--m3-*`
/// que `App.tsx` pone cuando llega `scheme_preview`), para
/// que la primera pintura ya sea con el tema activo.
fn theme_init_script(roles: &std::collections::BTreeMap<String, String>) -> String {
    let mut vars = std::collections::BTreeMap::new();
    for (role, colour) in roles {
        let mut kebab = String::from("--m3-");
        for c in role.chars() {
            if c.is_ascii_uppercase() {
                kebab.push('-');
                kebab.push(c.to_ascii_lowercase());
            } else {
                kebab.push(c);
            }
        }
        vars.insert(kebab, colour.clone());
    }
    let light = roles
        .get("surface")
        .and_then(|hex| norbanner_config::parse_hex(hex))
        .is_some_and(|rgb| {
            let (r, g, b) = (
                ((rgb >> 16) & 0xff) as f32 / 255.0,
                ((rgb >> 8) & 0xff) as f32 / 255.0,
                (rgb & 0xff) as f32 / 255.0,
            );
            0.2126 * r + 0.7152 * g + 0.0722 * b > 0.5
        });
    let scheme = if light { "light" } else { "dark" };
    let json = serde_json::to_string(&vars).unwrap_or_else(|_| "{}".into());
    format!(
        "(function(){{try{{var v={json};var r=document.documentElement;         for(var k in v)r.style.setProperty(k,v[k]);         r.dataset.scheme=\"{scheme}\";r.style.colorScheme=\"{scheme}\";         }}catch(e){{}}}})();"
    )
}

/// Autostart status for General (0.8.5): the user's choice plus
/// whether the logon task and the Run backup are actually correct,
/// and what the last automatic repair fixed.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AutostartStatus {
    enabled: bool,
    explicit_off: bool,
    task_ok: bool,
    run_ok: bool,
    repaired: Vec<String>,
    last_repair: Option<String>,
}

impl From<autostart::Status> for AutostartStatus {
    fn from(status: autostart::Status) -> Self {
        Self {
            enabled: status.enabled,
            explicit_off: status.explicit_off,
            task_ok: status.task_ok,
            run_ok: status.run_ok,
            repaired: status.repaired,
            last_repair: status.last_repair,
        }
    }
}

/// Opening Settings also verifies (and repairs, when the choice is
/// on) the autostart registrations, so General never shows a stale
/// "on" while the task is missing or disabled.
#[tauri::command]
async fn get_autostart_status() -> Result<AutostartStatus, String> {
    let shell = shell_exe().map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        autostart::verify_and_repair(&shell.to_string_lossy())
            .map(AutostartStatus::from)
            .map_err(|error| {
                norbanner_shell::log::line(&format!(
                    "no se pudo verificar el inicio automático: {error}"
                ));
                error.to_string()
            })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn set_autostart(enabled: bool) -> Result<AutostartStatus, String> {
    let shell = shell_exe().map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let target = enabled.then(|| shell.to_string_lossy().into_owned());
        autostart::set(target.as_deref()).map_err(|error| error.to_string())?;
        autostart::verify_and_repair(&shell.to_string_lossy())
            .map(AutostartStatus::from)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// The update found by the last check, kept until the user installs it.
#[derive(Default)]
struct PendingUpdate(Mutex<Option<updater::Release>>);

/// Asks GitHub Releases for a newer version; returns it, if any. Only runs
/// while Settings is open: the shell itself never touches the network.
/// Errors come back in Spanish, ready to show («aún no hay versiones
/// publicadas» while the repo has no release yet).
#[tauri::command]
async fn check_update(
    pending: State<'_, PendingUpdate>,
) -> Result<Option<UpdateInfo>, String> {
    let release = updater::check(env!("CARGO_PKG_VERSION")).await?;
    let info = release.as_ref().map(|release| UpdateInfo {
        version: release.version.clone(),
        notes: release.notes.clone(),
    });
    *pending.0.lock().map_err(|error| error.to_string())? = release;
    Ok(info)
}

/// What the window shows about an available update.
#[derive(Serialize)]
struct UpdateInfo {
    version: String,
    /// The release page on GitHub, for «Novedades».
    notes: Option<String>,
}

/// Download progress, sent to the window as `update-progress`.
#[derive(Clone, Serialize)]
struct Progress {
    downloaded: u64,
    total: Option<u64>,
}

/// The only link the update card may open is a release page of our repo.
fn is_release_page(url: &str) -> bool {
    url.starts_with(&format!("https://github.com/{}/releases/", updater::REPO))
        && !url.contains(char::is_whitespace)
}

#[tauri::command]
fn open_release_notes(url: String) -> Result<(), String> {
    if !is_release_page(&url) {
        return Err("enlace no permitido".into());
    }
    launcher::open(&url).map_err(|error| error.to_string())
}

/// Puts the desktop in edit mode, where widgets are added and arranged.
#[tauri::command]
fn edit_desktop() -> Result<(), String> {
    match shell_link::send("desktop edit on") {
        Some(1) => Ok(()),
        _ => Err("Novanner is not running".into()),
    }
}

#[tauri::command]
fn claude_status_command() -> Result<String, String> {
    shell_exe()
        .map(|shell| norbanner_config::quota::status_command(&shell))
        .map_err(|error| error.to_string())
}

/// A fixed destination: this command cannot launch arbitrary frontend input.
#[tauri::command]
async fn open_repository() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| {
        launcher::open("https://github.com/NobodyNot543/Norbanner")
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// The picture as a PNG data URI. (Norbanner 0.2.23.)
fn png_uri(image: norbanner_shell::icons::IconImage) -> Option<String> {
    use base64::Engine;
    let mut rgba = image.bgra;
    for pixel in rgba.as_chunks_mut::<4>().0 {
        // Decoded pixels carry premultiplied alpha; PNG wants it straight.
        let alpha = u32::from(pixel[3]);
        pixel.swap(0, 2);
        for value in &mut pixel[..3] {
            *value = (u32::from(*value) * 255)
                .checked_div(alpha)
                .unwrap_or(0)
                .min(255) as u8;
        }
    }
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, image.width, image.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().ok()?.write_image_data(&rgba).ok()?;
    }
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// A small data URI, never a path or screenshot of the user's desktop.
#[tauri::command]
async fn wallpaper_preview() -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        // SAFETY: COM for this blocking worker thread only.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let live = get_config().unwrap_or_default().desktop.live_wallpaper;
        let image = norbanner_shell::wallpaper::visible(&live)
            .iter()
            .find_map(|path| norbanner_shell::wallpaper::preview(path, 384))?;
        png_uri(image)
    })
    .await
    .ok()
    .flatten()
}

/// Asks for an image with Windows' own open dialog; the chosen file's path,
/// or `None` when cancelled. `filter` names the image types in the dialog.
#[tauri::command]
async fn pick_logo(window: tauri::WebviewWindow, filter: String) -> Option<String> {
    let owner = window.hwnd().ok()?.0 as isize;
    tauri::async_runtime::spawn_blocking(move || pick_image(owner, &filter))
        .await
        .ok()
        .flatten()
}

/// Fork ft TonyMorony: asks for a plugin package (.zip) to install.
#[tauri::command]
async fn pick_plugin_package(window: tauri::WebviewWindow, filter: String) -> Option<String> {
    let owner = window.hwnd().ok()?.0 as isize;
    tauri::async_runtime::spawn_blocking(move || pick_file(owner, &filter, "*.zip"))
        .await
        .ok()
        .flatten()
}

/// Fork ft TonyMorony: asks for a folder (a plugin folder to install, or
/// where to export one).
#[tauri::command]
async fn pick_plugin_folder(window: tauri::WebviewWindow) -> Option<String> {
    let owner = window.hwnd().ok()?.0 as isize;
    tauri::async_runtime::spawn_blocking(move || pick_folder_path(owner))
        .await
        .ok()
        .flatten()
}

/// 0.7.6: fecha/hora local para nombres de archivo y respaldos:
/// (`2026-12-22T10:05:00`, `20261222-100500`).
fn fecha_local() -> (String, String) {
    // SAFETY: GetLocalTime solo rellena la estructura local.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    (
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
        ),
        format!(
            "{:04}{:02}{:02}-{:02}{:02}{:02}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
        ),
    )
}

/// 0.7.6: exporta toda la configuración a un solo JSON elegido
/// con el diálogo guardar de Windows. Devuelve la ruta elegida, o
/// `None` si se canceló. Sin sesiones WebView2, sin credenciales
/// y sin el historial SQLite (ver `norbanner_config::exportar`).
#[tauri::command]
async fn exportar_configuracion(window: tauri::WebviewWindow) -> Result<Option<String>, String> {
    let owner = window.hwnd().map_err(|error| error.to_string())?.0 as isize;
    tauri::async_runtime::spawn_blocking(move || {
        let (iso, sello) = fecha_local();
        let nombre = format!(
            "novanner-config-{}-{}.json",
            env!("CARGO_PKG_VERSION"),
            &sello[..8]
        );
        let Some(ruta) = save_file_path(owner, &nombre) else {
            return Ok(None);
        };
        let texto = norbanner_config::exportar::exportar(
            &norbanner_config::data_dir(),
            env!("CARGO_PKG_VERSION"),
            &iso,
        )?;
        std::fs::write(&ruta, texto)
            .map_err(|error| format!("No se pudo guardar el archivo: {error}"))?;
        Ok(Some(ruta))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Lo que trae un archivo de configuración válido, para el
/// diálogo de confirmación antes de importar.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ResumenImportacion {
    ruta: String,
    version_app: String,
    exportado: String,
    plugins: usize,
    instancias: usize,
}

/// 0.7.6: elige un archivo y lo valida entero sin tocar nada.
/// Si es inválido, error claro y la configuración queda igual.
#[tauri::command]
async fn validar_importacion(
    window: tauri::WebviewWindow,
) -> Result<Option<ResumenImportacion>, String> {
    let owner = window.hwnd().map_err(|error| error.to_string())?.0 as isize;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(ruta) = pick_file(owner, "Configuración de Novanner", "*.json") else {
            return Ok(None);
        };
        let bytes = std::fs::read(&ruta)
            .map_err(|error| format!("No se pudo leer el archivo: {error}"))?;
        let importacion = norbanner_config::exportar::validar(&bytes)?;
        Ok(Some(ResumenImportacion {
            ruta,
            version_app: importacion.version_app.clone(),
            exportado: importacion.exportado.clone(),
            plugins: importacion.plugins.len(),
            instancias: importacion.instancias(),
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// 0.7.6: importa el archivo ya confirmado en el diálogo: se
/// revalida, se respalda la configuración actual con fecha en
/// `%APPDATA%\Novanner\respaldos-config\` y se reemplaza. La
/// shell recarga `shell.json` en vivo; la config de los widgets
/// web se toma al reiniciar Novanner (la UI lo avisa).
#[tauri::command]
async fn importar_configuracion(ruta: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&ruta)
            .map_err(|error| format!("No se pudo leer el archivo: {error}"))?;
        let importacion = norbanner_config::exportar::validar(&bytes)?;
        let (_, sello) = fecha_local();
        let respaldo = norbanner_config::exportar::importar(
            &norbanner_config::data_dir(),
            &importacion,
            &sello,
        )?;
        shell_link::notify_config_changed();
        Ok(respaldo.to_string_lossy().into_owned())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Windows' save dialog for one JSON file with a default name.
fn save_file_path(owner: isize, nombre: &str) -> Option<String> {
    use windows::{
        Win32::{
            Foundation::HWND,
            System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
            },
            UI::Shell::{
                Common::COMDLG_FILTERSPEC, FileSaveDialog, IFileSaveDialog, SIGDN_FILESYSPATH,
            },
        },
        core::{HSTRING, PCWSTR},
    };
    let filtro = (
        HSTRING::from("Configuración de Novanner"),
        HSTRING::from("*.json"),
    );
    let nombre = HSTRING::from(nombre);
    let extension = HSTRING::from("json");
    // SAFETY: COM on this worker thread only, balanced by
    // CoUninitialize; the strings outlive the dialog.
    unsafe {
        let initialized =
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let picked = (|| {
            let dialog: IFileSaveDialog =
                CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let types = [COMDLG_FILTERSPEC {
                pszName: PCWSTR(filtro.0.as_ptr()),
                pszSpec: PCWSTR(filtro.1.as_ptr()),
            }];
            dialog.SetFileTypes(&types).ok()?;
            dialog.SetFileName(PCWSTR(nombre.as_ptr())).ok()?;
            dialog.SetDefaultExtension(PCWSTR(extension.as_ptr())).ok()?;
            dialog.Show(Some(HWND(owner as *mut _))).ok()?;
            let path = dialog
                .GetResult()
                .ok()?
                .GetDisplayName(SIGDN_FILESYSPATH)
                .ok()?;
            let text = path.to_string().ok();
            CoTaskMemFree(Some(path.0 as *const _));
            text
        })();
        if initialized {
            CoUninitialize();
        }
        picked
    }
}

/// Windows' open dialog choosing a folder instead of a file.
fn pick_folder_path(owner: isize) -> Option<String> {
    use windows::Win32::{
        Foundation::HWND,
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
        },
        UI::Shell::{
            FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
            SIGDN_FILESYSPATH,
        },
    };
    // SAFETY: as in `pick_file`: COM on this worker thread only.
    unsafe {
        let initialized =
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let picked = (|| {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            dialog
                .SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                .ok()?;
            dialog.Show(Some(HWND(owner as *mut _))).ok()?;
            let path = dialog
                .GetResult()
                .ok()?
                .GetDisplayName(SIGDN_FILESYSPATH)
                .ok()?;
            let text = path.to_string().ok();
            CoTaskMemFree(Some(path.0 as *const _));
            text
        })();
        if initialized {
            CoUninitialize();
        }
        picked
    }
}

/// A wallpaper picked from disk: the shell plays the ones that move, Windows
/// shows the others.
#[derive(Serialize)]
struct PickedWallpaper {
    path: String,
    moves: bool,
}

const ANIMATIONS: &str = "*.gif;*.mp4;*.m4v;*.webm;*.mkv;*.mov;*.wmv;*.avi";

#[tauri::command]
async fn pick_wallpaper(window: tauri::WebviewWindow, filter: String) -> Option<PickedWallpaper> {
    let patterns = format!("*.jpg;*.jpeg;*.jfif;*.png;*.bmp;*.webp;{ANIMATIONS}");
    let path = pick(window, Some((filter, patterns))).await?;
    let moves = norbanner_shell::wallpaper::media(Path::new(&path))?.moves();
    Some(PickedWallpaper { path, moves })
}

#[tauri::command]
async fn pick_animation(window: tauri::WebviewWindow, filter: String) -> Option<String> {
    let path = pick(window, Some((filter, ANIMATIONS.into()))).await?;
    norbanner_shell::wallpaper::media(Path::new(&path))
        .is_some_and(norbanner_shell::wallpaper::Media::moves)
        .then_some(path)
}

#[tauri::command]
async fn pick_folder(window: tauri::WebviewWindow) -> Option<String> {
    pick(window, None).await
}

/// Windows' dialog over `window`: for files of `filter` (a name and its
/// patterns), or for a folder without one.
async fn pick(window: tauri::WebviewWindow, filter: Option<(String, String)>) -> Option<String> {
    let owner = window.hwnd().ok()?.0 as isize;
    tauri::async_runtime::spawn_blocking(move || {
        pick_path(
            owner,
            filter
                .as_ref()
                .map(|(name, patterns)| (name.as_str(), patterns.as_str())),
        )
    })
    .await
    .ok()
    .flatten()
}

/// Where the launcher's `>wallpaper` looks, with the folder `configured`.
#[derive(Serialize)]
struct WallpaperFolder {
    /// `chosen`, `missing` (it is gone) or `pictures` (none chosen yet).
    kind: &'static str,
    path: String,
    count: usize,
}

#[tauri::command]
async fn wallpaper_folder(configured: String) -> Result<WallpaperFolder, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use norbanner_shell::wallpaper::{self, Folder};
        let folder = wallpaper::folder(&configured);
        let count = folder.path().map_or(0, |path| wallpaper::list(path).len());
        let (kind, path) = match folder {
            Folder::Chosen(path) => ("chosen", path),
            Folder::Missing(path) => ("missing", path),
            Folder::Pictures(path) => ("pictures", path),
            Folder::None => ("pictures", PathBuf::new()),
        };
        WallpaperFolder {
            kind,
            path: path.to_string_lossy().into_owned(),
            count,
        }
    })
    .await
    .map_err(|error| error.to_string())
}

fn pick_image(owner: isize, filter: &str) -> Option<String> {
    pick_file(owner, filter, "*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.ico;*.webp")
}

/// Windows' open dialog for files matching `patterns`, named `filter`.
fn pick_file(owner: isize, filter: &str, patterns: &str) -> Option<String> {
    pick_path(owner, Some((filter, patterns)))
}

/// See [`pick`].
fn pick_path(owner: isize, filter: Option<(&str, &str)>) -> Option<String> {
    use windows::{
        Win32::{
            Foundation::HWND,
            System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
            },
            UI::Shell::{
                Common::COMDLG_FILTERSPEC, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog,
                IFileOpenDialog, SIGDN_FILESYSPATH,
            },
        },
        core::{HSTRING, PCWSTR},
    };
    let filter = filter.map(|(name, patterns)| (HSTRING::from(name), HSTRING::from(patterns)));
    // SAFETY: COM on this worker thread only, balanced by CoUninitialize; the
    // strings outlive the dialog, and the returned path is freed once read.
    unsafe {
        let initialized =
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let picked = (|| {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            if let Some((name, patterns)) = &filter {
                let types = [COMDLG_FILTERSPEC {
                    pszName: PCWSTR(name.as_ptr()),
                    pszSpec: PCWSTR(patterns.as_ptr()),
                }];
                dialog.SetFileTypes(&types).ok()?;
            } else {
                let options = dialog.GetOptions().ok()?;
                dialog
                    .SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                    .ok()?;
            }
            dialog.Show(Some(HWND(owner as *mut _))).ok()?;
            let path = dialog
                .GetResult()
                .ok()?
                .GetDisplayName(SIGDN_FILESYSPATH)
                .ok()?;
            let text = path.to_string().ok();
            CoTaskMemFree(Some(path.0 as *const _));
            text
        })();
        if initialized {
            CoUninitialize();
        }
        picked
    }
}

/// The logo at `path` exactly as the bar shows it (a square, before its
/// corners are rounded); `None` when it cannot be read. A GIF comes as it is,
/// so it moves, and the page fits it to the square. (Norbanner 0.2.23.)
#[tauri::command]
async fn logo_preview(path: String, cover: bool) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        // SAFETY: COM for this blocking worker thread only.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let path = Path::new(path.trim());
        let gif = path
            .extension()
            .is_some_and(|kind| kind.eq_ignore_ascii_case("gif"));
        if gif && std::fs::metadata(path).ok()?.len() <= 8 * 1024 * 1024 {
            use base64::Engine;
            let bytes = base64::engine::general_purpose::STANDARD.encode(std::fs::read(path).ok()?);
            return Some(format!("data:image/gif;base64,{bytes}"));
        }
        png_uri(norbanner_shell::imagery::logo(path, cover)?)
    })
    .await
    .ok()
    .flatten()
}

/// Downloads the signed installer, verifies hash and signer, runs it in
/// silence; the installer stops the shell, replaces both apps and starts
/// the shell again. This process is closed by the installer.
#[tauri::command]
async fn install_update(
    app: tauri::AppHandle,
    pending: State<'_, PendingUpdate>,
) -> Result<(), String> {
    // Cloned, not taken: if the download fails the user can try again.
    let release = pending
        .0
        .lock()
        .map_err(|error| error.to_string())?
        .clone()
        .ok_or("no hay ninguna actualización pendiente")?;
    updater::download_and_install(&release, |downloaded, total| {
        let _ = app.emit("update-progress", Progress { downloaded, total });
    })
    .await
}

/// The argument the shell starts this app with for a background update.
const UPDATE_ARG: &str = "--update";
/// "Update now" in the shell's bubble.
const INSTALL_ARG: &str = "--install-update";

/// "Update now" from the shell's bubble: downloads and installs the newer
/// version at once, telling the bubble how far it got. The installer stops
/// and restarts the shell, whose bubble then says it was updated.
async fn install_now(app: AppHandle) {
    let tell = |what: &str| {
        let _ = shell_link::send(&format!("update {what}"));
    };
    let found = updater::check(env!("CARGO_PKG_VERSION"))
        .await
        .ok()
        .flatten();
    match found {
        Some(release) => {
            let mut shown = -1_i64;
            let result = updater::download_and_install(&release, |got, total| {
                if let Some(total) = total.filter(|&total| total > 0) {
                    let percent = (got * 100 / total) as i64;
                    if percent != shown {
                        shown = percent;
                        tell(&format!("progress {:.2}", got as f64 / total as f64));
                    }
                }
            })
            .await;
            match result {
                Ok(()) => tell("installing"),
                Err(error) => {
                    eprintln!("novanner-settings: actualización: {error}");
                    tell("failed");
                }
            }
        }
        None => tell("failed"),
    }
    app.exit(0);
}

/// Checks for a newer version. With automatic updates on, installs it
/// without asking; the installer stops and restarts the shell. Otherwise
/// tells the shell, whose bubble offers to install it here. Exits when
/// there is nothing to do or anything fails: the next try is tomorrow.
async fn update_in_background(app: AppHandle) {
    let config = match get_config() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("novanner-settings: could not read the configuration: {error}");
            app.exit(0);
            return;
        }
    };
    let found = if config.general.check_updates {
        updater::check(env!("CARGO_PKG_VERSION"))
            .await
            .ok()
            .flatten()
    } else {
        None
    };
    // Opening Settings meanwhile lands in this process (single instance):
    // then it stays as the user's Settings, which shows the update itself,
    // and installing must not close it under them.
    let window_opened = || app.get_webview_window("main").is_some();
    match found.filter(|_| !window_opened()) {
        Some(release) if config.general.auto_update => {
            if let Err(error) = updater::download_and_install(&release, |_, _| {}).await {
                eprintln!("novanner-settings: actualización: {error}");
            }
        }
        Some(release) => {
            let _ = shell_link::send(&format!("update available {}", release.version));
        }
        None => {}
    }
    if !window_opened() {
        app.exit(0);
    }
}

/// The last window place written to `shell.json`, so drags that end
/// where they started do not rewrite the file (the shell reloads it).
static LAST_SAVED_PLACE: Mutex<Option<SettingsWindow>> = Mutex::new(None);
/// Bumped on every move/resize; a debounced save only writes if its
/// generation is still the latest when it wakes.
static PLACE_SAVE_GEN: AtomicU64 = AtomicU64::new(0);

/// Where the window is now, in physical pixels. A maximised window
/// keeps the normal rectangle it had before (restoring un-maximises
/// back to it); a minimised one reports nothing worth saving.
fn current_place(window: &tauri::Window) -> Option<SettingsWindow> {
    if window.is_minimized().unwrap_or(false) {
        return None;
    }
    if window.is_maximized().unwrap_or(false) {
        let previous = LAST_SAVED_PLACE.lock().ok().and_then(|saved| saved.clone())
            .unwrap_or_else(|| get_config().unwrap_or_default().settings_window);
        return Some(SettingsWindow { maximized: true, ..previous });
    }
    let position = window.outer_position().ok()?;
    let size = window.outer_size().ok()?;
    if position.x <= -30_000 || position.y <= -30_000 {
        return None;
    }
    Some(SettingsWindow {
        x: position.x,
        y: position.y,
        width: size.width as i32,
        height: size.height as i32,
        maximized: false,
    })
}

fn save_place_now(window: &tauri::Window) {
    let Some(place) = current_place(window) else { return };
    if place.width <= 0 || place.height <= 0 {
        return;
    }
    {
        let Ok(mut saved) = LAST_SAVED_PLACE.lock() else { return };
        if saved.as_ref() == Some(&place) {
            return;
        }
        *saved = Some(place.clone());
    }
    let _ = norbanner_config::update(&norbanner_config::default_path(), |mut config| {
        config.settings_window = place;
        config
    });
}

/// Moves/resizes arrive in a stream; write once the window settles, so
/// a crash mid-drag still leaves a recent place behind.
fn schedule_place_save(window: &tauri::Window) {
    let generation = PLACE_SAVE_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let window = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(800));
        if PLACE_SAVE_GEN.load(Ordering::SeqCst) == generation {
            save_place_now(&window);
        }
    });
}

/// 0.8.2: la ventana nace OCULTA y solo se muestra cuando
/// la página avisa (`ventana_lista`) de que su primer frame
/// con el tema activo ya está pintado. La 0.8.1 inyectaba la
/// paleta antes de crearla y aun así en la PC de Tony se
/// veía ~1 s de otro color: la ventana se mostraba antes de
/// que WebView2 pintara su primer frame, y ese primer
/// pintado del control (su fondo por defecto) es el que se
/// veía. Oculta hasta el aviso, la primera pintura VISIBLE
/// ya es con el tema. Un temporizador nativo la muestra a
/// los 5 s pase lo que pase: nunca queda invisible.
static VENTANA_LISTA: AtomicBool = AtomicBool::new(false);

/// Pone el fondo del control WebView2 del color `surface`
/// del tema: ni el blanco por defecto del control ni un
/// genérico claro/oscuro asoman antes del primer frame ni
/// al restaurar desde minimizado.
fn fondo_webview(window: &tauri::WebviewWindow, surface: u32) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_COLOR, ICoreWebView2Controller2,
    };
    use windows::core::Interface;
    let colour = COREWEBVIEW2_COLOR {
        A: 255,
        R: ((surface >> 16) & 0xff) as u8,
        G: ((surface >> 8) & 0xff) as u8,
        B: (surface & 0xff) as u8,
    };
    let _ = window.with_webview(move |webview| {
        // SAFETY: llamada simple sobre el webview propio, en
        // su hilo.
        unsafe {
            if let Ok(controller) = webview.controller().cast::<ICoreWebView2Controller2>() {
                let _ = controller.SetDefaultBackgroundColor(colour);
            }
        }
    });
}

/// 0.8.2: la página avisa de que ya pintó con el tema
/// activo (y en cada cambio de tema, con el nuevo
/// `surface`, para que el fondo nativo siga al tema). Si la
/// ventana seguía oculta, se muestra ahora: su primera
/// pintura visible ya lleva el tema.
#[tauri::command]
fn ventana_lista(window: tauri::WebviewWindow, surface: Option<String>) {
    if let Some(rgb) = surface.as_deref().and_then(norbanner_config::parse_hex) {
        let _ = window.set_background_color(Some(Color(
            ((rgb >> 16) & 0xff) as u8,
            ((rgb >> 8) & 0xff) as u8,
            (rgb & 0xff) as u8,
            255,
        )));
        fondo_webview(&window, rgb);
    }
    if !VENTANA_LISTA.swap(true, Ordering::SeqCst) {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Opens the Settings window, or brings it forward if it is open.
fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        // 0.8.2: si todavía no pintó su primer frame con el
        // tema, no se muestra a medias por una segunda
        // apertura: el aviso de la página (o el temporizador
        // nativo) la muestra en cuanto esté.
        if VENTANA_LISTA.load(Ordering::SeqCst) {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
        return;
    }
    let Some(config) = app.config().app.windows.first() else {
        return;
    };
    // 0.8.1: sin destello al abrir. La paleta activa se
    // calcula aquí, antes de crear la ventana: su `surface`
    // es el fondo de la ventana y un script de inicialización
    // deja todas las variables `--m3-*` en `:root` antes de
    // que la página pinte. Antes el fondo era un genérico
    // claro/oscuro y la página pintaba ~1 s con la paleta
    // por defecto azul/gris hasta que `scheme_preview`
    // respondía por IPC, y luego cambiaba al tema.
    let saved_config = get_config().unwrap_or_default();
    let place = saved_config.settings_window.clone();
    // SAFETY: COM en este hilo para leer el fondo de
    // pantalla; si ya estaba inicializado (Tauri), no pasa
    // nada y no se desinicializa.
    unsafe {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let roles = palette_roles(&saved_config.theme, &saved_config.desktop.live_wallpaper);
    let surface = roles
        .get("surface")
        .and_then(|hex| norbanner_config::parse_hex(hex))
        .unwrap_or(0x0012_1318);
    let blank = Color(
        ((surface >> 16) & 0xff) as u8,
        ((surface >> 8) & 0xff) as u8,
        (surface & 0xff) as u8,
        255,
    );
    let light = {
        let (r, g, b) = (
            ((surface >> 16) & 0xff) as f32 / 255.0,
            ((surface >> 8) & 0xff) as f32 / 255.0,
            (surface & 0xff) as f32 / 255.0,
        );
        0.2126 * r + 0.7152 * g + 0.0722 * b > 0.5
    };
    let init_script = theme_init_script(&roles);
    // Reopen where it closed (same monitor, same size). No
    // saved place: the configured centred default, exactly as
    // before. 0.8.2: SIEMPRE oculta al nacer, haya sitio
    // guardado o no: se muestra cuando la página avisa de
    // que su primer frame con el tema ya pintó
    // (`ventana_lista`), nunca antes.
    let restore = place.width > 0 && place.height > 0;
    VENTANA_LISTA.store(false, Ordering::SeqCst);
    let built = WebviewWindowBuilder::from_config(app, config).and_then(|window| {
        window
            .background_color(blank)
            .theme(Some(if light {
                tauri::Theme::Light
            } else {
                tauri::Theme::Dark
            }))
            .initialization_script(&init_script)
            .visible(false)
            .build()
    });
    match built {
        Ok(window) if restore => {
            let monitors: Vec<(i32, i32, i32, i32)> = window
                .available_monitors()
                .unwrap_or_default()
                .iter()
                .map(|monitor| {
                    let at = monitor.position();
                    let size = monitor.size();
                    (at.x, at.y, size.width as i32, size.height as i32)
                })
                .collect();
            let (x, y) = norbanner_config::clamp_window_to_monitors(
                place.x,
                place.y,
                place.width,
                place.height,
                &monitors,
            );
            let _ = window.set_size(PhysicalSize::new(
                place.width.max(1) as u32,
                place.height.max(1) as u32,
            ));
            let _ = window.set_position(PhysicalPosition::new(x, y));
            if place.maximized {
                let _ = window.maximize();
            }
            if let Ok(mut saved) = LAST_SAVED_PLACE.lock() {
                *saved = Some(place);
            }
            fondo_webview(&window, surface);
            mostrar_si_no_avisa(app);
        }
        Ok(window) => {
            fondo_webview(&window, surface);
            mostrar_si_no_avisa(app);
        }
        Err(error) => eprintln!("novanner-settings: {error}"),
    }
}

/// 0.8.2: red de seguridad del arranque sin destello: si la
/// página no avisó en 5 s (IPC colgado, error de JS), la
/// ventana se muestra igual, con el fondo del tema ya
/// puesto. Nunca queda invisible.
fn mostrar_si_no_avisa(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(5));
        if !VENTANA_LISTA.swap(true, Ordering::SeqCst)
            && let Some(window) = app.get_webview_window("main")
        {
            let _ = window.show();
            let _ = window.set_focus();
        }
    });
}

/// While the window is not the one in use, WebView2 gives back the memory it
/// keeps to be quicker. The page goes on as it was.
fn spare_memory(window: &tauri::Window, used: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    };
    use windows::core::Interface;
    let Some(window) = window.app_handle().get_webview_window(window.label()) else {
        return;
    };
    let _ = window.with_webview(move |webview| {
        let level = if used {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        };
        // SAFETY: Plain calls on the window's own webview, on its thread. An
        // older WebView2 does not have the interface, and stays as it is.
        unsafe {
            if let Ok(core) = webview.controller().CoreWebView2()
                && let Ok(core) = core.cast::<ICoreWebView2_19>()
            {
                let _ = core.SetMemoryUsageTargetLevel(level);
            }
        }
    });
}

/// 0.8.1: el acceso «Novanner by TonyMorony» del menú Inicio
/// (apunta a novanner.exe, con su icono), además de
/// Configuración y Desinstalar. El instalador lo crea; esto
/// lo repara si falta — el 2026-12-22 Windows Defender puso
/// en cuarentena novanner.exe y también este acceso, la
/// tarea de autostart y el registro de desinstalación, como
/// falso positivo heurístico. Solo se crea si el exe existe
/// (si está en cuarentena, un acceso a la nada no ayuda) y
/// nunca se toca un acceso que ya esté.
fn asegurar_acceso_inicio() {
    let Ok(shell) = shell_exe() else { return };
    if !shell.is_file() {
        norbanner_shell::log::line(
            "novanner.exe no esta junto a Configuracion: no se puede abrir Novanner              (si Windows Defender lo puso en cuarentena, restauralo/permitelo en              Seguridad de Windows > Proteccion contra virus > Historial de proteccion,              o reinstala encima)",
        );
        return;
    }
    let Some(appdata) = env::var_os("APPDATA") else { return };
    let carpeta = PathBuf::from(appdata)
        .join("Microsoft\\Windows\\Start Menu\\Programs\\Novanner by TonyMorony");
    let acceso = carpeta.join("Novanner by TonyMorony.lnk");
    if acceso.is_file() {
        return;
    }
    if std::fs::create_dir_all(&carpeta).is_err() {
        return;
    }
    // SAFETY: COM en este hilo; objetos propios que se
    // liberan al salir. Solo se escribe el .lnk de arriba.
    unsafe {
        use windows::{
            Win32::{
                System::Com::{
                    CLSCTX_INPROC_SERVER, CoCreateInstance, CoInitializeEx, IPersistFile,
                    COINIT_APARTMENTTHREADED,
                },
                UI::Shell::{IShellLinkW, ShellLink},
            },
            core::{HSTRING, Interface},
        };
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let creado = (|| -> windows::core::Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(shell.as_os_str()))?;
            if let Some(dir) = shell.parent() {
                link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
            }
            link.SetIconLocation(&HSTRING::from(shell.as_os_str()), 0)?;
            link.SetDescription(&HSTRING::from("Novanner by TonyMorony"))?;
            let file: IPersistFile = link.cast()?;
            file.Save(&HSTRING::from(acceso.as_os_str()), true)?;
            Ok(())
        })();
        match creado {
            Ok(()) => norbanner_shell::log::line(
                "acceso de Inicio «Novanner by TonyMorony» recreado (faltaba)",
            ),
            Err(error) => norbanner_shell::log::line(&format!(
                "no se pudo recrear el acceso de Inicio: {error}"
            )),
        }
    }
}

fn main() {
    // Novanner first run: take over the previous app's configuration.
    norbanner_config::migrate_legacy_if_needed();
    let install = env::args().any(|arg| arg == INSTALL_ARG);
    let background = install || env::args().any(|arg| arg == UPDATE_ARG);
    if !background {
        asegurar_acceso_inicio();
    }
    // The Start menu entry opens this app: it also brings back a shell the user quit.
    if !background
        && !shell_link::is_running()
        && let Err(error) = shell_exe().and_then(|shell| Command::new(shell).spawn())
    {
        // 0.8.1: al log, no solo a stderr (nadie lo ve en una
        // app de ventana); sin datos personales.
        norbanner_shell::log::line(&format!(
            "no se pudo abrir Novanner desde Configuracion: {error}"
        ));
        eprintln!("novanner-settings: could not start the shell: {error}");
    }
    let result = tauri::Builder::default()
        // First, so a second launch exits before doing anything else.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            // The open window checks for updates itself; a background update
            // started meanwhile has nothing to do.
            if !args
                .iter()
                .any(|arg| arg == UPDATE_ARG || arg == INSTALL_ARG)
            {
                show_window(app);
            }
        }))
        .manage(PendingUpdate::default())
        .setup(move |app| {
            if install {
                tauri::async_runtime::spawn(install_now(app.handle().clone()));
            } else if background {
                tauri::async_runtime::spawn(update_in_background(app.handle().clone()));
            } else {
                show_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::Focused(used) => spare_memory(window, *used),
            // Remember where Settings lives: debounced while it moves,
            // and once more, synchronously, as it closes.
            WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
                schedule_place_save(window);
            }
            WindowEvent::CloseRequested { .. } => save_place_now(window),
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            ventana_lista,
            get_config,
            default_config,
            set_config,
            get_autostart_status,
            set_autostart,
            windows_preferences,
            open_animation_settings,
            scheme_preview,
            check_update,
            install_update,
            open_release_notes,
            open_repository,
            edit_desktop,
            list_plugins_ft,
            open_plugins_folder,
            claude_status_command,
            wallpaper_preview,
            pick_logo,
            pick_wallpaper,
            pick_animation,
            pick_folder,
            wallpaper_folder,
            logo_preview,
            wallpapers::wallpaper_selection,
            wallpapers::apply_wallpaper,
            wallpapers::apply_wallpaper_file,
            wallpapers::wallpaper_engine_running,
            wallpapers::clear_wallpaper,
            fonts::list_fonts,
            menu_externo::listar_menu_escritorio,
            fonts::search_google_fonts,
            fonts::install_google_font,
            plugins::list_plugins,
            plugins::refresh_plugins,
            plugins::add_plugin_repository,
            plugins::add_plugin_program,
            plugins::install_plugin,
            plugins::remove_plugin,
            plugins::open_plugin,
            plugins::open_plugin_page,
            pick_plugin_package,
            pick_plugin_folder,
            exportar_configuracion,
            validar_importacion,
            importar_configuracion,
            plugins_ft::inspect_plugin_ft,
            plugins_ft::install_plugin_ft,
            plugins_ft::export_plugin_ft,
            plugins_ft::uninstall_plugin_ft,
            desinstalar::listar_programas,
            desinstalar::desinstalar_programa,
            desinstalar::programa_icono,
            performance::performance_status,
            performance::performance_clean_scan,
            performance::performance_debloat_status,
            performance::performance_processes,
            performance::performance_boost_state,
            performance::performance_boost_stop,
            performance::performance_helper,
            performance::performance_analyze,
            performance::performance_games_add,
            performance::performance_game_remove,
            performance::performance_running_apps,
            performance::performance_set_pref,
            performance::performance_fps_stop,
            performance::performance_fps_touch,
            performance::performance_panel,
            performance::performance_ping
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("novanner-settings: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn malformed_config_is_reported() {
        let path = env::temp_dir().join(format!(
            "novanner-settings-config-{}.json",
            std::process::id()
        ));
        assert!(fs::write(&path, "{").is_ok());
        assert!(read_config(&path).is_err());
        let _ = fs::remove_file(path);
    }
}
