import { Card, Row, Toggle } from "./controls";
import type { EntradaExterna } from "./config";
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
 * idiomas cae al inglés. Los valores dinámicos (estilos, colores,
 * fuentes, categorías…) no van uno a uno: se apaga su submenú
 * entero.
 *
 * 0.7.8: al final, un grupo más con las entradas que Windows y
 * otras aplicaciones agregan al clic derecho del escritorio,
 * inventariadas en vivo (`listar_menu_escritorio`, ids dinámicos
 * `windows.…` en el mismo `menuOcultas`). Apagar una solo la
 * oculta del menú que dibuja Novanner; no se toca el registro de
 * terceros. Las desactivadas bajan al final de su grupo (también
 * en este) y al reactivar vuelven a su sitio.
 *
 * 0.7.9: grupo «Añadir widget» con un interruptor por cada
 * widget del submenú: los ocho propios en el catálogo y cada
 * widget de plugin instalado (página web, aplicación y plugins
 * de usuario, inventariados en vivo desde la lista de plugins)
 * con id dinámico `anadir-widget.plugin-<id>`. Apagar uno solo
 * lo quita del submenú; el ya puesto en el escritorio no se
 * toca. Si se apagan todos, la entrada «Añadir widget»
 * desaparece del menú. */

export interface MenuEntry {
  id: string;
  es: string;
  en: string;
}

export interface MenuGroup {
  id: string;
  es: string;
  en: string;
  /** 0.8.1: qué menú es este grupo, bajo su encabezado. */
  hintEs: string;
  hintEn: string;
  entries: MenuEntry[];
}

const e = (id: string, es: string, en: string): MenuEntry => ({ id, es, en });

