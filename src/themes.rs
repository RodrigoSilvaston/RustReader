//! Sistema de temas inspirado no Silvas VPN, adaptado para leitura confortável de PDFs.
//! Mantém o fundo de leitura neutro e minimalista, aplicando cores sutis apenas
//! em detalhes, seleções, bordas e destaques.

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke};

const NOTO_SANS_TTF: &[u8] = include_bytes!("../assets/fonts/NotoSans-Regular.ttf");

/// Instala a fonte Noto Sans embarcada para garantir tipografia idêntica em
/// Windows (10/11/Server/LTSC) e Linux (Wayland/X11, GNOME/KDE/MATE/COSMIC).
pub fn install_fonts(ctx: &egui::Context) {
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
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccentTheme {
    #[default]
    Blue,
    Red,
    Green,
    Yellow,
    Mono,
    Gray,
}

impl AccentTheme {
    pub const ALL: [Self; 6] = [
        Self::Blue,
        Self::Red,
        Self::Green,
        Self::Yellow,
        Self::Mono,
        Self::Gray,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Blue => "Azul",
            Self::Red => "Vermelho",
            Self::Green => "Verde",
            Self::Yellow => "Amarelo",
            Self::Mono => "Preto e Branco",
            Self::Gray => "Cinza",
        }
    }

    pub fn swatch_color(self, dark_mode: bool) -> Color32 {
        match (self, dark_mode) {
            (Self::Red, true) => Color32::from_rgb(239, 35, 60),
            (Self::Red, false) => Color32::from_rgb(220, 38, 38),
            (Self::Blue, true) => Color32::from_rgb(56, 152, 255),
            (Self::Blue, false) => Color32::from_rgb(37, 99, 235),
            (Self::Green, true) => Color32::from_rgb(16, 185, 129),
            (Self::Green, false) => Color32::from_rgb(5, 150, 105),
            (Self::Yellow, true) => Color32::from_rgb(234, 179, 8),
            (Self::Yellow, false) => Color32::from_rgb(202, 138, 4),
            (Self::Mono, true) => Color32::from_rgb(245, 245, 245),
            (Self::Mono, false) => Color32::from_rgb(18, 18, 20),
            (Self::Gray, true) => Color32::from_rgb(148, 163, 184),
            (Self::Gray, false) => Color32::from_rgb(75, 85, 99),
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub app_bg: Color32,
    pub canvas_bg: Color32,
    pub header_bg: Color32,
    pub sidebar_bg: Color32,
    pub card_bg: Color32,
    pub card_elevated: Color32,
    pub border: Color32,
    pub divider: Color32,

    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_subtle: Color32,
    pub accent_border: Color32,
    pub accent_fg: Color32,
    pub accent_text: Color32,

    pub btn_bg: Color32,
    pub btn_hover: Color32,
    pub btn_fg: Color32,

    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub input_bg: Color32,

    pub status_ok: Color32,
    pub status_warn: Color32,
    pub status_err: Color32,
}

pub fn build_palette(accent: AccentTheme, dark: bool) -> Palette {
    let (accent_c, accent_hover, accent_subtle, accent_border, accent_fg, accent_text) =
        match (accent, dark) {
            (AccentTheme::Blue, false) => (
                Color32::from_rgb(37, 99, 235),
                Color32::from_rgb(29, 78, 216),
                Color32::from_rgb(235, 243, 255),
                Color32::from_rgb(164, 198, 248),
                Color32::WHITE,
                Color32::from_rgb(29, 86, 214),
            ),
            (AccentTheme::Blue, true) => (
                Color32::from_rgb(56, 138, 245),
                Color32::from_rgb(80, 156, 255),
                Color32::from_rgb(24, 44, 78),
                Color32::from_rgb(56, 114, 196),
                Color32::WHITE,
                Color32::from_rgb(112, 184, 255),
            ),
            (AccentTheme::Red, false) => (
                Color32::from_rgb(220, 38, 38),
                Color32::from_rgb(185, 28, 28),
                Color32::from_rgb(254, 238, 239),
                Color32::from_rgb(244, 174, 178),
                Color32::WHITE,
                Color32::from_rgb(198, 26, 36),
            ),
            (AccentTheme::Red, true) => (
                Color32::from_rgb(230, 52, 70),
                Color32::from_rgb(245, 72, 88),
                Color32::from_rgb(58, 22, 28),
                Color32::from_rgb(144, 42, 56),
                Color32::WHITE,
                Color32::from_rgb(255, 108, 122),
            ),
            (AccentTheme::Green, false) => (
                Color32::from_rgb(5, 150, 105),
                Color32::from_rgb(4, 120, 87),
                Color32::from_rgb(232, 248, 241),
                Color32::from_rgb(142, 214, 186),
                Color32::WHITE,
                Color32::from_rgb(4, 128, 90),
            ),
            (AccentTheme::Green, true) => (
                Color32::from_rgb(16, 185, 129),
                Color32::from_rgb(32, 205, 145),
                Color32::from_rgb(16, 52, 40),
                Color32::from_rgb(32, 128, 94),
                Color32::WHITE,
                Color32::from_rgb(64, 224, 166),
            ),
            (AccentTheme::Yellow, false) => (
                Color32::from_rgb(202, 138, 4),
                Color32::from_rgb(161, 98, 7),
                Color32::from_rgb(254, 247, 222),
                Color32::from_rgb(234, 198, 102),
                Color32::WHITE,
                Color32::from_rgb(161, 98, 7),
            ),
            (AccentTheme::Yellow, true) => (
                Color32::from_rgb(234, 179, 8),
                Color32::from_rgb(250, 204, 21),
                Color32::from_rgb(56, 46, 18),
                Color32::from_rgb(148, 116, 24),
                Color32::from_rgb(18, 16, 10),
                Color32::from_rgb(250, 208, 54),
            ),
            (AccentTheme::Mono, false) => (
                Color32::from_rgb(24, 24, 28),
                Color32::from_rgb(48, 48, 54),
                Color32::from_rgb(236, 236, 240),
                Color32::from_rgb(160, 160, 168),
                Color32::WHITE,
                Color32::from_rgb(24, 24, 28),
            ),
            (AccentTheme::Mono, true) => (
                Color32::from_rgb(240, 240, 244),
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(42, 42, 48),
                Color32::from_rgb(120, 120, 128),
                Color32::from_rgb(12, 12, 14),
                Color32::from_rgb(245, 245, 248),
            ),
            (AccentTheme::Gray, false) => (
                Color32::from_rgb(75, 85, 99),
                Color32::from_rgb(55, 65, 81),
                Color32::from_rgb(232, 236, 242),
                Color32::from_rgb(160, 170, 184),
                Color32::WHITE,
                Color32::from_rgb(55, 65, 81),
            ),
            (AccentTheme::Gray, true) => (
                Color32::from_rgb(148, 163, 184),
                Color32::from_rgb(176, 190, 210),
                Color32::from_rgb(46, 53, 64),
                Color32::from_rgb(106, 118, 136),
                Color32::from_rgb(15, 18, 24),
                Color32::from_rgb(203, 213, 225),
            ),
        };

    if dark {
        Palette {
            is_dark: true,
            app_bg: Color32::from_rgb(24, 25, 28),
            canvas_bg: Color32::from_rgb(32, 34, 38),
            header_bg: Color32::from_rgb(28, 30, 34),
            sidebar_bg: Color32::from_rgb(26, 27, 31),
            card_bg: Color32::from_rgb(34, 36, 41),
            card_elevated: Color32::from_rgb(42, 45, 51),
            border: Color32::from_rgb(54, 57, 64),
            divider: Color32::from_rgb(46, 49, 56),
            accent: accent_c,
            accent_hover,
            accent_subtle,
            accent_border,
            accent_fg,
            accent_text,
            btn_bg: Color32::from_rgb(40, 43, 49),
            btn_hover: Color32::from_rgb(52, 56, 64),
            btn_fg: Color32::from_rgb(238, 240, 244),
            text_primary: Color32::from_rgb(240, 242, 246),
            text_secondary: Color32::from_rgb(168, 174, 186),
            text_muted: Color32::from_rgb(116, 122, 134),
            input_bg: Color32::from_rgb(22, 23, 26),
            status_ok: Color32::from_rgb(34, 211, 126),
            status_warn: Color32::from_rgb(245, 178, 42),
            status_err: Color32::from_rgb(248, 81, 88),
        }
    } else {
        // Tema Claro: fundo neutro e confortável para leitura prolongada
        Palette {
            is_dark: false,
            app_bg: Color32::from_rgb(244, 245, 247),
            canvas_bg: Color32::from_rgb(234, 236, 240),
            header_bg: Color32::from_rgb(252, 252, 253),
            sidebar_bg: Color32::from_rgb(248, 249, 251),
            card_bg: Color32::from_rgb(255, 255, 255),
            card_elevated: Color32::from_rgb(246, 248, 250),
            border: Color32::from_rgb(222, 226, 232),
            divider: Color32::from_rgb(234, 237, 242),
            accent: accent_c,
            accent_hover,
            accent_subtle,
            accent_border,
            accent_fg,
            accent_text,
            btn_bg: Color32::from_rgb(243, 245, 248),
            btn_hover: Color32::from_rgb(232, 236, 242),
            btn_fg: Color32::from_rgb(28, 32, 38),
            text_primary: Color32::from_rgb(24, 28, 34),
            text_secondary: Color32::from_rgb(92, 98, 110),
            text_muted: Color32::from_rgb(138, 145, 158),
            input_bg: Color32::from_rgb(250, 251, 253),
            status_ok: Color32::from_rgb(16, 163, 98),
            status_warn: Color32::from_rgb(217, 119, 6),
            status_err: Color32::from_rgb(220, 38, 38),
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, pal: Palette) {
    let mut visuals = if pal.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.window_fill = pal.card_bg;
    visuals.panel_fill = pal.app_bg;
    visuals.extreme_bg_color = pal.input_bg;
    visuals.faint_bg_color = pal.card_elevated;
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.window_stroke = Stroke::new(1.0_f32, pal.border);

    visuals.widgets.noninteractive.bg_fill = pal.card_bg;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border);

    visuals.widgets.inactive.bg_fill = pal.btn_bg;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.btn_fg);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = pal.btn_hover;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.accent_border);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = pal.accent_subtle;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.accent_text);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = pal.accent_subtle;
    visuals.selection.stroke = Stroke::new(1.0_f32, pal.accent);

    ctx.set_visuals(visuals);
}
