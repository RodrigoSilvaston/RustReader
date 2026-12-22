#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod annotations;
mod config;
mod file_dialog;
mod pdf_engine;
mod print;
mod sign;
mod themes;
mod ui;
mod updater;
#[cfg(windows)]
mod win_soft_egui;

use eframe::egui;
use std::path::PathBuf;
use ui::RustReaderApp;

fn load_app_icon_rgba() -> Option<(u32, u32, Vec<u8>)> {
    let bytes = include_bytes!("../assets/icons/256x256/rustreader.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some((width, height, img.into_raw()))
}

fn load_app_icon() -> Option<egui::IconData> {
    let (width, height, rgba) = load_app_icon_rgba()?;
    Some(egui::IconData {
        rgba,
        width,
        height,
    })
}

struct SmokeTestApp {
    frames: u8,
    printed: bool,
}

impl eframe::App for SmokeTestApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.printed {
            self.printed = true;
            let gl_info = frame
                .gl()
                .map(|gl| unsafe {
                    use eframe::glow::HasContext;
                    let vendor = gl.get_parameter_string(eframe::glow::VENDOR);
                    let renderer = gl.get_parameter_string(eframe::glow::RENDERER);
                    let version = gl.get_parameter_string(eframe::glow::VERSION);
                    format!("vendor={vendor} | renderer={renderer} | version={version}")
                })
                .unwrap_or_else(|| "no-gl-context".into());
            let backend = std::env::var("WINIT_UNIX_BACKEND").unwrap_or_else(|_| {
                if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                    "wayland".into()
                } else {
                    "x11".into()
                }
            });
            println!("GRAPHICS_OK | backend={backend} | {gl_info}");
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.label("RustReader Smoke Test");
        });
        self.frames = self.frames.saturating_add(1);
        if self.frames >= 2 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            ctx.request_repaint();
        }
    }
}

#[cfg(not(windows))]
fn try_fallback_reexec(args: &[String]) -> ! {
    #[cfg(unix)]
    {
        let stage = std::env::var("RUSTREADER_GFX_FALLBACK").unwrap_or_default();
        let exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(_) => std::process::exit(1),
        };
        let forward_args = &args[1..];

        if stage.is_empty()
            && std::env::var_os("WAYLAND_DISPLAY").is_some()
            && std::env::var_os("DISPLAY").is_some()
            && std::env::var("WINIT_UNIX_BACKEND").as_deref() != Ok("x11")
        {
            eprintln!("[rustreader] Tentando fallback automático para X11...");
            let status = std::process::Command::new(&exe)
                .args(forward_args)
                .env("WINIT_UNIX_BACKEND", "x11")
                .env("RUSTREADER_GFX_FALLBACK", "x11")
                .status();
            std::process::exit(status.map(|s| s.code().unwrap_or(1)).unwrap_or(1));
        }

        if stage != "software" && std::env::var("LIBGL_ALWAYS_SOFTWARE").as_deref() != Ok("1") {
            eprintln!("[rustreader] Ativando fallback por software (Mesa llvmpipe)...");
            let status = std::process::Command::new(&exe)
                .args(forward_args)
                .env("LIBGL_ALWAYS_SOFTWARE", "1")
                .env("RUSTREADER_GFX_FALLBACK", "software")
                .status();
            std::process::exit(status.map(|s| s.code().unwrap_or(1)).unwrap_or(1));
        }
    }
    #[cfg(not(unix))]
    let _ = args;

    std::process::exit(1);
}

#[cfg(windows)]
fn reexec_windows_software(args: &[String], reason: &str) -> ! {
    if !args.iter().any(|a| a == "--software") {
        if let Ok(exe) = std::env::current_exe() {
            let mut next_args: Vec<String> = args.iter().skip(1).cloned().collect();
            next_args.push("--software".into());
            if std::process::Command::new(exe).args(&next_args).spawn().is_ok() {
                std::process::exit(0);
            }
        }
    }
    windows_gui_error(reason);
}

