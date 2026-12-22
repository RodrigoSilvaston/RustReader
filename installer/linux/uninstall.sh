#!/usr/bin/env bash
set -euo pipefail

BIN_NAME="rustreader"

for tuple in "/usr/local:/usr/share" "${HOME}/.local:${HOME}/.local/share"; do
    PREFIX="${tuple%%:*}"
    DATA_DIR="${tuple##*:}"
    if [[ -f "${PREFIX}/bin/${BIN_NAME}" || -f "${DATA_DIR}/applications/${BIN_NAME}.desktop" ]]; then
        if [[ "${PREFIX}" == "/usr/local" && "${EUID}" -ne 0 ]] && command -v sudo >/dev/null 2>&1; then
            sudo rm -f "${PREFIX}/bin/${BIN_NAME}" "${DATA_DIR}/applications/${BIN_NAME}.desktop"
            sudo rm -rf "${DATA_DIR}/rustreader"
            for sz in 256x256 128x128 64x64 48x48 32x32; do
                sudo rm -f "${DATA_DIR}/icons/hicolor/${sz}/apps/${BIN_NAME}.png"
            done
        else
            rm -f "${PREFIX}/bin/${BIN_NAME}" "${DATA_DIR}/applications/${BIN_NAME}.desktop"
            rm -rf "${DATA_DIR}/rustreader"
            for sz in 256x256 128x128 64x64 48x48 32x32; do
                rm -f "${DATA_DIR}/icons/hicolor/${sz}/apps/${BIN_NAME}.png"
            done
        fi
        if command -v update-desktop-database >/dev/null 2>&1; then
            update-desktop-database "${DATA_DIR}/applications" >/dev/null 2>&1 || true
        fi
        echo "[OK] RustReader removido de ${PREFIX}."
    fi
done
