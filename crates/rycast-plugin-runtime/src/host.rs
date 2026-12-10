//! [`PluginHost`]: loads plugins into sandboxed Psychoscript VMs, keeps what they contribute, and
//! calls their functions with results that arrive later ([`PluginHost::invoke`] and
//! [`PluginHost::take_results`]), since any of them may return a Promise.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rune_psychoscript::bridge::{DirectArgs, HostCtx, Val};
use rune_psychoscript::{Data, JsError, JsFn, JsResult, Script, ScriptOptions};

use crate::context::Shared;
use crate::contribs::{Contribs, Snapshot, Target};
use crate::services::Services;
use crate::{PluginError, PluginSource};

/// Identifies one [`PluginHost::invoke`]; its result comes back with the same id.
pub type CallId = u64;

/// Finished calls: (call, its value or the error text).
type Results = Rc<RefCell<Vec<(CallId, Result<Data, String>)>>>;

/// Wraps a call's return value: a Promise settles later, anything else at once.
const SETTLE: &str = r#"
return function(value, id, done) {
  if (value && typeof value.then === "function") {
    value.then(function(v) { done(id, true, v); }, function(e) { done(id, false, String(e && e.stack ? e.stack : e)); });
  } else {
    done(id, true, value);
  }
};
"#;

struct Loaded {
    source: PluginSource,
    script: Script,
    contribs: Rc<RefCell<Contribs>>,
    settle: Rc<RefCell<Option<JsFn>>>,
}

/// Every loaded plugin, in load order. A later plugin with an id already loaded replaces it.
pub struct PluginHost {
    plugins: Vec<Loaded>,
    errors: Vec<PluginError>,
    waker: Option<rune::Waker>,
    services: Rc<dyn Services>,
    revision: Rc<Cell<u64>>,
    results: Results,
    next_call: Cell<CallId>,
}

impl PluginHost {
    pub fn new(services: Rc<dyn Services>) -> Self {
        Self {
            plugins: Vec::new(),
            errors: Vec::new(),
            waker: None,
            services,
            revision: Rc::default(),
            results: Rc::default(),
            next_call: Cell::new(1),
        }
    }

    /// Moves whenever any plugin's contributions change (load, reload, a later `Add*`).
    pub fn revision(&self) -> u64 {
        self.revision.get()
    }

    /// Loads `source`, replacing a plugin already loaded with the same id (a reload).
    pub fn load(&mut self, source: PluginSource) {
        let id = source.manifest.id.clone();
        self.plugins.retain(|p| p.source.manifest.id != id);
        self.errors.retain(|e| e.plugin != id);
        self.revision.set(self.revision.get().wrapping_add(1));
        if !source.manifest.compatible() {
            let message = format!("targets contract {}, this host implements {}", source.manifest.contract, rycast_plugin_spec::CONTRACT);
            self.errors.push(PluginError { plugin: id, message });
            return;
        }
        let shared = Shared {
            manifest: Rc::new(source.manifest.clone()),
            contribs: Rc::default(),
            revision: self.revision.clone(),
            services: self.services.clone(),
        };
        let settle: Rc<RefCell<Option<JsFn>>> = Rc::default();
        match start(&source, &shared, &settle, &self.results) {
            Ok(script) => {
                if let Some(w) = &self.waker {
                    script.set_waker(w.clone());
                }
                self.plugins.push(Loaded { source, script, contribs: shared.contribs, settle });
            }
            Err(message) => self.errors.push(PluginError { plugin: id, message }),
        }
    }

