//! 0.8.1: la lógica pura de qué submenú del menú contextual
//! debe estar abierto, separada del dibujo (`popup.rs`) para
//! poder probarla sin Windows.
//!
//! El fallo de la 0.8.0 (captura de Tony): «Columnas»
//! resaltado pero desplegado el submenú de «Fondo». La causa
//! estaba en `popup.rs`: al mover el ratón se marcaba primero
//! el hover nuevo y después se comprobaba «¿ya está abierto
//! el submenú de esta fila?» mirando ese mismo hover recién
//! puesto, así que con cualquier submenú abierto la respuesta
//! era siempre sí y nunca se programaba abrir el de la fila
//! nueva. Aquí la decisión se toma con datos explícitos: qué
//! fila tiene su submenú abierto de verdad (`open_row`), no
//! con el hover.

/// Qué hacer con los submenús cuando el puntero se posa en
/// una fila.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmenuAction {
    /// Nada: el submenú abierto ya es el de esta fila, o no
    /// hay nada que abrir ni cerrar.
    Keep,
    /// Abrir (tras el respiro de siempre) el submenú de esta
    /// fila, cerrando el que hubiera de otra.
    OpenAfterDelay,
    /// Cerrar (tras el respiro) los submenús más profundos
    /// que este nivel: el puntero está en una fila sin
    /// submenú de este nivel.
    CloseAfterDelay,
    /// Cancelar lo programado: el puntero entró en el
    /// submenú abierto (o volvió a la fila que lo abrió), así
    /// que un cierre programado ya no debe ejecutarse.
    CancelPending,
}

/// La decisión al posarse el puntero en `row` del nivel
/// `level`.
///
/// - `row_opens`: la fila tiene submenú.
/// - `open_row`: la fila de este nivel cuyo submenú está
///   abierto ahora mismo (`None` si ninguno).
/// - `deeper_open`: hay niveles abiertos por debajo de este.
/// - `pending`: hay una apertura/cierre ya programado.
///
/// El submenú abierto sigue siempre a la fila bajo el
/// cursor: si es otra fila con submenú, se programa abrir el
/// suyo (y al abrirlo se cierra el anterior); si es una fila
/// sin submenú, se programa cerrar el anterior; si el
/// puntero está dentro del submenú abierto, ningún cierre
/// programado lo tumba.
#[must_use]
pub fn submenu_action(
    level: usize,
    row: Option<usize>,
    row_opens: bool,
    open_row: Option<usize>,
    deeper_open: bool,
    pending: bool,
) -> SubmenuAction {
    match row {
        Some(r) if row_opens => {
            if open_row == Some(r) {
                // Ya está abierto el de esta fila: si había un
                // cierre programado (el puntero pasó por otra
                // fila y volvió), se cancela.
                if pending {
                    SubmenuAction::CancelPending
                } else {
                    SubmenuAction::Keep
                }
            } else {
                // Otra fila con submenú (o ninguno abierto):
                // abrir el suyo. Esto es lo que la 0.8.0 no
                // hacía cuando ya había uno abierto.
                SubmenuAction::OpenAfterDelay
            }
        }
        _ => {
            if deeper_open {
                // Fila sin submenú (o separador) con un
                // submenú de este nivel abierto: cerrarlo.
                // Pero si el puntero está en un nivel más
                // profundo que el que abrió ese submenú, está
                // dentro de él: no se cierra nada. Eso lo
                // decide quien llama pasando `deeper_open`
                // solo para el nivel dueño del submenú; aquí
                // `level` documenta ese contrato.
                let _ = level;
                SubmenuAction::CloseAfterDelay
            } else if pending {
                SubmenuAction::CancelPending
            } else {
                SubmenuAction::Keep
            }
        }
    }
}

