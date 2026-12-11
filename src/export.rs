use crate::graph::{layout::LayoutResult, parser::ROW_HEIGHT, GraphData, PathSegment, RowKind};
use crate::theme::ThemePalette;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use eframe::egui::{self, Color32, FontFamily, Pos2, Rect};
use image::{ImageFormat, Rgba, RgbaImage};
use std::collections::HashSet;
use std::fmt::Write as _;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Png,
    Jpeg,
    Svg,
}

impl ExportFormat {
    pub const ALL: [ExportFormat; 3] = [ExportFormat::Png, ExportFormat::Jpeg, ExportFormat::Svg];

    pub fn label(self) -> &'static str {
        match self {
            ExportFormat::Png => "PNG",
            ExportFormat::Jpeg => "JPEG",
            ExportFormat::Svg => "SVG",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Png => "png",
            ExportFormat::Jpeg => "jpeg",
            ExportFormat::Svg => "svg",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportScope {
    FullGraph,
    CurrentViewport,
}

impl ExportScope {
    pub fn label(self) -> &'static str {
        match self {
            ExportScope::FullGraph => "Full Graph",
            ExportScope::CurrentViewport => "Current View",
        }
    }
}

pub const EXPORT_SWATCHES: [&str; 17] = [
    "#B80000",
    "#DB3E00",
    "#FCCB00",
    "#008B02",
    "#006B76",
    "#1273DE",
    "#004DCF",
    "#5300EB",
    "#EB9694",
    "#FAD0C3",
    "#FEF3BD",
    "#C1E1C5",
    "#BEDADC",
    "#C4DEF6",
    "#BED3F3",
    "#D4C4FB",
    "transparent",
];

#[derive(Clone, Debug)]
pub struct ExportConfig {
    pub filename: String,
    pub format: ExportFormat,
    pub scope: ExportScope,
    pub scale: f32,
    pub bg_hex: String,
}

impl Default for ExportConfig {
    fn default() -> Self {
        Self {
            filename: "rs-json-visualize".to_string(),
            format: ExportFormat::Png,
            scope: ExportScope::FullGraph,
            scale: 2.0,
            bg_hex: "#FFFFFF".to_string(),
        }
    }
}

pub fn parse_bg_color(input: &str) -> Option<Color32> {
    let trimmed = input.trim();
    if trimmed.eq_ignore_ascii_case("transparent") || trimmed.is_empty() {
        return None;
    }
    crate::graph::parser::parse_color_swatch(trimmed)
}

pub fn estimate_export_dimensions(
    layout: &LayoutResult,
    viewport_world: Option<Rect>,
    config: &ExportConfig,
) -> (u32, u32, bool) {
    let region = resolve_export_region(layout, viewport_world, config.scope);
    let pad = 32.0_f32;
    let raw_w = (region.width() + pad * 2.0).max(200.0);
    let raw_h = (region.height() + pad * 2.0).max(200.0);
    if config.format == ExportFormat::Svg {
        return (raw_w.ceil() as u32, raw_h.ceil() as u32, false);
    }
    let max_dim = 8192.0_f32;
    let clamped_scale = config
        .scale
        .min(max_dim / raw_w)
        .min(max_dim / raw_h)
        .max(0.25);
    let downscaled = clamped_scale + 0.01 < config.scale;
    (
        (raw_w * clamped_scale).ceil() as u32,
        (raw_h * clamped_scale).ceil() as u32,
        downscaled,
    )
}

fn resolve_export_region(
    layout: &LayoutResult,
    viewport_world: Option<Rect>,
    scope: ExportScope,
) -> Rect {
    match scope {
        ExportScope::CurrentViewport => viewport_world
            .filter(|r| r.is_positive() && r.width() > 10.0 && r.height() > 10.0)
            .unwrap_or(layout.bounds),
        ExportScope::FullGraph => layout.bounds,
    }
}

fn write_css_color(out: &mut String, c: Color32) {
    if c.a() == 255 {
        let _ = write!(out, "#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
    } else {
        let _ = write!(
            out,
            "rgba({},{},{},{:.3})",
            c.r(),
            c.g(),
            c.b(),
            c.a() as f32 / 255.0
        );
    }
}

fn push_escaped_xml(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
}

fn row_value_color(kind: RowKind, palette: &ThemePalette) -> Color32 {
    match kind {
        RowKind::Null => palette.node_null,
        RowKind::Number => palette.node_integer,
        RowKind::Bool(true) => palette.node_bool_true,
        RowKind::Bool(false) => palette.node_bool_false,
        RowKind::Object { .. } | RowKind::Array { .. } | RowKind::String => palette.node_value,
    }
}

fn truncate_display(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}...")
    } else {
        prefix
    }
}

