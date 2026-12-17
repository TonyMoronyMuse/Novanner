//! Web plugins (fork ft TonyMorony): HTML/JS widgets in WebView2 cards.
//!
//! A plugin is a folder under `%APPDATA%\NorbannerFtTonyMorony\plugins\`
//! with a `manifest.json` and an HTML entry point. A desktop widget of
//! kind `plugin` names the folder in its `plugin` field; the shell draws
//! the native card and its grip strip, and this host keeps a WebView2
//! overlay window over the rest of the card. The overlay is *unowned*
//! and activatable (ft.10): clicking it gives the WebView2 real
//! keyboard focus, and because no desktop layer owns it, activating it
//! cannot raise a full-screen layer and leave a monitor black (ft.9's
//! `WS_EX_NOACTIVATE` fixed the black monitor but killed typing). While
//! it is not the foreground window it is sunk back to just in front of
//! its desktop layer, behind applications.
//! While the desktop is edited (ft.14) overlays stay visible but
//! click-through, so the page/selector shows while dragging and
//! resizing stay native; while covered they hide. Hiding them in
//! edit mode left both cards as a native 'Plugin web' placeholder
//! (Tony, ft.13) and made the app selector look broken.
//!
//! The bridge is `window.NorbannerFt` (see `docs/PLUGINS.md`): theme,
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
//! plugin's HTML is only the control bar on top of the card, and the
//! shell renders the page itself in a second WebView2 below it, as a
//! top-level navigation (no iframe, so sites that send
//! `X-Frame-Options` / CSP `frame-ancestors` still load). The bar
//! drives it through `NorbannerFt.vistaWeb(...)`: navigate, reload,
//! real WebView2 zoom, and hide/show the bar (collapsed to a hover
//! strip, the page taking the whole card). The page keeps a persistent
//! profile under `%APPDATA%\NorbannerFtTonyMorony\webview\<plugin>\`,
//! so logins survive restarts.
//!
//! A manifest with `"tipo": "app"` (ft.11, needs the `incrustar-app`
//! permission) is an installed application in the card: the HTML is
//! the control bar plus selector panel, and the shell embeds the
//! app's real window under it (interactive, with zoom) or shows a
//! live DWM thumbnail when the app resists embedding. See
//! `plugin_app.rs` and `docs/PLUGINS.md`. The bar drives it through
//! `NorbannerFt.appWidget(...)`.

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
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, GW_HWNDNEXT,
            GW_HWNDPREV, GWL_EXSTYLE, GetForegroundWindow, GetWindow, GetWindowLongPtrW, HWND_TOP,
            IsWindowVisible, LB_ADDSTRING, LB_GETCURSEL, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageW, WS_VSCROLL,
            SWP_NOZORDER, SetWindowPos, ShowWindow, WM_ACTIVATE, WM_LBUTTONDOWN, WNDCLASSW,
            WS_EX_TOOLWINDOW,
            SetWindowLongPtrW, WM_COMMAND, WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOPMOST,
            WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
        },
    },
    core::{PCWSTR, w},
};
use wry::{
    PageLoadEvent, Rect as WryRect, WebContext, WebView, WebViewBuilder,
    dpi::{PhysicalPosition, PhysicalSize},
    raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
    },
};

/// Height of the native grip strip at the top of a plugin card (logical
/// pixels): the shell draws the plugin's name there and dragging it moves
/// the widget; the web view covers the rest.
pub const GRIP: f32 = 24.0;

/// Height of a `tipo: "web"` plugin's control bar (logical pixels), and
/// of the hover strip it collapses to when the bar is hidden.
pub const BARRA: f32 = 52.0;
pub const BARRA_OCULTA: f32 = 14.0;

const CLASS: PCWSTR = w!("NorbannerFtPlugin");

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
                (instancia == "principal").then(|| leer(&self.config_path())).flatten()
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
        if manifest.nombre.is_empty() {
            manifest.nombre = manifest.id.clone();
        }
        manifest.stamp = [
            dir.join("manifest.json"),
            dir.join(&manifest.entrada),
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
fn sync_incluidos() {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(bundled_root) = exe.parent().map(|d| d.join("plugins")) else { return };
    let Ok(entries) = fs::read_dir(&bundled_root) else { return };
    for entry in entries.flatten() {
        let src = entry.path();
        if !src.is_dir() {
            continue;
        }
        let Some(bundled) = read_manifest(&src) else { continue };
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
            .any(|name| {
                fs::read(src.join(name)).ok() != fs::read(dst.join(name)).ok()
            });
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
    let Ok(entries) = fs::read_dir(src) else { return errores + 1 };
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
    if !manifest.incluido {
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
    /// ft.14: desktop edit mode — overlay visible but click-through.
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
    /// The plugin's HTML: the whole card, or just the control bar of a
    /// `tipo: "web"` plugin.
    webview: WebView,
    /// The page itself (`tipo: "web"` only), top-level navigation in
    /// its own WebView2 under the control bar.
    page: Option<WebView>,
    rect: (i32, i32, i32, i32),
    visible: bool,
    editando: bool,
    scale: f32,
    radio: i32,
    // `tipo: "web"` state, persisted in the plugin's config.json.
    url: String,
    zoom: f64,
    /// Bar pinned visible; when false it collapses to a hover strip.
    barra_visible: bool,
    /// Bar temporarily expanded by hovering the strip.
    barra_expandida: bool,
    /// `tipo: "app"` state (ft.11): the embedded / thumbnailed app.
    app: Option<crate::plugin_app::AppWidget>,
    /// ft.13 paint confirmation: the page pings `_pintado` after its
    /// first frames; an app card that never pings gets a reload and
    /// then a native fallback, never a silent empty card.
    creado: Instant,
    pintado: bool,
    reintentado: bool,
    fallback: Option<HWND>,
}

struct HwndHandle(HWND);

impl HasWindowHandle for HwndHandle {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = NonZeroIsize::new(self.0.0 as isize).ok_or(HandleError::Unavailable)?;
        let handle = Win32WindowHandle::new(raw);
        // SAFETY: the handle outlives the borrow (the window is ours).
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(handle)) })
    }
}

