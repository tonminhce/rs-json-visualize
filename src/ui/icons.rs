use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    BrandNodes,
    Moon,
    Sun,
    Undo,
    Redo,
    Fullscreen,
    PanelLeftClose,
    PanelRight,
    ChevronsRight,
    CheckCircle,
    Check,
    ErrorCircle,
    Sync,
    Play,
    Format,
    FocusRoot,
    FitView,
    FitSubtree,
    Minus,
    Plus,
    DownloadImage,
    Search,
    RotateLayout,
    CollapseAll,
    ExpandAll,
    Sliders,
    ChevronUp,
    ChevronDown,
    ChevronRight,
    CloseX,
    ShieldCheck,
    Copy,
    Pencil,
    Upload,
    Command,
    GraphView,
    TreeView,
    FileCode,
    Keyboard,
    ExternalLink,
}

/// Draws crisp optical vector icons aligned on a uniform stroke grid.
pub fn draw_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let w = (s * 0.095).clamp(1.25, 1.85);
    let stroke = Stroke::new(w, color);

    match icon {
        Icon::BrandNodes => {
            let p_left = Pos2::new(rect.min.x + s * 0.22, c.y);
            let p_top = Pos2::new(rect.max.x - s * 0.22, rect.min.y + s * 0.24);
            let p_bot = Pos2::new(rect.max.x - s * 0.22, rect.max.y - s * 0.24);
            painter.line_segment([p_left, p_top], stroke);
            painter.line_segment([p_left, p_bot], stroke);
            let r = (s * 0.165).max(2.1);
            painter.circle_filled(p_left, r, color);
            painter.circle_filled(p_top, r, color);
            painter.circle_filled(p_bot, r, color);
        }
        Icon::Moon => {
            let r = s * 0.36;
            let mut arc = Vec::new();
            for i in 0..=16 {
                let t = i as f32 / 16.0;
                let a = std::f32::consts::FRAC_PI_4 + t * (std::f32::consts::PI * 1.35);
                arc.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            let r_in = r * 0.72;
            let ic = c + Vec2::new(r * 0.45, -r * 0.25);
            for i in (0..=12).rev() {
                let t = i as f32 / 12.0;
                let a = std::f32::consts::FRAC_PI_2 + t * std::f32::consts::PI * 1.1;
                arc.push(Pos2::new(ic.x + r_in * a.cos(), ic.y + r_in * a.sin()));
            }
            if arc.len() >= 3 {
                painter.add(eframe::egui::Shape::closed_line(arc, stroke));
            }
        }
        Icon::Sun => {
            let r = s * 0.20;
            painter.circle_stroke(c, r, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(a.cos(), a.sin());
                painter.line_segment([c + dir * (s * 0.31), c + dir * (s * 0.43)], stroke);
            }
        }
        Icon::Undo => {
            let r = s * 0.30;
            let arc_c = Pos2::new(c.x + s * 0.05, c.y + s * 0.08);
            let pts: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let t = i as f32 / 10.0;
                    let a = -std::f32::consts::PI * 0.85 + t * (std::f32::consts::PI * 1.15);
                    arc_c + Vec2::new(a.cos(), a.sin()) * r
                })
                .collect();
            let tip = pts[0];
            painter.add(eframe::egui::Shape::line(pts, stroke));
            painter.line_segment([tip, tip + Vec2::new(s * 0.18, -s * 0.02)], stroke);
            painter.line_segment([tip, tip + Vec2::new(s * 0.02, -s * 0.18)], stroke);
        }
        Icon::Redo => {
            let r = s * 0.30;
            let arc_c = Pos2::new(c.x - s * 0.05, c.y + s * 0.08);
            let pts: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let t = i as f32 / 10.0;
                    let a = -std::f32::consts::PI * 0.15 - t * (std::f32::consts::PI * 1.15);
                    arc_c + Vec2::new(a.cos(), a.sin()) * r
                })
                .collect();
            let tip = pts[0];
            painter.add(eframe::egui::Shape::line(pts, stroke));
            painter.line_segment([tip, tip + Vec2::new(-s * 0.18, -s * 0.02)], stroke);
            painter.line_segment([tip, tip + Vec2::new(-s * 0.02, -s * 0.18)], stroke);
        }
        Icon::Fullscreen | Icon::FitView => {
            let pad = s * 0.16;
            let len = s * 0.24;
            let b = rect.shrink(pad);
            painter.line_segment([b.left_top(), b.left_top() + Vec2::new(len, 0.0)], stroke);
            painter.line_segment([b.left_top(), b.left_top() + Vec2::new(0.0, len)], stroke);
            painter.line_segment([b.right_top(), b.right_top() - Vec2::new(len, 0.0)], stroke);
            painter.line_segment([b.right_top(), b.right_top() + Vec2::new(0.0, len)], stroke);
            painter.line_segment(
                [b.left_bottom(), b.left_bottom() + Vec2::new(len, 0.0)],
                stroke,
            );
            painter.line_segment(
                [b.left_bottom(), b.left_bottom() - Vec2::new(0.0, len)],
                stroke,
            );
            painter.line_segment(
                [b.right_bottom(), b.right_bottom() - Vec2::new(len, 0.0)],
                stroke,
            );
            painter.line_segment(
                [b.right_bottom(), b.right_bottom() - Vec2::new(0.0, len)],
                stroke,
            );
        }
        Icon::FitSubtree => {
            let b = rect.shrink(s * 0.16);
            painter.rect_stroke(
                b,
                eframe::egui::CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            painter.rect_filled(
                b.shrink(s * 0.20),
                eframe::egui::CornerRadius::same(1),
                color,
            );
        }
        Icon::PanelLeftClose => {
            let b = rect.shrink(s * 0.14);
            painter.rect_stroke(
                b,
                eframe::egui::CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            let split_x = b.min.x + b.width() * 0.36;
            painter.line_segment(
                [Pos2::new(split_x, b.min.y), Pos2::new(split_x, b.max.y)],
                stroke,
            );
            let arrow_x = b.max.x - b.width() * 0.22;
            painter.line_segment(
                [
                    Pos2::new(arrow_x, c.y - s * 0.13),
                    Pos2::new(arrow_x - s * 0.13, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(arrow_x - s * 0.13, c.y),
                    Pos2::new(arrow_x, c.y + s * 0.13),
                ],
                stroke,
            );
        }
        Icon::PanelRight => {
            let b = rect.shrink(s * 0.14);
            painter.rect_stroke(
                b,
                eframe::egui::CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            let split_x = b.max.x - b.width() * 0.34;
            painter.line_segment(
                [Pos2::new(split_x, b.min.y), Pos2::new(split_x, b.max.y)],
                stroke,
            );
        }
        Icon::ChevronsRight => {
            let dx = s * 0.15;
            let dy = s * 0.20;
            for ox in [-s * 0.11, s * 0.12] {
                let p = Pos2::new(c.x + ox, c.y);
                painter.line_segment([p - Vec2::new(dx, dy), p], stroke);
                painter.line_segment([p, p + Vec2::new(-dx, dy)], stroke);
            }
        }
        Icon::CheckCircle => {
            painter.circle_stroke(c, s * 0.38, stroke);
            let p1 = c + Vec2::new(-s * 0.17, 0.0);
            let p2 = c + Vec2::new(-s * 0.04, s * 0.15);
            let p3 = c + Vec2::new(s * 0.20, -s * 0.14);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p3], stroke);
        }
        Icon::Check => {
            let p1 = c + Vec2::new(-s * 0.26, 0.0);
            let p2 = c + Vec2::new(-s * 0.06, s * 0.20);
            let p3 = c + Vec2::new(s * 0.28, -s * 0.18);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p3], stroke);
        }
        Icon::ErrorCircle => {
            painter.circle_stroke(c, s * 0.38, stroke);
            let d = s * 0.16;
            painter.line_segment([c - Vec2::splat(d), c + Vec2::splat(d)], stroke);
            painter.line_segment([c + Vec2::new(-d, d), c + Vec2::new(d, -d)], stroke);
        }
        Icon::Sync => {
            let r = s * 0.31;
            let pts1: Vec<Pos2> = (0..=8)
                .map(|i| {
                    let a = -0.3 - (i as f32 / 8.0) * 2.3;
                    c + Vec2::new(a.cos(), a.sin()) * r
                })
                .collect();
            painter.add(eframe::egui::Shape::line(pts1, stroke));
            let pts2: Vec<Pos2> = (0..=8)
                .map(|i| {
                    let a = std::f32::consts::PI - 0.3 - (i as f32 / 8.0) * 2.3;
                    c + Vec2::new(a.cos(), a.sin()) * r
                })
                .collect();
            painter.add(eframe::egui::Shape::line(pts2, stroke));
        }
        Icon::Play => {
            let d = s * 0.27;
            painter.add(eframe::egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - d * 0.7, c.y - d),
                    Pos2::new(c.x + d, c.y),
                    Pos2::new(c.x - d * 0.7, c.y + d),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Format => {
            let left = rect.min.x + s * 0.16;
            let right = rect.max.x - s * 0.16;
            let mid_x = (left + right) * 0.5;
            painter.line_segment(
                [
                    Pos2::new(left, c.y - s * 0.24),
                    Pos2::new(right, c.y - s * 0.24),
                ],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(left + s * 0.12, c.y), Pos2::new(right, c.y)],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(left, c.y + s * 0.24),
                    Pos2::new(mid_x + s * 0.12, c.y + s * 0.24),
                ],
                stroke,
            );
        }
        Icon::FocusRoot => {
            let r = s * 0.25;
            painter.circle_stroke(c, r, stroke);
            painter.circle_filled(c, s * 0.08, color);
            for dir in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                painter.line_segment([c + dir * (s * 0.28), c + dir * (s * 0.42)], stroke);
            }
        }
        Icon::Minus => {
            let d = s * 0.28;
            painter.line_segment([Pos2::new(c.x - d, c.y), Pos2::new(c.x + d, c.y)], stroke);
        }
        Icon::Plus => {
            let d = s * 0.28;
            painter.line_segment([Pos2::new(c.x - d, c.y), Pos2::new(c.x + d, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - d), Pos2::new(c.x, c.y + d)], stroke);
        }
        Icon::DownloadImage => {
            let b = rect.shrink(s * 0.16);
            painter.line_segment([b.left_bottom(), b.right_bottom()], stroke);
            painter.line_segment(
                [b.left_bottom(), b.left_bottom() - Vec2::new(0.0, s * 0.18)],
                stroke,
            );
            painter.line_segment(
                [
                    b.right_bottom(),
                    b.right_bottom() - Vec2::new(0.0, s * 0.18),
                ],
                stroke,
            );
            let top = Pos2::new(c.x, b.min.y);
            let bot = Pos2::new(c.x, b.max.y - s * 0.14);
            painter.line_segment([top, bot], stroke);
            painter.line_segment([bot, bot + Vec2::new(-s * 0.16, -s * 0.16)], stroke);
            painter.line_segment([bot, bot + Vec2::new(s * 0.16, -s * 0.16)], stroke);
        }
        Icon::Search => {
            let gc = c - Vec2::splat(s * 0.06);
            let r = s * 0.25;
            painter.circle_stroke(gc, r, stroke);
            let dir = Vec2::splat(std::f32::consts::FRAC_1_SQRT_2);
            painter.line_segment([gc + dir * r, gc + dir * (r + s * 0.24)], stroke);
        }
        Icon::RotateLayout => {
            let r = s * 0.31;
            let pts: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let a = -0.6 + (i as f32 / 14.0) * 4.7;
                    c + Vec2::new(a.cos(), a.sin()) * r
                })
                .collect();
            if let Some(&tip) = pts.last() {
                painter.add(eframe::egui::Shape::line(pts, stroke));
                painter.line_segment([tip, tip + Vec2::new(-s * 0.16, -s * 0.08)], stroke);
                painter.line_segment([tip, tip + Vec2::new(s * 0.08, -s * 0.18)], stroke);
            }
        }
        Icon::CollapseAll => {
            let front = Rect::from_min_size(
                rect.min + Vec2::new(s * 0.14, s * 0.22),
                Vec2::splat(s * 0.54),
            );
            painter.rect_stroke(
                front,
                eframe::egui::CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    Pos2::new(front.min.x + s * 0.12, rect.min.y + s * 0.12),
                    Pos2::new(rect.max.x - s * 0.14, rect.min.y + s * 0.12),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.max.x - s * 0.14, rect.min.y + s * 0.12),
                    Pos2::new(rect.max.x - s * 0.14, front.max.y - s * 0.12),
                ],
                stroke,
            );
            let fc = front.center();
            painter.line_segment(
                [fc - Vec2::new(s * 0.14, 0.0), fc + Vec2::new(s * 0.14, 0.0)],
                stroke,
            );
        }
        Icon::ExpandAll => {
            let front = Rect::from_min_size(
                rect.min + Vec2::new(s * 0.14, s * 0.22),
                Vec2::splat(s * 0.54),
            );
            painter.rect_stroke(
                front,
                eframe::egui::CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    Pos2::new(front.min.x + s * 0.12, rect.min.y + s * 0.12),
                    Pos2::new(rect.max.x - s * 0.14, rect.min.y + s * 0.12),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.max.x - s * 0.14, rect.min.y + s * 0.12),
                    Pos2::new(rect.max.x - s * 0.14, front.max.y - s * 0.12),
                ],
                stroke,
            );
            let fc = front.center();
            painter.line_segment(
                [fc - Vec2::new(s * 0.14, 0.0), fc + Vec2::new(s * 0.14, 0.0)],
                stroke,
            );
            painter.line_segment(
                [fc - Vec2::new(0.0, s * 0.14), fc + Vec2::new(0.0, s * 0.14)],
                stroke,
            );
        }
        Icon::Sliders => {
            let left = rect.min.x + s * 0.14;
            let right = rect.max.x - s * 0.14;
            let rows = [
                (c.y - s * 0.24, left + (right - left) * 0.30),
                (c.y, left + (right - left) * 0.70),
                (c.y + s * 0.24, left + (right - left) * 0.45),
            ];
            for (y, kx) in rows {
                painter.line_segment([Pos2::new(left, y), Pos2::new(right, y)], stroke);
                painter.circle_filled(Pos2::new(kx, y), s * 0.10, color);
            }
        }
        Icon::ChevronUp => {
            let dx = s * 0.21;
            let dy = s * 0.11;
            painter.line_segment([c + Vec2::new(-dx, dy), c - Vec2::new(0.0, dy)], stroke);
            painter.line_segment([c - Vec2::new(0.0, dy), c + Vec2::new(dx, dy)], stroke);
        }
        Icon::ChevronDown => {
            let dx = s * 0.21;
            let dy = s * 0.11;
            painter.line_segment([c - Vec2::new(dx, dy), c + Vec2::new(0.0, dy)], stroke);
            painter.line_segment([c + Vec2::new(0.0, dy), c + Vec2::new(dx, -dy)], stroke);
        }
        Icon::ChevronRight => {
            let dx = s * 0.11;
            let dy = s * 0.21;
            painter.line_segment([c - Vec2::new(dx, dy), c + Vec2::new(dx, 0.0)], stroke);
            painter.line_segment([c + Vec2::new(dx, 0.0), c + Vec2::new(-dx, dy)], stroke);
        }
        Icon::CloseX => {
            let d = s * 0.22;
            painter.line_segment([c - Vec2::splat(d), c + Vec2::splat(d)], stroke);
            painter.line_segment([c + Vec2::new(-d, d), c + Vec2::new(d, -d)], stroke);
        }
        Icon::ShieldCheck => {
            let b = rect.shrink(s * 0.14);
            let pts = vec![
                Pos2::new(c.x, b.min.y),
                Pos2::new(b.max.x, b.min.y + b.height() * 0.22),
                Pos2::new(b.max.x - b.width() * 0.08, b.min.y + b.height() * 0.65),
                Pos2::new(c.x, b.max.y),
                Pos2::new(b.min.x + b.width() * 0.08, b.min.y + b.height() * 0.65),
                Pos2::new(b.min.x, b.min.y + b.height() * 0.22),
            ];
            painter.add(eframe::egui::Shape::closed_line(pts, stroke));
            let p1 = c + Vec2::new(-s * 0.15, s * 0.02);
            let p2 = c + Vec2::new(-s * 0.03, s * 0.14);
            let p3 = c + Vec2::new(s * 0.17, -s * 0.12);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p3], stroke);
        }
        Icon::Copy => {
            let b1 = Rect::from_min_size(rect.min + Vec2::splat(s * 0.16), Vec2::splat(s * 0.48));
            let b2 = b1.translate(Vec2::splat(s * 0.18));
            painter.rect_stroke(
                b1,
                eframe::egui::CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                b2,
                eframe::egui::CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
        }
        Icon::Pencil => {
            let p1 = Pos2::new(rect.min.x + s * 0.22, rect.max.y - s * 0.22);
            let p2 = Pos2::new(rect.max.x - s * 0.22, rect.min.y + s * 0.22);
            painter.line_segment([p1, p2], Stroke::new(w * 1.35, color));
        }
        Icon::Upload => {
            let b = rect.shrink(s * 0.16);
            painter.line_segment([b.left_bottom(), b.right_bottom()], stroke);
            let bot = Pos2::new(c.x, b.max.y - s * 0.14);
            let top = Pos2::new(c.x, b.min.y);
            painter.line_segment([bot, top], stroke);
            painter.line_segment([top, top + Vec2::new(-s * 0.16, s * 0.16)], stroke);
            painter.line_segment([top, top + Vec2::new(s * 0.16, s * 0.16)], stroke);
        }
        Icon::Command => {
            let loop_r = s * 0.11;
            let o = s * 0.18;
            let b = Rect::from_center_size(c, Vec2::splat(o * 2.0));
            painter.rect_stroke(
                b,
                eframe::egui::CornerRadius::ZERO,
                stroke,
                StrokeKind::Inside,
            );
            for corner in [
                b.left_top(),
                b.right_top(),
                b.left_bottom(),
                b.right_bottom(),
            ] {
                let sign = Pos2::new(
                    if corner.x < c.x { -1.0 } else { 1.0 },
                    if corner.y < c.y { -1.0 } else { 1.0 },
                );
                painter.circle_stroke(
                    Pos2::new(corner.x + sign.x * loop_r, corner.y + sign.y * loop_r),
                    loop_r,
                    stroke,
                );
            }
        }
        Icon::GraphView => {
            let n1 = Pos2::new(rect.min.x + s * 0.22, c.y);
            let n2 = Pos2::new(rect.max.x - s * 0.22, rect.min.y + s * 0.28);
            let n3 = Pos2::new(rect.max.x - s * 0.22, rect.max.y - s * 0.28);
            painter.line_segment([n1, n2], stroke);
            painter.line_segment([n1, n3], stroke);
            let box_sz = Vec2::splat(s * 0.24);
            painter.rect_stroke(
                Rect::from_center_size(n1, box_sz),
                eframe::egui::CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_center_size(n2, box_sz),
                eframe::egui::CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_center_size(n3, box_sz),
                eframe::egui::CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
        }
        Icon::TreeView => {
            let left = rect.min.x + s * 0.20;
            let right = rect.max.x - s * 0.16;
            painter.line_segment(
                [
                    Pos2::new(left, rect.min.y + s * 0.24),
                    Pos2::new(right, rect.min.y + s * 0.24),
                ],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(left + s * 0.16, c.y), Pos2::new(right, c.y)],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(left + s * 0.16, rect.max.y - s * 0.24),
                    Pos2::new(right, rect.max.y - s * 0.24),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(left + s * 0.04, rect.min.y + s * 0.24),
                    Pos2::new(left + s * 0.04, rect.max.y - s * 0.24),
                ],
                stroke,
            );
        }
        Icon::FileCode => {
            let b = rect.shrink(s * 0.16);
            painter.rect_stroke(
                b,
                eframe::egui::CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            let l1 = Pos2::new(b.min.x + s * 0.14, c.y - s * 0.10);
            let l2 = Pos2::new(b.max.x - s * 0.14, c.y - s * 0.10);
            let l3 = Pos2::new(b.min.x + s * 0.14, c.y + s * 0.12);
            let l4 = Pos2::new(c.x + s * 0.10, c.y + s * 0.12);
            painter.line_segment([l1, l2], stroke);
            painter.line_segment([l3, l4], stroke);
        }
        Icon::Keyboard => {
            let b = Rect::from_center_size(c, Vec2::new(s * 0.78, s * 0.54));
            painter.rect_stroke(
                b,
                eframe::egui::CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.18, c.y + s * 0.12),
                    Pos2::new(c.x + s * 0.18, c.y + s * 0.12),
                ],
                stroke,
            );
            for dx in [-s * 0.20, 0.0, s * 0.20] {
                painter.circle_filled(Pos2::new(c.x + dx, c.y - s * 0.06), s * 0.04, color);
            }
        }
        Icon::ExternalLink => {
            let b = rect.shrink(s * 0.16);
            painter.line_segment([b.left_top(), Pos2::new(c.x - s * 0.04, b.min.y)], stroke);
            painter.line_segment([b.left_top(), b.left_bottom()], stroke);
            painter.line_segment([b.left_bottom(), b.right_bottom()], stroke);
            painter.line_segment(
                [b.right_bottom(), Pos2::new(b.max.x, c.y + s * 0.04)],
                stroke,
            );
            let tip = b.right_top();
            painter.line_segment([c + Vec2::new(-s * 0.08, s * 0.08), tip], stroke);
            painter.line_segment([tip - Vec2::new(s * 0.22, 0.0), tip], stroke);
            painter.line_segment([tip + Vec2::new(0.0, s * 0.22), tip], stroke);
        }
    }
}
