//! Themes: which appearance shows (follow the system, or always light or dark), the theme each
//! appearance uses, and the user's own themes, read from `<config>/themes/*.toml` and read again
//! whenever one changes (a watcher thread compares the folder's files every [`WATCH_EVERY`]).
//! Every view draws with [`palette`]. The theme files' format is `rycast_ui::theme`'s.
//!
//! After Raycast's Settings → Appearance: a light and a dark theme, and "follow system
//! appearance". Raycast's themes are a store of presets; here a theme is a file to edit, by hand
//! or in Settings → Appearance's editor ([`set_color`], [`save_edits`], [`revert_edits`]), whose
//! changes draw at once and reach the file on Save.

pub mod view;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use rycast_control::{ErrorCode, Reply};
use rycast_kernel::{Feature, KernelBuilder, Slot};
use rycast_store::Doc;
use rycast_ui::theme::{Broken, Colors, DEFAULT_DARK, DEFAULT_LIGHT, Origin};
use rycast_ui::{Appearance, Palette, Theme, Token};
use serde::{Deserialize, Serialize};

use crate::App;
use crate::shell::core::{Inbox, Msg, core};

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

/// How often the watcher looks at the themes folder.
const WATCH_EVERY: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct ThemeState {
    pub choice: Choice,
    /// The built-in themes, then the user's by name.
    pub themes: Vec<Theme>,
    /// Theme files that could not be read: Settings shows why.
    pub broken: Vec<Broken>,
    /// Themes edited in Settings and not saved yet, by id, with the colours their files hold
    /// (what Revert puts back). Their edited colours are in `themes`.
    unsaved: BTreeMap<String, Colors>,
    /// Each appearance's palette, resolved when the choice or the themes change.
    dark: Option<Palette>,
    light: Option<Palette>,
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
pub fn palette(s: &App, system_dark: bool) -> Palette {
    if let Some(look) = rycast_ui::look::palette() {
        return look;
    }
    let st = state(s);
    st.system_dark.store(system_dark, Ordering::Relaxed);
    let appearance = appearance(st.choice.mode, system_dark);
    let cached = match appearance {
        Appearance::Dark => st.dark,
        Appearance::Light => st.light,
    };
    cached.unwrap_or_else(|| Palette::base(appearance))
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
    let choice = core(s).store.read(&CHOICE);
    let found = read_folder(&folder(s));
    let st = state_mut(s);
    st.choice = choice;
    apply(st, found);
}

/// Starts the watcher (once the window exists, so its messages wake it).
pub fn watch(s: &App) {
    let (dir, inbox) = (folder(s), core(s).inbox.clone());
    let spawned = std::thread::Builder::new().name("rycast-themes".into()).spawn(move || watcher(&dir, &inbox));
    if let Err(e) = spawned {
        eprintln!("rycast: theme watcher: {e}");
    }
}

fn watcher(dir: &Path, inbox: &Inbox) {
    let mut seen = stamp(dir);
    loop {
        std::thread::sleep(WATCH_EVERY);
        let now = stamp(dir);
        if now != seen {
            seen = now;
            inbox.send(Msg::Themes(read_folder(dir)));
        }
    }
}

/// Each theme file's name, size and modified time: what changes when one is saved.
fn stamp(dir: &Path) -> Vec<(PathBuf, u64, Option<SystemTime>)> {
    let mut out: Vec<_> = theme_files(dir).filter_map(|p| p.metadata().ok().map(|m| (p, m.len(), m.modified().ok()))).collect();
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

/// The user's themes replace the built-in ones with the same id. A theme with unsaved edits
/// keeps them: what its file now holds becomes what Revert puts back (and an edited theme whose
/// file went away drops its edits).
fn apply(st: &mut ThemeState, found: Found) {
    let mut themes: Vec<Theme> = Theme::built_in().into_iter().filter(|b| !found.themes.iter().any(|t| t.id == b.id)).collect();
    themes.extend(found.themes);
    let unsaved = std::mem::take(&mut st.unsaved);
    for (id, _) in unsaved {
        let edited = st.themes.iter().find(|t| t.id == id).map(|t| t.colors.clone());
        if let (Some(edited), Some(t)) = (edited, themes.iter_mut().find(|t| t.id == id && t.origin == Origin::User)) {
            let on_disk = std::mem::replace(&mut t.colors, edited);
            st.unsaved.insert(id, on_disk);
        }
    }
    st.themes = themes;
    st.broken = found.broken;
    resolve(st);
}

fn resolve(st: &mut ThemeState) {
    let pick = |id: &str, a: Appearance| st.themes.iter().find(|t| t.id == id && t.appearance == a).map(Theme::palette);
    st.dark = pick(&st.choice.dark, Appearance::Dark);
    st.light = pick(&st.choice.light, Appearance::Light);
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
    let base = in_use(st, a).cloned().unwrap_or_else(|| plain(a));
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
/// theme's file went away, the default it falls back to).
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

/// Whether theme `id` has edits not yet saved to its file.
pub fn is_unsaved(s: &App, id: &str) -> bool {
    state(s).unsaved.contains_key(id)
}

/// The file theme `id` is (or would be) saved in.
pub fn path_of(s: &App, id: &str) -> PathBuf {
    folder(s).join(format!("{id}.toml"))
}

/// Sets `token` of the theme showing to `color`, drawing it at once; Save writes it to the
/// theme's file. A built-in theme can't change, so the first edit makes it a file of the user's
/// own first ([`customize`]) and edits that.
pub fn set_color(s: &mut App, token: Token, color: rune::Color) -> Result<(), String> {
    let a = showing(s);
    if editing(s).is_none_or(|t| t.origin == Origin::BuiltIn) {
        customize(s, a)?;
    }
    let st = state_mut(s);
    let id = match a {
        Appearance::Dark => st.choice.dark.clone(),
        Appearance::Light => st.choice.light.clone(),
    };
    let Some(t) = st.themes.iter_mut().find(|t| t.id == id && t.appearance == a) else { return Err(format!("no theme `{id}`")) };
    st.unsaved.entry(id).or_insert_with(|| t.colors.clone());
    t.colors.set(token, color);
    resolve(st);
    Ok(())
}

/// Writes the theme showing, edits and all, to its file. Returns the file's path.
pub fn save_edits(s: &mut App) -> Result<PathBuf, String> {
    let Some(t) = editing(s).cloned() else { return Err("no theme to save".into()) };
    let path = path_of(s, &t.id);
    std::fs::create_dir_all(folder(s)).map_err(|e| e.to_string())?;
    std::fs::write(&path, t.to_file(&t.name)).map_err(|e| e.to_string())?;
    state_mut(s).unsaved.remove(&t.id);
    Ok(path)
}

/// Puts back what the showing theme's file holds, dropping its unsaved edits.
pub fn revert_edits(s: &mut App) {
    let Some(id) = editing(s).map(|t| t.id.clone()) else { return };
    let st = state_mut(s);
    if let Some(saved) = st.unsaved.remove(&id) {
        if let Some(t) = st.themes.iter_mut().find(|t| t.id == id) {
            t.colors = saved;
        }
        resolve(st);
    }
}

/// A theme for `a` from its base palette alone.
fn plain(a: Appearance) -> Theme {
    Theme { id: a.word().to_owned(), name: a.word().to_owned(), appearance: a, colors: Default::default(), origin: Origin::BuiltIn }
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
        })
        .collect();
    Reply::Themes(Box::new(rycast_control::proto::ThemesReport {
        appearance: st.choice.mode.title().to_lowercase(),
        folder: folder(s).display().to_string(),
        themes,
        broken: st.broken.iter().map(ToString::to_string).collect(),
    }))
}
