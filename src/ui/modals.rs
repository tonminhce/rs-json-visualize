use crate::app::{detect_format_from_text, ActiveModal, JsonGraphApp};
use crate::export::{
    estimate_export_dimensions, parse_bg_color, ExportFormat, ExportScope, EXPORT_SWATCHES,
};
use crate::formats::{content_to_value, FileFormat};
use crate::graph::{format_json_path, PathSegment, RowKind};
use crate::theme::ThemePalette;
use crate::tools::{
    jq::run_jq,
    jsonpath::run_jsonpath,
    typegen::{generate_types, TypeLanguage},
};
use crate::ui::{
    code_editor::build_syntax_job,
    icons::{self, Icon},
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Sense, Stroke, StrokeKind, Vec2};
use serde_json::{Map, Value};

pub fn show(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    let Some(modal) = app.active_modal else {
        return;
    };

    // Dimmed modal backdrop
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("modal_backdrop"))
        .fixed_pos(screen.min)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let resp = ui.allocate_rect(screen, Sense::click());
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 125),
            );
            if resp.clicked() {
                app.active_modal = None;
            }
        });

    match modal {
        ActiveModal::NodeInspector(node_id) => show_node_modal(app, ctx, palette, node_id),
        ActiveModal::Import => show_import_modal(app, ctx, palette),
        ActiveModal::Export => show_export_modal(app, ctx, palette),
        ActiveModal::Jq => show_jq_modal(app, ctx, palette),
        ActiveModal::JsonPath => show_jsonpath_modal(app, ctx, palette),
        ActiveModal::JsonSchema => show_schema_modal(app, ctx, palette),
        ActiveModal::TypeGen => show_typegen_modal(app, ctx, palette),
    }
}

fn modal_header(ui: &mut egui::Ui, title: &str, palette: &ThemePalette) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(title)
                .strong()
                .size(15.0)
                .color(palette.interactive_hover),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons::icon_button(
                ui,
                Icon::CloseX,
                15.0,
                palette.interactive_normal,
                palette.interactive_hover,
                None,
                "Close (Esc)",
            )
            .clicked()
            {
                close = true;
            }
        });
    });
    ui.separator();
    close
}

