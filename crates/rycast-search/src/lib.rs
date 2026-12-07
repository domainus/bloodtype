//! Headless launcher search: an idiomatic Rust port of Tinycast's matcher and ranking
//! (`Tinycast/Features/Launcher/Model/`, github.com/abue-ammar/tinycast). No Rune, no I/O,
//! no clock: this runs on every keystroke against every entry the launcher knows about, so it
//! stays a leaf crate built at `opt-level = 3` even in dev.
//!
//! Prepare once, match cheaply:
//!
//! 1. When the index changes, fold each entry's names into a [`Profile`] with
//!    [`Naming::profile`]: case, diacritic and width folding, other scripts romanized
//!    (`微信` as `wei xin`), camel-case word starts found.
//! 2. On each keystroke, fold the query once ([`Query::new`]) and call [`rank`]. Each field is
//!    scored by the best alignment of the query over it, where a word start outscores any other
//!    letter, behind a cheap letter-presence check; [`Sensitivity`] decides how loose a hit may
//!    be. Entries are then ordered rule by rule (see [`order`]).
//! 3. With an empty query, list [`by_usage`].
//! 4. On open, [`Visits::visit`] records frecency and the query, which steer later ranks.

#![forbid(unsafe_code)]

mod align;
mod frecency;
pub mod order;
mod profile;
mod romanize;
mod text;

pub use align::{Matcher, Outcome, Sensitivity};
pub use frecency::{Usage, Visit, Visits, normalize as normalize_term};
pub use order::{Entry, Query, Signals, by_usage, collate, rank};
pub use profile::{Naming, Profile, strip_app_extension};
pub use text::{SearchText, fold};
