//! Web plugins (fork ft TonyMorony): HTML/JS widgets in WebView2 cards.
//!
//! A plugin is a folder under `%APPDATA%\Novanner\plugins\`
//! with a `manifest.json` and an HTML entry point. A desktop widget of
//! kind `plugin` names the folder in its `plugin` field; the shell draws
//! the native card and, for HTML/app plugins, its grip strip, and this
//! host keeps a WebView2 overlay window over the rest of the card.
//! Since 0.6.8 a `tipo: "web"` card has NO grip strip at all (Tony: the
//! red-dot + "Página web" band over the page was in the way): the page
//! fills the whole card and the card moves from edit mode, where the
//! overlay is click-through and the whole card drags. The overlay is *unowned*
//! and activatable (ft.10): clicking it gives the WebView2 real
//! keyboard focus, and because no desktop layer owns it, activating it
//! cannot raise a full-screen layer and leave a monitor black (ft.9's
//! `WS_EX_NOACTIVATE` fixed the black monitor but killed typing). While
//! it is not the foreground window it is sunk back to just in front of
//! its desktop layer, behind applications.
//! While the desktop is edited, overlays hide behind the native
//! card's marker (0.6.9): ft.14 kept them visible click-through, but
//! the 0.6.8 typing pause skipped the focused card's z-order sink,
//! so that card stayed live above the raised editor layer and its
//! bar while unfocused cards sank behind the marker (Tony's 0.6.8
//! screenshot). Hiding the window keeps page, session and scroll;
//! the marker names the plugin itself, never a generic 'Plugin web'
//! (the ft.13 placeholder Tony rejected), and drag/resize stay
//! native on the whole card. While covered they hide too.
//!
//! The bridge is `window.Novanner` (alias `window.NorbannerFt` for migrated plugins) (see `docs/PLUGINS.md`): theme,
//! persistent per-instance config (each placed widget is an instance
//! with its own `instancias\<instancia>.json`, so several *Página web*
//! cards show different pages; the WebView2 profile stays shared per
//! plugin, one login), and permission-gated actions
//! (`lanzar-app`, `leer-archivo`, `escribir-archivo` with
//! `rutasPermitidas` prefixes). Dropping a new folder in `plugins\`
//! makes it appear in the editor toolbar without restarting; editing a
//! plugin's files reloads its card.
//!
//! A manifest with `"tipo": "web"` is a native web view instead: the
//! shell renders the page itself in a WebView2 filling the card, as a
//! top-level navigation (no iframe, so sites that send
//! `X-Frame-Options` / CSP `frame-ancestors` still load), and since
//! 0.6.6 the only chrome over it is a discreet ⚙ button in the
//! top-right corner. Clicking it opens a styled native settings
//! panel (address, reload, real WebView2 zoom, open in browser, pin
//! or hide the ⚙ button, download aviso) floating over the page,
//! which never moves. Before 0.6.6 that was a full-width control bar
//! with a hamburger (0.5.1–0.6.5); Tony found it ugly and cramped
//! and asked for the ⚙ + panel instead. The page keeps a persistent
//! profile in the one shared WebView2 environment (0.6.1), so logins
//! survive restarts.
//!
//! A manifest with `"tipo": "app"` (ft.11, needs the `incrustar-app`
//! permission) is an installed application in the card, and since
//! ft.15 it is 100% native: NO WebView2, no HTML, no browser menu
//! (Tony: "no tiene nada que ver con un navegador"). The shell draws
//! the selector and the control bar with native Win32 controls in
//! the theme's colours, and embeds the app's real window fitted to
//! the card (interactive; the bar hides to a hover strip, ft.16)
//! or shows a live DWM thumbnail when
//! the app resists embedding. See `plugin_app.rs`.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs,
    num::NonZeroIsize,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{Receiver, Sender, channel},
    time::{Duration, Instant, SystemTime},
};

use serde::Deserialize;
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::Gdi::{
            AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
            BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW,
            CreatePen, CreateRoundRectRgn, CreateSolidBrush, DIB_RGB_COLORS, DT_CENTER,
            DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, FillRect, GetDC,
            InvalidateRect, PS_SOLID, ReleaseDC, RoundRect, RDW_ALLCHILDREN, RDW_ERASE,
            RDW_INVALIDATE, RedrawWindow, SRCCOPY, SelectObject, SetBkColor, SetBkMode,
            SetTextColor, SetWindowRgn, TRANSPARENT,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED},
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, GetFocus, ReleaseCapture, SetCapture, TME_LEAVE,
                TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE, VK_LBUTTON, VK_RETURN,
            },
            WindowsAndMessaging::{
                AppendMenuW, BS_OWNERDRAW, CS_HREDRAW, CS_VREDRAW, CallWindowProcW,
                CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
                GW_HWNDNEXT, GW_HWNDPREV, GWL_EXSTYLE, GWLP_WNDPROC, GetCursorPos, GetDlgCtrlID,
                GetForegroundWindow, GetWindow, GetWindowLongPtrW, GetWindowTextW, HTCLIENT,
                HTTRANSPARENT, HWND_TOP, IsWindowVisible, LB_ADDSTRING, LB_GETCURSEL,
                LB_RESETCONTENT, MF_CHECKED, MF_SEPARATOR, MF_STRING, RegisterClassW, SW_HIDE,
                SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
                SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
                ShowWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, ULW_ALPHA,
                UpdateLayeredWindow, WM_ACTIVATE, WM_CAPTURECHANGED, WM_COMMAND, WM_CTLCOLORBTN,
                WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DRAWITEM,
                WM_ERASEBKGND, WM_GETFONT, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
                WM_NCHITTEST, WM_RBUTTONUP, WM_SETFONT, WNDCLASSW, WNDPROC, WS_BORDER, WS_CHILD,
                WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
                WS_POPUP, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{PCWSTR, w},
};
use wry::{
    MemoryUsageLevel, NewWindowResponse, PageLoadEvent, Rect as WryRect, WebContext, WebView,
    WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
    raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
    },
};

/// Height of the native grip strip at the top of a plugin card (logical
/// pixels): the shell draws the plugin's name there and dragging it moves
/// the widget; the web view covers the rest. HTML and app cards keep it;
/// web cards lost it in 0.6.8 (see `grip_para`).
pub const GRIP: f32 = 24.0;

/// 0.6.8: grip-strip height for a plugin `tipo`. Web cards have none:
/// the page occupies the whole card, with no reserved band and no
/// title over it (Tony's request). Moving a web card happens in
/// desktop edit mode, where the overlay is click-through and the
/// whole card is the drag handle — no strip stealing clicks from the
/// page. HTML/app cards keep the strip exactly as before.
pub fn grip_para(tipo: &str) -> f32 {
    if tipo == "web" { 0.0 } else { GRIP }
}

/// 0.6.9: is a plugin overlay (web page, HTML face, app card) shown
/// on screen? Only when its desktop shows AND the desktop is not
/// being edited. In edit mode every overlay hides behind the native
/// card's marker ("Editando el escritorio: sal de edición para
/// usarlo") with no exception — focused, panel open, just used, any
/// monitor — so the editor layer and its bottom bar are always on
/// top. Hiding the window does not destroy or navigate anything:
/// the WebView2 page, session and scroll survive untouched and the
/// content comes back on leaving edit mode. (0.6.8 kept the overlay
/// visible click-through; the focused web card, whose z-order sink
/// the typing pause skipped, stayed above the raised editor layer
/// while the unfocused ones sank behind it — Tony's screenshot.)
fn overlay_mostrado(visible: bool, editando: bool) -> bool {
    visible && !editando
}

/// 0.6.1: browser arguments for the single shared WebView2 environment.
/// Every webview in the environment must pass the SAME arguments or
/// WebView2 refuses to share it. wry's default also disables
/// `msSmartScreenProtection`; we deliberately do not: only the mini-menu
/// features stay off, no security feature is weakened.
///
/// 0.6.8: `CalculateNativeWinOcclusion` also goes off. Chromium's
/// native-window occlusion detection decides a renderer is hidden by
/// walking the z-order of ordinary top-level windows; a desktop
/// widget overlay sunk just in front of a full-screen desktop layer,
/// clipped to a rounded region and sharing the screen with an owned
/// ⚙ popup, is exactly the shape it misjudges — and an "occluded"
/// renderer throttles its repaint/timers, which is Tony's symptom
/// (he types a word and it appears all at once). Turning the
/// detection off does not keep hidden pages running at full tilt:
/// while the desktop is covered the shell still sets
/// `IsVisible=false` + low memory (0.5.3 suspension), which is
/// WebView2's own documented throttle signal.
const BROWSER_ARGS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,CalculateNativeWinOcclusion";

/// 0.7.6 modo ligero: los mismos argumentos y sin aceleración GPU
/// en los widgets web (en una PC sin GPU dedicada el proceso GPU
/// de WebView2 solo compite por la integrada y su RAM compartida).
/// El entorno compartido nace con unos argumentos u otros: cambiar
/// de modo con widgets web ya creados aplica todo lo demás en
/// vivo, pero esta parte llega al reiniciar la shell — la UI de
/// Configuración lo dice, y el log lo deja escrito.
const BROWSER_ARGS_LIGERO: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,CalculateNativeWinOcclusion --disable-gpu";

/// Los argumentos del entorno compartido según el modo efectivo.
fn browser_args(ligero: bool) -> &'static str {
    if ligero {
        BROWSER_ARGS_LIGERO
    } else {
        BROWSER_ARGS
    }
}

/// Height of a hidden native app bar's hover strip (logical pixels,
/// ft.16, `tipo: "app"` only).
pub const BARRA_OCULTA: f32 = 14.0;
/// Side of the ⚙ settings button of a `tipo: "web"` card (logical
/// pixels, 0.6.6): a circular chip inset from the top-right corner,
/// floating over the page, which always takes the whole card and
/// never moves (0.5.1 behaviour, kept).
pub const BOTON_CONFIG: f32 = 40.0;
/// 0.6.7: ⚙ button sizes offered in the panel (logical pixels):
/// pequeño / mediano / grande. Mediano is the 0.6.6 size and the
/// default, so nobody's button changes until they pick another.
pub const BOTON_TAMANOS: [f32; 3] = [32.0, BOTON_CONFIG, 52.0];

/// 0.6.7: snaps a stored `botonTamano` to the nearest offered size;
/// missing/garbage values land on the 0.6.6 default. Pure, testable.
fn boton_tamano_valido(valor: Option<f64>) -> f32 {
    let Some(valor) = valor.filter(|v| v.is_finite()) else {
        return BOTON_CONFIG;
    };
    BOTON_TAMANOS
        .into_iter()
        .min_by(|a, b| {
            (f64::from(*a) - valor)
                .abs()
                .total_cmp(&(f64::from(*b) - valor).abs())
        })
        .unwrap_or(BOTON_CONFIG)
}
/// Width of the ⚙ settings panel (logical pixels, 0.6.6), clamped to
/// the card on narrow widgets.
pub const PANEL_ANCHO: f32 = 368.0;

const CLASS: PCWSTR = w!("NovannerPlugin");
/// Not in the windows crate's messaging list under this name.
const WM_MOUSELEAVE: u32 = 0x02A3;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Manifest {
    pub id: String,
    pub nombre: String,
    pub descripcion: String,
    pub version: String,
    pub autor: String,
    pub ancho: f32,
    pub alto: f32,
    pub entrada: String,
    /// `"html"` (default): the entry HTML is the whole card.
    /// `"web"`: the entry HTML is only a control bar and the shell
    /// renders `url` in its own WebView2 under it (see module docs).
    pub tipo: String,
    /// Default page for `tipo: "web"` (the saved config wins).
    pub url: String,
    /// Default zoom percent for `tipo: "web"` (the saved config wins).
    pub zoom: f64,
    /// Bundled with the fork: the shell keeps the installed copy in
    /// APPDATA in sync with the one beside the exe (see
    /// `sync_incluidos`), preserving the plugin's `config.json`.
    pub incluido: bool,
    pub permisos: Vec<String>,
    pub rutas_permitidas: Vec<String>,
    /// The folder it was found in (not part of the JSON).
    #[serde(skip)]
    pub dir: PathBuf,
    /// Newest mtime of manifest + entry, for hot reload.
    #[serde(skip)]
    pub stamp: Option<SystemTime>,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            id: String::new(),
            nombre: String::new(),
            descripcion: String::new(),
            version: "0.1.0".into(),
            autor: String::new(),
            ancho: 360.0,
            alto: 280.0,
            entrada: "index.html".into(),
            tipo: "html".into(),
            url: String::new(),
            zoom: 100.0,
            incluido: false,
            permisos: Vec::new(),
            rutas_permitidas: Vec::new(),
            dir: PathBuf::new(),
            stamp: None,
        }
    }
}

impl Manifest {
    fn has(&self, permiso: &str) -> bool {
        self.permisos.iter().any(|p| p == permiso)
    }
    /// Legacy per-plugin config (before ft.4). Only the `principal`
    /// instance still reads it, as migration; writes go per instance.
    fn config_path(&self) -> PathBuf {
        self.dir.join("config.json")
    }
    /// This instance's own config file.
    fn config_path_instancia(&self, instancia: &str) -> PathBuf {
        self.dir
            .join("instancias")
            .join(format!("{}.json", instancia_segura(instancia)))
    }
    /// Loads an instance's config: its own file, or — for `principal`
    /// only — the legacy per-plugin `config.json` it inherits.
    fn cargar_config(&self, instancia: &str) -> serde_json::Value {
        let leer = |path: &Path| {
            fs::read_to_string(path)
                .ok()
                .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        };
        leer(&self.config_path_instancia(instancia))
            .or_else(|| {
                (instancia == "principal")
                    .then(|| leer(&self.config_path()))
                    .flatten()
            })
            .unwrap_or_else(|| serde_json::json!({}))
    }
    /// Saves an instance's config, creating `instancias\` as needed.
    fn guardar_config(&self, instancia: &str, config: &serde_json::Value) -> std::io::Result<()> {
        let path = self.config_path_instancia(instancia);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(
            path,
            serde_json::to_string_pretty(config).unwrap_or_else(|_| "{}".into()),
        )
    }
    fn es_web(&self) -> bool {
        self.tipo == "web"
    }
    fn es_app(&self) -> bool {
        self.tipo == "app"
    }
}

/// Instance ids become file names: keep them to a safe alphabet.
fn instancia_segura(instancia: &str) -> String {
    let limpia: String = instancia
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(64)
        .collect();
    if limpia.is_empty() {
        "principal".into()
    } else {
        limpia
    }
}

/// Every plugin folder with a readable manifest, by id.
#[must_use]
pub fn scan() -> Vec<Manifest> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(norbanner_config::plugins_dir()) else {
        return out;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Ok(text) = fs::read_to_string(dir.join("manifest.json")) else {
            continue;
        };
        let Ok(mut manifest) = serde_json::from_str::<Manifest>(&text) else {
            continue;
        };
        if manifest.id.is_empty() {
            manifest.id = entry.file_name().to_string_lossy().into_owned();
        }
        // 0.7.4: retirado; nunca vuelve a listarse aunque la carpeta
        // aún no se haya podido borrar.
        if manifest.id.eq_ignore_ascii_case("agrupacionia") {
            continue;
        }
        if manifest.nombre.is_empty() {
            manifest.nombre = manifest.id.clone();
        }
        manifest.stamp = [
            dir.join("manifest.json"),
            dir.join(if manifest.entrada.is_empty() {
                "manifest.json"
            } else {
                &manifest.entrada
            }),
        ]
        .iter()
        .filter_map(|p| fs::metadata(p).and_then(|m| m.modified()).ok())
        .max();
        manifest.dir = dir;
        out.push(manifest);
    }
    out.sort_by(|a, b| a.nombre.cmp(&b.nombre));
    out
}

/// Plugins that ship with the fork. Their installed copies live in
/// APPDATA (so the user can see and tweak them), but the installer
/// only seeds them when absent — which once left ft.1's iframe-based
/// *Página web* in place after updating to ft.2, because nothing ever
/// replaced it. So the shell syncs them itself: the installer drops
/// the bundled copies beside the exe (`<install>\plugins\`), and on
/// every scan, a bundled plugin marked `"incluido": true` whose
/// version is newer than the installed one overwrites the installed
/// files — except `config.json`, which is the user's (url, zoom, bar
/// state survive). Plugins the user created are never touched: only
/// folders present beside the exe, marked incluido, and newer, sync.
/// The mtime stamp then makes placed cards reload with the new type.
/// 0.7.4: el plugin incluido AgrupacionIA se retiró (pedido de Tony).
/// Se borra SOLO su carpeta de plugin en APPDATA (con sus instancias
/// y config de plugin); las tarjetas las retira `sanitized()` de la
/// config y el instalador borra la copia junto al exe. La app
/// AgrupacionIA standalone de Tony vive fuera de Novanner y no se
/// toca. Idempotente: si la carpeta ya no está, no hace nada.
fn retirar_agrupacionia() {
    let dir = norbanner_config::plugins_dir().join("agrupacionia");
    if dir.is_dir() {
        match fs::remove_dir_all(&dir) {
            Ok(()) => norbanner_shell::log::line(
                "plugin agrupacionia: retirado de APPDATA (0.7.4, pedido de Tony)",
            ),
            Err(error) => norbanner_shell::log::line(&format!(
                "plugin agrupacionia: no se pudo retirar de APPDATA: {error}"
            )),
        }
    }
}

fn sync_incluidos() {
    retirar_agrupacionia();
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(bundled_root) = exe.parent().map(|d| d.join("plugins")) else {
        return;
    };
    let Ok(entries) = fs::read_dir(&bundled_root) else {
        return;
    };
    for entry in entries.flatten() {
        let src = entry.path();
        if !src.is_dir() {
            continue;
        }
        let Some(bundled) = read_manifest(&src) else {
            continue;
        };
        if !bundled.incluido || bundled.id.is_empty() {
            continue;
        }
        let dst = norbanner_config::plugins_dir().join(&bundled.id);
        let installed = read_manifest(&dst);
        let newer = match &installed {
            None => true,
            Some(old) => version_key(&bundled.version) > version_key(&old.version),
        };
        // ft.13: version alone was not enough evidence on Tony's PC
        // (the Aplicación selector stayed invisible through ft.12,
        // whose only delivery path to APPDATA was this sync). A
        // bundled plugin whose manifest/entry bytes differ from the
        // installed copy syncs regardless of version numbers, and
        // every sync is logged with its result.
        let differs = ["manifest.json", bundled.entrada.as_str()]
            .iter()
            .filter(|name| !name.is_empty())
            .any(|name| fs::read(src.join(name)).ok() != fs::read(dst.join(name)).ok());
        if newer || differs {
            let errores = copy_plugin(&src, &dst);
            norbanner_shell::log::line(&format!(
                "plugin incluido {}: sincronizado a APPDATA (version {}, {} errores)",
                bundled.id, bundled.version, errores
            ));
        }
    }
}

/// Parses `dir/manifest.json`, filling id/nombre defaults like `scan`.
fn read_manifest(dir: &Path) -> Option<Manifest> {
    let text = fs::read_to_string(dir.join("manifest.json")).ok()?;
    let mut manifest = serde_json::from_str::<Manifest>(&text).ok()?;
    if manifest.id.is_empty() {
        manifest.id = dir.file_name()?.to_string_lossy().into_owned();
    }
    Some(manifest)
}

/// Numeric dotted version as a comparable tuple ("2.0.1" > "1.9").
fn version_key(version: &str) -> Vec<u64> {
    version
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

/// Copies a bundled plugin over its installed copy, recursively,
/// never touching the user's `config.json`.
fn copy_plugin(src: &Path, dst: &Path) -> usize {
    let mut errores = 0;
    if fs::create_dir_all(dst).is_err() {
        errores += 1;
    }
    let Ok(entries) = fs::read_dir(src) else {
        return errores + 1;
    };
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            if entry.file_name() != "instancias" {
                errores += copy_plugin(&from, &to);
            }
        } else if entry.file_name() != "config.json" && entry.file_name() != "instancias" {
            if fs::copy(&from, &to).is_err() {
                errores += 1;
            }
        }
    }
    errores
}

/// ft.13: entry HTML for a bundled plugin is read from the copy
/// beside the exe when present, so a stale APPDATA copy can never
/// again serve an old panel (Tony's invisible Aplicación selector
/// through ft.11/ft.12). Config/instances still live in APPDATA.
fn html_incluido(manifest: &Manifest) -> Option<String> {
    if !manifest.incluido || manifest.entrada.is_empty() {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let path = exe
        .parent()?
        .join("plugins")
        .join(&manifest.id)
        .join(&manifest.entrada);
    let html = fs::read_to_string(&path).ok()?;
    norbanner_shell::log::line(&format!(
        "plugin {}: HTML incluido junto al exe ({} bytes, version {})",
        manifest.id,
        html.len(),
        manifest.version
    ));
    Some(html)
}

/// One plugin card the desktop wants on screen right now.
pub struct Desired {
    pub plugin: String,
    /// Which instance of the plugin this card is (its own config).
    pub instancia: String,
    /// Overlay rectangle in physical virtual-screen pixels.
    pub rect: (i32, i32, i32, i32),
    /// The desktop layer this card belongs to: identity and z-order
    /// anchor only — since ft.10 it is NOT the overlay's Win32 owner,
    /// so activating the overlay cannot raise the full-screen layer.
    pub owner: HWND,
    pub visible: bool,
    /// Desktop edit mode: overlay hidden behind the native marker
    /// (0.6.9; ft.14 kept it visible click-through).
    pub editando: bool,
    /// DPI scale of that desktop, to size the web control bar.
    pub scale: f32,
    /// Physical corner radius of the native card (ft.12): the overlay
    /// is clipped to the card's rounded shape so square WebView
    /// corners never stick out past it.
    pub radio: i32,
}

struct View {
    plugin: String,
    instancia: String,
    manifest: Manifest,
    hwnd: HWND,
    owner: HWND,
    /// The plugin's HTML face. `None` for `tipo: "app"` (ft.15:
    /// native, no WebView2 at all) and `tipo: "web"` (0.6.2: native
    /// ⚙ button + panel, no renderer of its own).
    webview: Option<WebView>,
    /// The page itself (`tipo: "web"` only), top-level navigation in
    /// its own WebView2 filling the card.
    page: Option<WebView>,
    rect: (i32, i32, i32, i32),
    visible: bool,
    /// 0.5.3: WebView2 suspension while the desktop is covered
    /// (hidden + low memory target), anti-flicker gate. 0.5.4:
    /// only after the first load finished (flags below).
    suspension: norbanner_core::fullscreen::WidgetSuspension,
    suspension_aplicada: bool,
    /// First load of the HTML face / control bar finished.
    cara_cargada: bool,
    /// First load of the page (`tipo: "web"`) finished.
    pagina_cargada: bool,
    /// 0.7.0: its first load already counted in the arranque log.
    arranque_cargado: bool,
    editando: bool,
    scale: f32,
    radio: i32,
    // `tipo: "web"` state, persisted in the plugin's config.json.
    url: String,
    zoom: f64,
    /// ⚙ button pinned visible (persisted as `barraVisible`, the
    /// 0.5.1–0.6.5 bar pin, migrated in place: true was "bar pinned",
    /// now "⚙ always shown"; false was "collapsed to the hamburger",
    /// now "⚙ hidden, revealed by hovering the top-right corner" —
    /// never stranded with no way back into the panel).
    barra_visible: bool,
    /// ⚙ button side in logical pixels (0.6.7, persisted as
    /// `botonTamano`, one of `BOTON_TAMANOS`).
    boton_tamano: f32,
    /// Settings panel open over the page (0.6.6; was the expanded
    /// control bar). Not persisted.
    panel_abierto: bool,
    /// ⚙ temporarily revealed by hovering the corner while unpinned.
    boton_revelado: bool,
    /// `tipo: "app"` state (ft.11): the embedded / thumbnailed app.
    app: Option<crate::plugin_app::AppWidget>,
    /// ft.15 native selector/bar controls (`tipo: "app"` only).
    nativa: Option<Nativa>,
    /// 0.6.6: native ⚙ button + settings panel (`tipo: "web"` only).
    /// Before 0.6.2 the controls were their own WebView2 renderer per
    /// widget (the two "Página web" 10.4 MB processes in Tony's Task
    /// Manager); 0.6.2–0.6.5 they were a native control bar.
    controles_web: Option<ControlesWeb>,
    /// Download aviso: a badge on the ⚙ button plus a line inside
    /// the panel, until when. It never opens the panel by itself.
    aviso: String,
    aviso_hasta: Option<Instant>,
}

/// 0.6.6: native Win32 controls of a web card — the ⚙ button and,
/// in the same popup grown to panel size, title + ✕, address + Ir,
/// reload, open in browser, zoom, pin/hide the ⚙, download aviso.
/// No renderer of its own (0.6.2) and no full-width bar any more:
/// Tony asked for a settings button opening a proper panel instead
/// of the cramped hamburger bar (0.6.5).
///
/// 0.6.3: the controls live in their own popup window OWNED by the
/// card overlay, not as children of it. As children (0.6.2) they
/// shared the overlay with the page's WebView2 child, and nothing
/// guarantees a native sibling stays above that child: WebView2
/// raises its window when the page loads or takes focus, and Tony's
/// hamburger simply vanished under the page. An owned window is
/// always above its owner (and everything inside it) by construction,
/// so the ⚙/panel is visible whenever the card is. One popup morphs
/// between the ⚙ chip and the panel, anchored to the top-right
/// corner; the page underneath never moves or resizes.
struct ControlesWeb {
    ventana: HWND,
    /// 0.8.0: el chip ⚙ layered (alpha por píxel, solo el
    /// círculo); el panel es `ventana`. Se alternan.
    chip: HWND,
    cerrar: HWND,
    titulo: HWND,
    etiqueta_dir: HWND,
    direccion: HWND,
    ir: HWND,
    aviso: HWND,
    recargar: HWND,
    externo: HWND,
    etiqueta_zoom: HWND,
    zoom_menos: HWND,
    zoom_pct: HWND,
    zoom_mas: HWND,
    etiqueta_pin: HWND,
    pin: HWND,
    etiqueta_tamano: HWND,
    tamano_pequeno: HWND,
    tamano_mediano: HWND,
    tamano_grande: HWND,
    pista: HWND,
    /// 0.6.8: last refresh signature as plain fields, compared
    /// without allocating. It used to be a `format!` string rebuilt
    /// on every sync (every render frame and every 33 ms panel poll)
    /// on the same thread that pumps the page's keyboard input.
    firma: Option<FirmaWeb>,
    /// 0.6.5: last layout signature; layout is a no-op while it
    /// holds, so a still ⚙/panel never repaints (Tony: el ☰
    /// parpadeaba en la 0.6.4). Plain fields since 0.6.8, same
    /// reason as `firma`.
    firma_layout: Option<FirmaLayout>,
    /// The ⚙ button was shown at least once (logged once per
    /// instance).
    anunciado: bool,
}

/// 0.6.8: refresh signature of the ⚙ panel labels (see
/// `ControlesWeb::firma`). Compared field by field; the strings are
/// only cloned when something actually changed.
#[derive(PartialEq)]
struct FirmaWeb {
    url: String,
    zoom_bits: u64,
    barra_visible: bool,
    panel_abierto: bool,
    aviso: String,
    boton_tamano_bits: u32,
}

/// 0.6.8: layout signature of the ⚙/panel popup (see
/// `ControlesWeb::firma_layout`).
#[derive(PartialEq)]
struct FirmaLayout {
    rect: (i32, i32, i32, i32),
    scale_bits: u32,
    panel_abierto: bool,
    mostrado: bool,
    visible: bool,
    editando: bool,
    popup_visible: bool,
    aviso: String,
    boton_tamano_bits: u32,
}

/// Actions queued by the ⚙ button / settings panel.
#[derive(Clone, Debug)]
enum AccionWeb {
    Config,
    Cerrar,
    Ir,
    Recargar,
    Zoom(f64),
    Externo,
    Pin,
    Tamano(f32),
    Escape,
}

/// ft.15: native Win32 controls of an app card — selector (search +
/// list + buttons) and bar (name, mode, actions). No browser.
/// ft.16: no zoom controls (the app fits the card), a hideable bar
/// (eye + hover strip) and possible incompatibles folded away.
struct Nativa {
    titulo: HWND,
    buscar: HWND,
    lista: HWND,
    elegir: HWND,
    ejecutable: HWND,
    cancelar: HWND,
    incompatibles: HWND,
    nombre: HWND,
    ojo: HWND,
    franja: HWND,
    modo: HWND,
    cambiar: HWND,
    normal: HWND,
    cerrar: HWND,
    estado: HWND,
    reabrir: HWND,
    /// Apps currently listed (filtered), (id, nombre).
    apps: Vec<(String, String)>,
    filtro: String,
    /// ft.16: "Mostrar posibles incompatibles" unfolded.
    mostrar_incompatibles: bool,
    /// ft.16: bar temporarily revealed by hovering the strip
    /// (not persisted; `app.barra_visible` is the pinned state).
    barra_expandida: bool,
    /// Two-click confirm for "Cerrar la app".
    confirmar_cerrar: bool,
    /// Last rendered state signature, to refresh labels on change.
    firma: String,
}

/// Actions queued by native app-card controls / right-click menu.
#[derive(Clone, Debug)]
enum AccionApp {
    Buscar(String),
    Elegir,
    Ejecutable,
    CancelarPanel,
    Incompatibles,
    Ojo,
    FijarBarra,
    Modo,
    Cambiar,
    Normal,
    Reabrir,
    CerrarApp,
    Menu,
}

// Native control ids (WM_COMMAND).
const ID_BUSCAR: usize = 101;
const ID_LISTA: usize = 102;
const ID_ELEGIR: usize = 103;
const ID_EJECUTABLE: usize = 104;
const ID_CANCELAR: usize = 105;
const ID_INCOMPATIBLES: usize = 106;
const ID_OJO: usize = 107;
const ID_FRANJA: usize = 113;
const ID_MODO: usize = 108;
const ID_CAMBIAR: usize = 109;
const ID_NORMAL: usize = 110;
const ID_CERRAR: usize = 111;
const ID_REABRIR: usize = 112;
const ID_WEB_DIRECCION: usize = 121;
const ID_WEB_IR: usize = 122;
const ID_WEB_RECARGAR: usize = 123;
const ID_WEB_ZOOM_MENOS: usize = 124;
const ID_WEB_ZOOM_PCT: usize = 125;
const ID_WEB_ZOOM_MAS: usize = 126;
const ID_WEB_EXTERNO: usize = 127;
const ID_WEB_PIN: usize = 128;
const ID_WEB_CERRAR: usize = 129;
const ID_WEB_TITULO: usize = 130;
const ID_WEB_ETIQUETA: usize = 131;
const ID_WEB_AVISO: usize = 132;
const ID_WEB_TAMANO_PEQUENO: usize = 133;
const ID_WEB_TAMANO_MEDIANO: usize = 134;
const ID_WEB_TAMANO_GRANDE: usize = 135;
const EN_CHANGE: usize = 0x0300;
const LBN_DBLCLK: usize = 2;

struct HwndHandle(HWND);

impl HasWindowHandle for HwndHandle {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = NonZeroIsize::new(self.0.0 as isize).ok_or(HandleError::Unavailable)?;
        let handle = Win32WindowHandle::new(raw);
        // SAFETY: the handle outlives the borrow (the window is ours).
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(handle)) })
    }
}