fn show_node_modal(
    app: &mut JsonGraphApp,
    ctx: &egui::Context,
    palette: &ThemePalette,
    node_id: usize,
) {
    let Some(node) = app.graph.node(node_id).cloned() else {
        app.active_modal = None;
        return;
    };

    let content_preview = if node.is_single_value && node.rows.len() == 1 {
        node.rows[0].display_value.clone()
    } else {
        let mut obj = Map::new();
        for row in &node.rows {
            if !matches!(row.kind, RowKind::Object { .. } | RowKind::Array { .. }) {
                if let Some(k) = &row.key {
                    obj.insert(k.clone(), row.raw_value.clone());
                }
            }
        }
        serde_json::to_string_pretty(&Value::Object(obj)).unwrap_or_else(|_| "{}".to_string())
    };
    let json_path_str = format_json_path(&node.path);

    let mut close_now = false;
    egui::Window::new("Node Inspector")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(520.0, 440.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if modal_header(ui, "Node Content & Inspector", palette) {
                close_now = true;
            }
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Content").strong().size(12.5));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::icon_button(
                        ui,
                        Icon::Copy,
                        14.0,
                        palette.interactive_normal,
                        palette.interactive_hover,
                        None,
                        "Copy content",
                    )
                    .clicked()
                    {
                        ctx.copy_text(content_preview.clone());
                        app.show_toast("Copied node content", false);
                    }
                    let edit_tip = if app.node_edit_active {
                        "Cancel inline edit"
                    } else {
                        "Edit node JSON directly"
                    };
                    if icons::icon_button(
                        ui,
                        Icon::Pencil,
                        14.0,
                        palette.interactive_normal,
                        palette.interactive_hover,
                        if app.node_edit_active {
                            Some(Color32::from_rgba_unmultiplied(59, 130, 246, 55))
                        } else {
                            None
                        },
                        edit_tip,
                    )
                    .clicked()
                    {
                        app.node_edit_active = !app.node_edit_active;
                        app.node_edit_error = None;
                    }
                });
            });

            if app.node_edit_active {
                let pal_clone = palette.clone();
                let mut layouter = |ui: &egui::Ui, text: &str, wrap_width: f32| {
                    let job = build_syntax_job(text, FileFormat::Json, &pal_clone, wrap_width);
                    ui.fonts(|f| f.layout_job(job))
                };
                egui::ScrollArea::vertical()
                    .id_salt("node_edit_scroll")
                    .max_height(210.0)
                    .show(ui, |ui| {
                        ui.add_sized(
                            Vec2::new(ui.available_width(), 195.0),
                            egui::TextEdit::multiline(&mut app.node_edit_buffer)
                                .code_editor()
                                .layouter(&mut layouter),
                        );
                    });
                if let Some(err) = &app.node_edit_error {
                    ui.colored_label(palette.text_danger, err);
                }
                ui.horizontal(|ui| {
                    if ui.button("Apply Node Changes").clicked() {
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
                    if ui.button("Cancel").clicked() {
                        app.node_edit_active = false;
                        app.node_edit_error = None;
                    }
                });
            } else {
                egui::Frame::NONE
                    .fill(palette.editor_bg)
                    .stroke(Stroke::new(1.0_f32, palette.toolbar_border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("node_content_scroll")
                            .max_height(210.0)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let job = build_syntax_job(
                                    &content_preview,
                                    FileFormat::Json,
                                    palette,
                                    ui.available_width(),
                                );
                                ui.label(job);
                            });
                    });
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("JSON Path").strong().size(12.5));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::icon_button(
                        ui,
                        Icon::Copy,
                        14.0,
                        palette.interactive_normal,
                        palette.interactive_hover,
                        None,
                        "Copy JSONPath",
                    )
                    .clicked()
                    {
                        ctx.copy_text(json_path_str.clone());
                        app.show_toast("Copied JSONPath", false);
                    }
                });
            });

            egui::Frame::NONE
                .fill(palette.editor_bg)
                .stroke(Stroke::new(1.0_f32, palette.toolbar_border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new(&json_path_str)
                            .font(FontId::monospace(12.5))
                            .color(palette.node_key),
                    );
                });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Focus This Node").clicked() {
                    app.focus_node(node.id, Some(1.1), true);
                    close_now = true;
                }
                if !node.path.is_empty() {
                    if let Some(PathSegment::Key(_)) | Some(PathSegment::Index(_)) = node.path.last()
                    {
                        if ui.button("Collapse Subtree").clicked() {
                            app.toggle_collapse_path(node.path.clone(), None);
                            close_now = true;
                        }
                    }
                }
            });
        });

    if close_now {
        app.active_modal = None;
    }
}

