//! Fork ft.11: `tipo: "app"` plugins — an installed application living
//! in a desktop card, with zoom, in two modes.
//!
//! * **Interactiva** (the main mode): the app's real window is
//!   reparented into the plugin overlay card (frame stripped, clipped
//!   to the card), so clicks and keyboard go to the app itself. Zoom
//!   resizes the app window inside the card (50–200 % of the card's
//!   content area, centred): Windows gives no transform for a foreign
//!   child window, so the app reflows at that size instead of being
//!   bitmap-scaled — honest size zoom, like resizing its window.
//! * **Vista viva** (the fallback): a DWM thumbnail of the app window
//!   in the card, scaled exactly by the zoom; clicking it brings the
//!   real app to the front. Apps that resist embedding — Store/UWP
//!   (`ApplicationFrameWindow`), elevated/admin processes, windows
//!   that vanish or recreate themselves, a failed `SetParent` — fall
//!   back here automatically and the bar says so; the card never sits
//!   black or dead.
//!
//! Life cycle: closing the card or the shell *restores* the app window
//! to the desktop (original style and rectangle); it never kills the
//! app. Only the explicit "Cerrar la app" button in the panel closes
//! it. If the app closes on its own, the card shows "app cerrada" with
//! a reopen button.

use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, RECT},
        Graphics::Dwm::{
            DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION,
            DWM_TNP_RECTSOURCE, DWM_TNP_VISIBLE, DwmQueryThumbnailSourceSize,
            DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
        },
        System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetParent,
            GetWindowLongPtrW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
            IsWindow, IsWindowVisible, PostMessageW, SW_HIDE, SW_RESTORE, SW_SHOW, SWP_FRAMECHANGED,
            SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetParent, SetWindowLongPtrW,
            SetWindowPos, ShowWindow, WM_CLOSE, WS_CAPTION, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_APPWINDOW,
            WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
        },
    },
    core::{BOOL, PCWSTR, PWSTR},
};

/// How long to wait for a launched app's window before giving up.
const ESPERA_VENTANA: Duration = Duration::from_secs(20);
/// Poll cadence while waiting / checking the app is still alive.
const SONDEO: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modo {
    /// Interactiva if possible, vista viva when the app resists.
    Auto,
    Interactiva,
    Vista,
}

impl Modo {
    pub fn parse(text: &str) -> Self {
        match text {
            "interactiva" => Self::Interactiva,
            "vista" => Self::Vista,
            _ => Self::Auto,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Interactiva => "interactiva",
            Self::Vista => "vista",
        }
    }
}

/// State of one `tipo: "app"` card. Owned by the plugin host's view;
/// the Win32 handles here are the *app's* window, never ours to close
/// except on Tony's explicit request.
pub struct AppWidget {
    /// `shell:AppsFolder\<aumid>` or a path (.exe/.lnk), per instance.
    pub app_id: String,
    pub nombre: String,
    pub modo: Modo,
    /// "interactiva" | "vista" | "normal" | "" (nothing yet).
    pub modo_efectivo: String,
    pub zoom: f64,
    pub barra_visible: bool,
    pub barra_expandida: bool,
    /// Selector panel open: the HTML takes the whole card.
    pub panel: bool,
    /// sin-app | abriendo | lista | cerrada | normal | error
    pub estado: String,
    pub mensaje: String,
    hwnd: Option<HWND>,
    pid: u32,
    incrustada: bool,
    orig_style: isize,
    orig_exstyle: isize,
    orig_rect: RECT,
    thumbnail: Option<isize>,
    esperando_desde: Option<Instant>,
    /// Top-level windows that existed before launching, so the new one
    /// can be told apart when the pid is unknown (AppsFolder/lnk).
    antes: HashSet<isize>,
    ultimo_sondeo: Option<Instant>,
}

