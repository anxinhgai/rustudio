//! Build identity shared by crash reports and exported diagnostics.
//!
//! The studio crate already has a larger build script; this crate is built
//! independently, so its `option_env!` needs the same revision recorded here.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    if let Some(sha) = git(&["rev-parse", "--short=10", "HEAD"]) {
        println!("cargo:rustc-env=RUSTUDIO_GIT_SHA={sha}");
    }
    if let Some(dir) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo:rerun-if-changed={dir}/HEAD");
    }
}
