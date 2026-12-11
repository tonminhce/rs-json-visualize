use crate::app::{FlatTreeRow, JsonGraphApp, TreeRowValueKind};
use crate::graph::parser::parse_color_swatch;
use crate::theme::ThemePalette;
use eframe::egui::{self, Color32, CornerRadius, FontId, Sense, Stroke, StrokeKind, Vec2};
use serde_json::Value;
use std::collections::HashSet;

pub fn show(app: &mut JsonGraphApp, ui: &mut egui::Ui, palette: &ThemePalette) {
    if app.parsed_value.is_none() {
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new("Fix syntax errors in the editor to display Tree View.")
                    .color(palette.text_danger),
            );
        });
        return;
    }

    if !app.tree_initialized {
        app.tree_expanded_paths.clear();
        if let Some(val) = &app.parsed_value {
            if app.graph.nodes.len() > 200 {
                app.tree_expanded_paths.insert("$".to_string());
            } else {
                collect_all_paths_iter(val, &mut app.tree_expanded_paths);
            }
        }
        app.tree_initialized = true;
        app.tree_dirty = true;
    }

    if app.tree_dirty {
        if let Some(val) = &app.parsed_value {
            app.tree_rows = build_flat_tree_rows(val, &app.tree_expanded_paths);
        } else {
            app.tree_rows.clear();
        }
        app.tree_dirty = false;
    }

    egui::Frame::NONE
        .fill(palette.grid_bg)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("Tree Inspector ({} visible rows)", app.tree_rows.len()))
                        .strong()
                        .size(13.5)
                        .color(palette.interactive_hover),
                );
                ui.add_space(12.0);
                if ui.button("Expand All").clicked() {
                    if let Some(val) = &app.parsed_value {
                        collect_all_paths_iter(val, &mut app.tree_expanded_paths);
                        app.tree_dirty = true;
                    }
                }
                if ui.button("Collapse All").clicked() {
                    app.tree_expanded_paths.clear();
                    app.tree_expanded_paths.insert("$".to_string());
                    app.tree_dirty = true;
                }
            });
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);

            let mut toggle_path: Option<String> = None;
            let mut copied_toast: Option<String> = None;

            let total_rows = app.tree_rows.len();
            egui::ScrollArea::vertical()
                .id_salt("tree_view_scroll")
                .auto_shrink([false, false])
                .show_rows(ui, 22.0, total_rows, |ui, row_range| {
                    for row_idx in row_range {
                        let row = &app.tree_rows[row_idx];
                        render_flat_row(ui, row, palette, &mut toggle_path, &mut copied_toast);
                    }
                });

            if let Some(path) = toggle_path {
                if app.tree_expanded_paths.contains(&path) {
                    app.tree_expanded_paths.remove(&path);
                } else {
                    app.tree_expanded_paths.insert(path);
                }
                app.tree_dirty = true;
            }

            if let Some(msg) = copied_toast {
                app.show_toast(msg, false);
            }
        });
}

fn collect_all_paths_iter(root: &Value, out: &mut HashSet<String>) {
    let mut stack = vec![(root, "$".to_string())];
    while let Some((val, path)) = stack.pop() {
        match val {
            Value::Object(map) => {
                out.insert(path.clone());
                for (k, v) in map.iter().rev() {
                    if v.is_object() || v.is_array() {
                        stack.push((v, format!("{path}.{k}")));
                    }
                }
            }
            Value::Array(arr) => {
                out.insert(path.clone());
                for (i, v) in arr.iter().enumerate().rev() {
                    if v.is_object() || v.is_array() {
                        stack.push((v, format!("{path}[{i}]")));
                    }
                }
            }
            _ => {}
        }
    }
}

struct TreeStackItem<'a> {
    key: String,
    val: &'a Value,
    path: String,
    depth: usize,
    is_array_index: bool,
}

