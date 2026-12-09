//! Image URLs: each downloads once, on a worker, to the cache folder (`<cache>/images/`), where a
//! later launch finds it without the network. One small state machine per URL.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::App;
use crate::shell::core::{Inbox, Msg};

/// Where one URL is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fetch {
    Running,
    /// On disk.
    Ready(PathBuf),
    /// Gone for this run: a failed URL isn't asked for again until Rycast restarts.
    Failed,
}

/// What moves a URL along.
pub enum Event {
    /// A row wants it.
    Wanted,
    /// The worker finished: the file, or `None` when the download failed.
    Done(Option<PathBuf>),
}

/// What the caller does after a step.
#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    Start,
}

/// The transition: `None` is a URL nobody asked for yet.
pub fn step(fetch: &mut Option<Fetch>, ev: Event) -> Option<Effect> {
    match (fetch.as_ref(), ev) {
        (None, Event::Wanted) => {
            *fetch = Some(Fetch::Running);
            Some(Effect::Start)
        }
        (Some(Fetch::Running), Event::Done(Some(path))) => {
            *fetch = Some(Fetch::Ready(path));
            None
        }
        (Some(Fetch::Running), Event::Done(None)) => {
            *fetch = Some(Fetch::Failed);
            None
        }
        _ => None,
    }
}

#[derive(Default)]
pub struct Downloads {
    /// Interior mutability: the view asks for URLs while it draws, which only borrows the app.
    map: RefCell<HashMap<String, Fetch>>,
}

/// A download finished.
pub struct Landed {
    url: String,
    file: Option<PathBuf>,
}

/// The most bytes one image may be.
const MAX_BYTES: usize = 20 * 1024 * 1024;

impl Downloads {
    /// Where `url` is; asks for it the first time.
    pub fn get(&self, url: &str, cache: &Path, inbox: &Inbox) -> Fetch {
        let mut map = self.map.borrow_mut();
        let mut fetch = map.get(url).cloned();
        if step(&mut fetch, Event::Wanted) == Some(Effect::Start) {
            let (url_owned, dir, inbox) = (url.to_owned(), cache.join("images"), inbox.clone());
            let spawned = rune::task::spawn("rycast-image-url", move || {
                let file = fetch_to_disk(&url_owned, &dir);
                inbox.send(Msg::Image(Landed { url: url_owned, file }));
            });
            if spawned.is_err() {
                step(&mut fetch, Event::Done(None));
            }
        }
        let now = fetch.unwrap_or(Fetch::Failed);
        map.insert(url.to_owned(), now.clone());
        now
    }
}

/// The worker's answer, on the UI thread.
pub fn landed(s: &mut App, done: Landed) {
    let st = s.kernel.slots.get_mut(&super::IMAGES);
    let map = st.downloads.map.get_mut();
    let mut fetch = map.get(&done.url).cloned();
    step(&mut fetch, Event::Done(done.file));
    if let Some(f) = fetch {
        map.insert(done.url, f);
    }
}

/// The cached file for `url`, downloading it first when it isn't there (following up to five
/// redirects). Runs on a worker.
fn fetch_to_disk(url: &str, dir: &Path) -> Option<PathBuf> {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    let file = dir.join(format!("{:016x}", h.finish()));
    if file.is_file() {
        return Some(file);
    }
    let mut at = url.to_owned();
    for _ in 0..6 {
        let req = rycast_os::net::Request { method: "GET".into(), url: at.clone(), timeout: Some(Duration::from_secs(20)), ..Default::default() };
        let res = rycast_os::net::fetch(&req).ok()?;
        match res.status {
            200..=299 if !res.body.is_empty() && res.body.len() <= MAX_BYTES => {
                std::fs::create_dir_all(dir).ok()?;
                let part = file.with_extension("part");
                std::fs::write(&part, &res.body).ok()?;
                std::fs::rename(&part, &file).ok()?;
                return Some(file);
            }
            300..=399 => {
                let location = res.headers.iter().find(|(k, _)| k == "location")?.1.clone();
                at = if location.starts_with("http://") || location.starts_with("https://") {
                    location
                } else {
                    // A path on the same host.
                    let origin_end = at.find("://").map_or(0, |i| i + 3);
                    let host_end = at[origin_end..].find('/').map_or(at.len(), |i| origin_end + i);
                    format!("{}/{}", &at[..host_end], location.trim_start_matches('/'))
                };
            }
            _ => return None,
        }
    }
    None
}
