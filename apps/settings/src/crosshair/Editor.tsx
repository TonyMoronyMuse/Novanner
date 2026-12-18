import { useMemo, useRef, useState } from "react";
import { Card, ColourInput, Row, Select, Slider, Toggle } from "../controls";
import {
  builtinPresets, cloneDesign, ensureDesign, makeId, makeLayer,
  parseImport, radialLayers, serializeExport,
  DEFAULT_ANIMATION, LAYER_KINDS, MAX_ASSET_BYTES, MAX_LAYERS,
  type CrosshairConfig, type CrosshairDesign, type CrosshairLayer,
  type LayerKind,
} from "./model";

/** Editor de mira por capas: vista previa SVG en vivo, capas,
 *  generador radial, presets propios, importar/exportar JSON,
 *  animación al pulsar y preset por juego. Todo el estado vive en
 *  config.gaming.crosshair; aquí solo hay estado de la sesión. */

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
};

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
  }
}

export function CrosshairPreview({ design, bg, zoom, selectedId }: {
  design: CrosshairDesign;
  bg: "dark" | "light" | "grid";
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
      {design.layers.filter((l) => l.visible).map((l) => (
        <g key={l.id} opacity={l.opacity}
          transform={`translate(${l.x} ${l.y}) rotate(${l.rotation}) scale(${l.scale})`}
          style={l.glow > 0
            ? { filter: `drop-shadow(0 0 ${l.glow}px ${l.color})` }
            : undefined}>
          <LayerShape l={l} />
          {l.id === selectedId ? (
            <circle r={Math.max(l.width, l.height) / 2 + l.gap + 8}
              className="crosshair-selected-ring" />
          ) : null}
        </g>
      ))}
    </svg>
  );
}

