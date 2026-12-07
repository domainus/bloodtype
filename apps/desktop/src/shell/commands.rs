//! The shell's own launcher commands.

use rycast_kernel::{CommandEntry, Feature, KernelBuilder};

use crate::App;

pub struct ShellFeature;

impl Feature<App> for ShellFeature {
    fn id(&self) -> &'static str {
        "shell"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.add_command(CommandEntry::new("shell.reload-plugins", "Reload Plugins", |s: &mut App, _| {
            s.plugins = crate::plugin_host::load(&rycast_platform::Paths::resolve());
        }).keywords(&["javascript", "refresh"]));
        b.add_command(CommandEntry::new("shell.quit", "Quit Rycast", |_, tx| tx.quit()).keywords(&["exit"]));
    }
}
