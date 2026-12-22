//! 0.7.0: arranque en dos tiempos. La barra/marco se pintan primero y
//! el trabajo pesado (widgets WebView2, iconos, red, actualizador) se
//! difiere y escalona tras esa primera pintura, para que al prender la
//! PC Novanner se vea cuanto antes sin saturar CPU/disco mientras
//! Windows también arranca. Lógica pura, probada sin Windows; el shell
//! (apps/shell/src/arranque.rs) pone los relojes y escribe el log.

/// Respiro entre la creación de un widget y el siguiente durante el
/// arranque: crear un WebView2 lanza procesos de Chromium y lee el
/// perfil de disco; crearlos todos de golpe en el primer frame era lo
/// que dejaba la barra sin pintar segundos al iniciar sesión.
pub const RESPIRO_WIDGET_MS: u64 = 350;

/// Cuánto tras la primera pintura corre el primer bloque diferido
/// (estado del sistema, bandeja, fondo de pantalla, catálogo de apps):
/// un frame de respiro para que la barra se vea antes de competir.
pub const DIFERIDOS_1_MS: u64 = 150;

/// Cuánto tras la primera pintura corre el segundo bloque (brillo
/// DDC/CI, mezclador, miniaturas, migración del autostart): lo que
/// nadie mira en los primeros segundos.
pub const DIFERIDOS_2_MS: u64 = 2_500;

/// La red (clima) y el chequeo de actualizaciones no compiten con el
/// arranque: se miran por primera vez pasado este tiempo desde que el
/// proceso empezó. El clima se reintenta cada segundo y el actualizador
/// cada minuto, así que diferirlos no los pierde.
pub const RED_DESDE_MS: u64 = 20_000;

/// ¿Puede crearse otro widget ahora? Solo tras la primera pintura, uno
/// por ronda de sincronización y con el respiro cumplido desde el
/// anterior. El primero tras pintar no espera respiro: la tarjeta se
/// ve cargando cuanto antes, como siempre (nace visible; diferir la
/// creación no es nacer invisible ni suspendido).
#[must_use]
pub fn puede_crear_widget(
    primera_pintura: bool,
    creados_esta_ronda: usize,
    ultimo_creado_ms: Option<u64>,
    ahora_ms: u64,
) -> bool {
    if !primera_pintura || creados_esta_ronda > 0 {
        return false;
    }
    ultimo_creado_ms.is_none_or(|ultimo| ahora_ms.saturating_sub(ultimo) >= RESPIRO_WIDGET_MS)
}

/// La línea resumen de `novanner.log`, ms desde que el proceso empezó.
/// `-` en una etapa que no llegó (p. ej. escritorio desactivado o un
/// widget que nunca cargó); sin URLs ni datos personales, solo tiempos
/// y conteos, para comparar antes/después en la misma PC.
#[must_use]
pub fn linea_resumen(etapas: &Etapas) -> String {
    let ms = |valor: Option<u64>| valor.map_or_else(|| "-".to_string(), |v| v.to_string());
    format!(
        "arranque: config={}ms primera_pintura={}ms escritorio={}ms \
         widgets={}/{} cargados={} todo_listo={}ms{}",
        ms(etapas.config_ms),
        ms(etapas.primera_pintura_ms),
        ms(etapas.escritorio_ms),
        etapas.widgets_creados,
        etapas.widgets_esperados,
        etapas.widgets_cargados,
        ms(etapas.todo_listo_ms),
        if etapas.parcial { " (parcial)" } else { "" },
    )
}

/// Las marcas del arranque, en ms desde el inicio del proceso.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Etapas {
    pub config_ms: Option<u64>,
    pub primera_pintura_ms: Option<u64>,
    pub escritorio_ms: Option<u64>,
    pub widgets_esperados: usize,
    pub widgets_creados: usize,
    pub widgets_cargados: usize,
    pub todo_listo_ms: Option<u64>,
    /// El resumen salió por tiempo límite, no porque todo terminara.
    pub parcial: bool,
}

impl Etapas {
    /// Todo lo diferido corrió y cada widget esperado ya se creó. La
    /// carga de las páginas puede seguir después (se anota por widget);
    /// `todo_listo` mide que Novanner terminó de arrancar, no que la
    /// red entregó cada página.
    #[must_use]
    pub fn completo(&self, diferidos_hechos: bool) -> bool {
        diferidos_hechos
            && self.primera_pintura_ms.is_some()
            && self.widgets_creados >= self.widgets_esperados
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ningun_widget_antes_de_la_primera_pintura() {
        assert!(!puede_crear_widget(false, 0, None, 10_000));
        assert!(puede_crear_widget(true, 0, None, 0));
    }

    #[test]
    fn widgets_de_uno_en_uno_con_respiro() {
        // Uno por ronda aunque el respiro ya se cumplió.
        assert!(!puede_crear_widget(true, 1, Some(0), 10_000));
        // El siguiente espera el respiro desde el anterior.
        assert!(!puede_crear_widget(
            true,
            0,
            Some(1_000),
            1_000 + RESPIRO_WIDGET_MS - 1
        ));
        assert!(puede_crear_widget(
            true,
            0,
            Some(1_000),
            1_000 + RESPIRO_WIDGET_MS
        ));
    }

    #[test]
    fn resumen_con_etapas_y_huecos() {
        let etapas = Etapas {
            config_ms: Some(40),
            primera_pintura_ms: Some(320),
            escritorio_ms: None,
            widgets_esperados: 2,
            widgets_creados: 2,
            widgets_cargados: 1,
            todo_listo_ms: Some(3_100),
            parcial: false,
        };
        assert_eq!(
            linea_resumen(&etapas),
            "arranque: config=40ms primera_pintura=320ms escritorio=-ms \
             widgets=2/2 cargados=1 todo_listo=3100ms"
        );
        assert!(etapas.completo(true));
        assert!(!etapas.completo(false));
    }

    #[test]
    fn sin_widgets_tambien_completa() {
        let etapas = Etapas {
            primera_pintura_ms: Some(200),
            ..Etapas::default()
        };
        assert!(etapas.completo(true));
        assert!(
            linea_resumen(&Etapas {
                parcial: true,
                ..etapas
            })
            .ends_with("(parcial)")
        );
    }
}
