use crate::app::{JsonGraphApp, SearchMatch};
use crate::graph::{parser::ROW_HEIGHT, PathSegment, RowKind};
use crate::theme::ThemePalette;
use crate::ui::icons::{self, Icon};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

pub fn show(app: &mut JsonGraphApp, ui: &mut egui::Ui, palette: &ThemePalette) {
    let canvas_rect = ui.available_rect_before_wrap();
    app.last_canvas_rect = Some(canvas_rect);

    if app.needs_fit_on_next_rect && canvas_rect.width() > 20.0 && canvas_rect.height() > 20.0 {
        app.fit_view(false);
    }

    // Pin collapsed node back under cursor after relayout (O(visible) scan via direct node lookup)
    if let Some((path, old_screen_pos)) = app.pending_pin_collapse.take() {
        'outer: for &nid in &app.layout.visible_nodes {
            if let (Some(node), Some(rect)) = (app.graph.node(nid), app.layout.rect_of(nid)) {
                for (r_idx, row) in node.rows.iter().enumerate() {
                    if row.collapse_path.as_ref() == Some(&path) {
                        let btn_world = Pos2::new(
                            rect.min.x + 17.0,
                            rect.min.y + (r_idx as f32 + 0.5) * ROW_HEIGHT,
                        );
                        let new_screen =
                            canvas_rect.center() + (btn_world.to_vec2() - app.pan) * app.zoom;
                        let delta_world = (new_screen - old_screen_pos) / app.zoom;
                        app.pan += delta_world;
                        app.target_pan += delta_world;
                        break 'outer;
                    }
                }
            }
        }
    }

    // Smooth camera animation step
    if app.camera_animating {
        let pan_diff = app.target_pan - app.pan;
        let zoom_diff = app.target_zoom - app.zoom;
        if pan_diff.length() < 0.5 && zoom_diff.abs() < 0.002 {
            app.pan = app.target_pan;
            app.zoom = app.target_zoom;
            app.camera_animating = false;
        } else {
            app.pan += pan_diff * 0.24;
            app.zoom += zoom_diff * 0.24;
            ui.ctx().request_repaint();
        }
    }

    let min_zoom = app.min_zoom();
    if app.zoom < min_zoom {
        app.zoom = min_zoom;
        app.target_zoom = min_zoom;
    }

    // Interactive canvas background
    let canvas_resp = ui.allocate_rect(canvas_rect, Sense::click_and_drag());
    let pointer_pos = ui.input(|i| i.pointer.hover_pos());
    let pointer_in_canvas = pointer_pos.map(|p| canvas_rect.contains(p)).unwrap_or(false);

    // Handle panning via drag
    if canvas_resp.dragged() {
        let delta = ui.input(|i| i.pointer.delta());
        if delta != Vec2::ZERO {
            app.pan -= delta / app.zoom;
            app.target_pan = app.pan;
            app.camera_animating = false;
        }
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if canvas_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }

    // Responsive multiplicative wheel zoom & Shift/Alt accelerated pan
    if pointer_in_canvas {
        let (scroll_delta, modifiers) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers));
        if scroll_delta != Vec2::ZERO {
            let speed_mult = if modifiers.alt { 1.65 } else { 1.0 };
            if modifiers.ctrl || modifiers.command || app.zoom_on_scroll {
                let zoom_factor =
                    (1.0 + scroll_delta.y * 0.0028 * speed_mult).clamp(0.60, 1.65);
                let old_zoom = app.zoom;
                let new_zoom = (old_zoom * zoom_factor).clamp(min_zoom, 4.0);
                if let Some(p) = pointer_pos {
                    let world_before = screen_to_world(canvas_rect, app.pan, old_zoom, p);
                    app.zoom = new_zoom;
                    app.target_zoom = new_zoom;
                    let world_after = screen_to_world(canvas_rect, app.pan, new_zoom, p);
                    let adjust = world_before - world_after;
                    app.pan += adjust;
                    app.target_pan = app.pan;
                    app.camera_animating = false;
                }
            } else if modifiers.shift {
                let dx = if scroll_delta.y.abs() > scroll_delta.x.abs() {
                    scroll_delta.y
                } else {
                    scroll_delta.x
                };
                app.pan.x -= (dx * speed_mult) / app.zoom;
                app.target_pan.x = app.pan.x;
                app.camera_animating = false;
            } else {
                app.pan -= (scroll_delta * speed_mult) / app.zoom;
                app.target_pan = app.pan;
                app.camera_animating = false;
            }
        }
    }

    let painter = ui.painter_at(canvas_rect);
    draw_grid(
        &painter,
        canvas_rect,
        app.pan,
        app.zoom,
        palette,
        app.rulers_enabled,
    );

    let center = canvas_rect.center();
    let zoom = app.zoom;
    let pan = app.pan;
    let to_screen = |p: Pos2| -> Pos2 { center + (p.to_vec2() - pan) * zoom };

    // Spatial-indexed O(1) hover detection
    let mut hovered_collapse: Option<(Vec<PathSegment>, Pos2)> = None;
    let mut hovered_node_id: Option<usize> = None;
    let mut hovered_edge_idx: Option<usize> = None;
    let mut hovered_edge_target: Option<usize> = None;

    if let Some(p) = pointer_pos {
        if canvas_rect.contains(p) && !canvas_resp.dragged() {
            let world_p = screen_to_world(canvas_rect, pan, zoom, p).to_pos2();
            if let Some(nid) = app
                .layout
                .spatial
                .hit_test_node(world_p, &app.layout.positions)
            {
                hovered_node_id = Some(nid);
                if zoom >= 0.42 {
                    if let (Some(node), Some(w_rect)) =
                        (app.graph.node(nid), app.layout.rect_of(nid))
                    {
                        let s_rect =
                            Rect::from_min_size(to_screen(w_rect.min), w_rect.size() * zoom);
                        for (idx, row) in node.rows.iter().enumerate() {
                            if let Some(cpath) = &row.collapse_path {
                                let row_y = s_rect.min.y + (idx as f32 + 0.5) * ROW_HEIGHT * zoom;
                                let btn_center = Pos2::new(s_rect.min.x + 17.0 * zoom, row_y);
                                let hit = Rect::from_center_size(
                                    btn_center,
                                    Vec2::splat((18.0 * zoom).max(16.0)),
                                );
                                if hit.contains(p) {
                                    hovered_collapse = Some((cpath.clone(), btn_center));
                                    break;
                                }
                            }
                        }
                    }
                }
            } else {
                let hit_radius_world = (10.0 / zoom).max(6.0);
                if let Some(e_idx) = app.layout.spatial.hit_test_edge(
                    world_p,
                    &app.layout.edges,
                    hit_radius_world,
                ) {
                    hovered_edge_idx = Some(e_idx);
                    hovered_edge_target = Some(app.layout.edges[e_idx].to);
                }
            }
        }
    }

    if hovered_collapse.is_some() || hovered_node_id.is_some() || hovered_edge_idx.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    // Spatial-indexed frustum culling using reusable scratch buffers (ZERO per-frame heap allocations)
    let world_min = screen_to_world(canvas_rect, pan, zoom, canvas_rect.min).to_pos2();
    let world_max = screen_to_world(canvas_rect, pan, zoom, canvas_rect.max).to_pos2();
    let world_view = Rect::from_min_max(world_min, world_max).expand(80.0 / zoom.max(0.05));

    app.cull_stamp = app.cull_stamp.wrapping_add(1);
    if app.cull_stamp == 0 {
        app.cull_node_seen.fill(0);
        app.cull_edge_seen.fill(0);
        app.cull_stamp = 1;
    }
    let stamp = app.cull_stamp;
    let needed_nodes = app.graph.nodes.len() + 2;
    if app.cull_node_seen.len() < needed_nodes {
        app.cull_node_seen.resize(needed_nodes, 0);
    }
    let needed_edges = app.layout.edges.len() + 2;
    if app.cull_edge_seen.len() < needed_edges {
        app.cull_edge_seen.resize(needed_edges, 0);
    }

    app.layout.spatial.query_edges(
        world_view,
        &mut app.cull_edge_seen,
        stamp,
        &mut app.cull_edges_buf,
    );
    app.layout.spatial.query_nodes(
        world_view,
        &mut app.cull_node_seen,
        stamp,
        &mut app.cull_nodes_buf,
    );

    // 1. Draw culled edges
    let draw_edge_labels = zoom >= 0.42;
    for &e_idx in &app.cull_edges_buf {
        let edge = &app.layout.edges[e_idx];
        let sp0 = to_screen(edge.p0);
        let sp1 = to_screen(edge.p1);
        let sp2 = to_screen(edge.p2);
        let sp3 = to_screen(edge.p3);

        let is_hovered = hovered_edge_idx == Some(e_idx);
        let stroke_col = if is_hovered {
            palette.edge_hover
        } else {
            palette.edge_stroke
        };
        let stroke_w = if is_hovered {
            2.2 * zoom.clamp(0.75, 1.35)
        } else {
            1.5 * zoom.clamp(0.65, 1.35)
        };

        painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
            [sp0, sp1, sp2, sp3],
            false,
            Color32::TRANSPARENT,
            Stroke::new(stroke_w, stroke_col),
        ));

        if draw_edge_labels {
            if let Some(lbl) = &edge.label {
                let lp = to_screen(edge.label_pos);
                let fsz = (11.5 * zoom).clamp(7.5, 16.0);
                let font = FontId::proportional(fsz);
                let galley = painter.layout_no_wrap(
                    lbl.clone(),
                    font,
                    if is_hovered {
                        palette.edge_hover
                    } else {
                        palette.interactive_normal
                    },
                );
                let bg_rect = Rect::from_center_size(
                    lp,
                    galley.size() + Vec2::new(8.0 * zoom, 3.0 * zoom),
                );
                painter.rect_filled(bg_rect, CornerRadius::same(4), palette.grid_bg);
                painter.galley(lp - galley.size() * 0.5, galley, Color32::TRANSPARENT);
            }
        }
    }

    // 2. Draw culled nodes with LOD
    let active_match: Option<&SearchMatch> = app.search_matches.get(app.search_active_idx);
    let mono_sz = (12.5 * zoom).clamp(6.0, 22.0);
    let mono_font = FontId::monospace(mono_sz);
    let radius = CornerRadius::same((5.0 * zoom).clamp(2.0, 8.0) as u8);
    let lod_text = zoom >= 0.28;
    let lod_chrome = zoom >= 0.42;

    for &nid in &app.cull_nodes_buf {
        let (Some(node), Some(w_rect)) = (app.graph.node(nid), app.layout.rect_of(nid)) else {
            continue;
        };
        let s_rect = Rect::from_min_size(to_screen(w_rect.min), w_rect.size() * zoom);

        let is_hovered_node = hovered_node_id == Some(nid);
        let is_selected_node = app.selected_node_id == Some(nid);

        if lod_chrome {
            let shadow_rect = s_rect.translate(Vec2::splat((2.0 * zoom).clamp(1.0, 3.5)));
            painter.rect_filled(shadow_rect, radius, palette.node_shadow);
        }

        painter.rect_filled(s_rect, radius, palette.node_fill);
        let border_stroke = if is_hovered_node || is_selected_node {
            Stroke::new(
                if is_selected_node { 1.8_f32 } else { 1.4_f32 },
                palette.accent_blue,
            )
        } else {
            Stroke::new(1.0_f32, palette.node_stroke)
        };
        painter.rect_stroke(s_rect, radius, border_stroke, StrokeKind::Inside);

        let row_h = if node.is_single_value {
            s_rect.height()
        } else {
            ROW_HEIGHT * zoom
        };
        if !lod_text || row_h < 7.5 {
            continue;
        }

        let node_clip = painter.with_clip_rect(s_rect.intersect(canvas_rect));

        for (idx, row) in node.rows.iter().enumerate() {
            let row_top = s_rect.min.y + (idx as f32) * row_h;
            let row_rect = Rect::from_min_size(
                Pos2::new(s_rect.min.x, row_top),
                Vec2::new(s_rect.width(), row_h),
            );

            let is_active = active_match
                .map(|m| m.node_id == nid && m.row_idx == idx)
                .unwrap_or(false);
            let is_matched = app.search_matched_rows.contains(&(nid, idx));
            if is_active {
                node_clip.rect_filled(row_rect, CornerRadius::ZERO, palette.search_active_bg);
                node_clip.rect_filled(
                    Rect::from_min_size(row_rect.min, Vec2::new(3.0 * zoom.max(0.8), row_h)),
                    CornerRadius::ZERO,
                    palette.search_active_bar,
                );
            } else if is_matched {
                node_clip.rect_filled(row_rect, CornerRadius::ZERO, palette.search_match_bg);
                node_clip.rect_filled(
                    Rect::from_min_size(row_rect.min, Vec2::new(3.0 * zoom.max(0.8), row_h)),
                    CornerRadius::ZERO,
                    palette.search_match_bar,
                );
            }

            if lod_chrome && !node.is_single_value && idx + 1 < node.rows.len() {
                let dy = row_top + row_h;
                node_clip.line_segment(
                    [
                        Pos2::new(s_rect.min.x + 1.0, dy),
                        Pos2::new(s_rect.max.x - 1.0, dy),
                    ],
                    Stroke::new(1.0_f32, palette.node_divider),
                );
            }

            let row_mid_y = row_top + row_h * 0.5;
            let mut cursor_x = s_rect.min.x + 10.0 * zoom;
            let is_collapsed = row
                .collapse_path
                .as_ref()
                .map(|p| app.collapsed_paths.contains(p))
                .unwrap_or(false);

            if let Some(cpath) = &row.collapse_path {
                let btn_sz = (14.0 * zoom).clamp(7.0, 22.0);
                if lod_chrome {
                    let btn_rect = Rect::from_center_size(
                        Pos2::new(cursor_x + btn_sz * 0.5, row_mid_y),
                        Vec2::splat(btn_sz),
                    );
                    let btn_hovered = hovered_collapse
                        .as_ref()
                        .map(|(hp, _)| hp == cpath)
                        .unwrap_or(false);
                    if btn_hovered {
                        node_clip.rect_filled(
                            btn_rect,
                            CornerRadius::same(3),
                            palette.node_divider,
                        );
                    }
                    node_clip.rect_stroke(
                        btn_rect,
                        CornerRadius::same(3),
                        Stroke::new(1.0_f32, palette.node_divider),
                        StrokeKind::Inside,
                    );
                    let ic = btn_rect.center();
                    let d = btn_sz * 0.25;
                    let icon_col = if btn_hovered {
                        palette.interactive_hover
                    } else {
                        palette.interactive_normal
                    };
                    node_clip.line_segment(
                        [Pos2::new(ic.x - d, ic.y), Pos2::new(ic.x + d, ic.y)],
                        Stroke::new(1.2_f32, icon_col),
                    );
                    if is_collapsed {
                        node_clip.line_segment(
                            [Pos2::new(ic.x, ic.y - d), Pos2::new(ic.x, ic.y + d)],
                            Stroke::new(1.2_f32, icon_col),
                        );
                    }
                }
                cursor_x += btn_sz + 6.0 * zoom;
            }

            if let Some(k) = &row.key {
                let k_galley = node_clip.layout_no_wrap(
                    format!("{k}: "),
                    mono_font.clone(),
                    palette.node_key,
                );
                let kw = k_galley.size().x;
                node_clip.galley(
                    Pos2::new(cursor_x, row_mid_y - k_galley.size().y * 0.5),
                    k_galley,
                    Color32::TRANSPARENT,
                );
                cursor_x += kw;
            }

            if let Some(swatch) = row.color_swatch {
                let sw = (12.0 * zoom).clamp(6.0, 18.0);
                let sw_rect = Rect::from_center_size(
                    Pos2::new(cursor_x + sw * 0.5, row_mid_y),
                    Vec2::splat(sw),
                );
                node_clip.rect_filled(sw_rect, CornerRadius::same(3), swatch);
                node_clip.rect_stroke(
                    sw_rect,
                    CornerRadius::same(3),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(128, 128, 128, 110)),
                    StrokeKind::Inside,
                );
                cursor_x += sw + 6.0 * zoom;
            }

            let val_text = if is_collapsed {
                match row.kind {
                    RowKind::Object { count } => format!("... {count} keys"),
                    RowKind::Array { count } => format!("... {count} items"),
                    _ => clip_value(&row.display_value, 80),
                }
            } else {
                clip_value(&row.display_value, 80)
            };

            let val_col = if is_collapsed {
                Color32::from_rgba_unmultiplied(
                    palette.node_value.r(),
                    palette.node_value.g(),
                    palette.node_value.b(),
                    175,
                )
            } else {
                match row.kind {
                    RowKind::Null => palette.node_null,
                    RowKind::Number => palette.node_integer,
                    RowKind::Bool(true) => palette.node_bool_true,
                    RowKind::Bool(false) => palette.node_bool_false,
                    RowKind::Object { .. } | RowKind::Array { .. } => palette.node_value,
                    RowKind::String => {
                        if row.is_url {
                            palette.accent_blue
                        } else {
                            palette.node_value
                        }
                    }
                }
            };

            let v_galley = node_clip.layout_no_wrap(val_text, mono_font.clone(), val_col);
            let v_pos = Pos2::new(cursor_x, row_mid_y - v_galley.size().y * 0.5);
            let v_size = v_galley.size();
            node_clip.galley(v_pos, v_galley, Color32::TRANSPARENT);
            if row.is_url && lod_chrome {
                let uy = v_pos.y + v_size.y - 1.0;
                node_clip.line_segment(
                    [Pos2::new(v_pos.x, uy), Pos2::new(v_pos.x + v_size.x, uy)],
                    Stroke::new(1.0_f32, val_col),
                );
            }
        }
    }

    // Handle clicks on canvas (collapse button > node card > edge)
    if canvas_resp.clicked() {
        if let Some((cpath, btn_screen_pos)) = hovered_collapse {
            app.toggle_collapse_path(cpath, Some(btn_screen_pos));
        } else if let Some(nid) = hovered_node_id {
            app.open_node_modal(nid);
        } else if let Some(target_id) = hovered_edge_target {
            app.focus_node(target_id, Some(1.0), true);
        } else if app.preferences_open {
            app.preferences_open = false;
        }
    }

    // 3. Top-right subtle performance & zoom pill
    draw_stats_pill(app, ui.ctx(), canvas_rect, palette);

    // 4. Interactive Minimap (bottom-left for larger graphs)
    draw_minimap(app, ui.ctx(), canvas_rect, palette);

    // 5. Bottom-center floating glass dock + optional Search bar + Preferences popup
    draw_floating_dock(app, ui.ctx(), canvas_rect, palette);

    // 6. Bottom-right local privacy shield badge
    draw_privacy_badge(ui.ctx(), canvas_rect, palette);
}

