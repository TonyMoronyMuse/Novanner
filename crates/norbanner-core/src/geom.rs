//! Rectangles in logical or physical pixels.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    #[must_use]
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    #[must_use]
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    #[must_use]
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    #[must_use]
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// Whether the two share some area: touching edges do not count.
    #[must_use]
    pub fn intersects(&self, other: Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    #[must_use]
    pub fn inset(&self, by: f32) -> Self {
        Self::new(
            self.x + by,
            self.y + by,
            (self.w - by * 2.0).max(0.0),
            (self.h - by * 2.0).max(0.0),
        )
    }

    #[must_use]
    pub fn inset_xy(&self, dx: f32, dy: f32) -> Self {
        Self::new(
            self.x + dx,
            self.y + dy,
            (self.w - dx * 2.0).max(0.0),
            (self.h - dy * 2.0).max(0.0),
        )
    }

    #[must_use]
    pub fn offset(&self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    #[must_use]
    pub fn scale(&self, by: f32) -> Self {
        Self::new(self.x * by, self.y * by, self.w * by, self.h * by)
    }

    /// Splits off `size` from the top, returning (top, rest).
    #[must_use]
    pub fn take_top(&self, size: f32) -> (Self, Self) {
        let size = size.min(self.h);
        (
            Self::new(self.x, self.y, self.w, size),
            Self::new(self.x, self.y + size, self.w, self.h - size),
        )
    }

    /// Splits off `size` from the left, returning (left, rest).
    #[must_use]
    pub fn take_left(&self, size: f32) -> (Self, Self) {
        let size = size.min(self.w);
        (
            Self::new(self.x, self.y, size, self.h),
            Self::new(self.x + size, self.y, self.w - size, self.h),
        )
    }

    /// A rect of `w`×`h` centered in this one.
    #[must_use]
    pub fn centered(&self, w: f32, h: f32) -> Self {
        Self::new(
            self.x + (self.w - w) / 2.0,
            self.y + (self.h - h) / 2.0,
            w,
            h,
        )
    }

    #[must_use]
    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Self::new(
            l(self.x, other.x),
            l(self.y, other.y),
            l(self.w, other.w),
            l(self.h, other.h),
        )
    }
}

/// What a window-list row shows beside its close button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowRowMode {
    /// Thumbnail and title.
    Both,
    /// Title only.
    Text,
    /// Thumbnail only: the panel reserves a close column on the right, so
    /// the ✕ sits beside the picture, never under it.
    Thumbnail,
}

/// Layout of one window-list row: (thumbnail, close button, title).
/// The close button is always at the row's right edge, vertically centred,
/// in every mode; the title ends before it. Pure, so it is unit-tested.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn window_row_layout(
    mode: WindowRowMode,
    row: Rect,
    thumb_w: f32,
    thumb_h: f32,
    close_side: f32,
    pad_medium: f32,
    pad_small: f32,
    spacing_medium: f32,
    spacing_small: f32,
) -> (Rect, Rect, Rect) {
    let close = Rect::new(
        row.right() - pad_small - close_side,
        row.y + (row.h - close_side) / 2.0,
        close_side,
        close_side,
    );
    let thumb = Rect::new(
        row.x + pad_medium,
        row.y + (row.h - thumb_h) / 2.0,
        thumb_w,
        thumb_h,
    );
    let text_x = match mode {
        WindowRowMode::Text => row.x + pad_medium,
        _ => thumb.right() + spacing_medium,
    };
    let title = Rect::new(
        text_x,
        row.y + pad_small,
        (close.x - spacing_small - text_x).max(0.0),
        (row.h - pad_small * 2.0).max(0.0),
    );
    (thumb, close, title)
}

/// Panel width for thumbnail-only rows: panel padding both sides, the
/// row's left padding, the thumbnail, a gap, the close column and the
/// row's right padding. Shared by size() and draw() so they cannot drift.
#[must_use]
pub fn thumbnail_panel_width(
    thumb_w: f32,
    close_side: f32,
    pad_medium: f32,
    pad_small: f32,
    spacing_medium: f32,
) -> f32 {
    pad_medium * 2.0 + pad_medium + thumb_w + spacing_medium + close_side + pad_small
}

/// Novanner 0.7.8: rect de una caja de categoría auto-ocultable
/// expandida como overlay. La caja participa en el layout solo con
/// su pestaña colapsada (`anchor`, solo el título): las demás
/// cajas y los widgets se colocan como si estuviera colapsada y
/// nada se mueve al expandirse. Al pasar el ratón, la expandida se
/// dibuja encima de todo desde el mismo sitio (mismo x, y y ancho)
/// creciendo hacia abajo hasta `full_h`, sin pasar de
/// `bottom_limit` (si no cabe, se recorta y su contenido hace
/// scroll, como ya hacía una caja alta). Al colapsar vuelve a ser
/// exactamente `anchor`.
#[must_use]
pub fn fence_overlay_rect(anchor: Rect, full_h: f32, bottom_limit: f32) -> Rect {
    let h = full_h
        .max(anchor.h)
        .min((bottom_limit - anchor.y).max(anchor.h));
    Rect::new(anchor.x, anchor.y, anchor.w, h)
}

