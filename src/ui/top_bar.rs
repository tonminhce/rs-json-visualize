use crate::app::{ActiveModal, JsonGraphApp, ViewMode};
use crate::formats::{default_sample_json, value_to_content, FileFormat};
use crate::theme::ThemePalette;
use crate::ui::icons::{self, Icon};
use eframe::egui::{self, Color32, Stroke, Vec2};

pub fn show(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    egui::TopBottomPanel::top("top_toolbar")
        .exact_height(42.0)
        .frame(
            egui::Frame::NONE
                .fill(palette.toolbar_bg)
                .inner_margin(egui::Margin::symmetric(12, 6))
                .stroke(Stroke::NONE),
        )
        .show(ctx, |ui| {
            let panel_rect = ui.max_rect();
            ui.painter().line_segment(
                [
                    egui::pos2(panel_rect.min.x - 12.0, panel_rect.max.y + 6.0),
                    egui::pos2(panel_rect.max.x + 12.0, panel_rect.max.y + 6.0),
                ],
                Stroke::new(1.0_f32, palette.toolbar_border),
            );

            ui.horizontal_centered(|ui| {
                ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                // Brand logo + title
                let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
                icons::draw_icon(ui.painter(), icon_rect, Icon::BrandNodes, palette.accent_blue);
                ui.label(
                    egui::RichText::new("JSON GRAPH")
                        .strong()
                        .size(14.0)
                        .color(palette.interactive_hover),
                );
                ui.add_space(10.0);

                // File menu
                ui.menu_button(
                    egui::RichText::new("File").size(13.0).color(palette.interactive_normal),
                    |ui| {
                        ui.set_min_width(180.0);
                        if ui.button("Import File or URL...").clicked() {
                            app.active_modal = Some(ActiveModal::Import);
                            ui.close_menu();
                        }
                        if ui.button("Export Data File...").clicked() {
                            save_text_file(app);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Format Document").clicked() {
                            app.format_document(true);
                            ui.close_menu();
                        }
                        if ui.button("Minify Document").clicked() {
                            app.format_document(false);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Load Sample Data").clicked() {
                            app.set_document(default_sample_json(), FileFormat::Json, true);
                            app.show_toast("Loaded sample catalog data", false);
                            ui.close_menu();
                        }
                        if ui.button("Clear Editor").clicked() {
                            app.set_document(String::new(), app.format, true);
                            ui.close_menu();
                        }
                    },
                );

                // View menu
                ui.menu_button(
                    egui::RichText::new("View").size(13.0).color(palette.interactive_normal),
                    |ui| {
                        ui.set_min_width(170.0);
                        ui.label(
                            egui::RichText::new("Display Mode")
                                .size(11.5)
                                .color(palette.interactive_normal),
                        );
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(app.view_mode == ViewMode::Graph, "Graph")
                                .clicked()
                            {
                                app.view_mode = ViewMode::Graph;
                            }
                            if ui
                                .selectable_label(app.view_mode == ViewMode::Tree, "Tree")
                                .clicked()
                            {
                                app.view_mode = ViewMode::Tree;
                            }
                        });
                        ui.separator();
                        let toggle_label = if app.editor_collapsed {
                            "Show Code Editor"
                        } else {
                            "Hide Code Editor"
                        };
                        if ui.button(toggle_label).clicked() {
                            app.editor_collapsed = !app.editor_collapsed;
                            app.needs_fit_on_next_rect = true;
                            ui.close_menu();
                        }
                        if ui.button("Export Graph Image...").clicked() {
                            app.active_modal = Some(ActiveModal::Export);
                            ui.close_menu();
                        }
                    },
                );

                // Tools menu
                ui.menu_button(
                    egui::RichText::new("Tools").size(13.0).color(palette.interactive_normal),
                    |ui| {
                        ui.set_min_width(185.0);
                        if ui.button("JSON Query (jq)").clicked() {
                            app.refresh_tool_previews();
                            app.active_modal = Some(ActiveModal::Jq);
                            ui.close_menu();
                        }
                        if ui.button("JSON Path").clicked() {
                            app.refresh_tool_previews();
                            app.active_modal = Some(ActiveModal::JsonPath);
                            ui.close_menu();
                        }
                        if ui.button("JSON Schema").clicked() {
                            app.active_modal = Some(ActiveModal::JsonSchema);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Generate Types").clicked() {
                            app.refresh_tool_previews();
                            app.active_modal = Some(ActiveModal::TypeGen);
                            ui.close_menu();
                        }
                    },
                );

                // Right-aligned actions
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::icon_button(
                        ui,
                        Icon::Fullscreen,
                        16.0,
                        palette.interactive_normal,
                        palette.interactive_hover,
                        if app.is_fullscreen {
                            Some(Color32::from_rgba_unmultiplied(59, 130, 246, 55))
                        } else {
                            None
                        },
                        "Toggle Fullscreen",
                    )
                    .clicked()
                    {
                        app.is_fullscreen = !app.is_fullscreen;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(app.is_fullscreen));
                    }

                    let theme_icon = if app.dark_mode { Icon::Sun } else { Icon::Moon };
                    let theme_tip = if app.dark_mode {
                        "Switch to Light Mode"
                    } else {
                        "Switch to Dark Mode"
                    };
                    if icons::icon_button(
                        ui,
                        theme_icon,
                        16.0,
                        palette.interactive_normal,
                        palette.interactive_hover,
                        None,
                        theme_tip,
                    )
                    .clicked()
                    {
                        app.dark_mode = !app.dark_mode;
                    }

                    ui.add_space(4.0);

                    let redo_color = if app.redo_stack.is_empty() {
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
                        Icon::Redo,
                        16.0,
                        redo_color,
                        palette.interactive_hover,
                        None,
                        "Redo (Ctrl+Y)",
                    )
                    .clicked()
                    {
                        app.redo();
                    }

                    let undo_color = if app.undo_stack.is_empty() {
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
                        Icon::Undo,
                        16.0,
                        undo_color,
                        palette.interactive_hover,
                        None,
                        "Undo (Ctrl+Z)",
                    )
                    .clicked()
                    {
                        app.undo();
                    }
                });
            });
        });
}

fn save_text_file(app: &mut JsonGraphApp) {
    let default_name = format!("data.{}", app.format.extension());
    if let Some(path) = rfd::FileDialog::new()
        .set_file_name(&default_name)
        .add_filter("Data File", &[app.format.extension()])
        .save_file()
    {
        let content = if let Some(val) = &app.parsed_value {
            value_to_content(val, app.format, true).unwrap_or_else(|_| app.text.clone())
        } else {
            app.text.clone()
        };
        match std::fs::write(&path, content) {
            Ok(_) => app.show_toast("Saved file successfully", false),
            Err(e) => app.show_toast(format!("Save failed: {e}"), true),
        }
    }
}
