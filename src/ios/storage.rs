//! Files on iOS: Documents folder, visible in Files app.

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::file_dialog::{Kind, Request};

struct Root {
    label: &'static str,
    path: PathBuf,
}

fn roots() -> Vec<Root> {
    let docs = super::files_dir();
    let mut v = vec![Root { label: "Documents", path: docs.clone() }];
    // App's own data dir is same as Documents on iOS (ios_dirs maps both there)
    if super::data_dir() != docs {
        v.push(Root { label: "rustudio", path: super::data_dir() });
    }
    // Also expose Exports, Places if they exist
    for name in ["Exports", "Places", "recovery"] {
        let p = docs.join(name);
        if p.is_dir() {
            v.push(Root { label: name, path: p });
        }
    }
    v
}

struct Listing {
    dir: PathBuf,
    folders: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

impl Listing {
    fn read(dir: &Path, request: &Request) -> Self {
        let mut folders = Vec::new();
        let mut files = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                let hidden = p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.'));
                if hidden { continue; }
                if p.is_dir() { folders.push(p); } else if request.accepts(&p) { files.push(p); }
            }
        }
        let key = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().to_lowercase());
        folders.sort_by_key(key);
        files.sort_by_key(key);
        Listing { dir: dir.to_path_buf(), folders, files }
    }
}

pub struct Picker {
    request: Request,
    kind: Kind,
    listing: Listing,
    selected: Option<PathBuf>,
    name: String,
    new_folder: Option<String>,
    error: Option<String>,
}

