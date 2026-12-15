//! Themes: which appearance shows (follow the system, or always light or dark), the theme each
//! appearance uses, and the user's own themes, read from `<config>/themes/*.toml` and read again
//! whenever one changes (the OS reports changes to the folder: [`rycast_os::watch`]).
//! Every view draws with [`palette`]. The theme files' format is `rycast_ui::theme`'s.
//!
//! After Raycast's Settings → Appearance: a light and a dark theme, and "follow system
//! appearance". Raycast's themes are a store of presets; here a theme is a file (built in, or the
//! user's in the themes folder), and the user's changes to a theme are kept apart from it, by
//! theme id, and laid over it ([`Theme::changed`]): changing Luxe's green to pink, from Settings →
//! Appearance's editor ([`set_color`], [`save_edits`], [`revert_edits`]) or from Quick AI
//! ([`change`]), leaves everything else Luxe, and [`reset`] brings Luxe back as it comes.

pub mod view;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::SystemTime;

use rycast_control::{ErrorCode, Reply};
use rycast_kernel::{Feature, KernelBuilder, Slot};
use rycast_store::Doc;
use rycast_ui::style::{Knob, Name, Type, TypeToken, Value};
use rycast_ui::theme::{Broken, DEFAULT_DARK, DEFAULT_LIGHT, Origin, Overrides};
use rycast_ui::looks::Looks;
use rycast_ui::{Appearance, Palette, Style, Theme, Token};
use serde::{Deserialize, Serialize};

use crate::App;
use crate::shell::core::{Msg, core};

/// Which appearance the launcher and Settings show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// The system's light or dark appearance, following it as it changes.
    #[default]
    System,
    Light,
    Dark,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::System, Mode::Light, Mode::Dark];

    pub fn title(self) -> &'static str {
        match self {
            Mode::System => "System",
            Mode::Light => "Light",
            Mode::Dark => "Dark",
        }
    }

    pub fn parse(word: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.title().eq_ignore_ascii_case(word.trim()))
    }
}

/// The user's choice, saved in the store.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub mode: Mode,
    /// The theme id the dark appearance uses.
    pub dark: String,
    /// The theme id the light appearance uses.
    pub light: String,
}

impl Default for Choice {
    fn default() -> Self {
        Self { mode: Mode::System, dark: DEFAULT_DARK.to_owned(), light: DEFAULT_LIGHT.to_owned() }
    }
}

impl Choice {
    fn slot(&mut self, a: Appearance) -> &mut String {
        match a {
            Appearance::Dark => &mut self.dark,
            Appearance::Light => &mut self.light,
        }
    }
}

const CHOICE: Doc<Choice> = Doc::new("appearance");

/// The user's changes to each theme, by theme id.
const CHANGES: Doc<BTreeMap<String, Overrides>> = Doc::new("theme-changes");

#[derive(Default)]
pub struct ThemeState {
    pub choice: Choice,
    /// The built-in themes, then the user's by name.
    pub themes: Vec<Theme>,
    /// Theme files that could not be read: Settings shows why.
    pub broken: Vec<Broken>,
    /// The user's changes to each theme, by id (saved), laid over the theme when it draws.
    changes: BTreeMap<String, Overrides>,
    /// The watch on the themes folder, once the window is up.
    watch: Option<rycast_os::watch::FolderWatch>,
    /// Changes made in Settings' editor and not saved yet, by theme id: the whole set of
    /// changes the theme draws with until Save keeps it or Revert drops it.
    drafts: BTreeMap<String, Overrides>,
    /// Each appearance's palette and style, resolved when the choice or the themes change.
    dark: Option<(Palette, Style)>,
    light: Option<(Palette, Style)>,
    /// Each appearance's shaders and effects (`rycast_ui::looks`), resolved with the palette.
    looks_dark: Arc<Looks>,
    looks_light: Arc<Looks>,
    /// Why a shader or effect of a theme in use can't draw (shown with the broken files).
    pub look_errors: Vec<String>,
    /// The themes folder, where a theme's `.wgsl` files are.
    dir: PathBuf,
    /// The UI and mono fonts Rune's slots hold (set at launch, then by [`sync_fonts`]).
    fonts: Option<(Name, Name)>,
    /// The system's appearance when the last frame drew (for `showing` outside a frame).
    system_dark: AtomicBool,
}

