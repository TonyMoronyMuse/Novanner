import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import {
  performanceDebloatStatus, performanceHelper, performanceStatus,
  type PerfDebloatStatus, type PerfStatus, type PerfTweak,
} from "./config";
import { Card, NovaDialog, Row, Toggle } from "./controls";
import type { Texts } from "./i18n";

/** 0.7.1: sección Rendimiento — «Lo que Novanner ya reemplaza» y
 * «Recomendado por Nova (procesos y servicios)».
 *
 * Mismo motor que Gaming/Bear (catálogo, historial SQLite guardado
 * antes de escribir, verificación releyendo, helper elevado de lista
 * cerrada): los ajustes que ya existían se reusan por su id
 * (widgets-off, telemetry, background-apps, edge-background-off,
 * search-indexer, xbox-services) y su estado es el mismo aquí y en
 * Gaming › Optimizar. Nada viene activado ni se aplica solo: cada
 * interruptor o grupo pide confirmación propia de Novanner, lo
 * delicado lleva candado 🔒 con confirmación armada, y Restaurar
 * devuelve el valor/tipo de inicio anterior exacto. */

export interface RendimientoItem {
  id: string;
  /** Por qué entra / qué reemplaza, y qué se pierde. */
  es: string;
  en: string;
  /** Ya existía en el catálogo Bear/Gaming: mismo id, mismo estado. */
  reused?: boolean;
}

export const REEMPLAZA: RendimientoItem[] = [
  {
    id: "widgets-off", reused: true,
    es: "Reemplazo: los widgets y el clima de Novanner. Pierdes: el botón y el panel de noticias de Windows (eso es justo lo que se apaga); su proceso puede seguir hasta que cierres sesión.",
    en: "Replacement: Novanner's own widgets and weather. You lose: the Windows Widgets button and news board (exactly what gets turned off); its process may keep running until you sign out.",
  },
  {
    id: "busqueda-web-inicio-off",
    es: "Reemplazo: el launcher de Novanner busca tus apps sin salir a Internet. Pierdes: resultados web y destacados dentro de la búsqueda de Windows; la búsqueda local sigue.",
    en: "Replacement: Novanner's launcher finds your apps without going online. You lose: web results and highlights inside Windows Search; local search stays.",
  },
  {
    id: "busqueda-barra-off",
    es: "Reemplazo: la barra de Novanner y su launcher. Pierdes: el cuadro de búsqueda si vuelves a la barra de Windows; Win+S sigue funcionando.",
    en: "Replacement: Novanner's bar and launcher. You lose: the search box if you go back to the Windows taskbar; Win+S still works.",
  },
  {
    id: "copilot-barra-off",
    es: "Reemplazo: tu asistente ya vive en Novanner, no en la barra de Windows. Pierdes: Copilot de Windows para tu usuario hasta restaurar (no se desinstala nada).",
    en: "Replacement: your assistant already lives in Novanner, not in the Windows taskbar. You lose: Windows Copilot for your user until you restore (nothing is uninstalled).",
  },
  {
    id: "chat-barra-off",
    es: "Reemplazo: la barra de Novanner. Pierdes: solo el botón Chat de la barra de Windows; Teams sigue instalado.",
    en: "Replacement: Novanner's bar. You lose: only the Chat button on the Windows taskbar; Teams stays installed.",
  },
  {
    id: "recomendaciones-inicio-off",
    es: "Reemplazo: el launcher de Novanner, sin anuncios. Pierdes: las recomendaciones y avisos del menú Inicio de Windows.",
    en: "Replacement: Novanner's launcher, with no ads. You lose: recommendations and notices in the Windows Start menu.",
  },
  {
    id: "copilot-avisos-off",
    es: "Reemplazo: tu asistente ya vive en Novanner. Pierdes: los avisos y el anclaje de Copilot en la barra de Windows; la app Copilot se quita abajo, en el debloat, si quieres.",
    en: "Replacement: your assistant already lives in Novanner. You lose: Copilot nudges and its taskbar pin; the Copilot app itself is removed below, in debloat, if you want.",
  },
];