impl Picker {
    pub fn new(request: Request, kind: Kind) -> Self {
        let start = request.directory.clone().filter(|d| d.is_dir()).unwrap_or_else(|| {
            let d = super::files_dir();
            let _ = std::fs::create_dir_all(&d);
            d
        });
        let mut name = request.file_name.clone().unwrap_or_default();
        if kind != Kind::SaveFile { name.clear(); }
        Picker { listing: Listing::read(&start, &request), request, kind, selected: None, name, new_folder: None, error: None }
    }
    fn go(&mut self, dir: &Path) {
        self.listing = Listing::read(dir, &self.request);
        self.selected = None;
        self.error = None;
    }
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Option<PathBuf>> {
        let title = self.request.title.clone().unwrap_or_else(|| match self.kind {
            Kind::PickFile => "Open", Kind::PickFolder => "Choose folder", Kind::SaveFile => "Save as",
        }.to_string());
        let roots = roots();
        let screen = ctx.content_rect();
        let size = egui::vec2((screen.width() - 32.0).min(720.0), (screen.height() - 32.0).min(560.0));
        let mut result: Option<Option<PathBuf>> = None;
        let mut open = true;
        egui::Window::new(title)
            .id(egui::Id::new("ios-file-picker"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .default_size(size)
            .min_size(size)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0,0.0))
            .show(ctx, |ui| {
                ui.spacing_mut().button_padding = egui::vec2(10.0,8.0);
                ui.horizontal_wrapped(|ui| {
                    for r in &roots {
                        let here = self.listing.dir.starts_with(&r.path);
                        if ui.selectable_label(here, r.label).clicked() { self.go(&r.path); }
                    }
                });
                ui.horizontal(|ui| {
                    let up = self.listing.dir.parent().map(Path::to_path_buf);
                    let at_root = roots.iter().any(|r| r.path == self.listing.dir);
                    if ui.add_enabled(up.is_some() && !at_root, egui::Button::new("⬆ Up")).clicked() {
                        if let Some(u) = up { self.go(&u); }
                    }
                    if ui.button("New folder").clicked() { self.new_folder = Some(String::new()); }
                    ui.add(egui::Label::new(egui::RichText::new(shorten(&self.listing.dir)).weak()).truncate());
                });
                if let Some(nf) = &mut self.new_folder {
                    let mut make=false; let mut cancel=false;
                    ui.horizontal(|ui| {
                        ui.label("Name:");
                        let r = ui.add(egui::TextEdit::singleline(nf).desired_width(220.0));
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { make=true; }
                        make |= ui.button("Create").clicked();
                        cancel = ui.button("Cancel").clicked();
                    });
                    if make && !nf.trim().is_empty() {
                        let dir = self.listing.dir.join(safe_name(nf.trim()));
                        match std::fs::create_dir_all(&dir) {
                            Ok(()) => { self.new_folder=None; self.go(&dir); },
                            Err(e) => self.error=Some(format!("{}: {e}", dir.display())),
                        }
                    } else if cancel { self.new_folder=None; }
                }
                if let Some(e) = &self.error { ui.colored_label(egui::Color32::RED, e); }
                let avail = ui.available_height() - if self.kind==Kind::SaveFile { 60.0 } else { 40.0 };
                egui::ScrollArea::vertical().max_height(avail).show(ui, |ui| {
                    for f in &self.listing.folders.clone() {
                        let name = f.file_name().and_then(|n| n.to_str()).unwrap_or("?");
                        let sel = self.selected.as_ref() == Some(f);
                        if ui.selectable_label(sel, format!("📁 {name}")).clicked() { self.selected=Some(f.clone()); }
                        if ui.response().double_clicked() { self.go(f); }
                    }
                    for f in &self.listing.files.clone() {
                        let name = f.file_name().and_then(|n| n.to_str()).unwrap_or("?");
                        let sel = self.selected.as_ref() == Some(f);
                        if ui.selectable_label(sel, format!("📄 {name}")).clicked() { self.selected=Some(f.clone()); }
                        if ui.response().double_clicked() && self.kind != Kind::SaveFile {
                            result = Some(Some(f.clone()));
                        }
                    }
                });
                ui.separator();
                match self.kind {
                    Kind::PickFile => {
                        ui.horizontal(|ui| {
                            if ui.button("Cancel").clicked() { result=Some(None); }
                            let ok = self.selected.as_ref().is_some_and(|p| p.is_file());
                            if ui.add_enabled(ok, egui::Button::new("Open")).clicked() {
                                if let Some(p)=self.selected.clone() { result=Some(Some(p)); }
                            }
                        });
                    },
                    Kind::PickFolder => {
                        ui.horizontal(|ui| {
                            if ui.button("Cancel").clicked() { result=Some(None); }
                            if ui.button("Choose this folder").clicked() { result=Some(Some(self.listing.dir.clone())); }
                        });
                    },
                    Kind::SaveFile => {
                        ui.horizontal(|ui| {
                            ui.label("File name:");
                            ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(200.0));
                        });
                        ui.horizontal(|ui| {
                            if ui.button("Cancel").clicked() { result=Some(None); }
                            let name_ok = !self.name.trim().is_empty();
                            if ui.add_enabled(name_ok, egui::Button::new("Save")).clicked() {
                                let p = self.listing.dir.join(safe_name(self.name.trim()));
                                result=Some(Some(p));
                            }
                        });
                    },
                }
            });
        if !open && result.is_none() { return Some(None); }
        result
    }
}

fn shorten(p: &Path) -> String {
    let s = p.display().to_string();
    if s.len() > 48 { format!("…{}", &s[s.len()-48..]) } else { s }
}
fn safe_name(s: &str) -> String {
    s.chars().map(|c| if matches!(c, '/'|'\\'|':'|'*'|'?'|'"'|'<'|'>'|'|') { '_' } else { c }).collect()
}

// iOS-specific helpers for external opens
use std::sync::Mutex;
static NOTICES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static OPENED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static OPENING: Mutex<Option<(PathBuf, Instant)>> = Mutex::new(None);

pub fn take_notices() -> Vec<String> { std::mem::take(&mut *NOTICES.lock().unwrap()) }
pub fn take_opened() -> Vec<PathBuf> { std::mem::take(&mut *OPENED.lock().unwrap()) }
pub fn opening(p: &Path) { *OPENING.lock().unwrap() = Some((p.to_path_buf(), Instant::now())); }
pub fn settle() {
    let mut o = OPENING.lock().unwrap();
    if let Some((_, t)) = &*o { if t.elapsed().as_secs() > 20 { *o=None; } }
}
pub fn push_opened(p: PathBuf) { OPENED.lock().unwrap().push(p); }
pub fn launch_file() -> Option<PathBuf> { None }
pub fn import_uri(_uri: &str) -> Option<PathBuf> { None }
