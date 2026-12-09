//! The robe library: bundled robes (read-only) and user-added robes.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::Error;
use crate::hash_memo::HashMemo;
use crate::icon::{IconKind, validate_icon};
use crate::robe::{
    Pixels, Robe, RobeDraft, clean_text, pixels_from_dds_files, pixels_from_mod_folder, slugify,
    valid_id, write_package,
};
use crate::vanilla::VanillaData;

/// Bundled + user robe folders.
#[derive(Debug, Clone)]
pub struct RobeStore {
    builtin_dir: PathBuf,
    user_dir: PathBuf,
    memo: Arc<HashMemo>,
}

/// A package that failed validation while listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenRobe {
    /// Its folder.
    pub dir: PathBuf,
    /// Why it was rejected.
    pub error: String,
}

impl RobeStore {
    /// Create a store. `user_dir` is created if missing. The two folders must not contain each
    /// other, and neither may contain `protected` (the vanilla backup root), so deleting a user
    /// robe can never reach a backup.
    pub fn new(builtin_dir: &Path, user_dir: &Path, protected: &Path) -> Result<RobeStore, Error> {
        std::fs::create_dir_all(user_dir).map_err(|e| Error::io(user_dir, e))?;
        // Resolved the same way whether or not they exist yet, so the comparison below also holds
        // on Windows (where existing folders canonicalize to the `\\?\` form).
        let canon = |p: &Path| {
            safe_fs::resolve(p)
                .ok_or_else(|| Error::Path(format!("cannot resolve {}", p.display())))
        };
        let (b, u, pr) = (canon(builtin_dir)?, canon(user_dir)?, canon(protected)?);
        let overlap = |x: &Path, y: &Path| x.starts_with(y) || y.starts_with(x);
        if overlap(&b, &u) || overlap(&u, &pr) || overlap(&b, &pr) {
            return Err(Error::Path(
                "robe folders and the vanilla backup folder must be separate".into(),
            ));
        }
        Ok(RobeStore {
            builtin_dir: b,
            user_dir: u,
            memo: Arc::new(HashMemo::new(None)),
        })
    }

    /// Keep the texture hashes checked while listing in `file` between runs (see [`HashMemo`]).
    #[must_use]
    pub fn with_hash_memo(mut self, file: PathBuf) -> RobeStore {
        self.memo = Arc::new(HashMemo::new(Some(file)));
        self
    }

    /// SHA-256 of a file, remembered by path, size and modification time (see [`HashMemo`]).
    pub fn sha256_file(&self, path: &Path) -> std::io::Result<String> {
        self.memo.sha256_file(path)
    }

