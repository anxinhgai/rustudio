//! iOS lifecycle bits the shared editor polls.

use std::sync::atomic::{AtomicBool, Ordering};

static LOW_MEMORY: AtomicBool = AtomicBool::new(false);

/// Called by the app's memory-warning observer.
pub fn note_low_memory() {
    LOW_MEMORY.store(true, Ordering::Relaxed);
}

pub fn low_memory() -> bool {
    LOW_MEMORY.load(Ordering::Relaxed)
}

pub fn take_low_memory() -> bool {
    LOW_MEMORY.swap(false, Ordering::Relaxed)
}

/// iOS has no Back button.
pub fn back_pressed(_ctx: &egui::Context, _raw: &mut egui::RawInput, _playing: bool) {}
