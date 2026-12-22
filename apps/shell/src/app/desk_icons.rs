//! The desktop's icons: where they go (as placed, or grouped in a box per
//! category), selecting several (a rectangle, Ctrl+click), moving them
//! together, sorting them and their menu.

use std::{
    path::{Path, PathBuf},
    time::Instant,
};

use norbanner_config::FenceSetting;
use norbanner_core::geom::Rect;
use norbanner_shell::desktop_items;
use windows::Win32::{
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
    UI::Input::KeyboardAndMouse::{GetDoubleClickTime, GetKeyState, VK_CONTROL},
};

use super::App;
use crate::{
    desktop::DesktopLayer,
    menu::Entry,
    modules::{
        categories::{DESK_GROUPS, DeskGroup, desk_group},
        widgets::{self, DeskIcon, Fence},
    },
    strings::word,
};

/// Desktop items held by the pointer.
#[derive(Clone, Debug)]
pub struct IconDrag {
    /// The item grabbed, and every item that moves with it.
    pub anchor: String,
    pub ids: Vec<String>,
    /// The layer they were picked on, and where.
    pub layer: usize,
    pub from: (f32, f32),
    /// It has moved far enough to be a drag rather than a click.
    pub moved: bool,
    /// When it became a drag (the drop places fade in from then).
    pub since: Option<Instant>,
}

/// A category box held by the pointer.
#[derive(Clone, Debug)]
pub struct FenceDrag {
    pub key: String,
    pub layer: usize,
    pub from: (f32, f32),
    pub start: Rect,
    pub moved: bool,
    /// Sizing it from the corner instead of moving it.
    pub resize: bool,
}

/// A selection rectangle: its layer, its corners, and what was selected
/// before it began.
pub type Band = (usize, (f32, f32), (f32, f32), Vec<String>);

/// What dragged items go into.
enum DropInto {
    Folder(PathBuf),
    Bin,
}

/// Space at the top of a category box for its title.
const FENCE_HEAD: f32 = 34.0;
const FENCE_PAD: f32 = 8.0;
const FENCE_GAP: f32 = 12.0;

fn ctrl_held() -> bool {
    // SAFETY: Reads the keyboard state of this thread.
    unsafe { GetKeyState(i32::from(VK_CONTROL.0)) < 0 }
}

/// 0.8.4: si el punto cae dentro de la categoría expandida
/// overlay. Todo lo que esa caja tapa (pestañas colapsadas,
/// widgets, iconos sueltos, otras cajas) pierde el punto
/// entero: clic, doble clic, hover, rueda y menú contextual
/// son de la expandida en TODA su superficie, no solo donde
/// no hay nada detrás. Antes cada búsqueda filtraba por su
/// cuenta (título, flecha, esquina…) y la expandida quedaba
/// fuera del filtro en su cuerpo, así que ganaba el elemento
/// tapado: el icono ArtCraft de «Creatividad» expandida no
/// abría porque el punto caía sobre la pestaña «Google»
/// tapada detrás y su asa/flecha se quedaba el clic.
pub(super) fn en_overlay(overlay: Option<(&str, Rect)>, at: (f32, f32)) -> bool {
    overlay.is_some_and(|(_, r)| r.contains(at.0, at.1))
}

/// 0.8.4: la caja que gana el punto `at` entre las dibujadas
/// (`fences`, en orden de dibujo: la overlay va la última) que
/// además cumplen `acepta` (contener el punto y ser título,
/// flecha, esquina…; la flecha puede sobresalir unos píxeles
/// de su pestaña, por eso contener lo decide `acepta`).
/// Dentro de la expandida solo puede ganar ella misma, aunque
/// el filtro la excluya y una tapada sí lo cumpla.
pub(super) fn caja_ganadora(
    fences: &[(String, Rect)],
    overlay: Option<(&str, Rect)>,
    at: (f32, f32),
    acepta: impl Fn(&str, Rect) -> bool,
) -> Option<(String, Rect)> {
    let dentro = en_overlay(overlay, at);
    fences
        .iter()
        .rev()
        .find(|(key, r)| {
            (!dentro || overlay.map(|(k, _)| k) == Some(key.as_str())) && acepta(key, *r)
        })
        .cloned()
}

/// 0.8.4: el icono que gana el punto `at` entre los dibujados
/// (`icons`: id, rect y si es de la caja expandida overlay).
/// Dentro de la expandida solo cuentan sus iconos: un icono
/// suelto u otra caja tapados detrás no reciben clic, hover ni
/// menú aunque el punto caiga en un hueco de la expandida.
/// Fuera, el último dibujado que contiene el punto, como
/// siempre. `excluir` son los iconos arrastrados (nunca son
/// su propio destino).
pub(super) fn icono_ganador(
    icons: &[(String, Rect, bool)],
    overlay: Option<(&str, Rect)>,
    at: (f32, f32),
    excluir: &[String],
) -> Option<(String, Rect)> {
    let dentro = en_overlay(overlay, at);
    icons
        .iter()
        .rev()
        .find(|(id, r, es_overlay)| {
            r.contains(at.0, at.1) && (!dentro || *es_overlay) && !excluir.contains(id)
        })
        .map(|(id, r, _)| (id.clone(), *r))
}

impl App {
    fn grouped(&self) -> bool {
        self.config.desktop.arrange == "categories"
    }

    /// Where each item goes on the main screen, and the category boxes when
    /// they are grouped.
    pub(super) fn icon_layout(&self, desk: &DesktopLayer) -> (Vec<DeskIcon>, Vec<Fence>) {
        if !self.config.desktop.icons {
            return (Vec::new(), Vec::new());
        }
        let selected = |id: &str| self.desk_selected.iter().any(|s| s == id);
        if self.grouped() {
            return self.fence_layout(desk, &selected);
        }
        let work = self.icon_area(desk);
        let cell_size = widgets::icon_cell(self.config.desktop.icon_size_px());
        let cols = (work.w / cell_size.0).floor().max(1.0) as u32;
        let rows = (work.h / cell_size.1).floor().max(1.0) as u32;
        let blocked = self.widget_cells(desk, work, cols, rows);
        let saved: Vec<Option<(u32, u32)>> = self
            .desk_items
            .iter()
            .map(|item| {
                self.config
                    .desktop
                    .icon_cells
                    .get(&item.id.to_lowercase())
                    .map(|[c, r]| (*c, *r))
            })
            .collect();
        let cells = widgets::place_icons(cols, rows, &blocked, &saved);
        let icons = self
            .desk_items
            .iter()
            .zip(cells)
            .filter_map(|(item, cell)| {
                let (c, r) = cell?;
                Some(DeskIcon {
                    id: item.id.clone(),
                    name: item.name.clone(),
                    rect: cell_rect(work, cell_size, c, r),
                    selected: selected(&item.id),
                    folder: item.kind == desktop_items::Kind::Folder,
                    overlay: false,
                })
            })
            .collect();
        (icons, Vec::new())
    }

