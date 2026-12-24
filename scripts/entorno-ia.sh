#!/usr/bin/env bash
# Prepara Rust y las bibliotecas en un entorno Ubuntu de una IA sin rustup. Se puede repetir: lo ya
# instalado no se vuelve a bajar.
#
#   bash scripts/entorno-ia.sh && . "$HOME/.syon-entorno/env.sh"
#
# Define DOCS_RS=1 para que sherpa-onnx no baje sus bibliotecas: sirve para `check` y `clippy`, pero no
# enlaza las pruebas de syon-tts-supertonic, syon-engine, syon-ui ni syon.
set -euo pipefail

VERSION=1.100.1
DIR=${SYON_ENTORNO:-$HOME/.syon-entorno}
CANAL=https://conda.anaconda.org/conda-forge
PAQUETES=(
  "linux-64/rust-$VERSION-h7b7a376_0.conda ae04fd1812ee0bfcfe70837dc31f15f658ccfdc8a134340c89873392b31c9379"
  "noarch/rust-std-x86_64-unknown-linux-gnu-$VERSION-h480d76f_0.conda f45db161af8ce8e7867e6a76a05f3da9dcde7e20a30825f7a2ea2b3c5a12e9f0"
)
LIBRERIAS=(build-essential pkg-config libasound2-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev
  libx11-xcb-dev libxcb1-dev libfontconfig-dev libfreetype-dev libvulkan-dev)

if ! grep -q "channel = \"$VERSION\"" "$(dirname "$0")/../rust-toolchain.toml"; then
  echo "entorno: rust-toolchain.toml ya no pide $VERSION; actualiza VERSION y PAQUETES" >&2
  exit 1
fi

if ! dpkg -s "${LIBRERIAS[@]}" >/dev/null 2>&1; then
  SUDO=$([ "$(id -u)" = 0 ] || echo sudo)
  $SUDO apt-get update -qq
  $SUDO apt-get install -y -qq "${LIBRERIAS[@]}" >/dev/null
fi

if ! "$DIR/rust/bin/rustc" -V 2>/dev/null | grep -q "$VERSION" || ! ls "$DIR"/rust/lib/rustlib/*/lib/libstd-* >/dev/null 2>&1; then
  python3 -c 'import zstandard' 2>/dev/null || pip install -q --break-system-packages zstandard
  mkdir -p "$DIR/rust"
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  for paquete in "${PAQUETES[@]}"; do
    read -r ruta suma <<<"$paquete"
    curl -sfL -o "$tmp/p.conda" "$CANAL/$ruta"
    echo "$suma  $tmp/p.conda" | sha256sum -c --quiet
    python3 - "$tmp/p.conda" "$DIR/rust" <<'PY'
import sys, tarfile, zipfile, zstandard
with zipfile.ZipFile(sys.argv[1]) as paquete:
    for nombre in paquete.namelist():
        if nombre.startswith("pkg-"):
            with paquete.open(nombre) as datos:
                flujo = zstandard.ZstdDecompressor().stream_reader(datos)
                with tarfile.open(fileobj=flujo, mode="r|") as contenido:
                    contenido.extractall(sys.argv[2], filter="tar")
PY
  done
fi

cat >"$DIR/env.sh" <<EOT
export PATH="$DIR/rust/bin:\$PATH"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=1
export DOCS_RS=1
EOT
echo "entorno: listo. Carga las variables con: . $DIR/env.sh"
