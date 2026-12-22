# RustReader

A lightweight, fast, cross-platform PDF reader and editor for **Linux** and **Windows**, written in **pure Rust**.

## Key Features

- **Fast, Crisp PDF Reading**: Pure Rust rasterization (`hayro`), continuous or single-page scrolling, zoom (`+`/`-`, fit width, fit page), page rotation, collapsible sidebar (thumbnails, outline/TOC, signatures), full-text search (`Ctrl+F`), and multi-document tabs.
- **Editing & Annotations**: Text selection and copy, highlight, underline, strikethrough, text comment boxes, freehand ink drawing, and Save / Save As directly to standard PDF `/Annots`.
- **Digital Signatures (A1 / PAdES)**: Cryptographic PDF signing with A1 `.pfx`/`.p12` certificates (`adbe.pkcs7.detached` CMS/PKCS#7), optional visual signature stamp, and signature inspection/validation.
- **OS-Integrated Printing**: Native printing integration via CUPS (`lp`/`lpstat`) on Linux and the Windows Print Spooler, with printer selection, page range, copies, and orientation.
- **Minimalist UI & Theme System**: Distraction-free Light mode by default, Dark mode toggle, and 6 subtle accent palettes inspired by Silvas VPN.
- **Native Auto-Updater**: Automatic background update checks and installation via the GitHub Releases API (with SHA-256 verification and a toggle in Settings).

## Repository Structure

```text
repository/
├── Cargo.toml
├── build.rs
├── src/
│   ├── main.rs            # Entry point, CLI args & graphics fallbacks
│   ├── config.rs          # Persistent user preferences
│   ├── themes.rs          # Light/Dark & accent palettes
│   ├── pdf_engine.rs      # hayro rasterizer, text/outline extraction & cache
│   ├── annotations.rs     # Highlight, underline, strikeout, notes & ink
│   ├── sign.rs            # A1 (.pfx/.p12) PAdES/CMS signing & inspection
│   ├── print.rs           # Linux (CUPS) & Windows printing
│   ├── updater.rs         # GitHub Releases API auto-updater
│   ├── win_soft_egui.rs   # Pure Rust GDI software fallback for Windows
│   └── ui/                # Minimalist eframe/egui interface
├── assets/icons/          # Multi-size PNGs and Windows .ico
└── installer/
    ├── linux/             # .tar.xz builder, install.sh, uninstall.sh, .desktop
    └── windows/           # Native Rust Setup.exe builder & Inno Setup (.iss)
```

## Building from Source

```bash
cargo build --release
```

See [INSTALL.md](INSTALL.md) for packaging and installation instructions for Linux and Windows.

## License

Licensed under the [MIT License](LICENSE).
