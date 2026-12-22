import { useCallback, useEffect, useState } from "react";
import {
  performanceHelper, performanceStatus, type PerfStatus, type PerfTweak,
} from "./config";
import { Card, Row, Toggle } from "./controls";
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
    es: "Reemplazo: los widgets y el clima de Novanner. Pierdes: el panel de noticias de Windows y su navegador en segundo plano (eso es justo lo que se apaga).",
    en: "Replacement: Novanner's own widgets and weather. You lose: the Windows news board and its background web view (exactly what gets turned off).",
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
];

export function RendimientoExtra({ t, es }: { t: Texts; es: boolean }) {
  const [status, setStatus] = useState<PerfStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [armed, setArmed] = useState<string | null>(null);
  const [restorePointFirst, setRestorePointFirst] = useState(true);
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
        "Novanner pedirá permiso de administrador (UAC) solo para esto, guardará el valor anterior en su historial antes de escribir y verificará releyendo. Restaurar devuelve cada ajuste a como estaba. Nada se borra y ningún proceso se mata a la fuerza.",
        "Novanner will ask for admin permission (UAC) only for this, save the previous value in its history before writing and verify by re-reading. Restore returns each tweak to how it was. Nothing is deleted and no process is force-killed.")}${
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

  return <>
    <Card id="performance-restore-point">
      <Row label={t.performanceRestorePointFirst}>
        <Toggle label={t.performanceRestorePointFirst} checked={restorePointFirst}
          disabled={busy} onChange={setRestorePointFirst} />
      </Row>
    </Card>
    {message ? <p role="status" className="card-note">{message}</p> : null}
    {error ? <p role="alert" className="card-note">{error}</p> : null}
    <Card id="performance-replaces" title={t.performanceReplacesTitle} hint={t.performanceReplacesHint}>
      {listBody(REEMPLAZA)}
    </Card>
    <Card id="performance-nova" title={t.performanceNovaTitle} hint={t.performanceNovaHint}>
      {listBody(NOVA_SERVICIOS)}
    </Card>
    <Card id="performance-excluded" title={t.performanceExcludedTitle}>
      <Row label={L("Sin tocar", "Left alone")} hint={t.performanceExcludedHint}><span /></Row>
    </Card>
    {dialog ? (
      <div className="nova-dialog-backdrop" role="presentation"
        onClick={() => { dialog.resolve(false); setDialog(null); }}>
        <div className="nova-dialog" role="alertdialog" aria-modal="true" aria-label={dialog.title}
          onClick={(e) => e.stopPropagation()}>
          <div className="nova-dialog-brand">Novanner</div>
          <h2>{dialog.title}</h2>
          <div className="nova-dialog-body">{dialog.body}</div>
          <div className="nova-dialog-actions">
            <button type="button" className="nova-dialog-cancel"
              onClick={() => { dialog.resolve(false); setDialog(null); }}>
              {L("Cancelar", "Cancel")}
            </button>
            <button type="button" className="nova-dialog-confirm" data-danger={dialog.danger === true}
              onClick={() => { dialog.resolve(true); setDialog(null); }}>
              {dialog.confirmLabel}
            </button>
          </div>
        </div>
      </div>
    ) : null}
  </>;
}
