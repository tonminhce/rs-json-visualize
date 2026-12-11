#[path = "theme_tokens.rs"]
mod theme_tokens;

use eframe::egui::{
    self, epaint::Shadow, style::ScrollStyle, Color32, CornerRadius, FontData, FontFamily, FontId,
    Stroke, TextStyle,
};
use std::sync::Arc;

pub use theme_tokens::Tokens;

pub const GEIST_REGULAR_BYTES: &[u8] = include_bytes!("../assets/fonts/Geist-Regular.ttf");
pub const GEIST_MEDIUM_BYTES: &[u8] = include_bytes!("../assets/fonts/Geist-Medium.ttf");
pub const MONO_FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/GeistMono-Regular.ttf");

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
    /// Precision Graphite — dark semantic workspace theme (sourced from `tokens/design-tokens.json`).
    pub fn dark() -> Self {
        theme_tokens::palette_dark()
    }

    /// Precision Alabaster — independently tuned light workspace theme (sourced from `tokens/design-tokens.json`).
    pub fn light() -> Self {
        theme_tokens::palette_light()
    }

    pub fn from_dark(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

pub fn apply_egui_visuals(
    ctx: &egui::Context,
    dark: bool,
    palette: &ThemePalette,
    ui_font_size: f32,
    code_font_size: f32,
) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    let ui_sz = ui_font_size.clamp(11.0, 16.0);
    let code_sz = code_font_size.clamp(11.0, 18.0);
    let scale = ui_sz / Tokens::FONT_BODY;

    // Precision Graphite text scale (respecting configurable base UI & code sizes)
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(
            (Tokens::FONT_META * scale).round().clamp(10.0, 14.0),
            FontFamily::Proportional,
        ),
    );
    style.text_styles.insert(
        TextStyle::Body,
        FontId::new(ui_sz, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(
            (Tokens::FONT_SM * scale).round().clamp(11.0, 15.0),
            FontFamily::Proportional,
        ),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(code_sz, FontFamily::Monospace),
    );
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(
            (Tokens::FONT_DIALOG * scale).round().clamp(13.0, 19.0),
            FontFamily::Name(Arc::from("medium")),
        ),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn srgb_channel(v: u8) -> f64 {
        let c = v as f64 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    fn luminance(c: Color32) -> f64 {
        0.2126 * srgb_channel(c.r()) + 0.7152 * srgb_channel(c.g()) + 0.0722 * srgb_channel(c.b())
    }

    fn contrast_ratio(a: Color32, b: Color32) -> f64 {
        let l1 = luminance(a);
        let l2 = luminance(b);
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn dark_and_light_palettes_meet_wcag_contrast_targets() {
        for palette in [ThemePalette::dark(), ThemePalette::light()] {
            assert!(
                contrast_ratio(palette.text_primary, palette.canvas) >= 4.5,
                "text_primary on canvas"
            );
            assert!(
                contrast_ratio(palette.text_primary, palette.surface) >= 4.5,
                "text_primary on surface"
            );
            assert!(
                contrast_ratio(palette.text_primary, palette.surface_elevated) >= 4.5,
                "text_primary on surface_elevated"
            );
            assert!(
                contrast_ratio(palette.accent_fg, palette.accent) >= 4.5,
                "accent_fg on accent"
            );
            assert!(
                contrast_ratio(palette.text_secondary, palette.surface) >= 3.0,
                "text_secondary on surface"
            );
            assert!(
                contrast_ratio(palette.text_secondary, palette.canvas) >= 3.0,
                "text_secondary on canvas"
            );
            assert!(
                contrast_ratio(palette.error, palette.surface) >= 3.0,
                "error on surface"
            );
            assert!(
                contrast_ratio(palette.success, palette.surface) >= 3.0,
                "success on surface"
            );
        }
    }
}
