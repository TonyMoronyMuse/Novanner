import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (rel) => readFileSync(new URL(rel, import.meta.url), "utf8");

test("0.8.1 menú contextual: una sección con encabezado por categoría", () => {
  const menu = read("../src/MenuContextual.tsx");
  // Cada grupo es su propia tarjeta de sección, con su
  // descripción y la cuenta de visibles; ya no titulillos
  // dentro de una lista larga.
  assert.match(menu, /id=\{`menu-contextual-\$\{group\.id\}`\}/);
  assert.match(menu, /title=\{es \? group\.es : group\.en\}/);
  assert.match(menu, /hintEs/);
  assert.match(menu, /de \$\{entries\.length\} visibles/);
  assert.doesNotMatch(menu, /menu-group-title/);
  // Interruptores y desactivadas al final de su grupo, como
  // estaban.
  assert.match(menu, /ordenarEntradasMenu\(/);
  assert.match(menu, /<Toggle label=\{label\} checked=\{!hidden\.has\(entry\.id\)\}/);
  // El buscador salta a la sección del grupo.
  const app = read("../src/App.tsx");
  assert.match(app, /target: `menu-contextual-\$\{group\.id\}`/);
  assert.match(app, /target: "menu-contextual-externas"/);
});

test("0.8.1 Defender: metadatos completos en los tres exe", () => {
  const shellBuild = read("../../../apps/shell/build.rs");
  for (const key of ["CompanyName", "LegalCopyright", "InternalName", "OriginalFilename"]) {
    assert.match(shellBuild, new RegExp(`resources\\.set\\("${key}"`), key);
  }
  const helperBuild = read("../../../crates/novanner-performance/build.rs");
  assert.match(helperBuild, /set_icon/);
  assert.match(helperBuild, /"CompanyName", "TonyMorony"/);
  assert.match(helperBuild, /"OriginalFilename", "novanner-performance-helper\.exe"/);
  const settingsCargo = read("../src-tauri/Cargo.toml");
  assert.match(settingsCargo, /authors = \["TonyMorony"\]/);
  assert.match(settingsCargo, /description = "Configuracion de Novanner/);
});

test("0.8.1 exe presente y acceso de Inicio garantizados", () => {
  const nsi = read("../../../installer-novanner/installer.nsi");
  // El instalador verifica el exe principal tras copiarlo.
  assert.match(nsi, /\$\{IfNot\} \$\{FileExists\} "\$INSTDIR\\novanner\.exe"/);
  // Acceso de la app en Inicio, con su icono, además de
  // Configuración y Desinstalar.
  assert.match(
    nsi,
    /CreateShortcut "\$SMPROGRAMS\\\$\{PRODUCT\}\\\$\{PRODUCT\}\.lnk" "\$INSTDIR\\novanner\.exe" "" "\$INSTDIR\\novanner\.exe" 0/,
  );
  assert.match(nsi, /Configuración\.lnk/);
  assert.match(nsi, /Desinstalar\.lnk/);
  // Configuración repara el acceso si falta y deja diagnóstico
  // en el log si el exe no está (cuarentena).
  const main = read("../src-tauri/src/main.rs");
  assert.match(main, /fn asegurar_acceso_inicio\(\)/);
  assert.match(main, /Novanner by TonyMorony\.lnk/);
  assert.match(main, /cuarentena/);
  const guard = read("../../../apps/shell/src/guard.rs");
  assert.match(guard, /novanner\.exe ya no existe/);
  // Nada borra el exe instalado salvo el desinstalador.
  assert.doesNotMatch(nsi, /Delete "\$INSTDIR\\novanner\.exe"/);
});
