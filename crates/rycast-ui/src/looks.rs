//! A theme's shaders and effects: what it draws on Rycast's surfaces beyond colour, type and
//! shape. Two tables in a theme file, both open-ended, so a theme can use whatever Rune can draw
//! rather than a fixed list of knobs (Ryan, Dec 15: "more general shader type of support so you
//! could do anything that rune supports"):
//!
//! - `[shaders.<surface>]`: a WGSL fragment shader over one surface (Rune's `El::shader`): the
//!   surface draws into its own texture and the shader decides every pixel of it. One per surface.
//!   Its `[params]` reach the WGSL as functions named after them (`p_roll()`).
//! - `[effects.<id>]`: one of Rune's effects (`rune-fx`: CRT, grain, glow, fire, aurora…) on a
//!   surface, by name, with its parameters by field name. Rycast's compositor draws them
//!   (`apps/desktop/src/shell/fx.rs`).
//!
//! Both read like the rest of a theme: a user's changes lay over a theme's per surface and per
//! effect, parameter by parameter ([`ShaderDef::layered`], [`EffectDef::layered`]), and `off =
//! true` takes away one the theme has. [`resolve`] checks them (WGSL through naga, effect names
//! and parameters through [`crate::effects`]) and [`install`]s the result beside the palette,
//! where [`dress`] puts them on each surface as it is built.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use rune::{El, ElementShader, ShaderSpec, el};
use serde::{Deserialize, Serialize};

use crate::{Palette, Token};

/// The parts of Rycast a shader or effect can be put on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Surface {
    /// The launcher's whole panel: search field, list and action bar.
    Panel,
    /// The Settings window's panel.
    Settings,
    /// The search field's band at the top of the launcher.
    Search,
    /// The launcher's list (and the view under the field: details, forms, Quick AI).
    List,
    /// The picked row's highlight.
    Picked,
    /// The calculator's answer card.
    Card,
    /// The action bar at the launcher's foot.
    Bar,
}

impl Surface {
    pub const ALL: &'static [Surface] = &[Surface::Panel, Surface::Settings, Surface::Search, Surface::List, Surface::Picked, Surface::Card, Surface::Bar];

    pub fn key(self) -> &'static str {
        match self {
            Surface::Panel => "panel",
            Surface::Settings => "settings",
            Surface::Search => "search",
            Surface::List => "list",
            Surface::Picked => "picked",
            Surface::Card => "card",
            Surface::Bar => "bar",
        }
    }

    pub fn doc(self) -> &'static str {
        match self {
            Surface::Panel => "the launcher's whole panel",
            Surface::Settings => "the Settings window",
            Surface::Search => "the search field's band",
            Surface::List => "the list or view under the field",
            Surface::Picked => "the picked row's highlight",
            Surface::Card => "the calculator's answer card",
            Surface::Bar => "the action bar",
        }
    }

    pub fn parse(key: &str) -> Option<Surface> {
        Surface::ALL.iter().copied().find(|s| s.key() == key)
    }

    /// Surfaces that are a window's whole panel: their effects can spill past them (a glow, fire)
    /// because they are drawn in the window around the panel, not inside it.
    fn is_window(self) -> bool {
        matches!(self, Surface::Panel | Surface::Settings)
    }
}

fn surfaces() -> String {
    Surface::ALL.iter().map(|s| s.key()).collect::<Vec<_>>().join(", ")
}

/// A shader or effect parameter as a theme file writes it: a number, a vector of 2 to 4 numbers,
/// a toggle, or a colour (`"#ff2020"`, or a theme colour's name, `"accent"`), or a word that
/// picks a style (`style = "neon"`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Param {
    Toggle(bool),
    Number(f64),
    Vector(Vec<f64>),
    Text(String),
}

