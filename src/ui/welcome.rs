use crate::app::{ActiveModal, HostProfile, JsonGraphApp};
use crate::formats::{default_sample_json, FileFormat};
use crate::motion::{
    ease_out_cubic, ease_out_expo_approx, ease_out_quint, lerp, lerp_color, segment,
};
use crate::platform;
use crate::theme::{medium_font, ThemePalette, Tokens};
use crate::ui::{
    components,
    icons::{self, Icon},
};
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

#[inline]
fn with_alpha(c: Color32, alpha_factor: f32) -> Color32 {
    let a = ((c.a() as f32) * alpha_factor.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Non-blocking signature connected-graph brand animation (650-900ms, reduced-motion aware):
///   1. Root node appears
///   2. Connecting edges draw outward
///   3. Child nodes resolve into the 3-node graph mark
///   4. Clipped `"RS JSON Visualize"` wordmark + tagline appear
///   5. Animation settles completely static (zero idle repaints)
pub fn show(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    if !app.intro.active {
        return;
    }

    let t = app.intro.progress(ctx, app.reduced_motion);
    let screen = ctx.screen_rect();
    let mut dismiss =
        ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));

    egui::Area::new(Id::new("welcome_intro_backdrop"))
        .fixed_pos(screen.min)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let resp = ui.allocate_rect(screen, Sense::click());
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, palette.backdrop);
            if resp.clicked() {
                dismiss = true;
            }
        });

    let card_w = 500.0_f32.min((screen.width() - 32.0).max(260.0));
    let card_h = 284.0_f32;
    let card_alpha = ease_out_cubic(segment(t, 0.0, 0.14));

    egui::Area::new(Id::new("welcome_intro_card"))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(with_alpha(palette.surface, card_alpha))
                .stroke(Stroke::new(
                    1.0_f32,
                    with_alpha(palette.border_strong, card_alpha),
                ))
                .corner_radius(CornerRadius::same(Tokens::RADIUS_DIALOG))
                .inner_margin(egui::Margin::same(24))
                .show(ui, |ui| {
                    ui.set_width(card_w - 48.0);
                    ui.set_min_height(card_h - 48.0);

                    let stage_w = ui.available_width();
                    let (stage_rect, _) =
                        ui.allocate_exact_size(Vec2::new(stage_w, 124.0), Sense::hover());
                    paint_signature_choreography(ui.painter(), stage_rect, t, palette);

                    ui.add_space(6.0);

                    // 4. Clipped wordmark reveal
                    let title_p = ease_out_expo_approx(segment(t, 0.44, 0.84));
                    let title_y_off = (1.0 - title_p) * 12.0;
                    let (title_box, _) =
                        ui.allocate_exact_size(Vec2::new(stage_w, 34.0), Sense::hover());
                    let title_clip = ui.painter().with_clip_rect(title_box);
                    title_clip.text(
                        Pos2::new(title_box.center().x, title_box.center().y + title_y_off),
                        egui::Align2::CENTER_CENTER,
                        "RS JSON Visualize",
                        medium_font(Tokens::FONT_WELCOME),
                        with_alpha(palette.text_primary, title_p),
                    );

                    ui.add_space(4.0);

                    // Supporting tagline
                    let sub_p = ease_out_cubic(segment(t, 0.56, 0.92));
                    let sub_y_off = (1.0 - sub_p) * 6.0;
                    let (sub_box, _) =
                        ui.allocate_exact_size(Vec2::new(stage_w, 22.0), Sense::hover());
                    ui.painter().text(
                        Pos2::new(sub_box.center().x, sub_box.center().y + sub_y_off),
                        egui::Align2::CENTER_CENTER,
                        "See beyond the syntax.",
                        FontId::proportional(Tokens::FONT_TITLE),
                        with_alpha(palette.text_secondary, sub_p),
                    );

                    ui.add_space(18.0);

                    // Non-blocking immediate CTA row
                    let cta_p = ease_out_cubic(segment(t, 0.35, 0.72));
                    let cta_enabled = cta_p > 0.05;
                    let kbd_label = format!("{}+K", crate::commands::platform_mod_label());
                    let w1 = components::measure_button_width(ui, "Open Workspace", true);
                    let w2 = components::measure_button_width(ui, &kbd_label, false);
                    let gap = Tokens::SPACE_SM;
                    let row_w = w1 + gap + w2;
                    let (row_rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), Tokens::H_CONTROL),
                        Sense::hover(),
                    );
                    let inner_rect = Rect::from_center_size(
                        row_rect.center(),
                        Vec2::new(row_w.min(row_rect.width()), Tokens::H_CONTROL),
                    );
                    ui.allocate_new_ui(
                        egui::UiBuilder::new()
                            .max_rect(inner_rect)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            if components::primary_button(
                                ui,
                                "Open Workspace",
                                cta_enabled,
                                palette,
                            )
                            .clicked()
                            {
                                dismiss = true;
                            }
                            if components::secondary_button(ui, &kbd_label, cta_enabled, palette)
                                .on_hover_text("Enter and open Command Palette")
                                .clicked()
                            {
                                dismiss = true;
                                app.command_palette_open = true;
                                app.command_palette_focus_req = true;
                            }
                        },
                    );
                });
        });

    if dismiss {
        app.intro.dismiss();
    }
}