fn clip_value(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}...")
    } else {
        prefix
    }
}

fn screen_to_world(canvas_rect: Rect, pan: Vec2, zoom: f32, screen_pos: Pos2) -> Vec2 {
    (screen_pos - canvas_rect.center()) / zoom + pan
}

fn draw_grid(
    painter: &egui::Painter,
    rect: Rect,
    pan: Vec2,
    zoom: f32,
    palette: &ThemePalette,
    rulers_enabled: bool,
) {
    painter.rect_filled(rect, CornerRadius::ZERO, palette.grid_bg);
    if !rulers_enabled {
        return;
    }

    let center = rect.center();
    let minor_step = 20.0 * zoom;
    if minor_step >= 7.0 {
        let start_x = ((rect.min.x - center.x) / minor_step + pan.x / 20.0).floor() as i32;
        let end_x = ((rect.max.x - center.x) / minor_step + pan.x / 20.0).ceil() as i32;
        for ix in start_x..=end_x {
            let sx = center.x + ((ix as f32) * 20.0 - pan.x) * zoom;
            let col = if ix % 5 == 0 {
                palette.grid_primary
            } else {
                palette.grid_secondary
            };
            let w = if ix % 5 == 0 { 1.2_f32 } else { 1.0_f32 };
            painter.line_segment(
                [Pos2::new(sx, rect.min.y), Pos2::new(sx, rect.max.y)],
                Stroke::new(w, col),
            );
        }

        let start_y = ((rect.min.y - center.y) / minor_step + pan.y / 20.0).floor() as i32;
        let end_y = ((rect.max.y - center.y) / minor_step + pan.y / 20.0).ceil() as i32;
        for iy in start_y..=end_y {
            let sy = center.y + ((iy as f32) * 20.0 - pan.y) * zoom;
            let col = if iy % 5 == 0 {
                palette.grid_primary
            } else {
                palette.grid_secondary
            };
            let w = if iy % 5 == 0 { 1.2_f32 } else { 1.0_f32 };
            painter.line_segment(
                [Pos2::new(rect.min.x, sy), Pos2::new(rect.max.x, sy)],
                Stroke::new(w, col),
            );
        }
    } else {
        let major_step = 100.0 * zoom;
        if major_step >= 10.0 {
            let start_x = ((rect.min.x - center.x) / major_step + pan.x / 100.0).floor() as i32;
            let end_x = ((rect.max.x - center.x) / major_step + pan.x / 100.0).ceil() as i32;
            for ix in start_x..=end_x {
                let sx = center.x + ((ix as f32) * 100.0 - pan.x) * zoom;
                painter.line_segment(
                    [Pos2::new(sx, rect.min.y), Pos2::new(sx, rect.max.y)],
                    Stroke::new(1.0_f32, palette.grid_primary),
                );
            }
            let start_y = ((rect.min.y - center.y) / major_step + pan.y / 100.0).floor() as i32;
            let end_y = ((rect.max.y - center.y) / major_step + pan.y / 100.0).ceil() as i32;
            for iy in start_y..=end_y {
                let sy = center.y + ((iy as f32) * 100.0 - pan.y) * zoom;
                painter.line_segment(
                    [Pos2::new(rect.min.x, sy), Pos2::new(rect.max.x, sy)],
                    Stroke::new(1.0_f32, palette.grid_primary),
                );
            }
        }
    }
}

