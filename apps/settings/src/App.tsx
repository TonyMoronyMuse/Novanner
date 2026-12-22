import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  type AutostartStatus,
  checkUpdate, claudeStatusCommand, defaultConfig, forgetWallpaperPreview, getAutostartStatus, installUpdate, loadConfig, loadWallpaperPreview, listFonts, logoPreview, merge,
  editDesktop, exportarConfiguracion, importarConfiguracion, listPlugins, listarMenuEscritorio, openPluginsFolder, openReleaseNotes, openRepository, pickLogo, saveConfig, schemePreview, setAutostart, uninstallPluginFt, validarImportacion, ventanaLista,
  BAR_ICON_STEPS, DESKTOP_ICON_SIZES, HOVER_EFFECTS, LYRICS_ANIMATIONS, VARIANTS, type Config, type DesktopIconSize, type PluginInfo, type PluginPackage, pickPluginPackage, pickPluginFolder, inspectPluginFt, installPluginFt, exportPluginFt, type EntradaExterna, type HoverEffect, type LogoFit, type LyricsAnimation, type Palette, type Patch, type ResumenImportacion, type UpdateInfo,
} from "./config";
import { Card, ListEditor, NovaDialog, Row, Segmented, Select, Slider, Stepper, SubRow, Toggle, VisualChoices } from "./controls";
import { LANGUAGE_OPTIONS, resolveLanguage, textsFor, type Texts } from "./i18n";
import { UpdateBanner } from "./UpdateBanner";
import { WallpaperGallery } from "./WallpaperGallery";
import { AnimatedWallpaper, WallpaperFolderCard } from "./WallpaperSettings";
import { CommandShortcuts } from "./CommandShortcuts";
import { showShortcut } from "./shortcuts";
import { ColourEditor } from "./ColourEditor";
import { DesktopThemes } from "./DesktopThemes";
import { guardarPaleta } from "./primer-tema";
import { FONTS_CHANGED, GoogleFonts } from "./GoogleFonts";
import { Plugins } from "./Plugins";
import { Desinstalar } from "./Desinstalar";
import { RendimientoPage } from "./RendimientoExtra";
import { Gaming } from "./Gaming";
import { SubTabs, TARGET_SUBTAB, type SubTab } from "./SubTabs";
import { MENU_GROUPS, MenuContextualCard, externasListadas, widgetsPluginListados } from "./MenuContextual";
import { PanelTarjetas, TARJETAS_PANEL } from "./PanelTarjetas";
import novannerLogo from "./assets/novanner-logo.png";

export type Section = "wallpaper" | "style" | "look" | "desktop" | "bar" | "panels" | "sound" | "shortcuts" | "performance" | "gaming" | "plugins" | "general" | "pluginsft" | "desinstalar" | "about";

function DashboardMascotSource({ value, label, hint, browse, reset, onSave }: {
  value: string; label: string; hint: string; browse: string; reset: string; onSave: (value: string) => void;
}) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  return <Row label={label} hint={hint} stacked>
    <div className="mascot-source">
      <input className="text-input wide" value={draft} aria-label={label}
        placeholder="https://… or local file path" onChange={(e) => setDraft(e.target.value)}
        onBlur={() => { if (draft !== value) onSave(draft); }}
        onKeyDown={(e) => { if (e.key === "Enter") { onSave(draft); e.currentTarget.blur(); } }} />
      <div className="mascot-source-actions">
        <button type="button" className="tonal-button" onClick={() => {
          void pickLogo(browse).then((path) => {
            if (path) { setDraft(path); onSave(path); }
          });
        }}>{browse}</button>
        <button type="button" className="text-link" onClick={() => { setDraft(""); onSave(""); }}>{reset}</button>
      </div>
    </div>
  </Row>;
}

const SECTIONS: readonly Section[] = ["wallpaper", "style", "look", "desktop", "bar", "panels", "sound", "shortcuts", "performance", "gaming", "plugins", "general", "pluginsft", "desinstalar", "about"];

type GlyphName = "search" | "moon" | "sun" | "bolt" | "sparkles" | "speed" | "balance" | "eye";

function Glyph({ name, size = 18 }: { name: GlyphName; size?: number }) {
  const paths: Record<GlyphName, ReactNode> = {
    search: <><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></>,
    moon: <path d="M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5Z" />,
    sun: <><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></>,
    bolt: <path d="M13 2 4 14h7l-1 8 9-12h-7l1-8Z" />,
    sparkles: <><path d="m12 3 1.6 4.4L18 9l-4.4 1.6L12 15l-1.6-4.4L6 9l4.4-1.6L12 3Z" /><path d="m19 15 .8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8L19 15Z" /></>,
    speed: <><path d="M4 17a8 8 0 1 1 16 0" /><path d="m12 13 4-4" /><circle cx="12" cy="13" r="1.5" /></>,
    balance: <><path d="M12 3v18" /><path d="M5 7h14" /><path d="m5 7-3 6h6L5 7Zm14 0-3 6h6l-3-6Z" /></>,
    eye: <><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12Z" /><circle cx="12" cy="12" r="3" /></>,
  };
  return <svg className="glyph" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{paths[name]}</svg>;
}

/** A font family picker (every font installed) with a preview of the one
 * chosen. */
function FontRow({ label, value, onChange }: { label: string; value: string; onChange: (font: string) => void }) {
  const [fonts, setFonts] = useState<string[]>([]);
  useEffect(() => {
    const load = () => listFonts().then(setFonts).catch(() => { /* The typed name still works. */ });
    void load();
    // A font installed from Google Fonts joins the list.
    window.addEventListener(FONTS_CHANGED, load);
    return () => window.removeEventListener(FONTS_CHANGED, load);
  }, []);
  // The configured font may not be installed: keep it visible as the choice.
  const options = fonts.includes(value) || !value ? fonts : [value, ...fonts];
  return <Row label={label} stacked>
    {fonts.length === 0
      ? <input className="text-input" value={value} aria-label={label}
        onChange={(event) => onChange(event.target.value)} />
      : <Select label={label} value={value}
        options={options.map((font) => ({ value: font, label: font }))}
        onChange={onChange} />}
    <span className="font-preview" style={{ fontFamily: `"${value}", sans-serif` }} aria-hidden="true">
      Aa Bb Cc · 0123 · The quick brown fox
    </span>
  </Row>;
}

type ChangeConfig = (patch: Patch<Config>) => void;

/** The switches people reach for most, one click from the top of the app. */
function QuickActions({ t, config, change }: { t: Texts; config: Config; change: ChangeConfig }) {
  const mode = config.theme.mode;
  const dark = mode === "dark";
  const neon = config.appearance.neonFrame ?? true;
  const transparent = config.appearance.transparency.enabled;
  const profile = config.appearance.performance ?? "balanced";
  const profileLabel = profile === "max" ? t.performanceMax : profile === "visual" ? t.performanceVisual : t.performanceBalanced;
  const modeLabel = mode === "system" ? t.modeSystem : dark ? t.modeDark : t.modeLight;
  const actions: { key: string; icon: GlyphName; label: string; detail: string; active: boolean; onClick: () => void }[] = [
    {
      key: "mode", icon: dark ? "moon" : "sun", label: t.mode, detail: modeLabel, active: dark,
      onClick: () => change({ theme: { mode: mode === "dark" ? "light" : "dark" } }),
    },
    {
      key: "neon", icon: "sparkles", label: t.neonFrame, detail: neon ? t.enabled : "", active: neon,
      onClick: () => change({ appearance: { neonFrame: !neon } }),
    },
    {
      key: "transparency", icon: "eye", label: t.transparency, detail: transparent ? t.enabled : "", active: transparent,
      onClick: () => change({ appearance: { transparency: { enabled: !transparent } } }),
    },
    {
      key: "performance", icon: "bolt", label: t.performance, detail: profileLabel, active: profile === "max",
      onClick: () => change({ appearance: { performance: profile === "max" ? "balanced" : "max" } }),
    },
  ];
  return <div className="quick-actions">
    {actions.map((action) => <button key={action.key} type="button" className="quick-action"
      data-active={action.active} aria-pressed={action.active} onClick={action.onClick}>
      <span className="quick-action-icon"><Glyph name={action.icon} size={19} /></span>
      <span className="quick-action-text">
        <strong>{action.label}</strong>
        {action.detail ? <small>{action.detail}</small> : null}
      </span>
      <span className="quick-action-dot" aria-hidden="true" />
    </button>)}
  </div>;
}

interface SearchEntry {
  section: Section;
  label: string;
  hint?: string;
  target?: string;
  keywords?: string;
}

const normalizeText = (value: string) =>
  value.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
/** Line icons for the navigation pane, drawn on a 24-unit grid. */
function NavIcon({ section }: { section: Section }) {
  const paths: Record<Section, ReactNode> = {
    style: <><circle cx="12" cy="12" r="8.5" /><circle cx="8.5" cy="10" r="1.3" /><circle cx="12" cy="7.5" r="1.3" /><circle cx="15.5" cy="10" r="1.3" /><path d="M12 20.5c-1.5 0-2-1.2-1.4-2.3.7-1.3-.1-2.7-1.6-2.7H7" /></>,
    desktop: <><rect x="3.5" y="4.5" width="17" height="12" rx="3" /><path d="M9 20h6M12 16.5V20M7 8.5h3M7 11.5h3" /></>,
    wallpaper: <><rect x="3.5" y="4.5" width="17" height="15" rx="3.5" /><circle cx="9" cy="10" r="1.6" /><path d="m4 17 5-4.5 4 3.5 2.5-2 4.5 3.5" /></>,
    shortcuts: <><rect x="3" y="6" width="18" height="12" rx="3" /><path d="M7 10h.01M10.5 10h.01M14 10h.01M17 10h.01M8.5 14h7" /></>,
    sound: <><path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z" /><path d="M15.5 9a4.2 4.2 0 0 1 0 6M18 6.5a7.8 7.8 0 0 1 0 11" /></>,
    bar: <><rect x="3.5" y="3.5" width="17" height="17" rx="4" /><path d="M8.5 3.5v17" /><circle cx="6" cy="7.5" r=".6" /><circle cx="6" cy="10.5" r=".6" /></>,
    panels: <><rect x="3.5" y="3.5" width="17" height="17" rx="4" /><path d="M8 3.5v4.5a2 2 0 0 0 2 2h4a2 2 0 0 0 2-2V3.5M9 20.5V17a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2v3.5" /></>,
    look: <><path d="M4 7h10M18 7h2M4 17h4M12 17h8" /><circle cx="16" cy="7" r="2" /><circle cx="10" cy="17" r="2" /></>,
    performance: <><path d="M4 17a8 8 0 1 1 16 0" /><path d="m12 13 4-4" /><circle cx="12" cy="13" r="1.5" /></>,
    gaming: <><path d="M6 9h12a4 4 0 0 1 4 4.5c0 2-1.6 3.5-3.4 3.5-1.2 0-2-.6-2.8-1.5H8.2C7.4 16.4 6.6 17 5.4 17 3.6 17 2 15.5 2 13.5A4 4 0 0 1 6 9Z" /><path d="M7.5 12v3M6 13.5h3" /><circle cx="16" cy="12.5" r=".7" /><circle cx="18.5" cy="14.5" r=".7" /></>,
    pluginsft: <><path d="M9 4.5v4M15 4.5v4M6.5 8.5h11v3.5a5.5 5.5 0 0 1-11 0z" /><path d="M12 17.5v3" /></>,
    desinstalar: <><path d="M4 7h16M9 7V4.5h6V7M6.5 7l1 13h9l1-13" /><path d="M10 11v6M14 11v6" /></>,
    general: <><circle cx="12" cy="12" r="3" /><path d="M12 3.5v2.5M12 18v2.5M3.5 12H6M18 12h2.5M6 6l1.8 1.8M16.2 16.2 18 18M6 18l1.8-1.8M16.2 7.8 18 6" /></>,
    plugins: <path d="M9 3.5a2 2 0 1 1 3 1.7V7h4.5a2 2 0 0 1 2 2v3.5h1.8a2 2 0 1 1-1.8 3v3a2 2 0 0 1-2 2H12v-1.8a2 2 0 1 0-3 1.8H6.5a2 2 0 0 1-2-2V12H6.3a2 2 0 1 0-1.8-3V6.5a2 2 0 0 1 2-2H9V3.5Z" />,
    about: <><circle cx="12" cy="12" r="8.5" /><path d="M12 11v5.5" /><circle cx="12" cy="8" r=".8" /></>,
  };
  return <svg className="nav-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{paths[section]}</svg>;
}

function sectionLabel(t: Texts, section: Section): string {
  return {
    style: t.navStyle, look: t.navLook, desktop: t.desktop, wallpaper: t.navWallpaper, shortcuts: t.navShortcuts, bar: t.navBar, panels: t.navPanels,
    sound: t.navSound, performance: t.performance, gaming: t.navGaming,
    plugins: t.navPlugins, general: t.navGeneral, pluginsft: t.navPluginsFt, desinstalar: t.navUninstall, about: t.navAbout,
  }[section];
}

/** Maps the shell's Material roles onto the window's CSS variables. */
function paletteStyle(palette: Palette | null): CSSProperties {
  if (!palette) return {};
  const vars: Record<string, string> = {};
  for (const [role, colour] of Object.entries(palette)) {
    vars[`--m3-${role.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`] = colour;
  }
  return vars as CSSProperties;
}

/** Whether the scheme is a light one, judged by its surface colour, so the
    window's native parts (scrollbar, dropdowns) and the logo follow it. */
