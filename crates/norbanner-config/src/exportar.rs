//! Novanner 0.7.6: exportar e importar toda la configuración en
//! un solo archivo JSON, desde Configuración › General.
//!
//! **Qué incluye**: `shell.json` entero (tema/apariencia, barra,
//! escritorio y widgets con sus instancias, Gaming —mira, presets
//! y FPS—, Rendimiento y el modo ligero Auto/Ligero/Completo) y la
//! configuración de cada plugin (`plugins\<id>\config.json` y
//! `plugins\<id>\instancias\<instancia>.json`).
//!
//! **Qué NO incluye, a propósito**: sesiones ni cookies WebView2
//! (`webview\`), credenciales ni tokens (las claves con nombre de
//! secreto se quitan de la config de plugins al exportar y al
//! importar), el historial SQLite de Rendimiento/Gaming
//! (`performance\performance.sqlite`: tweaks aplicados, biblioteca
//! de juegos y limpiezas), notas, historial de lanzamientos,
//! cachés ni el código de los plugins (manifest/HTML: importar
//! nunca ejecuta nada del archivo; un plugin no instalado se
//! instala aparte y su config ya estará esperándolo).
//!
//! **Importar** valida antes de tocar nada: formato y versión,
//! tamaño, esquema de `shell.json`, ids de plugin/instancia sin
//! rutas (`..`, separadores) y objetos JSON acotados. Si algo no
//! cuadra, error claro y ni un byte cambiado. Antes de reemplazar
//! se guarda un respaldo con fecha en
//! `%APPDATA%\Novanner\respaldos-config\respaldo-<fecha>\` con la
//! configuración actual completa (shell + plugins).

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Map, Value};

use crate::Config;

pub const FORMATO: &str = "novanner-config";
pub const VERSION_FORMATO: u64 = 1;
/// Tamaño máximo del archivo importado.
pub const MAX_BYTES: usize = 5 * 1024 * 1024;
const MAX_PLUGINS: usize = 64;
const MAX_INSTANCIAS: usize = 64;
const MAX_CONFIG_BYTES: usize = 256 * 1024;

/// La config de un plugin: la suya y la de cada instancia.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PluginExportado {
    pub config: Option<Value>,
    pub instancias: BTreeMap<String, Value>,
}

/// Un archivo validado, listo para importar.
#[derive(Clone, Debug, PartialEq)]
pub struct Importacion {
    pub shell: Config,
    pub plugins: BTreeMap<String, PluginExportado>,
    /// Versión de Novanner que exportó (para el diálogo).
    pub version_app: String,
    /// Fecha ISO de la exportación (para el diálogo).
    pub exportado: String,
}

impl Importacion {
    #[must_use]
    pub fn instancias(&self) -> usize {
        self.plugins.values().map(|p| p.instancias.len()).sum()
    }
}

/// Un id de plugin o instancia seguro como nombre de carpeta/
/// archivo: sin separadores ni `..`, acotado.
#[must_use]
pub fn segmento_seguro(nombre: &str) -> bool {
    !nombre.is_empty()
        && nombre.len() <= 64
        && nombre != "."
        && nombre != ".."
        && nombre
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !nombre.starts_with('.')
}

/// Quita claves con nombre de secreto, a cualquier profundidad:
/// la exportación no lleva credenciales ni tokens.
fn sin_secretos(valor: &mut Value) {
    const SECRETOS: &[&str] = &[
        "token",
        "password",
        "contrasena",
        "contraseña",
        "secret",
        "secreto",
        "cookie",
        "authorization",
        "api_key",
        "apikey",
        "credential",
        "credencial",
    ];
    match valor {
        Value::Object(mapa) => {
            mapa.retain(|clave, _| {
                let clave = clave.to_lowercase();
                !SECRETOS.iter().any(|s| clave.contains(s))
            });
            for hijo in mapa.values_mut() {
                sin_secretos(hijo);
            }
        }
        Value::Array(lista) => {
            for hijo in lista {
                sin_secretos(hijo);
            }
        }
        _ => {}
    }
}