pub static THEME: Slot<ThemeState> = Slot::new();

pub struct ThemeFeature;

impl Feature<App> for ThemeFeature {
    fn id(&self) -> &'static str {
        "theme"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&THEME);
    }
}

pub fn state(s: &App) -> &ThemeState {
    s.kernel.slots.get(&THEME)
}

fn state_mut(s: &mut App) -> &mut ThemeState {
    s.kernel.slots.get_mut(&THEME)
}

/// What the watcher found in the themes folder.
pub struct Found {
    themes: Vec<Theme>,
    broken: Vec<Broken>,
}

/// The palette to draw with now. `system_dark` is the system's appearance (`Cx::system_dark`).
/// Installs the theme's style too, so `rycast_ui::metrics` and `type_` draw with it.
pub fn palette(s: &App, system_dark: bool) -> Palette {
    let st = state(s);
    st.system_dark.store(system_dark, Ordering::Relaxed);
    let a = appearance(st.choice.mode, system_dark);
    let (palette, style) = resolved(st, a);
    rycast_ui::style::install(&style);
    rycast_ui::looks::install(match a {
        Appearance::Dark => &st.looks_dark,
        Appearance::Light => &st.looks_light,
    });
    palette
}

/// The palette for a surface with no `Cx` of its own (the HUD, the banner): the system's
/// appearance as the window last saw it.
pub fn palette_now(s: &App) -> Palette {
    palette(s, state(s).system_dark.load(Ordering::Relaxed))
}

fn resolved(st: &ThemeState, a: Appearance) -> (Palette, Style) {
    let cached = match a {
        Appearance::Dark => st.dark,
        Appearance::Light => st.light,
    };
    cached.unwrap_or_else(|| (Palette::base(a), Style::default()))
}

/// Points Rune's UI and mono font slots at the showing theme's fonts when they change (each frame,
/// from `poll`). Rune lays every window out again in the new fonts.
pub fn sync_fonts(s: &mut App, tx: &mut rune::Tx) {
    let (_, style) = resolved(state(s), showing(s));
    let want = (style.font, style.mono_font);
    let st = state_mut(s);
    if st.fonts != Some(want) {
        st.fonts = Some(want);
        tx.set_font_families(want.0.as_str(), want.1.as_str());
    }
}

/// The fonts to open the windows in: the theme the last choice shows (dark when it follows the
/// system, which isn't known before a window opens; [`sync_fonts`] corrects it at once).
pub fn launch_fonts() -> (&'static str, &'static str) {
    let paths = rycast_platform::Paths::resolve();
    let store = rycast_store::Store::open(paths.data.clone());
    let mut st = ThemeState { choice: store.read(&CHOICE), changes: store.read(&CHANGES), dir: paths.config.join("themes"), ..ThemeState::default() };
    apply(&mut st, read_folder(&paths.config.join("themes")));
    let a = appearance(st.choice.mode, true);
    let (_, style) = resolved(&st, a);
    (style.font.as_str(), style.mono_font.as_str())
}

/// The appearance showing (as of the last frame).
pub fn showing(s: &App) -> Appearance {
    let st = state(s);
    appearance(st.choice.mode, st.system_dark.load(Ordering::Relaxed))
}

/// The name of the theme drawing now.
pub fn name(s: &App) -> String {
    let st = state(s);
    let a = showing(s);
    match a {
        Appearance::Dark => st.choice.dark.clone(),
        Appearance::Light => st.choice.light.clone(),
    }
}

fn appearance(mode: Mode, system_dark: bool) -> Appearance {
    match mode {
        Mode::Light => Appearance::Light,
        Mode::Dark => Appearance::Dark,
        Mode::System if system_dark => Appearance::Dark,
        Mode::System => Appearance::Light,
    }
}

/// The themes folder.
pub fn folder(s: &App) -> PathBuf {
    core(s).paths.config.join("themes")
}

