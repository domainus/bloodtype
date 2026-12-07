//! [`PluginHost`]: loads plugins into sandboxed Psychoscript VMs and keeps what they contribute.

use std::cell::RefCell;
use std::rc::Rc;

use rune_psychoscript::bridge::{DirectArgs, HostCtx, Val};
use rune_psychoscript::{JsError, JsFn, JsResult, Script, ScriptOptions};

use crate::{PluginError, PluginSource};

/// A command a plugin added with `ctx.AddCommand`.
pub struct PluginCommand {
    /// `<plugin id>.<command id>`.
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub keywords: Vec<String>,
    run: JsFn,
}

type Commands = Rc<RefCell<Vec<PluginCommand>>>;

struct Loaded {
    source: PluginSource,
    script: Script,
    commands: Commands,
}

/// Every loaded plugin, in load order. A later plugin with an id already loaded replaces it.
#[derive(Default)]
pub struct PluginHost {
    plugins: Vec<Loaded>,
    errors: Vec<PluginError>,
    waker: Option<rune::Waker>,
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
            let message = format!(
                "targets contract {}, this host implements {}",
                source.manifest.contract,
                rycast_plugin_spec::CONTRACT
            );
            self.errors.push(PluginError { plugin: id, message });
            return;
        }
        match start(&source) {
            Ok((script, commands)) => {
                if let Some(w) = &self.waker {
                    script.set_waker(w.clone());
                }
                self.plugins.push(Loaded { source, script, commands });
            }
            Err(message) => self.errors.push(PluginError { plugin: id, message }),
        }
    }

    /// Records errors found before loading (a manifest that didn't parse, say).
    pub fn record_errors(&mut self, errors: impl IntoIterator<Item = PluginError>) {
        self.errors.extend(errors);
    }

    /// Wakes the app when a plugin's timer or Promise needs a [`Self::poll`].
    pub fn set_waker(&mut self, waker: rune::Waker) {
        for p in &self.plugins {
            p.script.set_waker(waker.clone());
        }
        self.waker = Some(waker);
    }

    /// Runs every plugin's due tasks and timers. Call it from the app's per-frame poll; returns
    /// whether anything wants a redraw.
    pub fn poll(&self, now: f64, tx: &mut rune::Tx) -> bool {
        self.plugins.iter().fold(false, |redraw, p| p.script.poll(now, tx) | redraw)
    }

    /// Calls `f` with every command of every loaded plugin.
    pub fn for_each_command(&self, mut f: impl FnMut(&PluginCommand)) {
        for p in &self.plugins {
            for c in p.commands.borrow().iter() {
                f(c);
            }
        }
    }

    /// Runs the command with the given full id. A command that returns a Promise settles in
    /// later [`Self::poll`]s.
    pub fn run(&self, id: &str) -> Result<(), PluginError> {
        let plugin_id = id.split_once('.').map_or(id, |(p, _)| p);
        let err = |message: String| PluginError { plugin: plugin_id.to_owned(), message };
        let plugin = self.plugins.iter().find(|p| p.source.manifest.id == plugin_id).ok_or_else(|| err("not loaded".into()))?;
        let commands = plugin.commands.borrow();
        let cmd = commands.iter().find(|c| c.id == id).ok_or_else(|| err(format!("no command `{id}`")))?;
        plugin
            .script
            .with_ctx(|ctx| {
                let f = cmd.run.val(ctx);
                ctx.call_fn_val(f, Val::Undefined, &[]).map(|_| ()).map_err(|e| ctx.format_val(e))
            })
            .unwrap_or_else(|| Err("the plugin is not running".into()))
            .map_err(err)
    }

    /// Errors from loading plugins, for the shell to show.
    pub fn errors(&self) -> &[PluginError] {
        &self.errors
    }
}

/// Creates the plugin's VM. Its entry module runs, then `start` calls the plugin's setup.
fn start(source: &PluginSource) -> Result<(Script, Commands), String> {
    let id = source.manifest.id.clone();
    let commands: Commands = Rc::default();
    let sources = source.sources().map_err(|e| e.to_string())?;
    let on_start = {
        let (id, commands) = (id.clone(), commands.clone());
        move |ctx: &mut HostCtx<'_>, module: Val, _vm: u64| setup(ctx, module, &id, &commands)
    };
    let log_id = id.clone();
    let options = ScriptOptions::new()
        .setup(crate::module::register)
        .start(on_start)
        .on_log(move |_, line| eprintln!("[plugin {log_id}] {line}"));
    let script = Script::with_options(&id, sources, options);
    match script.error() {
        Some(e) => Err(e.to_string()),
        None => Ok((script, commands)),
    }
}

