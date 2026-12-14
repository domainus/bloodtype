//! One background task's state machine (`Phase`, `Event`, `Effect`, [`Task::step`]): when it
//! runs, what waits while it runs, timeouts, backing off after failures, and switching off. Pure:
//! the caller ([`super`]) runs the effects (calling the plugin, saving, logging).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

use rycast_os::events::{Network, Power};
use rycast_plugin_runtime::{AppChange, SystemChange, Trigger};
use rycast_plugin_spec::Permission;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use super::clock;

/// A run that takes longer counts as failed.
pub const TIMEOUT_MS: u64 = 60_000;
/// A timed run this late says so (`late: true`).
const LATE_MS: u64 = 60_000;
/// Failures in a row that switch a task off.
const MAX_FAILURES: u32 = 5;
/// Copies waiting behind a run, at most (the oldest go first).
const QUEUE_CAP: usize = 100;

/// Which time trigger came round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Time {
    Every,
    At,
    /// The time the last run asked for (`{ next }`).
    Next,
}

/// What fired a run: its `TaskEvent`.
#[derive(Clone, Debug)]
pub enum Fire {
    Start,
    Time { kind: Time, scheduled: u64, late: bool },
    /// Settings' Run Now or `rycast tasks run`, with the JSON given.
    Manual(Option<Json>),
    Clipboard(String),
    Calendar,
    Files(Vec<String>),
    App { change: AppChange, bundle_id: String, name: String },
    System(SystemChange),
    Power(Power),
    Battery(Power),
    Network(Network),
}

impl Fire {
    /// Its `on` in the event.
    pub fn name(&self) -> &'static str {
        match self {
            Fire::Start => "start",
            Fire::Time { kind: Time::Every, .. } => "every",
            Fire::Time { kind: Time::At, .. } => "at",
            Fire::Time { kind: Time::Next, .. } => "next",
            Fire::Manual(_) => "manual",
            Fire::Clipboard(_) => "clipboard",
            Fire::Calendar => "calendar",
            Fire::Files(_) => "files",
            Fire::App { .. } => "app",
            Fire::System(c) => c.name(),
            Fire::Power(_) => "power",
            Fire::Battery(_) => "battery",
            Fire::Network(_) => "network",
        }
    }

    /// The `TaskEvent` the plugin's `run` gets.
    pub fn event(&self) -> Json {
        let mut ev = json!({ "on": self.name() });
        let extra = match self {
            Fire::Time { scheduled, late, .. } => json!({ "scheduled": scheduled, "late": late }),
            Fire::Manual(Some(data)) => json!({ "data": data }),
            Fire::Clipboard(text) => json!({ "text": text }),
            Fire::Files(paths) => json!({ "paths": paths }),
            Fire::App { change, bundle_id, name } => json!({ "kind": change.name(), "bundleId": bundle_id, "name": name }),
            Fire::Power(p) | Fire::Battery(p) => json!({ "onBattery": p.on_battery, "level": p.level, "charging": p.charging }),
            Fire::Network(n) => json!({ "online": n.online, "interface": n.interface.map(|i| i.name()) }),
            _ => json!({}),
        };
        if let (Some(ev), Json::Object(extra)) = (ev.as_object_mut(), extra) {
            ev.extend(extra.into_iter().filter(|(_, v)| !v.is_null()));
        }
        ev
    }
}

/// What a task keeps across restarts (`tasks.json`, by `plugin.id`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Saved {
    /// When its last run settled (ms since the epoch).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run: Option<u64>,
    /// The time its last run asked to run again at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<u64>,
    /// The user switched it off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

/// Why a task is off.
#[derive(Clone, Debug, PartialEq)]
pub enum Off {
    /// The user switched it off.
    User,
    /// It failed [`MAX_FAILURES`] times in a row.
    Failing,
    /// A user plugin's trigger needs a permission the user hasn't allowed.
    Permission(Permission),
}

#[derive(Debug)]
pub enum Phase {
    Idle,
    /// Run number `run` started at `since`; what fired meanwhile waits in `queued`.
    Running { run: u64, since: u64, queued: VecDeque<Fire> },
    /// After a failure, nothing runs until `until`.
    Resting { until: u64, queued: VecDeque<Fire> },
    Off(Off),
}

