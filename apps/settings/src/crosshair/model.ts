// Modelo puro de la mira por capas (sin React): tipos, defaults,
// generador radial, migración desde el esquema legacy, presets
// incluidos propios y validación estricta de importaciones.
// Implementación original de Novanner.
//
// Geometría (px, origen en el centro de la mira, y hacia abajo,
// rotation en grados en sentido horario, scale multiplica la capa):
// - line:    segmento sobre el eje +x local, de x=gap a x=gap+width,
//            grosor thickness. Rotar la capa apunta el brazo.
// - rect:    rectángulo centrado width×height, relleno color.
// - triangle: triángulo centrado, punta hacia arriba, width×height.
// - chevron: polilínea en V invertida (punta arriba), trazo thickness.
// - arc:     arco de elipse width×height; gap = apertura en grados
//            centrada arriba (0 = elipse completa), trazo thickness.
// - circle:  elipse width×height sin relleno, trazo thickness.
// - dot:     elipse width×height rellena.
// - tshape:  T centrada: barra superior width×thickness y tallo
//            thickness×height, relleno color.
// - text:    texto/emoji centrado, fontSize, relleno color.
// - image:   imagen PNG/GIF (assetData data URL) centrada width×height.
// - path:    ruta Bézier libre (points, coords locales de la capa);
//            relleno color si filled, trazo outlineColor de grosor
//            thickness, cerrada si closed. width/height no se usan.
// Contorno: trazo outlineColor de outlineWidth px alrededor de la
// forma (en formas de trazo, un trazo inferior de
// thickness + 2*outlineWidth). glow: resplandor de ese radio en px
// con el color de la capa. opacity 0..1 por capa. locked bloquea la
// capa en el editor (no afecta al render).

export type LayerKind =
  | "line" | "rect" | "triangle" | "chevron" | "arc"
  | "circle" | "dot" | "tshape" | "text" | "image" | "path";

export const LAYER_KINDS: readonly LayerKind[] = [
  "line", "rect", "triangle", "chevron", "arc",
  "circle", "dot", "tshape", "text", "image", "path",
];

/** Ancla de una ruta Bézier con sus manejadores de entrada/salida,
 *  en coordenadas locales de la capa (absolutas, origen en el
 *  centro de la capa). Sin curva en un lado = manejador = ancla. */
export interface PathPoint {
  x: number;
  y: number;
  inX: number;
  inY: number;
  outX: number;
  outY: number;
}

export interface CrosshairLayer {
  id: string;
  name: string;
  kind: LayerKind;
  visible: boolean;
  /** Bloqueada en el editor: no se selecciona ni se mueve. */
  locked: boolean;
  x: number;
  y: number;
  rotation: number;
  scale: number;
  opacity: number;
  color: string;
  outlineColor: string;
  outlineWidth: number;
  glow: number;
  width: number;
  height: number;
  thickness: number;
  gap: number;
  /** Solo path: la ruta se cierra sobre el primer punto. */
  closed: boolean;
  /** Solo path: rellena con color (false = solo trazo). */
  filled: boolean;
  /** Solo path: anclas Bézier (en otros kinds, []). */
  points: PathPoint[];
  text: string;
  fontSize: number;
  assetName: string;
  /** Data URL PNG/GIF o "" (solo capas image). */
  assetData: string;
}

export interface CrosshairDesign {
  id: string;
  name: string;
  layers: CrosshairLayer[];
}

export interface CrosshairAnimation {
  enabled: boolean;
  button: "left" | "right" | "middle";
  /** Px que se expande la mira al pulsar el botón. */
  expand: number;
  pulse: boolean;
  durationMs: number;
}

export interface CrosshairPerGame {
  exe: string;
  presetId: string;
}

/** Campos legacy de la mira simple (se conservan tal cual). */
export interface LegacyCrosshair {
  enabled: boolean;
  style: string;
  color: string;
  size: number;
  thickness: number;
  gap: number;
  opacity: number;
  outline: boolean;
  offsetX: number;
  offsetY: number;
  fullscreenOnly: boolean;
  hotkey: string;
}

/** config.gaming.crosshair completo. Los campos por capas son
 *  opcionales al leer (configuraciones viejas no los traen); el
 *  editor los escribe en cuanto se toca algo. */
