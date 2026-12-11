use crate::app::{EditorGalleyCache, JsonGraphApp};
use crate::formats::FileFormat;
use crate::motion::{self, lerp_color};
use crate::theme::{ThemePalette, Tokens};
use crate::ui::{
    components,
    icons::{self, Icon},
};
use eframe::egui::{
    self, text::LayoutJob, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextFormat, Vec2,
};

pub fn show(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    let available = ctx.screen_rect().width();
    let max_side = (available * 0.52).max(200.0);
    let default_w = (available * 0.34).clamp(210.0, 400.0).min(max_side);

    egui::SidePanel::left("code_editor_panel")
        .resizable(true)
        .default_width(default_w)
        .width_range(190.0..=max_side)
        .frame(egui::Frame::NONE.fill(palette.surface))
        .show(ctx, |ui| {
            let panel_rect = ui.max_rect();

            let line_hint = app.editor_cursor_line.map(|ln| format!("Ln {}", ln + 1));
            components::panel_header(ui, "Source", line_hint.as_deref(), palette, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;

                if components::icon_button(
                    ui,
                    Icon::PanelLeftClose,
                    Tokens::ICON_XS,
                    false,
                    true,
                    palette,
                    app.reduced_motion,
                    "Collapse source editor",
                )
                .clicked()
                {
                    app.editor_collapsed = true;
                    app.needs_fit_on_next_rect = true;
                }

                if !app.live_transform
                    && components::icon_button(
                        ui,
                        Icon::Play,
                        Tokens::ICON_XS,
                        false,
                        true,
                        palette,
                        app.reduced_motion,
                        "Apply changes to graph",
                    )
                    .clicked()
                {
                    app.reparse_and_relayout(false);
                }

                if components::icon_button(
                    ui,
                    Icon::Format,
                    Tokens::ICON_XS,
                    false,
                    true,
                    palette,
                    app.reduced_motion,
                    "Format document",
                )
                .clicked()
                {
                    app.format_document(true);
                }

                if components::toolbar_button(
                    ui,
                    Some(Icon::Sync),
                    "Live",
                    app.live_transform,
                    palette,
                    app.reduced_motion,
                    Some("Automatically sync edits to graph"),
                )
                .clicked()
                {
                    app.live_transform = !app.live_transform;
                    if app.live_transform {
                        app.reparse_and_relayout(false);
                    }
                }
            });

            // Inline syntax error banner (never overlaps editor lines)
            if let Some(err) = &app.parse_error {
                egui::Frame::NONE
                    .fill(palette.error_subtle)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let (ir, _) =
                                ui.allocate_exact_size(Vec2::new(13.0, 15.0), Sense::hover());
                            icons::draw_icon(
                                ui.painter(),
                                Rect::from_center_size(ir.center(), Vec2::splat(13.0)),
                                Icon::ErrorCircle,
                                palette.error,
                            );
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(err)
                                        .font(FontId::proportional(Tokens::FONT_META))
                                        .color(palette.error),
                                )
                                .wrap(),
                            );
                        });
                    });
                components::divider_h(ui, palette);
            }

            // Virtualized line-number gutter + cached syntax-highlighted TextEdit
            let line_count = app.cached_line_count.max(1);
            let digits = line_count.to_string().len().max(2);
            let code_font_sz = app.code_font_size.clamp(11.0, 18.0);
            let gutter_width = (digits as f32) * (code_font_sz * 0.63) + 18.0;
            let format = app.format;
            let dark_mode = app.dark_mode;
            let palette_clone = palette.clone();
            let mono_font = FontId::monospace(code_font_sz);
            let row_h = ui.fonts(|f| f.row_height(&mono_font)).max(16.0);
            let active_line = app.editor_cursor_line;
            let mut galley_cache = app.editor_galley_cache.take();
            let font_size_bits = code_font_sz.to_bits();

            egui::ScrollArea::both()
                .id_salt("editor_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let total_h = (line_count as f32 * row_h + 24.0).max(ui.available_height());
                        let (_, gutter_rect) = ui.allocate_space(Vec2::new(gutter_width, total_h));
                        ui.painter().rect_filled(
                            gutter_rect,
                            egui::CornerRadius::ZERO,
                            palette.canvas,
                        );
                        ui.painter().line_segment(
                            [
                                Pos2::new(gutter_rect.max.x, gutter_rect.min.y),
                                Pos2::new(gutter_rect.max.x, gutter_rect.max.y),
                            ],
                            Stroke::new(1.0_f32, palette.border_subtle),
                        );

                        let clip = ui.clip_rect();
                        let vis_top = (clip.min.y - gutter_rect.min.y - 8.0).max(0.0);
                        let vis_bot = (clip.max.y - gutter_rect.min.y - 8.0).max(0.0);
                        let first_line = (vis_top / row_h).floor() as usize;
                        let last_line = ((vis_bot / row_h).ceil() as usize + 2).min(line_count);
                        let gutter_painter = ui.painter_at(gutter_rect);
                        for idx in first_line..last_line {
                            let y = gutter_rect.min.y + 8.0 + (idx as f32) * row_h;
                            let is_cur = active_line == Some(idx);
                            if is_cur {
                                gutter_painter.rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(gutter_rect.min.x, y),
                                        Vec2::new(gutter_width - 1.0, row_h),
                                    ),
                                    egui::CornerRadius::ZERO,
                                    palette.surface_hover,
                                );
                            }
                            let num_str = format!("{:>digits$}", idx + 1);
                            gutter_painter.text(
                                egui::pos2(gutter_rect.max.x - 8.0, y),
                                egui::Align2::RIGHT_TOP,
                                num_str,
                                mono_font.clone(),
                                if is_cur {
                                    palette.text_primary
                                } else {
                                    palette.text_muted
                                },
                            );
                        }

                        // Highlighted TextEdit with O(1) memoized Galley cache
                        let wrap_bits = f32::INFINITY.to_bits();
                        let mut layouter = |ui: &egui::Ui, text: &str, _wrap_width: f32| {
                            if let Some(ref cached) = galley_cache {
                                if cached.format == format
                                    && cached.dark_mode == dark_mode
                                    && cached.font_size_bits == font_size_bits
                                    && cached.wrap_width_bits == wrap_bits
                                    && cached.galley.text() == text
                                {
                                    return std::sync::Arc::clone(&cached.galley);
                                }
                            }
                            let job = build_syntax_job_sized(
                                text,
                                format,
                                &palette_clone,
                                f32::INFINITY,
                                code_font_sz,
                            );
                            let galley = ui.fonts(|f| f.layout_job(job));
                            galley_cache = Some(EditorGalleyCache {
                                format,
                                dark_mode,
                                font_size_bits,
                                wrap_width_bits: wrap_bits,
                                galley: std::sync::Arc::clone(&galley),
                            });
                            galley
                        };

                        let prev_len = app.text.len();
                        let code_w = ui.available_width().max(520.0);
                        let code_h = ui.available_height().max(400.0);

                        // Subtle active-line indicator behind TextEdit
                        if let Some(cur_ln) = active_line {
                            let cursor_y = gutter_rect.min.y + 8.0 + (cur_ln as f32) * row_h;
                            let band_rect = Rect::from_min_size(
                                Pos2::new(gutter_rect.max.x + 1.0, cursor_y),
                                Vec2::new(code_w, row_h),
                            );
                            let band_col = Color32::from_rgba_unmultiplied(
                                palette.surface_hover.r(),
                                palette.surface_hover.g(),
                                palette.surface_hover.b(),
                                if dark_mode { 115 } else { 150 },
                            );
                            ui.painter()
                                .rect_filled(band_rect, egui::CornerRadius::ZERO, band_col);
                        }

                        let output = egui::TextEdit::multiline(&mut app.text)
                            .code_editor()
                            .frame(false)
                            .margin(egui::Margin::symmetric(8, 8))
                            .desired_width(f32::INFINITY)
                            .min_size(Vec2::new(code_w, code_h))
                            .layouter(&mut layouter)
                            .show(ui);

                        if output.response.has_focus() {
                            if let Some(cr) = output.cursor_range {
                                app.editor_cursor_line = Some(cr.primary.rcursor.row);
                            }
                        }

                        if output.response.changed() {
                            app.on_text_edited();
                            if app.text.len() != prev_len {
                                app.push_undo_snapshot(false);
                            }
                            app.schedule_live_reparse();
                        }
                    });
                });

            app.editor_galley_cache = galley_cache;

            // Crisp right border dividing editor from central workspace
            ui.painter().line_segment(
                [panel_rect.right_top(), panel_rect.right_bottom()],
                Stroke::new(1.0_f32, palette.border_subtle),
            );
        });
}

