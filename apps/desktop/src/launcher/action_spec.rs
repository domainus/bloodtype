//! Action panel data as plugins write it (the contract's `ActionSpec` and `ActionSection`), read
//! once into [`Section`]s of [`ActionSpec`]s whose [`Does`] carries only what its kind uses. A
//! field that doesn't go with its kind (or a missing one it needs) fails the render, naming it,
//! instead of drawing an action that does nothing.
//!
//! The built-in kinds follow Raycast's `Action.*` components (developers.raycast.com, "Actions"):
//! CopyToClipboard, Paste, Open, OpenInBrowser, OpenWith, ShowInFinder, Trash, Push, PickDate,
//! CreateSnippet, CreateQuicklink, ActionPanel.Submenu and ToggleQuickLook.

use rycast_catalog::Icon;
use serde::Deserialize;
use serde_json::Value as Json;

/// How an action draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Default,
    /// Drawn in red: it removes something.
    Destructive,
}

/// What a plugin's action does.
#[derive(Clone, Debug, PartialEq)]
pub enum Does {
    /// `onAction(id, itemId, props)`.
    Plugin { id: String },
    Copy { content: String },
    Paste { content: String },
    /// A URL or path, in `app` when given.
    Open { target: String, app: Option<String> },
    OpenInBrowser { url: String },
    /// Lists the installed apps to open `target` in.
    OpenWith { target: String },
    ShowInFinder { path: String },
    Trash { paths: Vec<String> },
    /// One of the plugin's own views.
    Push { view: String, props: Json },
    /// Asks for a date, then `onAction(id, itemId, props, date)`.
    PickDate { id: String },
    CreateSnippet { text: String, name: String, keyword: String },
    CreateQuicklink { link: String, name: String, keyword: String },
    Submenu { sections: Vec<Section> },
    ToggleQuickLook,
}

/// One action, read.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionSpec {
    pub title: String,
    pub icon: Icon,
    pub shortcut: Option<String>,
    pub style: Style,
    pub does: Does,
}

impl ActionSpec {
    /// A Plugin action (the host's own forms use these too).
    pub fn plugin(id: &str, title: &str) -> Self {
        ActionSpec { title: title.to_owned(), icon: Icon::None, shortcut: None, style: Style::Default, does: Does::Plugin { id: id.to_owned() } }
    }
}

/// A group of actions: under a heading when it has a title, with a line above it when it isn't
/// the first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    pub title: Option<String>,
    pub actions: Vec<ActionSpec>,
}

/// A view's or row's actions, in the sections the plugin grouped them in. Actions listed loose
/// between sections form untitled ones.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(try_from = "Vec<Json>")]
pub struct Actions(pub Vec<Section>);

impl Actions {
    pub fn iter(&self) -> impl Iterator<Item = &ActionSpec> {
        self.0.iter().flat_map(|s| &s.actions)
    }

    pub fn first(&self) -> Option<&ActionSpec> {
        self.iter().next()
    }

    pub fn is_empty(&self) -> bool {
        self.iter().next().is_none()
    }

    /// One untitled section of `actions`.
    pub fn flat(actions: Vec<ActionSpec>) -> Self {
        Actions(vec![Section { title: None, actions }])
    }
}

impl TryFrom<Vec<Json>> for Actions {
    type Error = String;

    fn try_from(entries: Vec<Json>) -> Result<Self, String> {
        let mut sections: Vec<Section> = Vec::new();
        // Loose actions gather into an untitled section until the next titled one.
        let mut loose: Option<Section> = None;
        for entry in entries {
            if entry.get("section").is_some() {
                let spec: SectionFields = serde_json::from_value(entry).map_err(|e| format!("action section: {e}"))?;
                sections.extend(loose.take());
                let actions = spec.actions.into_iter().map(read).collect::<Result<_, _>>()?;
                sections.push(Section { title: Some(spec.section).filter(|t| !t.is_empty()), actions });
            } else {
                let action = read(entry)?;
                loose.get_or_insert_with(Section::default).actions.push(action);
            }
        }
        sections.extend(loose);
        Ok(Actions(sections))
    }
}

#[derive(Deserialize)]
struct SectionFields {
    section: String,
    #[serde(default)]
    actions: Vec<Json>,
}

/// The contract's `ActionSpec`, as plugins write it.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Fields {
    kind: Option<String>,
    id: Option<String>,
    title: Option<String>,
    icon: Icon,
    shortcut: Option<String>,
    style: Option<String>,
    content: Option<String>,
    target: Option<Json>,
    app: Option<String>,
    view: Option<String>,
    props: Option<Json>,
    name: Option<String>,
    keyword: Option<String>,
    actions: Option<Actions>,
}

