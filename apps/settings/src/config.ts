import { invoke } from "@tauri-apps/api/core";
import type { CrosshairConfig } from "./crosshair/model";

export type {
  CrosshairAnimation, CrosshairConfig, CrosshairDesign, CrosshairLayer,
  CrosshairPerGame, LayerKind,
} from "./crosshair/model";

export type Language = "system" | "en" | "es" | "fr" | "pt" | "zh" | "hi" | "ar" | "bn";
export type Mode = "dark" | "light" | "system";
export type SchemeSource = "wallpaper" | "accent" | "custom";
export const VARIANTS = [
  "tonalSpot", "vibrant", "expressive", "neutral", "monochrome",
  "fidelity", "content", "rainbow", "fruitSalad",
] as const;
export type VariantId = typeof VARIANTS[number];

export const LYRICS_ANIMATIONS = ["beautiful", "sweep", "word", "line", "fade"] as const;
export type LyricsAnimation = typeof LYRICS_ANIMATIONS[number];

export interface Entry { id: string; enabled: boolean }
export const HOVER_EFFECTS = ["lift", "glow", "tile", "none"] as const;
export type HoverEffect = typeof HOVER_EFFECTS[number];
export const DESKTOP_ICON_SIZES = ["small", "medium", "large", "custom"] as const;
export type DesktopIconSize = typeof DESKTOP_ICON_SIZES[number];
/** The bar's named icon sizes on its 20-100 scale. */
export const BAR_ICON_STEPS = { small: 35, medium: 50, large: 75 } as const;
/** A widget on the desktop, as `shell.json` keeps it. */
export interface DeskWidget {
  kind: string; style: string; color: string; background: string; screen: number;
  x: number; y: number; width: number; height: number;
text: string; parts: string[]; font: string; tilt: number; tiltY?: number; depth?: boolean; dateFree?: boolean; dateX?: number; dateY?: number; dateSize?: number; drip?: string; note?: number; plugin?: string; instancia?: string;
}
/** An arrangement of the desktop saved as a theme. */
export interface DeskTheme {
  name: string; widgets: DeskWidget[]; arrange: "free" | "categories"; hoverEffect: HoverEffect;
}
export interface Scale { scale: number }

export type LogoFit = "cover" | "contain";

