import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { transformWithEsbuild } from "vite";

// 0.7.7: menú contextual configurable y subpestañas. Se compilan
// MenuContextual.tsx y SubTabs.tsx sin WebView ni Tauri y se
// comparan con el catálogo Rust, que es quien sanea lo guardado.
const source = fileURLToPath(new URL("../src/", import.meta.url));
const repo = fileURLToPath(new URL("../../../", import.meta.url));

async function load(file, stubs = {}) {
  const filename = path.join(source, file);
  const { code } = await transformWithEsbuild(readFileSync(filename, "utf8"), filename, {
    format: "cjs", jsx: "automatic",
  });
  const module = { exports: {} };
  const base = createRequire(filename);
  const require = (id) => (id in stubs ? stubs[id] : base(id));
  new Function("require", "module", "exports", code)(require, module, module.exports);
  return module.exports;
}

const { MENU_GROUPS } = await load("MenuContextual.tsx", {
  "./controls": { Card: () => null, Row: () => null, Toggle: () => null },
});
const { SECTION_TABS, TARGET_SUBTAB } = await load("SubTabs.tsx");

const rustCatalog = readFileSync(
  path.join(repo, "crates/norbanner-config/src/menu_contextual.rs"), "utf8",
);
const rustIds = [...rustCatalog.split("#[cfg(test)]")[0]
  .matchAll(/"([a-z-]+\.[a-z-]+)"/g)].map((m) => m[1]);

test("0.7.7 catálogo del menú: TS y Rust coinciden, 73 entradas", () => {
  const tsIds = MENU_GROUPS.flatMap((g) => g.entries.map((e) => e.id));
  assert.deepEqual(tsIds, rustIds);
  assert.equal(tsIds.length, 73);
  assert.equal(new Set(tsIds).size, 73);
  for (const group of MENU_GROUPS) {
    assert.ok(group.es && group.en, group.id);
    for (const entry of group.entries) {
      assert.ok(entry.id.startsWith(`${group.id}.`), entry.id);
      assert.ok(entry.es.length > 2 && entry.en.length > 2, entry.id);
    }
  }
});

test("0.7.7 la tarjeta vive en Escritorio y guarda menuOcultas", () => {
  const app = readFileSync(path.join(source, "App.tsx"), "utf8");
  assert.match(app, /<MenuContextualCard t=\{t\} es=\{es\} ocultas=\{config\.menuOcultas\}/);
  assert.match(app, /onChange=\{\(menuOcultas\) => change\(\{ menuOcultas \}\)\}/);
  // Buscable: la tarjeta, cada grupo y cada entrada.
  assert.match(app, /target: "menu-contextual", keywords: "menu contextual clic derecho/);
  assert.match(app, /MENU_GROUPS\.flatMap/);
  const config = readFileSync(path.join(source, "config.ts"), "utf8");
  assert.match(config, /menuOcultas\?: string\[\]/);
  assert.match(config, /settingsTabs\?: Record<string, string>/);
});

test("0.7.7 subpestañas: TS y Rust coinciden; las cortas no llevan", () => {
  const lib = readFileSync(
    path.join(repo, "crates/norbanner-config/src/lib.rs"), "utf8",
  );
  const block = lib.split("pub const SETTINGS_TABS")[1].split("];")[0];
  const rustTabs = {};
  for (const m of block.matchAll(/\(\s*"([a-z]+)",\s*&\[([^\]]*)\]\s*,?\s*\)/g)) {
    rustTabs[m[1]] = [...m[2].matchAll(/"([a-z]+)"/g)].map((x) => x[1]);
  }
  assert.deepEqual(
    Object.fromEntries(Object.entries(SECTION_TABS).map(([k, v]) => [k, [...v]])),
    rustTabs,
  );
  // Secciones cortas sin subpestañas.
  for (const short of ["sound", "general", "plugins", "pluginsft", "desinstalar", "about"]) {
    assert.ok(!(short in SECTION_TABS), short);
  }
  const app = readFileSync(path.join(source, "App.tsx"), "utf8");
  for (const section of Object.keys(SECTION_TABS)) {
    assert.match(app, new RegExp(`${section}: subTabs\\("${section}"`), section);
  }
  for (const short of ["sound", "general", "about"]) {
    assert.doesNotMatch(app, new RegExp(`${short}: subTabs`), short);
  }
  // Persistencia por sección y salto del buscador.
  assert.match(app, /active=\{config\.settingsTabs\?\.\[sectionId\]\}/);
  assert.match(app, /onSelect=\{\(id\) => change\(\{ settingsTabs: \{ \[sectionId\]: id \} \}\)\}/);
  assert.match(app, /TARGET_SUBTAB\[target\]/);
});

test("0.7.7 cada tarjeta buscable de sección con subpestañas tiene la suya", () => {
  for (const [target, [section, tab]] of Object.entries(TARGET_SUBTAB)) {
    assert.ok(SECTION_TABS[section]?.includes(tab), `${target} -> ${section}/${tab}`);
  }
  assert.deepEqual(TARGET_SUBTAB["menu-contextual"], ["desktop", "menu"]);
  assert.deepEqual(TARGET_SUBTAB["bar-logo"], ["bar", "elementos"]);
  assert.deepEqual(TARGET_SUBTAB["shortcut-commands"], ["shortcuts", "comandos"]);
});

test("0.7.7 i18n: claves nuevas en los 8 idiomas, es real", () => {
  const keys = [
    "contextMenu", "contextMenuHint", "contextMenuNote", "contextMenuShowAll",
    "tabGallery", "tabAnimated", "tabColour", "tabThemesClaude",
    "tabBarPosition", "tabClockScroll", "tabMainShortcuts", "tabAnimations",
  ];
  const langs = {};
  for (const lang of ["ar", "bn", "en", "es", "fr", "hi", "pt", "zh"]) {
    langs[lang] = JSON.parse(readFileSync(path.join(source, `i18n/${lang}.json`), "utf8"));
    for (const key of keys) assert.ok(langs[lang][key], `${lang}.${key}`);
  }
  assert.equal(langs.es.contextMenu, "Menú contextual");
  assert.notEqual(langs.es.contextMenuHint, langs.en.contextMenuHint);
  // Paridad total de claves entre idiomas.
  const reference = Object.keys(langs.en).sort();
  for (const lang of Object.keys(langs)) {
    assert.deepEqual(Object.keys(langs[lang]).sort(), reference, lang);
  }
});
