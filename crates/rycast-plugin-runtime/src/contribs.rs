//! What a plugin contributes, as the host reads it. Functions stay inside the plugin's VM (as
//! pinned [`JsFn`]s); everything else is plain data the desktop can copy.

use rune_psychoscript::{Data, JsFn};
use rycast_catalog::Icon;

/// A root-search command (`AddCommand`, and the command each visible `AddView` adds).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommandInfo {
    /// `<plugin id>.<local id>`.
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub keywords: Vec<String>,
    pub icon: Icon,
    /// A chord the plugin suggests; never bound until the user accepts it.
    pub hotkey: Option<String>,
    /// The values the command asks for before it runs (at most [`MAX_ARGUMENTS`]).
    pub arguments: Vec<ArgumentInfo>,
    /// Opens this view instead of running JS (commands added by `AddView`).
    pub opens_view: Option<String>,
    /// Left out of root search: it runs only by its action id (`hidden`).
    pub hidden: bool,
}

/// How many arguments a command may ask for (Raycast's limit too).
pub const MAX_ARGUMENTS: usize = 3;

/// One value a command asks for (`ArgumentSpec`).
#[derive(Clone, Debug, PartialEq)]
pub struct ArgumentInfo {
    /// Its key in `props.arguments`.
    pub name: String,
    pub placeholder: String,
    pub kind: ArgumentKind,
    pub required: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ArgumentKind {
    Text,
    /// Text the field hides.
    Password,
    /// A choice among (title, value) pairs; it starts at the first.
    Dropdown(Vec<(String, String)>),
}

/// One row of an `AddItems` group.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemInfo {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub keywords: Vec<String>,
    pub icon: Icon,
    /// Names the typed text the row takes (`Query`), when it takes one.
    pub argument: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupInfo {
    pub id: String,
    pub items: Vec<ItemInfo>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewInfo {
    pub id: String,
    pub title: String,
    /// The optional hooks the view defines, so the host calls only those.
    pub hooks: Vec<ViewHook>,
}

/// One `AddCalc` set, kept as the plugin wrote it: the calculator parses it (`rycast_calc::SetSpec`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CalcInfo {
    pub id: String,
    pub spec: Data,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FallbackInfo {
    pub id: String,
    /// With `{query}` where the typed text goes.
    pub title: String,
    pub icon: Icon,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TaskInfo {
    pub id: String,
    pub trigger: TaskTrigger,
}

/// When a background task runs.
#[derive(Clone, Debug, PartialEq)]
pub enum TaskTrigger {
    /// Every this many seconds (at least [`MIN_TASK_INTERVAL`]).
    Every(f64),
    /// Whenever the host event happens.
    On(HostEvent),
}

impl Default for TaskTrigger {
    fn default() -> Self {
        TaskTrigger::Every(MIN_TASK_INTERVAL)
    }
}

/// A host event a background task can run on (`AddBackgroundTask`'s `on`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostEvent {
    /// The clipboard changed.
    Clipboard,
    /// The plugin loaded, or the user's calendars or events changed (or the computer woke).
    Calendar,
}

/// The shortest interval a background task may ask for, in seconds.
pub const MIN_TASK_INTERVAL: f64 = 10.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriggerInfo {
    pub keyword: String,
    /// A static replacement; `None` means the plugin computes it (`expand`).
    pub text: Option<String>,
}

/// What kind of value a preference holds, parsed from `AddPreference`'s `type`.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum PrefKind {
    #[default]
    Text,
    /// Kept in the system keychain, never in `preferences.json` or on the command line.
    Secret,
    Checkbox,
    Dropdown { options: Vec<String> },
}

impl PrefKind {
    /// The `type` a plugin writes for it.
    pub fn name(&self) -> &'static str {
        match self {
            PrefKind::Text => "text",
            PrefKind::Secret => "secret",
            PrefKind::Checkbox => "checkbox",
            PrefKind::Dropdown { .. } => "dropdown",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PreferenceInfo {
    pub id: String,
    pub title: String,
    pub kind: PrefKind,
    pub description: Option<String>,
    pub default: Data,
}

/// Everything one plugin contributed, plus the functions behind it.
#[derive(Default)]
pub(crate) struct Contribs {
    pub commands: Vec<(CommandInfo, Option<JsFn>)>,
    pub groups: Vec<(GroupInfo, JsFn)>,
    pub views: Vec<(ViewInfo, ViewFns)>,
    pub fallbacks: Vec<(FallbackInfo, JsFn)>,
    pub calcs: Vec<CalcInfo>,
    pub tasks: Vec<(TaskInfo, JsFn)>,
    pub triggers: Vec<(TriggerInfo, Option<JsFn>)>,
    pub prefs: Vec<PreferenceInfo>,
}

pub(crate) struct ViewFns {
    pub render: JsFn,
    pub on_action: Option<JsFn>,
    pub on_submit: Option<JsFn>,
    pub on_change: Option<JsFn>,
    pub on_search: Option<JsFn>,
    pub on_selection_change: Option<JsFn>,
    pub on_dropdown_change: Option<JsFn>,
    pub on_load_more: Option<JsFn>,
}

impl ViewFns {
    /// The hooks this view defines.
    pub fn hooks(&self) -> Vec<ViewHook> {
        ViewHook::ALL.into_iter().filter(|h| self.get(*h).is_some()).collect()
    }

    fn get(&self, hook: ViewHook) -> Option<JsFn> {
        match hook {
            ViewHook::Render => Some(self.render.clone()),
            ViewHook::Action => self.on_action.clone(),
            ViewHook::Submit => self.on_submit.clone(),
            ViewHook::Change => self.on_change.clone(),
            ViewHook::Search => self.on_search.clone(),
            ViewHook::SelectionChange => self.on_selection_change.clone(),
            ViewHook::DropdownChange => self.on_dropdown_change.clone(),
            ViewHook::LoadMore => self.on_load_more.clone(),
        }
    }
}

/// A copy of one plugin's contributions, without its functions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub plugin: String,
    pub name: String,
    pub permissions: Vec<rycast_plugin_spec::Permission>,
    pub commands: Vec<CommandInfo>,
    pub groups: Vec<GroupInfo>,
    pub views: Vec<ViewInfo>,
    pub fallbacks: Vec<FallbackInfo>,
    pub calcs: Vec<CalcInfo>,
    pub tasks: Vec<TaskInfo>,
    pub triggers: Vec<TriggerInfo>,
    pub prefs: Vec<PreferenceInfo>,
}

impl Contribs {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            commands: self.commands.iter().map(|(c, _)| c.clone()).collect(),
            groups: self.groups.iter().map(|(g, _)| g.clone()).collect(),
            views: self.views.iter().map(|(v, _)| v.clone()).collect(),
            fallbacks: self.fallbacks.iter().map(|(f, _)| f.clone()).collect(),
            calcs: self.calcs.clone(),
            tasks: self.tasks.iter().map(|(t, _)| t.clone()).collect(),
            triggers: self.triggers.iter().map(|(t, _)| t.clone()).collect(),
            prefs: self.prefs.clone(),
            ..Snapshot::default()
        }
    }
}

