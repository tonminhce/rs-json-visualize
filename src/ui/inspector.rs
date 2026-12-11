use crate::app::{AppMode, JsonGraphApp};
use crate::formats::FileFormat;
use crate::graph::{format_json_path, PathSegment, RowKind};
use crate::motion::{self, ease_out_quint};
use crate::platform;
use crate::theme::{medium_font, ThemePalette, Tokens};
use crate::ui::{code_editor::build_syntax_job, components, icons::Icon};
use eframe::egui::{self, CornerRadius, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use serde_json::Value;

pub fn show(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    let open_t = ease_out_quint(motion::animate_t(
        ctx,
        Id::new("inspector_drawer_t"),
        app.inspector_open,
        Tokens::DUR_INSPECTOR,
        app.reduced_motion,
    ));

    if open_t <= 0.01 {
        return;
    }

    let screen = ctx.screen_rect();
    let dock_as_side_panel = app.host_profile.has_source_editor() && screen.width() >= 960.0;
    let target_w = 324.0_f32;

    if dock_as_side_panel {
        let cur_w = (target_w * open_t).max(60.0);
        egui::SidePanel::right("contextual_inspector")
            .resizable(true)
            .exact_width(cur_w)
            .frame(egui::Frame::NONE.fill(palette.surface))
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();
                ui.painter().line_segment(
                    [panel_rect.left_top(), panel_rect.left_bottom()],
                    Stroke::new(1.0_f32, palette.border_subtle),
                );
                if open_t > 0.35 {
                    render_inspector_body(app, ctx, ui, palette);
                }
            });
    } else {
        let toolbar_clear = app.host_profile.top_right_toolbar_clearance();
        let top_offset = if app.app_mode == AppMode::Editor {
            Tokens::H_TOOLBAR + 8.0
        } else {
            (10.0 + toolbar_clear).max(10.0)
        };
        let drawer_w = target_w.min((screen.width() - 24.0).max(240.0));
        let drawer_h = (screen.height() - top_offset - 56.0).clamp(220.0, 560.0);
        let slide_offset_x = (1.0 - open_t) * 28.0;
        let anchor = Pos2::new(screen.max.x - 10.0 + slide_offset_x, top_offset);

        egui::Area::new(Id::new("contextual_inspector_overlay"))
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(anchor)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.0_f32, palette.border_default))
                    .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
                    .show(ui, |ui| {
                        ui.set_width(drawer_w);
                        ui.set_max_height(drawer_h);
                        render_inspector_body(app, ctx, ui, palette);
                    });
            });
    }
}

fn format_raw_row_value(raw: &Value) -> String {
    match raw {
        Value::String(s) => s.clone(),
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other => serde_json::to_string_pretty(other).unwrap_or_else(|_| other.to_string()),
    }
}

