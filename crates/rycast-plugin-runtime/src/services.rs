//! Services: the objects `ctx.GetService(name)` returns, built generically from the contract.
//! Each method forwards to the host's [`Services`] implementation, after the permission check the
//! runtime can do alone (is the permission in `plugin.toml` at all?). Whether the user granted it
//! is the host's call: it may ask first.

use std::rc::Rc;

use rune_psychoscript::bridge::{DirectArgs, HostCtx, Val};
use rune_psychoscript::{Completer, Data};
use rycast_plugin_spec::{Manifest, ServiceSpec};

/// One service call from a plugin.
#[derive(Clone, Debug)]
pub struct Call {
    pub plugin: String,
    pub service: String,
    pub method: String,
    pub args: Vec<Data>,
    /// The permission the contract says this method needs, if any.
    pub permission: Option<String>,
}

/// What the host implements: the engines behind every service.
pub trait Services {
    /// A synchronous method (`Store.Get`): answer now, without blocking on I/O.
    fn call_sync(&self, call: Call) -> Result<Data, String>;
    /// An asynchronous method: settle `done` from any thread, now or later.
    fn call(&self, call: Call, done: Completer);
}

/// The service object for `spec`, or `undefined` when the manifest lists none of the
/// permissions its methods need.
pub(crate) fn object(ctx: &mut HostCtx<'_>, manifest: &Manifest, spec: &ServiceSpec, host: &Rc<dyn Services>) -> Val {
    let needs: Vec<&str> = spec.methods.iter().filter_map(|m| m.permission.as_deref()).collect();
    if !needs.is_empty() && spec.methods.iter().all(|m| m.permission.is_some()) && !needs.iter().any(|p| manifest.declares(p)) {
        return Val::Undefined;
    }
    let obj = ctx.new_object(spec.methods.len());
    for m in &spec.methods {
        let declared = m.permission.as_deref().is_none_or(|p| manifest.declares(p));
        let base = Call {
            plugin: manifest.id.clone(),
            service: spec.name.clone(),
            method: m.name.clone(),
            args: Vec::new(),
            permission: m.permission.clone(),
        };
        let host = host.clone();
        let f = if m.sync {
            ctx.new_local_fn(&m.name, move |ctx, args: DirectArgs<'_>| {
                let call = Call { args: data_args(ctx, &args), ..base.clone() };
                match host.call_sync(call) {
                    Ok(d) => Ok(d.to_val(ctx)),
                    Err(e) => Err(ctx.error(&e)),
                }
            })
        } else {
            ctx.async_fn(&m.name, move |ctx, args: DirectArgs<'_>, done| {
                if !declared {
                    let p = base.permission.as_deref().unwrap_or_default();
                    let p = if p == "net" { "net:<host>" } else { p };
                    done.reject(format!("{}.{} needs `{p}` in plugin.toml's permissions", base.service, base.method));
                    return Ok(());
                }
                host.call(Call { args: data_args(ctx, &args), ..base.clone() }, done);
                Ok(())
            })
        };
        ctx.obj_set_str(obj, &m.name, f);
    }
    obj
}

fn data_args(ctx: &HostCtx<'_>, args: &DirectArgs<'_>) -> Vec<Data> {
    (0..args.len()).map(|i| Data::from_val(ctx, args.get(i))).collect()
}