export const NOVA_SERVICIOS: RendimientoItem[] = [
  {
    id: "telemetry", reused: true,
    es: "Por qué: DiagTrack y dmwappushservice envían datos de uso y despiertan disco y red en segundo plano. Pierdes: nada que uses; Windows deja de mandar telemetría opcional.",
    en: "Why: DiagTrack and dmwappushservice send usage data and wake disk and network in the background. You lose: nothing you use; Windows stops sending optional telemetry.",
  },
  {
    id: "background-apps", reused: true,
    es: "Por qué: las apps de la Microsoft Store dejan de quedarse corriendo ocultas. Pierdes: sus notificaciones pueden llegar solo al abrirlas.",
    en: "Why: Microsoft Store apps stop staying open hidden. You lose: their notifications may only arrive when you open them.",
  },
  {
    id: "edge-background-off", reused: true,
    es: "Por qué: Edge deja de precargarse al iniciar sesión y de seguir abierto tras cerrarlo (varios procesos y RAM). Pierdes: Edge tardará un poco más en abrir la primera vez y dirá «administrado por tu organización».",
    en: "Why: Edge stops preloading at sign-in and staying open after you close it (several processes and RAM). You lose: Edge opens a bit slower the first time and will say \"managed by your organization\".",
  },
  {
    id: "search-indexer", reused: true,
    es: "Por qué: el indexador (WSearch) en manual deja de leer disco en segundo plano; tu launcher no lo necesita para encontrar apps. Pierdes: la búsqueda de archivos de Windows será más lenta. No se apaga del todo: arranca si algo lo pide.",
    en: "Why: the indexer (WSearch) on demand stops reading the disk in the background; your launcher does not need it to find apps. You lose: Windows file search gets slower. It is not fully off: it starts if something asks.",
  },
  {
    id: "xbox-services", reused: true,
    es: "Por qué: los servicios de Xbox (incluido el de accesorios) pasan a manual: arrancan solo si un juego de Xbox/Game Pass los pide. Pierdes: nada si no juegas en Xbox; si juegas, arrancarán al abrir el juego.",
    en: "Why: Xbox services (including the accessory one) go on demand: they start only if an Xbox/Game Pass game asks. You lose: nothing if you do not play on Xbox; if you do, they start when the game opens.",
  },
  {
    id: "sugerencias-windows-off",
    es: "Por qué: Windows deja de descargar sugerencias y contenido promocionado. Pierdes: los consejos y anuncios de Windows (nadie los echa de menos).",
    en: "Why: Windows stops downloading suggestions and promoted content. You lose: Windows tips and ads (nobody misses them).",
  },
  {
    id: "mapas-manual",
    es: "Por qué: MapsBroker deja de actualizar mapas sin conexión que no usas. Pierdes: nada; si una app de mapas lo necesita, arranca solo.",
    en: "Why: MapsBroker stops updating offline maps you do not use. You lose: nothing; if a maps app needs it, it starts on its own.",
  },
  {
    id: "fax-off",
    es: "Por qué: el servicio Fax no hace nada en tu laptop salvo existir. Pierdes: enviar faxes desde Windows hasta restaurar. Tu impresora y LightBurn no se tocan.",
    en: "Why: the Fax service does nothing on your laptop but exist. You lose: sending faxes from Windows until you restore. Your printer and LightBurn are untouched.",
  },
  {
    id: "registro-remoto-off",
    es: "Por qué: cierra una puerta de red que no usas (registro editable desde otro equipo). Pierdes: administración remota del registro, que en casa no necesitas.",
    en: "Why: closes a network door you do not use (registry editable from another computer). You lose: remote registry administration, which you do not need at home.",
  },
  {
    id: "demo-tienda-off",
    es: "Por qué: Retail Demo es el modo escaparate para tiendas. Pierdes: nada en una laptop personal.",
    en: "Why: Retail Demo is the shop-window mode for stores. You lose: nothing on a personal laptop.",
  },
  {
    id: "sugerencias-finas-off",
    es: "Por qué: complementa el de sugerencias de arriba con la bienvenida tras actualizar, consejos de bloqueo y la instalación automática de apps promocionadas. Pierdes: que Windows te instale apps sugeridas solo.",
    en: "Why: complements the suggestions tweak above with the post-update welcome, lock-screen tips and automatic promoted-app installs. You lose: Windows installing suggested apps by itself.",
  },
  {
    id: "anuncios-explorador-off",
    es: "Por qué: anuncios de OneDrive en el Explorador, apps promocionadas al compartir y notificaciones sugeridas. Pierdes: los recordatorios de copia de seguridad de Windows.",
    en: "Why: OneDrive ads in Explorer, promoted apps when sharing and suggested notifications. You lose: Windows backup reminders.",
  },
  {
    id: "id-publicidad-off",
    es: "Por qué: tu ID de publicidad y las experiencias a medida con tu diagnóstico, apagados. Pierdes: anuncios «relevantes» (nadie los echa de menos).",
    en: "Why: your advertising ID and tailored experiences from your diagnostics, off. You lose: \"relevant\" ads (nobody misses them).",
  },
  {
    id: "escritura-voz-telemetria-off",
    es: "Por qué: tu voz y tu escritura dejan de alimentar la personalización de Microsoft. Pierdes: dictado en línea y aprendizaje de escritura a mano hasta restaurar.",
    en: "Why: your voice and typing stop feeding Microsoft personalization. You lose: online dictation and handwriting learning until you restore.",
  },
  {
    id: "actividad-inicio-off",
    es: "Por qué: Windows deja de registrar qué apps abres y de pedirte comentarios. Pierdes: recomendaciones de Inicio basadas en tu uso.",
    en: "Why: Windows stops recording which apps you launch and asking for feedback. You lose: usage-based Start recommendations.",
  },
  {
    id: "informes-errores-off",
    es: "Por qué: WerSvc deja de recoger y enviar informes de fallos a Microsoft. Pierdes: el envío automático de esos informes; nada más cambia.",
    en: "Why: WerSvc stops collecting and sending crash reports to Microsoft. You lose: automatic crash reporting; nothing else changes.",
  },
];


/** 0.8.6: «Optimización de RAM» — el inicio oculto que no sale en
 * Administrador de tareas › Aplicaciones de arranque: servicios en
 * automático de apps conocidas, entradas Run/RunOnce y tareas de
 * inicio de sesión, solo de esta lista curada. Detección real: si no
 * está instalado sale «no existe en esta PC» y no se puede aplicar.
 * Nada nace aplicado ni se aplica solo; cada interruptor pide
 * confirmación, lo delicado lleva candado 🔒, y Restaurar devuelve
 * el tipo de inicio / entrada / tarea anterior exacto. Nunca
 * Defender, drivers, red, Windows Update, audio, Bluetooth,
 * VBS/HVCI ni la cola de impresión. */
