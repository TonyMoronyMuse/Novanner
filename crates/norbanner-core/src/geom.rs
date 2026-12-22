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

/// 0.7.9: hacia qué lado se expande una categoría auto-ocultable
/// desde su pestaña.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FenceExpand {
    Down,
    Up,
    Left,
    Right,
}

impl FenceExpand {
    /// Desde el valor guardado en la config (`down` si no es
    /// uno de los cuatro).
    #[must_use]
    pub fn from_config(value: &str) -> Self {
        match value {
            "up" => Self::Up,
            "left" => Self::Left,
            "right" => Self::Right,
            _ => Self::Down,
        }
    }
}

/// 0.7.9: rect de la categoría expandida hacia `dir` desde su
/// pestaña `anchor`, con tamaño completo `(full_w, full_h)` y
/// sin salirse de `limits` (la zona útil de la pantalla).
///
/// La pestaña no se mueve y las demás tampoco: el layout solo
/// reservó la pestaña y la expandida se dibuja encima (0.7.8,
/// una sola a la vez). Abajo es el comportamiento de siempre
/// (mismo x/y/ancho, crece hacia abajo, recortada al límite con
/// scroll). Arriba crece desde el borde inferior de la pestaña.
/// Izquierda/derecha la pestaña reservada es más estrecha que la
/// caja y esta crece hacia ese lado desde su borde; si el borde
/// de la pantalla lo impide, la caja se desplaza lo justo para
/// caber entera (y solo se recorta, con scroll, si es más
/// ancha/alta que la zona útil). Al colapsar vuelve a ser
/// exactamente `anchor`.
#[must_use]
pub fn fence_overlay_rect_dir(
    anchor: Rect,
    full_w: f32,
    full_h: f32,
    dir: FenceExpand,
    limits: Rect,
) -> Rect {
    match dir {
        FenceExpand::Down => {
            let mut rect = fence_overlay_rect(anchor, full_h, limits.bottom());
            rect.w = full_w.max(anchor.w).min(limits.w.max(anchor.w));
            // Sin desplazarla si ya cabía desde su pestaña.
            rect.x = if anchor.x + rect.w <= limits.right() {
                anchor.x
            } else {
                (limits.right() - rect.w).max(limits.x)
            };
            rect
        }
        FenceExpand::Up => {
            let h = full_h
                .max(anchor.h)
                .min((anchor.bottom() - limits.y).max(anchor.h));
            let w = full_w.max(anchor.w).min(limits.w.max(anchor.w));
            let x = if anchor.x + w <= limits.right() {
                anchor.x
            } else {
                (limits.right() - w).max(limits.x)
            };
            Rect::new(x, anchor.bottom() - h, w, h)
        }
        FenceExpand::Right => {
            let w = full_w.max(anchor.w).min(limits.w.max(anchor.w));
            let x = if anchor.x + w <= limits.right() {
                anchor.x
            } else {
                (limits.right() - w).max(limits.x)
            };
            let h = full_h
                .max(anchor.h)
                .min((limits.bottom() - anchor.y).max(anchor.h));
            Rect::new(x, anchor.y, w, h)
        }
        FenceExpand::Left => {
            let w = full_w.max(anchor.w).min(limits.w.max(anchor.w));
            let x = if anchor.right() - w >= limits.x {
                anchor.right() - w
            } else {
                limits.x
            };
            let h = full_h
                .max(anchor.h)
                .min((limits.bottom() - anchor.y).max(anchor.h));
            Rect::new(x, anchor.y, w, h)
        }
    }
}

/// 0.7.9: la rejilla de una caja de categoría en su orientación.
/// `cols` es la rejilla completa (el icono k va en la columna
/// `k % cols`, fila `k / cols`, en ambas orientaciones);
/// `shown_cols`/`shown_rows` es lo que se ve sin scroll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FenceGrid {
    pub cols: u32,
    pub shown_cols: u32,
    pub shown_rows: u32,
    /// Ancho de la caja (su pestaña colapsada reserva este ancho).
    pub w: f32,
    /// Alto cuando se muestra entera (el overlay al expandirse).
    pub full_h: f32,
}

