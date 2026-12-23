//! Plugins' `BloodType.Run(command, args)`: which commands a plugin may send ([`allowed`]), and the
//! TypeScript that types them, generated into `plugins/bloodtype.d.ts` by `rycast-plugin-spec` from
//! the protocol's own types (`ts-rs`) and [`crate::table::COMMANDS`].

use std::collections::BTreeMap;
use std::fmt::Write as _;

use ts_rs::{TS, TypeVisitor};

use crate::proto::{Command, Policy, Reply};
use crate::table::{COMMANDS, Def};

/// The row for `name`, when plugins may send it (read, or act with the `bloodtype` permission).
pub fn allowed(name: &str) -> Option<&'static Def> {
    COMMANDS.iter().find(|d| d.name == name && d.plugin != Policy::Hidden)
}

/// Every command plugins may send.
pub fn offered() -> impl Iterator<Item = &'static Def> {
    COMMANDS.iter().filter(|d| d.plugin != Policy::Hidden)
}

/// Collects every named type a type reaches, with its declaration, by name: ts-rs visits
/// dependencies in an order that can differ between builds, and the generated file must not.
#[derive(Default)]
struct Decls {
    out: BTreeMap<String, String>,
}

impl TypeVisitor for Decls {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        // Built-in types (strings, numbers, lists, maps) have nowhere to be declared.
        if T::output_path().is_none() {
            return;
        }
        if let std::collections::btree_map::Entry::Vacant(slot) = self.out.entry(T::ident()) {
            slot.insert(T::decl());
            T::visit_dependencies(self);
        }
    }
}

/// The `BloodType` namespace for `plugins/bloodtype.d.ts`: the protocol's types, and `Commands`, the
/// arguments and reply of every command a plugin may send.
pub fn declarations() -> String {
    let mut d = Decls::default();
    d.visit::<Command>();
    d.visit::<Reply>();
    let mut s = String::from("/** Blood Type's own commands, as `BloodType.Run` takes them (generated from crates/rycast-control's command table). */\ndeclare namespace BloodType {\n");
    for decl in d.out.values() {
        writeln!(s, "    {}", crate::names::blood_type(decl).replace('\n', "\n    ")).ok();
    }
    s.push_str("    /** A command's arguments. */\n    type Args<C extends string> = Omit<Extract<Command, { command: C }>, \"command\">;\n");
    s.push_str("    /** Every command a plugin may send. Those that change something need `bloodtype` in `permissions`. */\n    interface Commands {\n");
    for def in offered() {
        let replies = def.reply.iter().map(|r| format!("{{ reply: {r:?} }}")).collect::<Vec<_>>().join(" | ");
        let need = match def.plugin {
            Policy::Act => "Needs `bloodtype` in `permissions`.",
            _ => "Only reads: needs no permission.",
        };
        writeln!(s, "        /** {} {need} */\n        {:?}: {{ args: Args<{:?}>; reply: Extract<Reply, {replies}> }};", sentence(&crate::names::about(def.name, def.about)), def.name, def.name).ok();
    }
    s.push_str("    }\n    /** A command a plugin may send. */\n    type Name = keyof Commands;\n}\n");
    s
}

/// The "Blood Type commands" section of the API docs.
pub fn markdown() -> String {
    let mut s = String::from("| Command | Needs | Replies | What it does |\n|---|---|---|---|\n");
    for def in offered() {
        let replies = def.reply.iter().map(|r| format!("`{r}`")).collect::<Vec<_>>().join(", ");
        writeln!(s, "| `{}` | {} | {replies} | {} |", def.name, need(def), sentence(&crate::names::about(def.name, def.about)).replace('|', "\\|")).ok();
    }
    s
}

fn need(def: &Def) -> &'static str {
    match def.plugin {
        Policy::Act => "`bloodtype`",
        _ => "nothing",
    }
}

/// The CLI's lowercase line as a sentence.
fn sentence(about: &str) -> String {
    let mut cs = about.chars();
    cs.next().map(|c| c.to_uppercase().collect::<String>() + cs.as_str() + ".").unwrap_or_default()
}
