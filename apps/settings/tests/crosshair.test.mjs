import assert from "node:assert/strict";
import test from "node:test";

// El modelo es TypeScript puro (solo sintaxis borrable): Node >= 22.18
// lo importa directo con type-stripping, sin compilar nada.
import {
  builtinPresets, cloneDesign, ensureDesign, layerBounds, legacyToDesign,
  makeLayer, parseImport, pathBounds, polygonPoints, radialLayers,
  serializeExport, validateDesign, MAX_LAYERS,
} from "../src/crosshair/model.ts";
import { exportDesignSvg, parseSvgImport } from "../src/crosshair/svg.ts";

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

// --- 0.6.0: capa path, campos nuevos y SVG --------------------------------

const bezierPoints = () => [
  { x: -20, y: 10, inX: -20, inY: 10, outX: -20, outY: -15 },
  { x: 0, y: -20, inX: -10, inY: -20, outX: 10, outY: -20 },
  { x: 20, y: 10, inX: 20, inY: -15, outX: 20, outY: 10 },
];

test("path layer defaults, validation and JSON round-trip", () => {
  const plain = makeLayer("rect");
  assert.equal(plain.locked, false);
  assert.equal(plain.closed, false);
  assert.equal(plain.filled, true);
  assert.deepEqual(plain.points, []);

  const path = makeLayer("path", {
    id: "ruta-1", name: "Ruta", points: bezierPoints(),
    closed: true, filled: true, color: "#FF0000",
    outlineColor: "#FFFFFF", thickness: 3,
  });
  assert.equal(makeLayer("path").filled, false);
  assert.equal(makeLayer("path").outlineWidth, 0);
  assert.equal(makeLayer("path").thickness, 2);
  assert.equal(makeLayer("path").width, 0);
  assert.equal(makeLayer("path").height, 0);

  const design = { id: "con-ruta", name: "Con ruta", layers: [path] };
  const back = parseImport(serializeExport(design));
  assert.ok(back.ok, back.errors.join("; "));
  assert.deepEqual(back.design, design);

  // cloneDesign clona points en profundidad.
  const copy = cloneDesign(design);
  copy.layers[0].points[0].x = 999;
  assert.equal(design.layers[0].points[0].x, -20);
});

test("0.4.x JSON without new fields imports with defaults", () => {
  const old = JSON.parse(serializeExport(builtinPresets()[0])).design;
  for (const l of old.layers) {
    delete l.locked;
    delete l.closed;
    delete l.filled;
    delete l.points;
  }
  const v = validateDesign(old);
  assert.ok(v.ok, v.errors.join("; "));
  for (const l of v.design.layers) {
    assert.equal(l.locked, false);
    assert.equal(l.closed, false);
    assert.equal(l.filled, true);
    assert.deepEqual(l.points, []);
  }
  // En path, filled ausente es false.
  const path = makeLayer("path", { id: "p1", points: bezierPoints() });
  delete path.filled;
  delete path.locked;
  delete path.closed;
  const v2 = validateDesign({ id: "d", name: "D", layers: [path] });
  assert.ok(v2.ok, v2.errors.join("; "));
  assert.equal(v2.design.layers[0].filled, false);
});

test("path validation rejects bad points and bad flags", () => {
  const designWith = (layer) => ({ id: "d", name: "D", layers: [layer] });
  const onePoint = makeLayer("path", { id: "p", points: [bezierPoints()[0]] });
  const v1 = validateDesign(designWith(onePoint));
  assert.equal(v1.ok, false);
  assert.match(v1.errors.join("; "), /al menos 2 puntos/);

  const many = makeLayer("path", {
    id: "p",
    points: Array.from({ length: 129 }, (_, i) => ({
      x: i, y: 0, inX: i, inY: 0, outX: i, outY: 0,
    })),
  });
  const v2 = validateDesign(designWith(many));
  assert.equal(v2.ok, false);
  assert.match(v2.errors.join("; "), /máximo 128 puntos/);

  const rectWithPoints = makeLayer("rect", { id: "r", points: bezierPoints() });
  const v3 = validateDesign(designWith(rectWithPoints));
  assert.equal(v3.ok, false);
  assert.match(v3.errors.join("; "), /solo las capas path llevan puntos/);

  const outOfRange = makeLayer("path", {
    id: "p",
    points: [
      { x: 513, y: 0, inX: 0, inY: 0, outX: 0, outY: 0 },
      { x: 0, y: 0, inX: 0, inY: 0, outX: 0, outY: 0 },
    ],
  });
  assert.equal(validateDesign(designWith(outOfRange)).ok, false);

  const extraKey = makeLayer("path", { id: "p", points: bezierPoints() });
  extraKey.points[0].z = 1;
  const v5 = validateDesign(designWith(extraKey));
  assert.equal(v5.ok, false);
  assert.match(v5.errors.join("; "), /campo desconocido "z"/);

  const badFlag = { ...makeLayer("dot", { id: "d1" }), locked: "sí" };
  const v6 = validateDesign(designWith(badFlag));
  assert.equal(v6.ok, false);
  assert.match(v6.errors.join("; "), /locked/);
});