    /// Items grouped in a glass box per category, the boxes flowing down
    /// and across the screen around the widgets.
    fn fence_layout(
        &self,
        desk: &DesktopLayer,
        selected: &dyn Fn(&str) -> bool,
    ) -> (Vec<DeskIcon>, Vec<Fence>) {
        let work = self.icon_area(desk);
        let size = self.config.desktop.icon_size_px();
        let scale = widgets::icon_scale(size);
        let category_scale = widgets::category_scale(size);
        let cell = widgets::icon_cell(size);
        let fence_head = FENCE_HEAD * category_scale;
        let fence_pad = FENCE_PAD * category_scale;
        let fence_gap = FENCE_GAP * category_scale;
        let (bounds, safe) = self.widget_space(desk);
        let mut taken: Vec<Rect> = self
            .config
            .desktop
            .widgets
            .iter()
            .filter(|w| w.screen == 0)
            .map(|w| widgets::rect_of(w, bounds, safe))
            .collect();
        // Each group's members and box size.
        struct Group<'a> {
            group: DeskGroup,
            members: Vec<&'a desktop_items::DesktopItem>,
            cols: u32,
            /// Place reserved in the layout. An auto-hide box only
            /// ever reserves its tab (0.7.8), expanded or not, so
            /// expanding it never moves it or anything else.
            size: (f32, f32),
            /// Height when fully shown (the overlay's height).
            full_h: f32,
            setting: FenceSetting,
            /// Drawn as its title only this frame.
            rolled: bool,
            /// 0.7.8: auto-hide box expanded by hover, drawn as an
            /// overlay above the other boxes and the widgets.
            /// 0.7.9: only one at a time (see `ganadora_overlay`).
            overlay: bool,
            /// Pointer over its place in the last frame.
            hovered: bool,
            /// 0.7.9: icons flow in a row that grows wide.
            horizontal: bool,
            /// 0.7.9: full width when expanded (the tab reserved
            /// in the layout is narrower when expanding sideways).
            full_w: f32,
            /// 0.7.9: which way it expands from its tab.
            expand: norbanner_core::geom::FenceExpand,
        }
        // 0.8.1: una categoría auto-ocultable que se está
        // arrastrando se mueve como pestaña colapsada, sin
        // expandirse durante el arrastre (y ninguna otra se
        // expande encima mientras tanto); al soltar vuelve el
        // hover normal. Solo cuando el arrastre ya se movió:
        // un clic en el título no la colapsa.
        let arrastrando = self
            .desk_fence_drag
            .as_ref()
            .filter(|d| d.moved && !d.resize)
            .map(|d| d.key.clone());
        let mut groups: Vec<Group> = DESK_GROUPS
            .into_iter()
            .filter_map(|group| {
                let members: Vec<_> = self
                    .desk_items
                    .iter()
                    .filter(|item| desk_group(item, &self.config.desktop.icon_categories) == group)
                    .collect();
                if members.is_empty() {
                    return None;
                }
                let setting = self
                    .config
                    .desktop
                    .fences
                    .get(group.key())
                    .cloned()
                    .unwrap_or_default();
                let n = members.len();
                // 0.7.9: la rejilla según la orientación de la
                // categoría (vertical = el layout de siempre;
                // horizontal = fila que crece a lo ancho). La
                // pestaña colapsada reserva (w, título) en ambas,
                // así que auto-ocultar/expandir en su sitio y una
                // sola expandida valen igual en las dos.
                let horizontal = setting.horizontal();
                // 0.8.2: contra la zona útil entera, sin
                // restarle el relleno otra vez (fence_grid ya
                // lo descuenta): restarlo dos veces recortaba
                // una columna que físicamente sí cabía, y la
                // caja expandida no crecía a las columnas
                // elegidas.
                let grid = norbanner_core::geom::fence_grid(
                    n,
                    horizontal,
                    setting.columns,
                    setting.rows,
                    cell,
                    fence_head,
                    fence_pad,
                    (150.0 * scale).max(120.0),
                    work.w.max(120.0),
                    work.h.max(fence_head + cell.1),
                );
                let cols = grid.cols;
                let expand = norbanner_core::geom::FenceExpand::from_config(setting.expand_dir());
                // A box that auto-hides rolls up unless the pointer is over
                // it (its place in the last frame decides that).
                let hovered = desk.pointer.is_some_and(|(px, py)| {
                    desk.fences
                        .iter()
                        .any(|(key, r)| key == group.key() && r.contains(px, py))
                });
                let (rolled, overlay) = fence_rolled_overlay(
                    setting.auto_hide,
                    setting.collapsed,
                    hovered,
                    arrastrando.is_some(),
                );
                let full_h = grid.full_h;
                // 0.7.8: una caja auto-ocultable reserva solo su
                // pestaña en el layout, esté expandida o no; al
                // expandirse se dibuja como overlay desde ese mismo
                // sitio, sin empujar a las demás ni moverse ella.
                // 0.8.0: la pestaña sigue la orientación. En
                // horizontal es la de siempre (ancha y baja;
                // estrecha si expande a un lado). En vertical es
                // una tira estrecha y alta con el título girado:
                // su alto sale del título + la cuenta, con un
                // mínimo legible y sin pasar de la zona útil.
                let size = if rolled || setting.auto_hide {
                    if horizontal {
                        let w = if setting.auto_hide
                            && matches!(
                                expand,
                                norbanner_core::geom::FenceExpand::Left
                                    | norbanner_core::geom::FenceExpand::Right
                            ) {
                            grid.w.min((180.0 * scale).max(120.0))
                        } else {
                            grid.w
                        };
                        (w, fence_head)
                    } else {
                        let titulo = group.label_with(&self.config.desktop.group_names);
                        let letras = titulo.chars().count() as f32;
                        let digitos = n.to_string().len() as f32;
                        let tab_h = ((96.0 + letras * 7.4 + digitos * 8.0) * category_scale)
                            .clamp(150.0 * category_scale, 340.0 * category_scale)
                            .min((work.h - fence_pad * 2.0).max(fence_head * 3.0));
                        (fence_head, tab_h)
                    }
                } else {
                    (grid.w, full_h)
                };
                Some(Group {
                    group,
                    members,
                    cols,
                    size,
                    full_h,
                    setting,
                    rolled,
                    overlay,
                    hovered,
                    horizontal,
                    full_w: grid.w,
                    expand,
                })
            })
            .collect();
        // 0.7.9: solo UNA categoría auto-ocultable expandida a la
        // vez. El overlay expandido tapa las pestañas de debajo y
        // el puntero dentro de él también está sobre ellas, así
        // que sin esto dos se expandían encimadas. La ganadora se
        // expande en su sitio como en 0.7.8; las demás se quedan
        // en su pestaña exacta (el layout no se mueve: una
        // auto-ocultable siempre reserva solo su pestaña).
        // 0.8.0: cada candidata lleva si su rect del frame
        // anterior era la pestaña vertical (toda la tira es
        // pestaña) o una cabecera horizontal (solo el título).
        let candidatas: Vec<(&str, Rect, bool)> = groups
            .iter()
            .filter(|g| g.overlay && g.hovered)
            .filter_map(|g| {
                desk.fences
                    .iter()
                    .find(|(key, _)| key == g.group.key())
                    .map(|(_, r)| {
                        (
                            g.group.key(),
                            *r,
                            !g.horizontal && widgets::fence_es_pestana_vertical(*r, category_scale),
                        )
                    })
            })
            .collect();
        let ganadora = desk.pointer.and_then(|pointer| {
            ganadora_overlay(
                &candidatas,
                desk.overlay_fence
                    .as_ref()
                    .map(|(key, r)| (key.as_str(), *r)),
                pointer,
                fence_head,
            )
        });
        for g in &mut groups {
            if g.overlay && ganadora.as_deref() != Some(g.group.key()) {
                g.overlay = false;
                g.rolled = true;
            }
        }
        let mut rects: Vec<Option<Rect>> = vec![None; groups.len()];
        // Boxes the user placed keep their place (moved aside only if a
        // widget now sits there).
        for (n, g) in groups.iter().enumerate() {
            if g.setting.x < 0.0 || g.setting.y < 0.0 {
                continue;
            }
            let want = Rect::new(
                g.setting.x * bounds.w,
                g.setting.y * bounds.h,
                g.size.0,
                g.size.1,
            );
            let rect = widgets::free_spot(want, work, &taken).unwrap_or(want);
            taken.push(rect);
            rects[n] = Some(rect);
        }
        // The others flow down and across the screen around everything.
        let (mut x, mut y, mut column_w) = (work.x + fence_pad, work.y + fence_pad, 0.0_f32);
        for (n, g) in groups.iter().enumerate() {
            if rects[n].is_some() {
                continue;
            }
            let (w, h) = g.size;
            let mut spot = None;
            for _ in 0..400 {
                if y + h > work.bottom() - fence_pad && y > work.y + fence_pad {
                    x += column_w.max(w) + fence_gap;
                    y = work.y + fence_pad;
                    column_w = 0.0;
                }
                if x + w > work.right() {
                    break;
                }
                let candidate = Rect::new(x, y, w, h);
                if widgets::overlaps(candidate, &taken) {
                    y += widgets::GRID * 2.0 * scale;
                    continue;
                }
                spot = Some(candidate);
                break;
            }
            // 0.8.2: sin sitio libre, la caja se queda entera
            // en pantalla (clamp en los dos ejes), nunca
            // recortada por el borde inferior/derecho.
            let rect = spot.unwrap_or_else(|| {
                Rect::new(
                    x.clamp(work.x, (work.right() - w).max(work.x)),
                    y.clamp(work.y, (work.bottom() - h).max(work.y)),
                    w,
                    h,
                )
            });
            y = rect.bottom() + fence_gap;
            column_w = column_w.max(w);
            taken.push(rect);
            rects[n] = Some(rect);
        }
        let mut icons = Vec::new();
        let mut fences = Vec::new();
        // 0.7.8: la expandida overlay va la última en ambas listas:
        // se dibuja encima y gana el hit-test (que busca al revés).
        let mut overlay_icons = Vec::new();
        let mut overlay_fences = Vec::new();
        for (g, rect) in groups.iter().zip(rects) {
            let Some(anchor) = rect else { continue };
            // Mismo sitio que su pestaña colapsada, creciendo
            // hacia el lado elegido (0.7.9; abajo, el de siempre)
            // por encima de lo demás y sin salirse de la zona
            // útil; sin overlay, su rect de siempre. 0.8.1:
            // los límites son la zona útil entera, sin el pad:
            // con el pad, una pestaña en el borde bajaba esos
            // píxeles al expandirse (cero desplazamiento).
            let rect = if g.overlay {
                norbanner_core::geom::fence_overlay_rect_dir(
                    anchor,
                    g.full_w,
                    g.full_h,
                    g.expand,
                    work,
                )
            } else {
                anchor
            };
            // Scroll interno visible solo si de verdad no
            // caben todos (la caja ya creció para que quepan;
            // esto es el caso físicamente imposible). 0.8.1:
            // el eje que desborda manda, no la orientación:
            // con las columnas exactas elegidas, una caja
            // horizontal de 3 columnas crece a lo alto y, si
            // ni la pantalla da, hace scroll vertical; si las
            // columnas elegidas son más anchas que la
            // pantalla, horizontal. Pueden desbordar los dos.
            let mut scroll_info = [None, None];
            if !g.rolled {
                let view = Rect::new(
                    rect.x,
                    rect.y + fence_head,
                    rect.w,
                    (rect.h - fence_head - fence_pad).max(0.0),
                );
                let content_w = g.cols as f32 * cell.0;
                let view_w = (view.w - fence_pad * 2.0).max(0.0);
                let content_h = g.members.len().div_ceil(g.cols as usize) as f32 * cell.1;
                let view_h = view.h;
                let (guardado_x, guardado_y) = self
                    .fence_scroll
                    .get(g.group.key())
                    .copied()
                    .unwrap_or((0.0, 0.0));
                let offset_x = guardado_x.clamp(0.0, (content_w - view_w).max(0.0));
                let offset_y = guardado_y.clamp(0.0, (content_h - view_h).max(0.0));
                if content_w > view_w + 0.5 {
                    scroll_info[0] = Some((true, offset_x, content_w, view_w));
                }
                if content_h > view_h + 0.5 {
                    scroll_info[1] = Some((false, offset_y, content_h, view_h));
                }
                let (offset_x, offset_y) = (
                    if scroll_info[0].is_some() {
                        offset_x
                    } else {
                        0.0
                    },
                    if scroll_info[1].is_some() {
                        offset_y
                    } else {
                        0.0
                    },
                );
                for (k, item) in g.members.iter().enumerate() {
                    // 0.8.2: el rect y la visibilidad salen de
                    // norbanner-core, los mismos que prueba el
                    // test de geometría final. La tolerancia de
                    // medio píxel importa: con tamaños de icono
                    // no enteros, el redondeo dejaba la última
                    // columna unas milésimas fuera de la caja y
                    // no se dibujaba (17 iconos en 3 columnas,
                    // se veían 12).
                    let icon = norbanner_core::geom::fence_icon_rect(
                        rect,
                        k,
                        g.cols,
                        cell,
                        fence_head,
                        fence_pad,
                        (offset_x, offset_y),
                    );
                    // Only icons fully inside the box are drawn (and
                    // clickable): a half one would stick out of it.
                    if !norbanner_core::geom::fence_icon_visible(
                        rect,
                        icon,
                        fence_head,
                        fence_pad,
                    ) {
                        continue;
                    }
                    let desk_icon = DeskIcon {
                        id: item.id.clone(),
                        name: item.name.clone(),
                        rect: icon,
                        selected: selected(&item.id),
                        folder: item.kind == desktop_items::Kind::Folder,
                        overlay: g.overlay,
                    };
                    if g.overlay {
                        overlay_icons.push(desk_icon);
                    } else {
                        icons.push(desk_icon);
                    }
                }
            }
            let fence = Fence {
                rect,
                anchor,
                title: g.group.label_with(&self.config.desktop.group_names),
                glyph: g.group.glyph(),
                key: g.group.key(),
                count: g.members.len(),
                // The arrow follows what is drawn: a box auto-hidden and
                // rolled up shows the "expand" chevron too.
                collapsed: g.rolled,
                background: g.setting.background.clone(),
                locked: g.setting.locked,
                auto_hide: g.setting.auto_hide,
                overlay: g.overlay,
                vertical_tab: g.rolled && !g.horizontal,
                scroll: scroll_info,
            };
            if g.overlay {
                overlay_fences.push(fence);
            } else {
                fences.push(fence);
            }
        }
        icons.extend(overlay_icons);
        fences.extend(overlay_fences);
        (icons, fences)
    }

    /// ft.14: a press on a box's fold arrow, checked before widgets,
    /// inspector hits and title dragging in both modes — Tony had to
    /// click 'somewhere random' because a placed widget or the edit
    /// branch stole the arrow press before `press_fence` ever ran
    /// (it was only called outside edit mode, after widgets).
    pub(super) fn press_fence_arrow(&mut self, i: usize, at: (f32, f32)) -> bool {
        let size = self.config.desktop.icon_size_px();
        let scale = widgets::category_scale(size);
        let hit_scale = widgets::category_hit_scale(size);
        // 0.8.4: dentro de la expandida solo su flecha cuenta;
        // la flecha de una pestaña tapada detrás no roba el clic
        // de un icono de la expandida que cae sobre ella.
        let overlay = self.desks[i]
            .overlay_fence
            .as_ref()
            .map(|(key, r)| (key.as_str(), *r));
        let Some((key, _)) = caja_ganadora(&self.desks[i].fences, overlay, at, |_, r| {
            widgets::fence_arrow_rect(r, scale, hit_scale).contains(at.0, at.1)
        }) else {
            return false;
        };
        self.edit_fence(&key, |f| f.collapsed = !f.collapsed);
        true
    }

    /// A press on a box's title: gets ready to move it (or, on its arrow,
    /// folds it).
    pub(super) fn press_fence(&mut self, i: usize, at: (f32, f32)) -> bool {
        let size = self.config.desktop.icon_size_px();
        let scale = widgets::category_scale(size);
        let hit_scale = widgets::category_hit_scale(size);
        let fence_head = FENCE_HEAD * scale;
        // 0.8.4: dentro de la expandida, el asa es solo la suya
        // (su título); el título o la tira vertical de una
        // pestaña tapada detrás ya no agarran el clic que cae
        // en el cuerpo de la expandida (el caso ArtCraft/Google).
        let overlay = self.desks[i]
            .overlay_fence
            .as_ref()
            .map(|(key, r)| (key.as_str(), *r));
        let Some((key, rect)) = caja_ganadora(&self.desks[i].fences, overlay, at, |_, r| {
            r.contains(at.0, at.1)
                && (at.1 < r.y + fence_head
                    // 0.8.0: toda la pestaña vertical es el
                    // asa que mueve la caja.
                    || widgets::fence_es_pestana_vertical(r, scale)
                    || (at.0 > r.right() - 22.0 * hit_scale
                        && at.1 > r.bottom() - 22.0 * hit_scale))
        }) else {
            return false;
        };
        // The corner sizes it; the arrow of the title folds it.
        // 0.8.0: la pestaña vertical no se dimensiona por la
        // esquina (ahí vive su flecha, abajo).
        let resize = !widgets::fence_es_pestana_vertical(rect, scale)
            && at.0 > rect.right() - 22.0 * hit_scale
            && at.1 > rect.bottom() - 22.0 * hit_scale;
        if !resize && widgets::fence_arrow_rect(rect, scale, hit_scale).contains(at.0, at.1) {
            self.edit_fence(&key, |f| f.collapsed = !f.collapsed);
            return true;
        }
        // Locked: the press is taken but no move starts (the title's menu
        // still opens on a right click).
        if self
            .config
            .desktop
            .fences
            .get(&key)
            .is_some_and(|f| f.locked)
        {
            return true;
        }
        // The bottom-right corner sizes it (never an auto-hide box:
        // its expanded corner is overlay, 0.7.8, and it has no
        // resize handle drawn).
        let auto_hide = self
            .config
            .desktop
            .fences
            .get(&key)
            .is_some_and(|f| f.auto_hide);
        let resize = !auto_hide
            && !widgets::fence_es_pestana_vertical(rect, scale)
            && at.0 > rect.right() - 22.0 * hit_scale
            && at.1 > rect.bottom() - 22.0 * hit_scale;
        // 0.8.1: una auto-ocultable se arrastra como su
        // pestaña colapsada: el arrastre parte del tamaño de
        // la pestaña, con su esquina donde estaba la caja
        // expandida agarrada, para que la pestaña siga al
        // cursor sin saltos al colapsarse al moverse.
        let start = if auto_hide {
            match self.desks[i]
                .fence_tabs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, tab)| *tab)
            {
                Some(tab) => Rect::new(rect.x, rect.y, tab.w, tab.h),
                None => rect,
            }
        } else {
            rect
        };
        self.desk_fence_drag = Some(FenceDrag {
            key,
            layer: i,
            from: at,
            start,
            moved: false,
            resize,
        });
        true
    }

    /// Moves a box being dragged.
    pub(super) fn drag_fence(&mut self, i: usize, at: (f32, f32)) -> bool {
        // ft.14: same category scale as layout/draw/press, not the raw
        // icon scale (they differ below the legible minimum).
        let scale = widgets::category_scale(self.config.desktop.icon_size_px());
        let cell = widgets::icon_cell(self.config.desktop.icon_size_px());
        let fence_head = FENCE_HEAD * scale;
        let fence_pad = FENCE_PAD * scale;
        let Some(drag) = self.desk_fence_drag.as_mut().filter(|d| d.layer == i) else {
            return false;
        };
        let (dx, dy) = (at.0 - drag.from.0, at.1 - drag.from.1);
        if !drag.moved && dx * dx + dy * dy < 25.0 {
            return true;
        }
        drag.moved = true;
        let drag = drag.clone();
        if drag.resize {
            // Columns and rows from where the corner is dragged.
            let cols = (((at.0 - drag.start.x) - fence_pad * 2.0) / cell.0)
                .round()
                .clamp(1.0, 16.0) as u32;
            let rows = ((at.1 - drag.start.y - fence_head - fence_pad) / cell.1)
                .round()
                .max(1.0) as u32;
            let setting = self.config.desktop.fences.entry(drag.key).or_default();
            setting.columns = cols;
            setting.rows = rows;
            self.desks[i].dirty = true;
            return true;
        }
        let bounds = self.desks[i].bounds();
        let snap = |v: f32| (v / widgets::GRID).round() * widgets::GRID;
        let x = snap(drag.start.x + dx).clamp(0.0, (bounds.w - drag.start.w).max(0.0));
        let y = snap(drag.start.y + dy).clamp(0.0, (bounds.h - drag.start.h).max(0.0));
        let setting = self.config.desktop.fences.entry(drag.key).or_default();
        setting.x = x / bounds.w;
        setting.y = y / bounds.h;
        self.desks[i].dirty = true;
        true
    }

    /// Lets go of a box: it stays where it was dropped.
    pub(super) fn drop_fence(&mut self) -> bool {
        let Some(drag) = self.desk_fence_drag.take() else {
            return false;
        };
        if drag.moved {
            self.save_fences();
        }
        self.mark_desks_dirty();
        true
    }

    fn edit_fence(&mut self, key: &str, change: impl FnOnce(&mut FenceSetting)) {
        change(
            self.config
                .desktop
                .fences
                .entry(key.to_string())
                .or_default(),
        );
        self.save_fences();
        self.mark_desks_dirty();
    }

    fn save_fences(&mut self) {
        let fences = self.config.desktop.fences.clone();
        self.save_config(|c| c.desktop.fences = fences);
    }

    /// Where dragged items could land on layer `i` (free cells, as boxes)
    /// and where they will (the cells under them), or the category box
    /// under the pointer when grouped.
    pub(super) fn drop_places(&self, i: usize) -> (Vec<Rect>, Vec<Rect>, Option<String>, f32) {
        let Some(drag) = self
            .desk_icon_drag
            .as_ref()
            .filter(|d| d.moved && d.layer == i)
        else {
            return (Vec::new(), Vec::new(), None, 0.0);
        };
        let fade = drag.since.map_or(1.0, |since| {
            (since.elapsed().as_secs_f32() / 0.18).clamp(0.0, 1.0)
        });
        let Some(pointer) = self.desks[i].pointer else {
            return (Vec::new(), Vec::new(), None, fade);
        };
        // Over a folder or the bin they go into it: it lights up, nothing
        // else.
        if let Some((r, _)) = self.under(i, &drag.ids, pointer) {
            return (Vec::new(), vec![r], None, fade);
        }
        if self.grouped() {
            // 0.8.4: soltar sobre la expandida es soltar en
            // ella, nunca en la pestaña tapada detrás.
            let overlay = self.desks[i]
                .overlay_fence
                .as_ref()
                .map(|(key, r)| (key.as_str(), *r));
            let fence = caja_ganadora(&self.desks[i].fences, overlay, pointer, |_, r| {
                r.contains(pointer.0, pointer.1)
            })
            .map(|(key, _)| key);
            return (Vec::new(), Vec::new(), fence, fade);
        }
        let work = self.icon_area(&self.desks[i]);
        let cell = widgets::icon_cell(self.config.desktop.icon_size_px());
        let cols = (work.w / cell.0).floor().max(1.0) as u32;
        let rows = (work.h / cell.1).floor().max(1.0) as u32;
        let mut free: Vec<bool> = self
            .widget_cells(&self.desks[i], work, cols, rows)
            .iter()
            .map(|b| !b)
            .collect();
        let icons = &self.desks[i].icons;
        for (id, r, _) in icons {
            let (c, row) = cell_of_rect(work, cell, r);
            if !drag.ids.contains(id) && c < i64::from(cols) && row < i64::from(rows) {
                free[(c as u32 * rows + row as u32) as usize] = false;
            }
        }
        let slots = (0..cols * rows)
            .filter(|&n| free[n as usize])
            .map(|n| cell_rect(work, cell, n / rows, n % rows))
            .collect();
        let anchor = icons
            .iter()
            .find(|(id, _, _)| *id == drag.anchor)
            .map(|(_, r, _)| cell_of_rect(work, cell, r));
        let mut targets = Vec::new();
        if let Some(anchor) = anchor {
            let at = cell_at_point(work, cell, pointer, cols, rows);
            let delta = (at.0 - anchor.0, at.1 - anchor.1);
            for (id, r, _) in icons {
                if drag.ids.contains(id) {
                    let (c, row) = cell_of_rect(work, cell, r);
                    let c = (c + delta.0).clamp(0, i64::from(cols) - 1) as u32;
                    let row = (row + delta.1).clamp(0, i64::from(rows) - 1) as u32;
                    targets.push(cell_rect(work, cell, c, row));
                }
            }
        }
        (slots, targets, None, fade)
    }

    /// A box's menu: its columns, folding it, letting the shell place it
    /// again, and how the desktop is organized.
    pub(super) fn fence_menu(&mut self, i: usize, key: &str, at: (i32, i32)) {
        let setting = self
            .config
            .desktop
            .fences
            .get(key)
            .cloned()
            .unwrap_or_default();
        let columns: Vec<Entry> = (0..=5)
            .map(|n| {
                let label = if n == 0 {
                    word("columns_auto").to_string()
                } else {
                    n.to_string()
                };
                Entry::Check("", 900 + n, label, setting.columns == n)
            })
            .collect();
        let entries = vec![
            // Fork ft TonyMorony: rename the category group.
            Entry::Icon(
                "caja.renombrar",
                914,
                word("folder_rename").into(),
                crate::icons::EDIT,
            ),
            Entry::Separator,
            Entry::SubIcon(
                "caja.columnas",
                word("columns").into(),
                crate::icons::APPS,
                columns,
            ),
            Entry::SubIcon(
                "caja.fondo",
                word("background").into(),
                crate::icons::APPS,
                ["glass", "liquid", "frosted", "dark", "solid", "none"]
                    .iter()
                    .enumerate()
                    .map(|(n, name)| {
                        Entry::Check(
                            "",
                            920 + n as u32,
                            word(name).to_string(),
                            setting.background == *name,
                        )
                    })
                    .collect(),
            ),
            Entry::Icon(
                "caja.contraer",
                910,
                word(if setting.collapsed {
                    "expand"
                } else {
                    "collapse"
                })
                .into(),
                crate::icons::EXPAND_LESS,
            ),
            Entry::Icon(
                "caja.colocar-auto",
                911,
                word("place_automatically").into(),
                crate::icons::CACHED,
            ),
            Entry::Icon(
                "caja.bloquear",
                912,
                word(if setting.locked { "unlock" } else { "lock" }).into(),
                crate::icons::LOCK,
            ),
            Entry::Icon(
                "caja.autoocultar",
                913,
                word(if setting.auto_hide {
                    "auto_hide_off"
                } else {
                    "auto_hide"
                })
                .into(),
                crate::icons::EXPAND_LESS,
            ),
            // 0.7.9: orientación de la categoría y hacia qué
            // lado se expande al auto-ocultarse, por categoría.
            Entry::SubIcon(
                "caja.orientacion",
                word("orientation").into(),
                crate::icons::APPS,
                vec![
                    Entry::Check("", 930, word("vertical").to_string(), !setting.horizontal()),
                    Entry::Check(
                        "",
                        931,
                        word("horizontal").to_string(),
                        setting.horizontal(),
                    ),
                ],
            ),
            Entry::SubIcon(
                "caja.expandir",
                word("expand_towards").into(),
                crate::icons::EXPAND_LESS,
                [
                    ("down", "expand_down"),
                    ("up", "expand_up"),
                    ("left", "expand_left"),
                    ("right", "expand_right"),
                ]
                .iter()
                .enumerate()
                .map(|(n, (value, label))| {
                    Entry::Check(
                        "",
                        940 + n as u32,
                        word(label).to_string(),
                        setting.expand_dir() == *value,
                    )
                })
                .collect(),
            ),
            Entry::Separator,
            self.organize_entry(),
        ];
        let Some(chosen) =
            crate::menu::show_entries(self.menu_ctx(), self.desks[i].hwnd, at.0, at.1, &entries)
        else {
            return;
        };
        match chosen {
            n @ 900..=905 => self.edit_fence(key, |f| f.columns = n - 900),
            910 => self.edit_fence(key, |f| f.collapsed = !f.collapsed),
            911 => self.edit_fence(key, |f| {
                f.x = -1.0;
                f.y = -1.0;
            }),
            912 => self.edit_fence(key, |f| f.locked = !f.locked),
            913 => self.edit_fence(key, |f| f.auto_hide = !f.auto_hide),
            914 => self.ask_group_name(self.desks[i].hwnd, at, key),
            n @ 920..=925 => self.edit_fence(key, |f| {
                f.background = ["glass", "liquid", "frosted", "dark", "solid", "none"]
                    [(n - 920) as usize]
                    .to_string();
            }),
            930 => self.edit_fence(key, |f| f.orientation = "vertical".into()),
            931 => self.edit_fence(key, |f| f.orientation = "horizontal".into()),
            n @ 940..=943 => self.edit_fence(key, |f| {
                f.expand = ["down", "up", "left", "right"][(n - 940) as usize].to_string();
            }),
            n => {
                self.organize(n);
            }
        }
    }

    /// A press on an item: picks it (Ctrl adds or removes it) and gets
    /// ready to move the selection.
    pub(super) fn press_icon(&mut self, i: usize, id: String, at: (f32, f32)) {
        if ctrl_held() {
            if let Some(n) = self.desk_selected.iter().position(|s| *s == id) {
                self.desk_selected.remove(n);
            } else {
                self.desk_selected.push(id.clone());
            }
        } else if !self.desk_selected.contains(&id) {
            self.desk_selected = vec![id.clone()];
        }
        self.mark_desks_dirty();
        if self.desk_selected.contains(&id) {
            self.desk_icon_drag = Some(IconDrag {
                anchor: id,
                ids: self.desk_selected.clone(),
                layer: i,
                from: at,
                moved: false,
                since: None,
            });
        }
    }

    /// A press on bare desktop: clears the selection (unless Ctrl) and
    /// starts a selection rectangle.
    pub(super) fn press_empty(&mut self, i: usize, at: (f32, f32)) {
        if !ctrl_held() && !self.desk_selected.is_empty() {
            self.desk_selected.clear();
            self.mark_desks_dirty();
        }
        self.desk_band = Some((i, at, at, self.desk_selected.clone()));
    }

    /// The pointer moved while a rectangle is drawn: everything it touches
    /// is selected (with what was selected before, when Ctrl started it).
    pub(super) fn drag_band(&mut self, i: usize, at: (f32, f32)) -> bool {
        let Some((layer, from, _, before)) = self.desk_band.clone() else {
            return false;
        };
        if layer != i {
            return false;
        }
        self.desk_band = Some((layer, from, at, before.clone()));
        let band = band_rect(from, at);
        let mut chosen = before;
        // 0.8.4: el rectángulo no selecciona iconos tapados por
        // la categoría expandida (no se ven); los suyos sí.
        let overlay_rect = self.desks[i].overlay_fence.as_ref().map(|(_, r)| *r);
        for (id, r, es_overlay) in &self.desks[i].icons {
            let tapado = !es_overlay && overlay_rect.is_some_and(|o| widgets::rects_overlap(r, &o));
            let touches = !tapado
                && r.x < band.right()
                && r.right() > band.x
                && r.y < band.bottom()
                && r.bottom() > band.y;
            if touches && !chosen.contains(id) {
                chosen.push(id.clone());
            }
        }
        self.desk_selected = chosen;
        self.desks[i].dirty = true;
        true
    }

    /// The selection rectangle being drawn, if any, on layer `i`.
    pub(super) fn band_on(&self, i: usize) -> Option<Rect> {
        self.desk_band
            .as_ref()
            .filter(|(layer, from, to, _)| {
                *layer == i && (from.0 - to.0).abs() + (from.1 - to.1).abs() > 4.0
            })
            .map(|(_, from, to, _)| band_rect(*from, *to))
    }

    /// A click on an item (no drag): a second one soon after opens it; a
    /// plain click keeps only it selected.
    pub(super) fn click_icon(&mut self, id: &str) {
        if !ctrl_held() {
            self.desk_selected = vec![id.to_string()];
            self.mark_desks_dirty();
        }
        let now = Instant::now();
        // SAFETY: Reads a system setting.
        let window = std::time::Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }));
        let double = self
            .desk_click
            .as_ref()
            .is_some_and(|(at, last)| last == id && now.duration_since(*at) <= window);
        if double {
            self.desk_click = None;
            super::desk::open_item(id.to_string());
        } else {
            self.desk_click = Some((now, id.to_string()));
        }
    }

    /// The folder at `at` on layer `i` that the dragged items `ids` can go
    /// into: where it is drawn and its path. Never one of them.
    fn under(&self, i: usize, ids: &[String], at: (f32, f32)) -> Option<(Rect, DropInto)> {
        // 0.8.4: dentro de la expandida solo sus iconos son
        // destino; una carpeta tapada detrás no recibe el drop.
        let overlay = self.desks[i]
            .overlay_fence
            .as_ref()
            .map(|(key, r)| (key.as_str(), *r));
        let (id, r) = icono_ganador(&self.desks[i].icons, overlay, at, ids)?;
        let item = self.desk_items.iter().find(|item| item.id == id)?;
        if self.files_of(ids).is_empty() {
            return None;
        }
        if item.id == desktop_items::RECYCLE_BIN {
            return Some((r, DropInto::Bin));
        }
        if item.kind != desktop_items::Kind::Folder {
            return None;
        }
        // A shortcut to a folder leads to it.
        let folder = if item.target.is_empty() {
            item.path.clone()?
        } else {
            PathBuf::from(&item.target)
        };
        Some((r, DropInto::Folder(folder)))
    }

    /// The files and folders among these items (the Recycle Bin is none).
    fn files_of(&self, ids: &[String]) -> Vec<PathBuf> {
        self.desk_items
            .iter()
            .filter(|item| ids.contains(&item.id))
            .filter_map(|item| item.path.clone())
            .collect()
    }

    /// Moves the dragged items into a folder or the bin, off the UI thread:
    /// Windows may ask something, or take its time.
    fn put_into(&mut self, ids: &[String], place: DropInto) {
        let files = self.files_of(ids);
        self.desk_selected.clear();
        self.mark_desks_dirty();
        let _ = std::thread::Builder::new()
            .name("move-files".into())
            .spawn(move || {
                // SAFETY: COM for this worker thread only.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                match place {
                    DropInto::Folder(folder) => desktop_items::move_into(&files, &folder),
                    DropInto::Bin => desktop_items::recycle(&files),
                };
            });
    }

    /// Opens the launcher's field with the item's name in it, to change it.
    fn ask_icon_name(&mut self, id: &str) {
        let item = self.desk_items.iter().find(|item| item.id == id);
        // The Recycle Bin is no file, and without the launcher there is
        // nowhere to type.
        let Some(name) = item
            .filter(|item| item.path.is_some() && self.config.launcher.enabled)
            .map(|item| item.name.clone())
        else {
            return desktop_items::properties(id);
        };
        self.open_launcher_at(&format!("rename {name}"));
        self.launcher.renaming = Some((id.to_string(), name));
        self.refresh_launcher();
    }

    /// Renames the item asked for; `false` if the name is taken. Its place
    /// and its category go with it.
    pub(super) fn rename_icon(&mut self, typed: &str) -> bool {
        let Some((id, shown)) = self.launcher.renaming.clone() else {
            return true;
        };
        let to = desktop_items::renamed(Path::new(&id), &shown, typed);
        let new = to.to_string_lossy().to_string();
        if new == id {
            return true;
        }
        let (old_key, new_key) = (id.to_lowercase(), new.to_lowercase());
        if old_key != new_key && to.exists() {
            self.tell(
                crate::modules::notice::Kind::Failed,
                word("rename_taken"),
                typed,
            );
            return false;
        }
        let desktop = &mut self.config.desktop;
        if let Some(cell) = desktop.icon_cells.get(&old_key).copied() {
            desktop.icon_cells.insert(new_key.clone(), cell);
            self.save_icon_cells();
        }
        if let Some(category) = self.config.desktop.icon_categories.get(&old_key).cloned() {
            self.save_config(|c| {
                c.desktop.icon_categories.insert(new_key, category);
            });
        }
        self.desk_selected.clear();
        let _ = std::thread::Builder::new()
            .name("rename-file".into())
            .spawn(move || {
                // SAFETY: COM for this worker thread only.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                desktop_items::rename(Path::new(&id), &to);
            });
        true
    }

    /// Drops the dragged items: in a folder or the bin, they go into it; in a category box, they take its category;
    /// placed freely, they keep their arrangement around the item grabbed.
    pub(super) fn drop_icons(&mut self, i: usize, drag: &IconDrag, at: (f32, f32)) {
        if let Some((_, place)) = self.under(i, &drag.ids, at) {
            return self.put_into(&drag.ids, place);
        }
        if self.grouped() {
            // 0.8.4: como en drop_places, la expandida gana.
            let overlay = self.desks[i]
                .overlay_fence
                .as_ref()
                .map(|(key, r)| (key.as_str(), *r));
            let fence = caja_ganadora(&self.desks[i].fences, overlay, at, |_, r| {
                r.contains(at.0, at.1)
            })
            .map(|(key, _)| key);
            if let Some(key) = fence {
                self.set_category(&drag.ids, Some(&key));
            }
            return;
        }
        let work = self.icon_area(&self.desks[i]);
        let cell = widgets::icon_cell(self.config.desktop.icon_size_px());
        let cols = (work.w / cell.0).floor().max(1.0) as u32;
        let rows = (work.h / cell.1).floor().max(1.0) as u32;
        let current: Vec<(String, Rect, bool)> = self.desks[i].icons.clone();
        let Some(anchor) = current
            .iter()
            .find(|(id, _, _)| *id == drag.anchor)
            .map(|(_, r, _)| cell_of_rect(work, cell, r))
        else {
            return;
        };
        let target = cell_at_point(work, cell, at, cols, rows);
        let delta = (target.0 - anchor.0, target.1 - anchor.1);
        // What stays put holds its cell; widgets hold theirs.
        let mut free: Vec<bool> = self
            .widget_cells(&self.desks[i], work, cols, rows)
            .iter()
            .map(|b| !b)
            .collect();
        let index = |c: i64, r: i64| (c as u32 * rows + r as u32) as usize;
        for (id, r, _) in &current {
            if !drag.ids.contains(id) {
                let (c, r) = cell_of_rect(work, cell, r);
                if c < i64::from(cols) && r < i64::from(rows) {
                    free[index(c, r)] = false;
                }
            }
        }
        let mut moving: Vec<(String, (i64, i64))> = current
            .iter()
            .filter(|(id, _, _)| drag.ids.contains(id))
            .map(|(id, r, _)| (id.clone(), cell_of_rect(work, cell, r)))
            .collect();
        moving.sort_by_key(|(_, (c, r))| (*c, *r));
        for (id, r, _) in &current {
            let (c, row) = cell_of_rect(work, cell, r);
            self.config
                .desktop
                .icon_cells
                .insert(id.to_lowercase(), [c as u32, row as u32]);
        }
        for (id, (c, r)) in moving {
            let want = (
                (c + delta.0).clamp(0, i64::from(cols) - 1),
                (r + delta.1).clamp(0, i64::from(rows) - 1),
            );
            let spot = if free[index(want.0, want.1)] {
                Some((want.0 as u32, want.1 as u32))
            } else {
                widgets::nearest_free((want.0 as u32, want.1 as u32), rows, &free)
            };
            if let Some((c, r)) = spot {
                free[(c * rows + r) as usize] = false;
                self.config
                    .desktop
                    .icon_cells
                    .insert(id.to_lowercase(), [c, r]);
            }
        }
        self.save_icon_cells();
        self.mark_desks_dirty();
    }

    /// Gives items a category (`None`: back to the guessed one).
    fn set_category(&mut self, ids: &[String], key: Option<&str>) {
        for id in ids {
            let lower = id.to_lowercase();
            let guessed = self
                .desk_items
                .iter()
                .find(|item| item.id == *id)
                .map(|item| desk_group(item, &std::collections::BTreeMap::new()).key());
            match key {
                Some(key) if Some(key) != guessed => {
                    self.config
                        .desktop
                        .icon_categories
                        .insert(lower, key.to_string());
                }
                _ => {
                    self.config.desktop.icon_categories.remove(&lower);
                }
            }
        }
        let chosen = self.config.desktop.icon_categories.clone();
        self.save_config(|c| c.desktop.icon_categories = chosen);
        self.mark_desks_dirty();
    }

    /// Lays every item out again, column by column: by name, or by type
    /// (category, then name).
    fn sort_icons(&mut self, by_type: bool) {
        let mut order: Vec<usize> = (0..self.desk_items.len()).collect();
        if by_type {
            let chosen = self.config.desktop.icon_categories.clone();
            order.sort_by_key(|&n| {
                let item = &self.desk_items[n];
                let group = desk_group(item, &chosen);
                (
                    DESK_GROUPS
                        .iter()
                        .position(|g| *g == group)
                        .unwrap_or(usize::MAX),
                    item.name.to_lowercase(),
                )
            });
        }
        let Some(main) = (0..self.desks.len()).find(|&i| self.desk_number(i) == 0) else {
            return;
        };
        let work = self.icon_area(&self.desks[main]);
        let cell = widgets::icon_cell(self.config.desktop.icon_size_px());
        let cols = (work.w / cell.0).floor().max(1.0) as u32;
        let rows = (work.h / cell.1).floor().max(1.0) as u32;
        let blocked = self.widget_cells(&self.desks[main], work, cols, rows);
        let cells = widgets::place_icons(cols, rows, &blocked, &vec![None; order.len()]);
        self.config.desktop.icon_cells.clear();
        for (slot, &n) in order.iter().enumerate() {
            if let Some((c, r)) = cells[slot] {
                self.config
                    .desktop
                    .icon_cells
                    .insert(self.desk_items[n].id.to_lowercase(), [c, r]);
            }
        }
        self.set_arrange("free");
        self.save_icon_cells();
    }

    fn set_arrange(&mut self, arrange: &str) {
        let arrange = arrange.to_string();
        self.config.desktop.arrange.clone_from(&arrange);
        self.save_config(|c| c.desktop.arrange = arrange);
        self.mark_desks_dirty();
    }

    /// The "Organize" submenu of the desktop's menu (ids 700…).
    pub(super) fn organize_entry(&self) -> Entry {
        Entry::SubIcon(
            "escritorio.organizar",
            word("organize").into(),
            crate::icons::SORT_BY_ALPHA,
            vec![
                Entry::Check(
                    "escritorio.organizar-libre",
                    700,
                    word("arrange_free").into(),
                    !self.grouped(),
                ),
                Entry::Check(
                    "escritorio.organizar-categorias",
                    701,
                    word("arrange_categories").into(),
                    self.grouped(),
                ),
                Entry::Separator,
                Entry::Icon(
                    "escritorio.organizar-nombre",
                    702,
                    word("sort_name").into(),
                    crate::icons::SORT_BY_ALPHA,
                ),
                Entry::Icon(
                    "escritorio.organizar-tipo",
                    703,
                    word("sort_type").into(),
                    crate::icons::APPS,
                ),
            ],
        )
    }

    /// Runs a choice of the "Organize" submenu; `false` if it was not one.
    pub(super) fn organize(&mut self, chosen: u32) -> bool {
        match chosen {
            700 => self.set_arrange("free"),
            701 => self.set_arrange("categories"),
            702 => self.sort_icons(false),
            703 => self.sort_icons(true),
            _ => return false,
        }
        true
    }

    /// The menu of the selected items: Windows' own (Open with, Send to,
    /// Copy, Delete…), with "Move to category" when they are grouped.
    pub(super) fn icon_menu(&mut self, i: usize, at: (i32, i32)) {
        let ids = self.desk_selected.clone();
        if ids.is_empty() {
            return;
        }
        let mut ours = Vec::new();
        if self.grouped() {
            let mut groups: Vec<Entry> = DESK_GROUPS
                .iter()
                .enumerate()
                .map(|(n, g)| {
                    Entry::Icon(
                        "",
                        800 + n as u32,
                        g.label_with(&self.config.desktop.group_names),
                        g.glyph(),
                    )
                })
                .collect();
            groups.push(Entry::Separator);
            groups.push(Entry::Icon(
                "icono.categoria-automatica",
                899,
                word("guess_category").into(),
                crate::icons::CACHED,
            ));
            ours.push(Entry::SubIcon(
                "icono.mover-categoria",
                word("move_to_category").into(),
                crate::icons::FOLDER,
                groups,
            ));
        }
        // A program or shortcut (a game's launcher) can join the bar.
        const PIN: u32 = 700;
        let pinnable = ids.len() == 1 && {
            let lower = ids[0].to_lowercase();
            [".exe", ".lnk", ".url", ".bat", ".cmd"]
                .iter()
                .any(|ext| lower.ends_with(ext))
        };
        if pinnable {
            ours.push(Entry::Icon(
                "icono.anclar-barra",
                PIN,
                crate::strings::text().pin_to_bar.into(),
                crate::icons::ADD,
            ));
        }
        // Our own "Empty Recycle Bin", only when the bin alone is
        // selected and it is not already empty. Explorer's verb stays
        // out (menu filters it) so there is exactly one entry, and it
        // runs SHEmptyRecycleBinW instead of invoking through the
        // no-activate desktop layer.
        const EMPTY_BIN: u32 = 950;
        let only_bin = ids.len() == 1 && ids[0] == desktop_items::RECYCLE_BIN;
        if only_bin && desktop_items::recycle_bin_empty() != Some(true) {
            ours.push(Entry::Icon(
                "icono.vaciar-papelera",
                EMPTY_BIN,
                crate::strings::text().empty_recycle_bin.into(),
                crate::icons::DELETE,
            ));
        }
        let target = if ids.len() == 1 {
            crate::menu::ShellTarget::Item(&ids[0])
        } else {
            crate::menu::ShellTarget::Items(&ids)
        };
        let choice = crate::menu::show_shell(
            self.menu_ctx(),
            self.desks[i].hwnd,
            at.0,
            at.1,
            &target,
            &ours,
            true,
        );
        match choice {
            crate::menu::ShellChoice::Rename => self.ask_icon_name(&ids[0]),
            crate::menu::ShellChoice::Ours(899) => self.set_category(&ids, None),
            crate::menu::ShellChoice::Ours(PIN) => self.pin_path(&ids[0]),
            crate::menu::ShellChoice::Ours(EMPTY_BIN) => {
                let text = crate::strings::text();
                if super::confirm(text.empty_recycle_bin, text.empty_recycle_bin_body) {
                    // Blocks while Windows deletes: worker thread. The
                    // 1 s desk poll flips the icon (refresh_recycle_bin
                    // + forget_image) and redraws the desks.
                    std::thread::spawn(|| {
                        desktop_items::empty_recycle_bin();
                    });
                }
            }
            crate::menu::ShellChoice::Ours(n)
                if (800..800 + DESK_GROUPS.len() as u32).contains(&n) =>
            {
                let key = DESK_GROUPS[(n - 800) as usize].key();
                self.set_category(&ids, Some(key));
            }
            _ => {}
        }
        // A copy, delete or rename shows in the folder within a moment.
        self.request_desk_items();
    }
}