fn render_inspector_body(
    app: &mut JsonGraphApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    palette: &ThemePalette,
) {
    let Some(node_id) = app.selected_node_id else {
        components::panel_header(ui, "Inspector", None, palette, |ui| {
            if components::icon_button(
                ui,
                Icon::CloseX,
                Tokens::ICON_XS,
                false,
                true,
                palette,
                app.reduced_motion,
                "Close Inspector (Esc)",
            )
            .clicked()
            {
                app.inspector_open = false;
            }
        });
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("Select any node to inspect its properties and path.")
                    .size(Tokens::FONT_SM)
                    .color(palette.text_muted),
            );
        });
        return;
    };

    let Some(node) = app.graph.node(node_id).cloned() else {
        app.inspector_open = false;
        return;
    };

    let json_path_str = format_json_path(&node.path);
    let (content_preview, preview_truncated) = app.cached_node_json_preview(node_id, &node.path);

    let count_sub = if node.is_single_value {
        "value".to_string()
    } else if node.rows.len() == 1 {
        "1 key".to_string()
    } else {
        format!("{} keys", node.rows.len())
    };

    components::panel_header(ui, &node.title, Some(&count_sub), palette, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;

        if components::icon_button(
            ui,
            Icon::CloseX,
            Tokens::ICON_XS,
            false,
            true,
            palette,
            app.reduced_motion,
            "Close Inspector (Esc)",
        )
        .clicked()
        {
            app.inspector_open = false;
        }

        if app.host_profile.allows_inline_node_edit() {
            if components::icon_button(
                ui,
                Icon::Pencil,
                Tokens::ICON_XS,
                app.node_edit_active,
                true,
                palette,
                app.reduced_motion,
                if app.node_edit_active {
                    "Cancel inline JSON edit"
                } else {
                    "Edit node JSON"
                },
            )
            .clicked()
            {
                app.node_edit_active = !app.node_edit_active;
                app.node_edit_error = None;
                if app.node_edit_active {
                    app.node_edit_buffer = content_preview.clone();
                }
            }
        } else if app.host_profile.shows_open_in_editor()
            && components::icon_button(
                ui,
                Icon::ExternalLink,
                Tokens::ICON_XS,
                false,
                true,
                palette,
                app.reduced_motion,
                "Open document in Full Editor to edit",
            )
            .clicked()
        {
            platform::notify_host_open_editor();
        }

        let copied_json = app.is_copied_active("inspector_json");
        if components::icon_button(
            ui,
            if copied_json { Icon::Check } else { Icon::Copy },
            Tokens::ICON_XS,
            copied_json,
            true,
            palette,
            app.reduced_motion,
            if preview_truncated {
                "Copy full node JSON"
            } else {
                "Copy node JSON"
            },
        )
        .clicked()
        {
            let full_json = if preview_truncated {
                app.get_value_at_path(&node.path)
                    .and_then(|v| serde_json::to_string_pretty(&v).ok())
                    .unwrap_or_else(|| content_preview.clone())
            } else {
                content_preview.clone()
            };
            ctx.copy_text(full_json);
            app.set_copied_feedback("inspector_json");
            app.show_toast("Copied node JSON", false);
        }

        if components::icon_button(
            ui,
            Icon::FitSubtree,
            Tokens::ICON_XS,
            false,
            true,
            palette,
            app.reduced_motion,
            "Fit node subtree",
        )
        .clicked()
        {
            app.fit_subtree(node_id);
        }

        if components::icon_button(
            ui,
            Icon::FocusRoot,
            Tokens::ICON_XS,
            false,
            true,
            palette,
            app.reduced_motion,
            "Center on node",
        )
        .clicked()
        {
            app.focus_node(node_id, Some(1.05), true);
        }
    });

    egui::Frame::NONE
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            // Path strip with instant copy feedback
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), Tokens::H_CONTROL_SM),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.label(
                        egui::RichText::new("JSON Path")
                            .font(medium_font(Tokens::FONT_META))
                            .color(palette.text_muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let copied = app.is_copied_active("inspector_path");
                        if components::toolbar_button(
                            ui,
                            Some(if copied { Icon::Check } else { Icon::Copy }),
                            if copied { "Copied" } else { "Copy Path" },
                            copied,
                            palette,
                            app.reduced_motion,
                            Some("Copy JSONPath to clipboard"),
                        )
                        .clicked()
                        {
                            ctx.copy_text(json_path_str.clone());
                            app.set_copied_feedback("inspector_path");
                            app.show_toast("Copied JSONPath", false);
                        }
                    });
                },
            );
            ui.add_space(4.0);
            egui::Frame::NONE
                .fill(palette.canvas)
                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                .corner_radius(CornerRadius::same(Tokens::RADIUS_SM))
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&json_path_str)
                                .font(FontId::monospace(Tokens::FONT_META))
                                .color(palette.syn_key),
                        )
                        .wrap(),
                    );
                });

            if !node.path.is_empty()
                && matches!(
                    node.path.last(),
                    Some(PathSegment::Key(_)) | Some(PathSegment::Index(_))
                )
            {
                ui.add_space(8.0);
                let is_col = app.collapsed_paths.contains(&node.path);
                if components::secondary_button_full(
                    ui,
                    if is_col {
                        "Expand This Subtree"
                    } else {
                        "Collapse This Subtree"
                    },
                    true,
                    palette,
                )
                .clicked()
                {
                    app.toggle_collapse_path(node.path.clone(), None);
                }
            }

            ui.add_space(10.0);
            components::divider_h(ui, palette);
            ui.add_space(8.0);

            if app.node_edit_active && app.host_profile.allows_inline_node_edit() {
                ui.label(
                    egui::RichText::new("Edit JSON Payload")
                        .font(medium_font(Tokens::FONT_META))
                        .color(palette.text_secondary),
                );
                ui.add_space(4.0);
                let pal_clone = palette.clone();
                let mut layouter = |ui: &egui::Ui, text: &str, wrap_width: f32| {
                    let job = build_syntax_job(text, FileFormat::Json, &pal_clone, wrap_width);
                    ui.fonts(|f| f.layout_job(job))
                };
                egui::Frame::NONE
                    .fill(palette.canvas)
                    .stroke(Stroke::new(1.0_f32, palette.border_default))
                    .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("inspector_node_edit_scroll")
                            .max_height(260.0)
                            .show(ui, |ui| {
                                ui.add_sized(
                                    Vec2::new(ui.available_width(), 220.0),
                                    egui::TextEdit::multiline(&mut app.node_edit_buffer)
                                        .code_editor()
                                        .frame(false)
                                        .layouter(&mut layouter),
                                );
                            });
                    });
                if let Some(err) = &app.node_edit_error {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(err)
                            .size(Tokens::FONT_META)
                            .color(palette.error),
                    );
                }
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), Tokens::H_CONTROL),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = Tokens::SPACE_SM;
                        if components::primary_button(ui, "Apply Changes", true, palette).clicked()
                        {
                            match serde_json::from_str::<Value>(&app.node_edit_buffer) {
                                Ok(new_val) => {
                                    app.push_undo_snapshot(true);
                                    match app.update_value_at_path(&node.path, new_val) {
                                        Ok(_) => {
                                            app.node_edit_active = false;
                                            app.node_edit_error = None;
                                            app.show_toast("Updated node value", false);
                                        }
                                        Err(e) => app.node_edit_error = Some(e),
                                    }
                                }
                                Err(e) => {
                                    app.node_edit_error = Some(format!("Invalid JSON: {e}"));
                                }
                            }
                        }
                        if components::secondary_button(ui, "Cancel", true, palette).clicked() {
                            app.node_edit_active = false;
                            app.node_edit_error = None;
                        }
                    },
                );
            } else {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Properties")
                            .font(medium_font(Tokens::FONT_META))
                            .color(palette.text_muted),
                    );
                    if preview_truncated {
                        ui.label(
                            egui::RichText::new("(preview capped)")
                                .font(FontId::proportional(Tokens::FONT_META))
                                .color(palette.text_muted),
                        );
                    }
                });
                ui.add_space(4.0);
                let max_scroll_h = (ui.available_height() - 8.0).max(120.0);
                let mut copy_row_toast: Option<(String, String)> = None;
                let mut child_path_nav: Option<Vec<PathSegment>> = None;

                let total_rows = node.rows.len();
                egui::ScrollArea::vertical()
                    .id_salt("inspector_props_scroll")
                    .max_height(max_scroll_h)
                    .show_rows(ui, 26.0, total_rows, |ui, range| {
                        ui.set_width(ui.available_width());
                        for idx in range {
                            let row = &node.rows[idx];
                            let val_col = match row.kind {
                                RowKind::Null => palette.syn_null,
                                RowKind::Number => palette.syn_number,
                                RowKind::Bool(_) => palette.syn_bool,
                                RowKind::Object { .. } | RowKind::Array { .. } => {
                                    palette.text_muted
                                }
                                RowKind::String => {
                                    if row.is_url {
                                        palette.accent
                                    } else {
                                        palette.syn_string
                                    }
                                }
                            };

                            let (row_rect, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 26.0),
                                Sense::click(),
                            );
                            if resp.hovered() {
                                ui.painter().rect_filled(
                                    row_rect,
                                    CornerRadius::same(Tokens::RADIUS_SM),
                                    palette.surface_hover,
                                );
                            }

                            let mut lx = row_rect.min.x + 6.0;
                            let mid_y = row_rect.center().y;
                            if let Some(k) = &row.key {
                                let key_w_limit = (row_rect.width() * 0.42).clamp(80.0, 128.0);
                                let key_clip = ui.painter().with_clip_rect(Rect::from_min_max(
                                    Pos2::new(lx, row_rect.min.y),
                                    Pos2::new(lx + key_w_limit - 6.0, row_rect.max.y),
                                ));
                                let kg = key_clip.layout_no_wrap(
                                    k.clone(),
                                    FontId::monospace(Tokens::FONT_SM),
                                    palette.syn_key,
                                );
                                key_clip.galley(
                                    Pos2::new(lx, mid_y - kg.size().y * 0.5),
                                    kg,
                                    egui::Color32::TRANSPARENT,
                                );
                                lx += key_w_limit;
                            }

                            if let Some(swatch) = row.color_swatch {
                                let sr = Rect::from_center_size(
                                    Pos2::new(lx + 5.0, mid_y),
                                    Vec2::splat(10.0),
                                );
                                ui.painter().rect_filled(sr, CornerRadius::same(2), swatch);
                                ui.painter().rect_stroke(
                                    sr,
                                    CornerRadius::same(2),
                                    Stroke::new(1.0_f32, palette.border_strong),
                                    StrokeKind::Inside,
                                );
                                lx += 16.0;
                            }

                            let clip = ui.painter().with_clip_rect(Rect::from_min_max(
                                Pos2::new(lx, row_rect.min.y),
                                Pos2::new(row_rect.max.x - 6.0, row_rect.max.y),
                            ));
                            let vg = clip.layout_no_wrap(
                                row.display_value.clone(),
                                FontId::monospace(Tokens::FONT_SM),
                                val_col,
                            );
                            clip.galley(
                                Pos2::new(lx, mid_y - vg.size().y * 0.5),
                                vg,
                                egui::Color32::TRANSPARENT,
                            );

                            let full_raw = format_raw_row_value(&row.raw_value);
                            let tip_preview: String = full_raw.chars().take(600).collect();
                            let ellipsis = if full_raw.chars().count() > 600 {
                                "..."
                            } else {
                                ""
                            };
                            let tip = if row.collapse_path.is_some() {
                                "Click to navigate subtree"
                            } else {
                                "Click to copy exact value"
                            };
                            if resp
                                .on_hover_text(format!("{tip_preview}{ellipsis}\n({tip})"))
                                .clicked()
                            {
                                if let Some(cp) = &row.collapse_path {
                                    child_path_nav = Some(cp.clone());
                                } else {
                                    copy_row_toast = Some((format!("prop_{idx}"), full_raw));
                                }
                            }
                        }
                    });

                if let Some((tag, val)) = copy_row_toast {
                    ctx.copy_text(val);
                    app.set_copied_feedback(tag);
                    app.show_toast("Copied exact property value", false);
                }
                if let Some(cp) = child_path_nav {
                    app.select_by_path(&cp, true, true);
                }
            }
        });
}
