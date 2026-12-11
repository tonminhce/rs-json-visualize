use crate::app::{ActiveModal, AppMode, DocumentLoadState, JsonGraphApp, SearchMatch, ViewMode};
use crate::commands;
use crate::graph::{
    parser::{
        COLLAPSE_GUTTER_WIDTH, COLOR_PREVIEW_WIDTH, HEADER_HEIGHT, KEY_VALUE_GAP, NODE_PAD_X,
    },
    PathSegment, RowKind,
};
use crate::motion;
use crate::platform;
use crate::theme::{medium_font, ThemePalette, Tokens};
use crate::ui::{
    components,
    icons::{self, Icon},
    welcome,
};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

pub fn show(app: &mut JsonGraphApp, ui: &mut egui::Ui, palette: &ThemePalette) {
    let canvas_rect = ui.available_rect_before_wrap();
    app.last_canvas_rect = Some(canvas_rect);

    if app.needs_fit_on_next_rect && canvas_rect.width() > 20.0 && canvas_rect.height() > 20.0 {
        app.fit_view(false);
    }

    // Defer rendering empty state while Chrome/VS Code host finishes pushing first payload.
    if matches!(
        app.load_state,
        DocumentLoadState::AwaitingHost | DocumentLoadState::Preparing
    ) {
        let painter = ui.painter_at(canvas_rect);
        draw_grid(
            &painter,
            canvas_rect,
            app.pan,
            app.zoom,
            palette,
            app.rulers_enabled,
        );
        return;
    }

    // Empty / invalid document state inside graph canvas
    if app.text.trim().is_empty() || app.graph.nodes.is_empty() {
        let painter = ui.painter_at(canvas_rect);
        draw_grid(
            &painter,
            canvas_rect,
            app.pan,
            app.zoom,
            palette,
            app.rulers_enabled,
        );
        welcome::show_canvas_empty_state(app, ui, canvas_rect, palette);
        return;
    }

    // Pin collapsed disclosure button under cursor after relayout
    if let Some((path, old_screen_pos)) = app.pending_pin_collapse.take() {
        'outer: for &nid in &app.layout.visible_nodes {
            if let (Some(node), Some(rect)) = (app.graph.node(nid), app.layout.rect_of(nid)) {
                for (r_idx, row) in node.rows.iter().enumerate() {
                    if row.collapse_path.as_ref() == Some(&path) {
                        let btn_world = Pos2::new(
                            rect.min.x + NODE_PAD_X + 6.5,
                            node.row_center_y(rect, r_idx),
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

    // Frame-rate-independent camera damping
    if app.camera_animating {
        let dt = ui.input(|i| i.unstable_dt);
        let factor = motion::camera_step_factor(dt, app.reduced_motion);
        let pan_diff = app.target_pan - app.pan;
        let zoom_diff = app.target_zoom - app.zoom;
        if factor >= 0.999 || (pan_diff.length() < 0.45 && zoom_diff.abs() < 0.0018) {
            app.pan = app.target_pan;
            app.zoom = app.target_zoom;
            app.camera_animating = false;
        } else {
            app.pan += pan_diff * factor;
            app.zoom += zoom_diff * factor;
            ui.ctx().request_repaint();
        }
    }

    let min_zoom = app.min_zoom();
    if app.zoom < min_zoom {
        app.zoom = min_zoom;
        app.target_zoom = min_zoom;
    }

    let canvas_resp = ui.allocate_rect(canvas_rect, Sense::click_and_drag());
    let pointer_pos = ui.input(|i| i.pointer.hover_pos());
    let pointer_in_canvas = pointer_pos
        .map(|p| canvas_rect.contains(p))
        .unwrap_or(false);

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

    if pointer_in_canvas {
        let (scroll_delta, modifiers) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers));
        if scroll_delta != Vec2::ZERO {
            let speed_mult = if modifiers.alt { 1.65 } else { 1.0 };
            if modifiers.ctrl || modifiers.command || app.zoom_on_scroll {
                let zoom_factor = (1.0 + scroll_delta.y * 0.0028 * speed_mult).clamp(0.60, 1.65);
                let old_zoom = app.zoom;
                let new_zoom = (old_zoom * zoom_factor).clamp(min_zoom, 4.0);
                if let Some(p) = pointer_pos {
                    let world_before = screen_to_world(canvas_rect, app.pan, old_zoom, p);
                    app.zoom = new_zoom;
                    app.target_zoom = new_zoom;
                    let world_after = screen_to_world(canvas_rect, app.pan, new_zoom, p);
                    app.pan += world_before - world_after;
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
    let lod_tier = app.update_lod_tier(zoom);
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
                if lod_tier == 2 {
                    if let (Some(node), Some(w_rect)) =
                        (app.graph.node(nid), app.layout.rect_of(nid))
                    {
                        let s_rect =
                            Rect::from_min_size(to_screen(w_rect.min), w_rect.size() * zoom);
                        for (idx, row) in node.rows.iter().enumerate() {
                            if let Some(cpath) = &row.collapse_path {
                                let row_center =
                                    center.y + (node.row_center_y(w_rect, idx) - pan.y) * zoom;
                                let btn_center =
                                    Pos2::new(s_rect.min.x + (NODE_PAD_X + 6.5) * zoom, row_center);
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
                if let Some(e_idx) =
                    app.layout
                        .spatial
                        .hit_test_edge(world_p, &app.layout.edges, hit_radius_world)
                {
                    hovered_edge_idx = Some(e_idx);
                    hovered_edge_target = Some(app.layout.edges[e_idx].to);
                }
            }
        }
    }

    if hovered_collapse.is_some() || hovered_node_id.is_some() || hovered_edge_idx.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    // Spatial-indexed frustum culling using reusable scratch buffers (zero per-frame allocations)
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

    // 1. Draw culled edges with restrained contrast + lineage emphasis
    for &e_idx in &app.cull_edges_buf {
        let edge = &app.layout.edges[e_idx];
        let sp0 = to_screen(edge.p0);
        let sp1 = to_screen(edge.p1);
        let sp2 = to_screen(edge.p2);
        let sp3 = to_screen(edge.p3);

        let is_hovered = hovered_edge_idx == Some(e_idx);
        let is_lineage = app.selected_lineage_nodes.contains(&edge.from)
            && app.selected_lineage_nodes.contains(&edge.to);

        let stroke_col = if is_hovered {
            palette.edge_hover
        } else if is_lineage {
            palette.edge_emphasis
        } else {
            palette.edge_default
        };
        let stroke_w = if is_hovered {
            2.0 * zoom.clamp(0.75, 1.3)
        } else if is_lineage {
            1.65 * zoom.clamp(0.70, 1.25)
        } else {
            1.25 * zoom.clamp(0.65, 1.2)
        };

        painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
            [sp0, sp1, sp2, sp3],
            false,
            Color32::TRANSPARENT,
            Stroke::new(stroke_w, stroke_col),
        ));

        if lod_tier >= 1 && (is_hovered || is_lineage) {
            let dot_r = (2.6 * zoom).clamp(1.8, 3.4);
            painter.circle_filled(sp0, dot_r, stroke_col);
            painter.circle_filled(sp3, dot_r, stroke_col);
        }

        if let Some(lbl) = &edge.label {
            if is_hovered || is_lineage || zoom >= 0.72 {
                let lp = to_screen(edge.label_pos);
                let fsz = (10.5 * zoom).clamp(7.5, 13.5);
                let galley = painter.layout_no_wrap(
                    lbl.clone(),
                    FontId::proportional(fsz),
                    if is_hovered {
                        palette.text_primary
                    } else {
                        palette.text_muted
                    },
                );
                let bg_rect =
                    Rect::from_center_size(lp, galley.size() + Vec2::new(8.0 * zoom, 3.0 * zoom));
                painter.rect_filled(
                    bg_rect,
                    CornerRadius::same(Tokens::RADIUS_SM),
                    palette.canvas,
                );
                painter.galley(lp - galley.size() * 0.5, galley, Color32::TRANSPARENT);
            }
        }
    }

    // 2. Draw culled Precision Graphite nodes with LOD hysteresis
    let active_match: Option<&SearchMatch> = app.search_matches.get(app.search_active_idx);
    let mono_sz = (12.0 * zoom).clamp(6.5, 20.0);
    let mono_font = FontId::monospace(mono_sz);
    let header_title_font = medium_font((11.5 * zoom).clamp(7.0, 17.0));
    let header_meta_font = FontId::monospace((10.5 * zoom).clamp(6.5, 14.5));
    let radius = CornerRadius::same((Tokens::RADIUS_NODE as f32 * zoom).clamp(2.0, 8.0) as u8);

    for &nid in &app.cull_nodes_buf {
        let (Some(node), Some(w_rect)) = (app.graph.node(nid), app.layout.rect_of(nid)) else {
            continue;
        };
        let s_rect = Rect::from_min_size(to_screen(w_rect.min), w_rect.size() * zoom);

        let is_hovered = hovered_node_id == Some(nid);
        let is_selected = app.selected_node_id == Some(nid);
        let is_lineage = app.selected_lineage_nodes.contains(&nid);

        painter.rect_filled(s_rect, radius, palette.node_bg);

        if lod_tier == 0 {
            let stroke = if is_selected {
                Stroke::new(1.6_f32, palette.node_border_selected)
            } else if is_hovered {
                Stroke::new(1.2_f32, palette.node_border_hover)
            } else if is_lineage {
                Stroke::new(1.0_f32, palette.edge_emphasis)
            } else {
                Stroke::new(1.0_f32, palette.node_border)
            };
            painter.rect_stroke(s_rect, radius, stroke, StrokeKind::Inside);
            continue;
        }

        // Medium or High LOD: draw subtle top header band for structured nodes
        let node_clip = painter.with_clip_rect(s_rect.intersect(canvas_rect));
        if node.has_header() {
            let hdr_h = HEADER_HEIGHT * zoom;
            let hdr_rect = Rect::from_min_size(s_rect.min, Vec2::new(s_rect.width(), hdr_h));
            node_clip.rect_filled(
                hdr_rect,
                CornerRadius {
                    nw: radius.nw,
                    ne: radius.ne,
                    sw: 0,
                    se: 0,
                },
                palette.node_header_bg,
            );
            let div_y = s_rect.min.y + hdr_h;
            node_clip.line_segment(
                [
                    Pos2::new(s_rect.min.x + 1.0, div_y),
                    Pos2::new(s_rect.max.x - 1.0, div_y),
                ],
                Stroke::new(1.0_f32, palette.node_divider),
            );

            let cnt_txt = if node.rows.len() == 1 {
                "1 key".to_string()
            } else {
                format!("{} keys", node.rows.len())
            };
            let cnt_galley =
                node_clip.layout_no_wrap(cnt_txt, header_meta_font.clone(), palette.text_muted);
            let title_galley = node_clip.layout_no_wrap(
                node.title.clone(),
                header_title_font.clone(),
                if is_selected {
                    palette.text_primary
                } else {
                    palette.text_secondary
                },
            );
            let pad_x = NODE_PAD_X * zoom;
            let inner_w = (s_rect.width() - pad_x * 2.0).max(0.0);
            let show_key_count =
                inner_w >= title_galley.size().x + cnt_galley.size().x + 10.0 * zoom;
            let title_max_x = if show_key_count {
                let cnt_x = s_rect.max.x - pad_x - cnt_galley.size().x;
                node_clip.galley(
                    Pos2::new(cnt_x, s_rect.min.y + (hdr_h - cnt_galley.size().y) * 0.5),
                    cnt_galley,
                    Color32::TRANSPARENT,
                );
                (cnt_x - 6.0 * zoom).max(s_rect.min.x + 10.0)
            } else {
                s_rect.max.x - pad_x
            };

            let title_clip = node_clip.with_clip_rect(
                Rect::from_min_max(
                    Pos2::new(s_rect.min.x, s_rect.min.y),
                    Pos2::new(title_max_x, div_y),
                )
                .intersect(canvas_rect),
            );
            title_clip.galley(
                Pos2::new(
                    s_rect.min.x + pad_x,
                    s_rect.min.y + (hdr_h - title_galley.size().y) * 0.5,
                ),
                title_galley,
                Color32::TRANSPARENT,
            );
        }

        if lod_tier == 1 {
            // Medium zoom: concise summary inside single-value cards
            if !node.has_header() {
                if let Some(first) = node.rows.first() {
                    let g = node_clip.layout_no_wrap(
                        clip_value(&first.display_value, 24),
                        header_meta_font.clone(),
                        palette.text_muted,
                    );
                    node_clip.galley(s_rect.center() - g.size() * 0.5, g, Color32::TRANSPARENT);
                }
            }
            let border = if is_selected {
                Stroke::new(1.6_f32, palette.node_border_selected)
            } else if is_hovered {
                Stroke::new(1.2_f32, palette.node_border_hover)
            } else {
                Stroke::new(1.0_f32, palette.node_border)
            };
            painter.rect_stroke(s_rect, radius, border, StrokeKind::Inside);
            continue;
        }

        // High LOD: full aligned rows, disclosure boxes, color swatches, search highlights
        let gutter_x = s_rect.min.x + NODE_PAD_X * zoom;
        let key_start_x = gutter_x
            + if node.has_collapse_gutter {
                COLLAPSE_GUTTER_WIDTH * zoom
            } else {
                0.0
            };

        for (idx, row) in node.rows.iter().enumerate() {
            let row_top = center.y + (node.row_top_y(w_rect, idx) - pan.y) * zoom;
            let row_h = if node.is_single_value {
                s_rect.height()
            } else {
                crate::graph::parser::ROW_HEIGHT * zoom
            };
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
                    Rect::from_min_size(row_rect.min, Vec2::new(2.5 * zoom.max(0.8), row_h)),
                    CornerRadius::ZERO,
                    palette.search_match_bar,
                );
            }

            if !node.is_single_value && idx + 1 < node.rows.len() {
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
            let is_collapsed = row
                .collapse_path
                .as_ref()
                .map(|p| app.collapsed_paths.contains(p))
                .unwrap_or(false);

            if let Some(cpath) = &row.collapse_path {
                let btn_sz = (13.0 * zoom).clamp(7.0, 18.0);
                let btn_rect = Rect::from_center_size(
                    Pos2::new(gutter_x + 6.5 * zoom, row_mid_y),
                    Vec2::splat(btn_sz),
                );
                let btn_hovered = hovered_collapse
                    .as_ref()
                    .map(|(hp, _)| hp == cpath)
                    .unwrap_or(false);
                node_clip.rect_filled(
                    btn_rect,
                    CornerRadius::same(3),
                    if btn_hovered {
                        palette.surface_active
                    } else {
                        palette.surface_elevated
                    },
                );
                node_clip.rect_stroke(
                    btn_rect,
                    CornerRadius::same(3),
                    Stroke::new(
                        1.0_f32,
                        if btn_hovered {
                            palette.accent
                        } else {
                            palette.border_default
                        },
                    ),
                    StrokeKind::Inside,
                );
                let ic = btn_rect.center();
                let d = btn_sz * 0.25;
                let icon_col = if btn_hovered {
                    palette.text_primary
                } else {
                    palette.text_secondary
                };
                node_clip.line_segment(
                    [Pos2::new(ic.x - d, ic.y), Pos2::new(ic.x + d, ic.y)],
                    Stroke::new(1.15_f32, icon_col),
                );
                if is_collapsed {
                    node_clip.line_segment(
                        [Pos2::new(ic.x, ic.y - d), Pos2::new(ic.x, ic.y + d)],
                        Stroke::new(1.15_f32, icon_col),
                    );
                }
            }

            let mut val_x = if node.is_single_value && row.collapse_path.is_some() {
                gutter_x + COLLAPSE_GUTTER_WIDTH * zoom
            } else {
                key_start_x
            };

            if let Some(k) = &row.key {
                let k_galley =
                    node_clip.layout_no_wrap(k.clone(), mono_font.clone(), palette.syn_key);
                let kw = k_galley.size().x;
                node_clip.galley(
                    Pos2::new(key_start_x, row_mid_y - k_galley.size().y * 0.5),
                    k_galley,
                    Color32::TRANSPARENT,
                );
                val_x = key_start_x + (node.key_col_width * zoom).max(kw + KEY_VALUE_GAP * zoom);
            }

            if let Some(swatch) = row.color_swatch {
                let sw = (11.0 * zoom).clamp(6.0, 16.0);
                let sw_rect =
                    Rect::from_center_size(Pos2::new(val_x + sw * 0.5, row_mid_y), Vec2::splat(sw));
                node_clip.rect_filled(sw_rect, CornerRadius::same(3), swatch);
                node_clip.rect_stroke(
                    sw_rect,
                    CornerRadius::same(3),
                    Stroke::new(1.0_f32, palette.border_strong),
                    StrokeKind::Inside,
                );
                val_x += COLOR_PREVIEW_WIDTH * zoom;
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
                palette.text_muted
            } else {
                match row.kind {
                    RowKind::Null => palette.syn_null,
                    RowKind::Number => palette.syn_number,
                    RowKind::Bool(_) => palette.syn_bool,
                    RowKind::Object { .. } | RowKind::Array { .. } => palette.text_muted,
                    RowKind::String => {
                        if row.is_url {
                            palette.accent
                        } else {
                            palette.syn_string
                        }
                    }
                }
            };

            let v_galley = node_clip.layout_no_wrap(val_text, mono_font.clone(), val_col);
            let v_pos = Pos2::new(val_x, row_mid_y - v_galley.size().y * 0.5);
            let v_size = v_galley.size();
            node_clip.galley(v_pos, v_galley, Color32::TRANSPARENT);
            if row.is_url {
                let uy = v_pos.y + v_size.y - 1.0;
                node_clip.line_segment(
                    [Pos2::new(v_pos.x, uy), Pos2::new(v_pos.x + v_size.x, uy)],
                    Stroke::new(1.0_f32, val_col),
                );
            }
        }

        // Crisp border rendered last on top of divider edges
        let border_stroke = if is_selected {
            Stroke::new(1.6_f32, palette.node_border_selected)
        } else if is_hovered {
            Stroke::new(1.25_f32, palette.node_border_hover)
        } else if is_lineage {
            Stroke::new(1.0_f32, palette.edge_emphasis)
        } else {
            Stroke::new(1.0_f32, palette.node_border)
        };
        painter.rect_stroke(s_rect, radius, border_stroke, StrokeKind::Inside);
    }

    // Handle hovered truncated row tooltip (only inspects the single hovered node)
    if lod_tier == 2 {
        if let (Some(nid), Some(ptr)) = (hovered_node_id, pointer_pos) {
            if hovered_collapse.is_none() && !canvas_resp.dragged() {
                if let (Some(node), Some(w_rect)) = (app.graph.node(nid), app.layout.rect_of(nid)) {
                    let s_rect = Rect::from_min_size(to_screen(w_rect.min), w_rect.size() * zoom);
                    for (idx, row) in node.rows.iter().enumerate() {
                        let row_top = center.y + (node.row_top_y(w_rect, idx) - pan.y) * zoom;
                        let row_h = if node.is_single_value {
                            s_rect.height()
                        } else {
                            crate::graph::parser::ROW_HEIGHT * zoom
                        };
                        let row_rect = Rect::from_min_size(
                            Pos2::new(s_rect.min.x, row_top),
                            Vec2::new(s_rect.width(), row_h),
                        );
                        if row_rect.contains(ptr) && row.display_value.chars().count() > 48 {
                            let full: String = row.display_value.chars().take(600).collect();
                            let truncated = row.display_value.chars().count() > 600;
                            egui::show_tooltip_at_pointer(
                                ui.ctx(),
                                ui.layer_id(),
                                egui::Id::new("node_row_full_tip"),
                                |ui| {
                                    ui.set_max_width(360.0);
                                    if let Some(k) = &row.key {
                                        ui.label(
                                            egui::RichText::new(k)
                                                .font(FontId::monospace(Tokens::FONT_META))
                                                .color(palette.syn_key),
                                        );
                                    }
                                    ui.label(
                                        egui::RichText::new(if truncated {
                                            format!("{full}...")
                                        } else {
                                            full
                                        })
                                        .font(FontId::monospace(Tokens::FONT_META))
                                        .color(palette.text_primary),
                                    );
                                    ui.label(
                                        egui::RichText::new(
                                            "Click node to inspect or copy full value",
                                        )
                                        .font(FontId::proportional(10.5))
                                        .color(palette.text_muted),
                                    );
                                },
                            );
                            break;
                        }
                    }
                }
            }
        }
    }

    // Handle clicks & double clicks on canvas
    if canvas_resp.double_clicked() {
        if let Some(nid) = hovered_node_id {
            app.focus_node(nid, Some(1.0), true);
        }
    } else if canvas_resp.clicked() {
        if let Some((cpath, btn_screen_pos)) = hovered_collapse {
            app.toggle_collapse_path(cpath, Some(btn_screen_pos));
        } else if let Some(nid) = hovered_node_id {
            app.select_node(Some(nid), true);
        } else if let Some(target_id) = hovered_edge_target {
            app.select_node(Some(target_id), app.inspector_open);
            app.focus_node(target_id, Some(1.0), true);
        } else if app.preferences_open {
            app.preferences_open = false;
        }
    }

    // 3. Breadcrumb navigation for currently selected node
    draw_breadcrumbs(app, ui.ctx(), canvas_rect, palette);

    // 4. Compact telemetry pill ONLY when status bar is hidden (EmbeddedWidget)
    if !app.host_profile.has_status_bar() {
        draw_widget_stats_pill(app, ui.ctx(), canvas_rect, palette);
    }

    // 5. Interactive Minimap (bottom-left for larger graphs)
    draw_minimap(app, ui.ctx(), canvas_rect, palette);

    // 6. Bottom-center compact canvas dock + Search bar + Preferences popup
    draw_canvas_dock(app, ui.ctx(), canvas_rect, palette);
}

fn draw_breadcrumbs(
    app: &mut JsonGraphApp,
    ctx: &egui::Context,
    canvas_rect: Rect,
    palette: &ThemePalette,
) {
    if canvas_rect.width() < 260.0 {
        return;
    }
    let Some(sel_id) = app.selected_node_id else {
        return;
    };
    let Some(node) = app.graph.node(sel_id) else {
        return;
    };

    let mut segments: Vec<(String, Vec<PathSegment>)> = Vec::with_capacity(node.path.len() + 1);
    segments.push(("$".to_string(), Vec::new()));
    let mut acc = Vec::with_capacity(node.path.len());
    for seg in &node.path {
        acc.push(seg.clone());
        let lbl = match seg {
            PathSegment::Key(k) => clip_value(k, 18),
            PathSegment::Index(i) => format!("[{i}]"),
        };
        segments.push((lbl, acc.clone()));
    }
    let max_segs = if canvas_rect.width() < 520.0 { 3 } else { 6 };
    if segments.len() > max_segs {
        let len = segments.len();
        let mut trimmed = vec![segments[0].clone()];
        trimmed.extend_from_slice(&segments[len - (max_segs - 1)..]);
        segments = trimmed;
    }

    let pos = Pos2::new(
        canvas_rect.min.x + Tokens::SPACE_MD,
        canvas_rect.min.y + 10.0,
    );
    let mut target_path = None;
    egui::Area::new(egui::Id::new("graph_breadcrumbs"))
        .fixed_pos(pos)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            target_path = components::breadcrumb_bar(ui, &segments, palette);
        });
    if let Some(p) = target_path {
        app.select_by_path(&p, app.inspector_open, true);
    }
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
    painter.rect_filled(rect, CornerRadius::ZERO, palette.canvas);
    if !rulers_enabled {
        return;
    }

    let center = rect.center();
    let minor_step = 24.0 * zoom;
    if minor_step >= 9.0 {
        let start_x = ((rect.min.x - center.x) / minor_step + pan.x / 24.0).floor() as i32;
        let end_x = ((rect.max.x - center.x) / minor_step + pan.x / 24.0).ceil() as i32;
        for ix in start_x..=end_x {
            let sx = center.x + ((ix as f32) * 24.0 - pan.x) * zoom;
            let col = if ix % 4 == 0 {
                palette.grid_major
            } else {
                palette.grid_minor
            };
            painter.line_segment(
                [Pos2::new(sx, rect.min.y), Pos2::new(sx, rect.max.y)],
                Stroke::new(1.0_f32, col),
            );
        }

        let start_y = ((rect.min.y - center.y) / minor_step + pan.y / 24.0).floor() as i32;
        let end_y = ((rect.max.y - center.y) / minor_step + pan.y / 24.0).ceil() as i32;
        for iy in start_y..=end_y {
            let sy = center.y + ((iy as f32) * 24.0 - pan.y) * zoom;
            let col = if iy % 4 == 0 {
                palette.grid_major
            } else {
                palette.grid_minor
            };
            painter.line_segment(
                [Pos2::new(rect.min.x, sy), Pos2::new(rect.max.x, sy)],
                Stroke::new(1.0_f32, col),
            );
        }
    } else {
        let major_step = 96.0 * zoom;
        if major_step >= 10.0 {
            let start_x = ((rect.min.x - center.x) / major_step + pan.x / 96.0).floor() as i32;
            let end_x = ((rect.max.x - center.x) / major_step + pan.x / 96.0).ceil() as i32;
            for ix in start_x..=end_x {
                let sx = center.x + ((ix as f32) * 96.0 - pan.x) * zoom;
                painter.line_segment(
                    [Pos2::new(sx, rect.min.y), Pos2::new(sx, rect.max.y)],
                    Stroke::new(1.0_f32, palette.grid_major),
                );
            }
            let start_y = ((rect.min.y - center.y) / major_step + pan.y / 96.0).floor() as i32;
            let end_y = ((rect.max.y - center.y) / major_step + pan.y / 96.0).ceil() as i32;
            for iy in start_y..=end_y {
                let sy = center.y + ((iy as f32) * 96.0 - pan.y) * zoom;
                painter.line_segment(
                    [Pos2::new(rect.min.x, sy), Pos2::new(rect.max.x, sy)],
                    Stroke::new(1.0_f32, palette.grid_major),
                );
            }
        }
    }
}

fn draw_widget_stats_pill(
    app: &JsonGraphApp,
    ctx: &egui::Context,
    canvas_rect: Rect,
    palette: &ThemePalette,
) {
    if canvas_rect.width() < 260.0 {
        return;
    }
    let vis_count = app.layout.visible_nodes.len();
    let total_count = app.graph.nodes.len();
    let nodes_part = if vis_count < total_count {
        format!("{vis_count}/{total_count} nodes")
    } else {
        format!("{vis_count} nodes")
    };
    let summary = format!(
        "{nodes_part} · {} edges · {:.2} ms · {}%",
        app.layout.edges.len(),
        app.layout.layout_ms,
        (app.zoom * 100.0).round() as i32
    );

    let pos = Pos2::new(
        canvas_rect.max.x - Tokens::SPACE_MD,
        canvas_rect.min.y + 10.0,
    );
    egui::Area::new(egui::Id::new("widget_stats_pill"))
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(pos)
        .order(egui::Order::Middle)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(palette.surface)
                .stroke(Stroke::new(1.0_f32, palette.border_default))
                .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(summary)
                            .font(FontId::monospace(Tokens::FONT_META))
                            .color(palette.text_muted),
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

    let map_size = Vec2::new(148.0, 94.0);
    let anchor = Pos2::new(
        canvas_rect.min.x + Tokens::SPACE_MD,
        canvas_rect.max.y - Tokens::SPACE_MD,
    );

    egui::Area::new(egui::Id::new("graph_minimap"))
        .pivot(egui::Align2::LEFT_BOTTOM)
        .fixed_pos(anchor)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(palette.surface)
                .stroke(Stroke::new(1.0_f32, palette.border_default))
                .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
                .inner_margin(egui::Margin::same(5))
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
                    for &nid in app.layout.visible_nodes.iter().step_by(stride) {
                        if let Some(wr) = app.layout.rect_of(nid) {
                            let mr = Rect::from_min_size(
                                origin + (wr.min - bounds.min) * scale,
                                (wr.size() * scale).max(Vec2::splat(2.0)),
                            );
                            painter.rect_filled(mr, CornerRadius::same(1), palette.border_strong);
                        }
                    }

                    if let Some(vw) = app.current_viewport_world() {
                        let vr = Rect::from_min_size(
                            origin + (vw.min - bounds.min) * scale,
                            vw.size() * scale,
                        )
                        .intersect(map_rect);
                        if vr.is_positive() {
                            painter.rect_filled(vr, CornerRadius::same(2), palette.accent_subtle);
                            painter.rect_stroke(
                                vr,
                                CornerRadius::same(2),
                                Stroke::new(1.0_f32, palette.accent),
                                StrokeKind::Inside,
                            );
                        }
                    }

                    if let Some(sel_id) = app.selected_node_id {
                        if let Some(sr) = app.layout.rect_of(sel_id) {
                            let mr = Rect::from_min_size(
                                origin + (sr.min - bounds.min) * scale,
                                (sr.size() * scale).max(Vec2::splat(3.5)),
                            );
                            painter.rect_filled(mr, CornerRadius::same(1), palette.accent);
                        }
                    }

                    if resp.clicked() || resp.dragged() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            let world_target = bounds.min + (pos - origin) / scale.max(0.0001);
                            app.pan = world_target.to_vec2();
                            app.target_pan = app.pan;
                            app.camera_animating = false;
                        }
                    }
                });
        });
}

