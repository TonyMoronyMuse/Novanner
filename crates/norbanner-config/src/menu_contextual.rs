//! Novanner 0.7.7: menú contextual configurable.
//!
//! Cada entrada propia de los menús de clic derecho de Novanner
//! (escritorio, widgets, cajas de iconos, iconos, barra y lanzador,
//! bandeja, isla de letras y tarjeta de aplicación de plugin) tiene
//! un id estable `grupo.entrada`. En Configuración › Escritorio ›
//! Menú contextual hay un interruptor por entrada; las apagadas se
//! guardan en `menuOcultas` de `shell.json` (ausente o vacío = todo
//! visible, el comportamiento de siempre) y viajan en la exportación
//! de configuración porque `shell.json` va entero.
//!
//! Novanner 0.7.8: también se pueden apagar las entradas que
//! Windows y otras aplicaciones agregan al clic derecho del
//! escritorio (Abrir en Terminal, Open Git Bash here, Nuevo,
//! Configuración de pantalla…). No están en el catálogo porque
//! dependen de lo instalado: se inventarían en vivo del menú que
//! Windows construye para el fondo del escritorio y cada una
//! recibe un id dinámico `windows.<verbo-o-etiqueta>` (ver
//! [`id_externa`]), que se guarda en el mismo `menuOcultas` y
//! viaja en exportar/importar. Apagarla solo la oculta del menú
//! que dibuja Novanner: no se toca ninguna clave del registro de
//! terceros, así que en el Explorer original sigue saliendo.
//! Tampoco las listas dinámicas (estilos, colores, fuentes,
//! categorías, servidores de letra concretos): se apaga su submenú
//! entero, no cada valor.

/// Grupos del menú contextual y sus entradas, en el orden en que
/// Configuración los muestra. La shell etiqueta cada entrada que
/// construye con uno de estos ids (o `""` para valores dinámicos) y
/// el filtrado vive en `apps/shell/src/menu.rs`.
pub const GRUPOS: &[(&str, &[&str])] = &[
    (
        "escritorio",
        &[
            "escritorio.anadir-widget",
            "escritorio.editar",
            "escritorio.mostrar-iconos",
            "escritorio.widgets-solapados",
            "escritorio.marco-neon",
            "escritorio.cristal-liquido",
            "escritorio.organizar",
            "escritorio.organizar-libre",
            "escritorio.organizar-categorias",
            "escritorio.organizar-nombre",
            "escritorio.organizar-tipo",
            "escritorio.actualizar",
            "escritorio.carpeta-escritorio",
            "escritorio.cambiar-fondo",
            "escritorio.fondo-animado",
            "escritorio.quitar-fondo-animado",
            "escritorio.sincronizar-disenos",
            "escritorio.ajustes",
        ],
    ),
    (
        "widget",
        &[
            "widget.estilo",
            "widget.profundidad",
            "widget.mover-fecha",
            "widget.mostrar",
            "widget.color",
            "widget.fondo",
            "widget.fuente",
            "widget.letra-fuente",
            "widget.ritmo-goteo",
            "widget.inclinacion",
            "widget.inclinacion-vertical",
            "widget.traer-frente",
            "widget.enviar-atras",
            "widget.editar",
            "widget.carpeta-notas",
            "widget.quitar",
        ],
    ),
    (
        "caja",
        &[
            "caja.renombrar",
            "caja.columnas",
            "caja.fondo",
            "caja.contraer",
            "caja.colocar-auto",
            "caja.bloquear",
            "caja.autoocultar",
        ],
    ),
    (
        "icono",
        &[
            "icono.mover-categoria",
            "icono.categoria-automatica",
            "icono.anclar-barra",
            "icono.vaciar-papelera",
        ],
    ),
    (
        "barra",
        &[
            "barra.anclar",
            "barra.ejecutar-admin",
            "barra.carpeta-apps",
            "barra.nueva-ventana",
            "barra.mover-monitor",
            "barra.traer-monitor",
            "barra.cerrar-ventana",
            "barra.finalizar-tarea",
            "barra.anclar-acceso",
            "barra.intercambiar-nombre",
            "barra.administrador-tareas",
            "barra.renombrar-categoria",
            "barra.renombrar-carpeta",
            "barra.eliminar-carpeta",
        ],
    ),
    (
        "bandeja",
        &[
            "bandeja.abrir",
            "bandeja.menu-app",
            "bandeja.mostrar-carpeta",
            "bandeja.cerrar",
        ],
    ),
    ("letra", &["letra.fuente", "letra.buscar-otra-vez"]),
    (
        "plugin-app",
        &[
            "plugin-app.cambiar",
            "plugin-app.modo-auto",
            "plugin-app.modo-interactivo",
            "plugin-app.vista-viva",
            "plugin-app.mostrar-barra",
            "plugin-app.ventana-normal",
            "plugin-app.cerrar-app",
            "plugin-app.quitar-tarjeta",
        ],
    ),
];

