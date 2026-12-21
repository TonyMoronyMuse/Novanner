// Exportar/importar la mira como SVG. La exportación es un SVG
// autónomo (sin scripts ni enlaces externos; la única referencia
// posible es el data URL PNG/GIF de una capa image). La importación
// sanea: rechaza script, foreignObject, eventos on*=, href que no
// sea imagen PNG/GIF incrustada y url() — y convierte las formas
// básicas (path/rect/circle/ellipse/line/polyline/polygon/text/
// image) a capas, validando el resultado con validateDesign.

import {
  makeId, makeLayer, validateDesign, MAX_LAYERS,
  type CrosshairDesign, type CrosshairLayer, type PathPoint,
  type ValidationResult,
  // Extensión .ts explícita para que Node importe este módulo en
  // los tests (type-stripping); Vite la resuelve igual. Si
  // tsconfig gana allowImportingTsExtensions, sobra la línea.
  // @ts-expect-error ver comentario anterior
} from "./model.ts";

const ASSET_RE = /^data:image\/(png|gif);base64,[A-Za-z0-9+/]+={0,2}$/;
const MAX_SVG_BYTES = 2 * 1024 * 1024;

/** Número corto para SVG (3 decimales, sin -0 ni NaN). */
const fmt = (v: number): string => {
  if (!Number.isFinite(v)) return "0";
  const r = Math.round(v * 1000) / 1000;
  return Object.is(r, -0) ? "0" : String(r);
};