impl AppWidget {
    pub fn new(config: &serde_json::Value) -> Self {
        Self {
            app_id: config["app"].as_str().unwrap_or_default().to_string(),
            nombre: config["appNombre"].as_str().unwrap_or_default().to_string(),
            modo: Modo::parse(config["modo"].as_str().unwrap_or("auto")),
            modo_efectivo: String::new(),
            zoom: config["zoom"].as_f64().unwrap_or(100.0).clamp(50.0, 200.0),
            barra_visible: config["barraVisible"].as_bool().unwrap_or(true),
            barra_expandida: false,
            panel: false,
            estado: "sin-app".into(),
            mensaje: String::new(),
            hwnd: None,
            pid: 0,
            incrustada: false,
            orig_style: 0,
            orig_exstyle: 0,
            orig_rect: RECT::default(),
            thumbnail: None,
            esperando_desde: None,
            antes: HashSet::new(),
            ultimo_sondeo: None,
        }
    }

    pub fn hwnd_isize(&self) -> Option<isize> {
        self.hwnd.map(|h| h.0 as isize)
    }

    pub fn estado_json(&self) -> serde_json::Value {
        serde_json::json!({
            "app": self.app_id,
            "appNombre": self.nombre,
            "modo": self.modo.as_str(),
            "modoEfectivo": self.modo_efectivo,
            "zoom": self.zoom,
            "barraVisible": self.barra_visible,
            "panel": self.panel,
            "estado": self.estado,
            "mensaje": self.mensaje,
        })
    }

    /// Chooses (or changes) the app: restores any embedded window of
    /// the previous app first — never kills it — then launches/adopts.
    pub fn elegir(&mut self, overlay: HWND, app_id: &str, nombre: &str, reclamadas: &HashSet<isize>) {
        self.soltar(overlay);
        self.app_id = app_id.to_string();
        self.nombre = nombre.to_string();
        self.panel = false;
        self.abrir(overlay, reclamadas);
    }

    /// Launches the chosen app, or adopts its window if already open.
    pub fn abrir(&mut self, overlay: HWND, reclamadas: &HashSet<isize>) {
        if self.app_id.is_empty() {
            self.estado = "sin-app".into();
            self.panel = true;
            return;
        }
        // Adopt an already-open window of this app when we can tell.
        if let Some(hwnd) = buscar_ventana(&self.app_id, &self.nombre, reclamadas, None) {
            self.adoptar(overlay, hwnd);
            return;
        }
        self.antes = ventanas_superiores();
        norbanner_shell::log::line(&format!(
            "app widget: lanzando {} ({})",
            self.nombre, self.app_id
        ));
        match norbanner_shell::launcher::open(&self.app_id) {
            Ok(()) => {
                self.estado = "abriendo".into();
                self.mensaje = String::new();
                self.esperando_desde = Some(Instant::now());
                self.ultimo_sondeo = None;
            }
            Err(error) => {
                self.estado = "error".into();
                self.mensaje = format!("No se pudo abrir: {error}");
                norbanner_shell::log::line(&format!(
                    "app widget: fallo al lanzar {}: {error}",
                    self.nombre
                ));
            }
        }
    }

    /// Periodic check from the host sync: find the launched window,
    /// notice the app closing, re-embed a recreated window.
    /// Returns true when the visible state changed (bar must update).
    pub fn sondear(&mut self, overlay: HWND, reclamadas: &HashSet<isize>) -> bool {
        if self
            .ultimo_sondeo
            .is_some_and(|at| at.elapsed() < SONDEO)
        {
            return false;
        }
        self.ultimo_sondeo = Some(Instant::now());
        match self.estado.as_str() {
            "abriendo" => {
                if let Some(hwnd) =
                    buscar_ventana(&self.app_id, &self.nombre, reclamadas, Some(&self.antes))
                {
                    self.esperando_desde = None;
                    self.adoptar(overlay, hwnd);
                    return true;
                }
                if self
                    .esperando_desde
                    .is_some_and(|at| at.elapsed() > ESPERA_VENTANA)
                {
                    self.esperando_desde = None;
                    self.estado = "cerrada".into();
                    self.mensaje =
                        "La app no mostró ventana (puede vivir en la bandeja).".into();
                    norbanner_shell::log::line(&format!(
                        "app widget: {} no mostró ventana tras lanzar",
                        self.nombre
                    ));
                    return true;
                }
                false
            }
            "lista" | "normal" => {
                let viva = self
                    .hwnd
                    .is_some_and(|h| unsafe { IsWindow(Some(h)).as_bool() });
                if viva {
                    // An embedded window whose parent is no longer the
                    // overlay was recreated by the app: fall back.
                    if self.incrustada
                        && self
                            .hwnd
                            .is_some_and(|h| unsafe { GetParent(h).ok() } != Some(overlay))
                    {
                        norbanner_shell::log::line(&format!(
                            "app widget: {} recreó su ventana; pasando a vista viva",
                            self.nombre
                        ));
                        self.incrustada = false;
                        self.modo_efectivo = "vista".into();
                        self.mensaje = "La app recreó su ventana: vista viva.".into();
                        return true;
                    }
                    return false;
                }
                self.hwnd = None;
                self.incrustada = false;
                self.quitar_thumbnail();
                self.modo_efectivo = String::new();
                self.estado = "cerrada".into();
                self.mensaje = "La app se cerró.".into();
                norbanner_shell::log::line(&format!(
                    "app widget: {} se cerró",
                    self.nombre
                ));
                true
            }
            _ => false,
        }
    }

