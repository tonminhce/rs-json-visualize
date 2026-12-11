use crate::app::{ActiveModal, JsonGraphApp, ViewMode};
use crate::formats::{default_sample_json, FileFormat};
use crate::motion::{self, ease_out_expo_approx};
use crate::theme::{medium_font, ThemePalette, Tokens};
use crate::ui::{
    components,
    icons::{self, Icon},
};
use eframe::egui::{self, CornerRadius, FontId, Id, Pos2, Sense, Stroke, Vec2};

#[derive(Clone, Copy)]
enum PaletteAction {
    Import,
    ExportImage,
    GraphView,
    TreeView,
    ToggleEditor,
    ToggleInspector,
    SearchNodes,
    FitGraph,
    FocusRoot,
    RotateLayout,
    CollapseAll,
    ExpandAll,
    FormatDoc,
    MinifyDoc,
    ConvertJson,
    ConvertYaml,
    ConvertXml,
    ConvertCsv,
    OpenJq,
    OpenJsonPath,
    OpenSchema,
    OpenTypeGen,
    ToggleTheme,
    ToggleReducedMotion,
    OpenWelcome,
    LoadSample,
}

struct PaletteCommand {
    action: PaletteAction,
    category: &'static str,
    title: &'static str,
    shortcut: &'static str,
    icon: Icon,
}

