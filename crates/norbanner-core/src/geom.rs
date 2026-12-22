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
/// una sola a la vez). 0.8.0: si en el lado elegido no cabe
/// entera pero sí cabe en la pantalla, la caja se desplaza lo
/// justo (clamp) para mostrar TODOS los iconos en vez de
/// recortarse contra el borde; solo se recorta —con scroll
/// interno visible— si es más ancha/alta que la zona útil.
/// Al colapsar vuelve a ser exactamente `anchor`.
///
/// 0.8.1: cero desplazamiento al expandir/colapsar. El borde
/// anclado de la pestaña queda exacto en las cuatro
/// direcciones (abajo/derecha: su esquina superior izquierda;
/// arriba: su borde inferior; izquierda: su borde derecho),
/// también con la pestaña pegada al borde de la zona útil:
/// los límites efectivos incluyen la propia pestaña, así el
/// clamp nunca la empuja hacia dentro (antes una pestaña en
/// el borde bajaba el pad de la zona útil al expandirse).
/// Solo si la caja entera no cabe físicamente desde el ancla
/// se desplaza lo mínimo para caber en pantalla, como en
/// 0.8.0.
#[must_use]
pub fn fence_overlay_rect_dir(
    anchor: Rect,
    full_w: f32,
    full_h: f32,
    dir: FenceExpand,
    limits: Rect,
) -> Rect {
    // 0.8.1: los límites efectivos incluyen la pestaña: si
    // está en el borde (o incluso fuera de la zona útil,
    // colocada a mano), expandir no la empuja hacia dentro.
    let limits = Rect::new(
        limits.x.min(anchor.x),
        limits.y.min(anchor.y),
        limits.right().max(anchor.right()) - limits.x.min(anchor.x),
        limits.bottom().max(anchor.bottom()) - limits.y.min(anchor.y),
    );
    // Tamaño completo, recortado solo a la zona útil (nunca
    // menor que la pestaña: expandirse no encoge).
    let w = full_w.max(anchor.w).min(limits.w.max(anchor.w));
    let h = full_h.max(anchor.h).min(limits.h.max(anchor.h));
    let (mut x, mut y) = match dir {
        FenceExpand::Down | FenceExpand::Right => (anchor.x, anchor.y),
        FenceExpand::Up => (anchor.x, anchor.bottom() - h),
        FenceExpand::Left => (anchor.right() - w, anchor.y),
    };
    // Clamp a la pantalla desplazando, sin recortar el tamaño:
    // así una pestaña cerca del borde inferior expandiendo
    // hacia abajo sube lo justo y se ven todos los iconos.
    x = x.clamp(limits.x, (limits.right() - w).max(limits.x));
    y = y.clamp(limits.y, (limits.bottom() - h).max(limits.y));
    Rect::new(x, y, w, h)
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
    /// Ancho de la caja cuando se muestra entera.
    pub w: f32,
    /// Alto cuando se muestra entera (el overlay al expandirse).
    pub full_h: f32,
}

/// Rejilla de una categoría con `n` iconos que muestra TODOS
/// al expandirse siempre que quepan físicamente en la zona
/// útil (`max_w` x `max_h`).
///
/// 0.8.1: si el usuario eligió columnas en el menú
/// «Columnas» (`columns > 0`), ese número es EXACTO en las
/// dos orientaciones (es el mismo menú y el mismo valor
/// guardado para vertical y horizontal): la rejilla tiene
/// `columns` columnas y `ceil(n / columns)` filas, y la caja
/// crece a lo alto hasta mostrarlas todas. Nunca se cambia
/// el número elegido por «optimizar» la rejilla (el fallo de
/// la 0.8.0: horizontal con 3 columnas elegidas enseñaba 5,
/// porque en horizontal `columns` se ignoraba y mandaban
/// las filas automáticas). `rows` guardado (arrastre de la
/// esquina) ya no manda sobre las columnas elegidas.
///
/// Solo con `columns == 0` («Automático») la forma sale de
/// cuántos iconos hay (0.8.0): vertical prefiere 1-3
/// columnas y añade columnas si a lo alto no caben todos;
/// horizontal prefiere 1-3 filas (o las `rows` del arrastre)
/// y añade filas si a lo ancho no caben.
///
/// Si ni usando toda la zona útil caben todos (con las
/// columnas exactas, más filas de las que da la pantalla, o
/// columnas más anchas que la pantalla), `shown_cols`/
/// `shown_rows` es lo que se ve y queda scroll interno
/// visible en el eje que desborda (ver `draw_fence`), nunca
/// un recorte en silencio ni otro número de columnas.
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
    // Cuántas columnas/filas de iconos caben en la zona útil.
    let fit_cols = ((max_w - pad * 2.0) / cell.0).floor().max(1.0) as u32;
    let fit_rows = ((max_h - head - pad) / cell.1).floor().max(1.0) as u32;
    if columns > 0 {
        // 0.8.1: columnas elegidas exactas, en ambas
        // orientaciones; las filas salen de cuántos iconos
        // hay y la caja crece a lo alto para enseñarlos
        // todos. Solo si la pantalla no da para ese alto (o
        // para ese ancho) se ve una parte, con scroll.
        let cols = columns;
        let total_rows = n.div_ceil(cols as usize) as u32;
        let shown_cols = cols.min(fit_cols).max(1);
        let shown_rows = total_rows.min(fit_rows).max(1);
        let w = (shown_cols as f32 * cell.0 + pad * 2.0)
            .max(min_w)
            .min(max_w.max(min_w));
        let full_h = (head + shown_rows as f32 * cell.1 + pad).min(max_h.max(head + cell.1));
        return FenceGrid {
            cols,
            shown_cols,
            shown_rows,
            w,
            full_h,
        };
    }
    if horizontal {
        let pref_rows = if rows > 0 {
            rows
        } else {
            match n {
                1..=2 => 1,
                3..=6 => 2,
                _ => 3,
            }
        };
        // Filas necesarias para que a lo ancho quepan todos.
        let need_rows = n.div_ceil(fit_cols as usize) as u32;
        let shown_rows = pref_rows.max(need_rows).min(fit_rows).max(1);
        let cols = n.div_ceil(shown_rows as usize) as u32;
        let shown_cols = cols.min(fit_cols).max(1);
        let w = (shown_cols as f32 * cell.0 + pad * 2.0)
            .max(min_w)
            .min(max_w.max(min_w));
        let full_h = (head + shown_rows as f32 * cell.1 + pad).min(max_h.max(head + cell.1));
        FenceGrid {
            cols,
            shown_cols,
            shown_rows,
            w,
            full_h,
        }
    } else {
        let pref_cols = if columns > 0 {
            columns.max(1)
        } else {
            (match n {
                1..=2 => n,
                3..=6 => 2,
                _ => 3,
            }) as u32
        };
        // Columnas necesarias para que a lo alto quepan todos.
        let need_cols = n.div_ceil(fit_rows as usize) as u32;
        let cols = pref_cols.max(need_cols).min(fit_cols).max(1);
        let total_rows = n.div_ceil(cols as usize) as u32;
        let shown_rows = total_rows.min(fit_rows).max(1);
        let w = (cols as f32 * cell.0 + pad * 2.0)
            .max(min_w)
            .min(max_w.max(min_w));
        let full_h = (head + shown_rows as f32 * cell.1 + pad).min(max_h.max(head + cell.1));
        FenceGrid {
            cols,
            shown_cols: cols,
            shown_rows,
            w,
            full_h,
        }
    }
}

