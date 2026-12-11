use crate::app::JsonGraphApp;
use crate::commands::{self, AppCommand, CommandSpec};
use crate::motion::{self, ease_out_expo_approx};
use crate::theme::{medium_font, ThemePalette, Tokens};
use crate::ui::{components, icons};
use eframe::egui::{self, CornerRadius, FontId, Id, Pos2, Sense, Stroke, Vec2};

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

    let specs = commands::available_commands(app.host_profile);
    let mut matches: Vec<(CommandSpec, i32)> = specs
        .into_iter()
        .filter_map(|cmd| {
            let full = format!("{} {}", cmd.category, cmd.title);
            fuzzy_score(&app.command_palette_query, &full).map(|sc| (cmd, sc))
        })
        .collect();
    matches.sort_by_key(|a| std::cmp::Reverse(a.1));

    if app.command_palette_idx >= matches.len() {
        app.command_palette_idx = 0;
    }

    let mut execute_action: Option<AppCommand> = None;

    if app.command_palette_open && !matches.is_empty() {
        ctx.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                app.command_palette_idx = (app.command_palette_idx + 1) % matches.len();
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                let len = matches.len();
                app.command_palette_idx = (app.command_palette_idx + len - 1) % len;
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                execute_action = Some(matches[app.command_palette_idx].0.cmd);
            }
        });
    }

    let width = 500.0_f32.min((screen.width() - 32.0).max(260.0));
    let y_shift = (1.0 - open_t) * -10.0;
    let top_y = (screen.min.y + screen.height() * 0.14 + y_shift).max(48.0);
    let max_list_h = (screen.height() - top_y - 100.0).clamp(140.0, 310.0);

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
                            ui.allocate_ui_with_layout(
                                Vec2::new(ui.available_width(), 24.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    let (ir, _) = ui.allocate_exact_size(
                                        Vec2::splat(Tokens::ICON_SM),
                                        Sense::hover(),
                                    );
                                    icons::draw_icon(
                                        ui.painter(),
                                        ir,
                                        icons::Icon::Search,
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
                                },
                            );
                        });

                    components::divider_h(ui, palette);

                    egui::Frame::NONE
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("command_palette_scroll")
                                .max_height(max_list_h)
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

                                            let sc_lbl = commands::display_shortcut(cmd);
                                            let right_text = if sc_lbl.is_empty() {
                                                cmd.category
                                            } else {
                                                sc_lbl.as_str()
                                            };
                                            ui.painter().text(
                                                Pos2::new(row_r.max.x - 10.0, row_r.center().y),
                                                egui::Align2::RIGHT_CENTER,
                                                right_text,
                                                FontId::monospace(10.5),
                                                palette.text_muted,
                                            );

                                            if resp.clicked() {
                                                execute_action = Some(cmd.cmd);
                                            }
                                        }
                                    }
                                });
                        });
                });
        });

    if let Some(action) = execute_action {
        app.command_palette_open = false;
        commands::execute(app, action, ctx);
    }
}
