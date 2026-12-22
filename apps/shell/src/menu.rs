//! Right-click menus, drawn by Novanner (see `popup`): its own entries
//! and, for files and the desktop, Windows' own commands (Open with, Send
//! to, New, Paste…) read from the menu Windows builds for them.
//!
//! Novanner 0.7.7: cada entrada propia lleva su id estable del
//! catálogo `norbanner_config::menu_contextual` (`grupo.entrada`, o
//! `""` para valores dinámicos como un estilo o una fuente). Las que
//! el usuario apagó en Configuración › Escritorio › Menú contextual
//! (`Ctx::ocultas`) no se dibujan: un submenú que queda vacío tampoco,
//! y los separadores se limpian (ni al principio, ni al final, ni
//! dobles).
//!
//! Novanner 0.7.8: en el clic derecho del fondo del escritorio
//! también se ocultan las entradas de Windows y de otras
//! aplicaciones que el usuario apagó (ids dinámicos `windows.…`,
//! derivados del verbo canónico o de la etiqueta con
//! `menu_contextual::id_externa`, la misma función que usa
//! Configuración para inventariarlas). Solo se filtran de este
//! menú que dibuja Novanner: no se toca el registro de terceros,
//! así que en el Explorer original siguen saliendo. En los menús
//! de archivos/carpetas las entradas de Windows no se filtran.
//!
//! Novanner 0.7.9: el submenú «Añadir widget» va uno a uno: los
//! ocho widgets propios llevan su id `anadir-widget.<tipo>` y
//! cada widget de plugin instalado su id dinámico
//! `anadir-widget.plugin-<id>` (clave owned, `Entry::IconOwned`).
//! Si se apagan todos, el submenú queda vacío y `filtrar` lo
//! quita entero, sin separadores huérfanos.

use std::sync::Arc;

use norbanner_theme::Palette;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        UI::{
            Shell::{
                BHID_SFUIObject, CMF_CANRENAME, CMF_NORMAL, CMIC_MASK_PTINVOKE,
                CMINVOKECOMMANDINFOEX, GCS_VERBW, IContextMenu, IContextMenu2, IContextMenu3,
                IShellItem, SHCreateItemFromParsingName, SHGetDesktopFolder,
            },
            WindowsAndMessaging::{
                CreatePopupMenu, DestroyMenu, GetMenuItemCount, GetMenuItemInfoW, HMENU,
                MENUITEMINFOW, MFS_CHECKED, MFS_DEFAULT, MFS_DISABLED, MFT_SEPARATOR, MIIM_BITMAP,
                MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, SW_SHOWNORMAL,
            },
        },
    },
    core::{HSTRING, Interface, PCSTR, PCWSTR, PSTR, PWSTR},
};

use crate::{
    popup::{self, Look, Node},
    render::Gpu,
};

/// One line of a simple menu: its catalogue id (see the module
/// note), the choice id returned and its label. `None` draws a
/// separator.
pub type Item<'a> = Option<(&'static str, u32, &'a str)>;

