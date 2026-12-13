//! Data assets. Every piece of tunable content (palettes, fonts, UI layouts, particle presets)
//! is a RON file that deserializes into a `*Def` struct. [`Watched`] reloads a file when it
//! changes on disk so content can be tuned while the game runs (native only).

use serde::de::DeserializeOwned;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug)]
pub enum AssetError {
    Io(PathBuf, std::io::Error),
    Parse(String, Box<ron::error::SpannedError>),
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssetError::Io(p, e) => write!(f, "{}: {e}", p.display()),
            AssetError::Parse(name, e) => write!(f, "{name}: {e}"),
        }
    }
}

impl std::error::Error for AssetError {}

/// Parses RON text. `name` is used only in error messages.
pub fn parse_ron<T: DeserializeOwned>(name: &str, text: &str) -> Result<T, AssetError> {
    ron::from_str(text).map_err(|e| AssetError::Parse(name.to_string(), Box::new(e)))
}

/// Reads and parses a RON file.
pub fn load_ron<T: DeserializeOwned>(path: &Path) -> Result<T, AssetError> {
    let text = std::fs::read_to_string(path).map_err(|e| AssetError::Io(path.to_path_buf(), e))?;
    parse_ron(&path.display().to_string(), &text)
}

/// A RON asset with an embedded fallback that reloads from disk when the file changes.
///
/// Construct with the file's path and its contents embedded via `include_str!`, so the game
/// still runs where there is no filesystem (web) or the file is missing. A bad edit logs an
/// error and keeps the last good value, so a typo never crashes a running game.
pub struct Watched<T> {
    path: PathBuf,
    modified: Option<SystemTime>,
    value: T,
}

impl<T: DeserializeOwned> Watched<T> {
    pub fn new(path: impl Into<PathBuf>, embedded: &str) -> Result<Self, AssetError> {
        let path = path.into();
        let value = match load_ron(&path) {
            Ok(v) => v,
            Err(e) => {
                log::debug!("using embedded copy of {}: {e}", path.display());
                parse_ron(&path.display().to_string(), embedded)?
            }
        };
        let modified = mtime(&path);
        Ok(Self { path, modified, value })
    }

    pub fn get(&self) -> &T {
        &self.value
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reloads if the file changed. Returns true when a new value was loaded.
    pub fn poll(&mut self) -> bool {
        let now = mtime(&self.path);
        if now.is_none() || now == self.modified {
            return false;
        }
        self.modified = now;
        match load_ron(&self.path) {
            Ok(v) => {
                self.value = v;
                log::info!("reloaded {}", self.path.display());
                true
            }
            Err(e) => {
                log::error!("reload failed, keeping previous value: {e}");
                false
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

#[cfg(target_arch = "wasm32")]
fn mtime(_path: &Path) -> Option<SystemTime> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize, Debug, PartialEq)]
    struct Thing {
        n: i32,
    }

    #[test]
    fn watched_falls_back_to_embedded_and_reloads() {
        let dir = std::env::temp_dir().join(format!("octet_watch_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("thing.ron");
        let _ = std::fs::remove_file(&path);

        let mut w: Watched<Thing> = Watched::new(&path, "(n: 1)").unwrap();
        assert_eq!(w.get().n, 1);

        std::fs::write(&path, "(n: 2)").unwrap();
        assert!(w.poll());
        assert_eq!(w.get().n, 2);

        // A broken edit keeps the last good value.
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&path, "(n: ").unwrap();
        let _ = w.poll();
        assert_eq!(w.get().n, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
