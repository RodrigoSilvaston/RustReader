use crate::config::{AppConfig, ZoomMode};
use crate::file_dialog::{pick_open_certificate, pick_save_pdf};
use crate::print::{list_system_printers, print_pdf, PrintJobOptions, PrintOrientation};
use crate::sign::{
    inspect_signatures, preview_pfx_certificate, sign_pdf_with_pfx, PdfSignatureInfo, SignRequest,
};
use crate::themes::{AccentTheme, Palette};
use crate::updater::{UpdateStatus, UpdaterHandle, CURRENT_VERSION};
use eframe::egui::{self, RichText, Stroke};
use std::path::PathBuf;

#[derive(Default)]
pub struct SettingsDialogState {
    pub open: bool,
}

#[derive(Default)]
pub struct SignDialogState {
    pub open: bool,
    pub pfx_path: String,
    pub password: String,
    pub signer_name: String,
    pub reason: String,
    pub location: String,
    pub include_visual_stamp: bool,
    pub preview_msg: Option<(bool, String)>,
    pub existing_sigs: Vec<PdfSignatureInfo>,
}

pub struct PrintDialogState {
    pub open: bool,
    pub printers: Vec<String>,
    pub options: PrintJobOptions,
    pub feedback: Option<(bool, String)>,
}

impl Default for PrintDialogState {
    fn default() -> Self {
        Self {
            open: false,
            printers: Vec::new(),
            options: PrintJobOptions::default(),
            feedback: None,
        }
    }
}

impl PrintDialogState {
    pub fn open_with_refresh(&mut self) {
        self.printers = list_system_printers();
        if self.options.printer_name.is_empty() {
            if let Some(first) = self.printers.first() {
                self.options.printer_name = first.clone();
            }
        }
        self.feedback = None;
        self.open = true;
    }
}