export interface CrosshairConfig extends LegacyCrosshair {
  design?: CrosshairDesign;
  presets?: CrosshairDesign[];
  activePresetId?: string;
  cycleHotkey?: string;
  animation?: CrosshairAnimation;
  perGame?: CrosshairPerGame[];
}

export const MAX_LAYERS = 64;
/** Máximo de anclas Bézier en una capa path. */
export const MAX_PATH_POINTS = 128;
export const MAX_ASSET_BYTES = 2 * 1024 * 1024;
/** Longitud máxima del data URL de un asset de 2 MB en base64. */
export const MAX_ASSET_DATA_CHARS = Math.ceil(MAX_ASSET_BYTES / 3) * 4 + 64;

export const DEFAULT_ANIMATION: CrosshairAnimation = {
  enabled: false, button: "left", expand: 6, pulse: false, durationMs: 160,
};

let idCounter = 0;
export function makeId(prefix: string): string {
  idCounter += 1;
  return `${prefix}-${Date.now().toString(36)}-${idCounter.toString(36)}-`
    + Math.floor(Math.random() * 0xffffff).toString(36);
}

const clamp = (v: number, lo: number, hi: number) =>
  Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : lo;

const HEX = /^#[0-9a-fA-F]{6}$/;
const safeColor = (v: string, fallback: string) => (HEX.test(v) ? v : fallback);

/** Capa nueva con valores razonables por tipo. */
export function makeLayer(
  kind: LayerKind,
  partial: Partial<CrosshairLayer> = {},
): CrosshairLayer {
  const base: CrosshairLayer = {
    id: makeId("layer"),
    name: kind,
    kind,
    visible: true,
    locked: false,
    x: 0, y: 0, rotation: 0, scale: 1, opacity: 1,
    color: "#00FF66", outlineColor: "#000000", outlineWidth: 1,
    glow: 0, width: 24, height: 24, thickness: 2, gap: 4,
    closed: false, filled: true, points: [],
    text: "", fontSize: 24, assetName: "", assetData: "",
  };
  if (kind === "line") { base.width = 12; base.height = 2; }
  if (kind === "dot") { base.width = 4; base.height = 4; base.outlineWidth = 0; }
  if (kind === "arc") { base.gap = 60; }
  if (kind === "chevron") { base.width = 20; base.height = 12; }
  if (kind === "triangle") { base.width = 16; base.height = 14; }
  if (kind === "tshape") { base.width = 28; base.height = 22; }
  if (kind === "text") { base.text = "✚"; base.outlineWidth = 0; }
  if (kind === "image") { base.width = 48; base.height = 48; base.outlineWidth = 0; }
  if (kind === "path") {
    base.filled = false; base.outlineWidth = 0; base.thickness = 2;
    base.width = 0; base.height = 0;
  }
  const layer = { ...base, ...partial, kind };
  // points nunca se comparte con el partial ni entre capas.
  layer.points = (layer.points ?? []).map((p) => ({ ...p }));
  return layer;
}

export interface RadialOptions {
  arms: number;
  gap: number;
  length: number;
  thickness: number;
  color?: string;
  opacity?: number;
  outlineWidth?: number;
  outlineColor?: string;
  glow?: number;
  /** Prefijo de ids/nombres; único por inserción para no chocar. */
  idPrefix?: string;
  namePrefix?: string;
}

/** Brazos radiales: capas line rotadas i*360/arms (el primero hacia
 *  la derecha; con 4 brazos queda la cruz clásica). */
export function radialLayers(opts: RadialOptions): CrosshairLayer[] {
  const arms = Math.round(clamp(opts.arms, 3, 8));
  const prefix = opts.idPrefix ?? makeId("radial");
  const layers: CrosshairLayer[] = [];
  for (let i = 0; i < arms; i += 1) {
    layers.push(makeLayer("line", {
      id: `${prefix}-${i + 1}`,
      name: `${opts.namePrefix ?? "Brazo"} ${i + 1}`,
      rotation: Math.round(((i * 360) / arms) * 100) / 100,
      gap: clamp(opts.gap, 0, 256),
      width: clamp(opts.length, 1, 256),
      height: clamp(opts.thickness, 1, 64),
      thickness: clamp(opts.thickness, 1, 64),
      color: safeColor(opts.color ?? "#00FF66", "#00FF66"),
      opacity: clamp(opts.opacity ?? 1, 0, 1),
      outlineWidth: clamp(opts.outlineWidth ?? 1, 0, 16),
      outlineColor: safeColor(opts.outlineColor ?? "#000000", "#000000"),
      glow: clamp(opts.glow ?? 0, 0, 32),
    }));
  }
  return layers;
}

