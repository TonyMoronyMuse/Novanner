// 0.8.1: sin destello al abrir Configuración.
//
// La paleta activa la inyecta el lado nativo antes de que la
// página pinte (`theme_init_script` en src-tauri: variables
// --m3-* en :root). Esto es el respaldo por si esa inyección
// no llegara: la última paleta que la ventana usó queda
// guardada y se aplica antes del primer render, en vez de
// pintar ~1 s con la paleta por defecto azul/gris de
// styles.css hasta que `scheme_preview` responde. Si la
// inyección nativa ya puso las variables, no se toca nada:
// la suya es la paleta de hoy, la guardada puede ser de
// ayer (fondo cambiado con Configuración cerrada).

const CLAVE = "novanner-paleta";

/** Las variables CSS de una paleta, como las pone App.tsx. */
export function varsDePaleta(palette: Record<string, string>): Record<string, string> {
  const vars: Record<string, string> = {};
  for (const [role, colour] of Object.entries(palette)) {
    if (!/^#[0-9a-fA-F]{6}$/.test(colour)) continue;
    vars[`--m3-${role.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`] = colour;
  }
  return vars;
}

function esClara(surface: string | undefined): boolean {
  const hex = surface?.replace("#", "");
  if (!hex || hex.length !== 6) return false;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.5;
}

/** Guarda la paleta en uso para la próxima apertura. */
export function guardarPaleta(palette: Record<string, string>): void {
  try {
    localStorage.setItem(CLAVE, JSON.stringify(palette));
  } catch {
    // Sin almacenamiento no pasa nada: manda la inyección nativa.
  }
}

/**
 * Aplica la paleta guardada si el lado nativo no inyectó ya
 * la suya. Se llama en main.tsx antes de montar React.
 */
export function aplicarPaletaGuardada(): void {
  try {
    const root = document.documentElement;
    if (root.style.getPropertyValue("--m3-surface")) return;
    const guardada = localStorage.getItem(CLAVE);
    if (!guardada) return;
    const palette = JSON.parse(guardada) as Record<string, string>;
    const vars = varsDePaleta(palette);
    if (!vars["--m3-surface"]) return;
    for (const [name, colour] of Object.entries(vars)) {
      root.style.setProperty(name, colour);
    }
    const scheme = esClara(palette.surface) ? "light" : "dark";
    root.dataset.scheme = scheme;
    root.style.colorScheme = scheme;
  } catch {
    // Una paleta guardada corrupta no debe impedir abrir.
  }
}
