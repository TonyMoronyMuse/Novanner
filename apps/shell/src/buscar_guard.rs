//! 0.8.8: vigilancia de la ventana «Buscar» de Windows (SearchHost).
//!
//! El ajuste «Ventana Buscar de Windows apagada» de Rendimiento › RAM
//! (0.8.7) dejaba los valores HKCU en 0 y terminaba SearchHost al
//! aplicar, pero Windows lo relanzaba (precarga al iniciar sesión o
//! al invocar la búsqueda) y volvía a residente con sus ~132 MB.
//! Mientras el ajuste siga aplicado —esos dos valores en 0— este
//! hilo revisa cada pocos segundos y termina SOLO SearchHost.exe
//! (nombre exacto y, si la ruta se puede leer, dentro de SystemApps:
//! un impostor con ese nombre en otra carpeta no se toca), nunca
//! Explorer ni ningún otro proceso. Restaurar el ajuste devuelve los
//! valores anteriores y la vigilancia se apaga sola en la siguiente
//! revisión: no hay estado propio que limpiar. Sin tocar archivos
//! del sistema ni claves Policies. Cada desaparición queda en
//! `novanner.log` como línea `buscar:` (con freno para no llenarlo).

use std::time::Duration;

/// Cada cuánto se revisa. Una foto de procesos cada 2 s es ruido
/// despreciable de CPU y SearchHost no vive más que eso.
const INTERVAL: Duration = Duration::from_secs(2);

/// La vigilancia está activa solo si el ajuste sigue aplicado: los
/// dos valores que escribe el ajuste están en 0. Si falta alguno o
/// vale otra cosa (nunca se aplicó, o se restauró), no se toca nada.
fn vigilancia_activa(searchbox_taskbar_mode: Option<u32>, dynamic_search_box: Option<u32>) -> bool {
    searchbox_taskbar_mode == Some(0) && dynamic_search_box == Some(0)
}

/// Solo ese nombre exacto, nunca Explorer ni el indexador.
fn is_search_host_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("SearchHost.exe")
}

/// Arranca el hilo de vigilancia (una sola vez, desde el shell ya
/// dueño del mutex de instancia única).
pub fn start() {
    #[cfg(windows)]
    {
        let _ = std::thread::Builder::new()
            .name("buscar-guard".into())
            .spawn(run);
    }
}

#[cfg(windows)]
fn read_dword(key: &str, value: &str) -> Option<u32> {
    use windows::{
        Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        core::HSTRING,
    };
    let key = HSTRING::from(key);
    let value = HSTRING::from(value);
    let mut data = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: buffer y tamaño válidos; solo lee HKCU.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            &value,
            RRF_RT_REG_DWORD,
            None,
            Some((&mut data as *mut u32).cast()),
            Some(&mut size),
        )
        .ok()
        .ok()?;
    }
    (size == size_of::<u32>() as u32).then_some(data)
}

#[cfg(windows)]
fn ajuste_aplicado() -> bool {
    vigilancia_activa(
        read_dword(
            r"Software\Microsoft\Windows\CurrentVersion\Search",
            "SearchboxTaskbarMode",
        ),
        read_dword(
            r"Software\Microsoft\Windows\CurrentVersion\SearchSettings",
            "IsDynamicSearchBoxEnabled",
        ),
    )
}

/// Termina los SearchHost.exe vivos (verificando ruta SystemApps si
/// se puede leer). Devuelve cuántos terminó.
#[cfg(windows)]
fn terminate_search_host() -> usize {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            Threading::{
                OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
                PROCESS_TERMINATE, TerminateProcess,
            },
        },
    };
    let me = std::process::id();
    let mut killed = 0usize;
    // SAFETY: snapshot cerrado abajo; entradas de datos planos; cada
    // handle abierto se cierra en la misma vuelta.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return 0;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let pid = entry.th32ProcessID;
                let name = String::from_utf16_lossy(
                    &entry.szExeFile[..entry
                        .szExeFile
                        .iter()
                        .position(|c| *c == 0)
                        .unwrap_or(entry.szExeFile.len())],
                );
                if pid > 4 && pid != me && is_search_host_name(&name) {
                    if let Ok(process) = OpenProcess(
                        PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                        false,
                        pid,
                    ) {
                        let mut buffer = [0u16; 520];
                        let mut len = buffer.len() as u32;
                        let path_ok = match QueryFullProcessImageNameW(
                            process,
                            PROCESS_NAME_WIN32,
                            windows::core::PWSTR(buffer.as_mut_ptr()),
                            &mut len,
                        ) {
                            Ok(()) => {
                                let path =
                                    String::from_utf16_lossy(&buffer[..len as usize])
                                        .to_ascii_lowercase();
                                path.contains(r"\systemapps\")
                                    && path.ends_with(r"\searchhost.exe")
                            }
                            // Sin ruta legible no se toca: mejor un
                            // SearchHost vivo que matar un impostor
                            // o un proceso ajeno con ese nombre.
                            Err(_) => false,
                        };
                        if path_ok && TerminateProcess(process, 0).is_ok() {
                            killed += 1;
                        }
                        let _ = CloseHandle(process);
                    }
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
    }
    killed
}

#[cfg(windows)]
fn run() {
    let mut activa = false;
    let mut sin_log = 0usize;
    let mut ultimo_log = std::time::Instant::now() - Duration::from_secs(3600);
    loop {
        let ahora = ajuste_aplicado();
        if ahora != activa {
            activa = ahora;
            norbanner_shell::log::line(if activa {
                "buscar: vigilancia activa (ajuste aplicado); SearchHost se terminará si Windows lo relanza"
            } else {
                "buscar: vigilancia apagada (ajuste no aplicado o restaurado)"
            });
        }
        if activa {
            let killed = terminate_search_host();
            if killed > 0 {
                sin_log += killed;
                if ultimo_log.elapsed() >= Duration::from_secs(60) {
                    norbanner_shell::log::line(&format!(
                        "buscar: vigilancia terminó SearchHost ({sin_log} procesos desde el último aviso)"
                    ));
                    sin_log = 0;
                    ultimo_log = std::time::Instant::now();
                }
            }
        }
        std::thread::sleep(INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vigilancia_solo_con_el_ajuste_aplicado() {
        assert!(vigilancia_activa(Some(0), Some(0)));
        // Nunca aplicado (valores ausentes) o restaurado: no se toca.
        assert!(!vigilancia_activa(None, None));
        assert!(!vigilancia_activa(Some(1), Some(0)));
        assert!(!vigilancia_activa(Some(0), Some(1)));
        assert!(!vigilancia_activa(Some(0), None));
        assert!(!vigilancia_activa(None, Some(0)));
    }

    #[test]
    fn solo_search_host_exacto() {
        assert!(is_search_host_name("SearchHost.exe"));
        assert!(is_search_host_name("searchhost.EXE"));
        assert!(!is_search_host_name("explorer.exe"));
        assert!(!is_search_host_name("SearchIndexer.exe"));
        assert!(!is_search_host_name("SearchHost.exe.bak"));
    }
}