/** Diseño equivalente a la mira legacy (style/size/thickness/gap/
 *  color/opacity/outline). size es el diámetro total aproximado. */
export function legacyToDesign(legacy: LegacyCrosshair): CrosshairDesign {
  const color = safeColor(legacy.color, "#00FF66");
  const opacity = clamp(legacy.opacity, 0, 1);
  const outlineWidth = legacy.outline ? 1 : 0;
  const size = clamp(legacy.size, 2, 256);
  const thickness = clamp(legacy.thickness, 1, 64);
  const gap = clamp(legacy.gap, 0, 128);
  const common = { color, opacity, outlineWidth, outlineColor: "#000000" };
  let layers: CrosshairLayer[];
  if (legacy.style === "dot") {
    layers = [makeLayer("dot", {
      id: "legacy-1", name: "Punto", width: size, height: size, ...common,
    })];
  } else if (legacy.style === "circle") {
    layers = [makeLayer("circle", {
      id: "legacy-1", name: "Círculo", width: size, height: size,
      thickness, gap: 0, ...common,
    })];
  } else {
    // "cross" y cualquier estilo desconocido: cruz de 4 brazos.
    layers = radialLayers({
      arms: 4, gap, length: Math.max(2, size / 2 - gap), thickness,
      idPrefix: "legacy", ...common,
    });
  }
  return { id: "design-legacy", name: "Mira clásica (migrada)", layers };
}

/** Diseño activo: el guardado si existe y tiene capas; si no, el
 *  derivado de los campos legacy (migración sin perder nada). */
export function ensureDesign(config: CrosshairConfig): CrosshairDesign {
  const d = config.design;
  if (d && Array.isArray(d.layers) && d.layers.length > 0) return d;
  return legacyToDesign(config);
}

export function cloneDesign(design: CrosshairDesign): CrosshairDesign {
  return {
    id: design.id,
    name: design.name,
    // points en profundidad: editar la copia no toca el original.
    // (?? []: diseños guardados por 0.4.x pueden no traer points.)
    layers: design.layers.map((l) => ({
      ...l,
      points: (l.points ?? []).map((p) => ({ ...p })),
    })),
  };
}

// --- Geometría pura (límites y generador de polígonos) --------------------

export interface Bounds {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

/** Límites de una ruta incluyendo anclas y manejadores Bézier
 *  (la curva real queda dentro). null si no hay puntos. */
export function pathBounds(points: PathPoint[]): Bounds | null {
  if (!points || points.length === 0) return null;
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const p of points) {
    minX = Math.min(minX, p.x, p.inX, p.outX);
    minY = Math.min(minY, p.y, p.inY, p.outY);
    maxX = Math.max(maxX, p.x, p.inX, p.outX);
    maxY = Math.max(maxY, p.y, p.inY, p.outY);
  }
  return { minX, minY, maxX, maxY };
}

const round3 = (v: number) => {
  const r = Math.round(v * 1000) / 1000;
  return Object.is(r, -0) ? 0 : r;
};

/** Vértices de un polígono regular (innerRatio 1) o una estrella
 *  (innerRatio < 1: alterna radio exterior e interior, 2*sides
 *  vértices), primer vértice arriba, manejadores = ancla.
 *  sides se limita a 3..12. */
export function polygonPoints(
  sides: number,
  radiusX: number,
  radiusY: number,
  innerRatio: number,
): PathPoint[] {
  const n = Math.round(clamp(sides, 3, 12));
  const rx = clamp(radiusX, 0, 512);
  const ry = clamp(radiusY, 0, 512);
  const inner = Number.isFinite(innerRatio) ? clamp(innerRatio, 0, 1) : 1;
  const count = inner >= 1 ? n : n * 2;
  const points: PathPoint[] = [];
  for (let i = 0; i < count; i += 1) {
    const angle = -Math.PI / 2 + (i * 2 * Math.PI) / count;
    const ratio = inner >= 1 || i % 2 === 0 ? 1 : inner;
    const x = round3(rx * ratio * Math.cos(angle));
    const y = round3(ry * ratio * Math.sin(angle));
    points.push({ x, y, inX: x, inY: y, outX: x, outY: y });
  }
  return points;
}

