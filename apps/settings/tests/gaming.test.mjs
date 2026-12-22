import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import * as React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { transformWithEsbuild } from "vite";

// Compile Gaming.tsx to CommonJS without a WebView, network or Tauri:
// config/controls/webview are stubbed, the tab bar renders for real.
const source = fileURLToPath(new URL("../src/", import.meta.url));
async function loadGaming() {
  const filename = path.join(source, "Gaming.tsx");
  const { code } = await transformWithEsbuild(readFileSync(filename, "utf8"), filename, {
    format: "cjs", jsx: "automatic",
  });
  const fn = () => async () => null;
  const stubs = {
    "@tauri-apps/api/webview": {
      getCurrentWebview: () => ({ onDragDropEvent: async () => () => {} }),
    },
    "./config": Object.fromEntries([
      "performanceAnalyze", "performanceBoostState", "performanceBoostStop",
      "performanceCleanScan", "performanceFpsStop", "performanceFpsTouch",
      "performanceGameRemove", "performanceGamesAdd", "performanceHelper",
      "performancePanel", "performancePing", "performanceProcesses",
      "performanceRunningApps", "performanceSetPref", "performanceStatus",
    ].map((name) => [name, fn()])),
    "./controls": {
      Card: ({ title, children }) => React.createElement("section", null, title, children),
      Row: ({ label, children }) => React.createElement("div", null, label, children),
      Toggle: () => null,
      Select: () => null,
      Slider: () => null,
      ColourInput: () => null,
    },
  };
  const module = { exports: {} };
  const base = createRequire(filename);
  const require = (id) => (id in stubs ? stubs[id] : base(id));
  new Function("require", "module", "exports", code)(require, module, module.exports);
  return module.exports;
}

const gamingSource = () => readFileSync(path.join(source, "Gaming.tsx"), "utf8");

test("sub-tabs follow the original Bear order, Settings last", async () => {
  const { GAMING_TABS } = await loadGaming();
  assert.deepEqual(GAMING_TABS.map((t) => t.id), [
    "resumen", "optimizar", "juegos", "fps", "mira", "red", "limpieza",
    "memoria", "inicio", "procesos", "mipc", "restaurar", "ajustes",
  ]);
  assert.deepEqual(GAMING_TABS.map((t) => t.es), [
    "Resumen", "Optimizar", "Juegos", "FPS", "Mira", "Red", "Limpieza",
    "Memoria", "Inicio", "Procesos", "Mi PC", "Restaurar", "Ajustes",
  ]);
  assert.ok(GAMING_TABS.every((t) => t.en && t.icon));
});

test("tab bar is an accessible tablist and restores the last tab", async () => {
  const { Gaming } = await loadGaming();
  const html = renderToStaticMarkup(React.createElement(Gaming, {
    es: true,
    gaming: { lastTab: "memoria", rememberTab: true },
    onGaming: () => {},
  }));
  assert.match(html, /role="tablist"/);
  assert.equal((html.match(/role="tab"/g) ?? []).length, 13);
  assert.equal((html.match(/aria-selected="true"/g) ?? []).length, 1);
  // Memoria is the selected tab, wired to its panel.
  assert.match(html, /id="gaming-tab-memoria"[^>]*aria-selected="true"/);
  assert.match(html, /aria-controls="gaming-panel-memoria"/);
  assert.match(html, /role="tabpanel"[^>]*aria-labelledby="gaming-tab-memoria"/);
  // Roving tabindex: only the selected tab is in the tab order.
  assert.equal((html.match(/tabindex="0"/g) ?? []).length, 1);
  // Labels appear in Bear order.
  const labels = ["Resumen", "Optimizar", "Juegos", "FPS", "Mira", "Red",
    "Limpieza", "Memoria", "Inicio", "Procesos", "Mi PC", "Restaurar", "Ajustes"];
  const positions = labels.map((label) => html.indexOf(`>${label}<`));
  assert.ok(positions.every((p) => p >= 0), positions.join(","));
  assert.deepEqual([...positions].sort((a, b) => a - b), positions);
});

test("remembering off always opens Overview; unknown tabs fall back", async () => {
  const { Gaming } = await loadGaming();
  for (const gaming of [
    { lastTab: "memoria", rememberTab: false },
    { lastTab: "inventada", rememberTab: true },
    undefined,
  ]) {
    const html = renderToStaticMarkup(React.createElement(Gaming, {
      es: false, gaming, onGaming: () => {},
    }));
    assert.match(html, /id="gaming-tab-resumen"[^>]*aria-selected="true"/);
  }
});

