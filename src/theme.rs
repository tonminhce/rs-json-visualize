use eframe::egui::{self, Color32, CornerRadius, Stroke};

#[derive(Clone, Debug)]
pub struct ThemePalette {
    pub dark: bool,
    pub grid_bg: Color32,
    pub grid_primary: Color32,
    pub grid_secondary: Color32,
    pub toolbar_bg: Color32,
    pub toolbar_border: Color32,
    pub editor_bg: Color32,
    pub gutter_bg: Color32,
    pub gutter_text: Color32,
    pub node_fill: Color32,
    pub node_stroke: Color32,
    pub node_divider: Color32,
    pub node_shadow: Color32,
    pub edge_stroke: Color32,
    pub edge_hover: Color32,
    pub node_text: Color32,
    pub node_key: Color32,
    pub node_value: Color32,
    pub node_integer: Color32,
    pub node_null: Color32,
    pub node_bool_true: Color32,
    pub node_bool_false: Color32,
    pub parent_arr: Color32,
    pub parent_obj: Color32,
    pub interactive_normal: Color32,
    pub interactive_hover: Color32,
    pub text_positive: Color32,
    pub text_danger: Color32,
    pub dock_bg: Color32,
    pub dock_border: Color32,
    pub search_match_bg: Color32,
    pub search_match_bar: Color32,
    pub search_active_bg: Color32,
    pub search_active_bar: Color32,
    pub panel_bg: Color32,
    pub modal_bg: Color32,
    pub accent_blue: Color32,
    pub accent_teal: Color32,
}