fn leer_objeto_json(path: &Path) -> Result<Option<Value>, String> {
    let texto = match fs::read_to_string(path) {
        Ok(texto) => texto,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("No se pudo leer {}: {error}", path.display())),
    };
    if texto.len() > MAX_CONFIG_BYTES {
        return Err(format!(
            "{} es demasiado grande para exportarlo ({} bytes)",
            path.display(),
            texto.len()
        ));
    }
    let mut valor: Value = serde_json::from_str(texto.trim_start_matches('\u{feff}'))
        .map_err(|error| format!("{} no es JSON válido: {error}", path.display()))?;
    if !valor.is_object() {
        return Err(format!("{} no contiene un objeto JSON", path.display()));
    }
    sin_secretos(&mut valor);
    Ok(Some(valor))
}

/// Lee la configuración de `data_dir` y la deja en el texto del
/// archivo de exportación (un solo JSON).
pub fn exportar(
    data_dir: &Path,
    version_app: &str,
    exportado_iso: &str,
) -> Result<String, String> {
    let shell = crate::load(&data_dir.join("shell.json"))
        .map_err(|error| format!("No se pudo leer la configuración actual: {error}"))?
        .unwrap_or_default();
    let mut plugins = Map::new();
    let plugins_dir = data_dir.join("plugins");
    if let Ok(entradas) = fs::read_dir(&plugins_dir) {
        let mut ids: Vec<String> = entradas
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|id| segmento_seguro(id))
            .collect();
        ids.sort();
        for id in ids.into_iter().take(MAX_PLUGINS) {
            let dir = plugins_dir.join(&id);
            let config = leer_objeto_json(&dir.join("config.json"))?;
            let mut instancias = Map::new();
            if let Ok(archivos) = fs::read_dir(dir.join("instancias")) {
                let mut nombres: Vec<String> = archivos
                    .flatten()
                    .filter_map(|e| {
                        let nombre = e.file_name().to_string_lossy().into_owned();
                        nombre.strip_suffix(".json").map(str::to_string)
                    })
                    .filter(|n| segmento_seguro(n))
                    .collect();
                nombres.sort();
                for nombre in nombres.into_iter().take(MAX_INSTANCIAS) {
                    if let Some(valor) =
                        leer_objeto_json(&dir.join("instancias").join(format!("{nombre}.json")))?
                    {
                        instancias.insert(nombre, valor);
                    }
                }
            }
            if config.is_some() || !instancias.is_empty() {
                let mut plugin = Map::new();
                plugin.insert("config".into(), config.unwrap_or(Value::Null));
                plugin.insert("instancias".into(), Value::Object(instancias));
                plugins.insert(id, Value::Object(plugin));
            }
        }
    }
    let mut raiz = Map::new();
    raiz.insert("formato".into(), Value::String(FORMATO.into()));
    raiz.insert("versionFormato".into(), Value::from(VERSION_FORMATO));
    raiz.insert("app".into(), Value::String("Novanner by TonyMorony".into()));
    raiz.insert("versionApp".into(), Value::String(version_app.into()));
    raiz.insert("exportado".into(), Value::String(exportado_iso.into()));
    raiz.insert(
        "shell".into(),
        serde_json::to_value(shell).map_err(|error| error.to_string())?,
    );
    raiz.insert("plugins".into(), Value::Object(plugins));
    serde_json::to_string_pretty(&Value::Object(raiz)).map_err(|error| error.to_string())
}

fn objeto_acotado(valor: &Value, que: &str) -> Result<Value, String> {
    if !valor.is_object() {
        return Err(format!("{que} no es un objeto JSON; no se importó nada"));
    }
    let texto = serde_json::to_string(valor).map_err(|error| error.to_string())?;
    if texto.len() > MAX_CONFIG_BYTES {
        return Err(format!("{que} es demasiado grande; no se importó nada"));
    }
    let mut valor = valor.clone();
    sin_secretos(&mut valor);
    Ok(valor)
}

