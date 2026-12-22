import { Card, Row, Toggle } from "./controls";
import type { Texts } from "./i18n";

/** 0.7.7: menú contextual configurable (Configuración › Escritorio
 * › Menú contextual). Un interruptor por cada entrada propia de
 * los menús de clic derecho de Novanner; las apagadas se guardan
 * en `menuOcultas` de shell.json y viajan en exportar/importar.
 *
 * El catálogo es espejo de `GRUPOS` en
 * crates/norbanner-config/src/menu_contextual.rs (mismos ids,
 * mismo orden; un test los compara). Las etiquetas van en
 * español/inglés inline, como Gaming/Rendimiento; el resto de
 * idiomas cae al inglés. Las entradas de Windows (Abrir con,
 * Enviar a, Nuevo, Pegar…) no se pueden apagar desde aquí, ni los
 * valores dinámicos (estilos, colores, fuentes, categorías…):
 * se apaga su submenú entero. */

export interface MenuEntry {
  id: string;
  es: string;
  en: string;
}

export interface MenuGroup {
  id: string;
  es: string;
  en: string;
  entries: MenuEntry[];
}

const e = (id: string, es: string, en: string): MenuEntry => ({ id, es, en });

export const MENU_GROUPS: MenuGroup[] = [
  {
    id: "escritorio", es: "Escritorio (clic derecho en el fondo)", en: "Desktop (right-click on the background)",
    entries: [
      e("escritorio.anadir-widget", "Añadir widget", "Add widget"),
      e("escritorio.editar", "Editar escritorio", "Edit desktop"),
      e("escritorio.mostrar-iconos", "Mostrar iconos del escritorio", "Show desktop icons"),
      e("escritorio.widgets-solapados", "Permitir superponer widgets", "Let widgets overlap"),
      e("escritorio.marco-neon", "Marco neón", "Neon frame"),
      e("escritorio.cristal-liquido", "Cristal líquido", "Liquid glass"),
      e("escritorio.organizar", "Organizar (submenú)", "Organize (submenu)"),
      e("escritorio.organizar-libre", "Organizar › Libre (como los pongo)", "Organize › Free (as I place them)"),
      e("escritorio.organizar-categorias", "Organizar › Agrupar por categorías", "Organize › Group by category"),
      e("escritorio.organizar-nombre", "Organizar › Ordenar por nombre", "Organize › Sort by name"),
      e("escritorio.organizar-tipo", "Organizar › Ordenar por tipo", "Organize › Sort by type"),
      e("escritorio.actualizar", "Actualizar", "Refresh"),
      e("escritorio.carpeta-escritorio", "Abrir la carpeta Escritorio", "Open Desktop folder"),
      e("escritorio.cambiar-fondo", "Cambiar fondo de pantalla", "Change wallpaper"),
      e("escritorio.fondo-animado", "Fondo animado (GIF o vídeo)…", "Animated wallpaper (GIF or video)…"),
      e("escritorio.quitar-fondo-animado", "Quitar el fondo animado", "Remove the animated wallpaper"),
      e("escritorio.sincronizar-disenos", "Copiar este diseño a las otras pantallas", "Copy this layout to the other screen setups"),
      e("escritorio.ajustes", "Ajustes de Novanner", "Novanner settings"),
    ],
  },
  {
    id: "widget", es: "Widgets", en: "Widgets",
    entries: [
      e("widget.estilo", "Estilo (submenú)", "Style (submenu)"),
      e("widget.profundidad", "Profundidad", "Depth"),
      e("widget.mover-fecha", "Mover la fecha", "Move the date"),
      e("widget.mostrar", "Mostrar (submenú)", "Show (submenu)"),
      e("widget.color", "Color (submenú)", "Colour (submenu)"),
      e("widget.fondo", "Fondo (submenú)", "Background (submenu)"),
      e("widget.fuente", "Fuente (submenú)", "Font (submenu)"),
      e("widget.letra-fuente", "Servidor de la letra (submenú)", "Lyrics source (submenu)"),
      e("widget.ritmo-goteo", "Ritmo de goteo (submenú)", "Drip rhythm (submenu)"),
      e("widget.inclinacion", "Inclinación 3D (submenú)", "3D tilt (submenu)"),
      e("widget.inclinacion-vertical", "Inclinación vertical (submenú)", "Vertical tilt (submenu)"),
      e("widget.traer-frente", "Traer al frente", "Bring to front"),
      e("widget.enviar-atras", "Enviar atrás", "Send to back"),
      e("widget.editar", "Editar escritorio", "Edit desktop"),
      e("widget.carpeta-notas", "Abrir carpeta de notas", "Open notes folder"),
      e("widget.quitar", "Quitar widget", "Remove widget"),
    ],
  },
  {
    id: "caja", es: "Cajas de iconos", en: "Icon boxes",
    entries: [
      e("caja.renombrar", "Renombrar", "Rename"),
      e("caja.columnas", "Columnas (submenú)", "Columns (submenu)"),
      e("caja.fondo", "Fondo (submenú)", "Background (submenu)"),
      e("caja.contraer", "Expandir / Contraer", "Expand / Collapse"),
      e("caja.colocar-auto", "Colocar automáticamente", "Place automatically"),
      e("caja.bloquear", "Bloquear / Desbloquear", "Lock / Unlock"),
      e("caja.autoocultar", "Autoocultar / Mostrar siempre", "Auto-hide / Always show"),
    ],
  },
  {
    id: "icono", es: "Iconos del escritorio", en: "Desktop icons",
    entries: [
      e("icono.mover-categoria", "Mover a categoría (submenú)", "Move to category (submenu)"),
      e("icono.categoria-automatica", "Categoría automática", "Automatic category"),
      e("icono.anclar-barra", "Anclar a la barra", "Pin to the bar"),
      e("icono.vaciar-papelera", "Vaciar papelera", "Empty Recycle Bin"),
    ],
  },
  {
    id: "barra", es: "Barra y lanzador", en: "Bar and launcher",
    entries: [
      e("barra.anclar", "Anclar / Desanclar de la barra", "Pin / Unpin from the bar"),
      e("barra.ejecutar-admin", "Ejecutar como administrador", "Run as administrator"),
      e("barra.carpeta-apps", "Añadir / Quitar de carpeta de apps", "Add to / Remove from app folder"),
      e("barra.nueva-ventana", "Nueva ventana", "New window"),
      e("barra.mover-monitor", "Mover al monitor…", "Move to monitor…"),
      e("barra.traer-monitor", "Traer a este monitor", "Bring to this monitor"),
      e("barra.cerrar-ventana", "Cerrar ventana", "Close window"),
      e("barra.finalizar-tarea", "Finalizar tarea", "End task"),
      e("barra.anclar-acceso", "Anclar un acceso directo…", "Pin a shortcut…"),
      e("barra.intercambiar-nombre", "Intercambiar iconos y nombre de la app", "Swap app icons and name"),
      e("barra.administrador-tareas", "Administrador de tareas", "Task Manager"),
      e("barra.renombrar-categoria", "Renombrar categoría (lanzador)", "Rename category (launcher)"),
      e("barra.renombrar-carpeta", "Renombrar carpeta de apps", "Rename app folder"),
      e("barra.eliminar-carpeta", "Eliminar la carpeta de apps", "Delete the app folder"),
    ],
  },
  {
    id: "bandeja", es: "Bandeja (apps en segundo plano)", en: "Tray (background apps)",
    entries: [
      e("bandeja.abrir", "Abrir", "Open"),
      e("bandeja.menu-app", "Menú de la app", "App's menu"),
      e("bandeja.mostrar-carpeta", "Mostrar en la carpeta", "Show in folder"),
      e("bandeja.cerrar", "Cerrar", "Close"),
    ],
  },
  {
    id: "letra", es: "Letra de la canción", en: "Song lyrics",
    entries: [
      e("letra.fuente", "Servidor de la letra (automática y cada servidor)", "Lyrics source (automatic and each service)"),
      e("letra.buscar-otra-vez", "Buscar otra vez", "Look it up again"),
    ],
  },
  {
    id: "plugin-app", es: "Tarjeta de aplicación (plugin)", en: "App card (plugin)",
    entries: [
      e("plugin-app.cambiar", "Cambiar aplicación…", "Change application…"),
      e("plugin-app.modo-auto", "Modo automático", "Automatic mode"),
      e("plugin-app.modo-interactivo", "Modo interactivo", "Interactive mode"),
      e("plugin-app.vista-viva", "Vista viva", "Live view"),
      e("plugin-app.mostrar-barra", "Mostrar la barra", "Show the bar"),
      e("plugin-app.ventana-normal", "Abrir en ventana normal / Volver a la tarjeta", "Open in a normal window / Back to the card"),
      e("plugin-app.cerrar-app", "Cerrar la app", "Close the app"),
      e("plugin-app.quitar-tarjeta", "Quitar tarjeta", "Remove card"),
    ],
  },
];