pub fn show_reopen_tab(app: &mut JsonGraphApp, ctx: &egui::Context, palette: &ThemePalette) {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("reopen_editor_tab"))
        .fixed_pos(Pos2::new(0.0, screen.center().y - 38.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(24.0, 76.0), Sense::click());
            let hover_t = motion::animate_t(
                ctx,
                resp.id.with("reopen_hover"),
                resp.hovered(),
                Tokens::DUR_HOVER,
                app.reduced_motion,
            );
            let bg = lerp_color(palette.surface_elevated, palette.surface_hover, hover_t);
            let border = lerp_color(palette.border_default, palette.border_strong, hover_t);
            let fg = lerp_color(palette.text_secondary, palette.text_primary, hover_t);

            let cr = egui::CornerRadius {
                nw: 0,
                sw: 0,
                ne: Tokens::RADIUS_MD,
                se: Tokens::RADIUS_MD,
            };
            ui.painter().rect_filled(rect, cr, bg);
            ui.painter()
                .rect_stroke(rect, cr, Stroke::new(1.0_f32, border), StrokeKind::Inside);
            icons::draw_icon(
                ui.painter(),
                Rect::from_center_size(rect.center(), Vec2::splat(Tokens::ICON_XS)),
                Icon::ChevronsRight,
                fg,
            );
            if resp.on_hover_text("Expand Source Editor").clicked() {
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
    build_syntax_job_sized(text, format, palette, wrap_width, Tokens::FONT_BODY)
}

pub fn build_syntax_job_sized(
    text: &str,
    format: FileFormat,
    palette: &ThemePalette,
    wrap_width: f32,
    font_size: f32,
) -> LayoutJob {
    let font = FontId::monospace(font_size);
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;

    // For large files (> 64 KB), skip per-token spans so editing & scrolling stay 60 FPS.
    if text.len() > 64_000 {
        job.append(text, 0.0, TextFormat::simple(font, palette.text_primary));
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

    while i < len {
        let b = bytes[i];
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            push_span(job, &text[start..i], font, palette.syn_comment);
            continue;
        }
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            push_span(job, &text[start..i], font, palette.syn_comment);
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
                if is_key {
                    palette.syn_key
                } else {
                    palette.syn_string
                },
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
            push_span(job, &text[start..i], font, palette.syn_number);
            continue;
        }
        if text[i..].starts_with("true") {
            push_span(job, "true", font, palette.syn_bool);
            i += 4;
            continue;
        }
        if text[i..].starts_with("false") {
            push_span(job, "false", font, palette.syn_bool);
            i += 5;
            continue;
        }
        if text[i..].starts_with("null") {
            push_span(job, "null", font, palette.syn_null);
            i += 4;
            continue;
        }

        let start = i;
        let ch = text[i..].chars().next().unwrap();
        i += ch.len_utf8();
        let col = if matches!(b, b'{' | b'}' | b'[' | b']' | b':' | b',') {
            palette.syn_punct
        } else {
            palette.text_primary
        };
        push_span(job, &text[start..i], font, col);
    }
}