/// Valida el archivo entero sin tocar nada. Cualquier problema es
/// un error claro en español y la configuración queda como estaba.
pub fn validar(bytes: &[u8]) -> Result<Importacion, String> {
    if bytes.len() > MAX_BYTES {
        return Err(format!(
            "El archivo es demasiado grande ({} bytes; máximo {MAX_BYTES}); no se importó nada",
            bytes.len()
        ));
    }
    let texto = std::str::from_utf8(bytes)
        .map_err(|_| "El archivo no es texto UTF-8; no se importó nada".to_string())?;
    let raiz: Value = serde_json::from_str(texto.trim_start_matches('\u{feff}'))
        .map_err(|error| format!("El archivo no es JSON válido ({error}); no se importó nada"))?;
    let raiz = raiz
        .as_object()
        .ok_or("El archivo no contiene un objeto JSON; no se importó nada")?;
    if raiz.get("formato").and_then(Value::as_str) != Some(FORMATO) {
        return Err(
            "Este archivo no es una configuración exportada de Novanner; no se importó nada"
                .into(),
        );
    }
    let version = raiz
        .get("versionFormato")
        .and_then(Value::as_u64)
        .ok_or("Falta la versión del formato; no se importó nada")?;
    if version != VERSION_FORMATO {
        return Err(format!(
            "El archivo es del formato v{version} y esta versión de Novanner entiende el v{VERSION_FORMATO}; no se importó nada"
        ));
    }
    let shell_valor = raiz
        .get("shell")
        .filter(|v| v.is_object())
        .ok_or("Falta la configuración principal (shell); no se importó nada")?;
    let shell: Config = serde_json::from_value(shell_valor.clone()).map_err(|error| {
        format!("La configuración principal no encaja en el esquema ({error}); no se importó nada")
    })?;
    let shell = shell.sanitized();
    let mut plugins = BTreeMap::new();
    if let Some(plugins_valor) = raiz.get("plugins") {
        let plugins_obj = plugins_valor
            .as_object()
            .ok_or("La parte de plugins no es un objeto; no se importó nada")?;
        if plugins_obj.len() > MAX_PLUGINS {
            return Err("Demasiados plugins en el archivo; no se importó nada".into());
        }
        for (id, plugin) in plugins_obj {
            if !segmento_seguro(id) {
                return Err(format!(
                    "Id de plugin no válido («{id}»); no se importó nada"
                ));
            }
            let plugin = plugin
                .as_object()
                .ok_or_else(|| format!("El plugin «{id}» no es un objeto; no se importó nada"))?;
            let config = match plugin.get("config") {
                None | Some(Value::Null) => None,
                Some(valor) => Some(objeto_acotado(valor, &format!("La config de «{id}»"))?),
            };
            let mut instancias = BTreeMap::new();
            if let Some(instancias_valor) = plugin.get("instancias") {
                let instancias_obj = instancias_valor.as_object().ok_or_else(|| {
                    format!("Las instancias de «{id}» no son un objeto; no se importó nada")
                })?;
                if instancias_obj.len() > MAX_INSTANCIAS {
                    return Err(format!(
                        "Demasiadas instancias de «{id}»; no se importó nada"
                    ));
                }
                for (nombre, valor) in instancias_obj {
                    if !segmento_seguro(nombre) {
                        return Err(format!(
                            "Nombre de instancia no válido («{nombre}»); no se importó nada"
                        ));
                    }
                    instancias.insert(
                        nombre.clone(),
                        objeto_acotado(valor, &format!("La instancia «{nombre}» de «{id}»"))?,
                    );
                }
            }
            plugins.insert(id.clone(), PluginExportado { config, instancias });
        }
    }
    Ok(Importacion {
        shell,
        plugins,
        version_app: raiz
            .get("versionApp")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .chars()
            .take(32)
            .collect(),
        exportado: raiz
            .get("exportado")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .chars()
            .take(40)
            .collect(),
    })
}

