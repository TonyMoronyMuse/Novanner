//! Novanner by TonyMorony — Rendimiento: debloat de apps preinstaladas.
//!
//! 0.7.4, cosecha de WinUtil (ChrisTitusTech/winutil, MIT),
//! Win11Debloat (Raphire/Win11Debloat, MIT) y Sophia Script
//! (farag2/Sophia-Script-for-Windows, MIT): solo ideas y nombres de
//! paquete revisados en su código fuente. Nada de sus scripts se
//! ejecuta ni se descarga: la desinstalación es el mecanismo oficial
//! de Windows (`Remove-AppxPackage` para el usuario actual) desde el
//! helper elevado, con lista cerrada de paquetes validados.
//!
//! Contrato honesto, distinto del de los tweaks de registro:
//! - Nada se desinstala solo ni viene marcado por defecto; la UI pide
//!   confirmación con los nombres exactos, por app o en grupo.
//! - Antes de desinstalar se guarda en el historial SQLite el
//!   paquete exacto que había (nombre completo y versión), estado
//!   `pending`; después se verifica releyendo que ya no está
//!   (`confirmed`) o queda `failed` visible para reintentar.
//! - NO hay restauración automática del paquete: volver es
//!   reinstalar desde Microsoft Store. El historial lo dice y
//!   «Restaurar todo» nunca finge deshacer un debloat.
//! - Solo el usuario actual: no se toca el paquete aprovisionado
//!   (provisioned), así que un usuario nuevo o una actualización de
//!   características puede traer la app de vuelta. Se dice en la UI.
//! - Lista curada segura: bloat típico de Microsoft y terceros
//!   preinstalado. Nunca componentes del sistema (Store, shell,
//!   búsqueda, seguridad, terminal, recortes, Paint, Bloc de notas,
//!   calculadora, fotos, Xbox/Game Bar…) ni apps que Tony usa
//!   (Spotify, Netflix, Chrome, LightBurn…): ver `PROTECTED` y el
//!   test que lo garantiza.

use crate::engine::Engine;
use crate::sys::{self, Res};
use serde_json::{json, Value};

pub struct DebloatApp {
    /// Id corto estable para la UI y el helper (lista cerrada).
    pub id: &'static str,
    /// Nombre visible exacto que se confirma antes de desinstalar.
    pub name: &'static str,
    /// Nombre de paquete AppX exacto (sin comodines).
    pub package: &'static str,
    pub es: &'static str,
    pub en: &'static str,
}

