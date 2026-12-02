//! Export logs on iOS — gather crash reports and diagnostics into Documents.

use std::fmt::Write as _;

const LOG_TAIL: usize = 1 << 20;

/// A UTF-8-safe tail. A panic while exporting would hide the very diagnostics
/// the user opened this screen for.
fn tail(text: &str) -> &str {
    let mut start = text.len().saturating_sub(LOG_TAIL);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

pub fn export(reason: &str) -> Result<String, String> {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let dir = super::data_dir().join("Exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("rustudio-logs-{stamp}.txt"));
    let mut out = String::new();
    let _ = writeln!(
        out,
        "rustudio {} ({}) on iOS — logs exported {stamp} ({reason})",
        env!("CARGO_PKG_VERSION"),
        option_env!("RUSTUDIO_GIT_SHA").or(option_env!("RUSTUDIO_GIT")).unwrap_or("unknown commit"),
    );
    let _ = writeln!(out, "files {}\ncache {}\n", super::files_dir().display(), super::cache_dir().display());

    let mut reports: Vec<std::path::PathBuf> = std::fs::read_dir(rustudio_core::crash::dir())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "txt"))
        .collect();
    reports.sort();
    reports.reverse();
    let _ = writeln!(out, "==== crash reports: {} ====", reports.len());
    for path in reports.iter().take(3) {
        let _ = writeln!(out, "---- {} ----", path.file_name().unwrap_or_default().to_string_lossy());
        out.push_str(&std::fs::read_to_string(path).unwrap_or_else(|e| format!("(unreadable: {e})")));
        out.push('\n');
    }

    // Include the current process and earlier ones. In particular, an iOS
    // jetsam termination has no crash report: the previous session's final
    // LOADTRACE / memory / asset lines are often the only evidence left.
    let logs = rustudio_core::diagnostics::recent(4);
    let _ = writeln!(out, "==== diagnostic sessions: {} ====", logs.len());
    for path in logs {
        let _ = writeln!(out, "---- {} ----", path.file_name().unwrap_or_default().to_string_lossy());
        match std::fs::read_to_string(&path) {
            Ok(text) => out.push_str(tail(&text)),
            Err(error) => {
                let _ = writeln!(out, "(unreadable: {error})");
            }
        }
        out.push('\n');
    }
    std::fs::write(&path, out.as_bytes()).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn tail_preserves_utf8_boundaries() {
        let text = format!("{}🙂tail", "x".repeat(super::LOG_TAIL));
        let tail = super::tail(&text);
        assert!(tail.ends_with("🙂tail"));
        assert!(tail.len() <= super::LOG_TAIL + 4);
    }
}