const COMMANDS: &[PaletteCommand] = &[
    PaletteCommand {
        action: PaletteAction::Import,
        category: "File",
        title: "Import File or URL...",
        shortcut: "",
        icon: Icon::Upload,
    },
    PaletteCommand {
        action: PaletteAction::ExportImage,
        category: "File",
        title: "Export Graph Image (PNG / JPEG / SVG)...",
        shortcut: "Ctrl+S",
        icon: Icon::DownloadImage,
    },
    PaletteCommand {
        action: PaletteAction::SearchNodes,
        category: "Navigate",
        title: "Search Nodes & Values",
        shortcut: "Ctrl+F",
        icon: Icon::Search,
    },
    PaletteCommand {
        action: PaletteAction::FitGraph,
        category: "Navigate",
        title: "Fit Entire Graph to Viewport",
        shortcut: "Shift+2",
        icon: Icon::FitView,
    },
    PaletteCommand {
        action: PaletteAction::FocusRoot,
        category: "Navigate",
        title: "Focus Root Node",
        shortcut: "Shift+1",
        icon: Icon::FocusRoot,
    },
    PaletteCommand {
        action: PaletteAction::RotateLayout,
        category: "Graph",
        title: "Rotate Layout Direction",
        shortcut: "Ctrl+Shift+D",
        icon: Icon::RotateLayout,
    },
    PaletteCommand {
        action: PaletteAction::CollapseAll,
        category: "Graph",
        title: "Collapse Top-Level Subtrees",
        shortcut: "",
        icon: Icon::CollapseAll,
    },
    PaletteCommand {
        action: PaletteAction::ExpandAll,
        category: "Graph",
        title: "Expand All Nodes",
        shortcut: "",
        icon: Icon::ExpandAll,
    },
    PaletteCommand {
        action: PaletteAction::GraphView,
        category: "View",
        title: "Switch to Graph Canvas",
        shortcut: "",
        icon: Icon::GraphView,
    },
    PaletteCommand {
        action: PaletteAction::TreeView,
        category: "View",
        title: "Switch to Tree Inspector",
        shortcut: "",
        icon: Icon::TreeView,
    },
    PaletteCommand {
        action: PaletteAction::ToggleEditor,
        category: "View",
        title: "Toggle Source Editor Panel",
        shortcut: "",
        icon: Icon::FileCode,
    },
    PaletteCommand {
        action: PaletteAction::ToggleInspector,
        category: "View",
        title: "Toggle Node Inspector Drawer",
        shortcut: "Ctrl+I",
        icon: Icon::PanelRight,
    },
    PaletteCommand {
        action: PaletteAction::OpenJq,
        category: "Tools",
        title: "JSON Query (jq)...",
        shortcut: "",
        icon: Icon::Command,
    },
    PaletteCommand {
        action: PaletteAction::OpenJsonPath,
        category: "Tools",
        title: "JSONPath Extractor...",
        shortcut: "",
        icon: Icon::Search,
    },
    PaletteCommand {
        action: PaletteAction::OpenSchema,
        category: "Tools",
        title: "JSON Schema Validation...",
        shortcut: "",
        icon: Icon::CheckCircle,
    },
    PaletteCommand {
        action: PaletteAction::OpenTypeGen,
        category: "Tools",
        title: "Generate Types (TS / Go / Rust / Kotlin)...",
        shortcut: "",
        icon: Icon::FileCode,
    },
    PaletteCommand {
        action: PaletteAction::FormatDoc,
        category: "Document",
        title: "Format Document",
        shortcut: "",
        icon: Icon::Format,
    },
    PaletteCommand {
        action: PaletteAction::MinifyDoc,
        category: "Document",
        title: "Minify Document",
        shortcut: "",
        icon: Icon::Format,
    },
    PaletteCommand {
        action: PaletteAction::ConvertJson,
        category: "Convert",
        title: "Convert Format to JSON",
        shortcut: "",
        icon: Icon::Sync,
    },
    PaletteCommand {
        action: PaletteAction::ConvertYaml,
        category: "Convert",
        title: "Convert Format to YAML",
        shortcut: "",
        icon: Icon::Sync,
    },
    PaletteCommand {
        action: PaletteAction::ConvertXml,
        category: "Convert",
        title: "Convert Format to XML",
        shortcut: "",
        icon: Icon::Sync,
    },
    PaletteCommand {
        action: PaletteAction::ConvertCsv,
        category: "Convert",
        title: "Convert Format to CSV",
        shortcut: "",
        icon: Icon::Sync,
    },
    PaletteCommand {
        action: PaletteAction::ToggleTheme,
        category: "Preferences",
        title: "Toggle Dark / Light Theme",
        shortcut: "",
        icon: Icon::Moon,
    },
    PaletteCommand {
        action: PaletteAction::ToggleReducedMotion,
        category: "Preferences",
        title: "Toggle Reduced Motion",
        shortcut: "",
        icon: Icon::Sliders,
    },
    PaletteCommand {
        action: PaletteAction::OpenWelcome,
        category: "Help",
        title: "Replay Welcome Intro",
        shortcut: "",
        icon: Icon::BrandNodes,
    },
    PaletteCommand {
        action: PaletteAction::LoadSample,
        category: "File",
        title: "Load Sample Catalog Data",
        shortcut: "",
        icon: Icon::CheckCircle,
    },
];

fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let t = text.to_ascii_lowercase();
    if let Some(pos) = t.find(&q) {
        return Some(1000 - pos as i32 * 4 - t.len() as i32);
    }
    let mut t_chars = t.chars().enumerate();
    let mut score = 200_i32;
    let mut prev_idx = 0_usize;
    for qc in q.chars() {
        let mut found = None;
        for (idx, tc) in t_chars.by_ref() {
            if tc == qc {
                found = Some(idx);
                break;
            }
        }
        let idx = found?;
        if idx == prev_idx + 1 {
            score += 12;
        }
        prev_idx = idx;
    }
    Some(score)
}