const esc = (s: string): string => s
  .replace(/&/g, "&amp;")
  .replace(/</g, "&lt;")
  .replace(/>/g, "&gt;")
  .replace(/"/g, "&quot;")
  .replace(/'/g, "&apos;");

const clamp = (v: number, lo: number, hi: number) =>
  Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : lo;

// --- Exportación -----------------------------------------------------------

function pathD(points: PathPoint[], closed: boolean): string {
  if (points.length < 2) return "";
  const seg = (from: PathPoint, to: PathPoint) =>
    `C ${fmt(from.outX)} ${fmt(from.outY)}, `
    + `${fmt(to.inX)} ${fmt(to.inY)}, ${fmt(to.x)} ${fmt(to.y)}`;
  let d = `M ${fmt(points[0].x)} ${fmt(points[0].y)}`;
  for (let i = 1; i < points.length; i += 1) {
    d += ` ${seg(points[i - 1], points[i])}`;
  }
  if (closed) d += ` ${seg(points[points.length - 1], points[0])} Z`;
  return d;
}

function arcD(l: CrosshairLayer): string {
  const rx = l.width / 2;
  const ry = l.height / 2;
  const start = ((-90 + l.gap / 2) * Math.PI) / 180;
  const end = ((-90 + 360 - l.gap / 2) * Math.PI) / 180;
  const p = (a: number) => `${fmt(rx * Math.cos(a))} ${fmt(ry * Math.sin(a))}`;
  const large = 360 - l.gap > 180 ? 1 : 0;
  return `M ${p(start)} A ${fmt(rx)} ${fmt(ry)} 0 ${large} 1 ${p(end)}`;
}

/** Forma de una capa en coords locales (equivalente a la vista
 *  previa del editor). "" si la capa no dibuja nada. */
function layerShapeSvg(l: CrosshairLayer): string {
  const ow = l.outlineWidth;
  const filled = `fill="${esc(l.color)}" `
    + `stroke="${ow > 0 ? esc(l.outlineColor) : "none"}" `
    + `stroke-width="${fmt(ow)}"`;
  const stroked = (width: number, color: string) =>
    `fill="none" stroke="${esc(color)}" stroke-width="${fmt(width)}" `
    + `stroke-linecap="square" stroke-linejoin="miter"`;
  const w = l.width / 2;
  const h = l.height / 2;
  switch (l.kind) {
    case "line":
      return `<rect x="${fmt(l.gap)}" y="${fmt(-l.thickness / 2)}" `
        + `width="${fmt(l.width)}" height="${fmt(l.thickness)}" ${filled}/>`;
    case "rect":
      return `<rect x="${fmt(-w)}" y="${fmt(-h)}" width="${fmt(l.width)}" `
        + `height="${fmt(l.height)}" ${filled}/>`;
    case "triangle":
      return `<polygon points="0,${fmt(-h)} ${fmt(w)},${fmt(h)} `
        + `${fmt(-w)},${fmt(h)}" ${filled}/>`;
    case "dot":
      return `<ellipse cx="0" cy="0" rx="${fmt(w)}" ry="${fmt(h)}" ${filled}/>`;
    case "tshape": {
      const t = Math.min(l.thickness, l.width, l.height);
      const d = `M ${fmt(-w)} ${fmt(-h)} H ${fmt(w)} V ${fmt(-h + t)} `
        + `H ${fmt(t / 2)} V ${fmt(h)} H ${fmt(-t / 2)} V ${fmt(-h + t)} `
        + `H ${fmt(-w)} Z`;
      return `<path d="${d}" ${filled}/>`;
    }
    case "chevron": {
      const pts = `${fmt(-w)},${fmt(h)} 0,${fmt(-h)} ${fmt(w)},${fmt(h)}`;
      return (ow > 0
        ? `<polyline points="${pts}" ${stroked(l.thickness + 2 * ow, l.outlineColor)}/>`
        : "")
        + `<polyline points="${pts}" ${stroked(l.thickness, l.color)}/>`;
    }
    case "circle": {
      const ellipse = (width: number, color: string) =>
        `<ellipse cx="0" cy="0" rx="${fmt(w)}" ry="${fmt(h)}" `
        + `${stroked(width, color)}/>`;
      return (ow > 0 ? ellipse(l.thickness + 2 * ow, l.outlineColor) : "")
        + ellipse(l.thickness, l.color);
    }
    case "arc": {
      if (l.gap <= 0) {
        // Elipse completa: un arco con extremos coincidentes no
        // se dibuja en SVG, así que se exporta como ellipse.
        const ellipse = (width: number, color: string) =>
          `<ellipse cx="0" cy="0" rx="${fmt(w)}" ry="${fmt(h)}" `
          + `${stroked(width, color)}/>`;
        return (ow > 0 ? ellipse(l.thickness + 2 * ow, l.outlineColor) : "")
          + ellipse(l.thickness, l.color);
      }
      const d = arcD(l);
      return (ow > 0
        ? `<path d="${d}" ${stroked(l.thickness + 2 * ow, l.outlineColor)}/>`
        : "")
        + `<path d="${d}" ${stroked(l.thickness, l.color)}/>`;
    }
    case "text":
      return `<text x="0" y="0" text-anchor="middle" `
        + `dominant-baseline="central" font-size="${fmt(l.fontSize)}" `
        + `fill="${esc(l.color)}" `
        + `stroke="${ow > 0 ? esc(l.outlineColor) : "none"}" `
        + `stroke-width="${fmt(ow)}" style="paint-order:stroke">`
        + `${esc(l.text)}</text>`;
    case "image": {
      const box = `x="${fmt(-w)}" y="${fmt(-h)}" width="${fmt(l.width)}" `
        + `height="${fmt(l.height)}"`;
      // Solo se incrusta si es un data URL PNG/GIF válido.
      const img = ASSET_RE.test(l.assetData)
        ? `<image href="${esc(l.assetData)}" ${box} `
          + `preserveAspectRatio="xMidYMid meet"/>`
        : `<rect ${box} fill="none" stroke="${esc(l.color)}" `
          + `stroke-dasharray="4 3"/>`;
      const frame = ow > 0
        ? `<rect ${box} fill="none" stroke="${esc(l.outlineColor)}" `
          + `stroke-width="${fmt(ow)}"/>`
        : "";
      return img + frame;
    }
    case "path": {
      const d = pathD(l.points ?? [], l.closed);
      if (!d) return "";
      return `<path d="${d}" fill="${l.filled ? esc(l.color) : "none"}" `
        + `stroke="${l.thickness > 0 ? esc(l.outlineColor) : "none"}" `
        + `stroke-width="${fmt(l.thickness)}" `
        + `stroke-linecap="round" stroke-linejoin="round"/>`;
    }
    default:
      return "";
  }
}

/** SVG autónomo del diseño: viewBox centrado de 240×240, una
 *  entrada por capa visible con su transform y opacidad. */
export function exportDesignSvg(design: CrosshairDesign): string {
  const lines = [
    `<?xml version="1.0" encoding="UTF-8"?>`,
    `<svg xmlns="http://www.w3.org/2000/svg" `
      + `viewBox="-120 -120 240 240" width="240" height="240" `
      + `role="img" aria-label="${esc(design.name)}">`,
    `<title>${esc(design.name)}</title>`,
  ];
  for (const l of design.layers) {
    if (!l.visible) continue;
    const shape = layerShapeSvg(l);
    if (!shape) continue;
    const glow = l.glow > 0
      ? ` style="filter:drop-shadow(0 0 ${fmt(l.glow)}px ${esc(l.color)})"`
      : "";
    lines.push(
      `<g data-name="${esc(l.name)}" opacity="${fmt(l.opacity)}" `
      + `transform="translate(${fmt(l.x)} ${fmt(l.y)}) `
      + `rotate(${fmt(l.rotation)}) scale(${fmt(l.scale)})"${glow}>`
      + `${shape}</g>`,
    );
  }
  lines.push("</svg>");
  return lines.join("\n") + "\n";
}

// --- Importación: parser XML mínimo ---------------------------------------

interface SvgNode {
  tag: string;
  attrs: Map<string, string>;
  children: SvgNode[];
  text: string;
}

const decodeEntities = (s: string): string => s.replace(
  /&(#x[0-9a-fA-F]+|#\d+|amp|lt|gt|quot|apos);/g,
  (whole, body: string) => {
    if (body.startsWith("#x")) {
      const n = parseInt(body.slice(2), 16);
      return Number.isFinite(n) ? String.fromCodePoint(n) : whole;
    }
    if (body.startsWith("#")) {
      const n = parseInt(body.slice(1), 10);
      return Number.isFinite(n) ? String.fromCodePoint(n) : whole;
    }
    return { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'" }[body] ?? whole;
  },
);

/** Parsea XML suficiente para SVG (elementos, atributos, texto,
 *  comentarios, CDATA, declaración y DOCTYPE sin entidades). */
function parseXml(text: string): { root?: SvgNode; error?: string } {
  const stack: SvgNode[] = [];
  let root: SvgNode | undefined;
  let i = 0;
  const fail = (msg: string) => ({ error: `SVG malformado: ${msg}` });
  while (i < text.length) {
    const lt = text.indexOf("<", i);
    if (lt === -1) {
      if (stack.length > 0) {
        stack[stack.length - 1].text += decodeEntities(text.slice(i));
      }
      break;
    }
    if (lt > i && stack.length > 0) {
      stack[stack.length - 1].text += decodeEntities(text.slice(i, lt));
    }
    if (text.startsWith("<!--", lt)) {
      const end = text.indexOf("-->", lt + 4);
      if (end === -1) return fail("comentario sin cerrar");
      i = end + 3;
    } else if (text.startsWith("<![CDATA[", lt)) {
      const end = text.indexOf("]]>", lt + 9);
      if (end === -1) return fail("CDATA sin cerrar");
      if (stack.length > 0) {
        stack[stack.length - 1].text += text.slice(lt + 9, end);
      }
      i = end + 3;
    } else if (text.startsWith("<?", lt)) {
      const end = text.indexOf("?>", lt + 2);
      if (end === -1) return fail("instrucción de proceso sin cerrar");
      i = end + 2;
    } else if (text.startsWith("<!", lt)) {
      // DOCTYPE u otra declaración (las entidades ya se rechazaron).
      const subset = text.indexOf("[", lt);
      const gt = text.indexOf(">", lt);
      if (gt === -1) return fail("declaración sin cerrar");
      if (subset !== -1 && subset < gt) {
        const end = text.indexOf("]>", subset);
        if (end === -1) return fail("DOCTYPE sin cerrar");
        i = end + 2;
      } else {
        i = gt + 1;
      }
    } else if (text.startsWith("</", lt)) {
      const gt = text.indexOf(">", lt);
      if (gt === -1) return fail("etiqueta de cierre sin terminar");
      const name = text.slice(lt + 2, gt).trim();
      const open = stack.pop();
      if (!open || open.tag !== name) {
        return fail(`cierre inesperado </${name}>`);
      }
      i = gt + 1;
    } else {
      const m = /^<([A-Za-z][\w:.-]*)/.exec(text.slice(lt));
      if (!m) return fail("etiqueta no reconocida");
      const node: SvgNode = {
        tag: m[1], attrs: new Map(), children: [], text: "",
      };
      let j = lt + m[0].length;
      let selfClosing = false;
      for (;;) {
        while (j < text.length && /\s/.test(text[j])) j += 1;
        if (text.startsWith("/>", j)) { selfClosing = true; j += 2; break; }
        if (text[j] === ">") { j += 1; break; }
        if (j >= text.length) return fail(`<${node.tag}> sin cerrar`);
        const am = /^[^\s=/>]+/.exec(text.slice(j));
        if (!am) return fail(`atributo no reconocido en <${node.tag}>`);
        const attrName = am[0];
        j += am[0].length;
        while (j < text.length && /\s/.test(text[j])) j += 1;
        let value = "";
        if (text[j] === "=") {
          j += 1;
          while (j < text.length && /\s/.test(text[j])) j += 1;
          const quote = text[j];
          if (quote === '"' || quote === "'") {
            const end = text.indexOf(quote, j + 1);
            if (end === -1) return fail(`atributo ${attrName} sin cerrar`);
            value = text.slice(j + 1, end);
            j = end + 1;
          } else {
            const vm = /^[^\s>]+/.exec(text.slice(j));
            if (!vm) return fail(`atributo ${attrName} sin valor`);
            value = vm[0];
            j += vm[0].length;
          }
        }
        node.attrs.set(attrName, decodeEntities(value));
      }
      if (stack.length > 0) {
        stack[stack.length - 1].children.push(node);
      } else if (root) {
        return fail("más de un elemento raíz");
      } else {
        root = node;
      }
      if (!selfClosing) stack.push(node);
      i = j;
    }
  }
  if (stack.length > 0) {
    return fail(`<${stack[stack.length - 1].tag}> sin cerrar`);
  }
  if (!root) return fail("no hay elemento raíz");
  return { root };
}

const attr = (node: SvgNode, name: string): string | undefined =>
  node.attrs.get(name) ?? node.attrs.get(name.toLowerCase());

/** Rechazos de seguridad sobre el árbol ya parseado. */
function securityError(node: SvgNode): string | null {
  const tag = node.tag.toLowerCase();
  if (tag === "script") return "SVG rechazado: contiene <script>";
  if (tag === "foreignobject") {
    return "SVG rechazado: contiene <foreignObject>";
  }
  if (tag === "style" && /@import|url\s*\(/i.test(node.text)) {
    return "SVG rechazado: <style> con url() o @import";
  }
  for (const [name, value] of node.attrs) {
    const lower = name.toLowerCase();
    if (lower.length > 2 && lower.startsWith("on")) {
      return `SVG rechazado: atributo de evento "${name}" no permitido`;
    }
    if (lower === "href" || lower === "xlink:href") {
      if (!ASSET_RE.test(value.trim())) {
        return "SVG rechazado: href no permitido "
          + "(solo imágenes PNG/GIF incrustadas en data URL)";
      }
    }
    if (/url\s*\(/i.test(value)) {
      return /url\s*\(\s*['"]?\s*#/i.test(value)
        ? "SVG rechazado: referencias url(#…) no soportadas"
        : "SVG rechazado: url() externa no permitida";
    }
    if (lower === "style"
      && /@import|expression\s*\(|javascript\s*:/i.test(value)) {
      return "SVG rechazado: style con url/import/expression";
    }
  }
  for (const child of node.children) {
    const err = securityError(child);
    if (err) return err;
  }
  return null;
}

// --- Matrices afines [a b c d e f] -----------------------------------------

type Mat = [number, number, number, number, number, number];
const IDENT: Mat = [1, 0, 0, 1, 0, 0];

/** m ∘ n (primero se aplica n, después m). */
const mul = (m: Mat, n: Mat): Mat => [
  m[0] * n[0] + m[2] * n[1],
  m[1] * n[0] + m[3] * n[1],
  m[0] * n[2] + m[2] * n[3],
  m[1] * n[2] + m[3] * n[3],
  m[0] * n[4] + m[2] * n[5] + m[4],
  m[1] * n[4] + m[3] * n[5] + m[5],
];

const applyMat = (m: Mat, x: number, y: number): [number, number] => [
  m[0] * x + m[2] * y + m[4],
  m[1] * x + m[3] * y + m[5],
];

const parseNumbers = (s: string): number[] | null => {
  const parts = s.trim().split(/[\s,]+/).filter((p) => p !== "");
  const nums = parts.map((p) => Number(p));
  return nums.every((n) => Number.isFinite(n)) ? nums : null;
};

function parseTransform(
  s: string,
): { mat: Mat } | { error: string } {
  let mat: Mat = IDENT;
  let rest = s;
  const re = /^\s*([a-zA-Z]+)\s*\(([^)]*)\)/;
  while (rest.trim() !== "") {
    const m = re.exec(rest);
    if (!m) return { error: `transform no reconocido: "${s.slice(0, 60)}"` };
    const nums = parseNumbers(m[2]);
    if (!nums) return { error: `transform malformado: "${m[0].slice(0, 60)}"` };
    const fn = m[1].toLowerCase();
    let step: Mat;
    if (fn === "translate") {
      step = [1, 0, 0, 1, nums[0] ?? 0, nums[1] ?? 0];
    } else if (fn === "scale") {
      step = [nums[0] ?? 1, 0, 0, nums[1] ?? nums[0] ?? 1, 0, 0];
    } else if (fn === "rotate") {
      const rad = ((nums[0] ?? 0) * Math.PI) / 180;
      const cos = Math.cos(rad);
      const sin = Math.sin(rad);
      step = [cos, sin, -sin, cos, 0, 0];
      if (nums.length >= 3) {
        step = mul(
          [1, 0, 0, 1, nums[1], nums[2]],
          mul(step, [1, 0, 0, 1, -nums[1], -nums[2]]),
        );
      }
    } else if (fn === "matrix" && nums.length === 6) {
      step = [nums[0], nums[1], nums[2], nums[3], nums[4], nums[5]];
    } else if (fn === "skewx") {
      step = [1, 0, Math.tan(((nums[0] ?? 0) * Math.PI) / 180), 1, 0, 0];
    } else if (fn === "skewy") {
      step = [1, Math.tan(((nums[0] ?? 0) * Math.PI) / 180), 0, 1, 0, 0];
    } else {
      return { error: `transform no soportado: "${m[1]}"` };
    }
    mat = mul(mat, step);
    rest = rest.slice(m[0].length).replace(/^\s*,/, "");
  }
  return { mat };
}

interface Decomposed {
  rotation: number;
  scaleX: number;
  scaleY: number;
  /** Rotación + escala uniforme sin espejo: la forma nativa vale. */
  similarity: boolean;
}

function decompose(m: Mat): Decomposed {
  const scaleX = Math.hypot(m[0], m[1]);
  const scaleY = Math.hypot(m[2], m[3]);
  const det = m[0] * m[3] - m[1] * m[2];
  const dot = m[0] * m[2] + m[1] * m[3];
  const big = Math.max(scaleX, scaleY, 1e-9);
  return {
    rotation: (Math.atan2(m[1], m[0]) * 180) / Math.PI,
    scaleX,
    scaleY,
    similarity: det > 0
      && Math.abs(scaleX - scaleY) <= 0.01 * big
      && Math.abs(dot) <= 0.01 * scaleX * scaleY,
  };
}

// --- Colores y pintura heredada --------------------------------------------

const NAMED_COLORS: Record<string, string> = {
  black: "#000000", white: "#FFFFFF", red: "#FF0000", green: "#008000",
  lime: "#00FF00", blue: "#0000FF", yellow: "#FFFF00", cyan: "#00FFFF",
  aqua: "#00FFFF", magenta: "#FF00FF", fuchsia: "#FF00FF",
  orange: "#FFA500", purple: "#800080", pink: "#FFC0CB",
  gray: "#808080", grey: "#808080", silver: "#C0C0C0",
  maroon: "#800000", olive: "#808000", teal: "#008080", navy: "#000080",
  brown: "#A52A2A", gold: "#FFD700", coral: "#FF7F50",
  crimson: "#DC143C", indigo: "#4B0082", ivory: "#FFFFF0",
  khaki: "#F0E68C", lavender: "#E6E6FA", salmon: "#FA8072",
  skyblue: "#87CEEB", violet: "#EE82EE", beige: "#F5F5DC",
  tan: "#D2B48C", turquoise: "#40E0D0", darkgray: "#A9A9A9",
  darkgrey: "#A9A9A9", lightgray: "#D3D3D3", lightgrey: "#D3D3D3",
  darkblue: "#00008B", darkgreen: "#006400", darkred: "#8B0000",
  lightblue: "#ADD8E6", lightgreen: "#90EE90", hotpink: "#FF69B4",
  deeppink: "#FF1493", royalblue: "#4169E1", steelblue: "#4682B4",
  seagreen: "#2E8B57", forestgreen: "#228B22", slateblue: "#6A5ACD",
  slategray: "#708090", slategrey: "#708090", chocolate: "#D2691E",
  tomato: "#FF6347", orchid: "#DA70D6", plum: "#DDA0DD",
  peru: "#CD853F", sienna: "#A0522D", snow: "#FFFAFA",
  whitesmoke: "#F5F5F5",
};

interface ParsedColor {
  /** null = none/transparent. */
  hex: string | null;
  alpha: number;
}

function parseColor(
  raw: string, currentColor: string,
): ParsedColor | { error: string } {
  const v = raw.trim().toLowerCase();
  if (v === "none" || v === "transparent") return { hex: null, alpha: 0 };
  if (v === "currentcolor") return parseColor(currentColor, "#000000");
  const named = NAMED_COLORS[v];
  if (named) return { hex: named, alpha: 1 };
  const hexMatch = /^#([0-9a-f]{3,8})$/.exec(v);
  if (hexMatch) {
    const h = hexMatch[1];
    if (h.length === 3 || h.length === 4) {
      const rgb = [...h.slice(0, 3)].map((c) => c + c).join("");
      const alpha = h.length === 4 ? parseInt(h[3] + h[3], 16) / 255 : 1;
      return { hex: `#${rgb.toUpperCase()}`, alpha };
    }
    if (h.length === 6 || h.length === 8) {
      const alpha = h.length === 8 ? parseInt(h.slice(6), 16) / 255 : 1;
      return { hex: `#${h.slice(0, 6).toUpperCase()}`, alpha };
    }
  }
  const fn = /^rgba?\(([^)]*)\)$/.exec(v);
  if (fn) {
    const parts = fn[1].split(/[\s,/]+/).filter((p) => p !== "");
    if (parts.length >= 3) {
      const channel = (p: string) => p.endsWith("%")
        ? Math.round((parseFloat(p) / 100) * 255)
        : Math.round(parseFloat(p));
      const rgb = parts.slice(0, 3).map(channel);
      if (rgb.every((n) => Number.isFinite(n))) {
        const hex = rgb
          .map((n) => clamp(n, 0, 255).toString(16).padStart(2, "0"))
          .join("");
        const alpha = parts.length >= 4
          ? clamp(parseFloat(parts[3]), 0, 1)
          : 1;
        return { hex: `#${hex.toUpperCase()}`, alpha };
      }
    }
  }
  return { error: `color no soportado: "${raw.slice(0, 40)}"` };
}

interface Paint {
  fill: string;
  stroke: string;
  strokeWidth: number;
  opacity: number;
  fillOpacity: number;
  strokeOpacity: number;
  fontSize: number;
  color: string;
  hidden: boolean;
  textAnchor: string;
  dominantBaseline: string;
}

const ROOT_PAINT: Paint = {
  fill: "#000000", stroke: "none", strokeWidth: 1, opacity: 1,
  fillOpacity: 1, strokeOpacity: 1, fontSize: 16, color: "#000000",
  hidden: false, textAnchor: "start", dominantBaseline: "",
};

const numValue = (v: string | undefined, fallback: number): number => {
  if (v === undefined) return fallback;
  const n = parseFloat(v);
  if (!Number.isFinite(n)) return fallback;
  return v.trim().endsWith("%") ? n / 100 : n;
};

/** Pintura efectiva de un nodo: herencia + atributos + style
 *  (style gana a los atributos de presentación). */
function resolvePaint(node: SvgNode, parent: Paint): Paint {
  const style = new Map<string, string>();
  const styleAttr = attr(node, "style");
  if (styleAttr) {
    for (const decl of styleAttr.split(";")) {
      const colon = decl.indexOf(":");
      if (colon > 0) {
        style.set(
          decl.slice(0, colon).trim().toLowerCase(),
          decl.slice(colon + 1).trim(),
        );
      }
    }
  }
  const get = (name: string) => style.get(name) ?? attr(node, name);
  const display = (get("display") ?? "").toLowerCase();
  const visibility = (get("visibility") ?? "").toLowerCase();
  return {
    fill: get("fill") ?? parent.fill,
    stroke: get("stroke") ?? parent.stroke,
    strokeWidth: numValue(get("stroke-width"), parent.strokeWidth),
    opacity: parent.opacity * clamp(numValue(get("opacity"), 1), 0, 1),
    fillOpacity: clamp(numValue(get("fill-opacity"), parent.fillOpacity), 0, 1),
    strokeOpacity: clamp(
      numValue(get("stroke-opacity"), parent.strokeOpacity), 0, 1),
    fontSize: numValue(get("font-size"), parent.fontSize),
    color: get("color") ?? parent.color,
    hidden: parent.hidden || display === "none"
      || visibility === "hidden" || visibility === "collapse",
    textAnchor: (get("text-anchor") ?? parent.textAnchor).toLowerCase(),
    dominantBaseline: (get("dominant-baseline") ?? parent.dominantBaseline)
      .toLowerCase(),
  };
}

interface ShapePaint {
  fillHex: string | null;
  strokeHex: string | null;
  /** Grosor de trazo ya escalado a coords del diseño. */
  strokeWidth: number;
  opacity: number;
}

function shapePaint(
  paint: Paint, mat: Mat,
): ShapePaint | { error: string } {
  const fill = parseColor(paint.fill, paint.color);
  if ("error" in fill) return fill;
  const stroke = parseColor(paint.stroke, paint.color);
  if ("error" in stroke) return stroke;
  const scale = Math.sqrt(Math.abs(mat[0] * mat[3] - mat[1] * mat[2]));
  const alpha = fill.hex !== null
    ? fill.alpha * paint.fillOpacity
    : stroke.alpha * paint.strokeOpacity;
  return {
    fillHex: fill.hex,
    strokeHex: stroke.hex,
    strokeWidth: Math.max(0, paint.strokeWidth * scale),
    opacity: clamp(paint.opacity * alpha, 0, 1),
  };
}

// --- Parser de path d -------------------------------------------------------

interface Subpath {
  points: PathPoint[];
  closed: boolean;
}

const anchor = (x: number, y: number): PathPoint =>
  ({ x, y, inX: x, inY: y, outX: x, outY: y });

/** Arco SVG (extremos) → segmentos cúbicos [c1, c2, fin] por tramo. */
function arcSegments(
  x1: number, y1: number, rxIn: number, ryIn: number, rotDeg: number,
  largeArc: boolean, sweep: boolean, x2: number, y2: number,
): [number, number, number, number, number, number][] {
  let rx = Math.abs(rxIn);
  let ry = Math.abs(ryIn);
  if (rx === 0 || ry === 0 || (x1 === x2 && y1 === y2)) {
    return [[x1, y1, x2, y2, x2, y2]];
  }
  const phi = (rotDeg * Math.PI) / 180;
  const cosPhi = Math.cos(phi);
  const sinPhi = Math.sin(phi);
  const dx = (x1 - x2) / 2;
  const dy = (y1 - y2) / 2;
  const x1p = cosPhi * dx + sinPhi * dy;
  const y1p = -sinPhi * dx + cosPhi * dy;
  const lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
  if (lambda > 1) {
    const s = Math.sqrt(lambda);
    rx *= s;
    ry *= s;
  }
  const num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
  const den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
  const co = (largeArc !== sweep ? 1 : -1)
    * Math.sqrt(Math.max(0, num / den));
  const cxp = (co * rx * y1p) / ry;
  const cyp = (-co * ry * x1p) / rx;
  const cx = cosPhi * cxp - sinPhi * cyp + (x1 + x2) / 2;
  const cy = sinPhi * cxp + cosPhi * cyp + (y1 + y2) / 2;
  const angle = (ux: number, uy: number, vx: number, vy: number) => {
    const dot = ux * vx + uy * vy;
    const len = Math.hypot(ux, uy) * Math.hypot(vx, vy);
    let a = Math.acos(clamp(dot / len, -1, 1));
    if (ux * vy - uy * vx < 0) a = -a;
    return a;
  };
  const startAngle = angle(1, 0, (x1p - cxp) / rx, (y1p - cyp) / ry);
  let sweepAngle = angle(
    (x1p - cxp) / rx, (y1p - cyp) / ry,
    (-x1p - cxp) / rx, (-y1p - cyp) / ry,
  );
  if (!sweep && sweepAngle > 0) sweepAngle -= 2 * Math.PI;
  if (sweep && sweepAngle < 0) sweepAngle += 2 * Math.PI;
  const segments = Math.max(1, Math.ceil(Math.abs(sweepAngle) / (Math.PI / 2)));
  const step = sweepAngle / segments;
  const k = (4 / 3) * Math.tan(step / 4);
  const pointAt = (t: number): [number, number] => [
    cx + rx * Math.cos(t) * cosPhi - ry * Math.sin(t) * sinPhi,
    cy + rx * Math.cos(t) * sinPhi + ry * Math.sin(t) * cosPhi,
  ];
  const derivAt = (t: number): [number, number] => [
    -rx * Math.sin(t) * cosPhi - ry * Math.cos(t) * sinPhi,
    -rx * Math.sin(t) * sinPhi + ry * Math.cos(t) * cosPhi,
  ];
  const out: [number, number, number, number, number, number][] = [];
  for (let i = 0; i < segments; i += 1) {
    const t1 = startAngle + i * step;
    const t2 = t1 + step;
    const [ax, ay] = pointAt(t1);
    const [bx, by] = pointAt(t2);
    const [dax, day] = derivAt(t1);
    const [dbx, dby] = derivAt(t2);
    out.push([
      ax + k * dax, ay + k * day,
      bx - k * dbx, by - k * dby,
      i === segments - 1 ? x2 : bx, i === segments - 1 ? y2 : by,
    ]);
  }
  return out;
}

/** M/L/H/V/C/S/Q/T/A/Z absolutos y relativos, con repetición
 *  implícita. Cada subruta (M…) sale por separado. */
function parsePathD(d: string): { subpaths: Subpath[] } | { error: string } {
  const tokens: (string | number)[] = [];
  const numRe = /[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?/y;
  let i = 0;
  while (i < d.length) {
    const ch = d[i];
    if (/[\s,]/.test(ch)) { i += 1; continue; }
    if (/[A-Za-z]/.test(ch)) { tokens.push(ch); i += 1; continue; }
    numRe.lastIndex = i;
    const m = numRe.exec(d);
    if (!m) return { error: `path d malformado cerca de "${d.slice(i, i + 16)}"` };
    tokens.push(Number(m[0]));
    i += m[0].length;
  }

  const subpaths: Subpath[] = [];
  let points: PathPoint[] = [];
  let closed = false;
  let cur: [number, number] = [0, 0];
  let start: [number, number] = [0, 0];
  let prevCubicC2: [number, number] | null = null;
  let prevQuadQ: [number, number] | null = null;
  let pos = 0;

  const finish = () => {
    if (points.length > 0) subpaths.push({ points, closed });
    points = [];
    closed = false;
  };
  const ensure = () => {
    if (points.length === 0) {
      points = [anchor(cur[0], cur[1])];
      start = cur;
      closed = false;
    }
  };
  const segment = (
    c1: [number, number], c2: [number, number], end: [number, number],
  ) => {
    ensure();
    const prev = points[points.length - 1];
    prev.outX = c1[0];
    prev.outY = c1[1];
    const next = anchor(end[0], end[1]);
    next.inX = c2[0];
    next.inY = c2[1];
    points.push(next);
    cur = end;
  };
  const lineTo = (end: [number, number]) => segment(cur, end, end);
  const nums = (count: number): number[] | null => {
    const out: number[] = [];
    for (let k = 0; k < count; k += 1) {
      const t = tokens[pos + k];
      if (typeof t !== "number") return null;
      out.push(t);
    }
    pos += count;
    return out;
  };

  let cmd = "";
  while (pos < tokens.length) {
    const token = tokens[pos];
    if (typeof token === "string") {
      cmd = token;
      pos += 1;
      if (cmd === "Z" || cmd === "z") {
        if (points.length > 1) {
          const last = points[points.length - 1];
          if (last.x === start[0] && last.y === start[1]) {
            // Cierre explícito sobre el inicio: fusionar anclas.
            points[0].inX = last.inX;
            points[0].inY = last.inY;
            points.pop();
          }
          closed = true;
        } else if (points.length === 1) {
          closed = true;
        }
        cur = start;
        finish();
        prevCubicC2 = null;
        prevQuadQ = null;
        cmd = "";
      }
      continue;
    }
    if (cmd === "") return { error: "path d malformado: números sin comando" };
    const rel = cmd === cmd.toLowerCase();
    const up = cmd.toUpperCase();
    const base: [number, number] = rel ? cur : [0, 0];
    const pt = (x: number, y: number): [number, number] =>
      [base[0] + x, base[1] + y];
    let v: number[] | null;
    switch (up) {
      case "M": {
        v = nums(2);
        if (!v) return { error: "path d malformado: M incompleto" };
        finish();
        cur = pt(v[0], v[1]);
        start = cur;
        points = [anchor(cur[0], cur[1])];
        closed = false;
        cmd = rel ? "l" : "L";
        prevCubicC2 = null;
        prevQuadQ = null;
        break;
      }
      case "L":
        v = nums(2);
        if (!v) return { error: "path d malformado: L incompleto" };
        lineTo(pt(v[0], v[1]));
        prevCubicC2 = null;
        prevQuadQ = null;
        break;
      case "H":
        v = nums(1);
        if (!v) return { error: "path d malformado: H incompleto" };
        lineTo([base[0] + v[0], cur[1]]);
        prevCubicC2 = null;
        prevQuadQ = null;
        break;
      case "V":
        v = nums(1);
        if (!v) return { error: "path d malformado: V incompleto" };
        lineTo([cur[0], base[1] + v[0]]);
        prevCubicC2 = null;
        prevQuadQ = null;
        break;
      case "C": {
        v = nums(6);
        if (!v) return { error: "path d malformado: C incompleto" };
        const c1 = pt(v[0], v[1]);
        const c2 = pt(v[2], v[3]);
        segment(c1, c2, pt(v[4], v[5]));
        prevCubicC2 = c2;
        prevQuadQ = null;
        break;
      }
      case "S": {
        v = nums(4);
        if (!v) return { error: "path d malformado: S incompleto" };
        const c1: [number, number] = prevCubicC2
          ? [2 * cur[0] - prevCubicC2[0], 2 * cur[1] - prevCubicC2[1]]
          : cur;
        const c2 = pt(v[0], v[1]);
        segment(c1, c2, pt(v[2], v[3]));
        prevCubicC2 = c2;
        prevQuadQ = null;
        break;
      }
      case "Q": {
        v = nums(4);
        if (!v) return { error: "path d malformado: Q incompleto" };
        const q = pt(v[0], v[1]);
        const end = pt(v[2], v[3]);
        segment(
          [cur[0] + (2 / 3) * (q[0] - cur[0]), cur[1] + (2 / 3) * (q[1] - cur[1])],
          [end[0] + (2 / 3) * (q[0] - end[0]), end[1] + (2 / 3) * (q[1] - end[1])],
          end,
        );
        prevQuadQ = q;
        prevCubicC2 = null;
        break;
      }
      case "T": {
        v = nums(2);
        if (!v) return { error: "path d malformado: T incompleto" };
        const q: [number, number] = prevQuadQ
          ? [2 * cur[0] - prevQuadQ[0], 2 * cur[1] - prevQuadQ[1]]
          : cur;
        const end = pt(v[0], v[1]);
        segment(
          [cur[0] + (2 / 3) * (q[0] - cur[0]), cur[1] + (2 / 3) * (q[1] - cur[1])],
          [end[0] + (2 / 3) * (q[0] - end[0]), end[1] + (2 / 3) * (q[1] - end[1])],
          end,
        );
        prevQuadQ = q;
        prevCubicC2 = null;
        break;
      }
      case "A": {
        v = nums(7);
        if (!v) return { error: "path d malformado: A incompleto" };
        const end = pt(v[5], v[6]);
        for (const [c1x, c1y, c2x, c2y, ex, ey] of arcSegments(
          cur[0], cur[1], v[0], v[1], v[2], v[3] !== 0, v[4] !== 0,
          end[0], end[1],
        )) {
          segment([c1x, c1y], [c2x, c2y], [ex, ey]);
        }
        prevCubicC2 = null;
        prevQuadQ = null;
        break;
      }
      default:
        return { error: `comando de path no soportado: "${cmd}"` };
    }
  }
  finish();
  return { subpaths };
}

// --- Conversión de elementos a capas ---------------------------------------

interface ImportCtx {
  layers: CrosshairLayer[];
  errors: string[];
  count: number;
}

const clampPoint = (p: PathPoint): PathPoint => ({
  x: clamp(p.x, -512, 512), y: clamp(p.y, -512, 512),
  inX: clamp(p.inX, -512, 512), inY: clamp(p.inY, -512, 512),
  outX: clamp(p.outX, -512, 512), outY: clamp(p.outY, -512, 512),
});

const transformPoints = (points: PathPoint[], mat: Mat): PathPoint[] =>
  points.map((p) => {
    const [x, y] = applyMat(mat, p.x, p.y);
    const [inX, inY] = applyMat(mat, p.inX, p.inY);
    const [outX, outY] = applyMat(mat, p.outX, p.outY);
    return { x, y, inX, inY, outX, outY };
  });

/** Añade una capa limitando los números a los rangos del modelo
 *  (un SVG ajeno puede traer coordenadas fuera de la mira). */
function addLayer(
  ctx: ImportCtx,
  node: SvgNode,
  label: string,
  kind: CrosshairLayer["kind"],
  partial: Partial<CrosshairLayer>,
  nameOverride?: string,
): void {
  if (ctx.errors.length > 0) return;
  if (ctx.layers.length >= MAX_LAYERS) {
    ctx.errors.push(
      `el SVG trae más de ${MAX_LAYERS} formas `
      + `(máximo ${MAX_LAYERS} capas)`,
    );
    return;
  }
  ctx.count += 1;
  const layer = makeLayer(kind, { gap: 0, ...partial });
  layer.id = `svg-${ctx.count}`;
  const rawName = nameOverride
    ?? attr(node, "data-name") ?? attr(node, "id")
    ?? `${label} ${ctx.count}`;
  layer.name = (rawName.trim() || label).slice(0, 80);
  layer.x = clamp(layer.x, -512, 512);
  layer.y = clamp(layer.y, -512, 512);
  layer.rotation = clamp(layer.rotation, -360, 360);
  layer.scale = clamp(layer.scale, 0.1, 8);
  layer.opacity = clamp(layer.opacity, 0, 1);
  layer.outlineWidth = clamp(layer.outlineWidth, 0, 16);
  layer.thickness = clamp(layer.thickness, 0, 64);
  layer.width = clamp(layer.width, 0, 512);
  layer.height = clamp(layer.height, 0, 512);
  layer.fontSize = clamp(layer.fontSize, 6, 128);
  layer.points = layer.points.map(clampPoint);
  ctx.layers.push(layer);
}

const nodeNum = (node: SvgNode, name: string, fallback = 0): number =>
  numValue(attr(node, name), fallback);

/** Pintura de una capa path: relleno = color, trazo = outlineColor. */
const pathPartial = (
  sp: ShapePaint, points: PathPoint[], closed: boolean,
): Partial<CrosshairLayer> => ({
  filled: sp.fillHex !== null,
  color: sp.fillHex ?? sp.strokeHex ?? "#000000",
  outlineColor: sp.strokeHex ?? sp.fillHex ?? "#000000",
  outlineWidth: 0,
  thickness: sp.strokeHex !== null ? sp.strokeWidth : 0,
  points,
  closed,
  width: 0,
  height: 0,
});

function convertPath(
  ctx: ImportCtx, node: SvgNode, mat: Mat, paint: Paint,
): void {
  const d = attr(node, "d");
  if (!d || d.trim() === "") {
    ctx.errors.push("path sin atributo d");
    return;
  }
  const sp = shapePaint(paint, mat);
  if ("error" in sp) { ctx.errors.push(sp.error); return; }
  if (sp.fillHex === null && sp.strokeHex === null) return;
  const parsed = parsePathD(d);
  if ("error" in parsed) { ctx.errors.push(parsed.error); return; }
  const drawable = parsed.subpaths.filter((s) => s.points.length >= 2);
  const baseName = attr(node, "data-name") ?? attr(node, "id") ?? "Ruta";
  drawable.forEach((sub, i) => {
    addLayer(ctx, node, "Ruta", "path", {
      ...pathPartial(sp, transformPoints(sub.points, mat), sub.closed),
      visible: !paint.hidden,
      opacity: sp.opacity,
    }, drawable.length > 1 ? `${baseName} ${i + 1}` : undefined);
  });
}

function convertRect(
  ctx: ImportCtx, node: SvgNode, mat: Mat, paint: Paint,
): void {
  const x = nodeNum(node, "x");
  const y = nodeNum(node, "y");
  const width = nodeNum(node, "width");
  const height = nodeNum(node, "height");
  if (width <= 0 || height <= 0) return;
  const sp = shapePaint(paint, mat);
  if ("error" in sp) { ctx.errors.push(sp.error); return; }
  if (sp.fillHex === null && sp.strokeHex === null) return;
  const dec = decompose(mat);
  if (dec.similarity && sp.fillHex !== null) {
    const [cx, cy] = applyMat(mat, x + width / 2, y + height / 2);
    addLayer(ctx, node, "Rectángulo", "rect", {
      x: cx, y: cy, rotation: dec.rotation,
      width: width * dec.scaleX, height: height * dec.scaleY,
      color: sp.fillHex,
      outlineColor: sp.strokeHex ?? "#000000",
      outlineWidth: sp.strokeHex !== null ? sp.strokeWidth : 0,
      visible: !paint.hidden, opacity: sp.opacity,
    });
    return;
  }
  // Sin relleno o con transform no uniforme: ruta cerrada.
  const corners = [
    anchor(x, y), anchor(x + width, y),
    anchor(x + width, y + height), anchor(x, y + height),
  ];
  addLayer(ctx, node, "Rectángulo", "path", {
    ...pathPartial(sp, transformPoints(corners, mat), true),
    visible: !paint.hidden, opacity: sp.opacity,
  });
}

function ellipsePoints(
  cx: number, cy: number, rx: number, ry: number,
): PathPoint[] {
  const k = 0.5522847498;
  return [
    { x: cx + rx, y: cy, inX: cx + rx, inY: cy - k * ry, outX: cx + rx, outY: cy + k * ry },
    { x: cx, y: cy + ry, inX: cx + k * rx, inY: cy + ry, outX: cx - k * rx, outY: cy + ry },
    { x: cx - rx, y: cy, inX: cx - rx, inY: cy + k * ry, outX: cx - rx, outY: cy - k * ry },
    { x: cx, y: cy - ry, inX: cx - k * rx, inY: cy - ry, outX: cx + k * rx, outY: cy - ry },
  ];
}

function convertEllipse(
  ctx: ImportCtx, node: SvgNode, mat: Mat, paint: Paint, isCircle: boolean,
): void {
  const cx = nodeNum(node, "cx");
  const cy = nodeNum(node, "cy");
  const rx = isCircle ? nodeNum(node, "r") : nodeNum(node, "rx");
  const ry = isCircle ? rx : nodeNum(node, "ry");
  if (rx <= 0 || ry <= 0) return;
  const sp = shapePaint(paint, mat);
  if ("error" in sp) { ctx.errors.push(sp.error); return; }
  if (sp.fillHex === null && sp.strokeHex === null) return;
  const dec = decompose(mat);
  const label = isCircle ? "Círculo" : "Elipse";
  if (dec.similarity) {
    const [x, y] = applyMat(mat, cx, cy);
    const size = {
      x, y, rotation: dec.rotation,
      width: 2 * rx * dec.scaleX, height: 2 * ry * dec.scaleY,
      visible: !paint.hidden, opacity: sp.opacity,
    };
    if (sp.fillHex !== null) {
      addLayer(ctx, node, label, "dot", {
        ...size,
        color: sp.fillHex,
        outlineColor: sp.strokeHex ?? "#000000",
        outlineWidth: sp.strokeHex !== null ? sp.strokeWidth : 0,
      });
    } else {
      addLayer(ctx, node, label, "circle", {
        ...size,
        color: sp.strokeHex ?? "#000000",
        thickness: sp.strokeWidth,
        outlineWidth: 0,
        gap: 0,
      });
    }
    return;
  }
  addLayer(ctx, node, label, "path", {
    ...pathPartial(
      sp, transformPoints(ellipsePoints(cx, cy, rx, ry), mat), true),
    visible: !paint.hidden, opacity: sp.opacity,
  });
}

function convertLine(
  ctx: ImportCtx, node: SvgNode, mat: Mat, paint: Paint,
): void {
  const sp = shapePaint(paint, mat);
  if ("error" in sp) { ctx.errors.push(sp.error); return; }
  if (sp.strokeHex === null) return; // una línea sin trazo no se ve
  const points = transformPoints([
    anchor(nodeNum(node, "x1"), nodeNum(node, "y1")),
    anchor(nodeNum(node, "x2"), nodeNum(node, "y2")),
  ], mat);
  addLayer(ctx, node, "Línea", "path", {
    filled: false,
    color: sp.strokeHex,
    outlineColor: sp.strokeHex,
    outlineWidth: 0,
    thickness: sp.strokeWidth,
    points, closed: false, width: 0, height: 0,
    visible: !paint.hidden, opacity: sp.opacity,
  });
}

function convertPoly(
  ctx: ImportCtx, node: SvgNode, mat: Mat, paint: Paint, polygon: boolean,
): void {
  const raw = attr(node, "points") ?? "";
  const nums = (raw.match(/[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?/g) ?? [])
    .map(Number);
  const label = polygon ? "Polígono" : "Polilínea";
  if (nums.length < 4 || nums.length % 2 !== 0) {
    ctx.errors.push(`${label.toLowerCase()} con puntos malformados`);
    return;
  }
  const sp = shapePaint(paint, mat);
  if ("error" in sp) { ctx.errors.push(sp.error); return; }
  if (sp.fillHex === null && sp.strokeHex === null) return;
  const points: PathPoint[] = [];
  for (let i = 0; i < nums.length; i += 2) {
    points.push(anchor(nums[i], nums[i + 1]));
  }
  if (polygon && points.length > 2) {
    const first = points[0];
    const last = points[points.length - 1];
    if (first.x === last.x && first.y === last.y) points.pop();
  }
  addLayer(ctx, node, label, "path", {
    ...pathPartial(sp, transformPoints(points, mat), polygon),
    visible: !paint.hidden, opacity: sp.opacity,
  });
}

const textContent = (node: SvgNode): string =>
  node.text + node.children.map(textContent).join("");

function convertText(
  ctx: ImportCtx, node: SvgNode, mat: Mat, paint: Paint,
): void {
  const text = textContent(node).replace(/\s+/g, " ").trim().slice(0, 64);
  if (text === "") return;
  const sp = shapePaint(paint, mat);
  if ("error" in sp) { ctx.errors.push(sp.error); return; }
  if (sp.fillHex === null && sp.strokeHex === null) return;
  const dec = decompose(mat);
  const scaleAvg = Math.sqrt(Math.abs(mat[0] * mat[3] - mat[1] * mat[2]));
  const fontSize = Math.max(1, paint.fontSize) * scaleAvg;
  // La escala se hornea en fontSize; solo si se sale de rango
  // queda resto en scale de la capa.
  let layerFont = fontSize;
  let layerScale = 1;
  if (fontSize > 128) { layerFont = 128; layerScale = fontSize / 128; }
  if (fontSize < 6) { layerFont = 6; layerScale = fontSize / 6; }
  const x = nodeNum(node, "x");
  const y = nodeNum(node, "y");
  const approxWidth = 0.6 * paint.fontSize * [...text].length;
  const dx = paint.textAnchor === "middle" ? 0
    : paint.textAnchor === "end" ? -approxWidth / 2
    : approxWidth / 2;
  const centered = ["central", "middle", "hanging"].includes(
    paint.dominantBaseline);
  const dy = centered ? 0 : -0.35 * paint.fontSize;
  const [px, py] = applyMat(mat, x + dx, y + dy);
  addLayer(ctx, node, "Texto", "text", {
    x: px, y: py, rotation: dec.rotation, scale: layerScale,
    text, fontSize: layerFont,
    color: sp.fillHex ?? sp.strokeHex ?? "#000000",
    outlineColor: sp.strokeHex ?? "#000000",
    outlineWidth: sp.fillHex !== null && sp.strokeHex !== null
      ? sp.strokeWidth : 0,
    visible: !paint.hidden, opacity: sp.opacity,
  });
}

function convertImage(
  ctx: ImportCtx, node: SvgNode, mat: Mat, paint: Paint,
): void {
  const href = (attr(node, "href") ?? attr(node, "xlink:href") ?? "").trim();
  if (!ASSET_RE.test(href)) {
    ctx.errors.push(
      "imagen sin PNG/GIF incrustado (href externo no permitido)");
    return;
  }
  const x = nodeNum(node, "x");
  const y = nodeNum(node, "y");
  const width = nodeNum(node, "width") || 48;
  const height = nodeNum(node, "height") || 48;
  const dec = decompose(mat);
  const [cx, cy] = applyMat(mat, x + width / 2, y + height / 2);
  addLayer(ctx, node, "Imagen", "image", {
    x: cx, y: cy, rotation: dec.rotation,
    width: width * dec.scaleX, height: height * dec.scaleY,
    outlineWidth: 0,
    assetName: "",
    assetData: href,
    visible: !paint.hidden, opacity: paint.opacity,
  });
}

const SKIP_TAGS = new Set([
  "defs", "symbol", "marker", "pattern", "clippath", "mask", "filter",
  "lineargradient", "radialgradient", "title", "desc", "metadata",
  "style",
]);

function walk(ctx: ImportCtx, node: SvgNode, mat: Mat, paint: Paint): void {
  if (ctx.errors.length > 0) return;
  let localMat = mat;
  const transform = attr(node, "transform");
  if (transform) {
    const parsed = parseTransform(transform);
    if ("error" in parsed) { ctx.errors.push(parsed.error); return; }
    localMat = mul(mat, parsed.mat);
  }
  const localPaint = resolvePaint(node, paint);
  const tag = node.tag.toLowerCase();
  switch (tag) {
    case "svg": {
      // SVG anidado: se respeta x/y; su viewBox se ignora.
      const nested = mul(localMat, [
        1, 0, 0, 1, nodeNum(node, "x"), nodeNum(node, "y"),
      ]);
      for (const child of node.children) walk(ctx, child, nested, localPaint);
      return;
    }
    case "g":
    case "a":
    case "switch":
      for (const child of node.children) {
        walk(ctx, child, localMat, localPaint);
      }
      return;
    case "path": convertPath(ctx, node, localMat, localPaint); return;
    case "rect": convertRect(ctx, node, localMat, localPaint); return;
    case "circle":
      convertEllipse(ctx, node, localMat, localPaint, true); return;
    case "ellipse":
      convertEllipse(ctx, node, localMat, localPaint, false); return;
    case "line": convertLine(ctx, node, localMat, localPaint); return;
    case "polyline":
      convertPoly(ctx, node, localMat, localPaint, false); return;
    case "polygon":
      convertPoly(ctx, node, localMat, localPaint, true); return;
    case "text": convertText(ctx, node, localMat, localPaint); return;
    case "image": convertImage(ctx, node, localMat, localPaint); return;
    default:
      // defs/title/style y cualquier elemento desconocido: se ignora
      // con todo su subárbol (no se renderiza tal cual).
      if (!SKIP_TAGS.has(tag)) return;
      return;
  }
}

/** Importa un SVG saneado como diseño de mira. El viewBox se
 *  centra en el origen y se escala para caber en 240×240 (el SVG
 *  exportado por Novanner vuelve tal cual). Máximo 2 MB y
 *  64 capas; el resultado pasa por validateDesign. */
export function parseSvgImport(text: string): ValidationResult {
  if (new TextEncoder().encode(text).length > MAX_SVG_BYTES) {
    return { ok: false, errors: ["el SVG supera el máximo de 2 MB"] };
  }
  if (/<!ENTITY/i.test(text)) {
    return { ok: false, errors: ["SVG rechazado: entidades <!ENTITY>"] };
  }
  const parsed = parseXml(text);
  if (!parsed.root) {
    return { ok: false, errors: [parsed.error ?? "SVG malformado"] };
  }
  const root = parsed.root;
  if (root.tag.toLowerCase() !== "svg") {
    return {
      ok: false,
      errors: [`no parece un SVG: el elemento raíz es <${root.tag}>`],
    };
  }
  const security = securityError(root);
  if (security) return { ok: false, errors: [security] };

  let base: Mat = IDENT;
  const viewBox = parseNumbers(attr(root, "viewBox") ?? "");
  const rootW = nodeNum(root, "width");
  const rootH = nodeNum(root, "height");
  const box = viewBox && viewBox.length === 4
    && viewBox[2] > 0 && viewBox[3] > 0
    ? viewBox
    : rootW > 0 && rootH > 0 ? [0, 0, rootW, rootH] : null;
  if (box) {
    const s = 240 / Math.max(box[2], box[3]);
    base = [s, 0, 0, s, -s * (box[0] + box[2] / 2), -s * (box[1] + box[3] / 2)];
  }

  const ctx: ImportCtx = { layers: [], errors: [], count: 0 };
  walk(ctx, root, base, ROOT_PAINT);
  if (ctx.errors.length > 0) return { ok: false, errors: ctx.errors };
  if (ctx.layers.length === 0) {
    return {
      ok: false,
      errors: ["no se encontraron formas importables en el SVG"],
    };
  }
  const titleNode = root.children.find(
    (c) => c.tag.toLowerCase() === "title");
  const title = titleNode
    ? textContent(titleNode).replace(/\s+/g, " ").trim().slice(0, 80)
    : "";
  return validateDesign({
    id: makeId("design"),
    name: title || "SVG importado",
    layers: ctx.layers,
  });
}
