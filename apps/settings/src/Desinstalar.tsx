import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  desinstalarPrograma, listarProgramas, programaIcono, type Programa,
} from "./config";
import { Card, Row, Toggle } from "./controls";
import type { Texts } from "./i18n";

/** 0.7.0: pestaña «Desinstalar» — programas de Windows del registro
 * de desinstalación. Carga perezosa: la lista se pide al abrir la
 * pestaña (este componente solo se monta entonces) y los iconos de
 * uno en uno con caché. Se lanza el desinstalador oficial de cada
 * programa; Novanner no borra carpetas ni registro a la fuerza.
 * Los plugins se quitan en la pestaña Plugins Novanner.
 * 0.7.1: cada programa es una fila con separador punteado (color del
 * tema) y hover, para que se vea de un vistazo qué botón Desinstalar
 * es de qué programa. */

type Orden = "nombre" | "tamano" | "fecha";

/** Tamaño estimado legible; vacío si el registro no lo trae. */
export function formatoTamano(kb: number): string {
  if (!kb || kb <= 0) return "";
  if (kb < 1024) return `${kb} KB`;
  const mb = kb / 1024;
  if (mb < 1024) return `${mb >= 100 ? Math.round(mb) : mb.toFixed(1)} MB`;
  const gb = mb / 1024;
  return `${gb >= 100 ? Math.round(gb) : gb.toFixed(2)} GB`;
}

/** InstallDate `YYYYMMDD` → `YYYY-MM-DD`; otra cosa, tal cual. */
export function formatoFecha(fecha: string): string {
  const m = /^(\d{4})(\d{2})(\d{2})$/.exec(fecha.trim());
  return m ? `${m[1]}-${m[2]}-${m[3]}` : fecha.trim();
}

export function ordenarProgramas(lista: Programa[], orden: Orden): Programa[] {
  const copia = [...lista];
  if (orden === "tamano") copia.sort((a, b) => b.tamanoKb - a.tamanoKb
    || a.nombre.localeCompare(b.nombre));
  else if (orden === "fecha") copia.sort((a, b) => formatoFecha(b.fecha).localeCompare(formatoFecha(a.fecha))
    || a.nombre.localeCompare(b.nombre));
  else copia.sort((a, b) => a.nombre.localeCompare(b.nombre));
  return copia;
}

const normalizar = (s: string) =>
  s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();