/// 0.8.2: rect de un icono dentro de la caja de su categoría
/// (el icono `k` va en la columna `k % cols`, fila
/// `k / cols`), con el desplazamiento de scroll ya aplicado.
/// Una sola fórmula para dibujar y para probar la geometría
/// final: si el test dice que entran 17, el dibujo usa los
/// mismos rects.
#[must_use]
pub fn fence_icon_rect(
    rect: Rect,
    k: usize,
    cols: u32,
    cell: (f32, f32),
    head: f32,
    pad: f32,
    offset: (f32, f32),
) -> Rect {
    let cols = cols.max(1);
    let (c, r) = ((k as u32 % cols) as f32, (k as u32 / cols) as f32);
    Rect::new(
        rect.x + pad + c * cell.0 - offset.0,
        rect.y + head + r * cell.1 - offset.1,
        cell.0,
        cell.1,
    )
}

/// 0.8.2: si un icono se dibuja entero dentro de su caja.
/// La tolerancia de medio píxel es la causa raíz de un fallo
/// real: con tamaños de icono no enteros (escala/DPI), el
/// borde derecho de la última columna y el de la caja se
/// calculan por caminos distintos (`pad + cols*cell` contra
/// `cols*cell + pad*2 - pad`) y el redondeo en coma
/// flotante dejaba el icono unas milésimas fuera: la caja
/// era de 3 columnas pero la tercera columna no se dibujaba
/// (17 iconos, 3 columnas elegidas, se veían 12). Medio
/// píxel no deja ver ningún icono a medias de verdad: el
/// siguiente icono empieza una celda entera más allá.
#[must_use]
pub fn fence_icon_visible(rect: Rect, icon: Rect, head: f32, pad: f32) -> bool {
    const TOL: f32 = 0.5;
    icon.x >= rect.x + pad - TOL
        && icon.right() <= rect.right() - pad + TOL
        && icon.y >= rect.y + head - TOL
        && icon.bottom() <= rect.bottom() - pad + TOL
}

/// 0.8.2: la geometría FINAL de una categoría expandida: el
/// rect que de verdad se dibuja (no solo la rejilla lógica),
/// cuántos iconos entran enteros en él y si hace falta
/// scroll en cada eje.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FenceFinal {
    pub rect: Rect,
    pub cols: u32,
    pub total_rows: u32,
    pub visible: usize,
    pub scroll_x: bool,
    pub scroll_y: bool,
}

/// 0.8.2: caja expandida como overlay desde su pestaña
/// `anchor` hacia `dir`, dentro de `limits` (la zona útil
/// entera, sin restarle el relleno otra vez: restarlo dos
/// veces —al pedir la rejilla y dentro de ella— recortaba
/// una columna que físicamente sí cabía en pantalla).
///
/// Garantía: con columnas elegidas (`columns > 0`), si el
/// ancho de esas columnas y el alto de sus filas caben en
/// `limits`, el rect final mide al menos eso y se ven TODOS
/// los iconos, en ambas orientaciones y direcciones, con la
/// pestaña anclada exacta (solo se desplaza el mínimo si la
/// caja entera no cabe desde el ancla). Scroll solo si la
/// caja de las columnas elegidas es más ancha/alta que la
/// zona útil.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn fence_final_rect(
    n: usize,
    horizontal: bool,
    columns: u32,
    rows: u32,
    cell: (f32, f32),
    head: f32,
    pad: f32,
    min_w: f32,
    anchor: Rect,
    dir: FenceExpand,
    limits: Rect,
) -> FenceFinal {
    let grid = fence_grid(
        n,
        horizontal,
        columns,
        rows,
        cell,
        head,
        pad,
        min_w,
        limits.w,
        limits.h,
    );
    let rect = fence_overlay_rect_dir(anchor, grid.w, grid.full_h, dir, limits);
    let visible = (0..n)
        .filter(|&k| {
            fence_icon_visible(
                rect,
                fence_icon_rect(rect, k, grid.cols, cell, head, pad, (0.0, 0.0)),
                head,
                pad,
            )
        })
        .count();
    let total_rows = n.max(1).div_ceil(grid.cols.max(1) as usize) as u32;
    FenceFinal {
        rect,
        cols: grid.cols,
        total_rows,
        visible,
        scroll_x: grid.shown_cols < grid.cols,
        scroll_y: grid.shown_rows < total_rows,
    }
}