/// Todas las entradas configurables, sin grupos.
#[must_use]
pub fn entradas() -> impl Iterator<Item = &'static str> {
    GRUPOS.iter().flat_map(|(_, ids)| ids.iter().copied())
}

/// Si `id` es una entrada conocida del catálogo.
#[must_use]
pub fn es_valida(id: &str) -> bool {
    entradas().any(|known| known == id)
}

/// Si la entrada `id` se muestra con estas ocultas. `""` es un valor
/// dinámico (un estilo, una fuente…): siempre se muestra, lo que se
/// apaga es su submenú. Un id desconocido también se muestra: una
/// config de una versión futura no debe esconder entradas de esta.
#[must_use]
pub fn visible(ocultas: &[String], id: &str) -> bool {
    id.is_empty() || !ocultas.iter().any(|oculta| oculta == id)
}

/// Deja solo ids conocidos, sin repetidos y en orden de catálogo
/// (las externas dinámicas, detrás, ordenadas): lo que se guarda
/// en `menuOcultas` tras cargar o importar.
#[must_use]
pub fn sanitizar(ocultas: &[String]) -> Vec<String> {
    let mut out: Vec<String> = entradas()
        .filter(|id| ocultas.iter().any(|oculta| oculta == id))
        .map(str::to_string)
        .collect();
    let mut externas: Vec<&str> = ocultas
        .iter()
        .map(String::as_str)
        .filter(|id| es_externa(id))
        .collect();
    externas.sort_unstable();
    externas.dedup();
    out.extend(externas.iter().map(|id| (*id).to_string()));
    out
}

/// Prefijo de los ids dinámicos de entradas de Windows y de otras
/// aplicaciones en el clic derecho del escritorio (0.7.8).
pub const PREFIJO_EXTERNA: &str = "windows.";

/// Si `id` es un id externo bien formado (`windows.<slug>`).
#[must_use]
pub fn es_externa(id: &str) -> bool {
    id.strip_prefix(PREFIJO_EXTERNA).is_some_and(|slug| {
        !slug.is_empty()
            && slug.len() <= 80
            && !slug.starts_with('-')
            && !slug.ends_with('-')
            && slug
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    })
}

/// El id dinámico de una entrada externa: `windows.` + el verbo
/// canónico que Windows da para el comando (`GCS_VERBW`, estable
/// entre idiomas: `new`, `display`, `personalize`…) o, si la
/// extensión no da verbo, su etiqueta visible. `None` si ni el
/// verbo ni la etiqueta dejan un slug utilizable. La shell (al
/// dibujar el menú) y Configuración (al inventariar) derivan el
/// id con esta misma función, así que coinciden siempre.
#[must_use]
pub fn id_externa(verbo: &str, etiqueta: &str) -> Option<String> {
    let slug = slugificar(verbo);
    let slug = if slug.is_empty() {
        slugificar(etiqueta)
    } else {
        slug
    };
    (!slug.is_empty()).then(|| format!("{PREFIJO_EXTERNA}{slug}"))
}