    /// The source of a loaded plugin.
    pub fn source(&self, id: &str) -> Option<&PluginSource> {
        self.plugins.iter().find(|p| p.source.manifest.id == id).map(|p| &p.source)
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

    /// Runs every plugin's due tasks, timers and settled host calls. Call it from the app's
    /// per-frame poll; returns whether anything wants a redraw.
    pub fn poll(&self, now: f64, tx: &mut rune::Tx) -> bool {
        self.plugins.iter().fold(false, |redraw, p| p.script.poll(now, tx) | redraw)
    }

    /// A copy of every loaded plugin's contributions, in load order.
    pub fn snapshots(&self) -> Vec<Snapshot> {
        self.plugins
            .iter()
            .map(|p| Snapshot {
                plugin: p.source.manifest.id.clone(),
                name: p.source.manifest.name.clone(),
                permissions: p.source.manifest.permissions.clone(),
                ..p.contribs.borrow().snapshot()
            })
            .collect()
    }

    /// The manifest of plugin `id`.
    pub fn manifest(&self, id: &str) -> Option<&rycast_plugin_spec::Manifest> {
        self.plugins.iter().find(|p| p.source.manifest.id == id).map(|p| &p.source.manifest)
    }

    /// Calls a plugin function with `args`. The result (a Promise's settled value, or the return
    /// value) arrives in a later [`Self::take_results`] under the returned id.
    pub fn invoke(&self, plugin: &str, target: &Target, args: Vec<Data>) -> Result<CallId, PluginError> {
        let err = |message: String| PluginError { plugin: plugin.to_owned(), message };
        let p = self.plugins.iter().find(|p| p.source.manifest.id == plugin).ok_or_else(|| err("not loaded".into()))?;
        let f = p.contribs.borrow().find(target).ok_or_else(|| err(format!("nothing to call for {target:?}")))?;
        let settle = p.settle.borrow().clone().ok_or_else(|| err("the plugin is not running".into()))?;
        let id = self.next_call.get();
        self.next_call.set(id + 1);
        let results = self.results.clone();
        // `eval_fn_with`, not `with_ctx`: it schedules what the call started (a `setTimeout`,
        // say), so a timer set inside a command fires on time instead of at the next wake.
        let settled = p.script.eval_fn_with(
            &f,
            |ctx| args.iter().map(|a| a.to_val(ctx)).collect(),
            |ctx, value| {
                let settle = settle.val(ctx);
                let done = done_fn(ctx, &results);
                let id_val = Val::num(id as f64);
                ctx.call_fn_val(settle, Val::Undefined, &[value, id_val, done]).map(drop).map_err(|e| ctx.format_val(e))
            },
        );
        match settled {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return Err(err(e)),
            Err(e) if e.message.contains("re-enter") || e.message.contains("not running") => return Err(err(e.message)),
            Err(e) => self.results.borrow_mut().push((id, Err(e.message))),
        }
        Ok(id)
    }

    /// Every call that finished since the last time.
    pub fn take_results(&self) -> Vec<(CallId, Result<Data, String>)> {
        std::mem::take(&mut *self.results.borrow_mut())
    }

    /// Errors from loading plugins, for the shell to show.
    pub fn errors(&self) -> &[PluginError] {
        &self.errors
    }
}

/// The `done(id, ok, value)` the settle helper calls.
fn done_fn(ctx: &mut HostCtx<'_>, results: &Results) -> Val {
    let results = results.clone();
    ctx.new_local_fn("done", move |ctx, args: DirectArgs<'_>| {
        let id = args.get(0).as_f64().unwrap_or(0.0) as CallId;
        let ok = args.get(1).as_bool().unwrap_or(false);
        let v = args.get(2);
        let outcome = if ok { Ok(Data::from_val(ctx, v)) } else { Err(ctx.as_str(v).unwrap_or_else(|| ctx.format_val(v))) };
        results.borrow_mut().push((id, outcome));
        Ok(Val::Undefined)
    })
}

/// Creates the plugin's VM. Its entry module runs, then `start` calls the plugin's setup.
fn start(source: &PluginSource, shared: &Shared, settle: &Rc<RefCell<Option<JsFn>>>, _results: &Results) -> Result<Script, String> {
    let id = source.manifest.id.clone();
    let sources = source.sources().map_err(|e| e.to_string())?;
    let on_start = {
        let (shared, settle) = (shared.clone(), settle.clone());
        move |ctx: &mut HostCtx<'_>, module: Val, _vm: u64| setup(ctx, module, &shared, &settle)
    };
    let log_id = id.clone();
    let options = ScriptOptions::new()
        .setup(crate::module::register)
        .start(on_start)
        .on_log(move |_, line| eprintln!("[plugin {log_id}] {line}"));
    let script = Script::with_options(&id, sources, options);
    match script.error() {
        Some(e) => Err(e.to_string()),
        None => Ok(script),
    }
}

/// Checks the entry's export and calls its setup with a fresh `ctx`. Runs again on a hot reload,
/// so it starts from no contributions.
fn setup(ctx: &mut HostCtx<'_>, module: Val, shared: &Shared, settle: &Rc<RefCell<Option<JsFn>>>) -> JsResult<()> {
    shared.contribs.borrow_mut().clear();
    let helper = ctx.eval_module(SETTLE, "=@rycast/settle").map_err(|e| JsError::runtime(ctx.format_val(e)))?;
    *settle.borrow_mut() = JsFn::pin(ctx, helper);
    let kind = ctx.obj_get_str(module, "__kind").and_then(|v| ctx.as_str(v));
    if kind.as_deref() != Some("launcher") {
        return Err(JsError::runtime("the entry module must export plugin.defineLauncher(function(ctx) { ... })"));
    }
    let setup_fn = ctx.obj_get_str(module, "__setup").ok_or_else(|| JsError::runtime("defineLauncher lost its setup"))?;
    let plugin_ctx = crate::context::build(ctx, shared);
    let r = ctx.call_fn_val(setup_fn, Val::Undefined, &[plugin_ctx]).map(|_| ()).map_err(|e| JsError::runtime(ctx.format_val(e)));
    shared.revision.set(shared.revision.get().wrapping_add(1));
    r
}
