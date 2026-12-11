use crate::theme::Tokens;
use eframe::egui::{self, Color32};
use web_time::Instant;

#[inline]
pub fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

/// Restrained ease-out cubic: quick initiation, decisive settle.
#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    1.0 - (1.0 - t).powi(3)
}

/// Crisp ease-out quintic for structural transitions.
#[inline]
pub fn ease_out_quint(t: f32) -> f32 {
    let t = clamp01(t);
    1.0 - (1.0 - t).powi(5)
}

/// Smooth approximation of `cubic-bezier(0.16, 1, 0.3, 1)` used across Linear/LoopForge UI.
#[inline]
pub fn ease_out_expo_approx(t: f32) -> f32 {
    let t = clamp01(t);
    if t >= 1.0 {
        1.0
    } else {
        1.0 - 2.0_f32.powf(-10.0 * t)
    }
}

#[inline]
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
    }
}

/// Sub-window normalized progress helper across `[start, end]`.
#[inline]
pub fn segment(t: f32, start: f32, end: f32) -> f32 {
    if end <= start {
        return if t >= end { 1.0 } else { 0.0 };
    }
    clamp01((t - start) / (end - start))
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = clamp01(t);
    Color32::from_rgba_unmultiplied(
        lerp(a.r() as f32, b.r() as f32, t).round() as u8,
        lerp(a.g() as f32, b.g() as f32, t).round() as u8,
        lerp(a.b() as f32, b.b() as f32, t).round() as u8,
        lerp(a.a() as f32, b.a() as f32, t).round() as u8,
    )
}

/// Normalized boolean transition using egui's built-in animation timeline (auto-stops repaints once settled).
#[inline]
pub fn animate_t(
    ctx: &egui::Context,
    id: egui::Id,
    target: bool,
    duration_s: f32,
    reduced_motion: bool,
) -> f32 {
    if reduced_motion || duration_s <= 0.0 {
        if target {
            1.0
        } else {
            0.0
        }
    } else {
        ctx.animate_bool_with_time(id, target, duration_s)
    }
}

/// Normalized scalar value transition using egui's timeline cache.
#[inline]
pub fn animate_value(
    ctx: &egui::Context,
    id: egui::Id,
    target: f32,
    duration_s: f32,
    reduced_motion: bool,
) -> f32 {
    if reduced_motion || duration_s <= 0.0 {
        target
    } else {
        ctx.animate_value_with_time(id, target, duration_s)
    }
}

/// Frame-rate-independent exponential damping step factor for camera pan/zoom.
#[inline]
pub fn camera_step_factor(dt_secs: f32, reduced_motion: bool) -> f32 {
    if reduced_motion {
        1.0
    } else {
        let clamped_dt = dt_secs.clamp(0.001, 0.05);
        1.0 - (-clamped_dt * 15.0).exp()
    }
}

/// State controller for the LoopForge-inspired structural brand intro choreography.
#[derive(Clone, Debug, Default)]
pub struct IntroAnimation {
    pub active: bool,
    pub started_at: Option<Instant>,
    pub completed: bool,
}

impl IntroAnimation {
    pub fn trigger(&mut self) {
        self.active = true;
        self.started_at = Some(Instant::now());
        self.completed = false;
    }

    pub fn dismiss(&mut self) {
        self.active = false;
        self.completed = true;
        self.started_at = None;
    }

    /// Returns normalized timeline progress `0.0..=1.0`, requesting repaint ONLY until settled.
    pub fn progress(&mut self, ctx: &egui::Context, reduced_motion: bool) -> f32 {
        if !self.active {
            return 1.0;
        }
        if reduced_motion {
            self.completed = true;
            return 1.0;
        }
        let start = *self.started_at.get_or_insert_with(Instant::now);
        let elapsed = start.elapsed().as_secs_f32();
        let t = (elapsed / Tokens::DUR_INTRO).clamp(0.0, 1.0);
        if t < 1.0 {
            ctx.request_repaint();
        } else {
            self.completed = true;
        }
        t
    }
}