pub fn show(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    let open_t = ease_out_expo_approx(motion::animate_t(
        ctx,
        Id::new("cmd_palette_t"),
        app.command_palette_open,
        Tokens::DUR_PALETTE,
        app.reduced_motion,
    ));

    if !app.command_palette_open && open_t <= 0.01 {
        return;
    }

    let screen = ctx.screen_rect();
    if app.command_palette_open {
        egui::Area::new(Id::new("command_palette_backdrop"))
            .fixed_pos(screen.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let resp = ui.allocate_rect(screen, Sense::click());
                ui.painter()
                    .rect_filled(screen, CornerRadius::ZERO, palette.backdrop);
                if resp.clicked() {
                    app.command_palette_open = false;
                }
            });
    }

    let mut matches: Vec<(&PaletteCommand, i32)> = COMMANDS
        .iter()
        .filter_map(|cmd| {
            let full = format!("{} {}", cmd.category, cmd.title);
            fuzzy_score(&app.command_palette_query, &full).map(|sc| (cmd, sc))
        })
        .collect();
    matches.sort_by_key(|a| std::cmp::Reverse(a.1));

    if app.command_palette_idx >= matches.len() {
        app.command_palette_idx = 0;
    }

    let mut execute_action: Option<PaletteAction> = None;

    if app.command_palette_open && !matches.is_empty() {
        ctx.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                app.command_palette_idx = (app.command_palette_idx + 1) % matches.len();
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                let len = matches.len();
                app.command_palette_idx = (app.command_palette_idx + len - 1) % len;
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                execute_action = Some(matches[app.command_palette_idx].0.action);
            }
        });
    }

    let width = 500.0_f32.min((screen.width() - 32.0).max(280.0));
    let y_shift = (1.0 - open_t) * -10.0;
    let top_y = (screen.min.y + screen.height() * 0.14 + y_shift).max(48.0);

    egui::Area::new(Id::new("command_palette_modal"))
        .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, top_y))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(palette.surface)
                .stroke(Stroke::new(1.0_f32, palette.border_strong))
                .corner_radius(CornerRadius::same(Tokens::RADIUS_DIALOG))
                .show(ui, |ui| {
                    ui.set_width(width);
                    egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (ir, _) = ui.allocate_exact_size(
                                    Vec2::splat(Tokens::ICON_SM),
                                    Sense::hover(),
                                );
                                icons::draw_icon(
                                    ui.painter(),
                                    ir,
                                    Icon::Search,
                                    palette.text_muted,
                                );
                                let edit = ui.add(
                                    egui::TextEdit::singleline(&mut app.command_palette_query)
                                        .desired_width(f32::INFINITY)
                                        .font(FontId::proportional(Tokens::FONT_TITLE))
                                        .hint_text("Type a command...")
                                        .frame(false),
                                );
                                if app.command_palette_focus_req {
                                    edit.request_focus();
                                    app.command_palette_focus_req = false;
                                }
                                if edit.changed() {
                                    app.command_palette_idx = 0;
                                }
                            });
                        });

                    components::divider_h(ui, palette);

                    egui::Frame::NONE
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("command_palette_scroll")
                                .max_height(310.0)
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    if matches.is_empty() {
                                        ui.add_space(16.0);
                                        ui.vertical_centered(|ui| {
                                            ui.label(
                                                egui::RichText::new("No matching commands")
                                                    .size(Tokens::FONT_SM)
                                                    .color(palette.text_muted),
                                            );
                                        });
                                        ui.add_space(16.0);
                                    } else {
                                        for (idx, (cmd, _)) in matches.iter().enumerate() {
                                            let is_active = idx == app.command_palette_idx;
                                            let (row_r, resp) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width(), 32.0),
                                                Sense::click(),
                                            );
                                            if is_active || resp.hovered() {
                                                ui.painter().rect_filled(
                                                    row_r,
                                                    CornerRadius::same(Tokens::RADIUS_SM),
                                                    if is_active {
                                                        palette.surface_active
                                                    } else {
                                                        palette.surface_hover
                                                    },
                                                );
                                            }

                                            let ic_rect = egui::Rect::from_center_size(
                                                Pos2::new(row_r.min.x + 16.0, row_r.center().y),
                                                Vec2::splat(Tokens::ICON_XS),
                                            );
                                            icons::draw_icon(
                                                ui.painter(),
                                                ic_rect,
                                                cmd.icon,
                                                if is_active {
                                                    palette.accent
                                                } else {
                                                    palette.text_muted
                                                },
                                            );

                                            ui.painter().text(
                                                Pos2::new(row_r.min.x + 32.0, row_r.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                cmd.title,
                                                if is_active {
                                                    medium_font(Tokens::FONT_SM)
                                                } else {
                                                    FontId::proportional(Tokens::FONT_SM)
                                                },
                                                if is_active {
                                                    palette.text_primary
                                                } else {
                                                    palette.text_secondary
                                                },
                                            );

                                            let right_text = if cmd.shortcut.is_empty() {
                                                cmd.category
                                            } else {
                                                cmd.shortcut
                                            };
                                            ui.painter().text(
                                                Pos2::new(row_r.max.x - 10.0, row_r.center().y),
                                                egui::Align2::RIGHT_CENTER,
                                                right_text,
                                                FontId::monospace(10.5),
                                                palette.text_muted,
                                            );

                                            if resp.clicked() {
                                                execute_action = Some(cmd.action);
                                            }
                                        }
                                    }
                                });
                        });
                });
        });

    if let Some(action) = execute_action {
        app.command_palette_open = false;
        run_action(app, action);
    }
}

