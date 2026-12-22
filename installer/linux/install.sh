#!/usr/bin/env bash
set -euo pipefail

PKG_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_NAME="RustReader"
BIN_NAME="rustreader"
PKG_VERSION="$(tr -d '[:space:]' < "${PKG_DIR}/VERSION" 2>/dev/null || echo "0.1.1")"

MODE="auto"   # auto | system | user
AUTO_YES=0
FORCE_UPDATE=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --system) MODE="system"; shift ;;
        --user)   MODE="user"; shift ;;
        --update) FORCE_UPDATE=1; shift ;;
        -y|--yes) AUTO_YES=1; shift ;;
        -h|--help)
            cat <<EOF
${APP_NAME} v${PKG_VERSION} - Instalador Linux

Uso:
  ./install.sh [--user | --system] [--update] [-y | --yes]
EOF
            exit 0
            ;;
        *) echo "Opção desconhecida: $1" >&2; exit 1 ;;
    esac
done

if [[ ! -f "${PKG_DIR}/bin/${BIN_NAME}" ]]; then
    echo "[ERRO] Binário não encontrado em ${PKG_DIR}/bin/${BIN_NAME}" >&2
    exit 1
fi

if [[ "${MODE}" == "auto" ]]; then
    if [[ "${EUID}" -eq 0 || -x "/usr/local/bin/${BIN_NAME}" ]]; then
        MODE="system"
    else
        MODE="user"
    fi
fi

if [[ "${MODE}" == "system" ]]; then
    PREFIX="/usr/local"
    DATA_DIR="/usr/share"
else
    PREFIX="${HOME}/.local"
    DATA_DIR="${HOME}/.local/share"
fi

BIN_DIR="${PREFIX}/bin"
TARGET_BIN="${BIN_DIR}/${BIN_NAME}"
META_DIR="${DATA_DIR}/rustreader"
INSTALLED_VER_FILE="${META_DIR}/VERSION"
DESKTOP_DIR="${DATA_DIR}/applications"
DESKTOP_FILE="${DESKTOP_DIR}/${BIN_NAME}.desktop"
ICON_BASE="${DATA_DIR}/icons/hicolor"

run_priv() {
    if [[ "${MODE}" == "system" && "${EUID}" -ne 0 ]]; then
        if command -v sudo >/dev/null 2>&1; then
            sudo "$@"
        elif command -v pkexec >/dev/null 2>&1; then
            pkexec "$@"
        else
            echo "[ERRO] Execute com sudo ou use ./install.sh --user" >&2
            exit 1
        fi
    else
        "$@"
    fi
}

ask_yes_no() {
    local prompt="$1"
    local default_yes="${2:-1}" # 1 = default Yes, 0 = default No
    if [[ "${AUTO_YES}" -eq 1 ]]; then
        return 0
    fi
    if [[ -t 0 ]]; then
        local ans=""
        if [[ "${default_yes}" -eq 1 ]]; then
            read -r -p "${prompt} [S/n] " ans || true
            [[ ! "${ans}" =~ ^[nN]$ ]]
        else
            read -r -p "${prompt} [s/N] " ans || true
            [[ "${ans}" =~ ^[sSyY]$ ]]
        fi
    elif command -v zenity >/dev/null 2>&1 && [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]]; then
        zenity --question --title="${APP_NAME} v${PKG_VERSION}" --text="${prompt}" 2>/dev/null
    else
        [[ "${default_yes}" -eq 1 ]]
    fi
}

version_gt() {
    local a="$1" b="$2"
    [[ "$a" == "$b" ]] && return 1
    local sorted
    sorted="$(printf '%s\n%s\n' "$a" "$b" | sort -V | head -n1)"
    [[ "$sorted" == "$b" ]]
}

echo "=========================================="
echo " Instalador ${APP_NAME} v${PKG_VERSION} (${MODE})"
echo "=========================================="

EXISTING_VER=""
if [[ -f "${INSTALLED_VER_FILE}" ]]; then
    EXISTING_VER="$(tr -d '[:space:]' < "${INSTALLED_VER_FILE}")"
elif [[ -x "${TARGET_BIN}" ]]; then
    EXISTING_VER="anterior"
fi

