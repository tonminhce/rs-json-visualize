use crate::app::{ActiveModal, JsonGraphApp};
use crate::export::{
    estimate_export_dimensions, parse_bg_color, ExportFormat, ExportScope, EXPORT_SWATCHES,
};
use crate::formats::{content_to_value, FileFormat};
use crate::motion::{self, ease_out_expo_approx};
use crate::platform;
use crate::theme::{medium_font, ThemePalette, Tokens};
use crate::tools::{
    jq::run_jq,
    jsonpath::run_jsonpath,
    typegen::{generate_types, TypeLanguage},
};
use crate::ui::{
    code_editor::build_syntax_job,
    components,
    icons::{self, Icon},
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Id, Sense, Stroke, StrokeKind, Vec2};

pub fn show(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    let modal_t = ease_out_expo_approx(motion::animate_t(
        ctx,
        Id::new("modal_dialog_t"),
        app.active_modal.is_some(),
        Tokens::DUR_MODAL,
        app.reduced_motion,
    ));

    let Some(modal) = app.active_modal else {
        return;
    };

    if let ActiveModal::NodeInspector(nid) = modal {
        app.select_node(Some(nid), true);
        app.active_modal = None;
        return;
    }

    let screen = ctx.screen_rect();
    egui::Area::new(Id::new("modal_backdrop"))
        .fixed_pos(screen.min)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let resp = ui.allocate_rect(screen, Sense::click());
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, palette.backdrop);
            if resp.clicked() {
                app.active_modal = None;
            }
        });

    let y_slide = (1.0 - modal_t) * 8.0;
    match modal {
        ActiveModal::NodeInspector(_) => {}
        ActiveModal::Import => show_import_modal(app, ctx, palette, y_slide),
        ActiveModal::Export => show_export_modal(app, ctx, palette, y_slide),
        ActiveModal::Jq => show_jq_modal(app, ctx, palette, y_slide),
        ActiveModal::JsonPath => show_jsonpath_modal(app, ctx, palette, y_slide),
        ActiveModal::JsonSchema => show_schema_modal(app, ctx, palette, y_slide),
        ActiveModal::TypeGen => show_typegen_modal(app, ctx, palette, y_slide),
    }
}

fn dialog_header(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    palette: &ThemePalette,
    reduced_motion: bool,
) -> bool {
    let mut close = false;
    let total_w = ui.available_width();
    let close_sz = Tokens::H_CONTROL_SM;
    let text_w = (total_w - close_sz - Tokens::SPACE_SM).max(160.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(text_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(text_w);
                ui.label(
                    egui::RichText::new(title)
                        .font(medium_font(Tokens::FONT_DIALOG))
                        .color(palette.text_primary),
                );
                if let Some(sub) = subtitle {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(sub)
                                .font(FontId::proportional(Tokens::FONT_META))
                                .color(palette.text_muted),
                        )
                        .wrap(),
                    );
                }
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if components::icon_button(
                ui,
                Icon::CloseX,
                Tokens::ICON_XS,
                false,
                true,
                palette,
                reduced_motion,
                "Close (Esc)",
            )
            .clicked()
            {
                close = true;
            }
        });
    });
    ui.add_space(6.0);
    components::divider_h(ui, palette);
    ui.add_space(8.0);
    close
}

fn clamp_modal_inner_width(ctx: &egui::Context, target_inner_w: f32) -> f32 {
    let screen = ctx.screen_rect();
    target_inner_w.min((screen.width() - 60.0).max(240.0))
}

fn dialog_footer(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.add_space(12.0);
    components::divider_h(ui, palette);
    ui.add_space(10.0);
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), Tokens::H_CONTROL),
        egui::Layout::left_to_right(egui::Align::Center),
        add_contents,
    );
}

fn dialog_frame(palette: &ThemePalette) -> egui::Frame {
    egui::Frame::NONE
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border_strong))
        .corner_radius(CornerRadius::same(Tokens::RADIUS_DIALOG))
        .inner_margin(egui::Margin::same(16))
}

