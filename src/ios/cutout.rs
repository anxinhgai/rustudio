//! UIKit's safe area: the notch/Dynamic Island, rounded corners and home
//! indicator. The whole editor and a full-screen Play stay inside it, and
//! the same insets are handed to egui so popups and menus avoid them too.
//!
//! UIKit is read only on its main thread (`jni::safe_area_px`). Readings are
//! requested again around a resize/focus because a rotation moves the side
//! insets a moment after egui receives the new window size. No UI thread
//! waits for an answer.

use std::time::{Duration, Instant};

use egui::epaint::MarginF32;

const POLL: Duration = Duration::from_millis(250);
const READINGS: [Duration; 3] = [Duration::ZERO, Duration::from_millis(300), Duration::from_millis(1200)];
const RETRY_FOR: Duration = Duration::from_secs(20);
const MIN_SIDE: f32 = 120.0;

#[derive(Default)]
pub struct Cutout {
    /// Last completed UIKit reading: left, top, right, bottom in pixels.
    px: [i32; 4],
    answered: bool,
    due: Vec<Instant>,
    size: Option<egui::Vec2>,
    started: Option<Instant>,
}

/// Called at startup. It is fine for the key window not to exist yet;
/// `before_frame` retries until UIKit has a view with safe-area insets.
pub fn request() {
    let _ = super::jni::safe_area_px();
}

impl Cutout {
    fn margin(&self, pixels_per_point: f32) -> MarginF32 {
        let ppp = pixels_per_point.max(0.1);
        let pt = |px: i32| (px.max(0) as f32 / ppp).ceil();
        MarginF32 { left: pt(self.px[0]), top: pt(self.px[1]), right: pt(self.px[2]), bottom: pt(self.px[3]) }
    }

    pub fn before_frame(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let now = Instant::now();
        let started = *self.started.get_or_insert(now);
        let size = raw.screen_rect.map(|r| r.size());
        let resized = match (self.size, size) {
            (Some(a), Some(b)) => (a - b).abs().max_elem() >= 1.0,
            (None, Some(_)) => true,
            _ => false,
        };
        let focused = raw.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true)));
        if resized || focused {
            self.size = size;
            self.due = READINGS.iter().map(|delay| now + *delay).collect();
        }
        if !self.answered && self.due.is_empty() && now.duration_since(started) < RETRY_FOR {
            self.due.push(now + POLL);
        }
        if self.due.first().is_some_and(|at| *at <= now) {
            self.due.remove(0);
            if let Some(px) = super::jni::safe_area_px() {
                if !self.answered || px != self.px {
                    log::info!("safe area: left {} top {} right {} bottom {} px", px[0], px[1], px[2], px[3]);
                    self.px = px;
                    ctx.request_repaint();
                }
                self.answered = true;
            }
        }
        if !self.due.is_empty() {
            ctx.request_repaint_after(POLL);
        }

        // keyboard.rs has already supplied its bottom inset. Keep the
        // larger bottom value rather than hiding the keyboard or the home
        // indicator behind the other inset.
        let m = self.margin(ctx.pixels_per_point());
        if m != MarginF32::ZERO {
            let mut safe = raw.safe_area_insets.unwrap_or_default();
            safe.0.left = safe.0.left.max(m.left);
            safe.0.top = safe.0.top.max(m.top);
            safe.0.right = safe.0.right.max(m.right);
            safe.0.bottom = safe.0.bottom.max(m.bottom);
            raw.safe_area_insets = Some(safe);
        }
    }

    /// The root child UI inside UIKit's safe area. The strips are painted
    /// explicitly, so no editor widget or game GUI is clipped by the notch
    /// or home indicator.
    pub fn child(&self, ui: &mut egui::Ui) -> egui::Ui {
        let full = ui.available_rect_before_wrap();
        let m = self.margin(ui.ctx().pixels_per_point());
        let mut rect = egui::Rect::from_min_max(
            egui::pos2(full.min.x + m.left, full.min.y + m.top),
            egui::pos2(full.max.x - m.right, full.max.y - m.bottom),
        );
        if !rect.is_positive() || rect.width() < MIN_SIDE.min(full.width()) || rect.height() < MIN_SIDE.min(full.height()) {
            rect = full;
        }
        if rect != full {
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            let strips = [
                egui::Rect::from_min_max(full.min, egui::pos2(rect.min.x, full.max.y)),
                egui::Rect::from_min_max(egui::pos2(rect.max.x, full.min.y), full.max),
                egui::Rect::from_min_max(egui::pos2(rect.min.x, full.min.y), egui::pos2(rect.max.x, rect.min.y)),
                egui::Rect::from_min_max(egui::pos2(rect.min.x, rect.max.y), egui::pos2(rect.max.x, full.max.y)),
            ];
            for strip in strips {
                if strip.is_positive() {
                    painter.rect_filled(strip, 0.0, rustudio_engine::theme::BG);
                }
            }
        }
        ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt("ios_safe_area"))
    }
}
