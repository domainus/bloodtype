//! The models Quick AI can ask with: what OpenCode offers, and the one the user picked.
//!
//! OpenCode lists the chat models of every provider the user has set up (`GET /api/model`,
//! `packages/protocol/src/groups/model.ts`), names its default (`GET /api/model/default`) and
//! its providers (`GET /api/provider`). A session takes a model when it's created
//! (`POST /api/session` `model`) or switches to one (`POST /api/session/:id/model`); both read
//! a `Model.Ref`, `{ providerID, id }` (`packages/schema/src/model.ts`).
//!
//! Like Raycast's Quick AI model menu (⌘P), the pick is kept across launches. "Default" follows
//! whatever OpenCode's default is, so changing it in OpenCode changes Quick AI too.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The pick, kept across launches.
pub const PICK: rycast_store::Doc<Pick> = rycast_store::Doc::new("model");

/// A model as OpenCode names it, written `provider/model` (OpenCode's own `Model.Ref.parse`
/// spelling, as `opencode run -m` takes it).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ModelRef {
    pub provider: String,
    pub id: String,
}

impl ModelRef {
    /// The `Model.Ref` OpenCode's routes read.
    pub fn wire(&self) -> Value {
        json!({ "providerID": self.provider, "id": self.id })
    }
}

impl std::fmt::Display for ModelRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.provider, self.id)
    }
}

impl std::str::FromStr for ModelRef {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().split_once('/') {
            Some((provider, id)) if !provider.is_empty() && !id.is_empty() => Ok(Self { provider: provider.to_owned(), id: id.to_owned() }),
            _ => Err(format!("`{s}` isn't a model: write it provider/model")),
        }
    }
}

impl TryFrom<String> for ModelRef {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        s.parse()
    }
}

impl From<ModelRef> for String {
    fn from(m: ModelRef) -> String {
        m.to_string()
    }
}

/// Which model Quick AI asks with.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "model", rename_all = "kebab-case")]
pub enum Pick {
    /// OpenCode's own default, whatever it is at the time.
    #[default]
    Default,
    Model(ModelRef),
}

/// One model in the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub model: ModelRef,
    pub name: String,
    /// Its provider's name, for the menu's headings.
    pub provider_name: String,
}

/// Everything OpenCode offers, grouped by provider (in the order OpenCode lists providers),
/// newest first within each (OpenCode lists them by release date, oldest first).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    pub models: Vec<Model>,
    /// OpenCode's default, when it has one.
    pub default: Option<ModelRef>,
}

impl Catalog {
    pub fn get(&self, model: &ModelRef) -> Option<&Model> {
        self.models.iter().find(|m| &m.model == model)
    }

    /// The model `pick` asks with, if it is known.
    pub fn resolve(&self, pick: &Pick) -> Option<ModelRef> {
        match pick {
            Pick::Default => self.default.clone(),
            Pick::Model(m) => Some(m.clone()),
        }
    }

    /// A model's name, or its ref when OpenCode no longer lists it.
    pub fn name_of(&self, model: &ModelRef) -> String {
        self.get(model).map_or_else(|| model.to_string(), |m| m.name.clone())
    }

    /// Builds the catalog from the three answers (each `{ location, data }`).
    pub fn read(models: &Value, default: &Value, providers: &Value) -> Self {
        let data = |v: &Value| v.get("data").cloned().unwrap_or(Value::Null);
        let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
        let names: Vec<(String, String)> = data(providers).as_array().into_iter().flatten().filter_map(|p| Some((s(p, "id")?, s(p, "name")?))).collect();
        let mut list: Vec<(usize, Model)> = data(models)
            .as_array()
            .into_iter()
            .flatten()
            .filter(|m| m.get("enabled").and_then(Value::as_bool) != Some(false))
            // A faster or slower serving of another model: OpenCode's clients offer it as a speed
            // of that model rather than as a model of its own (`Model.Speed`).
            .filter(|m| m.pointer("/experimental/speed").is_none_or(Value::is_null))
            .filter_map(|m| {
                let model = ModelRef { provider: s(m, "providerID")?, id: s(m, "id")? };
                let rank = names.iter().position(|(id, _)| id == &model.provider).unwrap_or(usize::MAX);
                let provider_name = names.get(rank).map_or_else(|| model.provider.clone(), |(_, n)| n.clone());
                let name = s(m, "name").unwrap_or_else(|| model.id.clone());
                Some((rank, Model { model, name, provider_name }))
            })
            .collect();
        list.reverse();
        // Stable: providers in OpenCode's order (unknown ones last, by id), newest first in each.
        list.sort_by(|(a, x), (b, y)| a.cmp(b).then_with(|| x.model.provider.cmp(&y.model.provider)));
        let default = data(default);
        let default = (|| Some(ModelRef { provider: s(&default, "providerID")?, id: s(&default, "id")? }))();
        Self { models: list.into_iter().map(|(_, m)| m).collect(), default }
    }
}
