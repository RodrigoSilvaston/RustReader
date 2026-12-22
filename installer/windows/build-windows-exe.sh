#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="$(grep -m1 '^version' "${ROOT_DIR}/Cargo.toml" | sed -E 's/.*"([^"]+)".*/\1/')"
TARGET="x86_64-pc-windows-gnu"
CACHE_DIR="$(dirname "$(dirname "${ROOT_DIR}")")/.build-cache"
DIST_DIR="${CACHE_DIR}/dist"
RELEASE_DIR="$(dirname "${ROOT_DIR}")/releases/${VERSION}"
STAGE_DIR="${DIST_DIR}/win-stage"
INSTALLER_CRATE="${ROOT_DIR}/installer/windows/installer-crate"
EXE_OUT="${RELEASE_DIR}/RustReader-${VERSION}-Setup.exe"
export CARGO_TARGET_DIR="${CACHE_DIR}/target"

echo "[1/3] Compilando RustReader para Windows (${TARGET})..."
cargo build --release --target "${TARGET}" --manifest-path "${ROOT_DIR}/Cargo.toml"

echo "[2/3] Empacotando payload do instalador Windows..."
rm -rf "${STAGE_DIR}"
mkdir -p "${STAGE_DIR}"
cp "${CARGO_TARGET_DIR}/${TARGET}/release/rustreader.exe" "${STAGE_DIR}/rustreader.exe"
cp "${ROOT_DIR}/assets/icons/rustreader.ico" "${STAGE_DIR}/rustreader.ico"
cp "${ROOT_DIR}/LICENSE" "${STAGE_DIR}/LICENSE"

python3 - "${STAGE_DIR}" "${INSTALLER_CRATE}/payload.bin.gz" <<'PY'
import gzip, pathlib, struct, sys

stage = pathlib.Path(sys.argv[1])
out_gz = pathlib.Path(sys.argv[2])
buf = bytearray()
for path in sorted(p for p in stage.rglob("*") if p.is_file()):
    rel = path.relative_to(stage).as_posix().encode("utf-8")
    data = path.read_bytes()
    buf += struct.pack("<I", len(rel))
    buf += rel
    buf += struct.pack("<Q", len(data))
    buf += data
out_gz.write_bytes(gzip.compress(bytes(buf), compresslevel=9, mtime=0))
PY

echo "[3/3] Compilando instalador executável ${EXE_OUT}..."
mkdir -p "${INSTALLER_CRATE}/.cargo"
cp "${ROOT_DIR}/.cargo/config.toml" "${INSTALLER_CRATE}/.cargo/config.toml"
cargo build --manifest-path "${INSTALLER_CRATE}/Cargo.toml" --release --target "${TARGET}"

mkdir -p "${RELEASE_DIR}"
cp "${CARGO_TARGET_DIR}/${TARGET}/release/RustReader-Setup.exe" "${EXE_OUT}"
rm -f "${INSTALLER_CRATE}/payload.bin.gz"
rm -rf "${STAGE_DIR}"
(cd "${RELEASE_DIR}" && sha256sum "$(basename "${EXE_OUT}")" > "$(basename "${EXE_OUT}").sha256")

echo "[OK] Instalador Windows gerado:"
ls -lh "${EXE_OUT}" "${EXE_OUT}.sha256"
