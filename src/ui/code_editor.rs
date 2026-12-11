use crate::app::{EditorGalleyCache, JsonGraphApp};
use crate::formats::FileFormat;
use crate::theme::ThemePalette;
use crate::ui::icons::{self, Icon};
use eframe::egui::{self, text::LayoutJob, Color32, FontId, Stroke, TextFormat, Vec2};

pub fn show(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    egui::SidePanel::left("code_editor_panel")
        .resizable(true)
        .default_width(430.0)
        .width_range(280.0..=780.0)
        .frame(egui::Frame::NONE.fill(palette.editor_bg))
        .show(ctx, |ui| {
            // Top bar inside left editor panel
            egui::Frame::NONE
                .fill(palette.toolbar_bg)
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if icons::icon_button(
                            ui,
                            Icon::PanelLeftClose,
                            15.0,
                            palette.interactive_normal,
                            palette.interactive_hover,
                            None,
                            "Collapse code editor",
                        )
                        .clicked()
                        {
                            app.editor_collapsed = true;
                            app.needs_fit_on_next_rect = true;
                        }

                        // Status badge (Valid / Syntax Error / Schema Errors)
                        let has_syntax_err = app.parse_error.is_some();
                        let has_schema_err = !app.schema_errors.is_empty();
                        if has_syntax_err || has_schema_err {
                            let (badge_rect, badge_resp) =
                                ui.allocate_exact_size(Vec2::new(66.0, 24.0), egui::Sense::hover());
                            let painter = ui.painter();
                            icons::draw_icon(
                                painter,
                                egui::Rect::from_min_size(
                                    badge_rect.min + Vec2::new(2.0, 4.0),
                                    Vec2::splat(15.0),
                                ),
                                Icon::ErrorCircle,
                                palette.text_danger,
                            );
                            painter.text(
                                badge_rect.min + Vec2::new(22.0, 12.0),
                                egui::Align2::LEFT_CENTER,
                                "Invalid",
                                FontId::proportional(12.0),
                                palette.text_danger,
                            );
                            badge_resp.on_hover_ui(|ui| {
                                ui.set_max_width(360.0);
                                if let Some(err) = &app.parse_error {
                                    ui.colored_label(palette.text_danger, err);
                                }
                                for se in app.schema_errors.iter().take(6) {
                                    ui.colored_label(
                                        palette.text_danger,
                                        format!("{}: {}", se.path, se.message),
                                    );
                                }
                            });
                        } else {
                            let (badge_rect, _) =
                                ui.allocate_exact_size(Vec2::new(58.0, 24.0), egui::Sense::hover());
                            let painter = ui.painter();
                            icons::draw_icon(
                                painter,
                                egui::Rect::from_min_size(
                                    badge_rect.min + Vec2::new(2.0, 4.0),
                                    Vec2::splat(15.0),
                                ),
                                Icon::CheckCircle,
                                palette.text_positive,
                            );
                            painter.text(
                                badge_rect.min + Vec2::new(22.0, 12.0),
                                egui::Align2::LEFT_CENTER,
                                "Valid",
                                FontId::proportional(12.0),
                                palette.interactive_normal,
                            );
                        }

                        // Live Transform toggle
                        let live_color = if app.live_transform {
                            palette.interactive_hover
                        } else {
                            palette.interactive_normal
                        };
                        let live_btn_bg = if app.live_transform {
                            Color32::from_rgba_unmultiplied(59, 130, 246, 35)
                        } else {
                            Color32::TRANSPARENT
                        };
                        let (live_rect, live_resp) =
                            ui.allocate_exact_size(Vec2::new(112.0, 24.0), egui::Sense::click());
                        if live_resp.hovered() || app.live_transform {
                            ui.painter().rect_filled(
                                live_rect,
                                egui::CornerRadius::same(6),
                                if live_resp.hovered() {
                                    Color32::from_rgba_unmultiplied(128, 128, 128, 32)
                                } else {
                                    live_btn_bg
                                },
                            );
                        }
                        icons::draw_icon(
                            ui.painter(),
                            egui::Rect::from_min_size(
                                live_rect.min + Vec2::new(5.0, 4.5),
                                Vec2::splat(15.0),
                            ),
                            Icon::Sync,
                            live_color,
                        );
                        ui.painter().text(
                            live_rect.min + Vec2::new(24.0, 12.0),
                            egui::Align2::LEFT_CENTER,
                            "Live Transform",
                            FontId::proportional(12.0),
                            live_color,
                        );
                        if live_resp
                            .on_hover_text("Automatically update graph as you type")
                            .clicked()
                        {
                            app.live_transform = !app.live_transform;
                            if app.live_transform {
                                app.reparse_and_relayout(false);
                            }
                        }

                        if !app.live_transform {
                            if icons::icon_button(
                                ui,
                                Icon::Play,
                                14.0,
                                palette.text_positive,
                                palette.interactive_hover,
                                None,
                                "Apply edits to graph",
                            )
                            .clicked()
                            {
                                app.reparse_and_relayout(false);
                            }
                        }

                        if icons::icon_button(
                            ui,
                            Icon::Format,
                            14.0,
                            palette.interactive_normal,
                            palette.interactive_hover,
                            None,
                            "Format document",
                        )
                        .clicked()
                        {
                            app.format_document(true);
                        }

                        // Right: Format selector dropdown
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            egui::ComboBox::from_id_salt("format_selector")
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
                        });
                    });
                });

            let sep_rect = ui.available_rect_before_wrap();
            ui.painter().line_segment(
                [
                    egui::pos2(sep_rect.min.x, sep_rect.min.y),
                    egui::pos2(sep_rect.max.x, sep_rect.min.y),
                ],
                Stroke::new(1.0_f32, palette.toolbar_border),
            );

            // Virtualized line-number gutter + cached syntax-highlighted TextEdit
            let line_count = app.cached_line_count.max(1);
            let digits = line_count.to_string().len().max(2);
            let gutter_width = (digits as f32) * 8.5 + 16.0;
            let format = app.format;
            let dark_mode = app.dark_mode;
            let palette_clone = palette.clone();
            let mono_font = FontId::monospace(13.0);
            let row_h = ui.fonts(|f| f.row_height(&mono_font)).max(14.0);
            let mut galley_cache = app.editor_galley_cache.take();

            egui::ScrollArea::both()
                .id_salt("editor_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        // Virtualized line-number gutter (paints only lines intersecting clip_rect)
                        let total_h = (line_count as f32 * row_h + 16.0).max(ui.available_height());
                        let (_, gutter_rect) =
                            ui.allocate_space(Vec2::new(gutter_width, total_h));
                        ui.painter().rect_filled(
                            gutter_rect,
                            egui::CornerRadius::ZERO,
                            palette.gutter_bg,
                        );

                        let clip = ui.clip_rect();
                        let vis_top = (clip.min.y - gutter_rect.min.y - 8.0).max(0.0);
                        let vis_bot = (clip.max.y - gutter_rect.min.y - 8.0).max(0.0);
                        let first_line = (vis_top / row_h).floor() as usize;
                        let last_line = ((vis_bot / row_h).ceil() as usize + 2).min(line_count);
                        let gutter_painter = ui.painter_at(gutter_rect);
                        for idx in first_line..last_line {
                            let y = gutter_rect.min.y + 8.0 + (idx as f32) * row_h;
                            let num_str = format!("{:>digits$}", idx + 1);
                            gutter_painter.text(
                                egui::pos2(gutter_rect.min.x + 8.0, y),
                                egui::Align2::LEFT_TOP,
                                num_str,
                                mono_font.clone(),
                                palette.gutter_text,
                            );
                        }

                        // Highlighted TextEdit with O(1) memoized Galley cache
                        let wrap_bits = f32::INFINITY.to_bits();
                        let mut layouter = |ui: &egui::Ui, text: &str, _wrap_width: f32| {
                            if let Some(ref cached) = galley_cache {
                                if cached.format == format
                                    && cached.dark_mode == dark_mode
                                    && cached.wrap_width_bits == wrap_bits
                                    && cached.galley.text() == text
                                {
                                    return std::sync::Arc::clone(&cached.galley);
                                }
                            }
                            let job = build_syntax_job(text, format, &palette_clone, f32::INFINITY);
                            let galley = ui.fonts(|f| f.layout_job(job));
                            galley_cache = Some(EditorGalleyCache {
                                format,
                                dark_mode,
                                wrap_width_bits: wrap_bits,
                                galley: std::sync::Arc::clone(&galley),
                            });
                            galley
                        };

                        let prev_len = app.text.len();
                        let edit_resp = ui.add_sized(
                            Vec2::new(
                                ui.available_width().max(640.0),
                                ui.available_height().max(400.0),
                            ),
                            egui::TextEdit::multiline(&mut app.text)
                                .code_editor()
                                .frame(false)
                                .margin(egui::Margin::symmetric(8, 8))
                                .desired_width(f32::INFINITY)
                                .layouter(&mut layouter),
                        );

                        if edit_resp.changed() {
                            app.on_text_edited();
                            if app.text.len() != prev_len {
                                app.push_undo_snapshot(false);
                            }
                            app.schedule_live_reparse();
                        }
                    });
                });

            app.editor_galley_cache = galley_cache;
        });
}

