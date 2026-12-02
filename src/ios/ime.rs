//! Text input on iOS.
//!
//! winit's `WinitView` implements `UIKeyInput`, so UIKit delivers committed
//! text and backspaces to egui as ordinary text/key events. There is no
//! separate input-connection bridge to install: these entry points exist
//! for parity with the Android module and deliberately do nothing.

pub fn available() -> bool {
    true
}

pub fn install() {}

pub fn show() -> bool {
    true
}

pub fn hide() -> bool {
    true
}

pub fn field_text(_id: egui::Id, _text: &str) {}

pub fn code_field(_id: egui::Id) {}

pub fn before_frame(_ctx: &egui::Context, _raw: &mut egui::RawInput) {}

pub fn end_frame(_ctx: &egui::Context, _textbox: bool) {}
