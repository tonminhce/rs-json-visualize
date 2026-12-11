use eframe::egui::{
    self, epaint::Shadow, style::ScrollStyle, Color32, CornerRadius, FontData, FontFamily, FontId,
    Stroke, TextStyle,
};
use std::sync::Arc;

pub const GEIST_REGULAR_BYTES: &[u8] = include_bytes!("../assets/fonts/Geist-Regular.ttf");
pub const GEIST_MEDIUM_BYTES: &[u8] = include_bytes!("../assets/fonts/Geist-Medium.ttf");
pub const MONO_FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/GeistMono-Regular.ttf");

pub struct Tokens;

impl Tokens {
    // Spacing scale (logical points)
    pub const SPACE_XS: f32 = 4.0;
    pub const SPACE_SM: f32 = 8.0;
    pub const SPACE_MD: f32 = 12.0;
    pub const SPACE_LG: f32 = 16.0;
    pub const SPACE_XL: f32 = 20.0;
    pub const SPACE_XXL: f32 = 24.0;
    pub const SPACE_XXXL: f32 = 32.0;

    // Corner radii
    pub const RADIUS_SM: u8 = 4;
    pub const RADIUS_MD: u8 = 6;
    pub const RADIUS_NODE: u8 = 6;
    pub const RADIUS_DIALOG: u8 = 10;

    // Component heights
    pub const H_TOOLBAR: f32 = 42.0;
    pub const H_STATUSBAR: f32 = 26.0;
    pub const H_PANEL_HEADER: f32 = 34.0;
    pub const H_CONTROL_SM: f32 = 26.0;
    pub const H_CONTROL: f32 = 30.0;

    // Icon sizing
    pub const ICON_XS: f32 = 14.0;
    pub const ICON_SM: f32 = 16.0;
    pub const ICON_MD: f32 = 18.0;
    pub const ICON_LG: f32 = 20.0;

    // Typography hierarchy
    pub const FONT_META: f32 = 11.0;
    pub const FONT_SM: f32 = 12.0;
    pub const FONT_BODY: f32 = 13.0;
    pub const FONT_TITLE: f32 = 14.0;
    pub const FONT_DIALOG: f32 = 15.0;
    pub const FONT_WELCOME: f32 = 28.0;

    // Motion durations (seconds)
    pub const DUR_HOVER: f32 = 0.10;
    pub const DUR_PRESS: f32 = 0.08;
    pub const DUR_SELECT: f32 = 0.14;
    pub const DUR_TOOLTIP: f32 = 0.12;
    pub const DUR_MODAL: f32 = 0.16;
    pub const DUR_INSPECTOR: f32 = 0.20;
    pub const DUR_PALETTE: f32 = 0.18;
    pub const DUR_COPY: f32 = 0.16;
    pub const DUR_INTRO: f32 = 1.35;
}

#[inline]
pub fn medium_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from("medium")))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    fonts.font_data.insert(
        "geist-regular".to_owned(),
        Arc::new(FontData::from_static(GEIST_REGULAR_BYTES)),
    );
    fonts.font_data.insert(
        "geist-medium".to_owned(),
        Arc::new(FontData::from_static(GEIST_MEDIUM_BYTES)),
    );
    fonts.font_data.insert(
        "geist-mono".to_owned(),
        Arc::new(FontData::from_static(MONO_FONT_BYTES)),
    );

    let prop_fallbacks = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut regular_list = vec!["geist-regular".to_owned(), "geist-mono".to_owned()];
    regular_list.extend(prop_fallbacks.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Proportional, regular_list);

    let mut medium_list = vec!["geist-medium".to_owned(), "geist-regular".to_owned()];
    medium_list.extend(prop_fallbacks);
    fonts
        .families
        .insert(FontFamily::Name(Arc::from("medium")), medium_list);

    let mono_list = fonts.families.entry(FontFamily::Monospace).or_default();
    mono_list.insert(0, "geist-mono".to_owned());

    ctx.set_fonts(fonts);
}

#[derive(Clone, Debug)]
pub struct ThemePalette {
    pub dark: bool,