test("polygonPoints: regular, star, clamped sides, first vertex up", () => {
  const square = polygonPoints(4, 10, 10, 1);
  assert.equal(square.length, 4);
  assert.deepEqual(
    square.map((p) => [p.x, p.y]),
    [[0, -10], [10, 0], [0, 10], [-10, 0]],
  );
  assert.ok(square.every((p) => p.inX === p.x && p.outY === p.y));

  const star = polygonPoints(5, 20, 20, 0.5);
  assert.equal(star.length, 10);
  const radii = star.map((p) => Math.hypot(p.x, p.y));
  radii.forEach((r, i) => {
    assert.ok(Math.abs(r - (i % 2 === 0 ? 20 : 10)) < 0.01, `radio ${i}: ${r}`);
  });
  assert.deepEqual([star[0].x, star[0].y], [0, -20]);

  assert.equal(polygonPoints(99, 10, 10, 1).length, 12);
  assert.equal(polygonPoints(1, 10, 10, 1).length, 3);
  // Elipse: radios distintos por eje.
  const ellipse = polygonPoints(4, 30, 10, 1);
  assert.deepEqual([ellipse[1].x, ellipse[1].y], [30, 0]);
});

test("pathBounds and layerBounds in local coords", () => {
  assert.equal(pathBounds([]), null);
  assert.deepEqual(pathBounds(bezierPoints()), {
    minX: -20, minY: -20, maxX: 20, maxY: 10,
  });
  // Los manejadores cuentan aunque salgan de las anclas.
  const wide = pathBounds([
    { x: 0, y: 0, inX: -50, inY: 0, outX: 0, outY: 40 },
    { x: 10, y: 0, inX: 10, inY: 0, outX: 10, outY: 0 },
  ]);
  assert.deepEqual(wide, { minX: -50, minY: 0, maxX: 10, maxY: 40 });

  const line = makeLayer("line", { gap: 4, width: 12, thickness: 2 });
  assert.deepEqual(layerBounds(line), {
    minX: 4, maxX: 16, minY: -1, maxY: 1,
  });
  const path = makeLayer("path", { points: bezierPoints() });
  assert.deepEqual(layerBounds(path), pathBounds(bezierPoints()));
  const text = makeLayer("text", { text: "abcd", fontSize: 20 });
  const tb = layerBounds(text);
  assert.ok(Math.abs(tb.maxX - tb.minX - 48) < 0.001);
  assert.equal(tb.maxY - tb.minY, 20);
});