impl Param {
    /// As a colour: sRGB hex or a theme colour token, resolved against `p`.
    pub fn color(&self, p: &Palette) -> Option<rune::Color> {
        match self {
            Param::Text(t) if t.starts_with('#') => rune::color::hex(t),
            Param::Text(t) => Token::parse(t).map(|token| p.get(token)),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<f32> {
        match self {
            Param::Number(n) => Some(*n as f32),
            Param::Toggle(b) => Some(f32::from(u8::from(*b))),
            _ => None,
        }
    }

    pub fn word(&self) -> Option<&str> {
        match self {
            Param::Text(t) => Some(t),
            _ => None,
        }
    }
}

/// `[shaders.<surface>]`: a WGSL fragment shader over a surface.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShaderDef {
    /// One of Rycast's own shaders, by name ([`BUILT_IN`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub builtin: Option<String>,
    /// A `.wgsl` file beside the theme, in the themes folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The WGSL itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wgsl: Option<String>,
    /// Redraw every frame with the time in `u_rune.time` (seconds), for a shader that moves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clock: Option<bool>,
    /// Take away a shader the theme has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off: Option<bool>,
    /// Values the WGSL reads as `p_<name>()`: f32, vec2, vec3 or vec4 (a colour: sRGB, straight
    /// alpha).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, Param>,
    /// The text of `file`, read when the theme was (not written back).
    #[serde(skip)]
    pub loaded: Option<Arc<str>>,
}

impl ShaderDef {
    /// This laid over `base`: a source set here replaces the base's, and params merge.
    pub fn layered(&self, base: &ShaderDef) -> ShaderDef {
        let own_source = self.builtin.is_some() || self.file.is_some() || self.wgsl.is_some();
        let src = if own_source { self } else { base };
        let mut params = base.params.clone();
        params.extend(self.params.iter().map(|(k, v)| (k.clone(), v.clone())));
        ShaderDef {
            builtin: src.builtin.clone(),
            file: src.file.clone(),
            wgsl: src.wgsl.clone(),
            loaded: src.loaded.clone(),
            clock: self.clock.or(base.clock),
            off: self.off.or(base.off),
            params,
        }
    }
}

/// Where an effect draws: under the surface (light that spills out of it) or over it (anything
/// that changes or overlays its pixels). Each effect has its own default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Under,
    Over,
}

/// `[effects.<id>]`: one of Rune's effects on a surface. Every key but these four is a
/// parameter of the effect, by its field name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EffectDef {
    /// Which effect ([`crate::effects::NAMES`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fx: Option<String>,
    /// The surface it is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off: Option<bool>,
    #[serde(flatten)]
    pub params: BTreeMap<String, Param>,
}

impl EffectDef {
    pub fn layered(&self, base: &EffectDef) -> EffectDef {
        // Another effect under the same id starts from its own defaults.
        let same = self.fx.is_none() || self.fx == base.fx;
        let mut params = if same { base.params.clone() } else { BTreeMap::new() };
        params.extend(self.params.iter().map(|(k, v)| (k.clone(), v.clone())));
        EffectDef { fx: self.fx.clone().or(base.fx.clone()), on: self.on.clone().or(base.on.clone()), place: self.place.or(base.place), off: self.off.or(base.off), params }
    }
}

/// Lays `over` on `base`, entry by entry.
pub fn layer_map<T: Clone>(over: &BTreeMap<String, T>, base: &BTreeMap<String, T>, f: impl Fn(&T, &T) -> T) -> BTreeMap<String, T> {
    let mut out = base.clone();
    for (k, v) in over {
        let merged = match base.get(k) {
            Some(b) => f(v, b),
            None => v.clone(),
        };
        out.insert(k.clone(), merged);
    }
    out
}

/// Rycast's own shaders, by the name `builtin` gives.
pub const BUILT_IN: &[(&str, &str)] = &[
    ("vhs", include_str!("../themes/shaders/vhs.wgsl")),
    ("crt", include_str!("../themes/shaders/crt.wgsl")),
    ("dither", include_str!("../themes/shaders/dither.wgsl")),
    ("hologram", include_str!("../themes/shaders/hologram.wgsl")),
];

/// A shader ready to draw: its WGSL (with the params' functions) and their values.
#[derive(Clone, Debug, PartialEq)]
pub struct Shader {
    pub source: Arc<str>,
    pub floats: Vec<f32>,
    pub clock: bool,
}

impl Shader {
    fn element(&self) -> ElementShader {
        let mut s = ElementShader::new(ShaderSpec::new(self.source.clone())).clock(self.clock);
        for &f in &self.floats {
            s = s.uniform_f32(f);
        }
        s
    }
}

