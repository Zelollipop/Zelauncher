//! The user's own background picture.
//!
//! One file, `<data>/background`, holding a copy of the chosen picture (the original is never
//! touched). The format is sniffed from its magic bytes each time it is read, so a file swapped by
//! hand can never be served as anything but a PNG, JPEG or WebP data URL.

use std::path::Path;

use robe_manager::icon;

use crate::service::{AppError, AppResult};

/// Largest accepted picture file.
pub const MAX_BYTES: u64 = 12 * 1024 * 1024;
/// Smallest accepted short edge, so the picture is not a stretched thumbnail.
pub const MIN_EDGE: u32 = 320;
/// Largest accepted long edge.
pub const MAX_EDGE: u32 = 8192;

/// Check a picture: PNG, JPEG or WebP, at most [`MAX_BYTES`], [`MIN_EDGE`]–[`MAX_EDGE`] px.
pub fn validate(bytes: &[u8]) -> AppResult<icon::IconKind> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(AppError(format!(
            "the picture is larger than {} MB",
            MAX_BYTES / 1024 / 1024
        )));
    }
    let (kind, w, h) = icon::picture_info(bytes).map_err(AppError)?;
    if w.min(h) < MIN_EDGE || w.max(h) > MAX_EDGE {
        return Err(AppError(format!(
            "the picture is {w}×{h} px; use {MIN_EDGE} to {MAX_EDGE} px (1920×1080 or larger looks best)"
        )));
    }
    Ok(kind)
}

/// Read and check the picture at `source`, then store a copy at `dest` (atomically).
pub fn import(source: &Path, dest: &Path) -> AppResult<()> {
    let bytes = safe_fs::read_capped(source, MAX_BYTES).map_err(|e| {
        if e.kind() == std::io::ErrorKind::InvalidData {
            AppError(format!(
                "the picture is larger than {} MB",
                MAX_BYTES / 1024 / 1024
            ))
        } else {
            AppError(format!("{}: {e}", source.display()))
        }
    })?;
    validate(&bytes)?;
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| AppError(format!("could not create {}: {e}", dir.display())))?;
    }
    safe_fs::atomic_write(dest, &bytes)
        .map_err(|e| AppError(format!("could not save the picture: {e}")))
}

/// The stored picture as a data URL, or `None` when there is none or it is no longer valid.
pub fn load(path: &Path) -> Option<String> {
    let bytes = safe_fs::read_capped(path, MAX_BYTES).ok()?;
    let kind = validate(&bytes).ok()?;
    Some(crate::robes::data_url(kind, &bytes))
}

/// Delete the stored picture (no error when there is none).
pub fn remove(path: &Path) -> AppResult<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(AppError(format!("could not remove the picture: {e}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.extend([8, 6, 0, 0, 0]);
        b
    }

    #[test]
    fn validation() {
        assert!(validate(&png(1920, 1080)).is_ok());
        assert!(validate(&png(320, 320)).is_ok());
        assert!(validate(&png(319, 1000)).unwrap_err().0.contains("px"));
        assert!(validate(&png(9000, 1000)).is_err());
        assert!(validate(b"<svg/>").is_err());
    }

    #[test]
    fn import_load_remove() {
        let tmp = tempfile::TempDir::new().unwrap();
        let src = tmp.path().join("pic.png");
        let dest = tmp.path().join("data/background");
        std::fs::write(&src, png(1920, 1080)).unwrap();
        import(&src, &dest).unwrap();
        assert!(load(&dest).unwrap().starts_with("data:image/png;base64,"));

        // A rejected picture leaves the stored one alone.
        std::fs::write(&src, png(10, 10)).unwrap();
        assert!(import(&src, &dest).is_err());
        assert!(load(&dest).is_some());

        // A file replaced by hand with something else is never served.
        std::fs::write(&dest, b"<svg/>").unwrap();
        assert_eq!(load(&dest), None);

        remove(&dest).unwrap();
        remove(&dest).unwrap();
        assert_eq!(load(&dest), None);
    }
}
