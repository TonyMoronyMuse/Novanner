//! 0.7.0: pestaña «Desinstalar» de Configuración. Lógica pura del
//! parseo seguro de `UninstallString`/`QuietUninstallString` del
//! registro de Windows y de qué entradas son componentes del sistema.
//! La regla: se lanza el desinstalador OFICIAL del programa (exe +
//! argumentos validados, sin shell), MSI vía `msiexec /x {GUID}`;
//! nunca se borran carpetas ni registro a la fuerza.

/// Un comando de desinstalación ya parseado: ejecutable y argumentos,
/// listos para lanzar sin pasar por ningún shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comando {
    pub exe: String,
    pub args: Vec<String>,
    /// Es un MSI: `exe` es msiexec y `args` lleva `/x {GUID}`.
    pub msi: bool,
}

/// Parsea un `UninstallString` del registro.
///
/// - `"C:\Ruta con espacios\unins000.exe" /SILENT` → exe entre
///   comillas + argumentos.
/// - `C:\Ruta\unins000.exe /S` → primer token.
/// - `C:\Ruta con espacios\unins000.exe /S` (sin comillas, pasa en el
///   registro real) → el exe termina en la primera aparición de
///   `.exe` seguida de espacio o fin.
/// - `MsiExec.exe /I{GUID}` / `/X{GUID}` → normalizado a
///   `msiexec /x {GUID}` (desinstalar, no reparar).
///
/// `None` si no hay un `.exe` reconocible: sin comando seguro no se
/// lanza nada.
#[must_use]
pub fn parsear(comando: &str) -> Option<Comando> {
    let texto = comando.trim();
    if texto.is_empty() {
        return None;
    }
    let (exe, resto) = if let Some(sin_comilla) = texto.strip_prefix('"') {
        let fin = sin_comilla.find('"')?;
        (
            sin_comilla[..fin].to_string(),
            sin_comilla[fin + 1..].trim_start().to_string(),
        )
    } else {
        let bajo = texto.to_lowercase();
        let mut corte = None;
        let mut desde = 0;
        while let Some(pos) = bajo[desde..].find(".exe") {
            let fin = desde + pos + 4;
            if fin == texto.len() || texto[fin..].starts_with(char::is_whitespace) {
                corte = Some(fin);
                break;
            }
            desde = fin;
        }
        // `msiexec /x {GUID}` sin `.exe` también aparece en el registro.
        let fin = match corte {
            Some(fin) => fin,
            None if bajo.starts_with("msiexec")
                && texto[7..].starts_with(char::is_whitespace) =>
            {
                7
            }
            None => return None,
        };
        (
            texto[..fin].to_string(),
            texto[fin..].trim_start().to_string(),
        )
    };
    if exe.trim().is_empty() {
        return None;
    }
    let args = dividir_args(&resto);
    if es_msiexec(&exe) {
        let guid = args.iter().find_map(|a| guid_msi(a))?;
        return Some(Comando {
            exe: "msiexec.exe".into(),
            args: vec!["/x".into(), guid],
            msi: true,
        });
    }
    Some(Comando {
        exe,
        args,
        msi: false,
    })
}

fn es_msiexec(exe: &str) -> bool {
    let nombre = exe.rsplit(['\\', '/']).next().unwrap_or(exe);
    nombre.eq_ignore_ascii_case("msiexec.exe") || nombre.eq_ignore_ascii_case("msiexec")
}

/// `{GUID}` de un argumento tipo `/I{GUID}`, `/x {GUID}` ya dividido o
/// `{GUID}` a secas. Solo GUIDs con forma de GUID: llaves y hex/guiones.
fn guid_msi(arg: &str) -> Option<String> {
    let limpio = arg.trim().trim_start_matches(['/', '-']);
    let limpio = limpio
        .strip_prefix(['x', 'X', 'i', 'I'])
        .unwrap_or(limpio)
        .trim();
    let interior = limpio.strip_prefix('{')?.strip_suffix('}')?;
    if interior.len() == 36
        && interior
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == '-')
    {
        Some(format!("{{{interior}}}"))
    } else {
        None
    }
}

/// Divide argumentos respetando comillas dobles (sin shell: las
/// comillas solo agrupan, no hay expansión de variables ni escapes
/// de shell que interpretar).
#[must_use]
pub fn dividir_args(resto: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut actual = String::new();
    let mut en_comillas = false;
    let mut hay = false;
    for c in resto.chars() {
        match c {
            '"' => {
                en_comillas = !en_comillas;
                hay = true;
            }
            c if c.is_whitespace() && !en_comillas => {
                if hay {
                    args.push(std::mem::take(&mut actual));
                    hay = false;
                }
            }
            c => {
                actual.push(c);
                hay = true;
            }
        }
    }
    if hay {
        args.push(actual);
    }
    args
}