/// The active theme resolved to 0xRRGGBB roles for native controls.
#[derive(Clone, Copy)]
struct Colores {
    superficie: u32,
    texto: u32,
    primario: u32,
    sobre_primario: u32,
    borde: u32,
    texto_suave: u32,
}

impl Colores {
    const DEFECTO: Self = Self {
        superficie: 0x1C212B,
        texto: 0xE6E9F0,
        primario: 0xE61414,
        sobre_primario: 0xFFFFFF,
        borde: 0x3A4152,
        texto_suave: 0xA8B0C0,
    };
    /// Address field well: surface stepped toward the text colour
    /// (lighter on dark themes, darker on light ones).
    fn campo(self) -> u32 {
        mezcla(self.superficie, self.texto, 0.10)
    }
    fn boton(self) -> u32 {
        mezcla(self.superficie, self.texto, 0.07)
    }
    fn boton_hover(self) -> u32 {
        mezcla(self.superficie, self.texto, 0.17)
    }
}

/// `a` stepped toward `b` by `t` (0-1), per channel.
fn mezcla(a: u32, b: u32, t: f32) -> u32 {
    let canal = |shift: u32| {
        let (x, y) = (((a >> shift) & 0xff) as f32, ((b >> shift) & 0xff) as f32);
        (x + (y - x) * t).round().clamp(0.0, 255.0) as u32
    };
    (canal(16) << 16) | (canal(8) << 8) | canal(0)
}

thread_local! {
    /// Clicks on overlay areas not covered by a child (the vista viva
    /// thumbnail of a `tipo: "app"` card), drained by the host sync.
    static CLICS: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    /// ft.15: native app-card actions (overlay hwnd, action).
    static ACCIONES: RefCell<Vec<(isize, AccionApp)>> = const { RefCell::new(Vec::new()) };
    /// Overlay hwnds that are native app cards (themed background).
    static NATIVAS: RefCell<HashSet<isize>> = RefCell::new(HashSet::new());
    /// 0.6.2: ⚙/panel actions (overlay hwnd, action).
    static ACCIONES_WEB: RefCell<Vec<(isize, AccionWeb)>> = const { RefCell::new(Vec::new()) };
    /// Original window procs of subclassed address edits, by edit hwnd.
    static PROCESOS_EDIT: RefCell<HashMap<isize, isize>> = RefCell::new(HashMap::new());
    /// 0.6.3: ⚙/panel popup hwnd -> its card overlay hwnd, so actions
    /// queued from the popup find their view.
    static POPUP_WEB: RefCell<HashMap<isize, isize>> = RefCell::new(HashMap::new());
    /// Theme colours for native controls (0.6.4: the whole palette
    /// roles the panel needs, so its owner-drawn buttons follow the
    /// active Novanner theme instead of Win32's white defaults).
    static COLORES: RefCell<Colores> = const { RefCell::new(Colores::DEFECTO) };
    /// Original procs of subclassed owner-drawn panel buttons.
    static PROCESOS_BOTON: RefCell<HashMap<isize, isize>> = RefCell::new(HashMap::new());
    /// Panel buttons the pointer is over (hover fill).
    static BOTON_HOVER: RefCell<HashSet<isize>> = RefCell::new(HashSet::new());
    /// 0.6.6: ⚙ buttons carrying the download badge (aviso active).
    static BOTON_BADGE: RefCell<HashSet<isize>> = RefCell::new(HashSet::new());
    /// 0.6.7: panel buttons in their selected state (the current
    /// ⚙ size), drawn with the accent fill like a pressed button.
    static BOTON_ACTIVO: RefCell<HashSet<isize>> = RefCell::new(HashSet::new());
    /// 0.6.5: address-well geometry per panel popup (rect + radius in
    /// popup client px), drawn antialiased behind the EDIT in
    /// WM_ERASEBKGND; the EDIT sits inset inside it so its square
    /// corners never poke past the rounded well.
    static POZO_DIRECCION: RefCell<HashMap<isize, (RECT, i32)>> =
        RefCell::new(HashMap::new());
}

/// The card overlay a window belongs to: itself, or its owner card
/// for a web-bar popup (0.6.3).
fn overlay_de(hwnd: HWND) -> isize {
    POPUP_WEB.with(|m| {
        m.borrow()
            .get(&(hwnd.0 as isize))
            .copied()
            .unwrap_or(hwnd.0 as isize)
    })
}

/// 0.6.2: address edit subclass — Enter navigates, Escape restores
/// the current URL and closes the panel. Everything else is the
/// edit's.
unsafe extern "system" fn direccion_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_KEYDOWN && (wparam.0 == VK_RETURN.0 as usize || wparam.0 == VK_ESCAPE.0 as usize) {
        // SAFETY: parent is our overlay.
        let padre =
            unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default() };
        let accion = if wparam.0 == VK_RETURN.0 as usize {
            AccionWeb::Ir
        } else {
            AccionWeb::Escape
        };
        ACCIONES_WEB.with(|a| a.borrow_mut().push((overlay_de(padre), accion)));
        return LRESULT(0);
    }
    let viejo = PROCESOS_EDIT.with(|p| p.borrow().get(&(hwnd.0 as isize)).copied());
    match viejo {
        // SAFETY: the original EDIT proc stored at subclass time.
        Some(proc) => unsafe {
            CallWindowProcW(
                std::mem::transmute::<isize, WNDPROC>(proc),
                hwnd,
                msg,
                wparam,
                lparam,
            )
        },
        // SAFETY: plain default handling.
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// 0.6.4: hover tracking for the owner-drawn ⚙/panel buttons, so
/// the themed fill can brighten under the pointer. Everything else
/// is the BUTTON proc's (clicks, keyboard, focus).
unsafe extern "system" fn boton_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            let nuevo = BOTON_HOVER.with(|h| h.borrow_mut().insert(hwnd.0 as isize));
            if nuevo {
                // SAFETY: asking Windows to tell us when it leaves.
                unsafe {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut track);
                    // 0.6.5: sin erase — el owner-draw pinta fondo,
                    // píldora y texto de una vez (doble buffer).
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
        }
        WM_MOUSELEAVE => {
            BOTON_HOVER.with(|h| {
                h.borrow_mut().remove(&(hwnd.0 as isize));
            });
            // SAFETY: repainting our own button without the hover fill.
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        _ => {}
    }
    let viejo = PROCESOS_BOTON.with(|p| p.borrow().get(&(hwnd.0 as isize)).copied());
    match viejo {
        // SAFETY: the original BUTTON proc stored at subclass time.
        Some(proc) => unsafe {
            CallWindowProcW(
                std::mem::transmute::<isize, WNDPROC>(proc),
                hwnd,
                msg,
                wparam,
                lparam,
            )
        },
        // SAFETY: plain default handling.
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// 0.6.4: one ⚙/panel button, owner-drawn in the active theme:
/// rounded pill stepped up from the panel surface, brighter on
/// hover, the theme accent while pressed, accent outline on
/// keyboard focus. Before, plain BUTTON controls ignored
/// WM_CTLCOLORBTN under visual styles and stayed Win32 white
/// (Tony, 0.6.3). 0.6.6: the ⚙ button draws a real antialiased
/// gear (not a font glyph, whose weight/size varies by fallback
/// font) plus the download badge while an aviso is active.
fn dibujar_boton(item: &DRAWITEMSTRUCT) {
    let colores = COLORES.with(|c| *c.borrow());
    let pressed = item.itemState.0 & ODS_SELECTED.0 != 0;
    let focused = item.itemState.0 & ODS_FOCUS.0 != 0;
    let disabled = item.itemState.0 & ODS_DISABLED.0 != 0;
    let hover = BOTON_HOVER.with(|h| h.borrow().contains(&(item.hwndItem.0 as isize)));
    let activo = BOTON_ACTIVO.with(|a| a.borrow().contains(&(item.hwndItem.0 as isize)));
    let (fill, ink) = if pressed || activo {
        (colores.primario, colores.sobre_primario)
    } else if hover {
        (colores.boton_hover(), colores.texto)
    } else {
        (colores.boton(), colores.texto)
    };
    let ink = if disabled { colores.texto_suave } else { ink };
    let edge = if focused || pressed || activo {
        colores.primario
    } else {
        colores.borde
    };
    // SAFETY: item.hDC/rcItem are valid for this message; every GDI
    // object made here is deleted before returning.
    unsafe {
        // 0.6.5: doble buffer — fondo, píldora AA y texto se componen
        // en memoria y llegan a pantalla en un solo BitBlt; sin él
        // cada repintado se veía por fases (parpadeo del ☰, Tony).
        let destino = item.hDC;
        let ancho = (item.rcItem.right - item.rcItem.left).max(1);
        let alto = (item.rcItem.bottom - item.rcItem.top).max(1);
        let mem = CreateCompatibleDC(Some(destino));
        let bitmap = CreateCompatibleBitmap(destino, ancho, alto);
        let (hdc, r, viejo_bitmap) = if !mem.is_invalid() && !bitmap.is_invalid() {
            let viejo = SelectObject(mem, bitmap.into());
            (
                mem,
                RECT {
                    left: 0,
                    top: 0,
                    right: ancho,
                    bottom: alto,
                },
                viejo,
            )
        } else {
            (destino, item.rcItem, Default::default())
        };
        // Corners first with the bar surface, then the pill.
        // 0.8.0: el chip ⚙ ya no es un botón hijo (es la
        // ventana layered de `dibujar_chip`); aquí solo quedan
        // los botones píldora del panel.
        let fondo = CreateSolidBrush(COLORREF(rgb_a_colorref(colores.superficie)));
        let _ = FillRect(hdc, &r, fondo);
        let _ = DeleteObject(fondo.into());
        // 0.6.5: píldora con antialiasing GDI+ (la RoundRect de GDI
        // era la escalera que Tony veía pixelada); GDI solo de
        // respaldo si GDI+ no arranca.
        let radio = ((r.bottom - r.top) / 2).max(4);
        let suave = gdiplus_aa::rect_redondeado(
            hdc.0,
            (r.left, r.top, r.right, r.bottom),
            radio as f32,
            fill,
            edge,
        );
        let (brush, pen, old_brush, old_pen) = if suave {
            (
                windows::Win32::Graphics::Gdi::HBRUSH::default(),
                windows::Win32::Graphics::Gdi::HPEN::default(),
                windows::Win32::Graphics::Gdi::HGDIOBJ::default(),
                windows::Win32::Graphics::Gdi::HGDIOBJ::default(),
            )
        } else {
            let brush = CreateSolidBrush(COLORREF(rgb_a_colorref(fill)));
            let pen = CreatePen(PS_SOLID, 1, COLORREF(rgb_a_colorref(edge)));
            let old_brush = SelectObject(hdc, brush.into());
            let old_pen = SelectObject(hdc, pen.into());
            let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, radio * 2, radio * 2);
            (brush, pen, old_brush, old_pen)
        };
        {
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, COLORREF(rgb_a_colorref(ink)));
            // The control's own font (the theme family, set at creation).
            let fuente = SendMessageW(item.hwndItem, WM_GETFONT, None, None);
            let old_font = if fuente.0 != 0 {
                SelectObject(
                    hdc,
                    windows::Win32::Graphics::Gdi::HGDIOBJ(fuente.0 as *mut core::ffi::c_void),
                )
            } else {
                windows::Win32::Graphics::Gdi::HGDIOBJ::default()
            };
            let mut buffer = [0u16; 64];
            let len = GetWindowTextW(item.hwndItem, &mut buffer);
            let mut texto: Vec<u16> = if len > 0 {
                buffer[..len as usize].to_vec()
            } else {
                Vec::new()
            };
            let mut rect = r;
            DrawTextW(
                hdc,
                &mut texto,
                &mut rect,
                DT_CENTER | DT_SINGLELINE | DT_VCENTER,
            );
            if fuente.0 != 0 {
                SelectObject(hdc, old_font);
            }
        }
        if !suave {
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            let _ = DeleteObject(pen.into());
            let _ = DeleteObject(brush.into());
        }
        // 0.6.5: un solo volcado del doble buffer a pantalla.
        if hdc != destino {
            let _ = BitBlt(
                destino,
                item.rcItem.left,
                item.rcItem.top,
                ancho,
                alto,
                Some(hdc),
                0,
                0,
                SRCCOPY,
            );
            SelectObject(hdc, viejo_bitmap);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(hdc);
        }
    }
}

unsafe extern "system" fn plugin_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // 0.6.3: actions from a web-bar popup belong to its card overlay.
    let destino = overlay_de(hwnd);
    let cola = |accion: AccionApp| {
        ACCIONES.with(|a| a.borrow_mut().push((destino, accion)));
    };
    match msg {
        WM_LBUTTONDOWN => {
            CLICS.with(|clics| clics.borrow_mut().push(destino));
        }
        // ft.15: right-click on a native app card queues the shell's
        // own menu — never a browser menu (there is no browser).
        WM_RBUTTONUP => {
            if NATIVAS.with(|n| n.borrow().contains(&(hwnd.0 as isize))) {
                cola(AccionApp::Menu);
            }
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xffff;
            let codigo = (wparam.0 >> 16) & 0xffff;
            match (id, codigo) {
                (ID_BUSCAR, EN_CHANGE) => {
                    // SAFETY: reading our own edit control's text.
                    let texto = unsafe {
                        let hijo = HWND(lparam.0 as *mut core::ffi::c_void);
                        let mut buffer = [0u16; 256];
                        let len = GetWindowTextW(hijo, &mut buffer);
                        if len > 0 {
                            String::from_utf16_lossy(&buffer[..len as usize])
                        } else {
                            String::new()
                        }
                    };
                    cola(AccionApp::Buscar(texto));
                }
                (ID_LISTA, LBN_DBLCLK) | (ID_ELEGIR, _) => cola(AccionApp::Elegir),
                (ID_EJECUTABLE, _) => cola(AccionApp::Ejecutable),
                (ID_CANCELAR, _) => cola(AccionApp::CancelarPanel),
                (ID_INCOMPATIBLES, _) => cola(AccionApp::Incompatibles),
                (ID_OJO, _) => cola(AccionApp::Ojo),
                // Clicking the hover strip pins the bar visible.
                (ID_FRANJA, _) => cola(AccionApp::FijarBarra),
                (ID_MODO, _) => cola(AccionApp::Modo),
                (ID_CAMBIAR, _) => cola(AccionApp::Cambiar),
                (ID_NORMAL, _) => cola(AccionApp::Normal),
                (ID_CERRAR, _) => cola(AccionApp::CerrarApp),
                (ID_REABRIR, _) => cola(AccionApp::Reabrir),
                (ID_WEB_CERRAR, _) => {
                    ACCIONES_WEB.with(|a| a.borrow_mut().push((destino, AccionWeb::Cerrar)))
                }
                (ID_WEB_IR, _) => {
                    ACCIONES_WEB.with(|a| a.borrow_mut().push((destino, AccionWeb::Ir)))
                }
                (ID_WEB_RECARGAR, _) => {
                    ACCIONES_WEB.with(|a| a.borrow_mut().push((destino, AccionWeb::Recargar)))
                }
                (ID_WEB_ZOOM_MENOS, _) => {
                    ACCIONES_WEB.with(|a| a.borrow_mut().push((destino, AccionWeb::Zoom(-10.0))))
                }
                (ID_WEB_ZOOM_PCT, _) => {
                    ACCIONES_WEB.with(|a| a.borrow_mut().push((destino, AccionWeb::Zoom(0.0))))
                }
                (ID_WEB_ZOOM_MAS, _) => {
                    ACCIONES_WEB.with(|a| a.borrow_mut().push((destino, AccionWeb::Zoom(10.0))))
                }
                (ID_WEB_EXTERNO, _) => {
                    ACCIONES_WEB.with(|a| a.borrow_mut().push((destino, AccionWeb::Externo)))
                }
                (ID_WEB_PIN, _) => {
                    ACCIONES_WEB.with(|a| a.borrow_mut().push((destino, AccionWeb::Pin)))
                }
                (ID_WEB_TAMANO_PEQUENO, _) => ACCIONES_WEB.with(|a| {
                    a.borrow_mut()
                        .push((destino, AccionWeb::Tamano(BOTON_TAMANOS[0])))
                }),
                (ID_WEB_TAMANO_MEDIANO, _) => ACCIONES_WEB.with(|a| {
                    a.borrow_mut()
                        .push((destino, AccionWeb::Tamano(BOTON_TAMANOS[1])))
                }),
                (ID_WEB_TAMANO_GRANDE, _) => ACCIONES_WEB.with(|a| {
                    a.borrow_mut()
                        .push((destino, AccionWeb::Tamano(BOTON_TAMANOS[2])))
                }),
                _ => {}
            }
        }
        // 0.6.4: web-bar buttons are owner-drawn in the theme.
        WM_DRAWITEM => {
            // SAFETY: lparam points at the DRAWITEMSTRUCT Windows
            // filled in for this message.
            let item = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
            dibujar_boton(item);
            return LRESULT(1);
        }
        // ft.15: theme colours for the native controls. 0.6.4: the
        // address/search fields get their own darker well so they
        // read as fields. 0.6.6 panel: title in full text, labels,
        // hint and download aviso in the soft role — nothing left
        // in raw Win32 white.
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
            let colores = COLORES.with(|c| *c.borrow());
            // SAFETY: lparam is the control asking for colours.
            let id = unsafe { GetDlgCtrlID(HWND(lparam.0 as *mut core::ffi::c_void)) } as usize;
            let (fondo, texto) = if msg == WM_CTLCOLOREDIT || msg == WM_CTLCOLORLISTBOX {
                (colores.campo(), colores.texto)
            } else if msg == WM_CTLCOLORSTATIC
                && (id == 0 || id == ID_WEB_ETIQUETA || id == ID_WEB_AVISO)
            {
                (colores.superficie, colores.texto_suave)
            } else {
                (colores.superficie, colores.texto)
            };
            // SAFETY: wparam is the DC to colour; brush is cached per
            // colour and intentionally leaked (one per theme colour).
            unsafe {
                let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut core::ffi::c_void);
                SetTextColor(hdc, COLORREF(rgb_a_colorref(texto)));
                SetBkColor(hdc, COLORREF(rgb_a_colorref(fondo)));
            }
            return LRESULT(brush_de(fondo) as isize);
        }
        WM_ERASEBKGND => {
            if NATIVAS.with(|n| n.borrow().contains(&(hwnd.0 as isize))) {
                let colores = COLORES.with(|c| *c.borrow());
                // SAFETY: painting our own background with theme colour.
                unsafe {
                    let destino =
                        windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut core::ffi::c_void);
                    let mut rect = RECT::default();
                    let _ =
                        windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &raw mut rect);
                    // 0.6.5: doble buffer también aquí (superficie +
                    // pozo en memoria, un BitBlt), sin frame a medias.
                    let ancho = (rect.right - rect.left).max(1);
                    let alto = (rect.bottom - rect.top).max(1);
                    let mem = CreateCompatibleDC(Some(destino));
                    let bitmap = CreateCompatibleBitmap(destino, ancho, alto);
                    let (hdc, viejo_bitmap) = if !mem.is_invalid() && !bitmap.is_invalid() {
                        (mem, SelectObject(mem, bitmap.into()))
                    } else {
                        (destino, Default::default())
                    };
                    let brush = CreateSolidBrush(COLORREF(rgb_a_colorref(colores.superficie)));
                    FillRect(hdc, &rect, brush);
                    let _ = DeleteObject(brush.into());
                    // 0.6.5: el pozo de la dirección, redondeado con
                    // AA detrás del EDIT (antes el EDIT llevaba una
                    // región dentada). Solo en el popup de la barra.
                    if POPUP_WEB.with(|m| m.borrow().contains_key(&(hwnd.0 as isize)))
                        && let Some((pozo, radio)) =
                            POZO_DIRECCION.with(|p| p.borrow().get(&(hwnd.0 as isize)).copied())
                    {
                        gdiplus_aa::rect_redondeado(
                            hdc.0,
                            (pozo.left, pozo.top, pozo.right, pozo.bottom),
                            radio as f32,
                            colores.campo(),
                            colores.borde,
                        );
                    }
                    if hdc != destino {
                        let _ = BitBlt(destino, 0, 0, ancho, alto, Some(hdc), 0, 0, SRCCOPY);
                        SelectObject(hdc, viejo_bitmap);
                        let _ = DeleteObject(bitmap.into());
                        let _ = DeleteDC(hdc);
                    }
                }
                return LRESULT(1);
            }
        }
        WM_ACTIVATE => {
            norbanner_shell::log::line(&format!(
                "plugin overlay {:#x}: {}",
                hwnd.0 as isize,
                if wparam.0 == 0 {
                    "deactivated"
                } else {
                    "activated (keyboard focus)"
                }
            ));
        }
        _ => {}
    }
    // SAFETY: plain default handling; children are ours/the app's.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// 0xRRGGBB (theme hex) -> COLORREF 0x00BBGGRR.
