//! Shader cache management on iOS — no Mesa disk cache; only wgpu pipeline cache.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

fn marker() -> PathBuf {
    super::files_dir().join("shader_cache_rebuild")
}

pub fn rebuild_wanted() -> bool {
    marker().exists()
}

pub fn set_rebuild(on: bool) {
    let m = marker();
    if on {
        if let Some(d) = m.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(&m, b"");
    } else {
        let _ = std::fs::remove_file(&m);
    }
}

static NOTE: OnceLock<String> = OnceLock::new();
pub fn note() -> Option<&'static str> { NOTE.get().map(String::as_str) }

fn cache_dirs() -> Vec<PathBuf> {
    let cache = super::cache_dir();
    vec![rustudio_core::assets::cache_dir().join("pipelines"), cache.join("wgpu")]
}

fn remove_tree(dir: &Path) -> (usize, u64) {
    let (mut files, mut bytes) = (0, 0);
    fn walk(dir: &Path, files: &mut usize, bytes: &mut u64) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, files, bytes);
                let _ = std::fs::remove_dir(&p);
            } else {
                *bytes += e.metadata().map(|m| m.len()).unwrap_or(0);
                if std::fs::remove_file(&p).is_ok() { *files += 1; }
            }
        }
    }
    walk(dir, &mut files, &mut bytes);
    let _ = std::fs::remove_dir(dir);
    (files, bytes)
}

pub fn apply_at_start() {
    let env = std::env::var_os("RUSTUDIO_SHADER_REBUILD").is_some_and(|v| v != "0");
    if !(env || rebuild_wanted()) { return; }
    let _ = std::fs::remove_file(marker());
    let (mut files, mut bytes) = (0usize, 0u64);
    let mut names = Vec::new();
    for d in cache_dirs() {
        if !d.exists() { continue; }
        let (f, b) = remove_tree(&d);
        if f > 0 { names.push(d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()); }
        files += f; bytes += b;
    }
    let line = if files == 0 {
        "Shader caches: nothing to rebuild (none on the device yet); every shader is compiled afresh this run.".to_string()
    } else {
        format!("Shader caches rebuilt this start: {files} file(s), {} KB removed ({}); every shader was compiled afresh.", bytes/1024, names.join(", "))
    };
    log::info!("shader cache: {line}");
    let _ = NOTE.set(line);
}