    // Surface elevation ladder
    pub canvas: Color32,
    pub surface: Color32,
    pub surface_elevated: Color32,
    pub surface_hover: Color32,
    pub surface_active: Color32,

    // Borders
    pub border_subtle: Color32,
    pub border_default: Color32,
    pub border_strong: Color32,

    // Typography hierarchy
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,

    // Brand & semantic feedback
    pub accent: Color32,
    pub accent_subtle: Color32,
    pub accent_border: Color32,
    pub accent_fg: Color32,
    pub success: Color32,
    pub success_subtle: Color32,
    pub warning: Color32,
    pub error: Color32,
    pub error_subtle: Color32,

    // Syntax palette (restrained contrast)
    pub syn_key: Color32,
    pub syn_string: Color32,
    pub syn_number: Color32,
    pub syn_bool: Color32,
    pub syn_null: Color32,
    pub syn_punct: Color32,
    pub syn_comment: Color32,

    // Graph canvas & structural tokens
    pub grid_minor: Color32,
    pub grid_major: Color32,
    pub node_bg: Color32,
    pub node_header_bg: Color32,
    pub node_border: Color32,
    pub node_border_hover: Color32,
    pub node_border_selected: Color32,
    pub node_divider: Color32,
    pub edge_default: Color32,
    pub edge_emphasis: Color32,
    pub edge_hover: Color32,
    pub backdrop: Color32,

    // Search highlights
    pub search_match_bg: Color32,
    pub search_match_bar: Color32,
    pub search_active_bg: Color32,
    pub search_active_bar: Color32,
}

impl ThemePalette {
    /// Precision Graphite — dark semantic workspace theme.
    pub fn dark() -> Self {
        Self {
            dark: true,
            canvas: Color32::from_rgb(0x11, 0x12, 0x14),
            surface: Color32::from_rgb(0x19, 0x1A, 0x1D),
            surface_elevated: Color32::from_rgb(0x25, 0x28, 0x2D),
            surface_hover: Color32::from_rgb(0x29, 0x2C, 0x31),
            surface_active: Color32::from_rgb(0x28, 0x2D, 0x3A),

            border_subtle: Color32::from_rgb(0x2B, 0x2D, 0x32),
            border_default: Color32::from_rgb(0x34, 0x37, 0x3D),
            border_strong: Color32::from_rgb(0x41, 0x45, 0x4E),

            text_primary: Color32::from_rgb(0xE7, 0xE9, 0xED),
            text_secondary: Color32::from_rgb(0xB8, 0xBC, 0xC5),
            text_muted: Color32::from_rgb(0x90, 0x94, 0x9F),

            accent: Color32::from_rgb(0xAA, 0xBA, 0xF1),
            accent_subtle: Color32::from_rgba_unmultiplied(0xAA, 0xBA, 0xF1, 34),
            accent_border: Color32::from_rgba_unmultiplied(0xAA, 0xBA, 0xF1, 140),
            accent_fg: Color32::from_rgb(0x11, 0x12, 0x14),
            success: Color32::from_rgb(0x86, 0xB9, 0x9A),
            success_subtle: Color32::from_rgba_unmultiplied(0x86, 0xB9, 0x9A, 28),
            warning: Color32::from_rgb(0xD3, 0xB2, 0x85),
            error: Color32::from_rgb(0xDF, 0x85, 0x85),
            error_subtle: Color32::from_rgba_unmultiplied(0xDF, 0x85, 0x85, 28),

            syn_key: Color32::from_rgb(0xB4, 0xC2, 0xEE),
            syn_string: Color32::from_rgb(0xA8, 0xC6, 0xA4),
            syn_number: Color32::from_rgb(0xD3, 0xB2, 0x85),
            syn_bool: Color32::from_rgb(0xC2, 0xA5, 0xD7),
            syn_null: Color32::from_rgb(0x85, 0x8B, 0x96),
            syn_punct: Color32::from_rgb(0x6E, 0x73, 0x80),
            syn_comment: Color32::from_rgb(0x73, 0x85, 0x7A),

            grid_minor: Color32::from_rgb(0x15, 0x16, 0x19),
            grid_major: Color32::from_rgb(0x1A, 0x1C, 0x20),
            node_bg: Color32::from_rgb(0x19, 0x1A, 0x1D),
            node_header_bg: Color32::from_rgb(0x20, 0x22, 0x26),
            node_border: Color32::from_rgb(0x34, 0x37, 0x3D),
            node_border_hover: Color32::from_rgb(0x41, 0x45, 0x4E),
            node_border_selected: Color32::from_rgb(0xAA, 0xBA, 0xF1),
            node_divider: Color32::from_rgb(0x26, 0x28, 0x2D),
            edge_default: Color32::from_rgb(0x39, 0x3D, 0x46),
            edge_emphasis: Color32::from_rgb(0x86, 0x96, 0xC7),
            edge_hover: Color32::from_rgb(0xAA, 0xBA, 0xF1),
            backdrop: Color32::from_rgba_unmultiplied(8, 9, 11, 150),

            search_match_bg: Color32::from_rgba_unmultiplied(0xD3, 0xB2, 0x85, 34),
            search_match_bar: Color32::from_rgb(0xD3, 0xB2, 0x85),
            search_active_bg: Color32::from_rgba_unmultiplied(0xAA, 0xBA, 0xF1, 48),
            search_active_bar: Color32::from_rgb(0xAA, 0xBA, 0xF1),
        }
    }

