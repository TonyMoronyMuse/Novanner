//! Novanner 0.7.6: modo ligero para PCs sin tarjeta gráfica dedicada
//! o poco potentes.
//!
//! El ajuste vive en `appearance.lightMode`: `"auto"` (el valor por
//! defecto y el de las configuraciones viejas sin el campo),
//! `"ligero"` o `"completo"`. Cualquier otro valor se sanea a
//! `"auto"` al cargar, igual que el resto de campos de texto.
//!
//! **Criterio de Auto** (documentado también en Configuración): el
//! modo ligero se activa si se cumple CUALQUIERA de estas tres:
//!
//! 1. No hay GPU dedicada: ningún adaptador DXGI con memoria de
//!    vídeo dedicada de 1 GiB o más que no sea una integrada
//!    conocida (Intel UHD/Iris/HD, AMD Radeon de APU, Microsoft
//!    Basic Render). Si la detección falla y no se sabe, este punto
//!    NO activa el ligero: no se castiga a ciegas.
//! 2. RAM total por debajo de 12 GiB (una PC de 8 GB entra; una de
//!    16 GB no).
//! 3. CPU de 4 hilos lógicos o menos.
//!
//! Una PC con GPU dedicada, 16 GB o más y más de 4 hilos queda en
//! Completo en Auto. Forzar Ligero o Completo siempre manda sobre
//! Auto. El modo efectivo no se guarda en el archivo: la shell lo
//! calcula al arrancar y al cambiar la configuración, lo deja en
//! `Appearance::ligero_efectivo` (campo no serializado) y lo escribe
//! en `novanner.log` con el motivo, sin datos personales.

/// El modo elegido por el usuario en Configuración.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightMode {
    /// Según el hardware (ver el criterio del módulo).
    #[default]
    Auto,
    /// Ligero siempre.
    Ligero,
    /// Completo siempre: todos los efectos, mande lo que mande el PC.
    Completo,
}

impl LightMode {
    /// Lee el valor guardado; lo desconocido es Auto.
    #[must_use]
    pub fn parse(value: &str) -> Self {
        match value {
            "ligero" => Self::Ligero,
            "completo" => Self::Completo,
            _ => Self::Auto,
        }
    }

    /// El valor que se guarda en `shell.json`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Ligero => "ligero",
            Self::Completo => "completo",
        }
    }
}

/// Lo que la shell detectó del equipo, para decidir en Auto.
/// `dedicated_gpu: None` es «no se pudo detectar».
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hardware {
    pub dedicated_gpu: Option<bool>,
    /// RAM física total en bytes; 0 = no se pudo leer.
    pub ram_bytes: u64,
    /// Hilos lógicos de CPU; 0 = no se pudo leer.
    pub cpu_threads: u32,
}

/// RAM por debajo de esto (12 GiB) cuenta como poca: la PC de 8 GB
/// entra en ligero, la de 16 GB no.
pub const RAM_LIGERA_BYTES: u64 = 12 * 1024 * 1024 * 1024;
/// Hilos lógicos hasta esto cuentan como CPU débil.
pub const HILOS_DEBILES: u32 = 4;
/// Memoria de vídeo dedicada desde esto cuenta como GPU dedicada
/// (las integradas comparten RAM y declaran 0–512 MiB dedicados).
pub const VRAM_DEDICADA_BYTES: u64 = 1024 * 1024 * 1024;

/// Por qué Auto eligió lo que eligió; se escribe tal cual en el log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Motivos {
    pub sin_gpu_dedicada: bool,
    pub ram_baja: bool,
    pub cpu_debil: bool,
}

impl Motivos {
    #[must_use]
    pub const fn alguno(self) -> bool {
        self.sin_gpu_dedicada || self.ram_baja || self.cpu_debil
    }

