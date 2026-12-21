//! Novanner by TonyMorony — Rendimiento/Gaming.
//!
//! Basado en Bear Performance 0.5.3, de Bear Client y Saayk (MIT); ver
//! `LICENSE-BEAR` en este crate.

pub struct Advice {
    pub es: &'static str,
    pub en: &'static str,
    /// The guide the advice comes from (https).
    pub source: &'static str,
}

pub struct Profile {
    pub id: &'static str,
    /// "general" or "game".
    pub kind: &'static str,
    pub name: &'static str,
    pub es: &'static str,
    pub en: &'static str,
    /// Applied together when the profile is applied.
    pub tweaks: &'static [&'static str],
    /// Shown and explained, applied only if the user ticks them (they trade something off).
    pub optional: &'static [&'static str],
    /// Executables (without .exe, lowercase) that belong to this game; matched against the library.
    pub exes: &'static [&'static str],
    /// 0.6.5: per-tweak rationale + what is deliberately left out
    /// (only the «Recomendado por Nova» profile fills these in).
    pub why_es: &'static str,
    pub why_en: &'static str,
    pub advice: &'static [Advice],
}

const BASE: &[&str] = &["power-plan", "game-mode", "game-dvr", "windowed-flip", "mouse-precision", "foreground-boost", "network-throttling", "delivery-optimization", "background-apps"];
const COMPETITIVE: &[&str] = &[
    "power-plan", "game-mode", "game-dvr", "windowed-flip", "mouse-precision", "foreground-boost", "network-throttling", "delivery-optimization", "background-apps", "mmcss-games", "nagle",
    "nic-power", "timer-resolution", "core-parking", "usb-pcie", "telemetry", "widgets-off",
];
const LIGHT: &[&str] = &["game-mode", "game-dvr", "windowed-flip", "foreground-boost", "network-throttling", "delivery-optimization", "background-apps", "widgets-off"];
const CPU_BOUND: &[&str] = &["power-plan", "game-mode", "game-dvr", "windowed-flip", "foreground-boost", "mmcss-games", "timer-resolution", "core-parking", "usb-pcie", "background-apps", "widgets-off", "network-throttling"];
const GAME_OPTIONAL: &[&str] = &["hags", "fullscreen-dvr-policy", "qos-games", "mpo-off"];

