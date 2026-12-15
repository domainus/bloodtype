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
    /// This window, to place and show it and to register global hotkeys.
    pub me: Option<AppHandle<App>>,
}

impl App {
    /// Builds the kernel, loads plugins and the last app snapshot (so the first frame already
    /// lists apps), and the user's hotkeys.
    pub fn new(me: Option<AppHandle<App>>) -> Self {
        let mut kernel = crate::kernel::build();
        let paths = kernel.slots.get(&crate::shell::core::CORE).paths.clone();
        let plugins = crate::plugin_host::load(&mut kernel, &paths);
        let mut app = Self { kernel, plugins, launcher: Launcher::default(), me };
        crate::catalog::publish_commands(&mut app);
        crate::catalog::apps::load_snapshot(&mut app);
        crate::shell::hotkeys::load(&mut app);
        crate::surfaces::quick_ai::load(&mut app);
        crate::theme::load(&mut app);
        crate::surfaces::welcome::load(&mut app);
        crate::surfaces::hyper_key::load(&mut app);
        crate::surfaces::window_position::load(&mut app);
        app
    }
}
