# Installation & Packaging Guide — RustReader

## 1. Linux (`.tar.xz` + `install.sh`)

### Install from a `.tar.xz` release
1. Extract the archive:
   ```bash
   tar -xJf rustreader-<version>-linux-x86_64.tar.xz
   cd rustreader-<version>-linux-x86_64
   ```
2. Run the installer:
   ```bash
   ./install.sh
   ```
   - Automatically detects existing installations: prompts to update when a newer version is available, or reinstall when the same version is already installed.
   - Generates `.desktop` entries with the exact absolute binary path and optionally registers RustReader as the default `.pdf` viewer.

### Build the `.tar.xz` package
```bash
./installer/linux/build-tarball.sh
```
Outputs the tarball and `.sha256` into `../releases/<version>/`.

### Uninstall on Linux
```bash
./installer/linux/uninstall.sh
```

---

## 2. Windows (`RustReader-<version>-Setup.exe` / Inno Setup)

### Install via Executable
Run `RustReader-<version>-Setup.exe` and choose your options:
- Install RustReader
- Create Desktop shortcut
- Create Start Menu shortcut
- Set RustReader as the default PDF viewer

### Build the Windows Installer (Cross-compile from Linux or native)
With `x86_64-pc-windows-gnu` and `x86_64-w64-mingw32-gcc` installed:
```bash
./installer/windows/build-windows-exe.sh
```
Outputs `../releases/<version>/RustReader-<version>-Setup.exe` and its `.sha256`.

Alternatively, compile `installer/windows/rustreader.iss` directly with Inno Setup on Windows.