/// Reads the choice and the themes folder (at startup).
pub fn load(s: &mut App) {
    let (choice, changes) = (core(s).store.read(&CHOICE), core(s).store.read(&CHANGES));
    let dir = folder(s);
    let found = read_folder(&dir);
    let st = state_mut(s);
    st.dir = dir;
    st.choice = choice;
    st.changes = changes;
    apply(st, found);
}

/// Starts the watch on the themes folder (once the window exists, so its messages wake it).
pub fn watch(s: &mut App) {
    let (dir, inbox) = (folder(s), core(s).inbox.clone());
    let watched = dir.clone();
    let mut seen = stamp(&dir);
    // Saving a file reports several changes (a temporary file, a rename): read the folder only
    // when a theme file really differs.
    let started = rycast_os::watch::folder(&dir, false, move |_| {
        let now = stamp(&watched);
        if now != seen {
            seen = now;
            inbox.send(Msg::Themes(read_folder(&watched)));
        }
    });
    match started {
        Ok(w) => state_mut(s).watch = Some(w),
        Err(e) => eprintln!("rycast: can't watch the themes folder: {e}"),
    }
}

/// Each theme file's (and shader file's) name, size and modified time: what changes when one is
/// saved.
fn stamp(dir: &Path) -> Vec<(PathBuf, u64, Option<SystemTime>)> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml" || x == "wgsl"));
    let mut out: Vec<_> = files.filter_map(|p| p.metadata().ok().map(|m| (p, m.len(), m.modified().ok()))).collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn theme_files(dir: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml"))
}

fn read_folder(dir: &Path) -> Found {
    let (mut themes, mut broken) = (Vec::new(), Vec::new());
    for path in theme_files(dir) {
        let id = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        match std::fs::read_to_string(&path).map_err(|e| Broken { id: id.clone(), error: e.to_string() }).and_then(|text| Theme::parse(&id, &text)) {
            Ok(t) => themes.push(t),
            Err(b) => broken.push(b),
        }
    }
    themes.sort_by_key(|t| t.name.to_lowercase());
    broken.sort_by(|a, b| a.id.cmp(&b.id));
    Found { themes, broken }
}

/// The watcher saw a change.
pub fn landed(s: &mut App, found: Found) {
    apply(state_mut(s), found);
}

/// The user's themes replace the built-in ones with the same id. Changes are by id, so they
/// stay on a theme whose file is rewritten.
fn apply(st: &mut ThemeState, found: Found) {
    let mut themes: Vec<Theme> = Theme::built_in().into_iter().filter(|b| !found.themes.iter().any(|t| t.id == b.id)).collect();
    themes.extend(found.themes);
    st.themes = themes;
    st.broken = found.broken;
    resolve(st);
}

fn resolve(st: &mut ThemeState) {
    let mut errors = Vec::new();
    let mut pick = |id: &str, a: Appearance| {
        let t = st.themes.iter().find(|t| t.id == id && t.appearance == a).map(|t| shown(st, t))?;
        let palette = t.palette();
        let (looks, problems) = looks_of(&t, &palette, &st.dir);
        errors.extend(problems.into_iter().map(|e| format!("{}: {e}", t.id)));
        Some((palette, t.style(), Arc::new(looks)))
    };
    let (dark, light) = (pick(&st.choice.dark, Appearance::Dark), pick(&st.choice.light, Appearance::Light));
    st.looks_dark = dark.as_ref().map(|d| d.2.clone()).unwrap_or_default();
    st.looks_light = light.as_ref().map(|l| l.2.clone()).unwrap_or_default();
    st.dark = dark.map(|(p, s, _)| (p, s));
    st.light = light.map(|(p, s, _)| (p, s));
    errors.dedup();
    if errors != st.look_errors {
        for e in &errors {
            eprintln!("rycast: theme {e}");
        }
    }
    st.look_errors = errors;
}

