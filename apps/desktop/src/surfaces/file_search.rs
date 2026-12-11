//! Desktop adapter for `rycast-feature-file-search`: its kernel slot and host impl.

use std::path::PathBuf;

use rycast_feature_file_search::{FileSearchHost, FileState, PLUGIN, Post};
use rycast_kernel::{Feature, KernelBuilder, Slot};
use serde_json::Value as Json;

use crate::App;
use crate::shell::core::{Msg, core};

pub static FILES: Slot<FileState> = Slot::new();

pub struct FilesFeature;

impl Feature<App> for FilesFeature {
    fn id(&self) -> &'static str {
        "files"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&FILES);
    }
}

impl FileSearchHost for App {
    fn file_search(&self) -> &FileState {
        self.kernel.slots.get(&FILES)
    }

    fn file_search_mut(&mut self) -> &mut FileState {
        self.kernel.slots.get_mut(&FILES)
    }

    fn home(&self) -> Option<PathBuf> {
        core(self).os.env.home.clone()
    }

    fn pref(&self, id: &str) -> Option<Json> {
        crate::plugin_host::state(self).shared.as_ref().and_then(|sh| sh.borrow().pref(PLUGIN, id))
    }

    fn post(&self) -> Post {
        let inbox = core(self).inbox.clone();
        std::sync::Arc::new(move |ev| inbox.send(Msg::Files(ev)))
    }
}