/// Parsea un `DisplayIcon` del registro: `ruta,índice`,
/// `"ruta con espacios",-2` (índice negativo = id de recurso),
/// `%ProgramFiles%\App\app.exe,0`, o ruta a secas sin índice.
/// `None` si no hay ruta. La expansión de `%VAR%` la hace quien lee
/// el registro (necesita el entorno); aquí solo se parte bien: una
/// coma dentro de la ruta entrecomillada no es el separador, y un
/// sufijo tras la última coma solo es índice si es un entero.
#[must_use]
pub fn parsear_display_icon(display_icon: &str) -> Option<(String, i32)> {
    let texto = display_icon.trim();
    if texto.is_empty() {
        return None;
    }
    if let Some(sin_comilla) = texto.strip_prefix('"') {
        let fin = sin_comilla.find('"')?;
        let ruta = sin_comilla[..fin].trim().to_string();
        if ruta.is_empty() {
            return None;
        }
        let resto = sin_comilla[fin + 1..].trim();
        let indice = resto
            .strip_prefix(',')
            .and_then(|n| n.trim().parse::<i32>().ok())
            .unwrap_or(0);
        return Some((ruta, indice));
    }
    if let Some((ruta, indice)) = texto.rsplit_once(',') {
        if let Ok(indice) = indice.trim().parse::<i32>() {
            let ruta = ruta.trim().trim_matches('"').trim().to_string();
            if !ruta.is_empty() {
                return Some((ruta, indice));
            }
        }
    }
    Some((texto.trim_matches('"').trim().to_string(), 0))
}

/// Candidatos de icono para una entrada, en orden de preferencia
/// (0.7.2: varios programas salían sin icono, hueco vacío — MCA
/// Selector, componentes Microsoft/SQL…— porque su DisplayIcon
/// falta, apunta a un archivo que ya no existe o es una caché MSI).
/// Cada candidato es `(ruta, índice)` sin expandir `%VAR%`:
/// primero `DisplayIcon`, después el exe del desinstalador.
pub fn candidatos_icono(display_icon: &str, uninstall: &str, quiet: &str) -> Vec<(String, i32)> {
    let mut out: Vec<(String, i32)> = Vec::new();
    if let Some(c) = parsear_display_icon(display_icon) {
        out.push(c);
    }
    // 2. El exe del desinstalador oficial (nunca msiexec: su icono
    //    genérico no dice nada del programa).
    for comando in [uninstall, quiet] {
        if let Some(c) = parsear(comando) {
            if !c.msi && !out.iter().any(|(r, _)| r.eq_ignore_ascii_case(&c.exe)) {
                out.push((c.exe, 0));
            }
        }
    }
    out
}

/// ¿Es un componente del sistema / actualización que la lista oculta
/// por defecto? (interruptor para mostrarlos en la pestaña).
#[must_use]
pub fn es_sistema(
    system_component: bool,
    parent_key_name: &str,
    release_type: &str,
    display_name: &str,
) -> bool {
    if system_component || !parent_key_name.trim().is_empty() {
        return true;
    }
    let tipo = release_type.trim().to_lowercase();
    if matches!(
        tipo.as_str(),
        "update" | "hotfix" | "security update" | "update rollup"
    ) {
        return true;
    }
    es_kb(display_name)
}

/// «KB5034441» o «Actualización para Windows (KB…)»: actualizaciones
/// de Windows, no programas que el usuario desinstale desde aquí.
fn es_kb(nombre: &str) -> bool {
    let bajo = nombre.to_lowercase();
    let mut resto = bajo.as_str();
    while let Some(pos) = resto.find("kb") {
        let tras = &resto[pos + 2..];
        let digitos = tras.chars().take_while(char::is_ascii_digit).count();
        if digitos >= 6 {
            return true;
        }
        resto = &resto[pos + 2..];
    }
    false
}