/** Mirrors `norbanner_config::Config` (`shell.json`). */
export interface Config {
  version: number;
  appearance: {
    rounding: Scale;
    spacing: Scale;
    padding: Scale;
    font: { family: { sans: string; mono: string; material: string }; size: Scale };
    animScale: number;
    startupAnimation: boolean;
    shutdownAnimation: boolean;
    neonFrame?: boolean;
    /** Neon wave speed, tube width, glow reach, beat expansion and brightness. */
    neonSpeed?: number;
    neonWidth?: number;
    neonHeight?: number;
    neonExpand?: number;
    neonIntensity?: number;
    performance?: "max" | "balanced" | "visual";
    /** Novanner 0.7.6: modo ligero para PCs sin GPU dedicada o
     *  poco potentes. Ausente en config vieja = "auto". */
    lightMode?: "auto" | "ligero" | "completo";
    transparency: { enabled: boolean; base: number; layers: number };
  };
  theme: {
    source: SchemeSource; sourceColor: string; mode: Mode; variant: string;
    /** More colours for the custom source; empty ones follow `sourceColor`. */
    customSecondary?: string; customTertiary?: string; customSurface?: string; customText?: string;
    /** The whole shell as clear glass, and how much it is tinted (0-1). */
    liquidGlass?: boolean; glassTint?: number;
    /** The glass around the windows: blurred, only its edge, or with the bar as a pane like the menus. */
    glassFrame?: "soft" | "clear" | "pane";
    /** How much shows through the bar and the frame (0-1). */
    frameTransparency?: number;
  };
  general: {
    language: Language;
    replaceTaskbar: boolean;
    reserveSpace: boolean;
    checkUpdates: boolean;
    autoUpdate: boolean;
  };
  border: { thickness: number; rounding: number; smoothing: number };
  bar: {
    /** The screen edge the bar sits on. */
    side: "left" | "right" | "top" | "bottom";
    /** Items gathered in the middle on a glass island. */
    centered?: boolean;
    /** Size of its app icons. */
    iconSize?: DesktopIconSize;
    /** 20-100, used when `iconSize` is `custom`; 50 is medium. */
    customIconSize?: number;
    persistent: boolean;
    scale?: number;
    /** Image file for the logo; empty uses the bundled one. */
    logo: string;
    /** `cover` fills its square, cropping the rest; `contain` shows it
     * whole (the default in Novanner, as always). Norbanner 0.2.23. */
    logoFit?: LogoFit;
    /** 0 (square, the default) to 100 (circle). */
    logoRounding?: number;
    showOnHover: boolean;
    dragThreshold: number;
    entries: Entry[];
    statusIcons: Entry[];
    workspaces: { shown: number; activeIndicator: boolean; showWindows: boolean; maxWindowIcons: number; perMonitor: boolean };
    clock: { showIcon: boolean; showDate: boolean; showSeconds: boolean };
    scrollActions: { workspaces: boolean; volume: boolean; brightness: boolean };
    popouts: { activeWindow: boolean; tray: boolean; statusIcons: boolean };
    /** Fork: open-app preview panel: thumbnail+text, text or thumbnail. */
    windowPreview?: "ambas" | "texto" | "miniatura";
    /** Hide frame and bar on the monitor showing full-screen video/game. */
    hideInFullscreen?: boolean;
  };
  dashboard: {
    enabled: boolean; showOnHover: boolean; dragThreshold: number; resourceUpdateInterval: number;
    /** The screen edge the dashboard opens from. */
    side: "left" | "right" | "top" | "bottom";
    /** The lyrics island, how its lyrics move, and the dashboard's size (1 = normal). */
    lyrics: boolean; lyricsAnimation: LyricsAnimation; scale: number;
    /** How the playing song looks: the cover filling the card, or round. */
    mediaStyle?: "front" | "classic";
    /** Arrangement of the Performance page gauges. */
    performanceStyle?: "rings" | "tiles" | "caelestia";
    /** Local GIF/image path or an HTTPS URL for the Dashboard mascot. */
    mascot?: string;
    /** 0.8.1: card order (ids from PanelTarjetas); empty/absent = the usual order. */
    cards?: string[];
    /** 0.8.1: switched-off cards; off = not drawn and not sampling. */
    hiddenCards?: string[];
  };
  launcher: {
    enabled: boolean; showOnHover: boolean; dragThreshold: number;
    /** The screen edge the launcher opens from. */
    side: "left" | "right" | "top" | "bottom";
    actionPrefix: string; hotkey: string; enableCalculator: boolean;
    galleryStyle: "cinematic" | "minimal" | "neon";
    galleryAnimation: boolean;
    /** Keys that run a command (`wallpaper` → `ctrl+shift+w`). */
    shortcuts?: Record<string, string>;
    /** Settings has been opened once (its launcher button stops glowing). */
    settingsSeen?: boolean;
  };
  osd: {
    enabled: boolean; hideDelay: number; enableBrightness: boolean; enableMicrophone: boolean;
    /** Each app's volume beside the main one. */
    enableMixer?: boolean;
    /** Where along the edge the sliders come out. */
    position?: "top" | "center" | "bottom";
  };
  session: { enabled: boolean; dragThreshold: number; hotkey: string };
  services: {
    useTwelveHourClock: boolean; maxVolume: number; audioIncrement: number;
    brightnessIncrement: number; weatherLocation: string; useFahrenheit: boolean;
  };
  paths: { wallpaperDir: string };
  /** Novanner 0.3.0: FPS + crosshair overlays (off by default). */
  gaming: {
    fps: {
      enabled: boolean; corner: string; offsetX: number; offsetY: number;
      size: number; color: string; opacity: number; target: string;
      hotkey: string; showFrameTime: boolean; showLow1: boolean;
    };
    /** Mira por capas (crosshair/model.ts); los campos legacy de la
     *  mira simple se conservan y el diseño se deriva de ellos si
     *  aún no hay diseño guardado. Apagada por defecto. */
    crosshair: CrosshairConfig;
    /** Última subpestaña de Rendimiento/Gaming abierta. */
    lastTab?: string;
    /** Recordar la última subpestaña entre visitas. */
    rememberTab?: boolean;
  };
  /** Fork: plugin ids switched off in Settings → Plugins. */
  pluginsDesactivados?: string[];
  /** Novanner 0.7.5: última subpestaña de Rendimiento abierta. */
  rendimientoLastTab?: string;
  /** Novanner 0.7.7: entradas del menú contextual apagadas
   *  (ids de MenuContextual.tsx); ausente o vacío = todo visible. */
  menuOcultas?: string[];
  /** Novanner 0.7.7: última subpestaña abierta por sección
   *  (SubTabs.tsx); ausente = la primera de cada sección. */
  settingsTabs?: Record<string, string>;
  /** Novanner 0.5.2: where the Settings window closed (physical px),
   *  written by the Rust side; the page never edits it. */
  settingsWindow?: { x: number; y: number; width: number; height: number; maximized: boolean };
  /** Norbanner's own desktop; its widgets are arranged on the desktop itself. */
  desktop: {
    enabled: boolean;
    /** Desktop icon size preset. */
    iconSize?: DesktopIconSize;
    /** Custom desktop icon size, in logical pixels (16–64). */
    customIconSize?: number;
    /** Draw the wallpaper behind the desktop (off shows the real one). */
    wallpaper?: boolean;
    /** Read the colours from the screen itself instead of the wallpaper file. */
    sampleScreen?: boolean;
    /** What an icon does under the pointer. */
    hoverEffect?: HoverEffect;
    /** Folders in the theme's colours instead of Windows' yellow. */
    themedFolders?: boolean;
    /** Themed folders as clear glass over the blurred wallpaper. */
    glassFolders?: boolean;
    /** Show the files and shortcuts of the Desktop folder. */
    icons?: boolean;
    /** The GIF or video that plays as the wallpaper; empty for none. */
    liveWallpaper?: string;
    arrange?: "free" | "categories";
    widgets?: DeskWidget[];
    themes?: DeskTheme[];
  };
}