export const RAM_ITEMS: RendimientoItem[] = [
  { id: "sql-server-manual",
    es: "RAM aprox.: unos 400 MB en reposo en tu PC, el mayor de la lista. Pasa a Manual, nunca deshabilitado; si tu trabajo usa SQL Server, ábrelo a mano o restaura.",
    en: "Approx. RAM: about 400 MB at idle on your PC, the biggest on the list. Goes to Manual, never disabled; if your work uses SQL Server, start it by hand or restore." },
  { id: "nvidia-app-manual",
    es: "RAM aprox.: parte de los ~224 MB de NVIDIA Container en tu PC. Es la app/overlay, NO el driver ni el contenedor de pantalla: tu RTX no se toca. Si grabas con NVIDIA (Alt+Z), no lo actives.",
    en: "Approx. RAM: part of NVIDIA Container's ~224 MB on your PC. It is the app/overlay, NOT the driver nor the display container: your RTX is untouched. If you record with NVIDIA (Alt+Z), do not enable it." },
  { id: "nvidia-telemetria-manual",
    es: "RAM aprox.: decenas de MB y despertares de red. Solo telemetría/red de la app; el driver gráfico y NVDisplay quedan intactos.",
    en: "Approx. RAM: tens of MB and network wake-ups. Only app telemetry/network; the graphics driver and NVDisplay stay intact." },
  { id: "powertoys-inicio-off",
    es: "RAM aprox.: ~207 MB entre sus procesos en tu PC. Su arranque es una tarea programada (por eso no sale en Aplicaciones de arranque); atajos y módulos esperan a que abras PowerToys.",
    en: "Approx. RAM: ~207 MB across its processes on your PC. Its startup is a scheduled task (why it hides from Startup apps); shortcuts and modules wait until you open PowerToys." },
  { id: "search-indexer", reused: true,
    es: "RAM aprox.: el indexador en segundo plano. Ya existía: el indexador WSearch en manual, mismo ajuste que en Recomendado por Nova y Gaming, sin duplicar. La búsqueda de archivos de Windows será más lenta; tu launcher no lo necesita.",
    en: "Approx. RAM: the background indexer. Already existed: the WSearch indexer on demand, same tweak as in Recommended by Nova and Gaming, not duplicated. Windows file search gets slower; your launcher does not need it." },
  { id: "buscar-ventana-off",
    es: "RAM aprox.: unos 129 MB y 7 procesos en tu PC. Es la ventana Buscar (SearchHost), distinta del indexador WSearch de arriba: al aplicar se termina solo SearchHost, sin reiniciar ni tocar Explorer. No se rompen el Explorador de archivos ni el Inicio de Novanner; pierdes la búsqueda de Windows (Win/Win+S) mientras esté apagado: si Windows lo relanza, Novanner lo vigila y lo desaparece en cuanto nace. Restaurar lo deja exactamente como estaba y apaga la vigilancia.",
    en: "Approx. RAM: about 129 MB and 7 processes on your PC. It is the Search window (SearchHost), different from the WSearch indexer above: applying terminates only SearchHost, without restarting or touching Explorer. File Explorer and Novanner's Start do not break; you lose Windows Search (Win/Win+S) while off: if Windows relaunches it, Novanner watches for it and makes it disappear as soon as it starts. Restore leaves it exactly as it was and turns the watch off." },
  { id: "adobe-inicio-off",
    es: "RAM aprox.: 100-300 MB entre procesos de Creative Cloud. Run + tareas guardados exactos; Acrobat deja de buscar actualizaciones solo (ojo, seguridad).",
    en: "Approx. RAM: 100-300 MB across Creative Cloud processes. Run + tasks saved exactly; Acrobat stops checking for updates by itself (mind security)." },
  { id: "adobe-servicios-manual",
    es: "RAM aprox.: decenas de MB. Vigilantes de actualización/genuinidad de Adobe a Manual; tu sesión no se toca.",
    en: "Approx. RAM: tens of MB. Adobe update/genuineness watchers to Manual; your session is untouched." },
  { id: "lenovo-vantage-manual",
    es: "RAM aprox.: decenas de MB entre Vantage e ImController. Las teclas Fn son otro servicio y no se tocan; Vantage puede tardar al abrir.",
    en: "Approx. RAM: tens of MB across Vantage and ImController. Fn keys are a different service, untouched; Vantage may be slow to open." },
  { id: "lenovo-udc-manual",
    es: "RAM aprox.: decenas de MB. Nube/telemetría de Lenovo (UDCService) a Manual; no es un driver de tu hardware.",
    en: "Approx. RAM: tens of MB. Lenovo cloud/telemetry (UDCService) to Manual; it is not a driver for your hardware." },
  { id: "google-play-games-manual",
    es: "RAM aprox.: decenas de MB en reposo. Juegos Android en PC solo cuando los abres.",
    en: "Approx. RAM: tens of MB at idle. Android games on PC only when you open them." },
  { id: "solidworks-visualize-manual",
    es: "RAM aprox.: decenas de MB esperando renders. SOLIDWORKS abre igual; la cola puede pedir el servicio al renderizar.",
    en: "Approx. RAM: tens of MB waiting for renders. SOLIDWORKS opens the same; the queue may ask for the service when rendering." },
  { id: "onedrive-inicio-off",
    es: "RAM aprox.: decenas de MB. Sin sincronización automática hasta abrir OneDrive a mano.",
    en: "Approx. RAM: tens of MB. No automatic sync until you open OneDrive by hand." },
  { id: "google-drive-inicio-off",
    es: "RAM aprox.: decenas de MB. Drive no monta ni sincroniza hasta abrirlo a mano.",
    en: "Approx. RAM: tens of MB. Drive does not mount or sync until opened by hand." },
  { id: "teams-inicio-off",
    es: "RAM aprox.: 100 MB o más residente. Llamadas y mensajes solo con Teams abierto.",
    en: "Approx. RAM: 100 MB or more resident. Calls and messages only while Teams is open." },
  { id: "actualizadores-manual",
    es: "RAM aprox.: poco en reposo, pero despiertan disco/red. Chrome/Edge se actualizarán menos puntualmente solos: actualiza a mano. Windows Update no se toca.",
    en: "Approx. RAM: little at idle, but they wake disk/network. Chrome/Edge update less promptly by themselves: update by hand. Windows Update is untouched." },
  { id: "office-clicktorun-manual",
    es: "RAM aprox.: decenas de MB. Word/Excel arrancan el servicio a demanda; actualizaciones de Office pueden esperar.",
    en: "Approx. RAM: tens of MB. Word/Excel start the service on demand; Office updates may wait." },
  { id: "docker-manual",
    es: "RAM aprox.: de lo que más come en reposo si está instalado. Docker Desktop tardará más en arrancar.",
    en: "Approx. RAM: among the biggest idle users if installed. Docker Desktop takes longer to start." },
  { id: "steam-servicio-manual",
    es: "RAM aprox.: poco; un residente menos sin jugar. Steam lo arranca al instalar/actualizar.",
    en: "Approx. RAM: little; one less resident while not playing. Steam starts it when installing/updating." },
  { id: "epic-servicio-manual",
    es: "RAM aprox.: poco en reposo; un proceso residente menos mientras no juegas a nada de Epic.",
    en: "Approx. RAM: little at idle; one less resident process while you play nothing from Epic." },
  { id: "apple-servicios-manual",
    es: "RAM aprox.: decenas de MB. La sincronización con iPhone por cable puede necesitar restaurar.",
    en: "Approx. RAM: tens of MB. Wired iPhone sync may need this restored." },
  { id: "logitech-inicio-off",
    es: "RAM aprox.: poco; un comprobador de descargas menos al iniciar sesión. Periféricos intactos.",
    en: "Approx. RAM: little; one less download checker at sign-in. Peripherals untouched." },
];