fn show_import_modal(
    app: &mut JsonGraphApp,
    ctx: &egui::Context,
    palette: &ThemePalette,
    y_slide: f32,
) {
    let mut close_now = false;
    let inner_w = clamp_modal_inner_width(ctx, 456.0);
    egui::Window::new("Import File or URL")
        .title_bar(false)
        .collapsible(false)
        .auto_sized()
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, y_slide))
        .frame(dialog_frame(palette))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_width(inner_w);
            if dialog_header(
                ui,
                "Import Document",
                Some("Load structured data from a remote URL or local filesystem."),
                palette,
                app.reduced_motion,
            ) {
                close_now = true;
            }

            ui.label(
                egui::RichText::new("Remote URL")
                    .font(medium_font(Tokens::FONT_META))
                    .color(palette.text_secondary),
            );
            ui.add_space(4.0);
            let fetch_lbl = if app.import_fetching {
                "Fetching..."
            } else {
                "Fetch URL"
            };
            let fetch_w = components::measure_button_width(ui, fetch_lbl, true);
            let input_w = (inner_w - fetch_w - Tokens::SPACE_SM).max(120.0);

            ui.allocate_ui_with_layout(
                Vec2::new(inner_w, Tokens::H_CONTROL),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = Tokens::SPACE_SM;
                    let edit = components::text_input_box(
                        ui,
                        &mut app.import_url,
                        input_w,
                        Tokens::H_CONTROL,
                        "https://example.com/data.json",
                        FontId::proportional(Tokens::FONT_SM),
                        palette,
                    );
                    let fetch_enabled = !app.import_url.trim().is_empty() && !app.import_fetching;
                    if components::primary_button(ui, fetch_lbl, fetch_enabled, palette).clicked()
                        || (edit.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            && fetch_enabled)
                    {
                        let url = app.import_url.clone();
                        app.start_fetch_url(url, ctx);
                    }
                },
            );

            ui.add_space(12.0);
            egui::Frame::NONE
                .fill(palette.canvas)
                .stroke(Stroke::new(1.0_f32, palette.border_default))
                .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
                .inner_margin(egui::Margin::same(20))
                .show(ui, |ui| {
                    ui.set_width((inner_w - 40.0).max(160.0));
                    ui.vertical_centered(|ui| {
                        let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                        icons::draw_icon(ui.painter(), icon_r, Icon::Upload, palette.text_muted);
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new("Drop a file anywhere or browse local files")
                                .font(medium_font(Tokens::FONT_BODY))
                                .color(palette.text_primary),
                        );
                        ui.label(
                            egui::RichText::new("Supports .json, .jsonc, .yaml, .yml, .xml, .csv")
                                .size(Tokens::FONT_META)
                                .color(palette.text_muted),
                        );
                        ui.add_space(12.0);
                        if components::secondary_button(ui, "Browse Local File...", true, palette)
                            .clicked()
                        {
                            let (tx, rx) = std::sync::mpsc::channel();
                            app.file_import_rx = Some(rx);
                            platform::pick_local_file(ctx.clone(), tx);
                        }
                    });
                });
        });

    if close_now {
        app.active_modal = None;
    }
}