/// Lista curada 0.7.4. Fuentes: WinUtil `config/appx.json` y
/// Win11Debloat `Config/Apps.json` (recomendación «safe»), recortada
/// a lo que de verdad es bloat en una laptop personal.
pub const APPS: &[DebloatApp] = &[
    DebloatApp { id: "copilot", name: "Microsoft Copilot", package: "Microsoft.Copilot",
        es: "La app Copilot preinstalada. Quitarla no toca el botón de la barra (eso es el ajuste de arriba) ni tu asistente de Novanner.",
        en: "The preinstalled Copilot app. Removing it does not touch the taskbar button (that is the tweak above) or your Novanner assistant." },
    DebloatApp { id: "clipchamp", name: "Clipchamp", package: "Clipchamp.Clipchamp",
        es: "Editor de vídeo web preinstalado; Tony edita con sus herramientas, no con esto.",
        en: "Preinstalled web video editor; you edit with your own tools, not this." },
    DebloatApp { id: "noticias", name: "Noticias (Microsoft Start)", package: "Microsoft.BingNews",
        es: "El feed de noticias de Bing que alimenta Widgets y la búsqueda.",
        en: "The Bing news feed behind Widgets and search." },
    DebloatApp { id: "clima", name: "Clima (MSN Weather)", package: "Microsoft.BingWeather",
        es: "La app de clima de MSN; Novanner ya trae su propio clima.",
        en: "The MSN weather app; Novanner already has its own weather." },
    DebloatApp { id: "obtener-ayuda", name: "Obtener ayuda (Get Help)", package: "Microsoft.GetHelp",
        es: "El asistente de soporte de Microsoft que se abre solo cuando algo falla.",
        en: "Microsoft's support assistant that pops up when something fails." },
    DebloatApp { id: "introduccion", name: "Introducción (Get Started)", package: "Microsoft.Getstarted",
        es: "La guía de bienvenida de Windows; ya conoces tu PC.",
        en: "The Windows welcome guide; you already know your PC." },
    DebloatApp { id: "microsoft-365", name: "Microsoft 365 (Office Hub)", package: "Microsoft.MicrosoftOfficeHub",
        es: "El lanzador promocional de Microsoft 365, no Office en sí.",
        en: "The Microsoft 365 promotional launcher, not Office itself." },
    DebloatApp { id: "solitario", name: "Microsoft Solitaire Collection", package: "Microsoft.MicrosoftSolitaireCollection",
        es: "El solitario con anuncios y suscripción.",
        en: "Solitaire with ads and a subscription." },
    DebloatApp { id: "outlook-nuevo", name: "Outlook (nuevo)", package: "Microsoft.OutlookForWindows",
        es: "El Outlook nuevo que Windows empuja como reemplazo de Correo. Si lo usas para tu correo, no lo quites.",
        en: "The new Outlook Windows pushes as the Mail replacement. If you use it for mail, keep it." },
    DebloatApp { id: "teams", name: "Microsoft Teams (personal)", package: "MSTeams",
        es: "El Teams personal preinstalado (el del botón Chat). El Teams de trabajo/escuela es otro paquete y no se toca.",
        en: "The preinstalled personal Teams (the Chat button one). Work/school Teams is a different package and is not touched." },
    DebloatApp { id: "tareas", name: "Microsoft To Do", package: "Microsoft.Todos",
        es: "La lista de tareas de Microsoft; tus pendientes ya viven en Novanner/Google Tasks.",
        en: "Microsoft's to-do list app; your tasks already live elsewhere." },
    DebloatApp { id: "power-automate", name: "Power Automate", package: "Microsoft.PowerAutomateDesktop",
        es: "Automatización de escritorio para empresas; en casa solo ocupa y despierta.",
        en: "Desktop automation for business; at home it only sits and wakes." },
    DebloatApp { id: "feedback-hub", name: "Centro de opiniones (Feedback Hub)", package: "Microsoft.WindowsFeedbackHub",
        es: "Para enviar opiniones y diagnósticos a Microsoft.",
        en: "For sending feedback and diagnostics to Microsoft." },
    DebloatApp { id: "dev-home", name: "Dev Home", package: "Microsoft.Windows.DevHome",
        es: "El panel de desarrollador de Microsoft; tu taller es OpenCode/Novanner.",
        en: "Microsoft's developer dashboard; your workshop is OpenCode/Novanner." },
    DebloatApp { id: "asistencia-rapida", name: "Asistencia rápida (Quick Assist)", package: "MicrosoftCorporationII.QuickAssist",
        es: "Control remoto de soporte de Microsoft. Si algún día lo necesitas, se reinstala de la Store.",
        en: "Microsoft's remote support tool. Reinstallable from the Store if ever needed." },
    DebloatApp { id: "enlace-movil", name: "Enlace móvil (Phone Link)", package: "Microsoft.YourPhone",
        es: "La conexión con el teléfono de Microsoft. Si enlazas tu POCO con la PC por aquí, no lo quites.",
        en: "Microsoft's phone connection app. If you link your phone to the PC through it, keep it." },
    DebloatApp { id: "peliculas-tv", name: "Películas y TV", package: "Microsoft.ZuneVideo",
        es: "El reproductor/tienda de vídeo de Microsoft.",
        en: "Microsoft's video player/store." },
    DebloatApp { id: "portal-mr", name: "Portal de realidad mixta", package: "Microsoft.MixedReality.Portal",
        es: "Windows Mixed Reality, ya abandonado por Microsoft.",
        en: "Windows Mixed Reality, already abandoned by Microsoft." },
    DebloatApp { id: "skype", name: "Skype", package: "Microsoft.SkypeApp",
        es: "Skype preinstalado; Microsoft ya lo retiró en favor de Teams.",
        en: "Preinstalled Skype; Microsoft retired it in favour of Teams." },
    DebloatApp { id: "mapas", name: "Mapas de Windows", package: "Microsoft.WindowsMaps",
        es: "La app de mapas; con el servicio de mapas en manual, esto sobra.",
        en: "The Windows Maps app; with the maps service on demand, this is spare." },
    DebloatApp { id: "cortana", name: "Cortana", package: "Microsoft.549981C3F5F10",
        es: "Los restos de Cortana, ya sin servicio.",
        en: "The remains of Cortana, its service already gone." },
    DebloatApp { id: "familia", name: "Seguridad familiar (Microsoft Family)", package: "MicrosoftCorporationII.MicrosoftFamily",
        es: "El panel de control parental de Microsoft.",
        en: "Microsoft's parental-control dashboard." },
    DebloatApp { id: "candy-crush", name: "Candy Crush Saga", package: "king.com.CandyCrushSaga",
        es: "Juego promocionado preinstalado de terceros.",
        en: "Preinstalled promoted third-party game." },
    DebloatApp { id: "bubble-witch", name: "Bubble Witch 3 Saga", package: "king.com.BubbleWitch3Saga",
        es: "Juego promocionado preinstalado de terceros.",
        en: "Preinstalled promoted third-party game." },
    DebloatApp { id: "tiktok", name: "TikTok", package: "BytedancePte.Ltd.TikTok",
        es: "App promocionada preinstalada de terceros (el acceso directo de la Store).",
        en: "Preinstalled promoted third-party app (the Store stub)." },
];