    /// Takes a found window into the card in the chosen mode, falling
    /// back to vista viva when embedding is not possible.
    fn adoptar(&mut self, overlay: HWND, hwnd: HWND) {
        self.hwnd = Some(hwnd);
        self.pid = pid_de(hwnd);
        self.estado = "lista".into();
        self.mensaje = String::new();
        norbanner_shell::log::line(&format!(
            "app widget: ventana de {} encontrada (pid {}, clase {})",
            self.nombre,
            self.pid,
            clase_de(hwnd)
        ));
        self.aplicar_modo(overlay);
    }

    /// (Re)applies the chosen mode to the current window.
    pub fn aplicar_modo(&mut self, overlay: HWND) {
        let Some(hwnd) = self.hwnd else { return };
        if self.estado == "normal" {
            self.estado = "lista".into();
        }
        match self.modo {
            Modo::Vista => self.a_vista(overlay, hwnd, ""),
            Modo::Auto | Modo::Interactiva => {
                if let Some(motivo) = motivo_no_incrustar(hwnd, self.pid) {
                    norbanner_shell::log::line(&format!(
                        "app widget: {} no se incrusta ({motivo}); vista viva",
                        self.nombre
                    ));
                    self.a_vista(overlay, hwnd, motivo);
                } else if self.incrustar(overlay, hwnd) {
                    self.modo_efectivo = "interactiva".into();
                    self.mensaje = String::new();
                    norbanner_shell::log::line(&format!(
                        "app widget: {} incrustada interactiva, zoom {}%",
                        self.nombre, self.zoom as i64
                    ));
                } else {
                    norbanner_shell::log::line(&format!(
                        "app widget: SetParent falló con {}; vista viva",
                        self.nombre
                    ));
                    self.a_vista(overlay, hwnd, "Windows no dejó incrustarla");
                }
            }
        }
    }

    fn a_vista(&mut self, overlay: HWND, hwnd: HWND, motivo: &str) {
        if self.incrustada {
            self.desincrustar();
        }
        self.modo_efectivo = "vista".into();
        if !motivo.is_empty() {
            self.mensaje = format!("Vista viva: {motivo}.");
        } else if self.modo == Modo::Vista {
            self.mensaje = String::new();
        }
        if self.thumbnail.is_none() {
            // SAFETY: registering a DWM thumbnail of the app window
            // into our overlay; unregistered in quitar_thumbnail.
            let thumb = unsafe { DwmRegisterThumbnail(overlay, hwnd).unwrap_or(0) };
            let ok = thumb != 0;
            if ok {
                self.thumbnail = Some(thumb);
            } else {
                self.mensaje = "Ni incrustar ni vista viva: abre la app en ventana normal.".into();
                norbanner_shell::log::line(&format!(
                    "app widget: DwmRegisterThumbnail falló con {}",
                    self.nombre
                ));
            }
        }
    }

    fn quitar_thumbnail(&mut self) {
        if let Some(thumb) = self.thumbnail.take() {
            // SAFETY: a thumbnail we registered.
            unsafe {
                let _ = DwmUnregisterThumbnail(thumb);
            }
        }
    }

