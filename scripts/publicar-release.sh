#!/usr/bin/env bash
# Publica una release de Novanner en GitHub (TonyMoronyMuse/Novanner):
# instalador firmado + SHA256SUMS.txt, que es lo que el actualizador de
# la app (apps/settings/src-tauri/src/updater.rs) descarga y verifica.
#
# Uso: scripts/publicar-release.sh 0.6.1
# Requiere: gh con sesión en la cuenta TonyMoronyMuse, el instalador ya
# construido y firmado en la raíz, y el repo ya creado (público).
# NO crea el repo ni hace push del código: eso es un paso aparte y
# consciente, una sola vez.
set -euo pipefail

VERSION="${1:?Uso: $0 <version>  (p. ej. 0.6.1)}"
REPO="TonyMoronyMuse/Novanner"
cd "$(dirname "$0")/.."
INSTALLER="Novanner-by-TonyMorony_${VERSION}_x64-setup.exe"

[ -f "$INSTALLER" ] || { echo "No está el instalador: $INSTALLER" >&2; exit 1; }
command -v gh >/dev/null || { echo "Falta gh (GitHub CLI)" >&2; exit 1; }
gh auth status >/dev/null 2>&1 || { echo "gh sin sesión: gh auth login" >&2; exit 1; }
gh repo view "$REPO" >/dev/null 2>&1 || {
  echo "El repo $REPO no existe o no se puede ver. Créalo público primero." >&2
  exit 1
}

# El instalador debe ir firmado por «TonyMorony and Muse» (huella que el
# actualizador exige); firmar aquí si falta la herramienta, avisar si no.
if command -v osslsigncode >/dev/null; then
  CERT_DIR="${NOVANNER_CERT_DIR:-$HOME/workspace/your_files/constructor-mods-sunrise-exe/certs}"
  osslsigncode verify -CAfile "$CERT_DIR/TonyMorony-and-Muse.cer" -in "$INSTALLER" >/dev/null \
    || { echo "El instalador no verifica contra nuestro certificado; fírmalo con scripts/firmar-novanner.sh" >&2; exit 1; }
  echo "Firma verificada: $INSTALLER"
else
  echo "AVISO: sin osslsigncode no pude verificar la firma antes de publicar" >&2
fi

SUMS="$(mktemp -d)/SHA256SUMS.txt"
sha256sum "$INSTALLER" > "$SUMS"
cat "$SUMS"

gh release create "v${VERSION}" \
  --repo "$REPO" \
  --title "Novanner by TonyMorony ${VERSION}" \
  --notes "Instalador firmado de Novanner by TonyMorony ${VERSION}. La app lo descarga y verifica su SHA-256 y su firma antes de instalarlo encima, sin borrar tu configuración." \
  "$INSTALLER" "$SUMS"

echo "Release v${VERSION} publicada en https://github.com/${REPO}/releases/tag/v${VERSION}"