fn paint_signature_choreography(
    painter: &egui::Painter,
    rect: Rect,
    t: f32,
    palette: &ThemePalette,
) {
    let center = rect.center();

    let root_dst = Pos2::new(center.x - 20.0, center.y);
    let top_dst = Pos2::new(center.x + 20.0, center.y - 18.0);
    let bot_dst = Pos2::new(center.x + 20.0, center.y + 18.0);

    // Subtle geometric container frame
    let mark_box = Rect::from_center_size(center, Vec2::new(76.0, 62.0));
    let box_alpha = ease_out_cubic(segment(t, 0.0, 0.28));
    if box_alpha > 0.01 {
        painter.rect_filled(
            mark_box,
            CornerRadius::same(Tokens::RADIUS_MD),
            with_alpha(palette.surface_elevated, box_alpha),
        );
        painter.rect_stroke(
            mark_box,
            CornerRadius::same(Tokens::RADIUS_MD),
            Stroke::new(1.0_f32, with_alpha(palette.border_default, box_alpha)),
            StrokeKind::Inside,
        );
    }

    // 1. Root node appears (0.04..0.28)
    let root_p = ease_out_quint(segment(t, 0.04, 0.28));

    // 2. Connecting edges draw outward from root node (0.20..0.52)
    let line_p = ease_out_expo_approx(segment(t, 0.20, 0.52));
    if line_p > 0.01 {
        let lcol = with_alpha(palette.border_strong, line_p);
        let p_top = Pos2::new(
            lerp(root_dst.x, top_dst.x, line_p),
            lerp(root_dst.y, top_dst.y, line_p),
        );
        let p_bot = Pos2::new(
            lerp(root_dst.x, bot_dst.x, line_p),
            lerp(root_dst.y, bot_dst.y, line_p),
        );
        painter.line_segment([root_dst, p_top], Stroke::new(2.0_f32, lcol));
        painter.line_segment([root_dst, p_bot], Stroke::new(2.0_f32, lcol));
    }

    // 3. Child nodes resolve into the 3-node graph mark (0.36..0.64)
    let child_p = ease_out_quint(segment(t, 0.36, 0.64));
    if root_p > 0.01 {
        let r_root = lerp(1.5, 6.4, root_p);
        let c_root = lerp_color(palette.text_muted, palette.accent, root_p);
        painter.circle_filled(root_dst, r_root, with_alpha(c_root, root_p));
    }
    if child_p > 0.01 {
        let r_child = lerp(1.2, 5.4, child_p);
        painter.circle_filled(top_dst, r_child, with_alpha(palette.success, child_p));
        painter.circle_filled(bot_dst, r_child, with_alpha(palette.warning, child_p));
    }

    // 5. Flanking structural rail lines settle cleanly static (0.64..1.0)
    let rail_p = ease_out_expo_approx(segment(t, 0.64, 1.0));
    if rail_p > 0.01 {
        let span = lerp(0.0, 84.0, rail_p);
        let rail_col = with_alpha(palette.border_default, rail_p);
        let dot_col = with_alpha(palette.text_muted, rail_p);
        let lx_outer = mark_box.min.x - 10.0 - span;
        let rx_outer = mark_box.max.x + 10.0 + span;

        painter.line_segment(
            [
                Pos2::new(mark_box.min.x - 10.0, center.y),
                Pos2::new(lx_outer, center.y),
            ],
            Stroke::new(1.0_f32, rail_col),
        );
        painter.line_segment(
            [
                Pos2::new(mark_box.max.x + 10.0, center.y),
                Pos2::new(rx_outer, center.y),
            ],
            Stroke::new(1.0_f32, rail_col),
        );
        if rail_p > 0.7 {
            let dot_a = (rail_p - 0.7) / 0.3;
            painter.circle_filled(
                Pos2::new(lx_outer, center.y),
                2.5,
                with_alpha(dot_col, dot_a),
            );
            painter.circle_filled(
                Pos2::new(rx_outer, center.y),
                2.5,
                with_alpha(dot_col, dot_a),
            );
        }
    }
}