fn rgb_a_colorref(rgb: u32) -> u32 {
    ((rgb & 0xFF) << 16) | (rgb & 0xFF00) | ((rgb >> 16) & 0xFF)
}

fn brush_de(rgb: u32) -> isize {
    thread_local! {
        static CACHE: RefCell<HashMap<u32, isize>> = RefCell::new(HashMap::new());
    }
    CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        *cache.entry(rgb).or_insert_with(|| {
            // SAFETY: brush intentionally kept for the process life.
            unsafe { CreateSolidBrush(COLORREF(rgb_a_colorref(rgb))).0 as isize }
        })
    })
}

/// 0.6.5: antialiasing de verdad para la barra web. La 0.6.4 se veía
/// «pixelada» (Tony) porque GDI `RoundRect` + pluma de 1 px no tiene
/// antialiasing y las regiones de ventana (`CreateRoundRectRgn`) son
/// una máscara binaria: cada curva era una escalera. Ahora las
/// píldoras y el pozo de la dirección se dibujan con GDI+ en modo
/// AntiAlias (la misma API plana que ya usa gaming_overlay.rs, sin
/// dependencias nuevas) y las esquinas del popup las redondea DWM
/// (`DWMWA_WINDOW_CORNER_PREFERENCE`), que compone con AA. El texto
/// sigue con DrawTextW/ClearType y su font-linking para ⟳ ↗ ✕.
/// Si GDI+ no arranca, se cae al dibujo GDI de la 0.6.4.
mod gdiplus_aa {
    use std::ffi::c_void;
    use std::sync::OnceLock;

    #[repr(C)]
    struct StartupInput {
        version: u32,
        debug_event_callback: *mut c_void,
        suppress_background_thread: i32,
        suppress_external_codecs: i32,
    }

    #[link(name = "gdiplus")]
    unsafe extern "system" {
        fn GdiplusStartup(
            token: *mut usize,
            input: *const StartupInput,
            output: *mut c_void,
        ) -> i32;
        fn GdipCreateFromHDC(hdc: *mut c_void, graphics: *mut *mut c_void) -> i32;
        fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
        fn GdipSetSmoothingMode(graphics: *mut c_void, mode: i32) -> i32;
        fn GdipSetPixelOffsetMode(graphics: *mut c_void, mode: i32) -> i32;
        fn GdipCreatePath(fill_mode: i32, path: *mut *mut c_void) -> i32;
        fn GdipDeletePath(path: *mut c_void) -> i32;
        fn GdipAddPathArc(
            path: *mut c_void,
            x: f32,
            y: f32,
            width: f32,
            height: f32,
            start_angle: f32,
            sweep_angle: f32,
        ) -> i32;
        fn GdipClosePathFigure(path: *mut c_void) -> i32;
        fn GdipCreateSolidFill(argb: u32, brush: *mut *mut c_void) -> i32;
        fn GdipDeleteBrush(brush: *mut c_void) -> i32;
        fn GdipFillPath(graphics: *mut c_void, brush: *mut c_void, path: *mut c_void) -> i32;
        fn GdipCreatePen1(argb: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
        fn GdipDeletePen(pen: *mut c_void) -> i32;
        fn GdipDrawPath(graphics: *mut c_void, pen: *mut c_void, path: *mut c_void) -> i32;
    }


    fn arrancado() -> bool {
        static TOKEN: OnceLock<bool> = OnceLock::new();
        *TOKEN.get_or_init(|| {
            let input = StartupInput {
                version: 1,
                debug_event_callback: std::ptr::null_mut(),
                suppress_background_thread: 0,
                suppress_external_codecs: 0,
            };
            let mut token = 0usize;
            // SAFETY: arranque único para toda la vida del proceso;
            // nunca se apaga (como hace el propio shell con D2D).
            unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) == 0 }
        })
    }

    /// Rounded rect with antialiased fill + 1px border, inset half a
    /// pixel so the border sits inside `rect`. Colours are 0xRRGGBB.
    /// Returns false if GDI+ is unavailable (caller falls back to GDI).
    pub fn rect_redondeado(
        hdc: *mut c_void,
        rect: (i32, i32, i32, i32),
        radio: f32,
        fill: u32,
        edge: u32,
    ) -> bool {
        if !arrancado() {
            return false;
        }
        let (x, y, right, bottom) = rect;
        let w = (right - x) as f32;
        let h = (bottom - y) as f32;
        if w < 2.0 || h < 2.0 {
            return false;
        }
        let r = radio.clamp(0.0, (w.min(h) / 2.0).max(0.0));
        let d = r * 2.0;
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let (w, h) = (w - 1.0, h - 1.0);
        // SAFETY: every GDI+ object made here is deleted before
        // returning, on success and on failure alike.
        unsafe {
            let mut graphics: *mut c_void = std::ptr::null_mut();
            if GdipCreateFromHDC(hdc, &mut graphics) != 0 || graphics.is_null() {
                return false;
            }
            // SmoothingModeAntiAlias = 4, PixelOffsetModeHalf = 4.
            GdipSetSmoothingMode(graphics, 4);
            GdipSetPixelOffsetMode(graphics, 4);
            let mut path: *mut c_void = std::ptr::null_mut();
            let ok = GdipCreatePath(0, &mut path) == 0 && !path.is_null();
            let mut hecho = false;
            if ok {
                let arcos = [
                    (x, y, 180.0),
                    (x + w - d, y, 270.0),
                    (x + w - d, y + h - d, 0.0),
                    (x, y + h - d, 90.0),
                ];
                let mut bien = true;
                for (ax, ay, angulo) in arcos {
                    bien &= GdipAddPathArc(path, ax, ay, d, d, angulo, 90.0) == 0;
                }
                bien &= GdipClosePathFigure(path) == 0;
                if bien {
                    let mut brush: *mut c_void = std::ptr::null_mut();
                    if GdipCreateSolidFill(0xFF00_0000 | fill, &mut brush) == 0
                        && !brush.is_null()
                    {
                        hecho = GdipFillPath(graphics, brush, path) == 0;
                        GdipDeleteBrush(brush);
                    }
                    let mut pen: *mut c_void = std::ptr::null_mut();
                    // UnitPixel = 2.
                    if GdipCreatePen1(0xFF00_0000 | edge, 1.0, 2, &mut pen) == 0
                        && !pen.is_null()
                    {
                        hecho &= GdipDrawPath(graphics, pen, path) == 0;
                        GdipDeletePen(pen);
                    } else {
                        hecho = false;
                    }
                }
                GdipDeletePath(path);
            }
            GdipDeleteGraphics(graphics);
            hecho
        }
    }

}

/// 0.8.0: el chip ⚙ es su propia ventana layered con alpha
/// por píxel. La 0.7.9 lo recortaba con una región elíptica
/// dentro del popup del panel, pero DWM seguía dibujando el
/// marco/sombra rectangulares del popup alrededor (Tony:
/// «sigue borde cuadrado») y la región es una máscara binaria
/// sin AA. Ahora fuera del círculo el alpha es 0 de verdad:
/// se ve la página, no hay marco ni sombra cuadrada, el clic
/// solo entra en el círculo (alpha 0 atraviesa + WM_NCHITTEST
/// circular) y el borde lleva AA por supersampling. El panel
/// sigue siendo el popup de siempre con sus controles hijos
/// (que no componen en una ventana layered); chip y panel se
/// alternan, nunca se ven a la vez. Tamaños 32/40/52, pin,
/// hover, badge y panel quedan como estaban.
#[derive(Clone, Copy, Default)]
struct EstadoChip {
    hover: bool,
    pressed: bool,
    badge: bool,
    /// Se está mostrando (dibujar solo entonces: un
    /// UpdateLayeredWindow sobre una ventana oculta podría
    /// resucitarla).
    mostrado: bool,
    x: i32,
    y: i32,
    lado: i32,
}

thread_local! {
    /// Estado del chip ⚙ layered por hwnd (0.8.0).
    static CHIPS: RefCell<HashMap<isize, EstadoChip>> = RefCell::new(HashMap::new());
}

const CLASS_CHIP: PCWSTR = w!("NovannerChipConfig");

/// Píxeles del chip: BGRA premultiplicado (lo que pide
/// UpdateLayeredWindow con AC_SRC_ALPHA), `lado` x `lado`,
/// fuera del círculo alpha 0. Círculo con anillo, engranaje
/// de 8 dientes (las mismas proporciones que el GDI+ de la
/// 0.6.6) y badge opcional dentro del círculo. AA por
/// supersampling 4x4; función pura y testeable. Colores
/// 0xRRGGBB.
fn pixeles_chip(
    lado: i32,
    fill: u32,
    edge: u32,
    ink: u32,
    badge: Option<(u32, u32)>,
) -> Vec<u32> {
    let lado = lado.max(1);
    let l = lado as f32;
    let (cx, cy) = (l / 2.0, l / 2.0);
    let radio = l / 2.0 - 0.5;
    let anillo = (l / 40.0).max(1.0);
    let (r_punta, r_raiz, r_hueco) = (l * 0.34, l * 0.255, l * 0.115);
    let radio_badge = (l * 0.15).clamp(4.0, l * 0.18);
    let diag = (l / 2.0 - radio_badge - 1.0) / std::f32::consts::SQRT_2;
    let (bx, by) = (cx + diag, cy - diag);
    let color_en = |x: f32, y: f32| -> Option<u32> {
        let (dx, dy) = (x - cx, y - cy);
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > radio {
            return None;
        }
        if badge.is_some() {
            let (bdx, bdy) = (x - bx, y - by);
            let bdist = (bdx * bdx + bdy * bdy).sqrt();
            if bdist <= radio_badge {
                let (bfill, bedge) = badge.unwrap();
                return Some(if bdist > radio_badge - 1.5 { bedge } else { bfill });
            }
        }
        // Engranaje: distancia al centro contra el radio del
        // diente en ese ángulo (punta/raíz con flanco recto).
        if dist > r_hueco {
            let sector = std::f32::consts::FRAC_PI_4;
            let angulo = dy.atan2(dx).rem_euclid(sector);
            let da = (angulo - sector / 2.0).abs();
            let limite = if da <= 0.115 {
                r_punta
            } else if da >= 0.21 {
                r_raiz
            } else {
                r_punta + (r_raiz - r_punta) * (da - 0.115) / (0.21 - 0.115)
            };
            if dist <= limite {
                return Some(ink);
            }
        }
        Some(if dist > radio - anillo { edge } else { fill })
    };
    let mut pixeles = vec![0u32; (lado * lado) as usize];
    const SS: i32 = 4;
    for py in 0..lado {
        for px in 0..lado {
            let (mut r, mut g, mut b, mut cuenta) = (0u32, 0u32, 0u32, 0u32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = px as f32 + (sx as f32 + 0.5) / SS as f32;
                    let y = py as f32 + (sy as f32 + 0.5) / SS as f32;
                    if let Some(c) = color_en(x, y) {
                        r += (c >> 16) & 0xFF;
                        g += (c >> 8) & 0xFF;
                        b += c & 0xFF;
                        cuenta += 1;
                    }
                }
            }
            if cuenta > 0 {
                // Premultiplicado: color medio x cobertura.
                let total = (SS * SS) as u32;
                let a = cuenta * 255 / total;
                let premul = |suma: u32| suma / total;
                pixeles[(py * lado + px) as usize] =
                    (a << 24) | (premul(r) << 16) | (premul(g) << 8) | premul(b);
            }
        }
    }
    pixeles
}

/// ¿Cae el punto (coords de ventana) dentro del círculo del
/// chip? El clic solo entra en el círculo (0.8.0).
fn chip_dentro(lado: i32, x: i32, y: i32) -> bool {
    let l = lado as f32;
    let (dx, dy) = (x as f32 + 0.5 - l / 2.0, y as f32 + 0.5 - l / 2.0);
    dx * dx + dy * dy <= (l / 2.0) * (l / 2.0)
}

/// Dibuja el chip layered en su sitio guardado (posición,
/// tamaño, hover/pressed/badge del estado). Solo si se está
/// mostrando; quieto no se llama (sin parpadeo).
fn dibujar_chip(hwnd: HWND) {
    let estado = CHIPS.with(|c| c.borrow().get(&(hwnd.0 as isize)).copied());
    let Some(estado) = estado.filter(|e| e.mostrado && e.lado > 0) else {
        return;
    };
    let colores = COLORES.with(|c| *c.borrow());
    let (fill, ink) = if estado.pressed {
        (colores.primario, colores.sobre_primario)
    } else if estado.hover {
        (colores.boton_hover(), colores.texto)
    } else {
        (colores.boton(), colores.texto)
    };
    let edge = if estado.pressed {
        colores.primario
    } else {
        colores.borde
    };
    let pixeles = pixeles_chip(
        estado.lado,
        fill,
        edge,
        ink,
        estado.badge.then_some((colores.primario, colores.superficie)),
    );
    // SAFETY: DIB propio, copiado y soltado aquí; el
    // UpdateLayeredWindow es atómico (sin frame a medias).
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: estado.lado,
                biHeight: -estado.lado,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let dib = CreateDIBSection(
            Some(screen),
            &raw const info,
            DIB_RGB_COLORS,
            &raw mut bits,
            None,
            0,
        );
        if let Ok(dib) = dib
            && !bits.is_null()
            && !mem.is_invalid()
        {
            std::ptr::copy_nonoverlapping(
                pixeles.as_ptr(),
                bits.cast::<u32>(),
                pixeles.len(),
            );
            let viejo = SelectObject(mem, dib.into());
            let destino = POINT {
                x: estado.x,
                y: estado.y,
            };
            let tamano = SIZE {
                cx: estado.lado,
                cy: estado.lado,
            };
            let origen = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                hwnd,
                Some(screen),
                Some(&raw const destino),
                Some(&raw const tamano),
                Some(mem),
                Some(&raw const origen),
                COLORREF(0),
                Some(&raw const blend),
                ULW_ALPHA,
            );
            SelectObject(mem, viejo);
            let _ = DeleteObject(dib.into());
        }
        if !mem.is_invalid() {
            let _ = DeleteDC(mem);
        }
        ReleaseDC(None, screen);
    }
}

/// WndProc del chip ⚙ layered (0.8.0): hover, pressed y clic
/// solo dentro del círculo; el clic encola la misma acción
/// que el botón de la 0.7.9 (abrir/cerrar el panel).
unsafe extern "system" fn chip_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let estado = CHIPS.with(|c| c.borrow().get(&(hwnd.0 as isize)).copied());
    let Some(estado) = estado else {
        // SAFETY: plain default handling.
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    };
    // Coordenadas de cliente desde el lparam (ratón) o de
    // pantalla (WM_NCHITTEST).
    let punto = |pantalla: bool| -> (i32, i32) {
        let x = (lparam.0 & 0xFFFF) as i16 as i32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
        if pantalla {
            (x - estado.x, y - estado.y)
        } else {
            (x, y)
        }
    };
    let fijar = |cambio: &dyn Fn(&mut EstadoChip)| -> bool {
        CHIPS.with(|c| {
            let mut mapa = c.borrow_mut();
            match mapa.get_mut(&(hwnd.0 as isize)) {
                Some(e) => {
                    let antes = (e.hover, e.pressed);
                    cambio(e);
                    antes != (e.hover, e.pressed)
                }
                None => false,
            }
        })
    };
    match msg {
        WM_NCHITTEST => {
            let (x, y) = punto(true);
            return LRESULT(if chip_dentro(estado.lado, x, y) {
                HTCLIENT as isize
            } else {
                HTTRANSPARENT as isize
            });
        }
        WM_MOUSEMOVE => {
            let (x, y) = punto(false);
            let dentro = chip_dentro(estado.lado, x, y);
            if fijar(&|e| e.hover = dentro) {
                dibujar_chip(hwnd);
            }
            if dentro && !estado.hover {
                // SAFETY: pedir el aviso de salida.
                unsafe {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut track);
                }
            }
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            if fijar(&|e| e.hover = false) {
                dibujar_chip(hwnd);
            }
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let (x, y) = punto(false);
            if chip_dentro(estado.lado, x, y) {
                // SAFETY: captura propia hasta soltar.
                unsafe {
                    let _ = SetCapture(hwnd);
                }
                if fijar(&|e| {
                    e.pressed = true;
                    e.hover = true;
                }) {
                    dibujar_chip(hwnd);
                }
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let (x, y) = punto(false);
            let dentro = chip_dentro(estado.lado, x, y);
            let estaba = estado.pressed;
            // SAFETY: soltar la captura propia.
            unsafe {
                let _ = ReleaseCapture();
            }
            if fijar(&|e| e.pressed = false) {
                dibujar_chip(hwnd);
            }
            if estaba && dentro {
                ACCIONES_WEB.with(|a| {
                    a.borrow_mut()
                        .push((overlay_de(hwnd), AccionWeb::Config));
                });
            }
            return LRESULT(0);
        }
        WM_CAPTURECHANGED => {
            if fijar(&|e| e.pressed = false) {
                dibujar_chip(hwnd);
            }
            return LRESULT(0);
        }
        _ => {}
    }
    // SAFETY: plain default handling.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn registrar_clase_chip() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // SAFETY: registering our own class once. Sin fondo de
        // clase: el alpha por píxel manda, nada cuadrado.
        unsafe {
            let instance = GetModuleHandleW(None).unwrap_or_default();
            let class = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(chip_proc),
                hInstance: instance.into(),
                lpszClassName: CLASS_CHIP,
                ..Default::default()
            };
            RegisterClassW(&class);
        }
    });
}


/// 0.6.5: esquinas redondeadas compuestas por DWM (con AA) para el
/// popup del ⚙/panel, en vez de la región dentada de la 0.6.4, y
/// borde del color del tema. En Windows sin soporte (10) el atributo
/// falla en silencio y las esquinas quedan rectas, sin romperse.
fn esquinas_dwm(hwnd: HWND) {
    let borde = COLORES.with(|c| c.borrow().borde);
    // 0.6.5: aplicar solo si cambió (crear/tema); reafirmarlo en
    // cada layout era churn de composición sin necesidad.
    thread_local! {
        static APLICADO: RefCell<HashMap<isize, u32>> = RefCell::new(HashMap::new());
    }
    let ya = APLICADO.with(|a| {
        let mut a = a.borrow_mut();
        if a.get(&(hwnd.0 as isize)) == Some(&borde) {
            true
        } else {
            a.insert(hwnd.0 as isize, borde);
            false
        }
    });
    if ya {
        return;
    }
    // SAFETY: atributos sobre nuestra propia ventana popup.
    unsafe {
        // DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2.
        let preferencia: u32 = 2;
        let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd,
            windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(33),
            &raw const preferencia as *const core::ffi::c_void,
            4,
        );
        // DWMWA_BORDER_COLOR = 34, COLORREF del tema.
        let color: u32 = rgb_a_colorref(borde);
        let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd,
            windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(34),
            &raw const color as *const core::ffi::c_void,
            4,
        );
    }
}

fn register_class() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // SAFETY: registering our own class once.
        unsafe {
            let instance = GetModuleHandleW(None).unwrap_or_default();
            let class = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(plugin_proc),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassW(&class);
        }
    });
}

pub struct PluginHost {
    inicio: Instant,
    views: Vec<View>,
    /// 0.6.1: ONE WebView2 environment/profile for every plugin webview
    /// (web pages, their control bars and HTML plugins). Each separate
    /// environment spawns its own browser/GPU/network/storage/crashpad
    /// processes — Tony's Task Manager showed two full sets (16
    /// processes). The profile folder is the one `tipo: "web"` pages
    /// already used (`webview/pagina-web`), so existing logins survive;
    /// control bars and HTML plugins keep no session of their own worth
    /// keeping. Consequence, documented in Settings: web widgets share
    /// one session/cookies, like tabs of one browser.
    context: Option<WebContext>,
    manifests: Vec<Manifest>,
    scanned: Option<Instant>,
    /// 0.6.8: bundled plugins sync to APPDATA once per process, not
    /// on every 2 s rescan. The bundled copies only change when the
    /// installer updates (which restarts the shell), while the old
    /// every-scan byte comparison read every bundled manifest/entry
    /// from disk on the input-pumping thread every couple of
    /// seconds — and would also overwrite a user's APPDATA edit of
    /// a bundled plugin within 2 s of making it.
    incluidos_sincronizados: bool,
    /// 0.6.8 typing-latency diagnostics since the last cpu-diag
    /// line: sync calls, their total/worst ms, and how often the
    /// z-order sink was skipped because a web card had focus.
    diag_syncs: u32,
    diag_sync_ms: u64,
    diag_sync_max_ms: u64,
    diag_sink_omitidos: u32,
    diag_ultimo_log_ms: u64,
    tema_json: String,
    /// Bridge requests from the pages: (plugin id, instance, JSON).
    inbox: Receiver<(String, String, String)>,
    outbox: Sender<(String, String, String)>,
    /// Installed-apps list for the native `tipo: "app"` selector.
    apps_cache: Option<Vec<(String, String, bool)>>,
    /// Cards the user asked to remove from the native menu (ft.15);
    /// the desktop drains this and drops the widget.
    quitar: Vec<(String, String)>,
    /// 0.7.0 arranque en dos tiempos: ms (desde que el proceso
    /// empezó) en que se creó el último widget, si queda alguno por
    /// crear por el escalonado, y si el escalonado ya terminó (desde
    /// ahí un widget nuevo se crea al instante, como siempre).
    arranque_ultimo_creado_ms: Option<u64>,
    arranque_pendiente: bool,
    arranque_completo: bool,
    /// 0.7.6: modo ligero efectivo (suspensión antes y, si el
    /// entorno WebView2 nace ahora, sin aceleración GPU).
    ligero: bool,
    /// 0.7.7: entradas del menú contextual apagadas en
    /// Configuración (`menuOcultas`); el menú nativo de la tarjeta
    /// de aplicación las respeta igual que los demás menús.
    menu_ocultas: Vec<String>,
    /// Con qué modo nació el entorno WebView2 compartido, si ya
    /// nació: cambiarlo exige reiniciar la shell.
    entorno_ligero: Option<bool>,
}

impl Default for PluginHost {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginHost {
    #[must_use]
    pub fn new() -> Self {
        let (outbox, inbox) = channel();
        Self {
            inicio: Instant::now(),
            views: Vec::new(),
            context: None,
            manifests: Vec::new(),
            scanned: None,
            incluidos_sincronizados: false,
            diag_syncs: 0,
            diag_sync_ms: 0,
            diag_sync_max_ms: 0,
            diag_sink_omitidos: 0,
            diag_ultimo_log_ms: 0,
            tema_json: String::new(),
            inbox,
            outbox,
            apps_cache: None,
            quitar: Vec::new(),
            arranque_ultimo_creado_ms: None,
            arranque_pendiente: false,
            arranque_completo: false,
            ligero: false,
            menu_ocultas: Vec::new(),
            entorno_ligero: None,
        }
    }

    /// 0.7.6: fija el modo ligero efectivo. Devuelve `true` si la
    /// parte WebView2 (sin GPU) necesita reiniciar la shell porque
    /// el entorno compartido ya nació con los otros argumentos;
    /// la suspensión anticipada aplica en vivo igualmente.
    pub fn set_ligero(&mut self, ligero: bool) -> bool {
        self.ligero = ligero;
        self.entorno_ligero.is_some_and(|nacio| nacio != ligero)
    }

    /// 0.7.7: fija las entradas del menú contextual apagadas.
    pub fn set_menu_ocultas(&mut self, ocultas: &[String]) {
        self.menu_ocultas = ocultas.to_vec();
    }

    /// Installed plugins, rescanned every couple of seconds so dropping a
    /// folder in makes it appear without restarting.
    pub fn manifests(&mut self) -> &[Manifest] {
        if self
            .scanned
            .is_none_or(|at| at.elapsed() > Duration::from_secs(2))
        {
            // 0.6.8: once per process (see the field). The first
            // scan still delivers an updated bundled plugin after
            // an installer update, exactly as ft.13 needed.
            if !self.incluidos_sincronizados {
                self.incluidos_sincronizados = true;
                sync_incluidos();
            }
            self.manifests = scan();
            self.scanned = Some(Instant::now());
        }
        &self.manifests
    }

    /// 0.6.8: a web card (or its ⚙ popup) is the foreground window:
    /// Tony is typing in the page, or about to. The shell gives that
    /// input priority — desktop/screen animation ticks and the
    /// z-order sink stand down while it holds, because every one of
    /// them runs on the same thread that pumps the page's keyboard
    /// messages, and a blocked pump batches keystrokes into whole
    /// words appearing at once.
    ///
    /// 0.6.9: the pause only applies OUTSIDE desktop edit mode. A
    /// card being edited never counts as focused, so entering the
    /// editor clears the pause at once (animation and sink resume)
    /// even before the foreground transfer in `sync` lands.
    pub fn web_enfocado(&self) -> bool {
        if !self
            .views
            .iter()
            .any(|v| v.page.is_some() && overlay_mostrado(v.visible, v.editando))
        {
            return false;
        }
        // SAFETY: read-only foreground query.
        let frente = unsafe { GetForegroundWindow() };
        self.views.iter().any(|v| {
            v.page.is_some()
                && !v.editando
                && (v.hwnd == frente
                    || v.controles_web
                        .as_ref()
                        .is_some_and(|b| b.ventana == frente))
        })
    }

    /// 0.6.8: the light 33 ms poll while a panel is open or a ⚙ is
    /// hidden: only the cursor/Escape/click checks. It used to run
    /// the whole desktop `sync_plugins` (desired-list rebuild,
    /// theme JSON, manifest rescan/clone, z-order sink) thirty
    /// times a second on the input thread.
    pub fn sondear_panel_web(&mut self) {
        self.sondear_cursor();
    }