/** A nested partial: only what changes is sent; objects merge on save. */
export type Patch<T> = { [K in keyof T]?: T[K] extends unknown[] ? T[K] : T[K] extends object ? Patch<T[K]> : T[K] };

/** Applies `patch` to `config` the way `norbanner_config::patch` merges it. */
export function merge<T>(config: T, patch: Patch<T>): T {
  const out: Record<string, unknown> = { ...(config as Record<string, unknown>) };
  for (const [key, value] of Object.entries(patch as Record<string, unknown>)) {
    const current = out[key];
    out[key] = value !== null && typeof value === "object" && !Array.isArray(value)
      && current !== null && typeof current === "object" && !Array.isArray(current)
      ? merge(current, value as Patch<typeof current>)
      : value;
  }
  return out as T;
}

export type Palette = Record<string, string>;

export const loadConfig = () => invoke<Config>("get_config");
/** 0.8.2: la ventana nace oculta; este aviso (tras pintar
 * el primer frame con el tema) la muestra. Con `surface`
 * en cada cambio de tema, el fondo nativo sigue al tema. */
export const ventanaLista = (surface?: string) =>
  invoke<void>("ventana_lista", { surface: surface ?? null }).catch(() => {});
export const defaultConfig = () => invoke<Config>("default_config");
export const saveConfig = (patch: Patch<Config>) => invoke<Config>("set_config", { patch });
/** 0.7.6: exporta toda la configuración a un JSON (diálogo guardar);
 *  la ruta elegida, o null si se canceló. */
export const exportarConfiguracion = () => invoke<string | null>("exportar_configuracion");
/** Un archivo de configuración validado, listo para confirmar. */
export interface ResumenImportacion {
  ruta: string; versionApp: string; exportado: string; plugins: number; instancias: number;
}
/** Elige un archivo y lo valida sin tocar nada; null si se canceló. */
export const validarImportacion = () => invoke<ResumenImportacion | null>("validar_importacion");
/** Importa el archivo confirmado (respaldo previo automático);
 *  devuelve la carpeta del respaldo. */
export const importarConfiguracion = (ruta: string) => invoke<string>("importar_configuracion", { ruta });
/** `live`: the animated wallpaper, whose colours count while it plays. */
export const schemePreview = (theme: Config["theme"], live: string) => invoke<Palette>("scheme_preview", { theme, live });
/** Windows' open dialog for an image; the path, or null when cancelled. */
export const pickLogo = (filter: string) => invoke<string | null>("pick_logo", { filter });
/** A picture, GIF or video for the wallpaper, and whether it moves (the shell
 * plays those; Windows shows the others). */