fn draw_stats_pill(app: &JsonGraphApp, ctx: &egui::Context, canvas_rect: Rect, palette: &ThemePalette) {
    if canvas_rect.width() < 260.0 {
        return;
    }
    let vis_count = app.layout.visible_nodes.len();
    let total_count = app.graph.nodes.len();
    let nodes_part = if vis_count < total_count {
        format!("{vis_count} / {total_count} nodes")
    } else {
        format!("{vis_count} nodes")
    };
    let busy_part = if app.parse_in_flight {
        " · Updating..."
    } else {
        ""
    };
    let summary = format!(
        "{nodes_part} · {} edges · {:.2} ms · {}%{busy_part}",
        app.layout.edges.len(),
        app.layout.layout_ms,
        (app.zoom * 100.0).round() as i32
    );

    let pos = Pos2::new(canvas_rect.max.x - 14.0, canvas_rect.min.y + 12.0);
    egui::Area::new(egui::Id::new("graph_stats_pill"))
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(pos)
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(palette.dock_bg)
                .stroke(Stroke::new(1.0_f32, palette.dock_border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(10, 5))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(summary)
                            .size(11.5)
                            .color(palette.interactive_normal),
                    );
                });
        });
}

fn draw_minimap(
    app: &mut JsonGraphApp,
    ctx: &egui::Context,
    canvas_rect: Rect,
    palette: &ThemePalette,
) {
    if !app.show_minimap
        || app.layout.visible_nodes.len() <= 12
        || canvas_rect.width() < 560.0
        || canvas_rect.height() < 320.0
    {
        return;
    }

    let bounds = app.layout.bounds;
    if !bounds.is_positive() {
        return;
    }

    let map_size = Vec2::new(158.0, 102.0);
    let anchor = Pos2::new(canvas_rect.min.x + 14.0, canvas_rect.max.y - 14.0);

    egui::Area::new(egui::Id::new("graph_minimap"))
        .pivot(egui::Align2::LEFT_BOTTOM)
        .fixed_pos(anchor)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(palette.dock_bg)
                .stroke(Stroke::new(1.0_f32, palette.dock_border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    let (map_rect, resp) =
                        ui.allocate_exact_size(map_size, Sense::click_and_drag());
                    let inner = map_rect.shrink(4.0);
                    let sx = inner.width() / bounds.width().max(1.0);
                    let sy = inner.height() / bounds.height().max(1.0);
                    let scale = sx.min(sy);
                    let scaled_size = bounds.size() * scale;
                    let origin = inner.center() - scaled_size * 0.5;

                    let painter = ui.painter_at(map_rect);
                    let vis_count = app.layout.visible_nodes.len();
                    let stride = (vis_count / 1200).max(1);
                    let node_col = Color32::from_rgba_unmultiplied(
                        palette.interactive_normal.r(),
                        palette.interactive_normal.g(),
                        palette.interactive_normal.b(),
                        120,
                    );
                    for &nid in app.layout.visible_nodes.iter().step_by(stride) {
                        if let Some(wr) = app.layout.rect_of(nid) {
                            let mr = Rect::from_min_size(
                                origin + (wr.min - bounds.min) * scale,
                                (wr.size() * scale).max(Vec2::splat(2.0)),
                            );
                            painter.rect_filled(mr, CornerRadius::same(1), node_col);
                        }
                    }

                    if let Some(vw) = app.current_viewport_world() {
                        let vr = Rect::from_min_size(
                            origin + (vw.min - bounds.min) * scale,
                            vw.size() * scale,
                        )
                        .intersect(map_rect);
                        if vr.is_positive() {
                            painter.rect_filled(
                                vr,
                                CornerRadius::same(2),
                                Color32::from_rgba_unmultiplied(59, 130, 246, 36),
                            );
                            painter.rect_stroke(
                                vr,
                                CornerRadius::same(2),
                                Stroke::new(1.2_f32, palette.accent_blue),
                                StrokeKind::Inside,
                            );
                        }
                    }

                    if resp.clicked() || resp.dragged() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            let world_target =
                                bounds.min + (pos - origin) / scale.max(0.0001);
                            app.pan = world_target.to_vec2();
                            app.target_pan = app.pan;
                            app.camera_animating = false;
                        }
                    }
                });
        });
}

