//! The shell's own launcher commands and its default hotkey.

use rycast_kernel::{CommandEntry, Feature, KernelBuilder};

use crate::App;
use crate::shell::actions::SUMMON;

pub struct ShellFeature;

impl Feature<App> for ShellFeature {
    fn id(&self) -> &'static str {
        "shell"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&crate::shell::core::CORE);
        b.register_slot(&crate::shell::hotkeys::HOTKEYS);
        b.register_slot(&crate::catalog::apps::SCAN);
        b.register_slot(&crate::plugin_host::PLUGINS);
        // Raycast's default too; `cmd+space` belongs to Spotlight.
        b.add_hotkey(SUMMON, "Open Rycast", "alt+space");
        b.add_command(
            CommandEntry::new("shell.reload-plugins", "Reload Plugins", |s: &mut App, _| crate::plugin_host::reload(s))
                .keywords(&["javascript", "refresh", "extensions"])
                .symbol("refresh-cw"),
        );
        b.add_command(
            CommandEntry::new("shell.rescan-apps", "Rescan Applications", |s: &mut App, _| crate::catalog::apps::request(s))
                .keywords(&["refresh", "index", "apps"])
                .symbol("layout-grid"),
        );
        // Something looks wrong: a file of the last 30 s on screen to send along (`shell::diag`).
        b.add_command(
            CommandEntry::new("diag.capture", "Save Diagnostic Capture", |s: &mut App, tx| crate::shell::diag::ask(s, None, crate::shell::diag::Answer::Launcher, tx))
                .keywords(&["bug", "glitch", "report", "rewind", "runecap"])
                .symbol("bug")
                .stays_open(),
        );
        b.add_command(CommandEntry::new("shell.quit", "Quit Rycast", |_, tx| tx.quit()).keywords(&["exit"]).symbol("power"));
    }
}