/// Theme `t`'s shaders and effects, its `.wgsl` files read from the themes folder (only the
/// themes in use, when they change).
fn looks_of(t: &Theme, palette: &Palette, dir: &Path) -> (Looks, Vec<String>) {
    let mut shaders = t.overrides.shaders.clone();
    for def in shaders.values_mut() {
        if let (Some(file), None) = (&def.file, &def.loaded) {
            def.loaded = std::fs::read_to_string(dir.join(file)).ok().map(Arc::from);
        }
    }
    rycast_ui::looks::resolve(&shaders, &t.overrides.effects, palette)
}


/// The changes theme `id` draws with: Settings' unsaved ones, else the saved ones.
fn changes_of<'a>(st: &'a ThemeState, id: &str) -> Option<&'a Overrides> {
    st.drafts.get(id).or_else(|| st.changes.get(id))
}

/// Theme `t` as it draws: with the user's changes laid over it.
pub fn shown(st: &ThemeState, t: &Theme) -> Theme {
    changes_of(st, &t.id).map_or_else(|| t.clone(), |c| t.changed(c))
}

/// Whether the user changed theme `id` (saved or not).
pub fn is_changed(st: &ThemeState, id: &str) -> bool {
    changes_of(st, id).is_some_and(|c| !c.is_empty())
}

/// The theme an appearance uses now.
pub fn current(st: &ThemeState, a: Appearance) -> Option<&Theme> {
    let id = match a {
        Appearance::Dark => &st.choice.dark,
        Appearance::Light => &st.choice.light,
    };
    st.themes.iter().find(|t| &t.id == id && t.appearance == a)
}

fn save(s: &mut App) {
    resolve(state_mut(s));
    let c = core(s);
    c.store.write(&CHOICE, &state(s).choice);
}

fn save_changes(s: &mut App) {
    let st = state_mut(s);
    st.changes.retain(|_, c| !c.is_empty());
    resolve(st);
    core(s).store.write(&CHANGES, &state(s).changes);
}

/// The theme `id` names (an id or name), or the one showing when it's left out.
pub fn find<'a>(s: &'a App, id: Option<&str>) -> Result<&'a Theme, Reply> {
    let st = state(s);
    match id.map(str::trim).filter(|id| !id.is_empty()) {
        None => in_use(st, showing(s)).ok_or_else(|| Reply::error(ErrorCode::NotFound, "no theme showing")),
        Some(id) => st.themes.iter().find(|t| t.id == id || t.name.eq_ignore_ascii_case(id)).ok_or_else(|| {
            let ids: Vec<_> = st.themes.iter().map(|t| t.id.as_str()).collect();
            Reply::error(ErrorCode::NotFound, format!("no theme `{id}` (themes: {})", ids.join(", ")))
        }),
    }
}

/// Changes the theme showing (Quick AI, `rycast theme change`): only what `set` names, laid
/// over the theme and its earlier changes, and kept at once. Each key is a colour token, a style
/// setting or a text style ([`Overrides::parse_changes`]).
pub fn change(s: &mut App, set: &BTreeMap<String, serde_json::Value>) -> Reply {
    if set.is_empty() {
        return Reply::error(ErrorCode::Invalid, "nothing to change: name a colour, style setting or text style and its value");
    }
    let new = match Overrides::parse_changes(set.iter().map(|(k, v)| (k.clone(), v))) {
        Ok(o) => o,
        Err(e) => return Reply::error(ErrorCode::Invalid, e),
    };
    let (id, name) = match find(s, None) {
        Ok(t) => (t.id.clone(), t.name.clone()),
        Err(r) => return r,
    };
    let st = state_mut(s);
    let saved = st.changes.entry(id.clone()).or_default();
    *saved = new.layered(saved);
    if let Some(draft) = st.drafts.get_mut(&id) {
        *draft = new.layered(draft);
    }
    save_changes(s);
    let what: Vec<_> = set.iter().map(|(k, v)| format!("{k} = {v}")).collect();
    let done = format!("{name}, with {} (the rest stays {name}; `theme reset` brings back the original)", what.join(", "));
    // A shader that doesn't compile or an effect that doesn't exist is kept (to fix with the
    // next change) but can't draw: say why.
    let prefix = format!("{id}: ");
    let problems: Vec<_> = state(s).look_errors.iter().filter_map(|e| e.strip_prefix(&prefix)).collect();
    if problems.is_empty() { Reply::done(done) } else { Reply::error(ErrorCode::Invalid, format!("{done}; but these can't draw: {}", problems.join("; "))) }
}

