//! Services: the objects `ctx.GetService(name)` returns, built generically from the contract.
//! Each method forwards to the host's [`Services`] implementation, after the permission check the
//! runtime can do alone (is the permission in `plugin.toml` at all?). Whether the user granted it
//! is the host's call: it may ask first.

use std::rc::Rc;

use rune_psychoscript::bridge::{DirectArgs, HostCtx, Val};
use rune_psychoscript::{Completer, Data};
use rycast_plugin_spec::{Manifest, Method};

/// One service call from a plugin. What it needs comes from [`Method::need`].
#[derive(Clone, Debug)]
pub struct Call {
    pub plugin: String,
    pub method: Method,
    pub args: Vec<Data>,
}

/// What the host implements: the engines behind every service.
pub trait Services {
    /// A synchronous method (`Store.Get`): answer now, without blocking on I/O.
    fn call_sync(&self, call: Call) -> Result<Data, String>;
    /// An asynchronous method: settle `done` from any thread, now or later.
    fn call(&self, call: Call, done: Completer);
}

/// The service object for one service's `methods`. A call to a method that needs a
/// permission the manifest doesn't list fails, naming it.
pub(crate) fn object(ctx: &mut HostCtx<'_>, manifest: &Manifest, methods: &[Method], host: &Rc<dyn Services>) -> Val {
    // A service whose permission the manifest doesn't list is still handed over, and each of
    // its calls fails naming the missing permission: clearer to whoever wrote the plugin (often
    // an agent) than an `undefined` service.
    let obj = ctx.new_object(methods.len());
    for &m in methods {
        let undeclared = m.need().filter(|n| !manifest.declares(n));
        let base = Call { plugin: manifest.id.clone(), method: m, args: Vec::new() };
        let host = host.clone();
        let f = if m.sync() {
            let undeclared = undeclared.clone();
            ctx.new_local_fn(m.name(), move |ctx, args: DirectArgs<'_>| {
                if let Some(need) = &undeclared {
                    return Err(ctx.error(&format!("{} needs `{need}` in plugin.toml's permissions", base.method)));
                }
                let call = Call { args: data_args(ctx, &args), ..base.clone() };
                match host.call_sync(call) {
                    Ok(d) => Ok(d.to_val(ctx)),
                    Err(e) => Err(ctx.error(&e)),
                }
            })
        } else {
            ctx.async_fn(m.name(), move |ctx, args: DirectArgs<'_>, done| {
                if let Some(need) = &undeclared {
                    done.reject(format!("{} needs `{need}` in plugin.toml's permissions", base.method));
                    return Ok(());
                }
                host.call(Call { args: data_args(ctx, &args), ..base.clone() }, done);
                Ok(())
            })
        };
        ctx.obj_set_str(obj, m.name(), f);
    }
    obj
}

fn data_args(ctx: &HostCtx<'_>, args: &DirectArgs<'_>) -> Vec<Data> {
    (0..args.len()).map(|i| Data::from_val(ctx, args.get(i))).collect()
}