/// Minúsculas ASCII con guiones: lo demás se pliega a `-` (los
/// acentos se pierden: «Configuración» → `configuraci-n`, feo pero
/// estable y único en la práctica; el verbo manda cuando existe).
fn slugificar(texto: &str) -> String {
    let mut out = String::new();
    for c in texto.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= 80 {
            break;
        }
    }
    out.trim_end_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogo_sin_duplicados_y_con_grupo() {
        let ids: Vec<&str> = entradas().collect();
        let mut unicos = ids.clone();
        unicos.sort_unstable();
        unicos.dedup();
        assert_eq!(ids.len(), unicos.len(), "ids duplicados en el catálogo");
        for (grupo, entradas) in GRUPOS {
            for id in *entradas {
                assert!(
                    id.starts_with(&format!("{grupo}.")),
                    "{id} no pertenece a {grupo}"
                );
            }
        }
        // 73 interruptores: escritorio 18, widget 16, caja 7,
        // icono 4, barra/lanzador 14, bandeja 4, letra 2, plugin 8.
        assert_eq!(ids.len(), 73);
    }

    #[test]
    fn visible_por_defecto_y_oculta_solo_la_elegida() {
        assert!(visible(&[], "escritorio.editar"));
        let ocultas = vec!["escritorio.editar".to_string()];
        assert!(!visible(&ocultas, "escritorio.editar"));
        assert!(visible(&ocultas, "escritorio.ajustes"));
        // Valores dinámicos y ids de otra versión: siempre visibles.
        assert!(visible(&ocultas, ""));
        assert!(visible(&ocultas, "futuro.algo"));
    }

    #[test]
    fn sanitizar_quita_desconocidas_y_repetidas() {
        let ocultas = vec![
            "widget.quitar".to_string(),
            "no.existe".to_string(),
            "widget.quitar".to_string(),
            "escritorio.editar".to_string(),
        ];
        assert_eq!(
            sanitizar(&ocultas),
            ["escritorio.editar", "widget.quitar"],
            "orden de catálogo, sin repetidas ni desconocidas"
        );
        assert!(sanitizar(&[]).is_empty());
    }

    #[test]
    fn externas_id_por_verbo_o_etiqueta_y_sanitizar_las_conserva() {
        // El verbo canónico manda (estable entre idiomas).
        assert_eq!(id_externa("New", "Nuevo").as_deref(), Some("windows.new"));
        assert_eq!(
            id_externa("Display", "Configuración de pantalla").as_deref(),
            Some("windows.display")
        );
        assert_eq!(
            id_externa("Personalize", "Personalizar").as_deref(),
            Some("windows.personalize")
        );
        // Sin verbo, la etiqueta visible.
        assert_eq!(
            id_externa("", "Open Git Bash here").as_deref(),
            Some("windows.open-git-bash-here")
        );
        assert_eq!(
            id_externa("", "Open with Visual Studio").as_deref(),
            Some("windows.open-with-visual-studio")
        );
        assert_eq!(id_externa("", "WizTree").as_deref(), Some("windows.wiztree"));
        assert_eq!(id_externa("", "  ").as_deref(), None);
        assert_eq!(id_externa("...", "").as_deref(), None);
        // Bien formadas sí, inventadas no.
        assert!(es_externa("windows.open-git-bash-here"));
        assert!(!es_externa("windows."));
        assert!(!es_externa("windows.Con Mayúsculas"));
        assert!(!es_externa("windows.-mal"));
        assert!(!es_externa("escritorio.editar"));
        // Sanitizar: catálogo primero, externas detrás sin repetir;
        // una externa de una app ya desinstalada se conserva (si
        // vuelve, sigue apagada; y se puede reactivar).
        let ocultas = vec![
            "windows.wiztree".to_string(),
            "widget.quitar".to_string(),
            "windows.wiztree".to_string(),
            "windows.mal formado".to_string(),
            "windows.new".to_string(),
        ];
        assert_eq!(
            sanitizar(&ocultas),
            ["widget.quitar", "windows.new", "windows.wiztree"]
        );
        // visible() ya las respeta por id exacto.
        assert!(!visible(&ocultas, "windows.wiztree"));
        assert!(visible(&ocultas, "windows.nvidia-app"));
    }
}
