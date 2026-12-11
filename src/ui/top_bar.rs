use crate::app::{ActiveModal, JsonGraphApp, ViewMode};
use crate::commands;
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

            let width = panel_rect.width();
            let narrow = width < 880.0;
            let ultra_narrow = width < 680.0;

            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.spacing_mut().interact_size.y = Tokens::H_CONTROL_SM;
                ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;

                // Brand identity (clean optical title adapting at constrained widths)
                let (icon_rect, _) =
                    ui.allocate_exact_size(Vec2::splat(Tokens::ICON_MD), Sense::hover());
                icons::draw_icon(ui.painter(), icon_rect, Icon::BrandNodes, palette.accent);
                ui.label(
                    egui::RichText::new(if ultra_narrow {
                        "RS JSON"
                    } else {
                        "RS JSON Visualize"
                    })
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
                        ui.set_min_width(204.0);
                        if ui.button("Import File or URL...").clicked() {
                            commands::execute(app, commands::AppCommand::Import, ctx);
                            ui.close_menu();
                        }
                        if ui.button("Export Data File...").clicked() {
                            save_text_file(app);
                            ui.close_menu();
                        }
                        if ui.button("Export Graph Image...").clicked() {
                            commands::execute(app, commands::AppCommand::ExportImage, ctx);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Format Document").clicked() {
                            commands::execute(app, commands::AppCommand::FormatDoc, ctx);
                            ui.close_menu();
                        }
                        if ui.button("Minify Document").clicked() {
                            commands::execute(app, commands::AppCommand::MinifyDoc, ctx);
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
                            commands::execute(app, commands::AppCommand::OpenWelcome, ctx);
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
                        ui.set_min_width(204.0);
                        if ui.button("JSON Query (jq)").clicked() {
                            commands::execute(app, commands::AppCommand::OpenJq, ctx);
                            ui.close_menu();
                        }
                        if ui.button("JSON Path").clicked() {
                            commands::execute(app, commands::AppCommand::OpenJsonPath, ctx);
                            ui.close_menu();
                        }
                        if ui.button("JSON Schema Validation").clicked() {
                            commands::execute(app, commands::AppCommand::OpenSchema, ctx);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Generate Types...").clicked() {
                            commands::execute(app, commands::AppCommand::OpenTypeGen, ctx);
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

                // Right-aligned utilities & overflow controls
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
                        commands::execute(app, commands::AppCommand::ToggleTheme, ctx);
                    }

                    if components::icon_button(
                        ui,
                        Icon::PanelRight,
                        Tokens::ICON_XS,
                        app.inspector_open,
                        true,
                        palette,
                        app.reduced_motion,
                        &format!(
                            "Toggle Node Inspector ({}+I)",
                            commands::platform_mod_label()
                        ),
                    )
                    .clicked()
                    {
                        commands::execute(app, commands::AppCommand::ToggleInspector, ctx);
                    }

                    if !narrow {
                        components::divider_v(ui, palette, 18.0);

                        if components::icon_button(
                            ui,
                            Icon::DownloadImage,
                            Tokens::ICON_XS,
                            app.active_modal == Some(ActiveModal::Export),
                            true,
                            palette,
                            app.reduced_motion,
                            &format!("Export Image ({}+S)", commands::platform_mod_label()),
                        )
                        .clicked()
                        {
                            commands::execute(app, commands::AppCommand::ExportImage, ctx);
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
                            commands::execute(app, commands::AppCommand::Import, ctx);
                        }

                        components::divider_v(ui, palette, 18.0);

                        if components::icon_button(
                            ui,
                            Icon::Redo,
                            Tokens::ICON_XS,
                            false,
                            !app.redo_stack.is_empty(),
                            palette,
                            app.reduced_motion,
                            &format!("Redo ({}+Y)", commands::platform_mod_label()),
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
                            &format!("Undo ({}+Z)", commands::platform_mod_label()),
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
                    } else {
                        // Constrained-width overflow menu preserving full access to format/history/import/export
                        ui.menu_button(
                            egui::RichText::new("···")
                                .font(FontId::monospace(Tokens::FONT_SM))
                                .color(palette.text_secondary),
                            |ui| {
                                ui.set_min_width(184.0);
                                ui.label(
                                    egui::RichText::new(format!("Format ({})", app.format.label()))
                                        .font(medium_font(Tokens::FONT_META))
                                        .color(palette.text_muted),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    for fmt in FileFormat::ALL {
                                        if ui
                                            .selectable_label(app.format == fmt, fmt.label())
                                            .clicked()
                                        {
                                            app.convert_format(fmt);
                                            ui.close_menu();
                                        }
                                    }
                                });
                                ui.separator();
                                if ui
                                    .add_enabled(
                                        !app.undo_stack.is_empty(),
                                        egui::Button::new("Undo"),
                                    )
                                    .clicked()
                                {
                                    app.undo();
                                    ui.close_menu();
                                }
                                if ui
                                    .add_enabled(
                                        !app.redo_stack.is_empty(),
                                        egui::Button::new("Redo"),
                                    )
                                    .clicked()
                                {
                                    app.redo();
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button("Import File / URL...").clicked() {
                                    commands::execute(app, commands::AppCommand::Import, ctx);
                                    ui.close_menu();
                                }
                                if ui.button("Export Graph Image...").clicked() {
                                    commands::execute(app, commands::AppCommand::ExportImage, ctx);
                                    ui.close_menu();
                                }
                            },
                        );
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
    let w = if narrow { Tokens::H_CONTROL_SM } else { 152.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, Tokens::H_CONTROL_SM), Sense::click());
    if ui.is_rect_visible(rect) {
        let hover_t = crate::motion::animate_t(
            ui.ctx(),
            resp.id.with("cmd_hover"),
            resp.hovered() || resp.has_focus(),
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
        let ic_center_x = if narrow {
            rect.center().x
        } else {
            rect.min.x + 14.0
        };
        let ic_rect = egui::Rect::from_center_size(
            egui::pos2(ic_center_x, rect.center().y),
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
            let kbd_text = format!("{} K", commands::platform_mod_label());
            let kbd_font = FontId::monospace(10.0);
            let kbd_galley = ui
                .painter()
                .layout_no_wrap(kbd_text, kbd_font, palette.text_muted);
            let kbd_w = (kbd_galley.size().x + 10.0).ceil().max(34.0);
            let kbd_rect = egui::Rect::from_center_size(
                egui::pos2(rect.max.x - 5.0 - kbd_w * 0.5, rect.center().y),
                Vec2::new(kbd_w, 18.0),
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
            ui.painter().galley(
                egui::pos2(
                    kbd_rect.center().x - kbd_galley.size().x * 0.5,
                    kbd_rect.center().y - kbd_galley.size().y * 0.5,
                ),
                kbd_galley,
                Color32::TRANSPARENT,
            );
        }
    }
    resp.on_hover_text(format!(
        "Open Command Palette ({}+K)",
        commands::platform_mod_label()
    ))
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
