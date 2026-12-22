#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
#[path = "../../../../src/win_soft_egui.rs"]
mod win_soft_egui;

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, RichText, Vec2};
use flate2::read::GzDecoder;
use std::io::Read;
use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static PAYLOAD_GZ: &[u8] = include_bytes!("../payload.bin.gz");
static NOTO_SANS_TTF: &[u8] = include_bytes!("../../../../assets/fonts/NotoSans-Regular.ttf");

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "noto_sans".to_owned(),
        FontData::from_static(NOTO_SANS_TTF).into(),
    );
    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        prop.insert(0, "noto_sans".to_owned());
    }
    ctx.set_fonts(fonts);
}

struct SetupApp {
    opt_install: bool,
    opt_desktop_shortcut: bool,
    opt_start_menu: bool,
    opt_default_pdf: bool,
    install_dir: String,
    status: String,
    done: bool,
    error: Option<String>,
}

impl Default for SetupApp {
    fn default() -> Self {
        let local_app = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| "C:\\Users\\Public".into());
        Self {
            opt_install: true,
            opt_desktop_shortcut: true,
            opt_start_menu: true,
            opt_default_pdf: false,
            install_dir: format!("{}\\Programs\\RustReader", local_app),
            status: "Pronto para instalar o RustReader.".to_string(),
            done: false,
            error: None,
        }
    }
}

impl SetupApp {
    fn run_install(&mut self) {
        if !self.opt_install {
            self.error = Some("Marque 'Instalar o RustReader' para continuar.".to_string());
            return;
        }
        match perform_install(
            Path::new(&self.install_dir),
            self.opt_desktop_shortcut,
            self.opt_start_menu,
            self.opt_default_pdf,
        ) {
            Ok(()) => {
                self.done = true;
                self.error = None;
                self.status = format!("RustReader instalado com sucesso em {}", self.install_dir);
            }
            Err(e) => {
                self.error = Some(e.to_string());
            }
        }
    }

    fn render_ui(&mut self, ctx: &egui::Context) {
        ctx.set_visuals(egui::Visuals::light());
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(10.0);
            ui.label(RichText::new("Instalador do RustReader").size(22.0).strong());
            ui.label(
                RichText::new("Leitor e editor de PDF leve, rápido e em Rust puro.")
                    .color(Color32::from_rgb(90, 96, 110)),
            );
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            ui.checkbox(&mut self.opt_install, "Instalar o RustReader");
            ui.checkbox(&mut self.opt_desktop_shortcut, "Criar atalho na Área de Trabalho");
            ui.checkbox(&mut self.opt_start_menu, "Criar atalho no Menu Iniciar");
            ui.checkbox(
                &mut self.opt_default_pdf,
                "Definir o RustReader como o programa padrão para abertura de arquivos PDF",
            );

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label("Pasta de instalação:");
                ui.add(egui::TextEdit::singleline(&mut self.install_dir).desired_width(300.0));
            });

            ui.add_space(12.0);
            if let Some(err) = &self.error {
                ui.label(RichText::new(err).color(Color32::from_rgb(200, 32, 32)));
            } else {
                ui.label(RichText::new(&self.status).color(if self.done {
                    Color32::from_rgb(16, 150, 90)
                } else {
                    Color32::from_rgb(70, 76, 88)
                }));
            }

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if !self.done {
                    let btn = egui::Button::new(RichText::new("Instalar").color(Color32::WHITE))
                        .fill(Color32::from_rgb(37, 99, 235))
                        .min_size(Vec2::new(120.0, 32.0));
                    if ui.add(btn).clicked() {
                        self.run_install();
                    }
                } else {
                    if ui.button("Abrir RustReader").clicked() {
                        let exe = Path::new(&self.install_dir).join("rustreader.exe");
                        let _ = Command::new(exe).spawn();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui.button("Concluir").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                if ui.button("Cancelar").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}

impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render_ui(ctx);
    }
}

