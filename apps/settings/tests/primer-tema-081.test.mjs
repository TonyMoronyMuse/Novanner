import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { transformWithEsbuild } from "vite";

const read = (rel) => readFileSync(new URL(rel, import.meta.url), "utf8");

// Compile primer-tema.ts to CommonJS without a WebView.
async function loadPrimerTema() {
  const filename = path.join(
    fileURLToPath(new URL("../src/", import.meta.url)),
    "primer-tema.ts",
  );
  const { code } = await transformWithEsbuild(readFileSync(filename, "utf8"), filename, {
    format: "cjs",
  });
  const module = { exports: {} };
  const require = createRequire(filename);
  new Function("require", "module", "exports", code)(require, module, module.exports);
  return module.exports;
}

test("0.8.1 varsDePaleta: variables --m3-* y solo colores válidos", async () => {
  const { varsDePaleta } = await loadPrimerTema();
  assert.deepEqual(
    varsDePaleta({
      surface: "#201a17",
      onSurface: "#ece0db",
      surfaceContainerLow: "#1a1512",
      primary: "rojo",
      outline: "#12345",
    }),
    {
      "--m3-surface": "#201a17",
      "--m3-on-surface": "#ece0db",
      "--m3-surface-container-low": "#1a1512",
    },
  );
});

test("0.8.1 sin destello: paleta nativa antes de mostrar la ventana", () => {
  const main = read("../src-tauri/src/main.rs");
  // La paleta activa se calcula en Rust antes de crear la
  // ventana y su surface es el fondo, no un genérico.
  assert.match(main, /fn palette_roles\(/);
  assert.match(main, /let roles = palette_roles\(/);
  assert.match(main, /\.background_color\(blank\)/);
  assert.match(main, /\.initialization_script\(&init_script\)/);
  assert.match(main, /fn theme_init_script\(/);
  // Ya no existe el fondo genérico claro/oscuro de antes.
  assert.doesNotMatch(main, /Color\(250, 248, 255, 255\)/);
  // Respaldo en el frontend, antes del primer render.
  const mainTsx = read("../src/main.tsx");
  assert.match(mainTsx, /aplicarPaletaGuardada\(\);/);
  assert.ok(
    mainTsx.indexOf("aplicarPaletaGuardada();") <
      mainTsx.indexOf("createRoot(document"),
    "la paleta guardada se aplica antes de montar React",
  );
  const app = read("../src/App.tsx");
  assert.match(app, /guardarPaleta\(palette\);/);
});
