import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// 0.7.2: el cuadro de confirmación salía pegado arriba y recortado
// (Tony en Rendimiento y en Desinstalar) porque se montaba dentro de
// `.page`, que hace scroll y lleva animación con transform: el
// `position: fixed` del backdrop se refería a la página entera. El
// diálogo compartido se monta con portal en document.body y todas
// las superficies lo usan; ninguna pinta su propio backdrop.
const src = (name) => readFileSync(new URL(`../src/${name}`, import.meta.url), "utf8");

test("0.7.2 NovaDialog: portal al body, Escape y foco", () => {
  const controls = src("controls.tsx");
  assert.match(controls, /createPortal\(/);
  assert.match(controls, /document\.body/);
  assert.match(controls, /e\.key === "Escape"/);
  assert.match(controls, /danger \? cancelRef : confirmRef/);
});

test("0.7.2 todas las confirmaciones usan NovaDialog (Rendimiento, Desinstalar, Gaming, Plugins)", () => {
  for (const file of ["RendimientoExtra.tsx", "Desinstalar.tsx", "Gaming.tsx", "App.tsx"]) {
    const code = src(file);
    assert.match(code, /<NovaDialog[\s>]/, `${file} debe usar NovaDialog`);
    assert.doesNotMatch(code, /nova-dialog-backdrop/,
      `${file} no debe pintar su propio backdrop dentro de la página`);
  }
});

test("0.7.2 CSS: diálogo en la mitad de la ventana y completo", () => {
  const css = src("styles.css");
  assert.match(css, /\.nova-dialog-backdrop \{[^}]*position: fixed; inset: 0;[^}]*place-items: center;/s);
  assert.match(css, /\.nova-dialog \{[^}]*max-height: min\(calc\(100dvh - 40px\), 720px\)/s);
});