/// Drops every change to theme `id` (the one showing when left out), saved or not: it draws as
/// it comes again.
pub fn reset(s: &mut App, id: Option<&str>) -> Reply {
    let (id, name) = match find(s, id) {
        Ok(t) => (t.id.clone(), t.name.clone()),
        Err(r) => return r,
    };
    let st = state_mut(s);
    let had = st.changes.remove(&id).is_some_and(|c| !c.is_empty()) | st.drafts.remove(&id).is_some();
    save_changes(s);
    if had { Reply::done(format!("{name} is back as it comes")) } else { Reply::unchanged(format!("{name} has no changes")) }
}

/// `rycast theme show`: a theme as it draws (every colour, setting and text style) and the
/// user's changes to it.
pub fn show(s: &App, id: Option<&str>) -> Reply {
    let t = match find(s, id) {
        Ok(t) => t,
        Err(r) => return r,
    };
    let st = state(s);
    Reply::Theme(Box::new(rycast_control::proto::ThemeReport {
        id: t.id.clone(),
        name: t.name.clone(),
        appearance: t.appearance.word().to_owned(),
        current: current(st, t.appearance).is_some_and(|c| c.id == t.id),
        theme: shown(st, t).to_file(&t.name),
        changes: changes_of(st, &t.id).map(Overrides::to_toml).unwrap_or_default(),
    }))
}

/// Shows `mode` from now on (Settings' Appearance switch, `rycast theme appearance`).
pub fn set_mode(s: &mut App, mode: Mode) -> Reply {
    if state(s).choice.mode == mode {
        return Reply::unchanged(format!("appearance is already {}", mode.title()));
    }
    state_mut(s).choice.mode = mode;
    save(s);
    Reply::done(format!("appearance: {}", mode.title()))
}

/// Uses theme `id` for its appearance; with a fixed appearance, switches to it so it shows.
pub fn set_theme(s: &mut App, id: &str) -> Reply {
    let Some(t) = state(s).themes.iter().find(|t| t.id == id || t.name.eq_ignore_ascii_case(id)) else {
        let ids: Vec<_> = state(s).themes.iter().map(|t| t.id.as_str()).collect();
        return Reply::error(ErrorCode::NotFound, format!("no theme `{id}` (themes: {})", ids.join(", ")));
    };
    let (id, name, a) = (t.id.clone(), t.name.clone(), t.appearance);
    let st = state_mut(s);
    let changed = *st.choice.slot(a) != id || (st.choice.mode != Mode::System && appearance(st.choice.mode, false) != a);
    *st.choice.slot(a) = id;
    if st.choice.mode != Mode::System {
        st.choice.mode = if a == Appearance::Dark { Mode::Dark } else { Mode::Light };
    }
    save(s);
    if changed { Reply::done(format!("{} theme: {name}", a.word())) } else { Reply::unchanged(format!("{name} is already the {} theme", a.word())) }
}

/// Writes a copy of the theme `appearance` uses into the themes folder, with every token, for the
/// user to edit; picks the copy. Returns its path. An existing copy is kept and picked.
pub fn customize(s: &mut App, a: Appearance) -> Result<PathBuf, String> {
    let st = state(s);
    let base = in_use(st, a).map(|t| shown(st, t)).unwrap_or_else(|| plain(a));
    let id = match base.origin {
        Origin::User => base.id.clone(),
        Origin::BuiltIn => format!("{}-custom", base.id),
    };
    let path = folder(s).join(format!("{id}.toml"));
    if !path.exists() {
        std::fs::create_dir_all(folder(s)).map_err(|e| e.to_string())?;
        std::fs::write(&path, base.to_file(&format!("{} (Custom)", base.name))).map_err(|e| e.to_string())?;
    }
    // Read it now rather than wait for the watcher, so it can be picked at once.
    let found = read_folder(&folder(s));
    apply(state_mut(s), found);
    set_theme(s, &id);
    Ok(path)
}

