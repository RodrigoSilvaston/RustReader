<div align="center">
  <img src="assets/icons/256x256/rustreader.png" alt="RustReader Logo" width="128" height="128" />
  <h1>RustReader</h1>
  <p><strong>Leitor e editor de PDF leve, rápido e multiplataforma em Rust puro</strong></p>

  <p>
    <a href="https://github.com/RodrigoSilvaston/RustReader/releases/latest">
      <img src="https://img.shields.io/github/v/release/RodrigoSilvaston/RustReader?label=Version&color=2563eb&style=for-the-badge" alt="Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20%7C%20LTSC%20%7C%20Server-0078D6?style=for-the-badge&logo=windows" alt="Windows" />
    <img src="https://img.shields.io/badge/Linux-Wayland%20%26%20X11-FCC624?style=for-the-badge&logo=linux&logoColor=black" alt="Linux" />
    <img src="https://img.shields.io/badge/Written%20in-Pure%20Rust-DEA584?style=for-the-badge&logo=rust&logoColor=black" alt="Pure Rust" />
  </p>

  <p>
    <a href="#-downloads">Downloads</a> •
    <a href="INSTALL.md">Installation Guide</a> •
    <a href="#-key-features">Features</a> •
    <a href="#-keyboard-shortcuts">Shortcuts</a> •
    <a href="#-build-from-source">Build</a>
  </p>
</div>

---

## 📌 About the Project

**RustReader** is a lightweight, fast, open-source PDF reader and editor written in **100% pure Rust** — with zero external PDF C/C++ runtime dependencies (`pdfium`, `poppler`, or WebView2).

Built to deliver a clean, distraction-free reading experience with identical typography (`Noto Sans`) and consistent layout across **Windows 10 / 11 / LTSC / Enterprise / Server** and **Linux (Wayland & X11 — GNOME, KDE Plasma, COSMIC, Pop!_OS, MATE, XFCE)**.

> 📖 **Need full installation & packaging instructions?** Check out **[INSTALL.md](INSTALL.md)**.

---

## ✨ Key Features

- **⚡ Fast Pure-Rust PDF Rendering:** Powered by `hayro` + `lopdf`, featuring continuous or single-page scrolling, zoom (`+`/`-`, fit width, fit page), page rotation, collapsible sidebar (thumbnails, outline/TOC, signatures), full-text search (`Ctrl+F`), drag-and-drop opening, and multi-document tabs.
- **🖍️ Editing & Annotations:** Text selection & copy, highlight, underline, strikethrough, text comment boxes, and freehand ink drawing saved directly into standard PDF `/Annots`.
- **🔐 Digital Signatures (A1 / PAdES):** Sign PDFs cryptographically using A1 `.pfx`/`.p12` certificates (`adbe.pkcs7.detached` CMS/PKCS#7) with optional visual signature stamp and signature inspection.
- **🖨️ OS-Integrated Printing:** Native Win32 GDI printing directly from Rust on Windows (works even on Windows Server/LTSC without external PDF apps) and CUPS (`lp`/`lpstat`) integration on Linux.
- **🎨 Clean Minimalist UI & 12 Themes:** Distraction-free Light mode by default, Dark mode toggle, and 6 subtle accent palettes (`Blue`, `Red`, `Green`, `Yellow`, `Mono`, `Gray`).
- **🖥️ Universal Graphics Fallbacks:** Automatic Wayland → X11 → Mesa software fallback on Linux, and pure-Rust GDI software rasterizer (`win_soft_egui`) on Windows VMs/RDPs without OpenGL 2.0+.
- **☁️ Native Auto-Updater:** Background release checks and SHA-256 verified updates via the GitHub Releases API (configurable in Settings).

---

## 📥 Downloads

Download the latest release from **[Releases](https://github.com/RodrigoSilvaston/RustReader/releases/latest)**:

| Platform | File | Description |
| :--- | :--- | :--- |
| **Windows (x64)** | `RustReader-0.1.3-Setup.exe` | Native Rust installer & uninstaller for Windows 10/11, LTSC & Server |
| **Linux Desktop (x64)** | `rustreader-0.1.3-linux-x86_64.tar.xz` | Native binary, PNG/SVG icons, `.desktop` & smart `install.sh` |

> 🔐 Every release asset includes a matching `.sha256` checksum file for integrity verification.

---

## 🚀 Quick Start

### Windows
1. Download `RustReader-0.1.3-Setup.exe` and run it.
2. Choose whether to create Desktop / Start Menu shortcuts and set RustReader as your default `.pdf` viewer.

### Linux
```bash
tar -xJf rustreader-0.1.3-linux-x86_64.tar.xz
cd rustreader-0.1.3-linux-x86_64
./install.sh
```

---

## ⌨️ Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + O` | Open PDF file |
| `Ctrl + S` | Save changes / Save As |
| `Ctrl + F` | Search text in document |
| `Ctrl + P` | Print document |
| `Ctrl + +` / `Ctrl + -` | Zoom in / Zoom out |

---

## 🛠️ Build from Source

```bash
cargo build --release
```

See [INSTALL.md](INSTALL.md) for building `.tar.xz` (Linux) and `Setup.exe` (Windows) packages.

---

## 📄 License

Distributed under the [MIT License](LICENSE). Bundled `Noto Sans` font is licensed under the SIL Open Font License ([OFL-NotoSans.txt](assets/fonts/OFL-NotoSans.txt)).
