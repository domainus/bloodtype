//! Quick AI's model menu (⌘P), on the search bar's dropdown that plugin lists use
//! (`launcher::list::dropdown_button` / `dropdown_panel`): Quick AI's frame carries a
//! [`Dropdown`] of OpenCode's models, grouped by provider, and the frame's `live.filter` is the
//! pick. Picking one (↵, a click, `rycast filter`, `rycast ai model`) lands in [`pick`].
//!
//! Raycast's Quick AI has the same ⌘P model menu; Tinycast has none (one provider, one model).
//! Choosing which models show and a default in Settings come later: they'd narrow [`dropdown`]'s
//! list and seed [`Pick`], nothing else here changes.

use rycast_ai::models::{Catalog, ModelRef, PICK, Pick};
use rycast_control::proto::ModelInfo;
use rycast_control::{ErrorCode, Reply};

use super::machine::{Event, Models};
use super::{dispatch, state};
use crate::App;
use crate::launcher::views::{Content, Dropdown, DropdownOption, Section, Source};

/// The value "Default" has in the menu (a model's value is its `provider/model`).
const DEFAULT: &str = "default";

/// The menu for `catalog`: "Default" first, then each provider's models under its name.
fn dropdown(catalog: &Catalog, pick: &Pick) -> Dropdown {
    let default = match &catalog.default {
        Some(m) => format!("Default ({})", catalog.name_of(m)),
        None => "Default".into(),
    };
    let mut options = vec![DropdownOption { title: default, value: DEFAULT.into(), ..DropdownOption::default() }];
    let mut sections = vec![Section::default()];
    // A pick OpenCode no longer lists (its provider signed out) still shows, so the bar says
    // what questions go to.
    if let Pick::Model(m) = pick
        && catalog.get(m).is_none()
    {
        options.push(DropdownOption { title: format!("{m} (unavailable)"), value: m.to_string(), ..DropdownOption::default() });
    }
    for model in &catalog.models {
        if sections.last().and_then(|s| s.title.as_deref()) != Some(model.provider_name.as_str()) {
            sections.push(Section { title: Some(model.provider_name.clone()), subtitle: None });
        }
        options.push(DropdownOption { title: model.name.clone(), value: model.model.to_string(), section: sections.len() - 1, ..DropdownOption::default() });
    }
    Dropdown { tooltip: Some("Model".into()), options, sections, value: None, store: false }
}

fn value(pick: &Pick) -> String {
    match pick {
        Pick::Default => DEFAULT.into(),
        Pick::Model(m) => m.to_string(),
    }
}

/// Puts the menu on Quick AI's frame (when it's on the stack). No list yet, no menu: ⌘P does
/// nothing until OpenCode answers.
pub fn show(s: &mut App) {
    let m = &state(s).m;
    let (menu, filter) = match &m.models {
        Models::Loaded(c) => (Some(dropdown(c, &m.pick)), Some(value(&m.pick))),
        Models::Unknown | Models::Loading | Models::Failed(_) => (None, None),
    };
    for frame in s.launcher.stack.iter_mut().filter(|f| f.source == Source::Ai) {
        if let Content::Ready { data, .. } = &mut frame.content {
            data.dropdown.clone_from(&menu);
        }
        frame.live.filter.clone_from(&filter);
    }
}

/// The menu's choice `index` was picked.
pub fn pick_at(s: &mut App, index: usize) {
    let Some(frame) = s.launcher.stack.last() else { return };
    let Some(value) = frame.data().and_then(|d| d.dropdown.as_ref()).and_then(|d| d.options.get(index)).map(|o| o.value.clone()) else { return };
    let pick = if value == DEFAULT {
        Pick::Default
    } else {
        match value.parse::<ModelRef>() {
            Ok(m) => Pick::Model(m),
            Err(_) => return,
        }
    };
    dispatch(s, Event::PickModel(pick));
}

/// `rycast ai model MODEL|default`: by `provider/model`, its model id, or its name (case
/// ignored). Without
/// OpenCode's list, any `provider/model` is taken as written.
pub fn pick(s: &mut App, wanted: &str) -> Reply {
    let wanted = wanted.trim();
    let pick = if wanted.eq_ignore_ascii_case(DEFAULT) {
        Pick::Default
    } else {
        let m = &state(s).m;
        let found = match m.catalog() {
            Some(c) => {
                let by = |f: &dyn Fn(&rycast_ai::models::Model) -> bool| c.models.iter().find(|x| f(x));
                by(&|x| x.model.to_string() == wanted).or_else(|| by(&|x| x.model.id == wanted)).or_else(|| by(&|x| x.name.eq_ignore_ascii_case(wanted))).map(|x| x.model.clone())
            }
            None => wanted.parse().ok(),
        };
        match found {
            Some(model) => Pick::Model(model),
            None if m.catalog().is_some() => return Reply::error(ErrorCode::NotFound, format!("OpenCode offers no model `{wanted}` (rycast ai models lists them)")),
            None => return Reply::error(ErrorCode::Invalid, format!("`{wanted}` isn't a model: write it provider/model, or default")),
        }
    };
    if pick == state(s).m.pick {
        return Reply::unchanged(format!("already asking with {}", describe(s, &pick)));
    }
    let said = describe(s, &pick);
    dispatch(s, Event::PickModel(pick));
    Reply::done(format!("asking with {said}"))
}

fn describe(s: &App, pick: &Pick) -> String {
    let m = &state(s).m;
    match (pick, m.catalog()) {
        (Pick::Default, Some(c)) => match &c.default {
            Some(d) => format!("OpenCode's default, {}", c.name_of(d)),
            None => "OpenCode's default".into(),
        },
        (Pick::Default, None) => "OpenCode's default".into(),
        (Pick::Model(x), Some(c)) => c.name_of(x),
        (Pick::Model(x), None) => x.to_string(),
    }
}

/// `rycast ai models`. Asks OpenCode again (finding it first, if need be) so the next call
/// is current.
pub fn list(s: &mut App) -> Reply {
    dispatch(s, Event::Show);
    let m = &state(s).m;
    match &m.models {
        Models::Loaded(c) => {
            let wanted = m.wanted();
            let models = c
                .models
                .iter()
                .map(|x| ModelInfo {
                    id: x.model.to_string(),
                    name: x.name.clone(),
                    provider: x.provider_name.clone(),
                    picked: wanted.as_ref() == Some(&x.model),
                    default: c.default.as_ref() == Some(&x.model),
                })
                .collect();
            Reply::Models { models, picked_default: m.pick == Pick::Default }
        }
        Models::Failed(e) => Reply::error(ErrorCode::Failed, e.clone()),
        Models::Unknown | Models::Loading => Reply::error(ErrorCode::Busy, "asking OpenCode for its models: try again in a moment"),
    }
}

/// Reads the pick kept from the last run.
pub fn load(s: &mut App) {
    let pick = super::history::store(s).read(&PICK);
    super::state_mut(s).m.pick = pick;
}

pub fn save(s: &App) {
    super::history::store(s).write(&PICK, &state(s).m.pick);
}
