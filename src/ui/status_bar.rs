use crate::app::{DocumentLoadState, JsonGraphApp};
use crate::theme::{ThemePalette, Tokens};
use crate::ui::{components, icons::Icon};
use eframe::egui::{self, FontId, Stroke};

pub fn show(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    egui::TopBottomPanel::bottom("bottom_status_bar")
        .exact_height(Tokens::H_STATUSBAR)
        .frame(
            egui::Frame::NONE
                .fill(palette.surface)
                .inner_margin(egui::Margin::symmetric(Tokens::SPACE_MD as i8, 3))
                .stroke(Stroke::NONE),
        )
        .show(ctx, |ui| {
            let r = ui.max_rect();
            ui.painter().line_segment(
                [
                    egui::pos2(r.min.x - Tokens::SPACE_MD, r.min.y - 3.0),
                    egui::pos2(r.max.x + Tokens::SPACE_MD, r.min.y - 3.0),
                ],
                Stroke::new(1.0_f32, palette.border_subtle),
            );

            let width = r.width();
            let compact = width < 680.0;
            let very_narrow = width < 440.0;

            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = Tokens::SPACE_SM;

                // Document health / validation status (icon + text)
                if app.parse_in_flight || matches!(app.load_state, DocumentLoadState::Preparing) {
                    components::status_indicator(
                        ui,
                        Icon::Sync,
                        "Preparing...",
                        palette.accent,
                        palette.text_secondary,
                        Some("Parsing document and computing layout locally"),
                    );
                } else if matches!(app.load_state, DocumentLoadState::AwaitingHost) {
                    components::status_indicator(
                        ui,
                        Icon::Sync,
                        "Awaiting data",
                        palette.text_muted,
                        palette.text_muted,
                        Some("Waiting for host document"),
                    );
                } else if matches!(app.load_state, DocumentLoadState::Empty) {
                    components::status_indicator(
                        ui,
                        Icon::FileCode,
                        "Empty",
                        palette.text_muted,
                        palette.text_muted,
                        Some("Document has no data yet"),
                    );
                } else if let Some(err) = &app.parse_error {
                    components::status_indicator(
                        ui,
                        Icon::ErrorCircle,
                        "Syntax error",
                        palette.error,
                        palette.error,
                        Some(err),
                    );
                } else if !app.schema_errors.is_empty() {
                    let msg = format!("{} schema error(s)", app.schema_errors.len());
                    let detail = format!(
                        "{}: {}",
                        app.schema_errors[0].path, app.schema_errors[0].message
                    );
                    components::status_indicator(
                        ui,
                        Icon::ErrorCircle,
                        &msg,
                        palette.warning,
                        palette.warning,
                        Some(&detail),
                    );
                } else {
                    components::status_indicator(
                        ui,
                        Icon::CheckCircle,
                        "Valid",
                        palette.success,
                        palette.text_secondary,
                        Some("Document parsed cleanly"),
                    );
                }

                if !very_narrow {
                    components::divider_v(ui, palette, 14.0);
                    let meta = if compact {
                        format!(
                            "{} · {}",
                            app.format.label(),
                            format_byte_size(app.text.len())
                        )
                    } else {
                        format!(
                            "{} · {} lines · {}",
                            app.format.label(),
                            app.cached_line_count,
                            format_byte_size(app.text.len())
                        )
                    };
                    ui.label(
                        egui::RichText::new(meta)
                            .font(FontId::monospace(Tokens::FONT_META))
                            .color(palette.text_muted),
                    );
                }

                // Right-aligned live graph telemetry & privacy indicator
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = Tokens::SPACE_SM;

                    if !compact {
                        components::status_indicator(
                            ui,
                            Icon::ShieldCheck,
                            "Local",
                            palette.success,
                            palette.text_muted,
                            Some("All parsing, querying, and rendering happen locally on your device."),
                        );
                        components::divider_v(ui, palette, 14.0);
                    }

                    let vis_count = app.layout.visible_nodes.len();
                    let total_count = app.graph.nodes.len();
                    let nodes_part = if vis_count < total_count {
                        format!("{vis_count}/{total_count} nodes")
                    } else {
                        format!("{vis_count} nodes")
                    };
                    let stats = if very_narrow {
                        format!("{nodes_part} · {}%", (app.zoom * 100.0).round() as i32)
                    } else if compact {
                        format!(
                            "{nodes_part} · {} edges · {}%",
                            app.layout.edges.len(),
                            (app.zoom * 100.0).round() as i32
                        )
                    } else {
                        format!(
                            "{nodes_part} · {} edges · {:.2} ms · {}% · {}",
                            app.layout.edges.len(),
                            app.layout.layout_ms,
                            (app.zoom * 100.0).round() as i32,
                            app.direction.label()
                        )
                    };
                    ui.label(
                        egui::RichText::new(stats)
                            .font(FontId::monospace(Tokens::FONT_META))
                            .color(palette.text_muted),
                    );
                });
            });
        });
}

fn format_byte_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}
