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
    // 0.7.1: grupos de la sección Rendimiento (no de Gaming/Optimizar;
    // la UI de Gaming los filtra y Rendimiento los muestra con su
    // contexto). Los ids que ya existían en el catálogo Bear se reusan
    // tal cual desde Rendimiento, sin duplicarlos aquí.
    ("reemplaza", "Lo que Novanner ya reemplaza", "What Novanner already replaces"),
    ("nova-servicios", "Recomendado por Nova (procesos y servicios)", "Recommended by Nova (processes and services)"),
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
        // 0.7.3: SOLO TaskbarDa, la ruta de Configuración de Windows
        // (Personalización > Barra de tareas > Widgets). Historia:
        // 0.7.1 escribía la directiva de equipo
        // HKLM\SOFTWARE\Policies\Microsoft\Dsh\AllowNewsAndInterests
        // y Windows la rechazó con «Acceso denegado» (os error 5)
        // incluso elevado; 0.7.2 añadió TaskbarDa pero mantuvo una
        // directiva de usuario HKCU\SOFTWARE\Policies\Microsoft\Dsh
        // y al reintentar volvió el mismo «reg-write: Acceso
        // denegado». La rama Policies\Microsoft\Dsh está protegida en
        // su Windows en ambas colmenas: fuera por completo. TaskbarDa
        // =0 quita el botón y el panel deja de lanzarse; el proceso
        // de widgets puede seguir vivo hasta cerrar sesión (la UI lo
        // dice). Reversible igual, historial antes de escribir, y
        // las filas viejas que referencian Dsh se descartan sin
        // escribir esa clave nunca (engine.rs).
        Tweak {
            id: "widgets-off", group: "services", risk: "safe", recommended: true, reboot: "relogin",
            es: ["Widgets de Windows apagados", "Quita el botón y el panel de noticias y el tiempo de tu usuario, que mantiene un navegador web abierto en segundo plano gastando RAM y CPU. El proceso de widgets puede seguir hasta que cierres sesión."],
            en: ["Windows Widgets off", "Removes the Widgets button and the news and weather board for your user, which keeps a web view running in the background using RAM and CPU. The widgets process may keep running until you sign out."],
            ops: vec![
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced","name":"TaskbarDa","type":"dword","value":0}),
            ],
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
        // --- 0.7.1: «Lo que Novanner ya reemplaza» (sección Rendimiento).
        // Solo componentes cuya función Novanner cubre de verdad (barra
        // propia, launcher, widgets/clima propios): Widgets/noticias ya
        // existía como `widgets-off` y se reusa por id desde la UI.
        // Fuera a propósito: Vista de tareas/Alt+Tab (sigue siendo de
        // Windows), Explorador de archivos y notificaciones (Novanner
        // no los sustituye).
        Tweak {
            id: "busqueda-web-inicio-off", group: "reemplaza", risk: "safe", recommended: false, reboot: "relogin",
            es: ["Búsqueda web (Bing) en la búsqueda de Windows apagada", "La búsqueda de Windows deja de consultar Bing y de mostrar resultados web y destacados: solo busca en tu PC. El launcher de Novanner ya es tu buscador de apps."],
            en: ["Web search (Bing) in Windows Search off", "Windows Search stops querying Bing and showing web results and highlights: it only searches your PC. Novanner's launcher is already your app finder."],
            ops: vec![
                json!({"kind":"reg","key":"HKCU\\Software\\Policies\\Microsoft\\Windows\\Explorer","name":"DisableSearchBoxSuggestions","type":"dword","value":1}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Search","name":"BingSearchEnabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Search","name":"CortanaConsent","type":"dword","value":0}),
            ],
        },
        Tweak {
            id: "busqueda-barra-off", group: "reemplaza", risk: "safe", recommended: false, reboot: "relogin",
            es: ["Cuadro de búsqueda de la barra de Windows oculto", "Quita el cuadro de búsqueda de la barra de tareas de Windows, que Novanner ya reemplaza con su barra y su launcher. Win+S sigue abriendo la búsqueda de Windows."],
            en: ["Windows taskbar search box hidden", "Removes the search box from the Windows taskbar, which Novanner already replaces with its own bar and launcher. Win+S still opens Windows Search."],
            ops: vec![json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced","name":"SearchboxTaskbarMode","type":"dword","value":0})],
        },
        Tweak {
            id: "copilot-barra-off", group: "reemplaza", risk: "advanced", recommended: false, reboot: "relogin",
            es: ["Copilot de Windows apagado 🔒", "Quita el botón de Copilot de la barra de Windows y lo desactiva por directiva para tu usuario. No desinstala nada; Restaurar lo devuelve. Novanner no necesita Copilot en la barra: tu asistente ya vive en Novanner."],
            en: ["Windows Copilot off 🔒", "Removes the Copilot button from the Windows taskbar and disables Copilot by policy for your user. Nothing is uninstalled; Restore brings it back."],
            ops: vec![
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced","name":"ShowCopilotButton","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Policies\\Microsoft\\Windows\\WindowsCopilot","name":"TurnOffWindowsCopilot","type":"dword","value":1}),
            ],
        },
        Tweak {
            id: "chat-barra-off", group: "reemplaza", risk: "safe", recommended: false, reboot: "relogin",
            es: ["Botón Chat (Teams) de la barra de Windows oculto", "Quita el botón Chat de la barra de tareas de Windows. La barra de Novanner es la que usas; Teams sigue instalado y se abre como siempre."],
            en: ["Chat (Teams) button on the Windows taskbar hidden", "Removes the Chat button from the Windows taskbar. Novanner's bar is the one you use; Teams stays installed and opens as usual."],
            ops: vec![json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced","name":"TaskbarMn","type":"dword","value":0})],
        },
        Tweak {
            id: "recomendaciones-inicio-off", group: "reemplaza", risk: "safe", recommended: false, reboot: "relogin",
            es: ["Recomendaciones y anuncios del menú Inicio apagados", "El menú Inicio de Windows deja de mostrar recomendaciones, sugerencias y avisos de cuenta. Tu launcher de Novanner no trae anuncios."],
            en: ["Start menu recommendations and ads off", "The Windows Start menu stops showing recommendations, suggestions and account notices. Novanner's launcher carries no ads."],
            ops: vec![
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced","name":"Start_IrisRecommendations","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced","name":"Start_AccountNotifications","type":"dword","value":0}),
            ],
        },
        // --- 0.7.1: «Recomendado por Nova» (procesos/servicios). Solo lo
        // que libera algo de verdad en la laptop de Tony; lo ya existente
        // (telemetry, background-apps, edge-background-off,
        // search-indexer en manual, xbox-services en manual) se reusa
        // por id desde la UI. Excluidos nombrados en la UI: Windows
        // Update, Defender, impresora/Spooler (LightBurn/láser),
        // red/Bluetooth/audio, VBS/HVCI y SysMain (con SSD y 32 GB su
        // efecto es nulo; sigue con candado en Gaming).
        Tweak {
            id: "sugerencias-windows-off", group: "nova-servicios", risk: "safe", recommended: false, reboot: "relogin",
            es: ["Sugerencias y anuncios de Windows apagados", "Windows deja de descargar y mostrar sugerencias, consejos y contenido promocionado en Inicio, Configuración y la pantalla de bloqueo. Menos procesos despertando para venderte cosas."],
            en: ["Windows suggestions and ads off", "Windows stops downloading and showing suggestions, tips and promoted content in Start, Settings and the lock screen. Fewer processes waking up to sell you things."],
            ops: vec![
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"SubscribedContent-338393Enabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"SubscribedContent-353694Enabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"SubscribedContent-353696Enabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"SystemPaneSuggestionsEnabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"SoftLandingEnabled","type":"dword","value":0}),
            ],
        },
        Tweak {
            id: "mapas-manual", group: "nova-servicios", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Servicio de mapas sin conexión en manual 🔒", "El Administrador de mapas descargados (MapsBroker) deja de arrancar solo para actualizar mapas que no usas; arrancará si una app de mapas lo pide."],
            en: ["Offline maps service on demand 🔒", "The Downloaded Maps Manager (MapsBroker) stops starting on its own to update maps you do not use; it will start if a maps app asks for it."],
            ops: vec![json!({"kind":"service","name":"MapsBroker","start":3})],
        },
        Tweak {
            id: "fax-off", group: "nova-servicios", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Servicio de fax apagado 🔒", "Desactiva el servicio Fax de Windows. Si algún día necesitas enviar un fax desde Windows, restaura esto primero. No toca tu impresora ni LightBurn."],
            en: ["Fax service off 🔒", "Disables the Windows Fax service. If you ever need to send a fax from Windows, restore this first. It does not touch your printer or LightBurn."],
            ops: vec![json!({"kind":"service","name":"Fax","start":4})],
        },
        Tweak {
            id: "registro-remoto-off", group: "nova-servicios", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Registro remoto apagado 🔒", "Desactiva el servicio Registro remoto: nadie puede leer ni cambiar tu registro desde otro equipo de la red. En muchos Windows ya viene deshabilitado; si es tu caso, Novanner lo dirá y no tocará nada."],
            en: ["Remote Registry off 🔒", "Disables the Remote Registry service: nobody can read or change your registry from another computer on the network. On many Windows installs it is already disabled; Novanner will say so and touch nothing."],
            ops: vec![json!({"kind":"service","name":"RemoteRegistry","start":4})],
        },
        Tweak {
            id: "demo-tienda-off", group: "nova-servicios", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Servicio de demostración de tienda apagado 🔒", "Desactiva Retail Demo, el modo escaparate que Windows trae para tiendas. En tu laptop solo ocupa un hueco en la lista de servicios."],
            en: ["Retail demo service off 🔒", "Disables Retail Demo, the shop-window mode Windows ships for stores. On your laptop it only takes a slot in the services list."],
            ops: vec![json!({"kind":"service","name":"RetailDemo","start":4})],
        },
        // --- 0.7.4: cosecha WinUtil / Win11Debloat / Sophia Script
        // (los tres MIT; ideas y claves revisadas en su código fuente,
        // implementadas en nuestro motor reversible, sin ejecutar sus
        // scripts ni descargar nada). Regla de Tony: ningún tweak
        // nuevo escribe claves Policies/Dsh (rechazadas en su
        // Windows); por eso Recall queda fuera (su única ruta es
        // Policies\WindowsAI) y de Copilot solo entra la parte HKCU
        // sin directiva. Todos en grupos de Rendimiento: nunca en
        // presets de Gaming, nada recomendado por defecto.
        // Fuente: Win11Debloat Regfiles/Disable_Copilot.reg (parte
        // HKCU Explorer\Advanced; la parte Policies ya la cubre
        // copilot-barra-off y no se repite).
        Tweak {
            id: "copilot-avisos-off", group: "reemplaza", risk: "safe", recommended: false, reboot: "relogin",
            es: ["Avisos y anclaje de Copilot apagados", "Windows deja de anclar Copilot en la barra y de mostrar sus avisos («nudges») y el compañero de barra. No desinstala nada ni toca directivas; para quitar la app Copilot está la lista de debloat de Rendimiento."],
            en: ["Copilot nudges and pin off", "Windows stops pinning Copilot to the taskbar and showing its nudges and taskbar companion. Nothing is uninstalled and no policy is touched; to remove the Copilot app itself there is the debloat list in Performance."],
            ops: vec![
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced","name":"CopilotPWAPin","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced","name":"TaskbarCompanion","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced","name":"ShowCopilotNudges","type":"dword","value":0}),
            ],
        },
        // Fuente: Win11Debloat Disable_Windows_Suggestions.reg +
        // Disable_Lockscreen_Tips.reg; Sophia WindowsWelcomeExperience
        // y WindowsTips. Complementa sugerencias-windows-off (otros
        // valores ContentDeliveryManager, sin duplicar ninguno).
        Tweak {
            id: "sugerencias-finas-off", group: "nova-servicios", risk: "safe", recommended: false, reboot: "relogin",
            es: ["Sugerencias finas y apps promocionadas apagadas", "Apaga la experiencia de bienvenida tras actualizar, las sugerencias ocasionales de Inicio, los consejos de la pantalla de bloqueo y la instalación automática de apps sugeridas/preinstaladas promocionadas."],
            en: ["Fine suggestions and promoted apps off", "Turns off the post-update welcome experience, occasional Start suggestions, lock-screen tips and the automatic installation of suggested/preinstalled promoted apps."],
            ops: vec![
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"SubscribedContent-310093Enabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"SubscribedContent-338388Enabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"SubscribedContent-338387Enabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"SubscribedContent-338389Enabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"SubscribedContent-353698Enabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"RotatingLockScreenOverlayEnabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"SilentInstalledAppsEnabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"PreInstalledAppsEnabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager","name":"OemPreInstalledAppsEnabled","type":"dword","value":0}),
            ],
        },
        // Fuente: Win11Debloat Disable_Windows_Suggestions.reg
        // (anuncios de sincronización, compartir, notificaciones
        // sugeridas y de copia de seguridad, Phone Link).
        Tweak {
            id: "anuncios-explorador-off", group: "nova-servicios", risk: "safe", recommended: false, reboot: "relogin",
            es: ["Anuncios del Explorador y notificaciones sugeridas apagados", "Quita los anuncios de proveedor de sincronización (OneDrive) en el Explorador, las apps promocionadas del diálogo Compartir, las notificaciones de apps sugeridas y de recordatorio de copia de seguridad, y las sugerencias de Phone Link."],
            en: ["Explorer ads and suggested notifications off", "Removes sync-provider (OneDrive) ads in Explorer, promoted apps in the Share dialog, suggested-app and backup-reminder notifications, and Phone Link suggestions."],
            ops: vec![
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced","name":"ShowSyncProviderNotifications","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\CDP","name":"EnablePromotionalAppsForShare","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings\\Windows.SystemToast.Suggested","name":"Enabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings\\Windows.SystemToast.BackupReminder","name":"Enabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Mobility","name":"OptedIn","type":"dword","value":0}),
            ],
        },
        // Fuente: Sophia AdvertisingID; WinUtil WPFTweaksTelemetry
        // (parte HKCU); Win11Debloat Disable_Telemetry.reg.
        Tweak {
            id: "id-publicidad-off", group: "nova-servicios", risk: "safe", recommended: false, reboot: "none",
            es: ["ID de publicidad y experiencias a medida apagados", "Las apps dejan de usar tu ID de publicidad para anuncios relevantes y Windows deja de personalizar consejos y anuncios con tus datos de diagnóstico."],
            en: ["Advertising ID and tailored experiences off", "Apps stop using your advertising ID for relevant ads and Windows stops tailoring tips and ads with your diagnostic data."],
            ops: vec![
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo","name":"Enabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Privacy","name":"TailoredExperiencesWithDiagnosticDataEnabled","type":"dword","value":0}),
            ],
        },
        // Fuente: WinUtil WPFTweaksTelemetry y Win11Debloat
        // Disable_Telemetry.reg (parte HKCU de voz/escritura).
        Tweak {
            id: "escritura-voz-telemetria-off", group: "nova-servicios", risk: "advanced", recommended: false, reboot: "relogin",
            es: ["Telemetría de voz y escritura apagada 🔒", "Apaga el reconocimiento de voz en línea, la recogida de tinta y texto para personalizar la escritura y la cosecha de contactos. Si usas dictado por voz o escritura a mano con aprendizaje, no lo actives."],
            en: ["Voice and typing telemetry off 🔒", "Turns off online speech recognition, ink and text collection for typing personalization and contact harvesting. Do not enable it if you use voice dictation or handwriting that learns."],
            ops: vec![
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Speech_OneCore\\Settings\\OnlineSpeechPrivacy","name":"HasAccepted","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Input\\TIPC","name":"Enabled","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\InputPersonalization","name":"RestrictImplicitInkCollection","type":"dword","value":1}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\InputPersonalization","name":"RestrictImplicitTextCollection","type":"dword","value":1}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\InputPersonalization\\TrainedDataStore","name":"HarvestContacts","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Personalization\\Settings","name":"AcceptedPrivacyPolicy","type":"dword","value":0}),
            ],
        },
        // Fuente: Win11Debloat Disable_Telemetry.reg (Start_TrackProgs
        // y frecuencia de comentarios Siuf).
        Tweak {
            id: "actividad-inicio-off", group: "nova-servicios", risk: "safe", recommended: false, reboot: "relogin",
            es: ["Seguimiento de apps y comentarios de Windows apagados", "Windows deja de seguir qué apps abres para mejorar Inicio y búsqueda, y deja de pedirte comentarios (frecuencia de feedback a nunca)."],
            en: ["App tracking and Windows feedback off", "Windows stops tracking which apps you launch to improve Start and search, and stops asking for feedback (feedback frequency set to never)."],
            ops: vec![
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced","name":"Start_TrackProgs","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Siuf\\Rules","name":"NumberOfSIUFInPeriod","type":"dword","value":0}),
            ],
        },
        // Fuente: WinUtil WPFTweaksTelemetry (servicio WerSvc).
        Tweak {
            id: "informes-errores-off", group: "nova-servicios", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Servicio de informes de errores apagado 🔒", "Desactiva WerSvc, que recoge y envía informes de fallos de apps a Microsoft. Pierdes el envío automático de esos informes; las apps que fallen seguirán fallando igual, solo sin reportar."],
            en: ["Error reporting service off 🔒", "Disables WerSvc, which collects and sends app crash reports to Microsoft. You lose automatic crash reporting; crashing apps still crash, they just do not report."],
            ops: vec![json!({"kind":"service","name":"WerSvc","start":4})],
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
    fn rendimiento_071_groups_stay_out_of_presets_and_excluded_services() {
        // 0.7.1: los grupos de Rendimiento nunca entran en presets de
        // Gaming, y ningún tweak nuevo toca servicios excluidos
        // (impresora/Spooler, Windows Update, Defender, red/Bluetooth/
        // audio, SysMain).
        let all = tweaks();
        let nuevos: Vec<&Tweak> = all.iter()
            .filter(|t| t.group == "reemplaza" || t.group == "nova-servicios")
            .collect();
        assert_eq!(nuevos.len(), 17);
        for preset in ["seguro", "equilibrado", "extremo"] {
            for t in &nuevos {
                assert!(!preset_ids(preset).contains(&t.id), "{preset} incluye {}", t.id);
            }
        }
        const EXCLUIDOS: &[&str] = &[
            "Spooler", "PrintNotify", "wuauserv", "UsoSvc", "WinDefend", "WdNisSvc",
            "SysMain", "BthServ", "Audiosrv", "AudioEndpointBuilder", "Dhcp", "Dnscache",
            "WlanSvc", "netprofm", "NlaSvc",
        ];
        for t in &nuevos {
            assert!(!t.recommended, "{} no debe venir recomendado por defecto", t.id);
            for op in &t.ops {
                if op["kind"] == "service" {
                    let name = op["name"].as_str().unwrap_or("");
                    assert!(!EXCLUIDOS.contains(&name), "{} toca el servicio excluido {name}", t.id);
                }
            }
        }
        // Servicios nuevos y Copilot: con candado.
        for id in ["copilot-barra-off", "mapas-manual", "fax-off", "registro-remoto-off", "demo-tienda-off", "escritura-voz-telemetria-off", "informes-errores-off"] {
            assert!(is_gated(id), "{id} sin candado");
        }
    }

    #[test]
    fn hklm_y_servicios_siempre_elevados_y_widgets_por_usuario() {
        // 0.7.3: ningún ajuste escribe ninguna clave Dsh de políticas,
        // ni HKLM ni HKCU (ambas rechazadas con os error 5 en la PC de
        // Tony); Widgets es SOLO TaskbarDa, sin Policies.
        let all = tweaks();
        for t in &all {
            for op in &t.ops {
                let key = op["key"].as_str().unwrap_or("");
                assert!(
                    !key.to_ascii_lowercase().contains(r"\policies\microsoft\dsh"),
                    "{} escribe una clave Dsh de políticas rechazada: {key}", t.id);
                if key.starts_with("HKLM") || op["kind"] == "service" {
                    assert!(needs_elevation(t),
                        "{} escribe HKLM/servicios y debe ir por el helper elevado", t.id);
                }
            }
        }
        let widgets = all.iter().find(|t| t.id == "widgets-off").unwrap();
        assert!(!needs_elevation(widgets), "widgets-off ya es por usuario (HKCU)");
        // Exactamente una operación: TaskbarDa, sin Policies/Dsh.
        assert_eq!(widgets.ops.len(), 1, "widgets-off debe ser solo TaskbarDa: {:?}", widgets.ops);
        assert_eq!(widgets.ops[0]["name"], "TaskbarDa");
        assert_eq!(
            widgets.ops[0]["key"],
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced");
        assert_eq!(widgets.ops[0]["value"], 0);
        // Y los HKLM conocidos siguen marcados como elevados.
        for id in ["edge-background-off", "telemetry", "memory-integrity-off"] {
            let t = all.iter().find(|t| t.id == id).unwrap();
            assert!(needs_elevation(t), "{id} debe necesitar elevación");
        }
    }

    #[test]
    fn cosecha_074_sin_policies_ni_duplicados() {
        // 0.7.4: los tweaks de WinUtil/Win11Debloat/Sophia no escriben
        // ninguna clave Policies (regla de Tony tras el rechazo Dsh),
        // no duplican ningún valor de registro ya existente, no van
        // recomendados por defecto y su elevación es correcta (HKCU
        // sin elevar; el servicio WerSvc sí).
        const NUEVOS: &[&str] = &[
            "copilot-avisos-off", "sugerencias-finas-off",
            "anuncios-explorador-off", "id-publicidad-off",
            "escritura-voz-telemetria-off", "actividad-inicio-off",
            "informes-errores-off",
        ];
        let all = tweaks();
        let mut vistos: Vec<(String, String, &str)> = Vec::new();
        for t in &all {
            for op in &t.ops {
                if op["kind"] == "reg" {
                    let par = (
                        op["key"].as_str().unwrap_or("").to_ascii_lowercase(),
                        op["name"].as_str().unwrap_or("").to_ascii_lowercase(),
                    );
                    if NUEVOS.contains(&t.id) {
                        assert!(
                            !par.0.contains(r"\policies\"),
                            "{} escribe una clave Policies: {}", t.id, par.0);
                        assert!(
                            !vistos.iter().any(|(k, n, _)| *k == par.0 && *n == par.1),
                            "{} duplica el valor {} \\ {}", t.id, par.0, par.1);
                    }
                    vistos.push((par.0, par.1, t.id));
                }
            }
        }
        for id in NUEVOS {
            let t = all.iter().find(|t| t.id == *id).unwrap();
            assert!(!t.recommended, "{id} recomendado por defecto");
            assert!(t.group == "reemplaza" || t.group == "nova-servicios",
                "{id} fuera de Rendimiento: {}", t.group);
            for preset in ["seguro", "equilibrado", "extremo"] {
                assert!(!preset_ids(preset).contains(id), "{preset} incluye {id}");
            }
        }
        // Elevación: solo el servicio la necesita.
        for id in NUEVOS {
            let t = all.iter().find(|t| t.id == *id).unwrap();
            assert_eq!(needs_elevation(t), *id == "informes-errores-off", "{id}");
        }
        assert!(is_gated("escritura-voz-telemetria-off"));
        assert!(is_gated("informes-errores-off"));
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
    // 0.7.1: Copilot por directiva y los servicios nuevos llevan candado.
    "copilot-barra-off", "mapas-manual", "fax-off", "registro-remoto-off", "demo-tienda-off",
    // 0.7.4: voz/escritura e informes de errores llevan candado.
    "escritura-voz-telemetria-off", "informes-errores-off",
];

pub fn is_gated(id: &str) -> bool {
    GATED.contains(&id)
}

/// ¿Aplicar/restaurar este ajuste exige el helper elevado? Todo lo que
/// escribe HKLM, servicios, plan de energía, red o valores de pantalla
/// va elevado; lo de HKCU podría ir sin elevar, pero en Novanner TODO
/// apply/restore pasa por el helper de lista cerrada
/// (`performance_helper` en Configuración, UAC bajo demanda) — esta
/// función existe para que el test de catálogo lo garantice y para no
/// volver a meter una clave HKLM de políticas que Windows rechaza ni
/// siquiera al administrador (Widgets, 0.7.1 → 0.7.2).
pub fn needs_elevation(t: &Tweak) -> bool {
    t.ops.iter().any(|op| {
        let kind = op["kind"].as_str().unwrap_or("");
        kind != "reg"
            || op["key"].as_str().unwrap_or("").starts_with("HKLM")
    })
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
        "telemetry" | "xbox-services" | "search-indexer" | "search-indexer-off" | "spooler-off"
        | "mapas-manual" | "fax-off" | "registro-remoto-off" | "demo-tienda-off" | "informes-errores-off" => "Cambiar el tipo de inicio no detiene el servicio que ya está corriendo: el efecto completo llega tras reiniciar. Restaurar devuelve el tipo de inicio anterior.",
        "copilot-barra-off" => "La directiva TurnOffWindowsCopilot puede hacer que Windows muestre Copilot como no disponible para tu usuario hasta restaurar. No se desinstala nada.",
        "busqueda-web-inicio-off" => "Si buscas archivos por contenido en el Explorador, eso sigue igual: esto solo apaga la parte web/Bing y los destacados de la búsqueda.",
        _ => return None,
    })
}

/// Presets: seguro (recomendados sin candado), equilibrado (+ avanzados
/// recomendados sin candado) y extremo (todo salvo Integridad de memoria,
/// que siempre va individual con su candado, y salvo los grupos de la
/// sección Rendimiento 0.7.1 —«reemplaza» y «nova-servicios»—, que se
/// aplican desde ahí con su propia confirmación, nunca de rebote en un
/// preset de Gaming). Nada se aplica solo.
pub fn preset_ids(name: &str) -> Vec<&'static str> {
    tweaks()
        .iter()
        .filter(|t| match name {
            "seguro" => t.recommended && t.risk == "safe" && !is_gated(t.id),
            "equilibrado" => t.recommended && !is_gated(t.id),
            "extremo" => t.id != "memory-integrity-off"
                && t.group != "reemplaza" && t.group != "nova-servicios",
            _ => false,
        })
        .map(|t| t.id)
        .collect()
}