export function MenuContextualCard({ t, es, ocultas, onChange }: {
  t: Texts;
  es: boolean;
  /** Entradas apagadas (`menuOcultas`); ausente = todo visible. */
  ocultas?: string[];
  onChange: (ocultas: string[]) => void;
}) {
  const hidden = new Set(ocultas ?? []);
  const toggle = (id: string, visible: boolean) => {
    const next = new Set(hidden);
    if (visible) next.delete(id); else next.add(id);
    // En orden de catálogo, como lo sanea la shell al guardar.
    onChange(MENU_GROUPS.flatMap((group) => group.entries.map((entry) => entry.id))
      .filter((known) => next.has(known)));
  };
  return (
    <Card id="menu-contextual" title={t.contextMenu} hint={t.contextMenuHint}>
      <p className="card-note">{t.contextMenuNote}</p>
      {hidden.size > 0 ? (
        <Row label={t.contextMenuShowAll}>
          <button type="button" className="tonal-button" onClick={() => onChange([])}>
            {t.contextMenuShowAll}
          </button>
        </Row>
      ) : null}
      {MENU_GROUPS.map((group) => (
        <div key={group.id} className="menu-group">
          <h3 className="menu-group-title">{es ? group.es : group.en}</h3>
          {group.entries.map((entry) => {
            const label = es ? entry.es : entry.en;
            return (
              <Row key={entry.id} label={label}>
                <Toggle label={label} checked={!hidden.has(entry.id)}
                  onChange={(visible) => toggle(entry.id, visible)} />
              </Row>
            );
          })}
        </div>
      ))}
    </Card>
  );
}
