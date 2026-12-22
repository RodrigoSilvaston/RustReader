pub mod dialogs;

use crate::annotations::{Annotation, AnnotationKind, NormalizedRect};
use crate::config::{AppConfig, ZoomMode};
use crate::file_dialog::{pick_open_pdfs, pick_save_pdf};
use crate::pdf_engine::{PdfDocumentState, SearchHit};
use crate::sign::inspect_signatures;
use crate::themes::{apply_theme, build_palette, Palette};
use crate::ui::dialogs::{
    render_print_dialog, render_settings_dialog, render_sign_dialog, PrintDialogState,
    SettingsDialogState, SignDialogState,
};
use crate::updater::{UpdateStatus, UpdaterHandle, CURRENT_VERSION};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveTool {
    Hand,
    SelectText,
    Highlight,
    Underline,
    StrikeOut,
    TextNote,
    Freehand,
    VisualSignature,
}

impl ActiveTool {
    pub fn label(self) -> &'static str {
        match self {
            Self::Hand => "Navegação",
            Self::SelectText => "Seleção de Texto",
            Self::Highlight => "Marca-texto",
            Self::Underline => "Sublinhado",
            Self::StrikeOut => "Tachado",
            Self::TextNote => "Caixa de Texto",
            Self::Freehand => "Desenho Livre",
            Self::VisualSignature => "Rubrica / Assinatura Visual",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SidebarTab {
    Thumbnails,
    Outline,
    Signatures,
}

struct OpenTab {
    doc: PdfDocumentState,
    current_page: usize,
    zoom_mode: ZoomMode,
    zoom_factor: f32,
    continuous: bool,
    scroll_to_page: Option<usize>,
    textures: HashMap<(usize, u32, u16), TextureHandle>,
    thumb_textures: HashMap<usize, TextureHandle>,
}

impl OpenTab {
    fn new(doc: PdfDocumentState, cfg: &AppConfig) -> Self {
        Self {
            doc,
            current_page: 0,
            zoom_mode: cfg.default_zoom_mode,
            zoom_factor: cfg.default_zoom_factor,
            continuous: cfg.continuous_scroll,
            scroll_to_page: None,
            textures: HashMap::new(),
            thumb_textures: HashMap::new(),
        }
    }
}

pub struct RustReaderApp {
    config: AppConfig,
    tabs: Vec<OpenTab>,
    active_tab: usize,
    active_tool: ActiveTool,
    sidebar_open: bool,
    sidebar_tab: SidebarTab,
    search_open: bool,
    search_query: String,
    search_hits: Vec<SearchHit>,
    status_toast: Option<String>,

    // Drag/annotation interaction state
    drag_start_norm: Option<(usize, Pos2)>,
    drag_curr_norm: Option<Pos2>,
    freehand_points: Vec<(f32, f32)>,
    pending_note: Option<(usize, NormalizedRect, String)>,

    // Modals
    settings_dlg: SettingsDialogState,
    sign_dlg: SignDialogState,
    print_dlg: PrintDialogState,

    // Auto-updater
    updater: UpdaterHandle,

    // Layout & branding helpers
    logo_texture: Option<TextureHandle>,
    menu_bar_width: f32,
    welcome_card_height: f32,
}

impl RustReaderApp {
    pub fn new(_cc: &eframe::CreationContext<'_>, initial_files: Vec<PathBuf>) -> Self {
        Self::new_with_files(initial_files)
    }

    pub fn new_with_files(initial_files: Vec<PathBuf>) -> Self {
        let config = AppConfig::load();
        let updater = UpdaterHandle::new();

        // Comportamento padrão: verificar e aplicar atualização em segundo plano
        if config.auto_update {
            updater.spawn_check_and_update(config.github_repo.clone(), true);
        }

        let mut app = Self {
            sidebar_open: config.show_sidebar,
            config,
            tabs: Vec::new(),
            active_tab: 0,
            active_tool: ActiveTool::Hand,
            sidebar_tab: SidebarTab::Thumbnails,
            search_open: false,
            search_query: String::new(),
            search_hits: Vec::new(),
            status_toast: None,
            drag_start_norm: None,
            drag_curr_norm: None,
            freehand_points: Vec::new(),
            pending_note: None,
            settings_dlg: SettingsDialogState::default(),
            sign_dlg: SignDialogState::default(),
            print_dlg: PrintDialogState::default(),
            updater,
            logo_texture: None,
            menu_bar_width: 560.0,
            welcome_card_height: 320.0,
        };

        for path in initial_files {
            app.open_pdf_path(&path);
        }

        app
    }

    pub fn open_pdf_dialog(&mut self) {
        for p in pick_open_pdfs() {
            self.open_pdf_path(&p);
        }
    }

    pub fn open_pdf_path(&mut self, path: &Path) {
        // Focus existing tab if already open
        if let Some(idx) = self
            .tabs
            .iter()
            .position(|t| t.doc.path.as_deref() == Some(path))
        {
            self.active_tab = idx;
            return;
        }

        match PdfDocumentState::open_file(path) {
            Ok(doc) => {
                self.config.push_recent(path.to_path_buf());
                self.tabs.push(OpenTab::new(doc, &self.config));
                self.active_tab = self.tabs.len() - 1;
                self.status_toast = Some(format!("Aberto: {}", path.display()));
            }
            Err(e) => {
                self.status_toast = Some(format!("Erro ao abrir PDF: {}", e));
            }
        }
    }

    fn save_active_pdf(&mut self, save_as: bool) {
        let Some(tab) = self.tabs.get_mut(self.active_tab) else {
            return;
        };
        let target = if !save_as {
            tab.doc.path.clone()
        } else {
            None
        }
        .or_else(|| {
            let name = tab.doc.display_name();
            pick_save_pdf(&name)
        });

        if let Some(path) = target {
            match tab.doc.save_to(&path) {
                Ok(()) => {
                    self.config.push_recent(path.clone());
                    self.status_toast = Some(format!("Salvo em {}", path.display()));
                }
                Err(e) => {
                    self.status_toast = Some(format!("Erro ao salvar: {}", e));
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let ctrl_o = ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::O));
        let ctrl_s = ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S));
        let ctrl_f = ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F));
        let ctrl_p = ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::P));
        let ctrl_plus = ctx.input(|i| {
            i.modifiers.command
                && (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals))
        });
        let ctrl_minus = ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Minus));

        if ctrl_o {
            self.open_pdf_dialog();
        }
        if ctrl_s {
            self.save_active_pdf(false);
        }
        if ctrl_f {
            self.search_open = !self.search_open;
        }
        if ctrl_p && !self.tabs.is_empty() {
            self.print_dlg.open_with_refresh();
        }
        if ctrl_plus {
            if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                tab.zoom_mode = ZoomMode::Custom;
                tab.zoom_factor = (tab.zoom_factor + 0.15).min(3.5);
            }
        }
        if ctrl_minus {
            if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                tab.zoom_mode = ZoomMode::Custom;
                tab.zoom_factor = (tab.zoom_factor - 0.15).max(0.35);
            }
        }
    }

    fn render_top_menu_bar(&mut self, ui: &mut egui::Ui, pal: Palette) {
        egui::menu::bar(ui, |ui| {
            let total_w = ui.available_width();
            let right_reserve = if self.tabs.is_empty() { 100.0_f32 } else { 220.0_f32 };
            let left_pad = ((total_w - self.menu_bar_width) * 0.5_f32)
                .clamp(4.0_f32, (total_w - self.menu_bar_width - right_reserve).max(4.0_f32));
            ui.add_space(left_pad);

            let menu_resp = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0_f32;
                ui.menu_button("Arquivo", |ui| {
                if ui.button("Abrir PDF...  (Ctrl+O)").clicked() {
                    ui.close_menu();
                    self.open_pdf_dialog();
                }
                if !self.config.recent_files.is_empty() {
                    ui.menu_button("Arquivos Recentes", |ui| {
                        let recents = self.config.recent_files.clone();
                        for path in recents {
                            let label = path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| path.display().to_string());
                            if ui.button(label).clicked() {
                                ui.close_menu();
                                self.open_pdf_path(&path);
                            }
                        }
                    });
                }
                ui.separator();
                let has_doc = !self.tabs.is_empty();
                if ui
                    .add_enabled(has_doc, egui::Button::new("Salvar  (Ctrl+S)"))
                    .clicked()
                {
                    ui.close_menu();
                    self.save_active_pdf(false);
                }
                if ui
                    .add_enabled(has_doc, egui::Button::new("Salvar Como..."))
                    .clicked()
                {
                    ui.close_menu();
                    self.save_active_pdf(true);
                }
                ui.separator();
                if ui
                    .add_enabled(has_doc, egui::Button::new("Fechar Aba"))
                    .clicked()
                {
                    ui.close_menu();
                    self.tabs.remove(self.active_tab);
                    if self.active_tab >= self.tabs.len() && !self.tabs.is_empty() {
                        self.active_tab = self.tabs.len() - 1;
                    }
                }
                if ui.button("Sair").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });

            ui.menu_button("Editar", |ui| {
                if ui.button("Buscar no documento  (Ctrl+F)").clicked() {
                    ui.close_menu();
                    self.search_open = !self.search_open;
                }
                if ui.button("Copiar texto da página atual").clicked() {
                    ui.close_menu();
                    if let Some(tab) = self.tabs.get(self.active_tab) {
                        if let Some(txt) = tab.doc.page_texts.get(tab.current_page) {
                            ui.ctx().copy_text(txt.clone());
                            self.status_toast = Some("Texto da página copiado.".to_string());
                        }
                    }
                }
                if ui.button("Desfazer última anotação").clicked() {
                    ui.close_menu();
                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        if tab.doc.annotations.pop().is_some() {
                            tab.doc.dirty = true;
                        }
                    }
                }
            });

            ui.menu_button("Exibir", |ui| {
                if ui.button("Alternar Painel Lateral").clicked() {
                    ui.close_menu();
                    self.sidebar_open = !self.sidebar_open;
                }
                if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                    ui.separator();
                    if ui
                        .selectable_label(tab.continuous, "Rolagem Contínua")
                        .clicked()
                    {
                        tab.continuous = true;
                        ui.close_menu();
                    }
                    if ui
                        .selectable_label(!tab.continuous, "Página Única")
                        .clicked()
                    {
                        tab.continuous = false;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Ajustar à Largura").clicked() {
                        tab.zoom_mode = ZoomMode::FitWidth;
                        ui.close_menu();
                    }
                    if ui.button("Ajustar à Página").clicked() {
                        tab.zoom_mode = ZoomMode::FitPage;
                        ui.close_menu();
                    }
                    if ui.button("Girar Página +90°").clicked() {
                        let p = tab.current_page;
                        tab.doc.rotate_page(p, 90);
                        ui.close_menu();
                    }
                }
            });

            ui.menu_button("Seleção", |ui| {
                if ui
                    .selectable_label(self.active_tool == ActiveTool::Hand, "Navegação (Mão)")
                    .clicked()
                {
                    self.active_tool = ActiveTool::Hand;
                    ui.close_menu();
                }
                if ui
                    .selectable_label(
                        self.active_tool == ActiveTool::SelectText,
                        "Selecionar / Copiar Texto",
                    )
                    .clicked()
                {
                    self.active_tool = ActiveTool::SelectText;
                    ui.close_menu();
                }
            });

            ui.menu_button("Marca-texto/Anotações", |ui| {
                for (tool, label) in [
                    (ActiveTool::Highlight, "Marca-texto (Highlight)"),
                    (ActiveTool::Underline, "Sublinhado"),
                    (ActiveTool::StrikeOut, "Tachado"),
                    (ActiveTool::TextNote, "Caixa de Texto / Comentário"),
                    (ActiveTool::Freehand, "Desenho Livre"),
                ] {
                    if ui
                        .selectable_label(self.active_tool == tool, label)
                        .clicked()
                    {
                        self.active_tool = tool;
                        ui.close_menu();
                    }
                }
            });

            if ui.button("Assinar").clicked() {
                self.sign_dlg.existing_sigs.clear();
                self.sign_dlg.open = true;
            }

            if ui.button("Imprimir").clicked() {
                self.print_dlg.open_with_refresh();
            }

            if ui.button("Configurações").clicked() {
                self.settings_dlg.open = true;
            }
            });
            self.menu_bar_width = menu_resp.response.rect.width().max(320.0_f32);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button(if self.config.dark_mode { "Tema Claro" } else { "Tema Escuro" })
                    .on_hover_text("Alternar tema Claro / Escuro")
                    .clicked()
                {
                    self.config.dark_mode = !self.config.dark_mode;
                    self.config.save();
                }
                if !self.tabs.is_empty() {
                    ui.label(
                        RichText::new(format!("Ferramenta: {}", self.active_tool.label()))
                            .size(11.5)
                            .color(pal.text_secondary),
                    );
                }
            });
        });
    }

    fn render_tabs_and_toolbar(&mut self, ui: &mut egui::Ui, pal: Palette) {
        if self.tabs.is_empty() {
            return;
        }

        // Document tabs
        ui.horizontal_wrapped(|ui| {
            let mut close_idx = None;
            for (idx, tab) in self.tabs.iter().enumerate() {
                let selected = idx == self.active_tab;
                let dirty_mark = if tab.doc.dirty { " *" } else { "" };
                let title = format!("{}{}", tab.doc.display_name(), dirty_mark);
                let frame = egui::Frame::new()
                    .fill(if selected { pal.card_bg } else { pal.header_bg })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if selected { pal.accent_border } else { pal.border },
                    ))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 3));
                frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(
                                selected,
                                RichText::new(title).size(12.0).color(if selected {
                                    pal.accent_text
                                } else {
                                    pal.text_secondary
                                }),
                            )
                            .clicked()
                        {
                            self.active_tab = idx;
                        }
                        if ui.small_button("x").clicked() {
                            close_idx = Some(idx);
                        }
                    });
                });
            }
            if let Some(idx) = close_idx {
                self.tabs.remove(idx);
                if self.active_tab >= self.tabs.len() && !self.tabs.is_empty() {
                    self.active_tab = self.tabs.len() - 1;
                }
            }
        });

        ui.add_space(4.0);

        // Minimalist contextual toolbar
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(self.sidebar_open, "Painel")
                    .clicked()
                {
                    self.sidebar_open = !self.sidebar_open;
                }
                ui.separator();

                if ui.button("<").clicked() && tab.current_page > 0 {
                    tab.current_page -= 1;
                    tab.scroll_to_page = Some(tab.current_page);
                }
                ui.label(format!("{} / {}", tab.current_page + 1, tab.doc.page_count));
                if ui.button(">").clicked() && tab.current_page + 1 < tab.doc.page_count {
                    tab.current_page += 1;
                    tab.scroll_to_page = Some(tab.current_page);
                }

                ui.separator();
                if ui.button("-").clicked() {
                    tab.zoom_mode = ZoomMode::Custom;
                    tab.zoom_factor = (tab.zoom_factor - 0.15).max(0.35);
                }
                ui.label(format!("{}%", (tab.zoom_factor * 100.0).round() as i32));
                if ui.button("+").clicked() {
                    tab.zoom_mode = ZoomMode::Custom;
                    tab.zoom_factor = (tab.zoom_factor + 0.15).min(3.5);
                }
                if ui
                    .selectable_label(tab.zoom_mode == ZoomMode::FitWidth, "Largura")
                    .clicked()
                {
                    tab.zoom_mode = ZoomMode::FitWidth;
                }
                if ui
                    .selectable_label(tab.zoom_mode == ZoomMode::FitPage, "Página")
                    .clicked()
                {
                    tab.zoom_mode = ZoomMode::FitPage;
                }
                if ui.button("Girar").clicked() {
                    let p = tab.current_page;
                    tab.doc.rotate_page(p, 90);
                }

                ui.separator();
                for (tool, label) in [
                    (ActiveTool::Hand, "Navegar"),
                    (ActiveTool::SelectText, "Texto"),
                    (ActiveTool::Highlight, "Marca-texto"),
                    (ActiveTool::TextNote, "Nota"),
                    (ActiveTool::Freehand, "Desenho"),
                    (ActiveTool::VisualSignature, "Rubrica"),
                ] {
                    if ui
                        .selectable_label(self.active_tool == tool, label)
                        .clicked()
                    {
                        self.active_tool = tool;
                    }
                }

                ui.separator();
                if ui
                    .selectable_label(self.search_open, "Buscar")
                    .clicked()
                {
                    self.search_open = !self.search_open;
                }
            });
        }
    }

    fn render_sidebar(&mut self, ctx: &egui::Context, pal: Palette) {
        if !self.sidebar_open || self.tabs.is_empty() {
            return;
        }

        egui::SidePanel::left("rustreader_sidebar")
            .default_width(220.0)
            .resizable(true)
            .frame(
                egui::Frame::new()
                    .fill(pal.sidebar_bg)
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::same(8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.sidebar_tab, SidebarTab::Thumbnails, "Miniaturas");
                    ui.selectable_value(&mut self.sidebar_tab, SidebarTab::Outline, "Sumário");
                    ui.selectable_value(&mut self.sidebar_tab, SidebarTab::Signatures, "Assin.");
                });
                ui.separator();

                let Some(tab) = self.tabs.get_mut(self.active_tab) else {
                    return;
                };

                egui::ScrollArea::vertical().show(ui, |ui| match self.sidebar_tab {
                    SidebarTab::Thumbnails => {
                        for p_idx in 0..tab.doc.page_count {
                            let selected = p_idx == tab.current_page;
                            if !tab.thumb_textures.contains_key(&p_idx) {
                                if let Some(img) = tab.doc.render_thumbnail(p_idx) {
                                    let tex = ctx.load_texture(
                                        format!("thumb_{}_{}", self.active_tab, p_idx),
                                        img.clone(),
                                        egui::TextureOptions::LINEAR,
                                    );
                                    tab.thumb_textures.insert(p_idx, tex);
                                }
                            }
                            ui.vertical_centered(|ui| {
                                if let Some(tex) = tab.thumb_textures.get(&p_idx) {
                                    let sz = tex.size_vec2();
                                    let target_w = 135.0;
                                    let target_h = sz.y * (target_w / sz.x.max(1.0));
                                    let resp = ui.add(
                                        egui::ImageButton::new((tex.id(), Vec2::new(target_w, target_h)))
                                            .frame(true),
                                    );
                                    if selected {
                                        ui.painter().rect_stroke(
                                            resp.rect,
                                            CornerRadius::same(4),
                                            Stroke::new(2.0, pal.accent),
                                            egui::StrokeKind::Outside,
                                        );
                                    }
                                    if resp.clicked() {
                                        tab.current_page = p_idx;
                                        tab.scroll_to_page = Some(p_idx);
                                    }
                                }
                                ui.label(
                                    RichText::new(format!("Página {}", p_idx + 1))
                                        .size(11.0)
                                        .color(if selected {
                                            pal.accent_text
                                        } else {
                                            pal.text_secondary
                                        }),
                                );
                                ui.add_space(6.0);
                            });
                        }
                    }
                    SidebarTab::Outline => {
                        if tab.doc.outline.is_empty() {
                            ui.label(
                                RichText::new("Este PDF não possui sumário embutido.")
                                    .size(12.0)
                                    .color(pal.text_muted),
                            );
                        } else {
                            let outline = tab.doc.outline.clone();
                            for item in outline {
                                ui.horizontal(|ui| {
                                    ui.add_space((item.depth as f32) * 10.0);
                                    if ui.selectable_label(false, &item.title).clicked() {
                                        if let Some(p) = item.page_index {
                                            tab.current_page = p;
                                            tab.scroll_to_page = Some(p);
                                        }
                                    }
                                });
                            }
                        }
                    }
                    SidebarTab::Signatures => {
                        let sigs = inspect_signatures(&tab.doc.lopdf_doc, &tab.doc.raw_bytes);
                        if sigs.is_empty() {
                            ui.label(
                                RichText::new("Nenhuma assinatura digital encontrada.")
                                    .size(12.0)
                                    .color(pal.text_muted),
                            );
                            ui.add_space(6.0);
                            if ui.button("Assinar com Certificado A1...").clicked() {
                                self.sign_dlg.existing_sigs.clear();
                                self.sign_dlg.open = true;
                            }
                        } else {
                            for s in sigs {
                                egui::Frame::new()
                                    .fill(pal.card_bg)
                                    .stroke(Stroke::new(1.0, pal.border))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(egui::Margin::same(8))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(&s.signer_name).strong().size(12.0));
                                        ui.label(
                                            RichText::new(if s.byte_range_valid {
                                                "[OK] Integridade ByteRange válida"
                                            } else {
                                                "[!] Verificar assinatura"
                                            })
                                            .size(11.0)
                                            .color(if s.byte_range_valid {
                                                pal.status_ok
                                            } else {
                                                pal.status_warn
                                            }),
                                        );
                                        if !s.reason.is_empty() {
                                            ui.label(RichText::new(s.reason).size(11.0));
                                        }
                                    });
                                ui.add_space(4.0);
                            }
                        }
                    }
                });
            });
    }

    fn ensure_logo_texture(&mut self, ctx: &egui::Context) {
        if self.logo_texture.is_none() {
            let bytes = include_bytes!("../../assets/icons/128x128/rustreader.png");
            if let Ok(img) = image::load_from_memory(bytes) {
                let rgba = img.into_rgba8();
                let (w, h) = rgba.dimensions();
                let color_img =
                    egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                let tex = ctx.load_texture(
                    "rustreader_welcome_logo",
                    color_img,
                    egui::TextureOptions::LINEAR,
                );
                self.logo_texture = Some(tex);
            }
        }
    }

    fn render_welcome_screen(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: Palette) {
        self.ensure_logo_texture(ctx);
        let avail_h = ui.available_height();
        let top_pad = ((avail_h - self.welcome_card_height) * 0.45_f32).max(20.0_f32);

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(top_pad);
                let card_resp = egui::Frame::new()
                    .fill(pal.card_bg)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(egui::Margin::symmetric(36, 28))
                    .show(ui, |ui| {
                        ui.set_max_width(480.0);
                        ui.vertical_centered(|ui| {
                            if let Some(tex) = &self.logo_texture {
                                ui.add(egui::Image::new((tex.id(), Vec2::new(56.0, 56.0))));
                                ui.add_space(10.0);
                            }
                            ui.label(
                                RichText::new("Bem-vindo ao RustReader")
                                    .size(24.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("Leitor e editor de PDF leve, rápido e em Rust puro")
                                    .size(13.0)
                                    .color(pal.text_secondary),
                            );
                            ui.add_space(20.0);

                            let open_btn = egui::Button::new(
                                RichText::new("Abrir Arquivo PDF...")
                                    .size(14.0)
                                    .color(pal.accent_fg),
                            )
                            .fill(pal.accent)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(220.0, 38.0));
                            if ui.add(open_btn).clicked() {
                                self.open_pdf_dialog();
                            }

                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("ou arraste e solte um PDF nesta janela  (Ctrl+O)")
                                    .size(11.5)
                                    .color(pal.text_muted),
                            );

                            ui.add_space(18.0);
                            ui.separator();
                            ui.add_space(12.0);

                            ui.horizontal_wrapped(|ui| {
                                let total = ui.available_width();
                                ui.add_space(((total - 380.0_f32) * 0.5_f32).max(0.0_f32));
                                for pill in [
                                    "Leitura e Busca",
                                    "Anotações e Notas",
                                    "Assinatura A1 (PFX)",
                                ] {
                                    egui::Frame::new()
                                        .fill(pal.card_elevated)
                                        .stroke(Stroke::new(1.0_f32, pal.border))
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(egui::Margin::symmetric(10, 5))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(pill)
                                                    .size(11.5)
                                                    .color(pal.text_secondary),
                                            );
                                        });
                                }
                            });

                            if !self.config.recent_files.is_empty() {
                                ui.add_space(16.0);
                                ui.separator();
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new("Documentos Recentes")
                                        .strong()
                                        .size(12.5)
                                        .color(pal.text_secondary),
                                );
                                ui.add_space(6.0);
                                let recents = self.config.recent_files.clone();
                                for path in recents.into_iter().take(5) {
                                    let name = path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().to_string())
                                        .unwrap_or_else(|| path.display().to_string());
                                    if ui.button(name).clicked() {
                                        self.open_pdf_path(&path);
                                    }
                                }
                            }
                        });
                    });
                self.welcome_card_height = card_resp.response.rect.height().max(260.0_f32);
                ui.add_space(20.0);
            });
        });
    }

    fn render_pdf_viewport(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: Palette) {
        let Some(tab) = self.tabs.get_mut(self.active_tab) else {
            return;
        };

        let avail = ui.available_size();
        let scroll_to = tab.scroll_to_page.take();

        let page_range: Vec<usize> = if tab.continuous {
            (0..tab.doc.page_count).collect()
        } else {
            vec![tab.current_page.min(tab.doc.page_count - 1)]
        };

        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(16.0);
                    for p_idx in page_range {
                        let (base_w, base_h) = tab.doc.page_base_size(p_idx);
                        let scale = match tab.zoom_mode {
                            ZoomMode::FitWidth => ((avail.x - 64.0) / base_w).clamp(0.4, 3.0),
                            ZoomMode::FitPage => ((avail.x - 64.0) / base_w)
                                .min((avail.y - 48.0) / base_h)
                                .clamp(0.4, 3.0),
                            ZoomMode::Custom => tab.zoom_factor,
                        };
                        if p_idx == tab.current_page {
                            tab.zoom_factor = scale;
                        }

                        let disp_w = base_w * scale;
                        let disp_h = base_h * scale;
                        let rot = tab.doc.page_rotations.get(p_idx).copied().unwrap_or(0);
                        let bucket = (scale.clamp(0.25, 4.0) * 100.0).round() as u32;
                        let tex_key = (p_idx, bucket, rot);

                        if !tab.textures.contains_key(&tex_key) {
                            if let Some(img) = tab.doc.render_page_image(p_idx, scale) {
                                let tex = ctx.load_texture(
                                    format!("page_{}_{}_{}_{}", self.active_tab, p_idx, bucket, rot),
                                    img.clone(),
                                    egui::TextureOptions::LINEAR,
                                );
                                if tab.textures.len() > 16 {
                                    tab.textures.clear();
                                }
                                tab.textures.insert(tex_key, tex);
                            }
                        }

                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(disp_w, disp_h), Sense::click_and_drag());

                        if scroll_to == Some(p_idx) {
                            response.scroll_to_me(Some(egui::Align::TOP));
                        }

                        // Subtle paper shadow & crisp page sheet
                        ui.painter().rect_filled(
                            rect.translate(Vec2::new(0.0, 2.0)),
                            CornerRadius::ZERO,
                            Color32::from_black_alpha(if pal.is_dark { 90 } else { 28 }),
                        );
                        ui.painter()
                            .rect_filled(rect, CornerRadius::ZERO, Color32::WHITE);

                        if let Some(tex) = tab.textures.get(&tex_key) {
                            ui.painter().image(
                                tex.id(),
                                rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }

                        // Render saved annotations for this page
                        for ann in tab.doc.annotations.iter().filter(|a| a.page_index == p_idx) {
                            let r = Rect::from_min_max(
                                Pos2::new(
                                    rect.left() + ann.rect.x0 * rect.width(),
                                    rect.top() + ann.rect.y0 * rect.height(),
                                ),
                                Pos2::new(
                                    rect.left() + ann.rect.x1 * rect.width(),
                                    rect.top() + ann.rect.y1 * rect.height(),
                                ),
                            );
                            match ann.kind {
                                AnnotationKind::Highlight => {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::same(2),
                                        Color32::from_rgba_unmultiplied(253, 224, 71, 105),
                                    );
                                }
                                AnnotationKind::Underline => {
                                    ui.painter().line_segment(
                                        [Pos2::new(r.left(), r.bottom()), Pos2::new(r.right(), r.bottom())],
                                        Stroke::new(2.0, pal.accent),
                                    );
                                }
                                AnnotationKind::StrikeOut => {
                                    let mid_y = r.center().y;
                                    ui.painter().line_segment(
                                        [Pos2::new(r.left(), mid_y), Pos2::new(r.right(), mid_y)],
                                        Stroke::new(2.0, Color32::from_rgb(220, 38, 38)),
                                    );
                                }
                                AnnotationKind::TextNote => {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::same(4),
                                        Color32::from_rgba_unmultiplied(254, 249, 195, 235),
                                    );
                                    ui.painter().rect_stroke(
                                        r,
                                        CornerRadius::same(4),
                                        Stroke::new(1.0, Color32::from_rgb(202, 138, 4)),
                                        egui::StrokeKind::Inside,
                                    );
                                    ui.painter().text(
                                        r.left_top() + Vec2::new(6.0, 6.0),
                                        egui::Align2::LEFT_TOP,
                                        &ann.text,
                                        egui::FontId::proportional(12.0),
                                        Color32::from_rgb(30, 30, 30),
                                    );
                                }
                                AnnotationKind::Freehand | AnnotationKind::VisualSignature => {
                                    if ann.points.len() >= 2 {
                                        let pts: Vec<Pos2> = ann
                                            .points
                                            .iter()
                                            .map(|&(px, py)| {
                                                Pos2::new(
                                                    rect.left() + px * rect.width(),
                                                    rect.top() + py * rect.height(),
                                                )
                                            })
                                            .collect();
                                        ui.painter().add(egui::Shape::line(
                                            pts,
                                            Stroke::new(2.2, ann.egui_color()),
                                        ));
                                    }
                                }
                            }
                        }

                        // Handle pointer interactions for tools
                        if self.active_tool != ActiveTool::Hand {
                            let to_norm = |pos: Pos2| -> Pos2 {
                                Pos2::new(
                                    ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0),
                                    ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0),
                                )
                            };

                            if response.drag_started() {
                                if let Some(pos) = response.interact_pointer_pos() {
                                    let n = to_norm(pos);
                                    self.drag_start_norm = Some((p_idx, n));
                                    self.drag_curr_norm = Some(n);
                                    if matches!(
                                        self.active_tool,
                                        ActiveTool::Freehand | ActiveTool::VisualSignature
                                    ) {
                                        self.freehand_points = vec![(n.x, n.y)];
                                    }
                                }
                            } else if response.dragged() {
                                if let Some(pos) = response.interact_pointer_pos() {
                                    let n = to_norm(pos);
                                    self.drag_curr_norm = Some(n);
                                    if matches!(
                                        self.active_tool,
                                        ActiveTool::Freehand | ActiveTool::VisualSignature
                                    ) {
                                        self.freehand_points.push((n.x, n.y));
                                    }
                                }
                            } else if response.drag_stopped() {
                                if let (Some((start_page, start_n)), Some(end_n)) =
                                    (self.drag_start_norm.take(), self.drag_curr_norm.take())
                                {
                                    if start_page == p_idx {
                                        let nr = NormalizedRect::normalized(
                                            start_n.x, start_n.y, end_n.x, end_n.y,
                                        );
                                        let id = tab.doc.next_annot_id;
                                        tab.doc.next_annot_id += 1;
                                        match self.active_tool {
                                            ActiveTool::SelectText => {
                                                if let Some(txt) = tab.doc.page_texts.get(p_idx) {
                                                    ui.ctx().copy_text(txt.clone());
                                                    self.status_toast = Some(
                                                        "Texto selecionado copiado para a área de transferência."
                                                            .to_string(),
                                                    );
                                                }
                                            }
                                            ActiveTool::Highlight => {
                                                tab.doc.annotations.push(Annotation {
                                                    id,
                                                    page_index: p_idx,
                                                    kind: AnnotationKind::Highlight,
                                                    rect: nr,
                                                    color: [253, 224, 71, 140],
                                                    text: String::new(),
                                                    points: Vec::new(),
                                                });
                                                tab.doc.dirty = true;
                                            }
                                            ActiveTool::Underline => {
                                                tab.doc.annotations.push(Annotation {
                                                    id,
                                                    page_index: p_idx,
                                                    kind: AnnotationKind::Underline,
                                                    rect: nr,
                                                    color: [37, 99, 235, 255],
                                                    text: String::new(),
                                                    points: Vec::new(),
                                                });
                                                tab.doc.dirty = true;
                                            }
                                            ActiveTool::StrikeOut => {
                                                tab.doc.annotations.push(Annotation {
                                                    id,
                                                    page_index: p_idx,
                                                    kind: AnnotationKind::StrikeOut,
                                                    rect: nr,
                                                    color: [220, 38, 38, 255],
                                                    text: String::new(),
                                                    points: Vec::new(),
                                                });
                                                tab.doc.dirty = true;
                                            }
                                            ActiveTool::TextNote => {
                                                self.pending_note = Some((p_idx, nr, String::new()));
                                            }
                                            ActiveTool::Freehand | ActiveTool::VisualSignature => {
                                                let pts = std::mem::take(&mut self.freehand_points);
                                                tab.doc.annotations.push(Annotation {
                                                    id,
                                                    page_index: p_idx,
                                                    kind: if self.active_tool == ActiveTool::VisualSignature {
                                                        AnnotationKind::VisualSignature
                                                    } else {
                                                        AnnotationKind::Freehand
                                                    },
                                                    rect: nr,
                                                    color: [24, 48, 120, 255],
                                                    text: String::new(),
                                                    points: pts,
                                                });
                                                tab.doc.dirty = true;
                                            }
                                            ActiveTool::Hand => {}
                                        }
                                    }
                                }
                            }

                            // Live drag preview
                            if let (Some((sp, sn)), Some(en)) = (self.drag_start_norm, self.drag_curr_norm) {
                                if sp == p_idx {
                                    let preview = Rect::from_two_pos(
                                        Pos2::new(
                                            rect.left() + sn.x * rect.width(),
                                            rect.top() + sn.y * rect.height(),
                                        ),
                                        Pos2::new(
                                            rect.left() + en.x * rect.width(),
                                            rect.top() + en.y * rect.height(),
                                        ),
                                    );
                                    ui.painter().rect_stroke(
                                        preview,
                                        CornerRadius::same(2),
                                        Stroke::new(1.5, pal.accent),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                            }
                        }

                        ui.add_space(16.0);
                    }
                });
            });
    }
}