/// 0.8.2: una tarjeta del panel/dashboard con su tamaño
/// natural. `w`/`h` es el tamaño de siempre; `min_w`/`min_h`
/// el mínimo legible por debajo del cual nunca se aplasta;
/// `flexible` (clima/perfil) puede crecer a lo ancho para
/// rellenar su fila; `side_column` (música) va en la columna
/// derecha a todo el alto, como siempre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DashCard {
    pub w: f32,
    pub h: f32,
    pub min_w: f32,
    pub min_h: f32,
    pub flexible: bool,
    pub side_column: bool,
}

/// 0.8.2: reacomodo del panel por tarjetas. La 0.8.1 ponía
/// las tarjetas visibles en huecos POSICIONALES (fila
/// superior, fila inferior, columna derecha): al apagar el
/// reloj, el calendario caía en el hueco estrecho del reloj
/// y sus números se solapaban ilegibles. Ahora cada tarjeta
/// conserva su tamaño natural y las filas se reacomodan:
///
/// - Las principales fluyen en orden por filas de ancho
///   máximo `main_w` (el ancho de siempre sin la columna
///   derecha). Una fila tiene el alto de su primera tarjeta;
///   entra quien no sea más alto que la fila y quepa a lo
///   ancho con su tamaño natural; si no, fila nueva. Así,
///   con todo visible en el orden de siempre, el panel es
///   exacto el de antes (clima+perfil arriba,
///   reloj+calendario+medidores abajo, música a la derecha).
/// - Ninguna tarjeta baja de su mínimo: una más ancha que
///   `main_w` va sola en su fila y el panel crece.
/// - La flexible de cada fila crece para rellenar el hueco
///   que deje una tarjeta apagada; si no hay flexible, el
///   hueco queda vacío y el panel encoge a lo que ocupan
///   las filas (nunca se estira una tarjeta fija).
/// - La columna derecha va pegada a las filas, a todo el
///   alto del panel (si las filas crecen más que ella, se
///   estira; nunca encoge bajo su alto natural).
///
/// Devuelve el rect de cada tarjeta (en el orden de entrada,
/// origen 0,0) y el tamaño total del contenido.
#[must_use]
pub fn dashboard_layout(cards: &[DashCard], main_w: f32, gap: f32) -> (Vec<Rect>, (f32, f32)) {
    let mut rects = vec![Rect::default(); cards.len()];
    // Filas de las tarjetas principales: índices por fila.
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut row_w = 0.0_f32;
    let mut row_h = 0.0_f32;
    for (i, card) in cards.iter().enumerate() {
        if card.side_column {
            continue;
        }
        let w = card.w.max(card.min_w);
        let h = card.h.max(card.min_h);
        let fits = !rows.is_empty()
            && h <= row_h + 0.5
            && row_w + gap + w <= main_w + 0.5;
        if fits {
            row_w += gap + w;
            if let Some(row) = rows.last_mut() {
                row.push(i);
            }
        } else {
            rows.push(vec![i]);
            row_w = w;
            row_h = h;
        }
    }
    // Ancho real del bloque principal: la fila más ancha. Las
    // flexibles rellenan hasta ahí, no hasta `main_w`, para
    // que el panel encoja al apagar tarjetas.
    let natural_w = |row: &[usize]| -> f32 {
        row.iter()
            .map(|&i| cards[i].w.max(cards[i].min_w))
            .sum::<f32>()
            + gap * row.len().saturating_sub(1) as f32
    };
    let block_w = rows.iter().map(|row| natural_w(row)).fold(0.0, f32::max);
    let mut y = 0.0_f32;
    for row in &rows {
        let h = cards[row[0]].h.max(cards[row[0]].min_h);
        let leftover = (block_w - natural_w(row)).max(0.0);
        let grow_at = row.iter().rposition(|&i| cards[i].flexible);
        let mut x = 0.0_f32;
        for (pos, &i) in row.iter().enumerate() {
            let card = cards[i];
            let mut w = card.w.max(card.min_w);
            if grow_at == Some(pos) {
                w += leftover;
            }
            rects[i] = Rect::new(x, y, w, card.h.max(card.min_h));
            x += w + gap;
        }
        y += h + gap;
    }
    let main_h = if rows.is_empty() { 0.0 } else { y - gap };
    // Columna derecha (la música): pegada al bloque, a todo
    // el alto; sin bloque principal, sola en el origen.
    let mut total_w = block_w;
    let mut total_h = main_h;
    let mut side_y = 0.0_f32;
    for (i, card) in cards.iter().enumerate() {
        if !card.side_column {
            continue;
        }
        let w = card.w.max(card.min_w);
        let h = card.h.max(card.min_h);
        let x = if block_w > 0.0 { block_w + gap } else { 0.0 };
        // Una sola tarjeta lateral se estira al alto del
        // bloque si este creció; nunca encoge.
        let drawn_h = if side_y == 0.0 { h.max(main_h) } else { h };
        rects[i] = Rect::new(x, side_y, w, drawn_h);
        side_y += drawn_h + gap;
        total_w = total_w.max(x + w);
        total_h = total_h.max(side_y - gap);
    }
    (rects, (total_w, total_h))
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
        // 0.8.0: las columnas a mano son la forma preferida,
        // no un recorte: las filas guardadas ya no esconden
        // iconos, se ven los 12 (4 columnas x 3 filas).
        let g = grid(12, false, 4, 2);
        assert_eq!((g.cols, g.shown_rows), (4, 3));
        // 0.8.0: 60 iconos ya no se recortan a lo alto: la
        // caja crece a lo ancho (8 columnas x 8 filas) y
        // entran todos sin pasar de la pantalla.
        let g = grid(60, false, 0, 0);
        assert!(
            g.shown_cols * g.shown_rows >= 60 && g.full_h <= 900.0,
            "{g:?}"
        );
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
        // 0.8.1: en horizontal las columnas elegidas también
        // son exactas (antes se ignoraban y salían 4): 2
        // columnas x 6 filas, con los 12 a la vista.
        let g = grid(12, true, 2, 0);
        assert_eq!((g.cols, g.shown_cols, g.shown_rows), (2, 2, 6));
        assert_eq!(g.w, 2.0 * 84.0 + 16.0);
        assert_eq!(g.full_h, 34.0 + 6.0 * 96.0 + 8.0);
        // Sin salirse de la pantalla a lo ancho.
        let g = fence_grid(60, true, 0, 1, (84.0, 96.0), 34.0, 8.0, 150.0, 500.0, 900.0);
        assert!(g.w <= 500.0, "{}", g.w);
        assert!(g.shown_cols < g.cols);
    }

    #[test]
    fn juegos_17_se_ven_todos_en_ambas_orientaciones() {
        // El caso de Tony: Juegos con 17 iconos enseñaba 12.
        // Con 3 columnas elegidas (y 4 filas guardadas del
        // arrastre, que ya no mandan) o en auto, en vertical
        // y en horizontal entran los 17 sin scroll en una
        // pantalla amplia.
        for (horizontal, columns, rows) in
            [(false, 0, 0), (false, 3, 4), (true, 0, 0), (true, 3, 4)]
        {
            let g = grid(17, horizontal, columns, rows);
            assert!(
                g.shown_cols * g.shown_rows >= 17,
                "horizontal={horizontal} cols={} shown={}x{}",
                g.cols,
                g.shown_cols,
                g.shown_rows
            );
            assert_eq!(g.shown_cols, g.cols, "sin scroll horizontal");
        }
        // Vertical auto: 3 columnas x 6 filas.
        let g = grid(17, false, 0, 0);
        assert_eq!((g.cols, g.shown_rows), (3, 6));
        // Horizontal auto: 3 filas x 6 columnas.
        let g = grid(17, true, 0, 0);
        assert_eq!((g.shown_rows, g.cols), (3, 6));
    }

    #[test]
    fn columnas_elegidas_exactas_en_ambas_orientaciones() {
        // El caso de Tony en 0.8.0: horizontal con 3 columnas
        // configuradas enseñaba 5 columnas y 15 de 17 iconos.
        // 0.8.1: 3 columnas exactas, ceil(17/3) = 6 filas y
        // los 17 visibles, en horizontal y en vertical.
        for horizontal in [true, false] {
            let g = grid(17, horizontal, 3, 4);
            assert_eq!(
                (g.cols, g.shown_cols, g.shown_rows),
                (3, 3, 6),
                "horizontal={horizontal}"
            );
            assert!(g.shown_cols * g.shown_rows >= 17);
            assert_eq!(g.w, 3.0 * 84.0 + 16.0);
            assert_eq!(g.full_h, 34.0 + 6.0 * 96.0 + 8.0);
        }
        // Otros n/columnas: las filas siempre son
        // ceil(n/columnas) y entran todos.
        for (n, columns, rows) in [
            (1, 3, 1),
            (5, 5, 1),
            (10, 4, 3),
            (17, 5, 4),
            (17, 1, 17),
            (20, 4, 5),
        ] {
            for horizontal in [true, false] {
                // Pantalla alta de sobra para las 17 filas.
                let g = fence_grid(
                    n,
                    horizontal,
                    columns,
                    0,
                    (84.0, 96.0),
                    34.0,
                    8.0,
                    150.0,
                    1800.0,
                    2400.0,
                );
                assert_eq!(
                    (g.cols, g.shown_cols, g.shown_rows),
                    (columns, columns, rows),
                    "n={n} columnas={columns} horizontal={horizontal}"
                );
                assert!(g.shown_cols * g.shown_rows >= n as u32);
            }
        }
        // Si la pantalla no da para el alto de las columnas
        // exactas, las columnas NO cambian: se ven menos
        // filas y queda scroll vertical (shown < total).
        let g = fence_grid(
            17,
            true,
            3,
            0,
            (84.0, 96.0),
            34.0,
            8.0,
            150.0,
            1800.0,
            400.0,
        );
        assert_eq!((g.cols, g.shown_cols), (3, 3));
        assert!(g.shown_rows < 6 && g.full_h <= 400.0, "{g:?}");
        // Y si no da para el ancho, igual: la rejilla sigue
        // siendo de 3 columnas y se ve una parte (scroll
        // horizontal), nunca otra rejilla «optimizada».
        let g = fence_grid(
            17,
            false,
            3,
            0,
            (84.0, 96.0),
            34.0,
            8.0,
            150.0,
            200.0,
            900.0,
        );
        assert_eq!(g.cols, 3);
        assert!(g.shown_cols < 3 && g.w <= 200.0, "{g:?}");
    }

    #[test]
    fn si_el_alto_no_da_crece_a_lo_ancho_y_viceversa() {
        // Pantalla baja (max_h 400: caben 3 filas): en vertical
        // se añaden columnas hasta que los 17 entran.
        let g = fence_grid(
            17,
            false,
            0,
            0,
            (84.0, 96.0),
            34.0,
            8.0,
            150.0,
            1800.0,
            400.0,
        );
        assert_eq!(g.shown_rows, 3);
        assert!(g.cols >= 6 && g.shown_cols * g.shown_rows >= 17, "{g:?}");
        assert!(g.full_h <= 400.0);
        // Pantalla estrecha (max_w 400: caben 4 columnas): en
        // horizontal se añaden filas hasta que entran.
        let g = fence_grid(17, true, 0, 0, (84.0, 96.0), 34.0, 8.0, 150.0, 400.0, 900.0);
        assert_eq!(g.shown_cols, 4);
        assert!(
            g.shown_rows >= 5 && g.shown_cols * g.shown_rows >= 17,
            "{g:?}"
        );
        assert!(g.w <= 400.0);
        // Si ni con toda la zona útil caben, queda scroll
        // (shown < total), nunca un recorte en silencio: el
        // scroll se dibuja (draw_fence) y la rueda lo mueve.
        let g = fence_grid(
            200,
            false,
            0,
            0,
            (84.0, 96.0),
            34.0,
            8.0,
            150.0,
            400.0,
            400.0,
        );
        assert!(g.shown_cols * g.shown_rows < 200, "{g:?}");
        let g = fence_grid(
            200,
            true,
            0,
            0,
            (84.0, 96.0),
            34.0,
            8.0,
            150.0,
            400.0,
            400.0,
        );
        assert!(g.shown_cols * g.shown_rows < 200, "{g:?}");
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
    fn pestana_anclada_cero_desplazamiento_al_expandir() {
        // 0.8.1: la categoría se movía ligeramente hacia
        // abajo al expandirse. El borde anclado queda exacto
        // en las cuatro direcciones y en ambas orientaciones
        // (pestaña horizontal ancha y tira vertical estrecha),
        // también pegada al borde de la zona útil.
        let limits = Rect::new(0.0, 0.0, 1600.0, 900.0);
        for anchor in [
            Rect::new(0.0, 0.0, 300.0, 38.0),   // horizontal, esquina
            Rect::new(8.0, 8.0, 300.0, 38.0),   // horizontal, con pad
            Rect::new(0.0, 0.0, 34.0, 180.0),   // tira vertical, esquina
            Rect::new(400.0, 300.0, 300.0, 38.0),
            Rect::new(400.0, 300.0, 34.0, 180.0),
        ] {
            let down = fence_overlay_rect_dir(anchor, 300.0, 420.0, FenceExpand::Down, limits);
            assert_eq!((down.x, down.y), (anchor.x, anchor.y), "down {anchor:?}");
            let right = fence_overlay_rect_dir(anchor, 300.0, 420.0, FenceExpand::Right, limits);
            assert_eq!((right.x, right.y), (anchor.x, anchor.y), "right {anchor:?}");
            // Arriba/izquierda desde una pestaña donde la caja
            // cabe en esa dirección: borde anclado exacto. (Si
            // no cabe físicamente desde el ancla, el clamp de
            // 0.8.0 desplaza lo mínimo para caber en pantalla:
            // es el único desplazamiento posible.)
            let anchor_up = Rect::new(anchor.x, 600.0, anchor.w, anchor.h);
            let up = fence_overlay_rect_dir(anchor_up, 300.0, 420.0, FenceExpand::Up, limits);
            assert_eq!(
                (up.x, up.bottom()),
                (anchor_up.x, anchor_up.bottom()),
                "up {anchor_up:?}"
            );
            let anchor_left = Rect::new(900.0, anchor.y, anchor.w, anchor.h);
            let left =
                fence_overlay_rect_dir(anchor_left, 300.0, 420.0, FenceExpand::Left, limits);
            assert_eq!(
                (left.right(), left.y),
                (anchor_left.right(), anchor_left.y),
                "left {anchor_left:?}"
            );
            // Colapsar es volver al ancla exacta: expandir con
            // el tamaño de la pestaña no mueve nada.
            for dir in [
                FenceExpand::Down,
                FenceExpand::Up,
                FenceExpand::Left,
                FenceExpand::Right,
            ] {
                assert_eq!(
                    fence_overlay_rect_dir(anchor, anchor.w, anchor.h, dir, limits),
                    anchor,
                    "{dir:?} {anchor:?}"
                );
            }
        }
        // Pestaña colocada a mano fuera de la zona útil (sobre
        // la barra): expandir hacia abajo no la baja.
        let anchor = Rect::new(100.0, -20.0, 300.0, 38.0);
        let down = fence_overlay_rect_dir(anchor, 300.0, 420.0, FenceExpand::Down, limits);
        assert_eq!((down.x, down.y), (100.0, -20.0));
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
        // 0.8.0: abajo cerca del borde inferior ya no se
        // recorta: sube lo justo (clamp) y cabe entera, con
        // todos los iconos; la pestaña no se mueve en el layout.
        let r = fence_overlay_rect_dir(
            Rect::new(100.0, 800.0, 300.0, 38.0),
            300.0,
            420.0,
            FenceExpand::Down,
            limits,
        );
        assert!(
            dentro(r) && r.h == 420.0 && r.bottom() == limits.bottom(),
            "{r:?}"
        );
        // Arriba cerca del borde superior: baja lo justo.
        let r = fence_overlay_rect_dir(
            Rect::new(100.0, 60.0, 300.0, 38.0),
            300.0,
            420.0,
            FenceExpand::Up,
            limits,
        );
        assert!(dentro(r) && r.h == 420.0 && r.y == limits.y, "{r:?}");
        // Derecha cerca del borde derecho: se desplaza lo justo
        // para caber entera, sin recortar el contenido.
        let r = fence_overlay_rect_dir(
            Rect::new(1400.0, 50.0, 160.0, 38.0),
            300.0,
            420.0,
            FenceExpand::Right,
            limits,
        );
        assert!(
            dentro(r) && r.w == 300.0 && r.right() == limits.right(),
            "{r:?}"
        );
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
        // el alto también se desplaza para caber entero.
        let r = fence_overlay_rect_dir(
            Rect::new(100.0, 800.0, 160.0, 38.0),
            300.0,
            420.0,
            FenceExpand::Right,
            limits,
        );
        assert!(
            dentro(r) && r.h == 420.0 && r.bottom() == limits.bottom(),
            "{r:?}"
        );
        // Pestaña vertical estrecha (0.8.0) expandiendo a la
        // derecha: la caja nace en su borde izquierdo y cabe
        // entera; hacia la izquierda, en su borde derecho.
        let tab = Rect::new(100.0, 50.0, 34.0, 180.0);
        assert_eq!(
            fence_overlay_rect_dir(tab, 300.0, 420.0, FenceExpand::Right, limits),
            Rect::new(100.0, 50.0, 300.0, 420.0)
        );
        let tab = Rect::new(1400.0, 50.0, 34.0, 180.0);
        assert_eq!(
            fence_overlay_rect_dir(tab, 300.0, 420.0, FenceExpand::Left, limits),
            Rect::new(1134.0, 50.0, 300.0, 420.0)
        );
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
            let panel_w = thumbnail_panel_width(
                136.0 * density,
                44.0 * density * 0.6,
                12.0 * density,
                8.0 * density,
                12.0 * density,
            );
            let (row, thumb, close, _) = layout(WindowRowMode::Thumbnail, density, panel_w);
            assert!(
                close.x >= row.x && close.right() <= row.right(),
                "density {density}"
            );
            assert!(close.right() <= panel_w, "density {density}");
            assert!((close.center().1 - row.center().1).abs() < 0.01);
            // No overlap with the thumbnail, with the medium gap between.
            assert!(
                close.x >= thumb.right() + 12.0 * density - 0.01,
                "density {density}: close {} thumb {}",
                close.x,
                thumb.right()
            );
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
            assert!(
                (row.right() - close.right() - 8.0).abs() < 0.01,
                "{mode:?} close at pad_small from edge"
            );
            assert!((close.center().1 - row.center().1).abs() < 0.01);
        }
    }
}

