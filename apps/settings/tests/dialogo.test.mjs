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

test("0.7.3 NovaDialog con el tema activo, sin colores fijos ajenos", () => {
  const css = src("styles.css");
  const app = src("App.tsx");
  // La paleta --m3-* va también a :root: el portal en body la hereda.
  assert.match(app, /document\.documentElement/);
  assert.match(app, /root\.style\.setProperty/);
  // Variables derivadas definidas en :root, no solo en .app.
  const rootBlock = css.match(/:root \{[^}]*\}/s)[0];
  for (const v of ["--accent:", "--pane:", "--pane-edge:", "--accent-glow:"]) {
    assert.ok(rootBlock.includes(v), `:root debe definir ${v}`);
  }
  // El bloque del diálogo usa variables del tema y ningún color fijo
  // azul/gris (hex/rgba) ajeno: superficie, borde, acento, peligro.
  const dialog = css.slice(css.indexOf(".nova-dialog-backdrop"),
    css.indexOf(".gaming-panel::-webkit-scrollbar"));
  assert.match(dialog, /var\(--accent\)/);
  assert.match(dialog, /var\(--pane\)/);
  assert.match(dialog, /var\(--m3-on-surface\)/);
  assert.match(dialog, /var\(--m3-error\)/);
  assert.match(dialog, /var\(--m3-on-error\)/);
  assert.match(dialog, /var\(--m3-on-primary\)/);
  assert.match(dialog, /border-radius: var\(--radius-xl\)/);
  // #fff solo como brillo mezclado con el acento, igual que los
  // botones primarios del resto del tema.
  assert.doesNotMatch(dialog.replaceAll("#fff", ""), /#[0-9a-fA-F]{3,8}\b/,
    "el diálogo no debe llevar colores hex fijos ajenos al tema");
  assert.doesNotMatch(dialog, /rgba\(/,
    "el diálogo no debe llevar rgba fijos ajenos al tema");
});
