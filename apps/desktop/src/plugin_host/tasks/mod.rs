//! Background tasks (`AddBackgroundTask`): one primitive, a trigger plus a run. The host owns every
//! trigger ([`sources`] for the watchers, [`clock`] for times) and each task is one explicit
//! state machine ([`machine::Task::step`]). Clipboard history, My Schedule's meeting banner and
//! the currency rates are ordinary tasks on it, as any user plugin's are.
//!
//! Raycast's background commands run only on an interval (`interval` in the command's manifest,
//! raycast.com/developers "Background Refresh"); Rycast adds the computer's own changes so a task
//! never polls for them, and lets a run ask for its next time (`{ next }`) instead of keeping a
//! `setTimeout` the host can't see, which dies on reload and drifts over sleep.

pub mod clock;
pub mod machine;
pub mod sources;

use std::collections::BTreeMap;

use rune::{Tx, WakeKey};
use rycast_control::proto::{LogKind, PluginOrigin, TaskInfo as TaskRow};
use rycast_plugin_runtime::{Data, Snapshot, Target, Trigger};
use serde_json::Value as Json;

use machine::{Effect, Event, Fire, Next, Off, Phase, Saved, Task};
use sources::Source;

use super::{Purpose, gate::Grant, state, state_mut};
use crate::App;
use crate::shell::core::core;

const WAKE: WakeKey = WakeKey::new(0x7461_736b_7300); // "tasks"

/// Where each task's [`Saved`] is kept, by `plugin.id`.
pub const SAVED: rycast_store::Doc<BTreeMap<String, Saved>> = rycast_store::Doc::new("tasks");

#[derive(Default)]
pub struct Tasks {
    pub list: Vec<Task>,
    pub sources: sources::Sources,
    /// Every task's saved state, those not loaded now included; read once, at the first sync.
    saved: Option<BTreeMap<String, Saved>>,
    /// Bumped each time the plugins load, so `start` tasks run once per load.
    pub loads: u64,
    /// The wall-clock time the wake is armed for.
    armed: Option<u64>,
}

fn now() -> u64 {
    rycast_platform::wall_ms()
}

/// Matches the task list to the loaded plugins (keeping the state of tasks that stay), checks
/// their permissions, runs new `start` triggers, and starts or stops the watchers.
pub fn sync(s: &mut App, snapshots: &[Snapshot]) {
    let t = now();
    if state(s).tasks.saved.is_none() {
        let saved = core(s).store.read(&SAVED);
        state_mut(s).tasks.saved = Some(saved);
    }
    let st = state_mut(s);
    let mut old: BTreeMap<String, Task> = std::mem::take(&mut st.tasks.list).into_iter().map(|t| (t.key(), t)).collect();
    for p in snapshots {
        for info in &p.tasks {
            let key = format!("{}.{}", p.plugin, info.id);
            let task = match old.remove(&key) {
                Some(mut task) => {
                    task.triggers = info.triggers.clone();
                    task
                }
                None => {
                    let saved = st.tasks.saved.as_ref().and_then(|m| m.get(&key)).cloned().unwrap_or_default();
                    Task::new(p.plugin.clone(), info.id.clone(), info.triggers.clone(), saved, t)
                }
            };
            st.tasks.list.push(task);
        }
    }
    permissions(s);
    let loads = state(s).tasks.loads;
    for i in 0..state(s).tasks.list.len() {
        let task = &mut state_mut(s).tasks.list[i];
        if task.started != loads && task.triggers.contains(&Trigger::Start) {
            task.started = loads;
            let fx = task.step(Event::Fired { fire: Fire::Start, now: t });
            apply(s, i, fx);
        }
    }
    sources::sync(s);
}

/// Switches off tasks whose triggers need a permission the user hasn't allowed (built-in plugins
/// are granted what they list), and back on once it is. Asking is left to the plugin's own
/// service calls or Settings: a background trigger never summons the permission question.
pub fn permissions(s: &mut App) {
    let missing: Vec<Option<rycast_plugin_spec::Permission>> = state(s)
        .tasks
        .list
        .iter()
        .map(|task| {
            if super::origin(s, &task.plugin) == PluginOrigin::BuiltIn {
                return None;
            }
            task.triggers.iter().filter_map(Trigger::permission).find(|p| p.prompt() && state(s).grants.get(&task.plugin, p) != Some(Grant::Granted))
        })
        .collect();
    for (task, missing) in state_mut(s).tasks.list.iter_mut().zip(missing) {
        task.step(Event::Permission(missing));
    }
}

/// A permission answer changed: tasks waiting on it may run, and watchers may start.
pub fn grants_changed(s: &mut App) {
    permissions(s);
    sources::sync(s);
}

/// The frame clock: starts what is due, times out what runs too long, and arms one wake for the
/// soonest next time. Returns whether any run started.
pub fn tick(s: &mut App, frame: f64, tx: &mut Tx) -> bool {
    let t = now();
    let mut started = false;
    for i in 0..state(s).tasks.list.len() {
        let fx = state_mut(s).tasks.list[i].step(Event::Tick { now: t });
        started |= fx.iter().any(|e| matches!(e, Effect::Invoke { .. }));
        apply(s, i, fx);
    }
    let tasks = &mut state_mut(s).tasks;
    let next = tasks.list.iter().filter_map(Task::wake_at).min();
    if next != tasks.armed {
        tasks.armed = next;
        // The frame clock and the wall clock run side by side (until the computer sleeps, when
        // the wake source ticks again).
        tx.wake_at_key(WAKE, next.map_or(f64::INFINITY, |at| frame + at.saturating_sub(t) as f64 / 1000.0));
    }
    started
}

