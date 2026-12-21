//! [`Core`]: what every domain of the shell shares (paths, the store, the OS engines, the
//! catalog) and the [`Inbox`] that background work reports through. It lives in a kernel slot
//! ([`CORE`]), not on `App`.

use std::sync::{Arc, Mutex, PoisonError};

use rune::{ImageCache, Tx, Waker};
use rycast_catalog::{Aliases, Catalog, Favorites};
use rycast_kernel::Slot;
use rycast_os::Os;
use rycast_platform::{Env, Paths};
use rycast_search::Visits;
use rycast_store::{Doc, Store};

/// How often and by what query each catalog item was opened (frecency).
const USAGE: Doc<Visits> = Doc::new("usage");
/// The user's aliases.
const ALIASES: Doc<Aliases> = Doc::new("aliases");
/// The items pinned to the top of root search, in order.
const FAVORITES: Doc<Favorites> = Doc::new("favorites");

use crate::App;
use crate::catalog::apps::ScanResult;
use crate::catalog::icons::Icons;

pub static CORE: Slot<Core> = Slot::new();

/// What background threads send the UI thread. Drained in [`poll`].
pub enum Msg {
    /// An app scan finished.
    Scanned(ScanResult),
    /// An icon finished loading: (icon file, RGBA width, height, bytes), or `None` when it has none.
    Icon(std::path::PathBuf, Option<(u32, u32, Vec<u8>)>),
    /// The app that was frontmost when the launcher opened.
    Frontmost(Option<(i32, String)>),
    /// A plugin-facing engine event (clipboard change, a text trigger fired, a service result
    /// that needs the UI thread).
    Engine(crate::plugin_host::engines::EngineEvent),
    /// A `rycast <command>` from the control socket, answered on this thread.
    /// A control command, and who sent it.
    Control(rycast_control::Command, rycast_control::transport::Responder, crate::shell::actions::LaunchType),
    /// The login item's OS call finished.
    Login(crate::surfaces::settings::login::Event),
    /// The camera started, handed over a still, or kept a photo.
    Camera(rycast_feature_camera::Event),
    /// Root search's file lookup finished.
    Files(rycast_feature_file_search::Event),
    /// An image URL finished downloading.
    Image(crate::images::download::Landed),
    /// Quick Look read the file it previews.
    Preview(std::path::PathBuf, crate::launcher::peek::Content),
    /// Quick AI: the service was found, a request finished, a session event, the tool bridge.
    Ai(rycast_feature_quick_ai::machine::Event),
    /// A theme file was added, changed or removed.
    Themes(crate::theme::Found),
    /// The Hyper Key started (or couldn't), or Accessibility was granted.
    HyperKey(rycast_feature_hyper_key::Event),
    /// A diagnostic capture was written, or failed.
    Diag(crate::shell::diag::Saved),
}