fn show_import_modal(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    let mut close_now = false;
    egui::Window::new("Import File or URL")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(450.0, 290.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if modal_header(ui, "Import File or URL", palette) {
                close_now = true;
            }
            ui.add_space(6.0);

            ui.label("Fetch JSON / YAML / XML / CSV from URL:");
            ui.horizontal(|ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut app.import_url)
                        .desired_width(325.0)
                        .hint_text("https://example.com/data.json"),
                );
                let fetch_enabled = !app.import_url.trim().is_empty() && !app.import_fetching;
                if ui
                    .add_enabled(
                        fetch_enabled,
                        egui::Button::new(if app.import_fetching {
                            "Fetching..."
                        } else {
                            "Fetch URL"
                        }),
                    )
                    .clicked()
                    || (edit.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                        && fetch_enabled)
                {
                    let url = app.import_url.clone();
                    app.start_fetch_url(url);
                }
            });

            ui.add_space(12.0);
            egui::Frame::NONE
                .fill(palette.editor_bg)
                .stroke(Stroke::new(1.0_f32, palette.toolbar_border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(22))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        let (icon_r, _) =
                            ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                        icons::draw_icon(
                            ui.painter(),
                            icon_r,
                            Icon::Upload,
                            palette.interactive_normal,
                        );
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new("Drop a file anywhere on the window or browse")
                                .strong(),
                        );
                        ui.label(
                            egui::RichText::new("Supports .json, .jsonc, .yaml, .yml, .xml, .csv")
                                .size(11.5)
                                .color(palette.interactive_normal),
                        );
                        ui.add_space(10.0);
                        if ui.button("Browse Local File...").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter(
                                    "Data Files",
                                    &["json", "jsonc", "yaml", "yml", "xml", "csv"],
                                )
                                .pick_file()
                            {
                                match std::fs::read_to_string(&path) {
                                    Ok(content) => {
                                        let fmt = path
                                            .extension()
                                            .and_then(|e| e.to_str())
                                            .and_then(FileFormat::from_extension)
                                            .unwrap_or_else(|| detect_format_from_text(&content));
                                        app.set_document(content, fmt, true);
                                        app.show_toast("Imported local file", false);
                                        close_now = true;
                                    }
                                    Err(err) => {
                                        app.show_toast(format!("Failed to read file: {err}"), true);
                                    }
                                }
                            }
                        }
                    });
                });
        });

    if close_now {
        app.active_modal = None;
    }
}

fn show_export_modal(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    let mut close_now = false;
    let viewport_world = app.current_viewport_world();
    let (est_w, est_h, downscaled) =
        estimate_export_dimensions(&app.layout, viewport_world, &app.export_config);

    egui::Window::new("Download Image")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(450.0, 415.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if modal_header(ui, "Export Graph Image", palette) {
                close_now = true;
            }
            ui.add_space(6.0);

            ui.label("File Name");
            ui.add(
                egui::TextEdit::singleline(&mut app.export_config.filename)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label("Format");
                    ui.horizontal(|ui| {
                        for fmt in ExportFormat::ALL {
                            if ui
                                .selectable_label(app.export_config.format == fmt, fmt.label())
                                .clicked()
                            {
                                app.export_config.format = fmt;
                            }
                        }
                    });
                });
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.label("Area");
                    ui.horizontal(|ui| {
                        for scope in [ExportScope::FullGraph, ExportScope::CurrentViewport] {
                            if ui
                                .selectable_label(app.export_config.scope == scope, scope.label())
                                .clicked()
                            {
                                app.export_config.scope = scope;
                            }
                        }
                    });
                });
            });

            if app.export_config.format != ExportFormat::Svg {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Resolution:");
                    for (lbl, sc) in [("1x", 1.0_f32), ("2x (Crisp)", 2.0_f32)] {
                        if ui
                            .selectable_label((app.export_config.scale - sc).abs() < 0.05, lbl)
                            .clicked()
                        {
                            app.export_config.scale = sc;
                        }
                    }
                    ui.label(
                        egui::RichText::new(format!("~{est_w} x {est_h} px"))
                            .size(11.5)
                            .color(palette.interactive_normal),
                    );
                });
                if downscaled {
                    ui.colored_label(
                        palette.parent_arr,
                        "Large graph auto-scaled to fit 8192px texture limit — use SVG or Current View for crisp zoomable detail.",
                    );
                }
            } else {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(format!("Self-contained vector SVG ({est_w} x {est_h})"))
                        .size(11.5)
                        .color(palette.interactive_normal),
                );
            }
            ui.add_space(8.0);

            ui.label("Background Color");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.export_config.bg_hex)
                        .desired_width(180.0),
                );
                let preview = parse_bg_color(&app.export_config.bg_hex);
                let (pr, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                if let Some(c) = preview {
                    ui.painter().rect_filled(pr, CornerRadius::same(4), c);
                } else {
                    ui.painter().rect_filled(pr, CornerRadius::same(4), Color32::TRANSPARENT);
                    ui.painter().line_segment(
                        [pr.left_bottom(), pr.right_top()],
                        Stroke::new(1.5_f32, Color32::RED),
                    );
                }
                ui.painter().rect_stroke(
                    pr,
                    CornerRadius::same(4),
                    Stroke::new(1.0_f32, palette.toolbar_border),
                    StrokeKind::Inside,
                );
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for swatch in EXPORT_SWATCHES {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                    if swatch == "transparent" {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(4), palette.editor_bg);
                        ui.painter().line_segment(
                            [rect.left_bottom(), rect.right_top()],
                            Stroke::new(1.5_f32, Color32::RED),
                        );
                    } else if let Some(col) = crate::graph::parser::parse_color_swatch(swatch) {
                        ui.painter().rect_filled(rect, CornerRadius::same(4), col);
                    }
                    let selected = app.export_config.bg_hex.eq_ignore_ascii_case(swatch);
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(4),
                        Stroke::new(
                            if selected { 2.0_f32 } else { 1.0_f32 },
                            if selected {
                                palette.accent_blue
                            } else {
                                palette.toolbar_border
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    if resp.on_hover_text(swatch).clicked() {
                        app.export_config.bg_hex = swatch.to_string();
                    }
                }
            });

            ui.add_space(12.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let busy = app.export_in_flight;
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(if busy {
                                "Exporting..."
                            } else {
                                "Download Image..."
                            }),
                        )
                        .clicked()
                    {
                        let base = if app.export_config.filename.trim().is_empty() {
                            "rs-json-visualize"
                        } else {
                            app.export_config.filename.trim()
                        };
                        let ext = app.export_config.format.extension();
                        let suggested = format!("{base}.{ext}");
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name(&suggested)
                            .add_filter(app.export_config.format.label(), &[ext])
                            .save_file()
                        {
                            app.start_export_save(path, palette.clone());
                        }
                    }

                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(if busy {
                                "Copying..."
                            } else {
                                "Copy to Clipboard"
                            }),
                        )
                        .clicked()
                    {
                        app.start_export_clipboard(palette.clone());
                    }
                });
            });
        });

    if close_now {
        app.active_modal = None;
    }
}