    /// Los motivos activos, separados por comas, para el log.
    #[must_use]
    pub fn texto(self) -> String {
        let mut partes = Vec::new();
        if self.sin_gpu_dedicada {
            partes.push("sin GPU dedicada");
        }
        if self.ram_baja {
            partes.push("RAM por debajo de 12 GiB");
        }
        if self.cpu_debil {
            partes.push("CPU de 4 hilos o menos");
        }
        if partes.is_empty() {
            "equipo suficiente".to_string()
        } else {
            partes.join(", ")
        }
    }
}

/// El criterio de Auto, puro: qué motivos de ligero tiene el equipo.
#[must_use]
pub fn motivos_auto(hardware: &Hardware) -> Motivos {
    Motivos {
        // Solo un «no» detectado cuenta; «no se sabe» no castiga.
        sin_gpu_dedicada: hardware.dedicated_gpu == Some(false),
        ram_baja: hardware.ram_bytes > 0 && hardware.ram_bytes < RAM_LIGERA_BYTES,
        cpu_debil: hardware.cpu_threads > 0 && hardware.cpu_threads <= HILOS_DEBILES,
    }
}

/// Si el modo ligero está activo de verdad con este ajuste y equipo,
/// y por qué (en Auto; forzado, los motivos van vacíos).
#[must_use]
pub fn ligero_efectivo(mode: LightMode, hardware: &Hardware) -> (bool, Motivos) {
    match mode {
        LightMode::Ligero => (true, Motivos::default()),
        LightMode::Completo => (false, Motivos::default()),
        LightMode::Auto => {
            let motivos = motivos_auto(hardware);
            (motivos.alguno(), motivos)
        }
    }
}