impl RustReaderApp {
    pub fn render_ui(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        for p in dropped {
            if p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("pdf"))
                .unwrap_or(false)
            {
                self.open_pdf_path(&p);
            }
        }

        let pal = build_palette(self.config.accent_theme, self.config.dark_mode);
        apply_theme(ctx, pal);
        self.handle_shortcuts(ctx);

        // Top menu & toolbar
        egui::TopBottomPanel::top("rustreader_top_panel")
            .frame(
                egui::Frame::new()
                    .fill(pal.header_bg)
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::symmetric(10, 6)),
            )
            .show(ctx, |ui| {
                self.render_top_menu_bar(ui, pal);
                if !self.tabs.is_empty() {
                    ui.separator();
                    self.render_tabs_and_toolbar(ui, pal);
                }
            });

        // Search bar when active
        if self.search_open && !self.tabs.is_empty() {
            egui::TopBottomPanel::top("rustreader_search_bar")
                .frame(
                    egui::Frame::new()
                        .fill(pal.card_bg)
                        .stroke(Stroke::new(1.0, pal.border))
                        .inner_margin(egui::Margin::symmetric(10, 5)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Buscar:");
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.search_query)
                                .hint_text("Digite o termo...")
                                .desired_width(240.0),
                        );
                        if resp.changed() || ui.button("Localizar").clicked() {
                            if let Some(tab) = self.tabs.get(self.active_tab) {
                                self.search_hits = tab.doc.search_text(&self.search_query);
                            }
                        }
                        if !self.search_hits.is_empty() {
                            ui.label(format!("{} página(s) encontrada(s):", self.search_hits.len()));
                            for hit in self.search_hits.iter().take(5) {
                                if ui
                                    .button(format!("Pág. {}", hit.page_index + 1))
                                    .on_hover_text(&hit.snippet)
                                    .clicked()
                                {
                                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                                        tab.current_page = hit.page_index;
                                        tab.scroll_to_page = Some(hit.page_index);
                                    }
                                }
                            }
                        }
                        if ui.button("Fechar").clicked() {
                            self.search_open = false;
                        }
                    });
                });
        }

        // Bottom status bar
        egui::TopBottomPanel::bottom("rustreader_status_bar")
            .frame(
                egui::Frame::new()
                    .fill(pal.header_bg)
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let msg = self.status_toast.as_deref().unwrap_or("Pronto");
                    ui.label(RichText::new(msg).size(11.5).color(pal.text_secondary));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let upd_label = match self.updater.current_status() {
                            UpdateStatus::Checking => "Verificando atualização...".to_string(),
                            UpdateStatus::Downloading(v) => format!("Baixando v{}...", v),
                            UpdateStatus::Applied(m) => m,
                            _ => format!("RustReader v{}", CURRENT_VERSION),
                        };
                        ui.label(RichText::new(upd_label).size(11.0).color(pal.text_muted));
                    });
                });
            });

        // Sidebar
        self.render_sidebar(ctx, pal);

        // Central reading area
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.canvas_bg))
            .show(ctx, |ui| {
                if self.tabs.is_empty() {
                    self.render_welcome_screen(ctx, ui, pal);
                } else {
                    self.render_pdf_viewport(ctx, ui, pal);
                }
            });

        // Floating Text Note input modal
        if let Some((p_idx, nr, mut text)) = self.pending_note.take() {
            let mut keep_open = true;
            let mut confirm = false;
            egui::Window::new("Inserir Caixa de Texto / Comentário")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut text)
                            .hint_text("Digite sua anotação...")
                            .desired_rows(3)
                            .desired_width(300.0),
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Adicionar").clicked() {
                            confirm = true;
                            keep_open = false;
                        }
                        if ui.button("Cancelar").clicked() {
                            keep_open = false;
                        }
                    });
                });
            if confirm && !text.trim().is_empty() {
                if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                    let id = tab.doc.next_annot_id;
                    tab.doc.next_annot_id += 1;
                    tab.doc.annotations.push(Annotation {
                        id,
                        page_index: p_idx,
                        kind: AnnotationKind::TextNote,
                        rect: nr,
                        color: [254, 249, 195, 235],
                        text,
                        points: Vec::new(),
                    });
                    tab.doc.dirty = true;
                }
            } else if keep_open {
                self.pending_note = Some((p_idx, nr, text));
            }
        }

        // Settings modal
        render_settings_dialog(
            ctx,
            pal,
            &mut self.config,
            &mut self.settings_dlg,
            &self.updater,
        );

        // Digital signature modal
        let mut signed_path_out = None;
        {
            let active_tab_ref = self.tabs.get(self.active_tab);
            let bytes_opt = active_tab_ref.map(|t| t.doc.raw_bytes.as_slice());
            let lopdf_opt = active_tab_ref.map(|t| &t.doc.lopdf_doc);
            let curr_page = active_tab_ref.map(|t| t.current_page).unwrap_or(0);
            let def_path = active_tab_ref.and_then(|t| t.doc.path.as_ref());
            render_sign_dialog(
                ctx,
                pal,
                &mut self.sign_dlg,
                bytes_opt,
                lopdf_opt,
                curr_page,
                def_path,
                &mut signed_path_out,
            );
        }
        if let Some(p) = signed_path_out {
            self.open_pdf_path(&p);
        }

        // Print modal
        {
            let active_tab_ref = self.tabs.get(self.active_tab);
            let path_opt = active_tab_ref.and_then(|t| t.doc.path.clone());
            let bytes_opt = active_tab_ref.map(|t| t.doc.raw_bytes.as_slice());
            render_print_dialog(ctx, pal, &mut self.print_dlg, path_opt, bytes_opt);
        }
    }
}

impl eframe::App for RustReaderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render_ui(ctx);
    }
}
