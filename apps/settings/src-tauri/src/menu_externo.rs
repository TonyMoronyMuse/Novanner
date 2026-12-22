//! Novanner 0.7.8: inventario en vivo de las entradas que Windows
//! y otras aplicaciones agregan al clic derecho del escritorio
//! (Abrir en Terminal, Open Git Bash here, WizTree, NVIDIA App,
//! Nuevo, Configuración de pantalla, Personalizar…), para darles
//! un interruptor en Configuración › Escritorio › Menú contextual
//! igual que a las 73 propias.
//!
//! Se le pide a Windows el mismo menú que construye para el fondo
//! del escritorio (`SHGetDesktopFolder` + `QueryContextMenu`, lo
//! mismo que hace la shell al dibujarlo) y se leen sus entradas:
//! nada de tocar el registro de terceros. Cada entrada recibe el
//! id dinámico `windows.…` de
//! `norbanner_config::menu_contextual::id_externa` (verbo canónico
//! si la extensión lo da, etiqueta si no), que es el que la shell
//! filtra al dibujar su menú y el que se guarda en `menuOcultas`.

use serde::Serialize;

#[derive(Serialize)]
pub struct EntradaExterna {
    pub id: String,
    pub label: String,
}

/// Las entradas externas del clic derecho del escritorio, en el
/// orden en que Windows las pone. Vacío si Windows no da el menú
/// (la tarjeta muestra entonces solo las propias).
#[tauri::command]
pub async fn listar_menu_escritorio(window: tauri::Window) -> Vec<EntradaExterna> {
    let owner = window.hwnd().map_or(0, |hwnd| hwnd.0 as isize);
    tauri::async_runtime::spawn_blocking(move || inventariar(owner))
        .await
        .unwrap_or_default()
}

fn inventariar(owner: isize) -> Vec<EntradaExterna> {
    use windows::Win32::{
        Foundation::HWND,
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::{
            Shell::{CMF_NORMAL, GCS_VERBW, IContextMenu, SHGetDesktopFolder},
            WindowsAndMessaging::{
                CreatePopupMenu, DestroyMenu, GetMenuItemCount, GetMenuItemInfoW, MENUITEMINFOW,
                MFT_SEPARATOR, MIIM_FTYPE, MIIM_ID, MIIM_STRING, MIIM_SUBMENU,
            },
        },
    };
    use windows::core::{PSTR, PWSTR};

    // SAFETY: COM de apartamento para este hilo trabajador; el menú
    // y el objeto de la shell viven hasta el final de la función y
    // los búferes tienen el tamaño que se pasa.
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let mut out: Vec<EntradaExterna> = Vec::new();
        let shell: Option<IContextMenu> = SHGetDesktopFolder()
            .and_then(|folder| folder.CreateViewObject(HWND(owner as *mut _)))
            .ok();
        if let (Some(shell), Ok(menu)) = (&shell, CreatePopupMenu()) {
            // Mismos ids que usa la shell al dibujarlo (1..0x7fff).
            let _ = shell.QueryContextMenu(menu, 0, 1, 0x7fff, CMF_NORMAL);
            let count = GetMenuItemCount(Some(menu)).max(0) as u32;
            for i in 0..count {
                let mut info = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_FTYPE | MIIM_ID | MIIM_SUBMENU | MIIM_STRING,
                    ..Default::default()
                };
                if GetMenuItemInfoW(menu, i, true, &mut info).is_err()
                    || info.fType.0 & MFT_SEPARATOR.0 != 0
                {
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
                // El verbo canónico, como lo lee la shell al filtrar.
                let mut verb = [0u16; 64];
                let named = info.wID > 0
                    && shell
                        .GetCommandString(
                            (info.wID - 1) as usize,
                            GCS_VERBW,
                            None,
                            PSTR(verb.as_mut_ptr().cast()),
                            verb.len() as u32,
                        )
                        .is_ok();
                let verb = if named {
                    String::from_utf16_lossy(
                        &verb[..verb.iter().position(|&c| c == 0).unwrap_or(0)],
                    )
                } else {
                    String::new()
                };
                let Some(id) =
                    norbanner_config::menu_contextual::id_externa(&verb, &label)
                else {
                    continue;
                };
                // Un mismo id dos veces (verbo repetido): un solo
                // interruptor, la primera etiqueta que Windows dio.
                if !out.iter().any(|e| e.id == id) {
                    out.push(EntradaExterna { id, label });
                }
            }
            let _ = DestroyMenu(menu);
        }
        if com {
            CoUninitialize();
        }
        out
    }
}

/// La etiqueta como se muestra: sin las teclas `&` (`&&` es un `&`
/// de verdad) ni el atajo tras el tabulador. Igual que en la shell.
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
