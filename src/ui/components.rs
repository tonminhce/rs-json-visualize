use crate::motion::{self, lerp_color};
use crate::theme::{medium_font, ThemePalette, Tokens};
use crate::ui::icons::{self, Icon};
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Vec2,
};

#[allow(clippy::too_many_arguments)]
pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    icon_size: f32,
    active: bool,
    enabled: bool,
    palette: &ThemePalette,
    reduced_motion: bool,
    tooltip: &str,
) -> Response {
    let box_sz = (icon_size + 12.0).max(Tokens::H_CONTROL_SM);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(box_sz), sense);

    if ui.is_rect_visible(rect) {
        let hover_t = motion::animate_t(
            ui.ctx(),
            resp.id.with("icon_hover"),
            enabled && resp.hovered(),
            Tokens::DUR_HOVER,
            reduced_motion,
        );
        let bg = if active {
            palette.surface_active
        } else if hover_t > 0.0 {
            lerp_color(Color32::TRANSPARENT, palette.surface_hover, hover_t)
        } else {
            Color32::TRANSPARENT
        };

        if bg != Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(Tokens::RADIUS_MD), bg);
        }
        if active {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(Tokens::RADIUS_MD),
                Stroke::new(1.0_f32, palette.accent_border),
                StrokeKind::Inside,
            );
        } else if enabled && resp.has_focus() {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(Tokens::RADIUS_MD),
                Stroke::new(1.0_f32, palette.accent),
                StrokeKind::Inside,
            );
        }

        let fg = if !enabled {
            Color32::from_rgba_unmultiplied(
                palette.text_muted.r(),
                palette.text_muted.g(),
                palette.text_muted.b(),
                100,
            )
        } else if active {
            palette.accent
        } else {
            lerp_color(palette.text_secondary, palette.text_primary, hover_t)
        };
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(icon_size)),
            icon,
            fg,
        );
    }

    if enabled && !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

pub fn toolbar_button(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    active: bool,
    palette: &ThemePalette,
    reduced_motion: bool,
    tooltip: Option<&str>,
) -> Response {
    let font = if active {
        medium_font(Tokens::FONT_SM)
    } else {
        FontId::proportional(Tokens::FONT_SM)
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        font,
        if active {
            palette.text_primary
        } else {
            palette.text_secondary
        },
    );
    let icon_pad = if icon.is_some() { 20.0 } else { 0.0 };
    let w = (galley.size().x + icon_pad + 16.0).ceil();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, Tokens::H_CONTROL_SM), Sense::click());

    if ui.is_rect_visible(rect) {
        let hover_t = motion::animate_t(
            ui.ctx(),
            resp.id.with("tb_hover"),
            resp.hovered(),
            Tokens::DUR_HOVER,
            reduced_motion,
        );
        let bg = if active {
            palette.surface_active
        } else if hover_t > 0.0 {
            lerp_color(Color32::TRANSPARENT, palette.surface_hover, hover_t)
        } else {
            Color32::TRANSPARENT
        };

        if bg != Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(Tokens::RADIUS_MD), bg);
        }
        if active {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(Tokens::RADIUS_MD),
                Stroke::new(1.0_f32, palette.accent_border),
                StrokeKind::Inside,
            );
        }

        let mut x = rect.min.x + Tokens::SPACE_SM;
        let fg = if active {
            palette.accent
        } else {
            lerp_color(palette.text_secondary, palette.text_primary, hover_t)
        };
        if let Some(ic) = icon {
            let ic_rect = Rect::from_center_size(
                Pos2::new(x + Tokens::ICON_XS * 0.5, rect.center().y),
                Vec2::splat(Tokens::ICON_XS),
            );
            icons::draw_icon(ui.painter(), ic_rect, ic, fg);
            x += Tokens::ICON_XS + 6.0;
        }
        ui.painter().galley(
            Pos2::new(x, rect.center().y - galley.size().y * 0.5),
            galley,
            Color32::TRANSPARENT,
        );
    }

    if let Some(tip) = tooltip {
        resp.on_hover_text(tip)
    } else {
        resp
    }
}

pub fn segmented_control<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id: Id,
    current: &mut T,
    options: &[(T, Option<Icon>, &str)],
    palette: &ThemePalette,
    reduced_motion: bool,
) -> bool {
    let mut changed = false;
    let frame = egui::Frame::NONE
        .fill(palette.canvas)
        .stroke(Stroke::new(1.0_f32, palette.border_default))
        .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
        .inner_margin(egui::Margin::same(2));

    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (idx, (val, icon_opt, label)) in options.iter().enumerate() {
                let is_sel = *current == *val;
                let active_t = motion::animate_t(
                    ui.ctx(),
                    id.with(idx),
                    is_sel,
                    Tokens::DUR_SELECT,
                    reduced_motion,
                );
                let fg = lerp_color(palette.text_muted, palette.text_primary, active_t);
                let font = if is_sel {
                    medium_font(Tokens::FONT_SM)
                } else {
                    FontId::proportional(Tokens::FONT_SM)
                };
                let galley = ui.painter().layout_no_wrap((*label).to_string(), font, fg);
                let w = galley.size().x + if icon_opt.is_some() { 30.0 } else { 18.0 };
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());

                if active_t > 0.01 {
                    let pill_col =
                        lerp_color(Color32::TRANSPARENT, palette.surface_active, active_t);
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(Tokens::RADIUS_SM), pill_col);
                } else if resp.hovered() {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(Tokens::RADIUS_SM),
                        palette.surface_hover,
                    );
                }

                let mut cx = rect.min.x + 8.0;
                if let Some(ic) = icon_opt {
                    let ir = Rect::from_center_size(
                        Pos2::new(cx + 6.0, rect.center().y),
                        Vec2::splat(13.0),
                    );
                    icons::draw_icon(
                        ui.painter(),
                        ir,
                        *ic,
                        if is_sel { palette.accent } else { fg },
                    );
                    cx += 18.0;
                }
                ui.painter().galley(
                    Pos2::new(cx, rect.center().y - galley.size().y * 0.5),
                    galley,
                    Color32::TRANSPARENT,
                );
                if resp.clicked() && !is_sel {
                    *current = *val;
                    changed = true;
                }
            }
        });
    });

    changed
}

