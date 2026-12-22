import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (rel) => readFileSync(new URL(rel, import.meta.url), "utf8");
const app = read("../src/App.tsx");
const config = read("../src/config.ts");
const es = JSON.parse(read("../src/i18n/es.json"));
const en = JSON.parse(read("../src/i18n/en.json"));

test("0.7.6 exportar/importar: comandos y tarjeta en General", () => {
  assert.match(config, /invoke<string \| null>\("exportar_configuracion"\)/);
  assert.match(config, /invoke<ResumenImportacion \| null>\("validar_importacion"\)/);
  assert.match(config, /invoke<string>\("importar_configuracion", \{ ruta \}\)/);
  assert.match(app, /<Card id="config-backup" title=\{t\.configBackupTitle\}/);
  // En la sección General, antes de Actualizaciones.
  const general = app.indexOf("general: <>");
  const tarjeta = app.indexOf('id="config-backup"');
  const updates = app.indexOf('id="updates"');
  assert.ok(general < tarjeta && tarjeta < updates);
});

test("0.7.6 exportar/importar: confirmación NovaDialog con respaldo", () => {
  assert.match(app, /<NovaDialog danger disabled=\{configBusy\}\s+title=\{t\.configImportConfirmTitle\}/);
  assert.match(es.configImportConfirmBody, /respaldo con fecha/);
  assert.match(es.configImportConfirmBody, /respaldos-config/);
  assert.match(es.configImportConfirmBody, /reiniciar Novanner/);
  assert.match(es.configImportDone, /Respaldo de la anterior/);
});

test("0.7.6 exportar/importar: buscable y textos honestos", () => {
  assert.match(app, /label: t\.configBackupTitle, hint: t\.configBackupHint, target: "config-backup"/);
  assert.match(app, /keywords: "exportar importar configuracion backup respaldo/);
  // Qué incluye y qué no, en la propia tarjeta.
  assert.match(es.configBackupHint, /modo ligero/);
  assert.match(es.configBackupHint, /No incluye sesiones ni cookies/);
  assert.match(es.configBackupHint, /historial de tweaks/);
  assert.match(en.configBackupHint, /does not include web-widget sessions/);
  for (const lang of ["fr", "pt", "zh", "hi", "ar", "bn"]) {
    const texts = JSON.parse(read(`../src/i18n/${lang}.json`));
    assert.ok(texts.configBackupTitle && texts.configImportConfirmBody, lang);
    assert.equal(Object.keys(texts).length, Object.keys(en).length, lang);
  }
});