pub fn show_canvas_empty_state(
    app: &mut JsonGraphApp,
    ui: &mut egui::Ui,
    canvas_rect: Rect,
    palette: &ThemePalette,
) {
    let has_err = app.parse_error.is_some();
    let is_chrome_viewer = app.host_profile == HostProfile::ChromeViewer;
    let title = if has_err {
        "Unable to parse document"
    } else {
        "Empty document"
    };
    let subtitle = app
        .parse_error
        .as_deref()
        .unwrap_or(if is_chrome_viewer {
            "The response body appears empty or contains no structured properties."
        } else {
            "Paste JSON, YAML, XML, or CSV into the editor, drop a file, or load sample data."
        })
        .to_string();

    egui::Area::new(Id::new("canvas_empty_state"))
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_pos(canvas_rect.center())
        .order(egui::Order::Middle)
        .show(ui.ctx(), |ui| {
            egui::Frame::NONE
                .fill(palette.surface)
                .stroke(Stroke::new(1.0_f32, palette.border_default))
                .corner_radius(CornerRadius::same(Tokens::RADIUS_DIALOG))
                .inner_margin(egui::Margin::same(24))
                .show(ui, |ui| {
                    let card_inner_w = (canvas_rect.width() - 80.0).clamp(220.0, 344.0);
                    ui.set_width(card_inner_w);
                    ui.vertical_centered(|ui| {
                        let (ir, _) = ui.allocate_exact_size(
                            Vec2::splat(Tokens::ICON_LG + 4.0),
                            Sense::hover(),
                        );
                        icons::draw_icon(
                            ui.painter(),
                            ir,
                            if has_err {
                                Icon::ErrorCircle
                            } else {
                                Icon::BrandNodes
                            },
                            if has_err {
                                palette.error
                            } else {
                                palette.accent
                            },
                        );
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(title)
                                .font(medium_font(Tokens::FONT_TITLE))
                                .color(palette.text_primary),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(&subtitle)
                                .font(FontId::proportional(Tokens::FONT_SM))
                                .color(palette.text_muted),
                        );
                        ui.add_space(16.0);
                        let actions: Option<(&str, &str)> = if is_chrome_viewer {
                            Some(("Return to Raw", "Open in Editor"))
                        } else if app.host_profile.has_source_editor() {
                            Some(("Load Sample", "Import File/URL"))
                        } else {
                            None
                        };
                        if let Some((pri_lbl, sec_lbl)) = actions {
                            let w1 = components::measure_button_width(ui, pri_lbl, true);
                            let w2 = components::measure_button_width(ui, sec_lbl, false);
                            let gap = Tokens::SPACE_SM;
                            let row_w = w1 + gap + w2;
                            let mut pri_clicked = false;
                            let mut sec_clicked = false;

                            if row_w <= ui.available_width() {
                                let (row_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), Tokens::H_CONTROL),
                                    Sense::hover(),
                                );
                                let inner_rect = Rect::from_center_size(
                                    row_rect.center(),
                                    Vec2::new(row_w, Tokens::H_CONTROL),
                                );
                                ui.allocate_new_ui(
                                    egui::UiBuilder::new()
                                        .max_rect(inner_rect)
                                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = gap;
                                        pri_clicked =
                                            components::primary_button(ui, pri_lbl, true, palette)
                                                .clicked();
                                        sec_clicked = components::secondary_button(
                                            ui, sec_lbl, true, palette,
                                        )
                                        .clicked();
                                    },
                                );
                            } else {
                                pri_clicked =
                                    components::primary_button(ui, pri_lbl, true, palette)
                                        .clicked();
                                ui.add_space(6.0);
                                sec_clicked =
                                    components::secondary_button_full(ui, sec_lbl, true, palette)
                                        .clicked();
                            }

                            if pri_clicked {
                                if is_chrome_viewer {
                                    platform::notify_host_escape();
                                } else {
                                    app.set_document(default_sample_json(), FileFormat::Json, true);
                                    app.show_toast("Loaded sample catalog data", false);
                                }
                            }
                            if sec_clicked {
                                if is_chrome_viewer {
                                    platform::notify_host_open_editor();
                                } else {
                                    app.active_modal = Some(ActiveModal::Import);
                                }
                            }
                        }
                    });
                });
        });
}
