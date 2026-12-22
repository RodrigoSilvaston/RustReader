<div align="center">
  <h1>Installation & Packaging Guide — RustReader</h1>
  <p>Step-by-step instructions for installing, updating, uninstalling, and building release packages.</p>
</div>

---

## 1. Linux (`.tar.xz` + `install.sh`)

### Install from Release Package
1. Extract the archive:
   ```bash
   tar -xJf rustreader-0.1.3-linux-x86_64.tar.xz
   cd rustreader-0.1.3-linux-x86_64
   ```
2. Run the smart installer:
   ```bash
   ./install.sh
   ```
   - Automatically detects existing installations (prompts to **update** if newer, or **reinstall** if same version).
   - Installs the binary, multi-size PNG icons, scalable SVG icon, and `.desktop` launcher with exact absolute paths (works on Wayland & X11 across GNOME, KDE Plasma, COSMIC, Pop!_OS, MATE, XFCE).
   - Optionally sets RustReader as the default `application/pdf` viewer.

### Useful `install.sh` Flags
- `./install.sh --user` — Install for current user (`~/.local/bin`)
- `./install.sh --system` — Install system-wide (`/usr/local/bin`, uses `sudo`/`pkexec`)
- `./install.sh --update -y` — Non-interactive update

### Build `.tar.xz` Package
```bash
./installer/linux/build-tarball.sh
```
Outputs the `.tar.xz` and `.sha256` into `../releases/<version>/`.

### Uninstall on Linux
```bash
./installer/linux/uninstall.sh
```

---

## 2. Windows (`RustReader-Setup.exe` / Inno Setup)

### Install via Executable
Run `RustReader-0.1.3-Setup.exe` and choose:
- Install RustReader
- Create Desktop shortcut
- Create Start Menu shortcut
- Set RustReader as the default PDF viewer

### Build Windows Installer (Cross-compile from Linux or Native)
With `x86_64-pc-windows-gnu` and `x86_64-w64-mingw32-gcc` installed:
```bash
./installer/windows/build-windows-exe.sh
```
Outputs `../releases/<version>/RustReader-<version>-Setup.exe` and its `.sha256`.

Alternatively, compile `installer/windows/rustreader.iss` with Inno Setup on Windows.