/// An effect ready to draw. `mark` tags its slots for the compositor.
#[derive(Clone, Debug)]
pub struct Effect {
    pub id: String,
    pub surface: Surface,
    pub place: Place,
    pub fx: rune_fx::Fx,
    pub mark: u32,
}

/// The first effect slot's mark (others follow): "RY" in the high bytes, clear of other marks.
pub const MARK_BASE: u32 = 0x5259_0000;

/// A theme's shaders and effects, checked and ready.
#[derive(Clone, Debug, Default)]
pub struct Looks {
    pub shaders: Vec<(Surface, Shader)>,
    pub effects: Vec<Effect>,
}

impl Looks {
    pub fn is_empty(&self) -> bool {
        self.shaders.is_empty() && self.effects.is_empty()
    }

    pub fn effect(&self, mark: u32) -> Option<&Effect> {
        self.effects.get(mark.checked_sub(MARK_BASE)? as usize)
    }

    fn shader(&self, surface: Surface) -> Option<&Shader> {
        self.shaders.iter().find(|(s, _)| *s == surface).map(|(_, sh)| sh)
    }
}

/// Checks a theme's shaders and effects against `palette` (colours by name): what can draw, and
/// why each of the rest can't (an error each, shown like a broken theme file's).
pub fn resolve(shaders: &BTreeMap<String, ShaderDef>, effects: &BTreeMap<String, EffectDef>, palette: &Palette) -> (Looks, Vec<String>) {
    let mut looks = Looks::default();
    let mut errors = Vec::new();
    for (key, def) in shaders {
        if def.off == Some(true) {
            continue;
        }
        let Some(surface) = Surface::parse(key) else {
            errors.push(format!("shaders.{key}: no surface `{key}` (one of {})", surfaces()));
            continue;
        };
        match shader(def, palette) {
            Ok(s) => looks.shaders.push((surface, s)),
            Err(e) => errors.push(format!("shaders.{key}: {e}")),
        }
    }
    for (id, def) in effects {
        if def.off == Some(true) {
            continue;
        }
        let surface = match def.on.as_deref().map(|on| (on, Surface::parse(on))) {
            None => Surface::Panel,
            Some((_, Some(s))) => s,
            Some((on, None)) => {
                errors.push(format!("effects.{id}: no surface `{on}` (one of {})", surfaces()));
                continue;
            }
        };
        match crate::effects::build(def, palette) {
            // Rune hands an effect inside an isolated layer (the list, or any surface under a
            // shader) a backdrop it samples as black, so effects that read what's under them
            // (crt, chroma_split, heat_haze, glass and the like) only draw outside one.
            Ok((fx, _)) if fx.needs_backdrop() && layered(surface, shaders) => {
                errors.push(format!("effects.{id}: `{}` reads what's under it, which Rycast can't give it on {} yet: put it on the panel, search or bar, without a shader on the panel", def.fx.as_deref().unwrap_or_default(), if matches!(surface, Surface::List | Surface::Picked | Surface::Card) { "the list".to_owned() } else { "a surface under a shader".to_owned() }));
            }
            Ok((fx, default_place)) => {
                let mark = MARK_BASE + looks.effects.len() as u32;
                looks.effects.push(Effect { id: id.clone(), surface, place: def.place.unwrap_or(default_place), fx, mark });
            }
            Err(e) => errors.push(format!("effects.{id}: {e}")),
        }
    }
    (looks, errors)
}

/// Whether `surface` draws inside an isolated layer: the list's rows always do, and the panel's
/// parts do under a shader on the panel (or Settings under one on Settings).
fn layered(surface: Surface, shaders: &BTreeMap<String, ShaderDef>) -> bool {
    let shaded = |s: Surface| shaders.get(s.key()).is_some_and(|d| d.off != Some(true));
    match surface {
        Surface::List | Surface::Picked | Surface::Card => true,
        Surface::Settings => shaded(Surface::Settings),
        Surface::Panel | Surface::Search | Surface::Bar => shaded(Surface::Panel) || shaded(surface),
    }
}