fn show_export_modal(
    app: &mut JsonGraphApp,
    ctx: &egui::Context,
    palette: &ThemePalette,
    y_slide: f32,
) {
    let mut close_now = false;
    let inner_w = clamp_modal_inner_width(ctx, 456.0);
    let viewport_world = app.current_viewport_world();
    let (est_w, est_h, downscaled) =
        estimate_export_dimensions(&app.layout, viewport_world, &app.export_config);

    egui::Window::new("Export Image")
        .title_bar(false)
        .collapsible(false)
        .auto_sized()
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, y_slide))
        .frame(dialog_frame(palette))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_width(inner_w);
            if dialog_header(
                ui,
                "Export Graph Image",
                Some("Render self-contained vector SVG or antialiased raster captures."),
                palette,
                app.reduced_motion,
            ) {
                close_now = true;
            }

            ui.label(
                egui::RichText::new("File Name")
                    .font(medium_font(Tokens::FONT_META))
                    .color(palette.text_secondary),
            );
            ui.add_space(4.0);
            components::text_input_box(
                ui,
                &mut app.export_config.filename,
                inner_w,
                Tokens::H_CONTROL,
                "rs-json-visualize",
                FontId::proportional(Tokens::FONT_SM),
                palette,
            );
            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(16.0, 8.0);
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("Format")
                            .font(medium_font(Tokens::FONT_META))
                            .color(palette.text_secondary),
                    );
                    ui.add_space(4.0);
                    components::segmented_control(
                        ui,
                        Id::new("export_fmt_seg"),
                        &mut app.export_config.format,
                        &[
                            (ExportFormat::Png, None, "PNG"),
                            (ExportFormat::Jpeg, None, "JPEG"),
                            (ExportFormat::Svg, None, "SVG"),
                        ],
                        palette,
                        app.reduced_motion,
                    );
                });
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("Scope")
                            .font(medium_font(Tokens::FONT_META))
                            .color(palette.text_secondary),
                    );
                    ui.add_space(4.0);
                    components::segmented_control(
                        ui,
                        Id::new("export_scope_seg"),
                        &mut app.export_config.scope,
                        &[
                            (ExportScope::FullGraph, None, "Full Graph"),
                            (ExportScope::CurrentViewport, None, "Current View"),
                        ],
                        palette,
                        app.reduced_motion,
                    );
                });
            });

            ui.add_space(10.0);
            if app.export_config.format != ExportFormat::Svg {
                ui.allocate_ui_with_layout(
                    Vec2::new(inner_w, Tokens::H_CONTROL_SM),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = Tokens::SPACE_SM;
                        ui.label(
                            egui::RichText::new("Resolution")
                                .font(medium_font(Tokens::FONT_META))
                                .color(palette.text_secondary),
                        );
                        let mut is_2x = (app.export_config.scale - 2.0).abs() < 0.2;
                        if components::segmented_control(
                            ui,
                            Id::new("export_res_seg"),
                            &mut is_2x,
                            &[(false, None, "1x"), (true, None, "2x")],
                            palette,
                            app.reduced_motion,
                        ) {
                            app.export_config.scale = if is_2x { 2.0 } else { 1.0 };
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!("{est_w} x {est_h} px"))
                                    .font(FontId::monospace(Tokens::FONT_META))
                                    .color(palette.text_muted),
                            );
                        });
                    },
                );
                if downscaled {
                    ui.add_space(4.0);
                    ui.colored_label(
                        palette.warning,
                        "Auto-scaled to fit 8192px texture limit — choose SVG for unlimited zoom.",
                    );
                }
            } else {
                ui.label(
                    egui::RichText::new(format!("Vector SVG ({est_w} x {est_h} viewBox)"))
                        .font(FontId::monospace(Tokens::FONT_META))
                        .color(palette.text_muted),
                );
            }

            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("Background")
                    .font(medium_font(Tokens::FONT_META))
                    .color(palette.text_secondary),
            );
            ui.add_space(4.0);
            ui.allocate_ui_with_layout(
                Vec2::new(inner_w, Tokens::H_CONTROL_SM),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = Tokens::SPACE_SM;
                    components::text_input_box(
                        ui,
                        &mut app.export_config.bg_hex,
                        172.0,
                        Tokens::H_CONTROL_SM,
                        "#111214 or transparent",
                        FontId::monospace(Tokens::FONT_SM),
                        palette,
                    );
                    let preview = parse_bg_color(&app.export_config.bg_hex);
                    let (pr, _) =
                        ui.allocate_exact_size(Vec2::splat(Tokens::H_CONTROL_SM), Sense::hover());
                    if let Some(c) = preview {
                        ui.painter()
                            .rect_filled(pr, CornerRadius::same(Tokens::RADIUS_SM), c);
                    } else {
                        ui.painter().rect_filled(
                            pr,
                            CornerRadius::same(Tokens::RADIUS_SM),
                            Color32::TRANSPARENT,
                        );
                        ui.painter().line_segment(
                            [pr.left_bottom(), pr.right_top()],
                            Stroke::new(1.25_f32, palette.error),
                        );
                    }
                    ui.painter().rect_stroke(
                        pr,
                        CornerRadius::same(Tokens::RADIUS_SM),
                        Stroke::new(1.0_f32, palette.border_default),
                        StrokeKind::Inside,
                    );
                },
            );

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                for swatch in EXPORT_SWATCHES {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                    if swatch == "transparent" {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(Tokens::RADIUS_SM),
                            palette.canvas,
                        );
                        ui.painter().line_segment(
                            [rect.left_bottom(), rect.right_top()],
                            Stroke::new(1.25_f32, palette.error),
                        );
                    } else if let Some(col) = crate::graph::parser::parse_color_swatch(swatch) {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(Tokens::RADIUS_SM), col);
                    }
                    let selected = app.export_config.bg_hex.eq_ignore_ascii_case(swatch);
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(Tokens::RADIUS_SM),
                        Stroke::new(
                            if selected { 1.8_f32 } else { 1.0_f32 },
                            if selected {
                                palette.accent
                            } else {
                                palette.border_default
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    if resp.on_hover_text(swatch).clicked() {
                        app.export_config.bg_hex = swatch.to_string();
                    }
                }
            });

            dialog_footer(ui, palette, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = Tokens::SPACE_SM;
                    let busy = app.export_in_flight;
                    if components::primary_button(
                        ui,
                        if busy {
                            "Exporting..."
                        } else {
                            "Export File..."
                        },
                        !busy,
                        palette,
                    )
                    .clicked()
                    {
                        #[cfg(not(target_arch = "wasm32"))]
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
                        #[cfg(target_arch = "wasm32")]
                        {
                            app.export_download_web(palette.clone());
                        }
                    }

                    if components::secondary_button(
                        ui,
                        if busy { "Copying..." } else { "Copy Image" },
                        !busy,
                        palette,
                    )
                    .clicked()
                    {
                        #[cfg(not(target_arch = "wasm32"))]
                        app.start_export_clipboard(palette.clone());
                        #[cfg(target_arch = "wasm32")]
                        app.export_clipboard_web(palette.clone());
                    }
                });
            });
        });

    if close_now {
        app.active_modal = None;
    }
}