#[cfg(test)]
mod geometria_final_082_tests {
    use super::*;

    // El caso exacto de Tony (2026-12-22, sobre la 0.8.1):
    // categoría Juegos, 17 iconos, 3 columnas configuradas,
    // se veían 2 columnas y 12 iconos. La geometría FINAL de
    // la caja (no solo la rejilla lógica) debe medir 3
    // celdas + rellenos de ancho y 6 filas de alto, con los
    // 17 visibles, en ambas orientaciones, las cuatro
    // direcciones y con la pestaña en cualquier sitio.
    #[test]
    fn juegos_17_iconos_3_columnas_caja_final_completa() {
        let limits = Rect::new(8.0, 8.0, 1520.0, 1000.0);
        // Escalas de icono: pequeña, mediana, grande y una
        // personalizada no entera (la que destapaba el
        // redondeo que se comía la última columna).
        for size in [32.0_f32, 46.0, 64.0, 50.0, 37.0] {
            let scale = size / 46.0;
            let cell = (84.0 * scale, 96.0 * scale);
            let head = 34.0 * scale.max(0.75);
            let pad = 8.0 * scale.max(0.75);
            let min_w = (150.0 * scale).max(120.0);
            for horizontal in [false, true] {
                for dir in [
                    FenceExpand::Down,
                    FenceExpand::Up,
                    FenceExpand::Left,
                    FenceExpand::Right,
                ] {
                    // Pestaña colapsada: vertical estrecha o
                    // horizontal ancha, en esquinas y centro.
                    for anchor in [
                        Rect::new(8.0, 8.0, head, 220.0),
                        Rect::new(1494.0, 8.0, head, 220.0),
                        Rect::new(8.0, 622.0, 268.0, head),
                        Rect::new(1260.0, 814.0, 268.0, head),
                        Rect::new(700.0, 400.0, head, 220.0),
                    ] {
                        let fin = fence_final_rect(
                            17, horizontal, 3, 0, cell, head, pad, min_w, anchor, dir, limits,
                        );
                        assert_eq!(fin.cols, 3, "size={size} horiz={horizontal} dir={dir:?}");
                        assert_eq!(fin.total_rows, 6);
                        assert!(
                            fin.rect.w >= 3.0 * cell.0 + pad * 2.0 - 0.5,
                            "ancho final {} < 3 celdas {} (size={size} horiz={horizontal} dir={dir:?} anchor={anchor:?})",
                            fin.rect.w,
                            3.0 * cell.0 + pad * 2.0
                        );
                        assert!(
                            fin.rect.h >= head + 6.0 * cell.1 + pad - 0.5,
                            "alto final {} < 6 filas (size={size} horiz={horizontal} dir={dir:?})",
                            fin.rect.h
                        );
                        assert_eq!(
                            fin.visible, 17,
                            "visibles (size={size} horiz={horizontal} dir={dir:?} anchor={anchor:?} rect={:?})",
                            fin.rect
                        );
                        assert!(!fin.scroll_x && !fin.scroll_y, "sin scroll si cabe en pantalla");
                        // Clamp en pantalla: nunca fuera de la
                        // zona útil (salvo la propia pestaña).
                        assert!(fin.rect.x >= limits.x.min(anchor.x) - 0.5);
                        assert!(fin.rect.y >= limits.y.min(anchor.y) - 0.5);
                        assert!(fin.rect.right() <= limits.right().max(anchor.right()) + 0.5);
                        assert!(fin.rect.bottom() <= limits.bottom().max(anchor.bottom()) + 0.5);
                    }
                }
            }
        }
    }