function isLightPalette(palette: Palette | null): boolean {
  const hex = palette?.surface?.replace("#", "");
  if (!hex || hex.length !== 6) return false;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.5;
}

function hoverLabel(t: Texts, value: HoverEffect): string {
  return { lift: t.hoverLift, glow: t.hoverGlow, tile: t.hoverTile, none: t.hoverNone }[value];
}

function lyricsAnimationLabel(t: Texts, value: LyricsAnimation): string {
  return { beautiful: t.lyricsBeautiful, sweep: t.lyricsSweep, word: t.lyricsWord, line: t.lyricsLine, fade: t.lyricsFade }[value];
}

/** The choices, with one written by hand in `shell.json` too. */
const withCurrent = (options: readonly string[], current: string) =>
  options.includes(current) ? options : [current, ...options];

const HOTKEYS = ["super", "alt+space", "ctrl+space", "none"] as const;

export function App() {
  const [config, setConfigState] = useState<Config | null>(null);
  const [palette, setPalette] = useState<Palette | null>(null);
  // 0.8.5: estado real del inicio automático (tarea + respaldo Run
  // y última reparación), no solo el interruptor.
  const [autostartStatus, setAutostartStatus] = useState<AutostartStatus | null>(null);
  const [section, setSection] = useState<Section>("wallpaper");
  const [error, setError] = useState<string | null>(null);
  const [wallpaper, setWallpaper] = useState<string | null>(null);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [updateHidden, setUpdateHidden] = useState(false);
  const [checking, setChecking] = useState<"idle" | "checking" | "current" | "failed">("idle");
  // 0.6.1: el motivo real cuando buscar actualizaciones falla (p. ej.
  // «aún no hay versiones publicadas»), no un genérico.
  const [checkError, setCheckError] = useState<string | null>(null);
  const [installing, setInstalling] = useState(false);
  const [installFailed, setInstallFailed] = useState(false);
  const [progress, setProgress] = useState<number | null>(null);
  const [version, setVersion] = useState("");
  const [plugins, setPlugins] = useState<PluginInfo[]>([]);
  // 0.7.8: entradas de Windows/otras apps en el clic derecho del escritorio.
  const [menuExternas, setMenuExternas] = useState<EntradaExterna[]>([]);
  const [pluginPackage, setPluginPackage] = useState<PluginPackage | null>(null);
  const [pluginMessage, setPluginMessage] = useState<string | null>(null);
  const [pluginQuitando, setPluginQuitando] = useState<PluginInfo | null>(null);
  // 0.7.6: exportar/importar configuración (General).
  const [configMessage, setConfigMessage] = useState<string | null>(null);
  const [importando, setImportando] = useState<ResumenImportacion | null>(null);
  const [configBusy, setConfigBusy] = useState(false);
  const [customLogo, setCustomLogo] = useState<string | null>(null);
  const [claudeCommand, setClaudeCommand] = useState("");
  const pending = useRef<Patch<Config>>({});
  const timer = useRef<number | undefined>(undefined);
  const saveQueue = useRef<Promise<void>>(Promise.resolve());
  const [search, setSearch] = useState("");
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchIndex, setSearchIndex] = useState(0);
  const [jump, setJump] = useState<{ section: Section; target?: string } | null>(null);
  const searchInput = useRef<HTMLInputElement>(null);
  const searchWrap = useRef<HTMLDivElement>(null);

  const t = useMemo(
    () => textsFor(resolveLanguage(config?.general.language ?? "system", navigator.language)),
    [config?.general.language],
  );

  useEffect(() => {
    // 0.8.2: si la configuración o la paleta tardaran
    // demasiado, la ventana se muestra igual a los 2,5 s
    // (con el tema inyectado de nacimiento); el lado nativo
    // tiene su propio temporizador de 5 s.
    const aviso = window.setTimeout(() => void ventanaLista(), 2500);
    loadConfig().then(setConfigState).catch((e) => {
      setError(String(e));
      void ventanaLista();
    });
    getAutostartStatus().then(setAutostartStatus).catch(() => setAutostartStatus(null));
    loadWallpaperPreview().then(setWallpaper);
    getVersion().then(setVersion).catch(() => {});
    listPlugins().then(setPlugins).catch(() => setPlugins([]));
    listarMenuEscritorio().then(setMenuExternas).catch(() => setMenuExternas([]));
    claudeStatusCommand().then(setClaudeCommand).catch((e) => setError(String(e)));
    return () => window.clearTimeout(aviso);
  }, []);

  // Back in Settings after changing the wallpaper elsewhere: show the new one
  // and the colours made from it.
  useEffect(() => {
    let stop: (() => void) | undefined;
    getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (!focused) return;
      forgetWallpaperPreview();
      loadWallpaperPreview().then(setWallpaper);
    }).then((unlisten) => { stop = unlisten; }).catch(() => {});
    return () => stop?.();
  }, []);

  // The window's own material is dark or light by Windows' mode: it follows
  // the shell's instead.
  const lightScheme = isLightPalette(palette);
  useEffect(() => {
    if (palette) getCurrentWindow().setTheme(lightScheme ? "light" : "dark").catch(() => {});
  }, [palette, lightScheme]);

  // 0.7.3: la paleta también en :root (documentElement), no solo en
  // .app. NovaDialog se monta con portal en document.body (centrado
  // 0.7.2), fuera de .app: con las variables solo en .app el portal
  // caía a los valores por defecto azules/grises de :root y el cuadro
  // salía ajeno al tema rojo/marrón de Tony. En :root, el diálogo
  // hereda el tema activo igual que el resto de la ventana.
  useEffect(() => {
    if (!palette) return;
    // 0.8.1: queda guardada para que la próxima apertura
    // pinte ya con este tema (respaldo de la inyección
    // nativa, ver primer-tema.ts).
    guardarPaleta(palette);
    const root = document.documentElement;
    for (const [name, colour] of Object.entries(paletteStyle(palette))) {
      root.style.setProperty(name, String(colour));
    }
    root.dataset.scheme = lightScheme ? "light" : "dark";
    root.style.colorScheme = lightScheme ? "light" : "dark";
    // 0.8.2: la ventana nació oculta; con la paleta puesta
    // y un frame ya pintado (doble rAF), se avisa para que
    // se muestre: la primera pintura visible ya es con el
    // tema, sin el destello de otro color de la 0.8.1. En
    // cambios de tema posteriores el aviso solo actualiza
    // el fondo nativo.
    const surface = palette.surface;
    requestAnimationFrame(() =>
      requestAnimationFrame(() => void ventanaLista(surface)),
    );
  }, [palette, lightScheme]);

  // A preview of the logo the bar shows, when it is the user's own image.
  const logoPath = config?.bar.logo ?? "";
  // Norbanner 0.2.23, con el aspecto de siempre por defecto:
  // completo y sin redondear hasta que se elija otra cosa.
  const logoFit = config?.bar.logoFit ?? "contain";
  const logoRounding = config?.bar.logoRounding ?? 0;
  useEffect(() => {
    let alive = true;
    if (!logoPath) { setCustomLogo(null); return; }
    logoPreview(logoPath, logoFit === "cover").then((uri) => { if (alive) setCustomLogo(uri); }).catch(() => { if (alive) setCustomLogo(null); });
    return () => { alive = false; };
  }, [logoPath, logoFit]);

  // The window wears the colours the shell will use.
  const theme = config?.theme;
  const liveWallpaper = config?.desktop.liveWallpaper ?? "";
  useEffect(() => {
    if (!theme) return;
    let alive = true;
    schemePreview(theme, liveWallpaper).then((p) => { if (alive) setPalette(p); }).catch(() => {});
    return () => { alive = false; };
  }, [theme?.source, theme?.sourceColor, theme?.customSecondary, theme?.customTertiary, theme?.customSurface, theme?.customText, theme?.mode, theme?.variant, wallpaper, liveWallpaper]);

  const checkForUpdate = useCallback(() => {
    setChecking("checking");
    setCheckError(null);
    checkUpdate()
      .then((info) => { setUpdate(info); setChecking(info ? "idle" : "current"); })
      .catch((error) => { setChecking("failed"); setCheckError(String(error)); });
  }, []);

  useEffect(() => {
    if (config?.general.checkUpdates) checkForUpdate();
    // Only once, when the configuration first arrives.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [config === null]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<{ downloaded: number; total: number | null }>("update-progress", (event) => {
      const { downloaded, total } = event.payload;
      setProgress(total ? downloaded / total : null);
    }).then((stop) => { unlisten = stop; }).catch(() => {});
    return () => unlisten?.();
  }, []);

  // Ctrl+K opens the settings search from anywhere.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setSearchOpen(true);
        requestAnimationFrame(() => searchInput.current?.focus());
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // A click outside the search closes its results.
  useEffect(() => {
    if (!searchOpen) return;
    const onDown = (event: MouseEvent) => {
      if (searchWrap.current && !searchWrap.current.contains(event.target as Node)) {
        setSearchOpen(false);
        setSearch("");
      }
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [searchOpen]);

  // Scroll to the setting a search result points at, once its page is up.
  // 0.7.7: with sub-tabs the target may need the tab switch to land
  // first, so a miss retries once a little later.
  useEffect(() => {
    if (!jump) return;
    let retry: number | undefined;
    const attempt = (last: boolean) => {
      const target = jump.target ? document.getElementById(jump.target) : null;
      if (target && target.offsetParent !== null) {
        target.scrollIntoView({ behavior: "smooth", block: "center" });
        target.classList.add("search-target");
        window.setTimeout(() => target.classList.remove("search-target"), 1800);
        setJump(null);
      } else if (last) {
        setJump(null);
      } else {
        retry = window.setTimeout(() => attempt(true), 260);
      }
    };
    const handle = window.setTimeout(() => attempt(false), 60);
    return () => { window.clearTimeout(handle); window.clearTimeout(retry); };
  }, [jump, section]);

  /** Applies a change at once and saves it shortly after (sliders send bursts). */
  const change = useCallback((patch: Patch<Config>) => {
    setConfigState((current) => current && merge(current, patch));
    pending.current = merge(pending.current as Config, patch) as Patch<Config>;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      const send = pending.current;
      pending.current = {};
      saveQueue.current = saveQueue.current.then(async () => {
        try {
          const saved = await saveConfig(send);
          setConfigState(saved);
          setError(null);
        } catch (e) {
          setError(t.saveError.replace("{error}", String(e)));
        }
      });
    }, 140);
  }, [t]);

  const jumpTo = useCallback((next: Section, target?: string) => {
    // A Gaming sub-tab search result opens that sub-tab, not just the page.
    if (next === "gaming" && target?.startsWith("gaming-tab-")) {
      change({ gaming: { lastTab: target.slice("gaming-tab-".length) } });
    }
    // Igual en Rendimiento (0.7.5): el buscador abre su subpestaña.
    if (next === "performance" && target?.startsWith("rendimiento-tab-")) {
      change({ rendimientoLastTab: target.slice("rendimiento-tab-".length) });
    }
    // 0.7.7: y en las secciones con subpestañas, la tarjeta buscada
    // abre la suya (o el propio botón de subpestaña, si eso se buscó).
    if (target) {
      const where = TARGET_SUBTAB[target];
      if (where && where[0] === next) {
        change({ settingsTabs: { [next]: where[1] } });
      } else if (target.startsWith(`${next}-tab-`)) {
        change({ settingsTabs: { [next]: target.slice(next.length + 5) } });
      }
    }
    setSearchOpen(false);
    setSearch("");
    setSearchIndex(0);
    setJump({ section: next, target });
    setSection(next);
  }, [change]);

  const reset = useCallback(() => {
    window.clearTimeout(timer.current);
    pending.current = {};
    saveQueue.current = saveQueue.current.then(async () => {
      try {
        const defaults = await defaultConfig();
        // A patch merges: shortcuts go only if each is emptied.
        const { launcher } = await loadConfig();
        const shortcuts = Object.fromEntries(Object.keys(launcher.shortcuts ?? {}).map((id) => [id, ""]));
        const saved = await saveConfig({ ...defaults, launcher: { ...defaults.launcher, shortcuts } } as Patch<Config>);
        setConfigState(saved);
        setError(null);
      } catch (e) {
        setError(String(e));
      }
    });
  }, []);

  if (!config) {
    return <div className="app loading">{error ?? "…"}</div>;
  }

  const entryNames = t.entryNames as Record<string, string>;
  const statusNames = t.statusNames as Record<string, string>;
  const hotkeyLabel = (value: string) =>
    value === "super" ? t.hotkeySuper : value === "none" ? t.hotkeyNone : showShortcut(value);
  const es = resolveLanguage(config.general.language, navigator.language) === "es";

  // Everything the search can jump to. Keywords carry both English and
  // Spanish names so a query still finds the setting in either language.
  const searchEntries: SearchEntry[] = [
    { section: "style", label: t.quickActions, target: "quick-actions", keywords: "quick actions accesos rapidos atajos" },
    { section: "style", label: t.colourSource, hint: t.colourSourceHint, target: "theme-colour", keywords: "theme colour color palette tema color principal" },
    { section: "style", label: t.mode, target: "theme-colour", keywords: "dark light system oscuro claro sistema" },
    { section: "style", label: t.liquidGlass, hint: t.liquidGlassHint, target: "liquid-glass", keywords: "liquid glass cristal liquido vidrio transparente apple ios" },
    { section: "style", label: t.glassFrame, target: "liquid-glass", keywords: "glass frame edge border clear borde marco fondo barra transparente borroso" },
    { section: "style", label: t.frameTransparency, target: "liquid-glass", keywords: "bar frame background transparency opacity fondo barra marco transparencia opacidad" },
    { section: "style", label: t.variant, target: "theme-colour", keywords: "variant variante esquema scheme" },
    { section: "wallpaper", label: t.wallpaperGalleryTitle, target: "wallpaper", keywords: "wallpaper background fondo pantalla imagen" },
    { section: "style", label: t.transparency, hint: t.transparencyHint, target: "transparency", keywords: "transparency blur glass transparencia cristal" },
    { section: "style", label: t.transparencyBase, target: "transparency", keywords: "transparency base opacidad opacity" },
    { section: "style", label: t.transparencyLayers, target: "transparency", keywords: "transparency layers capas opacity" },
    { section: "style", label: t.resetThemeColour, target: "theme-colour", keywords: "reset colour color restablecer tema" },
    { section: "bar", label: t.barPersistent, hint: t.barPersistentHint, target: "bar-position", keywords: "bar persistent siempre visible" },
    { section: "bar", label: t.barSide, target: "bar-position", keywords: "bar side position izquierda derecha arriba abajo" },
    { section: "bar", label: t.barSize, target: "bar-position", keywords: "bar size tamano barra" },
    { section: "bar", label: t.barCentered, target: "bar-position", keywords: "bar centered centrada" },
    { section: "bar", label: t.barIconSize, hint: t.barIconSizeHint, target: "bar-position", keywords: "bar icon size tamaño iconos barra pequeño mediano grande small large" },
    { section: "bar", label: t.barLogo, target: "bar-logo", keywords: "logo icon imagen avatar redondeado circulo rounded circle" },
    { section: "bar", label: t.barEntries, target: "bar-elements", keywords: "bar items elementos iconos" },
    { section: "bar", label: t.workspaces, target: "bar-workspaces", keywords: "workspaces escritorios spaces" },
    { section: "bar", label: t.clock, target: "bar-clock", keywords: "clock reloj hora time" },
    { section: "bar", label: t.statusIcons, target: "bar-status", keywords: "status icons estado iconos wifi bluetooth bateria" },
    { section: "bar", label: t.keyboardLanguage, hint: t.keyboardLanguageHint, target: "bar-status", keywords: "keyboard language layout teclado idioma distribucion español ingles win espacio space" },
    { section: "bar", label: t.scroll, target: "bar-scroll", keywords: "scroll rueda barra" },
    { section: "bar", label: t.clockIcon, target: "bar-clock", keywords: "clock icon reloj icono" },
    { section: "bar", label: t.clockDate, target: "bar-clock", keywords: "clock date fecha reloj" },
    { section: "bar", label: t.clockSeconds, target: "bar-clock", keywords: "clock seconds segundos reloj" },
    { section: "bar", label: t.workspacesApps, target: "bar-workspaces", keywords: "workspaces apps iconos espacios" },
    { section: "bar", label: t.workspacesPerMonitor, target: "bar-workspaces", keywords: "monitor monitors pantalla screen apps" },
    { section: "bar", label: t.workspacesShowWindows, target: "bar-workspaces", keywords: "workspaces windows ventanas espacios" },
    { section: "bar", label: t.scrollWorkspaces, target: "bar-scroll", keywords: "scroll workspaces rueda espacios" },
    { section: "bar", label: t.scrollVolume, target: "bar-scroll", keywords: "scroll volume rueda volumen" },
    { section: "bar", label: t.scrollBrightness, target: "bar-scroll", keywords: "scroll brightness rueda brillo" },
    { section: "desktop", label: t.desktop, hint: t.desktopHint, target: "desktop", keywords: "desktop escritorio widgets iconos wallpaper" },
    { section: "desktop", label: t.desktopThemes, target: "desktop-themes", keywords: "desktop themes temas escritorio" },
    { section: "panels", label: t.dashboard, hint: t.dashboardHint, target: "dashboard", keywords: "dashboard panel reloj calendario" },
    { section: "panels", label: t.dashboardSize, target: "dashboard", keywords: "dashboard size tamano panel" },
    { section: "panels", label: t.showOnHover, target: "dashboard", keywords: "show on hover mostrar al pasar" },
    { section: "panels", label: es ? "Tarjetas del panel" : "Dashboard cards", hint: es ? "Qué tarjetas se ven y en qué orden" : "Which cards show, and in what order", target: "dashboard-cards", keywords: "dashboard cards tarjetas panel personalizar orden ocultar clima perfil reloj calendario cpu ram disco musica bandeja mascota weather profile clock calendar resources music shelf mascot" },
    ...TARJETAS_PANEL.map((tarjeta) => ({ section: "panels" as const, label: es ? tarjeta.es : tarjeta.en, hint: es ? "Tarjeta del panel" : "Dashboard card", target: "dashboard-cards", keywords: `dashboard card tarjeta panel ${tarjeta.id} ${tarjeta.es} ${tarjeta.en}` })),
    { section: "panels", label: t.lyricsAnimation, target: "music", keywords: "lyrics animation animacion letras" },
    { section: "panels", label: t.mediaStyle, target: "music", keywords: "media style estilo multimedia" },
    { section: "panels", label: t.lyricsIsland, hint: t.lyricsIslandHint, target: "music", keywords: "lyrics letras island isla" },
    { section: "panels", label: t.launcher, hint: t.launcherHint, target: "launcher", keywords: "launcher lanzador apps aplicaciones" },
    { section: "wallpaper", label: t.galleryStyle, target: "wallpaper-gallery", keywords: "gallery style estilo galeria" },
    { section: "panels", label: t.calculator, target: "launcher", keywords: "calculator calculadora" },
    { section: "wallpaper", label: t.galleryAnimation, target: "wallpaper-gallery", keywords: "gallery wallpaper animation galeria animacion" },
    { section: "sound", label: t.osd, hint: t.osdHint, target: "osd", keywords: "osd volume brightness volumen brillo" },
    { section: "sound", label: t.hideDelay, target: "osd", keywords: "hide delay ocultar retraso" },
    { section: "sound", label: t.brightness, target: "osd", keywords: "brightness brillo" },
    { section: "sound", label: t.mixer, hint: t.mixerHint, target: "osd", keywords: "mixer mezclador volumen apps" },
    { section: "sound", label: t.osdPosition, hint: t.osdPositionHint, target: "osd", keywords: "position posición borde edge arriba abajo top bottom" },
    { section: "panels", label: t.session, hint: t.sessionHint, target: "session", keywords: "session sesion power apagar control centre centro wifi bluetooth temporizador timer bloquear" },
    { section: "desktop", label: t.editDesktop, target: "desktop", keywords: "edit desktop editar escritorio" },
    { section: "desktop", label: t.iconSize, target: "desktop", keywords: "desktop icon size tamaño iconos escritorio" },
    { section: "desktop", label: t.folderStyle, target: "desktop", keywords: "themed glass folders carpetas tema cristal vidrio transparentes" },
    { section: "desktop", label: t.desktopIcons, target: "desktop", keywords: "desktop icons iconos escritorio ocultar hide show" },
    { section: "desktop", label: t.desktopSampleScreen, target: "desktop", keywords: "sample screen colours colores pantalla" },
    { section: "desktop", label: t.hoverEffect, target: "desktop", keywords: "hover effect efecto pasar raton" },
    { section: "desktop", label: t.claudeQuota, hint: t.claudeQuotaHint, target: "claude-quota", keywords: "claude code limits quota status line limites cuota plan" },
    { section: "look", label: t.border, target: "border", keywords: "border frame marco borde ventana" },
    { section: "look", label: t.borderThickness, target: "border", keywords: "border thickness grosor marco" },
    { section: "look", label: t.borderRounding, target: "border", keywords: "border rounding redondeo marco" },
    { section: "look", label: t.borderSmoothing, target: "border", keywords: "border smoothing suavizado marco" },
    { section: "style", label: t.scale, target: "scale", keywords: "scale escala rounding spacing padding" },
    { section: "style", label: t.scaleRounding, target: "scale", keywords: "scale rounding escala redondeo" },
    { section: "style", label: t.scaleSpacing, target: "scale", keywords: "scale spacing escala espacio" },
    { section: "style", label: t.scalePadding, target: "scale", keywords: "scale padding escala relleno" },
    { section: "style", label: t.scaleFont, target: "scale", keywords: "font size text tamano fuente" },
    { section: "look", label: t.neonFrame, hint: t.neonFrameHint, target: "neon", keywords: "neon neon frame marco neon" },
    { section: "look", label: t.neonSpeed, hint: t.neonSpeedHint, target: "neon", keywords: "neon speed rhythm ritmo onda wave" },
    { section: "look", label: t.neonWidth, hint: t.neonWidthHint, target: "neon", keywords: "neon width ancho grosor tube" },
    { section: "look", label: t.neonHeight, hint: t.neonHeightHint, target: "neon", keywords: "neon height altura reach glow brillo" },
    { section: "look", label: t.neonExpand, hint: t.neonExpandHint, target: "neon", keywords: "neon expand expansion expandir beat ritmo" },
    { section: "look", label: t.neonIntensity, hint: t.neonIntensityHint, target: "neon", keywords: "neon intensity intensidad brightness brillo" },
    { section: "style", label: t.fonts, target: "fonts", keywords: "fonts fuentes tipografia tipografía" },
    { section: "style", label: t.fontSans, target: "fonts", keywords: "font text fuente texto" },
    { section: "style", label: t.fontMono, target: "fonts", keywords: "font mono monospace fuente monoespaciada" },
    { section: "performance", label: t.performance, hint: t.performanceIntro, target: "rendimiento-tab-general", keywords: "performance rendimiento speed velocidad" },
    { section: "performance", label: t.performanceMax, target: "rendimiento-tab-general", keywords: "maximum max maximo rendimiento" },
    { section: "performance", label: t.performanceBalanced, target: "rendimiento-tab-general", keywords: "balanced equilibrado" },
    { section: "performance", label: t.performanceVisual, target: "rendimiento-tab-general", keywords: "visual visual" },
    { section: "performance", label: t.lightMode, hint: t.lightModeIntro, target: "rendimiento-tab-general", keywords: "ligero light mode modo auto completo gpu integrada dedicada ram cpu pc debil lento sin grafica" },
    { section: "performance", label: t.lightModeLight, target: "rendimiento-tab-general", keywords: "ligero light forzar" },
    { section: "performance", label: t.lightModeFull, target: "rendimiento-tab-general", keywords: "completo full efectos cristal" },
    { section: "look", label: t.animations, target: "animations", keywords: "animations animaciones animacion" },
    { section: "look", label: t.startupAnimation, target: "animations", keywords: "startup inicio animacion" },
    { section: "look", label: t.shutdownAnimation, target: "animations", keywords: "shutdown apagado animacion" },
    { section: "performance", label: t.performanceDisableEffects, target: "rendimiento-tab-general", keywords: "heavy effects pesados desactivar" },
    { section: "performance", label: t.performanceReplacesTitle, hint: t.performanceReplacesHint, target: "rendimiento-tab-reemplaza", keywords: "reemplaza replaces widgets noticias bing copilot chat busqueda search inicio start" },
    { section: "performance", label: t.performanceNovaTitle, hint: t.performanceNovaHint, target: "rendimiento-tab-nova", keywords: "nova recomendado servicios services procesos telemetria telemetry xbox edge mapas fax" },
    { section: "performance", label: es ? "Optimización de RAM (inicio oculto)" : "RAM optimization (hidden startup)", target: "rendimiento-tab-ram", keywords: "ram memoria inicio oculto arranque servicios sql server nvidia container telemetria powertoys lenovo vantage udc google play games solidworks visualize adobe creative cloud onedrive teams google drive docker steam epic office clicktorun apple itunes logitech run runonce tareas programadas startup hidden services buscar searchhost ventana search" },
    { section: "performance", label: "Debloat", target: "rendimiento-tab-debloat", keywords: "debloat bloat apps preinstaladas desinstalar copilot clipchamp solitario candy" },
    { section: "gaming", label: t.navGaming, target: "gaming", keywords: "gaming rendimiento tweaks boost fps juego bear optimizacion" },
    ...([
      ["resumen", "Resumen", "Overview", "resumen overview analisis perfil recomendado apagar gaming"],
      ["optimizar", "Optimizar", "Optimize", "optimizar optimize tweaks perfiles presets candados"],
      ["juegos", "Juegos", "Games", "juegos games biblioteca game boost"],
      ["fps", "FPS", "FPS", "fps medidor frame time overlay etw"],
      ["mira", "Mira", "Crosshair", "mira crosshair reticle overlay"],
      ["red", "Red", "Network", "red network dns ping adaptadores dscp"],
      ["limpieza", "Limpieza", "Cleanup", "limpieza cleaner cleanup temporales cache papelera"],
      ["memoria", "Memoria", "Memory", "memoria memory ram standby purgar"],
      ["inicio", "Inicio", "Startup", "inicio startup arranque programas"],
      ["procesos", "Procesos", "Processes", "procesos processes cpu ram terminar"],
      ["mipc", "Mi PC", "My PC", "mi pc my pc hardware sistema cpu gpu discos bateria"],
      ["restaurar", "Restaurar", "Restore", "restaurar restore historial punto restauracion deshacer"],
      ["ajustes", "Ajustes", "Settings", "ajustes settings atajos gaming recordar pestana"],
    ] as const).map(([id, esLabel, enLabel, keywords]) => ({
      section: "gaming" as Section,
      label: `${t.navGaming} · ${resolveLanguage(config.general.language, navigator.language) === "es" ? esLabel : enLabel}`,
      target: `gaming-tab-${id}`,
      keywords: `gaming bear ${keywords}`,
    })),
    { section: "plugins", label: t.pluginsAdd, hint: t.pluginsFtHint, target: "plugins-add", keywords: "plugins github repository repositorio aplicacion extension" },
    { section: "plugins", label: t.pluginsMine, target: "plugins-list", keywords: "plugins installed instalados" },
    { section: "general", label: t.language, target: "general", keywords: "language idioma idiomas" },
    { section: "general", label: t.autostart, target: "general", keywords: "autostart inicio windows" },
    { section: "bar", label: t.replaceTaskbar, target: "bar-position", keywords: "taskbar barra tareas windows" },
    { section: "bar", label: t.reserveSpace, target: "bar-position", keywords: "reserve reserve space area trabajo" },
    { section: "sound", label: t.audio, target: "audio", keywords: "audio sound sonido volumen brillo" },
    { section: "sound", label: t.maxVolume, target: "audio", keywords: "volume volumen max" },
    { section: "sound", label: t.audioStep, target: "audio", keywords: "audio step paso volumen" },
    { section: "sound", label: t.brightnessStep, target: "audio", keywords: "brightness step paso brillo" },
    { section: "wallpaper", label: t.wallpaperDir, hint: t.wallpaperDirHint, target: "wallpaper-dir", keywords: "wallpaper folder carpeta fondos" },
    { section: "wallpaper", label: t.wallpaperAnimated, hint: t.wallpaperAnimatedHint, target: "wallpaper-animated", keywords: "live animated video gif mp4 animado vivo fondo" },
    { section: "shortcuts", label: t.launcher, target: "shortcut-main", keywords: "hotkey shortcut atajo tecla windows super launcher lanzador" },
    { section: "shortcuts", label: t.session, target: "shortcut-main", keywords: "hotkey shortcut atajo sesion session" },
    ...Object.entries(t.commandNames as Record<string, string>).map(([id, label]) => ({
      section: "shortcuts" as Section, label, target: "shortcut-commands", keywords: `shortcut hotkey command atajo tecla comando ${id}`,
    })),
    { section: "general", label: t.updates, target: "updates", keywords: "updates update actualizaciones actualizar" },
    { section: "general", label: t.checkUpdates, target: "updates", keywords: "check updates buscar actualizaciones" },
    { section: "general", label: t.autoUpdate, target: "updates", keywords: "auto update actualizar automatico" },
    { section: "general", label: t.reset, target: "reset", keywords: "reset restore restablecer restaurar" },
    { section: "general", label: t.configBackupTitle, hint: t.configBackupHint, target: "config-backup", keywords: "exportar importar configuracion backup respaldo copia json guardar cargar" },
    { section: "general", label: t.configExport, target: "config-backup", keywords: "exportar export configuracion" },
    { section: "general", label: t.configImport, target: "config-backup", keywords: "importar import configuracion respaldo" },
    { section: "bar", label: t.windowPreview, hint: t.windowPreviewHint, target: "bar-workspaces", keywords: "preview vista previa miniatura thumbnail texto ventanas abiertas" },
    { section: "bar", label: t.hideInFullscreen, hint: t.hideInFullscreenHint, target: "bar-workspaces", keywords: "fullscreen pantalla completa video marco barra ocultar hide frame bar monitor" },
    { section: "pluginsft", label: t.pluginsFtTitle, hint: t.pluginsFtHint, target: "pluginsft", keywords: "plugins novanner tonyMorony widgets web pagina" },
    { section: "desinstalar", label: t.navUninstall, target: "desinstalar", keywords: "desinstalar uninstall quitar programas aplicaciones borrar remove programs" },
    { section: "about", label: t.navAbout, target: "about", keywords: "about version github repository" },
    { section: "general", label: t.checkNow, target: "updates", keywords: "check now buscar actualizacion" },
    { section: "about", label: t.repository, target: "about", keywords: "github repository repositorio" },
    ...Object.entries(t.entryNames as Record<string, string>).map(([id, label]) => ({
      section: "bar" as Section, label, target: "bar-elements", keywords: `bar item ${id}`,
    })),
    ...Object.entries(t.statusNames as Record<string, string>).map(([id, label]) => ({
      section: "bar" as Section, label, target: "bar-status", keywords: `status ${id}`,
    })),
    // 0.7.7: menú contextual configurable, buscable entrada a entrada.
    { section: "desktop", label: t.contextMenu, hint: t.contextMenuHint, target: "menu-contextual", keywords: "menu contextual clic derecho right click entradas ocultar mostrar context" },
    ...MENU_GROUPS.flatMap((group) => [
      {
        section: "desktop" as Section,
        label: `${t.contextMenu} · ${es ? group.es : group.en}`,
        target: `menu-contextual-${group.id}`,
        keywords: `menu contextual clic derecho right click ${group.id}`,
      },
      ...group.entries.map((entry) => ({
        section: "desktop" as Section,
        label: es ? entry.es : entry.en,
        hint: `${t.contextMenu} · ${es ? group.es : group.en}`,
        target: `menu-contextual-${group.id}`,
        keywords: `menu contextual clic derecho right click ${entry.id} ${entry.es} ${entry.en}`,
      })),
    ]),
    // 0.7.8: las entradas externas (Windows/otras apps) también
    // se buscan, incluidas las apagadas que ya no se inventarían.
    ...externasListadas(menuExternas, new Set(config?.menuOcultas ?? [])).map((entry) => ({
      section: "desktop" as Section,
      label: entry.label,
      hint: `${t.contextMenu} · ${t.contextMenuExternal}`,
      target: "menu-contextual-externas",
      keywords: `menu contextual clic derecho right click windows externa ${entry.id} ${entry.label}`,
    })),
    // 0.7.9: los widgets de plugin de «Añadir widget» también
    // se buscan, incluidos los apagados ya desinstalados.
    ...widgetsPluginListados(
      plugins.map((plugin) => ({ id: plugin.id, nombre: plugin.nombre })),
      new Set(config?.menuOcultas ?? []),
    ).map((entry) => ({
      section: "desktop" as Section,
      label: entry.es,
      hint: `${t.contextMenu} · ${es ? "Añadir widget" : "Add widget"}`,
      target: "menu-contextual-anadir-widget",
      keywords: `menu contextual clic derecho right click anadir widget add plugin ${entry.id} ${entry.es}`,
    })),
    // 0.7.7: las subpestañas también se buscan por su nombre.
    ...([
      ["wallpaper", "galeria", t.tabGallery], ["wallpaper", "animado", t.tabAnimated],
      ["wallpaper", "estilo", t.galleryStyle],
      ["style", "color", t.tabColour], ["style", "cristal", t.liquidGlass],
      ["style", "fuentes", t.fonts], ["style", "escala", t.scale],
      ["look", "marco", t.border], ["look", "neon", t.neonFrame],
      ["look", "animaciones", t.tabAnimations],
      ["desktop", "escritorio", t.desktop], ["desktop", "temas", t.tabThemesClaude],
      ["desktop", "menu", t.contextMenu],
      ["bar", "posicion", t.tabBarPosition], ["bar", "elementos", t.barEntries],
      ["bar", "estado", t.statusIcons], ["bar", "escritorios", t.workspaces],
      ["bar", "reloj", t.tabClockScroll],
      ["panels", "sesion", t.session], ["panels", "panel", t.dashboard],
      ["panels", "musica", t.musicTitle], ["panels", "lanzador", t.launcher],
      ["shortcuts", "principales", t.tabMainShortcuts],
      ["shortcuts", "comandos", t.shortcutsCommands],
    ] as const).map(([sectionId, tabId, label]) => ({
      section: sectionId as Section,
      label: `${sectionLabel(t, sectionId as Section)} · ${label}`,
      target: `${sectionId}-tab-${tabId}`,
      keywords: `subpestana subtab pestana tab ${tabId}`,
    })),
  ];
  const query = normalizeText(search.trim());
  const tokens = query.split(/\s+/).filter(Boolean);
  const matchScore = (entry: SearchEntry) => {
    const label = normalizeText(entry.label);
    if (label === query) return 4;
    if (label.startsWith(query)) return 3;
    if (label.includes(query)) return 2;
    return 1;
  };
  const searchResults = tokens.length === 0 ? [] : searchEntries
    .filter((entry) => tokens.every((token) => normalizeText(
      [entry.label, entry.hint ?? "", entry.keywords ?? "", sectionLabel(t, entry.section)].join(" "),
    ).includes(token)))
    .sort((a, b) => matchScore(b) - matchScore(a))
    .slice(0, 14);

  const claudeStatusLine = claudeCommand && `"statusLine": ${JSON.stringify({ type: "command", command: claudeCommand, padding: 0 })}`;

  // 0.7.7: subpestañas de las secciones largas (SubTabs.tsx); la
  // última abierta se guarda por sección en settingsTabs.
  const subTabs = (sectionId: Section, tabs: SubTab[]) => (
    <SubTabs section={sectionId} tabs={tabs}
      ariaLabel={es ? `Subpestañas de ${sectionLabel(t, sectionId)}` : `${sectionLabel(t, sectionId)} sub-tabs`}
      active={config.settingsTabs?.[sectionId]}
      onSelect={(id) => change({ settingsTabs: { [sectionId]: id } })} />
  );

  const pages: Record<Section, ReactNode> = {
    wallpaper: subTabs("wallpaper", [
      { id: "galeria", label: t.tabGallery, icon: "M4 5h16v14H4z M9 10h.01 M4 19l5-5 4 4 3-3 4 4", content: <>
      <div className="hero">
        <div className="hero-wallpaper" style={wallpaper ? { backgroundImage: `url(${wallpaper})` } : undefined}>
          <div className="hero-frame" />
        </div>
        {palette ? <div className="swatches" aria-label={t.palette}>
          {["primary", "secondary", "tertiary", "primaryContainer", "secondaryContainer", "tertiaryContainer", "surfaceContainerHigh", "error"]
            .map((role) => <span key={role} className="swatch" title={role} style={{ background: palette[role] }} />)}
        </div> : null}
      </div>
      <div id="wallpaper">
        <WallpaperGallery texts={t} animated={liveWallpaper !== ""}
          onApplied={(preview) => {
            setWallpaper(preview);
            // One wallpaper at a time: a picture takes the animated one off.
            if (liveWallpaper) change({ desktop: { liveWallpaper: "" } });
          }}
          onAnimated={(path) => change({ desktop: { liveWallpaper: path } })} />
      </div>
</> },
      { id: "animado", label: t.tabAnimated, icon: "M6 4l14 8-14 8z", content: <>
      <AnimatedWallpaper t={t} config={config} change={change} />
      <WallpaperFolderCard t={t} config={config} change={change} />
</> },
      { id: "estilo", label: t.galleryStyle, icon: "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z", content: <>
      <Card id="wallpaper-gallery" title={t.galleryStyle}>
        <Row label={t.galleryStyle}>
          <Segmented label={t.galleryStyle} value={config.launcher.galleryStyle}
            options={[
              { value: "cinematic", label: t.galleryCinematic },
              { value: "minimal", label: t.galleryMinimal },
              { value: "neon", label: t.galleryNeon },
            ]}
            onChange={(galleryStyle) => change({ launcher: { galleryStyle: galleryStyle as "cinematic" | "minimal" | "neon" } })} />
        </Row>
        <Row label={t.galleryAnimation}>
          <Toggle label={t.galleryAnimation} checked={config.launcher.galleryAnimation}
            onChange={(galleryAnimation) => change({ launcher: { galleryAnimation } })} />
        </Row>
      </Card>
      </> },
    ]),
    style: subTabs("style", [
      { id: "color", label: t.tabColour, icon: "M12 3s6 7 6 11a6 6 0 0 1-12 0c0-4 6-11 6-11z", content: <>
      <Card id="quick-actions" title={t.quickActions}>
        <QuickActions t={t} config={config} change={change} />
      </Card>
      <Card id="theme-colour" title={t.colourSource}>
        <Row label={t.colourSource} hint={t.colourSourceHint} stacked>
          <Segmented label={t.colourSource} value={config.theme.source}
            options={[
              { value: "wallpaper", label: t.sourceWallpaper },
              { value: "accent", label: t.sourceAccent },
              { value: "custom", label: t.sourceCustom },
            ]}
            onChange={(source) => change({ theme: { source } })} />
        </Row>
        <SubRow open={config.theme.source === "custom"} label={t.customColours} hint={t.customColoursHint} stacked>
          <ColourEditor t={t} theme={config.theme} palette={palette} change={change} />
        </SubRow>
        <Row label={t.resetThemeColour}>
          <button type="button" className="tonal-button"
            onClick={() => void defaultConfig().then((d) => change({
              theme: {
                source: d.theme.source, sourceColor: d.theme.sourceColor, variant: d.theme.variant,
                customSecondary: "", customTertiary: "", customSurface: "", customText: "",
              },
            }))}>{t.resetThemeColour}</button>
        </Row>
        <Row label={t.mode}>
          <Segmented label={t.mode} value={config.theme.mode}
            options={[
              { value: "dark", label: t.modeDark },
              { value: "light", label: t.modeLight },
              { value: "system", label: t.modeSystem },
            ]}
            onChange={(mode) => change({ theme: { mode } })} />
        </Row>
        <Row label={t.variant} stacked>
          <div className="chips" role="radiogroup" aria-label={t.variant}>
            {VARIANTS.map((variant, i) => (
              <button key={variant} type="button" role="radio" aria-checked={config.theme.variant === variant}
                className="chip" onClick={() => change({ theme: { variant } })}>
                {(t.variantNames as string[])[i] ?? variant}
              </button>
            ))}
          </div>
        </Row>
      </Card>
</> },
      { id: "cristal", label: t.liquidGlass, icon: "M7 3h10l4 6-9 12L3 9z M3 9h18", content: <>
      <Card id="liquid-glass" title={t.liquidGlass}>
        <Row label={t.liquidGlass} hint={t.liquidGlassHint}>
          <Toggle label={t.liquidGlass} checked={config.theme.liquidGlass ?? false}
            onChange={(liquidGlass) => change({ theme: { liquidGlass } })} />
        </Row>
        <SubRow open={config.theme.liquidGlass ?? false} label={t.glassTint}>
          <Slider label={t.glassTint} unit="%" min={0} max={100} value={Math.round((config.theme.glassTint ?? 0.22) * 100)}
            onChange={(v) => change({ theme: { glassTint: v / 100 } })} />
        </SubRow>
        <SubRow open={config.theme.liquidGlass ?? false} label={t.glassFrame}>
          <Segmented<"soft" | "clear" | "pane"> label={t.glassFrame} value={config.theme.glassFrame ?? "soft"}
            options={[
              { value: "pane", label: t.glassFramePane },
              { value: "clear", label: t.glassFrameClear },
              { value: "soft", label: t.glassFrameSoft },
            ]}
            onChange={(glassFrame) => change({ theme: { glassFrame } })} />
        </SubRow>
        <SubRow open={config.theme.liquidGlass ?? false} label={t.frameTransparency}>
          <Slider label={t.frameTransparency} unit="%" min={0} max={100} value={Math.round((config.theme.frameTransparency ?? 1) * 100)}
            onChange={(v) => change({ theme: { frameTransparency: v / 100 } })} />
        </SubRow>
      </Card>
      <Card id="transparency" title={t.transparency}>
        <Row label={t.transparency} hint={t.transparencyHint}>
          <Toggle label={t.transparency} checked={config.appearance.transparency.enabled}
            onChange={(enabled) => change({ appearance: { transparency: { enabled } } })} />
        </Row>
        <SubRow open={config.appearance.transparency.enabled} label={t.transparencyBase}>
          <Slider label={t.transparencyBase} unit="%" min={20} max={100}
            value={Math.round(config.appearance.transparency.base * 100)}
            onChange={(v) => change({ appearance: { transparency: { base: v / 100 } } })} />
        </SubRow>
        <SubRow open={config.appearance.transparency.enabled} label={t.transparencyLayers}>
          <Slider label={t.transparencyLayers} unit="%" min={10} max={100}
            value={Math.round(config.appearance.transparency.layers * 100)}
            onChange={(v) => change({ appearance: { transparency: { layers: v / 100 } } })} />
        </SubRow>
      </Card>
</> },
      { id: "fuentes", label: t.fonts, icon: "M5 5h14 M12 5v14 M9 19h6", content: <>
      <Card id="fonts" title={t.fonts}>
        <FontRow label={t.fontSans} value={config.appearance.font.family.sans}
          onChange={(sans) => change({ appearance: { font: { family: { sans } } } })} />
        <FontRow label={t.fontMono} value={config.appearance.font.family.mono}
          onChange={(mono) => change({ appearance: { font: { family: { mono } } } })} />
        <Row label={t.googleFonts} stacked>
          <GoogleFonts t={t} onUse={(sans) => change({ appearance: { font: { family: { sans } } } })} />
        </Row>
      </Card>
</> },
      { id: "escala", label: t.scale, icon: "M4 9V4h5 M20 9V4h-5 M4 15v5h5 M20 15v5h-5", content: <>
      <Card id="scale" title={t.scale}>
        {([
          ["rounding", t.scaleRounding],
          ["spacing", t.scaleSpacing],
          ["padding", t.scalePadding],
        ] as const).map(([key, label]) => (
          <Row key={key} label={label}>
            <Slider label={label} unit="%" min={50} max={200} value={Math.round(config.appearance[key].scale * 100)}
              onChange={(v) => change({ appearance: { [key]: { scale: v / 100 } } })} />
          </Row>
        ))}
        <Row label={t.scaleFont}>
          <Slider label={t.scaleFont} unit="%" min={75} max={175} value={Math.round(config.appearance.font.size.scale * 100)}
            onChange={(v) => change({ appearance: { font: { size: { scale: v / 100 } } } })} />
        </Row>
      </Card>
      </> },
    ]),
    look: subTabs("look", [
      { id: "marco", label: t.border, icon: "M4 4h16v16H4z M8 8h8v8H8z", content: <>
      <Card id="border" title={t.border}>
        <Row label={t.borderThickness}>
          <Slider label={t.borderThickness} min={2} max={40} value={config.border.thickness}
            onChange={(thickness) => change({ border: { thickness } })} />
        </Row>
        <Row label={t.borderRounding}>
          <Slider label={t.borderRounding} min={0} max={60} value={config.border.rounding}
            onChange={(rounding) => change({ border: { rounding } })} />
        </Row>
        <Row label={t.borderSmoothing} hint={t.borderSmoothingHint}>
          <Slider label={t.borderSmoothing} min={0} max={60} value={config.border.smoothing}
            onChange={(smoothing) => change({ border: { smoothing } })} />
        </Row>
      </Card>
</> },
      { id: "neon", label: t.neonFrame, icon: "M13 2 4 14h7l-1 8 9-12h-7z", content: <>
      <Card id="neon" title={t.neonFrame}>
        <Row id="neon-toggle" label={t.enabled} hint={t.neonFrameHint}>
          <Toggle label={t.neonFrame} checked={config.appearance.neonFrame ?? true}
            onChange={(neonFrame) => change({ appearance: { neonFrame } })} />
        </Row>
        {(config.appearance.neonFrame ?? true) ? <>
          <Row id="neon-speed" label={t.neonSpeed} hint={t.neonSpeedHint}>
            <Slider label={t.neonSpeed} min={25} max={400} value={Math.round((config.appearance.neonSpeed ?? 1) * 100)}
              format={(v) => `${(v / 100).toFixed(2)}×`}
              onChange={(v) => change({ appearance: { neonSpeed: v / 100 } })} />
          </Row>
          <Row id="neon-width" label={t.neonWidth} hint={t.neonWidthHint}>
            <Slider label={t.neonWidth} unit="%" min={25} max={400} value={Math.round((config.appearance.neonWidth ?? 1) * 100)}
              onChange={(v) => change({ appearance: { neonWidth: v / 100 } })} />
          </Row>
          <Row id="neon-height" label={t.neonHeight} hint={t.neonHeightHint}>
            <Slider label={t.neonHeight} unit="%" min={25} max={400} value={Math.round((config.appearance.neonHeight ?? 1) * 100)}
              onChange={(v) => change({ appearance: { neonHeight: v / 100 } })} />
          </Row>
          <Row id="neon-expand" label={t.neonExpand} hint={t.neonExpandHint}>
            <Slider label={t.neonExpand} unit="%" min={0} max={300} value={Math.round((config.appearance.neonExpand ?? 1) * 100)}
              onChange={(v) => change({ appearance: { neonExpand: v / 100 } })} />
          </Row>
          <Row id="neon-intensity" label={t.neonIntensity} hint={t.neonIntensityHint}>
            <Slider label={t.neonIntensity} unit="%" min={20} max={200} value={Math.round((config.appearance.neonIntensity ?? 1) * 100)}
              onChange={(v) => change({ appearance: { neonIntensity: v / 100 } })} />
          </Row>
        </> : null}
      </Card>
</> },
      { id: "animaciones", label: t.tabAnimations, icon: "M3 12c2-4 4-4 6 0s4 4 6 0 4-4 6 0", content: <>
      <Card id="animations" title={t.animations} hint={t.animationsHint}>
        <Row label={t.animations}>
          <Slider label={t.animations} min={0} max={300} value={Math.round(config.appearance.animScale * 100)}
            format={(v) => (v === 0 ? "—" : `${(v / 100).toFixed(1)}×`)}
            onChange={(v) => change({ appearance: { animScale: v / 100 } })} />
        </Row>
        <Row label={t.startupAnimation} hint={t.startupAnimationHint}>
          <Toggle label={t.startupAnimation} checked={config.appearance.startupAnimation ?? true}
            onChange={(startupAnimation) => change({ appearance: { startupAnimation } })} />
        </Row>
        <Row label={t.shutdownAnimation} hint={t.shutdownAnimationHint}>
          <Toggle label={t.shutdownAnimation} checked={config.appearance.shutdownAnimation ?? true}
            onChange={(shutdownAnimation) => change({ appearance: { shutdownAnimation } })} />
        </Row>
      </Card>
      </> },
    ]),
    desktop: subTabs("desktop", [
      { id: "escritorio", label: t.desktop, icon: "M3 5h18v12H3z M9 21h6 M12 17v4", content: <>
      <Card id="desktop" title={t.desktop}>
        <Row label={t.enabled} hint={t.desktopHint}>
          <Toggle label={t.desktop} checked={config.desktop?.enabled ?? true}
            onChange={(enabled) => change({ desktop: { enabled } })} />
        </Row>
        <SubRow open={config.desktop?.enabled ?? true} label={t.desktopIcons}>
          <Toggle label={t.desktopIcons} checked={config.desktop?.icons ?? true}
            onChange={(icons) => change({ desktop: { icons } })} />
        </SubRow>
        <SubRow open={config.desktop?.enabled ?? true} label={t.iconSize} hint={t.iconSizeHint}>
          <Select<DesktopIconSize> label={t.iconSize}
            value={config.desktop?.iconSize ?? "medium"}
            options={DESKTOP_ICON_SIZES.map((value) => ({
              value,
              label: value === "small" ? t.iconSizeSmall
                : value === "large" ? t.iconSizeLarge
                  : value === "custom" ? t.iconSizeCustom : t.iconSizeMedium,
            }))}
            onChange={(iconSize) => change({ desktop: { iconSize } })} />
        </SubRow>
        <SubRow open={(config.desktop?.enabled ?? true) && config.desktop?.iconSize === "custom"}
          label={t.iconSizeCustom}>
          <Slider label={t.iconSizeCustom} min={16} max={64}
            value={config.desktop?.customIconSize ?? 46}
            onChange={(customIconSize) => change({ desktop: { customIconSize } })} />
        </SubRow>
        <SubRow open={config.desktop?.enabled ?? true} label={t.editDesktop}>
          <button type="button" className="tonal-button" onClick={() => void editDesktop()}>{t.editDesktop}</button>
        </SubRow>
        <SubRow open={config.desktop?.enabled ?? true} label={t.folderStyle}>
          <Segmented<"glass" | "theme" | "windows"> label={t.folderStyle}
            value={!(config.desktop?.themedFolders ?? true) ? "windows" : config.desktop?.glassFolders ?? true ? "glass" : "theme"}
            options={[
              { value: "glass", label: t.folderGlass },
              { value: "theme", label: t.folderTheme },
              { value: "windows", label: t.folderWindows },
            ]}
            onChange={(style) => change({ desktop: { themedFolders: style !== "windows", glassFolders: style === "glass" } })} />
        </SubRow>
        <SubRow open={config.desktop?.enabled ?? true} label={t.desktopWallpaper}>
          <Toggle label={t.desktopWallpaper} checked={config.desktop?.wallpaper ?? true}
            onChange={(wallpaper) => change({ desktop: { wallpaper } })} />
        </SubRow>
        <SubRow open={config.desktop?.enabled ?? true} label={t.desktopSampleScreen}>
          <Toggle label={t.desktopSampleScreen} checked={config.desktop?.sampleScreen ?? true}
            onChange={(sampleScreen) => change({ desktop: { sampleScreen } })} />
        </SubRow>
        <SubRow open={config.desktop?.enabled ?? true} label={t.hoverEffect}>
          <Select label={t.hoverEffect} value={config.desktop?.hoverEffect ?? "lift"}
            options={HOVER_EFFECTS.map((value) => ({ value, label: hoverLabel(t, value) }))}
            onChange={(hoverEffect) => change({ desktop: { hoverEffect } })} />
        </SubRow>
      </Card>
</> },
      { id: "temas", label: t.tabThemesClaude, icon: "M12 3l9 5-9 5-9-5z M3 13l9 5 9-5", content: <>
      {(config.desktop?.enabled ?? true) && (
        <Card id="desktop-themes" title={t.desktopThemes}>
          <Row label={t.desktopThemes} hint={t.desktopThemesHint} stacked>
            <DesktopThemes t={t} config={config} change={change} />
          </Row>
        </Card>
      )}
      <Card id="claude-quota" title={t.claudeQuota}>
        <Row label={t.claudeQuota} hint={t.claudeQuotaHint} stacked>
          <div className="code-copy">
            <input className="text-input" readOnly value={claudeStatusLine} aria-label={t.claudeQuota} spellCheck={false} />
            <button type="button" className="tonal-button" disabled={!claudeCommand}
              onClick={() => { navigator.clipboard.writeText(claudeStatusLine).catch((e) => setError(String(e))); }}>
              {t.copy}
            </button>
          </div>
        </Row>
        <Row label={t.claudeQuotaChain} stacked>
          <div className="code-copy">
            <input className="text-input" readOnly value={claudeCommand && `${claudeCommand} --tee | `} aria-label={t.claudeQuotaChain} spellCheck={false} />
          </div>
        </Row>
      </Card>
      </> },
      { id: "menu", label: t.contextMenu, icon: "M8 6h13 M8 12h13 M8 18h13 M3.5 6h.01 M3.5 12h.01 M3.5 18h.01", content: <>
      <MenuContextualCard t={t} es={es} ocultas={config.menuOcultas} externas={menuExternas}
        widgetsPlugin={plugins.map((plugin) => ({ id: plugin.id, nombre: plugin.nombre }))}
        onChange={(menuOcultas) => change({ menuOcultas })} />
      </> },
    ]),
    bar: subTabs("bar", [
      { id: "posicion", label: t.tabBarPosition, icon: "M12 3v18 M3 12h18 M8 7l4-4 4 4 M8 17l4 4 4-4 M7 8l-4 4 4 4 M17 8l4 4-4 4", content: <>
      <Card id="bar-position">
        <Row label={t.barPersistent} hint={t.barPersistentHint}>
          <Toggle label={t.barPersistent} checked={config.bar.persistent}
            onChange={(persistent) => change({ bar: { persistent } })} />
        </Row>
        <SubRow open={!config.bar.persistent} label={t.showOnHover}>
          <Toggle label={t.showOnHover} checked={config.bar.showOnHover}
            onChange={(showOnHover) => change({ bar: { showOnHover } })} />
        </SubRow>
        <Row label={t.barSide}>
          <Segmented label={t.barSide} value={config.bar.side}
            options={[
              { value: "left", label: t.barSideLeft },
              { value: "right", label: t.barSideRight },
              { value: "top", label: t.barSideTop },
              { value: "bottom", label: t.barSideBottom },
            ]}
            onChange={(side) => change({ bar: { side } })} />
        </Row>
        <Row label={t.barSize}>
          <Slider label={t.barSize} unit="%" min={70} max={150}
            value={Math.round((config.bar.scale ?? 1) * 100)}
            onChange={(v) => change({ bar: { scale: v / 100 } })} />
        </Row>
        <Row label={t.barCentered} hint={t.barCenteredHint}>
          <Toggle label={t.barCentered} checked={config.bar.centered ?? false}
            onChange={(centered) => change({ bar: { centered } })} />
        </Row>
        <Row label={t.barIconSize} hint={t.barIconSizeHint}>
          <Segmented<DesktopIconSize> label={t.barIconSize} value={config.bar.iconSize ?? "medium"}
            options={[
              { value: "small", label: t.iconSizeSmall },
              { value: "medium", label: t.iconSizeMedium },
              { value: "large", label: t.iconSizeLarge },
              { value: "custom", label: t.iconSizeCustom },
            ]}
            onChange={(iconSize) => {
              // Adjusting by hand starts from the size there was.
              const from = config.bar.iconSize ?? "medium";
              change({ bar: iconSize === "custom" && from !== "custom"
                ? { iconSize, customIconSize: BAR_ICON_STEPS[from] } : { iconSize } });
            }} />
        </Row>
        <SubRow open={config.bar.iconSize === "custom"} label={t.iconSizeCustom}>
          <Slider label={t.barIconSize} min={20} max={100} value={config.bar.customIconSize ?? 50} format={String}
            onChange={(customIconSize) => change({ bar: { customIconSize } })} />
        </SubRow>
        <Row label={t.replaceTaskbar} hint={t.replaceTaskbarHint}>
          <Toggle label={t.replaceTaskbar} checked={config.general.replaceTaskbar}
            onChange={(replaceTaskbar) => change({ general: { replaceTaskbar } })} />
        </Row>
        <Row label={t.reserveSpace} hint={t.reserveSpaceHint}>
          <Toggle label={t.reserveSpace} checked={config.general.reserveSpace}
            onChange={(reserveSpace) => change({ general: { reserveSpace } })} />
        </Row>
      </Card>
</> },
      { id: "elementos", label: t.barEntries, icon: "M4 4h7v7H4z M13 4h7v7h-7z M4 13h7v7H4z M13 13h7v7h-7z", content: <>
      <Card id="bar-elements" title={t.barEntries}>
        {config.bar.entries.some((e) => e.id === "workspaces") && config.bar.entries.some((e) => e.id === "activeWindow") ? (
          <Row label={t.swapAppsName} hint={t.swapAppsNameHint}>
            <button type="button" className="tonal-button" onClick={() => {
              const entries = [...config.bar.entries];
              const apps = entries.findIndex((e) => e.id === "workspaces");
              const name = entries.findIndex((e) => e.id === "activeWindow");
              [entries[apps], entries[name]] = [entries[name], entries[apps]];
              change({ bar: { entries } });
            }}>{t.swapAppsNameButton}</button>
          </Row>
        ) : null}
        <ListEditor items={config.bar.entries} names={entryNames} upLabel={t.moveUp} downLabel={t.moveDown}
          onChange={(entries) => change({ bar: { entries } })} />
      </Card>
      <Card id="bar-logo" title={t.barLogo}>
        <div className="logo-picker">
          {config.bar.logo && customLogo ? (
            <img className="logo-preview" src={customLogo} alt=""
              style={{ borderRadius: `${logoRounding / 2}%`, objectFit: logoFit }} />
          ) : <img className="logo-preview brand-logo" src={novannerLogo} alt="" />}
          <div className="logo-text">
            <span className="row-label">{config.bar.logo ? t.logoCustom : t.logoDefault}</span>
            <span className={config.bar.logo ? "row-hint logo-path" : "row-hint"} title={config.bar.logo || undefined}>
              {config.bar.logo ? config.bar.logo.split(/[\\/]/).pop() : t.barLogoHint}
            </span>
          </div>
          <div className="logo-actions">
            {config.bar.logo ? (
              <button type="button" className="text-link" onClick={() => change({ bar: { logo: "" } })}>{t.logoReset}</button>
            ) : null}
            <button type="button" className="tonal-button"
              onClick={() => { pickLogo(t.logoImages).then((path) => { if (path) change({ bar: { logo: path } }); }).catch(() => {}); }}>
              {t.logoChoose}
            </button>
          </div>
        </div>
        {config.bar.logo ? (
          <>
            <Row label={t.logoFit} hint={t.logoFitHint}>
              <Segmented<LogoFit> label={t.logoFit} value={logoFit}
                options={[{ value: "contain", label: t.logoFitContain }, { value: "cover", label: t.logoFitCover }]}
                onChange={(next) => change({ bar: { logoFit: next } })} />
            </Row>
            <Row label={t.logoShape}>
              <Segmented label={t.logoShape} value={String(logoRounding)}
                options={[
                  { value: "0", label: t.logoShapeSquare },
                  { value: "30", label: t.logoShapeRounded },
                  { value: "100", label: t.logoShapeCircle },
                ]}
                onChange={(next) => change({ bar: { logoRounding: Number(next) } })} />
            </Row>
            <Row label={t.logoRounding}>
              <Slider label={t.logoRounding} min={0} max={100} unit="%" value={logoRounding}
                onChange={(next) => change({ bar: { logoRounding: next } })} />
            </Row>
          </>
        ) : null}
      </Card>
</> },
      { id: "estado", label: t.statusIcons, icon: "M2 9c6-5 14-5 20 0 M5.5 12.5c4-3 9-3 13 0 M9 16c2-1.5 4-1.5 6 0 M12 19.5h.01", content: <>
      <Card id="bar-status" title={t.statusIcons}>
        <Row label={t.keyboardLanguage} hint={t.keyboardLanguageHint}>
          <Toggle label={t.keyboardLanguage}
            checked={config.bar.statusIcons.some((e) => e.id === "kbLayout" && e.enabled)}
            onChange={(enabled) => change({ bar: {
              statusIcons: config.bar.statusIcons.map((e) => e.id === "kbLayout" ? { ...e, enabled } : e),
            } })} />
        </Row>
        <ListEditor items={config.bar.statusIcons} names={statusNames} upLabel={t.moveUp} downLabel={t.moveDown}
          onChange={(statusIcons) => change({ bar: { statusIcons } })} />
      </Card>
</> },
      { id: "escritorios", label: t.workspaces, icon: "M3 6h13v13H3z M8 6V3h13v13h-2", content: <>
      <Card id="bar-workspaces" title={t.workspaces}>
        <Row label={t.workspacesShowWindows}>
          <Toggle label={t.workspacesShowWindows} checked={config.bar.workspaces.showWindows}
            onChange={(showWindows) => change({ bar: { workspaces: { showWindows } } })} />
        </Row>
        <SubRow open={config.bar.workspaces.showWindows} label={t.workspacesApps}>
          <Stepper label={t.workspacesApps} min={1} max={20} value={config.bar.workspaces.maxWindowIcons}
            onChange={(maxWindowIcons) => change({ bar: { workspaces: { maxWindowIcons } } })} />
        </SubRow>
        <Row label={t.windowPreview} hint={t.windowPreviewHint} stacked>
          <Segmented label={t.windowPreview} value={config.bar.windowPreview ?? "ambas"}
            options={[
              { value: "ambas", label: t.windowPreviewBoth },
              { value: "texto", label: t.windowPreviewText },
              { value: "miniatura", label: t.windowPreviewThumb },
            ]}
            onChange={(windowPreview) => change({ bar: { windowPreview } })} />
        </Row>
        <Row label={t.hideInFullscreen} hint={t.hideInFullscreenHint}>
          <Toggle label={t.hideInFullscreen} checked={config.bar.hideInFullscreen ?? true}
            onChange={(hideInFullscreen) => change({ bar: { hideInFullscreen } })} />
        </Row>
        <SubRow open={config.bar.workspaces.showWindows} label={t.workspacesPerMonitor}>
          <Toggle label={t.workspacesPerMonitor} checked={config.bar.workspaces.perMonitor}
            onChange={(perMonitor) => change({ bar: { workspaces: { perMonitor } } })} />
        </SubRow>
      </Card>
</> },
      { id: "reloj", label: t.tabClockScroll, icon: "M12 21a9 9 0 1 1 0-18 9 9 0 0 1 0 18z M12 7v5l3 2", content: <>
      <Card id="bar-clock" title={t.clock}>
        <Row label={t.clockIcon}>
          <Toggle label={t.clockIcon} checked={config.bar.clock.showIcon}
            onChange={(showIcon) => change({ bar: { clock: { showIcon } } })} />
        </Row>
        <Row label={t.clockDate}>
          <Toggle label={t.clockDate} checked={config.bar.clock.showDate}
            onChange={(showDate) => change({ bar: { clock: { showDate } } })} />
        </Row>
        <Row label={t.clockSeconds}>
          <Toggle label={t.clockSeconds} checked={config.bar.clock.showSeconds}
            onChange={(showSeconds) => change({ bar: { clock: { showSeconds } } })} />
        </Row>
        <Row label={t.clock12}>
          <Toggle label={t.clock12} checked={config.services.useTwelveHourClock}
            onChange={(useTwelveHourClock) => change({ services: { useTwelveHourClock } })} />
        </Row>
      </Card>
      <Card id="bar-scroll" title={t.scroll}>
        <Row label={t.scrollWorkspaces}>
          <Toggle label={t.scrollWorkspaces} checked={config.bar.scrollActions.workspaces}
            onChange={(workspaces) => change({ bar: { scrollActions: { workspaces } } })} />
        </Row>
        <Row label={t.scrollVolume}>
          <Toggle label={t.scrollVolume} checked={config.bar.scrollActions.volume}
            onChange={(volume) => change({ bar: { scrollActions: { volume } } })} />
        </Row>
        <Row label={t.scrollBrightness}>
          <Toggle label={t.scrollBrightness} checked={config.bar.scrollActions.brightness}
            onChange={(brightness) => change({ bar: { scrollActions: { brightness } } })} />
        </Row>
      </Card>
      </> },
    ]),
    panels: subTabs("panels", [
      { id: "sesion", label: t.session, icon: "M12 3v8 M6.3 6.5a8 8 0 1 0 11.4 0", content: <>
      <Card id="session" title={t.session}>
        <Row label={t.enabled} hint={t.sessionHint}>
          <Toggle label={t.session} checked={config.session.enabled}
            onChange={(enabled) => change({ session: { enabled } })} />
        </Row>
      </Card>
</> },
      { id: "panel", label: t.dashboard, icon: "M4 4h16v16H4z M4 10h16 M10 10v10", content: <>
      <Card id="dashboard" title={t.dashboard}>
        <Row label={t.enabled} hint={t.dashboardHint}>
          <Toggle label={t.dashboard} checked={config.dashboard.enabled}
            onChange={(enabled) => change({ dashboard: { enabled } })} />
        </Row>
        <DashboardMascotSource value={config.dashboard.mascot ?? ""}
          label={t.dashboardMascot} hint={t.dashboardMascotHint} browse={t.dashboardMascotBrowse}
          reset={t.dashboardMascotReset} onSave={(mascot) => change({ dashboard: { mascot } })} />
        <SubRow open={config.dashboard.enabled} label={t.showOnHover}>
          <Toggle label={t.showOnHover} checked={config.dashboard.showOnHover}
            onChange={(showOnHover) => change({ dashboard: { showOnHover } })} />
        </SubRow>
        <SubRow open={config.dashboard.enabled} label={t.dashboardSize}>
          <Slider label={t.dashboardSize} unit="%" min={70} max={150}
            value={Math.round((config.dashboard.scale ?? 1) * 100)}
            onChange={(v) => change({ dashboard: { scale: v / 100 } })} />
        </SubRow>
        <Row label={t.side}>
          <Segmented label={t.side} value={config.dashboard.side}
            options={[
              { value: "top", label: t.barSideTop },
              { value: "bottom", label: t.barSideBottom },
              { value: "left", label: t.barSideLeft },
              { value: "right", label: t.barSideRight },
            ]}
            onChange={(side) => change({ dashboard: { side } })} />
        </Row>
        <Row label={t.performanceLayout} hint={t.performanceLayoutHint}>
          <Select label={t.performanceLayout} value={config.dashboard.performanceStyle ?? "rings"}
            options={[
              { value: "rings", label: t.performanceOrbit },
              { value: "tiles", label: t.performanceTiles },
              { value: "caelestia", label: t.performanceCaelestia },
            ]}
            onChange={(performanceStyle) => change({ dashboard: { performanceStyle: performanceStyle as "rings" | "tiles" | "caelestia" } })} />
        </Row>
      </Card>
      <PanelTarjetas es={es} cards={config.dashboard.cards} hiddenCards={config.dashboard.hiddenCards}
        upLabel={t.moveUp} downLabel={t.moveDown}
        onChange={(next) => change({ dashboard: next })} />
</> },
      { id: "musica", label: t.musicTitle, icon: "M9 18V5l12-2v13 M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0z M21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z", content: <>
      <Card id="music" title={t.musicTitle}>
        <Row label={t.lyricsIsland} hint={t.lyricsIslandHint}>
          <Toggle label={t.lyricsIsland} checked={config.dashboard.lyrics ?? false}
            onChange={(lyrics) => change({ dashboard: { lyrics } })} />
        </Row>
        <SubRow open={config.dashboard.lyrics ?? false} label={t.lyricsAnimation}>
          <Select label={t.lyricsAnimation} value={config.dashboard.lyricsAnimation ?? "sweep"}
            options={LYRICS_ANIMATIONS.map((value) => ({ value, label: lyricsAnimationLabel(t, value) }))}
            onChange={(lyricsAnimation) => change({ dashboard: { lyricsAnimation } })} />
        </SubRow>
        <Row label={t.mediaStyle}>
          <Select label={t.mediaStyle} value={config.dashboard.mediaStyle ?? "front"}
            options={[
              { value: "front", label: t.mediaFront },
              { value: "classic", label: t.mediaClassic },
            ]}
            onChange={(mediaStyle) => change({ dashboard: { mediaStyle: mediaStyle as "front" | "classic" } })} />
        </Row>
      </Card>
</> },
      { id: "lanzador", label: t.launcher, icon: "M4 4h4v4H4z M10 4h4v4h-4z M16 4h4v4h-4z M4 10h4v4H4z M10 10h4v4h-4z M16 10h4v4h-4z M4 16h4v4H4z M10 16h4v4h-4z M16 16h4v4h-4z", content: <>
      <Card id="launcher" title={t.launcher}>
        <Row label={t.enabled} hint={t.launcherHint}>
          <Toggle label={t.launcher} checked={config.launcher.enabled}
            onChange={(enabled) => change({ launcher: { enabled } })} />
        </Row>
        <Row label={t.side}>
          <Segmented label={t.side} value={config.launcher.side}
            options={[
              { value: "bottom", label: t.barSideBottom },
              { value: "top", label: t.barSideTop },
              { value: "left", label: t.barSideLeft },
              { value: "right", label: t.barSideRight },
            ]}
            onChange={(side) => change({ launcher: { side } })} />
        </Row>
        <Row label={t.calculator}>
          <Toggle label={t.calculator} checked={config.launcher.enableCalculator}
            onChange={(enableCalculator) => change({ launcher: { enableCalculator } })} />
        </Row>
      </Card>
      </> },
    ]),
    sound: <>
      <Card id="osd" title={t.osd}>
        <Row label={t.enabled} hint={t.osdHint}>
          <Toggle label={t.osd} checked={config.osd.enabled}
            onChange={(enabled) => change({ osd: { enabled } })} />
        </Row>
        <Row label={t.hideDelay}>
          <Stepper label={t.hideDelay} min={500} max={8000} step={500} value={config.osd.hideDelay}
            format={(v) => `${(v / 1000).toFixed(1)} s`} onChange={(hideDelay) => change({ osd: { hideDelay } })} />
        </Row>
        <Row label={t.brightness}>
          <Toggle label={t.brightness} checked={config.osd.enableBrightness}
            onChange={(enableBrightness) => change({ osd: { enableBrightness } })} />
        </Row>
        <Row label={t.mixer} hint={t.mixerHint}>
          <Toggle label={t.mixer} checked={config.osd.enableMixer ?? true}
            onChange={(enableMixer) => change({ osd: { enableMixer } })} />
        </Row>
        <Row label={t.osdPosition} hint={t.osdPositionHint}>
          <Segmented<"top" | "center" | "bottom"> label={t.osdPosition} value={config.osd.position ?? "center"}
            options={[
              { value: "top", label: t.osdTop },
              { value: "center", label: t.osdCenter },
              { value: "bottom", label: t.osdBottom },
            ]}
            onChange={(position) => change({ osd: { position } })} />
        </Row>
      </Card>
      <Card id="audio" title={t.audio}>
        <Row label={t.maxVolume}>
          <Slider label={t.maxVolume} unit="%" min={10} max={100} value={Math.round(config.services.maxVolume * 100)}
            onChange={(v) => change({ services: { maxVolume: v / 100 } })} />
        </Row>
        <Row label={t.audioStep}>
          <Stepper label={t.audioStep} min={1} max={20} value={Math.round(config.services.audioIncrement * 100)}
            format={(v) => `${v} %`} onChange={(v) => change({ services: { audioIncrement: v / 100 } })} />
        </Row>
        <Row label={t.brightnessStep}>
          <Stepper label={t.brightnessStep} min={1} max={25} value={Math.round(config.services.brightnessIncrement * 100)}
            format={(v) => `${v} %`} onChange={(v) => change({ services: { brightnessIncrement: v / 100 } })} />
        </Row>
      </Card>
    </>,
    shortcuts: subTabs("shortcuts", [
      { id: "principales", label: t.tabMainShortcuts, icon: "M3 6h18v12H3z M7 10h.01 M11 10h.01 M15 10h.01 M7 14h10", content: <>
      <Card id="shortcut-main" title={t.navShortcuts}>
        <Row label={t.launcher}>
          <Select label={t.launcher} value={config.launcher.hotkey}
            options={withCurrent(HOTKEYS, config.launcher.hotkey).map((value) => ({ value, label: hotkeyLabel(value) }))}
            onChange={(hotkey) => change({ launcher: { hotkey } })} />
        </Row>
        <Row label={t.session}>
          <Select label={t.session} value={config.session.hotkey}
            options={withCurrent(["ctrl+alt+end", "ctrl+alt+home", "none"], config.session.hotkey).map((value) => ({ value, label: hotkeyLabel(value) }))}
            onChange={(hotkey) => change({ session: { hotkey } })} />
        </Row>
      </Card>
</> },
      { id: "comandos", label: t.shortcutsCommands, icon: "M4 5h16v14H4z M7 9l3 3-3 3 M12 15h5", content: <>
      <CommandShortcuts t={t} config={config} change={change} />
      </> },
    ]),
    performance: <RendimientoPage t={t}
      es={resolveLanguage(config.general.language, navigator.language) === "es"}
      lastTab={config.rendimientoLastTab}
      onTab={(id) => change({ rendimientoLastTab: id })}
      general={<>
      <Card id="light-mode" title={t.lightMode} hint={t.lightModeIntro}>
        <div className="performance-choices">
          <VisualChoices label={t.lightMode} hideLabel value={config.appearance.lightMode ?? "auto"}
            columns={3}
            options={[
              { value: "auto", label: t.lightModeAuto, preview: <Glyph name="speed" size={22} /> },
              { value: "ligero", label: t.lightModeLight, preview: <Glyph name="bolt" size={22} /> },
              { value: "completo", label: t.lightModeFull, preview: <Glyph name="sparkles" size={22} /> },
            ]}
            onChange={(lightMode) => change({ appearance: { lightMode } })} />
          <p className="card-note">{t.lightModeHint}</p>
          <p className="card-note">{t.lightModeRestart}</p>
        </div>
      </Card>
      <Card id="performance-profile" title={t.performance} hint={t.performanceIntro}>
        <div className="performance-choices">
          <VisualChoices label={t.performance} hideLabel value={config.appearance.performance ?? "balanced"}
            columns={3}
            options={[
              { value: "max", label: t.performanceMax, preview: <Glyph name="bolt" size={22} /> },
              { value: "balanced", label: t.performanceBalanced, preview: <Glyph name="balance" size={22} /> },
              { value: "visual", label: t.performanceVisual, preview: <Glyph name="sparkles" size={22} /> },
            ]}
            onChange={(performance) => change({ appearance: { performance } })} />
          <p className="card-note">{t.performanceHint}</p>
        </div>
      </Card>
      <Card id="performance-quick" title={t.performanceDisableEffects}>
        <Row label={t.performanceDisableEffects} hint={t.performanceEffectsHint}>
          <button type="button" className="tonal-button" onClick={() => change({
            appearance: {
              neonFrame: false,
              transparency: { enabled: false },
              startupAnimation: false,
              shutdownAnimation: false,
            },
            launcher: { galleryAnimation: false },
          })}>{t.performanceDisableEffects}</button>
        </Row>
      </Card>
      </>} />,
    gaming: <Gaming es={resolveLanguage(config.general.language, navigator.language) === "es"}
      gaming={config.gaming} onGaming={(patch) => change({ gaming: patch })} />,
    general: <>
      <Card id="general">
        <Row label={t.language}>
          <Select label={t.language} value={config.general.language}
            options={[{ value: "system", label: t.languageSystem }, ...LANGUAGE_OPTIONS]}
            onChange={(language) => change({ general: { language } })} />
        </Row>
        <Row label={t.autostart} hint={autostartStatus ? [
          autostartStatus.enabled
            ? (autostartStatus.taskOk && autostartStatus.runOk ? t.autostartOkHint : t.autostartProblemHint)
            : t.autostartOffHint,
          ...(autostartStatus.repaired.length
            ? [`${t.autostartRepaired}: ${autostartStatus.repaired.join("; ")}`]
            : autostartStatus.lastRepair
              ? [`${t.autostartRepaired}: ${autostartStatus.lastRepair}`]
              : []),
        ].join(" ") : undefined}>
          <Toggle label={t.autostart} checked={autostartStatus?.enabled}
            onChange={(enabled) => {
              setAutostart(enabled).then(setAutostartStatus)
                .catch((e) => { setError(String(e)); getAutostartStatus().then(setAutostartStatus).catch(() => {}); });
            }} />
        </Row>
      </Card>
      <Card id="config-backup" title={t.configBackupTitle} hint={t.configBackupHint}>
        <Row label={t.configBackupTitle} stacked>
          <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
            <div style={{ display: "flex", gap: 8 }}>
              <button type="button" className="tonal-button" disabled={configBusy}
                onClick={() => {
                  setConfigBusy(true);
                  exportarConfiguracion().then((ruta) => {
                    if (ruta) setConfigMessage(t.configExportDone.replace("{path}", ruta));
                  }).catch((e) => setConfigMessage(String(e)))
                    .finally(() => setConfigBusy(false));
                }}>{t.configExport}</button>
              <button type="button" className="tonal-button" disabled={configBusy}
                onClick={() => {
                  setConfigBusy(true);
                  validarImportacion().then((resumen) => {
                    if (resumen) setImportando(resumen);
                  }).catch((e) => setConfigMessage(String(e)))
                    .finally(() => setConfigBusy(false));
                }}>{t.configImport}</button>
            </div>
            {configMessage && <span>{configMessage}</span>}
          </div>
        </Row>
      </Card>
      {importando && (
        <NovaDialog danger disabled={configBusy}
          title={t.configImportConfirmTitle}
          cancelLabel={t.configCancel} confirmLabel={t.configImportConfirm}
          onCancel={() => setImportando(null)}
          onConfirm={() => {
            const resumen = importando;
            setConfigBusy(true);
            importarConfiguracion(resumen.ruta).then(async (respaldo) => {
              setImportando(null);
              setConfigMessage(t.configImportDone.replace("{path}", respaldo));
              // La ventana muestra ya la configuración importada.
              setConfigState(await loadConfig().catch(() => config));
            }).catch((e) => {
              setImportando(null);
              setConfigMessage(String(e));
            }).finally(() => setConfigBusy(false));
          }}>
          {t.configImportConfirmBody
            .replace("{version}", importando.versionApp || "?")
            .replace("{date}", importando.exportado || "?")
            .replace("{plugins}", String(importando.plugins))
            .replace("{instancias}", String(importando.instancias))}
        </NovaDialog>
      )}
      <Card id="updates" title={t.updates}>
        <Row label={t.checkUpdates}>
          <Toggle label={t.checkUpdates} checked={config.general.checkUpdates}
            onChange={(checkUpdates) => change({ general: { checkUpdates } })} />
        </Row>
        <SubRow open={config.general.checkUpdates} label={t.autoUpdate}>
          <Toggle label={t.autoUpdate} checked={config.general.autoUpdate}
            onChange={(autoUpdate) => change({ general: { autoUpdate } })} />
        </SubRow>
        <Row label={t.checkNow} hint={checking === "checking" ? t.checking : checking === "current" ? t.upToDate : checking === "failed" ? (checkError ?? t.checkFailed) : undefined}>
          <button type="button" className="tonal-button" disabled={checking === "checking"} onClick={checkForUpdate}>{t.checkNow}</button>
        </Row>
      </Card>
      <div id="reset" className="danger-zone">
        <button type="button" className="text-button" onClick={reset}>{t.reset}</button>
      </div>
    </>,
    pluginsft: <>
      <Card id="pluginsft" title={t.pluginsFtTitle}>
        <Row label={t.pluginsFtTitle} hint={t.pluginsFtHint} stacked>
          <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
            {plugins.length === 0 && <span>{t.pluginsFtNone}</span>}
            {plugins.map((plugin) => {
              const desactivado = (config.pluginsDesactivados ?? []).includes(plugin.id);
              const enEscritorio = (config.desktop?.widgets ?? [])
                .filter((w) => w.kind === "plugin" && w.plugin === plugin.id).length;
              return (
                <div key={plugin.id} style={{ display: "flex", alignItems: "center", gap: 12, opacity: desactivado ? 0.55 : 1 }}>
                  <div style={{ flex: 1 }}>
                    <strong>{plugin.nombre}</strong>
                    {plugin.version && <span> · v{plugin.version}</span>}
                    {plugin.incluido && <span> · {t.pluginsFtBundled}</span>}
                    {plugin.autor && <span> · {plugin.autor}</span>}
                    {enEscritorio > 0 && <span> · {enEscritorio} {t.pluginsFtOnDesktop}</span>}
                    {plugin.descripcion && <div style={{ opacity: 0.75 }}>{plugin.descripcion}</div>}
                  </div>
                  <Toggle label={`${t.pluginsFtEnabled}: ${plugin.nombre}`} checked={!desactivado}
                    onChange={(enabled) => change({ pluginsDesactivados: enabled
                      ? (config.pluginsDesactivados ?? []).filter((id) => id !== plugin.id)
                      : [...(config.pluginsDesactivados ?? []), plugin.id] })} />
                  <button type="button" className="tonal-button" disabled={desactivado} onClick={() => {
                    const widgets = config.desktop?.widgets ?? [];
                    const n = widgets.length;
                    const yaHay = widgets.some((w) => w.kind === "plugin" && w.plugin === plugin.id);
                    change({ desktop: { widgets: [...widgets, {
                      kind: "plugin", style: "web", color: "primary", background: "glass",
                      screen: 0, x: 0.35 + (n % 6) * 0.03, y: 0.25 + (n % 6) * 0.03,
                      width: Math.min(Math.max(plugin.ancho || 360, 200), 1200),
                      height: Math.min(Math.max(plugin.alto || 280, 140), 1200),
                      text: "", parts: [], font: "", tilt: 0, plugin: plugin.id,
                      instancia: yaHay ? `i${Date.now().toString(16)}` : "principal",
                    }] } });
                  }}>{enEscritorio > 0 ? t.pluginsFtAddAnother : t.pluginsFtAdd}</button>
                  <button type="button" className="tonal-button" onClick={() => {
                    void pickPluginFolder().then(async (folder) => {
                      if (!folder) return;
                      try {
                        const target = await exportPluginFt(plugin.id, folder);
                        setPluginMessage(`${t.pluginsFtExported} ${target}`);
                      } catch (e) {
                        setPluginMessage(`${t.pluginsFtError}. ${t.pluginsFtErrorDetail} ${String(e)}`);
                      }
                    });
                  }}>{t.pluginsFtExport}</button>
                  {!plugin.incluido && (
                    <button type="button" className="tonal-button"
                      onClick={() => setPluginQuitando(plugin)}>{t.pluginsFtRemove}</button>
                  )}
                </div>
              );
            })}
            <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              <span style={{ opacity: 0.75 }}>{t.pluginsFtInstallHint}</span>
              <div style={{ display: "flex", gap: 8 }}>
                <button type="button" className="tonal-button" onClick={() => {
                  void pickPluginPackage(t.pluginsFtInstall).then(async (path) => {
                    if (!path) return;
                    try { setPluginPackage(await inspectPluginFt(path)); setPluginMessage(null); }
                    catch (e) { setPluginPackage(null); setPluginMessage(`${t.pluginsFtError}. ${t.pluginsFtErrorDetail} ${String(e)}`); }
                  });
                }}>{t.pluginsFtInstall}</button>
                <button type="button" className="tonal-button" onClick={() => {
                  void pickPluginFolder().then(async (path) => {
                    if (!path) return;
                    try { setPluginPackage(await inspectPluginFt(path)); setPluginMessage(null); }
                    catch (e) { setPluginPackage(null); setPluginMessage(`${t.pluginsFtError}. ${t.pluginsFtErrorDetail} ${String(e)}`); }
                  });
                }}>{t.pluginsFtInstallFolder}</button>
              </div>
              {pluginPackage && (
                <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                  <span><strong>{pluginPackage.nombre}</strong>
                    {pluginPackage.version && <span> · v{pluginPackage.version}</span>}
                    {pluginPackage.autor && <span> · {pluginPackage.autor}</span>}</span>
                  {pluginPackage.descripcion && <span style={{ opacity: 0.75 }}>{pluginPackage.descripcion}</span>}
                  <span>{t.pluginsFtPermissions}: {pluginPackage.permisos.length > 0
                    ? pluginPackage.permisos.join(", ") : t.pluginsFtNoPermissions}</span>
                  {pluginPackage.existe && <span>{t.pluginsFtAlready.replace("{version}", pluginPackage.versionInstalada || "?")}</span>}
                  <div style={{ display: "flex", gap: 8 }}>
                    <button type="button" className="tonal-button" onClick={() => {
                      void installPluginFt(pluginPackage.path).then(async () => {
                        setPluginPackage(null);
                        setPluginMessage(t.pluginsFtInstalled);
                        setPlugins(await listPlugins().catch(() => plugins));
                      }).catch((e) => setPluginMessage(`${t.pluginsFtError}. ${t.pluginsFtErrorDetail} ${String(e)}`));
                    }}>{pluginPackage.existe ? t.pluginsFtUpdate : t.pluginsFtInstallConfirm}</button>
                    <button type="button" className="tonal-button"
                      onClick={() => setPluginPackage(null)}>{t.pluginsFtCancel}</button>
                  </div>
                </div>
              )}
              {pluginMessage && <span>{pluginMessage}</span>}
            </div>
            <div style={{ display: "flex", gap: 8 }}>
              <button type="button" className="tonal-button"
                onClick={() => void openPluginsFolder()}>{t.pluginsFtOpenFolder}</button>
              <button type="button" className="tonal-button"
                onClick={() => listPlugins().then(setPlugins).catch(() => {})}>{t.pluginsFtReload}</button>
            </div>
          </div>
        </Row>
      </Card>
      {pluginQuitando && (
        <NovaDialog danger
          title={t.pluginsFtRemoveConfirmTitle.replace("{name}", pluginQuitando.nombre)}
          cancelLabel={t.pluginsFtCancel} confirmLabel={t.pluginsFtRemove}
          onCancel={() => setPluginQuitando(null)}
          onConfirm={() => {
                  const plugin = pluginQuitando;
                  setPluginQuitando(null);
                  void uninstallPluginFt(plugin.id).then(async () => {
                    // Sus tarjetas salen del escritorio y su marca de
                    // desactivado también: no queda nada huérfano.
                    change({
                      desktop: { widgets: (config.desktop?.widgets ?? [])
                        .filter((w) => !(w.kind === "plugin" && w.plugin === plugin.id)) },
                      pluginsDesactivados: (config.pluginsDesactivados ?? [])
                        .filter((id) => id !== plugin.id),
                    });
                    setPluginMessage(t.pluginsFtRemoved);
                    setPlugins(await listPlugins().catch(() => plugins));
                  }).catch((e) => setPluginMessage(
                    `${t.pluginsFtRemoveError}: ${String(e)}`));
                }}>
          {t.pluginsFtRemoveConfirmBody}
        </NovaDialog>
      )}
    </>,
    plugins: <Plugins t={t} />,
    desinstalar: <Desinstalar t={t} />,
    about: <>
      <Card id="about">
        <div className="about">
          <img className="about-logo brand-logo" src={novannerLogo} alt="" />
          <div>
            <h2 className="about-title">No<span className="brand-v">v</span>anner <span className="about-by">by TonyMorony</span></h2>
            <p className="about-body">{t.aboutBody}</p>
            <p className="about-version">{t.version} {version}</p>
          </div>
        </div>
        <Row label={t.repository}>
          <button type="button" className="tonal-button" onClick={() => void openRepository()}>GitHub</button>
        </Row>
      </Card>
    </>,
  };

  return (
    <div className="app" style={paletteStyle(palette)} data-mode={config.theme.mode}
      data-scheme={isLightPalette(palette) ? "light" : "dark"}>
      <nav className="nav" data-tauri-drag-region>
        <div className="nav-header" data-tauri-drag-region>
          <img className="nav-logo brand-logo" src={novannerLogo} alt="" />
          <span className="nav-titles" data-tauri-drag-region>
            <span className="nav-title">{t.title}</span>
            <span className="nav-subtitle">{t.subtitle}</span>
          </span>
        </div>
        {SECTIONS.map((id) => (
          <button key={id} type="button" className="nav-item" aria-current={section === id ? "page" : undefined}
            onClick={() => { setSection(id); setSearchOpen(false); setSearch(""); setJump(null); }}>
            <NavIcon section={id} />
            <span>{sectionLabel(t, id)}</span>
          </button>
        ))}
        <div className="nav-foot" data-tauri-drag-region>
          <span className="nav-foot-dot" />
          <span>Novanner{version ? ` v${version}` : ""}</span>
        </div>
      </nav>
      <main className="content">
        <header className="content-header" data-tauri-drag-region>
          <div className="header-title" data-tauri-drag-region>
            <span className="header-eyebrow" data-tauri-drag-region>{t.title}</span>
            <h1 data-tauri-drag-region>{sectionLabel(t, section)}</h1>
          </div>
          <div className="header-search" ref={searchWrap}>
            <div className={searchOpen ? "search-box is-open" : "search-box"}>
              <Glyph name="search" size={17} />
              <input
                ref={searchInput}
                value={search}
                placeholder={t.searchPlaceholder}
                aria-label={t.searchPlaceholder}
                spellCheck={false}
                onChange={(event) => { setSearch(event.target.value); setSearchOpen(true); setSearchIndex(0); }}
                onFocus={() => setSearchOpen(true)}
                onKeyDown={(event) => {
                  if (event.key === "Escape") {
                    event.preventDefault();
                    setSearchOpen(false);
                    setSearch("");
                    searchInput.current?.blur();
                  } else if (query && searchResults.length > 0) {
                    if (event.key === "ArrowDown") {
                      event.preventDefault();
                      setSearchIndex((current) => (current + 1) % searchResults.length);
                    } else if (event.key === "ArrowUp") {
                      event.preventDefault();
                      setSearchIndex((current) => (current - 1 + searchResults.length) % searchResults.length);
                    } else if (event.key === "Enter") {
                      event.preventDefault();
                      const result = searchResults[searchIndex] ?? searchResults[0];
                      if (result) jumpTo(result.section, result.target);
                    }
                  }
                }}
              />
              <kbd>Ctrl K</kbd>
            </div>
            {searchOpen ? (
              <div className="search-popover" role="dialog" aria-label={t.searchPlaceholder}
                onMouseDown={(event) => event.preventDefault()}>
                {query === "" ? <>
                  <p className="search-heading">{t.quickActions}</p>
                  <QuickActions t={t} config={config} change={change} />
                  <p className="search-heading">{t.searchSections}</p>
                  <div className="search-sections">
                    {SECTIONS.map((id) => (
                      <button key={id} type="button" className="search-section" onClick={() => jumpTo(id)}>
                        <NavIcon section={id} />
                        <span>{sectionLabel(t, id)}</span>
                      </button>
                    ))}
                  </div>
                </> : searchResults.length ? (
                  <div className="search-results">
                    {searchResults.map((result, index) => (
                      <button key={`${result.section}-${result.label}-${result.target ?? ""}`} type="button"
                        className="search-result" data-active={index === Math.min(searchIndex, searchResults.length - 1)}
                        onMouseEnter={() => setSearchIndex(index)}
                        onClick={() => jumpTo(result.section, result.target)}>
                        <span className="search-result-icon"><NavIcon section={result.section} /></span>
                        <span className="search-result-text">
                          <strong>{result.label}</strong>
                          {result.hint ? <small>{result.hint}</small> : null}
                        </span>
                        <span className="search-result-section">{sectionLabel(t, result.section)}</span>
                      </button>
                    ))}
                  </div>
                ) : <p className="search-empty">{t.searchNoResults}</p>}
              </div>
            ) : null}
          </div>
          <span className="window-buttons">
            <button type="button" aria-label="—" onClick={() => void getCurrentWindow().minimize()}>—</button>
            <button type="button" aria-label="✕" onClick={() => void getCurrentWindow().close()}>✕</button>
          </span>
        </header>
        {update && !updateHidden ? (
          <UpdateBanner t={t} info={update} progress={progress} installing={installing} failed={installFailed}
            onInstall={() => {
              setInstalling(true);
              setInstallFailed(false);
              installUpdate().catch(() => { setInstalling(false); setInstallFailed(true); });
            }}
            onLater={() => setUpdateHidden(true)}
            onNotes={() => { if (update.notes) void openReleaseNotes(update.notes); }} />
        ) : null}
        {error ? <p className="error" role="alert">{error}</p> : null}
        <div className="page" key={section}>{pages[section]}</div>
      </main>
    </div>
  );
}
