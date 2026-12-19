use super::{KeyReader, Layout, Resolution, Slot};
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};

type Selection = (
    Slot,
    Box<dyapp_identity::Identity>,
    super::SelectionDurability,
);

/// Shared registry owner; cooperating operations use the same process-wide file lock.
pub struct Registry {
    pub(super) root: PathBuf,
    pub(super) layout: Layout,
}

impl Registry {
    /// Bind existing storage without creating directories, keys or markers.
    #[must_use]
    pub fn new(root: PathBuf, layout: Layout) -> Self {
        Self { root, layout }
    }

    /// List candidates while excluding cooperating mutations.
    ///
    /// # Errors
    /// Returns lock or filesystem failures, never an empty replacement inventory.
    pub fn list(&self) -> Result<Vec<Slot>, String> {
        let _guard = self.shared_lock()?;
        super::list(&self.root, self.layout).map_err(|error| error.to_string())
    }

    /// Resolve an existing key while excluding cooperating mutations.
    ///
    /// # Errors
    /// Returns lock or inventory failures; platform key failures remain recovery states.
    pub fn resolve(&self, keys: &dyn KeyReader) -> Result<Resolution, String> {
        let _guard = self.shared_lock()?;
        super::resolve(&self.root, self.layout, keys)
    }

    /// Inspect one listed candidate without changing the active selection or generating keys.
    ///
    /// # Errors
    /// Returns lock, inventory or missing-candidate failures; key failures remain recovery states.
    pub fn inspect(&self, id: &str, keys: &dyn KeyReader) -> Result<Resolution, String> {
        let _guard = self.shared_lock()?;
        let slot = super::list(&self.root, self.layout)
            .map_err(|error| error.to_string())?
            .into_iter()
            .find(|slot| slot.id == id)
            .ok_or("Identity slot is missing")?;
        Ok(super::open_slot(slot, keys))
    }

    /// Explicitly select a currently listed ready identity after opening its key.
    ///
    /// # Errors
    /// Returns missing/non-ready candidate, key access, lock or pointer-write failures.
    /// The prior selection is preserved until the final atomic pointer replacement.
    pub fn select(&self, id: &str, keys: &dyn KeyReader) -> Result<Selection, String> {
        self.select_with_sync(id, keys, super::write::selection_sync)
    }

    /// Simulate an unconfirmed post-commit directory sync in native smoke tests.
    ///
    /// # Errors
    /// Returns the same admission and pointer-write errors as `select`.
    #[cfg(feature = "ui-smoke")]
    pub fn select_without_confirmed_sync(
        &self,
        id: &str,
        keys: &dyn KeyReader,
    ) -> Result<Selection, String> {
        self.select_with_sync(id, keys, |_| {
            Err("Smoke fixture: directory sync unconfirmed".into())
        })
    }

    fn select_with_sync(
        &self,
        id: &str,
        keys: &dyn KeyReader,
        sync: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<Selection, String> {
        let _guard = self.lock()?;
        let slot = super::list(&self.root, self.layout)
            .map_err(|error| error.to_string())?
            .into_iter()
            .find(|slot| slot.id == id)
            .ok_or("Identity slot is missing")?;
        if slot.state != super::State::Ready {
            return Err("Identity slot is not ready".into());
        }
        let super::Resolution::Ready(slot, identity) = super::open_slot(slot, keys) else {
            return Err("Identity key is missing or unavailable".into());
        };
        let durability = super::write::select_with(
            &self.root.join("active-profile"),
            format!("{}\n", slot.id).as_bytes(),
            sync,
        )?;
        Ok((slot, identity, durability))
    }

    pub(super) fn lock(&self) -> Result<File, String> {
        let file = self.lock_handle()?;
        file.lock().map_err(|error| error.to_string())?;
        Ok(file)
    }

    pub(super) fn shared_lock(&self) -> Result<File, String> {
        let file = self.lock_handle()?;
        file.lock_shared().map_err(|error| error.to_string())?;
        Ok(file)
    }

    fn lock_handle(&self) -> Result<File, String> {
        fs::create_dir_all(&self.root).map_err(|error| error.to_string())?;
        let name = if self.layout == Layout::Ios {
            ".identity-slots.lock"
        } else {
            "profiles.lock"
        };
        open_lock_file(&self.root.join(name))
    }
}

pub(super) fn open_lock_file(path: &Path) -> Result<File, String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.is_file() => {
            return Err("Registry lock is not a regular file".into())
        }
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.to_string()),
        _ => {}
    }
    let mut options = OpenOptions::new();
    options.create(true).truncate(false).read(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map_err(|error| error.to_string())
}