/** Límites de la capa en coordenadas locales, sin rotar ni escalar
 *  (no incluye contorno ni glow). line incluye el gap; path usa
 *  anclas + manejadores; text es aproximado (0.6em por carácter). */
export function layerBounds(l: CrosshairLayer): Bounds {
  const w = l.width / 2;
  const h = l.height / 2;
  switch (l.kind) {
    case "line":
      return {
        minX: l.gap, maxX: l.gap + l.width,
        minY: -l.thickness / 2, maxY: l.thickness / 2,
      };
    case "path":
      return pathBounds(l.points ?? [])
        ?? { minX: 0, minY: 0, maxX: 0, maxY: 0 };
    case "text": {
      const width = l.fontSize * 0.6 * [...(l.text ?? "")].length;
      return {
        minX: -width / 2, maxX: width / 2,
        minY: -l.fontSize / 2, maxY: l.fontSize / 2,
      };
    }
    case "chevron":
    case "circle":
    case "arc": {
      // Formas de trazo: el trazo sobresale thickness/2.
      // arc se aproxima por la elipse completa.
      const t = l.thickness / 2;
      return { minX: -w - t, maxX: w + t, minY: -h - t, maxY: h + t };
    }
    default:
      return { minX: -w, maxX: w, minY: -h, maxY: h };
  }
}

const design = (
  id: string, name: string, layers: CrosshairLayer[],
): CrosshairDesign => ({ id, name, layers });

/** Presets incluidos, diseños propios de Novanner. */
export function builtinPresets(): CrosshairDesign[] {
  const green = "#00FF66";
  const cross = (color: string, prefix: string, glow = 0) => radialLayers({
    arms: 4, gap: 4, length: 10, thickness: 2, color, glow,
    idPrefix: prefix,
  });
  return [
    design("builtin-clasica", "Clásica", [
      ...cross(green, "clasica"),
      makeLayer("dot", { id: "clasica-dot", name: "Punto", color: green, width: 3, height: 3 }),
    ]),
    design("builtin-punto", "Punto", [
      makeLayer("dot", { id: "punto-1", name: "Punto", color: green, width: 5, height: 5, outlineWidth: 1 }),
    ]),
    design("builtin-circulo", "Círculo", [
      makeLayer("circle", {
        id: "circulo-1", name: "Círculo", color: green,
        width: 28, height: 28, thickness: 2, gap: 0,
      }),
      makeLayer("dot", { id: "circulo-dot", name: "Punto", color: green, width: 3, height: 3 }),
    ]),
    design("builtin-t", "Forma en T", [
      makeLayer("tshape", {
        id: "t-1", name: "T", color: green, width: 30, height: 24, thickness: 2,
      }),
    ]),
    design("builtin-chevron", "Chevron", [
      makeLayer("chevron", {
        id: "chevron-1", name: "Chevron", color: green,
        width: 22, height: 14, thickness: 3, y: 6,
      }),
      makeLayer("dot", { id: "chevron-dot", name: "Punto", color: green, width: 3, height: 3, y: -4 }),
    ]),
    design("builtin-radial3", "Radial 3", radialLayers({
      arms: 3, gap: 5, length: 11, thickness: 2, color: green, idPrefix: "radial3",
    })),
    design("builtin-radial5", "Radial 5", radialLayers({
      arms: 5, gap: 5, length: 11, thickness: 2, color: green, idPrefix: "radial5",
    })),
    design("builtin-radial6", "Radial 6", radialLayers({
      arms: 6, gap: 5, length: 11, thickness: 2, color: green, idPrefix: "radial6",
    })),
    design("builtin-nova", "Nova azul", [
      makeLayer("circle", {
        id: "nova-ring", name: "Anillo", color: "#00BFFF",
        width: 30, height: 30, thickness: 2, gap: 90, rotation: 45, glow: 6,
      }),
      ...cross("#00BFFF", "nova", 6),
      makeLayer("dot", {
        id: "nova-dot", name: "Punto", color: "#00BFFF",
        width: 3, height: 3, glow: 6,
      }),
    ]),
    design("builtin-mrny", "MRNY rojo", [
      ...cross("#E61414", "mrny"),
      makeLayer("dot", { id: "mrny-dot", name: "Punto", color: "#E61414", width: 4, height: 4, outlineWidth: 1 }),
    ]),
  ];
}

// --- Validación estricta (importar / diseños ajenos) -----------------------

export interface ValidationResult {
  ok: boolean;
  design?: CrosshairDesign;
  errors: string[];
}