fn show_jq_modal(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    let mut close_now = false;
    egui::Window::new("JSON Query (jq)")
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(560.0, 420.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if modal_header(ui, "JSON Query (jq)", palette) {
                close_now = true;
            }
            ui.label(
                egui::RichText::new(
                    "Filter and reshape JSON using pipes, map(), select(), sort_by(), object literals, and slices.",
                )
                .size(12.0)
                .color(palette.interactive_normal),
            );
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("jq").strong());
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut app.jq_query)
                        .desired_width(f32::INFINITY)
                        .font(FontId::monospace(13.0)),
                );
                if resp.changed() {
                    if let Some(val) = &app.parsed_value {
                        app.jq_preview = run_jq(&app.jq_query, val)
                            .and_then(|v| serde_json::to_string_pretty(&v).map_err(|e| e.to_string()));
                    }
                }
            });

            ui.horizontal_wrapped(|ui| {
                for preset in [
                    ".catalog | map(.name)",
                    ".catalog | map(select(.metrics.calories > 50))",
                    ".catalog | sort_by(.metrics.calories)",
                    ".catalog | length",
                ] {
                    if ui.small_button(preset).clicked() {
                        app.jq_query = preset.to_string();
                        if let Some(val) = &app.parsed_value {
                            app.jq_preview = run_jq(&app.jq_query, val)
                                .and_then(|v| serde_json::to_string_pretty(&v).map_err(|e| e.to_string()));
                        }
                    }
                }
            });

            ui.add_space(6.0);
            ui.label(egui::RichText::new("Preview").strong().size(12.0));
            egui::Frame::NONE
                .fill(palette.editor_bg)
                .stroke(Stroke::new(1.0_f32, palette.toolbar_border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("jq_preview_scroll")
                        .max_height(210.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            match &app.jq_preview {
                                Ok(ok) => {
                                    let job = build_syntax_job(
                                        ok,
                                        FileFormat::Json,
                                        palette,
                                        ui.available_width(),
                                    );
                                    ui.label(job);
                                }
                                Err(err) => {
                                    ui.colored_label(palette.text_danger, err);
                                }
                            }
                        });
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_apply = app.jq_preview.is_ok();
                    if ui
                        .add_enabled(can_apply, egui::Button::new("Display on Graph"))
                        .clicked()
                    {
                        if let Ok(result_text) = app.jq_preview.clone() {
                            app.set_document(result_text, FileFormat::Json, true);
                            app.show_toast("Applied jq query to graph", false);
                            close_now = true;
                        }
                    }
                });
            });
        });

    if close_now {
        app.active_modal = None;
    }
}