export const MENU_GROUPS: MenuGroup[] = [
  {
    id: "escritorio", es: "Escritorio (clic derecho en el fondo)", en: "Desktop (right-click on the background)",
    hintEs: "Clic derecho en el fondo del escritorio.", hintEn: "Right-click on the desktop background.",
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
    id: "anadir-widget", es: "Añadir widget (submenú del escritorio)", en: "Add widget (desktop submenu)",
    hintEs: "Cada widget del submenú «Añadir widget», uno a uno.", hintEn: "Every widget in the “Add widget” submenu, one by one.",
    entries: [
      e("anadir-widget.clock", "Reloj", "Clock"),
      e("anadir-widget.music", "Música", "Music"),
      e("anadir-widget.lyrics", "Letra", "Lyrics"),
      e("anadir-widget.calendar", "Calendario", "Calendar"),
      e("anadir-widget.notes", "Notas", "Notes"),
      e("anadir-widget.system", "Sistema", "System"),
      e("anadir-widget.claude", "Claude", "Claude"),
      e("anadir-widget.visualizer", "Visualizador", "Visualizer"),
    ],
  },
  {
    id: "widget", es: "Widgets", en: "Widgets",
    hintEs: "Clic derecho sobre un widget del escritorio.", hintEn: "Right-click on a desktop widget.",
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
    hintEs: "Clic derecho sobre el título de una caja de categorías.", hintEn: "Right-click on a category box's title.",
    entries: [
      e("caja.renombrar", "Renombrar", "Rename"),
      e("caja.columnas", "Columnas (submenú)", "Columns (submenu)"),
      e("caja.fondo", "Fondo (submenú)", "Background (submenu)"),
      e("caja.contraer", "Expandir / Contraer", "Expand / Collapse"),
      e("caja.colocar-auto", "Colocar automáticamente", "Place automatically"),
      e("caja.bloquear", "Bloquear / Desbloquear", "Lock / Unlock"),
      e("caja.autoocultar", "Autoocultar / Mostrar siempre", "Auto-hide / Always show"),
      e("caja.orientacion", "Orientación (submenú)", "Orientation (submenu)"),
      e("caja.expandir", "Expandir hacia (submenú)", "Expand towards (submenu)"),
    ],
  },
  {
    id: "icono", es: "Iconos del escritorio", en: "Desktop icons",
    hintEs: "Clic derecho sobre un icono del escritorio.", hintEn: "Right-click on a desktop icon.",
    entries: [
      e("icono.mover-categoria", "Mover a categoría (submenú)", "Move to category (submenu)"),
      e("icono.categoria-automatica", "Categoría automática", "Automatic category"),
      e("icono.anclar-barra", "Anclar a la barra", "Pin to the bar"),
      e("icono.vaciar-papelera", "Vaciar papelera", "Empty Recycle Bin"),
    ],
  },
  {
    id: "barra", es: "Barra y lanzador", en: "Bar and launcher",
    hintEs: "Clic derecho en la barra, el lanzador y sus ventanas.", hintEn: "Right-click in the bar, the launcher and their windows.",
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
    hintEs: "Clic derecho sobre una app en segundo plano.", hintEn: "Right-click on a background app.",
    entries: [
      e("bandeja.abrir", "Abrir", "Open"),
      e("bandeja.menu-app", "Menú de la app", "App's menu"),
      e("bandeja.mostrar-carpeta", "Mostrar en la carpeta", "Show in folder"),
      e("bandeja.cerrar", "Cerrar", "Close"),
    ],
  },
  {
    id: "letra", es: "Letra de la canción", en: "Song lyrics",
    hintEs: "Clic derecho sobre la letra de la canción.", hintEn: "Right-click on the song lyrics.",
    entries: [
      e("letra.fuente", "Servidor de la letra (automática y cada servidor)", "Lyrics source (automatic and each service)"),
      e("letra.buscar-otra-vez", "Buscar otra vez", "Look it up again"),
    ],
  },
  {
    id: "plugin-app", es: "Tarjeta de aplicación (plugin)", en: "App card (plugin)",
    hintEs: "Clic derecho sobre una tarjeta de aplicación.", hintEn: "Right-click on an app card.",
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

/** 0.7.8: orden de presentación dentro de cada grupo/contexto:
 * las activas arriba en su orden original y las desactivadas al
 * final de su grupo, también en orden original (partición
 * estable). Solo cambia cómo se lista la tarjeta: ni la
 * persistencia `menuOcultas` ni el menú real se tocan, y al
 * reactivar una entrada vuelve sola a su sitio original. */
export function ordenarEntradasMenu(entries: MenuEntry[], ocultas: ReadonlySet<string>): MenuEntry[] {
  return [
    ...entries.filter((entry) => !ocultas.has(entry.id)),
    ...entries.filter((entry) => ocultas.has(entry.id)),
  ];
}

/** 0.7.8: las externas que se listan: el inventario en vivo más
 * las apagadas que ya no aparecen en él (app desinstalada o
 * inventario fallido), con su slug como etiqueta, para poder
 * reactivarlas. En orden de inventario; las huérfanas detrás. */
export function externasListadas(
  externas: EntradaExterna[],
  ocultas: ReadonlySet<string>,
): EntradaExterna[] {
  const conocidas = new Set(externas.map((entry) => entry.id));
  const huerfanas = [...ocultas]
    .filter((id) => id.startsWith("windows.") && !conocidas.has(id))
    .sort()
    .map((id) => ({ id, label: id.slice("windows.".length).replaceAll("-", " ") }));
  return [...externas, ...huerfanas];
}

/** 0.7.9: un widget de plugin instalado, para su interruptor en
 * el grupo «Añadir widget». */
export interface WidgetPlugin {
  id: string;
  nombre: string;
}

/** 0.7.9: el id dinámico de un widget de plugin, espejo de
 * `id_widget_plugin` en menu_contextual.rs (el id del plugin ya
 * es un slug válido: minúsculas, dígitos y guiones). */
export function idWidgetPlugin(pluginId: string): string {
  return `anadir-widget.plugin-${pluginId}`;
}

/** 0.7.9: las entradas de widget de plugin que se listan en el
 * grupo «Añadir widget»: los plugins instalados en su orden,
 * más los apagados que ya no están instalados (con su slug como
 * etiqueta), para poder reactivarlos. Sin duplicados. */
export function widgetsPluginListados(
  plugins: WidgetPlugin[],
  ocultas: ReadonlySet<string>,
): MenuEntry[] {
  const listados: MenuEntry[] = [];
  const conocidos = new Set<string>();
  for (const plugin of plugins) {
    const id = idWidgetPlugin(plugin.id);
    if (conocidos.has(id)) continue;
    conocidos.add(id);
    listados.push(e(id, plugin.nombre, plugin.nombre));
  }
  const huerfanas = [...ocultas]
    .filter((id) => id.startsWith("anadir-widget.plugin-") && !conocidos.has(id))
    .sort();
  for (const id of huerfanas) {
    listados.push(e(id, id.slice("anadir-widget.plugin-".length).replaceAll("-", " "),
      id.slice("anadir-widget.plugin-".length).replaceAll("-", " ")));
  }
  return listados;
}

export function MenuContextualCard({ t, es, ocultas, externas, widgetsPlugin, onChange }: {
  t: Texts;
  es: boolean;
  /** Entradas apagadas (`menuOcultas`); ausente = todo visible. */
  ocultas?: string[];
  /** 0.7.8: entradas de Windows/otras apps inventariadas en vivo. */
  externas?: EntradaExterna[];
  /** 0.7.9: widgets de plugins instalados, inventariados en vivo. */
  widgetsPlugin?: WidgetPlugin[];
  onChange: (ocultas: string[]) => void;
}) {
  const hidden = new Set(ocultas ?? []);
  const externasGrupo = externasListadas(externas ?? [], hidden);
  const pluginGrupo = widgetsPluginListados(widgetsPlugin ?? [], hidden);
  const toggle = (id: string, visible: boolean) => {
    const next = new Set(hidden);
    if (visible) next.delete(id); else next.add(id);
    // En orden de catálogo y luego externas, como lo sanea la
    // shell al guardar; ningún id apagado se pierde al tocar otro.
    const conocidas = [
      ...MENU_GROUPS.flatMap((group) => group.entries.map((entry) => entry.id)),
      ...pluginGrupo.map((entry) => entry.id),
      ...externasGrupo.map((entry) => entry.id),
    ];
    onChange([
      ...conocidas.filter((known) => next.has(known)),
      ...[...next].filter((id) => !conocidas.includes(id)),
    ]);
  };
  // 0.8.1: cada categoría es su propia sección con
  // encabezado claro (como «Temas del escritorio»), no una
  // lista larga con titulillos: se ve de un vistazo qué menú
  // se está tocando y cuántas entradas quedan visibles. Los
  // interruptores, las desactivadas al final de su grupo y el
  // buscador quedan como estaban.
  const cuenta = (entries: MenuEntry[]) => {
    const visibles = entries.filter((entry) => !hidden.has(entry.id)).length;
    return es
      ? `${visibles} de ${entries.length} visibles`
      : `${visibles} of ${entries.length} shown`;
  };
  return (
    <>
      <Card id="menu-contextual" title={t.contextMenu} hint={t.contextMenuHint}>
        <p className="card-note">{t.contextMenuNote}</p>
        {hidden.size > 0 ? (
          <Row label={t.contextMenuShowAll}>
            <button type="button" className="tonal-button" onClick={() => onChange([])}>
              {t.contextMenuShowAll}
            </button>
          </Row>
        ) : null}
      </Card>
      {MENU_GROUPS.map((group) => {
        const entries = ordenarEntradasMenu(
          // 0.7.9: en «Añadir widget» van también los de
          // plugins, en el mismo grupo: las desactivadas bajan
          // al final de todo el grupo y al reactivar vuelven.
          group.id === "anadir-widget"
            ? [...group.entries, ...pluginGrupo]
            : group.entries,
          hidden,
        );
        return (
          <Card key={group.id} id={`menu-contextual-${group.id}`}
            title={es ? group.es : group.en}
            hint={`${es ? group.hintEs : group.hintEn} ${cuenta(entries)}.`}>
            {entries.map((entry) => {
              const label = es ? entry.es : entry.en;
              return (
                <Row key={entry.id} label={label}>
                  <Toggle label={label} checked={!hidden.has(entry.id)}
                    onChange={(visible) => toggle(entry.id, visible)} />
                </Row>
              );
            })}
          </Card>
        );
      })}
      {externasGrupo.length > 0 ? (
        <Card id="menu-contextual-externas" title={t.contextMenuExternal}
          hint={cuenta(externasGrupo.map((entry) => e(entry.id, entry.label, entry.label))) + "."}>
          {ordenarEntradasMenu(
            externasGrupo.map((entry) => e(entry.id, entry.label, entry.label)),
            hidden,
          ).map((entry) => (
            <Row key={entry.id} label={entry.es}>
              <Toggle label={entry.es} checked={!hidden.has(entry.id)}
                onChange={(visible) => toggle(entry.id, visible)} />
            </Row>
          ))}
        </Card>
      ) : null}
    </>
  );
}
