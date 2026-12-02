//! iOS executable — entry point the Payload/rustudio.app runs.
//!
//! The binary is `rustudio` (the same name as the desktop one, built by
//! `cargo build -p rustudio-ios --target aarch64-apple-ios --release`).
//! `winit`'s iOS backend turns this `main` into the `UIApplicationMain`
//! the system expects; no Objective-C main.m is needed. TrollStore
//! launches the app as a normal iOS app, and roothide's /var/jb bind-mount
//! keeps the container under the same sandbox.

#![cfg_attr(target_os = "ios", allow(unused))]

#[cfg(target_os = "ios")]
fn main() -> eframe::Result<()> {
    // The folders (ios_dirs.rs), XDG env and sensor source must be ready
    // before any `rustudio::` code reads HOME or spawns the content install.
    rustudio::android::init();
    rustudio::run()
}

#[cfg(not(target_os = "ios"))]
fn main() {
    eprintln!("rustudio-ios: build for aarch64-apple-ios with --target aarch64-apple-ios");
    std::process::exit(1);
}