thread_local! {
    /// Clicks on overlay areas not covered by a child (the vista viva
    /// thumbnail of a `tipo: "app"` card), drained by the host sync.
    static CLICS: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    /// ft.13: native-fallback "Reintentar selector" button presses
    /// (fallback window handles), drained by the host sync.
    static REINTENTOS: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    /// ft.14: native-selector choices (fallback hwnd, app id, name;
    /// empty id = choose an executable), drained by the host sync.
    static SELECCIONES: RefCell<Vec<(isize, String, String)>> = const { RefCell::new(Vec::new()) };
    /// Apps shown in each native selector, by fallback hwnd.
    static FALLBACK_APPS: RefCell<HashMap<isize, Vec<(String, String)>>> =
        RefCell::new(HashMap::new());
}

unsafe extern "system" fn plugin_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_LBUTTONDOWN {
        CLICS.with(|clics| clics.borrow_mut().push(hwnd.0 as isize));
    }
    if msg == WM_COMMAND {
        match wparam.0 & 0xffff {
            1 => REINTENTOS.with(|r| r.borrow_mut().push(hwnd.0 as isize)),
            // ft.14 native selector: Elegir (3) / Elegir ejecutable (4).
            3 => {
                // SAFETY: reading our own listbox selection.
                let sel = unsafe {
                    SendMessageW(
                        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(hwnd), 2)
                            .unwrap_or_default(),
                        LB_GETCURSEL,
                        None,
                        None,
                    )
                };
                if sel.0 >= 0 {
                    let elegida = FALLBACK_APPS.with(|m| {
                        m.borrow()
                            .get(&(hwnd.0 as isize))
                            .and_then(|apps| apps.get(sel.0 as usize).cloned())
                    });
                    if let Some((id, nombre)) = elegida {
                        SELECCIONES.with(|s| {
                            s.borrow_mut().push((hwnd.0 as isize, id, nombre))
                        });
                    }
                }
            }
            4 => SELECCIONES.with(|s| {
                s.borrow_mut()
                    .push((hwnd.0 as isize, String::new(), String::new()))
            }),
            _ => {}
        }
    }
    if msg == WM_ACTIVATE {
        // Fork ft.10: focus/activation trail for the log, so a typing
        // or black-monitor report can be told from Tony's log alone.
        norbanner_shell::log::line(&format!(
            "plugin overlay {:#x}: {}",
            hwnd.0 as isize,
            if wparam.0 == 0 { "deactivated" } else { "activated (keyboard focus)" }
        ));
    }
    // SAFETY: plain default handling; the web view is a child window.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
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
    views: Vec<View>,
    /// Persistent WebView2 profiles for `tipo: "web"` pages, one per
    /// plugin id, kept alive as long as the host.
    contexts: HashMap<String, WebContext>,
    manifests: Vec<Manifest>,
    scanned: Option<Instant>,
    tema_json: String,
    /// Bridge requests from the pages: (plugin id, instance, JSON).
    inbox: Receiver<(String, String, String)>,
    outbox: Sender<(String, String, String)>,
    /// Installed-apps list for the `tipo: "app"` selector, cached.
    apps_cache: Option<Vec<serde_json::Value>>,
    /// Selector icons by app id (PNG data URIs), cached.
    iconos_cache: HashMap<String, String>,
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
            views: Vec::new(),
            contexts: HashMap::new(),
            manifests: Vec::new(),
            scanned: None,
            tema_json: String::new(),
            inbox,
            outbox,
            apps_cache: None,
            iconos_cache: HashMap::new(),
        }
    }

    /// Installed plugins, rescanned every couple of seconds so dropping a
    /// folder in makes it appear without restarting.
    pub fn manifests(&mut self) -> &[Manifest] {
        if self
            .scanned
            .is_none_or(|at| at.elapsed() > Duration::from_secs(2))
        {
            sync_incluidos();
            self.manifests = scan();
            self.scanned = Some(Instant::now());
        }
        &self.manifests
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

    /// App windows already claimed by a card, so two cards never
    /// fight over the same window.
    fn reclamadas(&self) -> HashSet<isize> {
        self.views
            .iter()
            .filter_map(|v| v.app.as_ref().and_then(|a| a.hwnd_isize()))
            .collect()
    }

    pub fn sync(&mut self, desired: &[Desired], tema_json: &str) {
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
                avisar_app(view);
            }
        }
        // ft.13: native fallback button -> reload the card page.
        let reintentos: Vec<isize> = REINTENTOS.with(|r| r.borrow_mut().drain(..).collect());
        for hwnd in reintentos {
            if let Some(view) = self
                .views
                .iter_mut()
                .find(|v| v.fallback.is_some_and(|f| f.0 as isize == hwnd))
            {
                norbanner_shell::log::line(&format!(
                    "plugin {}: reintento del selector desde el respaldo nativo",
                    view.plugin
                ));
                if let Some(fallback) = view.fallback.take() {
                    // SAFETY: our own window.
                    unsafe {
                        let _ = DestroyWindow(fallback);
                    }
                }
                view.pintado = false;
                view.reintentado = false;
                view.creado = Instant::now();
                let _ = view.webview.evaluate_script("location.reload()");
                place(view);
            }
        }
        // ft.14: native-selector choices.
        let selecciones: Vec<(isize, String, String)> =
            SELECCIONES.with(|s| s.borrow_mut().drain(..).collect());
        for (hwnd, app_id, nombre) in selecciones {
            let reclamadas = self.reclamadas();
            let Some(view) = self
                .views
                .iter_mut()
                .find(|v| v.fallback.is_some_and(|f| f.0 as isize == hwnd))
            else {
                continue;
            };
            if let Some(fallback) = view.fallback.take() {
                // SAFETY: our own window.
                unsafe {
                    let _ = DestroyWindow(fallback);
                }
            }
            let overlay = view.hwnd;
            let elegida = if app_id.is_empty() {
                crate::plugin_app::elegir_ejecutable(overlay)
                    .map(|ruta| (ruta.clone(), ruta))
            } else {
                Some((app_id, nombre))
            };
            if let Some((id, nombre)) = elegida {
                norbanner_shell::log::line(&format!(
                    "app widget: elegida desde selector nativo: {nombre}"
                ));
                if let Some(app) = &mut view.app {
                    app.elegir(overlay, &id, &nombre, &reclamadas);
                }
                guardar_app(view);
            }
            // The HTML may still be blank; give it a fresh watchdog
            // window so the native selector returns if it never paints.
            view.pintado = false;
            view.reintentado = false;
            view.creado = Instant::now();
            place(view);
            avisar_app(view);
        }
        // ft.13/14 paint watchdog for app cards: no `_pintado` ping
        // (real first frames, NOT mere load-finished) in 2.5 s ->
        // reload once; still nothing at 5 s -> native selector.
        // A silent empty card (Tony, ft.11-ft.13) must be impossible.
        for view in &mut self.views {
            if view.app.is_none() || !view.visible || view.pintado {
                continue;
            }
            let edad = view.creado.elapsed();
            if edad > Duration::from_millis(2500) && !view.reintentado {
                view.reintentado = true;
                norbanner_shell::log::line(&format!(
                    "plugin {}: sin confirmacion de pintado en 2.5s; recargando la tarjeta",
                    view.plugin
                ));
                let _ = view.webview.evaluate_script("location.reload()");
            } else if edad > Duration::from_secs(5) && view.fallback.is_none() {
                norbanner_shell::log::line(&format!(
                    "plugin {}: sin confirmacion de pintado en 5s; mostrando selector nativo",
                    view.plugin
                ));
                if self.apps_cache.is_none() {
                    self.apps_cache = Some(crate::plugin_app::listar_apps());
                }
                let apps: Vec<(String, String)> = self
                    .apps_cache
                    .as_ref()
                    .map(|lista| {
                        lista
                            .iter()
                            .filter_map(|a| {
                                Some((
                                    a["id"].as_str()?.to_string(),
                                    a["nombre"].as_str()?.to_string(),
                                ))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                view.fallback = crear_fallback(view.rect, &apps);
                place(view);
            }
        }
        let manifests = self.manifests().to_vec();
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
                        && manifests
                            .iter()
                            .find(|m| m.id == want.plugin)
                            .is_some_and(|m| m.stamp == v.manifest.stamp)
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
        for want in desired {
            let Some(manifest) = manifests.iter().find(|m| m.id == want.plugin) else {
                continue;
            };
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
                None => match self.create(manifest, want, tema_json) {
                    Some(view) => {
                        self.views.push(view);
                        claimed.push(true);
                        self.views.len() - 1
                    }
                    None => continue,
                },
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
            if want.visible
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
                // ft.14: in edit mode the overlay is click-through
                // (transparent + noactivate) so native drag/resize/
                // selection get every click while the content stays
                // visible; leaving edit mode restores real input.
                // SAFETY: our own window.
                unsafe {
                    let ex = GetWindowLongPtrW(view.hwnd, GWL_EXSTYLE);
                    let bits = (WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) as isize;
                    let nuevo = if want.editando { ex | bits } else { ex & !bits };
                    if nuevo != ex {
                        SetWindowLongPtrW(view.hwnd, GWL_EXSTYLE, nuevo);
                    }
                }
                norbanner_shell::log::line(&format!(
                    "plugin {}: {}",
                    view.plugin,
                    if want.editando {
                        "editando escritorio; overlay visible sin clics"
                    } else {
                        "fuera de edicion; overlay interactivo"
                    }
                ));
                place(view);
            }
            if view.visible != want.visible {
                view.visible = want.visible;
                // SAFETY: our own window.
                unsafe {
                    let _ = ShowWindow(
                        view.hwnd,
                        if want.visible {
                            SW_SHOWNOACTIVATE
                        } else {
                            SW_HIDE
                        },
                    );
                }
                // Embedded app / thumbnail follow the card.
                place(view);
            }
            if view.visible {
                sink_above_desk(view);
            }
        }
        if tema_json != self.tema_json {
            self.tema_json = tema_json.to_string();
            let script = format!(
                "window.NorbannerFt && (window.NorbannerFt.tema = {tema_json}, \
                 window.dispatchEvent(new CustomEvent('norbannerft-tema', {{detail: {tema_json}}})));"
            );
            for view in &self.views {
                let _ = view.webview.evaluate_script(&script);
            }
        }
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
                w!("Norbanner ft TonyMorony plugin"),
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
        let html = html_incluido(manifest)
            .or_else(|| fs::read_to_string(manifest.dir.join(&manifest.entrada)).ok())
            .unwrap_or_else(|| {
            format!(
                "<body style='font-family:sans-serif;color:#fff;background:rgba(20,24,32,.85);\
                 padding:16px'>Plugin <b>{}</b>: no se encontró {}</body>",
                manifest.nombre, manifest.entrada
            )
        });
        let instancia = instancia_segura(&want.instancia);
        let config = manifest.cargar_config(&instancia);
        let bridge = bridge_script(tema_json, &config, &instancia);
        let sender = self.outbox.clone();
        let plugin = manifest.id.clone();
        let instancia_ipc = instancia.clone();
        let sender_carga = self.outbox.clone();
        let plugin_carga = manifest.id.clone();
        let instancia_carga = instancia.clone();
        // ft.14: a tipo "app" card's HTML is its whole face (bar +
        // selector), and on Tony's PC it never painted while the
        // tipo "web" page did. The real route differences were:
        // page = own WebContext profile + build_as_child + opaque;
        // HTML = default context + build + transparent. App cards
        // now take the page's route; html/web bars keep theirs.
        let es_app = manifest.es_app();
        let builder = if es_app {
            let profile = norbanner_config::data_dir()
                .join("webview")
                .join(&manifest.id);
            let _ = fs::create_dir_all(&profile);
            let context = self
                .contexts
                .entry(manifest.id.clone())
                .or_insert_with(|| WebContext::new(Some(profile)));
            WebViewBuilder::new_with_web_context(context)
        } else {
            WebViewBuilder::new()
        };
        let webview = builder
            .with_transparent(!es_app)
            .with_html(html)
            .with_on_page_load_handler(move |event, _url| {
                if matches!(event, PageLoadEvent::Finished) {
                    let message = serde_json::json!({
                        "id": 0, "metodo": "_cargaTerminada", "args": {},
                    })
                    .to_string();
                    let _ = sender_carga.send((
                        plugin_carga.clone(),
                        instancia_carga.clone(),
                        message,
                    ));
                }
            })
            .with_initialization_script(&bridge)
            .with_ipc_handler(move |request: wry::http::Request<String>| {
                let _ = sender.send((
                    plugin.clone(),
                    instancia_ipc.clone(),
                    request.body().clone(),
                ));
            })
            .build_as_child(&HwndHandle(hwnd));
        let webview = match webview {
            Ok(webview) => webview,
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
        };
        // `tipo: "web"`: a second WebView2 under the control bar loads
        // the page as a top-level navigation (no iframe, so muse.ai
        // and friends load), with a persistent profile so logins stick.
        let (mut url, mut zoom, mut barra_visible) = (String::new(), 100.0, true);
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
            let profile = norbanner_config::data_dir()
                .join("webview")
                .join(&manifest.id);
            let _ = fs::create_dir_all(&profile);
            let context = self
                .contexts
                .entry(manifest.id.clone())
                .or_insert_with(|| WebContext::new(Some(profile)));
            let sender = self.outbox.clone();
            let plugin = manifest.id.clone();
            let instancia_pagina = instancia.clone();
            let built = WebViewBuilder::new_with_web_context(context)
                .with_url(&url)
                .with_hotkeys_zoom(true)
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
        // `tipo: "app"` (ft.11): the HTML is bar + selector panel; the
        // app window itself is embedded/thumbnailed by plugin_app.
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
            editando: false,
            scale: want.scale,
            radio: want.radio,
            url,
            zoom,
            barra_visible,
            barra_expandida: false,
            app,
            creado: Instant::now(),
            pintado: false,
            reintentado: false,
            fallback: None,
        };
        if view.app.is_some() {
            norbanner_shell::log::line(&format!(
                "app widget: tarjeta creada (instancia {}, panel {}, app {:?})",
                view.instancia,
                view.app.as_ref().is_some_and(|a| a.panel),
                view.app.as_ref().map(|a| a.app_id.as_str()).unwrap_or_default()
            ));
            let reclamadas = self.reclamadas();
            if let Some(app) = &mut view.app {
                if !app.app_id.is_empty() {
                    app.abrir(hwnd, &reclamadas);
                }
            }
        }
        place(&mut view);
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
            // ft.13 internal: page load finished / first frames
            // painted. Either confirms the overlay is alive; the
            // native fallback (if shown) goes away.
            // ft.14: load-finished is NOT paint confirmation — a page
            // can finish loading and stay blank (Tony's app card),
            // which made ft.13's watchdog believe all was well and
            // never show the native fallback. Only the page's own
            // first-frames ping counts.
            if metodo == "_cargaTerminada" {
                norbanner_shell::log::line(&format!(
                    "plugin {}: carga terminada (sin confirmar pintado)",
                    plugin
                ));
                continue;
            }
            if metodo == "_pintado" {
                let view = &mut self.views[index];
                if !view.pintado {
                    view.pintado = true;
                    norbanner_shell::log::line(&format!(
                        "plugin {}: pintado confirmado ({})",
                        view.plugin, metodo
                    ));
                }
                if let Some(fallback) = view.fallback.take() {
                    // SAFETY: our own window.
                    unsafe {
                        let _ = DestroyWindow(fallback);
                    }
                }
                continue;
            }
            // Internal: the page finished loading somewhere; remember
            // the real URL and tell the control bar.
            if metodo == "_vistaWebUrl" {
                let view = &mut self.views[index];
                if let Some(url) = args["url"].as_str().filter(|u| es_http(u)) {
                    if view.url != url {
                        view.url = url.to_string();
                        guardar_vista_web(view);
                    }
                    avisar_vista_web(view);
                }
                continue;
            }
            let result = if metodo == "vistaWeb" {
                vista_web(&mut self.views[index], &args)
            } else if metodo == "appWidget" {
                // Selector data is host-cached; the rest drives the card.
                match args["accion"].as_str().unwrap_or_default() {
                    "listar" => {
                        if args["refrescar"].as_bool().unwrap_or(false)
                            || self.apps_cache.is_none()
                        {
                            self.apps_cache = Some(crate::plugin_app::listar_apps());
                            norbanner_shell::log::line(&format!(
                                "app widget: selector con {} aplicaciones",
                                self.apps_cache.as_ref().map_or(0, Vec::len)
                            ));
                        }
                        Ok(serde_json::json!({
                            "apps": self.apps_cache.clone().unwrap_or_default(),
                        }))
                    }
                    "icono" => {
                        let app_id = args["app"].as_str().unwrap_or_default().to_string();
                        if !self.iconos_cache.contains_key(&app_id) {
                            if let Some(uri) = crate::plugin_app::icono_data_uri(&app_id) {
                                self.iconos_cache.insert(app_id.clone(), uri);
                            }
                        }
                        Ok(serde_json::json!({
                            "icono": self.iconos_cache.get(&app_id).cloned().unwrap_or_default(),
                        }))
                    }
                    _ => {
                        let reclamadas = self.reclamadas();
                        app_widget(&mut self.views[index], &args, &reclamadas)
                    }
                }
            } else {
                let manifest = self.views[index].manifest.clone();
                handle(&manifest, &instancia, &metodo, &args)
            };
            let (ok, value) = match result {
                Ok(value) => (true, value),
                Err(error) => (false, serde_json::Value::String(error)),
            };
            let script = format!(
                "window.__norbannerFtResponder && window.__norbannerFtResponder({id}, {ok}, {});",
                serde_json::to_string(&value).unwrap_or_else(|_| "null".into())
            );
            let _ = self.views[index].webview.evaluate_script(&script);
        }
    }
}