/// 0.8.1: si una categoría se dibuja como pestaña
/// (`rolled`) y si se expande como overlay, según su
/// auto-ocultar, su colapso manual, el hover y si hay un
/// arrastre de categoría en curso. Arrastrando, ninguna
/// auto-ocultable se expande: la arrastrada se mueve como
/// pestaña y las demás no se abren encima; al soltar, el
/// hover normal decide otra vez. Sin arrastre es la regla
/// de siempre (0.7.8).
fn fence_rolled_overlay(
    auto_hide: bool,
    collapsed: bool,
    hovered: bool,
    arrastrando: bool,
) -> (bool, bool) {
    let rolled = collapsed || (auto_hide && (!hovered || arrastrando));
    let overlay = auto_hide && !collapsed && hovered && !arrastrando;
    (rolled, overlay)
}

/// 0.7.9: la única categoría auto-ocultable que se expande este
/// frame, entre las candidatas (auto-ocultables, sin colapsar a
/// mano, con el puntero sobre su sitio del frame anterior).
///
/// - Si el puntero está sobre la pestaña (el título) de una
///   candidata nueva y esa pestaña no está tapada por el overlay
///   anterior, gana la nueva: al expandir otra, la anterior se
///   colapsa sola a su pestaña exacta.
/// - Si no, la que ya estaba expandida se queda mientras el
///   puntero siga dentro de ella, aunque debajo de su overlay
///   queden pestañas de otras (esas no se ven: no cuentan).
/// - Sin anterior (pestañas solapadas a mano), gana la última,
///   la que se dibuja encima.
///
/// Sin candidatas no se expande ninguna. Nunca dos.
fn ganadora_overlay(
    candidatas: &[(&str, Rect, bool)],
    anterior: Option<(&str, Rect)>,
    pointer: (f32, f32),
    fence_head: f32,
) -> Option<String> {
    let (px, py) = pointer;
    let tapada = anterior.is_some_and(|(_, r)| r.contains(px, py));
    if let Some((key, _, _)) = candidatas.iter().rev().find(|(key, r, pestana_vertical)| {
        anterior.map(|(a, _)| a) != Some(*key)
            && !tapada
            && px >= r.x
            && px < r.right()
            && py >= r.y
            // 0.8.0: en la pestaña vertical toda la tira es
            // pestaña; en la horizontal, solo su cabecera.
            && (*pestana_vertical || py < r.y + fence_head)
            && py < r.bottom()
    }) {
        return Some((*key).to_string());
    }
    if let Some((anterior, _)) = anterior
        && candidatas.iter().any(|(key, _, _)| *key == anterior)
    {
        return Some(anterior.to_string());
    }
    candidatas.last().map(|(key, _, _)| (*key).to_string())
}

