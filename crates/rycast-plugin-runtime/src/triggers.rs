//! When a background task runs: `AddBackgroundTask`'s `on`, parsed once as it is added (the
//! contract's `TaskTrigger`). The desktop's `plugin_host/tasks/` owns every trigger; this crate
//! only reads what the plugin asked for and checks it holds the permissions that needs.

use std::path::Path;

use rune_psychoscript::Data;
use rycast_plugin_spec::{Manifest, Need, Permission};

/// The shortest interval a background task may ask for, in seconds.
pub const MIN_TASK_INTERVAL: f64 = 10.0;

/// One trigger of a background task.
#[derive(Clone, Debug, PartialEq)]
pub enum Trigger {
    /// Once each time the plugin loads.
    Start,
    /// Every this many seconds (at least [`MIN_TASK_INTERVAL`]), counted from the last run.
    Every(f64),
    /// At these local times of day (minutes after midnight, sorted) on these days.
    At { times: Vec<u16>, days: Days },
    Clipboard,
    Calendar,
    /// Files changed in `folder` (as the plugin wrote it, `~` for home), named to match `glob`.
    Files { folder: String, glob: Option<String> },
    App { change: AppChange, bundle: Option<String> },
    System(SystemChange),
    /// Plugged in or unplugged.
    Power,
    /// The battery dropped below this percentage.
    Battery { below: f64 },
    /// Online or offline, or another network.
    Network,
}

/// What happened to an app (`{ app }`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppChange {
    Launched,
    Quit,
    Activated,
}

impl AppChange {
    pub fn name(self) -> &'static str {
        match self {
            AppChange::Launched => "launched",
            AppChange::Quit => "quit",
            AppChange::Activated => "activated",
        }
    }
}

/// The computer's own changes, which need no permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemChange {
    Wake,
    Sleep,
    Lock,
    Unlock,
}

impl SystemChange {
    pub fn name(self) -> &'static str {
        match self {
            SystemChange::Wake => "wake",
            SystemChange::Sleep => "sleep",
            SystemChange::Lock => "lock",
            SystemChange::Unlock => "unlock",
        }
    }
}

/// Days of the week, bit 0 Monday to bit 6 Sunday.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Days(pub u8);

impl Days {
    pub const DAILY: Days = Days(0b111_1111);
    const NAMES: [&'static str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

    /// Whether the day `index` (0 Monday … 6 Sunday) is one of them.
    pub fn has(self, index: u8) -> bool {
        self.0 & (1 << index) != 0
    }

    fn parse(d: &Data) -> Result<Days, String> {
        match d {
            Data::Nil => Ok(Days::DAILY),
            Data::String(s) => match s.as_str() {
                "daily" => Ok(Days::DAILY),
                "weekdays" => Ok(Days(0b001_1111)),
                "weekends" => Ok(Days(0b110_0000)),
                one => Self::parse(&Data::List(vec![Data::String(one.to_owned())])),
            },
            Data::List(list) => {
                let mut bits = 0u8;
                for v in list {
                    let name = v.as_str().map(str::to_ascii_lowercase).unwrap_or_default();
                    let i = Self::NAMES.iter().position(|n| name.starts_with(n)).ok_or_else(|| format!("unknown day `{name}` (mon … sun)"))?;
                    bits |= 1 << i;
                }
                if bits == 0 { Err("`days` names no day".into()) } else { Ok(Days(bits)) }
            }
            _ => Err("`days` must be \"daily\", \"weekdays\", \"weekends\" or a list of days".into()),
        }
    }

    /// As Settings shows it.
    pub fn describe(self) -> String {
        match self.0 {
            0b111_1111 => "daily".into(),
            0b001_1111 => "weekdays".into(),
            0b110_0000 => "weekends".into(),
            _ => (0..7).filter(|&i| self.has(i)).map(|i| Self::NAMES[i as usize]).collect::<Vec<_>>().join(", "),
        }
    }
}

impl Trigger {
    /// The permission it needs, if any.
    pub fn permission(&self) -> Option<Permission> {
        match self {
            Trigger::Clipboard => Some(Permission::ClipboardRead),
            Trigger::Calendar => Some(Permission::Calendar),
            Trigger::Files { folder, .. } => Some(Permission::FilesWatch(folder.clone())),
            Trigger::App { .. } => Some(Permission::AppsWatch),
            _ => None,
        }
    }

