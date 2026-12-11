use crate::app::{ActiveModal, JsonGraphApp, ViewMode};
use crate::formats::{default_sample_json, value_to_content, FileFormat};
use crate::platform;
use crate::theme::{medium_font, ThemePalette, Tokens};
use crate::ui::{
    components,
    icons::{self, Icon},
};
use eframe::egui::{self, Color32, FontId, Id, Sense, Stroke, StrokeKind, Vec2};

pub fn show(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    egui::TopBottomPanel::top("top_toolbar")
        .exact_height(Tokens::H_TOOLBAR)
        .frame(
            egui::Frame::NONE
                .fill(palette.surface)
                .inner_margin(egui::Margin::symmetric(Tokens::SPACE_MD as i8, 6))
                .stroke(Stroke::NONE),
        )
        .show(ctx, |ui| {
            let panel_rect = ui.max_rect();
            ui.painter().line_segment(
                [
                    egui::pos2(panel_rect.min.x - Tokens::SPACE_MD, panel_rect.max.y + 6.0),
                    egui::pos2(panel_rect.max.x + Tokens::SPACE_MD, panel_rect.max.y + 6.0),
                ],
                Stroke::new(1.0_f32, palette.border_subtle),
            );

            let narrow = panel_rect.width() < 860.0;

            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;

                // Brand identity (title-cased, crisp geometric vector mark)
                let (icon_rect, _) =
                    ui.allocate_exact_size(Vec2::splat(Tokens::ICON_MD), Sense::hover());
                icons::draw_icon(ui.painter(), icon_rect, Icon::BrandNodes, palette.accent);
                ui.label(
                    egui::RichText::new("RS JSON Visualize")
                        .font(medium_font(Tokens::FONT_TITLE))
                        .color(palette.text_primary),
                );
                ui.add_space(4.0);
                components::divider_v(ui, palette, 18.0);

                // File menu
                ui.menu_button(
                    egui::RichText::new("File")
                        .font(FontId::proportional(Tokens::FONT_SM))
                        .color(palette.text_secondary),
                    |ui| {
                        ui.set_min_width(196.0);
                        if ui.button("Import File or URL...").clicked() {
                            app.active_modal = Some(ActiveModal::Import);
                            ui.close_menu();
                        }
                        if ui.button("Export Data File...").clicked() {
                            save_text_file(app);
                            ui.close_menu();
                        }
                        if ui.button("Export Graph Image...").clicked() {
                            app.active_modal = Some(ActiveModal::Export);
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
                        ui.separator();
                        if ui.button("Welcome Intro").clicked() {
                            app.intro.trigger();
                            ui.close_menu();
                        }
                    },
                );

                // Tools menu
                ui.menu_button(
                    egui::RichText::new("Tools")
                        .font(FontId::proportional(Tokens::FONT_SM))
                        .color(palette.text_secondary),
                    |ui| {
                        ui.set_min_width(196.0);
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
                        if ui.button("JSON Schema Validation").clicked() {
                            app.active_modal = Some(ActiveModal::JsonSchema);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Generate Types...").clicked() {
                            app.refresh_tool_previews();
                            app.active_modal = Some(ActiveModal::TypeGen);
                            ui.close_menu();
                        }
                    },
                );

                components::divider_v(ui, palette, 18.0);

                // Direct View Mode segmented switch (Graph | Tree)
                let prev_mode = app.view_mode;
                components::segmented_control(
                    ui,
                    Id::new("toolbar_view_mode"),
                    &mut app.view_mode,
                    &[
                        (ViewMode::Graph, Some(Icon::GraphView), "Graph"),
                        (ViewMode::Tree, Some(Icon::TreeView), "Tree"),
                    ],
                    palette,
                    app.reduced_motion,
                );
                if app.view_mode != prev_mode && app.view_mode == ViewMode::Graph {
                    app.needs_fit_on_next_rect = false;
                }

                ui.add_space(4.0);

                // Command Palette trigger (Raycast style)
                if show_command_trigger(ui, palette, narrow, app.reduced_motion) {
                    app.command_palette_open = true;
                    app.command_palette_focus_req = true;
                    app.command_palette_query.clear();
                    app.command_palette_idx = 0;
                }

                // Right-aligned utilities & document actions
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;

                    if components::icon_button(
                        ui,
                        Icon::Fullscreen,
                        Tokens::ICON_XS,
                        app.is_fullscreen,
                        true,
                        palette,
                        app.reduced_motion,
                        "Toggle Fullscreen",
                    )
                    .clicked()
                    {
                        app.is_fullscreen = !app.is_fullscreen;
                        platform::toggle_fullscreen(ctx, app.is_fullscreen);
                    }

                    let theme_icon = if app.dark_mode { Icon::Sun } else { Icon::Moon };
                    let theme_tip = if app.dark_mode {
                        "Switch to Light Theme"
                    } else {
                        "Switch to Dark Theme"
                    };
                    if components::icon_button(
                        ui,
                        theme_icon,
                        Tokens::ICON_XS,
                        false,
                        true,
                        palette,
                        app.reduced_motion,
                        theme_tip,
                    )
                    .clicked()
                    {
                        app.dark_mode = !app.dark_mode;
                    }

                    if components::icon_button(
                        ui,
                        Icon::PanelRight,
                        Tokens::ICON_XS,
                        app.inspector_open,
                        true,
                        palette,
                        app.reduced_motion,
                        "Toggle Node Inspector (Ctrl+I)",
                    )
                    .clicked()
                    {
                        app.inspector_open = !app.inspector_open;
                    }

                    components::divider_v(ui, palette, 18.0);

                    if components::icon_button(
                        ui,
                        Icon::DownloadImage,
                        Tokens::ICON_XS,
                        app.active_modal == Some(ActiveModal::Export),
                        true,
                        palette,
                        app.reduced_motion,
                        "Export Image (Ctrl+S)",
                    )
                    .clicked()
                    {
                        app.active_modal = Some(ActiveModal::Export);
                    }

                    if components::icon_button(
                        ui,
                        Icon::Upload,
                        Tokens::ICON_XS,
                        app.active_modal == Some(ActiveModal::Import),
                        true,
                        palette,
                        app.reduced_motion,
                        "Import File or URL...",
                    )
                    .clicked()
                    {
                        app.active_modal = Some(ActiveModal::Import);
                    }

                    if !narrow {
                        components::divider_v(ui, palette, 18.0);

                        if components::icon_button(
                            ui,
                            Icon::Redo,
                            Tokens::ICON_XS,
                            false,
                            !app.redo_stack.is_empty(),
                            palette,
                            app.reduced_motion,
                            "Redo (Ctrl+Y)",
                        )
                        .clicked()
                        {
                            app.redo();
                        }

                        if components::icon_button(
                            ui,
                            Icon::Undo,
                            Tokens::ICON_XS,
                            false,
                            !app.undo_stack.is_empty(),
                            palette,
                            app.reduced_motion,
                            "Undo (Ctrl+Z)",
                        )
                        .clicked()
                        {
                            app.undo();
                        }

                        ui.add_space(4.0);

                        egui::ComboBox::from_id_salt("toolbar_format_combo")
                            .width(72.0)
                            .selected_text(app.format.label())
                            .show_ui(ui, |ui| {
                                for fmt in FileFormat::ALL {
                                    if ui
                                        .selectable_label(app.format == fmt, fmt.label())
                                        .clicked()
                                    {
                                        app.convert_format(fmt);
                                    }
                                }
                            });
                    }
                });
            });
        });
}

