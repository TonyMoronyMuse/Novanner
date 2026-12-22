import { lazy, Suspense, useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  performanceAnalyze, performanceBoostState, performanceBoostStop, performanceCleanScan,
  performanceFpsStop, performanceFpsTouch, performanceGameRemove, performanceGamesAdd,
  performanceHelper, performancePanel, performancePing, performanceProcesses,
  performanceRunningApps, performanceSetPref, performanceStatus,
  type Config, type Patch, type PerfAnalysis, type PerfBoostState, type PerfCleanCategory,
  type PerfMemory, type PerfNetwork, type PerfPing, type PerfProcessRow, type PerfProfile,
  type PerfStartupEntry, type PerfStatus, type PerfSystem, type PerfTweak,
} from "./config";
import { Card, ColourInput, Row, Select, Slider, Toggle } from "./controls";

// Editor de mira por capas, cargado solo al abrir la subpestaña Mira.
const CrosshairEditor = lazy(() => import("./crosshair/Editor"));

type GamingConfig = NonNullable<Config["gaming"]>;
const GAMING_DEFAULTS: GamingConfig = {
  fps: {
    enabled: false, corner: "top-left", offsetX: 16, offsetY: 16, size: 20,
    color: "#00BFFF", opacity: 0.95, target: "foreground", hotkey: "ctrl+alt+f",
    showFrameTime: true, showLow1: true,
  },
  crosshair: {
    enabled: false, style: "cross", color: "#00FF66", size: 24, thickness: 2,
    gap: 4, opacity: 0.9, outline: true, offsetX: 0, offsetY: 0,
    fullscreenOnly: true, hotkey: "ctrl+alt+c",
    // Sin design: el editor lo deriva de los campos legacy de arriba
    // (migración) hasta que se edita algo.
    presets: [], activePresetId: "", cycleHotkey: "ctrl+alt+shift+c",
    animation: {
      enabled: false, button: "left", expand: 6, pulse: false, durationMs: 160,
    },
    perGame: [],
  },
  lastTab: "resumen",
  rememberTab: true,
};

/** Subpestañas de Rendimiento/Gaming en el orden del Bear original
 *  (ui/src/main.jsx de Bear Performance), Ajustes al final. Cada una
 *  tiene su propio scroll corto; la barra queda fija arriba. */
export const GAMING_TABS = [
  { id: "resumen", es: "Resumen", en: "Overview", icon: "M4 5h16M4 12h10M4 19h13" },
  { id: "optimizar", es: "Optimizar", en: "Optimize", icon: "M13 2 4 14h6l-1 8 9-12h-6l1-8Z" },
  { id: "juegos", es: "Juegos", en: "Games", icon: "M6 9h12a4 4 0 0 1 4 4.5c0 2-1.6 3.5-3.4 3.5-1.2 0-2-.6-2.8-1.5H8.2C7.4 16.4 6.6 17 5.4 17 3.6 17 2 15.5 2 13.5A4 4 0 0 1 6 9Z" },
  { id: "fps", es: "FPS", en: "FPS", icon: "M4 19V9m5.5 10V5M15 19v-8m5 8V7" },
  { id: "mira", es: "Mira", en: "Crosshair", icon: "M12 3v4m0 10v4M3 12h4m10 0h4M12 12h.01" },
  { id: "red", es: "Red", en: "Network", icon: "M5 12a10 10 0 0 1 14 0M8.5 15.5a5 5 0 0 1 7 0M12 19h.01" },
  { id: "limpieza", es: "Limpieza", en: "Cleanup", icon: "M5 21h14M7 21l1.5-9M17 21l-1.5-9M9 12V5h6v7M12 5V3" },
  { id: "memoria", es: "Memoria", en: "Memory", icon: "M5 8h14v8H5zM8 8V5m4 3V5m4 3V5m-8 11v3m4-3v3m4-3v3" },
  { id: "inicio", es: "Inicio", en: "Startup", icon: "M12 3v8m-5.5-3.5a8 8 0 1 0 11 0" },
  { id: "procesos", es: "Procesos", en: "Processes", icon: "M4 6h16M4 12h16M4 18h10" },
  { id: "mipc", es: "Mi PC", en: "My PC", icon: "M4 5h16v11H4zM9 20h6m-3-4v4" },
  { id: "restaurar", es: "Restaurar", en: "Restore", icon: "M4 10a8 8 0 1 1-1 6M4 4v6h6" },
  { id: "ajustes", es: "Ajustes", en: "Settings", icon: "M5 8h9m4 0h1M5 16h3m4 0h7M16 5v6M10 13v6" },
] as const;
export type GamingTab = typeof GAMING_TABS[number]["id"];

const asList = <T,>(v: T[] | T | null | undefined): T[] =>
  Array.isArray(v) ? v : v ? [v] : [];

/** Rendimiento / Gaming: tweaks, Game Boost, limpieza e historial en
 *  subpestañas como el Bear original. Nada se aplica solo; lo peligroso
 *  lleva candado y confirmación extra. Motor basado en Bear
 *  Performance (Bear Client/Saayk, MIT). */
