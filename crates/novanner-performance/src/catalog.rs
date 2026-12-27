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
    // 0.8.6: «Optimización de RAM» (inicio oculto), solo Rendimiento.
    ("ram", "Optimización de RAM (inicio oculto)", "RAM optimization (hidden startup)"),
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
        // --- 0.8.6: «Optimización de RAM» (inicio oculto). Lo que no
        // sale en Administrador de tareas > Aplicaciones de arranque:
        // servicios en automático de apps conocidas, entradas Run/
        // RunOnce y tareas de inicio de sesión, siempre de una lista
        // curada con nombre y explicación. Detección real: si no está
        // instalado, el motor no expande ninguna operación y la UI lo
        // muestra «no existe en esta PC» sin poder aplicar. Todo pasa
        // a Manual (nunca deshabilitar un servicio de app salvo que el
        // texto lo diga), nada se mata en caliente y Restaurar
        // devuelve el tipo de inicio / entrada / tarea anterior exacto
        // desde el historial guardado antes de escribir. Nunca:
        // Defender, drivers (incl. el contenedor de pantalla NVIDIA),
        // red, Windows Update, audio, Bluetooth, VBS/HVCI ni spooler
        // (lista PROTECTED_SERVICES, con test). Ninguna clave
        // Policies. Nada recomendado por defecto ni en presets.
        Tweak {
            id: "sql-server-manual", group: "ram", risk: "advanced", recommended: false, reboot: "restart",
            es: ["SQL Server en manual 🔒", "El motor de bases de datos de SQL Server (y su Agent, Browser, Writer y telemetría) deja de arrancar solo con Windows y pasa a Manual: no se deshabilita. En tu PC rondaba los 400 MB de RAM en reposo. Si algo tuyo usa SQL Server (una app de trabajo, SSMS, un proyecto), no arrancará solo tras reiniciar: ábrelo/inícialo a mano o restaura esto. El servicio que ya corre no se detiene: el efecto llega al reiniciar."],
            en: ["SQL Server on demand 🔒", "The SQL Server database engine (plus its Agent, Browser, Writer and telemetry) stops starting with Windows and goes to Manual: it is not disabled. On your PC it sat around 400 MB of RAM at idle. If something of yours uses SQL Server (a work app, SSMS, a project), it will not start by itself after a restart: start it by hand or restore this. The running service is not stopped: the effect arrives on restart."],
            ops: vec![json!({"kind":"servicePattern","names":["MSSQLSERVER","SQLSERVERAGENT","SQLBrowser","SQLWriter","SQLTELEMETRY","MSSQLLaunchpad","MSSQLServerOLAPService"],"prefixes":["MSSQL$","SQLAgent$","SQLTELEMETRY$"],"start":3})],
        },
        Tweak {
            id: "nvidia-telemetria-manual", group: "ram", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Telemetría de NVIDIA en manual 🔒", "Los contenedores de telemetría y red de NVIDIA (NvTelemetryContainer y NvContainerNetworkService) pasan a Manual y dejan de despertar solos para enviar datos de uso. Esto NO es el driver gráfico ni el contenedor de pantalla (NVDisplay), que no se tocan: tu RTX seguirá funcionando igual. Pierdes: el envío de telemetría de NVIDIA y funciones de red de la app que dependan de ese contenedor hasta que arranque a demanda."],
            en: ["NVIDIA telemetry on demand 🔒", "NVIDIA's telemetry and network containers (NvTelemetryContainer and NvContainerNetworkService) go to Manual and stop waking on their own to send usage data. This is NOT the graphics driver nor the display container (NVDisplay), which stay untouched: your RTX keeps working the same. You lose: NVIDIA telemetry sending and app network features that depend on that container until it starts on demand."],
            ops: vec![json!({"kind":"servicePattern","names":["NvTelemetryContainer","NvContainerNetworkService"],"start":3})],
        },
        Tweak {
            id: "nvidia-app-manual", group: "ram", risk: "advanced", recommended: false, reboot: "restart",
            es: ["App de NVIDIA en segundo plano en manual 🔒", "El contenedor local de la app de NVIDIA (NvContainerLocalSystem), el que mantiene la app/overlay residente (en tu PC, NVIDIA Container rondaba los 224 MB entre sus procesos), pasa a Manual. No es el driver ni el contenedor de pantalla: la gráfica, el panel de control y los juegos no dependen de esto. Pierdes: el overlay de NVIDIA (Alt+Z), la grabación y la app pueden no estar listos hasta abrir la app de NVIDIA o restaurar; si grabas con NVIDIA, no lo actives."],
            en: ["NVIDIA app background on demand 🔒", "The NVIDIA app local container (NvContainerLocalSystem), which keeps the app/overlay resident (on your PC, NVIDIA Container sat around 224 MB across its processes), goes to Manual. It is not the driver nor the display container: the GPU, control panel and games do not depend on it. You lose: the NVIDIA overlay (Alt+Z), recording and the app may not be ready until you open the NVIDIA app or restore; if you record with NVIDIA, do not enable this."],
            ops: vec![json!({"kind":"servicePattern","names":["NvContainerLocalSystem"],"start":3})],
        },
        Tweak {
            id: "lenovo-vantage-manual", group: "ram", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Lenovo Vantage en manual 🔒", "Los servicios de Lenovo Vantage y System Interface Foundation (LenovoVantageService e ImControllerService) pasan a Manual: dejan de estar residentes para avisos, garantía y ajustes de Lenovo. Las teclas Fn y el driver de hotkeys son otro servicio y no se tocan. Pierdes: Vantage puede tardar o pedir que su servicio arranque al abrirla, y sus avisos automáticos dejan de llegar hasta restaurar."],
            en: ["Lenovo Vantage on demand 🔒", "The Lenovo Vantage and System Interface Foundation services (LenovoVantageService and ImControllerService) go to Manual: they stop staying resident for Lenovo notices, warranty and settings. Fn keys and the hotkey driver are a different service and stay untouched. You lose: Vantage may be slow or ask for its service to start when opened, and its automatic notices stop until you restore."],
            ops: vec![json!({"kind":"servicePattern","names":["LenovoVantageService","ImControllerService"],"start":3})],
        },
        Tweak {
            id: "lenovo-udc-manual", group: "ram", risk: "safe", recommended: false, reboot: "restart",
            es: ["Lenovo UDC (Universal Device Client) en manual", "El servicio UDCService de Lenovo, que empareja tu laptop con la nube de Lenovo y envía telemetría de salud/uso, pasa a Manual. No es un driver de tu hardware: el dispositivo UDC del Administrador de dispositivos no se toca. Pierdes: la gestión remota/nube de Lenovo (Device Intelligence/ThinkSmart) hasta restaurar; en una laptop personal no se usa."],
            en: ["Lenovo UDC (Universal Device Client) on demand", "Lenovo's UDCService, which pairs your laptop with Lenovo's cloud and sends health/usage telemetry, goes to Manual. It is not a driver for your hardware: the UDC device in Device Manager stays untouched. You lose: Lenovo cloud/remote management (Device Intelligence/ThinkSmart) until you restore; on a personal laptop it goes unused."],
            ops: vec![json!({"kind":"servicePattern","names":["UDCService"],"start":3})],
        },
        Tweak {
            id: "google-play-games-manual", group: "ram", risk: "safe", recommended: false, reboot: "restart",
            es: ["Google Play Games Services en manual", "El servicio de Google Play Games en PC (juegos Android en Windows) pasa a Manual y deja de estar residente cuando no juegas. Al abrir Google Play Games puede arrancarlo a demanda; si un juego se queja, restaura. Libera la RAM de su servicio y su host en reposo (decenas de MB, según la versión)."],
            en: ["Google Play Games Services on demand", "The Google Play Games on PC service (Android games on Windows) goes to Manual and stops staying resident when you are not playing. Opening Google Play Games may start it on demand; if a game complains, restore. Frees its service and host RAM at idle (tens of MB, depending on version)."],
            ops: vec![json!({"kind":"servicePattern","prefixes":["Google Play Games Services"],"start":3})],
        },
        Tweak {
            id: "solidworks-visualize-manual", group: "ram", risk: "safe", recommended: false, reboot: "restart",
            es: ["SOLIDWORKS Visualize Queue/Boost en manual", "Los servicios de cola de render de SOLIDWORKS Visualize (SWVisualize<versión>.Queue.Server y Boost, si está) pasan a Manual: dejan de esperar trabajos de render en segundo plano. SOLIDWORKS y Visualize siguen abriendo igual; la cola local puede necesitar que el servicio arranque al enviar un render, o restaurar esto si la usas a diario."],
            en: ["SOLIDWORKS Visualize Queue/Boost on demand", "The SOLIDWORKS Visualize render queue services (SWVisualize<version>.Queue.Server and Boost, if present) go to Manual: they stop waiting for render jobs in the background. SOLIDWORKS and Visualize still open the same; the local queue may need the service started when you send a render, or restore this if you use it daily."],
            ops: vec![json!({"kind":"servicePattern","prefixes":["SWVisualize"],"suffixes":[".Queue.Server",".QueueServer",".Boost.Service",".BoostService"],"start":3})],
        },
        Tweak {
            id: "adobe-servicios-manual", group: "ram", risk: "safe", recommended: false, reboot: "restart",
            es: ["Servicios de Adobe en manual", "Los servicios de Adobe que vigilan actualizaciones y genuinidad (AdobeARMservice, AGMService y AGSService) pasan a Manual. Las apps de Adobe siguen abriendo y tu sesión no se toca; las actualizaciones automáticas de Acrobat/Creative Cloud pueden esperar a que abras la app. Si Adobe se queja de genuinidad, restaura."],
            en: ["Adobe services on demand", "Adobe's update and genuineness watcher services (AdobeARMservice, AGMService and AGSService) go to Manual. Adobe apps still open and your session is untouched; automatic Acrobat/Creative Cloud updates may wait until you open the app. If Adobe complains about genuineness, restore."],
            ops: vec![json!({"kind":"servicePattern","names":["AdobeARMservice","AGMService","AGSService"],"start":3})],
        },
        Tweak {
            id: "adobe-inicio-off", group: "ram", risk: "advanced", recommended: false, reboot: "relogin",
            es: ["Adobe sin arranque oculto (Run + tareas) 🔒", "Quita las entradas Run conocidas de Adobe (Creative Cloud, CCXProcess, AdobeAAMUpdater-1.0 y AdobeGCInvoker-1.0, en HKCU/HKLM y RunOnce si existen) y deshabilita sus tareas de inicio (AdobeGCInvoker y la de actualización de Acrobat). La entrada exacta se guarda en el historial y Restaurar la recrea tal cual; las tareas no se borran, solo se deshabilitan. Creative Cloud dejará de abrirse solo al iniciar sesión (suele liberar 100-300 MB entre sus procesos): ábrela a mano cuando la necesites. Ojo: las actualizaciones de seguridad de Acrobat dejarán de buscarse solas."],
            en: ["Adobe without hidden startup (Run + tasks) 🔒", "Removes Adobe's known Run entries (Creative Cloud, CCXProcess, AdobeAAMUpdater-1.0 and AdobeGCInvoker-1.0, in HKCU/HKLM and RunOnce if present) and disables its logon tasks (AdobeGCInvoker and the Acrobat update task). The exact entry is saved in history and Restore recreates it as it was; tasks are not deleted, only disabled. Creative Cloud stops opening by itself at sign-in (usually frees 100-300 MB across its processes): open it by hand when needed. Note: Acrobat security updates stop checking on their own."],
            ops: vec![
                json!({"kind":"runEntry","names":["Adobe Creative Cloud","Adobe CCXProcess","AdobeAAMUpdater-1.0","AdobeGCInvoker-1.0"]}),
                json!({"kind":"task","paths":["AdobeGCInvoker-1.0","AdobeGCInvokerLogon","Adobe Acrobat Update Task"]}),
            ],
        },
        Tweak {
            id: "powertoys-inicio-off", group: "ram", risk: "safe", recommended: false, reboot: "relogin",
            es: ["PowerToys sin arranque automático", "Deshabilita la tarea de inicio de sesión de PowerToys (Autorun, en su carpeta del Programador de tareas; por eso no sale en Aplicaciones de arranque) y su entrada Run si existe. PowerToys y sus módulos (en tu PC rondaban los 207 MB entre procesos) dejarán de cargar al iniciar sesión: atajos y módulos no funcionarán hasta abrir PowerToys a mano. Su configuración no se toca y Restaurar rehabilita la tarea."],
            en: ["PowerToys without automatic startup", "Disables PowerToys' logon task (Autorun, in its Task Scheduler folder; that is why it does not show in Startup apps) and its Run entry if present. PowerToys and its modules (around 207 MB across processes on your PC) stop loading at sign-in: shortcuts and modules will not work until you open PowerToys by hand. Its settings stay untouched and Restore re-enables the task."],
            ops: vec![
                json!({"kind":"taskPattern","folder":"PowerToys","prefixes":["Autorun"]}),
                json!({"kind":"runEntry","names":["PowerToys","Microsoft PowerToys"]}),
            ],
        },
        Tweak {
            id: "onedrive-inicio-off", group: "ram", risk: "advanced", recommended: false, reboot: "relogin",
            es: ["OneDrive sin arranque automático 🔒", "Quita la entrada Run de OneDrive (guardada exacta en el historial; Restaurar la recrea). OneDrive dejará de sincronizar al iniciar sesión hasta que lo abras a mano: si dependes de que tus archivos suban solos, no lo actives. Libera su proceso residente (decenas de MB)."],
            en: ["OneDrive without automatic startup 🔒", "Removes OneDrive's Run entry (saved exactly in history; Restore recreates it). OneDrive stops syncing at sign-in until you open it by hand: if you rely on files uploading by themselves, do not enable this. Frees its resident process (tens of MB)."],
            ops: vec![json!({"kind":"runEntry","names":["OneDrive"]})],
        },
        Tweak {
            id: "teams-inicio-off", group: "ram", risk: "safe", recommended: false, reboot: "relogin",
            es: ["Teams sin arranque automático", "Quita las entradas Run conocidas de Microsoft Teams (guardadas exactas; Restaurar las recrea). Teams dejará de abrirse solo y de quedarse residente al iniciar sesión; ábrelo a mano cuando lo necesites y las llamadas/mensajes llegarán solo con Teams abierto."],
            en: ["Teams without automatic startup", "Removes Microsoft Teams' known Run entries (saved exactly; Restore recreates them). Teams stops opening by itself and staying resident at sign-in; open it by hand when needed, and calls/messages only arrive while Teams is open."],
            ops: vec![json!({"kind":"runEntry","names":["Teams","com.squirrel.Teams.Teams","Microsoft Teams"]})],
        },
        Tweak {
            id: "google-drive-inicio-off", group: "ram", risk: "advanced", recommended: false, reboot: "relogin",
            es: ["Google Drive sin arranque automático 🔒", "Quita la entrada Run de Google Drive para escritorio (guardada exacta; Restaurar la recrea). Drive dejará de montar tu unidad y sincronizar al iniciar sesión hasta abrirlo a mano: si trabajas sobre archivos de Drive, no lo actives."],
            en: ["Google Drive without automatic startup 🔒", "Removes the Google Drive for desktop Run entry (saved exactly; Restore recreates it). Drive stops mounting your drive and syncing at sign-in until opened by hand: if you work on Drive files, do not enable this."],
            ops: vec![json!({"kind":"runEntry","names":["GoogleDriveFS","Google Drive"]})],
        },
        Tweak {
            id: "actualizadores-manual", group: "ram", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Actualizadores de Google/Edge en manual 🔒", "Los servicios y tareas de actualización de Google y Microsoft Edge (gupdate, gupdatem, GoogleUpdaterService, edgeupdate, edgeupdatem y sus tareas) pasan a Manual/deshabilitadas: dejan de despertar en segundo plano. Ojo: Chrome y Edge dejarán de actualizarse solos con la misma puntualidad (seguridad): actualiza a mano desde el navegador o restaura. No toca Windows Update."],
            en: ["Google/Edge updaters on demand 🔒", "Google and Microsoft Edge update services and tasks (gupdate, gupdatem, GoogleUpdaterService, edgeupdate, edgeupdatem and their tasks) go to Manual/disabled: they stop waking in the background. Note: Chrome and Edge stop updating by themselves as promptly (security): update by hand from the browser or restore. Windows Update is untouched."],
            ops: vec![
                json!({"kind":"servicePattern","names":["gupdate","gupdatem","edgeupdate","edgeupdatem"],"prefixes":["GoogleUpdaterService"],"start":3}),
                json!({"kind":"taskPattern","folder":"","prefixes":["GoogleUpdateTaskMachine","MicrosoftEdgeUpdateTaskMachine"]}),
            ],
        },
        Tweak {
            id: "steam-servicio-manual", group: "ram", risk: "safe", recommended: false, reboot: "restart",
            es: ["Servicio de Steam en manual", "El Steam Client Service pasa a Manual: Steam lo arranca cuando lo necesita (instalar/actualizar juegos) y deja de estar residente sin jugar. Si Steam se queja al instalar, restaura."],
            en: ["Steam service on demand", "The Steam Client Service goes to Manual: Steam starts it when needed (installing/updating games) and it stops staying resident while you are not playing. If Steam complains when installing, restore."],
            ops: vec![json!({"kind":"servicePattern","names":["Steam Client Service"],"start":3})],
        },
        Tweak {
            id: "epic-servicio-manual", group: "ram", risk: "safe", recommended: false, reboot: "restart",
            es: ["Epic Online Services en manual", "El servicio de Epic Online Services pasa a Manual y deja de estar residente sin jugar a nada de Epic. El launcher y los juegos pueden arrancarlo a demanda; si un juego de Epic se queja, restaura."],
            en: ["Epic Online Services on demand", "The Epic Online Services service goes to Manual and stops staying resident while you play nothing from Epic. The launcher and games may start it on demand; if an Epic game complains, restore."],
            ops: vec![json!({"kind":"servicePattern","names":["EpicOnlineServices"],"start":3})],
        },
        Tweak {
            id: "docker-manual", group: "ram", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Docker Desktop en manual 🔒", "El servicio de Docker Desktop (com.docker.service) pasa a Manual: el motor de contenedores deja de estar residente (suele ser de lo que más RAM come en reposo). Docker Desktop puede tardar más en arrancar o pedir el servicio al abrirse; si trabajas con contenedores a diario, no lo actives."],
            en: ["Docker Desktop on demand 🔒", "The Docker Desktop service (com.docker.service) goes to Manual: the container engine stops staying resident (often one of the biggest idle RAM users). Docker Desktop may take longer to start or ask for the service when opened; if you work with containers daily, do not enable this."],
            ops: vec![json!({"kind":"servicePattern","names":["com.docker.service"],"start":3})],
        },
        Tweak {
            id: "office-clicktorun-manual", group: "ram", risk: "advanced", recommended: false, reboot: "restart",
            es: ["Office Click-to-Run en manual 🔒", "El servicio Microsoft Office Click-to-Run pasa a Manual: deja de estar residente buscando actualizaciones de Office. Word/Excel siguen abriendo (el servicio arranca a demanda), pero las actualizaciones de Office pueden esperar a que abras una app. Si Office se comporta raro, restaura."],
            en: ["Office Click-to-Run on demand 🔒", "The Microsoft Office Click-to-Run service goes to Manual: it stops staying resident checking for Office updates. Word/Excel still open (the service starts on demand), but Office updates may wait until you open an app. If Office behaves oddly, restore."],
            ops: vec![json!({"kind":"servicePattern","names":["ClickToRunSvc"],"start":3})],
        },
        Tweak {
            id: "apple-servicios-manual", group: "ram", risk: "safe", recommended: false, reboot: "restart",
            es: ["Servicios de Apple/iTunes en manual", "Apple Mobile Device Service y Bonjour pasan a Manual, y se quita la entrada Run de iTunesHelper si existe (guardada exacta). iTunes/Apple Music y la sincronización con iPhone por cable pueden necesitar arrancar el servicio o restaurar esto."],
            en: ["Apple/iTunes services on demand", "Apple Mobile Device Service and Bonjour go to Manual, and the iTunesHelper Run entry is removed if present (saved exactly). iTunes/Apple Music and wired iPhone sync may need the service started or this restored."],
            ops: vec![
                json!({"kind":"servicePattern","names":["Apple Mobile Device Service","Bonjour Service"],"start":3}),
                json!({"kind":"runEntry","names":["iTunesHelper"]}),
            ],
        },
        Tweak {
            id: "logitech-inicio-off", group: "ram", risk: "safe", recommended: false, reboot: "relogin",
            es: ["Logitech Download Assistant sin arranque", "Quita la entrada Run «Logitech Download Assistant» (guardada exacta; Restaurar la recrea): es el comprobador de descargas de Logitech que se lanza al iniciar sesión. Tus periféricos y Logi Options+ no dependen de esta entrada."],
            en: ["Logitech Download Assistant without startup", "Removes the \"Logitech Download Assistant\" Run entry (saved exactly; Restore recreates it): it is Logitech's download checker launched at sign-in. Your peripherals and Logi Options+ do not depend on this entry."],
            ops: vec![json!({"kind":"runEntry","names":["Logitech Download Assistant"]})],
        },
        // --- 0.8.7: desaparecer la ventana «Buscar» (SearchHost.exe).
        // Tony ya puso WSearch en Manual a mano y Buscar seguía: son
        // cosas distintas (WSearch = indexador; SearchHost = la UI,
        // 7 procesos y ~129 MB en su PC). Método seguro y reversible
        // SIN claves Policies (su Windows las rechaza con os error 5,
        // como Widgets/Dsh) y sin renombrar/borrar archivos del
        // sistema: valores de usuario HKCU (cuadro de búsqueda de la
        // barra oculto en la clave Search real + destacados de
        // búsqueda apagados) y, al aplicar, terminar SOLO el proceso
        // SearchHost.exe para que el efecto se vea sin reiniciar.
        // Honestidad: no hay interruptor de usuario que impida a
        // Windows relanzar SearchHost si se invoca la búsqueda de
        // Windows (Win+S / teclear en Inicio); si vuelve, Restaurar +
        // aplicar de nuevo lo cierra, y al cerrar sesión no se
        // precarga con el cuadro oculto en la mayoría de builds.
        // No duplica search-indexer (WSearch) ni busqueda-barra-off
        // (Explorer\\Advanced) ni busqueda-web-inicio-off (Bing).
        Tweak {
            id: "buscar-ventana-off", group: "ram", risk: "advanced", recommended: false, reboot: "none",
            es: ["Ventana «Buscar» de Windows apagada (SearchHost) 🔒", "Desaparece la ventanita Buscar de Windows y su proceso SearchHost.exe (en tu PC, 7 procesos y unos 129 MB): al aplicar se termina solo ese proceso, sin reiniciar y sin tocar Explorer. Qué NO se rompe: el Explorador de archivos (incluida su búsqueda dentro de carpetas), el Inicio/launcher de Novanner y tus apps. Qué pierdes mientras esté apagado: la búsqueda de Windows con tecla Win/Win+S y el cuadro de búsqueda de la barra de Windows; si la invocas, Windows puede relanzar SearchHost, pero mientras el ajuste siga aplicado Novanner lo vigila y lo desaparece en cuanto nace (revisión cada pocos segundos, queda en el registro novanner.log), así que no se queda residente; Restaurar apaga también la vigilancia. Esto no es el indexador WSearch (ese es el ajuste de arriba, sin duplicar) y no renombra ni borra ningún archivo de Windows. Restaurar devuelve los valores anteriores exactos y Buscar vuelve como estaba."],
            en: ["Windows Search window off (SearchHost) 🔒", "The Windows Search window and its SearchHost.exe process go away (on your PC, 7 processes and about 129 MB): applying terminates only that process, without restarting and without touching Explorer. What does NOT break: File Explorer (including searching inside folders), Novanner's Start/launcher and your apps. What you lose while it is off: Windows Search via the Win key/Win+S and the Windows taskbar search box; if you invoke it, Windows may relaunch SearchHost, but while the tweak stays applied Novanner watches for it and makes it disappear as soon as it starts (checked every few seconds, noted in novanner.log), so it never stays resident; Restore also turns the watch off. This is not the WSearch indexer (that is the tweak above, not duplicated) and it renames or deletes no Windows file. Restore returns the exact previous values and Search comes back as it was."],
            ops: vec![
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Search","name":"SearchboxTaskbarMode","type":"dword","value":0}),
                json!({"kind":"reg","key":"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\SearchSettings","name":"IsDynamicSearchBoxEnabled","type":"dword","value":0}),
                json!({"kind":"searchHost"}),
            ],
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
    fn ram_086_curado_protegidos_fuera_y_sin_presets() {
        // 0.8.6: grupo RAM curado, nada recomendado, fuera de presets,
        // sin claves Policies, servicios solo a Manual (start 3) y
        // ningún protegido nombrado ni alcanzable por patrón.
        let all = tweaks();
        let ram: Vec<&Tweak> = all.iter().filter(|t| t.group == "ram").collect();
        assert_eq!(ram.len(), 21);
        for t in &ram {
            assert!(!t.recommended, "{} recomendado por defecto", t.id);
            assert!(t.es[0].len() > 10 && t.es[1].len() > 120, "{} sin explicación", t.id);
            for preset in ["seguro", "equilibrado", "extremo"] {
                assert!(!preset_ids(preset).contains(&t.id), "{preset} incluye {}", t.id);
            }
            for op in &t.ops {
                let kind = op["kind"].as_str().unwrap_or("");
                assert!(["servicePattern", "runEntry", "task", "taskPattern", "reg", "searchHost"].contains(&kind),
                    "{} op inesperada {kind}", t.id);
                if kind == "servicePattern" {
                    assert_eq!(op["start"], 3, "{} no va a Manual", t.id);
                }
                let texto = op.to_string().to_ascii_lowercase();
                assert!(!texto.contains("policies"), "{} escribe Policies", t.id);
                for protegido in PROTECTED_SERVICES {
                    assert!(!service_matches(op, protegido),
                        "{} alcanzaría el protegido {protegido}", t.id);
                }
            }
        }
        // Candados donde puede afectar trabajo/actualizaciones.
        for id in ["sql-server-manual", "nvidia-app-manual", "adobe-inicio-off",
                   "onedrive-inicio-off", "actualizadores-manual", "docker-manual"] {
            assert!(is_gated(id), "{id} sin candado");
        }
        // Patrones reales: instancias y versiones casan, vecinos no.
        let sql = &ram.iter().find(|t| t.id == "sql-server-manual").unwrap().ops[0];
        assert!(service_matches(sql, "MSSQLSERVER"));
        assert!(service_matches(sql, "MSSQL$SQLEXPRESS"));
        assert!(service_matches(sql, "SQLAgent$SQLEXPRESS"));
        assert!(!service_matches(sql, "MSSQLLaunchpadX"));
        let sw = &ram.iter().find(|t| t.id == "solidworks-visualize-manual").unwrap().ops[0];
        assert!(service_matches(sw, "SWVisualize2024.Queue.Server"));
        assert!(service_matches(sw, "SWVisualize2025.Boost.Service"));
        assert!(!service_matches(sw, "SWVisualize2024.OtraCosa"));
        let gpg = &ram.iter().find(|t| t.id == "google-play-games-manual").unwrap().ops[0];
        assert!(service_matches(gpg, "Google Play Games Services (26.11.114.0)"));
        let nv = &ram.iter().find(|t| t.id == "nvidia-app-manual").unwrap().ops[0];
        assert!(service_matches(nv, "NvContainerLocalSystem"));
        assert!(!service_matches(nv, "NVDisplay.ContainerLocalSystem"));
    }

    #[test]
    fn buscar_087_sin_policies_con_candado_y_sin_duplicar() {
        // 0.8.7: ventana Buscar (SearchHost) en RAM, con candado,
        // fuera de presets, sin Policies, sin duplicar WSearch ni
        // los valores de busqueda-barra-off / busqueda-web-inicio-off.
        let all = tweaks();
        let buscar = all.iter().find(|t| t.id == "buscar-ventana-off").unwrap();
        assert_eq!(buscar.group, "ram");
        assert!(!buscar.recommended);
        assert!(is_gated(buscar.id));
        for preset in ["seguro", "equilibrado", "extremo"] {
            assert!(!preset_ids(preset).contains(&buscar.id), "{preset}");
        }
        assert_eq!(buscar.ops.len(), 3);
        assert_eq!(buscar.ops[2]["kind"], "searchHost");
        for op in &buscar.ops {
            let key = op["key"].as_str().unwrap_or("");
            assert!(!key.to_ascii_lowercase().contains(r"\policies\"), "{key}");
            assert!(key.is_empty() || key.starts_with("HKCU"), "{key}");
            // No duplica ningún otro valor del catálogo.
            if op["kind"] == "reg" {
                for other in &all {
                    if other.id == buscar.id { continue; }
                    for o in &other.ops {
                        assert!(
                            !(o["key"].as_str().unwrap_or("").eq_ignore_ascii_case(key)
                              && o["name"].as_str().unwrap_or("").eq_ignore_ascii_case(op["name"].as_str().unwrap_or(""))),
                            "duplica {} de {}", op["name"], other.id);
                    }
                }
            }
        }
        assert_eq!(buscar.ops[0]["name"], "SearchboxTaskbarMode");
        assert_eq!(buscar.ops[0]["key"], r"HKCU\Software\Microsoft\Windows\CurrentVersion\Search");
        assert_eq!(buscar.ops[1]["name"], "IsDynamicSearchBoxEnabled");
        // Explicación honesta en la UI: qué desaparece, qué no se
        // rompe, qué se pierde y que restaurar lo devuelve.
        for frag in ["SearchHost", "129 MB", "Explorador", "Novanner", "Restaurar"] {
            assert!(buscar.es[1].contains(frag), "falta {frag}");
        }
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

/// 0.8.6: servicios que NINGÚN tweak RAM puede tocar, ni por patrón:
/// Defender, drivers esenciales (incl. contenedor de pantalla NVIDIA),
/// red, Windows Update, audio, Bluetooth, VBS/HVCI y spooler. El motor
/// filtra estos nombres al expandir patrones (defensa en profundidad)
/// y un test garantiza que el catálogo no los nombra.
pub const PROTECTED_SERVICES: &[&str] = &[
    "WinDefend", "WdNisSvc", "WdNisDrv", "WdBoot", "wuauserv", "UsoSvc",
    "Spooler", "PrintNotify", "BthServ", "Audiosrv", "AudioEndpointBuilder",
    "Dhcp", "Dnscache", "WlanSvc", "netprofm", "NlaSvc", "NVDisplay.ContainerLocalSystem",
    "nvlddmkm", "HvHost", "vmcompute", "LSM", "RpcSs", "DcomLaunch",
];

pub fn is_protected_service(name: &str) -> bool {
    PROTECTED_SERVICES.iter().any(|p| p.eq_ignore_ascii_case(name))
}

/// ¿Un servicio concreto casa con un patrón del catálogo RAM?
/// Exacto, o prefijo + sufijo (sufijos vacíos = cualquier resto).
/// Los protegidos nunca casan. Función pura, testeada.
pub fn service_matches(op: &Value, name: &str) -> bool {
    if is_protected_service(name) {
        return false;
    }
    let list = |field: &str| -> Vec<&str> {
        op[field].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default()
    };
    if list("names").iter().any(|n| n.eq_ignore_ascii_case(name)) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    list("prefixes").iter().any(|prefix| {
        lower.starts_with(&prefix.to_ascii_lowercase())
            && (list("suffixes").is_empty()
                || list("suffixes").iter().any(|s| lower.ends_with(&s.to_ascii_lowercase())))
    })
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
    // 0.8.6 RAM: lo que puede afectar trabajo/actualizaciones, con candado.
    "sql-server-manual", "nvidia-telemetria-manual", "nvidia-app-manual",
    "lenovo-vantage-manual", "adobe-inicio-off", "onedrive-inicio-off",
    "google-drive-inicio-off", "actualizadores-manual", "docker-manual",
    "office-clicktorun-manual",
    // 0.8.7: la ventana Buscar lleva candado.
    "buscar-ventana-off",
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
        | "mapas-manual" | "fax-off" | "registro-remoto-off" | "demo-tienda-off" | "informes-errores-off"
        | "sql-server-manual" | "nvidia-telemetria-manual" | "nvidia-app-manual"
        | "lenovo-vantage-manual" | "lenovo-udc-manual" | "google-play-games-manual"
        | "solidworks-visualize-manual" | "adobe-servicios-manual" | "actualizadores-manual"
        | "steam-servicio-manual" | "epic-servicio-manual" | "docker-manual"
        | "office-clicktorun-manual" | "apple-servicios-manual" => "Cambiar el tipo de inicio no detiene el servicio que ya está corriendo: el efecto completo llega tras reiniciar. Restaurar devuelve el tipo de inicio anterior.",
        "buscar-ventana-off" => "Al aplicar se termina solo SearchHost.exe (nunca Explorer) y el cuadro de búsqueda queda oculto; mientras el ajuste siga aplicado, Novanner vigila y desaparece SearchHost cada vez que Windows lo relance, y Restaurar apaga la vigilancia. No es el indexador WSearch y no se renombra ni borra ningún archivo.",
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
                && t.group != "reemplaza" && t.group != "nova-servicios"
                && t.group != "ram",
            _ => false,
        })
        .map(|t| t.id)
        .collect()
}
