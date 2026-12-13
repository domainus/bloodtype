//! Launch at login (Settings → General, `rycast login [on|off]`), on Rune's `login_item`:
//! `SMAppService.mainAppService` on macOS 13+ (so Rycast shows under System Settings → General →
//! Login Items like any other app; it needs Rycast.app, never a bare binary), an XDG autostart
//! entry on Linux. Headless runs (`--snap`) use Rune's in-memory backend.
//!
//! The OS is the only record of the setting: nothing is saved here, so a change made in System
//! Settings shows the next time Settings opens. Each OS call can block, so it runs off the UI
//! thread and lands as an [`Event`]; [`step`] is the one transition function.

use rune::login_item::{self, LoginItemOptions, LoginItemStatus};
use rycast_control::proto::Switch;
use rycast_control::transport::Responder;
use rycast_control::{ErrorCode, Reply};

use crate::SettingsHost;

/// Sends an [`Event`] to the UI thread from any thread.
pub type Post = std::sync::Arc<dyn Fn(Event) + Send + Sync>;

/// What Rycast knows about its login item.
#[derive(Default)]
pub enum Login {
    /// Not asked yet this run.
    #[default]
    Unknown,
    /// Reading the OS's answer; `waiting` CLI calls get it.
    Reading { waiting: Vec<Responder> },
    Known(LoginItemStatus),
    /// Turning it on or off; `waiting` CLI calls get the result.
    Writing { want: Switch, waiting: Vec<Responder> },
}

pub enum Event {
    /// Settings opened, or `rycast login` asked.
    Query(Option<Responder>),
    /// The toggle, or `rycast login on|off`.
    Set { want: Switch, reply: Option<Responder> },
    Read(LoginItemStatus),
    Wrote(Result<LoginItemStatus, String>),
}

pub enum Effect {
    Read,
    Write(Switch),
    Reply(Responder, Reply),
    /// Shown at the top of Settings.
    Notice(String),
}

/// How a status reads, in Settings and on the command line.
pub fn describe(st: LoginItemStatus) -> &'static str {
    match st {
        LoginItemStatus::Enabled => "on",
        LoginItemStatus::Disabled => "off",
        LoginItemStatus::RequiresApproval => "waiting for you to allow Rycast in System Settings → General → Login Items",
        LoginItemStatus::NotFound => "unavailable: open Rycast.app (from /Applications), not the bare binary",
        LoginItemStatus::Unsupported => "not supported on this system",
    }
}

/// How a status reads as a reply: `Reply::done` after a write, `Reply::unchanged` after a read.
fn answer(st: LoginItemStatus, reply: fn(String) -> Reply) -> Reply {
    reply(format!("launch at login: {}", describe(st)))
}

fn replies(waiting: Vec<Responder>, reply: &Reply) -> Vec<Effect> {
    waiting.into_iter().map(|r| Effect::Reply(r, reply.clone())).collect()
}

pub fn step(login: &mut Login, ev: Event) -> Vec<Effect> {
    match (std::mem::take(login), ev) {
        (Login::Unknown | Login::Known(_), Event::Query(reply)) => {
            *login = Login::Reading { waiting: reply.into_iter().collect() };
            vec![Effect::Read]
        }
        (Login::Reading { mut waiting }, Event::Query(reply)) => {
            waiting.extend(reply);
            *login = Login::Reading { waiting };
            vec![]
        }
        (Login::Writing { want, mut waiting }, Event::Query(reply)) => {
            waiting.extend(reply);
            *login = Login::Writing { want, waiting };
            vec![]
        }
        // A read still running lands in `Writing` and is dropped: the write's answer is newer.
        (Login::Unknown | Login::Known(_), Event::Set { want, reply }) => {
            *login = Login::Writing { want, waiting: reply.into_iter().collect() };
            vec![Effect::Write(want)]
        }
        (Login::Reading { mut waiting }, Event::Set { want, reply }) => {
            waiting.extend(reply);
            *login = Login::Writing { want, waiting };
            vec![Effect::Write(want)]
        }
        (state @ Login::Writing { .. }, Event::Set { reply, .. }) => {
            *login = state;
            reply.map(|r| Effect::Reply(r, Reply::error(ErrorCode::Busy, "launch at login is already changing"))).into_iter().collect()
        }
        (Login::Reading { waiting }, Event::Read(st)) => {
            *login = Login::Known(st);
            replies(waiting, &answer(st, Reply::unchanged))
        }
        (Login::Writing { waiting, .. }, Event::Wrote(Ok(st))) => {
            *login = Login::Known(st);
            replies(waiting, &answer(st, Reply::done))
        }
        // It failed: say why, and read what the OS has now.
        (Login::Writing { waiting, .. }, Event::Wrote(Err(e))) => {
            *login = Login::Reading { waiting: Vec::new() };
            let mut effects = replies(waiting, &Reply::error(ErrorCode::Failed, e.clone()));
            effects.push(Effect::Notice(e));
            effects.push(Effect::Read);
            effects
        }
        (state, Event::Read(_) | Event::Wrote(_)) => {
            *login = state;
            vec![]
        }
    }
}

/// Feeds the machine and runs its effects.
pub fn dispatch(h: &mut dyn SettingsHost, ev: Event) {
    let effects = step(&mut h.settings_mut().login, ev);
    for effect in effects {
        match effect {
            Effect::Read => spawn(h, || Event::Read(in_bundle(login_item::status_with(&options()))), Event::Read(LoginItemStatus::Unsupported)),
            Effect::Write(want) => spawn(
                h,
                move || Event::Wrote(login_item::set_enabled_with(want == Switch::On, &options()).map(in_bundle).map_err(|e| e.to_string())),
                Event::Wrote(Err("couldn't start a thread to change the login item".into())),
            ),
            Effect::Reply(r, reply) => r.respond(reply),
            Effect::Notice(n) => h.settings_mut().notice = Some(n),
        }
    }
}

/// `NotFound` means two things on macOS: Rune gives it when Rycast isn't running from an `.app`
/// (nothing to register), and `SMAppService.mainAppService.status` gives it for a bundle it has
/// no record of yet, which is every ad-hoc-signed build until it registers (the Homebrew cask
/// is one; see sindresorhus/LaunchAtLogin#100). Registering works in the second case, so from
/// inside a bundle `NotFound` reads as off, and a failed register says why.
fn in_bundle(st: LoginItemStatus) -> LoginItemStatus {
    let bundled = std::env::current_exe()
        .and_then(|exe| exe.canonicalize())
        .is_ok_and(|exe| exe.ancestors().any(|dir| dir.extension().is_some_and(|ext| ext == "app")));
    match st {
        LoginItemStatus::NotFound if bundled => LoginItemStatus::Disabled,
        st => st,
    }
}

/// The name a Linux autostart entry shows (macOS takes the bundle's own).
fn options() -> LoginItemOptions {
    LoginItemOptions::new().display_name("Rycast")
}

/// Runs `job` off the UI thread; its event comes back through the inbox. If no thread starts,
/// `failed` lands instead, so the machine never waits forever.
fn spawn(h: &dyn SettingsHost, job: impl FnOnce() -> Event + Send + 'static, failed: Event) {
    let post = h.post_login();
    let sender = post.clone();
    if let Err(e) = rune::task::spawn("rycast-login-item", move || sender(job())) {
        eprintln!("rycast: can't reach the login item: {e}");
        post(failed);
    }
}
