import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (rel) => readFileSync(new URL(rel, import.meta.url), "utf8");

// 0.8.2: la 0.8.1 inyectaba la paleta antes de crear la
// ventana y aun así se veía ~1 s de otro color (el primer
// pintado del control WebView2 antes de que la página
// cargara). Ahora la ventana nace oculta y solo se muestra
// cuando la página avisa de que ya pintó con el tema.
test("0.8.2 sin destello: oculta hasta que la página pinta con el tema", () => {
  const main = read("../src-tauri/src/main.rs");
  // Nace oculta siempre, haya sitio guardado o no.
  assert.match(main, /\.visible\(false\)/);
  assert.doesNotMatch(main, /\.visible\(!restore\)/);
  // El aviso de la página la muestra; registrado como comando.
  assert.match(main, /fn ventana_lista\(/);
  assert.match(main, /ventana_lista,/);
  // Fondo del control WebView2 del color del tema, no el
  // blanco por defecto del control.
  assert.match(main, /SetDefaultBackgroundColor/);
  assert.match(main, /fn fondo_webview\(/);
  // Red de seguridad nativa: nunca invisible para siempre.
  assert.match(main, /fn mostrar_si_no_avisa\(/);
  assert.match(main, /Duration::from_secs\(5\)/);
  // Una segunda apertura antes del primer frame no la
  // muestra a medias.
  assert.match(main, /VENTANA_LISTA\.load/);

  const app = read("../src/App.tsx");
  // Avisa tras aplicar la paleta y pintar un frame (doble
  // rAF), con el surface para el fondo nativo; y una red de
  // seguridad en la página si la paleta no llega.
  assert.match(app, /ventanaLista\(surface\)/);
  assert.match(app, /requestAnimationFrame\(\(\) =>\s*requestAnimationFrame/);
  assert.match(app, /setTimeout\(\(\) => void ventanaLista\(\), 2500\)/);

  const config = read("../src/config.ts");
  assert.match(config, /invoke<void>\("ventana_lista"/);

  // Fondo crítico en el HTML con el surface inyectado.
  const html = read("../index.html");
  assert.match(html, /background:var\(--m3-surface/);
});