pub fn show_reopen_tab(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("reopen_editor_tab"))
        .fixed_pos(egui::pos2(0.0, screen.center().y - 52.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 104.0), egui::Sense::click());
            let bg = if palette.dark {
                if resp.hovered() {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(0xE8, 0xE8, 0xE8)
                }
            } else if resp.hovered() {
                Color32::from_rgb(0x33, 0x33, 0x33)
            } else {
                Color32::from_rgb(0x1C, 0x1C, 0x1E)
            };
            let fg = if palette.dark {
                Color32::from_rgb(0x1C, 0x1C, 0x1E)
            } else {
                Color32::WHITE
            };
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius {
                    nw: 0,
                    sw: 0,
                    ne: 8,
                    se: 8,
                },
                bg,
            );
            icons::draw_icon(
                ui.painter(),
                egui::Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
                Icon::ChevronsRight,
                fg,
            );
            if resp.on_hover_text("Open code editor").clicked() {
                app.editor_collapsed = false;
                app.needs_fit_on_next_rect = true;
            }
        });
}

pub fn build_syntax_job(
    text: &str,
    format: FileFormat,
    palette: &ThemePalette,
    wrap_width: f32,
) -> LayoutJob {
    let font = FontId::monospace(13.0);
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;

    // For large files (> 64 KB), skip per-token layout spans so typing & scrolling stay 60 FPS.
    if text.len() > 64_000 {
        job.append(text, 0.0, TextFormat::simple(font, palette.node_text));
        return job;
    }

    match format {
        FileFormat::Json => highlight_json(text, &font, palette, &mut job),
        FileFormat::Yaml => highlight_yaml(text, &font, palette, &mut job),
        FileFormat::Xml => highlight_xml(text, &font, palette, &mut job),
        FileFormat::Csv => highlight_csv(text, &font, palette, &mut job),
    }

    job
}

