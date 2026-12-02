//! The iOS app's folders, decided once at start.
//!
//! iOS is sandboxed: `$HOME` is the app container. User documents live in
//! `Documents` (exposed to the Files app by `UIFileSharingEnabled` and
//! `LSSupportsOpeningDocumentsInPlace`), settings and state in
//! `Library/Application Support`, caches in `Library/Caches`. The app's
//! resources (api-dump.json) sit beside the executable in the .app bundle.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

struct Dirs {
    home: PathBuf,
    documents: PathBuf,
    support: PathBuf,
    caches: PathBuf,
    resources: PathBuf,
}

static DIRS: OnceLock<Dirs> = OnceLock::new();

fn make() -> Dirs {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from("/tmp/rustudio"));
    let documents = home.join("Documents");
    let support = home.join("Library/Application Support/rustudio");
    let caches = home.join("Library/Caches/rustudio");
    let resources = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| home.clone());
    for d in [&documents, &support, &caches] {
        let _ = std::fs::create_dir_all(d);
    }
    Dirs { home, documents, support, caches, resources }
}

fn dirs() -> &'static Dirs {
    DIRS.get_or_init(make)
}

/// The app container (`$HOME`).
pub fn home_dir() -> PathBuf {
    dirs().home.clone()
}

/// The user's documents (places, projects, exports), visible in Files.
pub fn files_dir() -> PathBuf {
    dirs().documents.clone()
}

/// Big user-visible data: the Documents folder.
pub fn data_dir() -> PathBuf {
    dirs().documents.clone()
}

/// Settings and state, kept across launches and backups.
pub fn config_dir() -> PathBuf {
    dirs().support.clone()
}

pub fn state_dir() -> PathBuf {
    dirs().support.join("state")
}

/// Caches the system may purge.
pub fn cache_dir() -> PathBuf {
    dirs().caches.clone()
}

/// Screenshots: `Documents/Pictures` (saved into Photos on demand).
pub fn pictures_dir() -> PathBuf {
    let p = dirs().documents.join("Pictures");
    let _ = std::fs::create_dir_all(&p);
    p
}

/// Files shipped inside the .app bundle (api-dump.json, icons).
pub fn resource_dir() -> PathBuf {
    dirs().resources.clone()
}