fn show_command_trigger(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    narrow: bool,
    reduced_motion: bool,
) -> bool {
    let w = if narrow { 30.0 } else { 148.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hover_t = crate::motion::animate_t(
            ui.ctx(),
            resp.id.with("cmd_hover"),
            resp.hovered(),
            Tokens::DUR_HOVER,
            reduced_motion,
        );
        let bg = crate::motion::lerp_color(palette.canvas, palette.surface_hover, hover_t);
        let stroke =
            crate::motion::lerp_color(palette.border_default, palette.border_strong, hover_t);
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(Tokens::RADIUS_MD), bg);
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(Tokens::RADIUS_MD),
            Stroke::new(1.0_f32, stroke),
            StrokeKind::Inside,
        );
        let ic_rect = egui::Rect::from_center_size(
            egui::pos2(rect.min.x + 14.0, rect.center().y),
            Vec2::splat(13.0),
        );
        icons::draw_icon(ui.painter(), ic_rect, Icon::Command, palette.text_muted);

        if !narrow {
            ui.painter().text(
                egui::pos2(rect.min.x + 26.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                "Commands",
                FontId::proportional(Tokens::FONT_META),
                palette.text_muted,
            );
            let kbd_rect = egui::Rect::from_center_size(
                egui::pos2(rect.max.x - 24.0, rect.center().y),
                Vec2::new(38.0, 17.0),
            );
            ui.painter().rect_filled(
                kbd_rect,
                egui::CornerRadius::same(Tokens::RADIUS_SM),
                palette.surface_elevated,
            );
            ui.painter().rect_stroke(
                kbd_rect,
                egui::CornerRadius::same(Tokens::RADIUS_SM),
                Stroke::new(1.0_f32, palette.border_subtle),
                StrokeKind::Inside,
            );
            ui.painter().text(
                kbd_rect.center(),
                egui::Align2::CENTER_CENTER,
                "Ctrl K",
                FontId::monospace(10.0),
                palette.text_muted,
            );
        }
    }
    resp.on_hover_text("Open Command Palette (Ctrl+K)")
        .clicked()
}

fn save_text_file(app: &mut JsonGraphApp) {
    let default_name = format!("data.{}", app.format.extension());
    let content = if let Some(val) = &app.parsed_value {
        value_to_content(val, app.format, true).unwrap_or_else(|_| app.text.clone())
    } else {
        app.text.clone()
    };
    match platform::save_text_file(&default_name, "Data File", app.format.extension(), &content) {
        Ok(Some(msg)) => app.show_toast(msg, false),
        Ok(None) => {}
        Err(e) => app.show_toast(e, true),
    }
}