fn es_http(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Current `tipo: "web"` state, as the control bar sees it.
fn estado_vista_web(view: &View) -> serde_json::Value {
    serde_json::json!({
        "url": view.url,
        "zoom": view.zoom,
        "barraVisible": view.barra_visible,
    })
}

/// Persists url/zoom/barraVisible into this instance's config,
/// keeping whatever else the instance saved there.
fn guardar_vista_web(view: &View) {
    let mut config = view.manifest.cargar_config(&view.instancia);
    if !config.is_object() {
        config = serde_json::json!({});
    }
    config["url"] = serde_json::json!(view.url);
    config["zoom"] = serde_json::json!(view.zoom);
    config["barraVisible"] = serde_json::json!(view.barra_visible);
    let _ = view.manifest.guardar_config(&view.instancia, &config);
}

/// Pushes the web-view state into the control bar's HTML.
fn avisar_vista_web(view: &View) {
    let script = format!(
        "window.dispatchEvent(new CustomEvent('norbannerft-vistaweb', {{detail: {}}}));",
        estado_vista_web(view)
    );
    let _ = view.webview.evaluate_script(&script);
}

/// `NorbannerFt.vistaWeb({accion, ...})`: drives the native page view
/// of a `tipo: "web"` plugin from its control bar.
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
        // Pin/unpin the bar (persisted); unpinned it collapses to the
        // hover strip and the page takes the whole card.
        "barra" => {
            view.barra_visible = args["visible"].as_bool().unwrap_or(true);
            view.barra_expandida = false;
            guardar_vista_web(view);
            place(view);
        }
        // Hovering the strip expands the bar for a moment (not saved).
        "barraTemporal" => {
            view.barra_expandida = args["expandida"].as_bool().unwrap_or(false);
            place(view);
        }
        otra => return Err(format!("acción vistaWeb desconocida: {otra}")),
    }
    Ok(estado_vista_web(view))
}

