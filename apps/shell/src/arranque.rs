//! 0.7.0: medición del arranque en dos tiempos. Cada etapa se anota en
//! `novanner.log` como línea `arranque:` con ms desde que el proceso
//! empezó, y al final una línea resumen con todas, para comparar
//! antes/después en la misma PC. Sin URLs ni datos personales: solo
//! tiempos y conteos de widgets. La lógica de qué se difiere y cuándo
//! vive en `norbanner_core::arranque` (probada sin Windows).

use std::{
    sync::{Mutex, OnceLock},
    time::Instant,
};

use norbanner_core::arranque::Etapas;

static INICIO: OnceLock<Instant> = OnceLock::new();
static ETAPAS: Mutex<Etapas> = Mutex::new(Etapas {
    config_ms: None,
    primera_pintura_ms: None,
    escritorio_ms: None,
    widgets_esperados: 0,
    widgets_creados: 0,
    widgets_cargados: 0,
    todo_listo_ms: None,
    parcial: false,
});
static RESUMEN_ESCRITO: Mutex<bool> = Mutex::new(false);

/// El reloj del proceso: lo primero que hace `main`, antes de mirar
/// los argumentos, para que las etapas midan desde el arranque real.
pub fn inicio() {
    let _ = INICIO.set(Instant::now());
}

/// Ms desde que el proceso empezó (0 si nadie llamó a `inicio`).
#[must_use]
pub fn ms() -> u64 {
    INICIO.get().map_or(0, |t| t.elapsed().as_millis() as u64)
}

fn marcar(f: impl FnOnce(&mut Etapas, u64)) {
    if let Ok(mut etapas) = ETAPAS.lock() {
        f(&mut etapas, ms());
    }
}

/// La configuración ya se leyó (lo primero que el shell necesita).
pub fn config() {
    marcar(|e, ahora| {
        e.config_ms.get_or_insert(ahora);
    });
}

/// La barra/marco ya se pintaron por primera vez: desde aquí puede
/// crearse el primer widget y correr lo diferido.
pub fn primera_pintura() {
    let mut primera = false;
    marcar(|e, ahora| {
        if e.primera_pintura_ms.is_none() {
            e.primera_pintura_ms = Some(ahora);
            primera = true;
        }
    });
    if primera {
        norbanner_shell::log::line(&format!("arranque: primera_pintura={}ms", ms()));
    }
}

#[must_use]
pub fn ya_pinto() -> bool {
    ETAPAS.lock().is_ok_and(|e| e.primera_pintura_ms.is_some())
}

/// La capa del escritorio ya se dibujó por primera vez.
pub fn escritorio() {
    marcar(|e, ahora| {
        e.escritorio_ms.get_or_insert(ahora);
    });
}

/// Cuántos widgets pide el escritorio (la primera sincronización que
/// los conoce; después el número ya no es «de arranque»).
pub fn widgets_esperados(total: usize) {
    marcar(|e, _| {
        if e.todo_listo_ms.is_none() && e.widgets_creados == 0 {
            e.widgets_esperados = total;
        }
    });
}

/// Un widget se creó (nació visible y está cargando).
pub fn widget_creado() {
    let mut n = 0;
    marcar(|e, _| {
        e.widgets_creados += 1;
        n = e.widgets_creados;
    });
    norbanner_shell::log::line(&format!("arranque: widget_creado n={n} ms={}", ms()));
}

/// Un widget terminó su primera carga (cara y página, según su tipo).
pub fn widget_cargado() {
    let mut n = 0;
    marcar(|e, _| {
        e.widgets_cargados += 1;
        n = e.widgets_cargados;
    });
    norbanner_shell::log::line(&format!("arranque: widget_cargado n={n} ms={}", ms()));
}

/// ¿Ya está todo lo de arranque? (diferidos corridos y widgets
/// creados; la carga de páginas puede seguir y se anota aparte).
#[must_use]
pub fn completo(diferidos_hechos: bool) -> bool {
    ETAPAS.lock().is_ok_and(|e| e.completo(diferidos_hechos))
}

/// Escribe la línea resumen una sola vez. `parcial`: salió por tiempo
/// límite con algo sin terminar, y así se dice.
pub fn resumen(parcial: bool) {
    let Ok(mut escrito) = RESUMEN_ESCRITO.lock() else {
        return;
    };
    if *escrito {
        return;
    }
    *escrito = true;
    drop(escrito);
    marcar(|e, ahora| {
        e.todo_listo_ms.get_or_insert(ahora);
        e.parcial = parcial;
    });
    if let Ok(etapas) = ETAPAS.lock() {
        norbanner_shell::log::line(&norbanner_core::arranque::linea_resumen(&etapas));
    }
}