    /// Reparents the app window into the overlay, frame stripped.
    fn incrustar(&mut self, overlay: HWND, hwnd: HWND) -> bool {
        self.quitar_thumbnail();
        // SAFETY: style/parent surgery on the app window; the original
        // style and rectangle are saved for desincrustar/soltar.
        unsafe {
            let mut rect = RECT::default();
            let _ = GetWindowRect(hwnd, &raw mut rect);
            self.orig_rect = rect;
            self.orig_style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            self.orig_exstyle = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let style = (self.orig_style as u32
                & !(WS_POPUP.0
                    | WS_CAPTION.0
                    | WS_THICKFRAME.0
                    | WS_MINIMIZEBOX.0
                    | WS_MAXIMIZEBOX.0
                    | WS_SYSMENU.0))
                | WS_CHILD.0
                | WS_CLIPSIBLINGS.0;
            SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
            let exstyle = (self.orig_exstyle as u32 & !WS_EX_APPWINDOW.0) | WS_EX_TOOLWINDOW.0;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, exstyle as isize);
            if SetParent(hwnd, Some(overlay)).is_err() {
                // Put the style back; the window stays a normal window.
                SetWindowLongPtrW(hwnd, GWL_STYLE, self.orig_style);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, self.orig_exstyle);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOZORDER | SWP_FRAMECHANGED,
                );
                return false;
            }
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        self.incrustada = true;
        true
    }

    /// Restores the embedded window to the desktop, style and place.
    fn desincrustar(&mut self) {
        let Some(hwnd) = self.hwnd else { return };
        if !self.incrustada {
            return;
        }
        self.incrustada = false;
        // SAFETY: undoing incrustar with the saved style/rectangle.
        unsafe {
            if !IsWindow(Some(hwnd)).as_bool() {
                return;
            }
            let _ = SetParent(hwnd, None);
            SetWindowLongPtrW(hwnd, GWL_STYLE, self.orig_style);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, self.orig_exstyle);
            let (w, h) = (
                (self.orig_rect.right - self.orig_rect.left).max(320),
                (self.orig_rect.bottom - self.orig_rect.top).max(240),
            );
            let _ = SetWindowPos(
                hwnd,
                None,
                self.orig_rect.left,
                self.orig_rect.top,
                w,
                h,
                SWP_NOZORDER | SWP_FRAMECHANGED,
            );
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        norbanner_shell::log::line(&format!(
            "app widget: {} restaurada a ventana normal",
            self.nombre
        ));
    }

    /// "Abrir en ventana normal": un-embed, keep the card as a stub
    /// with a way back; the app keeps running untouched.
    pub fn a_normal(&mut self) {
        self.quitar_thumbnail();
        self.desincrustar();
        if let Some(hwnd) = self.hwnd {
            // SAFETY: bringing the app's own window forward.
            unsafe {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(hwnd);
            }
        }
        self.modo_efectivo = "normal".into();
        self.estado = "normal".into();
        self.mensaje = "Abierta en ventana normal.".into();
    }

    /// Vista viva click: bring the real app to the front.
    pub fn traer_frente(&self) {
        if let Some(hwnd) = self.hwnd {
            // SAFETY: foregrounding the app's own window.
            unsafe {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }

    /// Explicit close (only from the panel button): asks the app to
    /// close; the card then shows "app cerrada" with reopen.
    pub fn cerrar_app(&mut self) {
        if let Some(hwnd) = self.hwnd {
            norbanner_shell::log::line(&format!(
                "app widget: cerrando {} a petición explícita",
                self.nombre
            ));
            // SAFETY: WM_CLOSE is the polite close every app expects.
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, Default::default(), Default::default());
            }
        }
    }

    /// Card/shell going away: restore the app, never kill it.
    pub fn soltar(&mut self, _overlay: HWND) {
        self.quitar_thumbnail();
        self.desincrustar();
        self.hwnd = None;
        self.modo_efectivo = String::new();
        if self.estado == "lista" || self.estado == "normal" {
            self.estado = "cerrada".into();
        }
        self.esperando_desde = None;
    }

    /// Positions the embedded window / thumbnail inside the card.
    /// `contenido` is (x, y, w, h) in overlay client pixels, below the
    /// bar. `visible` false hides both (panel open, card covered).
    pub fn colocar(&mut self, contenido: (i32, i32, i32, i32), visible: bool) {
        let (cx, cy, cw, ch) = contenido;
        if self.incrustada {
            if let Some(hwnd) = self.hwnd {
                let ww = ((cw as f64 * self.zoom / 100.0).round() as i32).max(80);
                let wh = ((ch as f64 * self.zoom / 100.0).round() as i32).max(60);
                let x = cx + (cw - ww) / 2;
                let y = cy + (ch - wh) / 2;
                // SAFETY: positioning the embedded child in our card.
                unsafe {
                    let _ = ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        x,
                        y,
                        ww,
                        wh,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
            return;
        }
        if let Some(thumb) = self.thumbnail {
            // Fit the source into the content area, then apply zoom.
            // SAFETY: querying our thumbnail's source size.
            let src = unsafe { DwmQueryThumbnailSourceSize(thumb) }.unwrap_or_default();
            let (sw, sh) = (src.cx.max(1) as f64, src.cy.max(1) as f64);
            let fit = (cw as f64 / sw).min(ch as f64 / sh);
            let escala = fit * self.zoom / 100.0;
            let dw = (sw * escala).round() as i32;
            let dh = (sh * escala).round() as i32;
            let dx = cx + (cw - dw) / 2;
            let dy = cy + (ch - dh) / 2;
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION
                    | DWM_TNP_RECTSOURCE
                    | DWM_TNP_OPACITY
                    | DWM_TNP_VISIBLE,
                rcDestination: RECT {
                    left: dx,
                    top: dy,
                    right: dx + dw,
                    bottom: dy + dh,
                },
                rcSource: RECT {
                    left: 0,
                    top: 0,
                    right: src.cx,
                    bottom: src.cy,
                },
                opacity: 255,
                fVisible: BOOL::from(visible),
                fSourceClientAreaOnly: BOOL(0),
            };
            // SAFETY: updating our thumbnail's properties.
            unsafe {
                let _ = DwmUpdateThumbnailProperties(thumb, &props);
            }
        }
    }
}

