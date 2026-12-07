//! [`PluginHost`]: loads plugins into sandboxed Luau VMs and keeps what they contribute.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Function, Lua, Table, Value};

use crate::{PluginError, PluginSource};

/// A command a plugin added with `ctx:AddCommand`.
pub struct PluginCommand {
    /// `<plugin id>.<command id>`.
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub keywords: Vec<String>,
    run: Function,
}

struct Loaded {
    source: PluginSource,
    // Kept alive for as long as the plugin is loaded: its functions live in this VM.
    _lua: Lua,
    commands: Vec<PluginCommand>,
}

/// Every loaded plugin, in load order. Plugins later in the list do not shadow earlier ones:
/// a duplicate id is an error.
#[derive(Default)]
pub struct PluginHost {
    plugins: Vec<Loaded>,
    errors: Vec<PluginError>,
}

impl PluginHost {
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads `source`, replacing a plugin already loaded with the same id (a reload).
    pub fn load(&mut self, source: PluginSource) {
        let id = source.manifest.id.clone();
        self.plugins.retain(|p| p.source.manifest.id != id);
        self.errors.retain(|e| e.plugin != id);
        if !source.manifest.compatible() {
            self.errors.push(PluginError {
                plugin: id,
                message: format!(
                    "targets contract {}, this host implements {}",
                    source.manifest.contract,
                    rycast_plugin_spec::CONTRACT
                ),
            });
            return;
        }
        match start(&source) {
            Ok((lua, commands)) => self.plugins.push(Loaded { source, _lua: lua, commands }),
            Err(e) => self.errors.push(PluginError { plugin: id, message: e.to_string() }),
        }
    }

    /// Records errors found before loading (a manifest that didn't parse, say).
    pub fn record_errors(&mut self, errors: impl IntoIterator<Item = PluginError>) {
        self.errors.extend(errors);
    }

    /// Every command of every loaded plugin.
    pub fn commands(&self) -> impl Iterator<Item = &PluginCommand> {
        self.plugins.iter().flat_map(|p| p.commands.iter())
    }

    /// Runs the command with the given full id.
    pub fn run(&self, id: &str) -> Result<(), PluginError> {
        let plugin = id.split_once('.').map_or(id, |(p, _)| p);
        let cmd = self.commands().find(|c| c.id == id).ok_or_else(|| PluginError {
            plugin: plugin.to_owned(),
            message: format!("no command `{id}`"),
        })?;
        cmd.run.call::<()>(()).map_err(|e| PluginError { plugin: plugin.to_owned(), message: e.to_string() })
    }

    /// Errors from loading or running plugins, for the shell to show.
    pub fn errors(&self) -> &[PluginError] {
        &self.errors
    }
}

/// Creates the plugin's VM, runs its entry module and its setup function.
fn start(source: &PluginSource) -> mlua::Result<(Lua, Vec<PluginCommand>)> {
    let lua = Lua::new();
    let id = source.manifest.id.clone();
    install_require(&lua, source.clone())?;
    lua.sandbox(true)?;

    let entry_path = source.manifest.entry().to_owned();
    let entry = source
        .read(&entry_path)
        .ok_or_else(|| mlua::Error::runtime(format!("entry `{entry_path}` not found")))?;
    let definition: Table = lua.load(entry).set_name(format!("@{id}/{entry_path}")).eval()?;
    if definition.get::<String>("kind")? != "launcher" {
        return Err(mlua::Error::runtime("the entry module must return plugin.defineLauncher(...)"));
    }
    let setup: Function = definition.get("setup")?;

    let commands = Rc::new(RefCell::new(Vec::new()));
    let ctx = context(&lua, &id, commands.clone())?;
    setup.call::<()>(ctx)?;
    let commands = commands.take();
    Ok((lua, commands))
}

/// The `ctx` a plugin's setup function receives: `GetService` and every `Add*` contribution.
fn context(lua: &Lua, id: &str, commands: Rc<RefCell<Vec<PluginCommand>>>) -> mlua::Result<Table> {
    let ctx = lua.create_table()?;

    let log = lua.create_table()?;
    let tag = id.to_owned();
    log.set("Info", lua.create_function(move |_, (_, msg): (Value, String)| {
        eprintln!("[plugin {tag}] {msg}");
        Ok(())
    })?)?;
    let tag = id.to_owned();
    log.set("Warn", lua.create_function(move |_, (_, msg): (Value, String)| {
        eprintln!("[plugin {tag}] warning: {msg}");
        Ok(())
    })?)?;
    let services = lua.create_table()?;
    services.set("Log", log)?;
    ctx.set("GetService", lua.create_function(move |_, (_, name): (Value, String)| {
        services.get::<Option<Table>>(name.as_str())?.ok_or_else(|| mlua::Error::runtime(format!("no service `{name}`")))
    })?)?;

    let plugin = id.to_owned();
    ctx.set("AddCommand", lua.create_function(move |_, (_, spec): (Value, Table)| {
        let local: String = spec.get("id")?;
        let full = format!("{plugin}.{local}");
        let mut list = commands.borrow_mut();
        if list.iter().any(|c| c.id == full) {
            return Err(mlua::Error::runtime(format!("command `{local}` added twice")));
        }
        list.push(PluginCommand {
            id: full,
            title: spec.get("title")?,
            subtitle: spec.get("subtitle")?,
            keywords: spec.get::<Option<Vec<String>>>("keywords")?.unwrap_or_default(),
            run: spec.get("run")?,
        });
        Ok(())
    })?)?;
    Ok(ctx)
}

/// Replaces `require` with the host's resolver (see the crate docs). Modules are cached per VM.
fn install_require(lua: &Lua, source: PluginSource) -> mlua::Result<()> {
    let cache = lua.create_table()?;
    let require = lua.create_function(move |lua, name: String| {
        if let Some(v) = cache.get::<Option<Value>>(name.as_str())? {
            return Ok(v);
        }
        let (chunk, src) = if let Some(module) = name.strip_prefix("@rycast/") {
            match module {
                "plugin" => (format!("@rycast/{module}"), rycast_plugin_spec::PLUGIN_MODULE.to_owned()),
                _ => return Err(mlua::Error::runtime(format!("no host module `{name}`"))),
            }
        } else if let Some(rel) = name.strip_prefix("@self/") {
            let file = format!("{rel}.luau");
            let src = source.read(&file).ok_or_else(|| mlua::Error::runtime(format!("module `{name}` not found")))?;
            (format!("@{}/{file}", source.manifest.id), src)
        } else {
            return Err(mlua::Error::runtime(format!("require `{name}`: use `@rycast/<module>` or `@self/<path>`")));
        };
        let value: Value = lua.load(src).set_name(chunk).eval()?;
        cache.set(name.as_str(), value.clone())?;
        Ok(value)
    })?;
    lua.globals().set("require", require)
}
