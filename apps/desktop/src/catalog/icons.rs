//! App icons, rasterized off the UI thread and cached to disk as raw RGBA, so a later launch
//! draws them without asking the OS again. Keyed by the icon file's path, size and modification
//! time: an app update that changes its icon gets a new cache entry.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use rune::Image;

use crate::shell::core::{Inbox, Msg};

/// Pixels per side the cache keeps: 32 pt rows at 2x.
pub const ICON_PX: u32 = 64;

/// The most decoded icons kept in memory (each 64×64×4 = 16 KiB).
const MEMORY_LIMIT: usize = 512;

enum IconState {
    Loading,
    Ready(Image),
    Missing,
}

pub struct Icons {
    dir: PathBuf,
    /// Interior mutability: the view asks for icons while it draws, which only borrows the app.
    map: RefCell<HashMap<PathBuf, IconState>>,
}

impl Icons {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, map: RefCell::default() }
    }

    /// The icon for `path` if it has landed; otherwise starts loading it (once) and returns None.
    pub fn get(&self, path: &Path, inbox: &Inbox) -> Option<Image> {
        let mut map = self.map.borrow_mut();
        match map.get(path) {
            Some(IconState::Ready(img)) => return Some(img.clone()),
            Some(IconState::Loading | IconState::Missing) => return None,
            None => {}
        }
        if map.len() >= MEMORY_LIMIT {
            map.retain(|_, v| matches!(v, IconState::Loading));
        }
        map.insert(path.to_owned(), IconState::Loading);
        let key = path.to_owned();
        let (path, dir, inbox) = (path.to_owned(), self.dir.clone(), inbox.clone());
        let spawned = rune::task::spawn("rycast-icon", move || {
            let rgba = load(&dir, &path);
            inbox.send(Msg::Icon(path, rgba));
        });
        if spawned.is_err() {
            map.insert(key, IconState::Missing);
        }
        None
    }

    pub fn landed(&mut self, path: PathBuf, image: Option<Image>) {
        let state = match image {
            Some(img) => IconState::Ready(img),
            None => IconState::Missing,
        };
        self.map.get_mut().insert(path, state);
    }
}

fn cache_name(path: &Path) -> String {
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    mtime.hash(&mut h);
    ICON_PX.hash(&mut h);
    format!("{:016x}.rgba", h.finish())
}

/// Reads the cached RGBA (`w`, `h` as little-endian u32s, then the pixels), or rasterizes the
/// OS icon and caches it.
fn load(dir: &Path, path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let file = dir.join(cache_name(path));
    if let Ok(bytes) = std::fs::read(&file)
        && bytes.len() > 8
    {
        let w = u32::from_le_bytes(bytes[0..4].try_into().ok()?);
        let h = u32::from_le_bytes(bytes[4..8].try_into().ok()?);
        if (w * h * 4) as usize == bytes.len() - 8 {
            return Some((w, h, bytes[8..].to_vec()));
        }
    }
    let (w, h, pixels) = rune::image::app_icon_rgba(path, ICON_PX).ok()?;
    let mut out = Vec::with_capacity(pixels.len() + 8);
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.extend_from_slice(&pixels);
    std::fs::create_dir_all(dir).ok();
    std::fs::write(&file, out).ok();
    Some((w, h, pixels))
}