pub fn panel_header(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    palette: &ThemePalette,
    right_content: impl FnOnce(&mut egui::Ui),
) {
    let header_frame = egui::Frame::NONE
        .fill(palette.surface)
        .inner_margin(egui::Margin::symmetric(10, 5));
    header_frame.show(ui, |ui| {
        ui.set_min_height(Tokens::H_PANEL_HEADER - 10.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .font(medium_font(12.5))
                    .color(palette.text_primary),
            );
            if let Some(sub) = subtitle {
                ui.label(
                    egui::RichText::new(sub)
                        .font(FontId::proportional(Tokens::FONT_META))
                        .color(palette.text_muted),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                right_content(ui);
            });
        });
    });
    divider_h(ui, palette);
}

pub fn divider_h(ui: &mut egui::Ui, palette: &ThemePalette) {
    let rect = ui.available_rect_before_wrap();
    let y = rect.min.y;
    ui.painter().line_segment(
        [Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)],
        Stroke::new(1.0_f32, palette.border_subtle),
    );
    ui.allocate_space(Vec2::new(rect.width().max(1.0), 1.0));
}

pub fn divider_v(ui: &mut egui::Ui, palette: &ThemePalette, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(5.0, height), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.center().x, rect.min.y + 2.0),
            Pos2::new(rect.center().x, rect.max.y - 2.0),
        ],
        Stroke::new(1.0_f32, palette.border_subtle),
    );
}

pub fn keybinding_hint(ui: &mut egui::Ui, keys: &str, palette: &ThemePalette) {
    egui::Frame::NONE
        .fill(palette.surface_elevated)
        .stroke(Stroke::new(1.0_f32, palette.border_default))
        .corner_radius(CornerRadius::same(Tokens::RADIUS_SM))
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(keys)
                    .font(FontId::monospace(10.5))
                    .color(palette.text_muted),
            );
        });
}

pub fn status_indicator(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    dot_color: Color32,
    text_color: Color32,
    tooltip: Option<&str>,
) -> Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::proportional(Tokens::FONT_META),
        text_color,
    );
    let w = galley.size().x + 20.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 20.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let ir = Rect::from_center_size(
            Pos2::new(rect.min.x + 7.0, rect.center().y),
            Vec2::splat(12.5),
        );
        icons::draw_icon(ui.painter(), ir, icon, dot_color);
        ui.painter().galley(
            Pos2::new(rect.min.x + 17.0, rect.center().y - galley.size().y * 0.5),
            galley,
            Color32::TRANSPARENT,
        );
    }
    if let Some(tip) = tooltip {
        resp.on_hover_text(tip)
    } else {
        resp
    }
}

pub fn primary_button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    palette: &ThemePalette,
) -> Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .font(medium_font(Tokens::FONT_SM))
            .color(if enabled {
                palette.accent_fg
            } else {
                palette.text_muted
            }),
    )
    .fill(if enabled {
        palette.accent
    } else {
        palette.surface_elevated
    })
    .stroke(Stroke::new(
        1.0_f32,
        if enabled {
            palette.accent
        } else {
            palette.border_default
        },
    ))
    .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
    .min_size(Vec2::new(0.0, Tokens::H_CONTROL));
    ui.add_enabled(enabled, btn)
}

pub fn secondary_button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    palette: &ThemePalette,
) -> Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .font(FontId::proportional(Tokens::FONT_SM))
            .color(if enabled {
                palette.text_primary
            } else {
                palette.text_muted
            }),
    )
    .fill(palette.surface_elevated)
    .stroke(Stroke::new(1.0_f32, palette.border_default))
    .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
    .min_size(Vec2::new(0.0, Tokens::H_CONTROL));
    ui.add_enabled(enabled, btn)
}

pub fn breadcrumb_bar(
    ui: &mut egui::Ui,
    segments: &[(String, Vec<crate::graph::PathSegment>)],
    palette: &ThemePalette,
) -> Option<Vec<crate::graph::PathSegment>> {
    let mut clicked_path = None;
    egui::Frame::NONE
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border_default))
        .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (idx, (label, path)) in segments.iter().enumerate() {
                    if idx > 0 {
                        let (cr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        icons::draw_icon(ui.painter(), cr, Icon::ChevronRight, palette.text_muted);
                    }
                    let is_last = idx + 1 == segments.len();
                    let col = if is_last {
                        palette.text_primary
                    } else {
                        palette.text_muted
                    };
                    let text = egui::RichText::new(label)
                        .font(FontId::monospace(Tokens::FONT_META))
                        .color(col);
                    let resp = ui.add(egui::Label::new(text).sense(Sense::click()));
                    if resp.hovered() && !is_last {
                        ui.painter().line_segment(
                            [resp.rect.left_bottom(), resp.rect.right_bottom()],
                            Stroke::new(1.0_f32, palette.accent),
                        );
                    }
                    if resp.clicked() {
                        clicked_path = Some(path.clone());
                    }
                }
            });
        });
    clicked_path
}