fn shader(def: &ShaderDef, palette: &Palette) -> Result<Shader, String> {
    let body: Arc<str> = match (&def.builtin, &def.file, &def.wgsl) {
        (Some(name), None, None) => match BUILT_IN.iter().find(|(n, _)| n == name) {
            Some((_, text)) => Arc::from(*text),
            None => return Err(format!("no built-in shader `{name}` (one of {})", BUILT_IN.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", "))),
        },
        (None, Some(file), None) => match &def.loaded {
            Some(text) => text.clone(),
            None => return Err(format!("{file} could not be read")),
        },
        (None, None, Some(wgsl)) => Arc::from(wgsl.as_str()),
        (None, None, None) => return Err("give the shader a `builtin`, a `file` or its `wgsl`".to_owned()),
        _ => return Err("give the shader only one of `builtin`, `file` and `wgsl`".to_owned()),
    };
    // Each param becomes a WGSL function returning its value from Rune's uniform floats: the
    // shader's own defaults (`// @param name = value` lines), then the theme's.
    let mut params = defaults(&body)?;
    params.extend(def.params.iter().map(|(k, v)| (k.clone(), v.clone())));
    let mut floats = Vec::new();
    let mut accessors = String::from("// Theme params (generated by Rycast).\n");
    for (name, value) in &params {
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!("param `{name}`: use letters, digits and _"));
        }
        let values: Vec<f32> = match value {
            Param::Number(_) | Param::Toggle(_) => vec![value.number().unwrap_or(0.0)],
            Param::Vector(v) if (2..=4).contains(&v.len()) => v.iter().map(|&x| x as f32).collect(),
            Param::Vector(_) => return Err(format!("param `{name}`: a vector has 2 to 4 numbers")),
            Param::Text(_) => match value.color(palette) {
                Some(c) => {
                    let e = rune::color::srgb_encode;
                    vec![e(c.r), e(c.g), e(c.b), c.a]
                }
                None => return Err(format!("param `{name}`: a text value is a colour, `#rrggbb` or a theme colour's name")),
            },
        };
        let at = floats.len() as u32;
        let ty = match values.len() {
            1 => "f32".to_owned(),
            n => format!("vec{n}<f32>"),
        };
        let reads = (0..values.len() as u32).map(|i| format!("rune_param({}u)", at + i)).collect::<Vec<_>>().join(", ");
        accessors.push_str(&format!("fn p_{name}() -> {ty} {{ return {ty}({reads}); }}\n"));
        floats.extend(values);
    }
    if floats.len() > rune::MAX_SHADER_UNIFORM_FLOATS {
        return Err(format!("params take {} numbers, more than Rune's {}", floats.len(), rune::MAX_SHADER_UNIFORM_FLOATS));
    }
    let source: Arc<str> = Arc::from(format!("{accessors}\n{body}"));
    check_wgsl(&source, body.len())?;
    Ok(Shader { source, floats, clock: def.clock.unwrap_or(false) })
}

/// A shader's own params and their defaults, from its `// @param name = value` lines (the value
/// as a theme file writes it), so a theme sets only what it changes.
pub fn defaults(wgsl: &str) -> Result<BTreeMap<String, Param>, String> {
    let mut out = BTreeMap::new();
    for line in wgsl.lines().filter_map(|l| l.trim().strip_prefix("// @param ")) {
        let table: BTreeMap<String, Param> = toml::from_str(line).map_err(|e| format!("`// @param {line}`: {}", e.message()))?;
        out.extend(table);
    }
    Ok(out)
}

/// Parses and validates WGSL as Rune will compile it (after its prelude), so a mistake reads as
/// an error on the theme rather than a surface quietly drawn without its shader.
fn check_wgsl(source: &str, body_len: usize) -> Result<(), String> {
    let full = format!("{}\n{source}", rune::ELEMENT_SHADER_PRELUDE_WGSL);
    // Lines before the theme's own WGSL: Rune's prelude and the params' functions.
    let skip = full.len() - body_len;
    let skip = full[..skip].matches('\n').count();
    let first_line = |r: String| first_line(&r, skip);
    let module = naga::front::wgsl::parse_str(&full).map_err(|e| first_line(e.emit_to_string(&full)))?;
    if !module.entry_points.iter().any(|e| e.name == "fs_main" && e.stage == naga::ShaderStage::Fragment) {
        return Err("no `@fragment fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32>`".to_owned());
    }
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&module)
        .map_err(|e| first_line(e.emit_to_string(&full)))?;
    Ok(())
}

