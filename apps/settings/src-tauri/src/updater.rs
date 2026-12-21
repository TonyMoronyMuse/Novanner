//! Actualizaciones vía GitHub Releases (0.6.1).
//!
//! Antes el actualizador apuntaba a `example.invalid`: no tenía destino y
//! «Buscar ahora» siempre fallaba. Ahora consulta la API pública de
//! GitHub del repo de Novanner, compara versiones y, solo cuando Tony
//! pulsa instalar (o con actualizaciones automáticas activadas),
//! descarga el instalador de la release, verifica su SHA-256 contra el
//! `SHA256SUMS.txt` de la misma release y la huella SHA-1 del certificado
//! firmante contra la nuestra antes de ejecutarlo en silencio. Sin
//! telemetría: la única red es esa consulta HTTPS a GitHub.

use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::Duration,
};

use serde::Deserialize;
use sha2::{Digest, Sha256};

/// Repo público donde se publican las releases (cuenta de Muse para los
/// proyectos de Tony). Todavía sin crear al entregar la 0.6.1: hasta que
/// exista, la API responde 404 y se dice tal cual.
pub const REPO: &str = "TonyMoronyMuse/Novanner";
const API_LATEST: &str = "https://api.github.com/repos/TonyMoronyMuse/Novanner/releases/latest";
/// Huella SHA-1 del certificado «TonyMorony and Muse» que firma los
/// exes y el instalador desde la 0.5.4. Un instalador firmado por otro
/// certificado no se ejecuta, aunque el hash coincida.
const EXPECTED_THUMBPRINT_SHA1: &str = "3642CF5023DFFAC6C65289F6705AE283B11C7277";
const SUMS_ASSET: &str = "SHA256SUMS.txt";

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: Option<String>,
    pub installer_name: String,
    pub installer_url: String,
    pub sums_url: String,
}

/// Compara versiones `x.y.z` (con `v` inicial opcional). Devuelve None si
/// alguna no se puede leer como versión.
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim().trim_start_matches(['v', 'V']);
    let mut parts = text.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts
        .next()
        .unwrap_or("0")
        .split(['-', '+'])
        .next()?
        .parse()
        .ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => false,
    }
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    body: Option<String>,
    html_url: Option<String>,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
}

/// Lee la respuesta de `releases/latest`. Solo acepta assets del propio
/// repo (descargas de github.com) y exige instalador + SHA256SUMS: una
/// release incompleta no se ofrece.
pub fn parse_release(json: &str) -> Result<Release, String> {
    let api: ApiRelease =
        serde_json::from_str(json).map_err(|_| "GitHub devolvió algo que no entiendo".to_string())?;
    let version = api
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    if parse_version(&version).is_none() {
        return Err(format!("la última release tiene una versión rara: {}", api.tag_name));
    }
    let ours = |url: &str| {
        url.starts_with(&format!("https://github.com/{REPO}/releases/download/"))
    };
    let installer = api
        .assets
        .iter()
        .find(|a| a.name.ends_with("_x64-setup.exe") && ours(&a.browser_download_url))
        .ok_or("la última release no trae instalador de Novanner")?;
    let sums = api
        .assets
        .iter()
        .find(|a| a.name == SUMS_ASSET && ours(&a.browser_download_url))
        .ok_or("la última release no trae SHA256SUMS.txt; no instalo sin verificar")?;
    Ok(Release {
        version,
        notes: api.html_url.filter(|u| {
            u.starts_with(&format!("https://github.com/{REPO}/releases/"))
        }),
        installer_name: installer.name.clone(),
        installer_url: installer.browser_download_url.clone(),
        sums_url: sums.browser_download_url.clone(),
    })
}

