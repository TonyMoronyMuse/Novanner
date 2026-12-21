#!/usr/bin/env bash
# Firma ejecutables/instalador de Novanner con el certificado propio
# "TonyMorony and Muse" (autofirmado). La clave privada NUNCA vive en
# este repo ni se imprime: solo se pasa su ruta a osslsigncode.
#
# Uso: scripts/firmar-novanner.sh archivo.exe [otro.exe ...]
# Firma cada archivo en su sitio (temporal + mv) y verifica al final.
# Carpeta del certificado: $NOVANNER_CERT_DIR o la ruta historica.
set -euo pipefail

CERT_DIR="${NOVANNER_CERT_DIR:-$HOME/workspace/your_files/constructor-mods-sunrise-exe/certs}"
CER="$CERT_DIR/TonyMorony-and-Muse.cer"
KEY="$CERT_DIR/TonyMorony-and-Muse.key"

[ -f "$CER" ] || { echo "No esta el certificado publico: $CER" >&2; exit 1; }
[ -f "$KEY" ] || { echo "No esta la clave privada (no se genera otra sin avisar)" >&2; exit 1; }
chmod 600 "$KEY" 2>/dev/null || true
command -v osslsigncode >/dev/null || { echo "Falta osslsigncode" >&2; exit 1; }
[ "$#" -ge 1 ] || { echo "Uso: $0 archivo.exe [...]" >&2; exit 1; }

for f in "$@"; do
  # osslsigncode no sobrescribe un temporal ya creado por mktemp.
  tmp="$f.firmado.tmp"
  rm -f "$tmp"
  # Timestamp si el servidor responde; si no, firma sin timestamp
  # (el certificado vale hasta 2031) y avisa.
  if ! osslsigncode sign -certs "$CER" -key "$KEY" -h sha256 \
        -n "Novanner by TonyMorony" \
        -t http://timestamp.digicert.com \
        -in "$f" -out "$tmp" >/dev/null 2>&1; then
    echo "AVISO: sin timestamp para $f (servidor no respondio)" >&2
    osslsigncode sign -certs "$CER" -key "$KEY" -h sha256 \
      -n "Novanner by TonyMorony" \
      -in "$f" -out "$tmp" >/dev/null
  fi
  mv "$tmp" "$f"
  # Autofirmado: verificar contra nuestro propio certificado como CA.
  osslsigncode verify -CAfile "$CER" -in "$f" >/dev/null
  echo "Firmado y verificado: $f"
done
