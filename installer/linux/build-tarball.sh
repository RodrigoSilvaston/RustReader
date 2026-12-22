#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="$(grep -m1 '^version' "${ROOT_DIR}/Cargo.toml" | sed -E 's/.*"([^"]+)".*/\1/')"
ARCH="$(uname -m)"
PKG_NAME="rustreader-${VERSION}-linux-${ARCH}"
CACHE_DIR="$(dirname "$(dirname "${ROOT_DIR}")")/.build-cache"
DIST_DIR="${CACHE_DIR}/dist"
RELEASE_DIR="$(dirname "${ROOT_DIR}")/releases/${VERSION}"
STAGE_DIR="${DIST_DIR}/${PKG_NAME}"
ARCHIVE_PATH="${RELEASE_DIR}/${PKG_NAME}.tar.xz"
export CARGO_TARGET_DIR="${CACHE_DIR}/target"

echo "[1/3] Compilando RustReader em modo --release..."
cargo build --release --manifest-path "${ROOT_DIR}/Cargo.toml"

echo "[2/3] Preparando pacote em ${STAGE_DIR}..."
rm -rf "${STAGE_DIR}"
mkdir -p "${STAGE_DIR}/bin" "${STAGE_DIR}/assets/icons"

install -m 755 "${CARGO_TARGET_DIR}/release/rustreader" "${STAGE_DIR}/bin/rustreader"
install -m 755 "${ROOT_DIR}/installer/linux/install.sh" "${STAGE_DIR}/install.sh"
install -m 755 "${ROOT_DIR}/installer/linux/uninstall.sh" "${STAGE_DIR}/uninstall.sh"
install -m 644 "${ROOT_DIR}/installer/linux/rustreader.desktop" "${STAGE_DIR}/assets/rustreader.desktop"
printf '%s\n' "${VERSION}" > "${STAGE_DIR}/VERSION"

for sz in 256x256 128x128 64x64 48x48 32x32; do
    mkdir -p "${STAGE_DIR}/assets/icons/${sz}"
    install -m 644 "${ROOT_DIR}/assets/icons/${sz}/rustreader.png" "${STAGE_DIR}/assets/icons/${sz}/rustreader.png"
done
mkdir -p "${STAGE_DIR}/assets/icons/scalable"
install -m 644 "${ROOT_DIR}/assets/icons/rustreader.svg" "${STAGE_DIR}/assets/icons/scalable/rustreader.svg"

install -m 644 "${ROOT_DIR}/README.md" "${STAGE_DIR}/README.md"
install -m 644 "${ROOT_DIR}/LICENSE" "${STAGE_DIR}/LICENSE"

echo "[3/3] Gerando ${ARCHIVE_PATH}..."
mkdir -p "${RELEASE_DIR}"
rm -f "${ARCHIVE_PATH}" "${ARCHIVE_PATH}.sha256"
XZ_OPT="-6 -T0" tar -C "${DIST_DIR}" -cJf "${ARCHIVE_PATH}" "${PKG_NAME}"
(cd "${RELEASE_DIR}" && sha256sum "${PKG_NAME}.tar.xz" > "${PKG_NAME}.tar.xz.sha256")
rm -rf "${STAGE_DIR}"

echo "[OK] Pacote Linux gerado:"
ls -lh "${ARCHIVE_PATH}" "${ARCHIVE_PATH}.sha256"
