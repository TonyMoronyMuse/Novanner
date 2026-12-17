import { useCallback, useEffect, useRef, useState } from "react";
import {
  performanceBoostState, performanceBoostStop, performanceCleanScan, performanceHelper,
  performanceProcesses, performanceStatus,
  type PerfBoostState, type PerfCleanCategory, type PerfStatus, type PerfTweak,
} from "./config";
import { Card, Row, Toggle } from "./controls";

/** Rendimiento / Gaming: tweaks, Game Boost, limpieza e historial.
 *  Nada se aplica solo; lo peligroso lleva candado y confirmación extra.
 *  Motor basado en Bear Performance (Bear Client/Saayk, MIT). */
export function Gaming({ es }: { es: boolean }) {
  const [status, setStatus] = useState<PerfStatus | null>(null);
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
  const poll = useRef<number | undefined>(undefined);

  const L = (esText: string, enText: string) => (es ? esText : enText);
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

  useEffect(() => {
    void refresh();
    performanceProcesses().then(setProcesses).catch(() => setProcesses([]));
    poll.current = window.setInterval(() => {
      performanceBoostState().then(setBoost).catch(() => {});
    }, 2000);
    return () => window.clearInterval(poll.current);
  }, [refresh]);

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

  const maybeRestorePoint = async (): Promise<boolean> => {
    if (!restorePointFirst) return true;
    const r = await performanceHelper({ command: "restore-point" }).catch((e) => ({ ok: false, message: String(e) }));
    if (r.ok === true) {
      setMessage(String(r.message ?? L("Punto de restauración creado.", "Restore point created.")));
      return true;
    }
    return window.confirm(
      `${String(r.message ?? "")}\n\n${L("¿Aplicar de todos modos sin punto de restauración?", "Apply anyway without a restore point?")}`,
    );
  };

  const applyIds = async (ids: string[], withPoint = true) => {
    if (ids.length === 0) return;
    setBusy(true);
    try {
      if (withPoint && !(await maybeRestorePoint())) return;
    } finally {
      setBusy(false);
    }
    await run({ command: "apply-tweaks", ids }, (r) => {
      const applied = (r.applied as string[] | undefined) ?? [];
      const failed = (r.failed as { id: string; error: string }[] | undefined) ?? [];
      const reboot = r.reboot === "restart" ? L(" Reinicia Windows para que todo surta efecto.", " Restart Windows for everything to take effect.")
        : r.reboot === "relogin" ? L(" Cierra sesión y vuelve a entrar para que todo surta efecto.", " Sign out and back in for everything to take effect.") : "";
      return `${L("Aplicados", "Applied")}: ${applied.length}.` +
        (failed.length ? ` ${L("Fallaron", "Failed")}: ${failed.map((f) => `${f.id} (${f.error})`).join(", ")}.` : "") + reboot;
    });
  };

  const preset = async (name: "seguro" | "equilibrado" | "extremo") => {
    if (!status) return;
    const ids = status.presets[name].filter((id) => {
      const t = status.tweaks.find((x) => x.id === id);
      return t && t.state === "off";
    });
    if (ids.length === 0) {
      setMessage(L("Ese preset ya está aplicado o no aplica en esta PC.", "That preset is already applied or does not apply on this PC."));
      return;
    }
    const names = ids.map((id) => title(status.tweaks.find((x) => x.id === id)!)).join("\n• ");
    const gated = ids.some((id) => status.tweaks.find((x) => x.id === id)?.gated);
    const warn = name === "extremo"
      ? L("\n\n⚠ El preset extremo incluye ajustes con candado (servicios, red, energía). Lee cada descripción antes; todo se puede restaurar desde el historial.", "\n\n⚠ The extreme preset includes gated tweaks (services, network, power). Read each description first; everything can be restored from history.")
      : gated ? L("\n\nIncluye ajustes con candado.", "\n\nIncludes gated tweaks.") : "";
    if (!window.confirm(`${L("Se aplicará", "Will apply")} (${name}):\n• ${names}${warn}`)) return;
    await applyIds(ids);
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

  if (!status) {
    return <Card id="gaming" title={L("Rendimiento / Gaming", "Performance / Gaming")}>
      <p className="card-note">{message ?? L("Leyendo el estado de tu PC…", "Reading your PC state…")}</p>
    </Card>;
  }

  return <>
    <Card id="gaming" title={L("Rendimiento / Gaming", "Performance / Gaming")}
      hint={L("Tweaks de Windows para jugar, con historial y restauración exacta. Nada se aplica solo al abrir esto. Novanner pedirá permiso de administrador (UAC) solo al aplicar, restaurar, limpiar o activar Game Boost.",
        "Windows gaming tweaks with exact history and restore. Nothing applies just by opening this. Novanner asks for admin (UAC) only when applying, restoring, cleaning or boosting.")}>
      {message ? <p className="card-note" role="status">{message}</p> : null}
      <Row label={L("Punto de restauración antes de aplicar grupos", "Restore point before applying groups")}
        hint={L("Se intenta de verdad y se te dice si Windows lo creó o por qué no.", "Really attempted; you are told whether Windows created it or why not.")}>
        <Toggle label={L("Punto de restauración", "Restore point")} checked={restorePointFirst} onChange={setRestorePointFirst} />
      </Row>
      <Row label={L("Presets", "Presets")} hint={L("Seguro y equilibrado excluyen los ajustes con candado. Extremo nunca es el defecto.",
        "Safe and balanced exclude gated tweaks. Extreme is never the default.")} stacked>
        <div className="gaming-actions">
          <button type="button" className="tonal-button" disabled={busy} onClick={() => void preset("seguro")}>{L("Seguro", "Safe")}</button>
          <button type="button" className="tonal-button" disabled={busy} onClick={() => void preset("equilibrado")}>{L("Equilibrado", "Balanced")}</button>
          <button type="button" className="tonal-button" disabled={busy} onClick={() => void preset("extremo")}>{L("Extremo ⚠", "Extreme ⚠")}</button>
          <button type="button" className="tonal-button" disabled={busy}
            onClick={() => void run({ command: "restore-point" }, (r) => String(r.message ?? ""))}>
            {L("Crear punto de restauración ahora", "Create restore point now")}
          </button>
        </div>
      </Row>
    </Card>

    {status.groups.map((g) => {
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
    })}

    <Card id="gaming-dns" title="DNS 🔒"
      hint={L("Cambiar el DNS es un ajuste con candado: tu proveedor deja de ver tus consultas, pero el resolutor elegido sí las ve, y en texto plano. Solo aplica a los adaptadores activos y se restaura desde aquí.",
        "Changing DNS is gated: your ISP stops seeing your queries, but the chosen resolver does, in plain text. Applies to active adapters only and restores from here.")}>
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
        <button type="button" className="tonal-button" disabled={busy}
          onClick={() => void run({ command: "purge-standby" },
            (r) => r.ok ? L("Standby purgada. Con 32 GB rara vez ayuda.", "Standby purged. With 32 GB it rarely helps.")
              : L("Windows no dejó purgar la standby.", "Windows refused to purge standby."))}>
          {L("Purgar standby ahora 🔒", "Purge standby now 🔒")}
        </button>
      </div>
    </Card>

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

    <Card id="gaming-history" title={L("Historial y restauración", "History and restore")}
      hint={L("Todo lo que Novanner aplicó, con su valor anterior guardado antes de escribir. Restaurar devuelve el valor exacto (o borra el que no existía) y lo verifica releyendo.",
        "Everything Novanner applied, with its previous value saved before writing. Restore puts back the exact value (or deletes one that did not exist) and verifies by re-reading.")}>
      {status.changes.length === 0
        ? <p className="card-note">{L("Todavía no hay cambios aplicados por Novanner.", "No changes applied by Novanner yet.")}</p>
        : status.changes.map((c) => (
          <Row key={c.id} label={c.id}
            hint={`${new Date(c.applied_at).toLocaleString()} · ${c.count} ${L("valores", "values")} · ${c.status}${c.error ? ` · ${c.error}` : ""}`}>
            <button type="button" className="tonal-button" disabled={busy}
              onClick={() => void run({ command: "restore-tweak", id: c.id },
                () => `${c.id}: ${L("restaurado.", "restored.")}`)}>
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
  </>;
}