fn draw_floating_dock(
    app: &mut JsonGraphApp,
    ctx: &egui::Context,
    canvas_rect: Rect,
    palette: &ThemePalette,
) {
    if canvas_rect.width() < 200.0 {
        return;
    }

    let dock_anchor = Pos2::new(canvas_rect.center().x, canvas_rect.max.y - 14.0);

    // Search bar above dock when open
    if app.search_open {
        let search_anchor = Pos2::new(canvas_rect.center().x, canvas_rect.max.y - 64.0);
        egui::Area::new(egui::Id::new("graph_search_bar"))
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(search_anchor)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(palette.dock_bg)
                    .stroke(Stroke::new(1.0_f32, palette.dock_border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_min_width(340.0);
                        ui.horizontal(|ui| {
                            let (srect, _) =
                                ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                            icons::draw_icon(
                                ui.painter(),
                                srect,
                                Icon::Search,
                                palette.interactive_normal,
                            );

                            let edit_resp = ui.add(
                                egui::TextEdit::singleline(&mut app.search_query)
                                    .desired_width(170.0)
                                    .hint_text("Search nodes...")
                                    .frame(false),
                            );
                            if app.search_focus_requested {
                                edit_resp.request_focus();
                                app.search_focus_requested = false;
                            }
                            if edit_resp.changed() {
                                app.recompute_search_matches(true);
                            }

                            if edit_resp.has_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                if ui.input(|i| i.modifiers.shift) {
                                    app.search_prev();
                                } else {
                                    app.search_next();
                                }
                            }

                            if !app.search_query.is_empty() {
                                let (txt, col) = if app.search_matches.is_empty() {
                                    ("No matches".to_string(), palette.text_danger)
                                } else {
                                    (
                                        format!(
                                            "{} / {}",
                                            app.search_active_idx + 1,
                                            app.search_matches.len()
                                        ),
                                        palette.interactive_normal,
                                    )
                                };
                                ui.label(egui::RichText::new(txt).size(11.5).color(col));
                            }

                            let nav_col = if app.search_matches.is_empty() {
                                Color32::from_rgba_unmultiplied(
                                    palette.interactive_normal.r(),
                                    palette.interactive_normal.g(),
                                    palette.interactive_normal.b(),
                                    70,
                                )
                            } else {
                                palette.interactive_normal
                            };

                            if icons::icon_button(
                                ui,
                                Icon::ChevronUp,
                                14.0,
                                nav_col,
                                palette.interactive_hover,
                                None,
                                "Previous match (Shift+Enter)",
                            )
                            .clicked()
                            {
                                app.search_prev();
                            }

                            if icons::icon_button(
                                ui,
                                Icon::ChevronDown,
                                14.0,
                                nav_col,
                                palette.interactive_hover,
                                None,
                                "Next match (Enter)",
                            )
                            .clicked()
                            {
                                app.search_next();
                            }

                            if icons::icon_button(
                                ui,
                                Icon::CloseX,
                                14.0,
                                palette.interactive_normal,
                                palette.interactive_hover,
                                None,
                                "Close search (Esc)",
                            )
                            .clicked()
                            {
                                app.search_open = false;
                                app.search_query.clear();
                                app.recompute_search_matches(false);
                            }
                        });
                    });
            });
    }

    // Preferences popup above dock when open
    if app.preferences_open {
        let pref_anchor = Pos2::new(canvas_rect.center().x + 150.0, canvas_rect.max.y - 64.0);
        egui::Area::new(egui::Id::new("graph_preferences_popup"))
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .fixed_pos(pref_anchor)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(palette.modal_bg)
                    .stroke(Stroke::new(1.0_f32, palette.dock_border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_width(215.0);
                        let theme_label = if app.dark_mode {
                            "Light Mode"
                        } else {
                            "Dark Mode"
                        };
                        if ui.button(theme_label).clicked() {
                            app.dark_mode = !app.dark_mode;
                        }
                        ui.checkbox(&mut app.zoom_on_scroll, "Zoom on Scroll");
                        ui.checkbox(&mut app.rulers_enabled, "Rulers Grid");
                        ui.checkbox(&mut app.show_minimap, "Show Minimap");
                        ui.separator();
                        ui.checkbox(
                            &mut app.partial_render_enabled,
                            "Auto-Collapse Large Graphs",
                        );
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Threshold:").size(11.5));
                            let current_lbl = if app.auto_collapse_threshold == 0 {
                                "Off".to_string()
                            } else {
                                app.auto_collapse_threshold.to_string()
                            };
                            egui::ComboBox::from_id_salt("auto_collapse_limit")
                                .width(80.0)
                                .selected_text(current_lbl)
                                .show_ui(ui, |ui| {
                                    for val in [500_usize, 1500, 5000, 15000, 0] {
                                        let lbl = if val == 0 {
                                            "Off".to_string()
                                        } else {
                                            val.to_string()
                                        };
                                        if ui
                                            .selectable_label(app.auto_collapse_threshold == val, lbl)
                                            .clicked()
                                        {
                                            app.auto_collapse_threshold = val;
                                        }
                                    }
                                });
                        });
                    });
            });
    }

    // Main control dock pill
    egui::Area::new(egui::Id::new("graph_control_dock"))
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(dock_anchor)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(palette.dock_bg)
                .stroke(Stroke::new(1.0_f32, palette.dock_border))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;

                        if icons::icon_button(
                            ui,
                            Icon::FocusRoot,
                            17.0,
                            palette.interactive_normal,
                            palette.interactive_hover,
                            None,
                            "Center first item (Shift+1)",
                        )
                        .clicked()
                        {
                            app.focus_root_node();
                        }

                        if icons::icon_button(
                            ui,
                            Icon::FitView,
                            17.0,
                            palette.interactive_normal,
                            palette.interactive_hover,
                            None,
                            "Fit to center (Shift+2)",
                        )
                        .clicked()
                        {
                            app.fit_view(true);
                        }

                        if icons::icon_button(
                            ui,
                            Icon::Minus,
                            16.0,
                            palette.interactive_normal,
                            palette.interactive_hover,
                            None,
                            "Zoom out (Ctrl+-)",
                        )
                        .clicked()
                        {
                            app.adjust_zoom_factor(0.8);
                        }

                        if icons::icon_button(
                            ui,
                            Icon::Plus,
                            16.0,
                            palette.interactive_normal,
                            palette.interactive_hover,
                            None,
                            "Zoom in (Ctrl++)",
                        )
                        .clicked()
                        {
                            app.adjust_zoom_factor(1.25);
                        }

                        draw_dock_divider(ui, palette);

                        if icons::icon_button(
                            ui,
                            Icon::DownloadImage,
                            17.0,
                            palette.interactive_normal,
                            palette.interactive_hover,
                            None,
                            "Export Image (Ctrl+S)",
                        )
                        .clicked()
                        {
                            app.active_modal = Some(crate::app::ActiveModal::Export);
                        }

                        if icons::icon_button(
                            ui,
                            Icon::Search,
                            17.0,
                            palette.interactive_normal,
                            palette.interactive_hover,
                            if app.search_open {
                                Some(Color32::from_rgba_unmultiplied(59, 130, 246, 55))
                            } else {
                                None
                            },
                            "Search nodes (Ctrl+F)",
                        )
                        .clicked()
                        {
                            app.search_open = !app.search_open;
                            if app.search_open {
                                app.search_focus_requested = true;
                            } else {
                                app.search_query.clear();
                                app.recompute_search_matches(false);
                            }
                        }

                        if icons::icon_button(
                            ui,
                            Icon::RotateLayout,
                            17.0,
                            palette.interactive_normal,
                            palette.interactive_hover,
                            None,
                            "Rotate layout direction (Ctrl+Shift+D)",
                        )
                        .clicked()
                        {
                            app.rotate_direction();
                        }

                        let has_collapsed = !app.collapsed_paths.is_empty();
                        let collapse_tip = if has_collapsed {
                            format!("Expand all ({} collapsed)", app.collapsed_paths.len())
                        } else {
                            "Collapse top-level containers".to_string()
                        };
                        if icons::icon_button(
                            ui,
                            if has_collapsed {
                                Icon::ExpandAll
                            } else {
                                Icon::CollapseAll
                            },
                            17.0,
                            palette.interactive_normal,
                            palette.interactive_hover,
                            None,
                            &collapse_tip,
                        )
                        .clicked()
                        {
                            if has_collapsed {
                                app.expand_all();
                            } else {
                                app.collapse_all();
                            }
                        }

                        draw_dock_divider(ui, palette);

                        if icons::icon_button(
                            ui,
                            Icon::Sliders,
                            17.0,
                            palette.interactive_normal,
                            palette.interactive_hover,
                            if app.preferences_open {
                                Some(Color32::from_rgba_unmultiplied(59, 130, 246, 55))
                            } else {
                                None
                            },
                            "Preferences",
                        )
                        .clicked()
                        {
                            app.preferences_open = !app.preferences_open;
                        }
                    });
                });
        });
}