/// ¿La entrada es el propio Novanner? Desinstalarlo cierra el shell:
/// la pestaña lo avisa con confirmación extra en vez de ocultarlo.
#[must_use]
pub fn es_novanner(display_name: &str, publisher: &str) -> bool {
    display_name.to_lowercase().contains("novanner")
        || publisher.eq_ignore_ascii_case("TonyMorony")
            && display_name.to_lowercase().contains("norbanner")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entre_comillas_con_args() {
        let c = parsear(r#""C:\Program Files\App\unins000.exe" /SILENT"#).unwrap();
        assert_eq!(c.exe, r"C:\Program Files\App\unins000.exe");
        assert_eq!(c.args, ["/SILENT"]);
        assert!(!c.msi);
    }

    #[test]
    fn sin_comillas_con_espacios_en_la_ruta() {
        let c = parsear(r"C:\Program Files\App\unins000.exe /S").unwrap();
        assert_eq!(c.exe, r"C:\Program Files\App\unins000.exe");
        assert_eq!(c.args, ["/S"]);
    }

    #[test]
    fn args_con_comillas_agrupan() {
        let c = parsear(r#"C:\App\un.exe /D="C:\Ruta con espacios""#).unwrap();
        assert_eq!(c.args, [r"/D=C:\Ruta con espacios"]);
    }

    #[test]
    fn msi_se_normaliza_a_desinstalar() {
        let guid = "{12345678-1234-1234-1234-123456789ABC}";
        for texto in [
            format!(r"MsiExec.exe /I{guid}"),
            format!(r"C:\Windows\System32\msiexec.exe /x{guid}"),
            format!(r"msiexec /X {guid}"),
        ] {
            let c = parsear(&texto).unwrap();
            assert!(c.msi, "{texto}");
            assert_eq!(c.exe, "msiexec.exe");
            assert_eq!(c.args, ["/x", guid]);
        }
    }

    #[test]
    fn sin_exe_no_hay_comando() {
        assert_eq!(parsear(""), None);
        assert_eq!(parsear("   "), None);
        assert_eq!(parsear(r"C:\App\uninstall.bat /S"), None);
        assert_eq!(parsear(r#""C:\App\un.exe"#), None);
        // msiexec sin GUID válido tampoco.
        assert_eq!(parsear("MsiExec.exe /I{no-es-guid}"), None);
    }

    #[test]
    fn display_icon_se_parsea_con_indice_comillas_y_variables() {
        assert_eq!(
            parsear_display_icon(r"C:\App\app.exe,2"),
            Some((r"C:\App\app.exe".into(), 2)));
        assert_eq!(
            parsear_display_icon(r#""C:\Program Files\App, Inc\app.exe",-2"#),
            Some((r"C:\Program Files\App, Inc\app.exe".into(), -2)));
        assert_eq!(
            parsear_display_icon(r"%ProgramFiles%\App\app.ico"),
            Some((r"%ProgramFiles%\App\app.ico".into(), 0)));
        assert_eq!(
            parsear_display_icon(r"C:\App\app.exe, no-es-indice"),
            Some((r"C:\App\app.exe, no-es-indice".into(), 0)));
        assert_eq!(parsear_display_icon(""), None);
        assert_eq!(parsear_display_icon("   "), None);
    }

    #[test]
    fn candidatos_icono_caen_al_desinstalador_nunca_a_msiexec() {
        // Sin DisplayIcon: el exe del UninstallString.
        let c = candidatos_icono("", r#""C:\App\unins000.exe" /SILENT"#, "");
        assert_eq!(c, vec![(r"C:\App\unins000.exe".into(), 0)]);
        // MSI sin DisplayIcon: ningún candidato (la caché MSI y el
        // genérico los pone quien lee el disco).
        let guid = "{12345678-1234-1234-1234-123456789ABC}";
        assert!(candidatos_icono("", &format!("MsiExec.exe /I{guid}"), "").is_empty());
        // Con DisplayIcon va primero y no se duplica el mismo exe.
        let c = candidatos_icono(r"C:\App\app.exe,1", r"C:\App\app.exe /S", "");
        assert_eq!(c, vec![(r"C:\App\app.exe".into(), 1)]);
    }

    #[test]
    fn sistema_y_kb_se_ocultan() {
        assert!(es_sistema(true, "", "", "Algo"));
        assert!(es_sistema(false, "Padre", "", "Algo"));
        assert!(es_sistema(false, "", "Security Update", "Algo"));
        assert!(es_sistema(false, "", "", "Actualización (KB5034441)"));
        assert!(!es_sistema(false, "", "", "Mozilla Firefox"));
        assert!(!es_sistema(false, "", "", "KB Studio"));
    }

    #[test]
    fn novanner_se_reconoce() {
        assert!(es_novanner("Novanner by TonyMorony", "TonyMorony"));
        assert!(!es_novanner("Mozilla Firefox", "Mozilla"));
    }
}
