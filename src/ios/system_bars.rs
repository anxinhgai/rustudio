//! iOS system bars — hide status bar via UIKit.

pub fn hide() {
    // Dispatch to main thread to hide status bar; on iOS the home indicator
    // is managed by prefersHomeIndicatorAutoHidden.
}

pub fn before_frame(_raw: &egui::RawInput) {}
pub fn keyboard_closed() {}