fn draw_dock_divider(ui: &mut egui::Ui, palette: &ThemePalette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 20.0), egui::Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.center().x, rect.min.y + 2.0),
            Pos2::new(rect.center().x, rect.max.y - 2.0),
        ],
        Stroke::new(1.0_f32, palette.dock_border),
    );
}

fn draw_privacy_badge(ctx: &egui::Context, canvas_rect: Rect, palette: &ThemePalette) {
    if canvas_rect.width() < 120.0 {
        return;
    }
    let anchor = Pos2::new(canvas_rect.max.x - 14.0, canvas_rect.max.y - 14.0);
    egui::Area::new(egui::Id::new("privacy_badge"))
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(anchor)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(32.0), egui::Sense::hover());
            let bg = Color32::from_rgba_unmultiplied(
                palette.accent_teal.r(),
                palette.accent_teal.g(),
                palette.accent_teal.b(),
                38,
            );
            let border = Color32::from_rgba_unmultiplied(
                palette.accent_teal.r(),
                palette.accent_teal.g(),
                palette.accent_teal.b(),
                90,
            );
            ui.painter().circle_filled(rect.center(), 16.0, bg);
            ui.painter()
                .circle_stroke(rect.center(), 16.0, Stroke::new(1.0_f32, border));
            icons::draw_icon(
                ui.painter(),
                rect.shrink(7.0),
                Icon::ShieldCheck,
                palette.accent_teal,
            );
            resp.on_hover_text("All data is processed locally on your device.");
        });
}