test("selecting a tab persists it in config; keyboard moves between tabs", () => {
  const code = gamingSource();
  assert.match(code, /if \(rememberTab\) onGaming\(\{ lastTab: id \}\)/);
  assert.match(code, /onGaming\(v \? \{ rememberTab: true, lastTab: tab \}/);
  for (const key of ["ArrowRight", "ArrowLeft", "Home", "End"]) {
    assert.ok(code.includes(`"${key}"`), key);
  }
});

test("existing content is dealt into the Bear sub-tabs", () => {
  const code = gamingSource();
  const panels = [...code.matchAll(/panel\("(\w+)"/g)].map((m) => m[1]);
  // First panel() is the loading state (panel(tab, ...)); then one per tab.
  assert.deepEqual(panels, [
    "resumen", "optimizar", "juegos", "fps", "mira", "red", "limpieza",
    "memoria", "inicio", "procesos", "mipc", "restaurar", "ajustes",
  ]);
  const section = (id) => {
    const start = code.indexOf(`panel("${id}"`);
    const next = code.indexOf('panel("', start + 1);
    return code.slice(start, next < 0 ? undefined : next);
  };
  // Resumen: estado general + análisis + Apagar Gaming.
  assert.match(section("resumen"), /Estado general/);
  assert.match(section("resumen"), /analysisCard\(true\)/);
  assert.match(section("resumen"), /Apagar Gaming/);
  // Optimizar: presets + perfiles + catálogo sin el grupo de red.
  assert.match(section("optimizar"), /gaming-presets/);
  assert.match(section("optimizar"), /gaming-profiles/);
  assert.match(section("optimizar"), /g\.id !== "network"/);
  // Juegos: biblioteca + Game Boost.
  assert.match(section("juegos"), /gaming-games/);
  assert.match(section("juegos"), /gaming-boost/);
  // Red: tweaks de red + DNS + DSCP + adaptadores/ping abajo.
  const red = section("red");
  assert.match(red, /g\.id === "network"/);
  assert.ok(red.indexOf("gaming-dns") < red.indexOf("gaming-dscp"));
  assert.ok(red.indexOf("gaming-dscp") < red.indexOf("gaming-network"));
  // Restaurar: historial + restaurar todo + punto de restauración.
  assert.match(section("restaurar"), /gaming-history/);
  assert.match(section("restaurar"), /Restaurar todo/);
  assert.match(section("restaurar"), /Crear punto de restauración ahora/);
  // Ajustes: atajos y comportamiento, sin duplicar ajustes generales.
  assert.match(section("ajustes"), /Atajo FPS/);
  assert.match(section("ajustes"), /Atajo mira/);
  assert.match(section("ajustes"), /Recordar la última subpestaña/);
  // The hotkey inputs live only in Ajustes.
  assert.equal((code.match(/aria-label=\{L\("Atajo FPS"/g) ?? []).length, 1);
});

test("live data only loads while its sub-tab is visible; ping only on press", () => {
  const code = gamingSource();
  assert.match(code, /tab === "memoria"[\s\S]*?setInterval\(\(\) => void loadPanel\("memory"\), 2000\)/);
  assert.match(code, /tab === "procesos"[\s\S]*?setInterval\(\(\) => void loadPanel\("processes"\), 5000\)/);
  // Ping is wired to buttons that name the host first, never to an effect.
  assert.match(code, /onClick=\{\(\) => void doPing\("gateway"\)\}/);
  assert.match(code, /Ping a Cloudflare \(1\.1\.1\.1\)/);
  assert.match(code, /Ping a Google \(8\.8\.8\.8\)/);
  assert.match(code, /Ping a tu router/);
  const effects = code.slice(code.indexOf("useEffect(() => {"), code.indexOf("const run ="));
  assert.ok(!effects.includes("doPing"), "ping must not run from an effect");
  assert.ok(!effects.includes("performancePing"), "ping must not run from an effect");
});

test("dangerous actions confirm by name and keep their gates", () => {
  const code = gamingSource();
  // Kill: confirmation names the process; Novanner asks an extra warning;
  // critical/helper rows are disabled.
  assert.match(code, /¿Terminar \$\{p\.name\} \(PID \$\{p\.pid\}\)\?/);
  assert.match(code, /p\.class === "own"[\s\S]*?es Novanner/);
  assert.match(code, /disabled=\{busy \|\| r\.class === "critical" \|\| r\.class === "helper"\}/);
  assert.match(code, /command: "kill-process", pid: p\.pid, name: p\.name, confirmOwn/);
  // Startup: reversible toggle through the helper, entry never deleted.
  assert.match(code, /command: "startup-toggle", id: entry\.id, enabled/);
  assert.match(code, /la entrada no se borra/);
  // Standby purge: confirmation with the honest 32 GB warning.
  assert.match(code, /askConfirm\([\s\S]*?Purgar la memoria standby/);
  assert.match(code, /con 32 GB casi nunca ayuda/);
  // FPS/crosshair still off by default.
  assert.match(code, /fps: \{\s*\n\s*enabled: false/);
  assert.match(code, /crosshair: \{\s*\n\s*enabled: false/);
});

test("own Novanner dialog, restore-point reason, fluid content (0.5.3)", () => {
  const code = gamingSource();
  // No WebView confirm/alert anywhere in Gaming: no «tauri.localhost dice».
  assert.ok(!/window\.confirm|window\.alert/.test(code.replace(/\/\/[^\n]*/g, "")));
  assert.match(code, /<NovaDialog/); // 0.7.2: diálogo compartido con portal
  assert.match(code, /Novanner by TonyMorony/);
  // Restore point: real reason from the helper, apply-anyway offered.
  assert.match(code, /protection-off/);
  assert.match(code, /Crear un punto de restauración/);
  assert.match(code, /Aplicar de todos modos/);
  assert.match(code, /frequency/);
  // Fluid content: no fixed 820px column, optionals grid grows.
  const css = readFileSync(path.join(source, "styles.css"), "utf8");
  assert.match(css, /\.page > \* \{ width: 100%; max-width: none;/);
  assert.ok(!/\.page > \* \{[^}]*max-width: 820px/.test(css));
  assert.match(css, /\.gaming-optionals-grid \{[^}]*auto-fit/);
});

test("disabled restore service named and fixable, empty history explained (0.5.5)", () => {
  const code = gamingSource();
  assert.match(code, /service-disabled/);
  assert.match(code, /Habilitar servicio y crear punto/);
  assert.match(code, /restore-point-fix/);
  assert.match(code, /se llenará cuando Novanner aplique un cambio real/);
});
