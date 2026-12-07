//! [`App`]: the launcher window's state. Keep it small: feature state goes in
//! `kernel.slots` (`scripts/arch-check.sh` caps the field count).

use rune::AppHandle;
use rycast_kernel::Kernel;
use rycast_plugin_runtime::PluginHost;

use crate::launcher::Launcher;

pub struct App {
    pub kernel: Kernel<App>,
    pub plugins: PluginHost,
    pub launcher: Launcher,
    /// This window, to place and show it from the global shortcut.
    pub me: Option<AppHandle<App>>,
}

impl App {
    pub fn new(me: Option<AppHandle<App>>) -> Self {
        let paths = rycast_platform::Paths::resolve();
        Self { kernel: crate::kernel::build(), plugins: crate::plugin_host::load(&paths), launcher: Launcher::default(), me }
    }
}