/// Busca en un `SHA256SUMS.txt` (formato `hash  nombre`) el hash de un
/// archivo. Acepta el `*` de modo binario de sha256sum.
pub fn expected_hash(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        let file = file.rsplit(['/', '\\']).next().unwrap_or(file);
        (file == name && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent(concat!("Novanner/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| "no se pudo preparar la conexión con GitHub".to_string())
}

/// Pregunta a GitHub por la última release. `Ok(None)` = ya estás al día.
pub async fn check(current: &str) -> Result<Option<Release>, String> {
    let response = client()?
        .get(API_LATEST)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| "sin conexión con GitHub; revisa tu internet".to_string())?;
    match response.status().as_u16() {
        200 => {}
        404 => {
            return Err(
                "aún no hay versiones publicadas en GitHub; cuando se publique la primera, aquí aparecerá"
                    .to_string(),
            );
        }
        403 | 429 => return Err("GitHub pidió esperar un rato (límite de consultas)".into()),
        code => return Err(format!("GitHub respondió {code}; inténtalo más tarde")),
    }
    let body = response
        .text()
        .await
        .map_err(|_| "la respuesta de GitHub llegó incompleta".to_string())?;
    let release = parse_release(&body)?;
    Ok(is_newer(&release.version, current).then_some(release))
}

/// Huella SHA-1 del certificado que firmó un exe, vía PowerShell
/// (Get-AuthenticodeSignature). Nuestro certificado es autofirmado, así
/// que el estado será «no confiable» para Windows: lo que se verifica es
/// que el firmante sea exactamente el nuestro.
fn signer_thumbprint(path: &PathBuf) -> Result<String, String> {
    let script = format!(
        "(Get-AuthenticodeSignature -LiteralPath '{}').SignerCertificate.Thumbprint",
        path.display().to_string().replace('\'', "''")
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|_| "no se pudo comprobar la firma del instalador".to_string())?;
    let thumbprint = String::from_utf8_lossy(&output.stdout)
        .trim()
        .replace([' ', ':'], "")
        .to_ascii_uppercase();
    if thumbprint.len() != 40 || !thumbprint.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("el instalador descargado no trae una firma legible; no lo ejecuto".into());
    }
    Ok(thumbprint)
}

/// Descarga el instalador de la release, verifica hash y firma, y lo
/// ejecuta en silencio (el instalador cierra el shell, instala encima y
/// lo vuelve a abrir). `progress(descargado, total)` para la barra.
pub async fn download_and_install(
    release: &Release,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<(), String> {
    let http = client()?;
    let sums = http
        .get(&release.sums_url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| "no se pudo descargar SHA256SUMS.txt de la release".to_string())?
        .text()
        .await
        .map_err(|_| "SHA256SUMS.txt llegó incompleto".to_string())?;
    let expected = expected_hash(&sums, &release.installer_name)
        .ok_or("SHA256SUMS.txt no trae el hash del instalador; no instalo sin verificar")?;

    let mut response = http
        .get(&release.installer_url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| "no se pudo descargar el instalador".to_string())?;
    let total = response.content_length();
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "la descarga del instalador se cortó".to_string())?
    {
        bytes.extend_from_slice(&chunk);
        progress(bytes.len() as u64, total);
    }
    if sha256_hex(&bytes) != expected {
        return Err(
            "el instalador descargado no coincide con su SHA-256 publicado; no lo ejecuto"
                .into(),
        );
    }
    let dir = std::env::temp_dir().join("NovannerActualizacion");
    fs::create_dir_all(&dir).map_err(|_| "no se pudo crear la carpeta temporal".to_string())?;
    let path = dir.join(&release.installer_name);
    fs::write(&path, &bytes).map_err(|_| "no se pudo guardar el instalador descargado".to_string())?;
    if signer_thumbprint(&path)? != EXPECTED_THUMBPRINT_SHA1 {
        let _ = fs::remove_file(&path);
        return Err(
            "el instalador no está firmado por «TonyMorony and Muse»; no lo ejecuto".into(),
        );
    }
    // En silencio: el instalador cierra Novanner (también este proceso de
    // Configuración), instala encima sin borrar la configuración y
    // vuelve a abrir el shell al terminar.
    Command::new(&path)
        .arg("/S")
        .spawn()
        .map_err(|_| "no se pudo ejecutar el instalador descargado".to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versiones() {
        assert_eq!(parse_version("v0.6.1"), Some((0, 6, 1)));
        assert_eq!(parse_version("1.0"), Some((1, 0, 0)));
        assert_eq!(parse_version("basura"), None);
        assert!(is_newer("0.6.1", "0.6.0"));
        assert!(is_newer("v0.7.0", "0.6.9"));
        assert!(!is_newer("0.6.0", "0.6.0"));
        assert!(!is_newer("0.5.9", "0.6.0"));
        assert!(!is_newer("basura", "0.6.0"));
    }

    fn release_json() -> String {
        serde_json::json!({
            "tag_name": "v0.6.1",
            "body": "notas",
            "html_url": "https://github.com/TonyMoronyMuse/Novanner/releases/tag/v0.6.1",
            "assets": [
                {"name": "Novanner-by-TonyMorony_0.6.1_x64-setup.exe",
                 "browser_download_url": "https://github.com/TonyMoronyMuse/Novanner/releases/download/v0.6.1/Novanner-by-TonyMorony_0.6.1_x64-setup.exe"},
                {"name": "SHA256SUMS.txt",
                 "browser_download_url": "https://github.com/TonyMoronyMuse/Novanner/releases/download/v0.6.1/SHA256SUMS.txt"}
            ]
        })
        .to_string()
    }

    #[test]
    fn release_valida() {
        let release = parse_release(&release_json()).unwrap();
        assert_eq!(release.version, "0.6.1");
        assert_eq!(release.installer_name, "Novanner-by-TonyMorony_0.6.1_x64-setup.exe");
        assert!(release.notes.unwrap().contains("/releases/tag/"));
    }

    #[test]
    fn release_rechaza_assets_ajenos_e_incompletas() {
        // Instalador servido desde otro repo: no se ofrece.
        let ajena = release_json().replace(
            "github.com/TonyMoronyMuse/Novanner/releases/download",
            "github.com/Otro/Repo/releases/download",
        );
        assert!(parse_release(&ajena).is_err());
        // Sin SHA256SUMS no hay instalación.
        let sin_sums = serde_json::json!({
            "tag_name": "v0.6.1",
            "assets": [{"name": "Novanner-by-TonyMorony_0.6.1_x64-setup.exe",
                "browser_download_url": "https://github.com/TonyMoronyMuse/Novanner/releases/download/v0.6.1/Novanner-by-TonyMorony_0.6.1_x64-setup.exe"}]
        })
        .to_string();
        assert!(parse_release(&sin_sums).is_err());
        assert!(parse_release("no json").is_err());
    }

    #[test]
    fn hash_del_manifest() {
        let hash = "a".repeat(64);
        let sums = format!("{hash}  Novanner-by-TonyMorony_0.6.1_x64-setup.exe\n");
        assert_eq!(
            expected_hash(&sums, "Novanner-by-TonyMorony_0.6.1_x64-setup.exe"),
            Some(hash)
        );
        assert_eq!(expected_hash(&sums, "otro.exe"), None);
        assert_eq!(expected_hash("xyz  a.exe", "a.exe"), None);
        // SHA-256 conocido de "abc".
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