export const pickWallpaper = (filter: string) => invoke<{ path: string; moves: boolean } | null>("pick_wallpaper", { filter });
export const pickAnimation = (filter: string) => invoke<string | null>("pick_animation", { filter });
export const pickFolder = () => invoke<string | null>("pick_folder");
/** The folder `>wallpaper` lists: the chosen one, one that is gone, or the
 * user's pictures while none is chosen. */
export interface WallpaperFolder { kind: "chosen" | "missing" | "pictures"; path: string; count: number }
export const wallpaperFolder = (configured: string) => invoke<WallpaperFolder>("wallpaper_folder", { configured });
/** Sets an image file from the computer as the wallpaper. */
export const applyWallpaperFile = async (path: string) => {
  await invoke<void>("apply_wallpaper_file", { path });
  wallpaperRequest = undefined;
  wallpaperSelectionRequest = undefined;
};
/** Whether Wallpaper Engine owns the visible wallpaper. */
export const wallpaperEngineRunning = () => invoke<boolean>("wallpaper_engine_running");
/** Puts Windows' own desktop back (a solid colour). */
export const clearWallpaper = async () => {
  await invoke<void>("clear_wallpaper");
  wallpaperRequest = undefined;
  wallpaperSelectionRequest = undefined;
};
/** The font families installed on the computer. */
export const listFonts = () => invoke<string[]>("list_fonts");
/** 0.7.8: an entry Windows or another app adds to the desktop
 * right-click menu, inventoried live; `id` is its dynamic
 * `windows.…` id in `menuOcultas`. */
export interface EntradaExterna { id: string; label: string }
export const listarMenuEscritorio = () =>
  invoke<EntradaExterna[]>("listar_menu_escritorio");
/** A data URI preview of the image at `path`, or null if it cannot be shown. */
export const logoPreview = (path: string, cover: boolean) => invoke<string | null>("logo_preview", { path, cover });
/** 0.8.5: choice + real state of the logon task and the Run backup,
 * plus what the last automatic repair fixed. Opening Settings
 * verifies and repairs the registrations when the choice is on. */
export interface AutostartStatus {
  enabled: boolean;
  explicitOff: boolean;
  taskOk: boolean;
  runOk: boolean;
  repaired: string[];
  lastRepair: string | null;
}
export const getAutostartStatus = () => invoke<AutostartStatus>("get_autostart_status");
export const setAutostart = (enabled: boolean) =>
  invoke<AutostartStatus>("set_autostart", { enabled });

export interface UpdateInfo {
  version: string;
  /** Release page with the notes, if the manifest has one. */
  notes: string | null;
}

/** Resolves to the newer version available, or null when up to date. */
export const checkUpdate = () => invoke<UpdateInfo | null>("check_update");
export const installUpdate = () => invoke<void>("install_update");
export const openReleaseNotes = (url: string) => invoke<void>("open_release_notes", { url });
/** Fixed project URL, opened only when the user asks. */
export const openRepository = () => invoke<void>("open_repository");
/** Puts the desktop in edit mode (the shell must be running). */
export const editDesktop = () => invoke<void>("edit_desktop");
export const claudeStatusCommand = () => invoke<string>("claude_status_command");

let wallpaperRequest: Promise<string | null> | undefined;
/** One bounded native read per Settings process, including React StrictMode. */
export const loadWallpaperPreview = () =>
  wallpaperRequest ??= invoke<string | null>("wallpaper_preview").catch(() => null);
/** Reads the wallpaper again next time (it may have changed outside Settings). */
export const forgetWallpaperPreview = () => { wallpaperRequest = undefined; };
let wallpaperSelectionRequest: Promise<number | null> | undefined;
/** Share overlapping reads from StrictMode or quick section navigation. */
export const loadWallpaperSelection = () => {
  if (wallpaperSelectionRequest) return wallpaperSelectionRequest;
  const request = invoke<number | null>("wallpaper_selection").finally(() => {
    if (wallpaperSelectionRequest === request) wallpaperSelectionRequest = undefined;
  });
  wallpaperSelectionRequest = request;
  return request;
};
export const applyWallpaper = async (id: number, preview: string) => {
  await invoke<void>("apply_wallpaper", { id });
  // Original images stay in native storage; Settings uses only the small preview.
  wallpaperRequest = Promise.resolve(preview);
  wallpaperSelectionRequest = undefined;
};