/// ¿Debe ejecutarse lo programado (`pending_level`,
/// `pending_row`) ahora que venció el respiro?
///
/// Solo si el puntero sigue donde estaba cuando se programó:
/// para abrir, sigue sobre esa misma fila; para cerrar
/// (`pending_row == None`), sigue en ese nivel en una fila
/// sin submenú. Si el puntero se movió a otro sitio (dentro
/// del submenú, fuera del menú, a otra fila), lo programado
/// caduca y no toca nada: un submenú nunca se abre ni se
/// cierra «pegado» a una posición vieja del cursor.
#[must_use]
pub fn pending_still_valid(
    pending_level: usize,
    pending_row: Option<usize>,
    hover_level: Option<usize>,
    hover_row: Option<usize>,
    hover_row_opens: bool,
) -> bool {
    if hover_level != Some(pending_level) {
        return false;
    }
    match pending_row {
        Some(row) => hover_row == Some(row) && hover_row_opens,
        None => !hover_row_opens,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Filas del menú de una caja: 2 = «Columnas» (submenú),
    // 3 = «Fondo» (submenú), 4 = «Contraer» (sin submenú).
    const COLUMNAS: usize = 2;
    const FONDO: usize = 3;
    const CONTRAER: usize = 4;

    #[test]
    fn el_submenu_sigue_a_la_fila_bajo_el_cursor() {
        // Sin nada abierto, posarse en «Fondo» programa abrir
        // el suyo.
        assert_eq!(
            submenu_action(0, Some(FONDO), true, None, false, false),
            SubmenuAction::OpenAfterDelay
        );
        // Con el de «Fondo» abierto, posarse en «Columnas»
        // programa abrir el de «Columnas» (el fallo de la
        // captura: se quedaba el de «Fondo» con «Columnas»
        // resaltado).
        assert_eq!(
            submenu_action(0, Some(COLUMNAS), true, Some(FONDO), true, false),
            SubmenuAction::OpenAfterDelay
        );
        // Y al revés, de «Columnas» a «Fondo».
        assert_eq!(
            submenu_action(0, Some(FONDO), true, Some(COLUMNAS), true, false),
            SubmenuAction::OpenAfterDelay
        );
        // Posarse en la fila cuyo submenú ya está abierto no
        // hace nada.
        assert_eq!(
            submenu_action(0, Some(FONDO), true, Some(FONDO), true, false),
            SubmenuAction::Keep
        );
        // Posarse en una fila sin submenú cierra el abierto.
        assert_eq!(
            submenu_action(0, Some(CONTRAER), false, Some(FONDO), true, false),
            SubmenuAction::CloseAfterDelay
        );
        // Sin nada abierto, una fila sin submenú no hace nada.
        assert_eq!(
            submenu_action(0, Some(CONTRAER), false, None, false, false),
            SubmenuAction::Keep
        );
        // Separador (sin fila) con submenú abierto: cerrar.
        assert_eq!(
            submenu_action(0, None, false, Some(FONDO), true, false),
            SubmenuAction::CloseAfterDelay
        );
    }

    #[test]
    fn entrar_en_el_submenu_cancela_el_cierre_programado() {
        // El puntero pasó por «Contraer» (cierre programado) y
        // volvió a «Fondo», la fila que abrió el submenú: el
        // cierre se cancela y el submenú se queda.
        assert_eq!(
            submenu_action(0, Some(FONDO), true, Some(FONDO), true, true),
            SubmenuAction::CancelPending
        );
        // Dentro del submenú (nivel 1, fila sin submenú, sin
        // niveles por debajo de ese nivel): nada se cierra,
        // y un cierre programado desde el nivel 0 caduca al
        // vencer porque el hover ya no está en ese nivel.
        assert_eq!(
            submenu_action(1, Some(0), false, None, false, true),
            SubmenuAction::CancelPending
        );
        assert!(!pending_still_valid(0, None, Some(1), Some(0), false));
    }

    #[test]
    fn lo_programado_solo_se_ejecuta_si_el_cursor_sigue_ahi() {
        // Abrir «Columnas» programado y el cursor sigue en
        // «Columnas»: se abre.
        assert!(pending_still_valid(
            0,
            Some(COLUMNAS),
            Some(0),
            Some(COLUMNAS),
            true
        ));
        // El cursor se movió a «Fondo» antes de vencer: lo de
        // «Columnas» no se abre pegado.
        assert!(!pending_still_valid(
            0,
            Some(COLUMNAS),
            Some(0),
            Some(FONDO),
            true
        ));
        // El cursor salió del menú: nada se abre.
        assert!(!pending_still_valid(0, Some(COLUMNAS), None, None, false));
        // Cierre programado y el cursor sigue en una fila sin
        // submenú del mismo nivel: se cierra.
        assert!(pending_still_valid(0, None, Some(0), Some(CONTRAER), false));
        // Cierre programado pero el cursor volvió a una fila
        // con submenú: no se cierra.
        assert!(!pending_still_valid(0, None, Some(0), Some(FONDO), true));
    }
}
