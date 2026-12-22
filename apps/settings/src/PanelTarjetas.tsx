import { Card, ListEditor, Row, Toggle } from "./controls";

/** 0.8.1: personalizar el panel/dashboard (Configuración ›
 * Paneles › Panel). Un interruptor por tarjeta y orden con
 * subir/bajar para las seis principales; la bandeja va siempre
 * abajo y la mascota dentro del perfil, así que esas dos solo
 * se apagan. Se guarda en `dashboard.cards` (orden) y
 * `dashboard.hiddenCards` (apagadas) de shell.json: aditivo,
 * viaja en exportar/importar, y sin tocar nada no se escribe
 * nada (todo visible en el orden de siempre).
 *
 * El catálogo es espejo de `DASHBOARD_CARDS` en
 * crates/norbanner-config/src/lib.rs (mismos ids, mismo orden;
 * un test los compara). Etiquetas español/inglés inline, como
 * el menú contextual; el resto de idiomas cae al inglés. */

export interface TarjetaPanel {
  id: string;
  es: string;
  en: string;
}

export const TARJETAS_PANEL: TarjetaPanel[] = [
  { id: "weather", es: "Clima", en: "Weather" },
  { id: "profile", es: "Perfil", en: "Profile" },
  { id: "clock", es: "Reloj y fecha", en: "Clock and date" },
  { id: "calendar", es: "Calendario", en: "Calendar" },
  { id: "resources", es: "CPU, RAM y disco", en: "CPU, RAM and disk" },
  { id: "media", es: "Música", en: "Music" },
  { id: "shelf", es: "Bandeja (suelta archivos)", en: "Shelf (drop files)" },
  { id: "mascot", es: "Mascota", en: "Mascot" },
];

/** Las que ocupan hueco y se pueden reordenar. */
export const TARJETAS_PRINCIPALES = TARJETAS_PANEL.slice(0, 6).map((t) => t.id);

export interface ItemTarjeta {
  id: string;
  enabled: boolean;
}

/** Las principales en el orden guardado (las que falten, detrás
 * en su orden de siempre), con su interruptor. */
export function itemsTarjetas(
  cards: readonly string[] | undefined,
  hiddenCards: readonly string[] | undefined,
): ItemTarjeta[] {
  const hidden = new Set(hiddenCards ?? []);
  const out: ItemTarjeta[] = [];
  for (const id of [...(cards ?? []), ...TARJETAS_PRINCIPALES]) {
    if (TARJETAS_PRINCIPALES.includes(id) && !out.some((item) => item.id === id)) {
      out.push({ id, enabled: !hidden.has(id) });
    }
  }
  return out;
}

/** De la lista editada a lo que se guarda. El orden de siempre
 * con todo visible se guarda vacío: la config de quien no toca
 * nada queda como estaba. */
export function guardarTarjetas(
  items: readonly ItemTarjeta[],
  hiddenCards: readonly string[] | undefined,
): { cards: string[]; hiddenCards: string[] } {
  const order = items.map((item) => item.id);
  const isDefaultOrder = order.join() === TARJETAS_PRINCIPALES.join();
  const hidden = [
    ...items.filter((item) => !item.enabled).map((item) => item.id),
    ...(hiddenCards ?? []).filter((id) => id === "shelf" || id === "mascot"),
  ];
  return { cards: isDefaultOrder ? [] : order, hiddenCards: hidden };
}

export function PanelTarjetas({
  es,
  cards,
  hiddenCards,
  upLabel,
  downLabel,
  onChange,
}: {
  es: boolean;
  cards: string[] | undefined;
  hiddenCards: string[] | undefined;
  upLabel: string;
  downLabel: string;
  onChange: (next: { cards: string[]; hiddenCards: string[] }) => void;
}) {
  const names = Object.fromEntries(TARJETAS_PANEL.map((t) => [t.id, es ? t.es : t.en]));
  const items = itemsTarjetas(cards, hiddenCards);
  const hidden = new Set(hiddenCards ?? []);
  const toggleFixed = (id: string, enabled: boolean) => {
    const nextHidden = new Set(hidden);
    if (enabled) nextHidden.delete(id);
    else nextHidden.add(id);
    onChange({ cards: cards ?? [], hiddenCards: [...nextHidden] });
  };
  return (
    <Card
      id="dashboard-cards"
      title={es ? "Tarjetas del panel" : "Dashboard cards"}
      hint={
        es
          ? "Apaga las que no uses: una tarjeta apagada no se dibuja ni gasta (el clima no pide red y los medidores no muestrean). El orden es el de lectura: fila superior, fila inferior y columna derecha."
          : "Switch off the ones you don't use: a card that is off is not drawn and spends nothing (weather makes no network requests and the meters don't sample). The order is reading order: top row, bottom row and right column."
      }
    >
      <ListEditor
        items={items}
        names={names}
        upLabel={upLabel}
        downLabel={downLabel}
        onChange={(next) => onChange(guardarTarjetas(next, hiddenCards))}
      />
      <Row
        label={names.shelf}
        hint={
          es
            ? "Siempre abajo, a todo el ancho. Apagada no recibe archivos."
            : "Always at the bottom, full width. Off, it takes no files."
        }
      >
        <Toggle
          label={names.shelf}
          checked={!hidden.has("shelf")}
          onChange={(enabled) => toggleFixed("shelf", enabled)}
        />
      </Row>
      <Row
        label={names.mascot}
        hint={
          es
            ? "Dentro de la tarjeta de perfil. Apagada ni se carga."
            : "Inside the profile card. Off, it isn't even loaded."
        }
      >
        <Toggle
          label={names.mascot}
          checked={!hidden.has("mascot")}
          onChange={(enabled) => toggleFixed("mascot", enabled)}
        />
      </Row>
    </Card>
  );
}