fn run_action(app: &mut JsonGraphApp, action: PaletteAction) {
    match action {
        PaletteAction::Import => app.active_modal = Some(ActiveModal::Import),
        PaletteAction::ExportImage => app.active_modal = Some(ActiveModal::Export),
        PaletteAction::GraphView => app.view_mode = ViewMode::Graph,
        PaletteAction::TreeView => app.view_mode = ViewMode::Tree,
        PaletteAction::ToggleEditor => {
            app.editor_collapsed = !app.editor_collapsed;
            app.needs_fit_on_next_rect = true;
        }
        PaletteAction::ToggleInspector => app.inspector_open = !app.inspector_open,
        PaletteAction::SearchNodes => {
            app.view_mode = ViewMode::Graph;
            app.search_open = true;
            app.search_focus_requested = true;
        }
        PaletteAction::FitGraph => app.fit_view(true),
        PaletteAction::FocusRoot => app.focus_root_node(),
        PaletteAction::RotateLayout => app.rotate_direction(),
        PaletteAction::CollapseAll => app.collapse_all(),
        PaletteAction::ExpandAll => app.expand_all(),
        PaletteAction::FormatDoc => app.format_document(true),
        PaletteAction::MinifyDoc => app.format_document(false),
        PaletteAction::ConvertJson => app.convert_format(FileFormat::Json),
        PaletteAction::ConvertYaml => app.convert_format(FileFormat::Yaml),
        PaletteAction::ConvertXml => app.convert_format(FileFormat::Xml),
        PaletteAction::ConvertCsv => app.convert_format(FileFormat::Csv),
        PaletteAction::OpenJq => {
            app.refresh_tool_previews();
            app.active_modal = Some(ActiveModal::Jq);
        }
        PaletteAction::OpenJsonPath => {
            app.refresh_tool_previews();
            app.active_modal = Some(ActiveModal::JsonPath);
        }
        PaletteAction::OpenSchema => app.active_modal = Some(ActiveModal::JsonSchema),
        PaletteAction::OpenTypeGen => {
            app.refresh_tool_previews();
            app.active_modal = Some(ActiveModal::TypeGen);
        }
        PaletteAction::ToggleTheme => app.dark_mode = !app.dark_mode,
        PaletteAction::ToggleReducedMotion => {
            app.reduced_motion = !app.reduced_motion;
            app.show_toast(
                if app.reduced_motion {
                    "Reduced motion enabled"
                } else {
                    "Reduced motion disabled"
                },
                false,
            );
        }
        PaletteAction::OpenWelcome => app.intro.trigger(),
        PaletteAction::LoadSample => {
            app.set_document(default_sample_json(), FileFormat::Json, true);
            app.show_toast("Loaded sample catalog data", false);
        }
    }
}
