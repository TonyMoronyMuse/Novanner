//! Pure full-screen decisions for hiding a monitor's frame and bar:
//! geometry (does a window cover this monitor, is it merely maximized)
//! and the anti-flicker gate between detection and hiding.

/// A rectangle in screen pixels: `(left, top, right, bottom)`.
pub type PxRect = (i32, i32, i32, i32);

/// Whether `rect` covers every pixel of `monitor` (a small tolerance for
/// the invisible resize border of borderless windows).
#[must_use]
pub fn covers_monitor(rect: PxRect, monitor: PxRect) -> bool {
    const TOL: i32 = 2;
    rect.0 <= monitor.0 + TOL
        && rect.1 <= monitor.1 + TOL
        && rect.2 >= monitor.2 - TOL
        && rect.3 >= monitor.3 - TOL
}

/// Whether a window counts as full screen on `monitor`: its client area
/// covers the monitor and it is not a normally maximized window (those
/// overflow the screen by the invisible resize border, so an exact fit
/// is the tell; custom-frame apps may keep the maximize style bit while
/// truly full screen, hence the exact-fit exception).
#[must_use]
pub fn is_fullscreen(window: PxRect, client: PxRect, monitor: PxRect, maximized: bool) -> bool {
    if !covers_monitor(window, monitor) {
        return false;
    }
    if maximized && window != monitor {
        return false;
    }
    covers_monitor(client, monitor)
}

/// Anti-flicker gate: hide as soon as full screen is detected, but only
/// bring the frame and bar back after it has been absent for
/// `SHOW_DELAY_MS`, so floating playback controls or a brief focus
/// change do not flash the shell over the video.
#[derive(Clone, Copy, Debug, Default)]
pub struct FullscreenGate {
    hidden: bool,
    absent_since_ms: Option<u64>,
}

pub const SHOW_DELAY_MS: u64 = 400;

impl FullscreenGate {
    /// Feeds one detection sample; returns whether the monitor's frame
    /// and bar should be hidden now.
    pub fn update(&mut self, detected: bool, now_ms: u64) -> bool {
        if detected {
            self.hidden = true;
            self.absent_since_ms = None;
        } else if self.hidden {
            let since = *self.absent_since_ms.get_or_insert(now_ms);
            if now_ms.saturating_sub(since) >= SHOW_DELAY_MS {
                self.hidden = false;
                self.absent_since_ms = None;
            }
        }
        self.hidden
    }

    /// The option was switched off: show everything at once.
    pub fn reset(&mut self) {
        self.hidden = false;
        self.absent_since_ms = None;
    }
}

/// Web-widget suspension gate (0.5.3, fixed 0.5.4): a page widget
/// whose desktop is covered (maximized/full-screen window over it,
/// another space) has its WebView2 told it is invisible and put on
/// the low memory target, so timers, animations and rendering
/// throttle down instead of running at full tilt behind the window.
/// Resume is immediate when the desktop shows again; suspension
/// waits `SUSPEND_DELAY_MS` of continuous cover so flicking between
/// windows does not churn suspend/resume cycles.
///
/// 0.5.4: a fresh widget is NOT born suspended and suspension is
/// only allowed once the page (and control bar) finished their
/// first load (`puede_suspender`). Loading always wins over
/// optimizing: 0.5.3 built the WebViews invisible and they never
/// painted at all.
#[derive(Clone, Copy, Debug, Default)]
pub struct WidgetSuspension {
    suspended: bool,
    covered_since_ms: Option<u64>,
}

pub const SUSPEND_DELAY_MS: u64 = 1_500;
/// 0.7.6 modo ligero: los widgets web se suspenden antes al taparse
/// el escritorio (sigue siendo solo tras la primera carga).
pub const SUSPEND_DELAY_LIGERO_MS: u64 = 300;

impl WidgetSuspension {
    /// Feeds one visibility sample; returns whether the widget's
    /// WebViews should be suspended now. `puede_suspender` is false
    /// until the first load finished: then the widget stays awake
    /// however long the desktop is covered, and the cover delay
    /// only starts counting once suspension is allowed.
    pub fn update(&mut self, visible: bool, puede_suspender: bool, now_ms: u64) -> bool {
        self.update_con_espera(visible, puede_suspender, now_ms, SUSPEND_DELAY_MS)
    }

