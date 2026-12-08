//! Runs plugins' background tasks (`AddBackgroundTask`): interval tasks on the frame clock (one
//! keyed wake for the soonest), and clipboard tasks on each clipboard change. A task never runs
//! twice at once: the next interval starts when its run settles.

use rune::{Tx, WakeKey};
use rycast_plugin_runtime::{Data, MIN_TASK_INTERVAL, Snapshot, Target};

use super::{Purpose, state, state_mut};
use crate::App;

const WAKE: WakeKey = WakeKey::new(0x7363_6865_6475_6c65); // "schedule"

/// One interval task's phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TaskPhase {
    /// Runs when the clock reaches `due` (0: on the next tick).
    Waiting { due: f64 },
    Running,
}

#[derive(Clone, Copy, Debug)]
pub enum TaskEvent {
    Tick { now: f64 },
    Finished { now: f64 },
}

/// One interval task.
#[derive(Clone, Debug)]
pub struct Task {
    pub plugin: String,
    pub id: String,
    pub interval: f64,
    pub phase: TaskPhase,
}

impl Task {
    /// The task's transition: returns whether to start a run.
    fn step(&mut self, ev: TaskEvent) -> bool {
        match (self.phase, ev) {
            (TaskPhase::Waiting { due }, TaskEvent::Tick { now }) if due <= now => {
                self.phase = TaskPhase::Running;
                true
            }
            (TaskPhase::Running, TaskEvent::Finished { now }) => {
                self.phase = TaskPhase::Waiting { due: now + self.interval };
                false
            }
            _ => false,
        }
    }
}

#[derive(Default)]
pub struct Scheduler {
    pub tasks: Vec<Task>,
    /// The clock at the last tick, for scheduling the next run when one settles.
    clock: f64,
}

impl Scheduler {
    /// Matches the task list to the loaded plugins, keeping the phase of tasks that stay.
    pub fn sync(&mut self, snapshots: &[Snapshot]) {
        let old = std::mem::take(&mut self.tasks);
        for p in snapshots {
            for t in p.tasks.iter().filter(|t| t.on.is_none()) {
                let phase = old
                    .iter()
                    .find(|o| o.plugin == p.plugin && o.id == t.id)
                    .map_or(TaskPhase::Waiting { due: 0.0 }, |o| o.phase);
                let interval = t.interval.unwrap_or(MIN_TASK_INTERVAL).max(MIN_TASK_INTERVAL);
                self.tasks.push(Task { plugin: p.plugin.clone(), id: t.id.clone(), interval, phase });
            }
        }
    }

    /// A run settled.
    pub fn finished(&mut self, plugin: &str, id: &str) {
        let now = self.clock;
        if let Some(t) = self.tasks.iter_mut().find(|t| t.plugin == plugin && t.id == id) {
            t.step(TaskEvent::Finished { now });
        }
    }
}

/// Starts every due task and arms a wake for the soonest next one. Returns whether any started.
pub fn tick(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let sched = &mut state_mut(s).scheduler;
    sched.clock = now;
    let due: Vec<(String, String)> =
        sched.tasks.iter_mut().filter_map(|t| t.step(TaskEvent::Tick { now }).then(|| (t.plugin.clone(), t.id.clone()))).collect();
    let next = sched
        .tasks
        .iter()
        .filter_map(|t| match t.phase {
            TaskPhase::Waiting { due } => Some(due),
            TaskPhase::Running => None,
        })
        .fold(f64::INFINITY, f64::min);
    tx.wake_at_key(WAKE, next);
    let started = !due.is_empty();
    for (plugin, id) in due {
        run(s, &plugin, &id, Vec::new());
    }
    started
}

/// Runs each clipboard task with `{ text }`.
pub fn clipboard(s: &mut App, text: &str) {
    let tasks: Vec<(String, String)> = state(s)
        .snapshots
        .iter()
        .flat_map(|p| p.tasks.iter().filter(|t| t.on.as_deref() == Some("clipboard")).map(|t| (p.plugin.clone(), t.id.clone())))
        .collect();
    for (plugin, id) in tasks {
        let event = Data::Map([("text".to_owned(), Data::String(text.to_owned()))].into_iter().collect());
        run(s, &plugin, &id, vec![event]);
    }
}

fn run(s: &mut App, plugin: &str, id: &str, args: Vec<Data>) {
    match s.plugins.invoke(plugin, &Target::Task(id.to_owned()), args) {
        Ok(call) => {
            state_mut(s).calls.insert(call, Purpose::Task { plugin: plugin.to_owned(), id: id.to_owned() });
        }
        Err(e) => {
            eprintln!("rycast: {e}");
            state_mut(s).scheduler.finished(plugin, id);
        }
    }
}