/// A watcher reported: runs every task one of whose triggers it fires.
pub fn reported(s: &mut App, src: Source, tx: &mut Tx) {
    // Timed runs that came due while the computer slept run now, late.
    let woke = matches!(src, Source::System(rycast_os::events::SystemEvent::Wake));
    // Access to the calendar may have just been granted: start its watch.
    if matches!(src, Source::Calendar) {
        sources::sync(s);
    }
    if let Some(fires) = sources::fires(s, src) {
        fire(s, &*fires);
    }
    if woke {
        state_mut(s).tasks.armed = None;
        tick(s, tx.clock(), tx);
    }
}

fn fire(s: &mut App, fires: &dyn Fn(&Trigger) -> Option<Fire>) {
    let t = now();
    for i in 0..state(s).tasks.list.len() {
        let task = &mut state_mut(s).tasks.list[i];
        let Some(fire) = task.triggers.iter().find_map(fires) else { continue };
        let fx = task.step(Event::Fired { fire, now: t });
        apply(s, i, fx);
    }
}

/// A run settled with what the plugin returned (or why it failed).
pub fn settled(s: &mut App, plugin: &str, id: &str, run: u64, result: Result<Data, String>) {
    let result = result.map(|d| match d.get("next") {
        Data::Nil if !matches!(&d, Data::Map(m) if m.contains_key("next")) => Next::Keep,
        Data::Nil => Next::Clear,
        n => n.as_f64().map_or(Next::Keep, |at| Next::At(at.max(0.0) as u64)),
    });
    let Some(i) = state(s).tasks.list.iter().position(|t| t.plugin == plugin && t.id == id) else { return };
    let fx = state_mut(s).tasks.list[i].step(Event::Settled { run, result, now: now() });
    apply(s, i, fx);
}

/// Runs task `key` (`plugin.id`) now, as Settings' Run Now and `rycast tasks run` do.
pub fn run_now(s: &mut App, key: &str, data: Option<Json>) -> Result<(), String> {
    let i = find(s, key)?;
    let task = &mut state_mut(s).tasks.list[i];
    if let Phase::Off(why) = &task.phase {
        return Err(format!("`{key}` is off ({}); switch it on first", off_reason(why)));
    }
    let fx = task.step(Event::Fired { fire: Fire::Manual(data), now: now() });
    apply(s, i, fx);
    Ok(())
}

/// Switches task `key` on or off.
pub fn switch(s: &mut App, key: &str, on: bool) -> Result<(), String> {
    let i = find(s, key)?;
    let fx = state_mut(s).tasks.list[i].step(Event::Switch { on });
    apply(s, i, fx);
    // Back on, it may still lack a permission; either way the watchers follow.
    permissions(s);
    sources::sync(s);
    Ok(())
}

fn find(s: &App, key: &str) -> Result<usize, String> {
    state(s).tasks.list.iter().position(|t| t.key() == key).ok_or_else(|| format!("no background task `{key}` (`rycast tasks` lists them)"))
}

fn off_reason(why: &Off) -> String {
    match why {
        Off::User => "switched off".into(),
        Off::Failing => "it kept failing".into(),
        Off::Permission(p) => format!("needs `{p}`"),
    }
}

/// Runs a task's effects.
fn apply(s: &mut App, i: usize, fx: Vec<Effect>) {
    for effect in fx {
        let Some(task) = state(s).tasks.list.get(i) else { return };
        let (plugin, id) = (task.plugin.clone(), task.id.clone());
        match effect {
            Effect::Invoke { run, fire } => {
                let event = Data::from_json(&fire.event());
                match s.plugins.invoke(&plugin, &Target::Task(id.clone()), vec![event]) {
                    Ok(call) => {
                        state_mut(s).calls.insert(call, Purpose::Task { plugin, id, run });
                    }
                    Err(e) => {
                        let fx = state_mut(s).tasks.list[i].step(Event::Settled { run, result: Err(e.to_string()), now: now() });
                        apply(s, i, fx);
                    }
                }
            }
            Effect::Save => {
                let key = task.key();
                let value = task.saved.clone();
                let tasks = &mut state_mut(s).tasks;
                let saved = tasks.saved.get_or_insert_with(BTreeMap::new);
                saved.insert(key, value);
                let saved = saved.clone();
                core(s).store.write(&SAVED, &saved);
            }
            Effect::Failed(e) => note(s, &plugin, &id, &e),
            Effect::SwitchedOff(why) => note(s, &plugin, &id, &why),
        }
    }
}

/// Logs a task's failure for `rycast plugins log`.
fn note(s: &App, plugin: &str, id: &str, text: &str) {
    eprintln!("rycast: {plugin} background task {id}: {text}");
    if let Some(shared) = &state(s).shared {
        shared.borrow_mut().note(plugin, LogKind::Error, format!("background task {id}: {text}"));
    }
}

/// Every task as `rycast tasks` and Settings show it.
pub fn rows(s: &App) -> Vec<TaskRow> {
    let t = now();
    state(s)
        .tasks
        .list
        .iter()
        .map(|task| {
            let (on, status) = match &task.phase {
                Phase::Idle => (true, "waiting".to_owned()),
                Phase::Running { .. } => (true, "running".to_owned()),
                Phase::Resting { until, .. } => (true, format!("failed; trying again {}", clock::describe(*until, t))),
                Phase::Off(why) => (false, off_reason(why)),
            };
            TaskRow {
                id: task.key(),
                plugin: task.plugin.clone(),
                triggers: task.triggers.iter().map(Trigger::describe).collect(),
                on,
                status,
                last_run: task.saved.last_run.map(|at| clock::describe(at, t)),
                next_run: matches!(task.phase, Phase::Idle).then(|| task.upcoming()).flatten().map(|(_, at)| clock::describe(at, t)),
                last_error: task.last_error.clone(),
            }
        })
        .collect()
}
