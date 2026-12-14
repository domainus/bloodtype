//! The `ctx` a plugin's setup receives: `id`, `contract`, `GetService` and every `Add*`
//! contribution. `Add*` functions stay callable after setup (a clipboard plugin re-adds its
//! items as entries arrive); each change bumps the host's revision so the launcher re-reads.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rune_psychoscript::bridge::{DirectArgs, HostCtx, Val};
use rune_psychoscript::{Data, JsError, JsFn, JsResult};
use rycast_catalog::Icon;
use rycast_plugin_spec::{Manifest, Method, Need, Permission};

use crate::contribs::{
    ArgumentInfo, ArgumentKind, MAX_ARGUMENTS, CalcInfo, CommandInfo, Contribs, FallbackInfo, GroupInfo, ItemInfo, HostEvent, MIN_TASK_INTERVAL, PrefKind, PreferenceInfo, TaskInfo, TaskTrigger, TriggerInfo, ViewFns, ViewInfo,
};
use crate::services::Services;

/// What every `ctx` closure of one plugin shares.
#[derive(Clone)]
pub(crate) struct Shared {
    pub manifest: Rc<Manifest>,
    pub contribs: Rc<RefCell<Contribs>>,
    pub revision: Rc<Cell<u64>>,
    pub services: Rc<dyn Services>,
}

impl Shared {
    fn bump(&self) {
        self.revision.set(self.revision.get().wrapping_add(1));
    }
}

fn text(ctx: &HostCtx<'_>, spec: Val, key: &str) -> Option<String> {
    ctx.obj_get_str(spec, key).and_then(|v| ctx.as_str(v))
}

fn need(ctx: &HostCtx<'_>, spec: Val, kind: &str, key: &str) -> JsResult<String> {
    text(ctx, spec, key).ok_or_else(|| JsError::runtime(format!("{kind}: `{key}` must be a string")))
}

fn list(ctx: &HostCtx<'_>, spec: Val, key: &str) -> Vec<String> {
    let Some(arr) = ctx.obj_get_str(spec, key) else { return Vec::new() };
    (0..ctx.array_len(arr).unwrap_or(0)).filter_map(|i| ctx.array_get(arr, i).and_then(|v| ctx.as_str(v))).collect()
}

/// A spec's `icon`, its asset paths qualified with the plugin.
fn icon(ctx: &HostCtx<'_>, spec: Val, kind: &str, plugin: &str) -> JsResult<Icon> {
    let Some(v) = ctx.obj_get_str(spec, "icon") else { return Ok(Icon::None) };
    let mut data = Data::from_val(ctx, v);
    if data == Data::Nil {
        return Ok(Icon::None);
    }
    crate::assets::qualify(&mut data, plugin);
    data.decode::<Icon>().map_err(|e| JsError::runtime(format!("{kind}: bad `icon`: {e}")))
}

fn func(ctx: &mut HostCtx<'_>, spec: Val, key: &str) -> Option<JsFn> {
    let v = ctx.obj_get_str(spec, key)?;
    JsFn::pin(ctx, v)
}

fn need_fn(ctx: &mut HostCtx<'_>, spec: Val, kind: &str, key: &str) -> JsResult<JsFn> {
    func(ctx, spec, key).ok_or_else(|| JsError::runtime(format!("{kind}: `{key}` must be a function")))
}

fn flag(ctx: &HostCtx<'_>, spec: Val, key: &str) -> bool {
    ctx.obj_get_str(spec, key).and_then(|v| v.as_bool()).unwrap_or(false)
}

pub(crate) fn build(ctx: &mut HostCtx<'_>, sh: &Shared) -> Val {
    let obj = ctx.new_object(12);
    let id_val = ctx.new_str(&sh.manifest.id);
    ctx.obj_set_str(obj, "id", id_val);
    let contract = ctx.new_str(rycast_plugin_spec::CONTRACT);
    ctx.obj_set_str(obj, "contract", contract);

    let s = sh.clone();
    let get_service = ctx.new_local_fn("GetService", move |ctx, args: DirectArgs<'_>| {
        let name = ctx.as_str(args.get(0)).unwrap_or_default();
        let methods: Vec<Method> = Method::of(&name).collect();
        if methods.is_empty() {
            return Err(ctx.error(&format!("no service `{name}`")));
        }
        Ok(crate::services::object(ctx, &s.manifest, &methods, &s.services))
    });
    ctx.obj_set_str(obj, "GetService", get_service);

    add(ctx, obj, sh, "AddCommand", add_command);
    add(ctx, obj, sh, "AddItems", add_items);
    add(ctx, obj, sh, "AddView", add_view);
    add(ctx, obj, sh, "AddFallback", add_fallback);
    add(ctx, obj, sh, "AddCalc", add_calc);
    add(ctx, obj, sh, "AddBackgroundTask", add_task);
    add(ctx, obj, sh, "AddTextTrigger", add_trigger);
    add(ctx, obj, sh, "RemoveTextTrigger", remove_trigger);
    add(ctx, obj, sh, "AddPreference", add_preference);
    obj
}