fn show_jsonpath_modal(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    let mut close_now = false;
    egui::Window::new("JSON Path")
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(560.0, 420.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if modal_header(ui, "JSON Path", palette) {
                close_now = true;
            }
            ui.label(
                egui::RichText::new(
                    "Extract nodes from the root `$` using wildcards, recursive descent (`..`), slices, and filter predicates `[?(@.x > 0)]`.",
                )
                .size(12.0)
                .color(palette.interactive_normal),
            );
            ui.add_space(6.0);

            let resp = ui.add(
                egui::TextEdit::singleline(&mut app.jsonpath_query)
                    .desired_width(f32::INFINITY)
                    .font(FontId::monospace(13.0))
                    .hint_text("Enter JSONPath expression..."),
            );
            if resp.changed() {
                if let Some(val) = &app.parsed_value {
                    app.jsonpath_preview = run_jsonpath(&app.jsonpath_query, val)
                        .and_then(|v| serde_json::to_string_pretty(&v).map_err(|e| e.to_string()));
                }
            }

            ui.horizontal_wrapped(|ui| {
                for preset in [
                    "$.catalog[*].name",
                    "$..calories",
                    "$.catalog[?(@.metrics.calories < 60)].name",
                    "$.catalog[0:2]",
                ] {
                    if ui.small_button(preset).clicked() {
                        app.jsonpath_query = preset.to_string();
                        if let Some(val) = &app.parsed_value {
                            app.jsonpath_preview = run_jsonpath(&app.jsonpath_query, val)
                                .and_then(|v| serde_json::to_string_pretty(&v).map_err(|e| e.to_string()));
                        }
                    }
                }
            });

            ui.add_space(6.0);
            ui.label(egui::RichText::new("Matches").strong().size(12.0));
            egui::Frame::NONE
                .fill(palette.editor_bg)
                .stroke(Stroke::new(1.0_f32, palette.toolbar_border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("jsonpath_preview_scroll")
                        .max_height(210.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            match &app.jsonpath_preview {
                                Ok(ok) => {
                                    let job = build_syntax_job(
                                        ok,
                                        FileFormat::Json,
                                        palette,
                                        ui.available_width(),
                                    );
                                    ui.label(job);
                                }
                                Err(err) => {
                                    ui.colored_label(palette.text_danger, err);
                                }
                            }
                        });
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_apply = app.jsonpath_preview.is_ok();
                    if ui.add_enabled(can_apply, egui::Button::new("Run & Display")).clicked() {
                        if let Ok(result_text) = app.jsonpath_preview.clone() {
                            app.set_document(result_text, FileFormat::Json, true);
                            app.show_toast("Applied JSONPath result", false);
                            close_now = true;
                        }
                    }
                });
            });
        });

    if close_now {
        app.active_modal = None;
    }
}