#[cfg(windows)]
fn windows_gui_error(reason: &str) -> ! {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

    let title: Vec<u16> = std::ffi::OsStr::new("RustReader — Erro ao abrir interface")
        .encode_wide()
        .chain(Some(0))
        .collect();
    let body_str = format!(
        "Não foi possível inicializar a interface gráfica do RustReader:\n{reason}"
    );
    let body: Vec<u16> = std::ffi::OsStr::new(&body_str)
        .encode_wide()
        .chain(Some(0))
        .collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
    std::process::exit(1);
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    let force_x11 = args.iter().any(|a| a == "--x11");
    let force_wayland = args.iter().any(|a| a == "--wayland");
    let force_software = args.iter().any(|a| a == "--software");
    let smoke_test = args.iter().any(|a| a == "--graphics-smoke-test");

    if force_x11 {
        unsafe { std::env::set_var("WINIT_UNIX_BACKEND", "x11"); }
    } else if force_wayland {
        unsafe { std::env::set_var("WINIT_UNIX_BACKEND", "wayland"); }
    }
    if force_software {
        unsafe { std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1"); }
    }

    let initial_files: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| {
            let s = p.to_string_lossy();
            !s.starts_with("--") && p.exists()
        })
        .collect();

    if smoke_test {
        #[cfg(windows)]
        if force_software {
            let cfg = win_soft_egui::SoftWindowConfig {
                title: "RustReader Smoke Test".into(),
                inner_size: [280.0, 120.0],
                min_inner_size: None,
                max_inner_size: None,
                resizable: false,
                visible: true,
                icon_rgba: load_app_icon_rgba(),
            };
            let mut frames = 0u8;
            return win_soft_egui::run(
                cfg,
                |_ctx, _hwnd| (),
                move |_state, ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.label("GRAPHICS_OK | backend=win_soft_gdi");
                    });
                    frames = frames.saturating_add(1);
                    if frames >= 2 {
                        println!("GRAPHICS_OK | backend=win_soft_gdi");
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        ctx.request_repaint();
                    }
                },
            )
            .map_err(|e| eframe::Error::AppCreation(Box::new(std::io::Error::other(e.to_string()))));
        }

        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("RustReader Smoke Test")
                .with_inner_size([280.0, 120.0]),
            ..Default::default()
        };
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            eframe::run_native(
                "RustReader Smoke Test",
                options,
                Box::new(|_cc| Ok(Box::new(SmokeTestApp { frames: 0, printed: false }))),
            )
        }));
        return match outcome {
            Ok(Ok(())) => Ok(()),
            _ => {
                #[cfg(windows)]
                reexec_windows_software(&args, "Smoke test OpenGL falhou");
                #[cfg(not(windows))]
                try_fallback_reexec(&args);
            }
        };
    }

    #[cfg(windows)]
    if force_software {
        let cfg = win_soft_egui::SoftWindowConfig {
            title: "RustReader".into(),
            inner_size: [1180.0, 780.0],
            min_inner_size: Some([760.0, 520.0]),
            max_inner_size: None,
            resizable: true,
            visible: true,
            icon_rgba: load_app_icon_rgba(),
        };
        if let Err(err) = win_soft_egui::run(
            cfg,
            move |ctx, _hwnd| {
                themes::install_fonts(ctx);
                RustReaderApp::new_with_files(initial_files)
            },
            |app, ctx| app.render_ui(ctx),
        ) {
            windows_gui_error(&format!("Fallback GDI: {err}"));
        }
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RustReader")
        .with_app_id("rustreader")
        .with_inner_size([1180.0, 780.0])
        .with_min_inner_size([760.0, 520.0]);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let files_clone = initial_files.clone();
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eframe::run_native(
            "RustReader",
            options,
            Box::new(move |cc| {
                themes::install_fonts(&cc.egui_ctx);
                Ok(Box::new(RustReaderApp::new(cc, files_clone)))
            }),
        )
    }));

    match outcome {
        Ok(Ok(())) => Ok(()),
        Ok(Err(err)) => {
            #[cfg(windows)]
            reexec_windows_software(&args, &err.to_string());
            #[cfg(not(windows))]
            {
                eprintln!("[rustreader] Erro ao iniciar interface: {err}");
                try_fallback_reexec(&args);
            }
        }
        Err(_) => {
            #[cfg(windows)]
            reexec_windows_software(&args, "OpenGL 2.0+ indisponível neste adaptador de vídeo.");
            #[cfg(not(windows))]
            try_fallback_reexec(&args);
        }
    }
}
