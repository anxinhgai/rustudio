//! Export logs on iOS — gather crash reports and diagnostics into Documents.

use std::fmt::Write as _;

pub fn export(reason: &str) -> Result<String, String> {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let dir = super::data_dir().join("Exports");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(format!("rustudio-logs-{stamp}.txt"));
    let mut out = String::new();
    let _ = writeln!(out, "rustudio {} ({}) on iOS — logs exported {stamp} ({reason})", env!("CARGO_PKG_VERSION"), std::env::consts::ARCH);
    let _ = writeln!(out, "files {}\ncache {}\n", super::files_dir().display(), super::cache_dir().display());
    // crash reports
    let mut reports: Vec<std::path::PathBuf> = std::fs::read_dir(rustudio_core::crash::dir()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e=="txt")).collect();
    reports.sort(); reports.reverse();
    let _ = writeln!(out, "==== crash reports: {} ====", reports.len());
    for p in reports.iter().take(3) {
        let _ = writeln!(out, "---- {} ----", p.file_name().unwrap_or_default().to_string_lossy());
        out.push_str(&std::fs::read_to_string(p).unwrap_or_else(|e| format!("(unreadable: {e})")));
        out.push('\n');
    }
    // diagnostics log tail
    if let Some(log_path) = rustudio_core::diagnostics::path() {
        let _ = writeln!(out, "==== diagnostics: {} ====", log_path.display());
        if let Ok(s) = std::fs::read_to_string(&log_path) {
            let tail = if s.len() > 1<<20 { &s[s.len()- (1<<20)..] } else { &s };
            out.push_str(tail);
        }
    }
    std::fs::write(&path, out.as_bytes()).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}
