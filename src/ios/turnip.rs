//! Turnip driver — not on iOS. Stub matching Android's public API.

use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mesa { Turnip, PanVk }

impl Mesa {
    pub fn name(self) -> &'static str {
        match self { Mesa::Turnip => "Turnip", Mesa::PanVk => "PanVK" }
    }
    pub fn gpus(self) -> &'static str {
        match self { Mesa::Turnip => "Adreno", Mesa::PanVk => "Mali" }
    }
}

pub struct Status {
    pub active: bool,
    pub available: bool,
    pub mesa: Option<Mesa>,
    pub note: String,
    pub device: String,
    pub driver: String,
}

pub fn status() -> Status {
    Status { active: false, available: false, mesa: None, note: "Metal (iOS) — no Turnip".into(), device: String::new(), driver: String::new() }
}

pub fn renderer() -> String { "Metal".into() }
pub fn wanted() -> bool { false }
pub fn set_wanted(_on: bool) {}
pub fn failed_last_time() -> bool { false }
pub fn retry() {}
pub fn mark_healthy() {}
pub fn activate() {}

pub const TU_DEBUG_BASE: &str = "";
pub struct Switch { pub flag: &'static str, pub name: &'static str, pub hint: &'static str, pub live: bool }
pub const SWITCHES: &[Switch] = &[];
pub const DEFAULT_SWITCHES: &[&str] = &[];
pub fn default_switches() -> Vec<&'static str> { Vec::new() }
pub fn adreno_model() -> u32 { 0 }
pub fn debug_file() -> PathBuf { super::data_dir().join("turnip_debug") }
pub fn debug_flags() -> Vec<String> { Vec::new() }
pub fn debug_flags_default() -> bool { true }
pub fn set_debug_flag(_flag: &str, _on: bool) {}
pub fn reset_debug_flags() {}

pub fn wgpu_setup(_template: &egui_wgpu::WgpuSetupCreateNew) -> Option<egui_wgpu::WgpuSetupExisting> { None }