/** 0.7.5: subpestañas de Rendimiento, mismo estilo que Gaming
 * (barra fija, scroll corto por panel) para no scrollear tanto. */
export const RENDIMIENTO_TABS = [
  { id: "general", es: "General", en: "General", icon: "M5 8h9m4 0h1M5 16h3m4 0h7M16 5v6M10 13v6" },
  { id: "reemplaza", es: "Lo que Novanner reemplaza", en: "What Novanner replaces", icon: "M4 10a8 8 0 1 1-1 6M4 4v6h6" },
  { id: "nova", es: "Recomendado por Nova", en: "Recommended by Nova", icon: "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8L12 3Z" },
  { id: "ram", es: "RAM", en: "RAM", icon: "M6 7h12v10H6zM9 7V4m6 3V4M9 20v-3m6 3v-3M6 11H3m18 0h-3M6 15H3m18 0h-3" },
  { id: "debloat", es: "Debloat", en: "Debloat", icon: "M5 21h14M7 21l1.5-9M17 21l-1.5-9M9 12V5h6v7M12 5V3" },
] as const;
export type RendimientoTab = typeof RENDIMIENTO_TABS[number]["id"];

/** Página Rendimiento con subpestañas: General (tarjetas que pasa
 * App), Reemplaza, Nova y Debloat. Última subpestaña persistida en
 * config; el buscador la pide escribiendo lastTab desde fuera. */
export function RendimientoPage({ t, es, lastTab, onTab, general }: {
  t: Texts; es: boolean; lastTab?: string;
  onTab: (id: RendimientoTab) => void; general: ReactNode;
}) {
  const valid = (v?: string): RendimientoTab =>
    RENDIMIENTO_TABS.some((x) => x.id === v) ? (v as RendimientoTab) : "general";
  const [tab, setTab] = useState<RendimientoTab>(() => valid(lastTab));
  const tabRef = useRef(tab);
  tabRef.current = tab;
  const selectTab = (id: RendimientoTab) => { setTab(id); onTab(id); };
  useEffect(() => {
    if (lastTab && lastTab !== tabRef.current) setTab(valid(lastTab));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lastTab]);
  const onTabKeys = (e: React.KeyboardEvent) => {
    const idx = RENDIMIENTO_TABS.findIndex((x) => x.id === tab);
    const next = e.key === "ArrowRight" ? (idx + 1) % RENDIMIENTO_TABS.length
      : e.key === "ArrowLeft" ? (idx - 1 + RENDIMIENTO_TABS.length) % RENDIMIENTO_TABS.length
      : e.key === "Home" ? 0
      : e.key === "End" ? RENDIMIENTO_TABS.length - 1
      : -1;
    if (next < 0) return;
    e.preventDefault();
    const id = RENDIMIENTO_TABS[next].id;
    selectTab(id);
    document.getElementById(`rendimiento-tab-${id}`)?.focus();
  };
  const panel = (id: RendimientoTab, children: ReactNode) => (
    <div key={id} id={`rendimiento-panel-${id}`} role="tabpanel"
      aria-labelledby={`rendimiento-tab-${id}`} className="gaming-panel"
      hidden={tab !== id}>
      {children}
    </div>
  );
  return (
    <div className="gaming-shell">
      <div className="gaming-tabs" role="tablist"
        aria-label={es ? "Subpestañas de Rendimiento" : "Performance sub-tabs"}
        onKeyDown={onTabKeys}>
        {RENDIMIENTO_TABS.map((x) => (
          <button key={x.id} type="button" role="tab" id={`rendimiento-tab-${x.id}`}
            className="gaming-tab" aria-selected={tab === x.id}
            aria-controls={`rendimiento-panel-${x.id}`}
            tabIndex={tab === x.id ? 0 : -1}
            onClick={() => selectTab(x.id)}>
            <svg className="gaming-tab-icon" viewBox="0 0 24 24" fill="none"
              stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"
              strokeLinejoin="round" aria-hidden="true">
              <path d={x.icon} />
            </svg>
            <span>{es ? x.es : x.en}</span>
          </button>
        ))}
      </div>
      {panel("general", general)}
      {/* Un solo RendimientoExtra montado: estado, selección de
          debloat y diálogo sobreviven al cambiar de subpestaña. */}
      <div id={tab === "general" ? undefined : `rendimiento-panel-${tab}`} role="tabpanel"
        aria-labelledby={`rendimiento-tab-${tab}`} className="gaming-panel"
        hidden={tab === "general"}>
        <RendimientoExtra t={t} es={es} tab={tab} />
      </div>
    </div>
  );
}

