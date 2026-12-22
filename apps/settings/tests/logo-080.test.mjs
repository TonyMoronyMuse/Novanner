import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (rel) => readFileSync(new URL(rel, import.meta.url), "utf8");
const app = read("../src/App.tsx");
const configTs = read("../src/config.ts");
const rustConfig = read("../../../crates/norbanner-config/src/lib.rs");

test("0.8.0 logo Norbanner 0.2.23: aspecto actual por defecto", () => {
  // Completo y sin redondear por defecto en TS y en Rust:
  // integrar 0.2.23 no llena/recorta el logo de nadie solo.
  assert.match(app, /logoFit = config\?\.bar\.logoFit \?\? "contain"/);
  assert.match(app, /logoRounding = config\?\.bar\.logoRounding \?\? 0/);
  assert.match(rustConfig, /logo_fit: String = "contain"\.into\(\)/);
  assert.match(rustConfig, /logo_rounding: u32 = 0/);
  // Las opciones nuevas existen: ajuste, forma y deslizador.
  assert.match(app, /value: "cover", label: t\.logoFitCover/);
  assert.match(app, /value: "100", label: t\.logoShapeCircle/);
  assert.match(app, /<Slider label=\{t\.logoRounding\} min=\{0\} max=\{100\}/);
  assert.match(configTs, /logoPreview = \(path: string, cover: boolean\)/);
});

test("0.8.0 About basada en Norbanner 0.2.23, Bear 0.5.3", () => {
  for (const lang of ["es", "en"]) {
    const texts = JSON.parse(read(`../src/i18n/${lang}.json`));
    assert.match(texts.aboutBody, /Norbanner 0\.2\.23/);
    assert.match(texts.aboutBody, /Bear Performance 0\.5\.3/);
    assert.ok(texts.logoFit && texts.logoShapeCircle && texts.logoRounding);
  }
  for (const lang of ["ar", "bn", "fr", "hi", "pt", "zh"]) {
    const texts = JSON.parse(read(`../src/i18n/${lang}.json`));
    assert.ok(texts.logoFit && texts.logoShapeCircle && texts.logoRounding, lang);
  }
});
