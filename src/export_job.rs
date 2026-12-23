//! Background export job + durable file helpers, extracted from
//! app.rs in pass 35 (no behaviour change): render/write off the
//! UI thread from a cloned snapshot, phase progress, cooperative
//! cancel, temp-file + rename so a cancelled export never
//! truncates a good file. rfd dialogs stay on the UI thread.

use crate::map::MapData;
use std::path::PathBuf;

/// Background export (pass 22): render/write off the UI thread
/// from a cloned snapshot, phase progress, cooperative cancel,
/// temp-file + rename so a cancelled export never truncates a
/// good file. rfd dialogs stay on the UI thread (macOS).
pub(crate) struct ExportJob {
    pub(crate) label: String,
    pub(crate) rx: std::sync::mpsc::Receiver<Result<String, String>>,
    pub(crate) cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Phase progress, permille 0..=1000.
    pub(crate) progress: std::sync::Arc<std::sync::atomic::AtomicU32>,
    pub(crate) phase: std::sync::Arc<std::sync::Mutex<String>>,
}
impl ExportJob {
    pub(crate) fn set_phase(&self, frac: f32, phase: &str) {
        self.progress.store((frac.clamp(0.0, 1.0) * 1000.0) as u32,
            std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut p) = self.phase.lock() { *p = phase.to_string(); }
    }
}
/// Worker-side progress handle passed to export closures.
#[derive(Clone)]
pub(crate) struct ExportProgress {
    pub(crate) cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub(crate) progress: std::sync::Arc<std::sync::atomic::AtomicU32>,
    pub(crate) phase: std::sync::Arc<std::sync::Mutex<String>>,
    pub(crate) ctx: egui::Context,
}
impl ExportProgress {
    /// Report phase fraction; false = cancelled, stop now.
    pub(crate) fn report(&self, frac: f32, phase: &str) -> bool {
        self.progress.store((frac.clamp(0.0, 1.0) * 1000.0) as u32,
            std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut p) = self.phase.lock() { *p = phase.to_string(); }
        self.ctx.request_repaint();
        !self.cancel.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub(crate) fn cancelled(&self) -> bool {
        self.cancel.load(std::sync::atomic::Ordering::Relaxed)
    }
}
/// Unique temp beside the target (pid+counter+nanos): two
/// exports/saves in one process never share a temp file.
#[cfg(test)]
pub(crate) fn export_temp_path(path: &std::path::Path) -> PathBuf {
    crate::map::unique_temp_path(path, "")
}
/// Durable atomic write: unique temp, fsync, rename, dir fsync.
pub(crate) fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    crate::map::write_atomic_bytes(path, bytes).map_err(|e| e.to_string())
}
/// Save an image via unique temp (keeps .png suffix for format
/// detection), fsync, rename.
pub(crate) fn save_image_atomic(img: &image::RgbImage, path: &std::path::Path) -> Result<(), String> {
    let tmp = crate::map::unique_temp_path(path, ".png");
    let r = img.save(&tmp).map_err(|e| e.to_string())
        .and_then(|()| crate::map::rename_fsync(&tmp, path).map_err(|e| e.to_string()));
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    r
}
/// Same file? Canonical when both exist, else lexical absolute-ish.
pub(crate) fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}
/// Save-As guard (pass 31): saving onto a *different* map must
/// not silently destroy that map's decor sidecar (the dialog
/// only confirms overwriting the .map itself). Refuse when the
/// target sidecar exists with different content; identical
/// content is fine. Autosaves of the target are preserved by
/// save_to (only our own autosave is cleared).
pub(crate) fn save_as_sidecar_guard(map: &MapData, current: Option<&std::path::Path>,
                         target: &std::path::Path) -> Result<(), String> {
    if current.map(|c| same_file(c, target)).unwrap_or(false) { return Ok(()); }
    if target.file_name().map(|n| n.to_string_lossy().ends_with(".autosave.map"))
        .unwrap_or(false) {
        return Err("that is an autosave file — save under a normal .map name".into());
    }
    let side = crate::icons::sidecar_path(target);
    if let Ok(existing) = std::fs::read_to_string(&side) {
        let planned = crate::icons::decor_to_json(&map.name, &map.decor);
        if existing != planned {
            return Err(format!(
                "{} already has a decor sidecar ({}) with different icons — move it aside or pick another name; nothing was overwritten",
                target.display(), side.display()));
        }
    }
    Ok(())
}