type AddFn = fn(&mut HostCtx<'_>, Val, &Shared) -> JsResult<()>;

fn add(ctx: &mut HostCtx<'_>, obj: Val, sh: &Shared, name: &'static str, f: AddFn) {
    let sh = sh.clone();
    let js = ctx.new_local_fn(name, move |ctx, args: DirectArgs<'_>| {
        let spec = args.get(0);
        if !ctx.is_object(spec) {
            return Err(JsError::runtime(format!("{name} needs a spec object")).to_val(ctx));
        }
        f(ctx, spec, &sh).map_err(|e| e.to_val(ctx))?;
        sh.bump();
        Ok(Val::Undefined)
    });
    ctx.obj_set_str(obj, name, js);
}

fn add_command(ctx: &mut HostCtx<'_>, spec: Val, sh: &Shared) -> JsResult<()> {
    let local = need(ctx, spec, "AddCommand", "id")?;
    let info = CommandInfo {
        id: format!("{}.{local}", sh.manifest.id),
        title: need(ctx, spec, "AddCommand", "title")?,
        subtitle: text(ctx, spec, "subtitle"),
        keywords: list(ctx, spec, "keywords"),
        icon: icon(ctx, spec, "AddCommand", &sh.manifest.id)?,
        hotkey: text(ctx, spec, "hotkey"),
        arguments: arguments(ctx, spec)?,
        opens_view: None,
        hidden: flag(ctx, spec, "hidden"),
    };
    let run = need_fn(ctx, spec, "AddCommand", "run")?;
    let mut c = sh.contribs.borrow_mut();
    if c.commands.iter().any(|(o, _)| o.id == info.id) {
        return Err(JsError::runtime(format!("AddCommand: `{local}` added twice")));
    }
    c.commands.push((info, Some(run)));
    Ok(())
}

/// A command's `arguments`, checked once here.
fn arguments(ctx: &HostCtx<'_>, spec: Val) -> JsResult<Vec<ArgumentInfo>> {
    let Some(arr) = ctx.obj_get_str(spec, "arguments").filter(|v| !matches!(v, Val::Undefined | Val::Null)) else { return Ok(Vec::new()) };
    let n = ctx.array_len(arr).ok_or_else(|| JsError::runtime("AddCommand: `arguments` must be an array"))?;
    if n > MAX_ARGUMENTS {
        return Err(JsError::runtime(format!("AddCommand: at most {MAX_ARGUMENTS} arguments")));
    }
    let mut out: Vec<ArgumentInfo> = Vec::new();
    for i in 0..n {
        let Some(a) = ctx.array_get(arr, i) else { continue };
        let name = need(ctx, a, "AddCommand argument", "name")?;
        if out.iter().any(|o| o.name == name) {
            return Err(JsError::runtime(format!("AddCommand: two arguments are named `{name}`")));
        }
        let kind = match text(ctx, a, "type").as_deref() {
            None | Some("text") => ArgumentKind::Text,
            Some("password") => ArgumentKind::Password,
            Some("dropdown") => {
                let choices: Vec<(String, String)> = match ctx.obj_get_str(a, "data") {
                    Some(d) => (0..ctx.array_len(d).unwrap_or(0)).filter_map(|j| ctx.array_get(d, j)).filter_map(|c| Some((text(ctx, c, "title")?, text(ctx, c, "value")?))).collect(),
                    None => Vec::new(),
                };
                if choices.is_empty() {
                    return Err(JsError::runtime(format!("AddCommand: dropdown argument `{name}` needs `data` with a title and value each")));
                }
                ArgumentKind::Dropdown(choices)
            }
            Some(other) => return Err(JsError::runtime(format!("AddCommand: argument `{name}` has unknown type `{other}` (text, password, dropdown)"))),
        };
        out.push(ArgumentInfo { placeholder: text(ctx, a, "placeholder").unwrap_or_else(|| name.clone()), name, kind, required: flag(ctx, a, "required") });
    }
    Ok(out)
}