fn show_jq_modal(
    app: &mut JsonGraphApp,
    ctx: &egui::Context,
    palette: &ThemePalette,
    y_slide: f32,
) {
    let mut close_now = false;
    let inner_w = clamp_modal_inner_width(ctx, 540.0);
    let max_scroll_h = (ctx.screen_rect().height() - 340.0).clamp(110.0, 200.0);
    egui::Window::new("JSON Query (jq)")
        .title_bar(false)
        .collapsible(false)
        .auto_sized()
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, y_slide))
        .frame(dialog_frame(palette))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_width(inner_w);
            if dialog_header(
                ui,
                "JSON Query (jq)",
                Some("Filter and reshape data with pipes, map(), select(), sort_by(), and object literals."),
                palette,
                app.reduced_motion,
            ) {
                close_now = true;
            }

            ui.allocate_ui_with_layout(
                Vec2::new(inner_w, Tokens::H_CONTROL),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = Tokens::SPACE_SM;
                    ui.label(
                        egui::RichText::new("jq")
                            .font(FontId::monospace(Tokens::FONT_BODY))
                            .color(palette.text_muted),
                    );
                    let input_w = (inner_w - 26.0).max(160.0);
                    let resp = components::text_input_box(
                        ui,
                        &mut app.jq_query,
                        input_w,
                        Tokens::H_CONTROL,
                        ".catalog | map(.name)",
                        FontId::monospace(Tokens::FONT_SM),
                        palette,
                    );
                    if resp.changed() {
                        if let Some(val) = &app.parsed_value {
                            app.jq_preview = run_jq(&app.jq_query, val).and_then(|v| {
                                serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
                            });
                        }
                    }
                },
            );

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                for preset in [
                    ".catalog | map(.name)",
                    ".catalog | map(select(.metrics.calories > 50))",
                    ".catalog | sort_by(.metrics.calories)",
                    ".catalog | length",
                ] {
                    if components::chip_button(ui, preset, palette).clicked() {
                        app.jq_query = preset.to_string();
                        if let Some(val) = &app.parsed_value {
                            app.jq_preview = run_jq(&app.jq_query, val).and_then(|v| {
                                serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
                            });
                        }
                    }
                }
            });

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Result Preview")
                    .font(medium_font(Tokens::FONT_META))
                    .color(palette.text_secondary),
            );
            ui.add_space(4.0);
            egui::Frame::NONE
                .fill(palette.canvas)
                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width((inner_w - 20.0).max(160.0));
                    egui::ScrollArea::vertical()
                        .id_salt("jq_preview_scroll")
                        .max_height(max_scroll_h)
                        .show(ui, |ui| {
                            let content_w = (inner_w - 20.0).max(160.0);
                            ui.set_width(content_w);
                            match &app.jq_preview {
                                Ok(ok) => {
                                    let job = build_syntax_job(
                                        ok,
                                        FileFormat::Json,
                                        palette,
                                        content_w,
                                    );
                                    ui.label(job);
                                }
                                Err(err) => {
                                    ui.colored_label(palette.error, err);
                                }
                            }
                        });
                });

            dialog_footer(ui, palette, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = Tokens::SPACE_SM;
                    let can_apply = app.jq_preview.is_ok();
                    if components::primary_button(ui, "Apply to Graph", can_apply, palette)
                        .clicked()
                    {
                        if let Ok(result_text) = app.jq_preview.clone() {
                            app.set_document(result_text, FileFormat::Json, true);
                            app.show_toast("Applied jq query to graph", false);
                            close_now = true;
                        }
                    }
                    if components::secondary_button(ui, "Close", true, palette).clicked() {
                        close_now = true;
                    }
                });
            });
        });

    if close_now {
        app.active_modal = None;
    }
}