    /// 0.6.8: drains the typing-latency counters for the cpu-diag
    /// line: (syncs, sync total ms, sync worst ms, sinks skipped
    /// while a web card had focus, a web card has focus now).
    pub fn diag(&mut self) -> (u32, u64, u64, u32, bool) {
        let out = (
            self.diag_syncs,
            self.diag_sync_ms,
            self.diag_sync_max_ms,
            self.diag_sink_omitidos,
            self.web_enfocado(),
        );
        self.diag_syncs = 0;
        self.diag_sync_ms = 0;
        self.diag_sync_max_ms = 0;
        self.diag_sink_omitidos = 0;
        out
    }

    /// Keeps the overlay cards matching what the desktop wants: creates,
    /// moves, shows, hides and destroys them, answers bridge requests,
    /// and pushes theme changes into the pages.
    /// Shell going away: restore every embedded app window to the
    /// desktop and destroy the overlays. Never kills the apps.
    pub fn shutdown(&mut self) {
        for view in self.views.drain(..) {
            destroy(view);
        }
    }

    /// 0.6.3: native-control actions are waiting (a ⚙ click, an
    /// app-card button). The shell only renders when something
    /// wants a frame, and `sync` — which drains these — runs from
    /// render; without this a click on a quiet desktop waited for
    /// the next unrelated frame.
    /// 0.7.0: quedan widgets por crear por el escalonado del
    /// arranque; el shell arma un temporizador con el respiro que
    /// falta en vez de girar en vacío esperando.
    #[must_use]
    pub fn creacion_pendiente(&self) -> bool {
        self.arranque_pendiente && !self.arranque_completo
    }

    /// Ms que faltan para poder crear el siguiente widget (0 si ya).
    #[must_use]
    pub fn respiro_restante_ms(&self) -> u64 {
        self.arranque_ultimo_creado_ms.map_or(0, |ultimo| {
            norbanner_core::arranque::RESPIRO_WIDGET_MS
                .saturating_sub(crate::arranque::ms().saturating_sub(ultimo))
        })
    }

    pub fn has_pending(&self) -> bool {
        ACCIONES_WEB.with(|a| !a.borrow().is_empty())
            || ACCIONES.with(|a| !a.borrow().is_empty())
            || CLICS.with(|c| !c.borrow().is_empty())
    }

    /// 0.6.6: the pointer poll must stay alive while a settings
    /// panel is open (click outside / Escape closes it at once,
    /// 0.5.1 behaviour) or while a ⚙ button is hidden by its pin
    /// (hovering the corner reveals it). Otherwise sync only runs
    /// on render frames and both would lag on a quiet desktop.
    pub fn panel_web_activo(&self) -> bool {
        self.views.iter().any(|v| {
            v.visible
                && !v.editando
                && v.page.is_some()
                && (v.panel_abierto || !v.barra_visible)
        })
    }

    /// App windows already claimed by a card, so two cards never
    /// fight over the same window.
    fn reclamadas(&self) -> HashSet<isize> {
        self.views
            .iter()
            .filter_map(|v| v.app.as_ref().and_then(|a| a.hwnd_isize()))
            .collect()
    }

    /// Cards to remove (native menu "Quitar tarjeta", ft.15).
    pub fn take_quitar(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.quitar)
    }