/// A naga report's message and the line of the theme's WGSL it points at (`skip` lines come
/// before it), on one line.
fn first_line(report: &str, skip: usize) -> String {
    let mut lines = report.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('│') && !l.starts_with('┌') && !l.starts_with('='));
    let head = lines.next().unwrap_or("invalid WGSL").trim_start_matches("error: ").to_owned();
    let at = report.lines().find_map(|l| l.trim_start().strip_prefix("┌─")).and_then(|at| at.trim().strip_prefix("wgsl:")?.split(':').next()?.parse::<usize>().ok());
    match at {
        Some(line) if line > skip => format!("{head} (line {})", line - skip),
        _ => head,
    }
}

/// What a theme file can say about shaders and effects, as comments: the surfaces, Rycast's
/// shaders (with their params) and Rune's effects.
pub fn help() -> String {
    let mut out = String::from("\n# Shaders: [shaders.<surface>] puts a WGSL fragment shader over a surface, from\n# `builtin = \"vhs\"`, `file = \"mine.wgsl\"` (beside the theme) or `wgsl = '''...'''`, with\n# `clock = true` to animate (u_rune.time) and `params = { name = value }` (read as p_name()).\n# Surfaces:");
    for s in Surface::ALL {
        out.push_str(&format!("\n#   {}: {}", s.key(), s.doc()));
    }
    out.push_str("\n# Built-in shaders and their params:");
    for (name, text) in BUILT_IN {
        let params = defaults(text).unwrap_or_default().into_iter().map(|(k, v)| format!("{k} = {}", toml::Value::try_from(v).map(|v| v.to_string()).unwrap_or_default())).collect::<Vec<_>>().join(", ");
        let what = text.lines().next().unwrap_or("").trim_start_matches("// ");
        out.push_str(&format!("\n#   {name}: {what} ({params})"));
    }
    out.push_str("\n# Effects: [effects.<id>] with `fx`, `on` (a surface, default panel), `place` (under or over)\n# and the effect's params by name (`style` picks a variant). Effects:");
    for (name, what) in crate::effects::NAMES {
        out.push_str(&format!("\n#   {name}: {what}"));
    }
    out.push('\n');
    out
}

thread_local! {
    static CURRENT: RefCell<Arc<Looks>> = RefCell::new(Arc::default());
}

/// Draws with `looks` from now on (the theme showing; installed with the palette each frame).
pub fn install(looks: &Arc<Looks>) {
    CURRENT.with_borrow_mut(|c| {
        if !Arc::ptr_eq(c, looks) {
            *c = looks.clone();
        }
    });
}

/// The looks showing.
pub fn current() -> Arc<Looks> {
    CURRENT.with_borrow(Arc::clone)
}

/// `surface` with the showing theme's shader and its effects that draw over it or inside it.
/// Call it on the finished surface (after its last child).
pub fn dress(mut surface_el: El, surface: Surface) -> El {
    let looks = current();
    if looks.is_empty() {
        return surface_el;
    }
    for e in looks.effects.iter().filter(|e| e.surface == surface && !(surface.is_window() && e.place == Place::Under)) {
        surface_el = surface_el.child(slot(e, 40.0));
    }
    match looks.shader(surface) {
        Some(s) => surface_el.shader(s.element()),
        None => surface_el,
    }
}

/// The showing theme's effects under a window's panel (`surface` is [`Surface::Panel`] or
/// [`Surface::Settings`]), each pinned at `inset` (left, top, right, bottom) from its parent,
/// where the panel sits. They go before the panel, so they draw under it.
pub fn under(surface: Surface, inset: [f32; 4]) -> Vec<El> {
    let looks = current();
    looks
        .effects
        .iter()
        .filter(|e| e.surface == surface && e.place == Place::Under)
        .map(|e| {
            let [l, t, r, b] = inset;
            slot(e, 80.0).pin(Some(l), Some(t), Some(r), Some(b))
        })
        .collect()
}

/// An effect's slot: an empty element over its surface that the compositor paints.
fn slot(e: &Effect, bleed: f32) -> El {
    el().key(format!("fx-{}", e.id)).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).effect(e.mark).effect_backdrop(e.fx.needs_backdrop()).effect_bleed(bleed)
}