const ID_RE = /^[A-Za-z0-9_-]{1,64}$/;
const ASSET_RE = /^data:image\/(png|gif);base64,[A-Za-z0-9+/]+={0,2}$/;

const LAYER_KEYS = new Set([
  "id", "name", "kind", "visible", "locked", "x", "y", "rotation",
  "scale", "opacity", "color", "outlineColor", "outlineWidth", "glow",
  "width", "height", "thickness", "gap", "closed", "filled", "points",
  "text", "fontSize", "assetName", "assetData",
]);

const POINT_KEYS = ["x", "y", "inX", "inY", "outX", "outY"] as const;

const RANGES: Record<string, [number, number]> = {
  x: [-512, 512], y: [-512, 512], rotation: [-360, 360],
  scale: [0.1, 8], opacity: [0, 1], outlineWidth: [0, 16],
  glow: [0, 32], width: [0, 512], height: [0, 512],
  thickness: [0, 64], gap: [0, 350], fontSize: [6, 128],
};

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

function validateLayer(raw: unknown, at: string, errors: string[]): CrosshairLayer | null {
  if (!isRecord(raw)) {
    errors.push(`${at}: no es un objeto`);
    return null;
  }
  for (const key of Object.keys(raw)) {
    if (!LAYER_KEYS.has(key)) errors.push(`${at}: campo desconocido "${key}"`);
  }
  const str = (key: string, max: number): string => {
    const v = raw[key];
    if (typeof v !== "string" || v.length > max) {
      errors.push(`${at}.${key}: debe ser texto de hasta ${max} caracteres`);
      return "";
    }
    return v;
  };
  const num = (key: string): number => {
    const v = raw[key];
    const [lo, hi] = RANGES[key];
    if (typeof v !== "number" || !Number.isFinite(v) || v < lo || v > hi) {
      errors.push(`${at}.${key}: debe ser un número entre ${lo} y ${hi}`);
      return lo;
    }
    return v;
  };
  const id = str("id", 64);
  if (!ID_RE.test(id)) errors.push(`${at}.id: id inválido`);
  const kind = raw.kind;
  if (typeof kind !== "string" || !LAYER_KINDS.includes(kind as LayerKind)) {
    errors.push(`${at}.kind: tipo de capa desconocido`);
    return null;
  }
  if (typeof raw.visible !== "boolean") {
    errors.push(`${at}.visible: debe ser true o false`);
  }
  // locked/closed/filled/points pueden faltar (JSON de 0.4.x):
  // defaults false/false/true (false en path)/[].
  const bool = (key: string, fallback: boolean): boolean => {
    const v = raw[key];
    if (v === undefined) return fallback;
    if (typeof v !== "boolean") {
      errors.push(`${at}.${key}: debe ser true o false`);
      return fallback;
    }
    return v;
  };
  const locked = bool("locked", false);
  const closed = bool("closed", false);
  const filled = bool("filled", kind !== "path");
  const points: PathPoint[] = [];
  if (raw.points !== undefined) {
    if (!Array.isArray(raw.points)) {
      errors.push(`${at}.points: debe ser una lista de puntos`);
    } else {
      if (raw.points.length > MAX_PATH_POINTS) {
        errors.push(
          `${at}.points: máximo ${MAX_PATH_POINTS} puntos `
          + `(trae ${raw.points.length})`,
        );
      }
      if (kind !== "path" && raw.points.length > 0) {
        errors.push(`${at}.points: solo las capas path llevan puntos`);
      }
      raw.points.slice(0, MAX_PATH_POINTS).forEach((item, i) => {
        const pat = `${at}.points[${i}]`;
        if (!isRecord(item)) {
          errors.push(`${pat}: no es un objeto`);
          points.push({ x: 0, y: 0, inX: 0, inY: 0, outX: 0, outY: 0 });
          return;
        }
        for (const key of Object.keys(item)) {
          if (!(POINT_KEYS as readonly string[]).includes(key)) {
            errors.push(`${pat}: campo desconocido "${key}"`);
          }
        }
        const point = { x: 0, y: 0, inX: 0, inY: 0, outX: 0, outY: 0 };
        for (const key of POINT_KEYS) {
          const v = item[key];
          if (typeof v !== "number" || !Number.isFinite(v)
            || v < -512 || v > 512) {
            errors.push(`${pat}.${key}: debe ser un número entre -512 y 512`);
          } else {
            point[key] = v;
          }
        }
        points.push(point);
      });
    }
  }
  if (kind === "path" && points.length < 2
    && (raw.points === undefined || Array.isArray(raw.points))) {
    errors.push(`${at}.points: una capa path necesita al menos 2 puntos`);
  }
  const color = str("color", 7);
  if (!HEX.test(color)) errors.push(`${at}.color: debe ser #RRGGBB`);
  const outlineColor = str("outlineColor", 7);
  if (!HEX.test(outlineColor)) errors.push(`${at}.outlineColor: debe ser #RRGGBB`);
  const assetData = str("assetData", MAX_ASSET_DATA_CHARS);
  if (assetData !== "") {
    if (kind !== "image") {
      errors.push(`${at}.assetData: solo las capas de imagen llevan asset`);
    } else if (!ASSET_RE.test(assetData)) {
      errors.push(`${at}.assetData: solo se acepta data URL PNG o GIF en base64`);
    }
  }
  return {
    id,
    name: str("name", 80),
    kind: kind as LayerKind,
    visible: raw.visible === true,
    locked,
    x: num("x"), y: num("y"), rotation: num("rotation"),
    scale: num("scale"), opacity: num("opacity"),
    color, outlineColor,
    outlineWidth: num("outlineWidth"), glow: num("glow"),
    width: num("width"), height: num("height"),
    thickness: num("thickness"), gap: num("gap"),
    closed, filled, points,
    text: str("text", 64), fontSize: num("fontSize"),
    assetName: str("assetName", 128), assetData,
  };
}