#[cfg(test)]
mod fence_overlay_tests {
    use super::*;

    #[test]
    fn expandida_mismo_sitio_solo_crece_hacia_abajo() {
        // Pestaña colapsada arriba; expandida: mismo x/y/ancho.
        let anchor = Rect::new(100.0, 50.0, 300.0, 38.0);
        let open = fence_overlay_rect(anchor, 420.0, 1000.0);
        assert_eq!((open.x, open.y, open.w), (anchor.x, anchor.y, anchor.w));
        assert_eq!(open.h, 420.0);
        // Colapsar = volver al ancla exacta.
        assert_eq!(fence_overlay_rect(anchor, anchor.h, 1000.0), anchor);
    }

    #[test]
    fn expandida_no_se_sale_por_abajo_ni_encoge() {
        // Ancla cerca del borde inferior: se recorta al límite,
        // sin mover la pestaña de sitio.
        let anchor = Rect::new(100.0, 900.0, 300.0, 38.0);
        let open = fence_overlay_rect(anchor, 420.0, 1000.0);
        assert_eq!((open.x, open.y), (100.0, 900.0));
        assert_eq!(open.bottom(), 1000.0);
        // Un full_h menor que el título nunca encoge la pestaña.
        assert_eq!(fence_overlay_rect(anchor, 10.0, 1000.0).h, anchor.h);
        // Ni un límite por encima del ancla.
        assert_eq!(fence_overlay_rect(anchor, 420.0, 800.0).h, anchor.h);
    }
}

#[cfg(test)]
mod window_row_tests {
    use super::*;

    // Default tokens at density 1: padding medium 12, small 8, spacing
    // medium 12, small 8, bar_inner 44, thumb 136x76.5, close 26.4.
    fn layout(mode: WindowRowMode, density: f32, panel_w: f32) -> (Rect, Rect, Rect, Rect) {
        let (tw, th) = (136.0 * density, 76.5 * density);
        let row_h = th + 8.0 * density * 2.0 - 2.0;
        let row = Rect::new(12.0 * density, 0.0, panel_w - 24.0 * density, row_h);
        let (thumb, close, title) = window_row_layout(
            mode,
            row,
            tw,
            th,
            44.0 * density * 0.6,
            12.0 * density,
            8.0 * density,
            12.0 * density,
            8.0 * density,
        );
        (row, thumb, close, title)
    }

    #[test]
    fn thumbnail_close_is_inside_row_and_panel_and_centred() {
        for density in [0.7, 0.85, 1.0] {
            let panel_w = thumbnail_panel_width(136.0 * density, 44.0 * density * 0.6, 12.0 * density, 8.0 * density, 12.0 * density);
            let (row, thumb, close, _) = layout(WindowRowMode::Thumbnail, density, panel_w);
            assert!(close.x >= row.x && close.right() <= row.right(), "density {density}");
            assert!(close.right() <= panel_w, "density {density}");
            assert!((close.center().1 - row.center().1).abs() < 0.01);
            // No overlap with the thumbnail, with the medium gap between.
            assert!(close.x >= thumb.right() + 12.0 * density - 0.01, "density {density}: close {} thumb {}", close.x, thumb.right());
            assert!(thumb.right() <= row.right());
        }
    }

    #[test]
    fn hit_order_close_centre_vs_thumbnail_centre() {
        let panel_w = thumbnail_panel_width(136.0, 26.4, 12.0, 8.0, 12.0);
        let (row, thumb, close, _) = layout(WindowRowMode::Thumbnail, 1.0, panel_w);
        // Hits are tested in reverse registration order (row, then close):
        // the close centre must be inside close, the thumbnail centre must
        // not be, so centre-thumbnail focuses and centre-✕ closes.
        let (cx, cy) = close.center();
        assert!(close.contains(cx, cy) && row.contains(cx, cy));
        let (tx, ty) = thumb.center();
        assert!(row.contains(tx, ty) && !close.contains(tx, ty));
    }

    #[test]
    fn both_and_text_title_ends_before_close() {
        for mode in [WindowRowMode::Both, WindowRowMode::Text] {
            let (row, _thumb, close, title) = layout(mode, 1.0, 380.0 + 24.0);
            assert!(title.right() <= close.x, "{mode:?}");
            assert!((row.right() - close.right() - 8.0).abs() < 0.01, "{mode:?} close at pad_small from edge");
            assert!((close.center().1 - row.center().1).abs() < 0.01);
        }
    }
}