export function RendimientoExtra({ t, es, tab }: {
  t: Texts; es: boolean; tab: RendimientoTab;
}) {
  const [status, setStatus] = useState<PerfStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [armed, setArmed] = useState<string | null>(null);
  const [restorePointFirst, setRestorePointFirst] = useState(true);
  const [debloat, setDebloat] = useState<PerfDebloatStatus | null>(null);
  const [debloatSel, setDebloatSel] = useState<string[]>([]);
  const [dialog, setDialog] = useState<{
    title: string; body: string; confirmLabel: string; danger?: boolean;
    resolve: (ok: boolean) => void;
  } | null>(null);

  const L = (esText: string, enText: string) => (es ? esText : enText);

  const refresh = useCallback(async () => {
    try {
      setStatus(await performanceStatus());
      setError(null);
    } catch (e) {
      setError(String(e));
    }
    try {
      setDebloat(await performanceDebloatStatus());
    } catch {
      setDebloat(null);
    }
  }, []);

  // Carga perezosa: este componente solo se monta en Rendimiento.
  useEffect(() => { void refresh(); }, [refresh]);

  const askConfirm = (title: string, body: string, confirmLabel: string, danger = false) =>
    new Promise<boolean>((resolve) => setDialog({ title, body, confirmLabel, danger, resolve }));

  const tweak = (id: string): PerfTweak | undefined =>
    status?.tweaks.find((x) => x.id === id);
  const title = (x: PerfTweak) => (es ? x.es[0] : x.en[0]);
  const nameOf = (id: string) => {
    const x = tweak(id);
    return x ? title(x) : id;
  };
  const stateLabel = (x: PerfTweak) => ({
    applied: t.performanceStateApplied,
    native: t.performanceStateNative,
    off: t.performanceStateOff,
    unsupported: t.performanceStateUnsupported,
    failed: t.performanceStateFailed,
    pending: t.performanceStatePending,
  }[x.state]);

  /** Punto de restauración ofrecido como en perfiles: si Windows lo
   * rechaza, se dice el motivo que devuelva y Tony decide. */
  const maybeRestorePoint = async (): Promise<{ proceed: boolean; note: string }> => {
    if (!restorePointFirst) {
      return { proceed: true, note: L("Sin punto de restauración (interruptor apagado).",
        "No restore point (switch off).") };
    }
    const r = await performanceHelper({ command: "restore-point" })
      .catch((e) => ({ ok: false, message: String(e) } as Record<string, unknown>));
    if (r.ok === true) {
      return { proceed: true, note: L("Punto de restauración creado.", "Restore point created.") };
    }
    const reason = String(r.message ?? r.error ?? r.reason ?? "");
    const proceed = await askConfirm(
      L("Punto de restauración no creado", "Restore point not created"),
      `${reason}\n\n${L("¿Aplicar de todos modos? El historial de Novanner se guarda igual, antes de escribir, y puedes restaurar cada ajuste a su valor anterior.",
        "Apply anyway? Novanner's history is still saved before writing, and you can restore each tweak to its previous value.")}`,
      L("Aplicar de todos modos", "Apply anyway"),
    );
    return {
      proceed,
      note: `${L("Punto de restauración NO creado", "Restore point NOT created")}${reason ? ` (${reason})` : ""}.`,
    };
  };

  const applyIds = async (ids: string[]) => {
    if (ids.length === 0 || busy) return;
    const gated = ids.filter((id) => tweak(id)?.gated);
    const names = ids.map((id) => `• ${nameOf(id)}${gated.includes(id) ? " 🔒" : ""}`).join("\n");
    const ok = await askConfirm(
      L("Desactivar en Windows", "Turn off in Windows"),
      `${L("Se desactivará", "Will turn off")}:\n${names}\n\n${L(
        ids.includes("buscar-ventana-off")
          ? "Novanner pedirá permiso de administrador (UAC) solo para esto, guardará el valor anterior en su historial antes de escribir y verificará releyendo. Restaurar devuelve cada ajuste a como estaba. Nada se borra; el único proceso que se termina es SearchHost.exe (la ventana Buscar), nunca Explorer, y mientras el ajuste siga aplicado Novanner lo vigila para que no vuelva a quedarse residente."
          : "Novanner pedirá permiso de administrador (UAC) solo para esto, guardará el valor anterior en su historial antes de escribir y verificará releyendo. Restaurar devuelve cada ajuste a como estaba. Nada se borra y ningún proceso se mata a la fuerza.",
        ids.includes("buscar-ventana-off")
          ? "Novanner will ask for admin permission (UAC) only for this, save the previous value in its history before writing and verify by re-reading. Restore returns each tweak to how it was. Nothing is deleted; the only process terminated is SearchHost.exe (the Search window), never Explorer, and while the tweak stays applied Novanner watches for it so it never stays resident again."
          : "Novanner will ask for admin permission (UAC) only for this, save the previous value in its history before writing and verify by re-reading. Restore returns each tweak to how it was. Nothing is deleted and no process is force-killed.")}${
        gated.length ? `\n\n⚠ ${L("Incluye ajustes con candado (🔒).", "Includes gated tweaks (🔒).")}` : ""}`,
      gated.length
        ? L("Confirmo, desactivar con candado", "I confirm, turn off gated")
        : L("Desactivar", "Turn off"),
    );
    if (!ok) { setArmed(null); return; }
    setBusy(true);
    setMessage(null);
    try {
      const point = await maybeRestorePoint();
      if (!point.proceed) {
        setMessage(point.note);
        return;
      }
      const r = await performanceHelper({ command: "apply-tweaks", ids });
      const applied = (r.applied as string[] | undefined) ?? [];
      const already = (r.already as string[] | undefined) ?? [];
      const failed = (r.failed as { id: string; error: string }[] | undefined) ?? [];
      const reboot = r.reboot === "restart"
        ? L(" Reinicia Windows para el efecto completo.", " Restart Windows for the full effect.")
        : r.reboot === "relogin"
          ? L(" Cierra sesión y vuelve a entrar para el efecto completo.", " Sign out and back in for the full effect.")
          : "";
      setMessage(`${point.note} ${L("Desactivados", "Turned off")}: ${applied.length}${
        applied.length ? ` (${applied.map(nameOf).join(", ")})` : ""}.${
        already.length ? ` ${L("Ya estaban", "Already on")}: ${already.map(nameOf).join(", ")}.` : ""}${
        failed.length ? ` ${L("Fallaron", "Failed")}: ${failed.map((f) => `${nameOf(f.id)} (${f.error})`).join(", ")}.` : ""}${reboot}`);
    } catch (e) {
      setMessage(String(e));
    } finally {
      setBusy(false);
      setArmed(null);
      await refresh();
    }
  };

  const restoreIds = async (ids: string[]) => {
    if (ids.length === 0 || busy) return;
    const names = ids.map((id) => `• ${nameOf(id)}`).join("\n");
    const ok = await askConfirm(
      L("Restaurar en Windows", "Restore in Windows"),
      `${L("Volverá a su valor anterior", "Will return to its previous value")}:\n${names}`,
      L("Restaurar", "Restore"),
    );
    if (!ok) return;
    setBusy(true);
    setMessage(null);
    try {
      const done: string[] = [];
      const failed: string[] = [];
      for (const id of ids) {
        try {
          await performanceHelper({ command: "restore-tweak", id });
          done.push(nameOf(id));
        } catch (e) {
          failed.push(`${nameOf(id)} (${String(e)})`);
        }
      }
      setMessage(`${L("Restaurados", "Restored")}: ${done.length}${
        done.length ? ` (${done.join(", ")})` : ""}.${
        failed.length ? ` ${L("Fallaron", "Failed")}: ${failed.join(", ")}.` : ""}`);
    } finally {
      setBusy(false);
      setArmed(null);
      await refresh();
    }
  };

  /** 0.7.4 debloat: desinstalar apps preinstaladas de la lista
   * curada. Confirmación con nombres exactos; historial antes de
   * desinstalar y verificación releyendo en el helper. Sin
   * restauración automática: volver es Microsoft Store. */
  const debloatRemove = async () => {
    const apps = (debloat?.apps ?? []).filter(
      (a) => debloatSel.includes(a.id) && a.installed === true);
    if (apps.length === 0 || busy) return;
    const names = apps.map((a) => `• ${a.name} (${a.package})`).join("\n");
    const ok = await askConfirm(
      L("Desinstalar apps preinstaladas", "Uninstall preinstalled apps"),
      `${L("Se desinstalará para tu usuario", "Will uninstall for your user")}:\n${names}\n\n${L(
        "Novanner pedirá permiso de administrador (UAC) solo para esto, guardará en su historial el paquete exacto antes de desinstalar y verificará releyendo que ya no está. No hay restauración automática: para volver, se reinstala desde Microsoft Store. Solo tu usuario: un usuario nuevo o una actualización grande de Windows puede traerla de vuelta.",
        "Novanner will ask for admin permission (UAC) only for this, save the exact package in its history before uninstalling and verify by re-reading that it is gone. There is no automatic restore: to bring it back, reinstall from the Microsoft Store. Your user only: a new user or a big Windows update may bring it back.")}`,
      L("Confirmo, desinstalar", "I confirm, uninstall"),
      true,
    );
    if (!ok) return;
    setBusy(true);
    setMessage(null);
    try {
      const point = await maybeRestorePoint();
      if (!point.proceed) {
        setMessage(point.note);
        return;
      }
      const r = await performanceHelper({
        command: "debloat-remove", ids: apps.map((a) => a.id),
      });
      const nameOfApp = (id: string) =>
        debloat?.apps.find((a) => a.id === id)?.name ?? id;
      const removed = (r.removed as string[] | undefined) ?? [];
      const already = (r.already as string[] | undefined) ?? [];
      const failed = (r.failed as { id: string; error: string }[] | undefined) ?? [];
      setMessage(`${point.note} ${L("Desinstaladas", "Uninstalled")}: ${removed.length}${
        removed.length ? ` (${removed.map(nameOfApp).join(", ")})` : ""}.${
        already.length ? ` ${L("Ya no estaban", "Already gone")}: ${already.map(nameOfApp).join(", ")}.` : ""}${
        failed.length ? ` ${L("Fallaron", "Failed")}: ${failed.map((f) => `${nameOfApp(f.id)} (${f.error})`).join(", ")}.` : ""} ${
        L("Para volver: Microsoft Store.", "To bring one back: Microsoft Store.")}`);
      setDebloatSel([]);
    } catch (e) {
      setMessage(String(e));
    } finally {
      setBusy(false);
      await refresh();
    }
  };

  const itemRow = (item: RendimientoItem) => {
    const x = tweak(item.id);
    if (!x) return null;
    const on = x.state === "applied" || x.state === "native";
    const locked = busy || x.state === "unsupported" || x.state === "pending"
      // Ya estaba así en Windows: Novanner no lo tocó, no hay historial
      // que restaurar; el interruptor lo dice y no finge deshacerlo.
      || x.state === "native";
    return (
      <div key={item.id} className="rendimiento-item">
        <Row label={`${title(x)}${x.gated ? " 🔒" : ""}`}
          hint={`${es ? x.es[1] : x.en[1]} ${es ? item.es : item.en}`} stacked>
          <div className="gaming-badges">
            <span className="gaming-badge">{stateLabel(x)}</span>
            {x.gated ? <span className="gaming-badge" data-risk="alto">🔒 {t.performanceGated}</span> : null}
            {x.reboot !== "none" ? (
              <span className="gaming-badge">
                {x.reboot === "restart" ? t.performanceNeedsRestart : t.performanceNeedsRelogin}
              </span>
            ) : null}
            {item.reused ? <span className="gaming-badge">{t.performanceAlsoInGaming}</span> : null}
          </div>
          {es && x.note_es ? <p className="card-note">⚠ {x.note_es}</p> : null}
          {x.error ? <p className="card-note">{L("Error", "Error")}: {x.error}</p> : null}
          <div className="rendimiento-acciones">
            <Toggle label={title(x)} checked={on} disabled={locked}
              onChange={(next) => {
                if (!next) { void restoreIds([item.id]); return; }
                // Candado: primer toque arma, el botón confirma.
                if (x.gated && armed !== item.id) { setArmed(item.id); return; }
                void applyIds([item.id]);
              }} />
            {armed === item.id ? (
              <button type="button" className="tonal-button" disabled={busy}
                onClick={() => void applyIds([item.id])}>
                {L("Confirmo, desactivar con candado 🔒", "I confirm, turn off gated 🔒")}
              </button>
            ) : null}
            {x.state === "failed" ? (
              <span className="card-note">{L("Quedó marcado como fallido en el historial: enciende el interruptor para reintentar.",
                "It stayed marked as failed in history: flip the switch to retry.")}</span>
            ) : null}
          </div>
          {armed === item.id ? (
            <p className="card-note">{L(
              "Este ajuste lleva candado: lee qué se pierde antes de confirmar. Queda en el historial y se restaura a su valor anterior.",
              "This tweak is gated: read what you lose before confirming. It goes to history and restores to its previous value.")}</p>
          ) : null}
        </Row>
      </div>
    );
  };

  const listBody = (items: RendimientoItem[]) => {
    const pendingIds = items
      .filter((item) => {
        const x = tweak(item.id);
        return x && (x.state === "off" || x.state === "failed");
      })
      .map((item) => item.id);
    const appliedIds = items
      .filter((item) => tweak(item.id)?.state === "applied")
      .map((item) => item.id);
    return <>
      {status === null && !error ? <Row label={t.performanceLoading}><span /></Row> : null}
      {items.map(itemRow)}
      {status !== null ? (
        <Row label={L("En grupo", "As a group")} stacked>
          <div className="rendimiento-acciones">
            <button type="button" className="tonal-button"
              disabled={busy || pendingIds.length === 0}
              onClick={() => void applyIds(pendingIds)}>
              {t.performanceApplyGroup} ({pendingIds.length})
            </button>
            <button type="button" className="tonal-button"
              disabled={busy || appliedIds.length === 0}
              onClick={() => void restoreIds(appliedIds)}>
              {t.performanceRestoreGroup} ({appliedIds.length})
            </button>
          </div>
        </Row>
      ) : null}
    </>;
  };

  const debloatCard = (
    <Card id="performance-debloat"
      title={L("Apps preinstaladas (debloat)", "Preinstalled apps (debloat)")}
      hint={L("Lista curada y segura de bloat de Microsoft y terceros (ideas de WinUtil, Win11Debloat y Sophia Script, MIT; la desinstalación es la oficial de Windows, sin scripts externos). Nada viene marcado: marca las que quieras y confirma con sus nombres exactos. No hay restauración automática: volver es reinstalar desde Microsoft Store. Nunca componentes del sistema ni apps que usas (Spotify, Netflix, Chrome, LightBurn…).",
        "Curated safe list of Microsoft and third-party bloat (ideas from WinUtil, Win11Debloat and Sophia Script, MIT; uninstalling uses Windows' own mechanism, no external scripts). Nothing is pre-checked: tick what you want and confirm with exact names. No automatic restore: bringing one back means reinstalling from the Microsoft Store. Never system components or apps you use (Spotify, Netflix, Chrome, LightBurn…).")}>
      {debloat === null ? (
        <Row label={t.performanceLoading}><span /></Row>
      ) : <>
        {debloat.detectError ? (
          <p role="alert" className="card-note">
            {L("No se pudo detectar qué apps están instaladas", "Could not detect which apps are installed")}: {debloat.detectError}
          </p>
        ) : null}
        {debloat.apps.map((app) => {
          const state = app.installed === null
            ? L("Sin detectar", "Not detected")
            : app.installed
              ? L("Instalada", "Installed")
              : app.history?.status === "confirmed"
                ? L("Desinstalada por Novanner", "Uninstalled by Novanner")
                : L("No instalada", "Not installed");
          return (
            <div key={app.id} className="rendimiento-item">
              <Row label={app.name}
                hint={`${es ? app.es : app.en} (${app.package})`} stacked>
                <div className="gaming-badges">
                  <span className="gaming-badge">{state}</span>
                  {app.history?.status === "failed" ? (
                    <span className="gaming-badge" data-risk="alto">
                      {L("Falló antes", "Failed before")}{app.history.error ? `: ${app.history.error}` : ""}
                    </span>
                  ) : null}
                </div>
                <div className="rendimiento-acciones">
                  <Toggle label={app.name}
                    checked={debloatSel.includes(app.id)}
                    disabled={busy || app.installed !== true}
                    onChange={(next) => setDebloatSel((sel) =>
                      next ? [...sel, app.id] : sel.filter((x) => x !== app.id))} />
                  <span className="card-note">
                    {app.installed === true
                      ? L("Marcar para desinstalar", "Tick to uninstall")
                      : L("Nada que desinstalar", "Nothing to uninstall")}
                  </span>
                </div>
              </Row>
            </div>
          );
        })}
        <Row label={L("En grupo", "As a group")} stacked>
          <div className="rendimiento-acciones">
            <button type="button" className="tonal-button"
              disabled={busy || debloatSel.length === 0}
              onClick={() => void debloatRemove()}>
              {L("Desinstalar marcadas", "Uninstall ticked")} ({debloatSel.length})
            </button>
          </div>
        </Row>
      </>}
    </Card>
  );

  return <>
    <Card id="performance-restore-point">
      <Row label={t.performanceRestorePointFirst}>
        <Toggle label={t.performanceRestorePointFirst} checked={restorePointFirst}
          disabled={busy} onChange={setRestorePointFirst} />
      </Row>
    </Card>
    {message ? <p role="status" className="card-note">{message}</p> : null}
    {error ? <p role="alert" className="card-note">{error}</p> : null}
    {tab === "reemplaza" ? (
      <Card id="performance-replaces" title={t.performanceReplacesTitle} hint={t.performanceReplacesHint}>
        {listBody(REEMPLAZA)}
      </Card>
    ) : null}
    {tab === "nova" ? <>
      <Card id="performance-nova" title={t.performanceNovaTitle} hint={t.performanceNovaHint}>
        {listBody(NOVA_SERVICIOS)}
      </Card>
      <Card id="performance-excluded" title={t.performanceExcludedTitle}>
        <Row label={L("Sin tocar", "Left alone")} hint={t.performanceExcludedHint}><span /></Row>
      </Card>
    </> : null}
    {tab === "ram" ? <>
      <Card id="performance-ram"
        title={L("Optimización de RAM (inicio oculto)", "RAM optimization (hidden startup)")}
        hint={L("Lo que no sale en Administrador de tareas › Aplicaciones de arranque: servicios en automático de apps conocidas, entradas Run/RunOnce y tareas de inicio de sesión, solo de esta lista curada con nombre y explicación. Si algo no está instalado sale «no existe en esta PC» y no se puede aplicar. Nada nace aplicado ni se aplica solo: cada interruptor pide tu confirmación (lo delicado, candado 🔒 con doble confirmación), el estado anterior exacto se guarda en el historial antes de escribir y Restaurar lo devuelve tal cual. Los servicios pasan a Manual, no se deshabilitan, y ningún proceso se mata salvo la ventana Buscar (SearchHost), que se termina al aplicar y Novanner vigila mientras el ajuste siga aplicado para que Windows no la deje residente otra vez: el resto surte efecto completo al reiniciar o volver a iniciar sesión. Nunca se tocan Defender, drivers (incluido el contenedor de pantalla de NVIDIA), red, Windows Update, audio, Bluetooth, VBS/HVCI ni la cola de impresión.",
          "What does not show in Task Manager › Startup apps: automatic services from known apps, Run/RunOnce entries and logon tasks, only from this curated list with names and explanations. If something is not installed it shows as not on this PC and cannot be applied. Nothing starts applied or applies itself: each switch asks your confirmation (delicate ones are gated 🔒 with double confirmation), the exact previous state is saved to history before writing and Restore returns it as it was. Services go to Manual, not disabled, and no process is killed except the Search window (SearchHost), terminated on apply and watched by Novanner while the tweak stays applied so Windows never leaves it resident again: the rest takes full effect on restart or sign-in. Defender, drivers (including NVIDIA's display container), network, Windows Update, audio, Bluetooth, VBS/HVCI and the print spooler are never touched.")}>
        {listBody(RAM_ITEMS)}
      </Card>
    </> : null}
    {tab === "debloat" ? debloatCard : null}
    {dialog ? (
      <NovaDialog title={dialog.title} danger={dialog.danger}
        cancelLabel={L("Cancelar", "Cancel")} confirmLabel={dialog.confirmLabel}
        onCancel={() => { dialog.resolve(false); setDialog(null); }}
        onConfirm={() => { dialog.resolve(true); setDialog(null); }}>
        {dialog.body}
      </NovaDialog>
    ) : null}
  </>;
}
