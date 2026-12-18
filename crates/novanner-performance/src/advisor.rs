//! Novanner by TonyMorony — Rendimiento/Gaming.
//!
//! Análisis del PC, basado en Bear Performance 0.5.3, de Bear Client y
//! Saayk (MIT); ver `LICENSE-BEAR`. Lee de qué está hecho este ordenador,
//! decide qué tipo de PC es (gama, portátil, gráfica, disco, red) y
//! explica en palabras llanas qué perfil y ajustes le convienen y por
//! qué. `advise` es pura sobre `Specs` para poder probarla. Sin red:
//! inventario CIM local vía PowerShell, registro, GlobalMemoryStatusEx.

use crate::native;
use crate::sys::reg;
use serde_json::{json, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Specs {
    pub cpu: String,
    pub cores: u32,
    pub ram_gb: u32,
    pub gpus: Vec<String>,
    pub laptop: bool,
    pub ssd: bool,
    pub hdd: bool,
    /// Every connected physical adapter is Wi-Fi.
    pub wifi_only: bool,
    pub win_build: u32,
    /// Memory integrity (HVCI) is on.
    pub hvci_on: bool,
}

pub struct Reason {
    pub es: String,
    pub en: String,
    /// Optimizations this reason is about (the page links them).
    pub tweaks: Vec<&'static str>,
}

pub struct Analysis {
    /// "low", "mid" or "high".
    pub tier: &'static str,
    /// "seguro", "competitivo", "maximo" or "portatil" (see profiles.rs).
    pub profile: &'static str,
    /// "nvidia", "amd", "intel", "hybrid" or "unknown".
    pub gpu_kind: &'static str,
    pub boost_free_mb: u64,
    pub reasons: Vec<Reason>,
    pub fingerprint: String,
}

fn lower(names: &[String]) -> Vec<String> {
    names.iter().map(|n| n.to_lowercase()).collect()
}

fn is_nvidia(n: &str) -> bool {
    n.contains("nvidia") || n.contains("geforce")
}

fn is_amd(n: &str) -> bool {
    n.contains("amd") || n.contains("radeon")
}

fn is_intel(n: &str) -> bool {
    n.contains("intel")
}

/// A graphics card of its own (not the one built into the processor).
fn is_dedicated(n: &str) -> bool {
    if is_nvidia(n) {
        return true;
    }
    if is_intel(n) {
        return n.contains("arc");
    }
    is_amd(n) && (n.contains(" rx ") || n.contains(" rx") && n.chars().any(|c| c.is_ascii_digit()) || n.contains("radeon pro") || n.contains("vega 56") || n.contains("vega 64") || n.contains("radeon vii"))
}

pub fn gpu_kind(gpus: &[String]) -> &'static str {
    let names = lower(gpus);
    let dedicated: Vec<&String> = names.iter().filter(|n| is_dedicated(n)).collect();
    let integrated = names.iter().any(|n| !is_dedicated(n));
    match (dedicated.first(), integrated) {
        (Some(_), true) => "hybrid",
        (Some(d), false) if is_nvidia(d) => "nvidia",
        (Some(d), false) if is_amd(d) => "amd",
        (Some(_), false) => "intel",
        (None, _) if names.iter().any(|n| is_intel(n)) => "intel",
        (None, _) if names.iter().any(|n| is_amd(n)) => "amd",
        _ => "unknown",
    }
}

/// The vendor of the dedicated card in a hybrid or discrete setup ("nvidia", "amd" or "").
fn dedicated_vendor(gpus: &[String]) -> &'static str {
    for n in lower(gpus) {
        if is_dedicated(&n) {
            return if is_nvidia(&n) { "nvidia" } else if is_amd(&n) { "amd" } else { "" };
        }
    }
    ""
}

fn tier(s: &Specs) -> &'static str {
    let dedicated = s.gpus.iter().any(|g| is_dedicated(&g.to_lowercase()));
    if s.ram_gb <= 8 || s.cores <= 4 || !dedicated {
        "low"
    } else if s.ram_gb >= 16 && s.cores >= 8 {
        "high"
    } else {
        "mid"
    }
}

