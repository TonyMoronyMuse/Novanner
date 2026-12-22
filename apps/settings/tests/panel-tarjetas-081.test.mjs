import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (rel) => readFileSync(new URL(rel, import.meta.url), "utf8");

test("0.8.1 tarjetas del panel: catálogo espejo del config Rust", () => {
  const tsx = read("../src/PanelTarjetas.tsx");
  const ids = [...tsx.matchAll(/\{ id: "(\w+)", es:/g)].map((m) => m[1]);
  assert.deepEqual(ids, [
    "weather", "profile", "clock", "calendar",
    "resources", "media", "shelf", "mascot",
  ]);
  const rust = read("../../../crates/norbanner-config/src/lib.rs");
  const block = rust.match(/pub const DASHBOARD_CARDS[^=]*= \[([^\]]+)\]/)[1];
  assert.deepEqual([...block.matchAll(/"(\w+)"/g)].map((m) => m[1]), ids);
  // Aditivo: sin personalizar no se escribe nada.
  assert.match(rust, /skip_serializing_if = "Vec::is_empty"\)\]\s*\n\s*cards: Vec<String>/);
  assert.match(rust, /skip_serializing_if = "Vec::is_empty"\)\]\s*\n\s*hidden_cards: Vec<String>/);
});

test("0.8.1 tarjetas del panel: interruptor, orden y buscador", () => {
  const tsx = read("../src/PanelTarjetas.tsx");
  assert.match(tsx, /<ListEditor/);
  assert.match(tsx, /upLabel=\{upLabel\}/);
  assert.match(tsx, /downLabel=\{downLabel\}/);
  // Bandeja y mascota: solo interruptor, con su sitio fijo.
  assert.match(tsx, /names\.shelf/);
  assert.match(tsx, /names\.mascot/);
  // El orden de siempre se guarda vacío (config intacta).
  assert.match(tsx, /isDefaultOrder \? \[\] : order/);
  const app = read("../src/App.tsx");
  assert.match(app, /<PanelTarjetas /);
  assert.match(app, /target: "dashboard-cards"/);
  assert.match(app, /TARJETAS_PANEL\.map/);
  const subtabs = read("../src/SubTabs.tsx");
  assert.match(subtabs, /"dashboard-cards": \["panels", "panel"\]/);
  const config = read("../src/config.ts");
  assert.match(config, /cards\?: string\[\]/);
  assert.match(config, /hiddenCards\?: string\[\]/);
});

test("0.8.1 tarjeta apagada no se dibuja ni muestrea", () => {
  const dash = read("../../../apps/shell/src/modules/dashboard.rs");
  assert.match(dash, /visible_cards\(\)/);
  assert.match(dash, /card_visible\("shelf"\)/);
  assert.match(dash, /card_visible\("mascot"\)/);
  const app = read("../../../apps/shell/src/app.rs");
  // Clima sin red si su tarjeta está apagada (la página del
  // pronóstico y el ítem de la barra siguen pidiéndolo).
  assert.match(app, /fn dashboard_weather_wanted/);
  assert.match(app, /dashboard_card_visible\("weather"\) && self\.weather_stale\(\)/);
  // Medidores sin muestrear si nadie los ve.
  assert.match(app, /let resources_visible = self\.dashboard_card_visible\("resources"\)/);
  // Música apagada: sin espectro ni letra del panel.
  assert.match(app, /let dashboard_music = self\.dashboard_card_visible\("media"\)/);
  assert.match(app, /dashboard\.lyrics && self\.dashboard_card_visible\("media"\)/);
  // Mascota/perfil apagados: ni se carga.
  assert.match(app, /!self\.dashboard_card_visible\("mascot"\) \|\| !self\.dashboard_card_visible\("profile"\)/);
  // Bandeja apagada: no recibe archivos ni lee miniaturas.
  assert.match(app, /over && self\.dashboard_card_visible\("shelf"\)/);
});