    /// Cursor/Escape/click checks for hidden app bars, open web
    /// panels and hidden ⚙ buttons. Split out of `sync` in 0.6.8
    /// so the 33 ms poll can run only this (see
    /// `sondear_panel_web`).
    fn sondear_cursor(&mut self) {
        // ft.16: hover strip of a hidden app bar — poll the cursor
        // instead of mouse tracking on a child the embedded app
        // covers. In the top strip: reveal; below the revealed bar:
        // fold back. Pinned/editing: untouched. 0.5.3: only poll
        // when some card actually needs the cursor (hidden app bar,
        // open settings panel, or a ⚙ hidden by its pin waiting for
        // a corner hover, 0.6.6); sync runs every frame.
        let necesita_cursor = self.views.iter().any(|v| {
            v.visible
                && !v.editando
                && ((v.app.as_ref().is_some_and(|a| !a.panel && !a.barra_visible))
                    || (v.page.is_some() && (v.panel_abierto || !v.barra_visible)))
        });
        if necesita_cursor {
            let mut punto = POINT::default();
            // SAFETY: read-only cursor query.
            let hay_cursor = unsafe { GetCursorPos(&raw mut punto).is_ok() };
            if hay_cursor {
                for view in &mut self.views {
                    let (Some(app), Some(nativa)) = (&view.app, &mut view.nativa) else {
                        continue;
                    };
                    if app.panel || app.barra_visible || view.editando || !view.visible {
                        if nativa.barra_expandida {
                            nativa.barra_expandida = false;
                            place(view);
                        }
                        continue;
                    }
                    let (x, y, w, _h) = view.rect;
                    let dentro_x = punto.x >= x && punto.x < x + w;
                    let franja = (BARRA_OCULTA * view.scale).round() as i32;
                    let barra = barra_nativa(view.scale);
                    let expandida = dentro_x
                        && punto.y >= y
                        && punto.y
                            < y + if nativa.barra_expandida {
                                barra
                            } else {
                                franja
                            };
                    if expandida != nativa.barra_expandida {
                        nativa.barra_expandida = expandida;
                        place(view);
                    }
                }
                // 0.6.6: the settings panel closes on Escape or a
                // click outside it (on the page or anywhere else),
                // pinned ⚙ or not — the old bar only folded when
                // unpinned, a panel is a flyout either way. The ✕
                // and the ⚙ itself are inside the panel rect, so
                // their clicks reach their buttons, not this check.
                // SAFETY: read-only key state query.
                let escape = unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) } < 0;
                if escape {
                    for view in &mut self.views {
                        if view.page.is_some() && view.panel_abierto && !view.editando {
                            cerrar_panel(view, true);
                        }
                    }
                }
                // SAFETY: read-only key state query.
                let clic = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0;
                if clic {
                    for view in &mut self.views {
                        if view.page.is_none() || !view.panel_abierto || view.editando {
                            continue;
                        }
                        let (px_, py, pw, ph) = rect_panel(view);
                        let dentro = punto.x >= px_
                            && punto.x < px_ + pw
                            && punto.y >= py
                            && punto.y < py + ph;
                        if !dentro {
                            // No focus steal: that click was for
                            // whatever is under it.
                            cerrar_panel(view, false);
                        }
                    }
                }
                // 0.6.6: a ⚙ hidden by its pin reveals itself while
                // the cursor is in the card's top-right corner zone
                // (or on the button itself), and hides again when
                // it leaves — hiding must never strand the panel
                // with no way back in.
                for view in &mut self.views {
                    if view.page.is_none()
                        || view.barra_visible
                        || view.panel_abierto
                        || view.editando
                        || !view.visible
                    {
                        if view.boton_revelado {
                            view.boton_revelado = false;
                            place(view);
                        }
                        continue;
                    }
                    let (x, y, w, _h) = view.rect;
                    // 0.6.7: the reveal zone grows with the ⚙ size.
                    let zona = ((view.boton_tamano + 24.0).max(64.0) * view.scale).round() as i32;
                    let en_esquina = punto.x >= x + w - zona
                        && punto.x < x + w
                        && punto.y >= y
                        && punto.y < y + zona;
                    let (bx, by, blado, _) = rect_boton(view);
                    let margen = (10.0 * view.scale).round() as i32;
                    let sobre_boton = punto.x >= bx - margen
                        && punto.x < bx + blado + margen
                        && punto.y >= by - margen
                        && punto.y < by + blado + margen;
                    let revelado = en_esquina || (view.boton_revelado && sobre_boton);
                    if revelado != view.boton_revelado {
                        view.boton_revelado = revelado;
                        place(view);
                    }
                }
            }
        }
    }

    pub fn sync(&mut self, desired: &[Desired], tema_json: &str) {
        // 0.6.8: time every sync for the typing-latency diag; a
        // slow one on this thread is keystrokes queueing up.
        let sync_inicio = Instant::now();
        // 0.6.2: sync runs on every rendered frame; parsing the theme
        // JSON each time was pure waste. Only when it changed.
        let tema_cambio = tema_json != self.tema_json;
        // ft.15: native app controls paint with the theme colours.
        if tema_cambio && let Ok(tema) = serde_json::from_str::<serde_json::Value>(tema_json) {
            let hex = |k: &str, defecto: u32| {
                tema[k]
                    .as_str()
                    .and_then(|s| u32::from_str_radix(s.trim_start_matches('#'), 16).ok())
                    .unwrap_or(defecto)
            };
            COLORES.with(|c| {
                *c.borrow_mut() = Colores {
                    superficie: hex("superficie", Colores::DEFECTO.superficie),
                    texto: hex("texto", Colores::DEFECTO.texto),
                    primario: hex("primario", Colores::DEFECTO.primario),
                    sobre_primario: hex("sobrePrimario", Colores::DEFECTO.sobre_primario),
                    borde: hex("borde", Colores::DEFECTO.borde),
                    texto_suave: hex("textoSuave", Colores::DEFECTO.texto_suave),
                }
            });
        }
        self.answer();
        // Fork ft.11: vista viva clicks bring the real app forward;
        // app cards poll for their window / the app closing.
        let clics: Vec<isize> = CLICS.with(|c| c.borrow_mut().drain(..).collect());
        for clic in clics {
            if let Some(view) = self.views.iter().find(|v| v.hwnd.0 as isize == clic) {
                if let Some(app) = &view.app {
                    if app.modo_efectivo == "vista" {
                        app.traer_frente();
                    }
                }
            }
        }
        let reclamadas = self.reclamadas();
        for view in &mut self.views {
            let overlay = view.hwnd;
            let cambio = match &mut view.app {
                Some(app) => app.sondear(overlay, &reclamadas),
                None => false,
            };
            if cambio {
                place(view);
                if let Some(nativa) = &mut view.nativa {
                    nativa.firma.clear();
                }
            }
        }
        // ft.15: native app-card actions (selector/bar/menu).
        let acciones: Vec<(isize, AccionApp)> =
            ACCIONES.with(|a| a.borrow_mut().drain(..).collect());
        for (hwnd, accion) in acciones {
            if let Some(index) = self.views.iter().position(|v| v.hwnd.0 as isize == hwnd) {
                self.aplicar_accion(index, accion);
            }
        }
        self.sondear_cursor();
        // 0.6.2: native web-bar actions.
        let acciones_web: Vec<(isize, AccionWeb)> =
            ACCIONES_WEB.with(|a| a.borrow_mut().drain(..).collect());
        for (hwnd, accion) in acciones_web {
            if let Some(index) = self.views.iter().position(|v| v.hwnd.0 as isize == hwnd) {
                self.aplicar_accion_web(index, accion);
            }
        }
        // Refresh native labels/list when app state changed.
        for index in 0..self.views.len() {
            if self.views[index].app.is_some() {
                self.refrescar_nativa(index);
            }
        }
        // 0.6.8: only (id, stamp) pairs, not a clone of every
        // manifest (strings, paths, permission lists) on every
        // sync. A card being created clones its one manifest below.
        self.manifests();
        let sellos: Vec<(String, Option<SystemTime>)> = self
            .manifests
            .iter()
            .map(|m| (m.id.clone(), m.stamp))
            .collect();
        // Match existing views to desired cards by plugin, in order.
        let mut taken = vec![false; self.views.len()];
        let mut plan: Vec<Option<usize>> = Vec::with_capacity(desired.len());
        for want in desired {
            let found = self
                .views
                .iter()
                .enumerate()
                .find(|(i, v)| {
                    !taken[*i]
                        && v.plugin == want.plugin
                        && v.instancia == want.instancia
                        && v.owner == want.owner
                        && sellos
                            .iter()
                            .find(|(id, _)| *id == want.plugin)
                            .is_some_and(|(_, stamp)| *stamp == v.manifest.stamp)
                })
                .map(|(i, _)| i);
            if let Some(i) = found {
                taken[i] = true;
            }
            plan.push(found);
        }
        // Destroy the views nobody wants (removed widget, edited files,
        // plugin uninstalled, screen changed).
        let mut kept = Vec::new();
        for (i, view) in self.views.drain(..).enumerate() {
            if taken[i] {
                kept.push(view);
            } else {
                destroy(view);
            }
        }
        self.views = kept;
        // The plan indexes the old vec; rebuild it against the kept views
        // by identity of plugin+owner order is fragile, so instead walk
        // desired again and claim views afresh.
        let mut claimed = vec![false; self.views.len()];
        // 0.7.0: durante el arranque los widgets se crean de uno en
        // uno, con respiro, y solo tras la primera pintura de la
        // barra (antes se creaban todos en el primer frame, antes de
        // pintar la barra: segundos de pantalla sin Novanner al
        // iniciar sesión). El que espera no nace invisible ni
        // suspendido: simplemente aún no se crea, y su tarjeta
        // nativa ya se ve en el escritorio. Terminado el arranque
        // (`arranque_completo`), crear es inmediato como siempre.
        let mut creados_esta_ronda = 0usize;
        let mut pendiente = false;
        // 0.6.8: while a web card has focus, no z-order sinking at
        // all (see `web_enfocado`); it resumes the sync after focus
        // leaves. Counted for the diag line. 0.6.9: never while
        // editing — the desired state already says so before the
        // per-view `editando` flags below catch up, and the editor
        // must not inherit the typing pause for even one sync.
        let enfocado =
            !desired.iter().any(|want| want.editando) && self.web_enfocado();
        let mut sink_omitidos = 0u32;
        for want in desired {
            if !sellos.iter().any(|(id, _)| *id == want.plugin) {
                continue;
            }
            let at = self
                .views
                .iter()
                .enumerate()
                .find(|(i, v)| {
                    !claimed[*i]
                        && v.plugin == want.plugin
                        && v.instancia == want.instancia
                        && v.owner == want.owner
                })
                .map(|(i, _)| i);
            let index = match at {
                Some(i) => {
                    claimed[i] = true;
                    i
                }
                None => {
                    if !self.arranque_completo
                        && !norbanner_core::arranque::puede_crear_widget(
                            crate::arranque::ya_pinto(),
                            creados_esta_ronda,
                            self.arranque_ultimo_creado_ms,
                            crate::arranque::ms(),
                        )
                    {
                        pendiente = true;
                        continue;
                    }
                    match self
                        .manifests
                        .iter()
                        .find(|m| m.id == want.plugin)
                        .cloned()
                        .and_then(|manifest| self.create(&manifest, want, tema_json))
                    {
                        Some(view) => {
                            creados_esta_ronda += 1;
                            self.arranque_ultimo_creado_ms = Some(crate::arranque::ms());
                            self.views.push(view);
                            claimed.push(true);
                            self.views.len() - 1
                        }
                        None => {
                            pendiente = true;
                            continue;
                        }
                    }
                }
            };
            let view = &mut self.views[index];
            if view.rect != want.rect || view.scale != want.scale || view.radio != want.radio {
                view.rect = want.rect;
                view.scale = want.scale;
                view.radio = want.radio;
                place(view);
            }
            // ft.12: self-heal — a card the desktop wants visible whose
            // overlay window is not (shown while covered, z-order sink,
            // WebView2 hiccup) used to sit as an empty native card with
            // only the grip title (Tony's Aplicación selector). Show it
            // again and re-place; cheap IsWindowVisible per sync.
            if overlay_mostrado(want.visible, want.editando)
                && !unsafe { IsWindowVisible(view.hwnd).as_bool() }
            {
                norbanner_shell::log::line(&format!(
                    "plugin {}: overlay estaba oculto debiendo verse; mostrando",
                    view.plugin
                ));
                view.visible = true;
                // SAFETY: our own window.
                unsafe {
                    let _ = ShowWindow(view.hwnd, SW_SHOWNOACTIVATE);
                }
                place(view);
            }
            if view.editando != want.editando {
                view.editando = want.editando;
                // 0.6.9: in edit mode the overlay hides behind the
                // native card's marker — every plugin kind, focused
                // or not, panel open or not (see `overlay_mostrado`).
                // The click-through styles stay as ft.14 left them,
                // so even a window something else re-shows cannot
                // steal the editor's clicks; leaving edit mode
                // restores real input and shows the same page again,
                // never reloaded. The ⚙ popup hides with it through
                // `layout_controles_web` (place, below).
                // SAFETY: our own window.
                unsafe {
                    let ex = GetWindowLongPtrW(view.hwnd, GWL_EXSTYLE);
                    let bits = (WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) as isize;
                    let nuevo = if want.editando { ex | bits } else { ex & !bits };
                    if nuevo != ex {
                        SetWindowLongPtrW(view.hwnd, GWL_EXSTYLE, nuevo);
                    }
                    let _ = ShowWindow(
                        view.hwnd,
                        if overlay_mostrado(want.visible, want.editando) {
                            SW_SHOWNOACTIVATE
                        } else {
                            SW_HIDE
                        },
                    );
                    // Entering the editor with this card (or its ⚙
                    // popup) in the foreground: hand the foreground
                    // to the desktop layer being edited, so the
                    // keyboard stops going to the hidden page and
                    // `web_enfocado` clears for real, not just by
                    // the edit-mode gate.
                    if want.editando {
                        let frente = GetForegroundWindow();
                        if frente == view.hwnd
                            || view
                                .controles_web
                                .as_ref()
                                .is_some_and(|b| b.ventana == frente)
                        {
                            let _ = SetForegroundWindow(view.owner);
                        }
                    }
                }
                norbanner_shell::log::line(&format!(
                    "plugin {}: {}",
                    view.plugin,
                    if want.editando {
                        "editando escritorio; overlay oculto tras el marcador"
                    } else {
                        "fuera de edicion; overlay interactivo"
                    }
                ));
                place(view);
            }
            // 0.6.6: edit mode closes the settings panel (dragging/
            // resizing the card with it open would fight the native
            // drag). 0.6.9: checked every sync, not just on entering,
            // so a bridge request cannot reopen it over the editor;
            // the ⚙ hides too — the marker names the card, and
            // nothing of the widget may float over the editor.
            // Outside edit mode the panel simply follows the card
            // through `place`.
            if want.editando && view.panel_abierto {
                view.panel_abierto = false;
                norbanner_shell::log::line(&format!(
                    "plugin web {}/{}: panel cerrado al entrar en edicion",
                    view.plugin, view.instancia
                ));
                place(view);
            }
            if view.visible != want.visible {
                view.visible = want.visible;
                // SAFETY: our own window. 0.6.9: a desktop becoming
                // visible mid-edit must not resurrect the overlay
                // over the marker.
                unsafe {
                    let _ = ShowWindow(
                        view.hwnd,
                        if overlay_mostrado(want.visible, want.editando) {
                            SW_SHOWNOACTIVATE
                        } else {
                            SW_HIDE
                        },
                    );
                }
                // Embedded app / thumbnail follow the card.
                place(view);
            }
            // 0.5.3: covered desktop -> suspend the WebViews (page +
            // controls) after a short anti-flicker delay; resume the
            // moment the desktop shows again. Session, page and
            // scroll stay put: hiding throttles timers, animations
            // and rendering, it does not navigate away. 0.5.4: only
            // once the first load finished — loading wins. 0.6.6:
            // the ⚙/panel is native, so suspension cannot break it:
            // covered, the popup hides with the card and the page
            // suspends as before; back on the desktop the panel is
            // still as the user left it.
            let ahora_ms = self.inicio.elapsed().as_millis() as u64;
            let puede_suspender = (view.webview.is_none() || view.cara_cargada)
                && (view.page.is_none() || view.pagina_cargada);
            // 0.7.6: en ligero se suspende antes (300 ms de tapado
            // en vez de 1 500), siempre tras la primera carga.
            let espera = if self.ligero {
                norbanner_core::fullscreen::SUSPEND_DELAY_LIGERO_MS
            } else {
                norbanner_core::fullscreen::SUSPEND_DELAY_MS
            };
            let suspender = view.suspension.update_con_espera(
                want.visible,
                puede_suspender,
                ahora_ms,
                espera,
            );
            if suspender != view.suspension_aplicada {
                fijar_suspension(view, suspender);
                if !suspender {
                    // Re-assert bounds/z-order so the resumed page
                    // repaints instead of staying blank.
                    place(view);
                }
            }
            if view
                .aviso_hasta
                .is_some_and(|hasta| Instant::now() >= hasta)
            {
                // 0.6.6: the badge and the panel's aviso line go
                // away; the panel itself stays as the user left it
                // (the old bar folded itself here, a panel must not
                // close under the user's hands).
                view.aviso_hasta = None;
                view.aviso.clear();
                place(view);
                refrescar_controles_web(view);
            }
            refrescar_controles_web(view);
            // 0.6.9: nothing to sink while editing — the overlay is
            // hidden behind the marker, and sinking it in front of
            // the raised editor layer is exactly the 0.6.8 bug.
            if overlay_mostrado(view.visible, view.editando) {
                if enfocado {
                    sink_omitidos += 1;
                } else {
                    sink_above_desk(view);
                }
            }
            // 0.6.3: self-heal the ⚙/panel popup like the overlay
            // above — a card that should show its ⚙ (or panel) whose
            // popup is hidden gets it back, logged per instance. The
            // popup is owned by the overlay, so it cannot sit under
            // the page; this only covers it being hidden outright.
            // 0.6.6: a ⚙ hidden by its pin is legitimately hidden,
            // so the expectation is `boton_mostrado`, not just the
            // card's visibility.
            if let Some(b) = &view.controles_web {
                // SAFETY: read-only visibility query on our own
                // popup/chip. 0.8.0: panel y chip se alternan;
                // cualquiera de los dos fuera de sitio recoloca.
                let (panel_visible, chip_visible) = unsafe {
                    (
                        IsWindowVisible(b.ventana).as_bool(),
                        IsWindowVisible(b.chip).as_bool(),
                    )
                };
                let base = overlay_mostrado(view.visible, view.editando) && boton_mostrado(view);
                let esperada = base;
                let mostrada = if view.panel_abierto {
                    panel_visible && !chip_visible
                } else {
                    chip_visible && !panel_visible
                };
                if mostrada != esperada {
                    norbanner_shell::log::line(&format!(
                        "plugin web {}/{}: boton/panel {} debiendo {}; recolocando",
                        view.plugin,
                        view.instancia,
                        if mostrada { "visible" } else { "oculto" },
                        if esperada { "verse" } else { "ocultarse" }
                    ));
                    place(view);
                }
            }
        }
        self.diag_sink_omitidos += sink_omitidos;
        if tema_cambio {
            self.tema_json = tema_json.to_string();
            // Native bars repaint with the new theme colours.
            // 0.6.4: all children too — invalidating the popup alone
            // left the owner-drawn buttons in the old theme.
            for view in &self.views {
                if view.nativa.is_some() || view.controles_web.is_some() {
                    // SAFETY: our own windows (overlay + bar popup).
                    unsafe {
                        let flags = RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN;
                        let _ = RedrawWindow(Some(view.hwnd), None, None, flags);
                        if let Some(b) = &view.controles_web {
                            // 0.6.5: el borde DWM sigue al tema nuevo.
                            esquinas_dwm(b.ventana);
                            let _ = RedrawWindow(Some(b.ventana), None, None, flags);
                            // 0.8.0: el chip layered se redibuja
                            // con los colores nuevos.
                            dibujar_chip(b.chip);
                        }
                    }
                }
            }
            let script = format!(
                "window.Novanner && (window.Novanner.tema = {tema_json}, \
                 window.dispatchEvent(new CustomEvent('novanner-tema', {{detail: {tema_json}}})));"
            );
            for view in &self.views {
                if let Some(webview) = &view.webview {
                    let _ = webview.evaluate_script(&script);
                }
            }
        }
        // 0.6.8: typing-latency diag (counts/times only, no URLs or
        // personal data). A sync over 50 ms is named in the log at
        // most every 10 s, with whether a web card had focus.
        self.arranque_pendiente = pendiente;
        if !pendiente && crate::arranque::ya_pinto() {
            self.arranque_completo = true;
        }
        let ms = sync_inicio.elapsed().as_millis() as u64;
        self.diag_syncs += 1;
        self.diag_sync_ms += ms;
        self.diag_sync_max_ms = self.diag_sync_max_ms.max(ms);
        let ahora_ms = self.inicio.elapsed().as_millis() as u64;
        if ms >= 50 && ahora_ms.saturating_sub(self.diag_ultimo_log_ms) >= 10_000 {
            self.diag_ultimo_log_ms = ahora_ms;
            norbanner_shell::log::line(&format!(
                "latencia web: sync de plugins tardo {ms} ms (web_enfocado={})",
                self.web_enfocado()
            ));
        }
    }

    /// ft.15: one native app-card action (selector, bar or menu).
    fn aplicar_accion(&mut self, index: usize, accion: AccionApp) {
        let reclamadas = self.reclamadas();
        let overlay = self.views[index].hwnd;
        match accion {
            AccionApp::Buscar(texto) => {
                if let Some(nativa) = &mut self.views[index].nativa {
                    nativa.filtro = texto;
                    nativa.firma.clear();
                }
            }
            AccionApp::Elegir => {
                let elegida = self.views[index].nativa.as_ref().and_then(|n| {
                    // SAFETY: reading our own listbox selection.
                    let sel = unsafe { SendMessageW(n.lista, LB_GETCURSEL, None, None) };
                    if sel.0 >= 0 {
                        n.apps.get(sel.0 as usize).cloned()
                    } else {
                        None
                    }
                });
                if let Some((id, nombre)) = elegida {
                    norbanner_shell::log::line(&format!(
                        "app widget: elegida en selector nativo: {nombre}"
                    ));
                    let view = &mut self.views[index];
                    if let Some(app) = &mut view.app {
                        app.elegir(overlay, &id, &nombre, &reclamadas);
                    }
                    guardar_app(view);
                    place(view);
                }
            }
            AccionApp::Ejecutable => {
                if let Some(ruta) = crate::plugin_app::elegir_ejecutable(overlay) {
                    let nombre = Path::new(&ruta)
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| ruta.clone());
                    let view = &mut self.views[index];
                    if let Some(app) = &mut view.app {
                        app.elegir(overlay, &ruta, &nombre, &reclamadas);
                    }
                    guardar_app(view);
                    place(view);
                }
            }
            AccionApp::CancelarPanel => {
                let view = &mut self.views[index];
                if let Some(app) = &mut view.app {
                    if !app.app_id.is_empty() {
                        app.panel = false;
                    }
                }
                place(view);
            }
            AccionApp::Incompatibles => {
                if let Some(nativa) = &mut self.views[index].nativa {
                    nativa.mostrar_incompatibles = !nativa.mostrar_incompatibles;
                    nativa.firma.clear();
                }
            }
            AccionApp::Ojo => {
                let view = &mut self.views[index];
                if let Some(app) = &mut view.app {
                    app.barra_visible = !app.barra_visible;
                    norbanner_shell::log::line(&format!(
                        "app widget: barra {}",
                        if app.barra_visible {
                            "fijada visible"
                        } else {
                            "oculta (franja al pasar el puntero)"
                        }
                    ));
                }
                if let Some(nativa) = &mut view.nativa {
                    nativa.barra_expandida = false;
                    nativa.firma.clear();
                }
                guardar_app(view);
                place(view);
            }
            AccionApp::FijarBarra => {
                let view = &mut self.views[index];
                if let Some(app) = &mut view.app {
                    app.barra_visible = true;
                }
                if let Some(nativa) = &mut view.nativa {
                    nativa.barra_expandida = false;
                    nativa.firma.clear();
                }
                guardar_app(view);
                place(view);
            }
            AccionApp::Modo => {
                let view = &mut self.views[index];
                if let Some(app) = &mut view.app {
                    app.modo = match app.modo {
                        crate::plugin_app::Modo::Auto => crate::plugin_app::Modo::Interactiva,
                        crate::plugin_app::Modo::Interactiva => crate::plugin_app::Modo::Vista,
                        crate::plugin_app::Modo::Vista => crate::plugin_app::Modo::Auto,
                    };
                    app.aplicar_modo(overlay);
                }
                guardar_app(view);
                place(view);
            }
            AccionApp::Cambiar => {
                let view = &mut self.views[index];
                if let Some(app) = &mut view.app {
                    app.panel = true;
                }
                place(view);
            }
            AccionApp::Normal => {
                let view = &mut self.views[index];
                let en_normal = view.app.as_ref().is_some_and(|a| a.estado == "normal");
                if let Some(app) = &mut view.app {
                    if en_normal {
                        app.panel = false;
                        app.aplicar_modo(overlay);
                    } else {
                        app.a_normal();
                    }
                }
                place(view);
            }
            AccionApp::Reabrir => {
                let view = &mut self.views[index];
                if let Some(app) = &mut view.app {
                    app.panel = false;
                    app.abrir(overlay, &reclamadas);
                }
                place(view);
            }
            AccionApp::CerrarApp => {
                let view = &mut self.views[index];
                let confirmar = view.nativa.as_ref().is_some_and(|n| n.confirmar_cerrar);
                if confirmar {
                    if let Some(app) = &mut view.app {
                        app.cerrar_app();
                    }
                    if let Some(nativa) = &mut view.nativa {
                        nativa.confirmar_cerrar = false;
                        nativa.firma.clear();
                    }
                } else if let Some(nativa) = &mut view.nativa {
                    nativa.confirmar_cerrar = true;
                    nativa.firma.clear();
                }
            }
            AccionApp::Menu => {
                if self.views[index].app.is_some() {
                    self.menu_nativo(index);
                }
            }
        }
        self.refrescar_nativa(index);
    }

    /// ft.15: right-click menu of a native app card — the shell's
    /// own menu, never a browser menu.
    fn menu_nativo(&mut self, index: usize) {
        let (modo, en_normal, barra_fijada) = self.views[index]
            .app
            .as_ref()
            .map(|a| (a.modo, a.estado == "normal", a.barra_visible))
            .unwrap_or((crate::plugin_app::Modo::Auto, false, true));
        // 0.7.7: cada entrada con su id del catálogo del menú
        // contextual; las apagadas en Configuración no salen y los
        // separadores solo van entre grupos que quedan con algo.
        let grupos: &[&[(&str, usize, &str, bool)]] = &[
            &[("plugin-app.cambiar", 201, "Cambiar aplicación…", false)],
            &[
                (
                    "plugin-app.modo-auto",
                    202,
                    "Modo automático",
                    modo == crate::plugin_app::Modo::Auto,
                ),
                (
                    "plugin-app.modo-interactivo",
                    203,
                    "Modo interactivo",
                    modo == crate::plugin_app::Modo::Interactiva,
                ),
                (
                    "plugin-app.vista-viva",
                    204,
                    "Vista viva",
                    modo == crate::plugin_app::Modo::Vista,
                ),
            ],
            &[("plugin-app.mostrar-barra", 205, "Mostrar la barra", barra_fijada)],
            &[
                (
                    "plugin-app.ventana-normal",
                    207,
                    if en_normal {
                        "Volver a la tarjeta"
                    } else {
                        "Abrir en ventana normal"
                    },
                    false,
                ),
                ("plugin-app.cerrar-app", 208, "Cerrar la app", false),
            ],
            &[("plugin-app.quitar-tarjeta", 209, "Quitar tarjeta", false)],
        ];
        let visibles: Vec<Vec<(&str, usize, &str, bool)>> = grupos
            .iter()
            .map(|grupo| {
                grupo
                    .iter()
                    .copied()
                    .filter(|(clave, ..)| {
                        norbanner_config::menu_contextual::visible(&self.menu_ocultas, clave)
                    })
                    .collect::<Vec<_>>()
            })
            .filter(|grupo| !grupo.is_empty())
            .collect();
        if visibles.is_empty() {
            return;
        }
        // SAFETY: a popup menu we create, show modally and destroy.
        let elegido = unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            for (n, grupo) in visibles.iter().enumerate() {
                if n > 0 {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                }
                for (_, id, texto, marcado) in grupo {
                    let texto = windows::core::HSTRING::from(*texto);
                    let _ = AppendMenuW(
                        menu,
                        MF_STRING
                            | if *marcado {
                                MF_CHECKED
                            } else {
                                Default::default()
                            },
                        *id,
                        PCWSTR(texto.as_ptr()),
                    );
                }
            }
            let mut punto = POINT::default();
            let _ = GetCursorPos(&raw mut punto);
            let _ = SetForegroundWindow(self.views[index].hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                punto.x,
                punto.y,
                Some(0),
                self.views[index].hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            cmd.0
        };
        match elegido {
            201 => self.aplicar_accion(index, AccionApp::Cambiar),
            202..=204 => {
                let modo = match elegido {
                    202 => crate::plugin_app::Modo::Auto,
                    203 => crate::plugin_app::Modo::Interactiva,
                    _ => crate::plugin_app::Modo::Vista,
                };
                let overlay = self.views[index].hwnd;
                let view = &mut self.views[index];
                if let Some(app) = &mut view.app {
                    app.modo = modo;
                    app.aplicar_modo(overlay);
                }
                guardar_app(view);
                place(view);
                self.refrescar_nativa(index);
            }
            205 => self.aplicar_accion(index, AccionApp::Ojo),
            207 => self.aplicar_accion(index, AccionApp::Normal),
            208 => {
                // Menu close is already a deliberate two-step (menu +
                // item), so it closes without the bar's confirm state.
                if let Some(app) = &mut self.views[index].app {
                    app.cerrar_app();
                }
            }
            209 => {
                let view = &self.views[index];
                self.quitar
                    .push((view.plugin.clone(), view.instancia.clone()));
            }
            _ => {}
        }
    }

    /// ft.15: keep native labels/list in step with the app state.
    fn refrescar_nativa(&mut self, index: usize) {
        if self.views[index].app.is_none() {
            return;
        }
        if self.apps_cache.is_none() {
            let apps = crate::plugin_app::listar_apps_nativa();
            norbanner_shell::log::line(&format!(
                "app widget: selector nativo con {} aplicaciones",
                apps.len()
            ));
            self.apps_cache = Some(apps);
        }
        let todas = self.apps_cache.clone().unwrap_or_default();
        let view = &mut self.views[index];
        refrescar_nativa(view, &todas);
    }

    /// ft.13: move a card's overlay *now*, inside the mouse-move
    /// that moved the native card, instead of waiting for the next
    /// tick's sync. Tony saw the web page lag behind its card while
    /// dragging (card present and overlay SetWindowPos landed a
    /// frame apart); moving the overlay synchronously with the drag
    /// keeps content glued to the card for web, html and app cards
    /// (embedded app/thumbnail follow through `place`).
    pub fn mover_inmediato(
        &mut self,
        plugin: &str,
        instancia: &str,
        rect: (i32, i32, i32, i32),
        scale: f32,
        radio: i32,
    ) {
        if let Some(view) = self
            .views
            .iter_mut()
            .find(|v| v.plugin == plugin && v.instancia == instancia)
        {
            if view.rect != rect || view.scale != scale || view.radio != radio {
                view.rect = rect;
                view.scale = scale;
                view.radio = radio;
                place(view);
            }
        }
    }

    /// The one shared WebView2 context (see `context` field). The folder
    /// is the profile web pages already used before 0.6.1, so their
    /// logins/sessions are preserved exactly where they were.
    fn shared_context(&mut self) -> &mut WebContext {
        if self.context.is_none() {
            // El entorno nace con los argumentos del modo de ahora.
            self.entorno_ligero = Some(self.ligero);
        }
        self.context.get_or_insert_with(|| {
            let profile = norbanner_config::data_dir()
                .join("webview")
                .join("pagina-web");
            let _ = fs::create_dir_all(&profile);
            WebContext::new(Some(profile))
        })
    }

    fn create(&mut self, manifest: &Manifest, want: &Desired, tema_json: &str) -> Option<View> {
        register_class();
        let (x, y, w, h) = want.rect;
        // SAFETY: an unowned popup; destroyed with the view.
        let hwnd = unsafe {
            let instance = GetModuleHandleW(None).ok()?;
            // Fork ft.10: NO owner and NO WS_EX_NOACTIVATE. ft.9's
            // NOACTIVATE stopped the black monitor but also stopped
            // the WebView2 child from ever taking keyboard focus
            // (Tony could not type in web widgets). Unowned, clicking
            // activates only this overlay — there is no full-screen
            // desktop layer for Windows to raise with it — and
            // `sink_above_desk` puts it back just in front of its
            // desktop layer once it stops being the foreground.
            // WS_EX_TOOLWINDOW keeps it out of the taskbar/Alt-Tab.
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!("Novanner by TonyMorony plugin"),
                WS_POPUP,
                x,
                y,
                w.max(1),
                h.max(1),
                None,
                None,
                Some(instance.into()),
                None,
            )
            .ok()?
        };
        let instancia = instancia_segura(&want.instancia);
        let config = manifest.cargar_config(&instancia);
        // ft.15: tipo "app" is native — no HTML, no WebView2, no
        // browser menu. Other types keep their HTML face.
        // 0.6.2: tipo "web" also native now — its bar is Win32
        // controls, not a WebView2 renderer per widget. HTML
        // plugins keep their HTML face as before.
        let webview = if manifest.es_app() || manifest.es_web() {
            NATIVAS.with(|n| {
                n.borrow_mut().insert(hwnd.0 as isize);
            });
            None
        } else {
            let html = html_incluido(manifest)
                .or_else(|| fs::read_to_string(manifest.dir.join(&manifest.entrada)).ok())
                .unwrap_or_else(|| {
                    format!(
                        "<body style='font-family:sans-serif;color:#fff;background:rgba(20,24,32,.85);\
                         padding:16px'>Plugin <b>{}</b>: no se encontró {}</body>",
                        manifest.nombre, manifest.entrada
                    )
                });
            let bridge = bridge_script(tema_json, &config, &instancia);
            let sender = self.outbox.clone();
            let plugin = manifest.id.clone();
            let instancia_ipc = instancia.clone();
            let sender_descarga = self.outbox.clone();
            let plugin_descarga = manifest.id.clone();
            let instancia_descarga = instancia.clone();
            let sender_fin = self.outbox.clone();
            let plugin_fin = manifest.id.clone();
            let instancia_fin = instancia.clone();
            // 0.5.4: born VISIBLE like 0.5.2. `with_visible(false)`
            // creates the WebView2 child window without WS_VISIBLE
            // and SetIsVisible alone never shows it again — the
            // 0.5.3 empty-card regression (page and hamburger bar
            // both invisible forever).
            let sender_cara = self.outbox.clone();
            let plugin_cara = manifest.id.clone();
            let instancia_cara = instancia.clone();
            // 0.6.1: control bars, HTML plugins and web pages all share
            // the ONE WebView2 environment (see `shared_context`), so
            // Windows runs a single browser/GPU/network/storage set
            // instead of one per profile folder.
            let args = browser_args(self.ligero);
            let builder = WebViewBuilder::new_with_web_context(self.shared_context())
                .with_additional_browser_args(args);
            let built = builder
                .with_transparent(true)
                .with_html(html)
                .with_on_page_load_handler(move |event, _url| {
                    if matches!(event, PageLoadEvent::Finished) {
                        let message = serde_json::json!({
                            "id": 0, "metodo": "_caraCargada", "args": {},
                        })
                        .to_string();
                        let _ = sender_cara.send((
                            plugin_cara.clone(),
                            instancia_cara.clone(),
                            message,
                        ));
                    }
                })
                .with_initialization_script(&bridge)
                .with_navigation_handler(navegacion)
                .with_new_window_req_handler(ventana_nueva)
                .with_download_started_handler(move |uri, path| {
                    descarga_iniciada(
                        &sender_descarga,
                        &plugin_descarga,
                        &instancia_descarga,
                        &uri,
                        path,
                    )
                })
                .with_download_completed_handler(move |uri, path, success| {
                    descarga_terminada(
                        &sender_fin,
                        &plugin_fin,
                        &instancia_fin,
                        &uri,
                        path,
                        success,
                    )
                })
                .with_ipc_handler(move |request: wry::http::Request<String>| {
                    let _ = sender.send((
                        plugin.clone(),
                        instancia_ipc.clone(),
                        request.body().clone(),
                    ));
                })
                .build_as_child(&HwndHandle(hwnd));
            match built {
                Ok(webview) => Some(webview),
                Err(error) => {
                    norbanner_shell::log::line(&format!(
                        "plugin {}: no se pudo crear el WebView2: {error}",
                        manifest.id
                    ));
                    // SAFETY: our own window, not yet shown.
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                    return None;
                }
            }
        };
        // `tipo: "web"`: a second WebView2 under the control bar loads
        // the page as a top-level navigation (no iframe, so muse.ai
        // and friends load), with a persistent profile so logins stick.
        let (mut url, mut zoom, mut barra_visible) = (String::new(), 100.0, true);
        let mut boton_tamano = BOTON_CONFIG;
        let page = if manifest.es_web() {
            url = config["url"]
                .as_str()
                .filter(|u| es_http(u))
                .unwrap_or(&manifest.url)
                .to_string();
            if !es_http(&url) {
                url = "about:blank".into();
            }
            zoom = config["zoom"].as_f64().unwrap_or(manifest.zoom);
            zoom = zoom.clamp(25.0, 300.0);
            barra_visible = config["barraVisible"].as_bool().unwrap_or(true);
            boton_tamano = boton_tamano_valido(config["botonTamano"].as_f64());
            let sender = self.outbox.clone();
            let plugin = manifest.id.clone();
            let instancia_pagina = instancia.clone();
            let sender_descarga = self.outbox.clone();
            let plugin_descarga = manifest.id.clone();
            let instancia_descarga = instancia.clone();
            let sender_fin = self.outbox.clone();
            let plugin_fin = manifest.id.clone();
            let instancia_fin = instancia.clone();
            // Born visible (see the control bar above): loading
            // first, suspension only after this load finishes.
            let args = browser_args(self.ligero);
            let built = WebViewBuilder::new_with_web_context(self.shared_context())
                .with_additional_browser_args(args)
                .with_url(&url)
                .with_hotkeys_zoom(true)
                .with_navigation_handler(navegacion)
                .with_new_window_req_handler(ventana_nueva)
                .with_download_started_handler(move |uri, path| {
                    descarga_iniciada(
                        &sender_descarga,
                        &plugin_descarga,
                        &instancia_descarga,
                        &uri,
                        path,
                    )
                })
                .with_download_completed_handler(move |uri, path, success| {
                    descarga_terminada(
                        &sender_fin,
                        &plugin_fin,
                        &instancia_fin,
                        &uri,
                        path,
                        success,
                    )
                })
                .with_on_page_load_handler(move |event, cargada| {
                    if matches!(event, PageLoadEvent::Finished) {
                        let message = serde_json::json!({
                            "id": 0, "metodo": "_vistaWebUrl",
                            "args": { "url": cargada },
                        })
                        .to_string();
                        let _ = sender.send((plugin.clone(), instancia_pagina.clone(), message));
                    }
                })
                .build_as_child(&HwndHandle(hwnd));
            match built {
                Ok(page) => {
                    let _ = page.zoom(zoom / 100.0);
                    Some(page)
                }
                Err(error) => {
                    norbanner_shell::log::line(&format!(
                        "plugin {}: no se pudo crear la vista web: {error}",
                        manifest.id
                    ));
                    None
                }
            }
        } else {
            None
        };
        // `tipo: "app"` (ft.11, native since ft.15): selector + bar
        // are native controls; the app window itself is embedded /
        // thumbnailed by plugin_app.
        let app = if manifest.es_app() {
            let mut app = crate::plugin_app::AppWidget::new(&config);
            if app.app_id.is_empty() {
                app.panel = true;
            }
            Some(app)
        } else {
            None
        };
        let mut view = View {
            plugin: manifest.id.clone(),
            instancia,
            manifest: manifest.clone(),
            hwnd,
            owner: want.owner,
            webview,
            page,
            rect: want.rect,
            visible: false,
            suspension: norbanner_core::fullscreen::WidgetSuspension::default(),
            suspension_aplicada: false,
            cara_cargada: false,
            pagina_cargada: false,
            arranque_cargado: false,
            editando: false,
            scale: want.scale,
            radio: want.radio,
            url,
            zoom,
            barra_visible,
            boton_tamano,
            panel_abierto: false,
            boton_revelado: false,
            app,
            nativa: None,
            controles_web: None,
            aviso: String::new(),
            aviso_hasta: None,
        };
        if view.app.is_some() {
            view.nativa = crear_nativa(hwnd, want.scale, tema_json);
        }
        if view.page.is_some() {
            view.controles_web = crear_controles_web(
                hwnd,
                &view.plugin.clone(),
                &view.instancia.clone(),
                want.scale,
                tema_json,
            );
            // No HTML face to load: suspension only waits for the page.
            view.cara_cargada = true;
        }
        if view.app.is_some() {
            norbanner_shell::log::line(&format!(
                "app widget: tarjeta creada (instancia {}, panel {}, app {:?})",
                view.instancia,
                view.app.as_ref().is_some_and(|a| a.panel),
                view.app
                    .as_ref()
                    .map(|a| a.app_id.as_str())
                    .unwrap_or_default()
            ));
            let reclamadas = self.reclamadas();
            if let Some(app) = &mut view.app {
                if !app.app_id.is_empty() {
                    app.abrir(hwnd, &reclamadas);
                }
            }
        }
        place(&mut view);
        crate::arranque::widget_creado();
        if view.webview.is_none() && view.page.is_none() {
            // Native card: nothing to load, born ready.
            view.arranque_cargado = true;
            crate::arranque::widget_cargado();
        }
        if view.webview.is_some() || view.page.is_some() {
            norbanner_shell::log::line(&format!(
                "plugin web {}/{}: creado, cargando (boton de configuracion {}, pagina {})",
                view.plugin,
                view.instancia,
                view.controles_web.is_some(),
                view.page.is_some()
            ));
        }
        Some(view)
    }

    /// Answers queued bridge requests from the pages.
    fn answer(&mut self) {
        while let Ok((plugin, instancia, message)) = self.inbox.try_recv() {
            let Ok(request) = serde_json::from_str::<serde_json::Value>(&message) else {
                continue;
            };
            let id = request["id"].as_u64().unwrap_or(0);
            let metodo = request["metodo"].as_str().unwrap_or_default().to_string();
            let args = request["args"].clone();
            let Some(index) = self
                .views
                .iter()
                .position(|v| v.plugin == plugin && v.instancia == instancia)
            else {
                continue;
            };
            // Internal: the HTML face / control bar finished its
            // first load (0.5.4 suspension gate + log).
            if metodo == "_caraCargada" {
                let view = &mut self.views[index];
                if !view.cara_cargada {
                    view.cara_cargada = true;
                    norbanner_shell::log::line(&format!(
                        "plugin web {}/{}: cara cargada",
                        view.plugin, view.instancia
                    ));
                    if !view.arranque_cargado
                        && (view.page.is_none() || view.pagina_cargada)
                    {
                        view.arranque_cargado = true;
                        crate::arranque::widget_cargado();
                    }
                }
                continue;
            }
            // Internal: the page finished loading somewhere; remember
            // the real URL and tell the control bar.
            if metodo == "_vistaWebUrl" {
                let view = &mut self.views[index];
                if !view.pagina_cargada {
                    view.pagina_cargada = true;
                    norbanner_shell::log::line(&format!(
                        "plugin web {}/{}: pagina cargada",
                        view.plugin, view.instancia
                    ));
                    if !view.arranque_cargado && view.cara_cargada {
                        view.arranque_cargado = true;
                        crate::arranque::widget_cargado();
                    }
                }
                if let Some(url) = args["url"].as_str().filter(|u| es_http(u)) {
                    if view.url != url {
                        view.url = url.to_string();
                        guardar_vista_web(view);
                    }
                    avisar_vista_web(view);
                }
                continue;
            }
            if metodo == "_descarga" {
                // 0.6.6: the aviso is a badge on the ⚙ button plus
                // a line inside the panel. It never opens the panel
                // by itself (the old bar expanded itself here); a
                // ⚙ hidden by its pin shows while the aviso lasts
                // so the badge is actually seen.
                let view = &mut self.views[index];
                let nombre = args["nombre"].as_str().unwrap_or("archivo");
                let estado = args["estado"].as_str().unwrap_or_default();
                view.aviso = match estado {
                    "completada" => format!("Descargado en Descargas: {nombre}"),
                    "error" => format!("La descarga falló: {nombre}"),
                    _ => format!("Descargando: {nombre}"),
                };
                view.aviso_hasta = Some(
                    Instant::now()
                        + Duration::from_millis(if estado == "iniciada" { 2500 } else { 4500 }),
                );
                place(view);
                refrescar_controles_web(view);
                continue;
            }
            let result = if metodo == "vistaWeb" {
                vista_web(&mut self.views[index], &args)
            } else {
                let manifest = self.views[index].manifest.clone();
                handle(&manifest, &instancia, &metodo, &args)
            };
            let (ok, value) = match result {
                Ok(value) => (true, value),
                Err(error) => (false, serde_json::Value::String(error)),
            };
            let script = format!(
                "window.__novannerResponder && window.__novannerResponder({id}, {ok}, {});",
                serde_json::to_string(&value).unwrap_or_else(|_| "null".into())
            );
            if let Some(webview) = &self.views[index].webview {
                let _ = webview.evaluate_script(&script);
            }
        }
    }
}

fn es_http(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Schemes a page may hand to the system browser (ft.17). Anything
/// else (file:, ms-*:, custom protocols) is refused and logged, so a
/// page in a widget cannot launch local programs.
fn es_seguro_externo(url: &str) -> bool {
    es_http(url) || url.starts_with("mailto:")
}

/// Opens `url` in the user's default browser / mail client.
fn abrir_externo(url: &str) -> bool {
    if !es_seguro_externo(url) {
        norbanner_shell::log::line(&format!(
            "plugin web: enlace rechazado (esquema no seguro): {url}"
        ));
        return false;
    }
    norbanner_shell::log::line(&format!("plugin web: abriendo en el navegador: {url}"));
    Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn()
        .is_ok()
}

/// New-window requests (ft.17): `target=_blank`, `window.open`
/// without size, Ctrl+click and middle click go to the system
/// browser. A sized popup is a login flow (OAuth): it stays a real
/// WebView2 popup sharing the profile, or the login would land in
/// the browser and never come back to the widget. Before ft.17 no
/// handler was set and wry marked the event handled without opening
/// anything — links in muse.ai did nothing.
fn ventana_nueva(url: String, features: wry::NewWindowFeatures) -> NewWindowResponse {
    if features.size.is_some() && es_http(&url) {
        norbanner_shell::log::line(&format!(
            "plugin web: popup con tamaño (login), ventana WebView2: {url}"
        ));
        return NewWindowResponse::Allow;
    }
    abrir_externo(&url);
    NewWindowResponse::Deny
}

/// Normal navigation stays in the widget; `mailto:` goes out and
/// unknown schemes are refused instead of failing silently.
fn navegacion(url: String) -> bool {
    if es_http(&url)
        || url.starts_with("about:")
        || url.starts_with("blob:")
        || url.starts_with("data:")
    {
        return true;
    }
    if url.starts_with("mailto:") {
        abrir_externo(&url);
        return false;
    }
    norbanner_shell::log::line(&format!(
        "plugin web: navegación rechazada (esquema no seguro): {url}"
    ));
    false
}

/// Where a download lands: the user's Downloads folder, keeping the
/// suggested file name and never overwriting (`name (1).exe`).
fn destino_descarga(sugerido: &Path) -> PathBuf {
    let carpeta = norbanner_shell::system::downloads_folder()
        .map(PathBuf::from)
        .filter(|d| d.is_dir())
        .or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("."));
    let nombre = sugerido
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "descarga".into());
    let mut destino = carpeta.join(&nombre);
    if destino.exists() {
        let (tallo, extension) = match nombre.rsplit_once('.') {
            Some((t, e)) if !t.is_empty() => (t.to_string(), format!(".{e}")),
            _ => (nombre.clone(), String::new()),
        };
        for n in 1..1000 {
            destino = carpeta.join(format!("{tallo} ({n}){extension}"));
            if !destino.exists() {
                break;
            }
        }
    }
    destino
}