/// Self-contained vector SVG export (no `foreignObject` or external URLs — compatible with PDF/Inkscape converters).
pub fn render_graph_svg(
    graph: &GraphData,
    layout: &LayoutResult,
    collapsed: &HashSet<Vec<PathSegment>>,
    palette: &ThemePalette,
    bg: Option<Color32>,
    viewport_world: Option<Rect>,
    scope: ExportScope,
) -> String {
    let region = resolve_export_region(layout, viewport_world, scope);
    let pad = 32.0_f32;
    let width = (region.width() + pad * 2.0).max(200.0);
    let height = (region.height() + pad * 2.0).max(200.0);
    let shift_x = pad - region.min.x;
    let shift_y = pad - region.min.y;
    let filter_rect = region.expand(80.0);
    let crop_to_region = scope == ExportScope::CurrentViewport && viewport_world.is_some();

    let mut svg = String::with_capacity(layout.visible_nodes.len() * 256 + 1024);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width:.0}" height="{height:.0}" viewBox="0 0 {width:.1} {height:.1}" font-family="ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace" font-size="12">"#
    );

    if let Some(bg_col) = bg {
        svg.push_str(r#"  <rect x="0" y="0" width=""#);
        let _ = write!(svg, r#"{width:.1}" height="{height:.1}" fill=""#);
        write_css_color(&mut svg, bg_col);
        svg.push_str("\" />\n");
    }

    let _ = writeln!(svg, r#"  <g transform="translate({shift_x:.1},{shift_y:.1})">"#);

    let mut edge_stroke_css = String::with_capacity(16);
    write_css_color(&mut edge_stroke_css, palette.edge_stroke);
    let mut lbl_bg_css = String::with_capacity(16);
    write_css_color(&mut lbl_bg_css, bg.unwrap_or(palette.grid_bg));
    let mut lbl_fg_css = String::with_capacity(16);
    write_css_color(&mut lbl_fg_css, palette.interactive_normal);

    for edge in &layout.edges {
        if crop_to_region && !edge.bounds.intersects(filter_rect) {
            continue;
        }
        let _ = writeln!(
            svg,
            r#"    <path d="M {:.1} {:.1} C {:.1} {:.1}, {:.1} {:.1}, {:.1} {:.1}" fill="none" stroke="{edge_stroke_css}" stroke-width="1.5" stroke-linecap="round" />"#,
            edge.p0.x, edge.p0.y, edge.p1.x, edge.p1.y, edge.p2.x, edge.p2.y, edge.p3.x, edge.p3.y
        );
        if let Some(lbl) = &edge.label {
            let approx_w = (lbl.chars().count() as f32) * 7.0 + 10.0;
            let _ = writeln!(
                svg,
                r#"    <rect x="{:.1}" y="{:.1}" width="{approx_w:.1}" height="18" rx="4" fill="{lbl_bg_css}" />"#,
                edge.label_pos.x - approx_w * 0.5,
                edge.label_pos.y - 9.0
            );
            let _ = write!(
                svg,
                r#"    <text x="{:.1}" y="{:.1}" text-anchor="middle" dominant-baseline="central" font-family="sans-serif" font-size="11" fill="{lbl_fg_css}">"#,
                edge.label_pos.x, edge.label_pos.y
            );
            push_escaped_xml(&mut svg, lbl);
            svg.push_str("</text>\n");
        }
    }

    let mut shadow_css = String::with_capacity(24);
    write_css_color(&mut shadow_css, palette.node_shadow);
    let mut fill_css = String::with_capacity(16);
    write_css_color(&mut fill_css, palette.node_fill);
    let mut stroke_css = String::with_capacity(16);
    write_css_color(&mut stroke_css, palette.node_stroke);
    let mut divider_css = String::with_capacity(16);
    write_css_color(&mut divider_css, palette.node_divider);
    let mut key_css = String::with_capacity(16);
    write_css_color(&mut key_css, palette.node_key);

    for &nid in &layout.visible_nodes {
        let (Some(node), Some(rect)) = (graph.node(nid), layout.rect_of(nid)) else {
            continue;
        };
        if crop_to_region && !rect.intersects(filter_rect) {
            continue;
        }
        let x = rect.min.x;
        let y = rect.min.y;
        let w = rect.width();
        let h = rect.height();

        let _ = writeln!(
            svg,
            r#"    <rect x="{:.1}" y="{:.1}" width="{w:.1}" height="{h:.1}" rx="5" fill="{shadow_css}" />"#,
            x + 2.0,
            y + 2.0
        );
        let _ = writeln!(
            svg,
            r#"    <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="5" fill="{fill_css}" stroke="{stroke_css}" stroke-width="1" />"#
        );

        for (idx, row) in node.rows.iter().enumerate() {
            if !node.is_single_value && idx + 1 < node.rows.len() {
                let dy = y + ((idx + 1) as f32) * ROW_HEIGHT;
                let _ = writeln!(
                    svg,
                    r#"    <line x1="{x:.1}" y1="{dy:.1}" x2="{:.1}" y2="{dy:.1}" stroke="{divider_css}" stroke-width="1" />"#,
                    x + w
                );
            }

            let row_mid_y = if node.is_single_value {
                y + h * 0.5
            } else {
                y + (idx as f32 + 0.5) * ROW_HEIGHT
            };
            let mut cursor_x = x + 10.0;

            let is_collapsed = row
                .collapse_path
                .as_ref()
                .map(|p| collapsed.contains(p))
                .unwrap_or(false);
            if row.collapse_path.is_some() {
                let _ = writeln!(
                    svg,
                    r#"    <rect x="{cursor_x:.1}" y="{:.1}" width="14" height="14" rx="3" fill="none" stroke="{divider_css}" stroke-width="1" />"#,
                    row_mid_y - 7.0
                );
                let _ = writeln!(
                    svg,
                    r#"    <text x="{:.1}" y="{row_mid_y:.1}" text-anchor="middle" dominant-baseline="central" font-size="11" fill="{lbl_fg_css}">{}</text>"#,
                    cursor_x + 7.0,
                    if is_collapsed { "+" } else { "-" }
                );
                cursor_x += 20.0;
            }

            if let Some(k) = &row.key {
                let k_w = ((k.chars().count() + 2) as f32) * 7.25;
                let _ = write!(
                    svg,
                    r#"    <text x="{cursor_x:.1}" y="{row_mid_y:.1}" dominant-baseline="central" fill="{key_css}">"#
                );
                push_escaped_xml(&mut svg, k);
                svg.push_str(": </text>\n");
                cursor_x += k_w;
            }

            if let Some(swatch) = row.color_swatch {
                let _ = write!(
                    svg,
                    r#"    <rect x="{cursor_x:.1}" y="{:.1}" width="12" height="12" rx="3" fill=""#,
                    row_mid_y - 6.0
                );
                write_css_color(&mut svg, swatch);
                svg.push_str(r#"" stroke="rgba(128,128,128,0.4)" />"#);
                svg.push('\n');
                cursor_x += 18.0;
            }

            let val_text = if is_collapsed {
                match row.kind {
                    RowKind::Object { count } => format!("... {count} keys"),
                    RowKind::Array { count } => format!("... {count} items"),
                    _ => truncate_display(&row.display_value, 80),
                }
            } else {
                truncate_display(&row.display_value, 80)
            };

            let _ = write!(
                svg,
                r#"    <text x="{cursor_x:.1}" y="{row_mid_y:.1}" dominant-baseline="central" fill=""#
            );
            write_css_color(&mut svg, row_value_color(row.kind, palette));
            svg.push_str("\">");
            push_escaped_xml(&mut svg, &val_text);
            svg.push_str("</text>\n");
        }
    }

    svg.push_str("  </g>\n</svg>\n");
    svg
}

fn load_mono_font_bytes() -> Option<Vec<u8>> {
    let defs = egui::FontDefinitions::default();
    if let Some(family_fonts) = defs.families.get(&FontFamily::Monospace) {
        for name in family_fonts {
            if let Some(data) = defs.font_data.get(name) {
                return Some(data.font.to_vec());
            }
        }
    }
    defs.font_data.values().next().map(|d| d.font.to_vec())
}

#[inline]
fn blend_pixel(img: &mut RgbaImage, x: i32, y: i32, color: Color32, coverage: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let alpha = (color.a() as f32 / 255.0) * coverage.clamp(0.0, 1.0);
    if alpha <= 0.002 {
        return;
    }
    let dst = img.get_pixel_mut(x as u32, y as u32);
    if alpha >= 0.998 {
        *dst = Rgba([color.r(), color.g(), color.b(), 255]);
        return;
    }
    let inv = 1.0 - alpha;
    let da = dst[3] as f32 / 255.0;
    let out_a = alpha + da * inv;
    if out_a <= 0.001 {
        return;
    }
    let r = (color.r() as f32 * alpha + dst[0] as f32 * da * inv) / out_a;
    let g = (color.g() as f32 * alpha + dst[1] as f32 * da * inv) / out_a;
    let b = (color.b() as f32 * alpha + dst[2] as f32 * da * inv) / out_a;
    *dst = Rgba([
        r.round().clamp(0.0, 255.0) as u8,
        g.round().clamp(0.0, 255.0) as u8,
        b.round().clamp(0.0, 255.0) as u8,
        (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
    ]);
}

/// Fast rounded-rect rasterizer: uses direct interior scanline fills without per-pixel `sqrt`
/// except inside the 4 corner radius bands (10-20x faster on large node exports).
fn draw_filled_rounded_rect(
    img: &mut RgbaImage,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    color: Color32,
) {
    let min_x = x.floor().max(0.0) as i32;
    let min_y = y.floor().max(0.0) as i32;
    let max_x = (x + w).ceil().min(img.width() as f32) as i32;
    let max_y = (y + h).ceil().min(img.height() as f32) as i32;
    if min_x >= max_x || min_y >= max_y {
        return;
    }

    let rad = r.min(w * 0.5).min(h * 0.5);
    let inner_x0 = x + rad;
    let inner_x1 = x + w - rad;
    let inner_y0 = y + rad;
    let inner_y1 = y + h - rad;

    let solid_x0 = (x + 1.0).ceil().max(0.0) as i32;
    let solid_x1 = (x + w - 1.0).floor().min(img.width() as f32) as i32;

    for py in min_y..max_y {
        let cy = py as f32 + 0.5;
        let in_mid_y = cy >= inner_y0 && cy <= inner_y1;
        if in_mid_y && color.a() == 255 && solid_x0 < solid_x1 {
            // Edge anti-aliasing at left/right border
            for px in min_x..solid_x0.min(max_x) {
                let cx = px as f32 + 0.5;
                let dist = (x - cx).max(0.0);
                let cov = (0.5 - dist + 0.5).clamp(0.0, 1.0);
                blend_pixel(img, px, py, color, cov);
            }
            // Fast interior solid fill
            let raw = [color.r(), color.g(), color.b(), 255];
            let stride = img.width() as usize * 4;
            let row_slice = img.as_mut();
            let row_off = (py as usize) * stride;
            for px in solid_x0.max(min_x)..solid_x1.min(max_x) {
                let off = row_off + (px as usize) * 4;
                row_slice[off..off + 4].copy_from_slice(&raw);
            }
            for px in solid_x1.max(min_x)..max_x {
                let cx = px as f32 + 0.5;
                let dist = (cx - (x + w)).max(0.0);
                let cov = (1.0 - dist).clamp(0.0, 1.0);
                blend_pixel(img, px, py, color, cov);
            }
            continue;
        }

        for px in min_x..max_x {
            let cx = px as f32 + 0.5;
            let dx = if cx < inner_x0 {
                inner_x0 - cx
            } else if cx > inner_x1 {
                cx - inner_x1
            } else {
                0.0
            };
            let dy = if cy < inner_y0 {
                inner_y0 - cy
            } else if cy > inner_y1 {
                cy - inner_y1
            } else {
                0.0
            };
            let dist = if dx > 0.0 && dy > 0.0 {
                (dx * dx + dy * dy).sqrt() - rad
            } else {
                (cx - x).max(0.0).min(x + w - cx)
                    .min((cy - y).max(0.0).min(y + h - cy))
                    * -1.0
            };
            let cov = (0.5 - dist).clamp(0.0, 1.0);
            if cov > 0.0 && cx >= x - 1.0 && cx <= x + w + 1.0 && cy >= y - 1.0 && cy <= y + h + 1.0
            {
                blend_pixel(img, px, py, color, cov);
            }
        }
    }
}

fn draw_stroke_rounded_rect(
    img: &mut RgbaImage,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    stroke_w: f32,
    color: Color32,
) {
    let min_x = (x - stroke_w).floor().max(0.0) as i32;
    let min_y = (y - stroke_w).floor().max(0.0) as i32;
    let max_x = (x + w + stroke_w).ceil().min(img.width() as f32) as i32;
    let max_y = (y + h + stroke_w).ceil().min(img.height() as f32) as i32;
    let rad = r.min(w * 0.5).min(h * 0.5);
    let half_s = stroke_w * 0.5;
    let margin = half_s + 1.5;

    for py in min_y..max_y {
        let cy = py as f32 + 0.5;
        let near_top_or_bot = (cy - y).abs() <= margin + rad || (cy - (y + h)).abs() <= margin + rad;
        if !near_top_or_bot {
            // Only left and right vertical edges intersect this row
            for px in [
                (x - margin).floor().max(0.0) as i32..=(x + margin).ceil().min(img.width() as f32) as i32,
                (x + w - margin).floor().max(0.0) as i32..=(x + w + margin).ceil().min(img.width() as f32) as i32,
            ]
            .into_iter()
            .flatten()
            {
                let cx = px as f32 + 0.5;
                let qx = (cx - (x + w * 0.5)).abs() - (w * 0.5 - rad);
                let qy = (cy - (y + h * 0.5)).abs() - (h * 0.5 - rad);
                let sdf =
                    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
                let dist = sdf.abs() - half_s;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    blend_pixel(img, px, py, color, cov);
                }
            }
            continue;
        }
        for px in min_x..max_x {
            let cx = px as f32 + 0.5;
            let qx = (cx - (x + w * 0.5)).abs() - (w * 0.5 - rad);
            let qy = (cy - (y + h * 0.5)).abs() - (h * 0.5 - rad);
            let sdf =
                (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
            let dist = sdf.abs() - half_s;
            let cov = (0.5 - dist).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend_pixel(img, px, py, color, cov);
            }
        }
    }
}

fn draw_line_aa(img: &mut RgbaImage, p0: Pos2, p1: Pos2, thickness: f32, color: Color32) {
    let min_x = p0.x.min(p1.x) - thickness - 1.0;
    let max_x = p0.x.max(p1.x) + thickness + 1.0;
    let min_y = p0.y.min(p1.y) - thickness - 1.0;
    let max_y = p0.y.max(p1.y) + thickness + 1.0;

    let vx = p1.x - p0.x;
    let vy = p1.y - p0.y;
    let len_sq = vx * vx + vy * vy;
    if len_sq <= 1e-6 {
        return;
    }

    let half_t = thickness * 0.5;
    for py in (min_y.floor() as i32)..=(max_y.ceil() as i32) {
        for px in (min_x.floor() as i32)..=(max_x.ceil() as i32) {
            let cx = px as f32 + 0.5;
            let cy = py as f32 + 0.5;
            let t = (((cx - p0.x) * vx + (cy - p0.y) * vy) / len_sq).clamp(0.0, 1.0);
            let proj_x = p0.x + t * vx;
            let proj_y = p0.y + t * vy;
            let dist = ((cx - proj_x).powi(2) + (cy - proj_y).powi(2)).sqrt() - half_t;
            let cov = (0.5 - dist).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend_pixel(img, px, py, color, cov);
            }
        }
    }
}

fn draw_text_line(
    img: &mut RgbaImage,
    font: &FontRef<'_>,
    text: &str,
    x: f32,
    baseline_y: f32,
    px_size: f32,
    color: Color32,
    max_x: f32,
) -> f32 {
    let scale = PxScale::from(px_size);
    let scaled = font.as_scaled(scale);
    let mut caret = x;
    let mut prev_glyph = None;

    for ch in text.chars() {
        let gid = scaled.glyph_id(ch);
        if let Some(prev) = prev_glyph {
            caret += scaled.kern(prev, gid);
        }
        let adv = scaled.h_advance(gid);
        if caret + adv > max_x {
            break;
        }
        let glyph = gid.with_scale_and_position(scale, ab_glyph::point(caret, baseline_y));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bb = outlined.px_bounds();
            outlined.draw(|gx, gy, cov| {
                blend_pixel(
                    img,
                    bb.min.x as i32 + gx as i32,
                    bb.min.y as i32 + gy as i32,
                    color,
                    cov,
                );
            });
        }
        caret += adv;
        prev_glyph = Some(gid);
    }
    caret
}

pub fn render_graph_rgba(
    graph: &GraphData,
    layout: &LayoutResult,
    collapsed: &HashSet<Vec<PathSegment>>,
    palette: &ThemePalette,
    bg: Option<Color32>,
    desired_scale: f32,
    viewport_world: Option<Rect>,
    scope: ExportScope,
) -> Result<RgbaImage, String> {
    let font_bytes = load_mono_font_bytes().ok_or("No embedded font available")?;
    let font = FontRef::try_from_slice(&font_bytes).map_err(|e| format!("Font error: {e}"))?;

    let region = resolve_export_region(layout, viewport_world, scope);
    let pad = 32.0_f32;
    let raw_w = (region.width() + pad * 2.0).max(200.0);
    let raw_h = (region.height() + pad * 2.0).max(200.0);

    let max_dim = 8192.0_f32;
    let scale = desired_scale
        .min(max_dim / raw_w)
        .min(max_dim / raw_h)
        .max(0.25);

    let img_w = (raw_w * scale).ceil() as u32;
    let img_h = (raw_h * scale).ceil() as u32;
    let fill = bg.unwrap_or(Color32::TRANSPARENT);
    let mut img = RgbaImage::from_pixel(
        img_w,
        img_h,
        Rgba([fill.r(), fill.g(), fill.b(), fill.a()]),
    );

    let filter_rect = region.expand(80.0);
    let crop_to_region = scope == ExportScope::CurrentViewport && viewport_world.is_some();
    let offset = Pos2::new(pad - region.min.x, pad - region.min.y);
    let pt = |p: Pos2| Pos2::new((p.x + offset.x) * scale, (p.y + offset.y) * scale);

    for edge in &layout.edges {
        if crop_to_region && !edge.bounds.intersects(filter_rect) {
            continue;
        }
        let steps = 24;
        let mut prev = pt(edge.p0);
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            let cur = pt(crate::graph::layout::cubic_bezier(
                edge.p0, edge.p1, edge.p2, edge.p3, t,
            ));
            draw_line_aa(&mut img, prev, cur, 1.5 * scale, palette.edge_stroke);
            prev = cur;
        }
        if let Some(lbl) = &edge.label {
            let lp = pt(edge.label_pos);
            let px_sz = 11.5 * scale;
            let text_w = (lbl.chars().count() as f32) * (6.9 * scale);
            let pill_w = text_w + 10.0 * scale;
            let pill_h = 18.0 * scale;
            let pill_bg = bg.unwrap_or(palette.grid_bg);
            draw_filled_rounded_rect(
                &mut img,
                lp.x - pill_w * 0.5,
                lp.y - pill_h * 0.5,
                pill_w,
                pill_h,
                4.0 * scale,
                pill_bg,
            );
            draw_text_line(
                &mut img,
                &font,
                lbl,
                lp.x - text_w * 0.5,
                lp.y + px_sz * 0.34,
                px_sz,
                palette.interactive_normal,
                img_w as f32,
            );
        }
    }

    let px_sz = 13.0 * scale;
    for &nid in &layout.visible_nodes {
        let (Some(node), Some(rect)) = (graph.node(nid), layout.rect_of(nid)) else {
            continue;
        };
        if crop_to_region && !rect.intersects(filter_rect) {
            continue;
        }
        let nx = (rect.min.x + offset.x) * scale;
        let ny = (rect.min.y + offset.y) * scale;
        let nw = rect.width() * scale;
        let nh = rect.height() * scale;
        let rad = 5.0 * scale;

        draw_filled_rounded_rect(
            &mut img,
            nx + 2.0 * scale,
            ny + 2.0 * scale,
            nw,
            nh,
            rad,
            palette.node_shadow,
        );
        draw_filled_rounded_rect(&mut img, nx, ny, nw, nh, rad, palette.node_fill);
        draw_stroke_rounded_rect(
            &mut img,
            nx,
            ny,
            nw,
            nh,
            rad,
            1.0 * scale,
            palette.node_stroke,
        );

        for (idx, row) in node.rows.iter().enumerate() {
            if !node.is_single_value && idx + 1 < node.rows.len() {
                let div_y = ny + ((idx + 1) as f32) * ROW_HEIGHT * scale;
                draw_line_aa(
                    &mut img,
                    Pos2::new(nx + 1.0, div_y),
                    Pos2::new(nx + nw - 1.0, div_y),
                    1.0 * scale,
                    palette.node_divider,
                );
            }

            let row_mid_y = if node.is_single_value {
                ny + nh * 0.5
            } else {
                ny + (idx as f32 + 0.5) * ROW_HEIGHT * scale
            };
            let baseline_y = row_mid_y + px_sz * 0.34;
            let mut cursor_x = nx + 10.0 * scale;
            let max_x = nx + nw - 8.0 * scale;

            let is_collapsed = row
                .collapse_path
                .as_ref()
                .map(|p| collapsed.contains(p))
                .unwrap_or(false);

            if row.collapse_path.is_some() {
                let bx = cursor_x;
                let by = row_mid_y - 7.0 * scale;
                let bs = 14.0 * scale;
                draw_stroke_rounded_rect(
                    &mut img,
                    bx,
                    by,
                    bs,
                    bs,
                    3.0 * scale,
                    1.0 * scale,
                    palette.node_divider,
                );
                let cx = bx + bs * 0.5;
                let cy = by + bs * 0.5;
                draw_line_aa(
                    &mut img,
                    Pos2::new(cx - 3.5 * scale, cy),
                    Pos2::new(cx + 3.5 * scale, cy),
                    1.3 * scale,
                    palette.interactive_normal,
                );
                if is_collapsed {
                    draw_line_aa(
                        &mut img,
                        Pos2::new(cx, cy - 3.5 * scale),
                        Pos2::new(cx, cy + 3.5 * scale),
                        1.3 * scale,
                        palette.interactive_normal,
                    );
                }
                cursor_x += 20.0 * scale;
            }

            if let Some(k) = &row.key {
                let k_txt = format!("{k}: ");
                cursor_x = draw_text_line(
                    &mut img,
                    &font,
                    &k_txt,
                    cursor_x,
                    baseline_y,
                    px_sz,
                    palette.node_key,
                    max_x,
                );
            }

            if let Some(swatch) = row.color_swatch {
                let sw = 12.0 * scale;
                draw_filled_rounded_rect(
                    &mut img,
                    cursor_x,
                    row_mid_y - sw * 0.5,
                    sw,
                    sw,
                    3.0 * scale,
                    swatch,
                );
                cursor_x += 17.0 * scale;
            }

            let val_text = if is_collapsed {
                match row.kind {
                    RowKind::Object { count } => format!("... {count} keys"),
                    RowKind::Array { count } => format!("... {count} items"),
                    _ => truncate_display(&row.display_value, 80),
                }
            } else {
                truncate_display(&row.display_value, 80)
            };

            draw_text_line(
                &mut img,
                &font,
                &val_text,
                cursor_x,
                baseline_y,
                px_sz,
                row_value_color(row.kind, palette),
                max_x,
            );
        }
    }

    Ok(img)
}