/// Why this window must not be embedded, if it must not.
fn motivo_no_incrustar(hwnd: HWND, pid: u32) -> Option<&'static str> {
    if clase_de(hwnd) == "ApplicationFrameWindow" {
        return Some("es una app de la Store/UWP");
    }
    if pid != 0 && norbanner_shell::launcher::process_is_elevated(pid) {
        return Some("corre como administrador");
    }
    None
}

fn pid_de(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    // SAFETY: read-only query.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    pid
}

fn clase_de(hwnd: HWND) -> String {
    let mut buffer = [0u16; 128];
    // SAFETY: buffer with its length.
    let len = unsafe { GetClassNameW(hwnd, &mut buffer) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..len as usize])
}

fn titulo_de(hwnd: HWND) -> String {
    let mut buffer = [0u16; 512];
    // SAFETY: buffer with its length.
    let len = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..len as usize])
}

/// Full exe path of a process, when readable.
fn imagen_de(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    // SAFETY: handle closed below; buffer with its length.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut len = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(process);
        ok.then(|| String::from_utf16_lossy(&buffer[..len as usize]))
    }
}

/// Candidate top-level app windows right now.
fn candidatas() -> Vec<HWND> {
    struct Ctx(Vec<HWND>);
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: lparam is our Ctx for the duration of EnumWindows.
        let ctx = unsafe { &mut *(lparam.0 as *mut Ctx) };
        // SAFETY: read-only queries on the enumerated window.
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
                return BOOL(1);
            }
            if GetParent(hwnd).is_ok_and(|p| !p.is_invalid()) {
                return BOOL(1);
            }
            let exstyle = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if exstyle & WS_EX_TOOLWINDOW.0 != 0 && exstyle & WS_EX_APPWINDOW.0 == 0 {
                return BOOL(1);
            }
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &raw mut rect).is_err()
                || rect.right - rect.left < 120
                || rect.bottom - rect.top < 80
            {
                return BOOL(1);
            }
            if titulo_de(hwnd).trim().is_empty() {
                return BOOL(1);
            }
            // Our own shell windows are never the app.
            if pid_de(hwnd) == std::process::id() {
                return BOOL(1);
            }
        }
        ctx.0.push(hwnd);
        BOOL(1)
    }
    let mut ctx = Ctx(Vec::new());
    // SAFETY: EnumWindows with our callback and context.
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&raw mut ctx as isize));
    }
    ctx.0
}