/// Tells the control bar about a download so it can show the aviso.
fn avisar_descarga(
    sender: &Sender<(String, String, String)>,
    plugin: &str,
    instancia: &str,
    estado: &str,
    nombre: &str,
) {
    let message = serde_json::json!({
        "id": 0, "metodo": "_descarga",
        "args": { "estado": estado, "nombre": nombre },
    })
    .to_string();
    let _ = sender.send((plugin.to_string(), instancia.to_string(), message));
}

/// DownloadStarting (ft.17): real destination in Downloads, log and
/// aviso in the bar. Before, downloads had no destination handling
/// and no feedback — clicking a download link did nothing visible.
fn descarga_iniciada(
    sender: &Sender<(String, String, String)>,
    plugin: &str,
    instancia: &str,
    uri: &str,
    path: &mut PathBuf,
) -> bool {
    if !(es_http(uri) || uri.starts_with("blob:") || uri.starts_with("data:")) {
        norbanner_shell::log::line(&format!(
            "plugin web: descarga rechazada (esquema no seguro): {uri}"
        ));
        return false;
    }
    *path = destino_descarga(path);
    let nombre = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    norbanner_shell::log::line(&format!(
        "plugin web: descarga iniciada {uri} -> {}",
        path.display()
    ));
    avisar_descarga(sender, plugin, instancia, "iniciada", &nombre);
    true
}

fn descarga_terminada(
    sender: &Sender<(String, String, String)>,
    plugin: &str,
    instancia: &str,
    uri: &str,
    path: Option<PathBuf>,
    success: bool,
) {
    let nombre = path
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    norbanner_shell::log::line(&format!(
        "plugin web: descarga {} {uri} -> {}",
        if success { "completada" } else { "fallida" },
        path.as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    ));
    avisar_descarga(
        sender,
        plugin,
        instancia,
        if success { "completada" } else { "error" },
        &nombre,
    );
}

/// Current `tipo: "web"` state, as the bridge sees it. The
/// `barraVisible`/`barraExpandida` keys keep their pre-0.6.6 names
/// (pin / panel open now) so existing plugins keep working;
/// `panelAbierto` is the same fact under its new name.
fn estado_vista_web(view: &View) -> serde_json::Value {
    serde_json::json!({
        "url": view.url,
        "zoom": view.zoom,
        "barraVisible": view.barra_visible,
        "barraExpandida": view.panel_abierto,
        "panelAbierto": view.panel_abierto,
        "botonTamano": view.boton_tamano,
    })
}

/// Persists url/zoom/barraVisible/botonTamano into this instance's config,
/// keeping whatever else the instance saved there.
fn guardar_vista_web(view: &View) {
    let mut config = view.manifest.cargar_config(&view.instancia);
    if !config.is_object() {
        config = serde_json::json!({});
    }
    config["url"] = serde_json::json!(view.url);
    config["zoom"] = serde_json::json!(view.zoom);
    config["barraVisible"] = serde_json::json!(view.barra_visible);
    config["botonTamano"] = serde_json::json!(view.boton_tamano);
    let _ = view.manifest.guardar_config(&view.instancia, &config);
}

/// 0.6.2: refreshes the ⚙/panel with the web-view state.
fn avisar_vista_web(view: &mut View) {
    refrescar_controles_web(view);
}

/// Normalizes what Tony typed in the address box, like the old
/// HTML bar did: bare host gets https://, only http(s) passes.
fn normalizar_url(texto: &str) -> Option<String> {
    let texto = texto.trim();
    if texto.is_empty() {
        return None;
    }
    let url = if texto.contains("://") {
        texto.to_string()
    } else {
        format!("https://{texto}")
    };
    if !es_http(&url) {
        return None;
    }
    let host = url.split("://").nth(1)?.split(['/', '?', '#']).next()?;
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    if host.is_empty() || (!host.contains('.') && host != "localhost") {
        return None;
    }
    Some(url)
}

/// `Novanner.vistaWeb({accion, ...})`: drives the native page view
/// of a `tipo: "web"` plugin from the bridge.
fn vista_web(view: &mut View, args: &serde_json::Value) -> Result<serde_json::Value, String> {
    if view.page.is_none() {
        return Err("este plugin no es de tipo web".into());
    }
    match args["accion"].as_str().unwrap_or_default() {
        "estado" => {}
        "navegar" => {
            let url = args["url"].as_str().unwrap_or_default();
            if !es_http(url) {
                return Err("solo se navega a enlaces http(s)".into());
            }
            view.url = url.to_string();
            if let Some(page) = &view.page {
                let _ = page.load_url(url);
            }
            guardar_vista_web(view);
        }
        "recargar" => {
            if let Some(page) = &view.page {
                let _ = page.reload();
            }
        }
        "zoom" => {
            let zoom = args["zoom"].as_f64().unwrap_or(100.0).clamp(25.0, 300.0);
            view.zoom = zoom;
            if let Some(page) = &view.page {
                let _ = page.zoom(zoom / 100.0);
            }
            guardar_vista_web(view);
        }
        // Pin/hide the ⚙ button (persisted as `barraVisible`);
        // hidden, it reveals itself on a corner hover (0.6.6).
        "barra" => {
            view.barra_visible = args["visible"].as_bool().unwrap_or(true);
            guardar_vista_web(view);
            place(view);
            refrescar_controles_web(view);
        }
        // ⚙ button size (persisted as `botonTamano`, 0.6.7);
        // snapped to the offered sizes like the panel's picker.
        "botonTamano" => {
            view.boton_tamano = boton_tamano_valido(args["tamano"].as_f64());
            guardar_vista_web(view);
            place(view);
            refrescar_controles_web(view);
        }
        // Open/close the settings panel (not saved). No focus
        // steal: this comes from a page, not from Tony's click.
        "barraTemporal" => {
            if args["expandida"].as_bool().unwrap_or(false) {
                abrir_panel(view, false);
            } else {
                cerrar_panel(view, false);
            }
        }
        otra => return Err(format!("acción vistaWeb desconocida: {otra}")),
    }
    Ok(estado_vista_web(view))
}