test("export SVG: bezier path, escaped text, no external refs", () => {
  const design = {
    id: "svg-1",
    name: 'Mira <b> & "comillas"',
    layers: [
      makeLayer("path", {
        id: "ruta", name: "Ruta <1>", points: bezierPoints(),
        closed: true, filled: true, color: "#FF0000",
        outlineColor: "#FFFFFF", thickness: 3, x: 5, rotation: 45,
      }),
      makeLayer("text", {
        id: "txt", name: "Texto", text: '<b>&"x"', fontSize: 20,
      }),
      makeLayer("image", {
        id: "img", name: "Img", assetData: "https://example.com/x.png",
      }),
      makeLayer("dot", { id: "oculto", name: "Oculto", visible: false }),
    ],
  };
  const svg = exportDesignSvg(design);
  assert.match(svg, /viewBox="-120 -120 240 240"/);
  assert.match(svg, /<path d="M -20 10 C -20 -15, -10 -20, 0 -20/);
  assert.match(svg, /Z" fill="#FF0000" stroke="#FFFFFF" stroke-width="3"/);
  assert.match(svg, /transform="translate\(5 0\) rotate\(45\) scale\(1\)"/);
  assert.match(svg, /&lt;b&gt;&amp;&quot;x&quot;/);
  assert.match(svg, /data-name="Ruta &lt;1&gt;"/);
  assert.ok(!svg.includes("<script"));
  assert.ok(!svg.includes("example.com"), "asset externo no se incrusta");
  assert.ok(!svg.includes("Oculto"), "capas invisibles no se exportan");
});

test("import SVG: path + rect + circle, colors and transforms", () => {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg"
      viewBox="-120 -120 240 240">
    <title>Importada</title>
    <path d="M -20 10 C -20 -15, -10 -20, 0 -20 L 20 10 Z"
      fill="none" stroke="#00ff66" stroke-width="3"/>
    <rect x="-10" y="-5" width="20" height="10" fill="red"/>
    <g transform="translate(30 0)"><circle r="8" fill="none" stroke="blue"/></g>
  </svg>`;
  const v = parseSvgImport(svg);
  assert.ok(v.ok, v.errors.join("; "));
  assert.equal(v.design.name, "Importada");
  assert.equal(v.design.layers.length, 3);
  const [path, rect, circle] = v.design.layers;
  assert.equal(path.kind, "path");
  assert.equal(path.closed, true);
  assert.equal(path.filled, false);
  assert.equal(path.outlineColor, "#00FF66");
  assert.equal(path.thickness, 3);
  assert.equal(path.points.length, 3);
  assert.equal(path.points[1].inX, -10);
  assert.equal(rect.kind, "rect");
  assert.equal(rect.color, "#FF0000");
  assert.deepEqual([rect.x, rect.y, rect.width, rect.height], [0, 0, 20, 10]);
  assert.equal(circle.kind, "circle");
  assert.equal(circle.color, "#0000FF");
  assert.deepEqual([circle.x, circle.width], [30, 16]);

  // Comandos relativos y H/V/Q.
  const rel = parseSvgImport(
    `<svg viewBox="-120 -120 240 240">`
    + `<path d="m -10 0 h 20 v 10 q -10 10 -20 0 z" fill="#123456"/></svg>`,
  );
  assert.ok(rel.ok, rel.errors.join("; "));
  const rp = rel.design.layers[0];
  assert.equal(rp.kind, "path");
  assert.equal(rp.closed, true);
  assert.equal(rp.filled, true);
  assert.equal(rp.color, "#123456");
  assert.deepEqual([rp.points[1].x, rp.points[1].y], [10, 0]);
});

test("import SVG rejects script, external href, events, foreignObject", () => {
  const wrap = (inner) =>
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">${inner}</svg>`;
  const rejects = (svg, pattern) => {
    const v = parseSvgImport(svg);
    assert.equal(v.ok, false, svg);
    assert.match(v.errors.join("; "), pattern);
  };
  rejects(wrap(`<script>alert(1)</script><rect width="10" height="10"/>`),
    /script/);
  rejects(wrap(`<image href="https://example.com/x.png" width="10" height="10"/>`),
    /href/);
  rejects(wrap(`<rect width="10" height="10" onload="alert(1)"/>`), /onload/);
  rejects(wrap(`<foreignObject width="10" height="10"></foreignObject>`),
    /foreignObject/);
  rejects(wrap(`<rect width="10" height="10" fill="url(http://x/y)"/>`),
    /url\(\) externa/);
  rejects(wrap(`<rect width="10" height="10" style="fill:url(http://x/y)"/>`),
    /url/);
  rejects(`<html><body>hola</body></html>`, /no parece un SVG/);
  rejects(wrap(``), /no se encontraron formas/);
  // Imagen PNG incrustada sí entra.
  const ok = parseSvgImport(wrap(
    `<image href="data:image/png;base64,iVBORw0KGgo=" `
    + `x="40" y="40" width="20" height="20"/>`,
  ));
  assert.ok(ok.ok, ok.errors.join("; "));
  assert.equal(ok.design.layers[0].kind, "image");
});

test("export then import SVG round-trips the shapes", () => {
  const design = {
    id: "rt",
    name: "Round trip",
    layers: [
      makeLayer("path", {
        id: "ruta", name: "Ruta", points: bezierPoints(),
        closed: true, filled: false, outlineColor: "#00FF66",
        thickness: 3,
      }),
      makeLayer("rect", {
        id: "rect", name: "Rect", width: 20, height: 10,
        color: "#FF0000", outlineWidth: 0,
      }),
      makeLayer("text", {
        id: "txt", name: "Texto", text: "✚", fontSize: 24,
        color: "#FFFFFF", y: 30,
      }),
    ],
  };
  const v = parseSvgImport(exportDesignSvg(design));
  assert.ok(v.ok, v.errors.join("; "));
  assert.equal(v.design.name, "Round trip");
  assert.deepEqual(
    v.design.layers.map((l) => l.kind), ["path", "rect", "text"]);
  assert.deepEqual(v.design.layers[0].points, bezierPoints());
  assert.equal(v.design.layers[0].closed, true);
  assert.equal(v.design.layers[2].text, "✚");
  assert.equal(v.design.layers[2].y, 30);
});