pub fn render_settings_dialog(
    ctx: &egui::Context,
    pal: Palette,
    cfg: &mut AppConfig,
    state: &mut SettingsDialogState,
    updater: &UpdaterHandle,
) {
    if !state.open {
        return;
    }

    let mut open = state.open;
    egui::Window::new("Configurações")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(470.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.add_space(4.0);
            ui.label(
                RichText::new("Aparência e Tema")
                    .strong()
                    .size(14.0)
                    .color(pal.text_primary),
            );
            ui.label(
                RichText::new("Cores sutis aplicadas apenas aos detalhes, preservando o conforto de leitura.")
                    .size(11.5)
                    .color(pal.text_secondary),
            );
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label("Modo:");
                if ui.selectable_label(!cfg.dark_mode, "Claro (Padrão)").clicked() {
                    cfg.dark_mode = false;
                    cfg.save();
                }
                if ui.selectable_label(cfg.dark_mode, "Escuro").clicked() {
                    cfg.dark_mode = true;
                    cfg.save();
                }
            });

            ui.add_space(6.0);
            ui.label(RichText::new("Paleta de Destaque (Silvas VPN):").size(12.5).color(pal.text_secondary));
            ui.horizontal_wrapped(|ui| {
                for accent in AccentTheme::ALL {
                    let selected = cfg.accent_theme == accent;
                    let swatch = accent.swatch_color(cfg.dark_mode);
                    let btn = egui::Button::new(
                        RichText::new(accent.label()).color(if selected {
                            pal.accent_text
                        } else {
                            pal.text_primary
                        }),
                    )
                    .fill(if selected { pal.accent_subtle } else { pal.btn_bg })
                    .stroke(Stroke::new(
                        if selected { 1.5_f32 } else { 1.0_f32 },
                        if selected { swatch } else { pal.border },
                    ));
                    if ui.add(btn).clicked() {
                        cfg.accent_theme = accent;
                        cfg.save();
                    }
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            ui.label(
                RichText::new("Leitura")
                    .strong()
                    .size(14.0)
                    .color(pal.text_primary),
            );
            ui.add_space(4.0);
            if ui
                .checkbox(&mut cfg.continuous_scroll, "Rolagem contínua entre páginas")
                .changed()
            {
                cfg.save();
            }
            if ui
                .checkbox(&mut cfg.show_sidebar, "Exibir painel lateral ao abrir documentos")
                .changed()
            {
                cfg.save();
            }
            ui.horizontal(|ui| {
                ui.label("Zoom inicial:");
                if ui
                    .selectable_label(cfg.default_zoom_mode == ZoomMode::FitWidth, "Ajustar à largura")
                    .clicked()
                {
                    cfg.default_zoom_mode = ZoomMode::FitWidth;
                    cfg.save();
                }
                if ui
                    .selectable_label(cfg.default_zoom_mode == ZoomMode::FitPage, "Ajustar à página")
                    .clicked()
                {
                    cfg.default_zoom_mode = ZoomMode::FitPage;
                    cfg.save();
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            ui.label(
                RichText::new("Atualização Automática (GitHub Releases)")
                    .strong()
                    .size(14.0)
                    .color(pal.text_primary),
            );
            ui.add_space(4.0);
            if ui
                .checkbox(
                    &mut cfg.auto_update,
                    "Verificar e atualizar automaticamente em segundo plano (recomendado)",
                )
                .changed()
            {
                cfg.save();
            }

            ui.horizontal(|ui| {
                ui.label(RichText::new("Repositório:").size(12.0).color(pal.text_secondary));
                if ui
                    .add(egui::TextEdit::singleline(&mut cfg.github_repo).desired_width(240.0))
                    .changed()
                {
                    cfg.save();
                }
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Verificar atualizações agora").clicked() {
                    updater.spawn_check_and_update(cfg.github_repo.clone(), cfg.auto_update);
                }
                let status_text = match updater.current_status() {
                    UpdateStatus::Idle => format!("Versão atual: v{}", CURRENT_VERSION),
                    UpdateStatus::Checking => "Verificando releases no GitHub...".to_string(),
                    UpdateStatus::UpToDate(v) => format!("Atualizado (v{})", v),
                    UpdateStatus::Downloading(v) => format!("Baixando v{}...", v),
                    UpdateStatus::Applied(msg) => msg,
                    UpdateStatus::Error(e) => format!("Aviso: {}", e),
                };
                ui.label(RichText::new(status_text).size(11.5).color(pal.text_secondary));
            });
        });

    state.open = open;
}

pub fn render_sign_dialog(
    ctx: &egui::Context,
    pal: Palette,
    state: &mut SignDialogState,
    doc_bytes: Option<&[u8]>,
    doc_lopdf: Option<&lopdf::Document>,
    current_page: usize,
    default_save_path: Option<&PathBuf>,
    on_signed: &mut Option<PathBuf>,
) {
    if !state.open {
        return;
    }

    if let (Some(lopdf_doc), Some(raw)) = (doc_lopdf, doc_bytes) {
        if state.existing_sigs.is_empty() {
            state.existing_sigs = inspect_signatures(lopdf_doc, raw);
        }
    }

    let mut open = state.open;
    egui::Window::new("Assinar Documento Digitalmente (A1 / PAdES)")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(500.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            if !state.existing_sigs.is_empty() {
                ui.label(RichText::new("Assinaturas existentes neste PDF:").strong());
                for sig in &state.existing_sigs {
                    let badge_color = if sig.byte_range_valid {
                        pal.status_ok
                    } else {
                        pal.status_warn
                    };
                    ui.horizontal(|ui| {
                        let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot_rect.center(), 4.0, badge_color);
                        ui.label(format!(
                            "{} ({}) — {}",
                            sig.signer_name,
                            if sig.byte_range_valid {
                                "Integridade ByteRange OK"
                            } else {
                                "Verificar"
                            },
                            sig.signing_time
                        ));
                    });
                }
                ui.separator();
            }

            ui.label(RichText::new("Certificado Digital A1 (.pfx / .p12)").strong());
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.pfx_path)
                        .hint_text("Caminho do arquivo .pfx ou .p12")
                        .desired_width(330.0),
                );
                if ui.button("Selecionar...").clicked() {
                    if let Some(p) = pick_open_certificate() {
                        state.pfx_path = p.display().to_string();
                    }
                }
            });

            ui.horizontal(|ui| {
                ui.label("Senha do certificado:");
                ui.add(
                    egui::TextEdit::singleline(&mut state.password)
                        .password(true)
                        .desired_width(220.0),
                );
                if ui.button("Validar PFX").clicked() {
                    let p = PathBuf::from(&state.pfx_path);
                    match preview_pfx_certificate(&p, &state.password) {
                        Ok(info) => state.preview_msg = Some((true, info)),
                        Err(e) => state.preview_msg = Some((false, e.to_string())),
                    }
                }
            });

            ui.horizontal(|ui| {
                ui.label("Nome exibido:");
                ui.add(
                    egui::TextEdit::singleline(&mut state.signer_name)
                        .hint_text("(Opcional — usa titular do certificado)")
                        .desired_width(280.0),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Motivo:");
                ui.add(
                    egui::TextEdit::singleline(&mut state.reason)
                        .hint_text("Ex.: Aprovação de documento")
                        .desired_width(200.0),
                );
                ui.label("Local:");
                ui.add(
                    egui::TextEdit::singleline(&mut state.location)
                        .hint_text("Cidade/UF")
                        .desired_width(120.0),
                );
            });

            ui.checkbox(
                &mut state.include_visual_stamp,
                "Inserir carimbo visual de assinatura no rodapé da página atual",
            );

            if let Some((ok, msg)) = &state.preview_msg {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(msg)
                        .size(12.0)
                        .color(if *ok { pal.status_ok } else { pal.status_err }),
                );
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let can_sign = doc_bytes.is_some() && !state.pfx_path.trim().is_empty();
                let btn = egui::Button::new(
                    RichText::new("Assinar e Salvar PDF...").color(pal.accent_fg),
                )
                .fill(pal.accent);
                if ui.add_enabled(can_sign, btn).clicked() {
                    if let Some(bytes) = doc_bytes {
                        let suggested = default_save_path
                            .and_then(|p| p.file_stem())
                            .map(|s| format!("{}-assinado.pdf", s.to_string_lossy()))
                            .unwrap_or_else(|| "documento-assinado.pdf".to_string());
                        if let Some(out_path) = pick_save_pdf(&suggested) {
                            let req = SignRequest {
                                pfx_path: PathBuf::from(&state.pfx_path),
                                password: state.password.clone(),
                                reason: state.reason.clone(),
                                location: state.location.clone(),
                                page_index: current_page,
                                visual_rect: if state.include_visual_stamp {
                                    Some((0.08, 0.85, 0.48, 0.93))
                                } else {
                                    None
                                },
                                signer_display_name: state.signer_name.clone(),
                            };
                            match sign_pdf_with_pfx(bytes, &out_path, &req) {
                                Ok(()) => {
                                    state.preview_msg = Some((
                                        true,
                                        format!("PDF assinado salvo em {}", out_path.display()),
                                    ));
                                    *on_signed = Some(out_path);
                                }
                                Err(e) => {
                                    state.preview_msg = Some((false, e.to_string()));
                                }
                            }
                        }
                    }
                }
                if ui.button("Fechar").clicked() {
                    state.open = false;
                }
            });
        });

    if !open {
        state.open = false;
    }
}