/// Fork ft.10: an unowned overlay rises when clicked (that is what
/// gives the WebView2 keyboard focus), so once it is no longer the
/// foreground window, sink it back to just in front of its desktop
/// layer — behind applications, like a desktop widget. While it IS
/// the foreground (Tony typing in the page) it stays where
/// activation put it, and so does an open settings panel (0.6.6:
/// sinking the overlay would drag its owned popup behind the app
/// Tony is typing over; the click that closes the panel lets the
/// sink resume). Cheap check first: already sitting directly in
/// front of the layer means nothing to do.
fn sink_above_desk(view: &View) {
    if view.panel_abierto {
        return;
    }
    // SAFETY: read-only queries plus z-order of our own window.
    unsafe {
        let frente = GetForegroundWindow();
        if frente == view.hwnd
            || view
                .controles_web
                .as_ref()
                .is_some_and(|b| b.ventana == frente)
        {
            return;
        }
        if GetWindow(view.hwnd, GW_HWNDNEXT).ok() == Some(view.owner) {
            return;
        }
        // 0.6.5: con varias tarjetas, entre este overlay y su capa
        // quedan los overlays/popups de las demás (clase nuestra):
        // ya está hundido. Antes eso caía al SetWindowPos de abajo
        // en CADA sync, las tarjetas se reordenaban entre sí sin
        // parar y el popup owned del ☰ repintaba en ciclo — el
        // parpadeo que Tony veía en la 0.6.4.
        {
            let mut cursor = view.hwnd;
            let mut solo_nuestras = false;
            for _ in 0..64 {
                let Some(siguiente) = GetWindow(cursor, GW_HWNDNEXT).ok() else {
                    break;
                };
                if siguiente == view.owner {
                    solo_nuestras = true;
                    break;
                }
                let mut clase = [0u16; 32];
                let len = windows::Win32::UI::WindowsAndMessaging::GetClassNameW(
                    siguiente,
                    &mut clase,
                );
                // 0.6.8: compare in place; this walk runs per sync
                // and used to allocate a String per neighbour.
                const NUESTRA: &[u16] = &[
                    'N' as u16, 'o' as u16, 'v' as u16, 'a' as u16, 'n' as u16, 'n' as u16,
                    'e' as u16, 'r' as u16, 'P' as u16, 'l' as u16, 'u' as u16, 'g' as u16,
                    'i' as u16, 'n' as u16,
                ];
                if len <= 0 || &clase[..len as usize] != NUESTRA {
                    break;
                }
                cursor = siguiente;
            }
            if solo_nuestras {
                return;
            }
        }
        // Insert below whatever currently sits in front of the layer,
        // which lands the overlay directly in front of the layer. A
        // topmost neighbour (or none) means the top of the normal band.
        let above = GetWindow(view.owner, GW_HWNDPREV).ok().filter(|w| {
            *w != view.hwnd && GetWindowLongPtrW(*w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0
        });
        let _ = SetWindowPos(
            view.hwnd,
            Some(above.unwrap_or(HWND_TOP)),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// 0.5.3: hides/shows both WebViews of a card (controls + page, or
/// the HTML face) and drops/raises the memory target with it.
/// Before this, hiding the overlay window was all that happened:
/// the page kept its timers, animations and network running at
/// full tilt behind a maximized window. IsVisible=false is
/// WebView2's documented signal to throttle that work (the page
/// sees visibilitychange=hidden); downloads and the session are
/// untouched. Native app cards have no WebView and skip this.
///
/// 0.5.4: go through wry's `set_visible`, which ShowWindows the
/// child window AND sets IsVisible. Calling SetIsVisible alone
/// (0.5.3) left a child window created without WS_VISIBLE hidden
/// forever: the empty card Tony saw, no page, no hamburger.
fn fijar_suspension(view: &mut View, suspender: bool) {
    view.suspension_aplicada = suspender;
    let mut alguno = false;
    for webview in [&view.webview, &view.page].into_iter().flatten() {
        alguno = true;
        if let Err(error) = webview.set_visible(!suspender) {
            norbanner_shell::log::line(&format!(
                "plugin web {}/{}: set_visible({}) fallo: {error}",
                view.plugin, view.instancia, !suspender
            ));
        }
        let _ = webview.set_memory_usage_level(if suspender {
            MemoryUsageLevel::Low
        } else {
            MemoryUsageLevel::Normal
        });
    }
    if alguno {
        norbanner_shell::log::line(&format!(
            "plugin web {}/{}: {}",
            view.plugin,
            view.instancia,
            if suspender {
                "suspendido (escritorio tapado; IsVisible=false, memoria baja)"
            } else {
                "reanudado (escritorio visible)"
            }
        ));
    }
}

fn place(view: &mut View) {
    let (x, y, w, h) = view.rect;
    // SAFETY: our own window; z-order handled by `sink_above_desk`.
    unsafe {
        let _ = SetWindowPos(
            view.hwnd,
            None,
            x,
            y,
            w.max(1),
            h.max(1),
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
        // ft.12: clip the overlay to the native card's rounded shape
        // so square corners never stick out past the card's corners.
        // 0.6.8: a web card's overlay IS the whole card (no grip
        // strip), so its region is the card's own rounded rect;
        // HTML/app overlays still sit below their strip, inset 2 px.
        if view.radio > 0 {
            let (inset, grip) = if view.page.is_some() {
                (0, 0)
            } else {
                (
                    (2.0 * view.scale).round() as i32,
                    (GRIP * view.scale).round() as i32,
                )
            };
            let region = CreateRoundRectRgn(
                -inset,
                -grip,
                w.max(1) + 2 * inset + 1,
                h.max(1) + inset + 1,
                view.radio * 2,
                view.radio * 2,
            );
            if !region.is_invalid() && SetWindowRgn(view.hwnd, Some(region), true) == 0 {
                let _ = DeleteObject(region.into());
            }
        } else {
            let _ = SetWindowRgn(view.hwnd, None, true);
        }
    }
    let bounds = |top: i32, alto: i32| WryRect {
        position: PhysicalPosition::new(0, top).into(),
        size: PhysicalSize::new(w.max(1) as u32, alto.max(1) as u32).into(),
    };
    if view.app.is_some() {
        // ft.15 native: selector fills the card, or native bar on
        // top with the app below it. No WebView anywhere here.
        let panel = view.app.as_ref().is_some_and(|a| a.panel);
        layout_nativa(view);
        if panel {
            if let Some(app) = &mut view.app {
                app.colocar((0, 0, w, h), false);
            }
        } else {
            // ft.16: bar pinned, hover-revealed or editing -> app
            // below it; hidden -> app fits the whole card under a
            // thin hover strip.
            let barra = if barra_mostrada(view) {
                barra_nativa(view.scale).clamp(1, h.max(1))
            } else {
                0
            };
            let visible = view.visible && !view.editando;
            if let Some(app) = &mut view.app {
                app.colocar((0, barra, w, h - barra), visible);
            }
        }
        return;
    }
    match &view.page {
        None => {
            if let Some(webview) = &view.webview {
                let _ = webview.set_bounds(bounds(0, h));
            }
        }
        Some(page) => {
            // 0.5.1: the page always takes the whole card and never
            // moves. 0.6.6: over it floats only the ⚙ button in the
            // top-right corner and, when open, its settings panel —
            // native controls in an owned popup (0.6.3), no renderer
            // of their own (0.6.2).
            let _ = page.set_bounds(bounds(0, h));
            layout_controles_web(view);
        }
    }
}

/// Height of the native app bar (logical 46 px). ft.16: hideable —
/// the eye unpins it and it collapses to a hover strip
/// (`BARRA_OCULTA`), the app taking the whole card.
fn barra_nativa(scale: f32) -> i32 {
    (46.0 * scale).round() as i32
}

/// Is the native app bar currently shown (pinned, hover-revealed
/// or editing the desktop)?
fn barra_mostrada(view: &View) -> bool {
    view.editando
        || view.app.as_ref().is_some_and(|a| a.barra_visible)
        || view.nativa.as_ref().is_some_and(|n| n.barra_expandida)
}

/// Persists the app card's choice/mode/bar per instance.
fn guardar_app(view: &View) {
    let Some(app) = &view.app else { return };
    let mut config = view.manifest.cargar_config(&view.instancia);
    if !config.is_object() {
        config = serde_json::json!({});
    }
    config["app"] = serde_json::json!(app.app_id);
    config["appNombre"] = serde_json::json!(app.nombre);
    config["modo"] = serde_json::json!(app.modo.as_str());
    // ft.16: zoom is gone; drop any ft.11-ft.15 value on save.
    if let Some(obj) = config.as_object_mut() {
        obj.remove("zoom");
    }
    config["barraVisible"] = serde_json::json!(app.barra_visible);
    let _ = view.manifest.guardar_config(&view.instancia, &config);
}

/// 0.6.6: is the ⚙ button shown? Pinned (`barraVisible`, migrated
/// from the old bar pin), panel open, revealed by a corner hover,
/// editing the desktop, or a download aviso still active (so its
/// badge is seen). Pure, so the pin migration is testable.
fn boton_config_mostrado(
    fijado: bool,
    panel_abierto: bool,
    revelado: bool,
    editando: bool,
    aviso_activo: bool,
) -> bool {
    fijado || panel_abierto || revelado || editando || aviso_activo
}

fn boton_mostrado(view: &View) -> bool {
    boton_config_mostrado(
        view.barra_visible,
        view.panel_abierto,
        view.boton_revelado,
        view.editando,
        view.aviso_hasta.is_some() && !view.aviso.is_empty(),
    )
}

/// 0.6.6: panel size in physical px for a card `ancho_tarjeta` wide:
/// `PANEL_ANCHO` logical, clamped to the card with margins on narrow
/// widgets; height fits the rows (plus the aviso line when present).
/// Pure, so narrow/wide layout is testable.
fn tamano_panel(ancho_tarjeta: i32, scale: f32, con_aviso: bool) -> (i32, i32) {
    let px = |v: f32| (v * scale).round() as i32;
    let maximo = (ancho_tarjeta - px(16.0)).max(px(160.0));
    let ancho = px(PANEL_ANCHO).min(maximo);
    // 0.6.7: +48 for the ⚙ size row (36 + 12 gap).
    let alto = px(if con_aviso { 380.0 } else { 348.0 });
    (ancho, alto)
}

/// Screen rect of the ⚙ chip: inset from the card's top-right
/// corner, floating over the page.
fn rect_boton(view: &View) -> (i32, i32, i32, i32) {
    let (x, y, w, h) = view.rect;
    let px = |v: f32| (v * view.scale).round() as i32;
    let lado = px(view.boton_tamano).clamp(1, w.max(1).min(h.max(1)));
    (x + w - px(10.0) - lado, y + px(10.0), lado, lado)
}

/// Screen rect of the open panel: same top-right anchor as the ⚙
/// chip, growing left and down over the page, which never moves.
fn rect_panel(view: &View) -> (i32, i32, i32, i32) {
    let (x, y, w, _h) = view.rect;
    let px = |v: f32| (v * view.scale).round() as i32;
    let con_aviso = view.aviso_hasta.is_some() && !view.aviso.is_empty();
    let (ancho, alto) = tamano_panel(w, view.scale, con_aviso);
    let vx = (x + w - px(10.0) - ancho).max(x + px(8.0));
    (vx, y + px(10.0), ancho, alto)
}

/// 0.6.6: creates the ⚙ button + settings panel controls, themed
/// like the app card's (ft.15): shell font family, theme colours,
/// owner-drawn pill buttons. The address edit is subclassed for
/// Enter/Escape. 0.6.3: they live in a popup window owned by the
/// overlay (see `ControlesWeb`), so the page's WebView2 child can
/// never cover them.
/// 0.6.7: registers the shell's embedded Rubik with GDI (private to
/// this process) so `CreateFontW("Rubik")` in the native panel/app
/// controls finds the real Novanner font. Before, Rubik only lived
/// in the shell's DirectWrite in-memory collection and in the
/// settings page's @font-face, so GDI silently fell back to another
/// family and the panel did not look like Novanner (Tony, 0.6.6).
/// A user-chosen installed family still wins via the theme's
/// `fuente`; this only makes the default/theme Rubik real.
fn registrar_rubik_gdi() {
    use std::sync::Once;
    static UNA_VEZ: Once = Once::new();
    UNA_VEZ.call_once(|| {
        // Same embedded bytes the shell renders with
        // (apps/shell/src/render/fonts.rs).
        static RUBIK: &[u8] = include_bytes!("../../../assets/fonts/Rubik.ttf");
        let mut instaladas: u32 = 0;
        // SAFETY: the font bytes are 'static; FR_PRIVATE (0x10) keeps
        // the registration inside this process, nothing is installed
        // system-wide and the handle is kept for the process life.
        let handle = unsafe {
            windows::Win32::Graphics::Gdi::AddFontMemResourceEx(
                RUBIK.as_ptr().cast(),
                RUBIK.len() as u32,
                None,
                &raw mut instaladas,
            )
        };
        norbanner_shell::log::line(&format!(
            "fuente Rubik registrada en GDI para los controles nativos: {} ({} fuentes)",
            !handle.is_invalid(),
            instaladas
        ));
    });
}

fn crear_controles_web(
    overlay: HWND,
    plugin: &str,
    instancia: &str,
    scale: f32,
    tema_json: &str,
) -> Option<ControlesWeb> {
    let fuente = serde_json::from_str::<serde_json::Value>(tema_json)
        .ok()
        .and_then(|t| t["fuente"].as_str().map(str::to_string))
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| "Rubik".into());
    registrar_rubik_gdi();
    // SAFETY: creating our own popup and child controls; fonts kept
    // for the card's life (small, three per web card).
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        // Owned by the overlay: always above it (and its WebView2
        // child), destroyed with it, out of the taskbar/Alt-Tab.
        let ventana = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CLASS,
            w!("Novanner configuracion web"),
            WS_POPUP,
            0,
            0,
            10,
            10,
            Some(overlay),
            None,
            Some(instance.into()),
            None,
        )
        .ok()?;
        NATIVAS.with(|n| {
            n.borrow_mut().insert(ventana.0 as isize);
        });
        // 0.6.5: esquinas DWM con AA desde el nacimiento del popup.
        esquinas_dwm(ventana);
        POPUP_WEB.with(|m| {
            m.borrow_mut()
                .insert(ventana.0 as isize, overlay.0 as isize);
        });
        // 0.8.0: el chip ⚙ layered, también owned por el
        // overlay (siempre encima de la página, muere con la
        // tarjeta, fuera de la barra de tareas). Nace oculto;
        // lo muestra `layout_controles_web` ya dibujado.
        registrar_clase_chip();
        let chip = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            CLASS_CHIP,
            w!("Novanner boton configuracion web"),
            WS_POPUP,
            0,
            0,
            10,
            10,
            Some(overlay),
            None,
            Some(instance.into()),
            None,
        )
        .unwrap_or_default();
        if !chip.is_invalid() {
            POPUP_WEB.with(|m| {
                m.borrow_mut().insert(chip.0 as isize, overlay.0 as isize);
            });
            CHIPS.with(|c| {
                c.borrow_mut()
                    .insert(chip.0 as isize, EstadoChip::default());
            });
        }
        let familia = windows::core::HSTRING::from(fuente.as_str());
        let hacer_fuente = |tamano: f32, peso: i32| {
            CreateFontW(
                -((tamano * scale).round() as i32),
                0,
                0,
                0,
                peso,
                0,
                0,
                0,
                windows::Win32::Graphics::Gdi::FONT_CHARSET(1),
                windows::Win32::Graphics::Gdi::FONT_OUTPUT_PRECISION(0),
                windows::Win32::Graphics::Gdi::FONT_CLIP_PRECISION(0),
                windows::Win32::Graphics::Gdi::FONT_QUALITY(5),
                0,
                PCWSTR(familia.as_ptr()),
            )
        };
        let font = hacer_fuente(13.0, 500);
        let font_titulo = hacer_fuente(15.0, 600);
        let font_etiqueta = hacer_fuente(12.0, 500);
        let control = |clase: PCWSTR,
                       texto: &str,
                       estilo: u32,
                       id: usize,
                       fuente: windows::Win32::Graphics::Gdi::HFONT|
         -> HWND {
            let texto = windows::core::HSTRING::from(texto);
            let hwnd = CreateWindowExW(
                Default::default(),
                clase,
                PCWSTR(texto.as_ptr()),
                windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                    WS_CHILD.0 | WS_VISIBLE.0 | estilo,
                ),
                0,
                0,
                10,
                10,
                Some(ventana),
                Some(windows::Win32::UI::WindowsAndMessaging::HMENU(id as _)),
                Some(instance.into()),
                None,
            )
            .unwrap_or_default();
            if !hwnd.is_invalid() && !fuente.is_invalid() {
                let _ = SendMessageW(
                    hwnd,
                    WM_SETFONT,
                    Some(WPARAM(fuente.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
            hwnd
        };
        // SS_CENTERIMAGE (0x0200) vertically centres labels in their
        // row; SS_ENDELLIPSIS (0x4000) trims long aviso/hint text.
        const CENTRADA: u32 = 0x0200;
        const ELLIPSIS: u32 = 0x4000;
        let boton = |texto: &str, id: usize| {
            control(
                w!("BUTTON"),
                texto,
                WS_TABSTOP.0 | BS_OWNERDRAW as u32,
                id,
                font,
            )
        };
        let controles = ControlesWeb {
            ventana,
            chip,
            cerrar: boton("✕", ID_WEB_CERRAR),
            titulo: control(
                w!("STATIC"),
                "Configuración",
                CENTRADA,
                ID_WEB_TITULO,
                font_titulo,
            ),
            etiqueta_dir: control(
                w!("STATIC"),
                "Dirección",
                CENTRADA,
                ID_WEB_ETIQUETA,
                font_etiqueta,
            ),
            // No WS_BORDER (its white frame); the themed well colour
            // from WM_CTLCOLOREDIT is the field (0.6.4).
            direccion: control(
                w!("EDIT"),
                "",
                WS_TABSTOP.0 | 0x0080, // ES_AUTOHSCROLL
                ID_WEB_DIRECCION,
                font,
            ),
            ir: boton("Ir", ID_WEB_IR),
            aviso: control(
                w!("STATIC"),
                "",
                CENTRADA | ELLIPSIS,
                ID_WEB_AVISO,
                font_etiqueta,
            ),
            recargar: boton("⟳  Recargar", ID_WEB_RECARGAR),
            externo: boton("↗  Abrir en navegador", ID_WEB_EXTERNO),
            etiqueta_zoom: control(
                w!("STATIC"),
                "Zoom",
                CENTRADA,
                ID_WEB_ETIQUETA,
                font_etiqueta,
            ),
            zoom_menos: boton("−", ID_WEB_ZOOM_MENOS),
            zoom_pct: boton("100 %", ID_WEB_ZOOM_PCT),
            zoom_mas: boton("+", ID_WEB_ZOOM_MAS),
            etiqueta_pin: control(
                w!("STATIC"),
                "Botón de configuración",
                CENTRADA | ELLIPSIS,
                ID_WEB_ETIQUETA,
                font_etiqueta,
            ),
            pin: boton("Fijado", ID_WEB_PIN),
            etiqueta_tamano: control(
                w!("STATIC"),
                "Tamaño del botón",
                CENTRADA | ELLIPSIS,
                ID_WEB_ETIQUETA,
                font_etiqueta,
            ),
            tamano_pequeno: boton("Pequeño", ID_WEB_TAMANO_PEQUENO),
            tamano_mediano: boton("Mediano", ID_WEB_TAMANO_MEDIANO),
            tamano_grande: boton("Grande", ID_WEB_TAMANO_GRANDE),
            pista: control(
                w!("STATIC"),
                "",
                CENTRADA | ELLIPSIS,
                ID_WEB_ETIQUETA,
                font_etiqueta,
            ),
            firma: None,
            firma_layout: None,
            anunciado: false,
        };
        if !controles.direccion.is_invalid() {
            let viejo = SetWindowLongPtrW(
                controles.direccion,
                GWLP_WNDPROC,
                direccion_proc as *const () as isize,
            );
            PROCESOS_EDIT.with(|p| {
                p.borrow_mut().insert(controles.direccion.0 as isize, viejo);
            });
            // EM_SETMARGINS: breathing room inside the address well.
            let margen = ((8.0 * scale).round() as isize).clamp(4, 24);
            let _ = SendMessageW(
                controles.direccion,
                0x00D3,
                Some(WPARAM(3)), // EC_LEFTMARGIN | EC_RIGHTMARGIN
                Some(LPARAM(margen | (margen << 16))),
            );
        }
        // 0.6.4: hover tracking on the owner-drawn buttons.
        for boton_hwnd in [
            controles.cerrar,
            controles.ir,
            controles.recargar,
            controles.zoom_menos,
            controles.zoom_pct,
            controles.zoom_mas,
            controles.externo,
            controles.pin,
            controles.tamano_pequeno,
            controles.tamano_mediano,
            controles.tamano_grande,
        ] {
            if !boton_hwnd.is_invalid() {
                let viejo = SetWindowLongPtrW(
                    boton_hwnd,
                    GWLP_WNDPROC,
                    boton_proc as *const () as isize,
                );
                PROCESOS_BOTON.with(|p| {
                    p.borrow_mut().insert(boton_hwnd.0 as isize, viejo);
                });
            }
        }
        norbanner_shell::log::line(&format!(
            "plugin web {plugin}/{instancia}: boton de configuracion creado (ventana propia sobre la pagina, sin WebView)"
        ));
        Some(controles)
    }
}

/// Positions/shows the ⚙/panel popup over the card (0.6.6): panel
/// open, the popup is the panel anchored top-right; closed, it is
/// just the circular ⚙ chip in the corner — or hidden entirely
/// while the pin hides it and no hover/aviso reveals it. The page
/// never moves. The popup is owned by the overlay, so it stays
/// above the page's WebView2 child by construction (0.6.3); it
/// follows the card on drags through `place`, hides with it, and is
/// click-through while editing, like the overlay.
fn layout_controles_web(view: &mut View) {
    let Some(b) = &view.controles_web else { return };
    let (x, y, w, h) = view.rect;
    let s = view.scale;
    let px = |v: f32| (v * s).round() as i32;
    let mostrado = boton_mostrado(view);
    // 0.6.5: con el ⚙/panel quieto, layout no toca nada. Antes cada
    // llamada movía hijos, re-mostrabas el popup e invalidaba con
    // erase: cualquier churn de sync/z-order se veía como parpadeo
    // del ☰ (Tony, 0.6.4). La firma incluye la visibilidad real del
    // popup para que el self-heal de la 0.6.3 siga funcionando: si
    // algo lo oculta debiendo verse, la firma cambia y se recoloca
    // una vez, sin ciclo.
    // SAFETY: read-only visibility query on our own popup.
    // 0.8.0: la ventana relevante es el panel o el chip,
    // según esté abierto o no.
    let popup_visible = unsafe {
        IsWindowVisible(if view.panel_abierto { b.ventana } else { b.chip }).as_bool()
    };
    // 0.6.8: compare without allocating (the aviso string is only
    // cloned into the stored signature when the layout changes).
    let igual = b.firma_layout.as_ref().is_some_and(|f| {
        f.rect == (x, y, w, h)
            && f.scale_bits == s.to_bits()
            && f.panel_abierto == view.panel_abierto
            && f.mostrado == mostrado
            && f.visible == view.visible
            && f.editando == view.editando
            && f.popup_visible == popup_visible
            && f.aviso == view.aviso
            && f.boton_tamano_bits == view.boton_tamano.to_bits()
    });
    if igual {
        return;
    }
    if let Some(b) = &mut view.controles_web {
        b.firma_layout = Some(FirmaLayout {
            rect: (x, y, w, h),
            scale_bits: s.to_bits(),
            panel_abierto: view.panel_abierto,
            mostrado,
            visible: view.visible,
            editando: view.editando,
            popup_visible,
            aviso: view.aviso.clone(),
            boton_tamano_bits: view.boton_tamano.to_bits(),
        });
    }
    let Some(b) = &view.controles_web else { return };
    let mostrar = |hwnd: HWND, visible: bool, cx: i32, cy: i32, ancho: i32, alto: i32| {
        // SAFETY: our own child controls inside the popup.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOP),
                cx,
                cy,
                ancho.max(1),
                alto.max(1),
                SWP_NOACTIVATE,
            );
            let _ = ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
        }
    };
    let (vx, vy, vw, vh) = if view.panel_abierto {
        rect_panel(view)
    } else {
        rect_boton(view)
    };
    if !view.panel_abierto {
        for hwnd in [
            b.cerrar,
            b.titulo,
            b.etiqueta_dir,
            b.direccion,
            b.ir,
            b.aviso,
            b.recargar,
            b.externo,
            b.etiqueta_zoom,
            b.zoom_menos,
            b.zoom_pct,
            b.zoom_mas,
            b.etiqueta_pin,
            b.pin,
            b.etiqueta_tamano,
            b.tamano_pequeno,
            b.tamano_mediano,
            b.tamano_grande,
            b.pista,
        ] {
            mostrar(hwnd, false, 0, 0, 1, 1);
        }
        POZO_DIRECCION.with(|p| {
            p.borrow_mut().remove(&(b.ventana.0 as isize));
        });
    } else {
        // Panel rows, generous spacing (logical px, see
        // `tamano_panel` for the total height).
        let pad = px(16.0);
        let ancho_util = (vw - 2 * pad).max(px(80.0));
        let mut cy = pad;
        // Header: title left, ✕ right.
        let lado_cerrar = px(32.0);
        mostrar(
            b.titulo,
            true,
            pad,
            cy,
            (ancho_util - lado_cerrar - px(8.0)).max(1),
            lado_cerrar,
        );
        mostrar(b.cerrar, true, vw - pad - lado_cerrar, cy, lado_cerrar, lado_cerrar);
        cy += lado_cerrar + px(10.0);
        // Address: label, then well + Ir.
        mostrar(b.etiqueta_dir, true, pad, cy, ancho_util, px(16.0));
        cy += px(16.0) + px(4.0);
        let alto_dir = px(38.0);
        let ancho_ir = px(58.0);
        let ancho_dir = (ancho_util - ancho_ir - px(8.0)).max(px(60.0));
        // 0.6.5: sin región dentada en el EDIT. El pozo redondeado se
        // dibuja con AA detrás (WM_ERASEBKGND) y el EDIT va metido
        // `d` px dentro: con d >= 0.3*radio su esquina cuadrada queda
        // siempre dentro de la curva, y como su fondo es el mismo
        // color campo, no se ve costura.
        let radio = (alto_dir / 2).clamp(4, px(12.0).max(4));
        let d = ((radio as f32 * 0.3).ceil() as i32).max(2);
        POZO_DIRECCION.with(|p| {
            p.borrow_mut().insert(
                b.ventana.0 as isize,
                (
                    RECT {
                        left: pad,
                        top: cy,
                        right: pad + ancho_dir,
                        bottom: cy + alto_dir,
                    },
                    radio,
                ),
            );
        });
        mostrar(
            b.direccion,
            true,
            pad + d,
            cy + d,
            (ancho_dir - 2 * d).max(1),
            (alto_dir - 2 * d).max(1),
        );
        mostrar(b.ir, true, pad + ancho_dir + px(8.0), cy, ancho_ir, alto_dir);
        cy += alto_dir + px(12.0);
        // Download aviso line, only while one is active.
        let con_aviso = view.aviso_hasta.is_some() && !view.aviso.is_empty();
        mostrar(b.aviso, con_aviso, pad, cy, ancho_util, px(22.0));
        if con_aviso {
            cy += px(22.0) + px(10.0);
        }
        // Reload / open in browser, side by side.
        let alto_boton = px(38.0);
        let mitad = (ancho_util - px(8.0)) / 2;
        mostrar(b.recargar, true, pad, cy, mitad, alto_boton);
        mostrar(
            b.externo,
            true,
            pad + mitad + px(8.0),
            cy,
            ancho_util - mitad - px(8.0),
            alto_boton,
        );
        cy += alto_boton + px(12.0);
        // Zoom: label left, − / % / + group right.
        let alto_zoom = px(36.0);
        let ancho_menos = px(38.0);
        let ancho_pct = px(66.0);
        let ancho_grupo = ancho_menos * 2 + ancho_pct + px(12.0);
        mostrar(
            b.etiqueta_zoom,
            true,
            pad,
            cy,
            (ancho_util - ancho_grupo - px(8.0)).max(1),
            alto_zoom,
        );
        let gx = pad + ancho_util - ancho_grupo;
        mostrar(b.zoom_menos, true, gx, cy, ancho_menos, alto_zoom);
        mostrar(
            b.zoom_pct,
            true,
            gx + ancho_menos + px(6.0),
            cy,
            ancho_pct,
            alto_zoom,
        );
        mostrar(
            b.zoom_mas,
            true,
            gx + ancho_menos + ancho_pct + px(12.0),
            cy,
            ancho_menos,
            alto_zoom,
        );
        cy += alto_zoom + px(12.0);
        // Pin/hide the ⚙: label left, state button right, hint below.
        let ancho_pin = px(96.0);
        mostrar(
            b.etiqueta_pin,
            true,
            pad,
            cy,
            (ancho_util - ancho_pin - px(8.0)).max(1),
            alto_zoom,
        );
        mostrar(b.pin, true, pad + ancho_util - ancho_pin, cy, ancho_pin, alto_zoom);
        cy += alto_zoom + px(12.0);
        // 0.6.7: ⚙ size picker — label left, three pills right; the
        // current size carries the accent fill (BOTON_ACTIVO).
        let ancho_tamano = px(72.0);
        let grupo_tamano = ancho_tamano * 3 + px(12.0);
        mostrar(
            b.etiqueta_tamano,
            true,
            pad,
            cy,
            (ancho_util - grupo_tamano - px(8.0)).max(1),
            alto_zoom,
        );
        let tx = pad + ancho_util - grupo_tamano;
        mostrar(b.tamano_pequeno, true, tx, cy, ancho_tamano, alto_zoom);
        mostrar(
            b.tamano_mediano,
            true,
            tx + ancho_tamano + px(6.0),
            cy,
            ancho_tamano,
            alto_zoom,
        );
        mostrar(
            b.tamano_grande,
            true,
            tx + ancho_tamano * 2 + px(12.0),
            cy,
            ancho_tamano,
            alto_zoom,
        );
        cy += alto_zoom + px(6.0);
        mostrar(b.pista, true, pad, cy, ancho_util, px(16.0));
    }
    // SAFETY: our own popup/chip; just above the overlay
    // (owned, so never below it), click-through while editing
    // like the overlay.
    unsafe {
        let ex = GetWindowLongPtrW(b.ventana, GWL_EXSTYLE);
        let bits = (WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) as isize;
        let nuevo = if view.editando { ex | bits } else { ex & !bits };
        if nuevo != ex {
            SetWindowLongPtrW(b.ventana, GWL_EXSTYLE, nuevo);
        }
        let encima = GetWindow(view.hwnd, GW_HWNDPREV)
            .ok()
            .filter(|w| *w != b.ventana && *w != b.chip);
        let visible = overlay_mostrado(view.visible, view.editando) && mostrado;
        if view.panel_abierto {
            // Panel: el popup de siempre, con esquinas DWM.
            // 0.8.0: el chip se oculta (nunca los dos a la vez).
            CHIPS.with(|c| {
                if let Some(e) = c.borrow_mut().get_mut(&(b.chip.0 as isize)) {
                    e.mostrado = false;
                    e.pressed = false;
                }
            });
            let _ = ShowWindow(b.chip, SW_HIDE);
            let _ = SetWindowPos(
                b.ventana,
                Some(encima.unwrap_or(HWND_TOP)),
                vx,
                vy,
                vw,
                vh,
                SWP_NOACTIVATE,
            );
            esquinas_dwm(b.ventana);
            let _ = SetWindowRgn(b.ventana, None, true);
            let _ = ShowWindow(
                b.ventana,
                if visible {
                    SW_SHOWNOACTIVATE
                } else {
                    SW_HIDE
                },
            );
            if visible {
                let _ = InvalidateRect(Some(b.ventana), None, true);
            }
        } else {
            // 0.8.0: solo el círculo. El panel se oculta y el
            // chip layered se dibuja atómico en su sitio: fuera
            // del círculo alpha 0 (se ve la página, sin marco
            // ni sombra cuadrada de DWM), clic solo en el
            // círculo, AA en el borde. Solo se toca aquí,
            // cuando la firma de layout cambió: quieto no
            // repinta ni parpadea.
            let _ = ShowWindow(b.ventana, SW_HIDE);
            let con_badge = view.aviso_hasta.is_some() && !view.aviso.is_empty();
            CHIPS.with(|c| {
                if let Some(e) = c.borrow_mut().get_mut(&(b.chip.0 as isize)) {
                    e.mostrado = visible;
                    e.x = vx;
                    e.y = vy;
                    e.lado = vw.min(vh);
                    e.badge = con_badge;
                    if !visible {
                        e.pressed = false;
                        e.hover = false;
                    }
                }
            });
            if visible {
                let _ = SetWindowPos(
                    b.chip,
                    Some(encima.unwrap_or(HWND_TOP)),
                    vx,
                    vy,
                    vw,
                    vh,
                    SWP_NOACTIVATE,
                );
                dibujar_chip(b.chip);
                let _ = ShowWindow(b.chip, SW_SHOWNOACTIVATE);
            } else {
                let _ = ShowWindow(b.chip, SW_HIDE);
            }
        }
    }
    if overlay_mostrado(view.visible, view.editando)
        && mostrado
        && let Some(b) = &mut view.controles_web
        && !b.anunciado
    {
        b.anunciado = true;
        norbanner_shell::log::line(&format!(
            "plugin web {}/{}: boton de configuracion visible sobre la pagina ({})",
            view.plugin,
            view.instancia,
            if view.barra_visible {
                "fijado"
            } else {
                "oculto, se revela en la esquina"
            }
        ));
    }
}

/// Keeps the panel's labels in step with the web state. The address
/// is not overwritten while Tony is typing in it.
fn refrescar_controles_web(view: &mut View) {
    if view.controles_web.is_none() {
        return;
    }
    // 0.6.8: compare without allocating; clone into the stored
    // signature only on a real change.
    let igual = view.controles_web.as_ref().is_some_and(|b| {
        b.firma.as_ref().is_some_and(|f| {
            f.url == view.url
                && f.zoom_bits == view.zoom.to_bits()
                && f.barra_visible == view.barra_visible
                && f.panel_abierto == view.panel_abierto
                && f.aviso == view.aviso
                && f.boton_tamano_bits == view.boton_tamano.to_bits()
        })
    });
    if igual {
        return;
    }
    let Some(b) = &mut view.controles_web else { return };
    b.firma = Some(FirmaWeb {
        url: view.url.clone(),
        zoom_bits: view.zoom.to_bits(),
        barra_visible: view.barra_visible,
        panel_abierto: view.panel_abierto,
        aviso: view.aviso.clone(),
        boton_tamano_bits: view.boton_tamano.to_bits(),
    });
    let texto = |hwnd: HWND, valor: &str| {
        let valor = windows::core::HSTRING::from(valor);
        // SAFETY: our own controls.
        unsafe {
            let _ = SetWindowTextW(hwnd, PCWSTR(valor.as_ptr()));
        }
    };
    // SAFETY: read-only focus query.
    let escribiendo = unsafe { GetFocus() } == b.direccion;
    if !escribiendo {
        texto(b.direccion, &view.url);
    }
    texto(b.zoom_pct, &format!("{} %", view.zoom.round() as i64));
    texto(
        b.pin,
        if view.barra_visible {
            "Fijado"
        } else {
            "Oculto"
        },
    );
    texto(
        b.pista,
        if view.barra_visible {
            "El botón ⚙ se ve siempre en la esquina."
        } else {
            "Oculto: aparece al pasar el cursor por la esquina."
        },
    );
    texto(b.aviso, &view.aviso);
    // Download badge on the ⚙ while an aviso is active; repaint the
    // chip only when the badge actually toggles.
    let con_badge = view.aviso_hasta.is_some() && !view.aviso.is_empty();
    let cambio_badge = BOTON_BADGE.with(|badge| {
        let mut badge = badge.borrow_mut();
        if con_badge {
            badge.insert(b.chip.0 as isize)
        } else {
            badge.remove(&(b.chip.0 as isize))
        }
    });
    // 0.6.7: mark the current ⚙ size pill as selected; repaint
    // only the pills whose state actually flipped.
    for (hwnd, tamano) in [
        (b.tamano_pequeno, BOTON_TAMANOS[0]),
        (b.tamano_mediano, BOTON_TAMANOS[1]),
        (b.tamano_grande, BOTON_TAMANOS[2]),
    ] {
        let cambio = BOTON_ACTIVO.with(|activos| {
            let mut activos = activos.borrow_mut();
            if view.boton_tamano == tamano {
                activos.insert(hwnd.0 as isize)
            } else {
                activos.remove(&(hwnd.0 as isize))
            }
        });
        if cambio {
            // SAFETY: repainting our own button, no erase (owner-draw).
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
    }
    if cambio_badge {
        // 0.8.0: el badge vive en el chip layered; se redibuja
        // atómico si se está mostrando.
        CHIPS.with(|c| {
            if let Some(e) = c.borrow_mut().get_mut(&(b.chip.0 as isize)) {
                e.badge = con_badge;
            }
        });
        dibujar_chip(b.chip);
    }
    layout_controles_web(view);
}

/// 0.6.6: opens the settings panel over the page. `enfocar` (Tony
/// clicked the ⚙) puts the keyboard in the address field with the
/// URL selected, ready to type over; a bridge-opened panel never
/// steals focus.
fn abrir_panel(view: &mut View, enfocar: bool) {
    if view.panel_abierto {
        return;
    }
    view.panel_abierto = true;
    norbanner_shell::log::line(&format!(
        "plugin web {}/{}: panel de configuracion abierto",
        view.plugin, view.instancia
    ));
    place(view);
    refrescar_controles_web(view);
    if enfocar && let Some(b) = &view.controles_web {
        // SAFETY: our own popup and edit; EM_SETSEL selects all.
        unsafe {
            let _ = SetForegroundWindow(b.ventana);
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(b.direccion));
            let _ = SendMessageW(
                b.direccion,
                0x00B1, // EM_SETSEL
                Some(WPARAM(0)),
                Some(LPARAM(-1)),
            );
        }
    }
}

/// 0.6.6: closes the settings panel back to the ⚙ chip.
/// `devolver_foco` (✕, Escape, ⚙ toggle) hands the keyboard back to
/// the card; a click outside must not steal the focus that click
/// was for.
fn cerrar_panel(view: &mut View, devolver_foco: bool) {
    if !view.panel_abierto {
        return;
    }
    view.panel_abierto = false;
    norbanner_shell::log::line(&format!(
        "plugin web {}/{}: panel de configuracion cerrado",
        view.plugin, view.instancia
    ));
    place(view);
    refrescar_controles_web(view);
    if devolver_foco {
        // 0.6.8: focus the page's WebView itself, not just the
        // overlay window around it, so typing lands in the page at
        // once after closing the panel.
        if let Some(page) = &view.page {
            let _ = page.focus();
        } else {
            // SAFETY: our own overlay window.
            unsafe {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(view.hwnd));
            }
        }
    }
}

impl PluginHost {
    /// 0.6.6: one ⚙/panel action.
    fn aplicar_accion_web(&mut self, index: usize, accion: AccionWeb) {
        let view = &mut self.views[index];
        if view.page.is_none() {
            return;
        }
        match accion {
            AccionWeb::Config => {
                if view.panel_abierto {
                    cerrar_panel(view, true);
                } else {
                    abrir_panel(view, true);
                }
            }
            AccionWeb::Cerrar => cerrar_panel(view, true),
            AccionWeb::Ir => {
                let texto = view.controles_web.as_ref().map(|b| {
                    // SAFETY: reading our own edit control's text.
                    unsafe {
                        let mut buffer = [0u16; 2048];
                        let len = GetWindowTextW(b.direccion, &mut buffer);
                        if len > 0 {
                            String::from_utf16_lossy(&buffer[..len as usize])
                        } else {
                            String::new()
                        }
                    }
                });
                if let Some(url) = texto.as_deref().and_then(normalizar_url) {
                    view.url = url.clone();
                    if let Some(page) = &view.page {
                        let _ = page.load_url(&url);
                    }
                    guardar_vista_web(view);
                }
                // The panel stays open after Ir (zoom/reload next);
                // firma clear restores the real URL in the field.
                if let Some(b) = &mut view.controles_web {
                    b.firma = None;
                }
            }
            AccionWeb::Recargar => {
                if let Some(page) = &view.page {
                    let _ = page.reload();
                }
            }
            AccionWeb::Zoom(paso) => {
                view.zoom = if paso == 0.0 {
                    100.0
                } else {
                    (view.zoom + paso).clamp(25.0, 300.0)
                };
                if let Some(page) = &view.page {
                    let _ = page.zoom(view.zoom / 100.0);
                }
                guardar_vista_web(view);
            }
            AccionWeb::Externo => {
                if !view.url.is_empty() {
                    abrir_externo(&view.url.clone());
                }
            }
            AccionWeb::Pin => {
                view.barra_visible = !view.barra_visible;
                guardar_vista_web(view);
                norbanner_shell::log::line(&format!(
                    "plugin web {}/{}: boton de configuracion {}",
                    view.plugin,
                    view.instancia,
                    if view.barra_visible {
                        "fijado"
                    } else {
                        "oculto (se revela en la esquina)"
                    }
                ));
                place(view);
            }
            AccionWeb::Tamano(tamano) => {
                // Applies live: the chip resizes as soon as the
                // panel closes (and the layout firma carries the
                // size, so no stale repaint); persisted per widget.
                view.boton_tamano = boton_tamano_valido(Some(f64::from(tamano)));
                guardar_vista_web(view);
                norbanner_shell::log::line(&format!(
                    "plugin web {}/{}: tamano del boton de configuracion {}",
                    view.plugin, view.instancia, view.boton_tamano
                ));
                place(view);
            }
            AccionWeb::Escape => {
                // Restore the real URL in the field and close.
                if let Some(b) = &mut view.controles_web {
                    b.firma = None;
                }
                cerrar_panel(view, true);
            }
        }
        refrescar_controles_web(view);
    }
}
/// ft.15: creates the native controls of an app card (selector +
/// bar), themed like the rename dialog (ft.8): shell font family,
/// theme colours via WM_CTLCOLOR*. Visible at once — no paint
/// confirmation, no browser.
fn crear_nativa(overlay: HWND, scale: f32, tema_json: &str) -> Option<Nativa> {
    let fuente = serde_json::from_str::<serde_json::Value>(tema_json)
        .ok()
        .and_then(|t| t["fuente"].as_str().map(str::to_string))
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| "Rubik".into());
    registrar_rubik_gdi();
    // SAFETY: creating our own child controls; font kept for the
    // card's life (small, one per app card).
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        let familia = windows::core::HSTRING::from(fuente.as_str());
        let font = CreateFontW(
            -((14.0 * scale).round() as i32),
            0,
            0,
            0,
            500,
            0,
            0,
            0,
            windows::Win32::Graphics::Gdi::FONT_CHARSET(1),
            windows::Win32::Graphics::Gdi::FONT_OUTPUT_PRECISION(0),
            windows::Win32::Graphics::Gdi::FONT_CLIP_PRECISION(0),
            windows::Win32::Graphics::Gdi::FONT_QUALITY(5),
            0,
            PCWSTR(familia.as_ptr()),
        );
        let control = |clase: PCWSTR, texto: &str, estilo: u32, id: usize| -> HWND {
            let texto = windows::core::HSTRING::from(texto);
            let hwnd = CreateWindowExW(
                Default::default(),
                clase,
                PCWSTR(texto.as_ptr()),
                windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                    WS_CHILD.0 | WS_VISIBLE.0 | estilo,
                ),
                0,
                0,
                10,
                10,
                Some(overlay),
                Some(windows::Win32::UI::WindowsAndMessaging::HMENU(id as _)),
                Some(instance.into()),
                None,
            )
            .unwrap_or_default();
            if !hwnd.is_invalid() && !font.is_invalid() {
                let _ = SendMessageW(
                    hwnd,
                    WM_SETFONT,
                    Some(WPARAM(font.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
            hwnd
        };
        let nativa = Nativa {
            titulo: control(w!("STATIC"), "Elige una aplicación para esta tarjeta", 0, 0),
            buscar: control(w!("EDIT"), "", WS_BORDER.0 | WS_TABSTOP.0, ID_BUSCAR),
            lista: control(
                w!("LISTBOX"),
                "",
                WS_BORDER.0 | WS_VSCROLL.0 | WS_TABSTOP.0 | 0x0100, // LBS_NOTIFY
                ID_LISTA,
            ),
            elegir: control(w!("BUTTON"), "Elegir", WS_TABSTOP.0, ID_ELEGIR),
            ejecutable: control(
                w!("BUTTON"),
                "Elegir un ejecutable…",
                WS_TABSTOP.0,
                ID_EJECUTABLE,
            ),
            cancelar: control(w!("BUTTON"), "Cancelar", WS_TABSTOP.0, ID_CANCELAR),
            incompatibles: control(
                w!("BUTTON"),
                "Mostrar posibles incompatibles",
                WS_TABSTOP.0,
                ID_INCOMPATIBLES,
            ),
            nombre: control(w!("STATIC"), "", 0, 0),
            ojo: control(w!("BUTTON"), "Ocultar", WS_TABSTOP.0, ID_OJO),
            // Hover strip: SS_NOTIFY so a click pins the bar.
            franja: control(w!("STATIC"), "", 0x0100, ID_FRANJA),
            modo: control(w!("BUTTON"), "Auto", WS_TABSTOP.0, ID_MODO),
            cambiar: control(w!("BUTTON"), "Cambiar", WS_TABSTOP.0, ID_CAMBIAR),
            normal: control(w!("BUTTON"), "Normal", WS_TABSTOP.0, ID_NORMAL),
            cerrar: control(w!("BUTTON"), "Cerrar", WS_TABSTOP.0, ID_CERRAR),
            estado: control(w!("STATIC"), "", 0, 0),
            reabrir: control(w!("BUTTON"), "Reabrir", WS_TABSTOP.0, ID_REABRIR),
            apps: Vec::new(),
            filtro: String::new(),
            mostrar_incompatibles: false,
            barra_expandida: false,
            confirmar_cerrar: false,
            firma: String::new(),
        };
        norbanner_shell::log::line("app widget: tarjeta nativa creada (sin WebView)");
        Some(nativa)
    }
}

/// Positions/shows native controls for selector or bar state.
fn layout_nativa(view: &View) {
    let (Some(app), Some(n)) = (&view.app, &view.nativa) else {
        return;
    };
    let (_, _, w, h) = view.rect;
    let s = view.scale;
    let px = |v: f32| (v * s).round() as i32;
    let pad = px(12.0);
    let mostrar = |hwnd: HWND, visible: bool, x: i32, y: i32, ancho: i32, alto: i32| {
        // SAFETY: our own child controls.
        unsafe {
            // HWND_TOP: native controls (strip, status) stay above
            // the embedded app window, which is also our child.
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOP),
                x,
                y,
                ancho.max(1),
                alto.max(1),
                SWP_NOACTIVATE,
            );
            let _ = ShowWindow(
                hwnd,
                if visible && view.visible {
                    SW_SHOW
                } else {
                    SW_HIDE
                },
            );
        }
    };
    if app.panel {
        mostrar(n.titulo, true, pad, px(10.0), w - 2 * pad, px(24.0));
        mostrar(n.buscar, true, pad, px(38.0), w - 2 * pad, px(32.0));
        mostrar(
            n.lista,
            true,
            pad,
            px(78.0),
            w - 2 * pad,
            (h - px(78.0) - px(100.0)).max(px(60.0)),
        );
        // ft.16: possible incompatibles live behind this toggle,
        // out of the main list.
        mostrar(
            n.incompatibles,
            true,
            pad,
            h - px(90.0),
            (w - 2 * pad).max(px(120.0)),
            px(32.0),
        );
        let by = h - px(48.0);
        mostrar(n.elegir, true, pad, by, px(100.0), px(36.0));
        mostrar(n.ejecutable, true, pad + px(108.0), by, px(190.0), px(36.0));
        mostrar(
            n.cancelar,
            !app.app_id.is_empty(),
            w - pad - px(100.0),
            by,
            px(100.0),
            px(36.0),
        );
        for hwnd in [
            n.nombre, n.ojo, n.franja, n.modo, n.cambiar, n.normal, n.cerrar, n.estado, n.reabrir,
        ] {
            mostrar(hwnd, false, 0, 0, 1, 1);
        }
    } else if barra_mostrada(view) {
        for hwnd in [
            n.titulo,
            n.buscar,
            n.lista,
            n.elegir,
            n.ejecutable,
            n.cancelar,
            n.incompatibles,
            n.franja,
        ] {
            mostrar(hwnd, false, 0, 0, 1, 1);
        }
        let barra = barra_nativa(s);
        let by = px(6.0);
        let bh = barra - px(12.0);
        // Buttons from the right: Cerrar, Normal, Cambiar, Modo, Ocultar
        let mut x = w - pad;
        let boton = |hwnd: HWND, ancho: f32, x: &mut i32| {
            *x -= px(ancho);
            mostrar(hwnd, true, *x, by, px(ancho), bh);
            *x -= px(6.0);
        };
        boton(n.cerrar, 64.0, &mut x);
        boton(n.normal, 70.0, &mut x);
        boton(n.cambiar, 76.0, &mut x);
        boton(n.modo, 76.0, &mut x);
        boton(n.ojo, 76.0, &mut x);
        mostrar(n.nombre, true, pad, by, (x - pad).max(px(40.0)), bh);
        // Status line + reopen only when the app is not simply live.
        let con_estado = app.estado != "lista" || !app.mensaje.is_empty();
        mostrar(
            n.estado,
            con_estado,
            pad,
            barra + px(8.0),
            w - 2 * pad,
            px(40.0),
        );
        let reabrir = matches!(app.estado.as_str(), "cerrada" | "error" | "normal");
        mostrar(
            n.reabrir,
            reabrir,
            pad,
            barra + px(52.0),
            px(120.0),
            px(36.0),
        );
    } else {
        // ft.16: bar hidden — app fills the card; only the thin
        // hover strip on top (click pins the bar) plus, when the
        // app is not live, its status/reopen so Tony is never stuck.
        for hwnd in [
            n.titulo,
            n.buscar,
            n.lista,
            n.elegir,
            n.ejecutable,
            n.cancelar,
            n.incompatibles,
            n.nombre,
            n.ojo,
            n.modo,
            n.cambiar,
            n.normal,
            n.cerrar,
        ] {
            mostrar(hwnd, false, 0, 0, 1, 1);
        }
        let franja = ((BARRA_OCULTA * s).round() as i32).max(1);
        mostrar(n.franja, true, 0, 0, w, franja);
        let con_estado = app.estado != "lista" || !app.mensaje.is_empty();
        mostrar(
            n.estado,
            con_estado,
            pad,
            franja + px(8.0),
            w - 2 * pad,
            px(40.0),
        );
        let reabrir = matches!(app.estado.as_str(), "cerrada" | "error" | "normal");
        mostrar(
            n.reabrir,
            reabrir,
            pad,
            franja + px(52.0),
            px(120.0),
            px(36.0),
        );
    }
    // SAFETY: repaint themed background/controls after layout.
    unsafe {
        let _ = InvalidateRect(Some(view.hwnd), None, true);
    }
}