/// Paquetes que jamás entran en la lista: componentes del sistema,
/// seguridad, y apps que Tony usa. El test lo garantiza.
pub const PROTECTED: &[&str] = &[
    "Microsoft.WindowsStore", "Microsoft.DesktopAppInstaller",
    "Microsoft.Windows.ShellExperienceHost", "Microsoft.Windows.StartMenuExperienceHost",
    "Microsoft.Windows.Search", "Microsoft.SecHealthUI",
    "Microsoft.WindowsTerminal", "Microsoft.ScreenSketch",
    "Microsoft.Paint", "Microsoft.MSPaint", "Microsoft.WindowsNotepad",
    "Microsoft.WindowsCalculator", "Microsoft.Windows.Photos",
    "Microsoft.ZuneMusic", "Microsoft.GamingApp", "Microsoft.XboxGamingOverlay",
    "Microsoft.XboxGameOverlay", "Microsoft.XboxIdentityProvider",
    "Microsoft.WindowsCamera", "Microsoft.WindowsAlarms",
    "Microsoft.MicrosoftStickyNotes", "Microsoft.WindowsSoundRecorder",
    "Microsoft.WidgetsPlatformRuntime", "MicrosoftWindows.Client.WebExperience",
    "Microsoft.StartExperiencesApp", "Microsoft.BingSearch",
    "SpotifyAB.SpotifyMusic", "4DF9E0F8.Netflix",
];

pub fn find(id: &str) -> Option<&'static DebloatApp> {
    APPS.iter().find(|a| a.id == id)
}

/// Nombres de paquete AppX instalados para el usuario actual, en una
/// sola llamada a PowerShell. En Linux (tests) devuelve error y la UI
/// lo muestra como «no se pudo detectar», nunca como «no instalado».
fn installed_packages() -> Res<Vec<String>> {
    let v = sys::ps(
        "ConvertTo-Json -Compress @(Get-AppxPackage | Select-Object -ExpandProperty Name)",
        120,
    )?;
    Ok(match v {
        Value::Array(items) => items
            .iter()
            .filter_map(|i| i.as_str().map(String::from))
            .collect(),
        Value::String(one) => vec![one],
        _ => Vec::new(),
    })
}

/// Estado para la UI: cada app de la lista con si está instalada
/// (detectado de verdad) y si Novanner ya la desinstaló antes
/// (historial), con su error si el intento falló.
pub fn status(engine: &Engine) -> Value {
    let installed = installed_packages();
    let changes = engine.changes();
    let rows: Vec<Value> = APPS
        .iter()
        .map(|app| {
            let row = changes.iter().find(|c| c.id == format!("debloat:{}", app.id));
            json!({
                "id": app.id, "name": app.name, "package": app.package,
                "es": app.es, "en": app.en,
                "installed": installed.as_ref().ok()
                    .map(|list| list.iter().any(|n| n.eq_ignore_ascii_case(app.package))),
                "history": row.map(|c| json!({
                    "status": c.status, "at": c.applied_at, "error": c.error,
                })),
            })
        })
        .collect();
    json!({
        "apps": rows,
        "detectError": installed.err(),
    })
}

/// Detalle del paquete instalado (nombre completo + versión) o None.
fn package_detail(package: &str) -> Res<Option<Value>> {
    let script = format!(
        "$p = Get-AppxPackage -Name {}; \
         if ($p) {{ ConvertTo-Json -Compress @{{ fullName = $p.PackageFullName; version = [string]$p.Version }} }} \
         else {{ ConvertTo-Json -Compress $null }}",
        sys::quote(package)
    );
    match sys::ps(&script, 120)? {
        Value::Null => Ok(None),
        v => Ok(Some(v)),
    }
}

