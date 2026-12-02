//! iPhone/iPad safe area — stubbed (returns 0 until UIKit bridge wired).

use egui::epaint::MarginF32;

#[derive(Default)]
pub struct Cutout {
    px: [i32; 4],
}

pub fn request() {}
const MIN_SIDE: f32 = 120.0;

impl Cutout {
    pub fn before_frame(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        // TODO: read UIView.safeAreaInsets via objc2 when on device.
        // For now keep zero; the Files app / keyboard path still works.
        let [left, top, right, bottom] = self.px;
        if left==0 && top==0 && right==0 && bottom==0 { return; }
        let ppp = _ctx.pixels_per_point().max(0.1);
        let m = MarginF32 { left: left as f32 / ppp, top: top as f32 / ppp, right: right as f32 / ppp, bottom: bottom as f32 / ppp };
        let mut sa = raw.safe_area_insets.unwrap_or_default();
        sa.0.left = sa.0.left.max(m.left);
        sa.0.top = sa.0.top.max(m.top);
        sa.0.right = sa.0.right.max(m.right);
        sa.0.bottom = sa.0.bottom.max(m.bottom);
        raw.safe_area_insets = Some(sa);
    }
    pub fn child(&self, ui: &mut egui::Ui) -> egui::Ui {
        let [left, top, right, bottom] = self.px;
        if left==0 && top==0 && right==0 && bottom==0 {
            return ui.new_child(egui::UiBuilder::new());
        }
        let ppp = ui.ctx().pixels_per_point().max(0.1);
        let full = ui.max_rect();
        let rect = egui::Rect::from_min_max(
            egui::pos2(full.min.x + left as f32 / ppp, full.min.y + top as f32 / ppp),
            egui::pos2(full.max.x - right as f32 / ppp, full.max.y - bottom as f32 / ppp),
        );
        if !rect.is_positive() || rect.width() < MIN_SIDE.min(full.width()) || rect.height() < MIN_SIDE.min(full.height()) {
            return ui.new_child(egui::UiBuilder::new());
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        child
    }
}