/// Refreshes native labels and the filtered app list on change.
fn refrescar_nativa(view: &mut View, todas: &[(String, String, bool)]) {
    let (Some(app), Some(n)) = (&view.app, &mut view.nativa) else {
        return;
    };
    let firma = format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        app.panel,
        app.estado,
        app.mensaje,
        app.nombre,
        app.modo.as_str(),
        app.modo_efectivo,
        app.barra_visible,
        n.filtro,
        n.confirmar_cerrar,
        n.mostrar_incompatibles
    );
    if firma == n.firma {
        return;
    }
    n.firma = firma;
    let texto = |hwnd: HWND, valor: &str| {
        let valor = windows::core::HSTRING::from(valor);
        // SAFETY: our own controls.
        unsafe {
            let _ = SetWindowTextW(hwnd, PCWSTR(valor.as_ptr()));
        }
    };
    texto(
        n.nombre,
        if app.nombre.is_empty() {
            "Aplicación"
        } else {
            &app.nombre
        },
    );
    texto(n.franja, "▾");
    texto(
        n.ojo,
        if app.barra_visible {
            "Ocultar"
        } else {
            "Fijar"
        },
    );
    texto(
        n.modo,
        match app.modo {
            crate::plugin_app::Modo::Auto => "Auto",
            crate::plugin_app::Modo::Interactiva => "Interactiva",
            crate::plugin_app::Modo::Vista => "Vista viva",
        },
    );
    texto(
        n.normal,
        if app.estado == "normal" {
            "Volver"
        } else {
            "Normal"
        },
    );
    texto(
        n.cerrar,
        if n.confirmar_cerrar {
            "¿Cerrar?"
        } else {
            "Cerrar"
        },
    );
    texto(
        n.reabrir,
        if app.estado == "normal" {
            "Volver a la tarjeta"
        } else {
            "Reabrir"
        },
    );
    let estado = if !app.mensaje.is_empty() {
        app.mensaje.clone()
    } else {
        match app.estado.as_str() {
            "abriendo" => format!("Abriendo {}…", app.nombre),
            "cerrada" => "La app se cerró.".into(),
            "error" => "No se pudo abrir la app.".into(),
            "normal" => "Abierta en ventana normal.".into(),
            _ => String::new(),
        }
    };
    texto(n.estado, &estado);
    // Filtered list (names only; icons skipped — owner-draw listbox
    // with HICONs is not worth the risk after ft.11-ft.14). ft.16:
    // possible incompatibles only when unfolded; search respects
    // the visible category.
    let filtro = n.filtro.to_lowercase();
    let total_incompatibles = todas.iter().filter(|(_, _, inc)| *inc).count();
    texto(
        n.incompatibles,
        &if n.mostrar_incompatibles {
            format!("Ocultar posibles incompatibles ({total_incompatibles})")
        } else {
            format!("Mostrar posibles incompatibles ({total_incompatibles})")
        },
    );
    n.apps = todas
        .iter()
        .filter(|(_, nombre, incompatible)| {
            (!incompatible || n.mostrar_incompatibles)
                && (filtro.is_empty() || nombre.to_lowercase().contains(&filtro))
        })
        .map(|(id, nombre, _)| (id.clone(), nombre.clone()))
        .collect();
    // SAFETY: refilling our own listbox.
    unsafe {
        let _ = SendMessageW(n.lista, LB_RESETCONTENT, None, None);
        for (_, nombre) in &n.apps {
            let nombre = windows::core::HSTRING::from(nombre.as_str());
            let _ = SendMessageW(
                n.lista,
                LB_ADDSTRING,
                None,
                Some(LPARAM(nombre.as_ptr() as isize)),
            );
        }
    }
    layout_nativa(view);
}

fn destroy(mut view: View) {
    // Fork ft.11: an embedded app is restored to the desktop first.
    if let Some(app) = &mut view.app {
        app.soltar(view.hwnd);
    }
    NATIVAS.with(|n| {
        n.borrow_mut().remove(&(view.hwnd.0 as isize));
    });
    // 0.6.3: the ⚙/panel popup is owned by the overlay and dies
    // with it; just forget the bookkeeping.
    if let Some(b) = &view.controles_web {
        for boton in [
            b.cerrar,
            b.ir,
            b.recargar,
            b.zoom_menos,
            b.zoom_pct,
            b.zoom_mas,
            b.externo,
            b.pin,
        ] {
            PROCESOS_BOTON.with(|p| {
                p.borrow_mut().remove(&(boton.0 as isize));
            });
            BOTON_HOVER.with(|h| {
                h.borrow_mut().remove(&(boton.0 as isize));
            });
        }
        BOTON_BADGE.with(|badge| {
            badge.borrow_mut().remove(&(b.chip.0 as isize));
        });
        CHIPS.with(|c| {
            c.borrow_mut().remove(&(b.chip.0 as isize));
        });
        PROCESOS_EDIT.with(|p| {
            p.borrow_mut().remove(&(b.direccion.0 as isize));
        });
        POZO_DIRECCION.with(|p| {
            p.borrow_mut().remove(&(b.ventana.0 as isize));
        });
        NATIVAS.with(|n| {
            n.borrow_mut().remove(&(b.ventana.0 as isize));
        });
        POPUP_WEB.with(|m| {
            let mut m = m.borrow_mut();
            m.remove(&(b.ventana.0 as isize));
            m.remove(&(b.chip.0 as isize));
        });
    }
    let hwnd = view.hwnd;
    drop(view.page);
    drop(view.webview);
    // SAFETY: our own window; native children go with it.
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}

/// The `window.Novanner` bridge (with `window.NorbannerFt` alias) injected before the plugin's scripts.
fn bridge_script(tema_json: &str, config: &serde_json::Value, instancia: &str) -> String {
    let instancia = serde_json::to_string(instancia).unwrap_or_else(|_| "\"principal\"".into());
    format!(
        r#"
window.Novanner = (() => {{
  let seq = 0;
  const pending = new Map();
  const temaCbs = [];
  window.__novannerResponder = (id, ok, value) => {{
    const p = pending.get(id);
    if (!p) return;
    pending.delete(id);
    ok ? p.resolve(value) : p.reject(new Error(String(value)));
  }};
  const call = (metodo, args) => new Promise((resolve, reject) => {{
    const id = ++seq;
    pending.set(id, {{resolve, reject}});
    window.ipc.postMessage(JSON.stringify({{id, metodo, args}}));
  }});
  window.addEventListener('novanner-tema', (e) => {{
    api.tema = e.detail;
    for (const cb of temaCbs) {{ try {{ cb(e.detail); }} catch (_) {{}} }}
  }});
  const api = {{
    tema: {tema_json},
    instancia: {instancia},
    config: {config},
    guardarConfig: (obj) => {{ api.config = obj; return call('guardarConfig', {{config: obj}}); }},
    abrirUrl: (url) => call('abrirUrl', {{url}}),
    lanzarApp: (ruta, args) => call('lanzarApp', {{ruta, args: args || []}}),
    procesoCorriendo: (nombre) => call('procesoCorriendo', {{nombre}}),
    leerArchivo: (ruta) => call('leerArchivo', {{ruta}}),
    escribirArchivo: (ruta, contenido) => call('escribirArchivo', {{ruta, contenido}}),
    alCambiarTema: (cb) => temaCbs.push(cb),
    // Solo plugins tipo "web": maneja la vista nativa de la página.
    // vistaWeb({{accion:'navegar',url}}) / 'recargar' / {{accion:'zoom',zoom}}
    // / {{accion:'barra',visible}} / {{accion:'barraTemporal',expandida}}
    // / {{accion:'estado'}} → Promise<{{url, zoom, barraVisible}}>
    vistaWeb: (obj) => call('vistaWeb', obj || {{}}),
    alCambiarVistaWeb: (cb) => window.addEventListener(
      'novanner-vistaweb', (e) => {{ try {{ cb(e.detail); }} catch (_) {{}} }}),
  }};
  return api;
}})();
window.NorbannerFt = window.Novanner;
"#
    )
}

/// Expands `%VAR%` environment references in a path from a plugin.
fn expand(path: &str) -> PathBuf {
    let mut out = String::with_capacity(path.len());
    let mut rest = path;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        match tail.find('%') {
            Some(end) => {
                let name = &tail[..end];
                out.push_str(&std::env::var(name).unwrap_or_default());
                rest = &tail[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    PathBuf::from(out)
}

/// Whether `path` sits under one of the manifest's allowed prefixes
/// (after expansion). The plugin's own folder is always allowed.
fn allowed(manifest: &Manifest, path: &Path) -> bool {
    let canon = |p: &Path| -> PathBuf {
        // Lexical normalization: enough for prefix checks on Windows
        // paths without requiring the file to exist.
        let mut out = PathBuf::new();
        for part in p.components() {
            match part {
                std::path::Component::ParentDir => {
                    out.pop();
                }
                std::path::Component::CurDir => {}
                other => out.push(other.as_os_str()),
            }
        }
        out
    };
    let path = canon(path);
    let mut prefixes: Vec<PathBuf> = manifest
        .rutas_permitidas
        .iter()
        .map(|r| canon(&expand(r)))
        .collect();
    prefixes.push(canon(&manifest.dir));
    prefixes.iter().any(|prefix| path.starts_with(prefix))
}

fn handle(
    manifest: &Manifest,
    instancia: &str,
    metodo: &str,
    args: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    let text = |key: &str| args[key].as_str().unwrap_or_default().to_string();
    match metodo {
        "guardarConfig" => {
            let config = &args["config"];
            manifest
                .guardar_config(instancia, config)
                .map_err(|e| e.to_string())?;
            Ok(serde_json::Value::Bool(true))
        }
        "abrirUrl" => {
            let url = text("url");
            if !(url.starts_with("https://") || url.starts_with("http://")) {
                return Err("solo se abren enlaces http(s)".into());
            }
            Command::new("rundll32")
                .args(["url.dll,FileProtocolHandler", &url])
                .spawn()
                .map_err(|e| e.to_string())?;
            Ok(serde_json::Value::Bool(true))
        }
        "lanzarApp" => {
            if !manifest.has("lanzar-app") {
                return Err("el plugin no declara el permiso lanzar-app".into());
            }
            let ruta = expand(&text("ruta"));
            let extra: Vec<String> = args["args"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            match Command::new(&ruta).args(&extra).spawn() {
                Ok(_) => Ok(serde_json::Value::Bool(true)),
                Err(_) => Ok(serde_json::Value::Bool(false)),
            }
        }
        "procesoCorriendo" => {
            if !manifest.has("lanzar-app") {
                return Err("el plugin no declara el permiso lanzar-app".into());
            }
            Ok(serde_json::Value::Bool(process_running(&text("nombre"))))
        }
        "leerArchivo" => {
            if !manifest.has("leer-archivo") {
                return Err("el plugin no declara el permiso leer-archivo".into());
            }
            let ruta = expand(&text("ruta"));
            if !allowed(manifest, &ruta) {
                return Err("ruta fuera de rutasPermitidas".into());
            }
            fs::read_to_string(&ruta)
                .map(serde_json::Value::String)
                .map_err(|e| e.to_string())
        }
        "escribirArchivo" => {
            if !manifest.has("escribir-archivo") {
                return Err("el plugin no declara el permiso escribir-archivo".into());
            }
            let ruta = expand(&text("ruta"));
            if !allowed(manifest, &ruta) {
                return Err("ruta fuera de rutasPermitidas".into());
            }
            if let Some(parent) = ruta.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::write(&ruta, text("contenido")).map_err(|e| e.to_string())?;
            Ok(serde_json::Value::Bool(true))
        }
        _ => Err(format!("método desconocido: {metodo}")),
    }
}

/// Whether a process with this exe name is running (ToolHelp snapshot).
fn process_running(nombre: &str) -> bool {
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    // SAFETY: snapshot handle closed below; entries are plain data.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let name = String::from_utf16_lossy(
                    &entry.szExeFile[..entry
                        .szExeFile
                        .iter()
                        .position(|c| *c == 0)
                        .unwrap_or(entry.szExeFile.len())],
                );
                if name.eq_ignore_ascii_case(nombre) {
                    found = true;
                    break;
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = windows::Win32::Foundation::CloseHandle(snapshot);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_env() {
        // SAFETY: single-threaded test setup.
        unsafe { std::env::set_var("NORBANNER_FT_TEST", r"C:\Datos") };
        assert_eq!(
            expand(r"%NORBANNER_FT_TEST%\sitios.json"),
            PathBuf::from(r"C:\Datos\sitios.json")
        );
        assert_eq!(expand("sin-vars"), PathBuf::from("sin-vars"));
    }

    #[test]
    fn normalizar_url_barra_nativa() {
        assert_eq!(
            normalizar_url("muse.ai").as_deref(),
            Some("https://muse.ai")
        );
        assert_eq!(
            normalizar_url(" https://example.com/x ").as_deref(),
            Some("https://example.com/x")
        );
        assert_eq!(normalizar_url("file:///C:/secreto"), None);
        assert_eq!(normalizar_url("sinpunto"), None);
        assert_eq!(normalizar_url(""), None);
    }

    #[test]
    fn pin_boton_config_migracion() {
        // barraVisible=true (bar pinned, pre-0.6.6) -> ⚙ always shown.
        assert!(boton_config_mostrado(true, false, false, false, false));
        // barraVisible=false (collapsed to the hamburger) -> ⚙ hidden
        // at rest, but never stranded: corner hover, editing and a
        // download aviso all reveal it, and an open panel keeps it.
        assert!(!boton_config_mostrado(false, false, false, false, false));
        assert!(boton_config_mostrado(false, false, true, false, false));
        assert!(boton_config_mostrado(false, false, false, true, false));
        assert!(boton_config_mostrado(false, false, false, false, true));
        assert!(boton_config_mostrado(false, true, false, false, false));
    }

    #[test]
    fn overlay_oculto_en_edicion_sin_excepcion() {
        // 0.6.9: shown only on a shown desktop outside edit mode.
        // Editing hides web/HTML/app overlays behind the marker
        // whether or not the card had focus or its panel open (the
        // 0.6.8 screenshot: focused card over the editor bar).
        assert!(overlay_mostrado(true, false));
        assert!(!overlay_mostrado(true, true));
        assert!(!overlay_mostrado(false, false));
        assert!(!overlay_mostrado(false, true));
    }

    #[test]
    fn tamano_panel_estrecho_y_ancho() {
        // Wide card: full panel width, aviso adds its row.
        assert_eq!(tamano_panel(800, 1.0, false), (368, 348));
        assert_eq!(tamano_panel(800, 1.0, true), (368, 380));
        // Narrow card: clamped inside the card with margins.
        let (ancho, _) = tamano_panel(300, 1.0, false);
        assert_eq!(ancho, 284);
        // DPI scale multiplies both.
        assert_eq!(tamano_panel(1600, 2.0, false), (736, 696));
    }

    #[test]
    fn web_sin_franja_de_agarre() {
        // 0.6.8: the web page fills the whole card; HTML/app cards
        // keep their grip strip (Tony only asked for the web card).
        assert_eq!(grip_para("web"), 0.0);
        assert_eq!(grip_para("html"), GRIP);
        assert_eq!(grip_para("app"), GRIP);
        assert_eq!(grip_para(""), GRIP);
    }

    #[test]
    fn args_webview_sin_deteccion_de_oclusion() {
        // 0.6.8: Chromium must not throttle the page as "occluded"
        // for sitting in a desktop-widget z-order; suspension via
        // IsVisible=false still applies while covered. The shared
        // environment needs identical args everywhere, which the
        // single const guarantees.
        assert!(BROWSER_ARGS.contains("CalculateNativeWinOcclusion"));
        assert!(BROWSER_ARGS.contains("msWebOOUI"));
        assert!(!BROWSER_ARGS.contains("msSmartScreenProtection"));
        // 0.7.6: en ligero, lo mismo y sin GPU; en completo, sin
        // tocar la aceleración.
        assert!(browser_args(true).contains("--disable-gpu"));
        assert!(browser_args(true).contains("CalculateNativeWinOcclusion"));
        assert!(!browser_args(false).contains("--disable-gpu"));
        assert!(!browser_args(true).contains("msSmartScreenProtection"));
    }

    #[test]
    fn tamano_boton_default_y_snap() {
        // No stored value (every pre-0.6.7 instance) keeps the
        // 0.6.6 size; garbage too.
        assert_eq!(boton_tamano_valido(None), BOTON_CONFIG);
        assert_eq!(boton_tamano_valido(Some(f64::NAN)), BOTON_CONFIG);
        // Offered sizes round-trip exactly (persisted as f32->JSON).
        for tamano in BOTON_TAMANOS {
            assert_eq!(boton_tamano_valido(Some(f64::from(tamano))), tamano);
        }
        // Anything else snaps to the nearest offered size.
        assert_eq!(boton_tamano_valido(Some(20.0)), 32.0);
        assert_eq!(boton_tamano_valido(Some(45.0)), 40.0);
        assert_eq!(boton_tamano_valido(Some(90.0)), 52.0);
    }

    #[test]
    fn allowed_prefixes() {
        let manifest = Manifest {
            dir: PathBuf::from(r"C:\Plugins\demo"),
            rutas_permitidas: vec![r"C:\Datos\MiApp".into()],
            ..Manifest::default()
        };
        assert!(allowed(
            &manifest,
            Path::new(r"C:\Datos\MiApp\sitios.json")
        ));
        assert!(allowed(
            &manifest,
            Path::new(r"C:\Plugins\demo\config.json")
        ));
        assert!(!allowed(
            &manifest,
            Path::new(r"C:\Datos\MiApp\..\secreto.txt")
        ));
        assert!(!allowed(&manifest, Path::new(r"C:\Windows\win.ini")));
    }

    #[test]
    fn chip_solo_el_circulo_sin_marco_cuadrado() {
        // 0.8.0: fuera del círculo alpha 0 de verdad (las
        // esquinas enseñan la página), borde con AA (alpha
        // intermedio) y centro opaco, en los tres tamaños.
        for lado in [32, 40, 52] {
            let px = pixeles_chip(lado, 0x222222, 0x444444, 0xEEEEEE, None);
            let en = |x: i32, y: i32| px[(y * lado + x) as usize];
            assert_eq!(en(0, 0) >> 24, 0, "esquina TL transparente {lado}");
            assert_eq!(en(lado - 1, 0) >> 24, 0, "esquina TR {lado}");
            assert_eq!(en(0, lado - 1) >> 24, 0, "esquina BL {lado}");
            assert_eq!(en(lado - 1, lado - 1) >> 24, 0, "esquina BR {lado}");
            assert_eq!(en(lado / 2, lado / 2) >> 24, 255, "centro opaco {lado}");
            assert!(
                px.iter().any(|p| (1..255).contains(&(p >> 24))),
                "borde con AA {lado}"
            );
            // Premultiplicado: ningún canal pasa del alpha.
            for p in &px {
                let a = p >> 24;
                assert!(((p >> 16) & 0xFF) <= a && ((p >> 8) & 0xFF) <= a && (p & 0xFF) <= a);
            }
            // Clic solo en el círculo.
            assert!(chip_dentro(lado, lado / 2, lado / 2));
            assert!(!chip_dentro(lado, 0, 0));
            assert!(!chip_dentro(lado, lado - 1, lado - 1));
        }
        // Badge dentro del círculo, en la diagonal superior.
        let lado = 40;
        let px = pixeles_chip(lado, 0x222222, 0x444444, 0xEEEEEE, Some((0xFF0000, 0x111111)));
        let diag = (20.0f32 - 6.0 - 1.0) / std::f32::consts::SQRT_2;
        let (bx, by) = ((20.0 + diag) as i32, (20.0 - diag) as i32);
        let badge = px[(by * lado + bx) as usize];
        assert_eq!(badge >> 24, 255);
        assert!((badge >> 16) & 0xFF > 200, "badge rojo: {badge:#x}");
    }
}