/// 0.7.9: rejilla de una categoría con `n` iconos.
///
/// Vertical (el layout de siempre, intacto): las columnas salen
/// de `columns` o de cuántos iconos hay, la caja crece hacia
/// abajo y lo que no cabe en `rows` filas hace scroll vertical.
///
/// Horizontal: la transpuesta. Las filas salen de `rows` o de
/// cuántos iconos hay (pocos: una sola fila que crece a lo
/// ancho), la caja crece a lo ancho y lo que no cabe en
/// `columns` columnas — o en `max_w` — hace scroll horizontal.
///
/// En ambas, `full_h` se recorta a `max_h` y la pestaña
/// colapsada es `(w, head)`: expandirse como overlay (0.7.8)
/// solo crece hacia abajo desde el mismo sitio, así que la
/// orientación no mueve pestañas ni rompe la exclusión mutua.
#[must_use]
pub fn fence_grid(
    n: usize,
    horizontal: bool,
    columns: u32,
    rows: u32,
    cell: (f32, f32),
    head: f32,
    pad: f32,
    min_w: f32,
    max_w: f32,
    max_h: f32,
) -> FenceGrid {
    let n = n.max(1);
    if horizontal {
        let shown_rows = if rows > 0 {
            rows
        } else {
            match n {
                1..=2 => 1,
                3..=6 => 2,
                _ => 3,
            }
        };
        let cols = n.div_ceil(shown_rows as usize) as u32;
        let mut shown_cols = if columns > 0 {
            columns.min(cols)
        } else {
            cols
        };
        // Que no se salga de la pantalla a lo ancho: lo que no
        // cabe hace scroll horizontal.
        let fit = ((max_w - pad * 2.0) / cell.0).floor().max(1.0) as u32;
        shown_cols = shown_cols.min(fit).max(1);
        let w = (shown_cols as f32 * cell.0 + pad * 2.0)
            .max(min_w)
            .min(max_w.max(min_w));
        let full_h = (head + shown_rows as f32 * cell.1 + pad).min(max_h);
        FenceGrid {
            cols,
            shown_cols,
            shown_rows,
            w,
            full_h,
        }
    } else {
        let cols = if columns > 0 {
            columns.max(1)
        } else {
            (match n {
                1..=2 => n,
                3..=6 => 2,
                _ => 3,
            }) as u32
        };
        let shown_rows = if rows > 0 {
            rows
        } else {
            n.div_ceil(cols as usize) as u32
        };
        let w = (cols as f32 * cell.0 + pad * 2.0).max(min_w);
        let full_h = (head + shown_rows as f32 * cell.1 + pad).min(max_h);
        FenceGrid {
            cols,
            shown_cols: cols,
            shown_rows,
            w,
            full_h,
        }
    }
}

#[cfg(test)]
mod fence_grid_tests {
    use super::*;

    // Celda, título y relleno típicos; pantalla amplia.
    fn grid(n: usize, horizontal: bool, columns: u32, rows: u32) -> FenceGrid {
        fence_grid(
            n,
            horizontal,
            columns,
            rows,
            (84.0, 96.0),
            34.0,
            8.0,
            150.0,
            1800.0,
            900.0,
        )
    }

    #[test]
    fn vertical_es_el_layout_de_siempre() {
        // 1-2 iconos: una fila; 3-6: 2 columnas; más: 3.
        assert_eq!(grid(1, false, 0, 0).cols, 1);
        assert_eq!(grid(2, false, 0, 0).cols, 2);
        assert_eq!(grid(6, false, 0, 0).cols, 2);
        assert_eq!(grid(6, false, 0, 0).shown_rows, 3);
        assert_eq!(grid(12, false, 0, 0).cols, 3);
        assert_eq!(grid(12, false, 0, 0).shown_rows, 4);
        // Ancho por columnas (con mínimo) y alto por filas.
        let g = grid(12, false, 0, 0);
        assert_eq!(g.w, 3.0 * 84.0 + 16.0);
        assert_eq!(g.full_h, 34.0 + 4.0 * 96.0 + 8.0);
        assert_eq!(grid(1, false, 0, 0).w, 150.0);
        // Columnas/filas a mano mandan; lo que sobra, scroll.
        let g = grid(12, false, 4, 2);
        assert_eq!((g.cols, g.shown_rows), (4, 2));
        // Alto recortado a la pantalla.
        assert_eq!(grid(60, false, 0, 0).full_h, 900.0);
    }