    #[test]
    fn pestana_anclada_exacta_cuando_la_caja_cabe_desde_ahi() {
        let limits = Rect::new(0.0, 0.0, 1536.0, 864.0);
        let cell = (84.0, 96.0);
        // Abajo/derecha: esquina superior izquierda exacta.
        for dir in [FenceExpand::Down, FenceExpand::Right] {
            let anchor = Rect::new(100.0, 100.0, 34.0, 220.0);
            let fin = fence_final_rect(17, false, 3, 0, cell, 34.0, 8.0, 150.0, anchor, dir, limits);
            assert_eq!((fin.rect.x, fin.rect.y), (anchor.x, anchor.y), "{dir:?}");
        }
        // Arriba: borde inferior exacto. Izquierda: borde
        // derecho exacto.
        let anchor = Rect::new(100.0, 600.0, 268.0, 34.0);
        let fin = fence_final_rect(17, true, 3, 0, cell, 34.0, 8.0, 150.0, anchor, FenceExpand::Up, limits);
        assert_eq!(fin.rect.bottom(), anchor.bottom());
        assert_eq!(fin.rect.x, anchor.x);
        let anchor = Rect::new(1200.0, 100.0, 34.0, 220.0);
        let fin = fence_final_rect(17, false, 3, 0, cell, 34.0, 8.0, 150.0, anchor, FenceExpand::Left, limits);
        assert_eq!(fin.rect.right(), anchor.right());
        assert_eq!(fin.rect.y, anchor.y);
    }

