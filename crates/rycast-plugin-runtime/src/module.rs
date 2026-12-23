//! `@bloodtype/plugin`: the module every plugin's entry starts from. Its types are generated into
//! `plugins/bloodtype.d.ts` from the contract; keep the two in step.

use rune_psychoscript::bridge::Val;
use rune_psychoscript::{Host, JsError, JsResult};

/// A module snippet (top-level `return`) evaluated once per VM.
const PLUGIN_MODULE: &str = r#"
return (function(contract) {
  return {
    contract: contract,
    defineLauncher: function(setup) {
      if (typeof setup !== "function") {
        throw new TypeError("plugin.defineLauncher needs a setup function");
      }
      return { __kind: "launcher", __setup: setup };
    },
  };
});
"#;

/// Registers `@bloodtype/plugin` in `host`'s VM.
pub fn register(host: &mut Host<'_>) -> JsResult<()> {
    let plugin = {
        let ctx = host.ctx();
        let factory = ctx
            .eval_module(PLUGIN_MODULE, "=@bloodtype/plugin")
            .map_err(|e| JsError::runtime(ctx.format_val(e)))?;
        let contract = ctx.new_str(rycast_plugin_spec::CONTRACT);
        ctx.call_fn_val(factory, Val::Undefined, &[contract]).map_err(|e| JsError::runtime(ctx.format_val(e)))?
    };
    // `@rycast/plugin` is its name in plugins from before the app became Blood Type.
    host.register_module("@rycast/plugin", plugin.clone());
    host.register_module("@bloodtype/plugin", plugin);
    Ok(())
}