fn push_span(job: &mut LayoutJob, slice: &str, font: &FontId, color: Color32) {
    if !slice.is_empty() {
        job.append(slice, 0.0, TextFormat::simple(font.clone(), color));
    }
}

fn highlight_json(text: &str, font: &FontId, palette: &ThemePalette, job: &mut LayoutJob) {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    let comment_col = if palette.dark {
        Color32::from_rgb(0x6A, 0x99, 0x55)
    } else {
        Color32::from_rgb(0x00, 0x80, 0x00)
    };
    let str_col = if palette.dark {
        Color32::from_rgb(0xCE, 0x91, 0x78)
    } else {
        Color32::from_rgb(0xA3, 0x15, 0x15)
    };
    let punct_col = palette.interactive_normal;

    while i < len {
        let b = bytes[i];
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            push_span(job, &text[start..i], font, comment_col);
            continue;
        }
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            push_span(job, &text[start..i], font, comment_col);
            continue;
        }
        if b == b'"' {
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            let mut k = i;
            while k < len && (bytes[k] == b' ' || bytes[k] == b'\t') {
                k += 1;
            }
            let is_key = k < len && bytes[k] == b':';
            push_span(
                job,
                &text[start..i],
                font,
                if is_key { palette.node_key } else { str_col },
            );
            continue;
        }
        if b == b'-' || b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_digit()
                    || bytes[i] == b'.'
                    || bytes[i] == b'e'
                    || bytes[i] == b'E'
                    || bytes[i] == b'+'
                    || bytes[i] == b'-')
            {
                i += 1;
            }
            push_span(job, &text[start..i], font, palette.node_integer);
            continue;
        }
        if text[i..].starts_with("true") {
            push_span(job, "true", font, palette.node_bool_true);
            i += 4;
            continue;
        }
        if text[i..].starts_with("false") {
            push_span(job, "false", font, palette.node_bool_false);
            i += 5;
            continue;
        }
        if text[i..].starts_with("null") {
            push_span(job, "null", font, palette.node_null);
            i += 4;
            continue;
        }

        let start = i;
        let ch = text[i..].chars().next().unwrap();
        i += ch.len_utf8();
        let col = if matches!(b, b'{' | b'}' | b'[' | b']' | b':' | b',') {
            punct_col
        } else {
            palette.node_text
        };
        push_span(job, &text[start..i], font, col);
    }
}