/** Valida un diseño (objeto ya parseado). Estricto: tipos, rangos,
 *  campos desconocidos, máx. 64 capas, ids únicos, assets PNG/GIF
 *  de hasta 2 MB, path con 2..128 puntos. Compatible con JSON de
 *  0.4.x: locked/closed/filled/points pueden faltar y toman su
 *  default. Devuelve el diseño limpio solo si no hay errores. */
export function validateDesign(raw: unknown): ValidationResult {
  const errors: string[] = [];
  if (!isRecord(raw)) return { ok: false, errors: ["el diseño no es un objeto"] };
  for (const key of Object.keys(raw)) {
    if (!["id", "name", "layers"].includes(key)) {
      errors.push(`campo desconocido "${key}"`);
    }
  }
  const id = raw.id;
  if (typeof id !== "string" || !ID_RE.test(id)) errors.push("id: id inválido");
  const name = raw.name;
  if (typeof name !== "string" || name.length === 0 || name.length > 80) {
    errors.push("name: debe ser texto de 1 a 80 caracteres");
  }
  if (!Array.isArray(raw.layers)) {
    errors.push("layers: debe ser una lista");
    return { ok: false, errors };
  }
  if (raw.layers.length === 0) errors.push("layers: el diseño no tiene capas");
  if (raw.layers.length > MAX_LAYERS) {
    errors.push(`layers: máximo ${MAX_LAYERS} capas (trae ${raw.layers.length})`);
  }
  const layers: CrosshairLayer[] = [];
  const seen = new Set<string>();
  raw.layers.slice(0, MAX_LAYERS).forEach((item, i) => {
    const layer = validateLayer(item, `layers[${i}]`, errors);
    if (layer) {
      if (seen.has(layer.id)) errors.push(`layers[${i}].id: id repetido "${layer.id}"`);
      seen.add(layer.id);
      layers.push(layer);
    }
  });
  if (errors.length > 0) return { ok: false, errors };
  return {
    ok: true,
    errors: [],
    design: { id: id as string, name: name as string, layers },
  };
}

/** JSON exportable de un diseño (con marca de formato y versión). */
export function serializeExport(design: CrosshairDesign): string {
  return JSON.stringify({ novannerCrosshair: 1, design }, null, 2);
}

/** Importa desde texto JSON: acepta el formato exportado
 *  ({novannerCrosshair:1, design}) o un diseño pelado. */
export function parseImport(text: string): ValidationResult {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    return { ok: false, errors: ["JSON inválido: no se pudo leer el texto"] };
  }
  if (isRecord(parsed) && "design" in parsed) {
    if (parsed.novannerCrosshair !== 1) {
      return { ok: false, errors: ["versión de formato no soportada"] };
    }
    return validateDesign(parsed.design);
  }
  return validateDesign(parsed);
}
