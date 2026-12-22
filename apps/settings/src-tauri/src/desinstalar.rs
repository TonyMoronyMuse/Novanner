//! 0.7.0: pestaña «Desinstalar» — programas de Windows desde el
//! registro de desinstalación (HKLM/HKCU, vista 64 y 32 bits).
//!
//! Solo se lanza el desinstalador OFICIAL de cada programa
//! (`UninstallString`, o `QuietUninstallString` si el usuario elige
//! silencioso; MSI vía `msiexec /x {GUID}`). Nada de borrar carpetas
//! o registro a la fuerza ni «limpieza de restos». El comando se
//! relee del registro al desinstalar (la interfaz solo manda el id de
//! la entrada), se parsea sin shell (`norbanner_core::desinstalar`) y
//! el ejecutable debe existir. Sin admin: el UAC que pida el propio
//! desinstalador es asunto suyo. Las apps de la Tienda (MSIX) no se
//! listan en esta versión: no están en este registro y enumerarlas
//! pide COM de PackageManager; queda anotado en la pestaña.

use std::{path::PathBuf, process::Command};

use serde::Serialize;
use windows::{
    Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
        REG_DWORD, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW,
        RegQueryValueExW,
    },
    core::{HSTRING, PCWSTR},
};

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

/// Una entrada del registro de desinstalación, para la pestaña.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Programa {
    /// `HKLM64|nombre-de-clave`: con esto se relee la entrada.
    pub id: String,
    pub nombre: String,
    pub editor: String,
    pub version: String,
    /// EstimatedSize del registro, en KB (0 = no consta).
    pub tamano_kb: u64,
    /// InstallDate tal cual (`YYYYMMDD` casi siempre; vacío si no).
    pub fecha: String,
    /// DisplayIcon (`ruta,índice`); el icono se pide aparte, perezoso.
    pub icono: String,
    /// Componente del sistema/actualización: oculto por defecto.
    pub sistema: bool,
    /// Es el propio Novanner: confirmación extra en la pestaña.
    pub es_novanner: bool,
    /// Tiene desinstalador silencioso oficial.
    pub silencioso: bool,
    /// Sin UninstallString válido: se lista pero no se puede lanzar.
    pub desinstalable: bool,
}

struct Entrada {
    id: String,
    nombre: String,
    editor: String,
    version: String,
    tamano_kb: u64,
    fecha: String,
    icono: String,
    sistema: bool,
    install_location: String,
    uninstall: String,
    quiet: String,
}

fn vistas() -> [(&'static str, HKEY, u32); 4] {
    [
        ("HKLM64", HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY.0),
        ("HKLM32", HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY.0),
        ("HKCU64", HKEY_CURRENT_USER, KEY_WOW64_64KEY.0),
        ("HKCU32", HKEY_CURRENT_USER, KEY_WOW64_32KEY.0),
    ]
}

/// Abre una clave del registro para leer; `None` si no existe.
fn abrir(raiz: HKEY, ruta: &str, vista: u32) -> Option<HKEY> {
    let mut clave = HKEY::default();
    // SAFETY: la ruta vive durante la llamada; la clave se cierra en
    // `cerrar` por quien la recibe.
    let estado = unsafe {
        RegOpenKeyExW(
            raiz,
            PCWSTR(HSTRING::from(ruta).as_ptr()),
            Some(0),
            windows::Win32::System::Registry::REG_SAM_FLAGS(KEY_READ.0 | vista),
            &mut clave,
        )
    };
    estado.is_ok().then_some(clave)
}

fn cerrar(clave: HKEY) {
    // SAFETY: clave abierta por `abrir`, cerrada una sola vez.
    unsafe {
        let _ = RegCloseKey(clave);
    }
}

fn texto(clave: HKEY, nombre: &str) -> String {
    let nombre_w = HSTRING::from(nombre);
    let mut tipo = REG_VALUE_TYPE(0);
    let mut bytes = 0u32;
    // SAFETY: primera llamada solo mide; la segunda escribe en un
    // búfer del tamaño medido.
    unsafe {
        if RegQueryValueExW(
            clave,
            PCWSTR(nombre_w.as_ptr()),
            None,
            Some(&mut tipo),
            None,
            Some(&mut bytes),
        )
        .is_err()
            || (tipo != REG_SZ && tipo != REG_EXPAND_SZ)
            || bytes == 0
        {
            return String::new();
        }
        let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
        let mut escritos = bytes;
        if RegQueryValueExW(
            clave,
            PCWSTR(nombre_w.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut escritos),
        )
        .is_err()
        {
            return String::new();
        }
        let fin = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..fin]).trim().to_string()
    }
}

fn dword(clave: HKEY, nombre: &str) -> u32 {
    let nombre_w = HSTRING::from(nombre);
    let mut tipo = REG_VALUE_TYPE(0);
    let mut valor = 0u32;
    let mut bytes = 4u32;
    // SAFETY: búfer de 4 bytes para un REG_DWORD.
    unsafe {
        if RegQueryValueExW(
            clave,
            PCWSTR(nombre_w.as_ptr()),
            None,
            Some(&mut tipo),
            Some((&raw mut valor).cast()),
            Some(&mut bytes),
        )
        .is_err()
            || tipo != REG_DWORD
        {
            return 0;
        }
    }
    valor
}

