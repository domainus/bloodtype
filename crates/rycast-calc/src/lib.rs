//! Rycast's calculator: one small expression language, and three things a plugin can add to it
//! with `ctx.AddCalc` (see `docs/calculator.md`):
//!
//! - **Names**: a word bound to a `BaseUnit`, `Unit`, `Value` or `Function`.
//! - **Phrases**: a word pattern with typed holes (`{p:Number} tip on {x:Any}`), rewritten to an
//!   expression. Holes take any expression, so phrases nest.
//! - **Sets**: names and phrases are added as a set with an id; adding the id again replaces
//!   the whole set (rate tables), and a set that fails a check is never half-added.
//!
//! Headless and pure, after Tinycast's engine (`Tinycast/Features/Calculator/Model/`): the clock
//! and home zone come in through [`Env`]; nothing here reads the clock, the disk or the network.
//! No plugin JavaScript runs while the user types: plugins hand this crate data ahead of time.

#![forbid(unsafe_code)]

mod answer;
mod ast;
mod builtins;
mod core;
mod eval;
mod grammar;
mod lex;
mod num;
mod parse;
mod spec;
mod value;

pub use answer::{Analysis, Answer, Outcome, Reading, Silence, analyze, read_moment};
pub use value::Precision;
pub use eval::Env;
pub use grammar::{Grammar, SetInfo};
pub use spec::{Def, HoleType, NameSpec, ParamSpec, PhraseSpec, Prefixes, SetSpec};
