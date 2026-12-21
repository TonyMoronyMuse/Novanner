import {
  useEffect, useMemo, useRef, useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";
import { Card, ColourInput, Row, Select, Slider, Stepper, Toggle } from "../controls";
import {
  builtinPresets, ensureDesign, layerBounds, makeId, makeLayer,
  parseImport, pathBounds, polygonPoints, radialLayers, serializeExport,
  DEFAULT_ANIMATION, LAYER_KINDS, MAX_ASSET_BYTES, MAX_LAYERS,
  type CrosshairConfig, type CrosshairDesign, type CrosshairLayer,
  type LayerKind, type PathPoint,
} from "./model";
import { exportDesignSvg, parseSvgImport } from "./svg";

/** Editor de mira tipo Illustrator: mesa de trabajo 240×240 px centrada
 *  en el centro de la mira (coordenadas mundo = px de mira), reglas,
 *  guías con snap, zoom/pan, herramientas (selección, nodos, pluma,
 *  línea, rectángulo, elipse, polígono/estrella, texto), panel de
 *  capas + propiedades e historial de sesión (deshacer/rehacer).
 *  Conserva presets, generador radial, JSON, animación, preset por
 *  juego e imagen/texto; añade exportar/importar SVG.
 *
 *  Decisiones de escala con tiradores:
 *  - Formas paramétricas (rect, dot, circle…): cambian width/height
 *    (en line, el eje vertical cambia thickness).
 *  - path: se escalan los puntos y manejadores Bézier respecto al
 *    ancla opuesta; thickness no cambia.
 *  - texto/imagen: escala uniforme vía `scale` (tirador lateral usa
 *    el factor de su eje; esquina, la media geométrica).
 *  Manejadores Bézier independientes; Alt al arrastrar uno refleja
 *  el opuesto respecto al ancla. La línea (L) crea un trazado
 *  abierto de 2 puntos; la elipse (E) crea una capa dot (elipse
 *  rellena). Los gestos confirman en vivo con onChange (mismo patrón
 *  que antes, para que el overlay se mueva al arrastrar) y el
 *  historial registra un paso por gesto, al primer cambio. */

const ART = 120; // semilado de la mesa 240×240
const SNAP_TARGETS = [-ART, 0, ART];

type Tool =
  | "select" | "direct" | "pen" | "line"
  | "rect" | "ellipse" | "polygon" | "text";
type ShapeTool = "line" | "rect" | "ellipse" | "polygon";
type Bg = "dark" | "light" | "grid";

interface Pt { x: number; y: number }

const KIND_LABEL: Record<LayerKind, [string, string]> = {
  line: ["Línea", "Line"],
  rect: ["Rectángulo", "Rectangle"],
  triangle: ["Triángulo", "Triangle"],
  chevron: ["Chevron", "Chevron"],
  arc: ["Arco", "Arc"],
  circle: ["Círculo", "Circle"],
  dot: ["Punto", "Dot"],
  tshape: ["T", "T"],
  text: ["Texto", "Text"],
  image: ["Imagen", "Image"],
  path: ["Trazado", "Path"],
};

const clamp = (v: number, lo: number, hi: number) =>
  Math.min(hi, Math.max(lo, v));
const r2 = (v: number) => Math.round(v * 100) / 100;

const clonePoint = (p: PathPoint): PathPoint => ({ ...p });
const cloneLayer = (l: CrosshairLayer): CrosshairLayer => ({
  ...l, points: (l.points ?? []).map(clonePoint),
});
const cloneDesignDeep = (d: CrosshairDesign): CrosshairDesign => ({
  id: d.id, name: d.name, layers: d.layers.map(cloneLayer),
});

/** Capas de configuraciones anteriores a 0.6.0 no traen los campos
 *  nuevos; se normalizan al leer (y quedan escritos al primer cambio). */
const normLayer = (l: CrosshairLayer): CrosshairLayer => ({
  ...l,
  locked: l.locked ?? false,
  closed: l.closed ?? false,
  filled: l.filled ?? true,
  points: (l.points ?? []).map(clonePoint),
});

function pathD(points: PathPoint[], closed: boolean): string {
  if (points.length === 0) return "";
  const f = (v: number) => r2(v);
  let d = `M ${f(points[0].x)} ${f(points[0].y)}`;
  const seg = (a: PathPoint, b: PathPoint) => {
    d += ` C ${f(a.outX)} ${f(a.outY)}, ${f(b.inX)} ${f(b.inY)}, ${f(b.x)} ${f(b.y)}`;
  };
  for (let i = 1; i < points.length; i += 1) seg(points[i - 1], points[i]);
  if (closed && points.length > 1) {
    seg(points[points.length - 1], points[0]);
    d += " Z";
  }
  return d;
}

function arcPath(l: CrosshairLayer): string {
  const rx = l.width / 2;
  const ry = l.height / 2;
  const start = ((-90 + l.gap / 2) * Math.PI) / 180;
  const end = ((-90 + 360 - l.gap / 2) * Math.PI) / 180;
  const p = (a: number) => `${(rx * Math.cos(a)).toFixed(2)} ${(ry * Math.sin(a)).toFixed(2)}`;
  const large = 360 - l.gap > 180 ? 1 : 0;
  return `M ${p(start)} A ${rx} ${ry} 0 ${large} 1 ${p(end)}`;
}

function LayerShape({ l }: { l: CrosshairLayer }) {
  const ow = l.outlineWidth;
  const filled = {
    fill: l.color,
    stroke: ow > 0 ? l.outlineColor : "none",
    strokeWidth: ow,
  };
  const stroked = (width: number, color: string) => ({
    fill: "none", stroke: color, strokeWidth: width,
    strokeLinecap: "square" as const, strokeLinejoin: "miter" as const,
  });
  switch (l.kind) {
    case "path":
      return <path d={pathD(l.points ?? [], l.closed)}
        fill={l.filled ? l.color : "none"}
        stroke={l.thickness > 0 ? l.outlineColor : "none"}
        strokeWidth={l.thickness}
        strokeLinecap="round" strokeLinejoin="round" />;
    case "line":
      return <rect x={l.gap} y={-l.thickness / 2} width={l.width}
        height={l.thickness} {...filled} />;
    case "rect":
      return <rect x={-l.width / 2} y={-l.height / 2} width={l.width}
        height={l.height} {...filled} />;
    case "triangle":
      return <polygon points={`0,${-l.height / 2} ${l.width / 2},${l.height / 2} ${-l.width / 2},${l.height / 2}`}
        {...filled} />;
    case "dot":
      return <ellipse cx={0} cy={0} rx={l.width / 2} ry={l.height / 2} {...filled} />;
    case "tshape": {
      const t = Math.min(l.thickness, l.width, l.height);
      const w = l.width / 2;
      const h = l.height / 2;
      return <path d={`M ${-w} ${-h} H ${w} V ${-h + t} H ${t / 2} V ${h} H ${-t / 2} V ${-h + t} H ${-w} Z`}
        {...filled} />;
    }
    case "chevron": {
      const pts = `${-l.width / 2},${l.height / 2} 0,${-l.height / 2} ${l.width / 2},${l.height / 2}`;
      return <>
        {ow > 0 ? <polyline points={pts} {...stroked(l.thickness + 2 * ow, l.outlineColor)} /> : null}
        <polyline points={pts} {...stroked(l.thickness, l.color)} />
      </>;
    }
    case "circle":
      return <>
        {ow > 0 ? <ellipse rx={l.width / 2} ry={l.height / 2}
          {...stroked(l.thickness + 2 * ow, l.outlineColor)} /> : null}
        <ellipse rx={l.width / 2} ry={l.height / 2} {...stroked(l.thickness, l.color)} />
      </>;
    case "arc":
      return <>
        {ow > 0 ? <path d={arcPath(l)} {...stroked(l.thickness + 2 * ow, l.outlineColor)} /> : null}
        <path d={arcPath(l)} {...stroked(l.thickness, l.color)} />
      </>;
    case "text":
      return <text x={0} y={0} textAnchor="middle" dominantBaseline="central"
        fontSize={l.fontSize} fill={l.color}
        stroke={ow > 0 ? l.outlineColor : "none"} strokeWidth={ow}
        style={{ paintOrder: "stroke" }}>{l.text}</text>;
    case "image":
      return <>
        {l.assetData
          ? <image href={l.assetData} x={-l.width / 2} y={-l.height / 2}
              width={l.width} height={l.height} preserveAspectRatio="xMidYMid meet" />
          : <rect x={-l.width / 2} y={-l.height / 2} width={l.width} height={l.height}
              fill="none" stroke={l.color} strokeDasharray="4 3" />}
        {ow > 0 ? <rect x={-l.width / 2} y={-l.height / 2} width={l.width}
          height={l.height} fill="none" stroke={l.outlineColor} strokeWidth={ow} /> : null}
      </>;
    default:
      return null;
  }
}

/** Zona de clic generosa para formas de trazo fino (solo editor). */
function HitShape({ l, zoom }: { l: CrosshairLayer; zoom: number }) {
  const fat = Math.max(l.thickness, 10 / (zoom * Math.max(l.scale, 0.1)));
  const common = {
    fill: "transparent", stroke: "transparent",
    pointerEvents: "all" as const,
  };
  switch (l.kind) {
    case "path":
      return <path d={pathD(l.points ?? [], l.closed)}
        {...common} fill={l.filled ? "transparent" : "none"}
        strokeWidth={fat} strokeLinecap="round" strokeLinejoin="round" />;
    case "line":
      return <rect x={l.gap} y={-fat / 2} width={Math.max(l.width, 2)}
        height={fat} {...common} stroke="none" />;
    case "chevron":
      return <polyline
        points={`${-l.width / 2},${l.height / 2} 0,${-l.height / 2} ${l.width / 2},${l.height / 2}`}
        {...common} fill="none" strokeWidth={fat} />;
    case "circle":
      return <ellipse rx={l.width / 2} ry={l.height / 2}
        {...common} fill="none" strokeWidth={fat} />;
    case "arc":
      return <path d={arcPath(l)} {...common} fill="none" strokeWidth={fat} />;
    case "image":
      return <rect x={-l.width / 2} y={-l.height / 2}
        width={Math.max(l.width, 2)} height={Math.max(l.height, 2)}
        {...common} stroke="none" />;
    case "text": {
      const w = Math.max(12, (l.text.length || 1) * l.fontSize * 0.62);
      return <rect x={-w / 2} y={-l.fontSize * 0.6} width={w}
        height={l.fontSize * 1.2} {...common} stroke="none" />;
    }
    default:
      return null;
  }
}

export function CrosshairPreview({ design, bg, zoom, selectedId }: {
  design: CrosshairDesign;
  bg: Bg;
  zoom: number;
  selectedId: string | null;
}) {
  const half = 90 / zoom;
  return (
    <svg className={`crosshair-preview crosshair-bg-${bg}`}
      viewBox={`${-half} ${-half} ${half * 2} ${half * 2}`}
      role="img" aria-label={design.name}>
      <line x1={-half} y1={0} x2={half} y2={0} className="crosshair-guide" />
      <line x1={0} y1={-half} x2={0} y2={half} className="crosshair-guide" />
      {design.layers.filter((l) => l.visible).map((raw) => {
        const l = normLayer(raw);
        const b = layerBounds(l);
        return (
          <g key={l.id} opacity={l.opacity}
            transform={`translate(${l.x} ${l.y}) rotate(${l.rotation}) scale(${l.scale})`}
            style={l.glow > 0
              ? { filter: `drop-shadow(0 0 ${l.glow}px ${l.color})` }
              : undefined}>
            <LayerShape l={l} />
            {l.id === selectedId ? (
              <rect x={b.minX - 4} y={b.minY - 4}
                width={Math.max(b.maxX - b.minX, 1) + 8}
                height={Math.max(b.maxY - b.minY, 1) + 8}
                className="crosshair-selected-ring" />
            ) : null}
          </g>
        );
      })}
    </svg>
  );
}

// --- Iconos SVG simples (sin emoji) --------------------------------------

function ToolIcon({ tool }: { tool: Tool }) {
  const common = {
    viewBox: "0 0 24 24", width: 20, height: 20, fill: "none",
    stroke: "currentColor", strokeWidth: 1.7,
    strokeLinecap: "round" as const, strokeLinejoin: "round" as const,
    "aria-hidden": true,
  };
  switch (tool) {
    case "select":
      return <svg {...common}><path d="M6 3.5 18.5 12l-7 1.6L8.6 20.5Z"
        fill="currentColor" stroke="none" /></svg>;
    case "direct":
      return <svg {...common}><path d="M7 4.5 17.5 11.5l-6 .8-2.2 5.7Z" />
        <rect x="4.6" y="2.6" width="4" height="4" /></svg>;
    case "pen":
      return <svg {...common}><path d="M12 3l4.8 8.6L12 21l-4.8-9.4Z" />
        <circle cx="12" cy="11.6" r="1.6" /><path d="M12 13.2V21" /></svg>;
    case "line":
      return <svg {...common}><path d="M5.5 18.5 18.5 5.5" />
        <circle cx="5.5" cy="18.5" r="1.8" /><circle cx="18.5" cy="5.5" r="1.8" /></svg>;
    case "rect":
      return <svg {...common}><rect x="4" y="6" width="16" height="12" /></svg>;
    case "ellipse":
      return <svg {...common}><ellipse cx="12" cy="12" rx="9" ry="6.5" /></svg>;
    case "polygon":
      return <svg {...common}><polygon
        points="12,3.5 20,9.3 17,18.5 7,18.5 4,9.3" /></svg>;
    case "text":
      return <svg {...common}><path d="M5 5h14M12 5v14M8.8 19h6.4" /></svg>;
  }
}

type IconName =
  | "eye" | "eyeOff" | "lock" | "unlock" | "up" | "down" | "copy"
  | "trash" | "undo" | "redo" | "alignH" | "alignV" | "front" | "back"
  | "magnet";

function Icon({ name }: { name: IconName }) {
  const common = {
    viewBox: "0 0 24 24", width: 16, height: 16, fill: "none",
    stroke: "currentColor", strokeWidth: 1.8,
    strokeLinecap: "round" as const, strokeLinejoin: "round" as const,
    "aria-hidden": true,
  };
  switch (name) {
    case "eye":
      return <svg {...common}><path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12Z" />
        <circle cx="12" cy="12" r="3" /></svg>;
    case "eyeOff":
      return <svg {...common}><path d="M4 4l16 16M9.9 6.2A9.4 9.4 0 0 1 12 6c6 0 9.5 6 9.5 6a17 17 0 0 1-3 3.4M6.1 8A16.6 16.6 0 0 0 2.5 12S6 18 12 18c1.2 0 2.3-.2 3.3-.6" /></svg>;
    case "lock":
      return <svg {...common}><rect x="5" y="11" width="14" height="9" rx="2" />
        <path d="M8 11V8a4 4 0 0 1 8 0v3" /></svg>;
    case "unlock":
      return <svg {...common}><rect x="5" y="11" width="14" height="9" rx="2" />
        <path d="M8 11V8a4 4 0 0 1 7.8-1.3" /></svg>;
    case "up":
      return <svg {...common}><path d="m6 14.5 6-6 6 6" /></svg>;
    case "down":
      return <svg {...common}><path d="m6 9.5 6 6 6-6" /></svg>;
    case "copy":
      return <svg {...common}><rect x="9" y="9" width="11" height="11" rx="2" />
        <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" /></svg>;
    case "trash":
      return <svg {...common}><path d="M4 7h16M9.5 7V4.5h5V7M6.5 7l1 13h9l1-13M10 11v5M14 11v5" /></svg>;
    case "undo":
      return <svg {...common}><path d="M8.5 5.5 4.5 9.5l4 4M4.5 9.5H14a5.5 5.5 0 0 1 0 11h-3" /></svg>;
    case "redo":
      return <svg {...common}><path d="m15.5 5.5 4 4-4 4M19.5 9.5H10a5.5 5.5 0 0 0 0 11h3" /></svg>;
    case "alignH":
      return <svg {...common}><path d="M12 3v18M6.5 8h11v8h-11z" /></svg>;
    case "alignV":
      return <svg {...common}><path d="M3 12h18M8 6.5h8v11H8z" /></svg>;
    case "front":
      return <svg {...common}><rect x="9" y="4" width="11" height="11" rx="1.5" />
        <path d="M5 15v4a1.5 1.5 0 0 0 1.5 1.5H15" /></svg>;
    case "back":
      return <svg {...common}><rect x="4" y="9" width="11" height="11" rx="1.5" />
        <path d="M19 9V5.5A1.5 1.5 0 0 0 17.5 4H9" /></svg>;
    case "magnet":
      return <svg {...common}><path d="M6 4v8a6 6 0 0 0 12 0V4M6 4h4.5v5H6zM13.5 4H18v5h-4.5z" /></svg>;
  }
}

/** Campo numérico de propiedades (escribir el valor exacto). */
function NumField({ label, value, min, max, step = 1, unit = "px", onChange }: {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  unit?: string;
  onChange: (v: number) => void;
}) {
  const [text, setText] = useState<string | null>(null);
  const shown = text ?? String(step < 1 ? r2(value) : Math.round(value));
  return (
    <label className="crosshair-field">
      <span>{label}</span>
      <span className="crosshair-num">
        <input type="number" aria-label={label} value={shown}
          min={min} max={max} step={step}
          onFocus={() => setText(shown)}
          onBlur={() => setText(null)}
          onChange={(e) => {
            setText(e.target.value);
            const v = Number(e.target.value);
            if (Number.isFinite(v) && e.target.value.trim() !== "") {
              onChange(clamp(v, min, max));
            }
          }} />
        <span aria-hidden="true">{unit}</span>
      </span>
    </label>
  );
}

// --- Geometría mundo <-> capa ---------------------------------------------

const rotatePt = (p: Pt, deg: number): Pt => {
  const a = (deg * Math.PI) / 180;
  const c = Math.cos(a);
  const s = Math.sin(a);
  return { x: p.x * c - p.y * s, y: p.x * s + p.y * c };
};

const localToWorld = (l: CrosshairLayer, p: Pt): Pt => {
  const r = rotatePt({ x: p.x * l.scale, y: p.y * l.scale }, l.rotation);
  return { x: l.x + r.x, y: l.y + r.y };
};

const worldToLocal = (l: CrosshairLayer, p: Pt): Pt => {
  const r = rotatePt({ x: p.x - l.x, y: p.y - l.y }, -l.rotation);
  const s = Math.max(l.scale, 0.0001);
  return { x: r.x / s, y: r.y / s };
};

/** Delta mundo -> delta en coordenadas locales de la capa. */
const worldDeltaToLocal = (l: CrosshairLayer, d: Pt): Pt => {
  const r = rotatePt(d, -l.rotation);
  const s = Math.max(l.scale, 0.0001);
  return { x: r.x / s, y: r.y / s };
};

interface Bounds { minX: number; minY: number; maxX: number; maxY: number }

const safeBounds = (l: CrosshairLayer): Bounds => {
  const b = layerBounds(l);
  return {
    minX: b.minX, minY: b.minY,
    maxX: Math.max(b.maxX, b.minX + 0.5),
    maxY: Math.max(b.maxY, b.minY + 0.5),
  };
};

/** Caja envolvente en mundo (con rotación y escala) de una capa. */
function worldAabb(l: CrosshairLayer): Bounds {
  const b = safeBounds(l);
  const corners = [
    { x: b.minX, y: b.minY }, { x: b.maxX, y: b.minY },
    { x: b.maxX, y: b.maxY }, { x: b.minX, y: b.maxY },
  ].map((p) => localToWorld(l, p));
  return {
    minX: Math.min(...corners.map((p) => p.x)),
    minY: Math.min(...corners.map((p) => p.y)),
    maxX: Math.max(...corners.map((p) => p.x)),
    maxY: Math.max(...corners.map((p) => p.y)),
  };
}

// --- Editor ---------------------------------------------------------------

type Gesture =
  | { type: "pan"; startX: number; startY: number; pan: Pt }
  | {
      type: "move" | "scale" | "rotate" | "node" | "handle";
      id: string;
      orig: CrosshairLayer;
      startDesign: CrosshairDesign;
      pushed: boolean;
      startWorld: Pt;
      u: number;
      v: number;
      startAngle: number;
      index: number;
      which: "in" | "out";
    }
  | { type: "shape"; tool: ShapeTool; start: Pt }
  | { type: "pen"; index: number };

interface PenDraft { points: PathPoint[]; hover: Pt | null }
interface ShapeDraft { tool: ShapeTool; start: Pt; current: Pt }

const TOOLS: { tool: Tool; key: string; es: string; en: string }[] = [
  { tool: "select", key: "V", es: "Selección", en: "Selection" },
  { tool: "direct", key: "A", es: "Selección directa (nodos)", en: "Direct selection (nodes)" },
  { tool: "pen", key: "P", es: "Pluma", en: "Pen" },
  { tool: "line", key: "L", es: "Línea", en: "Line" },
  { tool: "rect", key: "M", es: "Rectángulo", en: "Rectangle" },
  { tool: "ellipse", key: "E", es: "Elipse", en: "Ellipse" },
  { tool: "polygon", key: "G", es: "Polígono / estrella", en: "Polygon / star" },
  { tool: "text", key: "T", es: "Texto", en: "Text" },
];

export default function CrosshairEditor({ es, crosshair, onChange }: {
  es: boolean;
  crosshair: CrosshairConfig;
  onChange: (patch: Partial<CrosshairConfig>) => void;
}) {
  const L = (esText: string, enText: string) => (es ? esText : enText);
  const rawDesign = ensureDesign(crosshair);
  const design: CrosshairDesign = useMemo(
    () => ({ ...rawDesign, layers: rawDesign.layers.map(normLayer) }),
    [rawDesign],
  );
  const userPresets = crosshair.presets ?? [];
  const builtins = useMemo(() => builtinPresets(), []);
  const allPresets = [...builtins, ...userPresets];
  const animation = { ...DEFAULT_ANIMATION, ...crosshair.animation };
  const perGame = crosshair.perGame ?? [];

  const [tool, setToolState] = useState<Tool>("select");
  const [bg, setBg] = useState<Bg>("dark");
  const [zoom, setZoom] = useState(2);
  const [pan, setPan] = useState<Pt>({ x: 0, y: 0 });
  const [size, setSize] = useState({ w: 560, h: 460 });
  const [snapOn, setSnapOn] = useState(true);
  const [spaceDown, setSpaceDown] = useState(false);
  const [guides, setGuides] = useState<{ x: number | null; y: number | null }>(
    { x: null, y: null });
  const [polySides, setPolySides] = useState(5);
  const [polyStar, setPolyStar] = useState(false);
  const [penDraft, setPenDraft] = useState<PenDraft | null>(null);
  const [shapeDraft, setShapeDraft] = useState<ShapeDraft | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(() => {
    const d = ensureDesign(crosshair);
    return d.layers[d.layers.length - 1]?.id ?? null;
  });
  const [selectedNode, setSelectedNode] = useState<number | null>(null);
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [past, setPast] = useState<CrosshairDesign[]>([]);
  const [future, setFuture] = useState<CrosshairDesign[]>([]);
  const [presetSel, setPresetSel] = useState(crosshair.activePresetId || "builtin-clasica");
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [ioText, setIoText] = useState("");
  const [radial, setRadial] = useState({ arms: 4, gap: 4, length: 10, thickness: 2 });
  const [gameExe, setGameExe] = useState("");
  const [gamePreset, setGamePreset] = useState("builtin-clasica");
  const importRef = useRef<HTMLInputElement>(null);
  const imageRef = useRef<HTMLInputElement>(null);
  const textRef = useRef<HTMLInputElement>(null);
  const canvasWrapRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const gestureRef = useRef<Gesture | null>(null);
  const viewRef = useRef({ zoom, pan });
  viewRef.current = { zoom, pan };
  const lastHistRef = useRef<{ key: string; at: number }>({ key: "", at: 0 });
  const fittedRef = useRef(false);
  const renameCancelRef = useRef(false);

  const selected = design.layers.find((l) => l.id === selectedId) ?? null;
  const currentColor = selected?.color ?? "#00FF66";
  const currentOutline = selected?.outlineColor ?? "#000000";

  // Tamaño real del lienzo (reglas y viewBox en px de pantalla).
  useEffect(() => {
    const el = canvasWrapRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      const r = entries[0].contentRect;
      if (r.width > 0 && r.height > 0) {
        setSize({ w: r.width, h: r.height });
        if (!fittedRef.current) {
          fittedRef.current = true;
          setZoom(clamp(Math.min(r.width, r.height) / (ART * 2 + 24), 1, 16));
          setPan({ x: 0, y: 0 });
        }
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Rueda: zoom hacia el cursor (listener no pasivo para no desplazar).
  useEffect(() => {
    const el = canvasWrapRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const rect = el.getBoundingClientRect();
      const o = {
        x: e.clientX - rect.left - rect.width / 2,
        y: e.clientY - rect.top - rect.height / 2,
      };
      const { zoom: z, pan: p } = viewRef.current;
      const world = { x: (o.x - p.x) / z, y: (o.y - p.y) / z };
      const nz = clamp(z * Math.exp(-e.deltaY * 0.0015), 1, 16);
      setZoom(nz);
      setPan({ x: o.x - world.x * nz, y: o.y - world.y * nz });
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  useEffect(() => {
    const reset = () => setSpaceDown(false);
    window.addEventListener("blur", reset);
    return () => window.removeEventListener("blur", reset);
  }, []);

  // --- Historial de sesión -------------------------------------------------
  const pushHistory = (snapshot: CrosshairDesign, coalesceKey?: string) => {
    const now = Date.now();
    if (coalesceKey && lastHistRef.current.key === coalesceKey
      && now - lastHistRef.current.at < 900) {
      lastHistRef.current.at = now;
      return;
    }
    lastHistRef.current = { key: coalesceKey ?? "", at: now };
    setPast((p) => [...p.slice(-59), cloneDesignDeep(snapshot)]);
    setFuture([]);
  };

  const setDesignRaw = (next: CrosshairDesign, extra: Partial<CrosshairConfig> = {}) => {
    setError(null);
    onChange({ design: next, ...extra });
  };
  const commitDesign = (
    next: CrosshairDesign,
    extra: Partial<CrosshairConfig> = {},
    coalesceKey?: string,
  ) => {
    pushHistory(design, coalesceKey);
    setDesignRaw(next, extra);
  };
  const setLayers = (layers: CrosshairLayer[], coalesceKey?: string) =>
    commitDesign({ ...design, layers }, {}, coalesceKey);
  const updateLayer = (
    id: string, patch: Partial<CrosshairLayer>, coalesce = true,
  ) => setLayers(
    design.layers.map((l) => (l.id === id ? { ...l, ...patch } : l)),
    coalesce ? `layer:${id}:${Object.keys(patch).join(",")}` : undefined,
  );

  const undo = () => {
    if (past.length === 0) return;
    const target = past[past.length - 1];
    setPast(past.slice(0, -1));
    setFuture((f) => [cloneDesignDeep(design), ...f].slice(0, 60));
    lastHistRef.current = { key: "", at: 0 };
    setDesignRaw(cloneDesignDeep(target));
    if (!target.layers.some((l) => l.id === selectedId)) {
      setSelectedId(target.layers[target.layers.length - 1]?.id ?? null);
      setSelectedNode(null);
    }
  };
  const redo = () => {
    if (future.length === 0) return;
    const target = future[0];
    setFuture(future.slice(1));
    setPast((p) => [...p.slice(-59), cloneDesignDeep(design)]);
    lastHistRef.current = { key: "", at: 0 };
    setDesignRaw(cloneDesignDeep(target));
    if (!target.layers.some((l) => l.id === selectedId)) {
      setSelectedId(target.layers[target.layers.length - 1]?.id ?? null);
      setSelectedNode(null);
    }
  };

  const roomFor = (n: number) => {
    if (design.layers.length + n > MAX_LAYERS) {
      setError(L(`Máximo ${MAX_LAYERS} capas por diseño.`,
        `At most ${MAX_LAYERS} layers per design.`));
      return false;
    }
    return true;
  };

  const kindName = (kind: LayerKind) => {
    const n = design.layers.filter((l) => l.kind === kind).length + 1;
    return `${es ? KIND_LABEL[kind][0] : KIND_LABEL[kind][1]} ${n}`;
  };

  const addLayer = (kind: LayerKind) => {
    if (!roomFor(1)) return;
    const layer = normLayer(makeLayer(kind, {
      name: kindName(kind), color: currentColor,
    }));
    setLayers([...design.layers, layer]);
    setSelectedId(layer.id);
    setSelectedNode(null);
  };

  const addRadial = () => {
    if (!roomFor(radial.arms)) return;
    const layers = radialLayers({
      ...radial,
      color: currentColor,
      opacity: selected?.opacity ?? 1,
      namePrefix: L("Brazo", "Arm"),
    }).map(normLayer);
    setLayers([...design.layers, ...layers]);
    setSelectedId(layers[0].id);
    setSelectedNode(null);
  };

  const moveLayer = (id: string, dir: 1 | -1) => {
    const i = design.layers.findIndex((l) => l.id === id);
    const j = i + dir;
    if (i < 0 || j < 0 || j >= design.layers.length) return;
    const layers = [...design.layers];
    [layers[i], layers[j]] = [layers[j], layers[i]];
    setLayers(layers);
  };

  const reorderLayer = (id: string, toFront: boolean) => {
    const layer = design.layers.find((l) => l.id === id);
    if (!layer) return;
    const rest = design.layers.filter((l) => l.id !== id);
    setLayers(toFront ? [...rest, layer] : [layer, ...rest]);
  };

  const duplicateLayer = (l: CrosshairLayer) => {
    if (!roomFor(1)) return;
    const copy = cloneLayer(l);
    copy.id = makeId("layer");
    copy.name = `${l.name} ${L("copia", "copy")}`;
    copy.locked = false;
    copy.x = clamp(r2(l.x + 8), -512, 512);
    copy.y = clamp(r2(l.y + 8), -512, 512);
    const i = design.layers.findIndex((x) => x.id === l.id);
    const layers = [...design.layers];
    layers.splice(i + 1, 0, copy);
    setLayers(layers);
    setSelectedId(copy.id);
    setSelectedNode(null);
  };

  const deleteLayer = (l: CrosshairLayer) => {
    if (design.layers.length <= 1 || l.locked) return;
    const layers = design.layers.filter((x) => x.id !== l.id);
    setLayers(layers);
    if (selectedId === l.id) {
      setSelectedId(layers[layers.length - 1]?.id ?? null);
      setSelectedNode(null);
    }
  };

  const alignCenter = (axis: "x" | "y") => {
    if (!selected || selected.locked) return;
    const a = worldAabb(selected);
    const c = axis === "x" ? (a.minX + a.maxX) / 2 : (a.minY + a.maxY) / 2;
    updateLayer(selected.id,
      axis === "x" ? { x: r2(selected.x - c) } : { y: r2(selected.y - c) },
      false);
  };

  // --- Presets / importar / exportar ---------------------------------------
  const applyPreset = (preset: CrosshairDesign) => {
    const next = cloneDesignDeep({
      ...preset, layers: preset.layers.map(normLayer),
    });
    commitDesign(next, { activePresetId: preset.id });
    setSelectedId(next.layers[next.layers.length - 1]?.id ?? null);
    setSelectedNode(null);
    setNotice(L(`Preset «${preset.name}» aplicado. Editarlo no toca el preset guardado.`,
      `Preset "${preset.name}" applied. Editing it does not touch the saved preset.`));
  };

  const saveAsPreset = () => {
    const preset: CrosshairDesign = {
      ...cloneDesignDeep(design), id: makeId("preset"),
    };
    onChange({
      design, presets: [...userPresets, preset], activePresetId: preset.id,
    });
    setPresetSel(preset.id);
    setNotice(L(`Guardado como preset «${preset.name}».`,
      `Saved as preset "${preset.name}".`));
  };

  const duplicatePreset = (preset: CrosshairDesign) => {
    const copy: CrosshairDesign = {
      ...cloneDesignDeep({ ...preset, layers: preset.layers.map(normLayer) }),
      id: makeId("preset"),
      name: `${preset.name} ${L("copia", "copy")}`,
    };
    onChange({ presets: [...userPresets, copy] });
    setPresetSel(copy.id);
  };

  const deletePreset = (preset: CrosshairDesign) => {
    onChange({
      presets: userPresets.filter((p) => p.id !== preset.id),
      perGame: perGame.filter((g) => g.presetId !== preset.id),
      activePresetId: crosshair.activePresetId === preset.id
        ? "" : crosshair.activePresetId,
    });
    setPresetSel("builtin-clasica");
  };

  const download = (text: string, ext: string, type: string) => {
    const url = URL.createObjectURL(new Blob([text], { type }));
    const a = document.createElement("a");
    a.href = url;
    a.download = `${design.name.replace(/[^\w-]+/g, "-") || "mira"}.${ext}`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const exportJson = () => {
    const text = serializeExport(design);
    setIoText(text);
    download(text, "json", "application/json");
    setNotice(L("JSON exportado (también queda en el cuadro de abajo para copiar).",
      "JSON exported (it is also in the box below to copy)."));
  };

  const exportSvg = () => {
    const text = exportDesignSvg(design);
    setIoText(text);
    download(text, "svg", "image/svg+xml");
    setNotice(L("SVG exportado (también queda en el cuadro de abajo para copiar).",
      "SVG exported (it is also in the box below to copy)."));
  };

  const importText = (text: string) => {
    const isSvg = text.trimStart().startsWith("<");
    const result = isSvg ? parseSvgImport(text) : parseImport(text);
    if (!result.ok || !result.design) {
      setError(`${L("Importación rechazada", "Import rejected")}: ${result.errors.join("; ")}`);
      return;
    }
    const imported: CrosshairDesign = {
      ...result.design, layers: result.design.layers.map(normLayer),
    };
    const collides = imported.id.startsWith("builtin-")
      || allPresets.some((p) => p.id === imported.id);
    commitDesign(
      collides ? { ...imported, id: makeId("design") } : imported,
      { activePresetId: "" },
    );
    setSelectedId(imported.layers[imported.layers.length - 1]?.id ?? null);
    setSelectedNode(null);
    setNotice(L(`Diseño «${imported.name}» importado (${imported.layers.length} capas).`,
      `Design "${imported.name}" imported (${imported.layers.length} layers).`));
  };

  const onImageFile = (file: File) => {
    if (!selected) return;
    if (file.type !== "image/png" && file.type !== "image/gif") {
      setError(L("Solo se aceptan imágenes PNG o GIF.", "Only PNG or GIF images are accepted."));
      return;
    }
    if (file.size > MAX_ASSET_BYTES) {
      setError(L(`La imagen pasa de 2 MB (${(file.size / 1048576).toFixed(1)} MB).`,
        `The image is over 2 MB (${(file.size / 1048576).toFixed(1)} MB).`));
      return;
    }
    const targetId = selected.id;
    const reader = new FileReader();
    reader.onload = () => {
      updateLayer(targetId, {
        assetData: String(reader.result ?? ""), assetName: file.name,
      }, false);
      setNotice(file.type === "image/gif"
        ? L("GIF cargado: según el render del overlay puede verse estático (primer fotograma) y pesa en la configuración; PNG es lo recomendado.",
            "GIF loaded: depending on the overlay renderer it may show static (first frame) and it bloats the config; PNG is recommended.")
        : L(`Imagen «${file.name}» cargada en la capa.`, `Image "${file.name}" loaded into the layer.`));
    };
    reader.onerror = () => setError(L("No se pudo leer la imagen.", "Could not read the image."));
    reader.readAsDataURL(file);
  };

  // --- Lienzo: coordenadas, snap, zoom --------------------------------------
  const viewMin: Pt = {
    x: -size.w / (2 * zoom) - pan.x / zoom,
    y: -size.h / (2 * zoom) - pan.y / zoom,
  };

  const eventWorld = (e: ReactPointerEvent): Pt => {
    const rect = svgRef.current?.getBoundingClientRect();
    if (!rect) return { x: 0, y: 0 };
    return {
      x: (e.clientX - rect.left - rect.width / 2 - pan.x) / zoom,
      y: (e.clientY - rect.top - rect.height / 2 - pan.y) / zoom,
    };
  };

  /** Snap de un punto a las guías de centro y bordes de la mesa. */
  const snapPoint = (p: Pt): { p: Pt; gx: number | null; gy: number | null } => {
    if (!snapOn) return { p, gx: null, gy: null };
    const thresh = 5 / zoom;
    let { x, y } = p;
    let gx: number | null = null;
    let gy: number | null = null;
    for (const t of SNAP_TARGETS) {
      if (Math.abs(x - t) <= thresh) { x = t; gx = t; }
      if (Math.abs(y - t) <= thresh) { y = t; gy = t; }
    }
    return { p: { x, y }, gx, gy };
  };

  const zoomBy = (factor: number) => {
    const nz = clamp(zoom * factor, 1, 16);
    setPan({ x: (pan.x * nz) / zoom, y: (pan.y * nz) / zoom });
    setZoom(nz);
  };
  const zoomFit = () => {
    setZoom(clamp(Math.min(size.w, size.h) / (ART * 2 + 24), 1, 16));
    setPan({ x: 0, y: 0 });
  };

  const setTool = (next: Tool) => {
    if (next !== tool) {
      setPenDraft(null);
      setShapeDraft(null);
      setGuides({ x: null, y: null });
      gestureRef.current = null;
    }
    setToolState(next);
  };

  // --- Creación de capas desde el lienzo ------------------------------------
  const insertLayer = (layer: CrosshairLayer) => {
    if (!roomFor(1)) return false;
    setLayers([...design.layers, layer]);
    setSelectedId(layer.id);
    setSelectedNode(null);
    return true;
  };

  /** Trazado desde puntos en mundo: se centra en su caja y x/y es el centro. */
  const pathLayerFromWorld = (
    points: PathPoint[], closed: boolean, filled: boolean,
    name: string, stroke: string, thickness: number,
  ): CrosshairLayer => {
    const b = pathBounds(points) ?? { minX: 0, minY: 0, maxX: 0, maxY: 0 };
    const cx = (b.minX + b.maxX) / 2;
    const cy = (b.minY + b.maxY) / 2;
    const local = points.map((p) => ({
      x: r2(p.x - cx), y: r2(p.y - cy),
      inX: r2(p.inX - cx), inY: r2(p.inY - cy),
      outX: r2(p.outX - cx), outY: r2(p.outY - cy),
    }));
    return normLayer(makeLayer("path", {
      name, x: clamp(r2(cx), -512, 512), y: clamp(r2(cy), -512, 512),
      width: 0, height: 0,
      points: local, closed, filled,
      color: currentColor, outlineColor: stroke, thickness,
      outlineWidth: 0,
    }));
  };

  const finishPen = (closed: boolean) => {
    if (!penDraft) return;
    const points = penDraft.points;
    setPenDraft(null);
    setGuides({ x: null, y: null });
    if (points.length < 2) return;
    const layer = pathLayerFromWorld(
      points, closed, closed, kindName("path"), currentColor, 2.5);
    if (insertLayer(layer)) setToolState("select");
  };

  const createShape = (draft: ShapeDraft) => {
    const { start, current } = draft;
    let minX = Math.min(start.x, current.x);
    let maxX = Math.max(start.x, current.x);
    let minY = Math.min(start.y, current.y);
    let maxY = Math.max(start.y, current.y);
    const tiny = maxX - minX < 2 && maxY - minY < 2;
    if (draft.tool === "line") {
      const a = tiny ? { x: start.x - 16, y: start.y } : start;
      const b = tiny ? { x: start.x + 16, y: start.y } : current;
      const layer = pathLayerFromWorld(
        [
          { x: a.x, y: a.y, inX: a.x, inY: a.y, outX: a.x, outY: a.y },
          { x: b.x, y: b.y, inX: b.x, inY: b.y, outX: b.x, outY: b.y },
        ],
        false, false, kindName("line"), currentColor, 2.5);
      if (insertLayer(layer)) setToolState("select");
      return;
    }
    if (tiny) {
      const w = draft.tool === "rect" ? 36 : 40;
      const h = draft.tool === "rect" ? 24 : 40;
      minX = start.x - w / 2; maxX = start.x + w / 2;
      minY = start.y - h / 2; maxY = start.y + h / 2;
    }
    const w = clamp(Math.max(maxX - minX, 1), 1, 512);
    const h = clamp(Math.max(maxY - minY, 1), 1, 512);
    const cx = clamp((minX + maxX) / 2, -512, 512);
    const cy = clamp((minY + maxY) / 2, -512, 512);
    let layer: CrosshairLayer;
    if (draft.tool === "rect") {
      layer = normLayer(makeLayer("rect", {
        name: kindName("rect"), x: r2(cx), y: r2(cy),
        width: r2(w), height: r2(h),
        color: currentColor, outlineColor: currentOutline,
        outlineWidth: selected?.outlineWidth ?? 1,
      }));
    } else if (draft.tool === "ellipse") {
      layer = normLayer(makeLayer("dot", {
        name: L("Elipse", "Ellipse") + ` ${design.layers.filter((l) => l.kind === "dot").length + 1}`,
        x: r2(cx), y: r2(cy), width: r2(w), height: r2(h),
        color: currentColor, outlineColor: currentOutline,
        outlineWidth: selected?.outlineWidth ?? 1,
      }));
    } else {
      layer = normLayer(makeLayer("path", {
        name: (polyStar ? L("Estrella", "Star") : L("Polígono", "Polygon"))
          + ` ${design.layers.filter((l) => l.kind === "path").length + 1}`,
        x: r2(cx), y: r2(cy), width: 0, height: 0,
        points: polygonPoints(polySides, w / 2, h / 2, polyStar ? 0.5 : 1),
        closed: true, filled: true,
        color: currentColor, outlineColor: currentOutline,
        thickness: 1, outlineWidth: 0,
      }));
    }
    if (insertLayer(layer)) setToolState("select");
  };

  const createTextAt = (p: Pt) => {
    const layer = normLayer(makeLayer("text", {
      name: kindName("text"),
      x: clamp(r2(p.x), -512, 512), y: clamp(r2(p.y), -512, 512),
      text: L("Texto", "Text"), color: currentColor, outlineWidth: 0,
    }));
    if (!insertLayer(layer)) return;
    setToolState("select");
    window.setTimeout(() => {
      textRef.current?.focus();
      textRef.current?.select();
    }, 60);
  };

  // --- Gestos ----------------------------------------------------------------
  /** Confirma un cambio de gesto en vivo; un paso de historial por gesto. */
  const gesturePatch = (
    g: Extract<Gesture, { type: "move" | "scale" | "rotate" | "node" | "handle" }>,
    patch: Partial<CrosshairLayer>,
  ) => {
    if (!g.pushed) {
      g.pushed = true;
      pushHistory(g.startDesign);
    }
    setDesignRaw({
      ...design,
      layers: design.layers.map((l) => (l.id === g.id ? { ...l, ...patch } : l)),
    });
  };

  const scalePatch = (
    orig: CrosshairLayer, u: number, v: number, pointer: Pt, shift: boolean,
  ): Partial<CrosshairLayer> => {
    const b = safeBounds(orig);
    const bw = b.maxX - b.minX;
    const bh = b.maxY - b.minY;
    const p = worldToLocal(orig, pointer);
    let minX = b.minX; let maxX = b.maxX;
    let minY = b.minY; let maxY = b.maxY;
    if (u === 0) minX = Math.min(p.x, b.maxX - 1);
    if (u === 1) maxX = Math.max(p.x, b.minX + 1);
    if (v === 0) minY = Math.min(p.y, b.maxY - 1);
    if (v === 1) maxY = Math.max(p.y, b.minY + 1);
    let fx = u === 0.5 ? 1 : (maxX - minX) / bw;
    let fy = v === 0.5 ? 1 : (maxY - minY) / bh;
    if (shift && u !== 0.5 && v !== 0.5) {
      const f = Math.abs(fx - 1) > Math.abs(fy - 1) ? fx : fy;
      fx = f; fy = f;
    }
    fx = clamp(fx, 0.02, 40);
    fy = clamp(fy, 0.02, 40);
    const anchorFrac = { x: 1 - u, y: 1 - v };
    const anchorOld = {
      x: b.minX + anchorFrac.x * bw, y: b.minY + anchorFrac.y * bh,
    };
    let patch: Partial<CrosshairLayer>;
    let candidate: CrosshairLayer;
    if (orig.kind === "path") {
      const c512 = (v: number) => clamp(r2(v), -512, 512);
      const points = orig.points.map((pt) => ({
        x: c512(anchorOld.x + (pt.x - anchorOld.x) * fx),
        y: c512(anchorOld.y + (pt.y - anchorOld.y) * fy),
        inX: c512(anchorOld.x + (pt.inX - anchorOld.x) * fx),
        inY: c512(anchorOld.y + (pt.inY - anchorOld.y) * fy),
        outX: c512(anchorOld.x + (pt.outX - anchorOld.x) * fx),
        outY: c512(anchorOld.y + (pt.outY - anchorOld.y) * fy),
      }));
      patch = { points };
      candidate = { ...orig, ...patch };
    } else if (orig.kind === "text" || orig.kind === "image") {
      const f = u !== 0.5 && v !== 0.5 ? Math.sqrt(fx * fy)
        : u !== 0.5 ? fx : fy;
      patch = { scale: r2(clamp(orig.scale * f, 0.1, 8)) };
      candidate = { ...orig, ...patch };
    } else if (orig.kind === "line") {
      const thickness = r2(clamp(orig.thickness * fy, 0.5, 64));
      patch = {
        width: r2(clamp(orig.width * fx, 0.5, 512)),
        thickness, height: thickness,
      };
      candidate = { ...orig, ...patch };
    } else if (orig.kind === "chevron" || orig.kind === "circle"
      || orig.kind === "arc") {
      patch = {
        width: r2(clamp(bw * fx - orig.thickness, 0.5, 512)),
        height: r2(clamp(bh * fy - orig.thickness, 0.5, 512)),
      };
      candidate = { ...orig, ...patch };
    } else {
      patch = {
        width: r2(clamp(orig.width * fx, 0.5, 512)),
        height: r2(clamp(orig.height * fy, 0.5, 512)),
      };
      candidate = { ...orig, ...patch };
    }
    // El ancla opuesta queda fija en mundo (también con rotación).
    const nb = safeBounds(candidate);
    const anchorNew = {
      x: nb.minX + anchorFrac.x * (nb.maxX - nb.minX),
      y: nb.minY + anchorFrac.y * (nb.maxY - nb.minY),
    };
    const anchorWorld = localToWorld(orig, anchorOld);
    const offset = rotatePt(
      { x: anchorNew.x * candidate.scale, y: anchorNew.y * candidate.scale },
      orig.rotation);
    return {
      ...patch,
      x: clamp(r2(anchorWorld.x - offset.x), -512, 512),
      y: clamp(r2(anchorWorld.y - offset.y), -512, 512),
    };
  };

  const onPointerDown = (e: ReactPointerEvent) => {
    canvasWrapRef.current?.focus({ preventScroll: true });
    if (e.button === 1 || (spaceDown && e.button === 0)) {
      e.preventDefault();
      gestureRef.current = {
        type: "pan", startX: e.clientX, startY: e.clientY, pan,
      };
      svgRef.current?.setPointerCapture(e.pointerId);
      return;
    }
    if (e.button !== 0) return;
    const world = eventWorld(e);
    svgRef.current?.setPointerCapture(e.pointerId);

    if (tool === "pen") {
      if (penDraft && penDraft.points.length >= 2) {
        const first = penDraft.points[0];
        if (Math.hypot(world.x - first.x, world.y - first.y) <= 8 / zoom) {
          finishPen(true);
          return;
        }
        if (e.detail === 2) {
          finishPen(false);
          return;
        }
      }
      if (penDraft && penDraft.points.length >= 128) {
        setNotice(L("Máximo 128 anclas por trazado: se termina aquí.",
          "At most 128 anchors per path: finishing here."));
        finishPen(false);
        return;
      }
      const snapped = snapPoint(world);
      setGuides({ x: snapped.gx, y: snapped.gy });
      const p = {
        x: clamp(snapped.p.x, -512, 512), y: clamp(snapped.p.y, -512, 512),
      };
      const point: PathPoint = {
        x: r2(p.x), y: r2(p.y), inX: r2(p.x), inY: r2(p.y),
        outX: r2(p.x), outY: r2(p.y),
      };
      const points = [...(penDraft?.points ?? []), point];
      setPenDraft({ points, hover: world });
      gestureRef.current = { type: "pen", index: points.length - 1 };
      return;
    }

    if (tool === "text") {
      createTextAt(snapPoint(world).p);
      return;
    }

    if (tool === "line" || tool === "rect" || tool === "ellipse" || tool === "polygon") {
      const snapped = snapPoint(world);
      setGuides({ x: snapped.gx, y: snapped.gy });
      gestureRef.current = { type: "shape", tool, start: snapped.p };
      setShapeDraft({ tool, start: snapped.p, current: snapped.p });
      return;
    }

    // Selección / selección directa
    const target = e.target as Element;
    const base = {
      orig: selected as CrosshairLayer,
      startDesign: design,
      pushed: false,
      startWorld: world,
      u: 0.5, v: 0.5, startAngle: 0, index: -1, which: "out" as const,
    };
    const handleEl = target.closest?.("[data-handle]");
    if (handleEl && selected && !selected.locked && tool === "select") {
      const raw = handleEl.getAttribute("data-handle") ?? "";
      if (raw === "rotate") {
        gestureRef.current = {
          ...base, type: "rotate", id: selected.id,
          startAngle: Math.atan2(world.y - selected.y, world.x - selected.x),
        };
      } else {
        const [u, v] = raw.split(",").map(Number);
        gestureRef.current = {
          ...base, type: "scale", id: selected.id, u, v,
        };
      }
      return;
    }
    const nodeHandleEl = target.closest?.("[data-node-handle]");
    if (nodeHandleEl && selected && !selected.locked && tool === "direct") {
      const [idx, which] = (nodeHandleEl.getAttribute("data-node-handle") ?? "0:out")
        .split(":");
      setSelectedNode(Number(idx));
      gestureRef.current = {
        ...base, type: "handle", id: selected.id,
        index: Number(idx), which: which === "in" ? "in" : "out",
      };
      return;
    }
    const nodeEl = target.closest?.("[data-node]");
    if (nodeEl && selected && !selected.locked && tool === "direct") {
      const index = Number(nodeEl.getAttribute("data-node"));
      setSelectedNode(index);
      gestureRef.current = {
        ...base, type: "node", id: selected.id, index,
      };
      return;
    }
    const layerEl = target.closest?.("[data-layer-id]");
    const layerId = layerEl?.getAttribute("data-layer-id");
    const layer = design.layers.find((l) => l.id === layerId);
    if (layer && !layer.locked) {
      setSelectedId(layer.id);
      setSelectedNode(null);
      gestureRef.current = {
        ...base, type: "move", id: layer.id, orig: layer,
      };
      return;
    }
    setSelectedId(null);
    setSelectedNode(null);
  };

  const onPointerMove = (e: ReactPointerEvent) => {
    const world = eventWorld(e);
    const g = gestureRef.current;

    if (tool === "pen" && penDraft && !g) {
      const snapped = snapPoint(world);
      setGuides({ x: snapped.gx, y: snapped.gy });
      setPenDraft({ ...penDraft, hover: snapped.p });
      return;
    }
    if (!g) return;

    if (g.type === "pan") {
      setPan({
        x: g.pan.x + (e.clientX - g.startX),
        y: g.pan.y + (e.clientY - g.startY),
      });
      return;
    }
    if (g.type === "pen") {
      if (!penDraft) return;
      const points = penDraft.points.map(clonePoint);
      const pt = points[g.index];
      if (!pt) return;
      if (Math.hypot(world.x - pt.x, world.y - pt.y) > 2 / zoom) {
        pt.outX = r2(world.x); pt.outY = r2(world.y);
        pt.inX = r2(2 * pt.x - world.x); pt.inY = r2(2 * pt.y - world.y);
      } else {
        pt.outX = pt.x; pt.outY = pt.y; pt.inX = pt.x; pt.inY = pt.y;
      }
      setPenDraft({ points, hover: world });
      return;
    }
    if (g.type === "shape") {
      const snapped = snapPoint(world);
      let current = snapped.p;
      if (e.shiftKey && g.tool === "line") {
        const dx = current.x - g.start.x;
        const dy = current.y - g.start.y;
        const len = Math.hypot(dx, dy);
        const ang = Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * (Math.PI / 4);
        current = {
          x: g.start.x + len * Math.cos(ang),
          y: g.start.y + len * Math.sin(ang),
        };
      } else if (e.shiftKey) {
        const dx = current.x - g.start.x;
        const dy = current.y - g.start.y;
        const side = Math.max(Math.abs(dx), Math.abs(dy));
        current = {
          x: g.start.x + Math.sign(dx || 1) * side,
          y: g.start.y + Math.sign(dy || 1) * side,
        };
      }
      setGuides({ x: snapped.gx, y: snapped.gy });
      setShapeDraft({ tool: g.tool, start: g.start, current });
      return;
    }

    const orig = g.orig;
    if (g.type === "move") {
      let nx = orig.x + (world.x - g.startWorld.x);
      let ny = orig.y + (world.y - g.startWorld.y);
      let gx: number | null = null;
      let gy: number | null = null;
      if (snapOn) {
        const thresh = 5 / zoom;
        const a = worldAabb({ ...orig, x: nx, y: ny });
        const edgesX = [a.minX, (a.minX + a.maxX) / 2, a.maxX];
        const edgesY = [a.minY, (a.minY + a.maxY) / 2, a.maxY];
        let bestX = thresh + 1;
        let bestY = thresh + 1;
        for (const t of SNAP_TARGETS) {
          for (const edge of edgesX) {
            const d = t - edge;
            if (Math.abs(d) <= thresh && Math.abs(d) < bestX) {
              bestX = Math.abs(d); nx += d; gx = t;
            }
          }
          for (const edge of edgesY) {
            const d = t - edge;
            if (Math.abs(d) <= thresh && Math.abs(d) < bestY) {
              bestY = Math.abs(d); ny += d; gy = t;
            }
          }
        }
      }
      setGuides({ x: gx, y: gy });
      if (nx !== orig.x || ny !== orig.y) {
        gesturePatch(g, {
          x: clamp(r2(nx), -512, 512), y: clamp(r2(ny), -512, 512),
        });
      }
      return;
    }
    if (g.type === "scale") {
      gesturePatch(g, scalePatch(orig, g.u, g.v, world, e.shiftKey));
      return;
    }
    if (g.type === "rotate") {
      const angle = Math.atan2(world.y - orig.y, world.x - orig.x);
      let rotation = orig.rotation + ((angle - g.startAngle) * 180) / Math.PI;
      if (e.shiftKey) rotation = Math.round(rotation / 15) * 15;
      rotation = ((rotation + 540) % 360) - 180;
      gesturePatch(g, { rotation: r2(rotation) });
      return;
    }
    if (g.type === "node") {
      const delta = worldDeltaToLocal(orig, {
        x: world.x - g.startWorld.x, y: world.y - g.startWorld.y,
      });
      const points = orig.points.map(clonePoint);
      const pt = points[g.index];
      if (!pt) return;
      const src = orig.points[g.index];
      const c512 = (v: number) => clamp(r2(v), -512, 512);
      pt.x = c512(src.x + delta.x); pt.y = c512(src.y + delta.y);
      pt.inX = c512(src.inX + delta.x); pt.inY = c512(src.inY + delta.y);
      pt.outX = c512(src.outX + delta.x); pt.outY = c512(src.outY + delta.y);
      if (snapOn) {
        const anchorWorld = localToWorld(orig, pt);
        const snapped = snapPoint(anchorWorld);
        if (snapped.gx !== null || snapped.gy !== null) {
          const fix = worldDeltaToLocal(orig, {
            x: snapped.p.x - anchorWorld.x, y: snapped.p.y - anchorWorld.y,
          });
          pt.x = r2(pt.x + fix.x); pt.y = r2(pt.y + fix.y);
          pt.inX = r2(pt.inX + fix.x); pt.inY = r2(pt.inY + fix.y);
          pt.outX = r2(pt.outX + fix.x); pt.outY = r2(pt.outY + fix.y);
        }
        setGuides({ x: snapped.gx, y: snapped.gy });
      }
      gesturePatch(g, { points });
      return;
    }
    if (g.type === "handle") {
      const local = worldToLocal(orig, world);
      const points = orig.points.map(clonePoint);
      const pt = points[g.index];
      if (!pt) return;
      const c512 = (v: number) => clamp(r2(v), -512, 512);
      if (g.which === "in") {
        pt.inX = c512(local.x); pt.inY = c512(local.y);
        if (e.altKey) {
          pt.outX = c512(2 * pt.x - local.x);
          pt.outY = c512(2 * pt.y - local.y);
        }
      } else {
        pt.outX = c512(local.x); pt.outY = c512(local.y);
        if (e.altKey) {
          pt.inX = c512(2 * pt.x - local.x);
          pt.inY = c512(2 * pt.y - local.y);
        }
      }
      gesturePatch(g, { points });
    }
  };

  const onPointerUp = () => {
    const g = gestureRef.current;
    gestureRef.current = null;
    setGuides({ x: null, y: null });
    if (g?.type === "shape" && shapeDraft) {
      setShapeDraft(null);
      createShape(shapeDraft);
    }
  };

  // --- Teclado (solo con el foco dentro del editor) --------------------------
  const deleteSelectedNode = () => {
    if (!selected || selected.kind !== "path" || selected.locked) return false;
    if (selectedNode === null || selected.points.length <= 2) return false;
    const points = selected.points.filter((_, i) => i !== selectedNode);
    updateLayer(selected.id, { points }, false);
    setSelectedNode(null);
    return true;
  };

  const onKeyDown = (e: ReactKeyboardEvent) => {
    const target = e.target as HTMLElement;
    const editable = target.closest(
      "input, textarea, select, [contenteditable='true']");
    if (editable) return;
    const mod = e.ctrlKey || e.metaKey;
    const key = e.key.toLowerCase();

    if (mod && key === "z" && !e.shiftKey) { e.preventDefault(); undo(); return; }
    if (mod && (key === "y" || (key === "z" && e.shiftKey))) {
      e.preventDefault(); redo(); return;
    }
    if (mod && key === "d") {
      e.preventDefault();
      if (selected) duplicateLayer(selected);
      return;
    }
    if (mod || e.altKey) return;

    if (e.key === " " && !target.closest("button")) {
      e.preventDefault();
      setSpaceDown(true);
      return;
    }
    if (e.key === "Enter" && tool === "pen" && penDraft) {
      e.preventDefault();
      finishPen(false);
      return;
    }
    if (e.key === "Escape") {
      if (penDraft) { setPenDraft(null); gestureRef.current = null; }
      else if (shapeDraft) { setShapeDraft(null); gestureRef.current = null; }
      else if (selectedNode !== null) setSelectedNode(null);
      else setSelectedId(null);
      setGuides({ x: null, y: null });
      return;
    }
    if (e.key === "Delete" || e.key === "Backspace") {
      e.preventDefault();
      if (tool === "direct" && deleteSelectedNode()) return;
      if (selected) deleteLayer(selected);
      return;
    }
    const arrows: Record<string, Pt> = {
      ArrowLeft: { x: -1, y: 0 }, ArrowRight: { x: 1, y: 0 },
      ArrowUp: { x: 0, y: -1 }, ArrowDown: { x: 0, y: 1 },
    };
    if (arrows[e.key] && selected && !selected.locked) {
      e.preventDefault();
      const step = e.shiftKey ? 10 : 1;
      updateLayer(selected.id, {
        x: clamp(r2(selected.x + arrows[e.key].x * step), -512, 512),
        y: clamp(r2(selected.y + arrows[e.key].y * step), -512, 512),
      });
      return;
    }
    const toolForKey: Record<string, Tool> = {
      v: "select", a: "direct", p: "pen", l: "line",
      m: "rect", e: "ellipse", g: "polygon", t: "text",
    };
    if (toolForKey[key]) setTool(toolForKey[key]);
  };

  const onKeyUp = (e: ReactKeyboardEvent) => {
    if (e.key === " ") setSpaceDown(false);
  };

  // --- Render del lienzo ------------------------------------------------------
  const toolHint = (): string => {
    switch (tool) {
      case "select":
        return L("Clic selecciona · arrastrar mueve · tiradores escalan (Shift uniforme) · tirador superior gira (Shift 15°)",
          "Click selects · drag moves · handles scale (Shift uniform) · top handle rotates (Shift 15°)");
      case "direct":
        return L("En un trazado: arrastra anclas y manejadores Bézier (Alt refleja el opuesto) · Supr borra el ancla",
          "On a path: drag anchors and Bézier handles (Alt mirrors the opposite) · Del deletes the anchor");
      case "pen":
        return L("Clic añade ancla · arrastrar crea curva · clic en el primer punto cierra · Enter termina · Esc cancela",
          "Click adds an anchor · drag makes a curve · click the first point to close · Enter finishes · Esc cancels");
      case "polygon":
        return L("Arrastra para crear (Shift = regular) · clic crea tamaño por defecto",
          "Drag to create (Shift = regular) · click creates the default size");
      case "text":
        return L("Clic en el lienzo para crear el texto y escribirlo en Propiedades",
          "Click the canvas to create the text, then type it in Properties");
      default:
        return L("Arrastra para crear (Shift = cuadrado/círculo) · clic crea tamaño por defecto",
          "Drag to create (Shift = square/circle) · click creates the default size");
    }
  };

  const rulerStep = () => {
    const steps = [1, 2, 5, 10, 20, 25, 50, 100, 200];
    return steps.find((s) => s * zoom >= 48) ?? 200;
  };

  const renderRuler = (axis: "x" | "y") => {
    const step = rulerStep();
    const minor = step / 5;
    const min = axis === "x" ? viewMin.x : viewMin.y;
    const length = axis === "x" ? size.w : size.h;
    const max = min + length / zoom;
    const ticks: ReactNode[] = [];
    const startMinor = Math.ceil(min / minor) * minor;
    for (let v = startMinor; v <= max; v += minor) {
      const pos = (v - min) * zoom;
      const major = Math.abs(v / step - Math.round(v / step)) < 0.001;
      if (!major && minor * zoom < 7) continue;
      const len = major ? 9 : 5;
      ticks.push(axis === "x"
        ? <line key={`t${v}`} x1={pos} y1={22} x2={pos} y2={22 - len}
            className="crosshair-ruler-tick" />
        : <line key={`t${v}`} x1={22} y1={pos} x2={22 - len} y2={pos}
            className="crosshair-ruler-tick" />);
      if (major) {
        const label = String(Math.round(v));
        ticks.push(axis === "x"
          ? <text key={`l${v}`} x={pos + 3} y={10}
              className="crosshair-ruler-label">{label}</text>
          : <text key={`l${v}`} x={9} y={pos - 3}
              transform={`rotate(-90 9 ${pos - 3})`}
              className="crosshair-ruler-label">{label}</text>);
      }
    }
    return (
      <svg className={`crosshair-ruler crosshair-ruler-${axis}`}
        width={axis === "x" ? size.w : 22}
        height={axis === "x" ? 22 : size.h}
        viewBox={`0 0 ${axis === "x" ? size.w : 22} ${axis === "x" ? 22 : size.h}`}
        aria-hidden="true">
        {ticks}
      </svg>
    );
  };

  const renderSelection = () => {
    if (!selected || !selected.visible || selected.locked) return null;
    if (tool !== "select" && tool !== "direct") return null;
    const b = safeBounds(selected);
    const corners = [
      { x: b.minX, y: b.minY }, { x: b.maxX, y: b.minY },
      { x: b.maxX, y: b.maxY }, { x: b.minX, y: b.maxY },
    ].map((p) => localToWorld(selected, p));
    const hs = 9 / zoom;
    const fractions: [number, number, string][] = [
      [0, 0, "nwse-resize"], [0.5, 0, "ns-resize"], [1, 0, "nesw-resize"],
      [1, 0.5, "ew-resize"], [1, 1, "nwse-resize"], [0.5, 1, "ns-resize"],
      [0, 1, "nesw-resize"], [0, 0.5, "ew-resize"],
    ];
    const topCenter = localToWorld(selected, {
      x: (b.minX + b.maxX) / 2, y: b.minY,
    });
    const up = rotatePt({ x: 0, y: -26 / zoom }, selected.rotation);
    const rotHandle = { x: topCenter.x + up.x, y: topCenter.y + up.y };
    return (
      <g className="crosshair-selection">
        <polygon
          points={corners.map((p) => `${r2(p.x)},${r2(p.y)}`).join(" ")}
          className="crosshair-selection-box" strokeWidth={1.2 / zoom} />
        {tool === "select" ? (
          <>
            <line x1={topCenter.x} y1={topCenter.y}
              x2={rotHandle.x} y2={rotHandle.y}
              className="crosshair-selection-box" strokeWidth={1 / zoom} />
            <circle cx={rotHandle.x} cy={rotHandle.y} r={6 / zoom}
              className="crosshair-handle crosshair-handle-rotate"
              data-handle="rotate" strokeWidth={1.2 / zoom}>
              <title>{L("Girar (Shift = 15°)", "Rotate (Shift = 15°)")}</title>
            </circle>
            {fractions.map(([u, v, cursor]) => {
              const p = localToWorld(selected, {
                x: b.minX + u * (b.maxX - b.minX),
                y: b.minY + v * (b.maxY - b.minY),
              });
              return (
                <rect key={`${u}-${v}`} x={p.x - hs / 2} y={p.y - hs / 2}
                  width={hs} height={hs}
                  className="crosshair-handle" data-handle={`${u},${v}`}
                  strokeWidth={1.2 / zoom} style={{ cursor }} />
              );
            })}
          </>
        ) : null}
      </g>
    );
  };

  const renderNodes = () => {
    if (tool !== "direct" || !selected || selected.kind !== "path"
      || !selected.visible || selected.locked) return null;
    const hs = 8 / zoom;
    return (
      <g className="crosshair-nodes">
        {selected.points.map((pt, i) => {
          const anchor = localToWorld(selected, pt);
          const hin = localToWorld(selected, { x: pt.inX, y: pt.inY });
          const hout = localToWorld(selected, { x: pt.outX, y: pt.outY });
          const showIn = Math.hypot(hin.x - anchor.x, hin.y - anchor.y) > 0.5 / zoom;
          const showOut = Math.hypot(hout.x - anchor.x, hout.y - anchor.y) > 0.5 / zoom;
          return (
            <g key={i}>
              {showIn ? (
                <>
                  <line x1={anchor.x} y1={anchor.y} x2={hin.x} y2={hin.y}
                    className="crosshair-node-line" strokeWidth={1 / zoom} />
                  <circle cx={hin.x} cy={hin.y} r={4 / zoom}
                    className="crosshair-node-handle"
                    data-node-handle={`${i}:in`} strokeWidth={1.2 / zoom} />
                </>
              ) : null}
              {showOut ? (
                <>
                  <line x1={anchor.x} y1={anchor.y} x2={hout.x} y2={hout.y}
                    className="crosshair-node-line" strokeWidth={1 / zoom} />
                  <circle cx={hout.x} cy={hout.y} r={4 / zoom}
                    className="crosshair-node-handle"
                    data-node-handle={`${i}:out`} strokeWidth={1.2 / zoom} />
                </>
              ) : null}
              <rect x={anchor.x - hs / 2} y={anchor.y - hs / 2}
                width={hs} height={hs}
                className="crosshair-node"
                data-selected={selectedNode === i || undefined}
                data-node={i} strokeWidth={1.2 / zoom} />
            </g>
          );
        })}
      </g>
    );
  };

  const renderDrafts = () => {
    const nodes: ReactNode[] = [];
    if (shapeDraft) {
      const { start, current } = shapeDraft;
      const minX = Math.min(start.x, current.x);
      const maxX = Math.max(start.x, current.x);
      const minY = Math.min(start.y, current.y);
      const maxY = Math.max(start.y, current.y);
      const w = Math.max(maxX - minX, 0.5);
      const h = Math.max(maxY - minY, 0.5);
      const cx = (minX + maxX) / 2;
      const cy = (minY + maxY) / 2;
      let ghost: CrosshairLayer;
      if (shapeDraft.tool === "line") {
        ghost = normLayer(makeLayer("path", {
          points: [
            { x: start.x - cx, y: start.y - cy, inX: start.x - cx, inY: start.y - cy, outX: start.x - cx, outY: start.y - cy },
            { x: current.x - cx, y: current.y - cy, inX: current.x - cx, inY: current.y - cy, outX: current.x - cx, outY: current.y - cy },
          ],
          closed: false, filled: false,
          color: currentColor, outlineColor: currentColor, thickness: 2.5,
        }));
      } else if (shapeDraft.tool === "rect") {
        ghost = normLayer(makeLayer("rect", {
          width: w, height: h, color: currentColor,
          outlineColor: currentOutline, outlineWidth: 1,
        }));
      } else if (shapeDraft.tool === "ellipse") {
        ghost = normLayer(makeLayer("dot", {
          width: w, height: h, color: currentColor,
          outlineColor: currentOutline, outlineWidth: 1,
        }));
      } else {
        ghost = normLayer(makeLayer("path", {
          width: w, height: h,
          points: polygonPoints(polySides, w / 2, h / 2, polyStar ? 0.5 : 1),
          closed: true, filled: true,
          color: currentColor, outlineColor: currentOutline, thickness: 1,
        }));
      }
      nodes.push(
        <g key="shape-draft" opacity={0.85}
          transform={`translate(${cx} ${cy})`} pointerEvents="none">
          <LayerShape l={ghost} />
          <rect x={-w / 2} y={-h / 2} width={w} height={h}
            className="crosshair-draft-box" strokeWidth={1 / zoom} />
        </g>,
      );
    }
    if (penDraft && penDraft.points.length > 0) {
      const pts = penDraft.points;
      const last = pts[pts.length - 1];
      const hover = penDraft.hover;
      const nearFirst = hover && pts.length >= 2
        && Math.hypot(hover.x - pts[0].x, hover.y - pts[0].y) <= 8 / zoom;
      nodes.push(
        <g key="pen-draft" pointerEvents="none">
          <path d={pathD(pts, false)} className="crosshair-pen-path"
            strokeWidth={1.6 / zoom} />
          {hover && !gestureRef.current ? (
            <path
              d={`M ${r2(last.x)} ${r2(last.y)} C ${r2(last.outX)} ${r2(last.outY)}, ${r2(hover.x)} ${r2(hover.y)}, ${r2(hover.x)} ${r2(hover.y)}`}
              className="crosshair-pen-preview" strokeWidth={1.2 / zoom} />
          ) : null}
          {pts.map((pt, i) => (
            <g key={i}>
              {Math.hypot(pt.outX - pt.x, pt.outY - pt.y) > 0.5 / zoom ? (
                <>
                  <line x1={pt.x} y1={pt.y} x2={pt.outX} y2={pt.outY}
                    className="crosshair-node-line" strokeWidth={1 / zoom} />
                  <line x1={pt.x} y1={pt.y} x2={pt.inX} y2={pt.inY}
                    className="crosshair-node-line" strokeWidth={1 / zoom} />
                  <circle cx={pt.outX} cy={pt.outY} r={4 / zoom}
                    className="crosshair-node-handle" strokeWidth={1.2 / zoom} />
                  <circle cx={pt.inX} cy={pt.inY} r={4 / zoom}
                    className="crosshair-node-handle" strokeWidth={1.2 / zoom} />
                </>
              ) : null}
              <rect x={pt.x - 4 / zoom} y={pt.y - 4 / zoom}
                width={8 / zoom} height={8 / zoom}
                className="crosshair-node" strokeWidth={1.2 / zoom} />
            </g>
          ))}
          {nearFirst ? (
            <circle cx={pts[0].x} cy={pts[0].y} r={9 / zoom}
              className="crosshair-pen-close" strokeWidth={1.4 / zoom} />
          ) : null}
        </g>,
      );
    }
    return nodes;
  };

  const field = (label: string, control: ReactNode) => (
    <label className="crosshair-field">
      <span>{label}</span>
      {control}
    </label>
  );
  const numField = (
    label: string, value: number, min: number, max: number,
    apply: (v: number) => void, unit = "px",
  ) => field(label, (
    <Slider label={label} value={Math.round(value)} min={min} max={max}
      unit={unit} onChange={apply} />
  ));

  const presetOptions = allPresets.map((p) => ({
    value: p.id,
    label: `${p.name}${p.id.startsWith("builtin-") ? "" : ` (${L("tuyo", "yours")})`}`,
  }));
  const chosenPreset = allPresets.find((p) => p.id === presetSel) ?? builtins[0];

  const viewW = size.w / zoom;
  const viewH = size.h / zoom;

  const applyPathSize = (axis: "width" | "height", value: number) => {
    if (!selected || selected.kind !== "path") return;
    const b = safeBounds(selected);
    const cur = axis === "width" ? b.maxX - b.minX : b.maxY - b.minY;
    const f = clamp(value, 0.5, 1024) / cur;
    const cx = (b.minX + b.maxX) / 2;
    const cy = (b.minY + b.maxY) / 2;
    const points = selected.points.map((pt) => axis === "width"
      ? {
          ...pt,
          x: r2(cx + (pt.x - cx) * f),
          inX: r2(cx + (pt.inX - cx) * f),
          outX: r2(cx + (pt.outX - cx) * f),
        }
      : {
          ...pt,
          y: r2(cy + (pt.y - cy) * f),
          inY: r2(cy + (pt.inY - cy) * f),
          outY: r2(cy + (pt.outY - cy) * f),
        });
    updateLayer(selected.id, { points });
  };

  return (
    <>
      <div className="crosshair-editor" onKeyDown={onKeyDown} onKeyUp={onKeyUp}>
        <Card id="gaming-crosshair-editor"
          title={L("Editor de mira por capas", "Layered crosshair editor")}
          hint={L("Mesa de trabajo de 240×240 px centrada en la mira (0,0). Diseño propio de Novanner: se guarda en tu configuración; nada se sube a ningún sitio.",
            "240×240 px artboard centred on the crosshair (0,0). Novanner's own design: saved in your config; nothing is uploaded anywhere.")}>
          <div className="crosshair-workspace">
            <div className="crosshair-options">
              <div className="crosshair-option-group" role="group"
                aria-label={L("Historial", "History")}>
                <button type="button" className="crosshair-tool-button"
                  disabled={past.length === 0} onClick={undo}
                  title={`${L("Deshacer", "Undo")} (Ctrl+Z)`}
                  aria-label={L("Deshacer", "Undo")}>
                  <Icon name="undo" />
                </button>
                <button type="button" className="crosshair-tool-button"
                  disabled={future.length === 0} onClick={redo}
                  title={`${L("Rehacer", "Redo")} (Ctrl+Y)`}
                  aria-label={L("Rehacer", "Redo")}>
                  <Icon name="redo" />
                </button>
              </div>
              <div className="crosshair-option-group" role="group"
                aria-label={L("Zoom del lienzo", "Canvas zoom")}>
                <button type="button" className="crosshair-tool-button"
                  onClick={() => zoomBy(1 / 1.25)} disabled={zoom <= 1}
                  title={L("Alejar", "Zoom out")} aria-label={L("Alejar", "Zoom out")}>
                  −
                </button>
                <span className="crosshair-zoom-label">
                  {Math.round(zoom * 100)}%
                </span>
                <button type="button" className="crosshair-tool-button"
                  onClick={() => zoomBy(1.25)} disabled={zoom >= 16}
                  title={L("Acercar", "Zoom in")} aria-label={L("Acercar", "Zoom in")}>
                  +
                </button>
                <button type="button" className="crosshair-tool-button crosshair-fit"
                  onClick={zoomFit} title={L("Ajustar la mesa al lienzo", "Fit artboard to canvas")}>
                  {L("Ajustar", "Fit")}
                </button>
              </div>
              <Select label={L("Fondo del lienzo", "Canvas background")}
                value={bg}
                options={[
                  { value: "dark", label: L("Oscuro", "Dark") },
                  { value: "light", label: L("Claro", "Light") },
                  { value: "grid", label: L("Cuadrícula", "Grid") },
                ]}
                onChange={setBg} />
              <button type="button" className="crosshair-tool-button"
                aria-pressed={snapOn} data-active={snapOn || undefined}
                onClick={() => setSnapOn(!snapOn)}
                title={L("Ajuste magnético al centro y guías (snap)",
                  "Snap to centre and guides")}
                aria-label={L("Ajuste magnético (snap)", "Snap")}>
                <Icon name="magnet" />
              </button>
              {tool === "polygon" ? (
                <div className="crosshair-option-group">
                  <span className="crosshair-option-label">
                    {L("Lados", "Sides")}
                  </span>
                  <Stepper label={L("Lados del polígono", "Polygon sides")}
                    value={polySides} min={3} max={12} onChange={setPolySides} />
                  <span className="crosshair-option-label">
                    {L("Estrella", "Star")}
                  </span>
                  <Toggle label={L("Estrella", "Star")} checked={polyStar}
                    onChange={setPolyStar} />
                </div>
              ) : null}
              {tool === "pen" && penDraft && penDraft.points.length > 0 ? (
                <div className="crosshair-option-group">
                  <button type="button" className="tonal-button crosshair-small-button"
                    disabled={penDraft.points.length < 2}
                    onClick={() => finishPen(false)}>
                    {L("Terminar abierto", "Finish open")}
                  </button>
                  <button type="button" className="tonal-button crosshair-small-button"
                    disabled={penDraft.points.length < 2}
                    onClick={() => finishPen(true)}>
                    {L("Cerrar trazado", "Close path")}
                  </button>
                  <button type="button" className="tonal-button crosshair-small-button"
                    onClick={() => { setPenDraft(null); gestureRef.current = null; }}>
                    {L("Cancelar", "Cancel")}
                  </button>
                </div>
              ) : null}
            </div>

            <div className="crosshair-main">
              <div className="crosshair-tools" role="toolbar"
                aria-label={L("Herramientas de la mira", "Crosshair tools")}>
                {TOOLS.map(({ tool: t, key, es: esLabel, en: enLabel }) => {
                  const label = es ? esLabel : enLabel;
                  return (
                    <button key={t} type="button"
                      className="crosshair-tool"
                      data-active={tool === t || undefined}
                      aria-pressed={tool === t}
                      title={`${label} (${key})`}
                      aria-label={`${label} (${key})`}
                      onClick={() => {
                        setTool(t);
                        canvasWrapRef.current?.focus({ preventScroll: true });
                      }}>
                      <ToolIcon tool={t} />
                    </button>
                  );
                })}
              </div>

              <div className="crosshair-canvas-area">
                <div className="crosshair-ruler-corner" aria-hidden="true">px</div>
                {renderRuler("x")}
                {renderRuler("y")}
                <div ref={canvasWrapRef} className="crosshair-canvas-wrap"
                  tabIndex={0} role="application"
                  data-tool={tool} data-space={spaceDown || undefined}
                  aria-label={L(
                    "Lienzo de la mira. Atajos: V selección, A nodos, P pluma, L línea, M rectángulo, E elipse, G polígono, T texto. Espacio y arrastrar desplaza; rueda hace zoom.",
                    "Crosshair canvas. Shortcuts: V selection, A nodes, P pen, L line, M rectangle, E ellipse, G polygon, T text. Space-drag pans; wheel zooms.")}>
                  <svg ref={svgRef}
                    className={`crosshair-canvas crosshair-bg-${bg}`}
                    viewBox={`${viewMin.x} ${viewMin.y} ${viewW} ${viewH}`}
                    preserveAspectRatio="none"
                    onPointerDown={onPointerDown}
                    onPointerMove={onPointerMove}
                    onPointerUp={onPointerUp}
                    onPointerCancel={onPointerUp}
                    onPointerLeave={() => {
                      if (penDraft && !gestureRef.current) {
                        setPenDraft({ ...penDraft, hover: null });
                      }
                    }}
                    onContextMenu={(e) => e.preventDefault()}
                    onAuxClick={(e) => e.preventDefault()}>
                    <defs>
                      <pattern id="crosshair-grid-pattern" width={10} height={10}
                        patternUnits="userSpaceOnUse">
                        <path d="M 10 0 H 0 V 10" fill="none"
                          className="crosshair-grid-line"
                          strokeWidth={0.6 / zoom} />
                      </pattern>
                    </defs>
                    <rect x={-ART} y={-ART} width={ART * 2} height={ART * 2}
                      className="crosshair-artboard" />
                    {bg === "grid" ? (
                      <rect x={-ART} y={-ART} width={ART * 2} height={ART * 2}
                        fill="url(#crosshair-grid-pattern)" pointerEvents="none" />
                    ) : null}
                    <path
                      d={`M ${viewMin.x} ${viewMin.y} h ${viewW} v ${viewH} h ${-viewW} Z `
                        + `M ${-ART} ${-ART} h ${ART * 2} v ${ART * 2} h ${-ART * 2} Z`}
                      fillRule="evenodd" className="crosshair-outside"
                      pointerEvents="none" />
                    <line x1={viewMin.x} y1={0} x2={viewMin.x + viewW} y2={0}
                      className="crosshair-guide" strokeWidth={1 / zoom}
                      pointerEvents="none" />
                    <line x1={0} y1={viewMin.y} x2={0} y2={viewMin.y + viewH}
                      className="crosshair-guide" strokeWidth={1 / zoom}
                      pointerEvents="none" />
                    <circle cx={0} cy={0} r={3 / zoom}
                      className="crosshair-origin" strokeWidth={1 / zoom}
                      pointerEvents="none" />
                    {design.layers.filter((l) => l.visible).map((l) => (
                      <g key={l.id} data-layer-id={l.id} opacity={l.opacity}
                        transform={`translate(${l.x} ${l.y}) rotate(${l.rotation}) scale(${l.scale})`}
                        style={{
                          pointerEvents: l.locked ? "none" : "auto",
                          cursor: tool === "select" || tool === "direct"
                            ? "move" : undefined,
                          filter: l.glow > 0
                            ? `drop-shadow(0 0 ${l.glow}px ${l.color})`
                            : undefined,
                        }}>
                        <LayerShape l={l} />
                        <HitShape l={l} zoom={zoom} />
                      </g>
                    ))}
                    {renderDrafts()}
                    {guides.x !== null ? (
                      <line x1={guides.x} y1={viewMin.y}
                        x2={guides.x} y2={viewMin.y + viewH}
                        className="crosshair-snap-guide"
                        strokeWidth={1 / zoom} pointerEvents="none" />
                    ) : null}
                    {guides.y !== null ? (
                      <line x1={viewMin.x} y1={guides.y}
                        x2={viewMin.x + viewW} y2={guides.y}
                        className="crosshair-snap-guide"
                        strokeWidth={1 / zoom} pointerEvents="none" />
                    ) : null}
                    {renderSelection()}
                    {renderNodes()}
                  </svg>
                </div>
              </div>

              <aside className="crosshair-panel"
                aria-label={L("Capas y propiedades", "Layers and properties")}>
                <h3 className="crosshair-panel-title">
                  {L("Capas", "Layers")}
                </h3>
                <div className="crosshair-layers" role="listbox"
                  aria-label={L("Capas de la mira", "Crosshair layers")}>
                  {[...design.layers].reverse().map((l) => (
                    <div key={l.id} role="option"
                      aria-selected={selected?.id === l.id}
                      className="crosshair-layer-row"
                      data-selected={selected?.id === l.id || undefined}
                      data-hidden={!l.visible || undefined}
                      data-locked={l.locked || undefined}>
                      <button type="button" className="crosshair-mini"
                        title={l.visible ? L("Ocultar", "Hide") : L("Mostrar", "Show")}
                        aria-label={`${l.visible ? L("Ocultar", "Hide") : L("Mostrar", "Show")} ${l.name}`}
                        onClick={() => updateLayer(l.id, { visible: !l.visible }, false)}>
                        <Icon name={l.visible ? "eye" : "eyeOff"} />
                      </button>
                      {renamingId === l.id ? (
                        <input className="crosshair-rename" autoFocus
                          defaultValue={l.name} maxLength={80}
                          aria-label={L("Nombre de la capa", "Layer name")}
                          onFocus={(e) => e.target.select()}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") e.currentTarget.blur();
                            if (e.key === "Escape") {
                              renameCancelRef.current = true;
                              e.currentTarget.blur();
                            }
                          }}
                          onBlur={(e) => {
                            const name = e.target.value.trim();
                            if (!renameCancelRef.current && name && name !== l.name) {
                              updateLayer(l.id, { name }, false);
                            }
                            renameCancelRef.current = false;
                            setRenamingId(null);
                          }} />
                      ) : (
                        <button type="button" className="crosshair-layer-name"
                          title={L("Clic selecciona · doble clic renombra",
                            "Click selects · double-click renames")}
                          onClick={() => {
                            setSelectedId(l.id);
                            setSelectedNode(null);
                          }}
                          onDoubleClick={() => setRenamingId(l.id)}>
                          {l.name}{" "}
                          <span>({es ? KIND_LABEL[l.kind][0] : KIND_LABEL[l.kind][1]})</span>
                        </button>
                      )}
                      <button type="button" className="crosshair-mini"
                        data-active={l.locked || undefined}
                        title={l.locked ? L("Desbloquear", "Unlock") : L("Bloquear", "Lock")}
                        aria-label={`${l.locked ? L("Desbloquear", "Unlock") : L("Bloquear", "Lock")} ${l.name}`}
                        aria-pressed={l.locked}
                        onClick={() => updateLayer(l.id, { locked: !l.locked }, false)}>
                        <Icon name={l.locked ? "lock" : "unlock"} />
                      </button>
                      <button type="button" className="crosshair-mini"
                        title={L("Subir (encima)", "Move up (on top)")}
                        aria-label={`${L("Subir", "Move up")} ${l.name}`}
                        onClick={() => moveLayer(l.id, 1)}>
                        <Icon name="up" />
                      </button>
                      <button type="button" className="crosshair-mini"
                        title={L("Bajar (debajo)", "Move down (below)")}
                        aria-label={`${L("Bajar", "Move down")} ${l.name}`}
                        onClick={() => moveLayer(l.id, -1)}>
                        <Icon name="down" />
                      </button>
                      <button type="button" className="crosshair-mini"
                        title={L("Duplicar (Ctrl+D)", "Duplicate (Ctrl+D)")}
                        aria-label={`${L("Duplicar", "Duplicate")} ${l.name}`}
                        onClick={() => duplicateLayer(l)}>
                        <Icon name="copy" />
                      </button>
                      <button type="button" className="crosshair-mini"
                        title={L("Borrar (Supr)", "Delete (Del)")}
                        aria-label={`${L("Borrar", "Delete")} ${l.name}`}
                        disabled={design.layers.length <= 1 || l.locked}
                        onClick={() => deleteLayer(l)}>
                        <Icon name="trash" />
                      </button>
                    </div>
                  ))}
                </div>
                <p className="card-note">
                  {L("Arriba en la lista = encima en la mira. Una capa bloqueada no se selecciona en el lienzo.",
                    "Top of the list = on top of the crosshair. A locked layer cannot be selected on the canvas.")}
                </p>

                <h3 className="crosshair-panel-title">
                  {L("Propiedades", "Properties")}
                </h3>
                {selected ? (
                  <>
                    {selected.locked ? (
                      <p className="card-note">
                        {L("Capa bloqueada: desbloquéala en la lista para editarla.",
                          "Layer locked: unlock it in the list to edit it.")}
                      </p>
                    ) : null}
                    <fieldset className="crosshair-props" disabled={selected.locked}>
                      <label className="crosshair-field">
                        <span>{L("Nombre", "Name")}</span>
                        <input className="text-input wide" value={selected.name}
                          maxLength={80}
                          aria-label={L("Nombre de la capa", "Layer name")}
                          onChange={(e) => updateLayer(selected.id,
                            { name: e.target.value })} />
                      </label>
                      <div className="crosshair-align" role="group"
                        aria-label={L("Alinear y ordenar", "Align and arrange")}>
                        <button type="button" className="crosshair-mini crosshair-align-button"
                          title={L("Centrar en horizontal (X)", "Centre horizontally (X)")}
                          onClick={() => alignCenter("x")}>
                          <Icon name="alignH" />
                          <span>{L("Centro H", "Centre H")}</span>
                        </button>
                        <button type="button" className="crosshair-mini crosshair-align-button"
                          title={L("Centrar en vertical (Y)", "Centre vertically (Y)")}
                          onClick={() => alignCenter("y")}>
                          <Icon name="alignV" />
                          <span>{L("Centro V", "Centre V")}</span>
                        </button>
                        <button type="button" className="crosshair-mini crosshair-align-button"
                          title={L("Traer al frente", "Bring to front")}
                          onClick={() => reorderLayer(selected.id, true)}>
                          <Icon name="front" />
                          <span>{L("Al frente", "To front")}</span>
                        </button>
                        <button type="button" className="crosshair-mini crosshair-align-button"
                          title={L("Enviar atrás", "Send to back")}
                          onClick={() => reorderLayer(selected.id, false)}>
                          <Icon name="back" />
                          <span>{L("Atrás", "To back")}</span>
                        </button>
                      </div>
                      <div className="crosshair-props-grid">
                        {field(selected.kind === "path"
                          ? L("Relleno", "Fill") : L("Color", "Color"), (
                          <ColourInput label={L("Color de la capa", "Layer color")}
                            value={selected.color}
                            onChange={(color) => updateLayer(selected.id, { color })} />
                        ))}
                        {field(selected.kind === "path"
                          ? L("Trazo", "Stroke") : L("Color de contorno", "Outline color"), (
                          <ColourInput label={L("Color de contorno", "Outline color")}
                            value={selected.outlineColor}
                            onChange={(outlineColor) => updateLayer(selected.id, { outlineColor })} />
                        ))}
                        {selected.kind === "path" ? (
                          <>
                            {field(L("Relleno activo", "Filled"), (
                              <Toggle label={L("Relleno activo", "Filled")}
                                checked={selected.filled}
                                onChange={(filled) => updateLayer(selected.id, { filled }, false)} />
                            ))}
                            {field(L("Trazado cerrado", "Closed path"), (
                              <Toggle label={L("Trazado cerrado", "Closed path")}
                                checked={selected.closed}
                                onChange={(closed) => updateLayer(selected.id, { closed }, false)} />
                            ))}
                          </>
                        ) : null}
                        <NumField label={L("Opacidad", "Opacity")}
                          value={selected.opacity * 100} min={0} max={100} unit="%"
                          onChange={(v) => updateLayer(selected.id, { opacity: v / 100 })} />
                        <NumField label="X" value={selected.x}
                          min={-512} max={512} step={0.5}
                          onChange={(x) => updateLayer(selected.id, { x })} />
                        <NumField label="Y" value={selected.y}
                          min={-512} max={512} step={0.5}
                          onChange={(y) => updateLayer(selected.id, { y })} />
                        {selected.kind !== "text" ? (
                          <>
                            <NumField label={L("Ancho", "Width")}
                              value={selected.kind === "path"
                                ? safeBounds(selected).maxX - safeBounds(selected).minX
                                : selected.width}
                              min={0.5} max={512} step={0.5}
                              onChange={(width) => (selected.kind === "path"
                                ? applyPathSize("width", width)
                                : updateLayer(selected.id, { width }))} />
                            <NumField label={L("Alto", "Height")}
                              value={selected.kind === "path"
                                ? safeBounds(selected).maxY - safeBounds(selected).minY
                                : selected.height}
                              min={0.5} max={512} step={0.5}
                              onChange={(height) => (selected.kind === "path"
                                ? applyPathSize("height", height)
                                : updateLayer(selected.id, { height }))} />
                          </>
                        ) : null}
                        <NumField label={L("Escala", "Scale")}
                          value={selected.scale * 100} min={10} max={800} unit="%"
                          onChange={(v) => updateLayer(selected.id, { scale: v / 100 })} />
                        <NumField label={L("Rotación", "Rotation")}
                          value={selected.rotation} min={-180} max={180} unit="°"
                          onChange={(rotation) => updateLayer(selected.id, { rotation })} />
                        {["path", "line", "chevron", "arc", "circle", "tshape"]
                          .includes(selected.kind) ? (
                          <NumField
                            label={selected.kind === "path"
                              ? L("Grosor de trazo", "Stroke width")
                              : L("Grosor", "Thickness")}
                            value={selected.thickness} min={0} max={64} step={0.5}
                            onChange={(thickness) => updateLayer(selected.id, { thickness })} />
                        ) : null}
                        {selected.kind !== "path" ? (
                          <NumField label={L("Contorno", "Outline")}
                            value={selected.outlineWidth} min={0} max={16} step={0.5}
                            onChange={(outlineWidth) => updateLayer(selected.id, { outlineWidth })} />
                        ) : null}
                        {selected.kind === "line" || selected.kind === "arc" ? (
                          <NumField
                            label={selected.kind === "arc"
                              ? L("Apertura del arco", "Arc opening")
                              : L("Hueco", "Gap")}
                            value={selected.gap} min={0}
                            max={selected.kind === "arc" ? 350 : 256}
                            unit={selected.kind === "arc" ? "°" : "px"}
                            onChange={(gap) => updateLayer(selected.id, { gap })} />
                        ) : null}
                        <NumField label={L("Resplandor (glow)", "Glow")}
                          value={selected.glow} min={0} max={32}
                          onChange={(glow) => updateLayer(selected.id, { glow })} />
                        {selected.kind === "text" ? (
                          <NumField label={L("Tamaño de fuente", "Font size")}
                            value={selected.fontSize} min={6} max={128}
                            onChange={(fontSize) => updateLayer(selected.id, { fontSize })} />
                        ) : null}
                      </div>
                      {selected.kind === "path" ? (
                        <p className="card-note">
                          {L(`${selected.points.length} anclas. Con Selección directa (A) mueves anclas y manejadores; Supr borra el ancla elegida.`,
                            `${selected.points.length} anchors. Direct selection (A) moves anchors and handles; Del deletes the chosen anchor.`)}
                        </p>
                      ) : null}
                      {selected.kind === "text" ? (
                        <label className="crosshair-field">
                          <span>{L("Texto / emoji", "Text / emoji")}</span>
                          <input ref={textRef} className="text-input wide"
                            value={selected.text} maxLength={64}
                            aria-label={L("Texto de la capa", "Layer text")}
                            onChange={(e) => updateLayer(selected.id,
                              { text: e.target.value })} />
                        </label>
                      ) : null}
                      {selected.kind === "image" ? (
                        <div className="crosshair-field">
                          <span>{L("Imagen PNG/GIF (máx. 2 MB)", "PNG/GIF image (max 2 MB)")}</span>
                          <span className="card-note">
                            {selected.assetName
                              ? `${L("Actual", "Current")}: ${selected.assetName}`
                              : L("Sin imagen todavía: se ve el marco punteado en el lienzo.",
                                  "No image yet: the canvas shows a dashed frame.")}
                          </span>
                          <div className="gaming-actions">
                            <button type="button" className="tonal-button crosshair-small-button"
                              onClick={() => imageRef.current?.click()}>
                              {L("Elegir imagen…", "Choose image…")}
                            </button>
                            {selected.assetData ? (
                              <button type="button" className="tonal-button crosshair-small-button"
                                onClick={() => updateLayer(selected.id,
                                  { assetData: "", assetName: "" }, false)}>
                                {L("Quitar imagen", "Remove image")}
                              </button>
                            ) : null}
                          </div>
                          <input ref={imageRef} type="file"
                            accept="image/png,image/gif"
                            className="crosshair-hidden-input"
                            aria-label={L("Imagen de la capa", "Layer image")}
                            onChange={(e) => {
                              const f = e.target.files?.[0];
                              e.target.value = "";
                              if (f) onImageFile(f);
                            }} />
                          <span className="card-note">
                            {L("Un GIF puede verse estático en el overlay según el render, y la imagen viaja dentro de tu configuración (y de los JSON exportados). PNG ligero, mejor.",
                              "A GIF may render static in the overlay, and the image travels inside your config (and exported JSON). A light PNG is better.")}
                          </span>
                        </div>
                      ) : null}
                    </fieldset>
                  </>
                ) : (
                  <p className="card-note">
                    {L("Nada seleccionado: haz clic en una forma del lienzo o en una capa de la lista.",
                      "Nothing selected: click a shape on the canvas or a layer in the list.")}
                  </p>
                )}
              </aside>
            </div>
            <p className="crosshair-hint" role="status">{toolHint()}</p>
          </div>

          <div className="crosshair-design">
            <div className="crosshair-side">
              <Row label={L("Nombre del diseño", "Design name")} stacked>
                <input className="text-input wide" value={design.name} maxLength={80}
                  aria-label={L("Nombre del diseño", "Design name")}
                  onChange={(e) => commitDesign(
                    { ...design, name: e.target.value }, {}, "design-name")} />
              </Row>
              <Row label={L("Preset", "Preset")} stacked>
                <div className="gaming-actions">
                  <Select label={L("Preset de mira", "Crosshair preset")}
                    value={chosenPreset.id} options={presetOptions}
                    onChange={setPresetSel} />
                  <button type="button" className="tonal-button"
                    onClick={() => applyPreset(chosenPreset)}>
                    {L("Aplicar", "Apply")}
                  </button>
                  <button type="button" className="tonal-button"
                    onClick={() => duplicatePreset(chosenPreset)}>
                    {L("Duplicar", "Duplicate")}
                  </button>
                  {!chosenPreset.id.startsWith("builtin-") ? (
                    <button type="button" className="tonal-button"
                      onClick={() => deletePreset(chosenPreset)}>
                      {L("Borrar preset", "Delete preset")}
                    </button>
                  ) : null}
                </div>
              </Row>
            </div>
            <div className="crosshair-side">
              <div className="gaming-actions">
                <button type="button" className="tonal-button" onClick={saveAsPreset}>
                  {L("Guardar diseño como preset", "Save design as preset")}
                </button>
                <button type="button" className="tonal-button" onClick={exportJson}>
                  {L("Exportar JSON", "Export JSON")}
                </button>
                <button type="button" className="tonal-button" onClick={exportSvg}>
                  {L("Exportar SVG", "Export SVG")}
                </button>
                <button type="button" className="tonal-button"
                  onClick={() => importRef.current?.click()}>
                  {L("Importar JSON/SVG…", "Import JSON/SVG…")}
                </button>
                <input ref={importRef} type="file"
                  accept=".json,.svg,application/json,image/svg+xml"
                  className="crosshair-hidden-input"
                  aria-label={L("Archivo JSON o SVG a importar", "JSON or SVG file to import")}
                  onChange={(e) => {
                    const f = e.target.files?.[0];
                    e.target.value = "";
                    if (f) void f.text().then(importText)
                      .catch(() => setError(L("No se pudo leer el archivo.", "Could not read the file.")));
                  }} />
              </div>
              <details className="gaming-detail">
                <summary>{L("Pegar / copiar JSON o SVG", "Paste / copy JSON or SVG")}</summary>
                <textarea className="crosshair-io" value={ioText} rows={5}
                  aria-label={L("JSON o SVG de la mira", "Crosshair JSON or SVG")}
                  placeholder={L("Pega aquí un diseño exportado (JSON o SVG)…",
                    "Paste an exported design here (JSON or SVG)…")}
                  onChange={(e) => setIoText(e.target.value)} />
                <button type="button" className="tonal-button" disabled={!ioText.trim()}
                  onClick={() => importText(ioText)}>
                  {L("Importar desde el cuadro", "Import from the box")}
                </button>
              </details>
              {error ? <p className="crosshair-error" role="alert">{error}</p> : null}
              {notice ? <p className="card-note" role="status">{notice}</p> : null}
            </div>
          </div>

          <div className="crosshair-add">
            <Row label={L("Añadir capa", "Add layer")}
              hint={L("O dibújala en el lienzo con las herramientas. El trazado se crea con la pluma (P) o el polígono (G).",
                "Or draw it on the canvas with the tools. Paths come from the pen (P) or polygon (G).")}
              stacked>
              <div className="gaming-actions">
                {LAYER_KINDS.filter((kind) => kind !== "path").map((kind) => (
                  <button key={kind} type="button" className="tonal-button"
                    onClick={() => addLayer(kind)}>
                    + {es ? KIND_LABEL[kind][0] : KIND_LABEL[kind][1]}
                  </button>
                ))}
              </div>
            </Row>
            <Row label={L("Generador radial", "Radial generator")}
              hint={L("Añade 3–8 brazos (capas línea rotadas) al diseño actual.",
                "Adds 3–8 arms (rotated line layers) to the current design.")} stacked>
              <div className="crosshair-grid">
                {numField(L("Brazos", "Arms"), radial.arms, 3, 8,
                  (arms) => setRadial({ ...radial, arms }), "")}
                {numField(L("Hueco", "Gap"), radial.gap, 0, 40,
                  (gap) => setRadial({ ...radial, gap }))}
                {numField(L("Longitud", "Length"), radial.length, 2, 60,
                  (length) => setRadial({ ...radial, length }))}
                {numField(L("Grosor", "Thickness"), radial.thickness, 1, 16,
                  (thickness) => setRadial({ ...radial, thickness }))}
              </div>
              <button type="button" className="tonal-button" onClick={addRadial}>
                {L(`Añadir radial de ${radial.arms}`, `Add ${radial.arms}-arm radial`)}
              </button>
            </Row>
          </div>
        </Card>
      </div>

      <Card id="gaming-crosshair-animation"
        title={L("Animación al pulsar", "Click animation")}
        hint={L("La mira se expande (y pulsa si quieres) al pulsar el botón elegido. Solo escucha el botón del ratón: no lee el juego ni inyecta nada. Aun así, algunos juegos y anti-cheat prohíben cualquier overlay, animado o no: revisa las reglas de cada juego antes de usarla.",
          "The crosshair expands (and pulses if you want) when you press the chosen button. It only listens to the mouse button: it does not read the game or inject anything. Even so, some games and anti-cheat forbid any overlay, animated or not: check each game's rules before using it.")}>
        <Row label={L("Animar al pulsar", "Animate on press")}>
          <Toggle label={L("Animación de mira", "Crosshair animation")}
            checked={animation.enabled}
            onChange={(enabled) => onChange({ animation: { ...animation, enabled } })} />
        </Row>
        <Row label={L("Botón", "Button")}>
          <Select label={L("Botón de animación", "Animation button")}
            value={animation.button}
            options={[
              { value: "left", label: L("Izquierdo", "Left") },
              { value: "right", label: L("Derecho", "Right") },
              { value: "middle", label: L("Central", "Middle") },
            ]}
            onChange={(button) => onChange({ animation: { ...animation, button } })} />
        </Row>
        <Row label={L("Expansión", "Expansion")}>
          <Slider label={L("Expansión de la mira", "Crosshair expansion")}
            value={animation.expand} min={0} max={40}
            onChange={(expand) => onChange({ animation: { ...animation, expand } })} />
        </Row>
        <Row label={L("Pulso", "Pulse")}>
          <Toggle label={L("Pulso de mira", "Crosshair pulse")}
            checked={animation.pulse}
            onChange={(pulse) => onChange({ animation: { ...animation, pulse } })} />
        </Row>
        <Row label={L("Duración", "Duration")}>
          <Slider label={L("Duración de la animación", "Animation duration")}
            value={animation.durationMs} min={40} max={1000} unit="ms"
            onChange={(durationMs) => onChange({ animation: { ...animation, durationMs } })} />
        </Row>
      </Card>

      <Card id="gaming-crosshair-games"
        title={L("Atajo de ciclo y preset por juego", "Cycle hotkey and per-game preset")}
        hint={L("El atajo rota entre tus presets (incluidos y tuyos). El preset por juego se aplica cuando ese ejecutable está en primer plano.",
          "The hotkey cycles through your presets (built-in and yours). The per-game preset applies while that executable is in the foreground.")}>
        <Row label={L("Atajo para ciclar presets", "Cycle presets hotkey")} stacked>
          <input className="text-input wide" value={crosshair.cycleHotkey ?? ""}
            placeholder="ctrl+alt+n"
            aria-label={L("Atajo para ciclar presets", "Cycle presets hotkey")}
            onChange={(e) => onChange({ cycleHotkey: e.target.value })} />
        </Row>
        {perGame.map((g) => (
          <Row key={g.exe} label={g.exe}
            hint={allPresets.find((p) => p.id === g.presetId)?.name ?? g.presetId}>
            <button type="button" className="tonal-button"
              onClick={() => onChange({ perGame: perGame.filter((x) => x.exe !== g.exe) })}>
              {L("Borrar", "Delete")}
            </button>
          </Row>
        ))}
        <Row label={L("Añadir juego", "Add game")} stacked>
          <div className="gaming-actions">
            <input className="text-input" value={gameExe} placeholder="juego.exe"
              aria-label={L("Ejecutable del juego", "Game executable")}
              onChange={(e) => setGameExe(e.target.value)} />
            <Select label={L("Preset para el juego", "Preset for the game")}
              value={gamePreset} options={presetOptions} onChange={setGamePreset} />
            <button type="button" className="tonal-button" disabled={!gameExe.trim()}
              onClick={() => {
                const exe = gameExe.trim().split(/[\\/]/).pop() ?? "";
                if (!exe) return;
                onChange({
                  perGame: [
                    ...perGame.filter((g) => g.exe.toLowerCase() !== exe.toLowerCase()),
                    { exe, presetId: gamePreset },
                  ],
                });
                setGameExe("");
              }}>
              {L("Añadir", "Add")}
            </button>
          </div>
        </Row>
      </Card>
    </>
  );
}
