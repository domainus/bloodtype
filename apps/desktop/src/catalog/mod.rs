//! The launcher's item sources: installed apps (`apps`), their icons (`icons`), and the
//! catalog slices built from the kernel's and plugins' commands.

pub mod apps;
pub mod icons;

use rycast_catalog::{Icon, Item, Kind};

use crate::App;
use crate::shell::core::core_mut;

/// Republishes the built-in commands as the `commands` slice.
pub fn publish_commands(s: &mut App) {
    let items: Vec<Item> = s
        .kernel
        .commands
        .iter()
        .map(|c| {
            let mut item = Item::new(crate::shell::actions::ActionId::Command(c.id.to_owned()).to_string(), c.title, Kind::Command);
            item.subtitle = Some("Rycast".into());
            item.keywords = c.keywords.iter().map(|k| (*k).to_owned()).collect();
            item.icon = Icon::Glyph(c.glyph.to_owned());
            item
        })
        .collect();
    core_mut(s).catalog.set("commands", items);
}