fn escribir_atomico(path: &Path, texto: &str) -> Result<(), String> {
    if let Some(padre) = path.parent() {
        fs::create_dir_all(padre)
            .map_err(|error| format!("No se pudo crear {}: {error}", padre.display()))?;
    }
    let temporal = path.with_extension("json.importando");
    fs::write(&temporal, texto)
        .map_err(|error| format!("No se pudo escribir {}: {error}", temporal.display()))?;
    fs::rename(&temporal, path)
        .map_err(|error| format!("No se pudo dejar {} en su sitio: {error}", path.display()))
}

fn copiar_si_existe(desde: &Path, hasta: &Path) -> Result<(), String> {
    if desde.is_file() {
        if let Some(padre) = hasta.parent() {
            fs::create_dir_all(padre).map_err(|error| error.to_string())?;
        }
        fs::copy(desde, hasta).map_err(|error| {
            format!(
                "No se pudo respaldar {}: {error}; no se importó nada",
                desde.display()
            )
        })?;
    }
    Ok(())
}

/// Respalda la configuración actual en
/// `respaldos-config\respaldo-<sello>\` y devuelve esa carpeta.
/// Solo config: shell.json y config/instancias de plugins.
fn respaldar(data_dir: &Path, sello: &str) -> Result<PathBuf, String> {
    let respaldo = data_dir
        .join("respaldos-config")
        .join(format!("respaldo-{sello}"));
    fs::create_dir_all(&respaldo)
        .map_err(|error| format!("No se pudo crear el respaldo: {error}; no se importó nada"))?;
    let shell = data_dir.join("shell.json");
    if shell.is_file() {
        copiar_si_existe(&shell, &respaldo.join("shell.json"))?;
    } else {
        // Sin shell.json aún: el respaldo deja constancia de los
        // valores por defecto que había.
        let texto = serde_json::to_string_pretty(&Config::default())
            .map_err(|error| error.to_string())?;
        fs::write(respaldo.join("shell.json"), texto)
            .map_err(|error| format!("No se pudo crear el respaldo: {error}"))?;
    }
    let plugins_dir = data_dir.join("plugins");
    if let Ok(entradas) = fs::read_dir(&plugins_dir) {
        for entrada in entradas.flatten() {
            let id = entrada.file_name().to_string_lossy().into_owned();
            if !entrada.path().is_dir() || !segmento_seguro(&id) {
                continue;
            }
            let destino = respaldo.join("plugins").join(&id);
            copiar_si_existe(
                &entrada.path().join("config.json"),
                &destino.join("config.json"),
            )?;
            if let Ok(archivos) = fs::read_dir(entrada.path().join("instancias")) {
                for archivo in archivos.flatten() {
                    let nombre = archivo.file_name().to_string_lossy().into_owned();
                    if nombre.ends_with(".json") {
                        copiar_si_existe(
                            &archivo.path(),
                            &destino.join("instancias").join(&nombre),
                        )?;
                    }
                }
            }
        }
    }
    Ok(respaldo)
}