/// The theme Settings' editor changes: the one the showing appearance uses (or, when that
/// theme's file went away, the default it falls back to), as it comes.
pub fn editing(s: &App) -> Option<&Theme> {
    in_use(state(s), showing(s))
}

/// The theme `a` uses, or the default it falls back to when that one is gone.
fn in_use(st: &ThemeState, a: Appearance) -> Option<&Theme> {
    let default = match a {
        Appearance::Dark => DEFAULT_DARK,
        Appearance::Light => DEFAULT_LIGHT,
    };
    current(st, a).or_else(|| st.themes.iter().find(|t| t.id == default))
}

/// Whether theme `id` has changes from Settings' editor not saved yet.
pub fn is_unsaved(s: &App, id: &str) -> bool {
    state(s).drafts.contains_key(id)
}

/// The file theme `id` is read from, if it is one of the user's.
pub fn path_of(s: &App, id: &str) -> PathBuf {
    folder(s).join(format!("{id}.toml"))
}

/// Changes the theme showing with `edit`, drawing it at once; Save keeps it, Revert drops it.
/// The change is laid over the theme like any other ([`change`]).
fn edit(s: &mut App, edit: impl FnOnce(&mut Overrides) -> Result<(), String>) -> Result<(), String> {
    let Some(id) = editing(s).map(|t| t.id.clone()) else { return Err("no theme to change".into()) };
    let st = state_mut(s);
    let saved = st.changes.get(&id).cloned().unwrap_or_default();
    edit(st.drafts.entry(id).or_insert(saved))?;
    resolve(st);
    Ok(())
}

/// Sets `token` of the theme showing to `color` ([`edit`]).
pub fn set_color(s: &mut App, token: Token, color: rune::Color) -> Result<(), String> {
    edit(s, |o| {
        o.colors.set(token, color);
        Ok(())
    })
}

/// Sets a style setting of the theme showing ([`edit`]).
pub fn set_style(s: &mut App, knob: Knob, value: &Value) -> Result<(), String> {
    edit(s, |o| if o.style.set(knob, value) { Ok(()) } else { Err(format!("{} can't be {value:?}", knob.key())) })
}

/// Sets a text style of the theme showing ([`edit`]).
pub fn set_type(s: &mut App, token: TypeToken, ty: Type) -> Result<(), String> {
    edit(s, |o| {
        o.types.set(token, ty);
        Ok(())
    })
}

/// Keeps the showing theme's unsaved changes from Settings' editor.
pub fn save_edits(s: &mut App) {
    let Some(id) = editing(s).map(|t| t.id.clone()) else { return };
    let st = state_mut(s);
    if let Some(draft) = st.drafts.remove(&id) {
        st.changes.insert(id, draft);
        save_changes(s);
    }
}

/// Drops the showing theme's unsaved changes from Settings' editor.
pub fn revert_edits(s: &mut App) {
    let Some(id) = editing(s).map(|t| t.id.clone()) else { return };
    let st = state_mut(s);
    if st.drafts.remove(&id).is_some() {
        resolve(st);
    }
}

/// A theme for `a` from its base palette alone.
fn plain(a: Appearance) -> Theme {
    Theme { id: a.word().to_owned(), name: a.word().to_owned(), appearance: a, overrides: Overrides::default(), origin: Origin::BuiltIn }
}

/// `rycast theme`: the choice and every theme.
pub fn report(s: &App) -> Reply {
    let st = state(s);
    let themes = st
        .themes
        .iter()
        .map(|t| rycast_control::proto::ThemeInfo {
            id: t.id.clone(),
            name: t.name.clone(),
            appearance: t.appearance.word().to_owned(),
            user: t.origin == Origin::User,
            current: current(st, t.appearance).is_some_and(|c| c.id == t.id),
            changed: is_changed(st, &t.id),
        })
        .collect();
    Reply::Themes(Box::new(rycast_control::proto::ThemesReport {
        appearance: st.choice.mode.title().to_lowercase(),
        folder: folder(s).display().to_string(),
        themes,
        broken: st.broken.iter().map(ToString::to_string).chain(st.look_errors.iter().cloned()).collect(),
    }))
}
