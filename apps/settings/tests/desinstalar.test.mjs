import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { transformWithEsbuild } from "vite";

// Compile Desinstalar.tsx without a WebView or Tauri (stubs for its
// imports); only the pure helpers are exercised.
const source = fileURLToPath(new URL("../src/", import.meta.url));
const filename = path.join(source, "Desinstalar.tsx");
const { code } = await transformWithEsbuild(readFileSync(filename, "utf8"), filename, {
  format: "cjs", jsx: "automatic",
});
const module = { exports: {} };
const base = createRequire(filename);
const stubs = {
  "./config": {
    desinstalarPrograma: async () => "",
    listarProgramas: async () => [],
    programaIcono: async () => null,
  },
  "./controls": { Card: () => null, Row: () => null, Toggle: () => null },
};
const require = (id) => (id in stubs ? stubs[id] : base(id));
new Function("require", "module", "exports", code)(require, module, module.exports);
const { formatoTamano, formatoFecha, ordenarProgramas } = module.exports;

test("tamano estimado legible", () => {
  assert.equal(formatoTamano(0), "");
  assert.equal(formatoTamano(512), "512 KB");
  assert.equal(formatoTamano(1536), "1.5 MB");
  assert.equal(formatoTamano(204800), "200 MB");
  assert.equal(formatoTamano(1572864), "1.50 GB");
});

test("fecha de instalacion", () => {
  assert.equal(formatoFecha("20261222"), "2026-12-22");
  assert.equal(formatoFecha(""), "");
  assert.equal(formatoFecha("22/12/2026"), "22/12/2026");
});

test("orden por nombre, tamano y fecha", () => {
  const lista = [
    { nombre: "Beta", tamanoKb: 100, fecha: "20260101" },
    { nombre: "alfa", tamanoKb: 900, fecha: "20250101" },
    { nombre: "Gamma", tamanoKb: 0, fecha: "" },
  ];
  assert.deepEqual(ordenarProgramas(lista, "nombre").map((p) => p.nombre),
    ["alfa", "Beta", "Gamma"]);
  assert.deepEqual(ordenarProgramas(lista, "tamano").map((p) => p.nombre),
    ["alfa", "Beta", "Gamma"]);
  assert.deepEqual(ordenarProgramas(lista, "fecha").map((p) => p.nombre),
    ["Beta", "alfa", "Gamma"]);
});