fn build_flat_tree_rows(root: &Value, expanded: &HashSet<String>) -> Vec<FlatTreeRow> {
    let mut rows = Vec::new();
    let mut stack: Vec<TreeStackItem<'_>> = Vec::new();

    match root {
        Value::Object(map) => {
            for (k, v) in map.iter().rev() {
                stack.push(TreeStackItem {
                    key: k.clone(),
                    val: v,
                    path: format!("$.{k}"),
                    depth: 0,
                    is_array_index: false,
                });
            }
        }
        Value::Array(arr) => {
            for (i, v) in arr.iter().enumerate().rev() {
                stack.push(TreeStackItem {
                    key: i.to_string(),
                    val: v,
                    path: format!("$[{i}]"),
                    depth: 0,
                    is_array_index: true,
                });
            }
        }
        other => {
            stack.push(TreeStackItem {
                key: "$".to_string(),
                val: other,
                path: "$".to_string(),
                depth: 0,
                is_array_index: false,
            });
        }
    }

    while let Some(item) = stack.pop() {
        let is_container = item.val.is_object() || item.val.is_array();
        let is_expanded = is_container && expanded.contains(&item.path);

        let value_kind = match item.val {
            Value::Object(m) => TreeRowValueKind::ObjectSummary(m.len()),
            Value::Array(a) => TreeRowValueKind::ArraySummary(a.len()),
            Value::String(s) => TreeRowValueKind::String(s.clone(), parse_color_swatch(s)),
            Value::Number(n) => TreeRowValueKind::Number(n.to_string()),
            Value::Bool(b) => TreeRowValueKind::Bool(*b),
            Value::Null => TreeRowValueKind::Null,
        };

        rows.push(FlatTreeRow {
            path: item.path.clone(),
            depth: item.depth,
            key: item.key,
            is_array_index: item.is_array_index,
            is_container,
            is_expanded,
            value_kind,
        });

        if is_expanded {
            match item.val {
                Value::Object(map) => {
                    for (k, v) in map.iter().rev() {
                        stack.push(TreeStackItem {
                            key: k.clone(),
                            val: v,
                            path: format!("{}.{k}", item.path),
                            depth: item.depth + 1,
                            is_array_index: false,
                        });
                    }
                }
                Value::Array(arr) => {
                    for (i, v) in arr.iter().enumerate().rev() {
                        stack.push(TreeStackItem {
                            key: i.to_string(),
                            val: v,
                            path: format!("{}[{i}]", item.path),
                            depth: item.depth + 1,
                            is_array_index: true,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    rows
}

fn render_flat_row(
    ui: &mut egui::Ui,
    row: &FlatTreeRow,
    palette: &ThemePalette,
    toggle_path: &mut Option<String>,
    copied_toast: &mut Option<String>,
) {
    ui.horizontal(|ui| {
        ui.set_height(20.0);
        ui.add_space((row.depth as f32) * 18.0);

        if row.is_container {
            let (tri_rect, tri_resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
            let c = tri_rect.center();
            let col = if tri_resp.hovered() {
                palette.interactive_hover
            } else {
                palette.interactive_normal
            };
            if row.is_expanded {
                ui.painter().add(egui::Shape::convex_polygon(
                    vec![
                        c + Vec2::new(-4.5, -2.5),
                        c + Vec2::new(4.5, -2.5),
                        c + Vec2::new(0.0, 3.5),
                    ],
                    col,
                    Stroke::NONE,
                ));
            } else {
                ui.painter().add(egui::Shape::convex_polygon(
                    vec![
                        c + Vec2::new(-2.5, -4.5),
                        c + Vec2::new(3.5, 0.0),
                        c + Vec2::new(-2.5, 4.5),
                    ],
                    col,
                    Stroke::NONE,
                ));
            }
            if tri_resp.clicked() {
                *toggle_path = Some(row.path.clone());
            }
        } else {
            ui.add_space(16.0);
        }

        let key_col = if row.is_array_index {
            palette.parent_arr
        } else if matches!(row.value_kind, TreeRowValueKind::ArraySummary(_)) {
            palette.parent_arr
        } else {
            palette.parent_obj
        };

        let key_resp = ui
            .add(
                egui::Label::new(
                    egui::RichText::new(format!("{}:", row.key))
                        .font(FontId::monospace(13.0))
                        .color(key_col),
                )
                .sense(Sense::click()),
            )
            .on_hover_text(format!("Click to copy path: {}", row.path));
        if key_resp.clicked() {
            ui.ctx().copy_text(row.path.clone());
            *copied_toast = Some(format!("Copied path {}", row.path));
        }

        match &row.value_kind {
            TreeRowValueKind::ObjectSummary(cnt) => {
                let summary = if row.is_expanded {
                    format!("{{{cnt} keys}}")
                } else {
                    format!("{{... {cnt} keys}}")
                };
                if ui
                    .add(
                        egui::Label::new(
                            egui::RichText::new(summary)
                                .font(FontId::monospace(12.5))
                                .color(palette.interactive_normal),
                        )
                        .sense(Sense::click()),
                    )
                    .clicked()
                {
                    *toggle_path = Some(row.path.clone());
                }
            }
            TreeRowValueKind::ArraySummary(cnt) => {
                let summary = if row.is_expanded {
                    format!("[{cnt} items]")
                } else {
                    format!("[... {cnt} items]")
                };
                if ui
                    .add(
                        egui::Label::new(
                            egui::RichText::new(summary)
                                .font(FontId::monospace(12.5))
                                .color(palette.interactive_normal),
                        )
                        .sense(Sense::click()),
                    )
                    .clicked()
                {
                    *toggle_path = Some(row.path.clone());
                }
            }
            TreeRowValueKind::String(s, swatch_opt) => {
                if let Some(swatch) = swatch_opt {
                    let (sw_rect, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                    ui.painter().rect_filled(sw_rect, CornerRadius::same(3), *swatch);
                    ui.painter().rect_stroke(
                        sw_rect,
                        CornerRadius::same(3),
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(128, 128, 128, 120)),
                        StrokeKind::Inside,
                    );
                }
                let formatted = format!("\"{s}\"");
                if ui
                    .add(
                        egui::Label::new(
                            egui::RichText::new(&formatted)
                                .font(FontId::monospace(13.0))
                                .color(palette.node_value),
                        )
                        .sense(Sense::click()),
                    )
                    .on_hover_text("Click to copy value")
                    .clicked()
                {
                    ui.ctx().copy_text(s.clone());
                    *copied_toast = Some("Copied string value".to_string());
                }
            }
            TreeRowValueKind::Number(n) => {
                if ui
                    .add(
                        egui::Label::new(
                            egui::RichText::new(n)
                                .font(FontId::monospace(13.0))
                                .color(palette.node_integer),
                        )
                        .sense(Sense::click()),
                    )
                    .clicked()
                {
                    ui.ctx().copy_text(n.clone());
                    *copied_toast = Some("Copied number value".to_string());
                }
            }
            TreeRowValueKind::Bool(b) => {
                let col = if *b {
                    palette.node_bool_true
                } else {
                    palette.node_bool_false
                };
                let s = b.to_string();
                if ui
                    .add(
                        egui::Label::new(
                            egui::RichText::new(&s)
                                .font(FontId::monospace(13.0))
                                .color(col),
                        )
                        .sense(Sense::click()),
                    )
                    .clicked()
                {
                    ui.ctx().copy_text(s);
                    *copied_toast = Some("Copied boolean value".to_string());
                }
            }
            TreeRowValueKind::Null => {
                ui.label(
                    egui::RichText::new("null")
                        .font(FontId::monospace(13.0))
                        .color(palette.node_null),
                );
            }
        }
    });
}