    /// Como `update`, con la espera de tapado que toque (en modo
    /// ligero, `SUSPEND_DELAY_LIGERO_MS`).
    pub fn update_con_espera(
        &mut self,
        visible: bool,
        puede_suspender: bool,
        now_ms: u64,
        espera_ms: u64,
    ) -> bool {
        if visible || !puede_suspender {
            self.suspended = false;
            self.covered_since_ms = None;
        } else if !self.suspended {
            let since = *self.covered_since_ms.get_or_insert(now_ms);
            if now_ms.saturating_sub(since) >= espera_ms {
                self.suspended = true;
                self.covered_since_ms = None;
            }
        }
        self.suspended
    }

    #[must_use]
    pub fn suspended(&self) -> bool {
        self.suspended
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: PxRect = (1920, 0, 3840, 1080);

    #[test]
    fn exact_fit_is_fullscreen() {
        assert!(is_fullscreen(MON, MON, MON, false));
        // Custom-frame app keeping the maximize bit, exact fit: counts.
        assert!(is_fullscreen(MON, MON, MON, true));
    }

    #[test]
    fn maximized_overflow_is_not_fullscreen() {
        let win = (1912, -8, 3848, 1088);
        assert!(!is_fullscreen(win, win, MON, true));
        // Not maximized but client short of the monitor (title bar): no.
        assert!(!is_fullscreen(win, (1920, 32, 3840, 1080), MON, false));
    }

    #[test]
    fn other_monitor_does_not_count() {
        let main: PxRect = (0, 0, 1920, 1080);
        assert!(!is_fullscreen(main, main, MON, false));
        assert!(is_fullscreen(main, main, main, false));
    }

    #[test]
    fn gate_hides_at_once_and_shows_after_delay() {
        let mut gate = FullscreenGate::default();
        assert!(!gate.update(false, 0));
        assert!(gate.update(true, 100));
        // Brief absence (playback controls): stays hidden.
        assert!(gate.update(false, 200));
        assert!(gate.update(true, 300));
        assert!(gate.update(false, 400));
        assert!(gate.update(false, 700));
        assert!(!gate.update(false, 800));
    }

    #[test]
    fn widget_suspends_after_cover_delay_and_resumes_at_once() {
        let mut gate = WidgetSuspension::default();
        // 0.5.4: a fresh widget is born awake so it can load.
        assert!(!gate.suspended());
        assert!(!gate.update(true, true, 0));
        // Brief cover (window flick): keeps running.
        assert!(!gate.update(false, true, 100));
        assert!(!gate.update(true, true, 900));
        // Continuous cover past the delay: suspends.
        assert!(!gate.update(false, true, 1_000));
        assert!(!gate.update(false, true, 2_499));
        assert!(gate.update(false, true, 2_500));
        assert!(gate.update(false, true, 9_000));
        // Desktop back: resume immediately, no delay.
        assert!(!gate.update(true, true, 9_100));
    }

    #[test]
    fn widget_never_suspends_before_first_load() {
        let mut gate = WidgetSuspension::default();
        // Covered from birth, page not loaded yet: stays awake, and
        // the cover delay does not accumulate while loading.
        assert!(!gate.update(false, false, 0));
        assert!(!gate.update(false, false, 60_000));
        // Load finished while still covered: delay counts from here.
        assert!(!gate.update(false, true, 60_100));
        assert!(!gate.update(false, true, 61_599));
        assert!(gate.update(false, true, 61_600));
        // Losing the load flag (reload) wakes it again.
        assert!(!gate.update(false, false, 62_000));
    }

    #[test]
    fn widget_en_ligero_se_suspende_antes_pero_tras_la_primera_carga() {
        let mut gate = WidgetSuspension::default();
        // Antes de la primera carga, ni con la espera corta.
        assert!(!gate.update_con_espera(false, false, 0, SUSPEND_DELAY_LIGERO_MS));
        assert!(!gate.update_con_espera(false, false, 60_000, SUSPEND_DELAY_LIGERO_MS));
        // Cargada y tapada: a los 300 ms, no a los 1 500.
        assert!(!gate.update_con_espera(false, true, 60_100, SUSPEND_DELAY_LIGERO_MS));
        assert!(!gate.update_con_espera(false, true, 60_399, SUSPEND_DELAY_LIGERO_MS));
        assert!(gate.update_con_espera(false, true, 60_400, SUSPEND_DELAY_LIGERO_MS));
        // Y despierta al momento al verse el escritorio.
        assert!(!gate.update_con_espera(true, true, 60_500, SUSPEND_DELAY_LIGERO_MS));
    }

    #[test]
    fn gate_reset_shows_immediately() {
        let mut gate = FullscreenGate::default();
        assert!(gate.update(true, 0));
        gate.reset();
        assert!(!gate.update(false, 10));
    }
}