pub enum Event {
    Fired { fire: Fire, now: u64 },
    /// The clock: start what is due, time out what runs too long.
    Tick { now: u64 },
    /// Run `run` settled: what its `next` said, or why it failed.
    Settled { run: u64, result: Result<Next, String>, now: u64 },
    /// The user switched it on or off.
    Switch { on: bool },
    /// The permission its triggers lack, if any.
    Permission(Option<Permission>),
}

/// What a run's `{ next }` said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Keep,
    At(u64),
    Clear,
}

pub enum Effect {
    /// Call the plugin's `run` with this event, as run number `run`.
    Invoke { run: u64, fire: Fire },
    /// Write what it keeps.
    Save,
    /// A run failed: log why.
    Failed(String),
    /// Failing switched it off: tell the user why.
    SwitchedOff(String),
}

/// Run numbers, so a run that timed out and settles later is told apart from the next one.
static RUNS: AtomicU64 = AtomicU64::new(1);

/// How long to rest after this many failures in a row.
fn backoff(failures: u32) -> u64 {
    match failures {
        1 => 60_000,
        2 => 5 * 60_000,
        _ => 30 * 60_000,
    }
}

pub struct Task {
    pub plugin: String,
    pub id: String,
    pub triggers: Vec<Trigger>,
    pub phase: Phase,
    pub saved: Saved,
    /// Failures in a row.
    pub failures: u32,
    pub last_error: Option<String>,
    /// When this launch first saw it: an `at` trigger counts from here before its first run.
    pub added: u64,
    /// The plugin load whose `start` it last ran for.
    pub started: u64,
}

impl Task {
    pub fn new(plugin: String, id: String, triggers: Vec<Trigger>, saved: Saved, now: u64) -> Self {
        let phase = if saved.off { Phase::Off(Off::User) } else { Phase::Idle };
        Task { plugin, id, triggers, phase, saved, failures: 0, last_error: None, added: now, started: 0 }
    }

    /// `plugin.id`, as `rycast tasks` names it.
    pub fn key(&self) -> String {
        format!("{}.{}", self.plugin, self.id)
    }

    pub fn is_off(&self) -> bool {
        matches!(self.phase, Phase::Off(_))
    }

    /// Whether it runs on the clock (and so must hear the computer wake).
    pub fn timed(&self) -> bool {
        self.saved.next.is_some() || self.triggers.iter().any(|t| matches!(t, Trigger::Every(_) | Trigger::At { .. }))
    }

    /// The next time trigger to come round, and when.
    pub fn upcoming(&self) -> Option<(Time, u64)> {
        let every = self.triggers.iter().filter_map(|t| match t {
            Trigger::Every(secs) => Some((Time::Every, self.saved.last_run.map_or(self.added, |l| l + (secs * 1000.0) as u64))),
            Trigger::At { times, days } => clock::next_at(times, *days, self.saved.last_run.unwrap_or(self.added)).map(|at| (Time::At, at)),
            _ => None,
        });
        every.chain(self.saved.next.map(|n| (Time::Next, n))).min_by_key(|(_, at)| *at)
    }

    /// When it next needs the clock: to start, to time out, or to stop resting.
    pub fn wake_at(&self) -> Option<u64> {
        match &self.phase {
            Phase::Idle => self.upcoming().map(|(_, at)| at),
            Phase::Running { since, .. } => Some(since + TIMEOUT_MS),
            Phase::Resting { until, .. } => Some(*until),
            Phase::Off(_) => None,
        }
    }