    /// All valid robes (bundled first, then user, each sorted by id) and the broken ones.
    pub fn list(&self) -> (Vec<Robe>, Vec<BrokenRobe>) {
        let mut ok = Vec::new();
        let mut broken = Vec::new();
        for (dir, builtin) in [(&self.builtin_dir, true), (&self.user_dir, false)] {
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            let mut dirs: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_dir()
                        && p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| !n.starts_with('.'))
                })
                .collect();
            dirs.sort();
            for d in dirs {
                match Robe::load_with(&d, builtin, &|p| self.memo.sha256_file(p)) {
                    Ok(r) if ok.iter().any(|o: &Robe| o.id() == r.id()) => {
                        broken.push(BrokenRobe {
                            dir: d,
                            error: format!("duplicate robe id {:?}", r.id()),
                        });
                    }
                    Ok(r) => ok.push(r),
                    Err(e) => broken.push(BrokenRobe {
                        dir: d,
                        error: e.to_string(),
                    }),
                }
            }
        }
        self.memo.save();
        (ok, broken)
    }

    /// Find a robe by id.
    pub fn get(&self, id: &str) -> Result<Robe, Error> {
        if !valid_id(id) {
            return Err(Error::NoSuchRobe(id.to_owned()));
        }
        self.list()
            .0
            .into_iter()
            .find(|r| r.id() == id)
            .ok_or_else(|| Error::NoSuchRobe(id.to_owned()))
    }

    fn unique_id(&self, name: &str) -> String {
        let base = slugify(name);
        let taken =
            |id: &str| self.builtin_dir.join(id).exists() || self.user_dir.join(id).exists();
        if !taken(&base) {
            return base;
        }
        (2..)
            .map(|n| format!("{base}-{n}"))
            .find(|id| !taken(id))
            .expect("unbounded")
    }

    /// Add a robe from per-slot DDS files (the "Add Custom Robe" wizard).
    pub fn add_from_dds(&self, vanilla: &VanillaData, draft: &RobeDraft) -> Result<Robe, Error> {
        if draft.textures.is_empty() {
            return Err(Error::InvalidRobe("choose at least one texture".into()));
        }
        let pixels = pixels_from_dds_files(vanilla, &draft.textures)?;
        write_package(
            &self.user_dir,
            &self.unique_id(&draft.name),
            draft,
            vanilla,
            &pixels,
            false,
        )
    }

    /// Add a robe from pixels already checked by an inspection (the import wizard).
    pub fn add_from_pixels(
        &self,
        vanilla: &VanillaData,
        draft: &RobeDraft,
        pixels: &Pixels,
    ) -> Result<Robe, Error> {
        write_package(
            &self.user_dir,
            &self.unique_id(&draft.name),
            draft,
            vanilla,
            pixels,
            false,
        )
    }

    /// Add a robe from a mod folder (see [`crate::robe::inspect_mod_folder`]). Returns the robe
    /// and warnings.
    pub fn add_from_mod_folder(
        &self,
        vanilla: &VanillaData,
        folder: &Path,
        draft: &RobeDraft,
    ) -> Result<(Robe, Vec<String>), Error> {
        let (pixels, warnings) = pixels_from_mod_folder(vanilla, folder)?;
        let robe = write_package(
            &self.user_dir,
            &self.unique_id(&draft.name),
            draft,
            vanilla,
            &pixels,
            false,
        )?;
        Ok((robe, warnings))
    }

    /// Delete a user robe. Bundled robes and anything outside the user folder are refused.
    pub fn delete(&self, id: &str) -> Result<(), Error> {
        let robe = self.get(id)?;
        if robe.builtin {
            return Err(Error::Builtin(id.to_owned()));
        }
        let dir = self.user_dir.join(robe.id());
        let canon = dir.canonicalize().map_err(|e| Error::io(&dir, e))?;
        if canon.parent() != Some(self.user_dir.as_path()) {
            return Err(Error::Path(format!(
                "refusing to delete {}",
                canon.display()
            )));
        }
        std::fs::remove_dir_all(&canon).map_err(|e| Error::io(&canon, e))
    }

    /// Change a user robe's name and author (bundled robes keep theirs: it carries the credit).
    pub fn update_meta(&self, id: &str, name: &str, author: &str) -> Result<Robe, Error> {
        let robe = self.get(id)?;
        if robe.builtin {
            return Err(Error::Builtin(id.to_owned()));
        }
        let mut m = robe.manifest.clone();
        m.name = clean_text("name", name, 64, true)?.expect("required");
        m.author = clean_text("author", author, 64, false)?;
        let p = robe.dir.join("robe.json");
        safe_fs::atomic_write(&p, &serde_json::to_vec_pretty(&m).expect("serializable"))
            .map_err(|e| Error::io(&p, e))?;
        Robe::load(&robe.dir, false)
    }

    /// Folder holding a robe's custom icon: the package folder for user robes, and
    /// `<user dir>/.icons/<id>` for bundled ones (the resource folder is never written).
    fn icon_dir(&self, robe: &Robe) -> PathBuf {
        if robe.builtin {
            self.user_dir.join(".icons").join(robe.id())
        } else {
            self.user_dir.join(robe.id())
        }
    }

    /// The file of the user's own icon for a robe, if one is set (not read or checked: see
    /// [`RobeStore::custom_icon`]).
    pub fn custom_icon_file(&self, robe: &Robe) -> Option<PathBuf> {
        let dir = self.icon_dir(robe);
        ["png", "jpg", "webp"]
            .iter()
            .map(|ext| dir.join(format!("icon.{ext}")))
            .find(|p| p.is_file())
    }

    /// The user's own icon for a robe, if set and still valid.
    pub fn custom_icon(&self, robe: &Robe) -> Option<(IconKind, Vec<u8>)> {
        let dir = self.icon_dir(robe);
        ["png", "jpg", "webp"].iter().find_map(|ext| {
            let bytes = safe_fs::read_capped(&dir.join(format!("icon.{ext}")), 4 << 20).ok()?;
            let (kind, _, _) = validate_icon(&bytes).ok()?;
            (kind.ext() == *ext).then_some((kind, bytes))
        })
    }

    /// Set a robe's icon (checked by [`validate_icon`]); replaces any earlier one.
    pub fn set_icon(&self, id: &str, bytes: &[u8]) -> Result<IconKind, Error> {
        let robe = self.get(id)?;
        let (kind, _, _) = validate_icon(bytes)?;
        let dir = self.icon_dir(&robe);
        std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        let p = dir.join(format!("icon.{}", kind.ext()));
        safe_fs::atomic_write(&p, bytes).map_err(|e| Error::io(&p, e))?;
        for ext in ["png", "jpg", "webp"] {
            if ext != kind.ext() {
                let _ = std::fs::remove_file(dir.join(format!("icon.{ext}")));
            }
        }
        Ok(kind)
    }

    /// Go back to the rendered icon.
    pub fn reset_icon(&self, id: &str) -> Result<(), Error> {
        let robe = self.get(id)?;
        let dir = self.icon_dir(&robe);
        for ext in ["png", "jpg", "webp"] {
            let p = dir.join(format!("icon.{ext}"));
            match std::fs::remove_file(&p) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(Error::io(&p, e)),
            }
        }
        Ok(())
    }

    /// Package a bundled robe at build time (developer tooling): writes into the builtin folder.
    pub fn build_builtin_from_mod_folder(
        &self,
        vanilla: &VanillaData,
        folder: &Path,
        id: &str,
        draft: &RobeDraft,
    ) -> Result<(Robe, Vec<String>), Error> {
        let (pixels, warnings) = pixels_from_mod_folder(vanilla, folder)?;
        std::fs::create_dir_all(&self.builtin_dir).map_err(|e| Error::io(&self.builtin_dir, e))?;
        let robe = write_package(&self.builtin_dir, id, draft, vanilla, &pixels, true)?;
        Ok((robe, warnings))
    }
}
