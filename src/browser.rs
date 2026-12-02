//! Opening a page in the browser from Studio's own windows (the account
//! popup, Help, the Explorer's class links, plugin prompts).

/// Opens `url` in the default browser and reports a bridge failure instead
/// of panicking. Desktops use egui's `OpenUrl`; Android uses ACTION_VIEW.
#[cfg(not(target_os = "ios"))]
pub fn try_open_url(ctx: &egui::Context, url: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    match crate::android::jni::open_url(url) {
        Ok(()) => return Ok(()),
        Err(e) => log::warn!("open {url}: {e}; trying egui's way"),
    }
    ctx.open_url(egui::OpenUrl::new_tab(url));
    Ok(())
}

/// iOS must go through UIKit's main-thread completion API. Falling back to
/// egui after a UIKit error sends a second, unsupported winit request and
/// was a possible sign-in exit path, so the error is surfaced instead.
#[cfg(target_os = "ios")]
pub fn try_open_url(_ctx: &egui::Context, url: &str) -> Result<(), String> {
    crate::android::jni::open_url(url)
}

pub fn open_url(ctx: &egui::Context, url: &str) {
    if let Err(e) = try_open_url(ctx, url) {
        log::warn!("couldn't open {url}: {e}");
    }
}

/// An asynchronous UIKit completion failure, for the account popup to show
/// while leaving its pending Roblox code intact.
#[cfg(target_os = "ios")]
pub fn take_error() -> Option<String> {
    crate::android::jni::take_url_error()
}
