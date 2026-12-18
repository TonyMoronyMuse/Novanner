//! Novanner by TonyMorony — Rendimiento/Gaming.
//!
//! Catálogo basado en Bear Performance, de Bear Client y Saayk (MIT);
//! ver `LICENSE-BEAR`.
//! Declarative tweak catalog, ported verbatim from the Electron catalog.cjs.
//! Each tweak: id, group, risk, recommended, reboot, es/en [title, text] and its ops (JSON, the
//! same shapes the engine stores, so old saved changes stay restorable).

use serde_json::{json, Value};

pub struct Tweak {
    pub id: &'static str,
    pub group: &'static str,
    pub risk: &'static str,
    pub recommended: bool,
    pub reboot: &'static str,
    pub es: [&'static str; 2],
    pub en: [&'static str; 2],
    pub ops: Vec<Value>,
}

pub const GROUPS: &[(&str, &str, &str)] = &[
    ("power", "Energía y CPU", "Power and CPU"),
    ("input", "Input lag", "Input lag"),
    ("gpu", "Gráficos", "Graphics"),
    ("network", "Red y ping", "Network and ping"),
    ("system", "Windows", "Windows"),
    ("services", "Servicios en segundo plano", "Background services"),
];

pub fn tweaks() -> Vec<Tweak> {
    vec![
        Tweak {
            id: "power-plan", group: "power", risk: "safe", recommended: true, reboot: "none",
            es: ["Plan de máximo rendimiento", "Activa «Rendimiento máximo» (o «Alto rendimiento»): la CPU no baja de frecuencia entre fotograma y fotograma. Más consumo y algo más de calor."],
            en: ["Maximum performance power plan", "Switches to Ultimate (or High) performance so the CPU stops downclocking between frames. More power use and some extra heat."],
            ops: vec![json!({"kind":"plan"})],
        },
        Tweak {
            id: "game-mode", group: "system", risk: "safe", recommended: true, reboot: "none",
            es: ["Modo Juego de Windows", "Windows da prioridad al juego en primer plano y pausa actualizaciones y tareas de mantenimiento mientras juegas."],
            en: ["Windows Game Mode", "Windows prioritizes the foreground game and holds updates and maintenance while you play."],
            ops: vec![json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\GameBar","name":"AutoGameModeEnabled","type":"dword","value":1}), json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\GameBar","name":"AllowAutoGameMode","type":"dword","value":1})],
        },
        Tweak {
            id: "game-dvr", group: "system", risk: "safe", recommended: true, reboot: "relogin",
            es: ["Apagar la grabación en segundo plano (Game DVR)", "La Xbox Game Bar deja de grabar en segundo plano, una causa clásica de tirones. Las capturas manuales con Win+G siguen funcionando."],
            en: ["Turn off background recording (Game DVR)", "Game Bar stops recording in the background, a classic cause of stutter. Manual captures with Win+G still work."],
            ops: vec![json!({"kind":"reg","key":"HKCU\\System\\GameConfigStore","name":"GameDVR_Enabled","type":"dword","value":0}), json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR","name":"AppCaptureEnabled","type":"dword","value":0})],
        },
        Tweak {
            id: "menu-delay", group: "system", risk: "safe", recommended: true, reboot: "relogin",
            es: ["Menús instantáneos", "Quita el retraso de 400 ms al abrir menús y submenús de Windows."],
            en: ["Instant menus", "Removes the 400 ms delay before Windows menus and submenus open."],
            ops: vec![json!({"kind":"reg","key":"HKCU\\Control Panel\\Desktop","name":"MenuShowDelay","type":"sz","value":"0"})],
        },
        Tweak {
            id: "windowed-flip", group: "gpu", risk: "safe", recommended: true, reboot: "relogin",
            es: ["Juegos en ventana con latencia de pantalla completa", "Activa las «optimizaciones para juegos en ventana» de Windows: los juegos DX10/DX11 en ventana o sin bordes usan el modelo flip, con menos input lag y soporte de VRR/FreeSync."],
            en: ["Windowed games with fullscreen latency", "Turns on Windows \"optimizations for windowed games\": DX10/DX11 games in windowed or borderless mode use the flip model, with less input lag and VRR/FreeSync support."],
            ops: vec![json!({"kind":"dxFlag","flag":"SwapEffectUpgradeEnable","value":"1"})],
        },
        Tweak {
            id: "startup-delay", group: "system", risk: "safe", recommended: true, reboot: "none",
            es: ["Arranque sin espera", "Las apps de inicio arrancan sin el retraso artificial que Windows añade al encender."],
            en: ["No startup delay", "Startup apps launch without the artificial delay Windows adds at sign-in."],
            ops: vec![json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Serialize","name":"StartupDelayInMSec","type":"dword","value":0})],
        },
        Tweak {
            id: "mouse-precision", group: "input", risk: "safe", recommended: true, reboot: "relogin",
            es: ["Ratón 1:1 (sin aceleración)", "Apaga «Mejorar precisión del puntero»: el mismo movimiento de mano mueve siempre lo mismo la mira. Clave en shooters."],
            en: ["1:1 mouse (no acceleration)", "Turns off \"Enhance pointer precision\": the same hand movement always moves your aim the same amount."],
            ops: vec![json!({"kind":"reg","key":"HKCU\\Control Panel\\Mouse","name":"MouseSpeed","type":"sz","value":"0"}), json!({"kind":"reg","key":"HKCU\\Control Panel\\Mouse","name":"MouseThreshold1","type":"sz","value":"0"}), json!({"kind":"reg","key":"HKCU\\Control Panel\\Mouse","name":"MouseThreshold2","type":"sz","value":"0"})],
        },
        Tweak {
            id: "foreground-boost", group: "input", risk: "safe", recommended: true, reboot: "none",
            es: ["Prioridad al primer plano", "Quantums cortos y variables con más tiempo de CPU para la ventana activa (Win32PrioritySeparation = 0x26). Respuesta más rápida del juego."],
            en: ["Foreground priority", "Short, variable quantums with a boost for the active window (Win32PrioritySeparation = 0x26)."],
            ops: vec![json!({"kind":"reg","key":"HKLM\\SYSTEM\\CurrentControlSet\\Control\\PriorityControl","name":"Win32PrioritySeparation","type":"dword","value":38})],
        },
        Tweak {
            id: "mmcss-games", group: "input", risk: "safe", recommended: true, reboot: "restart",
            es: ["Planificador multimedia para juegos", "El servicio MMCSS reserva menos CPU para tareas de fondo (10 %) y da prioridad alta de GPU y E/S a los juegos."],
            en: ["Multimedia scheduler for games", "MMCSS reserves less CPU for background work (10%) and gives games high GPU and I/O priority."],
            ops: vec![json!({"kind":"reg","key":"HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile","name":"SystemResponsiveness","type":"dword","value":10}), json!({"kind":"reg","key":"HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile\\Tasks\\Games","name":"GPU Priority","type":"dword","value":8}), json!({"kind":"reg","key":"HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile\\Tasks\\Games","name":"Priority","type":"dword","value":6}), json!({"kind":"reg","key":"HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile\\Tasks\\Games","name":"Scheduling Category","type":"sz","value":"High"}), json!({"kind":"reg","key":"HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile\\Tasks\\Games","name":"SFIO Priority","type":"sz","value":"High"})],
        },
        Tweak {
            id: "network-throttling", group: "network", risk: "safe", recommended: true, reboot: "restart",
            es: ["Sin limitador de red multimedia", "Windows deja de frenar el tráfico de red mientras suena audio o vídeo, que en juegos online sube el ping."],
            en: ["No multimedia network throttling", "Windows stops throttling network traffic while audio or video plays, which raises ping in online games."],
            ops: vec![json!({"kind":"reg","key":"HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile","name":"NetworkThrottlingIndex","type":"dword","value":4294967295u64})],
        },
        Tweak {
            id: "nagle", group: "network", risk: "safe", recommended: true, reboot: "restart",
            es: ["Paquetes sin espera (Nagle off)", "Cada paquete pequeño sale al momento en vez de agruparse: menos latencia en juegos que usan TCP (LoL, MMOs, Minecraft)."],
            en: ["Send packets right away (Nagle off)", "Small packets leave immediately instead of being batched: lower latency in TCP games."],
            ops: vec![json!({"kind":"tcpInterfaces"})],
        },
        Tweak {
            id: "nic-power", group: "network", risk: "safe", recommended: true, reboot: "restart",
            es: ["Tarjeta de red sin ahorro de energía", "Ethernet y Wi-Fi dejan de dormirse y apagan Energy Efficient Ethernet / Green Ethernet: sin picos de ping al «despertar» el enlace en plena partida."],
            en: ["Network adapter without power saving", "Ethernet and Wi-Fi stop sleeping and turn off Energy Efficient Ethernet / Green Ethernet: no ping spikes when the link wakes up mid-match."],
            ops: vec![json!({"kind":"nic"})],
        },
        Tweak {
            id: "delivery-optimization", group: "network", risk: "safe", recommended: true, reboot: "none",
            es: ["Windows Update sin subir a otros PCs", "Windows deja de compartir actualizaciones con otros equipos por Internet (Delivery Optimization). Tu subida queda libre para el juego."],
            en: ["Windows Update stops uploading to other PCs", "Windows stops sharing updates with other computers over the Internet (Delivery Optimization). Your upload stays free for the game."],
            ops: vec![json!({"kind":"reg","key":"HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\DeliveryOptimization","name":"DODownloadMode","type":"dword","value":0})],
        },
        Tweak {
            id: "hags", group: "gpu", risk: "safe", recommended: false, reboot: "restart",
            es: ["Programación de GPU acelerada por hardware", "La tarjeta gráfica gestiona su propia memoria de vídeo (HAGS): menos latencia y menos carga de CPU con drivers modernos."],
            en: ["Hardware-accelerated GPU scheduling", "The GPU manages its own video memory (HAGS): lower latency and less CPU work with modern drivers."],
            ops: vec![json!({"kind":"reg","key":"HKLM\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers","name":"HwSchMode","type":"dword","value":2})],
        },
        Tweak {
            id: "visual-effects", group: "system", risk: "advanced", recommended: false, reboot: "relogin",
            es: ["Efectos visuales para rendimiento", "Quita animaciones y sombras de Windows. Libera CPU/GPU en PCs modestos; Windows se verá más simple."],
            en: ["Visual effects for performance", "Turns off Windows animations and shadows. Frees CPU/GPU on modest PCs; Windows will look plainer."],
            ops: vec![json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VisualEffects","name":"VisualFXSetting","type":"dword","value":2})],
        },
        Tweak {
            id: "timer-resolution", group: "input", risk: "safe", recommended: true, reboot: "restart",
            es: ["Resolución de temporizador global", "En Windows 11 los juegos vuelven a poder pedir el temporizador de 0,5 ms para todo el sistema: frame pacing más estable."],
            en: ["Global timer resolution", "On Windows 11 games can again request the 0.5 ms timer system-wide: steadier frame pacing."],
            ops: vec![json!({"kind":"reg","key":"HKLM\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\kernel","name":"GlobalTimerResolutionRequests","type":"dword","value":1})],
        },
        Tweak {
            id: "telemetry", group: "services", risk: "safe", recommended: true, reboot: "restart",
            es: ["Telemetría de Windows apagada", "Detiene DiagTrack y dmwappushservice, que envían datos de uso en segundo plano y consumen disco y red."],
            en: ["Windows telemetry off", "Stops DiagTrack and dmwappushservice, which send usage data in the background and use disk and network."],
            ops: vec![json!({"kind":"service","name":"DiagTrack","start":4}), json!({"kind":"service","name":"dmwappushservice","start":4}), json!({"kind":"reg","key":"HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection","name":"AllowTelemetry","type":"dword","value":0})],
        },
        Tweak {
            id: "background-apps", group: "system", risk: "safe", recommended: true, reboot: "relogin",
            es: ["Apps de la Tienda sin segundo plano", "Las apps de Microsoft Store no se quedan corriendo ocultas. Sus notificaciones pueden llegar al abrirlas."],
            en: ["No background Store apps", "Microsoft Store apps stop running hidden. Their notifications may only arrive when you open them."],
            ops: vec![json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\BackgroundAccessApplications","name":"GlobalUserDisabled","type":"dword","value":1}), json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Search","name":"BackgroundAppGlobalToggle","type":"dword","value":0})],
        },
        Tweak {
            id: "fullscreen-dvr-policy", group: "gpu", risk: "safe", recommended: false, reboot: "relogin",
            es: ["Pantalla completa exclusiva real", "Los juegos en pantalla completa van directos a la GPU sin la capa de optimizaciones de Windows (menos input lag en DX9/DX11)."],
            en: ["True exclusive fullscreen", "Fullscreen games go straight to the GPU without the Windows optimization layer (less input lag in DX9/DX11)."],
            ops: vec![json!({"kind":"reg","key":"HKCU\\System\\GameConfigStore","name":"GameDVR_FSEBehaviorMode","type":"dword","value":2}), json!({"kind":"reg","key":"HKCU\\System\\GameConfigStore","name":"GameDVR_HonorUserFSEBehaviorMode","type":"dword","value":1}), json!({"kind":"reg","key":"HKCU\\System\\GameConfigStore","name":"GameDVR_DXGIHonorFSEWindowsCompatible","type":"dword","value":1})],
        },
        Tweak {
            id: "qos-games", group: "network", risk: "safe", recommended: false, reboot: "restart",
            es: ["Prioridad de red para tus juegos", "Permite que las marcas de prioridad DSCP 46 que Novanner pone a cada juego optimizado funcionen en PCs de casa. Con Wi-Fi (WMM) y routers con QoS, el tráfico del juego sale primero."],
            en: ["Network priority for your games", "Lets the DSCP 46 priority marks Novanner gives each optimized game work on home PCs. With Wi-Fi (WMM) and QoS routers, game traffic goes out first."],
            ops: vec![json!({"kind":"reg","key":"HKLM\\SYSTEM\\CurrentControlSet\\Services\\Tcpip\\QoS","name":"Do not use NLA","type":"sz","value":"1"})],
        },
        Tweak {
            id: "mpo-off", group: "gpu", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Sin Multiplane Overlay (MPO)", "Soluciona parpadeos, pantallazos negros y tirones con varios monitores o con el navegador abierto encima del juego. Úsalo si tienes esos síntomas."],
            en: ["No Multiplane Overlay (MPO)", "Fixes flicker, black flashes and stutter with several monitors or a browser open over the game. Use it if you have those symptoms."],
            ops: vec![json!({"kind":"reg","key":"HKLM\\SOFTWARE\\Microsoft\\Windows\\Dwm","name":"OverlayTestMode","type":"dword","value":5})],
        },
        Tweak {
            id: "sysmain", group: "services", risk: "advanced", recommended: false, reboot: "restart",
            es: ["SysMain (Superfetch) apagado", "Evita que Windows precargue apps en RAM y lea disco en segundo plano. Ayuda con discos duros y poca RAM; con SSD casi no cambia."],
            en: ["SysMain (Superfetch) off", "Stops Windows preloading apps into RAM and reading the disk in the background. Helps with HDDs and little RAM."],
            ops: vec![json!({"kind":"service","name":"SysMain","start":4})],
        },
        Tweak {
            id: "search-indexer", group: "services", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Indexador de búsqueda en manual", "Windows deja de indexar archivos en segundo plano. La búsqueda del menú Inicio será más lenta."],
            en: ["Search indexer on demand", "Windows stops indexing files in the background. Start menu search will be slower."],
            ops: vec![json!({"kind":"service","name":"WSearch","start":3})],
        },
        Tweak {
            id: "xbox-services", group: "services", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Servicios de Xbox en manual", "Arrancan solo cuando un juego de Xbox/Game Pass los pide, en vez de siempre."],
            en: ["Xbox services on demand", "They start only when an Xbox/Game Pass game needs them instead of always."],
            ops: vec![json!({"kind":"service","name":"XblAuthManager","start":3}), json!({"kind":"service","name":"XblGameSave","start":3}), json!({"kind":"service","name":"XboxNetApiSvc","start":3}), json!({"kind":"service","name":"XboxGipSvc","start":3})],
        },
        Tweak {
            id: "core-parking", group: "power", risk: "safe", recommended: true, reboot: "none",
            es: ["Todos los núcleos despiertos", "Desactiva el «aparcamiento» de núcleos y fija el procesador al 100 % mínimo en el plan activo: cero latencia al despertar núcleos. Más calor en reposo."],
            en: ["All cores awake", "Disables core parking and sets 100% minimum processor state in the active plan: no wake-up latency. More heat at idle."],
            ops: vec![json!({"kind":"powerSetting","sub":"54533251-82be-4824-96c1-47b60b740d00","setting":"0cc5b647-c1df-4637-891a-dec35c318583","ac":100,"dc":100}), json!({"kind":"powerSetting","sub":"54533251-82be-4824-96c1-47b60b740d00","setting":"893dee8e-2bef-41e0-89c6-b55d0929964c","ac":100,"dc":100})],
        },
        Tweak {
            id: "usb-pcie", group: "power", risk: "safe", recommended: true, reboot: "none",
            es: ["USB y PCIe sin ahorro", "El ratón, el teclado y la gráfica no entran en suspensión selectiva ni en estados de bajo consumo del enlace PCIe."],
            en: ["USB and PCIe without power saving", "Mouse, keyboard and GPU never enter USB selective suspend or PCIe link power saving."],
            ops: vec![json!({"kind":"powerSetting","sub":"2a737441-1930-4402-8d77-b2bebba308a3","setting":"48e6b7a6-50f5-4782-a5d4-53bb8f07e226","ac":0,"dc":0}), json!({"kind":"powerSetting","sub":"501a4d13-42af-4429-9fd1-a8218c268e20","setting":"ee12f906-d277-404b-b6da-e5fa1a576df5","ac":0,"dc":0})],
        },
        Tweak {
            id: "power-throttling", group: "power", risk: "advanced", recommended: true, reboot: "restart",
            es: ["Sin estrangulamiento de energía", "Windows deja de limitar la CPU de los procesos que cree «de fondo» (Power Throttling). En portátil gasta más batería."],
            en: ["No power throttling", "Windows stops limiting the CPU of processes it thinks are in the background. Uses more battery on laptops."],
            ops: vec![json!({"kind":"reg","key":"HKLM\\SYSTEM\\CurrentControlSet\\Control\\Power\\PowerThrottling","name":"PowerThrottlingOff","type":"dword","value":1})],
        },
        Tweak {
            id: "gpu-ulps", group: "gpu", risk: "advanced", recommended: false, reboot: "restart",
            es: ["AMD Radeon: sin ULPS", "Apaga el estado de ultra bajo consumo de las Radeon (ULPS): la gráfica no tarda en «despertar» y se evitan pantallazos y bajones al alternar ventanas. Solo se aplica si el driver AMD lo tiene."],
            en: ["AMD Radeon: no ULPS", "Turns off the Radeon ultra-low power state (ULPS): the GPU wakes instantly and avoids black flashes and dips when switching windows. Only applied if the AMD driver has it."],
            ops: vec![json!({"kind":"displayValue","name":"EnableUlps","value":0})],
        },
        // --- Added in 0.4.0. Each one cites the Microsoft documentation it follows. ---
        // Source: Microsoft Support, "Options to optimize gaming performance in Windows 11"
        // (turn off Memory Integrity for gaming); Windows HVCI registry key documented in
        // learn.microsoft.com/windows/security/hardware-security/enable-virtualization-based-protection-of-code-integrity
        Tweak {
            id: "memory-integrity-off", group: "power", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Integridad de memoria (HVCI) apagada", "Microsoft recomienda apagarla para jugar: suele dar varios FPS más en CPU de gama media. Reduce una protección de seguridad de Windows; actívala de nuevo desde Restauración si lo necesitas."],
            en: ["Memory integrity (HVCI) off", "Microsoft suggests turning it off for gaming: often several more FPS on mid-range CPUs. It lowers a Windows security protection; turn it back on from Restore whenever you need it."],
            ops: vec![json!({"kind":"reg","key":"HKLM\\SYSTEM\\CurrentControlSet\\Control\\DeviceGuard\\Scenarios\\HypervisorEnforcedCodeIntegrity","name":"Enabled","type":"dword","value":0})],
        },
        // Source: Policy CSP NewsAndInterests/AllowNewsAndInterests (learn.microsoft.com/windows/client-management/mdm/policy-csp-newsandinterests)
        Tweak {
            id: "widgets-off", group: "services", risk: "safe", recommended: true, reboot: "relogin",
            es: ["Widgets de Windows apagados", "Quita el panel de noticias y el tiempo, que mantiene un navegador web abierto en segundo plano gastando RAM y CPU."],
            en: ["Windows Widgets off", "Removes the news and weather board, which keeps a web view running in the background using RAM and CPU."],
            ops: vec![json!({"kind":"reg","key":"HKLM\\SOFTWARE\\Policies\\Microsoft\\Dsh","name":"AllowNewsAndInterests","type":"dword","value":0})],
        },
        // Source: Microsoft Edge policies StartupBoostEnabled and BackgroundModeEnabled (learn.microsoft.com/deployedge/microsoft-edge-policies)
        Tweak {
            id: "edge-background-off", group: "services", risk: "safe", recommended: false, reboot: "none",
            es: ["Edge sin procesos en segundo plano", "Edge deja de precargarse al iniciar Windows y de seguir abierto tras cerrarlo. Edge mostrará «administrado por tu organización»."],
            en: ["Edge without background processes", "Edge stops preloading at sign-in and staying open after you close it. Edge will show \"managed by your organization\"."],
            ops: vec![
                json!({"kind":"reg","key":"HKLM\\SOFTWARE\\Policies\\Microsoft\\Edge","name":"StartupBoostEnabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKLM\\SOFTWARE\\Policies\\Microsoft\\Edge","name":"BackgroundModeEnabled","type":"dword","value":0}),
            ],
        },
        // Source: Windows Search service (WSearch), learn.microsoft.com/windows/win32/search/-search-3x-wds-extidx-overview
        Tweak {
            id: "search-indexer-off", group: "services", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Indexador de búsqueda apagado", "Windows deja de indexar archivos en segundo plano: menos lecturas de disco y CPU. La búsqueda de archivos en el menú Inicio será más lenta."],
            en: ["Search indexer off", "Windows stops indexing files in the background: less disk and CPU use. File search in the Start menu gets slower."],
            ops: vec![json!({"kind":"service","name":"WSearch","start":4})],
        },
        // Source: Settings > Personalization > Colors > Transparency effects (value EnableTransparency)
        Tweak {
            id: "transparency-off", group: "gpu", risk: "safe", recommended: false, reboot: "none",
            es: ["Efectos de transparencia apagados", "Barra de tareas y menús opacos: algo menos de trabajo para la GPU y el compositor de Windows."],
            en: ["Transparency effects off", "Opaque taskbar and menus: a little less work for the GPU and the Windows compositor."],
            ops: vec![json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize","name":"EnableTransparency","type":"dword","value":0})],
        },
        Tweak {
            id: "spooler-off", group: "services", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Cola de impresión (Spooler) apagada", "Apaga el servicio de impresión. Sin él no puedes imprimir ni usar «Imprimir a PDF» hasta restaurarlo. Solo tiene sentido si nunca imprimes."],
            en: ["Print Spooler off", "Turns off the print service. Without it you cannot print or use Print to PDF until you restore it. Only makes sense if you never print."],
            ops: vec![json!({"kind":"service","name":"Spooler","start":4})],
        },
        Tweak {
            id: "sticky-keys-off", group: "input", risk: "advanced", recommended: false, reboot: "relogin",
            es: ["Teclas especiales (Sticky Keys) apagadas", "Windows deja de ofrecer Teclas especiales al pulsar Mayús cinco veces, para que no salte el aviso en plena partida. Si usas accesibilidad por teclado, no lo actives."],
            en: ["Sticky Keys off", "Windows stops offering Sticky Keys when you press Shift five times, so the prompt never pops up mid-game. Do not enable it if you rely on keyboard accessibility."],
            ops: vec![json!({"kind":"reg","key":"HKCU\\Control Panel\\Accessibility\\StickyKeys","name":"Flags","type":"sz","value":"506"})],
        },
    ]
}

/// Tweaks que cuestan batería o calor en portátil: no recomendados ahí.
pub const LAPTOP_CAUTION: &[&str] = &["power-throttling"];

/// Juegos con anti-cheat de kernel (Vanguard, Easy Anti-Cheat, BattlEye,
/// Ricochet, GameGuard): ningún fabricante dice que un valor de prioridad
/// en el registro sea seguro para ellos, así que solo reciben la prioridad
/// en tiempo de ejecución del Game Boost, nunca una entrada IFEO/registro
/// sobre su ejecutable.
const ANTI_CHEAT: &[&str] = &[
    "valorant", "valorant-win64-shipping", "league of legends", "fortniteclient-win64-shipping", "r5apex", "r5apex_dx12", "cod", "blackops6", "modernwarfare",
    "warzone", "overwatch", "rainbowsix", "rainbowsix_vulkan", "discovery", "marvel-win64-shipping", "tslgame", "escapefromtarkov", "destiny2", "rustclient",
    "deadbydaylight-win64-shipping", "helldivers2", "bf2042", "fallguys_client", "paladins", "smite", "gta5", "gta5_enhanced",
];

/// ¿Este ejecutable está protegido por un anti-cheat?
pub fn anti_cheat(exe: &str) -> bool {
    let lower = exe.to_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    ANTI_CHEAT.contains(&stem)
}

const QOS: &str = "HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\QoS\\Novanner by TonyMorony ";

/// Per-game changes: high-performance GPU + flip model, no fullscreen
/// optimizations and, when allowed, a high CPU priority entry (`ifeo`;
/// off for anti-cheat games) and a QoS policy marking its traffic DSCP 46
/// (`dscp`; opt-in, off by default — it only helps on routers/Wi-Fi that
/// honour it and can worsen ping on some Wi-Fi).
pub fn game_ops(path: &str, dscp: bool, ifeo: bool) -> Vec<Value> {
    let exe = path.rsplit('\\').next().unwrap_or(path);
    let clean: String = exe.chars().map(|c| if c.is_alphanumeric() || "_.- ".contains(c) { c } else { '_' }).take(80).collect();
    let qos = format!("{QOS}{clean}");
    let policy = |name: &str, value: &str| json!({ "kind": "reg", "key": qos, "name": name, "type": "sz", "value": value, "cleanup": true });
    let mut ops = vec![
        json!({ "kind": "reg", "key": "HKCU\\Software\\Microsoft\\DirectX\\UserGpuPreferences", "name": path, "type": "sz", "value": "GpuPreference=2;SwapEffectUpgradeEnable=1;" }),
        json!({ "kind": "reg", "key": "HKCU\\Software\\Microsoft\\Windows NT\\CurrentVersion\\AppCompatFlags\\Layers", "name": path, "type": "sz", "value": "~ DISABLEDXMAXIMIZEDWINDOWEDMODE" }),
    ];
    if ifeo {
        ops.push(json!({ "kind": "reg", "key": format!("HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\{exe}\\PerfOptions"), "name": "CpuPriorityClass", "type": "dword", "value": 3 }));
    }
    if dscp {
        ops.extend([
            policy("Version", "1.0"), policy("Application Name", exe), policy("Protocol", "*"),
            policy("Local Port", "*"), policy("Local IP", "*"), policy("Local IP Prefix Length", "*"),
            policy("Remote Port", "*"), policy("Remote IP", "*"), policy("Remote IP Prefix Length", "*"),
            policy("DSCP Value", "46"), policy("Throttle Rate", "-1"),
        ]);
    }
    ops
}

#[cfg(test)]
mod catalog_tests {
    use super::*;

    #[test]
    fn anti_cheat_games_get_no_ifeo() {
        assert!(anti_cheat("VALORANT-Win64-Shipping.exe"));
        assert!(!anti_cheat("cs2.exe"));
        let ops = game_ops("C:\\G\\VALORANT-Win64-Shipping.exe", false, !anti_cheat("VALORANT-Win64-Shipping.exe"));
        assert!(ops.iter().all(|o| !o["key"].as_str().unwrap_or("").contains("Image File Execution Options")));
        let cs = game_ops("C:\\G\\cs2.exe", false, true);
        assert!(cs.iter().any(|o| o["key"].as_str().unwrap_or("").contains("Image File Execution Options")));
    }

    #[test]
    fn dscp_is_opt_in() {
        let has_qos = |ops: &[Value]| ops.iter().any(|o| o["key"].as_str().unwrap_or("").contains("QoS"));
        assert!(!has_qos(&game_ops("C:\\G\\a.exe", false, true)));
        assert!(has_qos(&game_ops("C:\\G\\a.exe", true, true)));
    }

    #[test]
    fn ids_are_unique_and_risky_ones_are_not_recommended() {
        let all = tweaks();
        let mut ids: Vec<&str> = all.iter().map(|t| t.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
        for id in ["hags", "fullscreen-dvr-policy", "qos-games"] {
            assert!(!all.iter().find(|t| t.id == id).unwrap().recommended, "{id}");
        }
    }
}

/// Tweaks con candado: fuera de presets normales, advertencia específica y
/// confirmación extra en la UI.
pub const GATED: &[&str] = &[
    "memory-integrity-off", "telemetry", "sysmain", "search-indexer", "search-indexer-off",
    "xbox-services", "spooler-off", "mpo-off", "fullscreen-dvr-policy", "sticky-keys-off",
    "nagle", "network-throttling", "mmcss-games", "core-parking", "power-plan",
    "timer-resolution", "power-throttling", "nic-power", "delivery-optimization", "qos-games",
    "gpu-ulps", "edge-background-off", "widgets-off",
];

pub fn is_gated(id: &str) -> bool {
    GATED.contains(&id)
}

/// Riesgo mostrado: bajo / medio / alto.
pub fn risk_level(t: &Tweak) -> &'static str {
    match t.id {
        "memory-integrity-off" | "spooler-off" | "telemetry" | "search-indexer-off" => "alto",
        _ if t.risk == "advanced" || is_gated(t.id) => "medio",
        _ => "bajo",
    }
}

/// Nota honesta extra (placebo, calor, laptop de Tony), en español.
pub fn note_es(id: &str) -> Option<&'static str> {
    Some(match id {
        "nagle" | "network-throttling" | "mmcss-games" => "Efecto dudoso: es el clásico ajuste de guías de optimización; en Windows moderno el beneficio medible suele ser nulo. Pruébalo solo midiendo tu ping antes y después.",
        "core-parking" | "power-plan" | "power-throttling" => "En tu laptop (Ryzen 5 7235HS + RTX 3050) esto sube calor y consumo en reposo y puede bajar el turbo sostenido por temperatura. Conéctala a corriente para jugar.",
        "timer-resolution" => "El temporizador de 0,5 ms gasta más batería y calienta; el beneficio en frame pacing es dudoso en Windows 11.",
        "sysmain" => "Con SSD y 32 GB de RAM el efecto es prácticamente nulo; SysMain no es tu cuello de botella.",
        "memory-integrity-off" => "Reduce una protección de seguridad real de Windows. No lo dejes apagado por costumbre: restaura al terminar de jugar si te preocupa.",
        "fullscreen-dvr-policy" => "Las optimizaciones de pantalla completa hoy suelen ayudar (flip model); apagarlas globalmente puede empeorar juegos en ventana sin bordes.",
        "mpo-off" => "Solo si tienes parpadeos o pantallazos negros con varios monitores; si no, no aporta FPS.",
        "hags" => "Con la RTX 3050 puede bajar latencia o causar tirones según el driver: mide antes y después, y restaura si empeora.",
        "telemetry" | "xbox-services" | "search-indexer" | "search-indexer-off" | "spooler-off" => "Cambiar el tipo de inicio no detiene el servicio que ya está corriendo: el efecto completo llega tras reiniciar. Restaurar devuelve el tipo de inicio anterior.",
        _ => return None,
    })
}

/// Presets: seguro (recomendados sin candado), equilibrado (+ avanzados
/// recomendados sin candado) y extremo (todo salvo Integridad de memoria,
/// que siempre va individual con su candado). Nada se aplica solo.
pub fn preset_ids(name: &str) -> Vec<&'static str> {
    tweaks()
        .iter()
        .filter(|t| match name {
            "seguro" => t.recommended && t.risk == "safe" && !is_gated(t.id),
            "equilibrado" => t.recommended && !is_gated(t.id),
            "extremo" => t.id != "memory-integrity-off",
            _ => false,
        })
        .map(|t| t.id)
        .collect()
}