    /// One line on when it fires, for Settings and `rycast tasks`.
    pub fn describe(&self) -> String {
        match self {
            Trigger::Start => "when it loads".into(),
            Trigger::Every(secs) => format!("every {}", duration(*secs)),
            Trigger::At { times, days } => {
                let at: Vec<String> = times.iter().map(|m| format!("{:02}:{:02}", m / 60, m % 60)).collect();
                format!("at {} {}", at.join(", "), days.describe())
            }
            Trigger::Clipboard => "on each copy".into(),
            Trigger::Calendar => "when the calendar changes".into(),
            Trigger::Files { folder, glob: Some(g) } => format!("when {g} changes in {folder}"),
            Trigger::Files { folder, glob: None } => format!("when files change in {folder}"),
            Trigger::App { change, bundle } => format!("when {} {}", bundle.as_deref().unwrap_or("an app"), match change {
                AppChange::Launched => "launches",
                AppChange::Quit => "quits",
                AppChange::Activated => "comes to the front",
            }),
            Trigger::System(c) => format!("on {}", c.name()),
            Trigger::Power => "when plugged in or unplugged".into(),
            Trigger::Battery { below } => format!("when the battery drops below {below}%"),
            Trigger::Network => "when the network changes".into(),
        }
    }
}

/// `90` → "90s", `600` → "10m", `7200` → "2h".
fn duration(secs: f64) -> String {
    let s = secs.round() as u64;
    match s {
        s if s % 86_400 == 0 => format!("{}d", s / 86_400),
        s if s % 3_600 == 0 => format!("{}h", s / 3_600),
        s if s % 60 == 0 => format!("{}m", s / 60),
        s => format!("{s}s"),
    }
}

/// Reads `on`: one trigger or a list, each checked against the manifest's permissions.
pub fn parse(on: &Data, manifest: &Manifest) -> Result<Vec<Trigger>, String> {
    let list = match on {
        Data::List(l) => l.iter().map(one).collect::<Result<Vec<_>, _>>()?,
        Data::Nil => return Err("give `on`: when the task runs (`\"start\"`, `{ every: \"10m\" }`, `\"clipboard\"` …)".into()),
        d => vec![one(d)?],
    };
    if list.is_empty() {
        return Err("`on` names no trigger".into());
    }
    for t in &list {
        if let Some(p) = t.permission()
            && !declares(manifest, &p)
        {
            return Err(format!("{} needs `{p}` in plugin.toml's permissions", t.describe()));
        }
    }
    Ok(list)
}

/// Whether the manifest lists `p`; a folder permission also covers the folders inside it.
pub fn declares(manifest: &Manifest, p: &Permission) -> bool {
    match p {
        Permission::FilesWatch(folder) => manifest.permissions.iter().any(|q| matches!(q, Permission::FilesWatch(f) if Path::new(folder).starts_with(f))),
        p => manifest.declares(&Need::Permission(p.clone())),
    }
}

fn one(d: &Data) -> Result<Trigger, String> {
    if let Some(name) = d.as_str() {
        return Ok(match name {
            "start" => Trigger::Start,
            "clipboard" => Trigger::Clipboard,
            "calendar" => Trigger::Calendar,
            "wake" => Trigger::System(SystemChange::Wake),
            "sleep" => Trigger::System(SystemChange::Sleep),
            "lock" => Trigger::System(SystemChange::Lock),
            "unlock" => Trigger::System(SystemChange::Unlock),
            "power" => Trigger::Power,
            "network" => Trigger::Network,
            other => return Err(format!("unknown trigger `{other}`")),
        });
    }
    let Data::Map(m) = d else { return Err("a trigger is a name (`\"clipboard\"`) or an object (`{ every: \"10m\" }`)".into()) };
    if let Some(every) = m.get("every") {
        let secs = match every {
            Data::String(s) => seconds(s)?,
            d => d.as_f64().ok_or("`every` must be seconds or a duration such as \"10m\"")?,
        };
        return Ok(Trigger::Every(secs.max(MIN_TASK_INTERVAL)));
    }
    if let Some(at) = m.get("at") {
        let texts: Vec<&Data> = match at {
            Data::List(l) => l.iter().collect(),
            d => vec![d],
        };
        let mut times = texts.into_iter().map(|t| t.as_str().ok_or("`at` must be \"HH:MM\" or a list of them".to_owned()).and_then(clock)).collect::<Result<Vec<_>, _>>()?;
        times.sort_unstable();
        times.dedup();
        if times.is_empty() {
            return Err("`at` names no time".into());
        }
        return Ok(Trigger::At { times, days: Days::parse(m.get("days").unwrap_or(&Data::Nil))? });
    }
    if let Some(folder) = m.get("files") {
        let folder = folder.as_str().filter(|f| !f.is_empty()).ok_or("`files` must be a folder")?.trim_end_matches('/').to_owned();
        return Ok(Trigger::Files { folder, glob: m.get("glob").and_then(Data::as_str).map(str::to_owned) });
    }
    if let Some(app) = m.get("app") {
        let change = match app.as_str() {
            Some("launched") => AppChange::Launched,
            Some("quit") => AppChange::Quit,
            Some("activated") => AppChange::Activated,
            _ => return Err("`app` must be \"launched\", \"quit\" or \"activated\"".into()),
        };
        return Ok(Trigger::App { change, bundle: m.get("bundle").and_then(Data::as_str).map(str::to_owned) });
    }
    if let Some(battery) = m.get("battery") {
        let below = battery.get("below").as_f64().filter(|b| (1.0..=100.0).contains(b)).ok_or("`battery` needs `below`, a percentage")?;
        return Ok(Trigger::Battery { below });
    }
    if m.contains_key("interval") {
        return Err("`interval` is gone: use `on: { every: \"10m\" }`".into());
    }
    Err(format!("unknown trigger {{ {} }}", m.keys().cloned().collect::<Vec<_>>().join(", ")))
}

/// `"30s"`, `"10m"`, `"2h"`, `"1d"` (or a bare number of seconds) in seconds.
fn seconds(text: &str) -> Result<f64, String> {
    let t = text.trim();
    let (num, unit) = t.split_at(t.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(t.len()));
    let n: f64 = num.trim().parse().map_err(|_| format!("bad duration `{text}` (\"30s\", \"10m\", \"2h\", \"1d\")"))?;
    let scale = match unit {
        "" | "s" => 1.0,
        "m" => 60.0,
        "h" => 3_600.0,
        "d" => 86_400.0,
        _ => return Err(format!("bad duration `{text}` (\"30s\", \"10m\", \"2h\", \"1d\")")),
    };
    Ok(n * scale)
}

/// `"09:00"` in minutes after midnight.
fn clock(text: &str) -> Result<u16, String> {
    let bad = || format!("bad time `{text}` (\"09:00\", 24-hour)");
    let (h, m) = text.trim().split_once(':').ok_or_else(bad)?;
    let (h, m): (u16, u16) = (h.parse().map_err(|_| bad())?, m.parse().map_err(|_| bad())?);
    if h > 23 || m > 59 {
        return Err(bad());
    }
    Ok(h * 60 + m)
}