fn show_jsonpath_modal(
    app: &mut JsonGraphApp,
    ctx: &egui::Context,
    palette: &ThemePalette,
    y_slide: f32,
) {
    let mut close_now = false;
    let inner_w = clamp_modal_inner_width(ctx, 540.0);
    let max_scroll_h = (ctx.screen_rect().height() - 340.0).clamp(110.0, 200.0);
    egui::Window::new("JSON Path")
        .title_bar(false)
        .collapsible(false)
        .auto_sized()
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, y_slide))
        .frame(dialog_frame(palette))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_width(inner_w);
            if dialog_header(
                ui,
                "JSONPath Extractor",
                Some("Query from root `$` with wildcards, recursive descent (`..`), slices, and filter predicates."),
                palette,
                app.reduced_motion,
            ) {
                close_now = true;
            }

            let resp = components::text_input_box(
                ui,
                &mut app.jsonpath_query,
                inner_w,
                Tokens::H_CONTROL,
                "Enter JSONPath expression...",
                FontId::monospace(Tokens::FONT_SM),
                palette,
            );
            if resp.changed() {
                if let Some(val) = &app.parsed_value {
                    app.jsonpath_preview = run_jsonpath(&app.jsonpath_query, val)
                        .and_then(|v| serde_json::to_string_pretty(&v).map_err(|e| e.to_string()));
                }
            }

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                for preset in [
                    "$.catalog[*].name",
                    "$..calories",
                    "$.catalog[?(@.metrics.calories < 60)].name",
                    "$.catalog[0:2]",
                ] {
                    if components::chip_button(ui, preset, palette).clicked() {
                        app.jsonpath_query = preset.to_string();
                        if let Some(val) = &app.parsed_value {
                            app.jsonpath_preview = run_jsonpath(&app.jsonpath_query, val)
                                .and_then(|v| serde_json::to_string_pretty(&v).map_err(|e| e.to_string()));
                        }
                    }
                }
            });

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Matches")
                    .font(medium_font(Tokens::FONT_META))
                    .color(palette.text_secondary),
            );
            ui.add_space(4.0);
            egui::Frame::NONE
                .fill(palette.canvas)
                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width((inner_w - 20.0).max(160.0));
                    egui::ScrollArea::vertical()
                        .id_salt("jsonpath_preview_scroll")
                        .max_height(max_scroll_h)
                        .show(ui, |ui| {
                            let content_w = (inner_w - 20.0).max(160.0);
                            ui.set_width(content_w);
                            match &app.jsonpath_preview {
                                Ok(ok) => {
                                    let job = build_syntax_job(
                                        ok,
                                        FileFormat::Json,
                                        palette,
                                        content_w,
                                    );
                                    ui.label(job);
                                }
                                Err(err) => {
                                    ui.colored_label(palette.error, err);
                                }
                            }
                        });
                });

            dialog_footer(ui, palette, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = Tokens::SPACE_SM;
                    let can_apply = app.jsonpath_preview.is_ok();
                    if components::primary_button(ui, "Apply to Graph", can_apply, palette)
                        .clicked()
                    {
                        if let Ok(result_text) = app.jsonpath_preview.clone() {
                            app.set_document(result_text, FileFormat::Json, true);
                            app.show_toast("Applied JSONPath result", false);
                            close_now = true;
                        }
                    }
                    if components::secondary_button(ui, "Close", true, palette).clicked() {
                        close_now = true;
                    }
                });
            });
        });

    if close_now {
        app.active_modal = None;
    }
}