fn add_items(ctx: &mut HostCtx<'_>, spec: Val, sh: &Shared) -> JsResult<()> {
    let id = need(ctx, spec, "AddItems", "id")?;
    let run = need_fn(ctx, spec, "AddItems", "run")?;
    let arr = ctx.obj_get_str(spec, "items").ok_or_else(|| JsError::runtime("AddItems: `items` must be an array"))?;
    let mut items = Vec::new();
    for i in 0..ctx.array_len(arr).unwrap_or(0) {
        let Some(it) = ctx.array_get(arr, i) else { continue };
        let (Some(item_id), Some(title)) = (text(ctx, it, "id"), text(ctx, it, "title")) else {
            return Err(JsError::runtime(format!("AddItems: item {i} needs an `id` and a `title`")));
        };
        items.push(ItemInfo { id: item_id, title, subtitle: text(ctx, it, "subtitle"), keywords: list(ctx, it, "keywords"), icon: icon(ctx, it, "AddItems", &sh.manifest.id)?, argument: text(ctx, it, "argument") });
    }
    let mut c = sh.contribs.borrow_mut();
    c.groups.retain(|(g, _)| g.id != id);
    c.groups.push((GroupInfo { id, items }, run));
    Ok(())
}

/// Kept as data; the calculator checks it when it loads the set, so a bad set never stops the plugin.
fn add_calc(ctx: &mut HostCtx<'_>, spec: Val, sh: &Shared) -> JsResult<()> {
    let id = need(ctx, spec, "AddCalc", "id")?;
    let spec = Data::from_val(ctx, spec);
    let mut c = sh.contribs.borrow_mut();
    c.calcs.retain(|s| s.id != id);
    c.calcs.push(CalcInfo { id, spec });
    Ok(())
}

fn add_view(ctx: &mut HostCtx<'_>, spec: Val, sh: &Shared) -> JsResult<()> {
    let id = need(ctx, spec, "AddView", "id")?;
    let title = need(ctx, spec, "AddView", "title")?;
    let fns = ViewFns {
        render: need_fn(ctx, spec, "AddView", "render")?,
        on_action: func(ctx, spec, "onAction"),
        on_submit: func(ctx, spec, "onSubmit"),
        on_change: func(ctx, spec, "onChange"),
        on_search: func(ctx, spec, "onSearch"),
        on_selection_change: func(ctx, spec, "onSelectionChange"),
        on_dropdown_change: func(ctx, spec, "onDropdownChange"),
        on_load_more: func(ctx, spec, "onLoadMore"),
    };
    let hooks = fns.hooks();
    let mut c = sh.contribs.borrow_mut();
    if c.views.iter().any(|(v, _)| v.id == id) {
        return Err(JsError::runtime(format!("AddView: `{id}` added twice")));
    }
    if !flag(ctx, spec, "hidden") {
        c.commands.push((
            CommandInfo {
                id: format!("{}.{id}", sh.manifest.id),
                title: title.clone(),
                subtitle: text(ctx, spec, "subtitle"),
                keywords: list(ctx, spec, "keywords"),
                icon: icon(ctx, spec, "AddView", &sh.manifest.id)?,
                hotkey: text(ctx, spec, "hotkey"),
                arguments: Vec::new(),
                opens_view: Some(id.clone()),
                hidden: false,
            },
            None,
        ));
    }
    c.views.push((ViewInfo { id, title, hooks }, fns));
    Ok(())
}

fn add_fallback(ctx: &mut HostCtx<'_>, spec: Val, sh: &Shared) -> JsResult<()> {
    let info = FallbackInfo { id: need(ctx, spec, "AddFallback", "id")?, title: need(ctx, spec, "AddFallback", "title")?, icon: icon(ctx, spec, "AddFallback", &sh.manifest.id)? };
    let run = need_fn(ctx, spec, "AddFallback", "run")?;
    let mut c = sh.contribs.borrow_mut();
    c.fallbacks.retain(|(f, _)| f.id != info.id);
    c.fallbacks.push((info, run));
    Ok(())
}