/// Which plugin function to call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A command's `run` (full id `plugin.local`).
    Command(String),
    /// An item group's `run(itemId)`.
    Group(String),
    View(String, ViewHook),
    Fallback(String),
    Task(String),
    /// A trigger's `expand()`, by keyword.
    Trigger(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewHook {
    Render,
    Action,
    Submit,
    /// A form field changed: `onChange(fieldId, values, props)`.
    Change,
    Search,
    SelectionChange,
    DropdownChange,
    LoadMore,
}

impl ViewHook {
    pub const ALL: [ViewHook; 8] = [Self::Render, Self::Action, Self::Submit, Self::Change, Self::Search, Self::SelectionChange, Self::DropdownChange, Self::LoadMore];
}

impl Contribs {
    pub fn find(&self, target: &Target) -> Option<JsFn> {
        match target {
            Target::Command(id) => self.commands.iter().find(|(c, _)| &c.id == id).and_then(|(_, f)| f.clone()),
            Target::Group(id) => self.groups.iter().find(|(g, _)| &g.id == id).map(|(_, f)| f.clone()),
            Target::View(id, hook) => self.views.iter().find(|(v, _)| &v.id == id).and_then(|(_, f)| f.get(*hook)),
            Target::Fallback(id) => self.fallbacks.iter().find(|(x, _)| &x.id == id).map(|(_, f)| f.clone()),
            Target::Task(id) => self.tasks.iter().find(|(t, _)| &t.id == id).map(|(_, f)| f.clone()),
            Target::Trigger(k) => self.triggers.iter().find(|(t, _)| &t.keyword == k).and_then(|(_, f)| f.clone()),
        }
    }
}