export function Gaming({ es, gaming, onGaming }: {
  es: boolean;
  gaming?: GamingConfig;
  onGaming: (patch: Patch<GamingConfig>) => void;
}) {
  const overlay: GamingConfig = {
    fps: { ...GAMING_DEFAULTS.fps, ...gaming?.fps },
    crosshair: { ...GAMING_DEFAULTS.crosshair, ...gaming?.crosshair },
    lastTab: gaming?.lastTab ?? "resumen",
    rememberTab: gaming?.rememberTab !== false,
  };
  const rememberTab = overlay.rememberTab;
  const [tab, setTab] = useState<GamingTab>(() =>
    rememberTab && GAMING_TABS.some((t) => t.id === gaming?.lastTab)
      ? (gaming!.lastTab as GamingTab)
      : "resumen");
  const tabRef = useRef(tab);
  tabRef.current = tab;
  const selectTab = (id: GamingTab) => {
    setTab(id);
    if (rememberTab) onGaming({ lastTab: id });
  };
  // Search in Settings can ask for a sub-tab by writing lastTab from
  // outside; follow it even when this page is already mounted.
  const externalTab = gaming?.lastTab;
  useEffect(() => {
    if (externalTab && externalTab !== tabRef.current
      && GAMING_TABS.some((t) => t.id === externalTab)) {
      setTab(externalTab as GamingTab);
    }
  }, [externalTab]);

  const [status, setStatus] = useState<PerfStatus | null>(null);
  // Diálogo propio de Novanner (0.5.3): reemplaza window.confirm, que
  // el WebView anunciaba como «tauri.localhost dice».
  const [dialog, setDialog] = useState<{
    title: string; body: string; confirmLabel: string; danger?: boolean;
    extraLabel?: string;
    resolve: (ok: boolean | "extra") => void;
  } | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [armed, setArmed] = useState<string | null>(null);
  const [restorePointFirst, setRestorePointFirst] = useState(true);
  const [resolver, setResolver] = useState("cloudflare");
  const [processes, setProcesses] = useState<{ pid: number; name: string; path: string | null }[]>([]);
  const [boostPid, setBoostPid] = useState("");
  const [boostExe, setBoostExe] = useState("");
  const [boost, setBoost] = useState<PerfBoostState | null>(null);
  const [boostOpts, setBoostOpts] = useState({
    priority: true, lower_background: true, timer: true, plan: true, standby: false, services: false,
  });
  const [cleanCats, setCleanCats] = useState<PerfCleanCategory[] | null>(null);
  const [cleanSel, setCleanSel] = useState<Record<string, boolean>>({});
  const [cleanResult, setCleanResult] = useState<string | null>(null);
  const [analysis, setAnalysis] = useState<PerfAnalysis | null>(null);
  const [profileExtra, setProfileExtra] = useState<Record<string, Record<string, boolean>>>({});
  const [gamePath, setGamePath] = useState("");
  const [runningApps, setRunningApps] = useState<{ pid: number; name: string; title: string; path: string; listed: boolean }[]>([]);
  const [measurePid, setMeasurePid] = useState("");
  const [measureSecs, setMeasureSecs] = useState(30);
  // Paneles Bear de solo lectura: solo se piden con su subpestaña visible.
  const [memory, setMemory] = useState<PerfMemory | null>(null);
  const [startup, setStartup] = useState<PerfStartupEntry[] | null>(null);
  const [procRows, setProcRows] = useState<PerfProcessRow[] | null>(null);
  const [system, setSystem] = useState<PerfSystem | null>(null);
  const [network, setNetwork] = useState<PerfNetwork | null>(null);
  const [ping, setPing] = useState<PerfPing | null>(null);
  const [pingBusy, setPingBusy] = useState<string | null>(null);
  const [panelError, setPanelError] = useState<Record<string, string>>({});
  const [procQuery, setProcQuery] = useState("");
  const [procSort, setProcSort] = useState<{ key: "cpu" | "memBytes" | "name" | "pid"; dir: 1 | -1 }>(
    { key: "cpu", dir: -1 });

  const L = (esText: string, enText: string) => (es ? esText : enText);
  const askConfirm = (title: string, body: string, confirmLabel?: string, danger = false) =>
    new Promise<boolean>((resolve) => setDialog({
      title, body, danger, resolve: (v) => resolve(v === true),
      confirmLabel: confirmLabel ?? L("Aceptar", "OK"),
    }));
  // Diálogo con tercera salida (0.5.5): p. ej. «Habilitar servicio y
  // crear punto» junto a «Aplicar de todos modos» y Cancelar.
  const askChoice = (title: string, body: string, confirmLabel: string, extraLabel: string) =>
    new Promise<boolean | "extra">((resolve) => setDialog({
      title, body, resolve, confirmLabel, extraLabel,
    }));
  const title = (t: PerfTweak) => (es ? t.es[0] : t.en[0]);
  const desc = (t: PerfTweak) => (es ? t.es[1] : t.en[1]);

  const refresh = useCallback(async () => {
    try {
      const s = await performanceStatus();
      setStatus(s);
      setBoost(s.boost);
    } catch (e) {
      setMessage(String(e));
    }
  }, []);

  const loadPanel = useCallback(async (kind: "memory" | "startup" | "processes" | "system" | "network") => {
    try {
      if (kind === "memory") setMemory(await performancePanel<PerfMemory>("memory"));
      else if (kind === "startup") {
        setStartup((await performancePanel<{ entries: PerfStartupEntry[] }>("startup")).entries);
      } else if (kind === "processes") {
        setProcRows((await performancePanel<{ processes: PerfProcessRow[] }>("processes")).processes);
      } else if (kind === "system") setSystem(await performancePanel<PerfSystem>("system"));
      else setNetwork(await performancePanel<PerfNetwork>("network"));
      setPanelError((prev) => ({ ...prev, [kind]: "" }));
    } catch (e) {
      setPanelError((prev) => ({ ...prev, [kind]: String(e) }));
    }
  }, []);

  useEffect(() => {
    void refresh();
    performanceProcesses().then(setProcesses).catch(() => setProcesses([]));
    // Arrastrar .exe/.lnk/carpeta sobre la ventana los añade (máx. 20),
    // solo en la subpestaña Juegos para no añadir nada a ciegas.
    let unlisten: (() => void) | undefined;
    getCurrentWebview().onDragDropEvent((event) => {
      if (tabRef.current === "juegos"
        && event.payload.type === "drop" && event.payload.paths.length > 0) {
        void addGames(event.payload.paths.slice(0, 20));
      }
    }).then((fn) => { unlisten = fn; }).catch(() => {});
    return () => { unlisten?.(); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [refresh]);

  // Refrescos en vivo SOLO con su subpestaña visible: al salir, paran.
  useEffect(() => {
    if (tab === "resumen" || tab === "juegos") {
      const id = window.setInterval(() => {
        performanceBoostState().then(setBoost).catch(() => {});
      }, 2000);
      return () => window.clearInterval(id);
    }
    if (tab === "memoria") {
      void loadPanel("memory");
      const id = window.setInterval(() => void loadPanel("memory"), 2000);
      return () => window.clearInterval(id);
    }
    if (tab === "procesos") {
      void loadPanel("processes");
      const id = window.setInterval(() => void loadPanel("processes"), 5000);
      return () => window.clearInterval(id);
    }
    if (tab === "inicio") void loadPanel("startup");
    if (tab === "mipc" && !system) void loadPanel("system");
    if (tab === "red" && !network) void loadPanel("network");
    return undefined;
    // system/network: cargar una vez por visita; el botón Actualizar repite.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab, loadPanel]);

  const run = async (request: Record<string, unknown>, done?: (r: Record<string, unknown>) => string) => {
    setBusy(true);
    setMessage(null);
    try {
      const r = await performanceHelper(request);
      setMessage(done ? done(r) : L("Hecho.", "Done."));
      await refresh();
      return r;
    } catch (e) {
      setMessage(String(e));
      await refresh();
      return null;
    } finally {
      setBusy(false);
      setArmed(null);
    }
  };

  // Motivo del rechazo del punto de restauración, en palabras claras.
  const restoreReasonText = (r: Record<string, unknown>): string => {
    switch (String(r.reason ?? "unknown")) {
      case "protection-off":
        return L("La Protección del sistema está desactivada en tu disco C:. Para activarla: busca «Crear un punto de restauración» en Windows → Configurar → Activar protección del sistema.",
          "System Protection is turned off on your C: drive. To turn it on: search Windows for “Create a restore point” → Configure → Turn on system protection.");
      case "frequency": {
        const age = typeof r.lastAgeMinutes === "number" ? Math.round(r.lastAgeMinutes) : null;
        const freqH = typeof r.frequencyMinutes === "number" ? Math.round(r.frequencyMinutes / 60) : 24;
        return L(`Windows solo permite un punto cada ${freqH} h por defecto${age != null ? ` y ya hay uno de hace ${age} min` : " y ya hay uno reciente"}. Ese punto reciente sigue ahí si lo necesitas.`,
          `Windows only allows one point every ${freqH} h by default${age != null ? ` and there is already one from ${age} min ago` : " and there is already a recent one"}. That recent point is still there if you need it.`);
      }
      case "service-disabled":
        return L("El servicio de restauración de Windows está deshabilitado en esta PC, por eso no se puede crear el punto. Con «Habilitar servicio y crear punto» Novanner lo pone en inicio manual, lo arranca, activa la Protección del sistema en C: y crea el punto.",
          "The Windows restore service is disabled on this PC, so the point cannot be created. “Enable service and create point” sets it to manual start, starts it, turns on System Protection on C: and creates the point.");
      case "service":
        return L("El servicio de restauración de Windows (srservice) no respondió.",
          "The Windows restore service (srservice) did not respond.");
      default:
        return L(`Windows rechazó crear el punto de restauración${r.error ? ` (${String(r.error)})` : ""}. No se pudo distinguir el motivo exacto; quedó registrado en novanner.log.`,
          `Windows refused to create the restore point${r.error ? ` (${String(r.error)})` : ""}. The exact reason could not be told apart; it was logged in novanner.log.`);
    }
  };

  // Arreglo expreso del servicio de restauración (0.5.5): confirmación
  // propia que dice qué se cambia; nada automático sin clic.
  const fixRestoreService = async (): Promise<Record<string, unknown> | null> => {
    const ok = await askConfirm(
      L("Habilitar servicio y crear punto", "Enable service and create point"),
      L("Novanner pedirá permiso de administrador (UAC) y hará solo esto:\n\n• Servicios de restauración de Windows (srservice, VSS y swprv): inicio manual y arrancarlos.\n• Activar la Protección del sistema en el disco C:.\n• Crear un punto de restauración ahora.\n\nNo se cambia ningún otro ajuste.",
        "Novanner will ask for admin permission (UAC) and do only this:\n\n• Windows restore services (srservice, VSS and swprv): manual start and start them.\n• Turn on System Protection on drive C:.\n• Create a restore point now.\n\nNo other setting is changed."),
      L("Habilitar y crear punto", "Enable and create point"),
    );
    if (!ok) return null;
    return run({ command: "restore-point-fix" }, (r) => {
      const steps = (r.steps as { name: string; ok: boolean; error?: string }[] | undefined) ?? [];
      const detail = steps.map((st) => `${st.name}: ${st.ok ? "✓" : `✗ ${st.error ?? ""}`}`).join(" · ");
      return r.ok === true
        ? `${L("Servicio habilitado y punto de restauración creado.", "Service enabled and restore point created.")}${detail ? ` (${detail})` : ""}`
        : `${L("El punto no se creó", "The point was not created")}: ${restoreReasonText(r)}${detail ? ` (${detail})` : ""}`;
    });
  };

  // Devuelve si se sigue y la nota del punto de restauración, para que
  // el mensaje final la incluya (antes se perdía al aplicar).
  const maybeRestorePoint = async (): Promise<{ proceed: boolean; note: string }> => {
    if (!restorePointFirst) return { proceed: true, note: L("Sin punto de restauración (desactivado en Ajustes de Gaming).", "No restore point (turned off in Gaming settings).") };
    const r = await performanceHelper({ command: "restore-point" })
      .catch((e) => ({ ok: false, reason: "unknown", message: String(e) } as Record<string, unknown>));
    if (r.ok === true) {
      return { proceed: true, note: L("Punto de restauración creado.", "Restore point created.") };
    }
    // Motivo real detectado por el helper (0.5.3): protección apagada,
    // límite de frecuencia, servicio o desconocido — sin inventar.
    const reasonText = restoreReasonText(r);
    const body = `${reasonText}\n\n${L("¿Aplicar de todos modos sin punto de restauración? El historial de Novanner se guarda igual, antes de escribir, y puedes restaurar desde Restaurar.", "Apply anyway without a restore point? Novanner's history is still saved before writing, and you can restore from Restore.")}`;
    const fixable = ["service-disabled", "service", "protection-off"].includes(String(r.reason ?? ""));
    if (fixable) {
      const choice = await askChoice(
        L("Punto de restauración no creado", "Restore point not created"),
        body,
        L("Aplicar de todos modos", "Apply anyway"),
        L("Habilitar servicio y crear punto", "Enable service and create point"),
      );
      if (choice === "extra") {
        const fixed = await fixRestoreService();
        if (fixed?.ok === true) {
          return { proceed: true, note: L("Punto de restauración creado tras habilitar el servicio.", "Restore point created after enabling the service.") };
        }
        const proceed = await askConfirm(
          L("Punto de restauración no creado", "Restore point not created"), body,
          L("Aplicar de todos modos", "Apply anyway"));
        return { proceed, note: `${L("Punto de restauración NO creado", "Restore point NOT created")} (${reasonText})` };
      }
      return { proceed: choice === true, note: `${L("Punto de restauración NO creado", "Restore point NOT created")} (${reasonText})` };
    }
    const proceed = await askConfirm(
      L("Punto de restauración no creado", "Restore point not created"),
      body,
      L("Aplicar de todos modos", "Apply anyway"),
    );
    return { proceed, note: `${L("Punto de restauración NO creado", "Restore point NOT created")} (${reasonText})` };
  };

  const resultText = (r: Record<string, unknown>, note: string) => {
    const applied = (r.applied as string[] | undefined) ?? [];
    const already = (r.already as string[] | undefined) ?? [];
    const failed = (r.failed as { id: string; error: string }[] | undefined) ?? [];
    const reboot = r.reboot === "restart" ? L(" Reinicia Windows para que todo surta efecto.", " Restart Windows for everything to take effect.")
      : r.reboot === "relogin" ? L(" Cierra sesión y vuelve a entrar para que todo surta efecto.", " Sign out and back in for everything to take effect.") : "";
    return `${note} ${L("Aplicados", "Applied")}: ${applied.length}${applied.length ? ` (${applied.map(tweakName).join(", ")})` : ""}.` +
      (already.length ? ` ${L("Ya estaban", "Already on")}: ${already.map(tweakName).join(", ")}.` : "") +
      (failed.length ? ` ${L("Fallaron", "Failed")}: ${failed.map((f) => `${tweakName(f.id)} (${f.error})`).join(", ")}.` : "") + reboot;
  };

  const applyIds = async (ids: string[], withPoint = true) => {
    if (ids.length === 0) return;
    setBusy(true);
    let note = "";
    try {
      if (withPoint) {
        const point = await maybeRestorePoint();
        note = point.note;
        if (!point.proceed) return;
      }
    } finally {
      setBusy(false);
    }
    await run({ command: "apply-tweaks", ids }, (r) => resultText(r, note));
  };

  const preset = async (name: "seguro" | "equilibrado" | "extremo") => {
    if (!status) return;
    // «failed» también se reintenta: antes quedaba fuera para siempre y
    // el preset decía «ya aplicado» sin haber aplicado nada.
    const ids = status.presets[name].filter((id) => {
      const t = status.tweaks.find((x) => x.id === id);
      return t && (t.state === "off" || t.state === "failed");
    });
    if (ids.length === 0) {
      const detail = status.presets[name].map((id) => {
        const t = status.tweaks.find((x) => x.id === id);
        return `${t ? title(t) : id}: ${t ? stateLabel(t) : "?"}`;
      }).join(" · ");
      setMessage(`${L("Nada que aplicar de ese preset. Estado de cada ajuste", "Nothing to apply from that preset. Each tweak's state")}: ${detail}.`);
      return;
    }
    const names = ids.map((id) => title(status.tweaks.find((x) => x.id === id)!)).join("\n• ");
    const gated = ids.some((id) => status.tweaks.find((x) => x.id === id)?.gated);
    const warn = name === "extremo"
      ? L("\n\n⚠ El preset extremo incluye ajustes con candado (servicios, red, energía). Lee cada descripción antes; todo se puede restaurar desde el historial.", "\n\n⚠ The extreme preset includes gated tweaks (services, network, power). Read each description first; everything can be restored from history.")
      : gated ? L("\n\nIncluye ajustes con candado.", "\n\nIncludes gated tweaks.") : "";
    if (!await askConfirm(L("Aplicar preset", "Apply preset"), `${L("Se aplicará", "Will apply")} (${name}):\n• ${names}${warn}`, L("Aplicar", "Apply"))) return;
    await applyIds(ids);
  };

  const tweakName = (id: string) => {
    const t = status?.tweaks.find((x) => x.id === id);
    return t ? title(t) : id;
  };

  const addGames = async (paths: string[]) => {
    try {
      const r = await performanceGamesAdd(paths.slice(0, 20));
      const labels: Record<string, string> = {
        added: L("añadido", "added"), duplicate: L("ya estaba", "already listed"),
        "not-exe": L("no es un .exe", "not an .exe"), missing: L("no se encontró", "not found"),
        "no-exe-in-folder": L("sin .exe en la carpeta", "no .exe in folder"),
      };
      setMessage(r.results.map((x) => `${x.name ?? x.path}: ${labels[x.status] ?? x.status}`).join(" · "));
      await refresh();
    } catch (e) { setMessage(String(e)); }
  };

  const applyProfile = async (p: PerfProfile) => {
    const extra = p.optional.filter((id) => profileExtra[p.id]?.[id]);
    const all = [...p.tweaks, ...extra];
    const gated = all.filter((id) => status?.tweaks.find((t) => t.id === id)?.gated);
    const names = all.map((id) => `• ${tweakName(id)}${gated.includes(id) ? " 🔒" : ""}`).join("\n");
    const warn = gated.length
      ? L(`\n\n⚠ Incluye ${gated.length} ajustes con candado (🔒): ${gated.map(tweakName).join(", ")}. Lee su explicación abajo antes de confirmar; todo queda en el historial y se restaura por perfil.`,
          `\n\n⚠ Includes ${gated.length} gated tweaks (🔒): ${gated.map(tweakName).join(", ")}. Read their explanation below before confirming; everything goes to history and restores by profile.`)
      : "";
    const gamesNote = p.games.length
      ? L(`\n\nJuegos de tu biblioteca que se optimizan: ${p.games.length}${p.antiCheat ? " (anti-cheat: sin entrada de registro sobre su ejecutable)" : ""}.`,
          `\n\nLibrary games optimized: ${p.games.length}${p.antiCheat ? " (anti-cheat: no registry entry on its executable)" : ""}.`)
      : "";
    if (!await askConfirm(`${L("Aplicar perfil", "Apply profile")} ${p.name}`, `${names}${warn}${gamesNote}`, L("Aplicar perfil", "Apply profile"))) return;
    setBusy(true);
    let note = "";
    try {
      const point = await maybeRestorePoint();
      note = point.note;
      if (!point.proceed) return;
    } finally { setBusy(false); }
    await run({
      command: "apply-profile", id: p.id, extra, games: p.games,
      dscp: status?.prefs.gameDscp ?? false,
    }, (r) => `${p.name}: ${resultText(r, note)}`);
  };

  const offSwitch = async () => {
    // Apagar Gaming: boost fuera, mira fuera, sesión FPS parada y, si
    // quieres, restaurar todos los tweaks. Nunca cierra Novanner ni
    // toca el autostart del shell.
    await performanceBoostStop().catch(() => {});
    await performanceFpsStop().catch(() => {});
    onGaming({ fps: { enabled: false }, crosshair: { enabled: false } });
    if (await askConfirm(L("Apagar Gaming", "Turn Gaming off"), L("Gaming apagado (boost, FPS y mira). ¿Restaurar también todos los tweaks aplicados a como estaban?",
      "Gaming off (boost, FPS and crosshair). Also restore every applied tweak to how it was?"))) {
      await run({ command: "restore-all" }, (r) => {
        const failed = (r.failed as { id: string; error: string }[] | undefined) ?? [];
        return failed.length
          ? `${L("Fallaron", "Failed")}: ${failed.map((f) => `${f.id} (${f.error})`).join(", ")}`
          : L("Todo restaurado a como estaba.", "Everything restored as it was.");
      });
    } else {
      setMessage(L("Gaming apagado. Los tweaks siguen como están (historial en Restaurar).",
        "Gaming off. Tweaks stay as they are (history in Restore)."));
      await refresh();
    }
  };

  const stateLabel = (t: PerfTweak) => ({
    applied: L("aplicado por Novanner", "applied by Novanner"),
    off: L("no aplicado", "not applied"),
    native: L("ya activo en Windows", "already on in Windows"),
    unsupported: L("no disponible en esta PC", "not available on this PC"),
    pending: L("pendiente…", "pending…"),
    failed: L("falló (ver historial)", "failed (see history)"),
  }[t.state]);

  const fmtBytes = (n: number) =>
    n >= 1 << 30 ? `${(n / (1 << 30)).toFixed(2)} GB` : n >= 1 << 20 ? `${(n / (1 << 20)).toFixed(1)} MB`
      : n >= 1024 ? `${(n / 1024).toFixed(0)} KB` : `${n} B`;

  const changeLabel = (id: string) =>
    id === "dns" ? "DNS"
      : id.startsWith("game:") ? `${L("Juego", "Game")}: ${id.slice(5)}`
      : id.startsWith("startup:") ? `${L("Inicio", "Startup")}: ${id.slice(8)}`
      : tweakName(id);

  // --- Acciones de las subpestañas nuevas -----------------------------------

  const purgeStandby = async () => {
    const gb = memory ? Math.round(memory.total / (1 << 30)) : 0;
    const standby = memory?.standby != null ? fmtBytes(memory.standby) : "?";
    const warn = gb >= 24
      ? L(`\n\n⚠ Con ${gb} GB de RAM purgar la standby suele ser contraproducente: Windows la usa como caché y tendrá que releer del disco (con 32 GB casi nunca ayuda).`,
          `\n\n⚠ With ${gb} GB of RAM, purging standby is usually counterproductive: Windows uses it as cache and will re-read from disk (with 32 GB it almost never helps).`)
      : "";
    if (!await askConfirm(
      L("Purgar memoria standby", "Purge standby memory"),
      `${L(`¿Purgar la memoria standby (${standby} en espera)? Pedirá permiso de administrador (UAC). Nada se purga solo: solo ahora, porque lo pulsas.`,
        `Purge standby memory (${standby} waiting)? It asks for admin (UAC). Nothing purges on its own: only now, because you pressed it.`)}${warn}`,
      L("Purgar", "Purge"),
    )) return;
    await run({ command: "purge-standby" },
      (r) => r.ok ? L("Standby purgada.", "Standby purged.")
        : L("Windows no dejó purgar la standby.", "Windows refused to purge standby."));
    void loadPanel("memory");
  };

  const toggleStartup = async (entry: PerfStartupEntry, enabled: boolean) => {
    const r = await run({ command: "startup-toggle", id: entry.id, enabled },
      () => `${entry.name}: ${enabled ? L("arrancará con Windows.", "will start with Windows.")
        : L("no arrancará con Windows (la entrada no se borra; reversible aquí o en el Administrador de tareas).",
            "will not start with Windows (the entry is not deleted; reversible here or in Task Manager).")}`);
    if (r && Array.isArray(r.entries)) setStartup(r.entries as PerfStartupEntry[]);
    else void loadPanel("startup");
  };

  const killProcess = async (p: PerfProcessRow) => {
    if (p.class === "critical" || p.class === "helper") return;
    if (!await askConfirm(
      L("Terminar proceso", "Terminate process"),
      L(`¿Terminar ${p.name} (PID ${p.pid})? Se cerrará de golpe, sin guardar nada, y no se puede deshacer. Pedirá permiso de administrador (UAC).`,
        `Terminate ${p.name} (PID ${p.pid})? It closes abruptly, saving nothing, and cannot be undone. It asks for admin (UAC).`),
      L("Terminar", "Terminate"), true,
    )) return;
    let confirmOwn = false;
    if (p.class === "own") {
      if (!await askConfirm(
        L("Es Novanner", "This is Novanner"),
        L(`⚠ ${p.name} es Novanner: si lo terminas, el shell o Configuración se cerrarán. ¿Seguro que quieres terminar ${p.name} (PID ${p.pid})?`,
          `⚠ ${p.name} is Novanner: terminating it closes the shell or Settings. Really terminate ${p.name} (PID ${p.pid})?`),
        L("Terminar igual", "Terminate anyway"), true,
      )) return;
      confirmOwn = true;
    }
    const r = await run({ command: "kill-process", pid: p.pid, name: p.name, confirmOwn },
      () => `${p.name} (PID ${p.pid}): ${L("terminado.", "terminated.")}`);
    if (r) void loadPanel("processes");
  };

  const doPing = async (target: "gateway" | "cloudflare" | "google") => {
    setPingBusy(target);
    try {
      setPing(await performancePing(target));
    } catch (e) {
      setMessage(String(e));
    } finally {
      setPingBusy(null);
    }
  };

  // --- Barra de subpestañas --------------------------------------------------

  const onTabKeys = (e: React.KeyboardEvent) => {
    const idx = GAMING_TABS.findIndex((t) => t.id === tab);
    const next = e.key === "ArrowRight" ? (idx + 1) % GAMING_TABS.length
      : e.key === "ArrowLeft" ? (idx - 1 + GAMING_TABS.length) % GAMING_TABS.length
      : e.key === "Home" ? 0
      : e.key === "End" ? GAMING_TABS.length - 1
      : -1;
    if (next < 0) return;
    e.preventDefault();
    const id = GAMING_TABS[next].id;
    selectTab(id);
    document.getElementById(`gaming-tab-${id}`)?.focus();
  };

  const tabBar = (
    <div className="gaming-tabs" role="tablist"
      aria-label={L("Subpestañas de Rendimiento / Gaming", "Performance / Gaming sub-tabs")}
      onKeyDown={onTabKeys}>
      {GAMING_TABS.map((t) => (
        <button key={t.id} type="button" role="tab" id={`gaming-tab-${t.id}`}
          className="gaming-tab" aria-selected={tab === t.id}
          aria-controls={`gaming-panel-${t.id}`}
          tabIndex={tab === t.id ? 0 : -1}
          onClick={() => selectTab(t.id)}>
          <svg className="gaming-tab-icon" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"
            strokeLinejoin="round" aria-hidden="true">
            <path d={t.icon} />
          </svg>
          <span>{es ? t.es : t.en}</span>
        </button>
      ))}
    </div>
  );

  const panel = (id: GamingTab, children: ReactNode) => (
    <div key={id} id={`gaming-panel-${id}`} role="tabpanel"
      aria-labelledby={`gaming-tab-${id}`} className="gaming-panel"
      hidden={tab !== id}>
      {children}
    </div>
  );

  if (!status) {
    return <div className="gaming-shell">
      {tabBar}
      {panel(tab, <Card id="gaming" title={L("Rendimiento / Gaming", "Performance / Gaming")}>
        <p className="card-note">{message ?? L("Leyendo el estado de tu PC…", "Reading your PC state…")}</p>
      </Card>)}
    </div>;
  }

  // --- Tarjetas compartidas --------------------------------------------------

  const analysisCard = (showOffSwitch: boolean) => (
    <Card id="gaming-analysis" title={L("Análisis de tu PC", "Your PC analysis")}
      hint={L("Lee tu hardware (sin red) y recomienda un perfil con razones. Nada se aplica solo.",
        "Reads your hardware (no network) and recommends a profile with reasons. Nothing applies on its own.")}>
      <div className="gaming-actions">
        <button type="button" className="tonal-button" disabled={busy} onClick={async () => {
          setBusy(true);
          try {
            const a = await performanceAnalyze();
            setAnalysis(a);
            await refresh();
          } catch (e) { setMessage(String(e)); } finally { setBusy(false); }
        }}>{L("Analizar mi PC", "Analyze my PC")}</button>
        {showOffSwitch ? <button type="button" className="tonal-button" disabled={busy}
          onClick={() => void offSwitch()}>
          {L("Apagar Gaming", "Turn Gaming off")}
        </button> : null}
      </div>
      {(() => {
        const a = analysis ?? status.pc_profile;
        if (!a) return <p className="card-note">{L("Aún no hay análisis guardado.", "No saved analysis yet.")}</p>;
        return <>
          <p className="card-note">
            {a.specs.cpu || L("CPU desconocida", "Unknown CPU")} · {a.specs.cores} {L("hilos", "threads")} · {a.specs.ramGb} GB RAM ·{" "}
            {a.specs.gpus.join(" + ") || L("sin gráfica detectada", "no GPU detected")} ·{" "}
            {a.specs.laptop ? L("portátil", "laptop") : L("sobremesa", "desktop")} · {a.gpuKind} ·{" "}
            {L("gama", "tier")} {a.tier} → {L("perfil recomendado", "recommended profile")}: <strong>{a.profile}</strong>
            {a.changed ? ` · ${L("tu hardware cambió desde el último análisis", "your hardware changed since the last analysis")}` : ""}
          </p>
          {a.reasons.map((r, i) => <p key={i} className="card-note">• {es ? r.es : r.en}</p>)}
          <p className="card-note">
            {L(`Memoria libre recomendada antes de purgar standby: ${a.boostFreeMb} MB (solo recomendación; Novanner no purga solo).`,
              `Recommended free memory before purging standby: ${a.boostFreeMb} MB (recommendation only; Novanner never purges on its own).`)}
          </p>
        </>;
      })()}
    </Card>
  );

  const groupCard = (g: { id: string; es: string; en: string }) => {
    const tweaks = status.tweaks.filter((t) => t.group === g.id);
    const safeIds = tweaks.filter((t) => !t.gated && t.recommended && t.state === "off").map((t) => t.id);
    return <Card key={g.id} id={`gaming-${g.id}`} title={es ? g.es : g.en}>
      {safeIds.length > 0 ? <Row label={L("Aplicar grupo seguro", "Apply safe group")}
        hint={L("Solo recomendados sin candado de este grupo.", "Only recommended, ungated tweaks in this group.")}>
        <button type="button" className="tonal-button" disabled={busy} onClick={() => void applyIds(safeIds)}>
          {L(`Aplicar ${safeIds.length}`, `Apply ${safeIds.length}`)}
        </button>
      </Row> : null}
      {tweaks.map((t) => <div key={t.id} className="gaming-tweak">
        <Row label={title(t)} hint={desc(t)} stacked>
          <div className="gaming-badges">
            <span className="gaming-badge" data-risk={t.risk_level}>{L("riesgo", "risk")} {t.risk_level}</span>
            <span className="gaming-badge">{stateLabel(t)}</span>
            {t.gated ? <span className="gaming-badge" data-risk="alto">🔒 {L("con candado", "gated")}</span> : null}
            {t.reboot !== "none" ? <span className="gaming-badge">{t.reboot === "restart" ? L("requiere reinicio", "needs restart") : L("requiere re-login", "needs sign-out")}</span> : null}
          </div>
          {es && t.note_es ? <p className="card-note">⚠ {t.note_es}</p> : null}
          {t.detail ? <details className="gaming-detail">
            <summary>{L("¿Qué hace exactamente?", "What exactly does it do?")}</summary>
            <p className="card-note">{es ? t.detail[0] : t.detail[1]}</p>
            {t.effects.length ? <div className="gaming-badges">
              {t.effects.map((e) => <span key={e} className="gaming-badge">{e}</span>)}
            </div> : null}
          </details> : null}
          {t.error ? <p className="card-note">{L("Error", "Error")}: {t.error}</p> : null}
          <div className="gaming-actions">
            {(t.state === "off" || t.state === "failed") ? (
              armed === t.id
                ? <button type="button" className="tonal-button" disabled={busy}
                    onClick={() => void applyIds([t.id], false)}>
                    {L("Confirmo, aplicar con candado", "I confirm, apply gated tweak")}
                  </button>
                : <button type="button" className="tonal-button" disabled={busy}
                    onClick={() => (t.gated ? setArmed(t.id) : void applyIds([t.id], false))}>
                    {t.state === "failed" ? L("Reintentar", "Retry") : L("Aplicar", "Apply")}
                  </button>
            ) : null}
            {(t.state === "applied" || t.state === "failed" || t.state === "pending") ? (
              <button type="button" className="tonal-button" disabled={busy}
                onClick={() => void run({ command: "restore-tweak", id: t.id },
                  () => `${title(t)}: ${L("restaurado a su valor anterior.", "restored to its previous value.")}`)}>
                {L("Restaurar", "Restore")}
              </button>
            ) : null}
          </div>
          {armed === t.id ? <p className="card-note">
            {L("Este ajuste lleva candado: lee la descripción y la nota antes de confirmar. Queda en el historial y se puede restaurar.",
              "This tweak is gated: read the description and note before confirming. It goes to history and can be restored.")}
          </p> : null}
        </Row>
      </div>)}
    </Card>;
  };

  const appliedCount = status.tweaks.filter((t) => t.state === "applied").length;

  return <div className="gaming-shell">
    {tabBar}
    {message ? <p className="gaming-message" role="status">{message}</p> : null}

    {panel("resumen", <>
      <Card id="gaming" title={L("Rendimiento / Gaming", "Performance / Gaming")}
        hint={L("Tweaks de Windows para jugar, con historial y restauración exacta, en subpestañas como el Bear original. Nada se aplica solo al abrir esto. Novanner pedirá permiso de administrador (UAC) solo al aplicar, restaurar, limpiar o activar Game Boost.",
          "Windows gaming tweaks with exact history and restore, in sub-tabs like the original Bear. Nothing applies just by opening this. Novanner asks for admin (UAC) only when applying, restoring, cleaning or boosting.")}>
        <Row label={L("Estado general", "General state")} stacked>
          <div className="gaming-badges">
            <span className="gaming-badge">{appliedCount} {L("tweaks aplicados", "tweaks applied")}</span>
            <span className="gaming-badge">{status.changes.length} {L("cambios en el historial", "changes in history")}</span>
            <span className="gaming-badge">Game Boost: {boost?.running ? L("activo", "active") : L("inactivo", "inactive")}</span>
            <span className="gaming-badge">FPS: {overlay.fps.enabled ? L("activado", "on") : L("apagado", "off")}</span>
            <span className="gaming-badge">{L("Mira", "Crosshair")}: {overlay.crosshair.enabled ? L("activada", "on") : L("apagada", "off")}</span>
            <span className="gaming-badge">{status.games.length} {L("juegos en la biblioteca", "games in the library")}</span>
            <span className="gaming-badge">DNS: {status.dns.applied ? L("aplicado por Novanner", "applied by Novanner") : L("sin tocar", "untouched")}</span>
            {status.pc_profile ? <span className="gaming-badge">
              {L("Perfil recomendado", "Recommended profile")}: {status.pc_profile.profile}
            </span> : null}
          </div>
          <div className="gaming-actions">
            <button type="button" className="tonal-button" onClick={() => selectTab("optimizar")}>
              {L("Ir a Optimizar", "Go to Optimize")}
            </button>
            <button type="button" className="tonal-button" onClick={() => selectTab("juegos")}>
              {L("Ir a Juegos", "Go to Games")}
            </button>
            <button type="button" className="tonal-button" disabled={busy} onClick={() => void offSwitch()}>
              {L("Apagar Gaming", "Turn Gaming off")}
            </button>
          </div>
        </Row>
      </Card>
      {analysisCard(true)}
    </>)}

    {panel("optimizar", <>
      <Card id="gaming-presets" title={L("Presets", "Presets")}
        hint={L("Seguro y equilibrado excluyen los ajustes con candado. Extremo nunca es el defecto. El punto de restauración previo se controla en Ajustes.",
          "Safe and balanced exclude gated tweaks. Extreme is never the default. The restore point beforehand is controlled in Settings.")}>
        <div className="gaming-actions">
          <button type="button" className="tonal-button" disabled={busy} onClick={() => void preset("seguro")}>{L("Seguro", "Safe")}</button>
          <button type="button" className="tonal-button" disabled={busy} onClick={() => void preset("equilibrado")}>{L("Equilibrado", "Balanced")}</button>
          <button type="button" className="tonal-button" disabled={busy} onClick={() => void preset("extremo")}>{L("Extremo ⚠", "Extreme ⚠")}</button>
        </div>
      </Card>

      <Card id="gaming-profiles" title={L("Perfiles", "Profiles")}
        hint={L("Conjuntos con nombre de tweaks (generales y por juego), deshacibles por historial. Los que llevan 🔒 piden la misma confirmación armada de siempre; la Integridad de memoria (VBS/HVCI) nunca va dentro de un perfil. Las fuentes de los consejos se muestran como texto, sin abrir nada.",
          "Named tweak sets (general and per game), undoable by history. Gated ones (🔒) ask the same armed confirmation as always; Memory Integrity (VBS/HVCI) never goes inside a profile. Advice sources are shown as text, opening nothing.")}>
        {status.profiles.map((p) => (
          <div key={p.id} className="gaming-tweak">
            <Row label={`${p.name}${p.suggested ? ` ★ ${L("recomendado para tu PC", "recommended for your PC")}` : ""}`}
              hint={es ? p.es : p.en} stacked>
              <div className="gaming-badges">
                <span className="gaming-badge">{p.kind === "game" ? L("juego", "game") : L("general", "general")}</span>
                {p.applied ? <span className="gaming-badge">{L("aplicado por Novanner", "applied by Novanner")}</span> : null}
                {p.gated.length ? <span className="gaming-badge" data-risk="alto">🔒 {p.gated.length} {L("con candado", "gated")}</span> : null}
                {p.antiCheat ? <span className="gaming-badge">anti-cheat</span> : null}
                {p.effects.map((e) => <span key={e} className="gaming-badge">{e}</span>)}
              </div>
              <p className="card-note">{p.tweaks.map(tweakName).join(" · ")}</p>
              {(es ? p.whyEs : p.whyEn) ? <details className="gaming-detail">
                <summary>{L("Por qué entra cada ajuste (y qué no incluye Nova)", "Why each tweak is in (and what Nova leaves out)")}</summary>
                <p className="card-note" style={{ whiteSpace: "pre-line" }}>{es ? p.whyEs : p.whyEn}</p>
              </details> : null}
              {p.optional.length ? <div className="gaming-optionals">
                <p className="card-note gaming-optionals-title">{L("Opcionales (solo si los marcas):", "Optional (only if you tick them):")}</p>
                <div className="gaming-optionals-grid">
                  {p.optional.map((id) => (
                    <Row key={id} label={`${tweakName(id)}${status.tweaks.find((t) => t.id === id)?.gated ? " 🔒" : ""}`}>
                      <Toggle label={tweakName(id)} checked={!!profileExtra[p.id]?.[id]}
                        onChange={(v) => setProfileExtra({
                          ...profileExtra,
                          [p.id]: { ...profileExtra[p.id], [id]: v },
                        })} />
                    </Row>
                  ))}
                </div>
              </div> : null}
              {p.advice.length ? <details className="gaming-detail">
                <summary>{L("Consejos dentro del juego (con su fuente)", "In-game advice (with its source)")}</summary>
                {p.advice.map((a, i) => <p key={i} className="card-note">
                  • {es ? a.es : a.en}<br /><span className="gaming-source">{a.source}</span>
                </p>)}
              </details> : null}
              <div className="gaming-actions gaming-profile-actions">
                <button type="button" className="tonal-button" disabled={busy}
                  onClick={() => void applyProfile(p)}>
                  {L("Aplicar perfil…", "Apply profile…")}
                </button>
                {p.applied ? <button type="button" className="tonal-button" disabled={busy}
                  onClick={() => void run({ command: "restore-profile", id: p.id },
                    () => `${p.name}: ${L("restaurado lo que el perfil aplicó.", "restored what the profile applied.")}`)}>
                  {L("Restaurar perfil", "Restore profile")}
                </button> : null}
              </div>
            </Row>
          </div>
        ))}
      </Card>

      {/* 0.7.1: «reemplaza» y «nova-servicios» viven en Rendimiento,
          no duplicados aquí; los ids reusados sí siguen en su grupo. */}
      {status.groups.filter((g) => g.id !== "network" && g.id !== "reemplaza" && g.id !== "nova-servicios").map(groupCard)}
      <p className="card-note">{L("Los tweaks de red viven en la subpestaña Red, con el DNS y el DSCP.",
        "Network tweaks live in the Network sub-tab, with DNS and DSCP.")}</p>
    </>)}

    {panel("juegos", <>
      <Card id="gaming-games" title={L("Tus juegos", "Your games")}
        hint={L("Biblioteca local: añade un .exe, un acceso directo o una carpeta (arrastra y suelta sobre la ventana estando en esta subpestaña, máx. 20), o elige una app abierta. Optimizar pone gráfica de alto rendimiento y flip model; en juegos anti-cheat no se toca el registro de su ejecutable. Novanner no lanza juegos por launcher.",
          "Local library: add an .exe, a shortcut or a folder (drag & drop onto the window while on this sub-tab, max 20), or pick an open app. Optimizing sets the high-performance GPU and flip model; anti-cheat games get no registry entry on their executable. Novanner does not launch games through launchers.")}>
        <Row label={L("Añadir por ruta", "Add by path")} stacked>
          <div className="gaming-actions">
            <input className="text-input wide" value={gamePath}
              placeholder="C:\Juegos\MiJuego\juego.exe"
              aria-label={L("Ruta del juego", "Game path")}
              onChange={(e) => setGamePath(e.target.value)} />
            <button type="button" className="tonal-button" disabled={busy || !gamePath.trim()}
              onClick={() => { void addGames([gamePath.trim()]); setGamePath(""); }}>
              {L("Añadir", "Add")}
            </button>
            <button type="button" className="tonal-button" disabled={busy} onClick={async () => {
              try { setRunningApps(await performanceRunningApps()); }
              catch (e) { setMessage(String(e)); }
            }}>{L("Elegir app abierta…", "Pick an open app…")}</button>
          </div>
        </Row>
        {runningApps.map((a) => (
          <Row key={a.pid} label={`${a.name} — ${a.title}`} hint={a.path}>
            <button type="button" className="tonal-button" disabled={busy || a.listed}
              onClick={() => void addGames([a.path])}>
              {a.listed ? L("Ya está", "Listed") : L("Añadir", "Add")}
            </button>
          </Row>
        ))}
        {status.games.length === 0
          ? <p className="card-note">{L("Biblioteca vacía todavía.", "Library is still empty.")}</p>
          : status.games.map((g) => (
            <Row key={g.path} label={g.name} hint={g.path} stacked>
              <div className="gaming-badges">
                {g.antiCheat ? <span className="gaming-badge">anti-cheat</span> : null}
                {g.optimized ? <span className="gaming-badge">{L("optimizado", "optimized")}</span> : null}
                {g.profile ? <span className="gaming-badge">{L("perfil", "profile")}: {g.profile}</span> : null}
              </div>
              <div className="gaming-actions">
                {!g.optimized ? <button type="button" className="tonal-button" disabled={busy}
                  onClick={() => void run(
                    { command: "apply-game", path: g.path, dscp: status.prefs.gameDscp },
                    () => `${g.name}: ${L("optimizado.", "optimized.")}`)}>
                  {L("Optimizar", "Optimize")}
                </button> : <button type="button" className="tonal-button" disabled={busy}
                  onClick={() => void run({ command: "restore-tweak", id: `game:${g.path}` },
                    () => `${g.name}: ${L("restaurado.", "restored.")}`)}>
                  {L("Restaurar", "Restore")}
                </button>}
                <button type="button" className="tonal-button" disabled={busy} onClick={async () => {
                  await performanceGameRemove(g.path).catch((e) => setMessage(String(e)));
                  await refresh();
                }}>{L("Quitar de la biblioteca", "Remove from library")}</button>
              </div>
            </Row>
          ))}
      </Card>

      <Card id="gaming-boost" title="Game Boost"
        hint={L("Sube la prioridad de tu juego, baja apps de fondo, pide temporizador de 0,5 ms y plan de máximo rendimiento mientras juegas. Al desactivarlo o cerrar el juego se restaura todo, incluida la prioridad. Sin inyección en el juego.",
          "Raises your game's priority, lowers background apps, requests the 0.5 ms timer and max performance plan while you play. Turning it off or closing the game restores everything, including priority. No game injection.")}>
        <p className="card-note" role="status">
          {boost?.running
            ? boost.session
              ? `${L("Activo", "Active")}: ${boost.session.game} (PID ${boost.session.pid}) · ${L("desde", "since")} ${new Date(boost.session.since).toLocaleTimeString()} · ${boost.session.lowered} ${L("apps bajadas", "apps lowered")}`
              : L("Esperando a que aparezca el juego…", "Waiting for the game to appear…")
            : boost?.last_game
              ? `${L("Inactivo. Último juego", "Inactive. Last game")}: ${boost.last_game}`
              : L("Inactivo.", "Inactive.")}
        </p>
        <Row label={L("Juego en ejecución", "Running game")} stacked>
          <div className="gaming-actions">
            <span className="select-wrap">
              <select className="select-control" aria-label={L("Juego en ejecución", "Running game")} value={boostPid}
                onChange={(e) => setBoostPid(e.target.value)}>
                <option value="">{L("— elige un proceso —", "— pick a process —")}</option>
                {processes.map((p) => <option key={`${p.pid}-${p.name}`} value={p.pid}>{p.name} ({p.pid})</option>)}
              </select>
            </span>
            <button type="button" className="tonal-button" disabled={busy}
              onClick={() => performanceProcesses().then(setProcesses).catch(() => {})}>
              {L("Actualizar lista", "Refresh list")}
            </button>
          </div>
        </Row>
        <Row label={L("…o ejecutable del juego", "…or game executable")}
          hint={L("Ruta completa al .exe; el boost espera a que aparezca.", "Full path to the .exe; boost waits for it to appear.")} stacked>
          <input className="text-input wide" value={boostExe} placeholder="C:\\Juegos\\MiJuego\\juego.exe"
            aria-label={L("Ejecutable del juego", "Game executable")} onChange={(e) => setBoostExe(e.target.value)} />
        </Row>
        {([
          ["priority", L("Prioridad alta para el juego", "High priority for the game"), ""],
          ["lower_background", L("Bajar apps de fondo conocidas", "Lower known background apps"), ""],
          ["timer", L("Temporizador de 0,5 ms", "0.5 ms timer"), L("Más consumo y calor en laptop.", "More power and heat on a laptop.")],
          ["plan", L("Plan de máximo rendimiento durante el juego", "Max performance plan while playing"), L("Se restaura tu plan al salir.", "Your plan is restored afterwards.")],
          ["standby", L("Purgar memoria standby si falta RAM libre", "Purge standby memory when free RAM is low"),
            L("Apagado por defecto: con 32 GB purgar standby es contraproducente (Windows la usa como caché).", "Off by default: with 32 GB, purging standby is counterproductive (Windows uses it as cache).")],
          ["services", L("Pausar servicios (búsqueda, Windows Update…)", "Pause services (search, Windows Update…)"),
            L("Apagado por defecto; se reanudan al salir.", "Off by default; resumed afterwards.")],
        ] as const).map(([key, label, hint]) => (
          <Row key={key} label={label} hint={hint || undefined}>
            <Toggle label={label} checked={boostOpts[key]}
              onChange={(v) => setBoostOpts({ ...boostOpts, [key]: v })} />
          </Row>
        ))}
        <div className="gaming-actions">
          {!boost?.running ? <button type="button" className="tonal-button" disabled={busy || (!boostPid && !boostExe.trim())}
            onClick={() => void run({
              command: "boost",
              target: boostExe.trim() ? { kind: "exe", path: boostExe.trim() } : { kind: "pid", pid: Number(boostPid) },
              options: boostOpts,
            }, () => L("Game Boost activo (pedirá UAC una vez).", "Game Boost active (one UAC prompt)."))}>
            {L("Activar Game Boost", "Start Game Boost")}
          </button> : null}
          {boost?.running ? <button type="button" className="tonal-button" disabled={busy}
            onClick={async () => {
              await performanceBoostStop().catch(() => {});
              setMessage(L("Deteniendo y restaurando todo…", "Stopping and restoring everything…"));
              window.setTimeout(() => void refresh(), 2500);
            }}>
            {L("Detener y restaurar", "Stop and restore")}
          </button> : null}
        </div>
      </Card>
    </>)}

    {panel("fps", <>
      <Card id="gaming-fps" title={L("Contador de FPS", "FPS counter")}
        hint={L("Sin inyección ni hooks: una sesión ETW en el helper elevado escucha los «Present» de DirectX (pedirá UAC una vez al activar). Cuenta presents, no fotogramas en pantalla; no cubre OpenGL/Vulkan sin DXGI. El overlay puede afectar a independent flip/MPO y algunos anti-cheat/ToS pueden prohibirlo: nunca se activa solo. En pantalla completa exclusiva no se ve. El atajo está en Ajustes.",
          "No injection or hooks: an ETW session in the elevated helper listens to DirectX Presents (one UAC prompt when enabling). It counts presents, not on-screen frames; no OpenGL/Vulkan without DXGI. The overlay can affect independent flip/MPO and some anti-cheat/ToS may forbid it: it never auto-starts. Not visible in exclusive fullscreen. The hotkey is in Settings.")}>
        <Row label={L("Mostrar FPS sobre el juego", "Show FPS over the game")}
          hint={status.fps.running
            ? `${L("Sesión activa", "Session running")}: ${status.fps.apps.map((a) => `${a.name} ${a.fps.toFixed(0)} FPS`).join(" · ") || L("sin presents todavía", "no presents yet")}`
            : L("Sesión parada. Activar pedirá UAC una vez.", "Session stopped. Enabling asks UAC once.")}>
          <Toggle label="FPS" checked={overlay.fps.enabled} onChange={async (v) => {
            onGaming({ fps: { enabled: v } });
            if (v) {
              await performanceFpsTouch().catch(() => {});
              await run({ command: "fps-session" },
                () => L("Sesión FPS activa. El overlay lo dibuja el shell.", "FPS session running. The shell draws the overlay."));
            } else {
              await performanceFpsStop().catch(() => {});
              await refresh();
            }
          }} />
        </Row>
        <Row label={L("Esquina", "Corner")}>
          <Select label={L("Esquina", "Corner")} value={overlay.fps.corner}
            options={[
              { value: "top-left", label: L("Arriba izquierda", "Top left") },
              { value: "top-right", label: L("Arriba derecha", "Top right") },
              { value: "bottom-left", label: L("Abajo izquierda", "Bottom left") },
              { value: "bottom-right", label: L("Abajo derecha", "Bottom right") },
            ]}
            onChange={(corner) => onGaming({ fps: { corner } })} />
        </Row>
        <Row label={L("Tamaño", "Size")}>
          <Slider label={L("Tamaño FPS", "FPS size")} value={overlay.fps.size} min={10} max={72}
            onChange={(size) => onGaming({ fps: { size } })} />
        </Row>
        <Row label={L("Opacidad", "Opacity")}>
          <Slider label={L("Opacidad FPS", "FPS opacity")} value={Math.round(overlay.fps.opacity * 100)}
            min={20} max={100} unit="%"
            onChange={(v) => onGaming({ fps: { opacity: v / 100 } })} />
        </Row>
        <Row label={L("Color", "Color")}>
          <ColourInput label={L("Color FPS", "FPS color")} value={overlay.fps.color}
            onChange={(color) => onGaming({ fps: { color } })} />
        </Row>
        <Row label={L("Objetivo (primer plano o .exe)", "Target (foreground or .exe)")} stacked>
          <input className="text-input wide" value={overlay.fps.target}
            aria-label={L("Objetivo FPS", "FPS target")}
            onChange={(e) => onGaming({ fps: { target: e.target.value } })} />
        </Row>
        <Row label={L("Tiempo de fotograma (ms)", "Frame time (ms)")}>
          <Toggle label={L("Tiempo de fotograma", "Frame time")} checked={overlay.fps.showFrameTime}
            onChange={(showFrameTime) => onGaming({ fps: { showFrameTime } })} />
        </Row>
        <Row label={L("Mínimo 1 % en vivo", "Live 1% low")}>
          <Toggle label={L("Mínimo 1 %", "1% low")} checked={overlay.fps.showLow1}
            onChange={(showLow1) => onGaming({ fps: { showLow1 } })} />
        </Row>
        <Row label={L("Medir un proceso (media y mínimos)", "Measure a process (average and lows)")} stacked>
          <div className="gaming-actions">
            <span className="select-wrap">
              <select className="select-control" aria-label={L("Proceso a medir", "Process to measure")}
                value={measurePid} onChange={(e) => setMeasurePid(e.target.value)}>
                <option value="">{L("— elige un proceso —", "— pick a process —")}</option>
                {processes.map((p) => <option key={`${p.pid}-${p.name}`} value={p.pid}>{p.name} ({p.pid})</option>)}
              </select>
            </span>
            <Slider label={L("Segundos de medición", "Measurement seconds")} value={measureSecs}
              min={10} max={120} unit="s" onChange={setMeasureSecs} />
            <button type="button" className="tonal-button" disabled={busy || !measurePid}
              onClick={() => void run(
                { command: "fps-measure", pid: Number(measurePid), seconds: measureSecs },
                (r) => `${L("Media", "Average")} ${r.avg} FPS · 1% ${r.low1} · 0.1% ${r.low01} · ${r.frames} presents / ${r.seconds}s`)}>
              {L("Medir", "Measure")}
            </button>
          </div>
        </Row>
      </Card>
    </>)}

    {panel("mira", <>
      <Card id="gaming-crosshair" title={L("Mira (crosshair)", "Crosshair")}
        hint={L("Overlay del shell, apagado por defecto. En pantalla completa exclusiva no se ve; puede romper independent flip o añadir latencia, y algunos anti-cheat/ToS lo prohíben: úsala solo donde esté permitido.",
          "Shell overlay, off by default. Not visible in exclusive fullscreen; can break independent flip or add latency, and some anti-cheat/ToS forbid it: use it only where allowed.")}>
        <Row label={L("Mostrar mira", "Show crosshair")}>
          <Toggle label={L("Mira", "Crosshair")} checked={overlay.crosshair.enabled}
            onChange={(enabled) => onGaming({ crosshair: { enabled } })} />
        </Row>
        <Row label={L("Solo sobre juego a pantalla completa", "Only over a fullscreen game")}
          hint={L("Oculta sobre el escritorio; al configurar se pausa para no tapar esta ventana (vista previa de 3 s al cambiar).",
            "Hidden over the desktop; pauses while configuring so it does not cover this window (3 s preview on change).")}>
          <Toggle label={L("Solo pantalla completa", "Fullscreen only")}
            checked={overlay.crosshair.fullscreenOnly}
            onChange={(fullscreenOnly) => onGaming({ crosshair: { fullscreenOnly } })} />
        </Row>
        <Row label={L("Desplazamiento X", "Offset X")}>
          <Slider label={L("Desplazamiento X de la mira", "Crosshair offset X")}
            value={overlay.crosshair.offsetX} min={-200} max={200}
            onChange={(offsetX) => onGaming({ crosshair: { offsetX } })} />
        </Row>
        <Row label={L("Desplazamiento Y", "Offset Y")}>
          <Slider label={L("Desplazamiento Y de la mira", "Crosshair offset Y")}
            value={overlay.crosshair.offsetY} min={-200} max={200}
            onChange={(offsetY) => onGaming({ crosshair: { offsetY } })} />
        </Row>
        <Row label={L("Atajo mostrar/ocultar", "Show/hide hotkey")} stacked>
          <input className="text-input wide" value={overlay.crosshair.hotkey}
            aria-label={L("Atajo mira mostrar u ocultar", "Crosshair show/hide hotkey")}
            onChange={(e) => onGaming({ crosshair: { hotkey: e.target.value } })} />
        </Row>
      </Card>
      <Suspense fallback={<p className="card-note">{L("Cargando el editor de mira…", "Loading the crosshair editor…")}</p>}>
        <CrosshairEditor es={es} crosshair={overlay.crosshair}
          onChange={(patch) => onGaming({ crosshair: patch })} />
      </Suspense>
    </>)}

    {panel("red", <>
      {status.groups.filter((g) => g.id === "network").map(groupCard)}

      <Card id="gaming-dns" title="DNS 🔒"
        hint={L("Cambiar el DNS es un ajuste con candado: tu proveedor deja de ver tus consultas, pero el resolutor elegido sí las ve, y en texto plano. Solo aplica a los adaptadores activos y se restaura desde aquí. Novanner no hace benchmark DNS automático.",
          "Changing DNS is gated: your ISP stops seeing your queries, but the chosen resolver does, in plain text. Applies to active adapters only and restores from here. Novanner never runs an automatic DNS benchmark.")}>
        <Row label={L("Resolutor", "Resolver")} hint={status.dns.applied ? L("DNS aplicado por Novanner.", "DNS applied by Novanner.") : L("DNS sin tocar por Novanner.", "DNS untouched by Novanner.")}>
          <span className="select-wrap">
            <select className="select-control" aria-label="DNS" value={resolver} onChange={(e) => setResolver(e.target.value)}>
              {status.dns.resolvers.map((r) => <option key={r.id} value={r.id}>{r.name} ({r.servers.join(", ")})</option>)}
            </select>
          </span>
        </Row>
        <div className="gaming-actions">
          {armed === "dns"
            ? <button type="button" className="tonal-button" disabled={busy}
                onClick={() => void run({ command: "apply-dns", resolver }, () => L("DNS aplicado; queda en el historial.", "DNS applied; it is in history."))}>
                {L("Confirmo, cambiar DNS", "I confirm, change DNS")}
              </button>
            : <button type="button" className="tonal-button" disabled={busy} onClick={() => setArmed("dns")}>
                {L("Aplicar DNS…", "Apply DNS…")}
              </button>}
          {status.dns.applied ? <button type="button" className="tonal-button" disabled={busy}
            onClick={() => void run({ command: "restore-dns" }, () => L("DNS restaurado.", "DNS restored."))}>
            {L("Restaurar DNS", "Restore DNS")}
          </button> : null}
        </div>
      </Card>

      <Card id="gaming-dscp" title={L("Prioridad de red por juego (DSCP 46)", "Network priority per game (DSCP 46)")}
        hint={L("Apagada por defecto: solo ayuda si tu router/Wi-Fi respeta las marcas QoS/WMM; en algunas redes Wi-Fi empeora el ping. Se aplica al optimizar juegos o perfiles.",
          "Off by default: only helps if your router/Wi-Fi honours QoS/WMM marks; on some Wi-Fi it worsens ping. Applies when optimizing games or profiles.")}>
        <Row label="DSCP 46">
          <Toggle label="DSCP" checked={status.prefs.gameDscp} onChange={async (v) => {
            await performanceSetPref("gameDscp", v).catch((e) => setMessage(String(e)));
            await refresh();
          }} />
        </Row>
      </Card>

      <Card id="gaming-network" title={L("Adaptadores y ping", "Adapters and ping")}
        hint={L("Lectura local de tus adaptadores y su DNS actual. El ping solo sale cuando pulsas un botón, y cada botón dice a qué host va antes de pulsarlo. Sin benchmark DNS automático ni cambios sin candado.",
          "Local read of your adapters and their current DNS. Ping only runs when you press a button, and each button names its host first. No automatic DNS benchmark, no changes without the gate.")}>
        <div className="gaming-actions">
          <button type="button" className="tonal-button" disabled={busy}
            onClick={() => void loadPanel("network")}>
            {L("Actualizar adaptadores", "Refresh adapters")}
          </button>
        </div>
        {panelError.network ? <p className="card-note">{panelError.network}</p>
          : !network ? <p className="card-note">{L("Leyendo adaptadores…", "Reading adapters…")}</p>
          : asList(network.adapters).length === 0
            ? <p className="card-note">{L("Sin adaptadores activos detectados.", "No active adapters detected.")}</p>
            : asList(network.adapters).map((a) => (
              <Row key={a.index} label={a.name}
                hint={`${a.description} · ${a.linkSpeed} · DNS: ${asList(a.dns).length ? asList(a.dns).join(", ") : L("automático (DHCP)", "automatic (DHCP)")}`}
                stacked>
                <div className="gaming-badges">
                  <span className="gaming-badge">{a.status}</span>
                  {a.gateway ? <span className="gaming-badge">
                    {L("puerta de enlace", "gateway")}: {a.gateway}
                  </span> : null}
                </div>
              </Row>
            ))}
        <Row label={L("Ping (solo al pulsar)", "Ping (only on press)")} stacked>
          <div className="gaming-actions">
            <button type="button" className="tonal-button"
              disabled={pingBusy !== null || !network?.gateway}
              onClick={() => void doPing("gateway")}>
              {pingBusy === "gateway" ? L("Midiendo…", "Measuring…")
                : `${L("Ping a tu router", "Ping your router")} (${network?.gateway ?? "—"})`}
            </button>
            <button type="button" className="tonal-button" disabled={pingBusy !== null}
              onClick={() => void doPing("cloudflare")}>
              {pingBusy === "cloudflare" ? L("Midiendo…", "Measuring…") : "Ping a Cloudflare (1.1.1.1)"}
            </button>
            <button type="button" className="tonal-button" disabled={pingBusy !== null}
              onClick={() => void doPing("google")}>
              {pingBusy === "google" ? L("Midiendo…", "Measuring…") : "Ping a Google (8.8.8.8)"}
            </button>
          </div>
        </Row>
        {ping ? <p className="card-note" role="status">
          {ping.host
            ? (() => {
                const lat = asList(ping.latency);
                const avg = lat.length ? lat.reduce((x, y) => x + y, 0) / lat.length : null;
                const jitter = lat.length > 1
                  ? lat.slice(1).reduce((x, v, i) => x + Math.abs(v - lat[i]), 0) / (lat.length - 1)
                  : null;
                return `${ping.host}: ${avg == null ? L("sin respuesta", "no reply") : `${L("media", "average")} ${avg.toFixed(1)} ms`}` +
                  `${jitter == null ? "" : ` · jitter ${jitter.toFixed(1)} ms`} · ${ping.sent - lat.length}/${ping.sent} ${L("perdidos", "lost")}`;
              })()
            : L("Sin puerta de enlace: no hay router al que hacer ping.", "No gateway: there is no router to ping.")}
        </p> : null}
      </Card>
    </>)}

    {panel("limpieza", <>
      <Card id="gaming-clean" title={L("Limpieza de disco", "Disk cleanup")}
        hint={L("Primero escanea y muestra tamaños. Borrar es irreversible: marcas categorías y confirmas. Papelera y caché de shaders nunca vienen marcadas; borrar shaders causa tirones mientras los juegos los recompilan.",
          "Scans first and shows sizes. Deleting is irreversible: you tick categories and confirm. Recycle Bin and shader cache are never pre-ticked; deleting shaders causes stutter while games rebuild them.")}>
        <div className="gaming-actions">
          <button type="button" className="tonal-button" disabled={busy} onClick={async () => {
            setBusy(true);
            try {
              const scan = await performanceCleanScan();
              setCleanCats(scan.categories);
              setCleanSel(Object.fromEntries(scan.categories.map((c) => [c.id, c.default_selected && c.bytes > 0])));
            } catch (e) { setMessage(String(e)); } finally { setBusy(false); }
          }}>{L("Escanear", "Scan")}</button>
        </div>
        {cleanCats?.map((c) => (
          <Row key={c.id} label={`${es ? c.es[0] : c.en[0]} — ${fmtBytes(c.bytes)} (${c.files})`}
            hint={es ? c.es[1] : c.en[1]}>
            <Toggle label={es ? c.es[0] : c.en[0]} checked={!!cleanSel[c.id]}
              onChange={(v) => setCleanSel({ ...cleanSel, [c.id]: v })} />
          </Row>
        ))}
        {cleanCats ? <div className="gaming-actions">
          {armed === "clean"
            ? <button type="button" className="tonal-button" disabled={busy} onClick={async () => {
                const ids = cleanCats.filter((c) => cleanSel[c.id]).map((c) => c.id);
                const r = await run({ command: "clean", ids }, (res) => {
                  const done = (res.done as { id: string; bytes: number; error: string | null }[] | undefined) ?? [];
                  return `${L("Liberado", "Freed")}: ${fmtBytes(Number(res.freed ?? 0))}. ` +
                    done.map((d) => `${d.id}: ${fmtBytes(d.bytes)}${d.error ? ` (${d.error})` : ""}`).join(" · ");
                });
                if (r) { setCleanCats(null); setCleanResult(L("Limpieza terminada; vuelve a escanear para ver lo que queda.", "Cleanup done; scan again to see what remains.")); }
              }}>{L("Confirmo: borrar lo marcado (irreversible)", "I confirm: delete ticked items (irreversible)")}</button>
            : <button type="button" className="tonal-button" disabled={busy || !cleanCats.some((c) => cleanSel[c.id])}
                onClick={() => setArmed("clean")}>{L("Limpiar lo marcado…", "Clean ticked items…")}</button>}
        </div> : null}
        {cleanResult ? <p className="card-note">{cleanResult}</p> : null}
      </Card>
    </>)}

    {panel("memoria", <>
      <Card id="gaming-memory" title={L("Memoria", "Memory")}
        hint={L("RAM en vivo solo mientras esta subpestaña está visible (cada 2 s; al salir, para). Windows guarda en «standby» archivos que ya no usa por si los vuelve a necesitar: es caché útil, no memoria perdida.",
          "Live RAM only while this sub-tab is visible (every 2 s; it stops when you leave). Windows keeps files it no longer uses in \"standby\" in case it needs them again: it is useful cache, not lost memory.")}>
        {panelError.memory ? <p className="card-note">{panelError.memory}</p>
          : !memory ? <p className="card-note">{L("Leyendo memoria…", "Reading memory…")}</p>
          : (() => {
              const total = memory.total;
              const used = memory.listsAvailable
                ? Math.max(0, total - (memory.free ?? 0) - (memory.standby ?? 0) - (memory.modified ?? 0))
                : Math.max(0, total - memory.available);
              const w = (n: number) => (total ? `${(100 * n) / total}%` : "0%");
              return <>
                <div className="gaming-mem-stack" aria-hidden="true">
                  <i style={{ width: w(used), background: "#5868d6" }} />
                  {memory.listsAvailable ? <>
                    <i style={{ width: w(memory.modified ?? 0), background: "#f2c26b" }} />
                    <i style={{ width: w(memory.standby ?? 0), background: "#4fb5cb" }} />
                    <i style={{ width: w(memory.free ?? 0), background: "#a8efde" }} />
                  </> : <i style={{ width: w(memory.available), background: "#a8efde" }} />}
                </div>
                <div className="gaming-mem-legend">
                  <span><b style={{ background: "#5868d6" }} />{L("En uso", "In use")} {fmtBytes(used)}</span>
                  {memory.listsAvailable ? <>
                    <span><b style={{ background: "#f2c26b" }} />{L("Modificada", "Modified")} {fmtBytes(memory.modified ?? 0)}</span>
                    <span><b style={{ background: "#4fb5cb" }} />{L("En espera (standby)", "Standby")} {fmtBytes(memory.standby ?? 0)}</span>
                    <span><b style={{ background: "#a8efde" }} />{L("Libre", "Free")} {fmtBytes(memory.free ?? 0)}</span>
                  </> : <span><b style={{ background: "#a8efde" }} />{L("Disponible", "Available")} {fmtBytes(memory.available)}</span>}
                  <span>{L("Total", "Total")} {fmtBytes(total)} · {memory.load}%</span>
                </div>
                {!memory.listsAvailable ? <p className="card-note">
                  {L("Windows no dejó leer las listas standby/modificada sin administrador, así que solo se muestra total y disponible, sin inventar cifras. Purgar sí pide UAC y funciona elevado.",
                    "Windows would not let the standby/modified lists be read without admin, so only total and available are shown, with no invented figures. Purging asks UAC and works elevated.")}
                </p> : null}
              </>;
            })()}
      </Card>
      <Card id="gaming-memory-purge" title={L("Purgar memoria standby 🔒", "Purge standby memory 🔒")}
        hint={L("Lo mismo que ISLC o RAMMap, solo cuando lo pulsas y con confirmación: nada automático. Con 32 GB de RAM suele ser contraproducente, porque esa standby es caché que Windows aprovecha; purgarla obliga a releer del disco y puede dar tirones en vez de quitarlos.",
          "Same as ISLC or RAMMap, only when you press it and with confirmation: nothing automatic. With 32 GB of RAM it is usually counterproductive, because that standby is cache Windows uses; purging forces re-reads from disk and can cause stutter instead of removing it.")}>
        <div className="gaming-actions">
          <button type="button" className="tonal-button" disabled={busy}
            onClick={() => void purgeStandby()}>
            {L("Purgar standby ahora 🔒", "Purge standby now 🔒")}
          </button>
          <button type="button" className="tonal-button" disabled={busy}
            onClick={() => void loadPanel("memory")}>
            {L("Actualizar", "Refresh")}
          </button>
        </div>
      </Card>
    </>)}

    {panel("inicio", <>
      <Card id="gaming-startup" title={L("Inicio de Windows", "Startup apps")}
        hint={L("Programas que arrancan al encender. Es el mismo interruptor del Administrador de tareas (StartupApproved): desactivar no borra la entrada, queda en el historial de Novanner antes de escribir y se puede reactivar aquí, en Restaurar o en el Administrador de tareas. Cambiarlo pide UAC una vez.",
          "Programs that start with Windows. Same switch as Task Manager (StartupApproved): disabling does not delete the entry, it goes to Novanner history before writing, and you can re-enable it here, in Restore, or in Task Manager. Changing it asks UAC once.")}>
        <div className="gaming-actions">
          <button type="button" className="tonal-button" disabled={busy}
            onClick={() => void loadPanel("startup")}>
            {L("Actualizar", "Refresh")}
          </button>
          {startup ? <span className="gaming-badge">
            {startup.filter((e) => e.enabled).length} / {startup.length} {L("activas", "enabled")}
          </span> : null}
        </div>
        {panelError.startup ? <p className="card-note">{panelError.startup}</p>
          : !startup ? <p className="card-note">{L("Leyendo programas de inicio…", "Reading startup apps…")}</p>
          : startup.length === 0
            ? <p className="card-note">{L("No hay apps de inicio.", "No startup apps.")}</p>
            : startup.map((entry) => (
              <Row key={entry.id} label={entry.name} hint={entry.command} stacked>
                <div className="gaming-actions">
                  <span className="gaming-badge">
                    {entry.scope.includes("folder") ? L("Carpeta Inicio", "Startup folder")
                      : entry.scope === "HKCU" ? L("Tu usuario", "Your user")
                      : L("Todos los usuarios", "All users")}
                  </span>
                  <Toggle label={entry.name} checked={entry.enabled} disabled={busy}
                    onChange={(v) => void toggleStartup(entry, v)} />
                </div>
              </Row>
            ))}
      </Card>
    </>)}

    {panel("procesos", <>
      <Card id="gaming-processes" title={L("Procesos", "Processes")}
        hint={L("Lo que se está ejecutando ahora, ordenable por CPU/RAM. Se refresca cada 5 s solo con esta subpestaña visible. Terminar un proceso pide confirmación con su nombre y UAC, y no se puede deshacer; los críticos del sistema y el helper de Novanner están protegidos, y Novanner pide un aviso extra.",
          "What is running now, sortable by CPU/RAM. Refreshes every 5 s only while this sub-tab is visible. Terminating asks confirmation naming the process plus UAC, and cannot be undone; critical system processes and the Novanner helper are protected, and Novanner asks an extra warning.")}>
        <div className="gaming-actions">
          <input className="text-input" type="search" value={procQuery}
            placeholder={L("Buscar…", "Search…")}
            aria-label={L("Buscar proceso", "Search process")}
            onChange={(e) => setProcQuery(e.target.value)} />
          <button type="button" className="tonal-button" disabled={busy}
            onClick={() => void loadPanel("processes")}>
            {L("Actualizar", "Refresh")}
          </button>
        </div>
        {panelError.processes ? <p className="card-note">{panelError.processes}</p>
          : !procRows ? <p className="card-note">{L("Leyendo procesos…", "Reading processes…")}</p>
          : (() => {
              const q = procQuery.trim().toLowerCase();
              const rows = procRows
                .filter((r) => !q || r.name.toLowerCase().includes(q))
                .sort((a, b) => {
                  const k = procSort.key;
                  const cmp = k === "name" ? a.name.localeCompare(b.name)
                    : (Number(a[k]) || 0) - (Number(b[k]) || 0);
                  return cmp * procSort.dir;
                })
                .slice(0, 200);
              const priorityLabel = (p: number | null) => ({
                4: L("Baja", "Low"), 6: L("Inferior a lo normal", "Below normal"),
                8: "Normal", 10: L("Superior a lo normal", "Above normal"),
                13: L("Alta", "High"), 24: L("Tiempo real", "Realtime"),
              }[p ?? -1] ?? (p == null ? "—" : String(p)));
              const head = (key: typeof procSort.key, label: string) => (
                <th aria-sort={procSort.key === key ? (procSort.dir === -1 ? "descending" : "ascending") : undefined}>
                  <button type="button" className="gaming-sort"
                    onClick={() => setProcSort((s) => s.key === key
                      ? { key, dir: s.dir === -1 ? 1 : -1 }
                      : { key, dir: key === "name" ? 1 : -1 })}>
                    {label}{procSort.key === key ? (procSort.dir === -1 ? " ↓" : " ↑") : ""}
                  </button>
                </th>
              );
              return <div className="gaming-table-wrap">
                <table className="gaming-table">
                  <thead><tr>
                    {head("name", L("Nombre", "Name"))}
                    {head("pid", "PID")}
                    {head("cpu", "CPU")}
                    {head("memBytes", L("Memoria", "Memory"))}
                    <th>{L("Prioridad", "Priority")}</th>
                    <th>{L("Acción", "Action")}</th>
                  </tr></thead>
                  <tbody>
                    {rows.map((r) => (
                      <tr key={r.pid}>
                        <td title={r.path ?? ""}>{r.name}
                          {r.class === "critical" || r.class === "helper"
                            ? <span className="gaming-badge"> 🔒 {L("protegido", "protected")}</span>
                            : r.class === "own"
                              ? <span className="gaming-badge"> Novanner</span> : null}
                        </td>
                        <td>{r.pid}</td>
                        <td>{r.cpu == null ? "—" : `${r.cpu.toFixed(1)}%`}</td>
                        <td>{fmtBytes(r.memBytes)}</td>
                        <td>{priorityLabel(r.priority)}</td>
                        <td>
                          <button type="button" className="tonal-button"
                            disabled={busy || r.class === "critical" || r.class === "helper"}
                            aria-label={`${L("Terminar", "Terminate")} ${r.name} (PID ${r.pid})`}
                            onClick={() => void killProcess(r)}>
                            {L("Terminar…", "Terminate…")}
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>;
            })()}
      </Card>
    </>)}

    {panel("mipc", <>
      <Card id="gaming-system" title={L("Mi PC", "My PC")}
        hint={L("Inventario local de tu equipo: nada sale de aquí, sin red ni cuentas. El análisis y el perfil recomendado están abajo.",
          "Local inventory of your machine: nothing leaves it, no network, no accounts. The analysis and recommended profile are below.")}>
        <div className="gaming-actions">
          <button type="button" className="tonal-button" disabled={busy}
            onClick={() => void loadPanel("system")}>
            {L("Actualizar", "Refresh")}
          </button>
        </div>
        {panelError.system ? <p className="card-note">{panelError.system}</p>
          : !system ? <p className="card-note">{L("Leyendo tu PC…", "Reading your PC…")}</p>
          : (() => {
              const os = asList(system.system)[0];
              const board = asList(system.boards)[0];
              const bios = asList(system.bios)[0];
              const sticks = asList(system.memory);
              const issues = asList(system.issues);
              const battery = system.battery;
              const batteryText = !battery.hasBattery
                ? L("Sin batería (sobremesa o no detectada)", "No battery (desktop or not detected)")
                : `${battery.percent == null ? "—" : `${battery.percent}%`} · ${
                    battery.charging ? L("cargando", "charging")
                      : battery.ac ? L("enchufado", "plugged in")
                      : L("con batería", "on battery")}`;
              const kv: [string, string][] = [
                [L("Procesador", "Processor"),
                  `${system.cpuModel || "—"}${system.cores ? ` · ${system.cores} ${L("hilos", "threads")}` : ""}`],
                ["RAM", `${fmtBytes(system.ramBytes)}${sticks.length
                  ? ` · ${sticks.length} × ${fmtBytes(sticks[0].Capacity)}${sticks[0].ConfiguredClockSpeed ? ` @ ${sticks[0].ConfiguredClockSpeed} MT/s` : ""}`
                  : ""}`],
                [L("Gráficas", "Graphics"),
                  asList(system.gpus).map((g) => `${g.Name}${g.DriverVersion ? ` (${g.DriverVersion})` : ""}`).join(" · ") || "—"],
                [L("Placa base", "Motherboard"), board ? `${board.Manufacturer} ${board.Product}` : "—"],
                ["BIOS", bios ? `${bios.Manufacturer} ${bios.SMBIOSBIOSVersion}` : "—"],
                ["Windows", os ? `${os.Caption} (${os.Version}, build ${os.BuildNumber})` : `build ${system.windowsBuild}`],
                [L("Batería / cargador", "Battery / charger"), batteryText],
              ];
              return <>
                <dl className="gaming-kv">
                  {kv.map(([k, v]) => <div key={k} className="gaming-kv-row">
                    <dt>{k}</dt><dd>{v}</dd>
                  </div>)}
                </dl>
                {asList(system.volumes).map((v) => (
                  <Row key={v.DeviceID} label={v.DeviceID}
                    hint={L(`${fmtBytes(v.FreeSpace)} libres de ${fmtBytes(v.Size)}`,
                      `${fmtBytes(v.FreeSpace)} free of ${fmtBytes(v.Size)}`)} stacked>
                    <div className="gaming-bar" aria-hidden="true">
                      <i style={{ width: v.Size ? `${100 * (1 - v.FreeSpace / v.Size)}%` : "0%" }} />
                    </div>
                  </Row>
                ))}
                {asList(system.disks).map((d) => (
                  <Row key={d.FriendlyName} label={d.FriendlyName}
                    hint={`${d.MediaType} · ${fmtBytes(d.Size)}`}>
                    <span className="gaming-badge">
                      {d.HealthStatus === "Healthy" ? L("Sano", "Healthy") : d.HealthStatus}
                    </span>
                  </Row>
                ))}
                {issues.length === 0
                  ? <p className="card-note">✓ {L("Windows no informa de ningún dispositivo con errores.",
                      "Windows reports no devices with errors.")}</p>
                  : issues.map((d, i) => (
                    <Row key={i} label={d.Name}
                      hint={`${d.PNPClass} · ${L("código de error", "error code")} ${d.ConfigManagerErrorCode}`}>
                      <span className="gaming-badge" data-risk="alto">⚠</span>
                    </Row>
                  ))}
              </>;
            })()}
      </Card>
      {analysisCard(false)}
    </>)}

    {panel("restaurar", <>
      <Card id="gaming-restore-point" title={L("Punto de restauración", "Restore point")}
        hint={L("Se intenta de verdad y se te dice si Windows lo creó o por qué no. Que se cree antes de aplicar grupos se controla en Ajustes.",
          "Really attempted; you are told whether Windows created it or why not. Creating one before applying groups is controlled in Settings.")}>
        <div className="gaming-actions">
          <button type="button" className="tonal-button" disabled={busy}
            onClick={() => void run({ command: "restore-point" }, (r) => r.ok === true
              ? L("Punto de restauración creado.", "Restore point created.")
              : `${L("Punto de restauración NO creado", "Restore point NOT created")}: ${restoreReasonText(r)}`)}>
            {L("Crear punto de restauración ahora", "Create restore point now")}
          </button>
          <button type="button" className="tonal-button" disabled={busy}
            onClick={() => void fixRestoreService()}>
            {L("Habilitar servicio y crear punto", "Enable service and create point")}
          </button>
        </div>
        <p className="card-note">{L("Si Windows dice que el servicio está deshabilitado, el segundo botón lo habilita (inicio manual), activa la Protección del sistema en C: y crea el punto, con tu confirmación y UAC. Nada se hace solo.",
          "If Windows says the service is disabled, the second button enables it (manual start), turns on System Protection on C: and creates the point, with your confirmation and UAC. Nothing happens on its own.")}</p>
      </Card>

      <Card id="gaming-history" title={L("Historial y restauración", "History and restore")}
        hint={L("Todo lo que Novanner aplicó, con su valor anterior guardado antes de escribir. Restaurar devuelve el valor exacto (o borra el que no existía) y lo verifica releyendo.",
          "Everything Novanner applied, with its previous value saved before writing. Restore puts back the exact value (or deletes one that did not exist) and verifies by re-reading.")}>
        {status.changes.length === 0
          ? <p className="card-note">{L("Todavía no hay cambios aplicados por Novanner. El historial se llenará cuando Novanner aplique un cambio real: cada ajuste guarda aquí su valor anterior antes de escribir, para poder restaurarlo. Si un perfil dice «ya estaban», no hubo cambio y no se guarda nada.",
              "No changes applied by Novanner yet. History will fill when Novanner applies a real change: each tweak saves its previous value here before writing, so it can be restored. If a profile says “already on”, nothing changed and nothing is saved.")}</p>
          : status.changes.map((c) => (
            <Row key={c.id} label={changeLabel(c.id)}
              hint={`${new Date(c.applied_at).toLocaleString()} · ${c.count} ${L("valores", "values")} · ${c.status}${c.error ? ` · ${c.error}` : ""}`}>
              <button type="button" className="tonal-button" disabled={busy}
                onClick={() => void run({ command: "restore-tweak", id: c.id },
                  () => `${changeLabel(c.id)}: ${L("restaurado.", "restored.")}`)}>
                {L("Restaurar", "Restore")}
              </button>
            </Row>
          ))}
        {status.changes.length > 0 ? <div className="gaming-actions">
          <button type="button" className="tonal-button" disabled={busy}
            onClick={() => void run({ command: "restore-all" }, (r) => {
              const failed = (r.failed as { id: string; error: string }[] | undefined) ?? [];
              return failed.length
                ? `${L("Fallaron", "Failed")}: ${failed.map((f) => `${f.id} (${f.error})`).join(", ")}`
                : L("Todo restaurado a como estaba.", "Everything restored as it was.");
            })}>
            {L("Restaurar todo", "Restore everything")}
          </button>
        </div> : null}
      </Card>
    </>)}

    {panel("ajustes", <>
      <Card id="gaming-settings" title={L("Ajustes de Gaming", "Gaming settings")}
        hint={L("Solo opciones de Rendimiento/Gaming: atajos y comportamiento. Los ajustes generales de Novanner siguen en su sección, sin duplicar.",
          "Only Performance/Gaming options: hotkeys and behaviour. Novanner's general settings stay in their section, not duplicated.")}>
        <Row label={L("Punto de restauración antes de aplicar grupos", "Restore point before applying groups")}
          hint={L("Se intenta de verdad y se te dice si Windows lo creó o por qué no.", "Really attempted; you are told whether Windows created it or why not.")}>
          <Toggle label={L("Punto de restauración", "Restore point")} checked={restorePointFirst} onChange={setRestorePointFirst} />
        </Row>
        <Row label={L("Recordar la última subpestaña", "Remember the last sub-tab")}
          hint={L("Al volver a Rendimiento/Gaming se abre la subpestaña que dejaste; si lo apagas, siempre Resumen.",
            "Returning to Performance/Gaming reopens the sub-tab you left; off always opens Overview.")}>
          <Toggle label={L("Recordar subpestaña", "Remember sub-tab")} checked={rememberTab}
            onChange={(v) => onGaming(v ? { rememberTab: true, lastTab: tab } : { rememberTab: false })} />
        </Row>
        <Row label={L("Atajo FPS mostrar/ocultar", "FPS show/hide hotkey")} stacked>
          <input className="text-input wide" value={overlay.fps.hotkey}
            aria-label={L("Atajo FPS", "FPS hotkey")}
            onChange={(e) => onGaming({ fps: { hotkey: e.target.value } })} />
        </Row>
        <Row label={L("Atajo mira mostrar/ocultar", "Crosshair show/hide hotkey")} stacked>
          <input className="text-input wide" value={overlay.crosshair.hotkey}
            aria-label={L("Atajo de mira", "Crosshair hotkey")}
            onChange={(e) => onGaming({ crosshair: { hotkey: e.target.value } })} />
        </Row>
        <p className="card-note">
          {L("Formato de atajo: ctrl+alt+f, alt+shift+f9… Vacío = sin atajo. FPS y mira vienen apagados por defecto y nunca se activan solos.",
            "Hotkey format: ctrl+alt+f, alt+shift+f9… Empty = no hotkey. FPS and crosshair are off by default and never auto-start.")}
        </p>
      </Card>
    </>)}
    {dialog ? (
      <div className="nova-dialog-backdrop" role="presentation"
        onClick={() => { dialog.resolve(false); setDialog(null); }}
        onKeyDown={(e) => { if (e.key === "Escape") { dialog.resolve(false); setDialog(null); } }}>
        <div className="nova-dialog" role="alertdialog" aria-modal="true"
          aria-label={dialog.title} onClick={(e) => e.stopPropagation()}>
          <div className="nova-dialog-brand">Novanner by TonyMorony</div>
          <h2>{dialog.title}</h2>
          <div className="nova-dialog-body">{dialog.body}</div>
          <div className="nova-dialog-actions">
            <button type="button" className="nova-dialog-cancel" autoFocus={dialog.danger}
              onClick={() => { dialog.resolve(false); setDialog(null); }}>
              {L("Cancelar", "Cancel")}
            </button>
            {dialog.extraLabel ? (
              <button type="button" className="nova-dialog-cancel"
                onClick={() => { dialog.resolve("extra"); setDialog(null); }}>
                {dialog.extraLabel}
              </button>
            ) : null}
            <button type="button" className="nova-dialog-confirm" data-danger={dialog.danger === true}
              autoFocus={!dialog.danger}
              onClick={() => { dialog.resolve(true); setDialog(null); }}>
              {dialog.confirmLabel}
            </button>
          </div>
        </div>
      </div>
    ) : null}
  </div>;
}
