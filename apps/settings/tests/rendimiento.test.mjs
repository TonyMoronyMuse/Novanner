import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { transformWithEsbuild } from "vite";

// Compile RendimientoExtra.tsx without a WebView or Tauri (stubs for
// its imports); only the curated lists are exercised.
const source = fileURLToPath(new URL("../src/", import.meta.url));
const filename = path.join(source, "RendimientoExtra.tsx");
const { code } = await transformWithEsbuild(readFileSync(filename, "utf8"), filename, {
  format: "cjs", jsx: "automatic",
});
const module = { exports: {} };
const base = createRequire(filename);
const stubs = {
  "./config": {
    performanceHelper: async () => ({}),
    performanceStatus: async () => null,
    performanceDebloatStatus: async () => null,
  },
  "./controls": { Card: () => null, NovaDialog: () => null, Row: () => null, Toggle: () => null },
};
const require = (id) => (id in stubs ? stubs[id] : base(id));
new Function("require", "module", "exports", code)(require, module, module.exports);
const { REEMPLAZA, NOVA_SERVICIOS, RAM_ITEMS } = module.exports;

test("0.7.1 listas de Rendimiento: ids únicos y sin excluidos", () => {
  const ids = [...REEMPLAZA, ...NOVA_SERVICIOS].map((i) => i.id);
  assert.equal(new Set(ids).size, ids.length, "ids duplicados");
  // Excluidos nombrados: nunca como ítem de estas listas.
  for (const excluido of [
    "spooler-off", "sysmain", "memory-integrity-off", "search-indexer-off",
  ]) {
    assert.ok(!ids.includes(excluido), `${excluido} no debe estar`);
  }
  // Cada ítem explica en es/en qué se pierde / por qué entra.
  for (const item of [...REEMPLAZA, ...NOVA_SERVICIOS]) {
    assert.ok(item.es.length > 40 && item.en.length > 40, item.id);
  }
});

test("0.7.1 lo ya existente en Bear/Gaming se reusa por id, no se duplica", () => {
  const reusados = [...REEMPLAZA, ...NOVA_SERVICIOS]
    .filter((i) => i.reused).map((i) => i.id).sort();
  assert.deepEqual(reusados, [
    "background-apps", "edge-background-off", "search-indexer",
    "telemetry", "widgets-off", "xbox-services",
  ]);
  assert.equal(REEMPLAZA.length, 7);
  assert.equal(NOVA_SERVICIOS.length, 16);
});

test("0.7.4 cosecha WinUtil/Win11Debloat/Sophia en Rendimiento, sin duplicar", () => {
  const ids = [...REEMPLAZA, ...NOVA_SERVICIOS].map((i) => i.id);
  for (const nuevo of [
    "copilot-avisos-off", "sugerencias-finas-off", "anuncios-explorador-off",
    "id-publicidad-off", "escritura-voz-telemetria-off",
    "actividad-inicio-off", "informes-errores-off",
  ]) {
    assert.equal(ids.filter((id) => id === nuevo).length, 1, nuevo);
  }
});

test("0.7.5 subpestañas de Rendimiento: orden y etiquetas", () => {
  const { RENDIMIENTO_TABS } = module.exports;
  assert.deepEqual(RENDIMIENTO_TABS.map((x) => x.id),
    ["general", "reemplaza", "nova", "ram", "debloat"]);
  for (const x of RENDIMIENTO_TABS) assert.ok(x.es && x.en && x.icon, x.id);
});

test("0.8.6 RAM: lista curada, Buscar reusado sin duplicar, protegidos fuera", () => {
  const ids = RAM_ITEMS.map((i) => i.id);
  assert.equal(new Set(ids).size, ids.length, "ids duplicados en RAM");
  assert.equal(ids.length, 22);
  // Buscar (WSearch en manual) se reusa por id, no se duplica en el catálogo.
  assert.equal(ids.filter((id) => id === "search-indexer").length, 1);
  assert.ok(RAM_ITEMS.find((i) => i.id === "search-indexer").reused);
  assert.ok(!ids.includes("search-indexer-off"));
  // Protegidos: nunca un ítem RAM (Defender, spooler, VBS, red, audio...).
  for (const excluido of ["spooler-off", "memory-integrity-off", "sysmain", "telemetry"]) {
    assert.ok(!ids.includes(excluido), `${excluido} no debe estar en RAM`);
  }
  // Cada ítem dice cuánta RAM aprox. y qué pasa, en es/en.
  for (const item of RAM_ITEMS) {
    assert.ok(item.es.includes("RAM aprox."), item.id);
    assert.ok(item.en.includes("Approx. RAM"), item.id);
    assert.ok(item.es.length > 60 && item.en.length > 60, item.id);
  }
  // 0.8.7: ventana Buscar (SearchHost) una sola vez, distinta del indexador.
  assert.equal(ids.filter((id) => id === "buscar-ventana-off").length, 1);
  const buscar = RAM_ITEMS.find((i) => i.id === "buscar-ventana-off");
  assert.ok(buscar.es.includes("SearchHost") && buscar.es.includes("129 MB"));
  assert.ok(buscar.es.includes("Explorador") && buscar.es.includes("Restaurar"));
  for (const id of ["sql-server-manual", "nvidia-app-manual", "powertoys-inicio-off",
                    "lenovo-vantage-manual", "google-play-games-manual",
                    "solidworks-visualize-manual", "adobe-inicio-off"]) {
    assert.ok(ids.includes(id), id);
  }
});