/// Importa un archivo ya validado: primero el respaldo con fecha,
/// después el reemplazo. `shell.json` se reemplaza entero; de los
/// plugins incluidos se reemplaza su config y sus instancias (las
/// instancias que ya no vienen se retiran); los plugins que no
/// vienen en el archivo no se tocan. Devuelve la carpeta del
/// respaldo.
pub fn importar(
    data_dir: &Path,
    importacion: &Importacion,
    sello: &str,
) -> Result<PathBuf, String> {
    let respaldo = respaldar(data_dir, sello)?;
    crate::save(&data_dir.join("shell.json"), &importacion.shell)
        .map_err(|error| format!("No se pudo guardar la configuración importada: {error}"))?;
    for (id, plugin) in &importacion.plugins {
        let dir = data_dir.join("plugins").join(id);
        if let Some(config) = &plugin.config {
            let texto =
                serde_json::to_string_pretty(config).map_err(|error| error.to_string())?;
            escribir_atomico(&dir.join("config.json"), &texto)?;
        }
        let instancias_dir = dir.join("instancias");
        // Instancias que ya no vienen en el archivo: fuera (su
        // copia quedó en el respaldo).
        if let Ok(archivos) = fs::read_dir(&instancias_dir) {
            for archivo in archivos.flatten() {
                let nombre = archivo.file_name().to_string_lossy().into_owned();
                if let Some(instancia) = nombre.strip_suffix(".json")
                    && !plugin.instancias.contains_key(instancia)
                {
                    let _ = fs::remove_file(archivo.path());
                }
            }
        }
        for (nombre, valor) in &plugin.instancias {
            let texto = serde_json::to_string_pretty(valor).map_err(|error| error.to_string())?;
            escribir_atomico(&instancias_dir.join(format!("{nombre}.json")), &texto)?;
        }
    }
    Ok(respaldo)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carpeta(nombre: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "novanner-exportar-test-{}-{nombre}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn config_variada() -> Config {
        let mut config = Config::default();
        config.theme.source_color = "#E61414".into();
        config.theme.liquid_glass = true;
        config.appearance.light_mode = "ligero".into();
        // 0.7.7: menú contextual configurable y subpestañas recordadas
        // viajan dentro de shell.json.
        config.menu_ocultas = vec![
            "escritorio.editar".into(),
            "anadir-widget.clock".into(),
            "widget.quitar".into(),
            // 0.7.9: un widget de plugin apagado también viaja.
            "anadir-widget.plugin-pagina-web".into(),
        ];
        config
            .settings_tabs
            .insert("bar".into(), "reloj".into());
        // 0.7.9: orientación y lado de expansión por categoría
        // también viajan en shell.json.
        config.desktop.fences.insert(
            "games".into(),
            crate::FenceSetting {
                auto_hide: true,
                orientation: "horizontal".into(),
                expand: "left".into(),
                ..crate::FenceSetting::default()
            },
        );
        // 0.8.1: orden y tarjetas apagadas del panel viajan.
        config.dashboard.cards = vec!["media".into(), "weather".into()];
        config.dashboard.hidden_cards = vec!["shelf".into(), "mascot".into()];
        config.bar.side = crate::Side::Top;
        config.gaming.fps.enabled = true;
        config.desktop.widgets.push(crate::Widget {
            kind: "plugin".into(),
            plugin: "pagina-web".into(),
            instancia: "principal".into(),
            ..crate::Widget::default()
        });
        config.sanitized()
    }

    fn poblar(dir: &Path) {
        crate::save(&dir.join("shell.json"), &config_variada()).unwrap();
        let plugin = dir.join("plugins").join("pagina-web");
        fs::create_dir_all(plugin.join("instancias")).unwrap();
        fs::write(
            plugin.join("config.json"),
            r#"{"url":"https://example.com","token":"no-debe-viajar"}"#,
        )
        .unwrap();
        fs::write(
            plugin.join("instancias").join("principal.json"),
            r#"{"url":"https://muse.ai","zoom":110}"#,
        )
        .unwrap();
        // Lo que nunca viaja: sesión WebView2 e historial SQLite.
        fs::create_dir_all(dir.join("webview")).unwrap();
        fs::write(dir.join("webview").join("Cookies"), "secreto").unwrap();
        fs::create_dir_all(dir.join("performance")).unwrap();
        fs::write(dir.join("performance").join("performance.sqlite"), "db").unwrap();
    }

    #[test]
    fn round_trip_exportar_importar_en_limpio() {
        let origen = carpeta("origen");
        poblar(&origen);
        let texto = exportar(&origen, "0.7.6", "2026-12-22T10:00:00Z").unwrap();
        assert!(!texto.contains("no-debe-viajar"), "sin tokens");
        assert!(!texto.contains("Cookies"), "sin sesiones");
        assert!(!texto.contains("performance.sqlite"), "sin historial");

        let destino = carpeta("destino");
        let importacion = validar(texto.as_bytes()).unwrap();
        assert_eq!(importacion.version_app, "0.7.6");
        assert_eq!(importacion.instancias(), 1);
        let respaldo = importar(&destino, &importacion, "20261222-100000").unwrap();
        // Respaldo creado antes de reemplazar (config por defecto).
        assert!(respaldo.join("shell.json").is_file());

        let cargada = crate::load(&destino.join("shell.json")).unwrap().unwrap();
        assert_eq!(cargada, config_variada());
        let instancia = fs::read_to_string(
            destino
                .join("plugins/pagina-web/instancias/principal.json"),
        )
        .unwrap();
        assert!(instancia.contains("muse.ai"));
        // Reexportar el destino da la misma configuración efectiva.
        let texto2 = exportar(&destino, "0.7.6", "2026-12-22T10:00:00Z").unwrap();
        assert_eq!(validar(texto2.as_bytes()).unwrap().shell, config_variada());
    }

    #[test]
    fn importar_respalda_lo_actual_antes_de_reemplazar() {
        let dir = carpeta("respaldo");
        poblar(&dir);
        // Importar una config distinta (por defecto, sin plugins).
        let otro = carpeta("otro");
        let texto = exportar(&otro, "0.7.6", "2026-12-22T11:00:00Z").unwrap();
        let importacion = validar(texto.as_bytes()).unwrap();
        let respaldo = importar(&dir, &importacion, "20261222-110000").unwrap();
        let respaldada = crate::load(&respaldo.join("shell.json")).unwrap().unwrap();
        assert_eq!(respaldada, config_variada());
        assert!(
            respaldo
                .join("plugins/pagina-web/instancias/principal.json")
                .is_file()
        );
        // Y la vigente es la importada.
        let vigente = crate::load(&dir.join("shell.json")).unwrap().unwrap();
        assert_eq!(vigente, Config::default().sanitized());
    }

    #[test]
    fn archivo_invalido_no_toca_nada() {
        let dir = carpeta("invalido");
        poblar(&dir);
        let antes = fs::read_to_string(dir.join("shell.json")).unwrap();
        for malo in [
            "no es json",
            r#"{"formato":"otro","versionFormato":1,"shell":{}}"#,
            r#"{"formato":"novanner-config","versionFormato":99,"shell":{}}"#,
            r#"{"formato":"novanner-config","versionFormato":1}"#,
            r#"{"formato":"novanner-config","versionFormato":1,"shell":{"bar":{"side":"diagonal"}}}"#,
            // Path traversal en id de plugin e instancia.
            r#"{"formato":"novanner-config","versionFormato":1,"shell":{},"plugins":{"../fuera":{"config":{}}}}"#,
            r#"{"formato":"novanner-config","versionFormato":1,"shell":{},"plugins":{"pagina-web":{"instancias":{"../../shell":{"url":"x"}}}}}"#,
            r#"{"formato":"novanner-config","versionFormato":1,"shell":{},"plugins":{"pagina-web":{"config":"no-objeto"}}}"#,
        ] {
            let error = validar(malo.as_bytes()).unwrap_err();
            assert!(error.contains("no se importó nada"), "{error}");
        }
        // Ni shell.json ni respaldo: validar no escribe.
        assert_eq!(fs::read_to_string(dir.join("shell.json")).unwrap(), antes);
        assert!(!dir.join("respaldos-config").exists());
    }

    #[test]
    fn segmentos_seguros() {
        assert!(segmento_seguro("pagina-web"));
        assert!(segmento_seguro("principal"));
        assert!(!segmento_seguro(".."));
        assert!(!segmento_seguro("../shell"));
        assert!(!segmento_seguro("a/b"));
        assert!(!segmento_seguro("a\\b"));
        assert!(!segmento_seguro(""));
        assert!(!segmento_seguro(".oculto"));
    }
}