fn reason(es: String, en: String, tweaks: &[&'static str]) -> Reason {
    Reason { es, en, tweaks: tweaks.to_vec() }
}

pub fn fingerprint(s: &Specs) -> String {
    format!("{}|{}|{}GB|{}c|laptop={}|build={}", s.cpu, s.gpus.join("+"), s.ram_gb, s.cores, s.laptop, s.win_build)
}

pub fn advise(s: &Specs) -> Analysis {
    let tier = tier(s);
    let kind = gpu_kind(&s.gpus);
    let vendor = dedicated_vendor(&s.gpus);
    let mut reasons = Vec::new();

    let profile = if s.laptop {
        "portatil"
    } else if tier == "low" {
        "maximo"
    } else {
        "competitivo"
    };

    reasons.push(match tier {
        "high" => reason(
            format!("Tu PC es potente ({} hilos, {} GB de RAM, gráfica dedicada): lo que más se gana es en latencia y en los mínimos de FPS, no en la media. Por eso el perfil se centra en input lag, prioridad y red.", s.cores, s.ram_gb),
            format!("Your PC is powerful ({} threads, {} GB RAM, dedicated graphics): the gains are in latency and FPS lows, not the average. So the profile focuses on input lag, priority and network.", s.cores, s.ram_gb),
            &["mouse-precision", "foreground-boost", "timer-resolution", "mmcss-games"],
        ),
        "mid" => reason(
            format!("Tu PC es de gama media ({} hilos, {} GB de RAM): se gana en fluidez y en quitar cargas de fondo, además de latencia.", s.cores, s.ram_gb),
            format!("Your PC is mid-range ({} threads, {} GB RAM): the gains are smoothness and removing background load, plus latency.", s.cores, s.ram_gb),
            &["background-apps", "foreground-boost"],
        ),
        _ => reason(
            format!("Tu PC es de gama baja o media-baja ({} hilos, {} GB de RAM{}): cada recurso que Windows no gaste en segundo plano es FPS para el juego, así que el perfil quita todo lo que se pueda quitar.", s.cores, s.ram_gb, if s.gpus.iter().any(|g| is_dedicated(&g.to_lowercase())) { "" } else { ", gráfica integrada" }),
            format!("Your PC is low to mid-low ({} threads, {} GB RAM{}): every resource Windows does not spend in the background is FPS for the game, so the profile removes everything it safely can.", s.cores, s.ram_gb, if s.gpus.iter().any(|g| is_dedicated(&g.to_lowercase())) { "" } else { ", integrated graphics" }),
            &["background-apps", "visual-effects", "widgets-off", "edge-background-off"],
        ),
    });

    if s.laptop {
        reasons.push(reason(
            "Es un portátil: usamos el plan «Alto rendimiento» (no «Máximo», que no está pensado para batería y calienta), el ajuste de núcleos, USB y PCIe solo con el cargador puesto, y no tocamos el estrangulamiento de energía. Para jugar, enchúfalo: con batería la CPU y la GPU rinden menos aunque optimices.".into(),
            "It is a laptop: we use the \"High performance\" plan (not \"Ultimate\", which is not meant for batteries and runs hot), the core, USB and PCIe settings only when plugged in, and we leave power throttling alone. To play, plug it in: on battery the CPU and GPU deliver less no matter what you optimize.".into(),
            &["power-plan", "core-parking", "usb-pcie"],
        ));
    }

    match kind {
        "hybrid" => reasons.push(reason(
            "Tiene gráfica integrada y dedicada: al optimizar cada juego se le fuerza la gráfica de alto rendimiento, para que no se ejecute por error en la integrada (la causa más común de FPS bajísimos en portátiles).".into(),
            "It has integrated and dedicated graphics: optimizing each game forces the high-performance GPU, so it does not run on the integrated one by mistake (the most common cause of very low FPS on laptops).".into(),
            &["windowed-flip"],
        )),
        "intel" if vendor.is_empty() => reasons.push(reason(
            "Solo tienes gráfica integrada: gana mucho bajar la calidad dentro del juego (texturas medias, sombras y efectos en bajo). Quitar transparencias y efectos de Windows también libera algo de GPU.".into(),
            "You only have integrated graphics: lowering quality inside the game gains a lot (medium textures, low shadows and effects). Turning off Windows transparency and effects also frees some GPU.".into(),
            &["transparency-off", "visual-effects"],
        )),
        _ => {}
    }
    match (kind, vendor) {
        ("nvidia", _) | ("hybrid", "nvidia") => reasons.push(reason(
            "NVIDIA: en los juegos que lo tengan activa NVIDIA Reflex (en «Activado + Boost») y mantén el driver Game Ready al día. Es lo que más baja la latencia de entrada en tu gráfica.".into(),
            "NVIDIA: in games that have it, turn NVIDIA Reflex on (\"On + Boost\") and keep the Game Ready driver up to date. It is what lowers input latency the most on your card.".into(),
            &[],
        )),
        ("amd", _) | ("hybrid", "amd") => reasons.push(reason(
            "AMD Radeon: activa Radeon Anti-Lag en el panel de AMD y desactiva ULPS (ajuste incluido), que evita pantallazos y tirones al alternar ventanas.".into(),
            "AMD Radeon: turn on Radeon Anti-Lag in the AMD panel and disable ULPS (included), which avoids black flashes and hitches when switching windows.".into(),
            &["gpu-ulps"],
        )),
        _ => {}
    }

    let boost_free_mb = if s.ram_gb <= 8 {
        reasons.push(reason(
            format!("Tienes {} GB de RAM: es poco para un juego moderno más Windows. Game Boost vacía la memoria en espera antes (cuando quedan menos de 2 GB libres) y conviene cerrar navegadores y launchers abiertos.", s.ram_gb),
            format!("You have {} GB of RAM: tight for a modern game plus Windows. Game Boost purges standby memory sooner (when under 2 GB is free) and it helps to close open browsers and launchers.", s.ram_gb),
            &["background-apps", "edge-background-off", "widgets-off", "sysmain"],
        ));
        2048
    } else if s.ram_gb >= 32 {
        512
    } else {
        1024
    };

    if s.hdd {
        reasons.push(reason(
            "Tienes un disco duro (HDD): el indexador y SysMain leen disco en segundo plano y compiten con el juego, así que conviene quitarlos. Si puedes, instala tus juegos en un SSD: es el cambio que más reduce los tirones de carga.".into(),
            "You have a hard drive (HDD): the indexer and SysMain read the disk in the background and compete with the game, so it pays to turn them off. If you can, install your games on an SSD: it is the change that cuts loading stutter the most.".into(),
            &["sysmain", "search-indexer"],
        ));
    }

    if s.cores <= 4 {
        reasons.push(reason(
            format!("Tu CPU tiene {} hilos: poco margen para programas de fondo. Game Boost baja la prioridad de navegadores, Discord y launchers mientras juegas y da prioridad al juego.", s.cores),
            format!("Your CPU has {} threads: little room for background programs. Game Boost lowers the priority of browsers, Discord and launchers while you play and gives the game priority.", s.cores),
            &["foreground-boost"],
        ));
    }

    if s.hvci_on && tier != "high" {
        reasons.push(reason(
            "La Integridad de memoria (HVCI) está activa. En CPU de gama media o baja puede restar FPS. Apagarla es opcional porque baja una protección de seguridad: lo decides tú, individualmente con su candado (nunca va dentro de un perfil ni se aplica solo).".into(),
            "Memory integrity (HVCI) is on. On mid and low-end CPUs it can cost FPS. Turning it off is optional because it lowers a security protection: your call, individually with its gate (it never goes inside a profile and is never applied on its own).".into(),
            &["memory-integrity-off"],
        ));
    }

    if s.wifi_only {
        reasons.push(reason(
            "Juegas por Wi-Fi: un cable Ethernet baja el ping y el jitter más que cualquier ajuste de Windows. Mientras tanto, desactivamos el ahorro de energía del adaptador y no activamos marcas de prioridad de red (DSCP), que en Wi-Fi pueden empeorar el ping.".into(),
            "You play over Wi-Fi: an Ethernet cable lowers ping and jitter more than any Windows setting. Meanwhile we turn off the adapter's power saving and do not turn on network priority marks (DSCP), which can worsen ping on Wi-Fi.".into(),
            &["nic-power"],
        ));
    }

    if s.win_build > 0 && s.win_build < 22000 {
        reasons.push(reason(
            "Tienes Windows 10: algunos ajustes (resolución de temporizador global, Widgets) están pensados para Windows 11 y aquí no cambian nada. Se aplican igualmente sin riesgo.".into(),
            "You are on Windows 10: some settings (global timer resolution, Widgets) are meant for Windows 11 and change nothing here. They still apply without risk.".into(),
            &["timer-resolution"],
        ));
    }

    Analysis { tier, profile, gpu_kind: kind, boost_free_mb, reasons, fingerprint: fingerprint(s) }
}

pub fn analysis_json(s: &Specs, a: &Analysis) -> Value {
    json!({
        "specs": { "cpu": s.cpu, "cores": s.cores, "ramGb": s.ram_gb, "gpus": s.gpus, "laptop": s.laptop, "ssd": s.ssd, "hdd": s.hdd, "wifiOnly": s.wifi_only, "winBuild": s.win_build, "hvci": s.hvci_on },
        "tier": a.tier, "profile": a.profile, "gpuKind": a.gpu_kind, "boostFreeMb": a.boost_free_mb, "fingerprint": a.fingerprint,
        "reasons": a.reasons.iter().map(|r| json!({ "es": r.es, "en": r.en, "tweaks": r.tweaks })).collect::<Vec<_>>(),
    })
}

fn text(v: &Value) -> String {
    v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())
}