fn hidden_cmd(prog: &str) -> Command {
    let mut cmd = Command::new(prog);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn perform_install(
    install_dir: &Path,
    desktop_shortcut: bool,
    start_menu: bool,
    default_pdf: bool,
) -> anyhow::Result<()> {
    std::fs::create_dir_all(install_dir)?;

    let mut gz = GzDecoder::new(PAYLOAD_GZ);
    let mut raw = Vec::new();
    gz.read_to_end(&mut raw)?;

    let mut cursor = 0usize;
    while cursor + 4 <= raw.len() {
        let name_len = u32::from_le_bytes(raw[cursor..cursor + 4].try_into()?) as usize;
        cursor += 4;
        let rel = std::str::from_utf8(&raw[cursor..cursor + name_len])?;
        cursor += name_len;
        let data_len = u64::from_le_bytes(raw[cursor..cursor + 8].try_into()?) as usize;
        cursor += 8;
        let data = &raw[cursor..cursor + data_len];
        cursor += data_len;

        let out_path = install_dir.join(rel);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&out_path, data)?;
    }

    // Copy self as uninstaller inside install_dir
    if let Ok(cur_exe) = std::env::current_exe() {
        let _ = std::fs::copy(&cur_exe, install_dir.join("uninstall.exe"));
    }

    let exe_path = install_dir.join("rustreader.exe");
    let ico_path = install_dir.join("rustreader.ico");
    let uninst_path = install_dir.join("uninstall.exe");
    let exe_esc = exe_path.display().to_string().replace('\'', "''");
    let ico_esc = ico_path.display().to_string().replace('\'', "''");
    let dir_esc = install_dir.display().to_string().replace('\'', "''");

    if desktop_shortcut {
        let ps = format!(
            "$desk = [Environment]::GetFolderPath('Desktop'); $ws = New-Object -ComObject WScript.Shell; $s = $ws.CreateShortcut(\"$desk\\RustReader.lnk\"); $s.TargetPath = '{exe_esc}'; $s.WorkingDirectory = '{dir_esc}'; $s.IconLocation = '{ico_esc}'; $s.Save()"
        );
        let _ = hidden_cmd("powershell").args(["-NoProfile", "-Command", &ps]).output();
    }

    if start_menu {
        let ps = format!(
            "$sm = [Environment]::GetFolderPath('Programs'); $dir = Join-Path $sm 'RustReader'; New-Item -ItemType Directory -Force -Path $dir | Out-Null; $ws = New-Object -ComObject WScript.Shell; $s = $ws.CreateShortcut(\"$dir\\RustReader.lnk\"); $s.TargetPath = '{exe_esc}'; $s.WorkingDirectory = '{dir_esc}'; $s.IconLocation = '{ico_esc}'; $s.Save()"
        );
        let _ = hidden_cmd("powershell").args(["-NoProfile", "-Command", &ps]).output();
    }

    // Register in Add/Remove Programs (Apps & Features on Windows 10/11/Server/LTSC)
    let uninst_cmd = format!("\"{}\" --uninstall \"{}\"", uninst_path.display(), install_dir.display());
    let _ = hidden_cmd("reg")
        .args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\RustReader", "/v", "DisplayName", "/d", "RustReader", "/f"])
        .output();
    let _ = hidden_cmd("reg")
        .args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\RustReader", "/v", "DisplayVersion", "/d", env!("CARGO_PKG_VERSION"), "/f"])
        .output();
    let _ = hidden_cmd("reg")
        .args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\RustReader", "/v", "DisplayIcon", "/d", &ico_path.display().to_string(), "/f"])
        .output();
    let _ = hidden_cmd("reg")
        .args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\RustReader", "/v", "UninstallString", "/d", &uninst_cmd, "/f"])
        .output();

    if default_pdf {
        let ico_val = format!("{},0", ico_path.display());
        let cmd_val = format!("\"{}\" \"%1\"", exe_path.display());
        let _ = hidden_cmd("reg")
            .args(["add", r"HKCU\Software\Classes\.pdf", "/ve", "/d", "RustReader.PDF", "/f"])
            .output();
        let _ = hidden_cmd("reg")
            .args(["add", r"HKCU\Software\Classes\RustReader.PDF", "/ve", "/d", "Documento PDF (RustReader)", "/f"])
            .output();
        let _ = hidden_cmd("reg")
            .args(["add", r"HKCU\Software\Classes\RustReader.PDF\DefaultIcon", "/ve", "/d", &ico_val, "/f"])
            .output();
        let _ = hidden_cmd("reg")
            .args(["add", r"HKCU\Software\Classes\RustReader.PDF\shell\open\command", "/ve", "/d", &cmd_val, "/f"])
            .output();
        let _ = hidden_cmd("reg")
            .args(["add", r"HKCU\Software\RustReader\Capabilities\FileAssociations", "/v", ".pdf", "/d", "RustReader.PDF", "/f"])
            .output();
        let _ = hidden_cmd("reg")
            .args(["add", r"HKCU\Software\RegisteredApplications", "/v", "RustReader", "/d", r"Software\RustReader\Capabilities", "/f"])
            .output();
    }

    Ok(())
}