    #[test]
    fn scroll_solo_si_las_columnas_elegidas_no_caben_en_pantalla() {
        let cell = (84.0, 96.0);
        // Pantalla estrecha: 3 columnas (268) no caben en 200.
        let limits = Rect::new(0.0, 0.0, 200.0, 864.0);
        let anchor = Rect::new(0.0, 0.0, 34.0, 220.0);
        let fin = fence_final_rect(17, false, 3, 0, cell, 34.0, 8.0, 150.0, anchor, FenceExpand::Down, limits);
        assert_eq!(fin.cols, 3, "las columnas elegidas no cambian");
        assert!(fin.scroll_x, "scroll horizontal visible");
        assert!(fin.rect.w <= limits.w + 0.5);
        // Pantalla baja: 6 filas (618) no caben en 400.
        let limits = Rect::new(0.0, 0.0, 1536.0, 400.0);
        let fin = fence_final_rect(17, true, 3, 0, cell, 34.0, 8.0, 150.0, anchor, FenceExpand::Down, limits);
        assert_eq!(fin.cols, 3);
        assert!(fin.scroll_y, "scroll vertical visible");
        assert!(fin.rect.h <= limits.h + 0.5);
        // Justo justo: la caja de 3 columnas mide 268 y la
        // zona útil 268: cabe entera, sin scroll (antes el
        // relleno restado dos veces la recortaba a 2).
        let limits = Rect::new(0.0, 0.0, 268.0, 618.0);
        let fin = fence_final_rect(17, false, 3, 0, cell, 34.0, 8.0, 150.0, anchor, FenceExpand::Down, limits);
        assert_eq!(fin.visible, 17);
        assert!(!fin.scroll_x && !fin.scroll_y);
    }