if [[ -n "${EXISTING_VER}" && "${FORCE_UPDATE}" -eq 0 ]]; then
    echo "Instalação existente detectada (versão: ${EXISTING_VER})."
    if [[ "${EXISTING_VER}" == "${PKG_VERSION}" ]]; then
        if ! ask_yes_no "A mesma versão (${PKG_VERSION}) já está instalada. Deseja reinstalar/sobrescrever?" 1; then
            echo "Instalação cancelada."
            exit 0
        fi
    elif [[ "${EXISTING_VER}" != "anterior" ]] && version_gt "${PKG_VERSION}" "${EXISTING_VER}"; then
        if ! ask_yes_no "Há uma versão mais nova (${PKG_VERSION} > ${EXISTING_VER}). Deseja atualizar?" 1; then
            echo "Atualização cancelada."
            exit 0
        fi
    else
        if ! ask_yes_no "Deseja instalar a versão ${PKG_VERSION} sobre a instalação atual (${EXISTING_VER})?" 1; then
            echo "Instalação cancelada."
            exit 0
        fi
    fi
fi

run_priv mkdir -p "${BIN_DIR}" "${META_DIR}" "${DESKTOP_DIR}"
run_priv install -m 755 "${PKG_DIR}/bin/${BIN_NAME}" "${TARGET_BIN}"
printf '%s\n' "${PKG_VERSION}" | run_priv tee "${INSTALLED_VER_FILE}" >/dev/null

for sz in 256x256 128x128 64x64 48x48 32x32; do
    if [[ -f "${PKG_DIR}/assets/icons/${sz}/${BIN_NAME}.png" ]]; then
        run_priv mkdir -p "${ICON_BASE}/${sz}/apps"
        run_priv install -m 644 "${PKG_DIR}/assets/icons/${sz}/${BIN_NAME}.png" "${ICON_BASE}/${sz}/apps/${BIN_NAME}.png"
    fi
done
if [[ -f "${PKG_DIR}/assets/icons/scalable/${BIN_NAME}.svg" ]]; then
    run_priv mkdir -p "${ICON_BASE}/scalable/apps"
    run_priv install -m 644 "${PKG_DIR}/assets/icons/scalable/${BIN_NAME}.svg" "${ICON_BASE}/scalable/apps/${BIN_NAME}.svg"
fi

# Gera o .desktop com caminho absoluto no Exec= e TryExec= para funcionar em KDE, GNOME, COSMIC, Pop!_OS, MATE, XFCE (Wayland e X11)
TMP_DESKTOP="$(mktemp)"
sed \
    -e "s|^Exec=.*|Exec=\"${TARGET_BIN}\" %f|" \
    -e "s|^Icon=.*|Icon=${BIN_NAME}|" \
    "${PKG_DIR}/assets/${BIN_NAME}.desktop" > "${TMP_DESKTOP}"
printf 'TryExec=%s\n' "${TARGET_BIN}" >> "${TMP_DESKTOP}"
run_priv install -m 644 "${TMP_DESKTOP}" "${DESKTOP_FILE}"
rm -f "${TMP_DESKTOP}"

if command -v update-desktop-database >/dev/null 2>&1; then
    run_priv update-desktop-database "${DESKTOP_DIR}" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    run_priv gtk-update-icon-cache -f -t "${ICON_BASE}" >/dev/null 2>&1 || true
fi
if command -v kbuildsycoca6 >/dev/null 2>&1; then
    kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
elif command -v kbuildsycoca5 >/dev/null 2>&1; then
    kbuildsycoca5 --noincremental >/dev/null 2>&1 || true
fi

if [[ "${MODE}" == "user" && ":$PATH:" != *":${BIN_DIR}:"* ]]; then
    for rc in "${HOME}/.profile" "${HOME}/.bashrc"; do
        if [[ -f "${rc}" ]] && ! grep -q '\.local/bin' "${rc}"; then
            printf '\n# Added by RustReader installer\nexport PATH="$HOME/.local/bin:$PATH"\n' >> "${rc}"
        fi
    done
fi

if ask_yes_no "Deseja definir o RustReader como leitor padrão de arquivos .pdf?" 0; then
    if command -v xdg-mime >/dev/null 2>&1; then
        xdg-mime default "${BIN_NAME}.desktop" application/pdf || true
        echo "[OK] Associação padrão para application/pdf configurada."
    fi
fi

# Validação rápida de inicialização gráfica (smoke test) se houver sessão gráfica ativa
if [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]]; then
    if "${TARGET_BIN}" --graphics-smoke-test >/dev/null 2>&1; then
        echo "[OK] Validação gráfica concluída com sucesso."
    else
        echo "[AVISO] Teste gráfico direto falhou; o fallback automático será usado ao abrir."
    fi
fi

echo ""
echo "[OK] ${APP_NAME} v${PKG_VERSION} instalado em ${TARGET_BIN}"
echo "[OK] Atalho do menu instalado em ${DESKTOP_FILE}"