/// Fork ft.10: an unowned overlay rises when clicked (that is what
/// gives the WebView2 keyboard focus), so once it is no longer the
/// foreground window, sink it back to just in front of its desktop
/// layer — behind applications, like a desktop widget. While it IS
/// the foreground (Tony typing in the page or the URL bar) it stays
/// where activation put it. Cheap check first: already sitting
/// directly in front of the layer means nothing to do.
fn sink_above_desk(view: &View) {
    // SAFETY: read-only queries plus z-order of our own window.
    unsafe {
        if GetForegroundWindow() == view.hwnd {
            return;
        }
        if GetWindow(view.hwnd, GW_HWNDNEXT).ok() == Some(view.owner) {
            return;
        }
        // Insert below whatever currently sits in front of the layer,
        // which lands the overlay directly in front of the layer. A
        // topmost neighbour (or none) means the top of the normal band.
        let above = GetWindow(view.owner, GW_HWNDPREV).ok().filter(|w| {
            *w != view.hwnd
                && GetWindowLongPtrW(*w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0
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

fn place(view: &mut View) {
    let (x, y, w, h) = view.rect;
    if let Some(fallback) = view.fallback {
        // SAFETY: our own window, above the overlay.
        unsafe {
            let _ = SetWindowPos(
                fallback,
                Some(HWND_TOP),
                x,
                y,
                w.max(1),
                h.max(1),
                SWP_NOACTIVATE,
            );
            let _ = ShowWindow(fallback, if view.visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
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
        // ft.12: clip the overlay to the native card's rounded shape.
        // The overlay sits inset 2 logical px on the sides/bottom and
        // below the GRIP strip, so the card's rounded rect, translated
        // into overlay coordinates, is exactly the visible shape: the
        // square WebView2 corners (web page, HTML, embedded app) no
        // longer stick out past the card's corners. The region moves
        // and resizes with the card because place() runs on every
        // rect/scale/radius change; clicks and keyboard are unaffected
        // inside the shape, and the grip strip stays native above.
        if view.radio > 0 {
            let inset = (2.0 * view.scale).round() as i32;
            let grip = (GRIP * view.scale).round() as i32;
            let region = CreateRoundRectRgn(
                -inset,
                -grip,
                w.max(1) + 2 * inset + 1,
                h.max(1) + inset + 1,
                view.radio * 2,
                view.radio * 2,
            );
            if !region.is_invalid()
                && SetWindowRgn(view.hwnd, Some(region), true) == 0
            {
                // The system owns the region only on success.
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
        // Bar (or full-card selector panel) on top, app below it.
        let (panel, barra_visible, barra_expandida) = view
            .app
            .as_ref()
            .map(|a| (a.panel, a.barra_visible, a.barra_expandida))
            .unwrap_or_default();
        if panel {
            let _ = view.webview.set_bounds(bounds(0, h));
            if let Some(app) = &mut view.app {
                app.colocar((0, 0, w, h), false);
            }
        } else {
            let logical = if barra_visible || barra_expandida {
                BARRA
            } else {
                BARRA_OCULTA
            };
            let barra = ((logical * view.scale).round() as i32).clamp(1, h.max(1));
            let _ = view.webview.set_bounds(bounds(0, barra));
            let visible = view.visible && !view.editando;
            if let Some(app) = &mut view.app {
                app.colocar((0, barra, w, h - barra), visible);
            }
        }
        return;
    }
    match &view.page {
        None => {
            let _ = view.webview.set_bounds(bounds(0, h));
        }
        Some(page) => {
            let logical = if view.barra_visible || view.barra_expandida {
                BARRA
            } else {
                BARRA_OCULTA
            };
            let barra = ((logical * view.scale).round() as i32).clamp(1, h.max(1));
            let _ = view.webview.set_bounds(bounds(0, barra));
            let _ = page.set_bounds(bounds(barra, h - barra));
        }
    }
}

/// Persists the app card's choice/mode/zoom/bar per instance.
fn guardar_app(view: &View) {
    let Some(app) = &view.app else { return };
    let mut config = view.manifest.cargar_config(&view.instancia);
    if !config.is_object() {
        config = serde_json::json!({});
    }
    config["app"] = serde_json::json!(app.app_id);
    config["appNombre"] = serde_json::json!(app.nombre);
    config["modo"] = serde_json::json!(app.modo.as_str());
    config["zoom"] = serde_json::json!(app.zoom);
    config["barraVisible"] = serde_json::json!(app.barra_visible);
    let _ = view.manifest.guardar_config(&view.instancia, &config);
}

/// Pushes the app-card state into the bar's HTML.
fn avisar_app(view: &View) {
    let Some(app) = &view.app else { return };
    let script = format!(
        "window.dispatchEvent(new CustomEvent('norbannerft-app', {{detail: {}}}));",
        app.estado_json()
    );
    let _ = view.webview.evaluate_script(&script);
}

/// `NorbannerFt.appWidget({accion, ...})`: drives a `tipo: "app"`
/// card from its bar/panel HTML.
fn app_widget(
    view: &mut View,
    args: &serde_json::Value,
    reclamadas: &HashSet<isize>,
) -> Result<serde_json::Value, String> {
    if !view.manifest.es_app() {
        return Err("este plugin no es de tipo app".into());
    }
    if !view.manifest.has("incrustar-app") {
        return Err(
            "el plugin no declara el permiso incrustar-app (agrégalo a \"permisos\" en su manifest)"
                .into(),
        );
    }
    let overlay = view.hwnd;
    let accion = args["accion"].as_str().unwrap_or_default();
    // Actions that need the whole view (place/guardar) after touching
    // the app state; keep the borrow of view.app short.
    match accion {
        "estado" => {}
        "elegir" => {
            let app_id = args["app"].as_str().unwrap_or_default().to_string();
            let nombre = args["nombre"].as_str().unwrap_or_default().to_string();
            if app_id.is_empty() {
                return Err("elige una aplicación".into());
            }
            if let Some(app) = &mut view.app {
                app.elegir(overlay, &app_id, &nombre, reclamadas);
            }
            guardar_app(view);
            place(view);
        }
        "elegirExe" => {
            let Some(ruta) = crate::plugin_app::elegir_ejecutable(overlay) else {
                // Cancelled picker: state unchanged.
                return Ok(view
                    .app
                    .as_ref()
                    .map(|a| a.estado_json())
                    .unwrap_or_default());
            };
            let nombre = std::path::Path::new(&ruta)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| ruta.clone());
            if let Some(app) = &mut view.app {
                app.elegir(overlay, &ruta, &nombre, reclamadas);
            }
            guardar_app(view);
            place(view);
        }
        "modo" => {
            let modo = crate::plugin_app::Modo::parse(args["modo"].as_str().unwrap_or("auto"));
            if let Some(app) = &mut view.app {
                app.modo = modo;
                app.aplicar_modo(overlay);
            }
            guardar_app(view);
            place(view);
        }
        "zoom" => {
            let zoom = args["zoom"].as_f64().unwrap_or(100.0).clamp(50.0, 200.0);
            if let Some(app) = &mut view.app {
                app.zoom = zoom;
                norbanner_shell::log::line(&format!(
                    "app widget: zoom de {} a {}%",
                    app.nombre, zoom as i64
                ));
            }
            guardar_app(view);
            place(view);
        }
        "barra" => {
            if let Some(app) = &mut view.app {
                app.barra_visible = args["visible"].as_bool().unwrap_or(true);
                app.barra_expandida = false;
            }
            guardar_app(view);
            place(view);
        }
        "barraTemporal" => {
            if let Some(app) = &mut view.app {
                app.barra_expandida = args["expandida"].as_bool().unwrap_or(false);
            }
            place(view);
        }
        "panel" => {
            if let Some(app) = &mut view.app {
                app.panel = args["abierto"].as_bool().unwrap_or(false);
            }
            place(view);
        }
        "abrirNormal" => {
            if let Some(app) = &mut view.app {
                app.a_normal();
                app.panel = true;
            }
            place(view);
        }
        "volver" => {
            if let Some(app) = &mut view.app {
                app.panel = false;
                app.aplicar_modo(overlay);
            }
            place(view);
        }
        "reabrir" => {
            if let Some(app) = &mut view.app {
                app.panel = false;
                app.abrir(overlay, reclamadas);
            }
            place(view);
        }
        "cerrarApp" => {
            if let Some(app) = &mut view.app {
                app.cerrar_app();
            }
        }
        "traerFrente" => {
            if let Some(app) = &view.app {
                app.traer_frente();
            }
        }
        otra => return Err(format!("acción appWidget desconocida: {otra}")),
    }
    Ok(view
        .app
        .as_ref()
        .map(|a| a.estado_json())
        .unwrap_or_default())
}

/// ft.13/14 native safety net, now a real selector: a plain Win32
/// window over the card listing installed apps (Elegir / Elegir un
/// ejecutable / Reintentar selector), shown when an app card's
/// WebView never confirms it painted. Deliberately dependency-free
/// so it cannot fail the way the overlay did; choices queue through
/// `SELECCIONES`, retry through `REINTENTOS`.
fn crear_fallback(rect: (i32, i32, i32, i32), apps: &[(String, String)]) -> Option<HWND> {
    register_class();
    let (x, y, w, h) = rect;
    // SAFETY: unowned popup like the overlay; destroyed with the view
    // or when the page finally paints.
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CLASS,
            w!("Norbanner ft TonyMorony plugin"),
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
        .ok()?;
        let texto = windows::core::HSTRING::from(
            "Elige una aplicación para esta tarjeta (selector nativo: el panel web no confirmó que pintó).",
        );
        let _ = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            PCWSTR(texto.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            16,
            12,
            (w - 32).max(1),
            36,
            Some(hwnd),
            None,
            Some(instance.into()),
            None,
        );
        let lista = CreateWindowExW(
            Default::default(),
            w!("LISTBOX"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WS_VSCROLL,
            16,
            52,
            (w - 32).max(1),
            (h - 160).max(60),
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(2 as _)),
            Some(instance.into()),
            None,
        )
        .ok()?;
        for (_, nombre) in apps {
            let nombre = windows::core::HSTRING::from(nombre.as_str());
            let _ = SendMessageW(
                lista,
                LB_ADDSTRING,
                None,
                Some(LPARAM(nombre.as_ptr() as isize)),
            );
        }
        FALLBACK_APPS.with(|m| {
            m.borrow_mut().insert(hwnd.0 as isize, apps.to_vec());
        });
        let by = (h - 96).max(120);
        for (id, etiqueta, bx, bw) in [
            (3isize, "Elegir", 16, 110),
            (4, "Elegir un ejecutable…", 134, 190),
            (1, "Reintentar selector", 16, 190),
        ] {
            let y = if id == 1 { by + 44 } else { by };
            let _ = CreateWindowExW(
                Default::default(),
                w!("BUTTON"),
                PCWSTR(windows::core::HSTRING::from(etiqueta).as_ptr()),
                WS_CHILD | WS_VISIBLE,
                bx,
                y,
                bw,
                36,
                Some(hwnd),
                Some(windows::Win32::UI::WindowsAndMessaging::HMENU(id as _)),
                Some(instance.into()),
                None,
            );
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        Some(hwnd)
    }
}

fn destroy(mut view: View) {
    // Fork ft.11: an embedded app is restored to the desktop first —
    // destroying the overlay would otherwise destroy its window.
    // Closing the card never kills the app.
    if let Some(app) = &mut view.app {
        app.soltar(view.hwnd);
    }
    // SAFETY: our own window; the web views (children) go with it. Drop
    // them first so WebView2 releases its controllers cleanly.
    let hwnd = view.hwnd;
    if let Some(fallback) = view.fallback.take() {
        // SAFETY: our own window.
        unsafe {
            let _ = DestroyWindow(fallback);
        }
    }
    drop(view.page);
    drop(view.webview);
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}

/// The `window.NorbannerFt` bridge injected before the plugin's scripts.
fn bridge_script(tema_json: &str, config: &serde_json::Value, instancia: &str) -> String {
    let instancia = serde_json::to_string(instancia).unwrap_or_else(|_| "\"principal\"".into());
    format!(
        r#"
window.NorbannerFt = (() => {{
  let seq = 0;
  const pending = new Map();
  const temaCbs = [];
  window.__norbannerFtResponder = (id, ok, value) => {{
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
  window.addEventListener('norbannerft-tema', (e) => {{
    api.tema = e.detail;
    for (const cb of temaCbs) {{ try {{ cb(e.detail); }} catch (_) {{}} }}
  }});
  const api = {{
    tema: {tema_json},
    instancia: {instancia},
    config: {config},
    guardarConfig: (obj) => {{ api.config = obj; return call('guardarConfig', {{config: obj}}); }},
    avisarPintado: () => call('_pintado', {{}}),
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
      'norbannerft-vistaweb', (e) => {{ try {{ cb(e.detail); }} catch (_) {{}} }}),
    // Solo plugins tipo "app": maneja la aplicación incrustada.
    // appWidget({{accion:'listar'}}) / {{accion:'icono',app}}
    // / {{accion:'elegir',app,nombre}} / {{accion:'elegirExe'}}
    // / {{accion:'modo',modo}} / {{accion:'zoom',zoom}}
    // / {{accion:'barra',visible}} / {{accion:'panel',abierto}}
    // / {{accion:'abrirNormal'}} / {{accion:'volver'}}
    // / {{accion:'reabrir'}} / {{accion:'cerrarApp'}} / {{accion:'estado'}}
    appWidget: (obj) => call('appWidget', obj || {{}}),
    alCambiarApp: (cb) => window.addEventListener(
      'norbannerft-app', (e) => {{ try {{ cb(e.detail); }} catch (_) {{}} }}),
  }};
  return api;
}})();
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
    fn allowed_prefixes() {
        let manifest = Manifest {
            dir: PathBuf::from(r"C:\Plugins\demo"),
            rutas_permitidas: vec![r"C:\Datos\AgrupacionIA".into()],
            ..Manifest::default()
        };
        assert!(allowed(
            &manifest,
            Path::new(r"C:\Datos\AgrupacionIA\sitios.json")
        ));
        assert!(allowed(&manifest, Path::new(r"C:\Plugins\demo\config.json")));
        assert!(!allowed(
            &manifest,
            Path::new(r"C:\Datos\AgrupacionIA\..\secreto.txt")
        ));
        assert!(!allowed(&manifest, Path::new(r"C:\Windows\win.ini")));
    }
}
