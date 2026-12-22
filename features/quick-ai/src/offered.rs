//! The models OpenCode offers, as Quick AI last heard: asked for when the service is found, each
//! time Quick AI shows, when the event stream (re)opens and when OpenCode says they changed
//! (`model.updated`: its plugins finished starting, a provider was signed in to).
//!
//! One request is out at a time, so an older answer never lands on a newer one.
//!
//! Part of the machine's transition: nothing here touches the network.

use rycast_ai::models::Catalog;

use crate::machine::{Effect, Machine, Service};

/// The models OpenCode offers, for the ⌘P menu.
pub enum Models {
    /// Not asked for yet (the service isn't found).
    Unknown,
    Loading,
    /// The last list OpenCode gave. It stays while a new one comes, and when that fails.
    Loaded(Catalog),
    Failed(String),
}

/// The request for the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refresh {
    Idle,
    /// Asking OpenCode.
    Asking,
    /// Asking, and something changed since: ask again once the answer is in.
    Stale,
}

/// Asks OpenCode for its models (once it's found).
pub fn load(m: &mut Machine) -> Vec<Effect> {
    let Service::Ready(server) = &m.service else { return vec![] };
    if !matches!(m.models, Models::Loaded(_)) {
        m.models = Models::Loading;
    }
    match m.refresh {
        Refresh::Idle => {
            m.refresh = Refresh::Asking;
            vec![Effect::LoadModels(server.clone())]
        }
        Refresh::Asking | Refresh::Stale => {
            m.refresh = Refresh::Stale;
            vec![]
        }
    }
}

/// The list came in, or didn't.
pub fn came(m: &mut Machine, result: Result<Catalog, String>) -> Vec<Effect> {
    let was = std::mem::replace(&mut m.refresh, Refresh::Idle);
    let mut effects = match (result, &m.models) {
        (Ok(catalog), _) => {
            m.models = Models::Loaded(catalog);
            vec![Effect::ShowModels]
        }
        (Err(_), Models::Loaded(_)) => vec![],
        (Err(e), _) => {
            m.models = Models::Failed(e);
            vec![Effect::ShowModels]
        }
    };
    if was == Refresh::Stale {
        effects.extend(load(m));
    }
    effects
}