/// Desinstala las apps pedidas (ids ya validados contra la lista
/// cerrada por `parse_helper_request`). Historial ANTES de
/// desinstalar, verificación releyendo después, resultado honesto
/// por app: desinstalada / ya no estaba / falló con su error.
pub fn remove(engine: &Engine, ids: &[String]) -> Value {
    let mut removed = Vec::new();
    let mut already = Vec::new();
    let mut failed = Vec::new();
    for id in ids {
        let Some(app) = find(id) else {
            failed.push(json!({ "id": id, "error": "unknown-app" }));
            continue;
        };
        let history_id = format!("debloat:{}", app.id);
        let detail = match package_detail(app.package) {
            Ok(Some(detail)) => detail,
            Ok(None) => {
                already.push(app.id);
                crate::store::diag_log(&format!(
                    "debloat: {} ({}) ya no estaba instalado", app.name, app.package));
                continue;
            }
            Err(error) => {
                failed.push(json!({ "id": app.id, "error": error }));
                continue;
            }
        };
        // Historial ANTES de desinstalar: qué paquete exacto había.
        let ops = vec![json!({
            "op": { "kind": "appx", "package": app.package, "name": app.name },
            "prior": { "installed": true, "fullName": detail["fullName"], "version": detail["version"] },
            "result": {},
        })];
        if let Err(error) = engine.record_external(&history_id, &ops, "pending", None) {
            failed.push(json!({ "id": app.id, "error": error }));
            continue;
        }
        let script = format!(
            "Get-AppxPackage -Name {} | Remove-AppxPackage -ErrorAction Stop; \
             ConvertTo-Json -Compress $true",
            sys::quote(app.package)
        );
        let outcome = sys::ps(&script, 300).and_then(|_| match package_detail(app.package) {
            Ok(None) => Ok(()),
            Ok(Some(_)) => Err("sigue-instalado-tras-desinstalar".to_string()),
            Err(error) => Err(error),
        });
        match outcome {
            Ok(()) => {
                let _ = engine.record_external(&history_id, &ops, "confirmed", None);
                removed.push(app.id);
                crate::store::diag_log(&format!(
                    "debloat: {} ({}) desinstalado y verificado; volver = Microsoft Store",
                    app.name, app.package));
            }
            Err(error) => {
                let _ = engine.record_external(&history_id, &ops, "failed", Some(&error));
                failed.push(json!({ "id": app.id, "error": error }));
                crate::store::diag_log(&format!(
                    "debloat: {} ({}) FALLÓ: {error}", app.name, app.package));
            }
        }
    }
    json!({ "removed": removed, "already": already, "failed": failed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lista_segura_sin_protegidos_ni_duplicados() {
        let mut ids: Vec<&str> = APPS.iter().map(|a| a.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), APPS.len(), "ids de debloat duplicados");
        let mut pkgs: Vec<String> = APPS.iter().map(|a| a.package.to_ascii_lowercase()).collect();
        pkgs.sort();
        pkgs.dedup();
        assert_eq!(pkgs.len(), APPS.len(), "paquetes de debloat duplicados");
        for app in APPS {
            assert!(
                !PROTECTED.iter().any(|p| p.eq_ignore_ascii_case(app.package)),
                "{} ({}) está protegido y no puede entrar en debloat",
                app.name, app.package);
            // Sin comodines: el helper solo desinstala paquetes exactos.
            assert!(!app.package.contains('*') && !app.package.contains('?'),
                "{} con comodín", app.package);
            assert!(app.es.len() > 20 && app.en.len() > 20, "{}", app.id);
        }
        // Apps que Tony usa, fuera por nombre también.
        for usado in ["spotify", "netflix", "chrome", "lightburn"] {
            assert!(APPS.iter().all(|a| !a.package.to_ascii_lowercase().contains(usado)),
                "{usado} no puede estar en debloat");
        }
    }

    #[test]
    fn remove_en_linux_falla_visible_sin_fingir() {
        // Sin Windows, detectar el paquete falla: cada app pedida
        // sale en failed con su error, ninguna como desinstalada.
        let db: crate::store::Db = std::sync::Arc::new(std::sync::Mutex::new(
            rusqlite::Connection::open_in_memory().unwrap(),
        ));
        let engine = Engine::new(db);
        let r = remove(&engine, &["copilot".into(), "inventada".into()]);
        assert_eq!(r["removed"], json!([]));
        assert_eq!(r["already"], json!([]));
        assert_eq!(r["failed"].as_array().unwrap().len(), 2);
        assert!(engine.changes().is_empty(), "sin historial fingido");
    }
}
