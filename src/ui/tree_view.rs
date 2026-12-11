use crate::app::{AppMode, FlatTreeRow, HostProfile, JsonGraphApp, TreeRowValueKind};
use crate::commands;
use crate::graph::{parser::parse_color_swatch, PathSegment};
use crate::platform;
use crate::theme::{ThemePalette, Tokens};
use crate::ui::{components, icons::Icon};
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use serde_json::Value;
use std::collections::HashSet;

const TREE_ROW_H: f32 = 24.0;
const INDENT_STEP: f32 = 18.0;

pub fn show(app: &mut JsonGraphApp, ui: &mut egui::Ui, palette: &ThemePalette) {
    if app.parsed_value.is_none() {
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new("Fix syntax errors in Source Editor to display Tree View.")
                    .color(palette.error),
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

    let total_rows = app.tree_rows.len();
    if let Some(idx) = app.selected_tree_idx {
        if idx >= total_rows {
            app.selected_tree_idx = if total_rows > 0 {
                Some(total_rows - 1)
            } else {
                None
            };
        }
    }

    // Keyboard traversal inside Tree View when no text field holds focus
    let mut toggle_path: Option<String> = None;
    let mut select_sync_row: Option<(usize, Vec<PathSegment>, bool)> = None;

    if !ui.ctx().wants_keyboard_input() && !app.command_palette_open && total_rows > 0 {
        ui.input_mut(|i| {
            let cur = app.selected_tree_idx.unwrap_or(0).min(total_rows - 1);
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                let next = (cur + 1).min(total_rows - 1);
                select_sync_row = Some((next, app.tree_rows[next].path_segments.clone(), false));
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                let prev = cur.saturating_sub(1);
                select_sync_row = Some((prev, app.tree_rows[prev].path_segments.clone(), false));
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                let r = &app.tree_rows[cur];
                if r.is_container && !r.is_expanded {
                    toggle_path = Some(r.path.clone());
                } else if cur + 1 < total_rows {
                    let next = cur + 1;
                    select_sync_row =
                        Some((next, app.tree_rows[next].path_segments.clone(), false));
                }
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                let r = &app.tree_rows[cur];
                if r.is_container && r.is_expanded {
                    toggle_path = Some(r.path.clone());
                } else if cur > 0 {
                    let target_d = r.depth.saturating_sub(1);
                    if let Some(p_idx) =
                        (0..cur).rev().find(|&k| app.tree_rows[k].depth == target_d)
                    {
                        select_sync_row =
                            Some((p_idx, app.tree_rows[p_idx].path_segments.clone(), false));
                    }
                }
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                select_sync_row = Some((cur, app.tree_rows[cur].path_segments.clone(), true));
            }
        });
    }

    egui::Frame::NONE.fill(palette.canvas).show(ui, |ui| {
        let count_hint = format!("{total_rows} rows");
        let is_chrome_viewer = app.host_profile == HostProfile::ChromeViewer;
        components::panel_header(ui, "Tree Inspector", Some(&count_hint), palette, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if is_chrome_viewer {
                // Keep top-right clear for Chrome's floating Shadow DOM toolbar.
                let clearance = (ui.available_width() - 260.0).clamp(0.0, 360.0);
                ui.add_space(clearance);
            }

            if app.host_profile.shows_open_in_editor()
                && components::toolbar_button(
                    ui,
                    Some(Icon::ExternalLink),
                    "Editor",
                    false,
                    palette,
                    app.reduced_motion,
                    Some("Open in Full Editor"),
                )
                .clicked()
            {
                platform::notify_host_open_editor();
            }

            if app.app_mode == AppMode::Widget
                && !is_chrome_viewer
                && components::toolbar_button(
                    ui,
                    Some(Icon::GraphView),
                    "Graph",
                    false,
                    palette,
                    app.reduced_motion,
                    Some("Return to Graph View"),
                )
                .clicked()
            {
                commands::execute(app, commands::AppCommand::GraphView, ui.ctx());
            }

            if components::toolbar_button(
                ui,
                Some(Icon::CollapseAll),
                "Collapse",
                false,
                palette,
                app.reduced_motion,
                None,
            )
            .clicked()
            {
                app.tree_expanded_paths.clear();
                app.tree_expanded_paths.insert("$".to_string());
                app.tree_dirty = true;
            }

            if components::toolbar_button(
                ui,
                Some(Icon::ExpandAll),
                "Expand All",
                false,
                palette,
                app.reduced_motion,
                None,
            )
            .clicked()
            {
                if let Some(val) = &app.parsed_value {
                    collect_all_paths_iter(val, &mut app.tree_expanded_paths);
                    app.tree_dirty = true;
                }
            }
        });

        let mut copied_toast: Option<String> = None;

        egui::ScrollArea::vertical()
            .id_salt("tree_view_scroll")
            .auto_shrink([false, false])
            .show_rows(ui, TREE_ROW_H, total_rows, |ui, row_range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for row_idx in row_range {
                    let row = &app.tree_rows[row_idx];
                    let is_selected = app.selected_tree_idx == Some(row_idx)
                        || (!row.path_segments.is_empty()
                            && app
                                .selected_node_id
                                .and_then(|nid| app.graph.node(nid))
                                .is_some_and(|n| n.path == row.path_segments));
                    render_flat_row(
                        ui,
                        row_idx,
                        row,
                        is_selected,
                        palette,
                        &mut toggle_path,
                        &mut select_sync_row,
                        &mut copied_toast,
                    );
                }
            });

        if let Some((row_idx, segments, open_insp)) = select_sync_row {
            app.selected_tree_idx = Some(row_idx);
            if !segments.is_empty() {
                app.select_by_path(&segments, open_insp, false);
                // If clicking a leaf field, select its owning object node
                if app.graph.nodes.iter().all(|n| n.path != segments) && segments.len() > 1 {
                    let parent_segs = &segments[..segments.len() - 1];
                    app.select_by_path(parent_segs, open_insp, false);
                }
            } else {
                app.select_node(app.layout.root_id, open_insp);
            }
        }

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
    path_segments: Vec<PathSegment>,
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
                    path_segments: vec![PathSegment::Key(k.clone())],
                    depth: 0,
                    is_array_index: false,
                });
            }
        }
        Value::Array(arr) => {
            for (i, v) in arr.iter().enumerate().rev() {
                stack.push(TreeStackItem {
                    key: format!("[{i}]"),
                    val: v,
                    path: format!("$[{i}]"),
                    path_segments: vec![PathSegment::Index(i)],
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
                path_segments: Vec::new(),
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
            path_segments: item.path_segments.clone(),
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
                        let mut segs = item.path_segments.clone();
                        segs.push(PathSegment::Key(k.clone()));
                        stack.push(TreeStackItem {
                            key: k.clone(),
                            val: v,
                            path: format!("{}.{k}", item.path),
                            path_segments: segs,
                            depth: item.depth + 1,
                            is_array_index: false,
                        });
                    }
                }
                Value::Array(arr) => {
                    for (i, v) in arr.iter().enumerate().rev() {
                        let mut segs = item.path_segments.clone();
                        segs.push(PathSegment::Index(i));
                        stack.push(TreeStackItem {
                            key: format!("[{i}]"),
                            val: v,
                            path: format!("{}[{i}]", item.path),
                            path_segments: segs,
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

#[allow(clippy::too_many_arguments)]
fn render_flat_row(
    ui: &mut egui::Ui,
    row_idx: usize,
    row: &FlatTreeRow,
    is_selected: bool,
    palette: &ThemePalette,
    toggle_path: &mut Option<String>,
    select_sync_row: &mut Option<(usize, Vec<PathSegment>, bool)>,
    copied_toast: &mut Option<String>,
) {
    let row_w = ui.available_width().max(240.0);
    let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(row_w, TREE_ROW_H), Sense::click());

    if is_selected {
        ui.painter()
            .rect_filled(row_rect, CornerRadius::ZERO, palette.surface_active);
        ui.painter().rect_filled(
            Rect::from_min_size(row_rect.min, Vec2::new(2.0, TREE_ROW_H)),
            CornerRadius::ZERO,
            palette.accent,
        );
    } else if row_resp.hovered() {
        ui.painter()
            .rect_filled(row_rect, CornerRadius::ZERO, palette.surface_hover);
    }

    // Crisp 1px vertical indentation guides
    for d in 0..row.depth {
        let gx = row_rect.min.x + Tokens::SPACE_MD + (d as f32) * INDENT_STEP + 7.0;
        ui.painter().line_segment(
            [Pos2::new(gx, row_rect.min.y), Pos2::new(gx, row_rect.max.y)],
            Stroke::new(1.0_f32, palette.border_subtle),
        );
    }

    let mut x = row_rect.min.x + Tokens::SPACE_MD + (row.depth as f32) * INDENT_STEP;
    let mid_y = row_rect.center().y;
    let mut click_handled = false;

    if row.is_container {
        let tri_rect = Rect::from_center_size(Pos2::new(x + 7.0, mid_y), Vec2::splat(16.0));
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let tri_hovered = pointer.is_some_and(|p| tri_rect.contains(p));
        let tri_col = if tri_hovered {
            palette.text_primary
        } else {
            palette.text_muted
        };
        let c = tri_rect.center();
        if row.is_expanded {
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    c + Vec2::new(-4.0, -2.0),
                    c + Vec2::new(4.0, -2.0),
                    c + Vec2::new(0.0, 3.0),
                ],
                tri_col,
                Stroke::NONE,
            ));
        } else {
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    c + Vec2::new(-2.0, -4.0),
                    c + Vec2::new(3.0, 0.0),
                    c + Vec2::new(-2.0, 4.0),
                ],
                tri_col,
                Stroke::NONE,
            ));
        }
        if row_resp.clicked() && tri_hovered {
            *toggle_path = Some(row.path.clone());
            click_handled = true;
        }
    }
    x += 18.0;

    let mono = FontId::monospace(Tokens::FONT_BODY);
    let key_col = if row.is_array_index {
        palette.text_muted
    } else {
        palette.syn_key
    };
    let key_galley = ui
        .painter()
        .layout_no_wrap(format!("{}:", row.key), mono.clone(), key_col);
    let kw = key_galley.size().x;
    ui.painter().galley(
        Pos2::new(x, mid_y - key_galley.size().y * 0.5),
        key_galley,
        Color32::TRANSPARENT,
    );
    x += kw + 10.0;

    match &row.value_kind {
        TreeRowValueKind::ObjectSummary(cnt) => {
            let summary = if row.is_expanded {
                format!("{{{cnt} keys}}")
            } else {
                format!("{{... {cnt} keys}}")
            };
            let g = ui.painter().layout_no_wrap(
                summary,
                FontId::monospace(Tokens::FONT_SM),
                palette.text_muted,
            );
            ui.painter().galley(
                Pos2::new(x, mid_y - g.size().y * 0.5),
                g,
                Color32::TRANSPARENT,
            );
        }
        TreeRowValueKind::ArraySummary(cnt) => {
            let summary = if row.is_expanded {
                format!("[{cnt} items]")
            } else {
                format!("[... {cnt} items]")
            };
            let g = ui.painter().layout_no_wrap(
                summary,
                FontId::monospace(Tokens::FONT_SM),
                palette.text_muted,
            );
            ui.painter().galley(
                Pos2::new(x, mid_y - g.size().y * 0.5),
                g,
                Color32::TRANSPARENT,
            );
        }
        TreeRowValueKind::String(s, swatch_opt) => {
            if let Some(swatch) = swatch_opt {
                let sw_rect = Rect::from_center_size(Pos2::new(x + 5.5, mid_y), Vec2::splat(11.0));
                ui.painter()
                    .rect_filled(sw_rect, CornerRadius::same(3), *swatch);
                ui.painter().rect_stroke(
                    sw_rect,
                    CornerRadius::same(3),
                    Stroke::new(1.0_f32, palette.border_strong),
                    StrokeKind::Inside,
                );
                x += 17.0;
            }
            let clip_s = if s.chars().count() > 110 {
                let p: String = s.chars().take(110).collect();
                format!("\"{p}...\"")
            } else {
                format!("\"{s}\"")
            };
            let g = ui
                .painter()
                .layout_no_wrap(clip_s, mono, palette.syn_string);
            ui.painter().galley(
                Pos2::new(x, mid_y - g.size().y * 0.5),
                g,
                Color32::TRANSPARENT,
            );
        }
        TreeRowValueKind::Number(n) => {
            let g = ui
                .painter()
                .layout_no_wrap(n.clone(), mono, palette.syn_number);
            ui.painter().galley(
                Pos2::new(x, mid_y - g.size().y * 0.5),
                g,
                Color32::TRANSPARENT,
            );
        }
        TreeRowValueKind::Bool(b) => {
            let g = ui
                .painter()
                .layout_no_wrap(b.to_string(), mono, palette.syn_bool);
            ui.painter().galley(
                Pos2::new(x, mid_y - g.size().y * 0.5),
                g,
                Color32::TRANSPARENT,
            );
        }
        TreeRowValueKind::Null => {
            let g = ui
                .painter()
                .layout_no_wrap("null".to_string(), mono, palette.syn_null);
            ui.painter().galley(
                Pos2::new(x, mid_y - g.size().y * 0.5),
                g,
                Color32::TRANSPARENT,
            );
        }
    }

    // Subtle right-side Copy Path badge on hovered or selected row
    if row_resp.hovered() || is_selected {
        let copy_rect = Rect::from_center_size(
            Pos2::new(row_rect.max.x - 36.0, mid_y),
            Vec2::new(56.0, 18.0),
        );
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let copy_hovered = pointer.is_some_and(|p| copy_rect.contains(p));
        ui.painter().rect_filled(
            copy_rect,
            CornerRadius::same(Tokens::RADIUS_SM),
            if copy_hovered {
                palette.surface_elevated
            } else {
                palette.surface
            },
        );
        ui.painter().rect_stroke(
            copy_rect,
            CornerRadius::same(Tokens::RADIUS_SM),
            Stroke::new(
                1.0_f32,
                if copy_hovered {
                    palette.accent_border
                } else {
                    palette.border_default
                },
            ),
            StrokeKind::Inside,
        );
        ui.painter().text(
            copy_rect.center(),
            egui::Align2::CENTER_CENTER,
            "Copy Path",
            FontId::proportional(10.0),
            if copy_hovered {
                palette.text_primary
            } else {
                palette.text_muted
            },
        );
        if row_resp.clicked() && copy_hovered {
            ui.ctx().copy_text(row.path.clone());
            *copied_toast = Some(format!("Copied {}", row.path));
            click_handled = true;
        }
    }

    if !click_handled && row_resp.double_clicked() {
        if row.is_container {
            *toggle_path = Some(row.path.clone());
        } else {
            *select_sync_row = Some((row_idx, row.path_segments.clone(), true));
        }
    } else if !click_handled && row_resp.clicked() {
        *select_sync_row = Some((row_idx, row.path_segments.clone(), false));
    }
}