/** Fork ft TonyMorony: an installed web plugin. */
export interface PluginInfo {
  id: string; nombre: string; descripcion: string; version: string; ancho: number; alto: number; autor?: string; tipo?: string; incluido?: boolean;
}
export const listPlugins = () => invoke<PluginInfo[]>("list_plugins_ft");
export const openPluginsFolder = () => invoke<void>("open_plugins_folder");

/** Fork ft TonyMorony: a plugin package read before installing it. */
export interface PluginPackage {
  path: string; id: string; nombre: string; descripcion: string; version: string;
  autor: string; tipo: string; permisos: string[]; existe: boolean; versionInstalada: string;
}
export const pickPluginPackage = (filter: string) => invoke<string | null>("pick_plugin_package", { filter });
export const pickPluginFolder = () => invoke<string | null>("pick_plugin_folder");
export const inspectPluginFt = (path: string) => invoke<PluginPackage>("inspect_plugin_ft", { path });
export const installPluginFt = (path: string) => invoke<string>("install_plugin_ft", { path });
export const exportPluginFt = (id: string, folder: string) => invoke<string>("export_plugin_ft", { id, folder });
export const uninstallPluginFt = (id: string) => invoke<string>("uninstall_plugin_ft", { id });

/** 0.7.0: pestaña Desinstalar — programas del registro de Windows. */
export interface Programa {
  id: string; nombre: string; editor: string; version: string;
  tamanoKb: number; fecha: string; icono: string;
  sistema: boolean; esNovanner: boolean; silencioso: boolean; desinstalable: boolean;
}
export const listarProgramas = () => invoke<Programa[]>("listar_programas");
export const desinstalarPrograma = (id: string, silencioso: boolean) =>
  invoke<string>("desinstalar_programa", { id, silencioso });
/** Icono con respaldos (DisplayIcon → desinstalador → InstallLocation
 * → caché MSI → genérico de Windows); se pide por id, perezoso. */
export const programaIcono = (id: string) =>
  invoke<string | null>("programa_icono", { id });

/** Rendimiento / Gaming (motor basado en Bear Performance, MIT). */
export interface PerfTweak {
  id: string; group: string; risk: string; risk_level: "bajo" | "medio" | "alto";
  gated: boolean; note_es: string | null; recommended: boolean; reboot: string;
  es: [string, string]; en: [string, string];
  detail: [string, string] | null; effects: string[];
  state: "applied" | "off" | "native" | "unsupported" | "pending" | "failed";
  error: string | null; applied_at: string | null;
}
export interface PerfChange { id: string; applied_at: string; reboot: string; count: number; status: string; error: string | null }
export interface PerfStatus {
  tweaks: PerfTweak[]; changes: PerfChange[];
  groups: { id: string; es: string; en: string }[];
  presets: Record<"seguro" | "equilibrado" | "extremo", string[]>;
  dns: { applied: boolean; resolvers: { id: string; name: string; servers: string[] }[] };
  boost: PerfBoostState; cleaner_history: unknown[];
  laptop: boolean;
  fps: { running: boolean; apps: PerfFpsApp[] };
  prefs: { gameDscp: boolean };
  pc_profile: PerfAnalysis | null;
  games: PerfGame[];
  profiles: PerfProfile[];
}
export interface PerfFpsApp {
  pid: number; exe: string; name: string; fps: number;
  frameMs: number | null; low1: number | null; foreground: boolean;
}
export interface PerfGame {
  path: string; name: string; antiCheat: boolean; optimized: boolean;
  profile: string | null;
}
export interface PerfProfile {
  id: string; kind: "general" | "game"; name: string; es: string; en: string;
  whyEs: string; whyEn: string;
  tweaks: string[]; optional: string[]; gated: string[]; effects: string[];
  advice: { es: string; en: string; source: string }[];
  applied: boolean; appliedIds: string[]; remembered: string[];
  suggested: boolean; antiCheat: boolean; games: string[];
}
export interface PerfAnalysis {
  specs: {
    cpu: string; cores: number; ramGb: number; gpus: string[]; laptop: boolean;
    ssd: boolean; hdd: boolean; wifiOnly: boolean; winBuild: number; hvci: boolean;
  };
  tier: string; profile: string; gpuKind: string; boostFreeMb: number;
  fingerprint: string; first?: boolean; changed?: boolean; at?: string;
  reasons: { es: string; en: string; tweaks: string[] }[];
}
export interface PerfBoostState {
  running: boolean; waiting?: boolean; purges: number; last_game: string | null;
  session: { game: string; pid: number; since: string; lowered: number; timer: boolean } | null;
}
export interface PerfCleanCategory {
  id: string; risk: string; es: [string, string]; en: [string, string];
  bytes: number; files: number; default_selected: boolean;
}
export const performanceStatus = () => invoke<PerfStatus>("performance_status");
/** 0.7.4 debloat: app preinstalada de la lista curada cerrada. */
export interface PerfDebloatApp {
  id: string; name: string; package: string; es: string; en: string;
  /** Detectado de verdad; null = no se pudo detectar. */
  installed: boolean | null;
  history: { status: string; at: string; error: string | null } | null;
}
export interface PerfDebloatStatus {
  apps: PerfDebloatApp[]; detectError: string | null;
}
export const performanceDebloatStatus = () =>
  invoke<PerfDebloatStatus>("performance_debloat_status");
