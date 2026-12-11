use crate::app::{ActiveModal, JsonGraphApp};
use crate::formats::{default_sample_json, FileFormat};
use crate::motion::{
    ease_out_cubic, ease_out_expo_approx, ease_out_quint, lerp, lerp_color, segment,
};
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

/// Non-blocking LoopForge-inspired signature brand animation:
///   0–180ms:  syntax delimiters (`{`, `}`, `[`, `]`, `:`) appear on grid
///   180–560ms: converge cleanly into the original 3-node structural mark
///   360–900ms: clipped `"RS JSON Visualize"` wordmark reveal
///   650–1120ms: supporting tagline (`"See beyond the syntax."`) fades in with 6px vertical settle
///   900–1350ms: flanking structural connectors extend and settle completely static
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

    let card_w = 500.0_f32.min((screen.width() - 32.0).max(280.0));
    let card_h = 286.0_f32;
    let card_alpha = ease_out_cubic(segment(t, 0.0, 0.16));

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
                        ui.allocate_exact_size(Vec2::new(stage_w, 128.0), Sense::hover());
                    paint_signature_choreography(ui.painter(), stage_rect, t, palette);

                    ui.add_space(6.0);

                    // Clipped wordmark reveal (350-900ms => t in 0.26..=0.67)
                    let title_p = ease_out_expo_approx(segment(t, 0.26, 0.67));
                    let title_y_off = (1.0 - title_p) * 14.0;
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

                    // Supporting tagline (650-1120ms => t in 0.48..=0.83)
                    let sub_p = ease_out_cubic(segment(t, 0.48, 0.83));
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
                    let cta_p = ease_out_cubic(segment(t, 0.40, 0.78));
                    ui.horizontal(|ui| {
                        let pad = ((ui.available_width() - 230.0) * 0.5).max(0.0);
                        ui.add_space(pad);
                        if components::primary_button(ui, "Open Workspace", cta_p > 0.05, palette)
                            .clicked()
                        {
                            dismiss = true;
                        }
                        if components::secondary_button(ui, "Ctrl+K", cta_p > 0.05, palette)
                            .on_hover_text("Enter and open Command Palette")
                            .clicked()
                        {
                            dismiss = true;
                            app.command_palette_open = true;
                            app.command_palette_focus_req = true;
                        }
                    });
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

    // Target 3-node geometric mark coordinates inside stage
    let root_dst = Pos2::new(center.x - 20.0, center.y);
    let top_dst = Pos2::new(center.x + 20.0, center.y - 18.0);
    let bot_dst = Pos2::new(center.x + 20.0, center.y + 18.0);

    // Phase 1 (0–180ms => t: 0.0..0.14): syntax delimiters materialize on outer grid
    // Phase 2 (180–560ms => t: 0.14..0.42): converge toward the 3 geometric nodes and fade cleanly
    let glyph_in = ease_out_cubic(segment(t, 0.0, 0.14));
    let conv_p = ease_out_quint(segment(t, 0.14, 0.42));
    let glyph_alpha = glyph_in * (1.0 - segment(t, 0.28, 0.46));

    let glyph_pairs = [
        ("{", Pos2::new(center.x - 92.0, center.y - 26.0), root_dst),
        ("}", Pos2::new(center.x - 86.0, center.y + 26.0), root_dst),
        ("[", Pos2::new(center.x + 92.0, center.y - 32.0), top_dst),
        ("]", Pos2::new(center.x + 94.0, center.y + 30.0), bot_dst),
        (":", Pos2::new(center.x, center.y - 44.0), root_dst),
    ];

    if glyph_alpha > 0.01 {
        let gcol = with_alpha(palette.syn_key, glyph_alpha);
        for (sym, src, dst) in glyph_pairs {
            let p = Pos2::new(lerp(src.x, dst.x, conv_p), lerp(src.y, dst.y, conv_p));
            painter.text(
                p,
                egui::Align2::CENTER_CENTER,
                sym,
                FontId::monospace(15.0),
                gcol,
            );
        }
    }

    // Subtle geometric container frame (drawn cleanly around mark)
    let mark_box = Rect::from_center_size(center, Vec2::new(76.0, 62.0));
    let box_alpha = ease_out_cubic(segment(t, 0.20, 0.48));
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

    // Flanking structural rail lines (900-1350ms => t: 0.66..1.0)
    let rail_p = ease_out_expo_approx(segment(t, 0.66, 1.0));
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

    // Core 3-node connected mark lines + nodes (220-580ms => t: 0.16..0.44)
    let line_p = ease_out_cubic(segment(t, 0.22, 0.46));
    let node_p = ease_out_quint(segment(t, 0.16, 0.44));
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

    if node_p > 0.01 {
        let r_root = lerp(1.0, 6.2, node_p);
        let r_child = lerp(1.0, 5.4, node_p);
        let c_root = lerp_color(palette.text_muted, palette.accent, node_p);
        painter.circle_filled(root_dst, r_root, with_alpha(c_root, node_p));
        painter.circle_filled(top_dst, r_child, with_alpha(palette.success, node_p));
        painter.circle_filled(bot_dst, r_child, with_alpha(palette.warning, node_p));
    }
}

pub fn show_canvas_empty_state(
    app: &mut JsonGraphApp,
    ui: &mut egui::Ui,
    canvas_rect: Rect,
    palette: &ThemePalette,
) {
    let has_err = app.parse_error.is_some();
    let title = if has_err {
        "Unable to parse document"
    } else {
        "Empty document"
    };
    let subtitle = app
        .parse_error
        .as_deref()
        .unwrap_or(
            "Paste JSON, YAML, XML, or CSV into the editor, drop a file, or load sample data.",
        )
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
                .inner_margin(egui::Margin::same(22))
                .show(ui, |ui| {
                    ui.set_max_width(360.0);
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
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if components::primary_button(ui, "Load Sample", true, palette)
                                .clicked()
                            {
                                app.set_document(default_sample_json(), FileFormat::Json, true);
                                app.show_toast("Loaded sample catalog data", false);
                            }
                            if components::secondary_button(ui, "Import File/URL", true, palette)
                                .clicked()
                            {
                                app.active_modal = Some(ActiveModal::Import);
                            }
                        });
                    });
                });
        });
}