impl ThemePalette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            grid_bg: Color32::from_rgb(0x14, 0x14, 0x14),
            grid_primary: Color32::from_rgb(0x1c, 0x1b, 0x1b),
            grid_secondary: Color32::from_rgb(0x19, 0x19, 0x19),
            toolbar_bg: Color32::from_rgb(0x26, 0x26, 0x26),
            toolbar_border: Color32::from_rgb(0x4D, 0x4D, 0x4D),
            editor_bg: Color32::from_rgb(0x1E, 0x1E, 0x1E),
            gutter_bg: Color32::from_rgb(0x18, 0x18, 0x18),
            gutter_text: Color32::from_rgb(0x6E, 0x76, 0x81),
            node_fill: Color32::from_rgb(0x29, 0x29, 0x29),
            node_stroke: Color32::from_rgb(0x42, 0x42, 0x42),
            node_divider: Color32::from_rgb(0x38, 0x38, 0x38),
            node_shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 150),
            edge_stroke: Color32::from_rgb(0x44, 0x44, 0x44),
            edge_hover: Color32::from_rgb(0x3B, 0x82, 0xF6),
            node_text: Color32::from_rgb(0xDC, 0xE5, 0xE7),
            node_key: Color32::from_rgb(0x59, 0xB8, 0xFF),
            node_value: Color32::from_rgb(0xDC, 0xE5, 0xE7),
            node_integer: Color32::from_rgb(0xE8, 0xC4, 0x79),
            node_null: Color32::from_rgb(0x93, 0x95, 0x98),
            node_bool_true: Color32::from_rgb(0x00, 0xDC, 0x7D),
            node_bool_false: Color32::from_rgb(0xF8, 0x5C, 0x50),
            parent_arr: Color32::from_rgb(0xFC, 0x9A, 0x40),
            parent_obj: Color32::from_rgb(0x59, 0xB8, 0xFF),
            interactive_normal: Color32::from_rgb(0xB9, 0xBB, 0xBE),
            interactive_hover: Color32::WHITE,
            text_positive: Color32::from_rgb(0x3B, 0xA5, 0x5C),
            text_danger: Color32::from_rgb(0xF8, 0x5C, 0x50),
            dock_bg: Color32::from_rgba_unmultiplied(28, 28, 30, 224),
            dock_border: Color32::from_rgba_unmultiplied(255, 255, 255, 28),
            search_match_bg: Color32::from_rgba_unmultiplied(34, 197, 94, 46),
            search_match_bar: Color32::from_rgba_unmultiplied(34, 197, 94, 160),
            search_active_bg: Color32::from_rgba_unmultiplied(22, 163, 74, 140),
            search_active_bar: Color32::from_rgb(0x15, 0x80, 0x3D),
            panel_bg: Color32::from_rgb(0x2F, 0x31, 0x36),
            modal_bg: Color32::from_rgb(0x2B, 0x2D, 0x31),
            accent_blue: Color32::from_rgb(0x3B, 0x82, 0xF6),
            accent_teal: Color32::from_rgb(0x14, 0xB8, 0xA6),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            grid_bg: Color32::from_rgb(0xF7, 0xF7, 0xF7),
            grid_primary: Color32::from_rgb(0xEB, 0xE8, 0xE8),
            grid_secondary: Color32::from_rgb(0xF2, 0xEE, 0xEE),
            toolbar_bg: Color32::from_rgb(0xEC, 0xEC, 0xEC),
            toolbar_border: Color32::from_rgb(0xCC, 0xCC, 0xCC),
            editor_bg: Color32::WHITE,
            gutter_bg: Color32::from_rgb(0xF5, 0xF5, 0xF5),
            gutter_text: Color32::from_rgb(0x85, 0x85, 0x85),
            node_fill: Color32::WHITE,
            node_stroke: Color32::from_rgb(0xBC, 0xBE, 0xC0),
            node_divider: Color32::from_rgb(0xE6, 0xE6, 0xE6),
            node_shadow: Color32::from_rgba_unmultiplied(15, 23, 42, 48),
            edge_stroke: Color32::from_rgb(0xBC, 0xBE, 0xC0),
            edge_hover: Color32::from_rgb(0x3B, 0x82, 0xF6),
            node_text: Color32::BLACK,
            node_key: Color32::from_rgb(0x76, 0x1C, 0xEA),
            node_value: Color32::from_rgb(0x53, 0x53, 0x53),
            node_integer: Color32::from_rgb(0xFD, 0x00, 0x79),
            node_null: Color32::from_rgb(0xAF, 0xAF, 0xAF),
            node_bool_true: Color32::from_rgb(0x74, 0x87, 0x00),
            node_bool_false: Color32::from_rgb(0xFF, 0x00, 0x00),
            parent_arr: Color32::from_rgb(0xFF, 0x6B, 0x00),
            parent_obj: Color32::from_rgb(0x76, 0x1C, 0xEA),
            interactive_normal: Color32::from_rgb(0x4F, 0x56, 0x60),
            interactive_hover: Color32::from_rgb(0x06, 0x06, 0x07),
            text_positive: Color32::from_rgb(0x00, 0x87, 0x36),
            text_danger: Color32::from_rgb(0xDC, 0x26, 0x26),
            dock_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 232),
            dock_border: Color32::from_rgba_unmultiplied(0, 0, 0, 24),
            search_match_bg: Color32::from_rgba_unmultiplied(34, 197, 94, 46),
            search_match_bar: Color32::from_rgba_unmultiplied(34, 197, 94, 160),
            search_active_bg: Color32::from_rgba_unmultiplied(22, 163, 74, 130),
            search_active_bar: Color32::from_rgb(0x15, 0x80, 0x3D),
            panel_bg: Color32::from_rgb(0xF2, 0xF3, 0xF5),
            modal_bg: Color32::WHITE,
            accent_blue: Color32::from_rgb(0x25, 0x63, 0xEB),
            accent_teal: Color32::from_rgb(0x0D, 0x94, 0x88),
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

    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.window_fill = palette.modal_bg;
    visuals.panel_fill = palette.panel_bg;
    visuals.faint_bg_color = palette.gutter_bg;
    visuals.extreme_bg_color = palette.editor_bg;

    let radius = CornerRadius::same(6);
    visuals.widgets.noninteractive.corner_radius = radius;
    visuals.widgets.inactive.corner_radius = radius;
    visuals.widgets.hovered.corner_radius = radius;
    visuals.widgets.active.corner_radius = radius;
    visuals.widgets.open.corner_radius = radius;

    if dark {
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x34, 0x36, 0x3C);
        visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x34, 0x36, 0x3C);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x42, 0x45, 0x4D);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x42, 0x45, 0x4D);
        visuals.widgets.active.bg_fill = Color32::from_rgb(0x4E, 0x52, 0x5B);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.toolbar_border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.interactive_normal);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, palette.interactive_hover);
    } else {
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(0xE8, 0xEA, 0xED);
        visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(0xE8, 0xEA, 0xED);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(0xDC, 0xE0, 0xE5);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0xDC, 0xE0, 0xE5);
        visuals.widgets.active.bg_fill = Color32::from_rgb(0xD0, 0xD5, 0xDC);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.toolbar_border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.interactive_normal);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, palette.interactive_hover);
    }

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(
        palette.accent_blue.r(),
        palette.accent_blue.g(),
        palette.accent_blue.b(),
        90,
    );
    visuals.selection.stroke = Stroke::new(1.0_f32, palette.accent_blue);

    style.spacing.item_spacing = egui::vec2(6.0, 6.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.visuals = visuals;
    ctx.set_style(style);
}