fn ventanas_superiores() -> HashSet<isize> {
    candidatas().iter().map(|h| h.0 as isize).collect()
}

/// Finds the window for `app_id`: by exe path when the id is a path,
/// by AUMID for AppsFolder ids, or — right after launching — the new
/// window that was not there before and looks like the app.
fn buscar_ventana(
    app_id: &str,
    nombre: &str,
    reclamadas: &HashSet<isize>,
    antes: Option<&HashSet<isize>>,
) -> Option<HWND> {
    let es_ruta = !app_id.starts_with("shell:AppsFolder\\");
    let aumid = app_id.strip_prefix("shell:AppsFolder\\");
    let mut nuevas: Vec<HWND> = Vec::new();
    for hwnd in candidatas() {
        if reclamadas.contains(&(hwnd.0 as isize)) {
            continue;
        }
        let pid = pid_de(hwnd);
        if es_ruta {
            if let Some(imagen) = imagen_de(pid) {
                if imagen.eq_ignore_ascii_case(app_id) {
                    return Some(hwnd);
                }
            }
        } else if let Some(aumid) = aumid {
            if aumid_de(hwnd).is_some_and(|a| a.eq_ignore_ascii_case(aumid)) {
                return Some(hwnd);
            }
            // Packaged apps: the frame window carries the AUMID even
            // when the content process differs.
            if clase_de(hwnd) == "ApplicationFrameWindow"
                && titulo_de(hwnd).eq_ignore_ascii_case(nombre)
            {
                return Some(hwnd);
            }
        }
        if let Some(antes) = antes {
            if !antes.contains(&(hwnd.0 as isize)) {
                nuevas.push(hwnd);
            }
        }
    }
    // Just launched and nothing matched by identity (shortcut to an
    // exe, launcher stub, single-instance app): take a new window
    // whose title mentions the app, else the only new window.
    if antes.is_some() {
        let nombre_bajo = nombre.to_lowercase();
        if let Some(hwnd) = nuevas
            .iter()
            .find(|h| titulo_de(**h).to_lowercase().contains(&nombre_bajo))
        {
            return Some(*hwnd);
        }
        if nuevas.len() == 1 {
            return nuevas.first().copied();
        }
    }
    None
}

/// `System.AppUserModel.ID` of a window, when it has one.
fn aumid_de(hwnd: HWND) -> Option<String> {
    use windows::Win32::UI::Shell::PropertiesSystem::{
        IPropertyStore, SHGetPropertyStoreForWindow,
    };
    // SAFETY: property store of the window; values are plain data.
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
        // PKEY_AppUserModel_ID = {9F4C2855-9F79-4E39-A8D0-E1D42DE1D5F3}, 5
        let key = windows::Win32::Foundation::PROPERTYKEY {
            fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4e39_a8d0_e1d42de1d5f3),
            pid: 5,
        };
        let value = store.GetValue(&key).ok()?;
        let text = value.to_string();
        (!text.is_empty()).then_some(text)
    }
}

/// Installed apps for the selector (Start menu / AppsFolder), name +
/// id; icons are fetched lazily per row (`icono_data_uri`).
pub fn listar_apps() -> Vec<serde_json::Value> {
    norbanner_shell::apps::list()
        .into_iter()
        .map(|app| serde_json::json!({ "id": app.id, "nombre": app.name }))
        .collect()
}

/// 32 px icon of an app as a PNG data URI, for the selector rows.
pub fn icono_data_uri(app_id: &str) -> Option<String> {
    let icon = norbanner_shell::icons::load_icon(app_id, 32).ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        base64(&png_bgra(icon.width, icon.height, &icon.bgra))
    ))
}