pub const PROFILES: &[Profile] = &[
    // ---------------------------------------------------------------- general
    // 0.6.5: el perfil que Tony pidió — solo lo que ayuda de verdad y
    // es reversible, con el porqué de cada ajuste y lo que Nova deja
    // fuera a propósito. Siete tweaks del catálogo, ninguno inventado.
    Profile {
        id: "nova", kind: "general", name: "Recomendado por Nova / Recommended by Nova",
        es: "Mi selección, sin placebo: siete ajustes que ayudan de verdad en casi cualquier PC y se deshacen con «Restaurar perfil». Plan de energía alto (en portátil «Alto rendimiento», sin cocinarla), Modo Juego, grabación de fondo fuera, juegos en ventana con latencia de pantalla completa, ratón 1:1, prioridad al primer plano y GPU scheduling por hardware (HAGS, necesita reiniciar).",
        en: "My pick, no placebo: seven tweaks that genuinely help on almost any PC and undo with \"Restore profile\". High power plan (\"High performance\" on laptops, without cooking it), Game Mode, background recording off, windowed games with fullscreen latency, 1:1 mouse, foreground priority and hardware GPU scheduling (HAGS, needs a restart).",
        tweaks: &["power-plan", "game-mode", "game-dvr", "windowed-flip", "mouse-precision", "foreground-boost", "hags"],
        optional: &[], exes: &[],
        why_es: "Por qué entra cada ajuste:\n• Plan de energía (power-plan) 🔒: la CPU deja de bajar de frecuencia entre fotogramas y los mínimos de FPS se estabilizan. En portátil Novanner activa «Alto rendimiento», no «Máximo», para no cocinarla; juega enchufado.\n• Modo Juego (game-mode): Windows prioriza el juego en primer plano y pausa actualizaciones y mantenimiento mientras juegas.\n• Grabación en segundo plano fuera (game-dvr): la Game Bar deja de grabar sin que lo pidas, causa clásica de tirones; las capturas manuales con Win+G siguen funcionando.\n• Juegos en ventana con latencia de pantalla completa (windowed-flip): el modelo flip da menos input lag y VRR/FreeSync en ventana o sin bordes, sin apagar las optimizaciones de pantalla completa (apagarlas hoy suele empeorar).\n• Ratón 1:1 (mouse-precision): sin aceleración, el mismo movimiento de mano mueve siempre lo mismo la mira.\n• Prioridad al primer plano (foreground-boost): Win32PrioritySeparation = 0x26, quantums cortos con más CPU para la ventana activa; respuesta más rápida del juego.\n• GPU scheduling por hardware (hags): la gráfica gestiona su memoria de vídeo, menos latencia y menos carga de CPU con drivers modernos. Necesita reiniciar; si tu driver da tirones con él, restaura el perfil y listo.\n\nLo que Nova NO incluye y por qué: Integridad de memoria/VBS/HVCI (baja una protección de seguridad real; solo individual con su candado, nunca en un perfil), purga de standby (con RAM de sobra no aporta y puede dar tirones), cambios de DNS (no dan FPS ni bajan el ping del juego), desactivar servicios a lo loco (rompe cosas y con SSD/RAM modernos el efecto es nulo), temporizadores globales, Nagle y NetworkThrottling (clásicos de guía de optimización: en Windows moderno el beneficio medible suele ser cero). Si un ajuste no se puede medir, no entra.",
        why_en: "Why each tweak is in:\n• Power plan (power-plan) 🔒: the CPU stops downclocking between frames and FPS lows steady. On laptops Novanner uses \"High performance\", not \"Ultimate\", so it does not cook; play plugged in.\n• Game Mode (game-mode): Windows prioritizes the foreground game and holds updates and maintenance while you play.\n• Background recording off (game-dvr): Game Bar stops recording unasked, a classic cause of stutter; manual Win+G captures still work.\n• Windowed games with fullscreen latency (windowed-flip): the flip model gives lower input lag and VRR/FreeSync in windowed/borderless, without disabling fullscreen optimizations (disabling them usually makes things worse today).\n• 1:1 mouse (mouse-precision): no acceleration, the same hand movement always moves your aim the same amount.\n• Foreground priority (foreground-boost): Win32PrioritySeparation = 0x26, short quantums with more CPU for the active window; faster game response.\n• Hardware GPU scheduling (hags): the GPU manages its own video memory, lower latency and less CPU work with modern drivers. Needs a restart; if your driver stutters with it, restore the profile and done.\n\nWhat Nova does NOT include and why: Memory Integrity/VBS/HVCI (lowers a real security protection; individual and gated only, never in a profile), standby purge (with RAM to spare it adds nothing and can stutter), DNS changes (no FPS, no lower in-game ping), disabling services wholesale (breaks things, and with modern SSD/RAM the effect is nil), global timers, Nagle and NetworkThrottling (optimization-guide classics: on modern Windows the measurable benefit is usually zero). If a tweak cannot be measured, it does not get in.",
        advice: &[],
    },
    Profile {
        id: "seguro", kind: "general", name: "Seguro / Safe",
        es: "Lo imprescindible, sin riesgo: plan de energía, Modo Juego, grabación de fondo fuera, input sin aceleración y menos cosas en segundo plano. Para empezar o si quieres tocar lo mínimo.",
        en: "The essentials, no risk: power plan, Game Mode, background recording off, no mouse acceleration and less in the background. To start, or if you want to touch as little as possible.",
        tweaks: BASE, optional: &["menu-delay", "startup-delay", "nic-power", "timer-resolution"], exes: &[], why_es: "", why_en: "", advice: &[],
    },
    Profile {
        id: "competitivo", kind: "general", name: "Competitivo / Competitive",
        es: "Para shooters y juegos online: lo del perfil Seguro más planificación de CPU para el juego, red sin frenos, adaptador sin ahorro de energía y núcleos siempre despiertos. Busca latencia baja y mínimos de FPS estables.",
        en: "For shooters and online games: everything in Safe plus CPU scheduling for the game, unthrottled network, no adapter power saving and cores always awake. Aims for low latency and steady FPS lows.",
        tweaks: COMPETITIVE, optional: GAME_OPTIONAL, exes: &[], why_es: "", why_en: "", advice: &[],
    },
    Profile {
        id: "maximo", kind: "general", name: "Máximo / Maximum",
        es: "Para PC modestos o con poca RAM: todo lo competitivo más quitar efectos visuales, servicios de segundo plano, Superfetch y Edge precargado. Más FPS a costa de un Windows más simple.",
        en: "For modest or low-RAM PCs: everything in Competitive plus visual effects, background services, Superfetch and Edge preloading off. More FPS at the cost of a plainer Windows.",
        tweaks: &[
            "power-plan", "game-mode", "game-dvr", "windowed-flip", "mouse-precision", "foreground-boost", "network-throttling", "delivery-optimization", "background-apps", "mmcss-games", "nagle",
            "nic-power", "timer-resolution", "core-parking", "usb-pcie", "telemetry", "widgets-off", "visual-effects", "transparency-off", "edge-background-off", "sysmain", "search-indexer", "power-throttling",
        ],
        optional: &["search-indexer-off", "xbox-services", "hags", "mpo-off"], exes: &[], why_es: "", why_en: "", advice: &[],
    },
    Profile {
        id: "portatil", kind: "general", name: "Portátil / Laptop",
        es: "Para portátiles: plan «Alto rendimiento» (no «Máximo»), núcleos, USB y PCIe solo con el cargador puesto, y sin tocar el estrangulamiento de energía ni el temporizador, para no gastar batería ni calentar de más. Juega enchufado.",
        en: "For laptops: \"High performance\" plan (not \"Ultimate\"), cores, USB and PCIe only when plugged in, and power throttling and the timer left alone, so battery and heat are not wasted. Play plugged in.",
        tweaks: &["power-plan", "game-mode", "game-dvr", "windowed-flip", "mouse-precision", "foreground-boost", "network-throttling", "delivery-optimization", "background-apps", "core-parking", "usb-pcie", "widgets-off", "edge-background-off"],
        optional: &["nic-power", "visual-effects", "transparency-off", "mmcss-games"], exes: &[], why_es: "", why_en: "", advice: &[],
    },
    // ---------------------------------------------------------------- games
    Profile {
        id: "fortnite", kind: "game", name: "Fortnite",
        es: "Windows al máximo para Fortnite. Dentro del juego, Epic recomienda modo de rendimiento y bajar calidad de sombras y efectos; consejos abajo.",
        en: "Windows tuned for Fortnite. Inside the game, Epic recommends Performance mode and lower shadow and effect quality; tips below.",
        tweaks: COMPETITIVE, optional: GAME_OPTIONAL, exes: &["fortniteclient-win64-shipping", "fortnitelauncher"],
        why_es: "", why_en: "", advice: &[
            Advice { es: "Activa el «Modo de rendimiento» (renderizado DX11 más ligero) en Ajustes > Vídeo: es lo que más FPS da en equipos modestos.", en: "Turn on \"Performance mode\" (lighter DX11 rendering) in Settings > Video: it gives the most FPS on modest PCs.", source: "https://www.epicgames.com/help/c-202300000001636/c-202300000001719/improve-low-fps-in-fortnite-on-pc-a202300000014026" },
            Advice { es: "Pon el juego en pantalla completa y desactiva la Xbox Game Bar (Novanner ya apaga su grabación de fondo).", en: "Run the game fullscreen and turn off the Xbox Game Bar (Bear Performance already turns off its background recording).", source: "https://www.epicgames.com/help/c-202300000001636/c-202300000001719/improve-low-fps-in-fortnite-on-pc-a202300000014026" },
            Advice { es: "Sombras, efectos y post-procesado en Bajo; distancia de visión según tu GPU; en torneo, limita FPS al doble de tu refresco para que el tiempo de fotograma sea estable.", en: "Shadows, effects and post-processing on Low; view distance as your GPU allows; in competitive play cap FPS at twice your refresh rate for steady frame times.", source: "https://store.epicgames.com/news/fortnite-on-pc-best-settings-for-competitive-play-in-2026/?lang=en-US" },
            Advice { es: "En portátil o PC con dos gráficas, asigna FortniteClient-Win64-Shipping.exe a la gráfica de alto rendimiento (Ajustes de Windows > Pantalla > Gráficos).", en: "On a laptop or dual-GPU PC, assign FortniteClient-Win64-Shipping.exe to the high-performance GPU (Windows Settings > Display > Graphics).", source: "https://www.epicgames.com/help/c-202300000001636/c-202300000001719/improve-low-fps-in-fortnite-on-pc-a202300000014026" },
        ],
    },
    Profile {
        id: "valorant", kind: "game", name: "VALORANT",
        es: "VALORANT depende sobre todo de la CPU y no admite opciones de lanzamiento. Perfil de latencia y frame pacing; sin cambios de registro sobre su ejecutable por Vanguard.",
        en: "VALORANT is mostly CPU-bound and has no launch options. A latency and frame-pacing profile; no registry changes on its executable because of Vanguard.",
        tweaks: COMPETITIVE, optional: GAME_OPTIONAL, exes: &["valorant-win64-shipping", "valorant"],
        why_es: "", why_en: "", advice: &[
            Advice { es: "Limita los FPS (por ejemplo a tu refresco o al doble) en vez de dejarlos sin límite si tienes tirones; V-Sync desactivado.", en: "Cap FPS (for example at your refresh rate or twice it) instead of leaving them unlimited if you get stutter; V-Sync off.", source: "https://support.riotgames.com/riot/performance/optimize-graphics-settings-for-better-fps-windows-and-mac" },
            Advice { es: "Calidad de material, detalle y texturas en Bajo/Medio; Mejorar claridad y Bloom desactivados; sombras fuera. Es un juego de CPU: estos ajustes ayudan menos a una CPU lenta.", en: "Material, detail and texture quality on Low/Medium; Improve Clarity and Bloom off; shadows off. It is a CPU game: these help less on a slow CPU.", source: "https://digitaltrends.com/computing/valorant-performance-guide" },
            Advice { es: "Si el panel de tu gráfica tiene un perfil propio para VALORANT, comprueba que no choque con los ajustes del juego (Riot avisa de que pueden entrar en conflicto).", en: "If your GPU control panel has its own VALORANT profile, check it does not clash with the in-game settings (Riot warns they can conflict).", source: "https://support.riotgames.com/riot/performance/optimize-graphics-settings-for-better-fps-windows-and-mac" },
        ],
    },
    Profile {
        id: "cs2", kind: "game", name: "Counter-Strike 2",
        es: "CS2 usa mucha CPU y se beneficia de baja latencia. Mantén las opciones de lanzamiento mínimas: las de CS:GO (-tickrate, -d3d9ex, -threads) ya no sirven.",
        en: "CS2 uses a lot of CPU and benefits from low latency. Keep launch options minimal: the CS:GO ones (-tickrate, -d3d9ex, -threads) no longer do anything.",
        tweaks: COMPETITIVE, optional: GAME_OPTIONAL, exes: &["cs2"],
        why_es: "", why_en: "", advice: &[
            Advice { es: "Opciones de lanzamiento recomendadas por las guías actuales: pocas y solo las que siguen vigentes (por ejemplo -novid). Evita las heredadas de CS:GO.", en: "Launch options current guides recommend: few, and only ones still valid (for example -novid). Avoid the ones inherited from CS:GO.", source: "https://csdb.gg/guides/fps-optimization-guide/" },
            Advice { es: "Sombras y efectos en bajo, modelo/textura medios, MSAA según tu GPU, V-Sync desactivado y Reflex activado si tienes NVIDIA.", en: "Shadows and effects on low, model/texture medium, MSAA as your GPU allows, V-Sync off and Reflex on if you have NVIDIA.", source: "https://refrag.gg/blog/the-ultimate-cs2-optimization-guide" },
        ],
    },
    Profile {
        id: "apex", kind: "game", name: "Apex Legends",
        es: "Apex es exigente con CPU y RAM. EA documenta +fps_max para limitar o liberar FPS; las opciones tipo -high son de la comunidad y pueden dar inestabilidad, por eso no se aplican.",
        en: "Apex is demanding on CPU and RAM. EA documents +fps_max to cap or uncap FPS; options like -high are community lore and can be unstable, so they are not applied.",
        tweaks: COMPETITIVE, optional: GAME_OPTIONAL, exes: &["r5apex", "r5apex_dx12"],
        why_es: "", why_en: "", advice: &[
            Advice { es: "Pon la calidad en los valores más bajos que toleres (texturas según tu VRAM); es el cambio que EA recomienda para ganar FPS.", en: "Set quality to the lowest values you can stand (textures as your VRAM allows); it is the change EA recommends to gain FPS.", source: "https://help.ea.com/en//articles/apex-legends/best-settings-pc/" },
            Advice { es: "Para fijar o quitar el límite de FPS usa la opción de lanzamiento +fps_max (por ejemplo +fps_max unlimited).", en: "To set or remove the FPS cap use the +fps_max launch option (for example +fps_max unlimited).", source: "https://help.ea.com/sv/articles/apex-legends/change-and-cap-fps/" },
        ],
    },
    Profile {
        id: "warzone", kind: "game", name: "Call of Duty / Warzone",
        es: "Juego muy pesado: libera CPU, RAM y disco. Los ajustes de dentro (calidad de textura y sombras) son los que más FPS dan.",
        en: "A very heavy game: frees CPU, RAM and disk. The in-game settings (texture and shadow quality) give the most FPS.",
        tweaks: COMPETITIVE, optional: GAME_OPTIONAL, exes: &["cod", "modernwarfare", "blackops6", "warzone"],
        why_es: "", why_en: "", advice: &[
            Advice { es: "Pantalla completa (no sin bordes), textura y calidad de sombras en bajo/medio; efectos de partículas y de profundidad de campo desactivados.", en: "Fullscreen (not borderless), texture and shadow quality low/medium; particle and depth-of-field effects off.", source: "https://dexerto.com/call-of-duty/best-warzone-2-settings-on-pc-for-higher-fps-1986083" },
            Advice { es: "Instala el juego en un SSD y compila los shaders antes de jugar: evita tirones de carga.", en: "Install the game on an SSD and let shaders compile before playing: it avoids loading stutter.", source: "https://windowsreport.com/best-warzone-settings-pc/" },
        ],
    },
    Profile {
        id: "lol", kind: "game", name: "League of Legends",
        es: "LoL es ligero; lo que más pesa es el ping y las cargas de fondo. Perfil suave centrado en estabilidad.",
        en: "LoL is light; ping and background load matter most. A gentle profile focused on stability.",
        tweaks: LIGHT, optional: &["nic-power", "nagle", "qos-games"], exes: &["league of legends", "leagueclient"],
        why_es: "", why_en: "", advice: &[
            Advice { es: "Riot recomienda limitar a 60 FPS si hay tirones, desactivar V-Sync y probar pantalla completa frente a sin bordes.", en: "Riot recommends capping at 60 FPS if you get stutter, turning V-Sync off and trying fullscreen against borderless.", source: "https://support-leagueoflegends.riotgames.com/hc/articles/201752684" },
        ],
    },
    Profile {
        id: "minecraft", kind: "game", name: "Minecraft",
        es: "Minecraft Java depende de CPU y de la memoria Java. El perfil libera CPU y RAM; los ajustes de dentro y de memoria los haces tú en el launcher.",
        en: "Minecraft Java depends on CPU and Java memory. The profile frees CPU and RAM; the in-game and memory settings are yours to set in the launcher.",
        tweaks: CPU_BOUND, optional: &["nagle", "nic-power"], exes: &["javaw", "minecraft", "minecraftlauncher"],
        why_es: "", why_en: "", advice: &[
            Advice { es: "Gráficos en Rápido, límite de FPS ilimitado, distancia de renderizado 8–12 y simulación baja si hace falta.", en: "Graphics on Fast, unlimited FPS, render distance 8–12 and lower simulation distance if needed.", source: "https://github.com/brucethemoose/Minecraft-Performance-Flags-Benchmarks" },
            Advice { es: "Asigna entre 4 y 6 GB de memoria en el launcher (más no ayuda y puede empeorar los tirones del recolector de basura).", en: "Give the game 4–6 GB in the launcher (more does not help and can worsen garbage-collection stutter).", source: "https://blog.curseforge.com/how-to-allocate-more-ram-to-minecraft/" },
        ],
    },
    Profile {
        id: "gtav", kind: "game", name: "GTA V",
        es: "GTA V gana más con la configuración avanzada que con Windows. El perfil libera CPU, RAM y disco para quitar tirones.",
        en: "GTA V gains more from its advanced settings than from Windows. The profile frees CPU, RAM and disk to remove stutter.",
        tweaks: CPU_BOUND, optional: GAME_OPTIONAL, exes: &["gta5", "gta5_enhanced", "playgtav"],
        why_es: "", why_en: "", advice: &[
            Advice { es: "En Gráficos avanzados desactiva Sombras largas, Alta resolución y Detalle alto en vuelo; pasto en Normal.", en: "In Advanced Graphics turn off Long Shadows, High Resolution and High Detail Streaming While Flying; grass on Normal.", source: "https://www.nvidia.com/en-us/geforce/news/grand-theft-auto-v-pc-graphics-and-performance-guide/" },
            Advice { es: "El MSAA de reflejos y el MSAA general cuestan muchos FPS; usa FXAA si necesitas ganar fluidez.", en: "Reflection MSAA and general MSAA cost a lot of FPS; use FXAA if you need smoothness.", source: "https://avg.com/en/signal/gta-v-performance-guide" },
        ],
    },
    Profile {
        id: "r6", kind: "game", name: "Rainbow Six Siege",
        es: "Siege depende mucho de la CPU. Las guías recomiendan Vulkan si tu PC lo soporta y calidad de sombras/iluminación baja.",
        en: "Siege leans heavily on the CPU. Guides recommend Vulkan if your PC supports it and low shadow/lighting quality.",
        tweaks: COMPETITIVE, optional: GAME_OPTIONAL, exes: &["rainbowsix", "rainbowsix_vulkan"],
        why_es: "", why_en: "", advice: &[
            Advice { es: "Prueba el renderizado Vulkan y deja las sombras e iluminación en Bajo; son lo que más FPS cuesta.", en: "Try the Vulkan renderer and set shadows and lighting to Low; they cost the most FPS.", source: "https://siege.gg/news/best-rainbow-six-siege-settings-for-fps-boost-and-competitive-edge-in-2025" },
        ],
    },
    Profile {
        id: "overwatch", kind: "game", name: "Overwatch 2",
        es: "Overwatch 2 premia la baja latencia: V-Sync fuera, «Reducir buffering» activado y pantalla completa.",
        en: "Overwatch 2 rewards low latency: V-Sync off, \"Reduce Buffering\" on and fullscreen.",
        tweaks: COMPETITIVE, optional: GAME_OPTIONAL, exes: &["overwatch"],
        why_es: "", why_en: "", advice: &[
            Advice { es: "Pantalla completa, V-Sync desactivado y «Reducir buffering» activado; limita los FPS al doble de tu refresco si la GPU pasa del 95 %.", en: "Fullscreen, V-Sync off and \"Reduce Buffering\" on; cap FPS at twice your refresh rate if the GPU goes past 95%.", source: "https://hone.gg/blog/overwatch-2-settings/" },
        ],
    },
    Profile {
        id: "rust", kind: "game", name: "Rust",
        es: "Rust gasta mucha RAM y CPU. El perfil libera ambas; en el juego, ajusta el «GC Buffer» según tu memoria.",
        en: "Rust uses a lot of RAM and CPU. The profile frees both; in game, set the GC Buffer to match your memory.",
        tweaks: CPU_BOUND, optional: GAME_OPTIONAL, exes: &["rustclient"],
        why_es: "", why_en: "", advice: &[
            Advice { es: "El «GC Buffer» (pestaña Experimental) entre 2048 y 4096 reduce tirones si tienes RAM de sobra; no lo subas más de lo que tengas.", en: "The GC Buffer (Experimental tab) between 2048 and 4096 reduces stutter if you have RAM to spare; do not raise it beyond what you have.", source: "https://hone.gg/blog/best-rust-settings-for-pc/" },
            Advice { es: "Con `perf 1` en la consola (F1) ves los FPS reales y compruebas si un cambio ayudó. Muchas opciones de lanzamiento populares son placebo.", en: "With `perf 1` in the console (F1) you see real FPS and can check whether a change helped. Many popular launch options are placebo.", source: "https://dignitas.gg/articles/best-rust-settings-for-pvp-combat-boost-fps-spot-enemies-faster" },
        ],
    },
    Profile {
        id: "roblox", kind: "game", name: "Roblox",
        es: "Roblox ya incluye un límite de FPS propio: no hace falta un «unlocker». El perfil libera CPU y asigna prioridad; en portátil, fuerza la gráfica dedicada.",
        en: "Roblox now has its own FPS cap setting: no \"unlocker\" is needed. The profile frees CPU and sets priority; on laptops, force the dedicated GPU.",
        tweaks: LIGHT, optional: &["power-plan", "nic-power"], exes: &["robloxplayerbeta", "robloxplayer"],
        why_es: "", why_en: "", advice: &[
            Advice { es: "Usa la opción «Fotogramas máximos» de Roblox en lugar de programas de terceros; pon el modo gráfico en Manual y baja la calidad de 1 en 1 si no llegas a tus FPS.", en: "Use Roblox's built-in Maximum Frame Rate option instead of third-party tools; set the graphics mode to Manual and lower quality one step at a time if you miss your FPS.", source: "https://betterfps.com/blog/how-to-increase-fps-in-roblox" },
            Advice { es: "En portátiles, Windows a veces ejecuta Roblox en la gráfica integrada: asígnale la de alto rendimiento (Novanner lo hace al optimizar el juego en Juegos).", en: "On laptops Windows sometimes runs Roblox on the integrated GPU: assign it the high-performance one (Novanner does that when you optimize the game in Games).", source: "https://www.guidingtech.com/boost-graphics-and-fps-in-roblox/" },
        ],
    },
];