fn show_schema_modal(
    app: &mut JsonGraphApp,
    ctx: &egui::Context,
    palette: &ThemePalette,
    y_slide: f32,
) {
    let mut close_now = false;
    let inner_w = clamp_modal_inner_width(ctx, 540.0);
    let max_scroll_h = (ctx.screen_rect().height() - 280.0).clamp(130.0, 255.0);
    egui::Window::new("JSON Schema")
        .title_bar(false)
        .collapsible(false)
        .auto_sized()
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, y_slide))
        .frame(dialog_frame(palette))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_width(inner_w);
            if dialog_header(
                ui,
                "JSON Schema Validation",
                Some(
                    "Validate live edits against Draft-04/07/2020-12 schemas with $ref resolution.",
                ),
                palette,
                app.reduced_motion,
            ) {
                close_now = true;
            }

            let pal_clone = palette.clone();
            let mut layouter = |ui: &egui::Ui, text: &str, wrap_width: f32| {
                let job = build_syntax_job(text, FileFormat::Json, &pal_clone, wrap_width);
                ui.fonts(|f| f.layout_job(job))
            };

            let code_w = (inner_w - 16.0).max(160.0);
            egui::Frame::NONE
                .fill(palette.canvas)
                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(code_w);
                    egui::ScrollArea::vertical()
                        .id_salt("schema_editor_scroll")
                        .max_height(max_scroll_h)
                        .show(ui, |ui| {
                            ui.add_sized(
                                Vec2::new(code_w, (max_scroll_h - 6.0).max(120.0)),
                                egui::TextEdit::multiline(&mut app.schema_editor_text)
                                    .code_editor()
                                    .frame(false)
                                    .layouter(&mut layouter),
                            );
                        });
                });

            if app.active_schema.is_some() {
                ui.add_space(6.0);
                if app.schema_errors.is_empty() {
                    ui.colored_label(palette.success, "Document passes active schema validation.");
                } else {
                    ui.colored_label(
                        palette.error,
                        format!(
                            "{} schema error(s) — first: {}: {}",
                            app.schema_errors.len(),
                            app.schema_errors[0].path,
                            app.schema_errors[0].message
                        ),
                    );
                }
            }

            dialog_footer(ui, palette, |ui| {
                if components::secondary_button(ui, "Infer Schema from Data", true, palette)
                    .clicked()
                {
                    if let Some(val) = &app.parsed_value {
                        app.schema_editor_text = generate_types(val, TypeLanguage::JsonSchema);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = Tokens::SPACE_SM;
                    if components::primary_button(ui, "Apply Schema", true, palette).clicked() {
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
                    if components::secondary_button(ui, "Disable", true, palette).clicked() {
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

fn show_typegen_modal(
    app: &mut JsonGraphApp,
    ctx: &egui::Context,
    palette: &ThemePalette,
    y_slide: f32,
) {
    let mut close_now = false;
    let inner_w = clamp_modal_inner_width(ctx, 560.0);
    let max_scroll_h = (ctx.screen_rect().height() - 250.0).clamp(140.0, 320.0);
    egui::Window::new("Generate Types")
        .title_bar(false)
        .collapsible(false)
        .auto_sized()
        .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, y_slide))
        .frame(dialog_frame(palette))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_width(inner_w);
            if dialog_header(
                ui,
                "Generate Types",
                Some(
                    "Infer strong interfaces and structs directly from the parsed data structure.",
                ),
                palette,
                app.reduced_motion,
            ) {
                close_now = true;
            }

            let combo_w = if inner_w < 430.0 { 130.0 } else { 196.0 };
            ui.allocate_ui_with_layout(
                Vec2::new(inner_w, Tokens::H_CONTROL),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = Tokens::SPACE_SM;
                    ui.spacing_mut().interact_size.y = Tokens::H_CONTROL;
                    ui.label(
                        egui::RichText::new("Target:")
                            .font(medium_font(Tokens::FONT_META))
                            .color(palette.text_secondary),
                    );
                    egui::ComboBox::from_id_salt("typegen_lang_combo")
                        .width(combo_w)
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
                        ui.spacing_mut().item_spacing.x = Tokens::SPACE_SM;
                        if components::primary_button(ui, "Save File...", true, palette).clicked() {
                            let ext = app.typegen_lang.file_extension();
                            let filename = format!("types.{ext}");
                            match platform::save_text_file(
                                &filename,
                                app.typegen_lang.label(),
                                ext,
                                &app.typegen_output,
                            ) {
                                Ok(Some(msg)) => app.show_toast(msg, false),
                                Ok(None) => {}
                                Err(e) => app.show_toast(e, true),
                            }
                        }
                        if components::secondary_button(ui, "Copy Code", true, palette).clicked() {
                            ctx.copy_text(app.typegen_output.clone());
                            app.show_toast("Copied generated types", false);
                        }
                    });
                },
            );

            ui.add_space(10.0);
            let box_w = (inner_w - 20.0).max(160.0);
            egui::Frame::NONE
                .fill(palette.canvas)
                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                .corner_radius(CornerRadius::same(Tokens::RADIUS_MD))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(box_w);
                    egui::ScrollArea::both()
                        .id_salt("typegen_output_scroll")
                        .max_height(max_scroll_h)
                        .show(ui, |ui| {
                            ui.set_width(box_w);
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