/// Native .exe/.lnk picker for "Elegir un ejecutable…".
pub fn elegir_ejecutable(owner: HWND) -> Option<String> {
    use windows::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    let mut buffer = [0u16; 1024];
    let filtro: Vec<u16> = "Aplicaciones (*.exe;*.lnk)\0*.exe;*.lnk\0Todos los archivos\0*.*\0\0"
        .encode_utf16()
        .collect();
    let titulo: Vec<u16> = "Elige una aplicación\0".encode_utf16().collect();
    let mut ofn = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filtro.as_ptr()),
        lpstrFile: PWSTR(buffer.as_mut_ptr()),
        nMaxFile: buffer.len() as u32,
        lpstrTitle: PCWSTR(titulo.as_ptr()),
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST,
        ..Default::default()
    };
    // SAFETY: modal dialog with buffers that outlive the call.
    let ok = unsafe { GetOpenFileNameW(&raw mut ofn).as_bool() };
    if !ok {
        return None;
    }
    let len = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len]))
}

/// Minimal PNG encoder (stored zlib blocks) for selector icons.
fn png_bgra(width: u32, height: u32, bgra: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((width * height * 4 + height) as usize);
    for y in 0..height as usize {
        raw.push(0); // filter: none
        for x in 0..width as usize {
            let i = (y * width as usize + x) * 4;
            let (b, g, r, a) = (bgra[i], bgra[i + 1], bgra[i + 2], bgra[i + 3]);
            // Un-premultiply so the PNG carries straight alpha.
            let un = |c: u8| {
                if a == 0 {
                    0
                } else {
                    ((c as u32 * 255) / a as u32).min(255) as u8
                }
            };
            raw.extend_from_slice(&[un(r), un(g), un(b), a]);
        }
    }
    let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    chunk(&mut png, b"IHDR", &ihdr);
    // zlib: header + stored blocks + adler32.
    let mut idat = vec![0x78, 0x01];
    for bloque in raw.chunks(65535) {
        let ultimo = bloque.as_ptr_range().end == raw.as_ptr_range().end;
        idat.push(u8::from(ultimo));
        idat.extend_from_slice(&(bloque.len() as u16).to_le_bytes());
        idat.extend_from_slice(&(!(bloque.len() as u16)).to_le_bytes());
        idat.extend_from_slice(bloque);
    }
    idat.extend_from_slice(&adler32(&raw).to_be_bytes());
    chunk(&mut png, b"IDAT", &idat);
    chunk(&mut png, b"IEND", &[]);
    png
}

fn chunk(png: &mut Vec<u8>, tipo: &[u8; 4], datos: &[u8]) {
    png.extend_from_slice(&(datos.len() as u32).to_be_bytes());
    png.extend_from_slice(tipo);
    png.extend_from_slice(datos);
    let mut crc_data = tipo.to_vec();
    crc_data.extend_from_slice(datos);
    png.extend_from_slice(&crc32(&crc_data).to_be_bytes());
}

fn crc32(datos: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in datos {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(datos: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in datos {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn base64(datos: &[u8]) -> String {
    const TABLA: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(datos.len().div_ceil(3) * 4);
    for trozo in datos.chunks(3) {
        let n = trozo.len();
        let valor = (trozo[0] as u32) << 16
            | (*trozo.get(1).unwrap_or(&0) as u32) << 8
            | *trozo.get(2).unwrap_or(&0) as u32;
        out.push(TABLA[(valor >> 18) as usize & 63] as char);
        out.push(TABLA[(valor >> 12) as usize & 63] as char);
        out.push(if n > 1 {
            TABLA[(valor >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if n > 2 {
            TABLA[valor as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_y_base64() {
        let png = png_bgra(1, 1, &[30, 20, 10, 255]);
        assert_eq!(&png[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert_eq!(base64(b"hola"), "aG9sYQ==");
        assert_eq!(base64(&[]), "");
    }

    #[test]
    fn modo_parse() {
        assert_eq!(Modo::parse("vista"), Modo::Vista);
        assert_eq!(Modo::parse("interactiva"), Modo::Interactiva);
        assert_eq!(Modo::parse("otra"), Modo::Auto);
    }
}