fn read(entry: Json) -> Result<ActionSpec, String> {
    let f: Fields = serde_json::from_value(entry).map_err(|e| format!("action: {e}"))?;
    let kind = f.kind.clone().unwrap_or_else(|| "Plugin".to_owned());
    let label = f.title.clone().unwrap_or_else(|| kind.clone());
    let err = |what: &str| format!("action “{label}” ({kind}): {what}");
    // Every field this kind takes; any other one set is a mistake worth naming.
    let takes: &[&str] = match kind.as_str() {
        "Plugin" | "PickDate" => &["id"],
        "Copy" | "Paste" => &["content"],
        "Open" => &["target", "app"],
        "OpenInBrowser" | "OpenWith" | "ShowInFinder" | "Trash" => &["target"],
        "Push" => &["view", "props"],
        "CreateSnippet" => &["content", "name", "keyword"],
        "CreateQuicklink" => &["target", "name", "keyword"],
        "Submenu" => &["actions"],
        "ToggleQuickLook" => &[],
        other => return Err(err(&format!("`{other}` isn't an action kind"))),
    };
    let set = [
        ("id", f.id.is_some()),
        ("content", f.content.is_some()),
        ("target", f.target.is_some()),
        ("app", f.app.is_some()),
        ("view", f.view.is_some()),
        ("props", f.props.is_some()),
        ("name", f.name.is_some()),
        ("keyword", f.keyword.is_some()),
        ("actions", f.actions.is_some()),
    ];
    if let Some((field, _)) = set.iter().find(|(name, is)| *is && !takes.contains(name)) {
        return Err(err(&format!("takes no `{field}`")));
    }
    let need = |v: Option<String>, field: &str| v.ok_or_else(|| err(&format!("needs `{field}`")));
    let target = || -> Result<String, String> {
        match &f.target {
            Some(Json::String(t)) => Ok(t.clone()),
            Some(_) => Err(err("`target` must be a string")),
            None => Err(err("needs `target`")),
        }
    };
    let titled = || need(f.title.clone(), "title");
    let (does, title, shortcut, style) = match kind.as_str() {
        "Plugin" => (Does::Plugin { id: need(f.id.clone(), "id")? }, titled()?, None, Style::Default),
        "PickDate" => (Does::PickDate { id: need(f.id.clone(), "id")? }, titled()?, None, Style::Default),
        "Copy" => (Does::Copy { content: need(f.content.clone(), "content")? }, "Copy to Clipboard".into(), None, Style::Default),
        "Paste" => (Does::Paste { content: need(f.content.clone(), "content")? }, "Paste".into(), None, Style::Default),
        "Open" => (Does::Open { target: target()?, app: f.app.clone() }, f.app.as_ref().map_or_else(|| "Open".into(), |a| format!("Open in {a}")), None, Style::Default),
        "OpenInBrowser" => (Does::OpenInBrowser { url: target()? }, "Open in Browser".into(), None, Style::Default),
        "OpenWith" => (Does::OpenWith { target: target()? }, "Open With…".into(), Some("cmd+shift+o"), Style::Default),
        "ShowInFinder" => (Does::ShowInFinder { path: target()? }, if cfg!(target_os = "macos") { "Show in Finder" } else { "Show in Folder" }.into(), Some("cmd+shift+f"), Style::Default),
        "Trash" => {
            let paths = match &f.target {
                Some(Json::String(t)) => vec![t.clone()],
                Some(Json::Array(l)) => l.iter().map(|p| p.as_str().map(str::to_owned).ok_or_else(|| err("`target` must hold strings"))).collect::<Result<_, _>>()?,
                Some(_) => return Err(err("`target` must be a path or a list of paths")),
                None => return Err(err("needs `target`")),
            };
            (Does::Trash { paths }, "Move to Trash".into(), Some("ctrl+x"), Style::Destructive)
        }
        "Push" => (Does::Push { view: need(f.view.clone(), "view")?, props: f.props.clone().unwrap_or(Json::Null) }, titled()?, None, Style::Default),
        "CreateSnippet" => (
            Does::CreateSnippet { text: need(f.content.clone(), "content")?, name: f.name.clone().unwrap_or_default(), keyword: f.keyword.clone().unwrap_or_default() },
            "Save as Snippet".into(),
            None,
            Style::Default,
        ),
        "CreateQuicklink" => (
            Does::CreateQuicklink { link: target()?, name: f.name.clone().unwrap_or_default(), keyword: f.keyword.clone().unwrap_or_default() },
            "Save as Quicklink".into(),
            None,
            Style::Default,
        ),
        "Submenu" => (Does::Submenu { sections: f.actions.clone().ok_or_else(|| err("needs `actions`"))?.0 }, titled()?, None, Style::Default),
        _ => (Does::ToggleQuickLook, "Quick Look".into(), Some("cmd+y"), Style::Default),
    };
    let style = match f.style.as_deref() {
        None => style,
        Some("default") => Style::Default,
        Some("destructive") => Style::Destructive,
        Some(other) => return Err(err(&format!("`{other}` isn't a style (default, destructive)"))),
    };
    Ok(ActionSpec { title: f.title.unwrap_or(title), icon: f.icon, shortcut: f.shortcut.or(shortcut.map(str::to_owned)), style, does })
}