export default function CrosshairEditor({ es, crosshair, onChange }: {
  es: boolean;
  crosshair: CrosshairConfig;
  onChange: (patch: Partial<CrosshairConfig>) => void;
}) {
  const L = (esText: string, enText: string) => (es ? esText : enText);
  const design = ensureDesign(crosshair);
  const userPresets = crosshair.presets ?? [];
  const builtins = useMemo(() => builtinPresets(), []);
  const allPresets = [...builtins, ...userPresets];
  const animation = { ...DEFAULT_ANIMATION, ...crosshair.animation };
  const perGame = crosshair.perGame ?? [];

  const [bg, setBg] = useState<"dark" | "light" | "grid">("dark");
  const [zoom, setZoom] = useState(2);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [presetSel, setPresetSel] = useState(crosshair.activePresetId || "builtin-clasica");
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [ioText, setIoText] = useState("");
  const [radial, setRadial] = useState({ arms: 4, gap: 4, length: 10, thickness: 2 });
  const [gameExe, setGameExe] = useState("");
  const [gamePreset, setGamePreset] = useState("builtin-clasica");
  const importRef = useRef<HTMLInputElement>(null);
  const imageRef = useRef<HTMLInputElement>(null);

  const selected = design.layers.find((l) => l.id === selectedId)
    ?? design.layers[design.layers.length - 1] ?? null;

  const setDesign = (next: CrosshairDesign, extra: Partial<CrosshairConfig> = {}) => {
    setError(null);
    onChange({ design: next, ...extra });
  };
  const setLayers = (layers: CrosshairLayer[]) =>
    setDesign({ ...design, layers });
  const updateLayer = (id: string, patch: Partial<CrosshairLayer>) =>
    setLayers(design.layers.map((l) => (l.id === id ? { ...l, ...patch } : l)));

  const roomFor = (n: number) => {
    if (design.layers.length + n > MAX_LAYERS) {
      setError(L(`Máximo ${MAX_LAYERS} capas por diseño.`,
        `At most ${MAX_LAYERS} layers per design.`));
      return false;
    }
    return true;
  };

  const addLayer = (kind: LayerKind) => {
    if (!roomFor(1)) return;
    const layer = makeLayer(kind, {
      name: `${es ? KIND_LABEL[kind][0] : KIND_LABEL[kind][1]} ${design.layers.length + 1}`,
      color: selected?.color ?? "#00FF66",
    });
    setLayers([...design.layers, layer]);
    setSelectedId(layer.id);
  };

  const addRadial = () => {
    if (!roomFor(radial.arms)) return;
    const layers = radialLayers({
      ...radial,
      color: selected?.color ?? "#00FF66",
      opacity: selected?.opacity ?? 1,
      namePrefix: L("Brazo", "Arm"),
    });
    setLayers([...design.layers, ...layers]);
    setSelectedId(layers[0].id);
  };

  const moveLayer = (id: string, dir: 1 | -1) => {
    const i = design.layers.findIndex((l) => l.id === id);
    const j = i + dir;
    if (i < 0 || j < 0 || j >= design.layers.length) return;
    const layers = [...design.layers];
    [layers[i], layers[j]] = [layers[j], layers[i]];
    setLayers(layers);
  };

  const duplicateLayer = (l: CrosshairLayer) => {
    if (!roomFor(1)) return;
    const copy = { ...l, id: makeId("layer"), name: `${l.name} ${L("copia", "copy")}` };
    const i = design.layers.findIndex((x) => x.id === l.id);
    const layers = [...design.layers];
    layers.splice(i + 1, 0, copy);
    setLayers(layers);
    setSelectedId(copy.id);
  };

  const applyPreset = (preset: CrosshairDesign) => {
    setDesign(cloneDesign(preset), { activePresetId: preset.id });
    setSelectedId(null);
    setNotice(L(`Preset «${preset.name}» aplicado. Editarlo no toca el preset guardado.`,
      `Preset "${preset.name}" applied. Editing it does not touch the saved preset.`));
  };

  const saveAsPreset = () => {
    const preset: CrosshairDesign = {
      ...cloneDesign(design), id: makeId("preset"),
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
      ...cloneDesign(preset),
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

  const exportDesign = () => {
    const text = serializeExport(design);
    setIoText(text);
    const url = URL.createObjectURL(new Blob([text], { type: "application/json" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = `${design.name.replace(/[^\w-]+/g, "-") || "mira"}.json`;
    a.click();
    URL.revokeObjectURL(url);
    setNotice(L("JSON exportado (también queda en el cuadro de abajo para copiar).",
      "JSON exported (it is also in the box below to copy)."));
  };

  const importText = (text: string) => {
    const result = parseImport(text);
    if (!result.ok || !result.design) {
      setError(`${L("Importación rechazada", "Import rejected")}: ${result.errors.join("; ")}`);
      return;
    }
    const imported = result.design;
    const collides = imported.id.startsWith("builtin-")
      || allPresets.some((p) => p.id === imported.id);
    setDesign(
      collides ? { ...imported, id: makeId("design") } : imported,
      { activePresetId: "" },
    );
    setSelectedId(null);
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
    const reader = new FileReader();
    reader.onload = () => {
      updateLayer(selected.id, {
        assetData: String(reader.result ?? ""), assetName: file.name,
      });
      setNotice(file.type === "image/gif"
        ? L("GIF cargado: según el render del overlay puede verse estático (primer fotograma) y pesa en la configuración; PNG es lo recomendado.",
            "GIF loaded: depending on the overlay renderer it may show static (first frame) and it bloats the config; PNG is recommended.")
        : L(`Imagen «${file.name}» cargada en la capa.`, `Image "${file.name}" loaded into the layer.`));
    };
    reader.onerror = () => setError(L("No se pudo leer la imagen.", "Could not read the image."));
    reader.readAsDataURL(file);
  };

  const field = (label: string, control: React.ReactNode) => (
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

  return (
    <>
      <Card id="gaming-crosshair-editor"
        title={L("Editor de mira por capas", "Layered crosshair editor")}
        hint={L("Diseño propio de Novanner: capas que se dibujan en orden (la última, encima). Se guarda en tu configuración; nada se sube a ningún sitio.",
          "Novanner's own design: layers drawn in order (last one on top). Saved in your config; nothing is uploaded anywhere.")}>
        <div className="crosshair-top">
          <div className="crosshair-preview-wrap">
            <CrosshairPreview design={design} bg={bg} zoom={zoom}
              selectedId={selected?.id ?? null} />
            <div className="crosshair-preview-controls">
              <Select label={L("Fondo de la vista previa", "Preview background")}
                value={bg}
                options={[
                  { value: "dark", label: L("Oscuro", "Dark") },
                  { value: "light", label: L("Claro", "Light") },
                  { value: "grid", label: L("Cuadrícula", "Grid") },
                ]}
                onChange={setBg} />
              <Slider label={L("Zoom de la vista previa", "Preview zoom")}
                value={zoom} min={1} max={6} unit="×" onChange={setZoom} />
            </div>
          </div>
          <div className="crosshair-side">
            <Row label={L("Nombre del diseño", "Design name")} stacked>
              <input className="text-input wide" value={design.name} maxLength={80}
                aria-label={L("Nombre del diseño", "Design name")}
                onChange={(e) => setDesign({ ...design, name: e.target.value })} />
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
            <div className="gaming-actions">
              <button type="button" className="tonal-button" onClick={saveAsPreset}>
                {L("Guardar diseño como preset", "Save design as preset")}
              </button>
              <button type="button" className="tonal-button" onClick={exportDesign}>
                {L("Exportar JSON", "Export JSON")}
              </button>
              <button type="button" className="tonal-button"
                onClick={() => importRef.current?.click()}>
                {L("Importar JSON…", "Import JSON…")}
              </button>
              <input ref={importRef} type="file" accept=".json,application/json"
                className="crosshair-hidden-input"
                aria-label={L("Archivo JSON a importar", "JSON file to import")}
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  e.target.value = "";
                  if (f) void f.text().then(importText)
                    .catch(() => setError(L("No se pudo leer el archivo.", "Could not read the file.")));
                }} />
            </div>
            <details className="gaming-detail">
              <summary>{L("Pegar / copiar JSON", "Paste / copy JSON")}</summary>
              <textarea className="crosshair-io" value={ioText} rows={5}
                aria-label={L("JSON de la mira", "Crosshair JSON")}
                placeholder={L("Pega aquí un diseño exportado…", "Paste an exported design here…")}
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

        <Row label={L("Añadir capa", "Add layer")} stacked>
          <div className="gaming-actions">
            {LAYER_KINDS.map((kind) => (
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

        <div className="crosshair-layers" role="listbox"
          aria-label={L("Capas de la mira", "Crosshair layers")}>
          {[...design.layers].reverse().map((l) => (
            <div key={l.id} role="option" aria-selected={selected?.id === l.id}
              className="crosshair-layer-row"
              data-selected={selected?.id === l.id || undefined}
              data-hidden={!l.visible || undefined}>
              <button type="button" className="crosshair-layer-name"
                onClick={() => setSelectedId(l.id)}>
                {l.name} <span>({es ? KIND_LABEL[l.kind][0] : KIND_LABEL[l.kind][1]})</span>
              </button>
              <button type="button" className="crosshair-mini"
                aria-label={`${l.visible ? L("Ocultar", "Hide") : L("Mostrar", "Show")} ${l.name}`}
                onClick={() => updateLayer(l.id, { visible: !l.visible })}>
                {l.visible ? "◉" : "○"}
              </button>
              <button type="button" className="crosshair-mini"
                aria-label={`${L("Subir", "Move up")} ${l.name}`}
                onClick={() => moveLayer(l.id, 1)}>↑</button>
              <button type="button" className="crosshair-mini"
                aria-label={`${L("Bajar", "Move down")} ${l.name}`}
                onClick={() => moveLayer(l.id, -1)}>↓</button>
              <button type="button" className="crosshair-mini"
                aria-label={`${L("Duplicar", "Duplicate")} ${l.name}`}
                onClick={() => duplicateLayer(l)}>⧉</button>
              <button type="button" className="crosshair-mini"
                aria-label={`${L("Borrar", "Delete")} ${l.name}`}
                disabled={design.layers.length <= 1}
                onClick={() => setLayers(design.layers.filter((x) => x.id !== l.id))}>✕</button>
            </div>
          ))}
        </div>
        <p className="card-note">
          {L("La lista va de arriba (encima de todo) a abajo. ↑ sube la capa sobre las demás.",
            "The list runs top (drawn on top) to bottom. ↑ raises the layer above the others.")}
        </p>

        {selected ? (
          <div className="crosshair-props">
            <Row label={`${L("Capa", "Layer")}: ${selected.name}`} stacked>
              <input className="text-input wide" value={selected.name} maxLength={80}
                aria-label={L("Nombre de la capa", "Layer name")}
                onChange={(e) => updateLayer(selected.id, { name: e.target.value })} />
            </Row>
            <div className="crosshair-grid">
              {field(L("Color", "Color"), (
                <ColourInput label={L("Color de la capa", "Layer color")}
                  value={selected.color}
                  onChange={(color) => updateLayer(selected.id, { color })} />
              ))}
              {field(L("Color de contorno", "Outline color"), (
                <ColourInput label={L("Color de contorno", "Outline color")}
                  value={selected.outlineColor}
                  onChange={(outlineColor) => updateLayer(selected.id, { outlineColor })} />
              ))}
              {numField(L("Opacidad", "Opacity"), selected.opacity * 100, 0, 100,
                (v) => updateLayer(selected.id, { opacity: v / 100 }), "%")}
              {numField(L("Contorno", "Outline"), selected.outlineWidth, 0, 12,
                (outlineWidth) => updateLayer(selected.id, { outlineWidth }))}
              {numField(L("Resplandor (glow)", "Glow"), selected.glow, 0, 24,
                (glow) => updateLayer(selected.id, { glow }))}
              {numField(L("Rotación", "Rotation"), selected.rotation, -180, 180,
                (rotation) => updateLayer(selected.id, { rotation }), "°")}
              {numField(L("Escala", "Scale"), selected.scale * 100, 10, 400,
                (v) => updateLayer(selected.id, { scale: v / 100 }), "%")}
              {numField("X", selected.x, -200, 200,
                (x) => updateLayer(selected.id, { x }))}
              {numField("Y", selected.y, -200, 200,
                (y) => updateLayer(selected.id, { y }))}
              {numField(L("Ancho", "Width"), selected.width, 0, 256,
                (width) => updateLayer(selected.id, { width }))}
              {numField(L("Alto", "Height"), selected.height, 0, 256,
                (height) => updateLayer(selected.id, { height }))}
              {numField(L("Grosor", "Thickness"), selected.thickness, 0, 32,
                (thickness) => updateLayer(selected.id, { thickness }))}
              {numField(
                selected.kind === "arc"
                  ? L("Apertura del arco", "Arc opening")
                  : L("Hueco", "Gap"),
                selected.gap, 0, selected.kind === "arc" ? 350 : 120,
                (gap) => updateLayer(selected.id, { gap }),
                selected.kind === "arc" ? "°" : "px")}
              {selected.kind === "text"
                ? numField(L("Tamaño de fuente", "Font size"), selected.fontSize, 8, 96,
                    (fontSize) => updateLayer(selected.id, { fontSize }))
                : null}
            </div>
            {selected.kind === "text" ? (
              <Row label={L("Texto / emoji", "Text / emoji")} stacked>
                <input className="text-input wide" value={selected.text} maxLength={64}
                  aria-label={L("Texto de la capa", "Layer text")}
                  onChange={(e) => updateLayer(selected.id, { text: e.target.value })} />
              </Row>
            ) : null}
            {selected.kind === "image" ? (
              <Row label={L("Imagen PNG/GIF (máx. 2 MB)", "PNG/GIF image (max 2 MB)")}
                hint={selected.assetName
                  ? `${L("Actual", "Current")}: ${selected.assetName}`
                  : L("Sin imagen todavía: se ve el marco punteado en la vista previa.",
                      "No image yet: the preview shows a dashed frame.")}
                stacked>
                <div className="gaming-actions">
                  <button type="button" className="tonal-button"
                    onClick={() => imageRef.current?.click()}>
                    {L("Elegir imagen…", "Choose image…")}
                  </button>
                  {selected.assetData ? (
                    <button type="button" className="tonal-button"
                      onClick={() => updateLayer(selected.id, { assetData: "", assetName: "" })}>
                      {L("Quitar imagen", "Remove image")}
                    </button>
                  ) : null}
                </div>
                <input ref={imageRef} type="file" accept="image/png,image/gif"
                  className="crosshair-hidden-input"
                  aria-label={L("Imagen de la capa", "Layer image")}
                  onChange={(e) => {
                    const f = e.target.files?.[0];
                    e.target.value = "";
                    if (f) onImageFile(f);
                  }} />
                <p className="card-note">
                  {L("⚠ Un GIF puede verse estático en el overlay según el render, y la imagen viaja dentro de tu configuración (y de los JSON exportados). PNG ligero, mejor.",
                    "⚠ A GIF may render static in the overlay, and the image travels inside your config (and exported JSON). A light PNG is better.")}
                </p>
              </Row>
            ) : null}
          </div>
        ) : null}
      </Card>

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