fn draw_canvas_dock(
    app: &mut JsonGraphApp,
    ctx: &egui::Context,
    canvas_rect: Rect,
    palette: &ThemePalette,
) {
    if canvas_rect.width() < 240.0 {
        return;
    }

    let dock_anchor = Pos2::new(canvas_rect.center().x, canvas_rect.max.y - Tokens::SPACE_MD);

    // Search bar positioned above canvas dock
    if app.search_open {
        let search_anchor = Pos2::new(canvas_rect.center().x, canvas_rect.max.y - 54.0);
        egui::Area::new(egui::Id::new("graph_search_bar"))
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(search_anchor)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.0_f32, palette.border_strong))
                    .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.set_min_width(330.0);
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_height(Tokens::H_CONTROL_SM);
                            ui.spacing_mut().item_spacing.x = 4.0;

                            let (srect, _) = ui
                                .allocate_exact_size(Vec2::splat(Tokens::ICON_XS), Sense::hover());
                            icons::draw_icon(ui.painter(), srect, Icon::Search, palette.text_muted);

                            let edit_resp = ui.add(
                                egui::TextEdit::singleline(&mut app.search_query)
                                    .desired_width(172.0)
                                    .hint_text("Filter nodes...")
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
                                    ("0".to_string(), palette.error)
                                } else {
                                    (
                                        format!(
                                            "{}/{}",
                                            app.search_active_idx + 1,
                                            app.search_matches.len()
                                        ),
                                        palette.text_muted,
                                    )
                                };
                                ui.label(
                                    egui::RichText::new(txt)
                                        .font(FontId::monospace(Tokens::FONT_META))
                                        .color(col),
                                );
                            }

                            let has_matches = !app.search_matches.is_empty();
                            if components::icon_button(
                                ui,
                                Icon::ChevronUp,
                                Tokens::ICON_XS,
                                false,
                                has_matches,
                                palette,
                                app.reduced_motion,
                                "Previous match (Shift+Enter)",
                            )
                            .clicked()
                            {
                                app.search_prev();
                            }

                            if components::icon_button(
                                ui,
                                Icon::ChevronDown,
                                Tokens::ICON_XS,
                                false,
                                has_matches,
                                palette,
                                app.reduced_motion,
                                "Next match (Enter)",
                            )
                            .clicked()
                            {
                                app.search_next();
                            }

                            if components::icon_button(
                                ui,
                                Icon::CloseX,
                                Tokens::ICON_XS,
                                false,
                                true,
                                palette,
                                app.reduced_motion,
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

    let compact_dock = canvas_rect.width() < 520.0;

    // Preferences & compact actions popover
    if app.preferences_open {
        let pref_x = (canvas_rect.center().x + 155.0).min(canvas_rect.max.x - 10.0);
        let pref_anchor = Pos2::new(pref_x, canvas_rect.max.y - 54.0);
        egui::Area::new(egui::Id::new("graph_preferences_popup"))
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .fixed_pos(pref_anchor)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.0_f32, palette.border_strong))
                    .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        let inner_w = 236.0_f32;
                        ui.set_width(inner_w);
                        ui.label(
                            egui::RichText::new("Canvas Preferences")
                                .font(medium_font(Tokens::FONT_SM))
                                .color(palette.text_primary),
                        );
                        ui.add_space(6.0);
                        ui.checkbox(&mut app.dark_mode, "Dark Theme (Precision Graphite)");
                        ui.checkbox(&mut app.zoom_on_scroll, "Zoom on Scroll Wheel");
                        ui.checkbox(&mut app.rulers_enabled, "Background Grid");
                        ui.checkbox(&mut app.show_minimap, "Show Minimap");
                        ui.checkbox(&mut app.reduced_motion, "Reduced Motion");
                        ui.add_space(4.0);
                        components::divider_h(ui, palette);
                        ui.add_space(4.0);
                        ui.checkbox(
                            &mut app.partial_render_enabled,
                            "Auto-Collapse Large Graphs",
                        );
                        ui.add_space(2.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(inner_w, Tokens::H_CONTROL_SM),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.label(
                                    egui::RichText::new("Threshold:")
                                        .size(Tokens::FONT_META)
                                        .color(palette.text_secondary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().interact_size.y = Tokens::H_CONTROL_SM;
                                        let current_lbl = if app.auto_collapse_threshold == 0 {
                                            "Off".to_string()
                                        } else {
                                            app.auto_collapse_threshold.to_string()
                                        };
                                        egui::ComboBox::from_id_salt("auto_collapse_limit")
                                            .width(86.0)
                                            .selected_text(current_lbl)
                                            .show_ui(ui, |ui| {
                                                for val in [500_usize, 1500, 5000, 15000, 0] {
                                                    let lbl = if val == 0 {
                                                        "Off".to_string()
                                                    } else {
                                                        val.to_string()
                                                    };
                                                    if ui
                                                        .selectable_label(
                                                            app.auto_collapse_threshold == val,
                                                            lbl,
                                                        )
                                                        .clicked()
                                                    {
                                                        app.auto_collapse_threshold = val;
                                                    }
                                                }
                                            });
                                    },
                                );
                            },
                        );
                        if compact_dock {
                            ui.add_space(6.0);
                            components::divider_h(ui, palette);
                            ui.add_space(6.0);
                            let gap = 6.0_f32;
                            let half_w = ((inner_w - gap) * 0.5).floor();
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                if components::secondary_button_sized(
                                    ui,
                                    "Focus Root",
                                    half_w,
                                    true,
                                    palette,
                                )
                                .clicked()
                                {
                                    app.focus_root_node();
                                    app.preferences_open = false;
                                }
                                if components::secondary_button_sized(
                                    ui, "Rotate", half_w, true, palette,
                                )
                                .clicked()
                                {
                                    app.rotate_direction();
                                }
                            });
                            ui.add_space(6.0);
                            let has_collapsed = !app.collapsed_paths.is_empty();
                            if components::secondary_button_full(
                                ui,
                                if has_collapsed {
                                    "Expand All"
                                } else {
                                    "Collapse Subtrees"
                                },
                                true,
                                palette,
                            )
                            .clicked()
                            {
                                if has_collapsed {
                                    app.expand_all();
                                } else {
                                    app.collapse_all();
                                }
                            }
                            if app.app_mode == AppMode::Widget {
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    if components::secondary_button_sized(
                                        ui,
                                        "Tree View",
                                        half_w,
                                        true,
                                        palette,
                                    )
                                    .clicked()
                                    {
                                        commands::execute(app, commands::AppCommand::TreeView, ctx);
                                        app.preferences_open = false;
                                    }
                                    if components::secondary_button_sized(
                                        ui, "Export", half_w, true, palette,
                                    )
                                    .clicked()
                                    {
                                        app.preferences_open = false;
                                        commands::execute(
                                            app,
                                            commands::AppCommand::ExportImage,
                                            ctx,
                                        );
                                    }
                                });
                            }
                        }
                        if app.host_profile.has_source_editor() {
                            ui.add_space(6.0);
                            if components::secondary_button_full(
                                ui,
                                "Replay Welcome Intro",
                                true,
                                palette,
                            )
                            .clicked()
                            {
                                app.preferences_open = false;
                                app.intro.trigger();
                            }
                        }
                    });
            });
    }

    // Main control bar
    egui::Area::new(egui::Id::new("graph_control_dock"))
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(dock_anchor)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(palette.surface)
                .stroke(Stroke::new(1.0_f32, palette.border_default))
                .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
                .inner_margin(egui::Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_height(28.0);
                        ui.spacing_mut().item_spacing.x = 2.0;

                        if !compact_dock
                            && components::icon_button_sized(
                                ui,
                                Icon::FocusRoot,
                                Tokens::ICON_SM,
                                28.0,
                                false,
                                true,
                                palette,
                                app.reduced_motion,
                                "Focus root node (Shift+1)",
                            )
                            .clicked()
                        {
                            app.focus_root_node();
                        }

                        if components::icon_button_sized(
                            ui,
                            Icon::FitView,
                            Tokens::ICON_SM,
                            28.0,
                            false,
                            true,
                            palette,
                            app.reduced_motion,
                            "Fit entire graph (Shift+2)",
                        )
                        .clicked()
                        {
                            app.fit_view(true);
                        }

                        if components::icon_button_sized(
                            ui,
                            Icon::Minus,
                            Tokens::ICON_XS,
                            28.0,
                            false,
                            true,
                            palette,
                            app.reduced_motion,
                            "Zoom out",
                        )
                        .clicked()
                        {
                            app.adjust_zoom_factor(0.8);
                        }

                        // Clickable zoom readout button (resets to 100%)
                        let zoom_lbl = format!("{}%", (app.zoom * 100.0).round() as i32);
                        let (z_rect, z_resp) =
                            ui.allocate_exact_size(Vec2::new(44.0, 28.0), Sense::click());
                        if z_resp.hovered() {
                            ui.painter().rect_filled(
                                z_rect,
                                CornerRadius::same(Tokens::RADIUS_SM),
                                palette.surface_hover,
                            );
                        }
                        ui.painter().text(
                            z_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            zoom_lbl,
                            FontId::monospace(Tokens::FONT_META),
                            if z_resp.hovered() {
                                palette.text_primary
                            } else {
                                palette.text_secondary
                            },
                        );
                        if z_resp.on_hover_text("Reset zoom to 100%").clicked() {
                            app.target_zoom = 1.0;
                            app.camera_animating = true;
                        }

                        if components::icon_button_sized(
                            ui,
                            Icon::Plus,
                            Tokens::ICON_XS,
                            28.0,
                            false,
                            true,
                            palette,
                            app.reduced_motion,
                            "Zoom in",
                        )
                        .clicked()
                        {
                            app.adjust_zoom_factor(1.25);
                        }

                        components::divider_v(ui, palette, 18.0);

                        if components::icon_button_sized(
                            ui,
                            Icon::Search,
                            Tokens::ICON_SM,
                            28.0,
                            app.search_open,
                            true,
                            palette,
                            app.reduced_motion,
                            "Search nodes",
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

                        if !compact_dock
                            && components::icon_button_sized(
                                ui,
                                Icon::RotateLayout,
                                Tokens::ICON_SM,
                                28.0,
                                false,
                                true,
                                palette,
                                app.reduced_motion,
                                "Rotate layout direction",
                            )
                            .clicked()
                        {
                            app.rotate_direction();
                        }

                        if !compact_dock {
                            let has_collapsed = !app.collapsed_paths.is_empty();
                            let collapse_tip = if has_collapsed {
                                format!("Expand all ({} collapsed)", app.collapsed_paths.len())
                            } else {
                                "Collapse top-level containers".to_string()
                            };
                            if components::icon_button_sized(
                                ui,
                                if has_collapsed {
                                    Icon::ExpandAll
                                } else {
                                    Icon::CollapseAll
                                },
                                Tokens::ICON_SM,
                                28.0,
                                has_collapsed,
                                true,
                                palette,
                                app.reduced_motion,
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
                        }

                        // Widget / Extension-only essential actions since top bar is hidden
                        if app.app_mode == AppMode::Widget {
                            if !compact_dock {
                                components::divider_v(ui, palette, 18.0);
                                if components::icon_button_sized(
                                    ui,
                                    Icon::TreeView,
                                    Tokens::ICON_SM,
                                    28.0,
                                    app.view_mode == ViewMode::Tree,
                                    true,
                                    palette,
                                    app.reduced_motion,
                                    "Switch to Tree View",
                                )
                                .clicked()
                                {
                                    commands::execute(app, commands::AppCommand::TreeView, ctx);
                                }
                                if components::icon_button_sized(
                                    ui,
                                    Icon::DownloadImage,
                                    Tokens::ICON_SM,
                                    28.0,
                                    app.active_modal == Some(ActiveModal::Export),
                                    true,
                                    palette,
                                    app.reduced_motion,
                                    "Export Image",
                                )
                                .clicked()
                                {
                                    commands::execute(app, commands::AppCommand::ExportImage, ctx);
                                }
                                if components::icon_button_sized(
                                    ui,
                                    if app.dark_mode { Icon::Sun } else { Icon::Moon },
                                    Tokens::ICON_SM,
                                    28.0,
                                    false,
                                    true,
                                    palette,
                                    app.reduced_motion,
                                    "Toggle Dark / Light Theme",
                                )
                                .clicked()
                                {
                                    app.dark_mode = !app.dark_mode;
                                }
                            }
                            if components::icon_button_sized(
                                ui,
                                Icon::PanelRight,
                                Tokens::ICON_SM,
                                28.0,
                                app.inspector_open,
                                true,
                                palette,
                                app.reduced_motion,
                                "Toggle Node Inspector",
                            )
                            .clicked()
                            {
                                app.inspector_open = !app.inspector_open;
                            }
                            if app.host_profile.shows_open_in_editor()
                                && components::icon_button_sized(
                                    ui,
                                    Icon::ExternalLink,
                                    Tokens::ICON_SM,
                                    28.0,
                                    false,
                                    true,
                                    palette,
                                    app.reduced_motion,
                                    "Open in Full Editor",
                                )
                                .clicked()
                            {
                                platform::notify_host_open_editor();
                            }
                        }

                        components::divider_v(ui, palette, 18.0);

                        if components::icon_button_sized(
                            ui,
                            Icon::Sliders,
                            Tokens::ICON_SM,
                            28.0,
                            app.preferences_open,
                            true,
                            palette,
                            app.reduced_motion,
                            if compact_dock {
                                "Preferences & More Actions"
                            } else {
                                "Preferences"
                            },
                        )
                        .clicked()
                        {
                            app.preferences_open = !app.preferences_open;
                        }
                    });
                });
        });
}