/// A line of a menu with submenus, check marks and icons. The first
/// field of each variant is the entry's catalogue id (`""` for a
/// dynamic value, which is never hidden on its own).
#[derive(Clone)]
pub enum Entry {
    Item(&'static str, u32, String),
    /// An item with a Material Symbols icon.
    Icon(&'static str, u32, String, char),
    /// 0.7.9: como `Icon`, con clave dinámica owned (un widget
    /// de plugin en «Añadir widget»: su id depende de lo
    /// instalado, no es del catálogo estático).
    IconOwned(String, u32, String, char),
    /// An item with a check mark when `true`.
    Check(&'static str, u32, String, bool),
    Separator,
    /// A submenu with an icon.
    SubIcon(&'static str, String, char, Vec<Entry>),
}

impl Entry {
    fn clave(&self) -> &str {
        match self {
            Entry::Item(clave, ..) | Entry::Icon(clave, ..) | Entry::Check(clave, ..) => clave,
            Entry::IconOwned(clave, ..) => clave,
            Entry::SubIcon(clave, ..) => clave,
            Entry::Separator => "",
        }
    }
}

/// Las entradas que se dibujan con estas ocultas: fuera las apagadas,
/// fuera los submenús que quedan vacíos (o solo con separadores) y
/// separadores limpios. Sin ocultas devuelve lo mismo de siempre,
/// salvo separadores sobrantes que ya no debían estar.
fn filtrar(entries: &[Entry], ocultas: &[String]) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for entry in entries {
        if !norbanner_config::menu_contextual::visible(ocultas, entry.clave()) {
            continue;
        }
        match entry {
            Entry::Separator => {
                if out
                    .last()
                    .is_some_and(|last| !matches!(last, Entry::Separator))
                {
                    out.push(Entry::Separator);
                }
            }
            Entry::SubIcon(clave, label, glyph, children) => {
                let children = filtrar(children, ocultas);
                if children.iter().any(|c| !matches!(c, Entry::Separator)) {
                    out.push(Entry::SubIcon(clave, label.clone(), *glyph, children));
                }
            }
            other => out.push(other.clone()),
        }
    }
    while out
        .last()
        .is_some_and(|last| matches!(last, Entry::Separator))
    {
        out.pop();
    }
    out
}

/// What a menu needs to draw itself: the renderer and the theme.
#[derive(Clone, Copy)]
pub struct Ctx<'a> {
    pub gpu: &'a Gpu,
    pub palette: Palette,
    /// The liquid glass theme's tint and colour, while it is on.
    pub glass: Option<(f32, norbanner_theme::Color)>,
    /// The desktop moves: the glass shows it live.
    pub moving: bool,
    /// The rounding scale every corner's radius is multiplied by.
    pub rounding: f32,
    /// Novanner 0.7.7: catalogue ids switched off in Settings
    /// (`menuOcultas`); empty shows everything, as always.
    pub ocultas: &'a [String],
}

/// Shows the menu at the screen point (`x`, `y`) and waits for a choice:
/// the chosen item's id, or `None` if the menu was dismissed.
pub fn show(ctx: Ctx, owner: HWND, x: i32, y: i32, items: &[Item]) -> Option<u32> {
    let entries: Vec<Entry> = items
        .iter()
        .map(|item| match item {
            Some((clave, id, label)) => Entry::Item(clave, *id, (*label).to_string()),
            None => Entry::Separator,
        })
        .collect();
    show_entries(ctx, owner, x, y, &entries)
}

/// As `show`, with submenus, check marks and icons.
pub fn show_entries(ctx: Ctx, owner: HWND, x: i32, y: i32, entries: &[Entry]) -> Option<u32> {
    let entries = filtrar(entries, ctx.ocultas);
    if entries.is_empty() {
        // Todo apagado en Configuración: no hay menú que mostrar.
        return None;
    }
    let nodes = nodes(&entries, 0);
    popup::run(
        ctx.gpu,
        owner,
        x,
        y,
        nodes,
        Look {
            palette: ctx.palette,
            glass: ctx.glass,
            moving: ctx.moving,
            rounding: ctx.rounding,
        },
        &mut |_| Vec::new(),
    )
}

/// `entries` as the menu draws them, their ids moved up by `offset`.
fn nodes(entries: &[Entry], offset: u32) -> Vec<Node> {
    entries
        .iter()
        .map(|entry| match entry {
            Entry::Item(_, id, label) => Node::item(id + offset, label.clone()),
            Entry::Icon(_, id, label, glyph) | Entry::IconOwned(_, id, label, glyph) => Node {
                glyph: Some(*glyph),
                ..Node::item(id + offset, label.clone())
            },
            Entry::Check(_, id, label, on) => Node {
                checked: *on,
                ..Node::item(id + offset, label.clone())
            },
            Entry::Separator => Node::separator(),
            Entry::SubIcon(_, label, glyph, children) => Node {
                glyph: Some(*glyph),
                children: nodes(children, offset),
                ..Node::item(0, label.clone())
            },
        })
        .collect()
}

/// What Windows' own menu is for.
pub enum ShellTarget<'a> {
    /// A file, folder or shell item, by parsing name.
    Item(&'a str),
    /// Several files or folders at once.
    Items(&'a [String]),
    /// The Desktop folder's background (New, Paste, Display settings…).
    Background,
}

/// What came of a menu with Windows' own commands.
#[derive(Debug, PartialEq, Eq)]
pub enum ShellChoice {
    /// Dismissed, or a Windows command that ran by itself.
    Done,
    /// One of our own entries.
    Ours(u32),
    /// "Rename": the caller handles it.
    Rename,
}

thread_local! {
    /// The Windows menu being shown, so its submenus can fill in.
    static ACTIVE: std::cell::RefCell<Option<IContextMenu2>> = const { std::cell::RefCell::new(None) };
}

/// Hands menu messages a Windows context menu needs to it while one is
/// shown (some shell extensions draw their own items). Called first by the
/// shell's window procedure.
pub fn forward(msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    const WM_DRAWITEM: u32 = 0x002B;
    const WM_MEASUREITEM: u32 = 0x002C;
    const WM_INITMENUPOPUP: u32 = 0x0117;
    const WM_MENUCHAR: u32 = 0x0120;
    if !matches!(
        msg,
        WM_DRAWITEM | WM_MEASUREITEM | WM_INITMENUPOPUP | WM_MENUCHAR
    ) {
        return None;
    }
    ACTIVE.with(|active| {
        let active = active.borrow();
        let menu = active.as_ref()?;
        Some(handle(menu, msg, wparam, lparam))
    })
}

fn handle(menu: &IContextMenu2, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let mut result = LRESULT(0);
    // SAFETY: Hands a menu message to the menu that owns it.
    unsafe {
        if let Ok(menu3) = menu.cast::<IContextMenu3>() {
            let _ = menu3.HandleMenuMsg2(msg, wparam, lparam, Some(&mut result));
        } else {
            let _ = menu.HandleMenuMsg(msg, wparam, lparam);
        }
    }
    result
}

/// Shows Windows' own commands for `target` (as Explorer does) in
/// Norbanner's menu, with `ours` on top, and runs the Windows command
/// chosen.
pub fn show_shell(
    ctx: Ctx,
    owner: HWND,
    x: i32,
    y: i32,
    target: &ShellTarget,
    ours: &[Entry],
    can_rename: bool,
) -> ShellChoice {
    const OURS: u32 = 0x8000;
    // SAFETY: Documented shell calls; the Windows menu and the shell's
    // menu object live until the end of this function.
    unsafe {
        let shell: Option<IContextMenu> = match target {
            ShellTarget::Item(id) => {
                SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(*id), None)
                    .and_then(|item| item.BindToHandler(None, &BHID_SFUIObject))
                    .ok()
            }
            ShellTarget::Items(ids) => several(ids),
            ShellTarget::Background => SHGetDesktopFolder()
                .and_then(|folder| folder.CreateViewObject(owner))
                .ok(),
        };
        let ours = filtrar(ours, ctx.ocultas);
        let mut items = nodes(&ours, OURS);
        let windows_menu = CreatePopupMenu().ok();
        if let (Some(shell), Some(menu)) = (&shell, windows_menu) {
            let flags = if can_rename {
                CMF_NORMAL | CMF_CANRENAME
            } else {
                CMF_NORMAL
            };
            let _ = shell.QueryContextMenu(menu, 0, 1, OURS - 1, flags);
            ACTIVE.with(|active| *active.borrow_mut() = shell.cast::<IContextMenu2>().ok());
            let mut theirs = read(menu);
            // 0.7.8: en el fondo del escritorio, fuera las entradas
            // de Windows/otras apps apagadas en Configuración
            // (ids `windows.…`); separadores limpios después.
            if matches!(target, ShellTarget::Background) {
                theirs.retain(|node| {
                    node.separator
                        || norbanner_config::menu_contextual::id_externa(
                            &if node.id > 0 {
                                verb_of(shell, node.id - 1)
                            } else {
                                String::new()
                            },
                            &node.label,
                        )
                        .is_none_or(|id| {
                            norbanner_config::menu_contextual::visible(ctx.ocultas, &id)
                        })
                });
                limpiar_separadores(&mut theirs);
            }
            // When our own "Empty Recycle Bin" entry (950) is present,
            // Explorer's duplicate "empty" verb goes: one entry only,
            // and ours does not invoke through the desktop layer.
            let ours_has_empty = ours.iter().any(|e| matches!(e, Entry::Icon(_, 950, _, _)));
            if ours_has_empty {
                theirs.retain(|node| {
                    node.separator
                        || node.id == 0
                        || !verb_of(shell, node.id - 1).eq_ignore_ascii_case("empty")
                });
            }
            if !items.is_empty() && !theirs.is_empty() {
                items.push(Node::separator());
            }
            items.extend(theirs);
        }
        if items.is_empty() {
            // Ni entradas propias (apagadas) ni de Windows: nada.
            ACTIVE.with(|active| *active.borrow_mut() = None);
            if let Some(menu) = windows_menu {
                let _ = DestroyMenu(menu);
            }
            return ShellChoice::Done;
        }
        let chosen = popup::run(
            ctx.gpu,
            owner,
            x,
            y,
            items,
            Look {
                palette: ctx.palette,
                glass: ctx.glass,
                moving: ctx.moving,
                rounding: ctx.rounding,
            },
            &mut |sub| {
                // A Windows submenu fills in as it opens ("Open with").
                ACTIVE.with(|active| {
                    if let Some(menu) = active.borrow().as_ref() {
                        handle(menu, 0x0117, WPARAM(sub as usize), LPARAM(0));
                    }
                });
                read(HMENU(sub as *mut _))
            },
        );
        ACTIVE.with(|active| *active.borrow_mut() = None);
        let result = match (chosen, &shell) {
            (None, _) | (Some(0), _) => ShellChoice::Done,
            (Some(id), _) if id >= OURS => ShellChoice::Ours(id - OURS),
            (Some(id), Some(shell)) => invoke(shell, owner, id - 1, POINT { x, y }),
            (Some(_), None) => ShellChoice::Done,
        };
        if let Some(menu) = windows_menu {
            let _ = DestroyMenu(menu);
        }
        result
    }
}

/// Sin separadores al principio, al final ni dobles (0.7.8, tras
/// filtrar entradas externas del menú del escritorio).
fn limpiar_separadores(nodes: &mut Vec<Node>) {
    nodes.retain({
        let mut anterior_sep = true; // el primero no puede ser separador
        move |node| {
            let keep = !(node.separator && anterior_sep);
            anterior_sep = node.separator;
            keep
        }
    });
    while nodes.last().is_some_and(|last| last.separator) {
        nodes.pop();
    }
}

/// The shell's menu for several items together.
unsafe fn several(ids: &[String]) -> Option<IContextMenu> {
    use windows::Win32::UI::Shell::{
        Common::ITEMIDLIST, ILFree, IShellItemArray, SHCreateShellItemArrayFromIDLists,
        SHParseDisplayName,
    };
    // SAFETY: Each ID list comes from the shell and is freed once the
    // array (which copies them) is made.
    unsafe {
        let mut lists: Vec<*const ITEMIDLIST> = Vec::new();
        for id in ids {
            let mut list: *mut ITEMIDLIST = std::ptr::null_mut();
            if SHParseDisplayName(&HSTRING::from(id.as_str()), None, &mut list, 0, None).is_ok()
                && !list.is_null()
            {
                lists.push(list);
            }
        }
        let array: Option<IShellItemArray> = SHCreateShellItemArrayFromIDLists(&lists).ok();
        for list in lists {
            ILFree(Some(list));
        }
        array?.BindToHandler(None, &BHID_SFUIObject).ok()
    }
}

/// The canonical verb of a shell menu command ("" when it has none).
unsafe fn verb_of(shell: &IContextMenu, command: u32) -> String {
    let mut verb = [0u16; 64];
    // SAFETY: The buffer has the length passed; the command is the shell's.
    let named = unsafe {
        shell
            .GetCommandString(
                command as usize,
                GCS_VERBW,
                None,
                PSTR(verb.as_mut_ptr().cast()),
                verb.len() as u32,
            )
            .is_ok()
    };
    if named {
        String::from_utf16_lossy(&verb[..verb.iter().position(|&c| c == 0).unwrap_or(0)])
    } else {
        String::new()
    }
}

/// Runs a Windows command (its offset in the shell's menu).
unsafe fn invoke(shell: &IContextMenu, owner: HWND, command: u32, at: POINT) -> ShellChoice {
    let command = command as usize;
    let mut verb = [0u16; 64];
    // SAFETY: The buffer has the length passed; the command is the shell's.
    unsafe {
        let named = shell
            .GetCommandString(
                command,
                GCS_VERBW,
                None,
                PSTR(verb.as_mut_ptr().cast()),
                verb.len() as u32,
            )
            .is_ok();
        let verb =
            String::from_utf16_lossy(&verb[..verb.iter().position(|&c| c == 0).unwrap_or(0)]);
        if named && verb.eq_ignore_ascii_case("rename") {
            return ShellChoice::Rename;
        }
        let info = CMINVOKECOMMANDINFOEX {
            cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
            // CMIC_MASK_UNICODE | CMIC_MASK_PTINVOKE
            fMask: 0x4000 | CMIC_MASK_PTINVOKE,
            hwnd: owner,
            lpVerb: PCSTR(command as *const u8),
            lpVerbW: PCWSTR(command as *const u16),
            nShow: SW_SHOWNORMAL.0,
            ptInvoke: at,
            ..Default::default()
        };
        let result = shell.InvokeCommand((&raw const info).cast());
        // Always logged: a shell verb that fails (or whose dialog never
        // came to the front) must not fail invisibly again.
        let hr = match &result {
            Ok(()) => 0,
            Err(e) => e.code().0,
        };
        norbanner_shell::log::line(&format!(
            "shell menu invoke verb={verb:?} command={command} HRESULT {hr:#010x}"
        ));
    }
    ShellChoice::Done
}

/// The lines of a Windows menu as Norbanner's menu shows them: labels
/// without their `&` keys, icons, check marks, submenus to fill on opening.
unsafe fn read(menu: HMENU) -> Vec<Node> {
    let mut items: Vec<Node> = Vec::new();
    // SAFETY: Reads a menu this thread owns; buffers have the sizes passed.
    unsafe {
        let count = GetMenuItemCount(Some(menu)).max(0) as u32;
        for i in 0..count {
            let mut info = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_SUBMENU | MIIM_STRING | MIIM_BITMAP,
                ..Default::default()
            };
            if GetMenuItemInfoW(menu, i, true, &mut info).is_err() {
                continue;
            }
            if info.fType.0 & MFT_SEPARATOR.0 != 0 {
                if items.last().is_some_and(|last| !last.separator) {
                    items.push(Node::separator());
                }
                continue;
            }
            let mut text = vec![0u16; info.cch as usize + 1];
            info.cch += 1;
            info.dwTypeData = PWSTR(text.as_mut_ptr());
            if GetMenuItemInfoW(menu, i, true, &mut info).is_err() {
                continue;
            }
            let label = clean(&String::from_utf16_lossy(
                &text[..text.iter().position(|&c| c == 0).unwrap_or(0)],
            ));
            if label.is_empty() {
                continue;
            }
            let state = info.fState.0;
            items.push(Node {
                id: info.wID,
                label,
                image: norbanner_shell::icons::menu_bitmap(info.hbmpItem.0 as isize).map(Arc::new),
                checked: state & MFS_CHECKED.0 != 0,
                disabled: state & MFS_DISABLED.0 != 0,
                bold: state & MFS_DEFAULT.0 != 0,
                lazy: (!info.hSubMenu.is_invalid()).then_some(info.hSubMenu.0 as isize),
                ..Node::default()
            });
        }
    }
    while items.last().is_some_and(|last| last.separator) {
        items.pop();
    }
    items
}

/// A menu label as shown: `&` keys removed (`&&` is a real `&`), and no
/// shortcut text after a tab.
fn clean(label: &str) -> String {
    let label = label.split('\t').next().unwrap_or_default();
    let mut out = String::with_capacity(label.len());
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            if chars.peek() == Some(&'&') {
                out.push('&');
                chars.next();
            }
            continue;
        }
        out.push(c);
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claves(entries: &[Entry]) -> Vec<&str> {
        entries
            .iter()
            .map(|entry| match entry {
                Entry::Separator => "|",
                other => other.clave(),
            })
            .collect()
    }