export const performanceCleanScan = () =>
  invoke<{ categories: PerfCleanCategory[]; history: unknown[] }>("performance_clean_scan");
export const performanceProcesses = () =>
  invoke<{ pid: number; name: string; path: string | null }[]>("performance_processes");
export const performanceBoostState = () => invoke<PerfBoostState>("performance_boost_state");
export const performanceBoostStop = () => invoke<void>("performance_boost_stop");
export const performanceHelper = (request: Record<string, unknown>) =>
  invoke<Record<string, unknown>>("performance_helper", { request });
export const performanceAnalyze = () => invoke<PerfAnalysis>("performance_analyze");
export const performanceGamesAdd = (paths: string[]) =>
  invoke<{ results: { status: string; path: string; name?: string }[] }>("performance_games_add", { paths });
export const performanceGameRemove = (path: string) =>
  invoke<{ removed: boolean }>("performance_game_remove", { path });
export const performanceRunningApps = () =>
  invoke<{ pid: number; name: string; title: string; path: string; listed: boolean }[]>("performance_running_apps");
export const performanceSetPref = (name: string, value: boolean) =>
  invoke<{ gameDscp: boolean }>("performance_set_pref", { name, value });
export const performanceFpsStop = () => invoke<void>("performance_fps_stop");
export const performanceFpsTouch = () => invoke<void>("performance_fps_touch");

/** Subpestañas Bear de solo lectura; la UI solo pide la visible. */
export interface PerfMemory {
  total: number; available: number; load: number;
  free: number | null; standby: number | null; modified: number | null;
  listsAvailable: boolean;
}
export interface PerfStartupEntry {
  id: string; name: string; command: string; scope: string; enabled: boolean;
}
export interface PerfProcessRow {
  pid: number; name: string; path: string | null; cpu: number | null;
  memBytes: number; priority: number | null;
  class: "critical" | "helper" | "own" | "normal";
}
export interface PerfSystem {
  cpuModel: string; cores: number; ramBytes: number; windowsBuild: number;
  gpus: { Name: string; DriverVersion: string }[] | { Name: string; DriverVersion: string };
  volumes: { DeviceID: string; Size: number; FreeSpace: number }[];
  system: { Caption: string; Version: string; BuildNumber: string; OSArchitecture?: string }[];
  boards: { Manufacturer: string; Product: string }[];
  bios: { Manufacturer: string; SMBIOSBIOSVersion: string }[];
  memory: { Manufacturer: string; Capacity: number; ConfiguredClockSpeed: number }[];
  disks: { FriendlyName: string; MediaType: string; Size: number; HealthStatus: string }[];
  issues: { Name: string; PNPClass: string; ConfigManagerErrorCode: number }[];
  battery: { hasBattery: boolean; ac: boolean | null; percent: number | null; charging: boolean };
}
export interface PerfNetwork {
  adapters: {
    index: number; name: string; description: string; status: string;
    linkSpeed: string; dns: string[]; gateway: string | null;
  }[];
  gateway: string | null;
}
export interface PerfPing { target: string; host: string | null; sent: number; latency: number[] }
export const performancePanel = <T,>(kind: "memory" | "startup" | "processes" | "system" | "network") =>
  invoke<T>("performance_panel", { kind });
export const performancePing = (target: "gateway" | "cloudflare" | "google") =>
  invoke<PerfPing>("performance_ping", { target });
