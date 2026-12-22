//! Diálogos de arquivo multiplataforma (XDG Portal / Zenity / Kdialog no Linux e COM IFileDialog no Windows).

use std::path::PathBuf;

pub fn pick_open_pdfs() -> Vec<PathBuf> {
    if should_use_rfd() {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter("Documentos PDF", &["pdf"])
            .pick_files()
        {
            return files;
        }
    }
    #[cfg(unix)]
    if !portal_available() {
        return unix_pick_files("Abrir PDF", &["*.pdf"], true);
    }
    Vec::new()
}

pub fn pick_open_certificate() -> Option<PathBuf> {
    if should_use_rfd() {
        if let Some(file) = rfd::FileDialog::new()
            .add_filter("Certificado A1", &["pfx", "p12"])
            .pick_file()
        {
            return Some(file);
        }
    }
    #[cfg(unix)]
    if !portal_available() {
        return unix_pick_files("Selecionar Certificado A1", &["*.pfx", "*.p12"], false)
            .into_iter()
            .next();
    }
    None
}

pub fn pick_save_pdf(default_name: &str) -> Option<PathBuf> {
    if should_use_rfd() {
        if let Some(file) = rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter("PDF", &["pdf"])
            .save_file()
        {
            return Some(file);
        }
    }
    #[cfg(unix)]
    if !portal_available() {
        return unix_save_file("Salvar PDF", default_name);
    }
    None
}

fn should_use_rfd() -> bool {
    #[cfg(windows)]
    {
        true
    }
    #[cfg(unix)]
    {
        portal_available()
    }
}

#[cfg(unix)]
fn portal_available() -> bool {
    use std::process::Command;
    if let Ok(out) = Command::new("dbus-send")
        .args([
            "--session",
            "--dest=org.freedesktop.DBus",
            "--type=method_call",
            "--print-reply",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus.NameHasOwner",
            "string:org.freedesktop.portal.Desktop",
        ])
        .output()
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        return txt.contains("boolean true");
    }
    // Assume portal works on Wayland/GNOME/KDE/COSMIC if dbus-send isn't installed
    true
}

#[cfg(unix)]
fn unix_pick_files(title: &str, patterns: &[&str], multiple: bool) -> Vec<PathBuf> {
    use std::process::Command;
    let filter = format!("Arquivos ({}) | {}", patterns.join(" "), patterns.join(" "));
    if let Ok(out) = {
        let mut cmd = Command::new("zenity");
        cmd.args(["--file-selection", "--title", title, "--file-filter", &filter]);
        if multiple {
            cmd.args(["--multiple", "--separator=\n"]);
        }
        cmd.output()
    } {
        if out.status.success() {
            return String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect();
        }
    }
    if let Ok(out) = {
        let mut cmd = Command::new("kdialog");
        cmd.args(["--title", title, "--getopenfilename", ".", &patterns.join(" ")]);
        if multiple {
            cmd.arg("--multiple").arg("--separate-output");
        }
        cmd.output()
    } {
        if out.status.success() {
            return String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect();
        }
    }
    Vec::new()
}

#[cfg(unix)]
fn unix_save_file(title: &str, default_name: &str) -> Option<PathBuf> {
    use std::process::Command;
    if let Ok(out) = Command::new("zenity")
        .args([
            "--file-selection",
            "--save",
            "--confirm-overwrite",
            "--title",
            title,
            "--filename",
            default_name,
        ])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
    }
    if let Ok(out) = Command::new("kdialog")
        .args(["--title", title, "--getsavefilename", default_name, "*.pdf"])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
    }
    None
}