    pub fn step(&mut self, ev: Event) -> Vec<Effect> {
        let mut fx = Vec::new();
        match ev {
            Event::Fired { fire, now } => match &mut self.phase {
                Phase::Off(_) => {}
                Phase::Idle => self.start(fire, VecDeque::new(), now, &mut fx),
                Phase::Running { queued, .. } | Phase::Resting { queued, .. } => enqueue(queued, fire),
            },
            Event::Tick { now } => {
                if matches!(&self.phase, Phase::Running { since, .. } if now >= since + TIMEOUT_MS) {
                    self.failed("took over 60 seconds".into(), now, &mut fx);
                } else if let Phase::Resting { until, queued } = &mut self.phase
                    && now >= *until
                {
                    let queued = std::mem::take(queued);
                    self.phase = Phase::Idle;
                    self.resume(queued, now, &mut fx);
                }
                if matches!(self.phase, Phase::Idle)
                    && let Some((kind, scheduled)) = self.upcoming().filter(|(_, at)| *at <= now)
                {
                    self.start(Fire::Time { kind, scheduled, late: now > scheduled + LATE_MS }, VecDeque::new(), now, &mut fx);
                }
            }
            Event::Settled { run, result, now } => {
                let Phase::Running { run: current, queued, .. } = &mut self.phase else { return fx };
                if *current != run {
                    return fx;
                }
                match result {
                    Ok(next) => {
                        let queued = std::mem::take(queued);
                        self.failures = 0;
                        self.last_error = None;
                        self.saved.last_run = Some(now);
                        match next {
                            Next::Keep => {}
                            Next::At(at) => self.saved.next = Some(at),
                            Next::Clear => self.saved.next = None,
                        }
                        fx.push(Effect::Save);
                        self.phase = Phase::Idle;
                        self.resume(queued, now, &mut fx);
                    }
                    Err(e) => self.failed(e, now, &mut fx),
                }
            }
            Event::Switch { on: false } => {
                self.phase = Phase::Off(Off::User);
                self.saved.off = true;
                fx.push(Effect::Save);
            }
            Event::Switch { on: true } => {
                if matches!(self.phase, Phase::Off(Off::User | Off::Failing)) {
                    self.phase = Phase::Idle;
                }
                self.failures = 0;
                self.saved.off = false;
                fx.push(Effect::Save);
            }
            Event::Permission(Some(p)) => {
                if !matches!(self.phase, Phase::Off(Off::User)) {
                    self.phase = Phase::Off(Off::Permission(p));
                }
            }
            Event::Permission(None) => {
                if matches!(self.phase, Phase::Off(Off::Permission(_))) {
                    self.phase = if self.saved.off { Phase::Off(Off::User) } else { Phase::Idle };
                }
            }
        }
        fx
    }

    fn start(&mut self, fire: Fire, queued: VecDeque<Fire>, now: u64, fx: &mut Vec<Effect>) {
        // The time asked for is used up; the run may ask again.
        if matches!(fire, Fire::Time { kind: Time::Next, .. }) {
            self.saved.next = None;
            fx.push(Effect::Save);
        }
        let run = RUNS.fetch_add(1, Ordering::Relaxed);
        self.phase = Phase::Running { run, since: now, queued };
        fx.push(Effect::Invoke { run, fire });
    }

    fn resume(&mut self, mut queued: VecDeque<Fire>, now: u64, fx: &mut Vec<Effect>) {
        if let Some(fire) = queued.pop_front() {
            self.start(fire, queued, now, fx);
        }
    }

    fn failed(&mut self, e: String, now: u64, fx: &mut Vec<Effect>) {
        let queued = match &mut self.phase {
            Phase::Running { queued, .. } => std::mem::take(queued),
            _ => VecDeque::new(),
        };
        self.failures += 1;
        self.last_error = Some(e.clone());
        self.saved.last_run = Some(now);
        fx.push(Effect::Failed(e.clone()));
        fx.push(Effect::Save);
        if self.failures >= MAX_FAILURES {
            self.phase = Phase::Off(Off::Failing);
            fx.push(Effect::SwitchedOff(format!("failed {MAX_FAILURES} times in a row, so it is off until you switch it back on (last: {e})")));
        } else {
            self.phase = Phase::Resting { until: now + backoff(self.failures), queued };
        }
    }
}

/// Holds what fired during a run: every copy and manual run in order (history must not drop
/// one), changed files gathered into one run, and only the latest of anything else.
fn enqueue(queued: &mut VecDeque<Fire>, fire: Fire) {
    match fire {
        Fire::Files(paths) => match queued.iter_mut().find_map(|f| match f {
            Fire::Files(p) => Some(p),
            _ => None,
        }) {
            Some(waiting) => {
                for p in paths {
                    if !waiting.contains(&p) {
                        waiting.push(p);
                    }
                }
            }
            None => queued.push_back(Fire::Files(paths)),
        },
        fire @ (Fire::Clipboard(_) | Fire::Manual(_)) => {
            if queued.len() >= QUEUE_CAP {
                queued.pop_front();
            }
            queued.push_back(fire);
        }
        fire => {
            queued.retain(|f| f.name() != fire.name());
            queued.push_back(fire);
        }
    }
}