    #[test]
    fn horizontal_fila_que_crece_a_lo_ancho() {
        // Pocos iconos: una sola fila, ancha y baja.
        let g = grid(2, true, 0, 0);
        assert_eq!((g.shown_rows, g.cols, g.shown_cols), (1, 2, 2));
        assert_eq!(g.full_h, 34.0 + 96.0 + 8.0);
        // 3-6: dos filas; más: tres. El ancho crece con las
        // columnas y el alto se queda en las filas.
        let g = grid(6, true, 0, 0);
        assert_eq!((g.shown_rows, g.cols), (2, 3));
        assert_eq!(g.w, 3.0 * 84.0 + 16.0);
        let g = grid(12, true, 0, 0);
        assert_eq!((g.shown_rows, g.cols, g.shown_cols), (3, 4, 4));
        assert_eq!(g.w, 4.0 * 84.0 + 16.0);
        assert_eq!(g.full_h, 34.0 + 3.0 * 96.0 + 8.0);
        // La misma categoría en vertical es más estrecha y alta.
        let v = grid(12, false, 0, 0);
        assert!(g.w > v.w && g.full_h < v.full_h);
        // Filas a mano: una fila larga con todo.
        let g = grid(12, true, 0, 1);
        assert_eq!((g.shown_rows, g.cols), (1, 12));
        // Columnas a mano: se ven esas y el resto hace scroll
        // horizontal (la rejilla completa no cambia).
        let g = grid(12, true, 2, 0);
        assert_eq!((g.cols, g.shown_cols), (4, 2));
        assert_eq!(g.w, 2.0 * 84.0 + 16.0);
        // Sin salirse de la pantalla a lo ancho.
        let g = fence_grid(60, true, 0, 1, (84.0, 96.0), 34.0, 8.0, 150.0, 500.0, 900.0);
        assert!(g.w <= 500.0, "{}", g.w);
        assert!(g.shown_cols < g.cols);
    }

    #[test]
    fn ambas_orientaciones_expandir_es_overlay_desde_la_pestana() {
        // La pestaña colapsada reserva (w, head) en ambas; el
        // overlay crece hacia abajo desde el mismo sitio y al
        // colapsar vuelve exacto (0.7.8, una sola expandida).
        for horizontal in [false, true] {
            let g = grid(12, horizontal, 0, 0);
            let anchor = Rect::new(100.0, 50.0, g.w, 34.0);
            let open = fence_overlay_rect(anchor, g.full_h, 1000.0);
            assert_eq!((open.x, open.y, open.w), (anchor.x, anchor.y, anchor.w));
            assert_eq!(open.h, g.full_h);
            assert_eq!(fence_overlay_rect(anchor, anchor.h, 1000.0), anchor);
        }
    }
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