/// Checks the entry's export and calls its setup with a fresh `ctx`. Runs again on a hot reload,
/// so it starts from an empty command list.
fn setup(ctx: &mut HostCtx<'_>, module: Val, id: &str, commands: &Commands) -> JsResult<()> {
    commands.borrow_mut().clear();
    let kind = ctx.obj_get_str(module, "__kind").and_then(|v| ctx.as_str(v));
    if kind.as_deref() != Some("launcher") {
        return Err(JsError::runtime("the entry module must export plugin.defineLauncher(function(ctx) { ... })"));
    }
    let setup_fn = ctx.obj_get_str(module, "__setup").ok_or_else(|| JsError::runtime("defineLauncher lost its setup"))?;
    let plugin_ctx = context(ctx, id, commands);
    ctx.call_fn_val(setup_fn, Val::Undefined, &[plugin_ctx]).map(|_| ()).map_err(|e| JsError::runtime(ctx.format_val(e)))
}

/// The `ctx` a plugin's setup receives: `id`, `contract`, `GetService` and every `Add*`.
fn context(ctx: &mut HostCtx<'_>, id: &str, commands: &Commands) -> Val {
    let obj = ctx.new_object(4);
    let id_val = ctx.new_str(id);
    ctx.obj_set_str(obj, "id", id_val);
    let contract = ctx.new_str(rycast_plugin_spec::CONTRACT);
    ctx.obj_set_str(obj, "contract", contract);

    let services = ctx.new_object(1);
    let log = ctx.new_object(2);
    for (name, prefix) in [("Info", ""), ("Warn", "warning: ")] {
        let tag = id.to_owned();
        let f = ctx.new_local_fn(name, move |ctx, args: DirectArgs<'_>| {
            let v = args.get(0);
            let msg = ctx.as_str(v).unwrap_or_else(|| ctx.format_val(v));
            eprintln!("[plugin {tag}] {prefix}{msg}");
            Ok(Val::Undefined)
        });
        ctx.obj_set_str(log, name, f);
    }
    ctx.obj_set_str(services, "Log", log);
    let services = ctx.pin_val(services);
    let get_service = ctx.new_local_fn("GetService", move |ctx, args: DirectArgs<'_>| {
        let name = ctx.as_str(args.get(0)).unwrap_or_default();
        let all = ctx.get_val(services);
        ctx.obj_get_str(all, &name).ok_or_else(|| ctx.error(&format!("no service `{name}`")))
    });
    ctx.obj_set_str(obj, "GetService", get_service);

    let (plugin, commands) = (id.to_owned(), commands.clone());
    let add_command = ctx.new_local_fn("AddCommand", move |ctx, args: DirectArgs<'_>| {
        add_command(ctx, args.get(0), &plugin, &commands).map(|()| Val::Undefined).map_err(|e| e.to_val(ctx))
    });
    ctx.obj_set_str(obj, "AddCommand", add_command);
    obj
}

fn add_command(ctx: &mut HostCtx<'_>, spec: Val, plugin: &str, commands: &Commands) -> JsResult<()> {
    let text = |ctx: &mut HostCtx<'_>, key: &str| ctx.obj_get_str(spec, key).and_then(|v| ctx.as_str(v));
    let local = text(ctx, "id").ok_or_else(|| JsError::runtime("AddCommand: `id` must be a string"))?;
    let title = text(ctx, "title").ok_or_else(|| JsError::runtime("AddCommand: `title` must be a string"))?;
    let subtitle = text(ctx, "subtitle");
    let mut keywords = Vec::new();
    if let Some(list) = ctx.obj_get_str(spec, "keywords") {
        for i in 0..ctx.array_len(list).unwrap_or(0) {
            if let Some(word) = ctx.array_get(list, i).and_then(|v| ctx.as_str(v)) {
                keywords.push(word);
            }
        }
    }
    let run = ctx
        .obj_get_str(spec, "run")
        .and_then(|v| JsFn::pin(ctx, v))
        .ok_or_else(|| JsError::runtime("AddCommand: `run` must be a function"))?;
    let full = format!("{plugin}.{local}");
    let mut list = commands.borrow_mut();
    if list.iter().any(|c| c.id == full) {
        return Err(JsError::runtime(format!("AddCommand: `{local}` added twice")));
    }
    list.push(PluginCommand { id: full, title, subtitle, keywords, run });
    Ok(())
}
