import type { ReactNode } from "react";

/** 0.7.7: subpestañas para las secciones largas de Configuración,
 * con la misma barra y el mismo estilo que Gaming/Rendimiento
 * (0.7.5). La última subpestaña de cada sección se guarda en
 * `settingsTabs` de shell.json (viaja en exportar/importar) y el
 * buscador salta a la subpestaña correcta con `TARGET_SUBTAB`.
 *
 * Todos los paneles quedan montados y solo se ocultan: cambiar de
 * subpestaña no pierde borradores ni estado local (galería, temas,
 * fuentes…). Las secciones cortas (Sonido, General, Plugins,
 * Plugins de TonyMorony, Desinstalar, Acerca de) no llevan
 * subpestañas. Gaming y Rendimiento conservan las suyas propias. */

/** Secciones con subpestañas y sus ids, en orden. Espejo de
 * `SETTINGS_TABS` en crates/norbanner-config/src/lib.rs, que sanea
 * lo guardado; un test compara ambos. */
export const SECTION_TABS: Record<string, readonly string[]> = {
  wallpaper: ["galeria", "animado", "estilo"],
  style: ["color", "cristal", "fuentes", "escala"],
  look: ["marco", "neon", "animaciones"],
  desktop: ["escritorio", "temas", "menu"],
  bar: ["posicion", "elementos", "estado", "escritorios", "reloj"],
  panels: ["sesion", "panel", "musica", "lanzador"],
  shortcuts: ["principales", "comandos"],
};

/** Tarjeta (id buscable) → [sección, subpestaña] donde vive. El
 * buscador lo usa para abrir la subpestaña correcta antes de
 * desplazar hasta la tarjeta. */
export const TARGET_SUBTAB: Record<string, readonly [string, string]> = {
  wallpaper: ["wallpaper", "galeria"],
  "wallpaper-animated": ["wallpaper", "animado"],
  "wallpaper-dir": ["wallpaper", "animado"],
  "wallpaper-gallery": ["wallpaper", "estilo"],
  "quick-actions": ["style", "color"],
  "theme-colour": ["style", "color"],
  "liquid-glass": ["style", "cristal"],
  transparency: ["style", "cristal"],
  fonts: ["style", "fuentes"],
  scale: ["style", "escala"],
  border: ["look", "marco"],
  neon: ["look", "neon"],
  animations: ["look", "animaciones"],
  desktop: ["desktop", "escritorio"],
  "desktop-themes": ["desktop", "temas"],
  "claude-quota": ["desktop", "temas"],
  "menu-contextual": ["desktop", "menu"],
  "bar-position": ["bar", "posicion"],
  "bar-elements": ["bar", "elementos"],
  "bar-logo": ["bar", "elementos"],
  "bar-status": ["bar", "estado"],
  "bar-workspaces": ["bar", "escritorios"],
  "bar-clock": ["bar", "reloj"],
  "bar-scroll": ["bar", "reloj"],
  session: ["panels", "sesion"],
  dashboard: ["panels", "panel"],
  "dashboard-cards": ["panels", "panel"],
  music: ["panels", "musica"],
  launcher: ["panels", "lanzador"],
  "shortcut-main": ["shortcuts", "principales"],
  "shortcut-commands": ["shortcuts", "comandos"],
};

export interface SubTab {
  id: string;
  label: string;
  /** Trazo SVG 24×24, como los iconos de Gaming/Rendimiento. */
  icon?: string;
  content: ReactNode;
}

export function SubTabs({ section, ariaLabel, tabs, active, onSelect }: {
  section: string;
  ariaLabel: string;
  tabs: SubTab[];
  /** Última subpestaña guardada; si no es válida, la primera. */
  active?: string;
  onSelect: (id: string) => void;
}) {
  const current = tabs.some((tab) => tab.id === active) ? active as string : tabs[0].id;
  const onKeys = (event: React.KeyboardEvent) => {
    const index = tabs.findIndex((tab) => tab.id === current);
    const next = event.key === "ArrowRight" ? (index + 1) % tabs.length
      : event.key === "ArrowLeft" ? (index - 1 + tabs.length) % tabs.length
      : event.key === "Home" ? 0
      : event.key === "End" ? tabs.length - 1
      : -1;
    if (next < 0) return;
    event.preventDefault();
    onSelect(tabs[next].id);
    document.getElementById(`${section}-tab-${tabs[next].id}`)?.focus();
  };
  return (
    <div className="gaming-shell">
      <div className="gaming-tabs" role="tablist" aria-label={ariaLabel} onKeyDown={onKeys}>
        {tabs.map((tab) => (
          <button key={tab.id} type="button" role="tab" id={`${section}-tab-${tab.id}`}
            className="gaming-tab" aria-selected={current === tab.id}
            aria-controls={`${section}-panel-${tab.id}`}
            tabIndex={current === tab.id ? 0 : -1}
            onClick={() => onSelect(tab.id)}>
            {tab.icon ? (
              <svg className="gaming-tab-icon" viewBox="0 0 24 24" fill="none"
                stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"
                strokeLinejoin="round" aria-hidden="true">
                <path d={tab.icon} />
              </svg>
            ) : null}
            <span>{tab.label}</span>
          </button>
        ))}
      </div>
      {tabs.map((tab) => (
        <div key={tab.id} id={`${section}-panel-${tab.id}`} role="tabpanel"
          aria-labelledby={`${section}-tab-${tab.id}`} className="gaming-panel"
          hidden={current !== tab.id}>
          {tab.content}
        </div>
      ))}
    </div>
  );
}