    #[test]
    fn expandida_hacia_los_cuatro_lados_desde_su_pestana() {
        let limits = Rect::new(0.0, 0.0, 1600.0, 900.0);
        // Abajo: el de siempre, mismo x/y/ancho.
        let anchor = Rect::new(100.0, 50.0, 300.0, 38.0);
        assert_eq!(
            fence_overlay_rect_dir(anchor, 300.0, 420.0, FenceExpand::Down, limits),
            Rect::new(100.0, 50.0, 300.0, 420.0)
        );
        // Arriba: crece desde el borde inferior de la pestaña.
        let anchor = Rect::new(100.0, 800.0, 300.0, 38.0);
        assert_eq!(
            fence_overlay_rect_dir(anchor, 300.0, 420.0, FenceExpand::Up, limits),
            Rect::new(100.0, 418.0, 300.0, 420.0)
        );
        // Derecha: pestaña estrecha, la caja crece a la derecha
        // desde su borde izquierdo.
        let anchor = Rect::new(100.0, 50.0, 160.0, 38.0);
        assert_eq!(
            fence_overlay_rect_dir(anchor, 300.0, 420.0, FenceExpand::Right, limits),
            Rect::new(100.0, 50.0, 300.0, 420.0)
        );
        // Izquierda: crece a la izquierda desde su borde derecho.
        let anchor = Rect::new(1200.0, 50.0, 160.0, 38.0);
        assert_eq!(
            fence_overlay_rect_dir(anchor, 300.0, 420.0, FenceExpand::Left, limits),
            Rect::new(1060.0, 50.0, 300.0, 420.0)
        );
        // El valor guardado manda; lo demás es abajo.
        assert_eq!(FenceExpand::from_config("up"), FenceExpand::Up);
        assert_eq!(FenceExpand::from_config("left"), FenceExpand::Left);
        assert_eq!(FenceExpand::from_config("right"), FenceExpand::Right);
        assert_eq!(FenceExpand::from_config("down"), FenceExpand::Down);
        assert_eq!(FenceExpand::from_config(""), FenceExpand::Down);
        assert_eq!(FenceExpand::from_config("diagonal"), FenceExpand::Down);
    }

    #[test]
    fn expandida_no_se_sale_de_la_pantalla_en_ningun_lado() {
        let limits = Rect::new(10.0, 10.0, 1580.0, 880.0);
        let dentro = |r: Rect| {
            r.x >= limits.x
                && r.y >= limits.y
                && r.right() <= limits.right()
                && r.bottom() <= limits.bottom()
        };
        // Abajo cerca del borde inferior: recortada (scroll).
        let r = fence_overlay_rect_dir(
            Rect::new(100.0, 800.0, 300.0, 38.0),
            300.0,
            420.0,
            FenceExpand::Down,
            limits,
        );
        assert!(dentro(r) && r.bottom() == limits.bottom(), "{r:?}");
        // Arriba cerca del borde superior: recortada.
        let r = fence_overlay_rect_dir(
            Rect::new(100.0, 60.0, 300.0, 38.0),
            300.0,
            420.0,
            FenceExpand::Up,
            limits,
        );
        assert!(dentro(r) && r.y == limits.y, "{r:?}");
        // Derecha cerca del borde derecho: se desplaza lo justo
        // para caber entera, sin recortar el contenido.
        let r = fence_overlay_rect_dir(
            Rect::new(1400.0, 50.0, 160.0, 38.0),
            300.0,
            420.0,
            FenceExpand::Right,
            limits,
        );
        assert!(dentro(r) && r.w == 300.0 && r.right() == limits.right(), "{r:?}");
        // Izquierda cerca del borde izquierdo: igual.
        let r = fence_overlay_rect_dir(
            Rect::new(40.0, 50.0, 160.0, 38.0),
            300.0,
            420.0,
            FenceExpand::Left,
            limits,
        );
        assert!(dentro(r) && r.w == 300.0 && r.x == limits.x, "{r:?}");
        // Más ancha que la zona útil: recortada a ella.
        let r = fence_overlay_rect_dir(
            Rect::new(100.0, 50.0, 160.0, 38.0),
            2000.0,
            420.0,
            FenceExpand::Right,
            limits,
        );
        assert!(dentro(r) && r.w == limits.w, "{r:?}");
        // Cerca de la esquina inferior expandiendo a un lado:
        // el alto también se recorta.
        let r = fence_overlay_rect_dir(
            Rect::new(100.0, 800.0, 160.0, 38.0),
            300.0,
            420.0,
            FenceExpand::Right,
            limits,
        );
        assert!(dentro(r) && r.bottom() == limits.bottom(), "{r:?}");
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