fn highlight_yaml(text: &str, font: &FontId, palette: &ThemePalette, job: &mut LayoutJob) {
    let comment_col = Color32::from_rgb(0x6A, 0x99, 0x55);
    for (idx, line) in text.split('\n').enumerate() {
        if idx > 0 {
            push_span(job, "\n", font, palette.node_text);
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            push_span(job, line, font, comment_col);
            continue;
        }
        if let Some(colon) = line.find(':') {
            let key_part = &line[..=colon];
            let val_part = &line[colon + 1..];
            push_span(job, key_part, font, palette.node_key);
            let vt = val_part.trim();
            let vcol = if vt == "true" {
                palette.node_bool_true
            } else if vt == "false" {
                palette.node_bool_false
            } else if vt == "null" || vt == "~" {
                palette.node_null
            } else if vt.parse::<f64>().is_ok() {
                palette.node_integer
            } else {
                palette.node_value
            };
            push_span(job, val_part, font, vcol);
        } else {
            push_span(job, line, font, palette.node_value);
        }
    }
}

fn highlight_xml(text: &str, font: &FontId, palette: &ThemePalette, job: &mut LayoutJob) {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        if bytes[i] == b'<' {
            let start = i;
            while i < len && bytes[i] != b'>' {
                i += 1;
            }
            if i < len {
                i += 1;
            }
            push_span(job, &text[start..i], font, palette.node_key);
        } else {
            let start = i;
            while i < len && bytes[i] != b'<' {
                i += 1;
            }
            push_span(job, &text[start..i], font, palette.node_value);
        }
    }
}

fn highlight_csv(text: &str, font: &FontId, palette: &ThemePalette, job: &mut LayoutJob) {
    for (line_idx, line) in text.split('\n').enumerate() {
        if line_idx > 0 {
            push_span(job, "\n", font, palette.node_text);
        }
        let col = if line_idx == 0 {
            palette.node_key
        } else {
            palette.node_value
        };
        push_span(job, line, font, col);
    }
}