fn cell_rect(work: Rect, cell: (f32, f32), c: u32, r: u32) -> Rect {
    Rect::new(
        work.x + c as f32 * cell.0,
        work.y + r as f32 * cell.1,
        cell.0,
        cell.1,
    )
}

fn cell_of_rect(work: Rect, cell: (f32, f32), rect: &Rect) -> (i64, i64) {
    (
        ((rect.x - work.x) / cell.0).round().max(0.0) as i64,
        ((rect.y - work.y) / cell.1).round().max(0.0) as i64,
    )
}

fn cell_at_point(
    work: Rect,
    cell: (f32, f32),
    point: (f32, f32),
    cols: u32,
    rows: u32,
) -> (i64, i64) {
    (
        (((point.0 - work.x) / cell.0).floor() as i64).clamp(0, i64::from(cols) - 1),
        (((point.1 - work.y) / cell.1).floor() as i64).clamp(0, i64::from(rows) - 1),
    )
}

fn band_rect(a: (f32, f32), b: (f32, f32)) -> Rect {
    Rect::new(
        a.0.min(b.0),
        a.1.min(b.1),
        (a.0 - b.0).abs(),
        (a.1 - b.1).abs(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_target_uses_the_selected_icon_cell_size() {
        let work = Rect::new(100.0, 50.0, 1200.0, 800.0);
        for size in [16, 32, 46, 64] {
            let cell = widgets::icon_cell(size);
            let point = (work.x + cell.0 * 1.5, work.y + cell.1 * 2.5);

            assert_eq!(cell_at_point(work, cell, point, 4, 4), (1, 2));
        }
    }

    #[test]
    fn solo_una_categoria_autoocultable_expandida_a_la_vez() {
        // Juegos expandida como overlay (0.7.8) tapando la
        // pestaña de otra categoría que queda debajo.
        let juegos = Rect::new(100.0, 50.0, 300.0, 420.0);
        let otra_tab = Rect::new(100.0, 200.0, 300.0, 38.0);
        let candidatas = [("juegos", juegos, false), ("otra", otra_tab, false)];
        // Puntero dentro de Juegos y sobre la pestaña tapada de
        // la otra: se queda Juegos, la otra NO se expande
        // encimada (el fallo de la captura).
        assert_eq!(
            ganadora_overlay(&candidatas, Some(("juegos", juegos)), (200.0, 210.0), 38.0)
                .as_deref(),
            Some("juegos")
        );
        // Puntero en el cuerpo de Juegos, sin pestañas debajo.
        assert_eq!(
            ganadora_overlay(&candidatas, Some(("juegos", juegos)), (200.0, 400.0), 38.0)
                .as_deref(),
            Some("juegos")
        );
        // El puntero sale a la pestaña visible de otra categoría
        // (fuera del overlay de Juegos): gana la nueva y Juegos
        // se colapsa sola a su pestaña exacta.
        let visible_tab = Rect::new(500.0, 50.0, 300.0, 38.0);
        assert_eq!(
            ganadora_overlay(
                &[("otra", visible_tab, false)],
                Some(("juegos", juegos)),
                (600.0, 60.0),
                38.0
            )
            .as_deref(),
            Some("otra")
        );
        // Sin anterior y dos pestañas solapadas a mano bajo el
        // puntero: solo una, la que se dibuja encima (la última).
        let a = Rect::new(100.0, 50.0, 300.0, 38.0);
        let b = Rect::new(150.0, 50.0, 300.0, 38.0);
        assert_eq!(
            ganadora_overlay(
                &[("a", a, false), ("b", b, false)],
                None,
                (200.0, 60.0),
                38.0
            )
            .as_deref(),
            Some("b")
        );
        // Una sola candidata sin anterior: ella.
        assert_eq!(
            ganadora_overlay(&[("a", a, false)], None, (200.0, 60.0), 38.0).as_deref(),
            Some("a")
        );
        // Sin candidatas (puntero fuera de todas): ninguna; la
        // anterior vuelve a su pestaña.
        assert_eq!(
            ganadora_overlay(&[], Some(("juegos", juegos)), (900.0, 900.0), 38.0),
            None
        );
        // 0.8.0: pestaña vertical (tira 34x180): el puntero en
        // su mitad baja también es «sobre la pestaña» y gana a
        // la expandida anterior si esta no la tapa.
        let tira = Rect::new(500.0, 50.0, 34.0, 180.0);
        assert_eq!(
            ganadora_overlay(
                &[("juegos", juegos, false), ("otra", tira, true)],
                Some(("juegos", juegos)),
                (517.0, 200.0),
                38.0
            )
            .as_deref(),
            Some("otra")
        );
        // Pero si el overlay anterior tapa la tira, no cuenta.
        let tapada = Rect::new(150.0, 50.0, 34.0, 180.0);
        assert_eq!(
            ganadora_overlay(
                &[("juegos", juegos, false), ("otra", tapada, true)],
                Some(("juegos", juegos)),
                (167.0, 200.0),
                38.0
            )
            .as_deref(),
            Some("juegos")
        );
    }

    #[test]
    fn arrastrando_una_categoria_autoocultable_no_se_expande() {
        // Hover normal sin arrastre: se expande (0.7.8).
        assert_eq!(
            fence_rolled_overlay(true, false, true, false),
            (false, true)
        );
        // Sin hover: pestaña.
        assert_eq!(
            fence_rolled_overlay(true, false, false, false),
            (true, false)
        );
        // 0.8.1: arrastrando (aunque el puntero siga encima,
        // que es lo normal al arrastrarla): pestaña, sin
        // expandirse durante el arrastre.
        assert_eq!(fence_rolled_overlay(true, false, true, true), (true, false));
        // Al soltar vuelve el hover normal: expandida otra vez.
        assert_eq!(
            fence_rolled_overlay(true, false, true, false),
            (false, true)
        );
        // Colapsada a mano: pestaña siempre, arrastre o no.
        assert_eq!(fence_rolled_overlay(true, true, true, false), (true, false));
        assert_eq!(fence_rolled_overlay(false, true, true, true), (true, false));
        // Sin auto-ocultar: la caja de siempre, expandida
        // también mientras se arrastra.
        assert_eq!(
            fence_rolled_overlay(false, false, false, true),
            (false, false)
        );
        assert_eq!(
            fence_rolled_overlay(false, false, true, true),
            (false, false)
        );
    }

    #[test]
    fn expandida_overlay_gana_todo_el_punto_que_tapa() {
        // 0.8.4, el caso exacto de Tony (capturas 2026-12-22):
        // «Creatividad» auto-ocultable expandida (10 iconos)
        // dibujada encima tapando la pestaña colapsada «Google»
        // justo detrás; el clic en ArtCraft Launcher (fila
        // superior, centro) no lo abría porque el hit-testing
        // lo ganaba la pestaña tapada. Todas las rutas (clic y
        // doble clic vía icono, asa/flecha, hover, rueda y menú
        // vía caja/icono) resuelven con estas dos funciones.
        let creatividad = Rect::new(100.0, 50.0, 360.0, 320.0);
        let overlay = Some(("creativity", creatividad));
        // Pestaña horizontal de Google detrás: su franja de
        // título (asa) pasa justo bajo ArtCraft.
        let google_tab = Rect::new(100.0, 104.0, 560.0, 38.0);
        let fences = vec![
            ("google".to_string(), google_tab),
            ("creativity".to_string(), creatividad),
        ];
        let artcraft = Rect::new(220.0, 96.0, 80.0, 92.0);
        let icons = vec![
            // Icono suelto y de otra caja, tapados tras ArtCraft.
            ("suelto".to_string(), artcraft, false),
            ("de-otra-caja".to_string(), artcraft, false),
            ("artcraft".to_string(), artcraft, true),
            // Hueco de la expandida con un suelto tapado detrás.
            (
                "suelto-en-hueco".to_string(),
                Rect::new(120.0, 300.0, 80.0, 92.0),
                false,
            ),
        ];
        let punto = (260.0, 130.0);
        // El icono de la expandida gana el clic (y el doble
        // clic, que abre el ancla de ese mismo press).
        assert_eq!(
            icono_ganador(&icons, overlay, punto, &[]).map(|(id, _)| id),
            Some("artcraft".to_string())
        );
        // El asa de la pestaña tapada NO agarra el punto: en el
        // cuerpo de la expandida no hay asa que gane y el press
        // cae al icono. (Acepta = el de `press_fence`.)
        let asa = |_: &str, r: Rect| {
            r.contains(punto.0, punto.1)
                && (punto.1 < r.y + 38.0 || widgets::fence_es_pestana_vertical(r, 1.0))
        };
        assert_eq!(caja_ganadora(&fences, overlay, punto, asa), None);
        // Igual con Google como pestaña vertical (toda la tira
        // es asa) tapada tras el icono.
        let fences_vertical = vec![
            ("google".to_string(), Rect::new(241.0, 50.0, 38.0, 240.0)),
            ("creativity".to_string(), creatividad),
        ];
        assert_eq!(caja_ganadora(&fences_vertical, overlay, punto, asa), None);
        // Y con la flecha de la tapada justo bajo el icono: no
        // se pliega Google, gana ArtCraft.
        let fences_flecha = vec![
            ("google".to_string(), Rect::new(60.0, 104.0, 244.0, 38.0)),
            ("creativity".to_string(), creatividad),
        ];
        let flecha =
            |_: &str, r: Rect| widgets::fence_arrow_rect(r, 1.0, 1.0).contains(punto.0, punto.1);
        assert_eq!(caja_ganadora(&fences_flecha, overlay, punto, flecha), None);
        // Hueco de la expandida sobre un suelto tapado: ni
        // icono ni asa de detrás; la caja ganadora (rueda,
        // menú, drop) es la expandida en toda su superficie.
        let hueco = (150.0, 330.0);
        assert_eq!(icono_ganador(&icons, overlay, hueco, &[]), None);
        assert_eq!(
            caja_ganadora(&fences, overlay, hueco, |_, r| r.contains(hueco.0, hueco.1))
                .map(|(key, _)| key),
            Some("creativity".to_string())
        );
        // Su propio título y su flecha siguen siendo suyos:
        // arrastrarla y plegarla no se rompen.
        let titulo = (200.0, 65.0);
        assert_eq!(
            caja_ganadora(&fences, overlay, titulo, |_, r| {
                r.contains(titulo.0, titulo.1) && titulo.1 < r.y + 38.0
            })
            .map(|(key, _)| key),
            Some("creativity".to_string())
        );
        let su_flecha = (430.0, 65.0);
        assert_eq!(
            caja_ganadora(&fences, overlay, su_flecha, |_, r| {
                widgets::fence_arrow_rect(r, 1.0, 1.0).contains(su_flecha.0, su_flecha.1)
            })
            .map(|(key, _)| key),
            Some("creativity".to_string())
        );
        // Fuera de la expandida, la parte visible de Google
        // vuelve a ganar su punto (hover no la expande desde
        // dentro, pero su pestaña visible sí responde).
        let visible = (550.0, 120.0);
        assert_eq!(
            caja_ganadora(&fences, overlay, visible, |_, r| {
                r.contains(visible.0, visible.1) && visible.1 < r.y + 38.0
            })
            .map(|(key, _)| key),
            Some("google".to_string())
        );
        // Al colapsar (sin overlay) todo vuelve a la
        // normalidad: el mismo punto es otra vez de Google.
        let colapsadas = vec![
            (
                "creativity".to_string(),
                Rect::new(100.0, 50.0, 360.0, 38.0),
            ),
            ("google".to_string(), google_tab),
        ];
        assert_eq!(
            caja_ganadora(&colapsadas, None, punto, asa).map(|(key, _)| key),
            Some("google".to_string())
        );
    }

    #[test]
    fn drag_target_clamps_to_the_grid_edges() {
        let work = Rect::new(100.0, 50.0, 500.0, 400.0);
        let cell = widgets::icon_cell(32);

        assert_eq!(cell_at_point(work, cell, (0.0, 0.0), 4, 4), (0, 0));
        assert_eq!(cell_at_point(work, cell, (900.0, 900.0), 4, 4), (3, 3));
    }
}