pub fn find(id: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|p| p.id == id)
}

/// Which performance effects ("fps", "latency", "ping"…) a set of optimizations aims at.
pub fn effects_of(ids: &[&str]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for id in ids {
        if let Some(e) = crate::explain::of(id) {
            for effect in e.effects {
                if !out.contains(effect) {
                    out.push(effect);
                }
            }
        }
    }
    out
}

/// Does this library game belong to a profile? (Executable name, case-insensitive.)
pub fn matches_game(profile: &Profile, path: &str) -> bool {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path).to_lowercase();
    let stem = file.strip_suffix(".exe").unwrap_or(&file);
    profile.exes.contains(&stem)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;

    #[test]
    fn profile_ids_are_unique() {
        let mut ids: Vec<&str> = PROFILES.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), PROFILES.len());
    }

    #[test]
    fn every_profile_references_real_tweaks_without_overlap() {
        let real: Vec<&str> = catalog::tweaks().iter().map(|t| t.id).collect();
        for p in PROFILES {
            for id in p.tweaks.iter().chain(p.optional) {
                assert!(real.contains(id), "{} -> unknown tweak {id}", p.id);
            }
            assert!(!p.tweaks.iter().any(|t| p.optional.contains(t)), "{}: a tweak is both applied and optional", p.id);
            let mut own = p.tweaks.to_vec();
            own.sort();
            own.dedup();
            assert_eq!(own.len(), p.tweaks.len(), "{} repeats a tweak", p.id);
            assert!(!p.es.is_empty() && !p.en.is_empty());
        }
    }

    #[test]
    fn every_game_advice_has_a_https_source() {
        for p in PROFILES.iter().filter(|p| p.kind == "game") {
            assert!(!p.advice.is_empty(), "{} has no advice", p.id);
            assert!(!p.exes.is_empty(), "{} has no executables", p.id);
            for a in p.advice {
                assert!(a.source.starts_with("https://"), "{}: {}", p.id, a.source);
                assert!(!a.es.is_empty() && !a.en.is_empty());
            }
        }
    }

    #[test]
    fn profiles_never_include_the_risky_tweaks_by_default() {
        for p in PROFILES {
            for risky in ["hags", "fullscreen-dvr-policy", "qos-games", "memory-integrity-off", "mpo-off", "gpu-ulps"] {
                // 0.6.5: única excepción, «Recomendado por Nova» lleva
                // HAGS a propósito (pedido expreso de Tony, reversible
                // restaurando el perfil y explicado en su why).
                if p.id == "nova" && risky == "hags" {
                    continue;
                }
                assert!(!p.tweaks.contains(&risky), "{} applies {risky} by default", p.id);
            }
        }
    }

    #[test]
    fn nova_profile_is_the_measured_seven_without_placebo() {
        let nova = find("nova").expect("perfil Recomendado por Nova");
        assert_eq!(nova.kind, "general");
        assert_eq!(
            nova.tweaks,
            ["power-plan", "game-mode", "game-dvr", "windowed-flip", "mouse-precision", "foreground-boost", "hags"]
        );
        assert!(nova.optional.is_empty());
        // Sin VBS/HVCI ni placebo/riesgo, ni siquiera como opcionales.
        for fuera in [
            "memory-integrity-off", "nagle", "network-throttling", "timer-resolution", "mmcss-games",
            "fullscreen-dvr-policy", "sysmain", "search-indexer", "search-indexer-off", "telemetry",
            "core-parking", "power-throttling", "mpo-off", "qos-games",
        ] {
            assert!(!nova.tweaks.contains(&fuera) && !nova.optional.contains(&fuera), "nova incluye {fuera}");
        }
        // El único candado es el plan de energía, y aplicar perfil ya
        // pide la confirmación armada con su aviso 🔒 en la UI.
        let gated: Vec<&&str> = nova.tweaks.iter().filter(|t| catalog::is_gated(t)).collect();
        assert_eq!(gated, [&"power-plan"]);
        // Explicación por ajuste + lo que no incluye, en ambos idiomas.
        for id in nova.tweaks {
            assert!(nova.why_es.contains(id), "why_es no explica {id}");
            assert!(nova.why_en.contains(id), "why_en no explica {id}");
        }
        assert!(nova.why_es.contains("NO incluye") && nova.why_es.contains("HVCI"));
        assert!(nova.why_en.contains("does NOT include") && nova.why_en.contains("HVCI"));
    }

    #[test]
    fn no_profile_includes_memory_integrity() {
        // VBS/HVCI solo individual con su candado, nunca dentro de un perfil.
        for p in PROFILES {
            assert!(!p.tweaks.contains(&"memory-integrity-off"), "{}", p.id);
            assert!(!p.optional.contains(&"memory-integrity-off"), "{}", p.id);
        }
    }

    #[test]
    fn laptop_profile_skips_battery_costly_tweaks() {
        let laptop = find("portatil").unwrap();
        assert!(!laptop.tweaks.contains(&"power-throttling") && !laptop.tweaks.contains(&"timer-resolution"));
    }

    #[test]
    fn games_match_by_executable_name() {
        let valorant = find("valorant").unwrap();
        assert!(matches_game(valorant, "C:\\Riot Games\\VALORANT\\live\\ShooterGame\\Binaries\\Win64\\VALORANT-Win64-Shipping.exe"));
        assert!(!matches_game(valorant, "C:\\G\\cs2.exe"));
    }

    #[test]
    fn effects_are_collected_once() {
        let effects = effects_of(&["mouse-precision", "foreground-boost"]);
        assert_eq!(effects.iter().filter(|e| **e == "latency").count(), 1);
    }
}
