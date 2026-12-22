//! Which model Quick AI asks with: `rycast ai model` and `rycast ai models` over OpenCode's model
//! list, and the pick kept across launches. The ⌘P menu that shows them is the launcher's
//! (`surfaces/quick_ai`).

use rycast_ai::models::{PICK, Pick};
use rycast_control::proto::ModelInfo;
use rycast_control::{ErrorCode, Reply};

use crate::machine::Event;
use crate::offered::Models;
use crate::{QuickAiHost, dispatch};

/// The value "Default" has in the menu and on the command line (a model's is its
/// `provider/model`).
pub const DEFAULT: &str = "default";

/// `rycast ai model MODEL|default`: by `provider/model`, its model id, or its name (case
/// ignored). Without
/// OpenCode's list, any `provider/model` is taken as written.
pub fn pick(h: &mut dyn QuickAiHost, wanted: &str) -> Reply {
    let wanted = wanted.trim();
    let pick = if wanted.eq_ignore_ascii_case(DEFAULT) {
        Pick::Default
    } else {
        let m = &h.quick_ai().m;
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
    if pick == h.quick_ai().m.pick {
        return Reply::unchanged(format!("already asking with {}", describe(h, &pick)));
    }
    let said = describe(h, &pick);
    dispatch(h, Event::PickModel(pick));
    Reply::done(format!("asking with {said}"))
}

fn describe(h: &dyn QuickAiHost, pick: &Pick) -> String {
    let m = &h.quick_ai().m;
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
pub fn list(h: &mut dyn QuickAiHost) -> Reply {
    dispatch(h, Event::Show);
    let m = &h.quick_ai().m;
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
pub fn load(h: &mut dyn QuickAiHost) {
    let pick = h.services().store.read(&PICK);
    h.quick_ai_mut().m.pick = pick;
}

pub fn save(h: &dyn QuickAiHost) {
    h.services().store.write(&PICK, &h.quick_ai().m.pick);
}
