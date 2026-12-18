import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// Novanner by TonyMorony is a renamed fork of Norbanner (MIT). Every
// user-visible string must say Novanner; "Norbanner" may only remain in
// credits, the ft migration, plugin aliases and internal names. The
// installer/uninstaller must never touch the original Norbanner's
// process, folders or registry key (the ft's are fair game: it is
// migrated and replaced).

const root = new URL("../../../", import.meta.url);
const read = (path) => readFileSync(new URL(path, root), "utf8");

test("settings window title says Novanner", () => {
  const html = read("apps/settings/index.html");
  assert.match(html, /<title>Novanner/);
  assert.doesNotMatch(html, /<title>Norbanner/);
});

test("Star Play answer says NOVANNER, not NORBANNER", () => {
  const overlay = read("apps/shell/src/modules/overlay.rs");
  assert.match(overlay, /"NOVANNER"/);
  assert.doesNotMatch(overlay, /"NORBANNER"/);
});

test("visible errors say Novanner is not running", () => {
  for (const path of [
    "apps/settings/src-tauri/src/main.rs",
    "apps/shell/src/main.rs",
  ]) {
    const source = read(path);
    assert.match(source, /Novanner is not running/, path);
    assert.doesNotMatch(source, /Norbanner is not running/, path);
  }
});

test("shell UI strings carry no Norbanner branding", () => {
  assert.doesNotMatch(read("apps/shell/src/strings.rs"), /Norbanner/);
  assert.match(
    read("apps/shell/src/modules/bar.rs"),
    /DESKTOP_LABEL: &str = "Novanner"/,
  );
  assert.match(
    read("apps/shell/src/modules/update.rs"),
    /format!\("Novanner \{version\}"\)/,
  );
});

test("about text credits Norbanner without branding Novanner as it", () => {
  for (const [path, credit] of [
    ["apps/settings/src/i18n/en.json", "based on Norbanner"],
    ["apps/settings/src/i18n/es.json", "basada en Norbanner"],
  ]) {
    const about = JSON.parse(read(path)).aboutBody;
    assert.match(about, /^Novanner by TonyMorony/, path);
    assert.ok(about.includes(credit), path);
    assert.equal(about.split("Norbanner").length - 1, 1, path);
  }
});

test("plugin list lives in Novanner's folder, not the original's", () => {
  const plugins = read("crates/norbanner-shell/src/plugins.rs");
  assert.match(plugins, /\.join\("Novanner"\)/);
  // One read-only legacy copy is allowed (0.4.0: the list used to live
  // in the original's folder by mistake); writing/removing there is not.
  assert.equal(plugins.split('.join("Norbanner")').length - 1, 1);
  assert.doesNotMatch(plugins, /remove_(file|dir)[^\n]*legacy|write\(&legacy/);
});

// A line that stops, deletes or executes something must never name the
// original Norbanner exactly. NorbannerFtTonyMorony / norbanner-ft.exe
// (the previous ft app, migrated and replaced) do not match these.
const DANGEROUS_ACTION =
  /RmDir|DeleteRegKey|DeleteRegValue|Delete |taskkill|KillProcess|FindProcess|ExecWait|RunAsUser|Remove-Item|Unregister-ScheduledTask/;
const ORIGINAL_NAME =
  /\\Norbanner["\\]|Software\\Norbanner"|"norbanner\.exe"|\\norbanner\.exe/;

test("no installer script touches the original Norbanner", () => {
  for (const path of [
    "installer-novanner/installer.nsi",
    "installer-novanner/migrate-from-ft.ps1",
    "apps/settings/src-tauri/installer/installer.nsi",
    "apps/settings/src-tauri/installer/hooks.nsh",
  ]) {
    for (const [index, line] of read(path).split(/\r?\n/).entries()) {
      if (DANGEROUS_ACTION.test(line)) {
        assert.doesNotMatch(
          line,
          ORIGINAL_NAME,
          `${path}:${index + 1}: ${line.trim()}`,
        );
      }
    }
  }
});

test("Tauri installer hooks use Novanner's own names", () => {
  const hooks = read("apps/settings/src-tauri/installer/hooks.nsh");
  assert.match(hooks, /RmDir \/r "\$LOCALAPPDATA\\Novanner"/);
  assert.match(hooks, /DeleteRegKey HKCU "Software\\NovannerByTonyMorony"/);
  assert.doesNotMatch(hooks, /norbanner\.exe|NORBANNER/);
});
