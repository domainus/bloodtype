//! `Rycast.Run(command, args)`: a plugin sends one of Rycast's own commands, and it's answered
//! by `control::handle` exactly as `rycast <command>` and Quick AI's tools are, so a plugin can
//! do nothing the CLI can't, and nothing twice. The gate has already checked that plugins may
//! send it (and that a command which changes something has `rycast`).

use rune::Tx;
use rycast_control::transport::Responder;
use rycast_control::{Command, Reply};
use rycast_plugin_runtime::{Call, Data};

use super::done::Done;

use super::state_mut;
use crate::App;

/// How many actions plugins may run (`Rycast.Run("run", …)`) in one second: far more than any
/// chain needs, and few enough that a command that runs itself, or two that run each other, stop
/// at once instead of spinning forever.
const RUNS_PER_SECOND: u32 = 20;

/// The actions plugins ran in the current second.
#[derive(Default)]
pub struct RunBudget {
    /// The second it counts (wall clock, in whole seconds).
    second: u64,
    used: u32,
}

impl RunBudget {
    /// Takes one run from this second's budget, or says there is none left.
    fn take(&mut self, now_ms: u64) -> bool {
        let second = now_ms / 1000;
        if second != self.second {
            *self = RunBudget { second, used: 0 };
        }
        self.used += 1;
        self.used <= RUNS_PER_SECOND
    }
}

pub fn run(s: &mut App, call: Call, done: Done, tx: &mut Tx) {
    let name = call.args.first().and_then(Data::as_str).unwrap_or_default().to_owned();
    let args = call.args.get(1).map(Data::to_json).unwrap_or(serde_json::Value::Null);
    let command = match rycast_control::table::command(&name, &args) {
        Ok(c) => c,
        Err(e) => return done.reject(e),
    };
    if matches!(command, Command::Run { .. }) && !state_mut(s).runs.take(rycast_platform::wall_ms()) {
        return done.reject(format!("{} ran more than {RUNS_PER_SECOND} actions in a second: stopped (does a command run itself?)", call.plugin));
    }
    let responder = Responder::new(move |reply| match reply {
        Reply::Error { message, .. } => done.reject(message),
        reply => done.complete(Data::from_json(&serde_json::to_value(&reply).unwrap_or_default())),
    });
    crate::control::handle(s, command, responder, crate::shell::actions::LaunchType::Plugin, tx);
}
