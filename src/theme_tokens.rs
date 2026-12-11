// GENERATED FROM tokens/design-tokens.json — DO NOT EDIT MANUALLY.
// Run `node scripts/sync-tokens.mjs` after updating tokens/design-tokens.json.

use super::ThemePalette;
use eframe::egui::Color32;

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
    pub const DUR_PRESS: f32 = 0.075;
    pub const DUR_HOVER: f32 = 0.1;
    pub const DUR_SELECT: f32 = 0.15;
    pub const DUR_TOOLTIP: f32 = 0.14;
    pub const DUR_MODAL: f32 = 0.16;
    pub const DUR_INSPECTOR: f32 = 0.2;
    pub const DUR_PALETTE: f32 = 0.18;
    pub const DUR_CAMERA: f32 = 0.26;
    pub const DUR_COPY: f32 = 0.16;
    pub const DUR_INTRO: f32 = 0.85;
}

pub(crate) fn palette_dark() -> ThemePalette {
    ThemePalette {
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
        accent_subtle: Color32::from_rgba_unmultiplied(170, 186, 241, 34),
        accent_border: Color32::from_rgba_unmultiplied(170, 186, 241, 140),
        accent_fg: Color32::from_rgb(0x11, 0x12, 0x14),
        success: Color32::from_rgb(0x86, 0xB9, 0x9A),
        success_subtle: Color32::from_rgba_unmultiplied(134, 185, 154, 28),
        warning: Color32::from_rgb(0xD3, 0xB2, 0x85),
        error: Color32::from_rgb(0xDF, 0x85, 0x85),
        error_subtle: Color32::from_rgba_unmultiplied(223, 133, 133, 28),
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
        search_match_bg: Color32::from_rgba_unmultiplied(211, 178, 133, 34),
        search_match_bar: Color32::from_rgb(0xD3, 0xB2, 0x85),
        search_active_bg: Color32::from_rgba_unmultiplied(170, 186, 241, 48),
        search_active_bar: Color32::from_rgb(0xAA, 0xBA, 0xF1),
    }
}

pub(crate) fn palette_light() -> ThemePalette {
    ThemePalette {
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
        accent_subtle: Color32::from_rgba_unmultiplied(67, 92, 200, 28),
        accent_border: Color32::from_rgba_unmultiplied(67, 92, 200, 130),
        accent_fg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        success: Color32::from_rgb(0x2C, 0x7A, 0x52),
        success_subtle: Color32::from_rgba_unmultiplied(44, 122, 82, 22),
        warning: Color32::from_rgb(0x9A, 0x6B, 0x26),
        error: Color32::from_rgb(0xB9, 0x3F, 0x44),
        error_subtle: Color32::from_rgba_unmultiplied(185, 63, 68, 22),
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
        search_match_bg: Color32::from_rgba_unmultiplied(154, 107, 38, 26),
        search_match_bar: Color32::from_rgb(0x9A, 0x6B, 0x26),
        search_active_bg: Color32::from_rgba_unmultiplied(67, 92, 200, 34),
        search_active_bar: Color32::from_rgb(0x43, 0x5C, 0xC8),
    }
}