fn leer_entrada(vista: &str, raiz: HKEY, vista_flag: u32, clave_nombre: &str) -> Option<Entrada> {
    let clave = abrir(raiz, &format!(r"{UNINSTALL}\{clave_nombre}"), vista_flag)?;
    let nombre = texto(clave, "DisplayName");
    if nombre.is_empty() {
        cerrar(clave);
        return None;
    }
    let entrada = Entrada {
        id: format!("{vista}|{clave_nombre}"),
        sistema: norbanner_core::desinstalar::es_sistema(
            dword(clave, "SystemComponent") != 0,
            &texto(clave, "ParentKeyName"),
            &texto(clave, "ReleaseType"),
            &nombre,
        ),
        editor: texto(clave, "Publisher"),
        version: texto(clave, "DisplayVersion"),
        tamano_kb: u64::from(dword(clave, "EstimatedSize")),
        fecha: texto(clave, "InstallDate"),
        icono: texto(clave, "DisplayIcon"),
        install_location: texto(clave, "InstallLocation"),
        uninstall: texto(clave, "UninstallString"),
        quiet: texto(clave, "QuietUninstallString"),
        nombre,
    };
    cerrar(clave);
    Some(entrada)
}

fn listar() -> Vec<Entrada> {
    let mut out = Vec::new();
    for (vista, raiz, flag) in vistas() {
        let Some(clave) = abrir(raiz, UNINSTALL, flag) else {
            continue;
        };
        let mut indice = 0u32;
        loop {
            let mut nombre = vec![0u16; 512];
            let mut len = nombre.len() as u32;
            // SAFETY: búfer y longitud válidos; ERROR_NO_MORE_ITEMS
            // termina el bucle.
            let estado = unsafe {
                RegEnumKeyExW(
                    clave,
                    indice,
                    Some(windows::core::PWSTR(nombre.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if estado.is_err() {
                break;
            }
            indice += 1;
            let sub = String::from_utf16_lossy(&nombre[..len as usize]);
            if let Some(entrada) = leer_entrada(vista, raiz, flag, &sub) {
                out.push(entrada);
            }
        }
        cerrar(clave);
    }
    // La misma entrada puede verse en dos vistas (HKCU no redirige):
    // se queda la primera por id de clave+nombre+versión.
    let mut vistos = std::collections::HashSet::new();
    out.retain(|e| {
        vistos.insert(format!(
            "{}|{}|{}",
            e.id.split('|').nth(1).unwrap_or_default(),
            e.nombre.to_lowercase(),
            e.version
        ))
    });
    out.sort_by(|a, b| a.nombre.to_lowercase().cmp(&b.nombre.to_lowercase()));
    out
}

/// La lista para la pestaña. Perezosa: solo se pide al abrirla.
#[tauri::command]
pub async fn listar_programas() -> Result<Vec<Programa>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        listar()
            .into_iter()
            .map(|e| Programa {
                es_novanner: norbanner_core::desinstalar::es_novanner(&e.nombre, &e.editor),
                silencioso: norbanner_core::desinstalar::parsear(&e.quiet).is_some(),
                desinstalable: norbanner_core::desinstalar::parsear(&e.uninstall).is_some()
                    || norbanner_core::desinstalar::parsear(&e.quiet).is_some(),
                id: e.id,
                nombre: e.nombre,
                editor: e.editor,
                version: e.version,
                tamano_kb: e.tamano_kb,
                fecha: e.fecha,
                icono: e.icono,
                sistema: e.sistema,
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Expande `%VAR%` con el entorno del proceso (sin shell).
fn expandir(texto: &str) -> String {
    let mut out = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(inicio) = resto.find('%') {
        out.push_str(&resto[..inicio]);
        let tras = &resto[inicio + 1..];
        match tras.find('%') {
            Some(fin) if fin > 0 => {
                let var = &tras[..fin];
                match std::env::var(var) {
                    Ok(valor) => out.push_str(&valor),
                    Err(_) => {
                        out.push('%');
                        out.push_str(var);
                        out.push('%');
                    }
                }
                resto = &tras[fin + 1..];
            }
            _ => {
                out.push('%');
                resto = tras;
            }
        }
    }
    out.push_str(resto);
    out
}

/// Lanza el desinstalador oficial de la entrada `id`, releída del
/// registro. `silencioso`: usa QuietUninstallString si existe.
#[tauri::command]
pub async fn desinstalar_programa(id: String, silencioso: bool) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (vista, clave_nombre) = id.split_once('|').ok_or("id-invalido")?;
        // La clave es un nombre de subclave, nunca una ruta.
        if clave_nombre.is_empty() || clave_nombre.contains(['\\', '/']) {
            return Err("id-invalido".into());
        }
        let (raiz, flag) = vistas()
            .into_iter()
            .find(|(nombre, _, _)| *nombre == vista)
            .map(|(_, raiz, flag)| (raiz, flag))
            .ok_or("id-invalido")?;
        let entrada = leer_entrada(vista, raiz, flag, clave_nombre).ok_or("ya-no-esta")?;
        let crudo = if silencioso && !entrada.quiet.is_empty() {
            &entrada.quiet
        } else {
            &entrada.uninstall
        };
        let comando =
            norbanner_core::desinstalar::parsear(crudo).ok_or("sin-desinstalador-valido")?;
        let exe = if comando.msi {
            let sistema = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
            PathBuf::from(sistema).join(r"System32\msiexec.exe")
        } else {
            PathBuf::from(expandir(&comando.exe))
        };
        if !exe.is_file() {
            return Err(format!("no-existe:{}", exe.display()));
        }
        let args: Vec<String> = comando.args.iter().map(|a| expandir(a)).collect();
        Command::new(&exe)
            .args(&args)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(entrada.nombre)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Icono de un programa como data URL PNG (32 px), o `None` solo si
/// ni el genérico de Windows se pudo extraer (la pestaña pinta
/// entonces su marcador con la inicial: nunca hueco vacío). Se pide
/// por `id` y la entrada se relee del registro, como al desinstalar.
/// Respaldos en orden (0.7.2, Tony: varios programas sin icono):
/// DisplayIcon → exe del desinstalador → primer .exe/.ico de
/// InstallLocation → caché MSI `C:\\Windows\\Installer\\{GUID}` →
/// icono genérico de aplicación de Windows (shell32). Perezoso: la
/// pestaña los pide de uno en uno para lo visible y los cachea.
#[tauri::command]
pub async fn programa_icono(id: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some((vista, clave_nombre)) = id.split_once('|') else {
            return Ok(None);
        };
        if clave_nombre.is_empty() || clave_nombre.contains(['\\', '/']) {
            return Ok(None);
        }
        let Some((raiz, flag)) = vistas()
            .into_iter()
            .find(|(nombre, _, _)| *nombre == vista)
            .map(|(_, raiz, flag)| (raiz, flag))
        else {
            return Ok(None);
        };
        let Some(entrada) = leer_entrada(vista, raiz, flag, clave_nombre) else {
            return Ok(None);
        };
        // SAFETY: COM para este hilo trabajador (extracción de iconos).
        let _ = unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            )
        };
        let mut candidatos = norbanner_core::desinstalar::candidatos_icono(
            &entrada.icono,
            &entrada.uninstall,
            &entrada.quiet,
        );
        // InstallLocation: primer .exe/.ico de la carpeta (tope de
        // escaneo; es un respaldo, no un inventario).
        let carpeta = expandir(entrada.install_location.trim().trim_matches('"'));
        if !carpeta.is_empty() {
            if let Ok(lectura) = std::fs::read_dir(&carpeta) {
                for archivo in lectura.flatten().take(64) {
                    let ruta = archivo.path();
                    let ext = ruta
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_lowercase();
                    if ext == "exe" || ext == "ico" {
                        candidatos.push((ruta.to_string_lossy().into_owned(), 0));
                        break;
                    }
                }
            }
        }
        // Caché MSI: la clave de desinstalación de un MSI es su GUID y
        // Windows guarda ahí su ProductIcon (ARPPRODUCTICON).
        if clave_nombre.starts_with('{') && clave_nombre.ends_with('}') {
            let sistema = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
            let cache = PathBuf::from(sistema)
                .join("Installer")
                .join(clave_nombre);
            if let Ok(lectura) = std::fs::read_dir(&cache) {
                for archivo in lectura.flatten().take(64) {
                    let ruta = archivo.path();
                    if ruta.is_file() {
                        candidatos.push((ruta.to_string_lossy().into_owned(), 0));
                    }
                }
            }
        }
        // Genérico de aplicación de Windows: último respaldo.
        let sistema = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        candidatos.push((
            PathBuf::from(sistema)
                .join(r"System32\shell32.dll")
                .to_string_lossy()
                .into_owned(),
            2,
        ));
        for (ruta, indice) in candidatos {
            let ruta = expandir(&ruta);
            if ruta.is_empty() || !PathBuf::from(&ruta).is_file() {
                continue;
            }
            let Ok(icono) = norbanner_shell::icons::load_icon_at(&ruta, indice, 32) else {
                continue;
            };
            let mut rgba = icono.bgra.clone();
            for px in rgba.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            let mut png_bytes = Vec::new();
            {
                let mut encoder = png::Encoder::new(&mut png_bytes, icono.width, icono.height);
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                let Ok(mut writer) = encoder.write_header() else {
                    continue;
                };
                if writer.write_image_data(&rgba).is_err() {
                    continue;
                }
            }
            use base64::Engine;
            return Ok(Some(format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(png_bytes)
            )));
        }
        Ok(None)
    })
    .await
    .map_err(|e| e.to_string())?
}