    #[test]
    fn filtrar_oculta_entradas_y_limpia_separadores() {
        let entries = vec![
            Entry::Icon("escritorio.editar", 1, "Editar".into(), 'a'),
            Entry::Separator,
            Entry::Icon("escritorio.actualizar", 3, "Actualizar".into(), 'b'),
            Entry::Separator,
            Entry::Icon("escritorio.ajustes", 8, "Ajustes".into(), 'c'),
        ];
        // Sin ocultas: lo de siempre.
        assert_eq!(
            claves(&filtrar(&entries, &[])),
            [
                "escritorio.editar",
                "|",
                "escritorio.actualizar",
                "|",
                "escritorio.ajustes"
            ]
        );
        // Ocultar la del medio no deja separadores dobles ni colgando.
        let ocultas = vec!["escritorio.actualizar".to_string()];
        assert_eq!(
            claves(&filtrar(&entries, &ocultas)),
            ["escritorio.editar", "|", "escritorio.ajustes"]
        );
        // Ocultar la primera no deja separador al principio.
        let ocultas = vec!["escritorio.editar".to_string()];
        assert_eq!(
            claves(&filtrar(&entries, &ocultas)),
            ["escritorio.actualizar", "|", "escritorio.ajustes"]
        );
        // Todo oculto: menú vacío (show_entries no lo muestra).
        let ocultas: Vec<String> = [
            "escritorio.editar",
            "escritorio.actualizar",
            "escritorio.ajustes",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
        assert!(filtrar(&entries, &ocultas).is_empty());
    }

    #[test]
    fn filtrar_submenu_vacio_desaparece_y_dinamicos_quedan() {
        let entries = vec![
            Entry::SubIcon(
                "escritorio.organizar",
                "Organizar".into(),
                'a',
                vec![
                    Entry::Check("escritorio.organizar-libre", 700, "Libre".into(), true),
                    Entry::Separator,
                    Entry::Icon("escritorio.organizar-nombre", 702, "Nombre".into(), 'b'),
                ],
            ),
            Entry::SubIcon(
                "widget.estilo",
                "Estilo".into(),
                'c',
                vec![Entry::Check("", 100, "Digital".into(), true)],
            ),
        ];
        // Un hijo oculto: el submenú sigue, sin separador colgando.
        let ocultas = vec!["escritorio.organizar-nombre".to_string()];
        let out = filtrar(&entries, &ocultas);
        assert_eq!(claves(&out), ["escritorio.organizar", "widget.estilo"]);
        let Entry::SubIcon(_, _, _, hijos) = &out[0] else {
            panic!("organizar debe seguir");
        };
        assert_eq!(claves(hijos), ["escritorio.organizar-libre"]);
        // Todos los hijos ocultos: el submenú entero desaparece.
        let ocultas: Vec<String> = ["escritorio.organizar-libre", "escritorio.organizar-nombre"]
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        assert_eq!(claves(&filtrar(&entries, &ocultas)), ["widget.estilo"]);
        // El submenú apagado desaparece aunque sus hijos no lo estén;
        // los valores dinámicos ("") nunca se ocultan solos.
        let ocultas = vec!["widget.estilo".to_string()];
        assert_eq!(
            claves(&filtrar(&entries, &ocultas)),
            ["escritorio.organizar"]
        );
    }

    #[test]
    fn filtrar_anadir_widget_uno_a_uno_y_todos_apagados_oculta_la_entrada() {
        // 0.7.9: el submenú real, con propios y de plugins.
        let hijos = vec![
            Entry::Icon("anadir-widget.clock", 600, "Reloj".into(), 'a'),
            Entry::Icon("anadir-widget.music", 601, "Música".into(), 'b'),
            Entry::Separator,
            Entry::IconOwned(
                "anadir-widget.plugin-pagina-web".into(),
                1000,
                "Página web".into(),
                'c',
            ),
            Entry::IconOwned(
                "anadir-widget.plugin-aplicacion".into(),
                1001,
                "Aplicación".into(),
                'd',
            ),
        ];
        let entries = vec![
            Entry::SubIcon(
                "escritorio.anadir-widget",
                "Añadir widget".into(),
                'e',
                hijos,
            ),
            Entry::Icon("escritorio.editar", 1, "Editar".into(), 'f'),
            Entry::Separator,
            Entry::Icon("escritorio.ajustes", 8, "Ajustes".into(), 'g'),
        ];
        // Sin ocultas: todo, en su orden.
        let out = filtrar(&entries, &[]);
        let Entry::SubIcon(_, _, _, hijos) = &out[0] else {
            panic!("añadir widget debe seguir");
        };
        assert_eq!(
            claves(hijos),
            [
                "anadir-widget.clock",
                "anadir-widget.music",
                "|",
                "anadir-widget.plugin-pagina-web",
                "anadir-widget.plugin-aplicacion",
            ]
        );
        // Apagar un propio y un plugin: fuera solo esos; el
        // separador entre grupos se queda porque quedan hijos a
        // ambos lados.
        let ocultas: Vec<String> = ["anadir-widget.clock", "anadir-widget.plugin-aplicacion"]
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        let out = filtrar(&entries, &ocultas);
        let Entry::SubIcon(_, _, _, hijos) = &out[0] else {
            panic!("añadir widget debe seguir");
        };
        assert_eq!(
            claves(hijos),
            [
                "anadir-widget.music",
                "|",
                "anadir-widget.plugin-pagina-web"
            ]
        );
        // Apagar todos los de plugin: sin separador colgando.
        let ocultas: Vec<String> = [
            "anadir-widget.plugin-pagina-web",
            "anadir-widget.plugin-aplicacion",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
        let out = filtrar(&entries, &ocultas);
        let Entry::SubIcon(_, _, _, hijos) = &out[0] else {
            panic!("añadir widget debe seguir");
        };
        assert_eq!(
            claves(hijos),
            ["anadir-widget.clock", "anadir-widget.music"]
        );
        // Todos apagados: la entrada «Añadir widget» desaparece
        // entera, sin submenú vacío ni separadores huérfanos; el
        // resto del menú queda como estaba.
        let ocultas: Vec<String> = [
            "anadir-widget.clock",
            "anadir-widget.music",
            "anadir-widget.plugin-pagina-web",
            "anadir-widget.plugin-aplicacion",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
        assert_eq!(
            claves(&filtrar(&entries, &ocultas)),
            ["escritorio.editar", "|", "escritorio.ajustes"]
        );
    }

    #[test]
    fn limpiar_separadores_tras_filtrar_externas() {
        let mut nodes = vec![
            Node::separator(),
            Node::item(1, "Ver"),
            Node::separator(),
            Node::separator(),
            Node::item(2, "Nuevo"),
            Node::separator(),
        ];
        limpiar_separadores(&mut nodes);
        let labels: Vec<&str> = nodes
            .iter()
            .map(|n| if n.separator { "|" } else { n.label.as_str() })
            .collect();
        assert_eq!(labels, ["Ver", "|", "Nuevo"]);
        let mut solo_seps = vec![Node::separator(), Node::separator()];
        limpiar_separadores(&mut solo_seps);
        assert!(solo_seps.is_empty());
    }

    #[test]
    fn labels_lose_their_keys_and_shortcuts() {
        assert_eq!(clean("&Abrir"), "Abrir");
        assert_eq!(clean("Copiar\tCtrl+C"), "Copiar");
        assert_eq!(clean("Tom && Jerry"), "Tom & Jerry");
    }
}
