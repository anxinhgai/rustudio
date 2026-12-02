//! The iOS app around the rustudio library.
//!
//! The desktop editor, engine, renderer and Luau runtime are shared. What
//! only iOS has lives here: the app-container folders, the touch/keyboard
//! chrome, the Files-app document folder, clipboard, motion sensors and
//! the platform services Roblox games expect. The entry point is
//! `crates/rustudio-ios`, which calls [`init`] and then the same
//! `rustudio::run()` as the desktop.

pub mod clipboard;
pub mod cutout;
pub mod frame_rate;
pub mod ime;
pub mod jni;
pub mod keyboard;
pub mod lifecycle;
pub mod logs;
pub mod memory;
pub mod perf_hint;
pub mod sensors;
pub mod shader_cache;
pub mod storage;
pub mod system_bars;
pub mod text_bar;
pub mod text_menu;
pub mod turnip;

use std::path::{Path, PathBuf};

pub use rustudio_core::ios_dirs::{
    cache_dir, config_dir, data_dir, files_dir, pictures_dir, resource_dir, state_dir,
};

/// Called by the iOS executable before `rustudio::run()`. Sets the
/// environment the desktop code and the `dirs` crate read, installs the
/// platform services and starts the Studio-content download.
pub fn init() {
    let home = rustudio_core::ios_dirs::home_dir();
    let set = |k: &str, v: &Path| {
        // SAFETY: called once at process start, before any Rust thread.
        unsafe { std::env::set_var(k, v) };
    };
    set("HOME", &home);
    set("XDG_CONFIG_HOME", &config_dir());
    set("XDG_STATE_HOME", &state_dir());
    set("XDG_CACHE_HOME", &cache_dir());
    set("XDG_DATA_HOME", &data_dir());
    set("TMPDIR", &cache_dir().join("tmp"));
    let _ = std::fs::create_dir_all(cache_dir().join("tmp"));
    if std::env::var_os("RUSTUDIO_PHYSICS_THREADS").is_none() {
        // SAFETY: as above, before any other thread.
        unsafe { std::env::set_var("RUSTUDIO_PHYSICS_THREADS", "2") };
    }
    if std::env::var_os("RUSTUDIO_NO_UPDATE_CHECK").is_none() {
        // The IPA is updated by reinstalling it, not by the desktop updater.
        // SAFETY: as above.
        unsafe { std::env::set_var("RUSTUDIO_NO_UPDATE_CHECK", "1") };
    }
    rustudio_engine::device_sensors::install(sensors::source());
    system_bars::hide();
    log::info!(
        "rustudio {} starting (iOS {} build, {} {})",
        env!("CARGO_PKG_VERSION"),
        if cfg!(debug_assertions) { "debug" } else { "release" },
        std::env::consts::ARCH,
        std::env::consts::OS,
    );
    log::info!(
        "files {} / data {} / cache {}",
        files_dir().display(),
        data_dir().display(),
        cache_dir().display()
    );
    rustudio_core::studio_content::spawn_background_install_if_missing();
}

/// GPU errors go to the log instead of ending the process (as on Android).
pub fn install_gpu_error_handler(device: &egui_wgpu::wgpu::Device) {
    device.on_uncaptured_error(std::sync::Arc::new(|e: egui_wgpu::wgpu::Error| {
        log::error!("rustudio: wgpu error (the frame goes on): {e}");
        rustudio_core::crash::note(format!("wgpu error: {e}"));
    }));
    device.set_device_lost_callback(|reason, message| {
        let line = format!("rustudio: the GPU device is lost ({reason:?}: {message})");
        log::error!("{line}");
        rustudio_core::crash::note(line.clone());
        rustudio_render::gpu_health::mark_lost(line);
    });
}

/// Once a frame: if the GPU device was lost, save the open place to the
/// recovery folder and stop drawing. iOS has no activity to relaunch, so
/// the editor asks the user to reopen it.
pub fn gpu_watch(ed: &mut crate::app::Editor) -> bool {
    use std::sync::atomic::{AtomicBool, Ordering};
    static HANDLED: AtomicBool = AtomicBool::new(false);
    if rustudio_render::gpu_health::lost().is_none() || HANDLED.swap(true, Ordering::SeqCst) {
        return HANDLED.load(Ordering::Relaxed);
    }
    let open = !(ed.start.visible && ed.game.doc.id == ed.start.doc_id);
    let doc = ed.game.play_saved_doc().unwrap_or(&ed.game.doc);
    if open {
        let dir = data_dir().join("recovery");
        let _ = std::fs::create_dir_all(&dir);
        let mut name: String = doc
            .title
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .take(60)
            .collect();
        if name.is_empty() {
            name = "place".into();
        }
        let path = dir.join(format!("{name}-{}.rbxl", chrono::Local::now().format("%Y%m%d-%H%M%S")));
        match doc.encode_all(false).and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string())) {
            Ok(()) => log::error!("the GPU was lost; the open place was saved to {}", path.display()),
            Err(e) => log::error!("the GPU was lost; the open place could not be saved: {e}"),
        }
    }
    true
}

/// Touch-first settings for the egui chrome: bigger hit targets, a wider
/// click slop, and the device defaults for UI zoom and render scale.
pub mod touch {
    pub const FIT_POINTS: f32 = 1100.0;
    pub const ZOOM_RANGE: std::ops::RangeInclusive<f32> = 0.8..=1.6;

    pub fn setup(app: &mut crate::app::RustudioApp, ctx: &egui::Context) {
        let saved = crate::layout_store::load();
        app.ed.auto_zoom = saved.as_ref().and_then(|l| l.zoom).is_none();
        ctx.options_mut(|o| {
            o.input_options.max_click_dist = 12.0;
            o.input_options.max_double_click_delay = 0.35;
            o.input_options.line_scroll_speed = 60.0;
        });
        ctx.all_styles_mut(|s| {
            s.spacing.interact_size = egui::vec2(44.0, 30.0);
            s.spacing.button_padding = egui::vec2(8.0, 6.0);
            s.spacing.item_spacing = egui::vec2(8.0, 6.0);
            s.spacing.scroll = egui::style::ScrollStyle::solid();
            s.interaction.interact_radius = 8.0;
            s.interaction.resize_grab_radius_side = 10.0;
            s.interaction.resize_grab_radius_corner = 14.0;
            s.interaction.tooltip_delay = 0.6;
        });
    }

    pub fn auto_zoom(ed: &mut crate::app::Editor, ctx: &egui::Context) {
        if !ed.auto_zoom {
            return;
        }
        let rect = ctx.content_rect();
        if !rect.is_positive() {
            return;
        }
        let native = ctx.native_pixels_per_point().unwrap_or(1.0).max(0.5);
        let longer_px = rect.width().max(rect.height()) * ctx.pixels_per_point();
        let zoom = (longer_px / (native * FIT_POINTS)).clamp(*ZOOM_RANGE.start(), *ZOOM_RANGE.end());
        let zoom = (zoom * 20.0).round() / 20.0;
        log::info!("first run: {longer_px:.0} px across at density {native:.2}: zoom {zoom:.2}");
        ed.ui.zoom = zoom;
        ed.auto_zoom = false;
    }
}
