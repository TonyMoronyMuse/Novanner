import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (rel) => readFileSync(new URL(rel, import.meta.url), "utf8");
const app = read("../src/App.tsx");
const config = read("../src/config.ts");
const es = JSON.parse(read("../src/i18n/es.json"));
const en = JSON.parse(read("../src/i18n/en.json"));

test("0.7.6 modo ligero: tipo y valores en la config", () => {
  assert.match(config, /lightMode\?: "auto" \| "ligero" \| "completo"/);
});

test("0.7.6 modo ligero: tarjeta Auto/Ligero/Completo en Rendimiento", () => {
  assert.match(app, /<Card id="light-mode" title=\{t\.lightMode\}/);
  // Sin campo (config vieja) la UI muestra Auto.
  assert.match(app, /value=\{config\.appearance\.lightMode \?\? "auto"\}/);
  for (const value of ["auto", "ligero", "completo"]) {
    assert.ok(app.includes(`value: "${value}"`), value);
  }
  assert.match(app, /onChange=\{\(lightMode\) => change\(\{ appearance: \{ lightMode \} \}\)\}/);
  // La tarjeta va en la subpestaña General de Rendimiento, antes
  // del perfil de rendimiento que ya existía.
  assert.ok(app.indexOf('id="light-mode"') < app.indexOf('id="performance-profile"'));
});

test("0.7.6 modo ligero: buscable en el buscador de Configuración", () => {
  assert.match(app, /label: t\.lightMode, hint: t\.lightModeIntro, target: "rendimiento-tab-general"/);
  assert.match(app, /keywords: "ligero light mode modo auto completo gpu integrada/);
});

test("0.7.6 modo ligero: textos honestos en español e inglés", () => {
  for (const key of [
    "lightMode", "lightModeIntro", "lightModeAuto", "lightModeLight",
    "lightModeFull", "lightModeHint", "lightModeRestart",
  ]) {
    assert.ok(es[key]?.length > 2, `es ${key}`);
    assert.ok(en[key]?.length > 2, `en ${key}`);
  }
  assert.equal(es.lightModeLight, "Ligero");
  assert.equal(es.lightModeFull, "Completo");
  // El criterio Auto, tal cual lo aplica la shell.
  assert.match(es.lightModeHint, /sin GPU dedicada|no hay GPU dedicada/);
  assert.match(es.lightModeHint, /12 GiB/);
  assert.match(es.lightModeHint, /4 hilos o menos/);
  assert.match(en.lightModeHint, /12 GiB/);
  // Qué apaga y el aviso de reinicio de la parte WebView2.
  assert.match(es.lightModeHint, /cristal líquido ni blur/);
  assert.match(es.lightModeRestart, /reinicio/);
  assert.match(es.lightModeRestart, /widgets web/);
});

test("0.7.6 modo ligero: todas las lenguas traen las claves", () => {
  for (const lang of ["fr", "pt", "zh", "hi", "ar", "bn"]) {
    const texts = JSON.parse(read(`../src/i18n/${lang}.json`));
    assert.ok(texts.lightMode && texts.lightModeHint, lang);
    assert.equal(Object.keys(texts).length, Object.keys(en).length, lang);
  }
});