pub fn render_print_dialog(
    ctx: &egui::Context,
    pal: Palette,
    state: &mut PrintDialogState,
    pdf_path: Option<PathBuf>,
    raw_bytes: Option<&[u8]>,
) {
    if !state.open {
        return;
    }

    let mut open = state.open;
    egui::Window::new("Imprimir Documento")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(430.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Impressora:");
                egui::ComboBox::from_id_salt("printer_combo")
                    .selected_text(&state.options.printer_name)
                    .width(280.0)
                    .show_ui(ui, |ui| {
                        for p in &state.printers {
                            ui.selectable_value(&mut state.options.printer_name, p.clone(), p);
                        }
                    });
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Páginas:");
                ui.add(
                    egui::TextEdit::singleline(&mut state.options.page_range)
                        .hint_text("Todas (ou ex.: 1-3,5)")
                        .desired_width(180.0),
                );
                ui.label("Cópias:");
                ui.add(egui::DragValue::new(&mut state.options.copies).range(1..=999));
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Orientação:");
                ui.selectable_value(
                    &mut state.options.orientation,
                    PrintOrientation::Portrait,
                    "Retrato",
                );
                ui.selectable_value(
                    &mut state.options.orientation,
                    PrintOrientation::Landscape,
                    "Paisagem",
                );
            });

            if let Some((ok, msg)) = &state.feedback {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(msg)
                        .size(12.0)
                        .color(if *ok { pal.status_ok } else { pal.status_err }),
                );
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let btn = egui::Button::new(RichText::new("Imprimir").color(pal.accent_fg))
                    .fill(pal.accent);
                if ui.add(btn).clicked() {
                    let target_path = if let Some(p) = &pdf_path {
                        Some(p.clone())
                    } else if let Some(bytes) = raw_bytes {
                        let tmp = std::env::temp_dir().join("rustreader_print_tmp.pdf");
                        if std::fs::write(&tmp, bytes).is_ok() {
                            Some(tmp)
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    match print_pdf(target_path.as_deref(), raw_bytes, &state.options) {
                        Ok(msg) => state.feedback = Some((true, msg)),
                        Err(e) => state.feedback = Some((false, e.to_string())),
                    }
                }
                if ui.button("Fechar").clicked() {
                    state.open = false;
                }
            });
        });

    if !open {
        state.open = false;
    }
}
