//! Build identity shared by crash reports, plus the compressed reflection
//! database needed by the browser build.

use std::env;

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

    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("wasm32") {
        return;
    }
    use std::fs::{self, File};
    use std::io::Write;
    use std::path::PathBuf;
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let src = manifest_dir.join("../../api-dump.json");
    println!("cargo:rerun-if-changed={}", src.display());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let raw = fs::read(&src).expect("failed to read workspace api-dump.json for wasm32 build");
    let file = File::create(out_dir.join("api-dump.json.gz")).expect("failed to create api-dump.json.gz");
    let mut enc = flate2::write::GzEncoder::new(file, flate2::Compression::best());
    enc.write_all(&raw).expect("failed to gzip api-dump.json");
    enc.finish().expect("failed to finish api-dump.json.gz");
}