fn highlight_yaml(text: &str, font: &FontId, palette: &ThemePalette, job: &mut LayoutJob) {
    for (idx, line) in text.split('\n').enumerate() {
        if idx > 0 {
            push_span(job, "\n", font, palette.text_primary);
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            push_span(job, line, font, palette.syn_comment);
            continue;
        }
        if let Some(colon) = line.find(':') {
            let key_part = &line[..=colon];
            let val_part = &line[colon + 1..];
            push_span(job, key_part, font, palette.syn_key);
            let vt = val_part.trim();
            let vcol = if vt == "true" || vt == "false" {
                palette.syn_bool
            } else if vt == "null" || vt == "~" {
                palette.syn_null
            } else if vt.parse::<f64>().is_ok() {
                palette.syn_number
            } else {
                palette.syn_string
            };
            push_span(job, val_part, font, vcol);
        } else {
            push_span(job, line, font, palette.syn_string);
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
            push_span(job, &text[start..i], font, palette.syn_key);
        } else {
            let start = i;
            while i < len && bytes[i] != b'<' {
                i += 1;
            }
            push_span(job, &text[start..i], font, palette.syn_string);
        }
    }
}

fn highlight_csv(text: &str, font: &FontId, palette: &ThemePalette, job: &mut LayoutJob) {
    for (line_idx, line) in text.split('\n').enumerate() {
        if line_idx > 0 {
            push_span(job, "\n", font, palette.text_primary);
        }
        let col = if line_idx == 0 {
            palette.syn_key
        } else {
            palette.syn_string
        };
        push_span(job, line, font, col);
    }
}