fn add_task(ctx: &mut HostCtx<'_>, spec: Val, sh: &Shared) -> JsResult<()> {
    let id = need(ctx, spec, "AddBackgroundTask", "id")?;
    let on = text(ctx, spec, "on");
    let interval = ctx.obj_get_str(spec, "interval").and_then(|v| v.as_f64());
    // An event wins over an interval given with it.
    let trigger = match (on.as_deref(), interval) {
        (Some("clipboard"), _) if !sh.manifest.declares(&Need::Permission(Permission::ClipboardRead)) => {
            return Err(JsError::runtime("AddBackgroundTask: `on: \"clipboard\"` needs `clipboard.read` in plugin.toml's permissions"));
        }
        (Some("clipboard"), _) => TaskTrigger::On(HostEvent::Clipboard),
        (Some("calendar"), _) if !sh.manifest.declares(&Need::Permission(Permission::Calendar)) => {
            return Err(JsError::runtime("AddBackgroundTask: `on: \"calendar\"` needs `calendar` in plugin.toml's permissions"));
        }
        (Some("calendar"), _) => TaskTrigger::On(HostEvent::Calendar),
        (Some(ev), _) => return Err(JsError::runtime(format!("AddBackgroundTask: unknown event `{ev}`"))),
        (None, Some(secs)) => TaskTrigger::Every(secs.max(MIN_TASK_INTERVAL)),
        (None, None) => return Err(JsError::runtime("AddBackgroundTask: give an `interval` (seconds) or `on`")),
    };
    let run = need_fn(ctx, spec, "AddBackgroundTask", "run")?;
    let info = TaskInfo { id, trigger };
    let mut c = sh.contribs.borrow_mut();
    c.tasks.retain(|(t, _)| t.id != info.id);
    c.tasks.push((info, run));
    Ok(())
}

fn add_trigger(ctx: &mut HostCtx<'_>, spec: Val, sh: &Shared) -> JsResult<()> {
    if !sh.manifest.declares(&Need::Permission(Permission::TextExpand)) {
        return Err(JsError::runtime("AddTextTrigger needs `text.expand` in plugin.toml's permissions"));
    }
    let keyword = need(ctx, spec, "AddTextTrigger", "keyword")?;
    if keyword.is_empty() || keyword.chars().count() > rycast_os_keyword_limit() {
        return Err(JsError::runtime("AddTextTrigger: `keyword` must be 1 to 64 characters"));
    }
    let text_value = text(ctx, spec, "text");
    let expand = func(ctx, spec, "expand");
    if text_value.is_none() && expand.is_none() {
        return Err(JsError::runtime("AddTextTrigger: give `text` or `expand`"));
    }
    let mut c = sh.contribs.borrow_mut();
    c.triggers.retain(|(t, _)| t.keyword != keyword);
    c.triggers.push((TriggerInfo { keyword, text: text_value }, expand));
    Ok(())
}

fn remove_trigger(ctx: &mut HostCtx<'_>, spec: Val, sh: &Shared) -> JsResult<()> {
    let keyword = need(ctx, spec, "RemoveTextTrigger", "keyword")?;
    sh.contribs.borrow_mut().triggers.retain(|(t, _)| t.keyword != keyword);
    Ok(())
}

/// Mirrors `rycast_os::keys::MAX_KEYWORD` without the runtime depending on the OS crate.
const fn rycast_os_keyword_limit() -> usize {
    64
}

fn add_preference(ctx: &mut HostCtx<'_>, spec: Val, sh: &Shared) -> JsResult<()> {
    let kind = match need(ctx, spec, "AddPreference", "type")?.as_str() {
        "text" => PrefKind::Text,
        "secret" => PrefKind::Secret,
        "checkbox" => PrefKind::Checkbox,
        "dropdown" => PrefKind::Dropdown { options: list(ctx, spec, "options") },
        other => return Err(JsError::runtime(format!("AddPreference: unknown type `{other}`"))),
    };
    let default = ctx.obj_get_str(spec, "default").map(|v| Data::from_val(ctx, v)).unwrap_or_default();
    let info = PreferenceInfo {
        id: need(ctx, spec, "AddPreference", "id")?,
        title: need(ctx, spec, "AddPreference", "title")?,
        kind,
        description: text(ctx, spec, "description"),
        default,
    };
    let mut c = sh.contribs.borrow_mut();
    c.prefs.retain(|p| p.id != info.id);
    c.prefs.push(info);
    Ok(())
}