    // ---- Panel/dashboard por tarjetas (0.8.2) ----

    // Tamaños naturales típicos (tokens por defecto):
    // clima/perfil arriba, reloj/calendario/medidores abajo,
    // música a la derecha a todo el alto.
    fn tarjetas() -> Vec<(&'static str, DashCard)> {
        let (user_h, row_h, gap) = (84.0, 304.0, 12.0);
        vec![
            ("weather", DashCard { w: 193.0, h: user_h, min_w: 132.0, min_h: user_h, flexible: true, side_column: false }),
            ("profile", DashCard { w: 399.0, h: user_h, min_w: 238.0, min_h: user_h, flexible: true, side_column: false }),
            ("clock", DashCard { w: 110.0, h: row_h, min_w: 110.0, min_h: row_h, flexible: false, side_column: false }),
            ("calendar", DashCard { w: 256.0, h: row_h, min_w: 256.0, min_h: row_h, flexible: false, side_column: false }),
            ("resources", DashCard { w: 214.0, h: row_h, min_w: 214.0, min_h: row_h, flexible: false, side_column: false }),
            ("media", DashCard { w: 220.0, h: user_h + gap + row_h, min_w: 220.0, min_h: user_h + gap + row_h, flexible: false, side_column: true }),
        ]
    }
    const MAIN_W: f32 = 604.0; // 110 + 256 + 214 + 2*12
    const GAP: f32 = 12.0;

