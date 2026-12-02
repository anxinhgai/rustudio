//! iOS has no per-window refresh-rate vote. ProMotion is handled by UIKit/wgpu.

pub fn vote(_hz: f32) -> Option<bool> { None }