/// A mailbox the UI thread drains on its frame clock; senders wake the window.
#[derive(Clone, Default)]
pub struct Inbox {
    queue: Arc<Mutex<Vec<Msg>>>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl Inbox {
    pub fn send(&self, msg: Msg) {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner).push(msg);
        if let Some(w) = self.waker.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            w();
        }
    }

    fn take(&self) -> Vec<Msg> {
        std::mem::take(&mut *self.queue.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn set_waker(&self, waker: Waker) {
        *self.waker.lock().unwrap_or_else(PoisonError::into_inner) = Some(waker);
    }
}

pub struct Core {
    pub paths: Paths,
    pub store: Store,
    pub os: Os,
    pub catalog: Catalog,
    pub inbox: Inbox,
    pub icons: Icons,
    pub images: Option<ImageCache>,
    /// The app that was frontmost when the launcher opened: paste and window commands act on it.
    pub previous_app: Option<(i32, String)>,
}

impl Default for Core {
    fn default() -> Self {
        let paths = Paths::resolve();
        // A preview run reads the user's state and changes none of it.
        let store = if crate::control::preview::previewing() { Store::read_only(paths.data.clone()) } else { Store::open(paths.data.clone()) };
        let mut visits = store.read(&USAGE);
        visits.prune(rycast_platform::wall_ms());
        let aliases = store.read(&ALIASES).clean();
        let mut catalog = Catalog::new(visits, aliases);
        *catalog.favorites_mut() = store.read(&FAVORITES).clean();
        Self {
            os: { let mut os = Os::native(Env::resolve()); os.apps = crate::shell::opens::apps(os.apps); os },
            catalog,
            icons: Icons::new(paths.cache.join("icons")),
            paths,
            store,
            inbox: Inbox::default(),
            images: None,
            previous_app: None,
        }
    }
}

pub fn core(s: &App) -> &Core {
    s.kernel.slots.get(&CORE)
}

pub fn core_mut(s: &mut App) -> &mut Core {
    s.kernel.slots.get_mut(&CORE)
}

/// Runs once per window, with the frame clock's waker.
pub fn setup(s: &mut App, waker: Waker) {
    let c = core_mut(s);
    c.inbox.set_waker(waker.clone());
    c.images = Some(ImageCache::new(waker.clone()));
    // Camera frames arrive on the camera's thread: each one wakes the window to draw it.
    crate::surfaces::camera::state(s).surface.set_waker(waker.clone());
    s.plugins.set_waker(waker);
    // The first scan runs at startup too: on a first launch there is no snapshot yet.
    crate::catalog::apps::request(s);
    crate::theme::watch(s);
    crate::plugin_host::stored::watch(s);
    // Commands can reach the UI thread now.
    crate::control::window_ready(&core(s).inbox);
    if crate::control::live() {
        // Hotkeys fire while the launcher is hidden: App Nap would make them lag (`rycast_os::nap`).
        rycast_os::nap::stay_responsive();
        crate::surfaces::hyper_key::start(s);
    }
}

/// The frame-clock poll: drains the inbox, then the plugins. Returns whether to redraw.
pub fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let mut redraw = false;
    for msg in core(s).inbox.take() {
        redraw = true;
        match msg {
            Msg::Scanned(result) => crate::catalog::apps::finished(s, result),
            Msg::Preview(path, content) => crate::launcher::peek::landed(s, path, content),
            Msg::Icon(path, rgba) => {
                let c = core_mut(s);
                let image = match (rgba, &c.images) {
                    (Some((w, h, bytes)), Some(cache)) => Some(cache.rgba(w, h, bytes)),
                    _ => None,
                };
                c.icons.landed(path, image);
            }
            Msg::Frontmost(app) => core_mut(s).previous_app = app,
            Msg::Engine(ev) => crate::plugin_host::engines::handle(s, ev, tx),
            Msg::Control(command, responder, from) => crate::control::handle(s, command, responder, from, tx),
            Msg::Login(ev) => crate::surfaces::settings::login::dispatch(s, ev),
            Msg::Camera(ev) => rycast_feature_camera::dispatch(s, ev),
            Msg::Files(ev) => rycast_feature_file_search::dispatch(s, ev),
            Msg::Ai(ev) => {
                // The answer's lines that come and go fade like anything a key brings.
                if rycast_feature_quick_ai::dispatch_shaped(s, ev) {
                    tx.animated();
                }
            }
            Msg::Image(done) => crate::images::download::landed(s, done),
            Msg::Themes(found) => crate::theme::landed(s, found),
            Msg::HyperKey(ev) => rycast_feature_hyper_key::send(s, ev),
            Msg::Diag(done) => crate::shell::diag::saved(s, done, tx),
        }
    }
    redraw |= crate::plugin_host::poll(s, now, tx);
    // After the plugins publish their commands, so a preview's view can be run.
    redraw |= crate::control::preview::poll(s, tx);
    redraw |= crate::shell::hotkeys::poll(s);
    redraw |= crate::shell::diag::poll(tx);
    redraw |= crate::launcher::quick::tick(s, now, tx);
    crate::theme::sync_fonts(s, tx);
    redraw
}

/// Saves usage, aliases and favorites (off the UI thread).
pub fn save_catalog(c: &Core) {
    c.store.write(&USAGE, c.catalog.visits());
    c.store.write(&ALIASES, c.catalog.aliases());
    c.store.write(&FAVORITES, c.catalog.favorites());
}
