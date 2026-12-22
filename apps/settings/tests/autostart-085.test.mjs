import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (rel) => readFileSync(new URL(rel, import.meta.url), "utf8");

test("0.8.5 autostart: tarea + respaldo Run, reparación respetando el apagado", () => {
  const autostart = read("../../../crates/norbanner-shell/src/autostart.rs");
  // Dos registros siempre que el ajuste está encendido: la tarea ya
  // no borra el respaldo Run al registrarse.
  assert.match(autostart, /register_task\(exe, sid\)/);
  assert.match(autostart, /set_run_value\(exe\)\?;\s+set_startup_approved\(\)\?;/);
  assert.doesNotMatch(autostart, /delete_run_value\(\)\?;\s*\}\s*\}\s*None/);
  // Verificación/reparación con marcador tri-estado: apagado
  // explícito en Configuración nunca se reactiva.
  assert.match(autostart, /fn marker_state\(\) -> Option<bool>/);
  assert.match(autostart, /explicit_off = observed\.marker == Some\(false\)/);
  assert.match(autostart, /pub fn verify_and_repair\(exe: &str\)/);
  assert.match(autostart, /tarea de inicio deshabilitada, reactivada/);
  assert.match(autostart, /respaldo Run ausente, restaurado/);
  assert.match(autostart, /prioridad de la tarea no era normal, corregida/);
  // Prioridad normal, sin retraso, argumento de arranque en ambos.
  assert.match(autostart, /<Priority>7<\/Priority>/);
  assert.match(autostart, /<Arguments>--inicio-automatico<\/Arguments>/);
  assert.match(autostart, /\{LAUNCH_ARG\}/);
  // Log diagnóstico sin datos personales (sin rutas ni cuentas).
  assert.match(autostart, /inicio automático: reparado: \{\}/);
  assert.match(autostart, /apagado en Configuración; no se reactiva solo/);
});

test("0.8.5 segunda copia del autostart sale en silencio", () => {
  const main = read("../../../apps/shell/src/main.rs");
  assert.match(main, /arg == autostart::LAUNCH_ARG/);
  assert.match(main, /la segunda copia sale sin abrir el lanzador/);
  // El arranque diferido verifica sin bloquear la primera pintura.
  const app = read("../../../apps/shell/src/app.rs");
  assert.match(app, /autostart-verify/);
  assert.match(app, /autostart::migrate/);
});

test("0.8.5 estado visible en Configuración › General", () => {
  const backend = read("../src-tauri/src/main.rs");
  assert.match(backend, /async fn get_autostart_status\(\)/);
  assert.match(backend, /verify_and_repair\(&shell\.to_string_lossy\(\)\)/);
  const app = read("../src/App.tsx");
  assert.match(app, /autostartStatus\.taskOk && autostartStatus\.runOk/);
  assert.match(app, /t\.autostartOkHint/);
  assert.match(app, /t\.autostartOffHint/);
  assert.match(app, /t\.autostartRepaired/);
  for (const lang of ["es", "en", "fr", "pt", "zh", "hi", "ar", "bn"]) {
    const texts = JSON.parse(read(`../src/i18n/${lang}.json`));
    for (const key of ["autostartOkHint", "autostartOffHint", "autostartProblemHint", "autostartRepaired"]) {
      assert.ok(texts[key], `${lang}.${key}`);
    }
  }
});

test("0.8.5 instalador deja el autostart correcto sin reactivar el apagado", () => {
  const nsi = read("../../../installer-novanner/installer.nsi");
  assert.match(nsi, /-Phase DetectNovannerAutostart/);
  assert.match(nsi, /\$\{If\} \$NovannerAutostart == 4/);
  assert.match(nsi, /ExecWait '"\$INSTDIR\\novanner\.exe" --autostart off'/);
  assert.match(nsi, /ExecWait '"\$INSTDIR\\novanner\.exe" --autostart on'/);
  // Casilla Ejecutar marcada y payload solo pagina-web/aplicacion.
  assert.doesNotMatch(nsi, /!define MUI_FINISHPAGE_RUN_NOTCHECKED/);
  assert.match(nsi, /plugins\\pagina-web/);
  assert.match(nsi, /plugins\\aplicacion/);
  assert.doesNotMatch(nsi, /plugins\\ft/);
  const ps1 = read("../../../installer-novanner/migrate-from-ft.ps1");
  assert.match(ps1, /"DetectNovannerAutostart"/);
  assert.match(ps1, /if \(\$marker -eq 0\) \{ exit 4 \}/);
});