pub fn encode_export_bytes(
    config: &ExportConfig,
    graph: &GraphData,
    layout: &LayoutResult,
    collapsed: &HashSet<Vec<PathSegment>>,
    palette: &ThemePalette,
    viewport_world: Option<Rect>,
) -> Result<(Vec<u8>, &'static str), String> {
    let bg = parse_bg_color(&config.bg_hex);
    match config.format {
        ExportFormat::Svg => {
            let svg = render_graph_svg(
                graph,
                layout,
                collapsed,
                palette,
                bg,
                viewport_world,
                config.scope,
            );
            Ok((svg.into_bytes(), "image/svg+xml"))
        }
        ExportFormat::Png => {
            let rgba = render_graph_rgba(
                graph,
                layout,
                collapsed,
                palette,
                bg,
                config.scale,
                viewport_world,
                config.scope,
            )?;
            let mut buf = Vec::new();
            let mut cursor = std::io::Cursor::new(&mut buf);
            image::DynamicImage::ImageRgba8(rgba)
                .write_to(&mut cursor, ImageFormat::Png)
                .map_err(|e| format!("Failed to encode PNG: {e}"))?;
            Ok((buf, "image/png"))
        }
        ExportFormat::Jpeg => {
            let bg_for_jpeg = bg.unwrap_or(palette.grid_bg);
            let rgba = render_graph_rgba(
                graph,
                layout,
                collapsed,
                palette,
                Some(bg_for_jpeg),
                config.scale,
                viewport_world,
                config.scope,
            )?;
            let mut buf = Vec::new();
            let mut cursor = std::io::Cursor::new(&mut buf);
            let rgb = image::DynamicImage::ImageRgba8(rgba).into_rgb8();
            image::DynamicImage::ImageRgb8(rgb)
                .write_to(&mut cursor, ImageFormat::Jpeg)
                .map_err(|e| format!("Failed to encode JPEG: {e}"))?;
            Ok((buf, "image/jpeg"))
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_export_image(
    path: &Path,
    config: &ExportConfig,
    graph: &GraphData,
    layout: &LayoutResult,
    collapsed: &HashSet<Vec<PathSegment>>,
    palette: &ThemePalette,
    viewport_world: Option<Rect>,
) -> Result<(), String> {
    let (bytes, _) =
        encode_export_bytes(config, graph, layout, collapsed, palette, viewport_world)?;
    std::fs::write(path, bytes).map_err(|e| format!("Failed to write export: {e}"))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn copy_graph_to_clipboard(
    config: &ExportConfig,
    graph: &GraphData,
    layout: &LayoutResult,
    collapsed: &HashSet<Vec<PathSegment>>,
    palette: &ThemePalette,
    viewport_world: Option<Rect>,
) -> Result<(), String> {
    let bg = parse_bg_color(&config.bg_hex);
    let rgba = render_graph_rgba(
        graph,
        layout,
        collapsed,
        palette,
        bg,
        config.scale,
        viewport_world,
        config.scope,
    )?;
    let w = rgba.width() as usize;
    let h = rgba.height() as usize;
    let bytes = rgba.into_raw();
    let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("Clipboard error: {e}"))?;
    clipboard
        .set_image(arboard::ImageData {
            width: w,
            height: h,
            bytes: std::borrow::Cow::Owned(bytes),
        })
        .map_err(|e| format!("Failed to copy image: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::default_sample_json;
    use crate::graph::{layout::compute_layout, parser::parse_graph, LayoutDirection};
    use serde_json::Value;

    #[test]
    fn renders_self_contained_svg_and_png_buffer() {
        let val: Value = serde_json::from_str(&default_sample_json()).unwrap();
        let graph = parse_graph(&val);
        let collapsed = HashSet::new();
        let layout = compute_layout(&graph, &collapsed, LayoutDirection::Right);
        let palette = ThemePalette::dark();

        let svg = render_graph_svg(
            &graph,
            &layout,
            &collapsed,
            &palette,
            Some(Color32::WHITE),
            None,
            ExportScope::FullGraph,
        );
        assert!(svg.contains("<svg") && svg.contains("Crimson Honeycrisp"));
        assert!(!svg.contains("foreignObject"));
        assert!(!svg.contains("externalResourcesRequired"));

        let rgba = render_graph_rgba(
            &graph,
            &layout,
            &collapsed,
            &palette,
            Some(Color32::WHITE),
            1.0,
            None,
            ExportScope::FullGraph,
        )
        .unwrap();
        assert!(rgba.width() >= 200 && rgba.height() >= 200);

        let cropped = render_graph_rgba(
            &graph,
            &layout,
            &collapsed,
            &palette,
            Some(Color32::WHITE),
            2.0,
            Some(Rect::from_min_size(Pos2::ZERO, egui::Vec2::new(400.0, 300.0))),
            ExportScope::CurrentViewport,
        )
        .unwrap();
        assert!(cropped.width() >= 400);
    }
}