export function Desinstalar({ t }: { t: Texts }) {
  const [programas, setProgramas] = useState<Programa[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busca, setBusca] = useState("");
  const [orden, setOrden] = useState<Orden>("nombre");
  const [mostrarSistema, setMostrarSistema] = useState(false);
  const [iconos, setIconos] = useState<Record<string, string | null>>({});
  const [confirmando, setConfirmando] = useState<Programa | null>(null);
  const [silencioso, setSilencioso] = useState(false);
  const [mensaje, setMensaje] = useState<string | null>(null);
  const [lanzando, setLanzando] = useState(false);
  const iconosPedidos = useRef<Set<string>>(new Set());

  const cargar = useCallback(async () => {
    setError(null);
    try {
      setProgramas(await listarProgramas());
    } catch (e) {
      setError(String(e));
      setProgramas([]);
    }
  }, []);

  useEffect(() => { void cargar(); }, [cargar]);

  const visibles = useMemo(() => {
    const q = normalizar(busca.trim());
    const filtrados = (programas ?? []).filter((p) =>
      (mostrarSistema || !p.sistema)
      && (!q || normalizar(`${p.nombre} ${p.editor}`).includes(q)));
    return ordenarProgramas(filtrados, orden);
  }, [programas, busca, orden, mostrarSistema]);

  // Iconos perezosos con tope: de uno en uno, solo los visibles,
  // cacheados por DisplayIcon. Nunca frena la lista.
  useEffect(() => {
    let vivo = true;
    void (async () => {
      for (const p of visibles.slice(0, 200)) {
        if (!vivo) return;
        if (!p.icono || iconosPedidos.current.has(p.icono)) continue;
        iconosPedidos.current.add(p.icono);
        const icono = await programaIcono(p.icono).catch(() => null);
        if (!vivo) return;
        setIconos((prev) => ({ ...prev, [p.icono]: icono }));
      }
    })();
    return () => { vivo = false; };
  }, [visibles]);

  const desinstalar = async () => {
    if (!confirmando) return;
    setLanzando(true);
    try {
      const nombre = await desinstalarPrograma(confirmando.id, silencioso);
      setMensaje(t.uninstallLaunched.replace("{name}", nombre));
      setConfirmando(null);
      // El desinstalador oficial tarda; la lista se refresca al
      // volver y con el botón Actualizar.
      window.setTimeout(() => void cargar(), 4000);
    } catch (e) {
      setMensaje(`${t.uninstallError}: ${String(e)}`);
    } finally {
      setLanzando(false);
    }
  };

  return <>
    <Card id="desinstalar" title={t.navUninstall}>
      <Row label={t.navUninstall} hint={t.uninstallHint} stacked>
        <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}>
            <input className="text-input" style={{ flex: 1, minWidth: 180 }} value={busca}
              placeholder={t.uninstallSearch} aria-label={t.uninstallSearch}
              onChange={(e) => setBusca(e.target.value)} />
            <select className="text-input" value={orden} aria-label={t.uninstallSort}
              onChange={(e) => setOrden(e.target.value as Orden)}>
              <option value="nombre">{t.uninstallSortName}</option>
              <option value="tamano">{t.uninstallSortSize}</option>
              <option value="fecha">{t.uninstallSortDate}</option>
            </select>
            <button type="button" className="tonal-button" onClick={() => void cargar()}>
              {t.uninstallRefresh}
            </button>
          </div>
          <Toggle label={t.uninstallShowSystem} checked={mostrarSistema}
            onChange={setMostrarSistema} />
          {mensaje && <span role="status">{mensaje}</span>}
          {error && <span role="alert">{t.uninstallError}: {error}</span>}
          {programas === null && <span>{t.uninstallLoading}</span>}
          {programas !== null && visibles.length === 0 && <span>{t.uninstallNone}</span>}
          {visibles.map((p) => {
            const detalle = [p.editor, p.version && `v${p.version}`,
              formatoTamano(p.tamanoKb), formatoFecha(p.fecha)]
              .filter(Boolean).join(" · ");
            return (
              <div key={p.id} className="desinstalar-fila">
                {iconos[p.icono]
                  ? <img src={iconos[p.icono] ?? undefined} alt="" width={32} height={32} />
                  : <span style={{ width: 32, height: 32, flex: "none" }} aria-hidden="true" />}
                <div style={{ flex: 1, minWidth: 0 }}>
                  <strong>{p.nombre}</strong>
                  {p.esNovanner && <span> · {t.uninstallThisApp}</span>}
                  {p.sistema && <span> · {t.uninstallSystem}</span>}
                  {detalle && <div style={{ opacity: 0.75 }}>{detalle}</div>}
                </div>
                <button type="button" className="tonal-button" disabled={!p.desinstalable}
                  title={p.desinstalable ? undefined : t.uninstallNoUninstaller}
                  onClick={() => { setSilencioso(false); setConfirmando(p); }}>
                  {t.uninstallButton}
                </button>
              </div>
            );
          })}
          <span style={{ opacity: 0.75 }}>{t.uninstallStoreNote}</span>
        </div>
      </Row>
    </Card>
    {confirmando && (
      <div className="nova-dialog-backdrop" role="dialog" aria-modal="true"
        aria-label={t.uninstallConfirmTitle.replace("{name}", confirmando.nombre)}>
        <div className="nova-dialog">
          <div className="nova-dialog-brand">Novanner</div>
          <h2>{t.uninstallConfirmTitle.replace("{name}", confirmando.nombre)}</h2>
          <div className="nova-dialog-body">
            {t.uninstallConfirmBody.replace("{name}", confirmando.nombre)}
            {confirmando.esNovanner && `\n\n${t.uninstallNovannerWarning}`}
          </div>
          {confirmando.silencioso && (
            <div style={{ marginTop: 14 }}>
              <Toggle label={t.uninstallSilent} checked={silencioso}
                onChange={setSilencioso} />
            </div>
          )}
          <div className="nova-dialog-actions">
            <button type="button" className="nova-dialog-cancel" disabled={lanzando}
              onClick={() => setConfirmando(null)}>{t.pluginsFtCancel}</button>
            <button type="button" className="nova-dialog-confirm" data-danger="true"
              disabled={lanzando} onClick={() => void desinstalar()}>
              {t.uninstallButton}
            </button>
          </div>
        </div>
      </div>
    )}
  </>;
}