    /// Precision Alabaster — independently tuned light workspace theme.
    pub fn light() -> Self {
        Self {
            dark: false,
            canvas: Color32::from_rgb(0xF5, 0xF6, 0xF8),
            surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            surface_elevated: Color32::from_rgb(0xF8, 0xF9, 0xFB),
            surface_hover: Color32::from_rgb(0xEE, 0xF0, 0xF4),
            surface_active: Color32::from_rgb(0xE5, 0xEA, 0xF7),

            border_subtle: Color32::from_rgb(0xE6, 0xE8, 0xEC),
            border_default: Color32::from_rgb(0xD5, 0xD9, 0xE1),
            border_strong: Color32::from_rgb(0xB8, 0xBF, 0xC9),

            text_primary: Color32::from_rgb(0x14, 0x17, 0x1F),
            text_secondary: Color32::from_rgb(0x4B, 0x52, 0x62),
            text_muted: Color32::from_rgb(0x73, 0x7B, 0x8C),

            accent: Color32::from_rgb(0x43, 0x5C, 0xC8),
            accent_subtle: Color32::from_rgba_unmultiplied(0x43, 0x5C, 0xC8, 28),
            accent_border: Color32::from_rgba_unmultiplied(0x43, 0x5C, 0xC8, 130),
            accent_fg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            success: Color32::from_rgb(0x2C, 0x7A, 0x52),
            success_subtle: Color32::from_rgba_unmultiplied(0x2C, 0x7A, 0x52, 22),
            warning: Color32::from_rgb(0x9A, 0x6B, 0x26),
            error: Color32::from_rgb(0xB9, 0x3F, 0x44),
            error_subtle: Color32::from_rgba_unmultiplied(0xB9, 0x3F, 0x44, 22),

            syn_key: Color32::from_rgb(0x35, 0x4C, 0x9E),
            syn_string: Color32::from_rgb(0x2B, 0x6E, 0x49),
            syn_number: Color32::from_rgb(0x94, 0x5B, 0x1A),
            syn_bool: Color32::from_rgb(0x74, 0x47, 0x9C),
            syn_null: Color32::from_rgb(0x7C, 0x84, 0x94),
            syn_punct: Color32::from_rgb(0x88, 0x90, 0xA0),
            syn_comment: Color32::from_rgb(0x6B, 0x7A, 0x72),

            grid_minor: Color32::from_rgb(0xEE, 0xF0, 0xF3),
            grid_major: Color32::from_rgb(0xE6, 0xE8, 0xEC),
            node_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            node_header_bg: Color32::from_rgb(0xF8, 0xF9, 0xFB),
            node_border: Color32::from_rgb(0xD5, 0xD9, 0xE1),
            node_border_hover: Color32::from_rgb(0x9D, 0xA5, 0xB4),
            node_border_selected: Color32::from_rgb(0x43, 0x5C, 0xC8),
            node_divider: Color32::from_rgb(0xEC, 0xEE, 0xF2),
            edge_default: Color32::from_rgb(0xC8, 0xCD, 0xD6),
            edge_emphasis: Color32::from_rgb(0x6B, 0x80, 0xD4),
            edge_hover: Color32::from_rgb(0x43, 0x5C, 0xC8),
            backdrop: Color32::from_rgba_unmultiplied(15, 23, 42, 96),

            search_match_bg: Color32::from_rgba_unmultiplied(0x9A, 0x6B, 0x26, 26),
            search_match_bar: Color32::from_rgb(0x9A, 0x6B, 0x26),
            search_active_bg: Color32::from_rgba_unmultiplied(0x43, 0x5C, 0xC8, 34),
            search_active_bar: Color32::from_rgb(0x43, 0x5C, 0xC8),
        }
    }