/// Lee este PC sin red: inventario CIM (Win32_VideoController,
/// Get-PhysicalDisk, Get-NetAdapter) vía el PowerShell ya usado, modelo
/// de CPU del registro, RAM de GlobalMemoryStatusEx, hilos lógicos,
/// batería, HVCI y build de Windows.
pub fn gather() -> Specs {
    let hw = crate::sys::ps(
        "$gpus = @(Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name);          $disks = @(Get-PhysicalDisk | Select-Object -ExpandProperty MediaType);          $adapters = @(Get-NetAdapter -Physical | Where-Object Status -eq 'Up' | Select-Object InterfaceDescription, NdisPhysicalMedium);          ConvertTo-Json -Compress -Depth 4 @{ gpus = $gpus; disks = $disks; adapters = $adapters }",
        60,
    )
    .unwrap_or(Value::Null);
    let list = |key: &str| hw[key].as_array().cloned().unwrap_or_default();
    let gpus: Vec<String> = list("gpus")
        .iter()
        .filter_map(|g| g.as_str().map(str::to_string))
        .filter(|n| {
            let l = n.to_lowercase();
            !(l.contains("basic") || l.contains("remote") || l.contains("virtual") || l.contains("parsec") || l.contains("displaylink"))
        })
        .collect();
    let media: Vec<String> = list("disks").iter().map(|d| text(d).to_lowercase()).collect();
    let ssd = media.iter().any(|m| m.contains("ssd") || m == "4");
    let hdd = media.iter().any(|m| m.contains("hdd") || m == "3");
    let up: Vec<Value> = list("adapters")
        .into_iter()
        .filter(|a| {
            // Physical media only: virtual adapters, VPNs and Hyper-V report 0.
            let m = text(&a["NdisPhysicalMedium"]);
            m != "0" && !m.contains("Unspecified")
        })
        .collect();
    let is_wifi = |a: &Value| {
        let m = text(&a["NdisPhysicalMedium"]);
        let d = text(&a["InterfaceDescription"]).to_lowercase();
        m == "9" || m.contains("802_11") || d.contains("wi-fi") || d.contains("wireless") || d.contains("wifi")
    };
    let wifi_only = !up.is_empty() && up.iter().all(is_wifi);
    let hvci_on = reg::get("HKLM\\SYSTEM\\CurrentControlSet\\Control\\DeviceGuard\\Scenarios\\HypervisorEnforcedCodeIntegrity", "Enabled")
        .ok()
        .and_then(|v| v["value"].as_u64())
        == Some(1);
    let cpu = reg::get("HKLM\\HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString")
        .ok()
        .and_then(|v| v["value"].as_str().map(|s| s.trim().to_string()))
        .unwrap_or_default();
    Specs {
        cpu,
        cores: std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(0),
        ram_gb: (native::ram_bytes() as f64 / (1024f64.powi(3))).round() as u32,
        gpus,
        laptop: native::has_battery(),
        ssd,
        hdd,
        wifi_only,
        win_build: native::windows_build(),
        hvci_on,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc() -> Specs {
        Specs { cpu: "Ryzen 7 7800X3D".into(), cores: 16, ram_gb: 32, gpus: vec!["NVIDIA GeForce RTX 4070".into()], ssd: true, win_build: 26100, ..Default::default() }
    }

    #[test]
    fn strong_desktop_gets_the_competitive_profile() {
        let a = advise(&pc());
        assert_eq!((a.tier, a.profile, a.gpu_kind), ("high", "competitivo", "nvidia"));
        assert_eq!(a.boost_free_mb, 512);
        assert!(a.reasons.iter().any(|r| r.en.contains("Reflex")));
    }

    #[test]
    fn laptop_gets_portable_profile() {
        let s = Specs { laptop: true, gpus: vec!["Intel(R) UHD Graphics".into(), "NVIDIA GeForce RTX 3060 Laptop GPU".into()], ..pc() };
        let a = advise(&s);
        assert_eq!((a.profile, a.gpu_kind), ("portatil", "hybrid"));
        assert!(a.reasons.iter().any(|r| r.tweaks.contains(&"power-plan")));
        assert!(a.reasons.iter().any(|r| r.es.contains("integrada y dedicada")));
    }

    #[test]
    fn tonys_laptop_is_high_portatil_hybrid() {
        // Ryzen 5 7235HS (8 hilos) + RTX 3050 Laptop 6 GB + integrada
        // AMD, 32 GB, portátil: gama alta, perfil Portátil, híbrida.
        let s = Specs {
            cpu: "AMD Ryzen 5 7235HS".into(),
            cores: 8,
            ram_gb: 32,
            gpus: vec!["AMD Radeon(TM) Graphics".into(), "NVIDIA GeForce RTX 3050 Laptop GPU".into()],
            laptop: true,
            ssd: true,
            win_build: 26100,
            ..Default::default()
        };
        let a = advise(&s);
        assert_eq!((a.tier, a.profile, a.gpu_kind), ("high", "portatil", "hybrid"));
    }

    #[test]
    fn hdd_recommends_sysmain() {
        let a = advise(&Specs { hdd: true, ssd: false, ..pc() });
        assert!(a.reasons.iter().any(|r| r.tweaks.contains(&"sysmain") && r.tweaks.contains(&"search-indexer")));
    }

    #[test]
    fn low_ram_lowers_tier() {
        let a = advise(&Specs { ram_gb: 8, ..pc() });
        assert_eq!((a.tier, a.profile, a.boost_free_mb), ("low", "maximo", 2048));
    }

    #[test]
    fn integrated_graphics_is_low_tier_even_with_lots_of_ram() {
        let a = advise(&Specs { gpus: vec!["AMD Radeon(TM) Graphics".into()], ..pc() });
        assert_eq!((a.tier, a.gpu_kind), ("low", "amd"));
        let rx = advise(&Specs { gpus: vec!["AMD Radeon RX 7800 XT".into()], ..pc() });
        assert_eq!((rx.tier, rx.gpu_kind), ("high", "amd"));
    }

    #[test]
    fn wifi_mentions_ethernet_and_no_dscp() {
        let a = advise(&Specs { wifi_only: true, ..pc() });
        assert!(a.reasons.iter().any(|r| r.en.contains("Ethernet") && r.en.contains("DSCP")));
    }

    #[test]
    fn fingerprint_changes_with_gpu() {
        let a = pc();
        let b = Specs { gpus: vec!["NVIDIA GeForce RTX 5080".into()], ..pc() };
        assert_ne!(fingerprint(&a), fingerprint(&b));
        assert_eq!(fingerprint(&a), fingerprint(&pc()));
    }

    #[test]
    fn every_reason_is_bilingual_and_points_to_real_tweaks() {
        let ids: Vec<&str> = crate::catalog::tweaks().iter().map(|t| t.id).collect();
        for s in [pc(), Specs { laptop: true, hdd: true, wifi_only: true, hvci_on: true, ram_gb: 8, cores: 4, win_build: 19045, gpus: vec!["Intel UHD".into()], ..pc() }] {
            for r in advise(&s).reasons {
                assert!(!r.es.is_empty() && !r.en.is_empty());
                assert!(r.tweaks.iter().all(|t| ids.contains(t)), "{:?}", r.tweaks);
            }
        }
    }
}
