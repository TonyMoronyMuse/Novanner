import assert from "node:assert/strict";
import test from "node:test";

// El modelo es TypeScript puro (solo sintaxis borrable): Node >= 22.18
// lo importa directo con type-stripping, sin compilar nada.
import {
  builtinPresets, ensureDesign, legacyToDesign, makeLayer, parseImport,
  radialLayers, serializeExport, validateDesign, MAX_LAYERS,
} from "../src/crosshair/model.ts";

const legacy = (patch = {}) => ({
  enabled: false, style: "cross", color: "#00FF66", size: 24,
  thickness: 2, gap: 4, opacity: 0.9, outline: true,
  offsetX: 0, offsetY: 0, fullscreenOnly: true, hotkey: "ctrl+alt+c",
  ...patch,
});

test("legacy cross migrates to 4 rotated line arms keeping look", () => {
  const d = legacyToDesign(legacy());
  assert.equal(d.layers.length, 4);
  assert.ok(d.layers.every((l) => l.kind === "line"));
  assert.deepEqual(d.layers.map((l) => l.rotation), [0, 90, 180, 270]);
  assert.ok(d.layers.every((l) => l.color === "#00FF66" && l.opacity === 0.9));
  assert.ok(d.layers.every((l) => l.gap === 4 && l.thickness === 2));
  assert.ok(d.layers.every((l) => l.outlineWidth === 1));
  // size 24 = diámetro: hueco 4 + brazo 8 por lado.
  assert.ok(d.layers.every((l) => l.width === 8));
});

test("legacy dot and circle migrate; unknown style falls back to cross", () => {
  const dot = legacyToDesign(legacy({ style: "dot", outline: false }));
  assert.equal(dot.layers.length, 1);
  assert.equal(dot.layers[0].kind, "dot");
  assert.equal(dot.layers[0].width, 24);
  assert.equal(dot.layers[0].outlineWidth, 0);

  const circle = legacyToDesign(legacy({ style: "circle" }));
  assert.equal(circle.layers[0].kind, "circle");
  assert.equal(circle.layers[0].width, 24);
  assert.equal(circle.layers[0].thickness, 2);

  const weird = legacyToDesign(legacy({ style: "inventado", color: "rojo" }));
  assert.equal(weird.layers.length, 4);
  assert.ok(weird.layers.every((l) => l.color === "#00FF66"));
});

test("ensureDesign keeps a saved design, migrates when absent or empty", () => {
  const saved = { id: "mio", name: "Mío", layers: [makeLayer("dot")] };
  assert.equal(ensureDesign({ ...legacy(), design: saved }), saved);
  assert.equal(ensureDesign(legacy()).id, "design-legacy");
  assert.equal(
    ensureDesign({ ...legacy(), design: { id: "x", name: "X", layers: [] } }).id,
    "design-legacy",
  );
});

test("radial generator: 3-8 arms, clamped, evenly rotated", () => {
  for (const arms of [3, 5, 6, 8]) {
    const layers = radialLayers({ arms, gap: 5, length: 11, thickness: 2 });
    assert.equal(layers.length, arms);
    assert.equal(new Set(layers.map((l) => l.id)).size, arms);
    layers.forEach((l, i) => {
      assert.equal(l.kind, "line");
      assert.ok(Math.abs(l.rotation - (i * 360) / arms) < 0.01);
      assert.equal(l.gap, 5);
      assert.equal(l.width, 11);
    });
  }
  assert.equal(radialLayers({ arms: 99, gap: 0, length: 1, thickness: 1 }).length, 8);
  assert.equal(radialLayers({ arms: 1, gap: 0, length: 1, thickness: 1 }).length, 3);
});

test("builtin presets are our own, unique ids, Nova/MRNY colors", () => {
  const presets = builtinPresets();
  const ids = presets.map((p) => p.id);
  assert.deepEqual(ids, [
    "builtin-clasica", "builtin-punto", "builtin-circulo", "builtin-t",
    "builtin-chevron", "builtin-radial3", "builtin-radial5",
    "builtin-radial6", "builtin-nova", "builtin-mrny",
  ]);
  for (const p of presets) {
    const v = validateDesign(p);
    assert.ok(v.ok, `${p.id}: ${v.errors.join("; ")}`);
  }
  const nova = presets.find((p) => p.id === "builtin-nova");
  assert.ok(nova.layers.every((l) => l.color === "#00BFFF"));
  const mrny = presets.find((p) => p.id === "builtin-mrny");
  assert.ok(mrny.layers.every((l) => l.color === "#E61414"));
  assert.equal(presets.find((p) => p.id === "builtin-radial3").layers.length, 3);
  assert.equal(presets.find((p) => p.id === "builtin-radial6").layers.length, 6);
});

test("export/import round-trips, bare designs too", () => {
  const original = builtinPresets()[0];
  const back = parseImport(serializeExport(original));
  assert.ok(back.ok, back.errors.join("; "));
  assert.deepEqual(back.design, original);
  const bare = parseImport(JSON.stringify(original));
  assert.ok(bare.ok, bare.errors.join("; "));
  assert.deepEqual(bare.design, original);
});

test("import validation is strict and explains itself", () => {
  const good = () => JSON.parse(serializeExport(builtinPresets()[0])).design;
  const rejects = (mutate, pattern) => {
    const d = good();
    mutate(d);
    const v = validateDesign(d);
    assert.equal(v.ok, false);
    assert.match(v.errors.join("; "), pattern);
  };
  rejects((d) => { d.layers = Array.from({ length: MAX_LAYERS + 1 }, (_, i) => ({ ...d.layers[0], id: `l${i}` })); }, /máximo 64/);
  rejects((d) => { d.layers = []; }, /no tiene capas/);
  rejects((d) => { d.layers[0].kind = "laser"; }, /kind/);
  rejects((d) => { d.layers[0].color = "verde"; }, /#RRGGBB/);
  rejects((d) => { d.layers[0].opacity = 2; }, /opacity/);
  rejects((d) => { d.layers[0].x = "centro"; }, /layers\[0\]\.x/);
  rejects((d) => { d.layers[0].visible = "sí"; }, /visible/);
  rejects((d) => { d.layers[0].extra = 1; }, /campo desconocido/);
  rejects((d) => { d.layers[1].id = d.layers[0].id; }, /repetido/);
  rejects((d) => { d.name = ""; }, /name/);
  // Assets: solo PNG/GIF en capas image, con tope de tamaño.
  rejects((d) => { d.layers[0].assetData = "data:image/png;base64,iVBORw0KGgo="; }, /solo las capas de imagen/);
  const img = (assetData) => ({
    id: "img", name: "Img",
    layers: [{ ...makeLayer("image"), id: "i1", assetData }],
  });
  assert.ok(validateDesign(img("data:image/png;base64,iVBORw0KGgo=")).ok);
  assert.ok(validateDesign(img("data:image/gif;base64,R0lGODlhAQABAAAAADs=")).ok);
  assert.equal(validateDesign(img("data:image/svg+xml;base64,PHN2Zz4=")).ok, false);
  assert.equal(validateDesign(img("https://example.com/x.png")).ok, false);
  assert.equal(validateDesign(img(`data:image/png;base64,${"A".repeat(3_000_000)}`)).ok, false);
  // JSON roto y versión desconocida.
  assert.equal(parseImport("{esto no es json").ok, false);
  assert.match(parseImport('{"novannerCrosshair":99,"design":{}}').errors[0], /versión/);
});