    pub fn from_dark(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

pub fn apply_egui_visuals(ctx: &egui::Context, dark: bool, palette: &ThemePalette) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    // Precision Graphite text scale
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(Tokens::FONT_META, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Body,
        FontId::new(Tokens::FONT_BODY, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(Tokens::FONT_SM, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(Tokens::FONT_BODY, FontFamily::Monospace),
    );
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(Tokens::FONT_DIALOG, FontFamily::Name(Arc::from("medium"))),
    );

    visuals.window_corner_radius = CornerRadius::same(Tokens::RADIUS_DIALOG);
    visuals.menu_corner_radius = CornerRadius::same(Tokens::RADIUS_MD);
    visuals.window_fill = palette.surface;
    visuals.window_stroke = Stroke::new(1.0_f32, palette.border_default);
    visuals.panel_fill = palette.surface;
    visuals.faint_bg_color = palette.canvas;
    visuals.extreme_bg_color = palette.surface;
    visuals.override_text_color = Some(palette.text_primary);
    visuals.hyperlink_color = palette.accent;
    visuals.warn_fg_color = palette.warning;
    visuals.error_fg_color = palette.error;

    // Restrained crisp shadows (never blurry fog)
    visuals.window_shadow = Shadow {
        offset: [0, 6],
        blur: 14,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if dark { 72 } else { 24 }),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 10,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if dark { 64 } else { 20 }),
    };

    let radius = CornerRadius::same(Tokens::RADIUS_MD);
    visuals.widgets.noninteractive.corner_radius = radius;
    visuals.widgets.noninteractive.bg_fill = palette.surface;
    visuals.widgets.noninteractive.weak_bg_fill = palette.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text_secondary);

    visuals.widgets.inactive.corner_radius = radius;
    visuals.widgets.inactive.bg_fill = palette.surface_elevated;
    visuals.widgets.inactive.weak_bg_fill = palette.surface_elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.border_default);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.text_secondary);

    visuals.widgets.hovered.corner_radius = radius;
    visuals.widgets.hovered.bg_fill = palette.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = palette.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, palette.text_primary);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.corner_radius = radius;
    visuals.widgets.active.bg_fill = palette.surface_active;
    visuals.widgets.active.weak_bg_fill = palette.surface_active;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, palette.accent_border);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, palette.text_primary);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.corner_radius = radius;
    visuals.widgets.open.bg_fill = palette.surface_active;
    visuals.widgets.open.weak_bg_fill = palette.surface_active;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, palette.accent_border);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, palette.text_primary);

    visuals.selection.bg_fill = palette.accent_subtle;
    visuals.selection.stroke = Stroke::new(1.0_f32, palette.accent_border);

    style.spacing.item_spacing = egui::vec2(Tokens::SPACE_SM, Tokens::SPACE_SM);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.scroll = ScrollStyle {
        floating: true,
        bar_width: 6.0,
        handle_min_length: 20.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 2.0,
        ..ScrollStyle::solid()
    };

    style.visuals = visuals;
    ctx.set_style(style);
}