    fn comprobar(nombre: &str, visibles: &[(&str, DashCard)]) {
        let cards: Vec<DashCard> = visibles.iter().map(|(_, c)| *c).collect();
        let (rects, (total_w, total_h)) = dashboard_layout(&cards, MAIN_W, GAP);
        assert_eq!(rects.len(), cards.len());
        for ((id, card), rect) in visibles.iter().zip(&rects) {
            assert!(
                rect.w >= card.min_w - 0.5 && rect.h >= card.min_h - 0.5,
                "{nombre}: {id} aplastada a {}x{} (mínimo {}x{})",
                rect.w, rect.h, card.min_w, card.min_h
            );
            // Las fijas conservan su tamaño natural exacto.
            if !card.flexible && !card.side_column {
                assert_eq!((rect.w, rect.h), (card.w, card.h), "{nombre}: {id} deformada");
            }
            assert!(rect.right() <= total_w + 0.5 && rect.bottom() <= total_h + 0.5);
        }
        // Sin solapes entre tarjetas.
        for i in 0..rects.len() {
            for j in i + 1..rects.len() {
                assert!(
                    !rects[i].intersects(rects[j]),
                    "{nombre}: {} y {} se solapan ({:?} {:?})",
                    visibles[i].0, visibles[j].0, rects[i], rects[j]
                );
            }
        }
    }

    #[test]
    fn panel_todo_visible_es_el_de_siempre_exacto() {
        let todas = tarjetas();
        let cards: Vec<DashCard> = todas.iter().map(|(_, c)| *c).collect();
        let (rects, total) = dashboard_layout(&cards, MAIN_W, GAP);
        assert_eq!(total, (MAIN_W + GAP + 220.0, 84.0 + GAP + 304.0));
        // Clima+perfil arriba; reloj+calendario+medidores
        // abajo; música a la derecha a todo el alto.
        assert_eq!(rects[0], Rect::new(0.0, 0.0, 193.0, 84.0));
        assert_eq!(rects[1], Rect::new(205.0, 0.0, 399.0, 84.0));
        assert_eq!(rects[2], Rect::new(0.0, 96.0, 110.0, 304.0));
        assert_eq!(rects[3], Rect::new(122.0, 96.0, 256.0, 304.0));
        assert_eq!(rects[4], Rect::new(390.0, 96.0, 214.0, 304.0));
        assert_eq!(rects[5], Rect::new(616.0, 0.0, 220.0, 400.0));
    }

    #[test]
    fn panel_apagar_cualquier_tarjeta_no_deforma_las_demas() {
        let todas = tarjetas();
        // Apagar una (el caso de Tony: sin reloj, el
        // calendario se aplastaba en el hueco del reloj).
        for apagada in 0..todas.len() {
            let visibles: Vec<_> = todas
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != apagada)
                .map(|(_, t)| *t)
                .collect();
            comprobar(&format!("sin {}", todas[apagada].0), &visibles);
        }
        // Sin reloj, el calendario conserva su ancho natural
        // exacto y va pegado al borde izquierdo de su fila.
        let sin_reloj: Vec<_> = todas.iter().filter(|(id, _)| *id != "clock").copied().collect();
        let cards: Vec<DashCard> = sin_reloj.iter().map(|(_, c)| *c).collect();
        let (rects, _) = dashboard_layout(&cards, MAIN_W, GAP);
        let calendario = rects[sin_reloj.iter().position(|(id, _)| *id == "calendar").unwrap()];
        assert_eq!((calendario.x, calendario.w, calendario.h), (0.0, 256.0, 304.0));
        // Apagar dos y tres, todas las combinaciones.
        for a in 0..todas.len() {
            for b in a + 1..todas.len() {
                let visibles: Vec<_> = todas
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != a && *i != b)
                    .map(|(_, t)| *t)
                    .collect();
                comprobar(&format!("sin {} ni {}", todas[a].0, todas[b].0), &visibles);
                for c in b + 1..todas.len() {
                    let visibles: Vec<_> = todas
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != a && *i != b && *i != c)
                        .map(|(_, t)| *t)
                        .collect();
                    comprobar(
                        &format!("sin {}, {} ni {}", todas[a].0, todas[b].0, todas[c].0),
                        &visibles,
                    );
                }
            }
        }
        // Una sola tarjeta, y ninguna.
        for sola in &todas {
            comprobar(&format!("solo {}", sola.0), &[*sola]);
        }
        let (rects, total) = dashboard_layout(&[], MAIN_W, GAP);
        assert!(rects.is_empty() && total == (0.0, 0.0));
    }

    #[test]
    fn panel_reordenado_tambien_conserva_tamanos() {
        let todas = tarjetas();
        // Órdenes razonables que el usuario puede elegir,
        // incluida la música primero y el calendario primero.
        for orden in [
            [5, 0, 1, 2, 3, 4],
            [3, 0, 1, 2, 4, 5],
            [1, 0, 4, 3, 2, 5],
            [2, 3, 4, 0, 1, 5],
            [4, 3, 2, 1, 0, 5],
            [0, 2, 1, 3, 4, 5],
        ] {
            let visibles: Vec<_> = orden.iter().map(|&i| todas[i]).collect();
            comprobar(&format!("orden {orden:?}"), &visibles);
        }
    }
}
