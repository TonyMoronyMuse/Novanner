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

const { MENU_GROUPS, ordenarEntradasMenu } = await load("MenuContextual.tsx", {
  "./controls": { Card: () => null, Row: () => null, Toggle: () => null },
});
const { SECTION_TABS, TARGET_SUBTAB } = await load("SubTabs.tsx");

const rustCatalog = readFileSync(
  path.join(repo, "crates/norbanner-config/src/menu_contextual.rs"), "utf8",
);
const rustIds = [...rustCatalog.split("#[cfg(test)]")[0]
  // Sin guión final: el prefijo dinámico "anadir-widget.plugin-"
  // no es una entrada del catálogo.
  .matchAll(/"([a-z-]+\.[a-z]+(?:-[a-z]+)*)"/g)].map((m) => m[1]);

test("0.7.7 catálogo del menú: TS y Rust coinciden, 83 entradas", () => {
  const tsIds = MENU_GROUPS.flatMap((g) => g.entries.map((e) => e.id));
  assert.deepEqual(tsIds, rustIds);
  assert.equal(tsIds.length, 83);
  assert.equal(new Set(tsIds).size, 83);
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

test("0.7.8 desactivadas al final de su grupo, activas en orden original", () => {
  for (const group of MENU_GROUPS) {
    const original = group.entries.map((e) => e.id);
    // Sin desactivadas: orden intacto.
    assert.deepEqual(ordenarEntradasMenu(group.entries, new Set()).map((e) => e.id), original);
    // Desactiva la 1ª, la 3ª y la última (si hay): bajan al final
    // de SU grupo en orden original; el resto no se mueve.
    const off = new Set([original[0], original[2], original.at(-1)].filter(Boolean));
    const shown = ordenarEntradasMenu(group.entries, off).map((e) => e.id);
    assert.deepEqual(shown, [
      ...original.filter((id) => !off.has(id)),
      ...original.filter((id) => off.has(id)),
    ], group.id);
    // Ninguna se pierde ni se duplica, y ninguna sale de su grupo.
    assert.equal(shown.length, original.length);
    assert.deepEqual([...shown].sort(), [...original].sort());
    // Todas desactivadas: orden original completo.
    assert.deepEqual(
      ordenarEntradasMenu(group.entries, new Set(original)).map((e) => e.id), original);
  }
});

test("0.7.8 reactivar devuelve la entrada a su sitio original", () => {
  const group = MENU_GROUPS[0];
  const original = group.entries.map((e) => e.id);
  const off = new Set([original[1], original[4]]);
  assert.deepEqual(ordenarEntradasMenu(group.entries, off).map((e) => e.id), [
    ...original.filter((id) => !off.has(id)),
    original[1], original[4],
  ]);
  off.delete(original[1]); // reactivar una: vuelve a su sitio
  const shown = ordenarEntradasMenu(group.entries, off).map((e) => e.id);
  assert.equal(shown.indexOf(original[1]), 1);
  assert.equal(shown.at(-1), original[4]);
  off.delete(original[4]); // reactivar todas: orden original
  assert.deepEqual(ordenarEntradasMenu(group.entries, off).map((e) => e.id), original);
  // El catálogo no se muta al ordenar.
  assert.deepEqual(group.entries.map((e) => e.id), original);
  // La tarjeta usa el orden nuevo y el buscador sigue por catálogo.
  const card = readFileSync(path.join(source, "MenuContextual.tsx"), "utf8");
  assert.match(card, /ordenarEntradasMenu\(/);
  assert.match(card, /group\.id === "anadir-widget"/);
  const app = readFileSync(path.join(source, "App.tsx"), "utf8");
  assert.match(app, /MENU_GROUPS\.flatMap/);
});

test("0.7.8 externas: inventario + huérfanas apagadas, buscables", async () => {
  const { externasListadas } = await load("MenuContextual.tsx", {
    "./controls": { Card: () => null, Row: () => null, Toggle: () => null },
  });
  const inventario = [
    { id: "windows.open-git-bash-here", label: "Open Git Bash here" },
    { id: "windows.new", label: "Nuevo" },
    { id: "windows.wiztree", label: "WizTree" },
  ];
  // Sin apagadas: el inventario tal cual, en su orden.
  assert.deepEqual(externasListadas(inventario, new Set()), inventario);
  // Apagada una del inventario: sigue listada (baja al final de
  // su grupo al ordenar, como las propias).
  const ocultas = new Set(["windows.new"]);
  assert.deepEqual(
    ordenarEntradasMenu(
      externasListadas(inventario, ocultas).map((e) => ({ id: e.id, es: e.label, en: e.label })),
      ocultas,
    ).map((e) => e.id),
    ["windows.open-git-bash-here", "windows.wiztree", "windows.new"],
  );
  // Apagada una que ya no se inventaría (app desinstalada): se
  // lista detrás con su slug para poder reactivarla; las propias
  // apagadas no se cuelan en el grupo externo.
  assert.deepEqual(
    externasListadas(inventario, new Set(["windows.nvidia-app", "widget.quitar"])),
    [...inventario, { id: "windows.nvidia-app", label: "nvidia app" }],
  );
  // Inventario fallido/vacío: solo las huérfanas apagadas.
  assert.deepEqual(externasListadas([], new Set(["windows.new"])),
    [{ id: "windows.new", label: "new" }]);
  // Cableado: comando, grupo en la tarjeta y buscador.
  const app = readFileSync(path.join(source, "App.tsx"), "utf8");
  assert.match(app, /listarMenuEscritorio\(\)\.then\(setMenuExternas\)/);
  assert.match(app, /externas=\{menuExternas\}/);
  assert.match(app, /externasListadas\(menuExternas/);
  const config = readFileSync(path.join(source, "config.ts"), "utf8");
  assert.match(config, /invoke<EntradaExterna\[\]>\("listar_menu_escritorio"\)/);
  const card = readFileSync(path.join(source, "MenuContextual.tsx"), "utf8");
  assert.match(card, /t\.contextMenuExternal/);
  // i18n: la clave nueva en los 8 idiomas, es real.
  for (const lang of ["ar", "bn", "en", "es", "fr", "hi", "pt", "zh"]) {
    const texts = JSON.parse(readFileSync(path.join(source, `i18n/${lang}.json`), "utf8"));
    assert.ok(texts.contextMenuExternal, lang);
  }
  const es = JSON.parse(readFileSync(path.join(source, "i18n/es.json"), "utf8"));
  assert.match(es.contextMenuExternal, /Windows y otras aplicaciones/);
  assert.doesNotMatch(es.contextMenuNote, /no se pueden apagar/);
});

test("0.7.9 grupo Añadir widget completo: 8 propios en orden del submenú", () => {
  const grupo = MENU_GROUPS.find((g) => g.id === "anadir-widget");
  assert.ok(grupo, "grupo anadir-widget");
  assert.match(grupo.es, /Añadir widget/);
  assert.match(grupo.en, /Add widget/);
  assert.deepEqual(grupo.entries.map((e) => e.id), [
    "anadir-widget.clock", "anadir-widget.music", "anadir-widget.lyrics",
    "anadir-widget.calendar", "anadir-widget.notes", "anadir-widget.system",
    "anadir-widget.claude", "anadir-widget.visualizer",
  ]);
  assert.deepEqual(grupo.entries.map((e) => e.es), [
    "Reloj", "Música", "Letra", "Calendario", "Notas", "Sistema",
    "Claude", "Visualizador",
  ]);
  // Tras el grupo escritorio, que lleva la entrada padre.
  assert.equal(MENU_GROUPS[1].id, "anadir-widget");
  // Sin duplicados con el resto del catálogo.
  const todos = MENU_GROUPS.flatMap((g) => g.entries.map((e) => e.id));
  assert.equal(new Set(todos).size, todos.length);
});

test("0.7.9 widgets de plugin: inventario + huérfanos, desactivadas abajo", async () => {
  const { widgetsPluginListados, idWidgetPlugin } = await load("MenuContextual.tsx", {
    "./controls": { Card: () => null, Row: () => null, Toggle: () => null },
  });
  assert.equal(idWidgetPlugin("pagina-web"), "anadir-widget.plugin-pagina-web");
  assert.equal(idWidgetPlugin("aplicacion"), "anadir-widget.plugin-aplicacion");
  const instalados = [
    { id: "pagina-web", nombre: "Página web" },
    { id: "aplicacion", nombre: "Aplicación" },
    { id: "mi-widget", nombre: "Mi widget" },
    { id: "pagina-web", nombre: "Duplicado" },
  ];
  // Inventario en orden, sin duplicados.
  assert.deepEqual(
    widgetsPluginListados(instalados, new Set()).map((e) => e.id),
    [
      "anadir-widget.plugin-pagina-web",
      "anadir-widget.plugin-aplicacion",
      "anadir-widget.plugin-mi-widget",
    ],
  );
  // Apagado uno ya desinstalado: se lista detrás con su slug
  // para reactivarlo; las demás ocultas no se cuelan.
  assert.deepEqual(
    widgetsPluginListados(instalados, new Set([
      "anadir-widget.plugin-viejo", "widget.quitar", "windows.new",
    ])).map((e) => e.id).at(-1),
    "anadir-widget.plugin-viejo",
  );
  // En el grupo, propios + plugins juntos: las desactivadas
  // bajan al final de TODO el grupo y al reactivar vuelven.
  const grupo = MENU_GROUPS.find((g) => g.id === "anadir-widget");
  const completo = [...grupo.entries, ...widgetsPluginListados(instalados, new Set())];
  const off = new Set(["anadir-widget.clock", "anadir-widget.plugin-pagina-web"]);
  assert.deepEqual(ordenarEntradasMenu(completo, off).map((e) => e.id), [
    ...completo.map((e) => e.id).filter((id) => !off.has(id)),
    "anadir-widget.clock", "anadir-widget.plugin-pagina-web",
  ]);
  off.delete("anadir-widget.clock");
  assert.equal(ordenarEntradasMenu(completo, off)[0].id, "anadir-widget.clock");
  // Cableado: la tarjeta recibe los plugins instalados y el
  // buscador los encuentra.
  const app = readFileSync(path.join(source, "App.tsx"), "utf8");
  assert.match(app, /widgetsPlugin=\{plugins\.map/);
  assert.match(app, /widgetsPluginListados\(/);
  const card = readFileSync(path.join(source, "MenuContextual.tsx"), "utf8");
  assert.match(card, /group\.id === "anadir-widget"/);
  // i18n es/en: la nota menciona el submenú uno a uno.
  const es = JSON.parse(readFileSync(path.join(source, "i18n/es.json"), "utf8"));
  const en = JSON.parse(readFileSync(path.join(source, "i18n/en.json"), "utf8"));
  assert.match(es.contextMenuNote, /Añadir widget.*uno a uno/);
  assert.match(en.contextMenuNote, /Add widget.*one by one/);
});