fn show_schema_modal(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    let mut close_now = false;
    egui::Window::new("JSON Schema")
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(560.0, 460.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if modal_header(ui, "JSON Schema Validation", palette) {
                close_now = true;
            }
            ui.label(
                egui::RichText::new(
                    "Apply a JSON Schema to validate your live document. Validation errors appear on the status badge.",
                )
                .size(12.0)
                .color(palette.interactive_normal),
            );
            ui.add_space(6.0);

            let pal_clone = palette.clone();
            let mut layouter = |ui: &egui::Ui, text: &str, wrap_width: f32| {
                let job = build_syntax_job(text, FileFormat::Json, &pal_clone, wrap_width);
                ui.fonts(|f| f.layout_job(job))
            };

            egui::Frame::NONE
                .fill(palette.editor_bg)
                .stroke(Stroke::new(1.0_f32, palette.toolbar_border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("schema_editor_scroll")
                        .max_height(265.0)
                        .show(ui, |ui| {
                            ui.add_sized(
                                Vec2::new(ui.available_width(), 255.0),
                                egui::TextEdit::multiline(&mut app.schema_editor_text)
                                    .code_editor()
                                    .frame(false)
                                    .layouter(&mut layouter),
                            );
                        });
                });

            if app.active_schema.is_some() {
                if app.schema_errors.is_empty() {
                    ui.colored_label(palette.text_positive, "Document passes active schema validation.");
                } else {
                    ui.colored_label(
                        palette.text_danger,
                        format!(
                            "{} schema error(s) — first: {}: {}",
                            app.schema_errors.len(),
                            app.schema_errors[0].path,
                            app.schema_errors[0].message
                        ),
                    );
                }
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Infer Schema from Data").clicked() {
                    if let Some(val) = &app.parsed_value {
                        app.schema_editor_text = generate_types(val, TypeLanguage::JsonSchema);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Apply").clicked() {
                        match content_to_value(&app.schema_editor_text, FileFormat::Json) {
                            Ok(schema_val) => {
                                app.active_schema = Some(schema_val);
                                if let Some(val) = app.parsed_value.clone() {
                                    app.validate_against_schema(&val);
                                }
                                app.show_toast("Applied JSON Schema", false);
                                close_now = true;
                            }
                            Err(err) => app.show_toast(format!("Invalid Schema: {err}"), true),
                        }
                    }
                    if ui.button("Clear").clicked() {
                        app.active_schema = None;
                        app.schema_errors.clear();
                        app.show_toast("Disabled JSON Schema", false);
                        close_now = true;
                    }
                });
            });
        });

    if close_now {
        app.active_modal = None;
    }
}

fn show_typegen_modal(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    let mut close_now = false;
    egui::Window::new("Generate Types")
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(580.0, 470.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if modal_header(ui, "Generate Types", palette) {
                close_now = true;
            }
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label("Target Language:");
                egui::ComboBox::from_id_salt("typegen_lang_combo")
                    .width(210.0)
                    .selected_text(app.typegen_lang.label())
                    .show_ui(ui, |ui| {
                        for lang in TypeLanguage::ALL {
                            if ui
                                .selectable_label(app.typegen_lang == lang, lang.label())
                                .clicked()
                            {
                                app.typegen_lang = lang;
                                if let Some(val) = &app.parsed_value {
                                    app.typegen_output = generate_types(val, lang);
                                }
                            }
                        }
                    });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Save File...").clicked() {
                        let ext = app.typegen_lang.file_extension();
                        let filename = format!("types.{ext}");
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name(&filename)
                            .add_filter(app.typegen_lang.label(), &[ext])
                            .save_file()
                        {
                            match std::fs::write(&path, &app.typegen_output) {
                                Ok(_) => app.show_toast(format!("Saved {filename}"), false),
                                Err(e) => app.show_toast(format!("Save failed: {e}"), true),
                            }
                        }
                    }
                    if ui.button("Copy Code").clicked() {
                        ctx.copy_text(app.typegen_output.clone());
                        app.show_toast("Copied generated types", false);
                    }
                });
            });

            ui.add_space(6.0);
            egui::Frame::NONE
                .fill(palette.editor_bg)
                .stroke(Stroke::new(1.0_f32, palette.toolbar_border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    egui::ScrollArea::both()
                        .id_salt("typegen_output_scroll")
                        .max_height(345.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let mut output_ro = app.typegen_output.clone();
                            ui.add(
                                egui::TextEdit::multiline(&mut output_ro)
                                    .code_editor()
                                    .frame(false)
                                    .desired_width(f32::INFINITY),
                            );
                        });
                });
        });

    if close_now {
        app.active_modal = None;
    }
}