fn perform_uninstall(target_dir: &Path) {
    let _ = hidden_cmd("reg")
        .args(["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\RustReader", "/f"])
        .output();
    let _ = hidden_cmd("reg")
        .args(["delete", r"HKCU\Software\Classes\RustReader.PDF", "/f"])
        .output();
    let _ = hidden_cmd("reg")
        .args(["delete", r"HKCU\Software\RustReader", "/f"])
        .output();
    let ps = "$desk = [Environment]::GetFolderPath('Desktop'); Remove-Item -Force -ErrorAction SilentlyContinue \"$desk\\RustReader.lnk\"; $sm = [Environment]::GetFolderPath('Programs'); Remove-Item -Recurse -Force -ErrorAction SilentlyContinue (Join-Path $sm 'RustReader')";
    let _ = hidden_cmd("powershell").args(["-NoProfile", "-Command", ps]).output();
    let _ = std::fs::remove_file(target_dir.join("rustreader.exe"));
    let _ = std::fs::remove_file(target_dir.join("rustreader.ico"));
    let _ = std::fs::remove_file(target_dir.join("LICENSE"));
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--uninstall") {
        let dir = args
            .get(pos + 1)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| Path::new(&SetupApp::default().install_dir).to_path_buf());
        perform_uninstall(&dir);
        return Ok(());
    }

    if args.iter().any(|a| a == "--silent-update") {
        let mut app = SetupApp::default();
        app.opt_desktop_shortcut = false;
        app.opt_start_menu = false;
        app.run_install();
        return Ok(());
    }

    #[cfg(windows)]
    if args.iter().any(|a| a == "--software") {
        let cfg = win_soft_egui::SoftWindowConfig {
            title: "Instalador RustReader".into(),
            inner_size: [490.0, 320.0],
            min_inner_size: None,
            max_inner_size: None,
            resizable: false,
            visible: true,
            icon_rgba: None,
        };
        let _ = win_soft_egui::run(
            cfg,
            |ctx, _hwnd| {
                install_fonts(ctx);
                SetupApp::default()
            },
            |app, ctx| app.render_ui(ctx),
        );
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Instalador RustReader")
            .with_inner_size([490.0, 320.0])
            .with_resizable(false),
        ..Default::default()
    };

    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eframe::run_native(
            "RustReader Setup",
            options,
            Box::new(|cc| {
                install_fonts(&cc.egui_ctx);
                Ok(Box::new(SetupApp::default()))
            }),
        )
    }));

    match outcome {
        Ok(Ok(())) => Ok(()),
        _ => {
            #[cfg(windows)]
            if !args.iter().any(|a| a == "--software") {
                if let Ok(exe) = std::env::current_exe() {
                    if Command::new(exe).arg("--software").spawn().is_ok() {
                        std::process::exit(0);
                    }
                }
            }
            Ok(())
        }
    }
}