/// Si un adaptador DXGI cuenta como GPU dedicada: memoria de vídeo
/// dedicada de 1 GiB o más y no ser una integrada conocida ni el
/// adaptador por software de Microsoft. El nombre manda sobre la
/// memoria: una APU con 2–4 GiB de UMA reservada en BIOS sigue
/// siendo integrada.
#[must_use]
pub fn es_gpu_dedicada(nombre: &str, vram_dedicada_bytes: u64, software: bool) -> bool {
    if software {
        return false;
    }
    let nombre = nombre.to_lowercase();
    const INTEGRADAS: &[&str] = &[
        "microsoft basic render",
        "microsoft basic display",
        // Intel integrada (Arc discreta no lleva estas palabras).
        "uhd graphics",
        "iris xe",
        "iris plus",
        "iris graphics",
        "hd graphics",
        // AMD de APU (las discretas son «Radeon RX …» / «Radeon Pro …»).
        "radeon(tm) graphics",
        "radeon graphics",
        "radeon(tm) vega",
        "radeon vega 3",
        "radeon vega 6",
        "radeon vega 7",
        "radeon vega 8",
        "radeon vega 11",
    ];
    if INTEGRADAS.iter().any(|p| nombre.contains(p)) {
        return false;
    }
    // AMD integrada moderna: «AMD Radeon 780M», «680M», «890M»…
    if nombre.contains("radeon") && nombre.trim_end().ends_with('m') {
        return false;
    }
    vram_dedicada_bytes >= VRAM_DEDICADA_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    fn equipo(dedicated_gpu: Option<bool>, ram_gib: u64, hilos: u32) -> Hardware {
        Hardware {
            dedicated_gpu,
            ram_bytes: ram_gib * GIB,
            cpu_threads: hilos,
        }
    }

    #[test]
    fn pc_de_tony_en_auto_es_completo() {
        // Ryzen 5 7235HS (12 hilos), 32 GB, RTX 3050 Laptop 6 GB.
        let tony = equipo(Some(true), 32, 12);
        let (ligero, motivos) = ligero_efectivo(LightMode::Auto, &tony);
        assert!(!ligero);
        assert!(!motivos.alguno());
        assert!(es_gpu_dedicada(
            "NVIDIA GeForce RTX 3050 Laptop GPU",
            6 * GIB,
            false
        ));
    }

    #[test]
    fn integrada_y_8gb_en_auto_es_ligero() {
        let (ligero, motivos) = ligero_efectivo(LightMode::Auto, &equipo(Some(false), 8, 8));
        assert!(ligero);
        assert!(motivos.sin_gpu_dedicada);
        assert!(motivos.ram_baja);
        assert!(!motivos.cpu_debil);
    }

    #[test]
    fn cada_motivo_por_si_solo_activa_el_ligero() {
        // Sin dedicada aunque sobre RAM y CPU.
        assert!(ligero_efectivo(LightMode::Auto, &equipo(Some(false), 32, 16)).0);
        // Dedicada pero 8 GB.
        assert!(ligero_efectivo(LightMode::Auto, &equipo(Some(true), 8, 8)).0);
        // Dedicada y 16 GB pero CPU de 4 hilos.
        assert!(ligero_efectivo(LightMode::Auto, &equipo(Some(true), 16, 4)).0);
        // Justo por encima de los tres umbrales: completo.
        assert!(!ligero_efectivo(LightMode::Auto, &equipo(Some(true), 16, 8)).0);
        assert!(!ligero_efectivo(LightMode::Auto, &equipo(Some(true), 12, 6)).0);
    }

    #[test]
    fn sin_datos_no_castiga() {
        // Detección fallida de GPU, RAM y CPU: completo, no ligero.
        assert!(!ligero_efectivo(LightMode::Auto, &Hardware::default()).0);
        assert!(!ligero_efectivo(LightMode::Auto, &equipo(None, 16, 8)).0);
        // Pero lo que sí se sabe sigue contando.
        assert!(ligero_efectivo(LightMode::Auto, &equipo(None, 8, 8)).0);
    }

    #[test]
    fn forzar_manda_sobre_auto() {
        assert!(ligero_efectivo(LightMode::Ligero, &equipo(Some(true), 32, 12)).0);
        assert!(!ligero_efectivo(LightMode::Completo, &equipo(Some(false), 4, 2)).0);
    }

    #[test]
    fn valores_guardados_y_saneado() {
        assert_eq!(LightMode::parse("auto"), LightMode::Auto);
        assert_eq!(LightMode::parse("ligero"), LightMode::Ligero);
        assert_eq!(LightMode::parse("completo"), LightMode::Completo);
        // Config vieja sin campo (default), basura o mayúsculas: Auto.
        assert_eq!(LightMode::parse(""), LightMode::Auto);
        assert_eq!(LightMode::parse("turbo"), LightMode::Auto);
        assert_eq!(LightMode::default(), LightMode::Auto);
        for mode in [LightMode::Auto, LightMode::Ligero, LightMode::Completo] {
            assert_eq!(LightMode::parse(mode.as_str()), mode);
        }
    }

    #[test]
    fn clasifica_adaptadores() {
        // Integradas conocidas, aunque la BIOS les reserve UMA.
        assert!(!es_gpu_dedicada("Intel(R) UHD Graphics 620", 0, false));
        assert!(!es_gpu_dedicada(
            "Intel(R) Iris(R) Xe Graphics",
            128 * 1024 * 1024,
            false
        ));
        assert!(!es_gpu_dedicada(
            "AMD Radeon(TM) Graphics",
            512 * 1024 * 1024,
            false
        ));
        assert!(!es_gpu_dedicada("AMD Radeon 780M", 4 * GIB, false));
        assert!(!es_gpu_dedicada(
            "AMD Radeon(TM) Vega 8 Graphics",
            2 * GIB,
            false
        ));
        assert!(!es_gpu_dedicada("Microsoft Basic Render Driver", 0, true));
        // Dedicadas, también las flojas con 2 GB.
        assert!(es_gpu_dedicada("NVIDIA GeForce GT 1030", 2 * GIB, false));
        assert!(es_gpu_dedicada("AMD Radeon RX 6600", 8 * GIB, false));
        assert!(es_gpu_dedicada(
            "Intel(R) Arc(TM) A770 Graphics",
            16 * GIB,
            false
        ));
        // Sin memoria dedicada declarada no cuenta como dedicada.
        assert!(!es_gpu_dedicada("Adaptador desconocido", 0, false));
    }
}
