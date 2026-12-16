//! Drives the running Rycast from outside (`rycast <command>`, `crates/rycast-control`): the
//! control socket's lifecycle, and the answers. A command arrives on a socket thread, crosses
//! to the UI thread through the shell's [`Inbox`](crate::shell::core::Inbox) and is answered
//! there in [`answer`], with the same functions a key press or a hotkey calls, so the CLI and
//! the UI can't drift apart. Nothing blocks the UI thread: the socket thread does the waiting.

pub mod launcher;
pub mod prefs;
pub mod preview;

use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Instant;

use rune::Tx;
use rycast_control::transport::{self, Bind, Listener, Responder, Serving};
use rycast_control::{Command, ErrorCode, Reply};

use crate::App;
use crate::shell::core::{Inbox, Msg};

/// The control server's lifecycle. Lives outside `App` because it starts before Rune does:
/// a second `rycast` must find the first before opening a window of its own.
enum Server {
    /// Not started (headless runs such as `--snap` never start it).
    Off,
    /// The lock is held and the socket bound; waiting for the window's inbox.
    Bound(Listener),
    /// Holds the lock (and removes the socket if the app shuts down cleanly).
    Serving { _guard: Serving },
    /// It couldn't start; the app runs without a CLI (the reason was printed).
    Failed,
}

enum Event {
    /// What binding the socket found.
    Bound(Bind),
    /// The window exists, so commands can reach the UI thread.
    WindowReady,
    Served(Result<Serving, String>),
}

enum Effect {
    /// Another Rycast is running: hand it our summon and exit.
    Forward,
    Serve(Listener),
    Warn(String),
}

/// The one transition function.
fn step(server: &mut Server, ev: Event) -> Vec<Effect> {
    match (std::mem::replace(server, Server::Off), ev) {
        (Server::Off, Event::Bound(Bind::Bound(l))) => {
            *server = Server::Bound(l);
            vec![]
        }
        (Server::Off, Event::Bound(Bind::Running)) => vec![Effect::Forward],
        (Server::Off, Event::Bound(Bind::Failed(e))) => {
            *server = Server::Failed;
            vec![Effect::Warn(e)]
        }
        (Server::Bound(l), Event::WindowReady) => vec![Effect::Serve(l)],
        (Server::Off, Event::Served(Ok(serving))) => {
            *server = Server::Serving { _guard: serving };
            vec![]
        }
        (Server::Off, Event::Served(Err(e))) => {
            *server = Server::Failed;
            vec![Effect::Warn(e)]
        }
        (other, _) => {
            *server = other;
            vec![]
        }
    }
}

static SERVER: Mutex<Server> = Mutex::new(Server::Off);

/// Whether this run owns the command line (the one live Rycast; never a headless `--snap` run).
pub fn live() -> bool {
    matches!(*SERVER.lock().unwrap_or_else(PoisonError::into_inner), Server::Serving { .. })
}
static STARTED: OnceLock<Instant> = OnceLock::new();

fn feed(ev: Event, inbox: Option<&Inbox>) -> bool {
    let effects = step(&mut SERVER.lock().unwrap_or_else(PoisonError::into_inner), ev);
    let mut keep_running = true;
    for effect in effects {
        match effect {
            Effect::Forward => {
                let data = rycast_platform::Paths::resolve().data;
                let reply = transport::send(&transport::socket_path(&data), Command::Open { query: None });
                if let Reply::Error { message, .. } = reply {
                    eprintln!("rycast: another Rycast is running but didn't answer: {message}");
                }
                keep_running = false;
            }
            Effect::Serve(l) => {
                let Some(inbox) = inbox.cloned() else { continue };
                let submit: transport::Submit = Arc::new(move |command, responder| inbox.send(Msg::Control(command, responder, crate::shell::actions::LaunchType::Cli)));
                let served = transport::serve(l, submit);
                feed(Event::Served(served), None);
            }
            Effect::Warn(e) => eprintln!("rycast: no command line this run: {e}"),
        }
    }
    keep_running
}

/// Before Rune starts: takes the single-instance lock and binds the socket. Returns false when
/// another Rycast is already running (it has been told to summon its launcher instead).
pub fn start() -> bool {
    let began = *STARTED.get_or_init(Instant::now);
    let data = rycast_platform::Paths::resolve().data;
    let running = feed(Event::Bound(transport::bind(transport::socket_path(&data))), None);
    // Runs before the first frame: keep its cost visible, as plugin loading does.
    if running {
        eprintln!("rycast: control socket bound in {:.2} ms", began.elapsed().as_secs_f64() * 1000.0);
    }
    running
}

/// Once the window's inbox can wake it: starts serving.
pub fn window_ready(inbox: &Inbox) {
    feed(Event::WindowReady, Some(inbox));
}

/// Milliseconds since [`start`].
fn uptime_ms() -> u64 {
    STARTED.get().map_or(0, |t| t.elapsed().as_millis() as u64)
}

/// Answers one command on the UI thread. `from` is who sent it: the command line, Quick AI or a
/// plugin (an action it runs sees it as its launch type).
pub fn handle(s: &mut App, command: Command, responder: Responder, from: crate::shell::actions::LaunchType, tx: &mut Tx) {
    match command {
        // Answered once the OS call lands off the UI thread (`rycast_feature_settings::login`).
        Command::Login { set } => {
            use crate::surfaces::settings::login::{Event, dispatch};
            let ev = match set {
                None => Event::Query(Some(responder)),
                Some(want) => Event::Set { want, reply: Some(responder) },
            };
            dispatch(s, ev);
        }
        // A headless question is answered once its whole answer is in (`ai`).
        Command::AiAsk { prompt } => rycast_feature_quick_ai::ask_headless(s, prompt, responder),
        // Drawn by headless runs off the UI thread, answered once they're done (`preview`).
        Command::DiagCapture { path } => crate::shell::diag::ask(s, path.map(std::path::PathBuf::from), crate::shell::diag::Answer::Cli(responder), tx),
        Command::Preview { view, query, screens, theme, context } => {
            preview::start(s, preview::Ask { view, query, screens, theme, context: context.map(|c| *c) }, from, responder);
        }
        command => match command.camera() {
            // A photo is answered once it is saved or copied (`camera`).
            Some(action) => crate::surfaces::camera::act(s, action, Some(responder), tx),
            None => responder.respond(answer(s, command, from, tx)),
        },
    }
}

fn answer(s: &mut App, command: Command, from: crate::shell::actions::LaunchType, tx: &mut Tx) -> Reply {
    match command {
        Command::Status => launcher::status(s, uptime_ms()),
        Command::Open { query } => launcher::open(s, query, tx),
        Command::Hide => launcher::hide(s, tx),
        Command::Toggle => launcher::toggle(s, tx),
        Command::Type { text } => launcher::type_text(s, text, tx),
        Command::Pick { row } => launcher::pick(s, row, tx),
        Command::Filter { value } => launcher::filter(s, &value, tx),
        Command::Submit => launcher::submit(s, tx),
        Command::Back => launcher::back(s, tx),
        // While a command's argument fields show, `form set` fills them.
        Command::FormSet { field, value } if crate::launcher::arguments::showing(s) => {
            match crate::launcher::arguments::set(s, &field, value.as_str().map_or_else(|| value.to_string(), str::to_owned).as_str()) {
                Ok(()) => Reply::done(format!("set {field}")),
                Err(e) => Reply::error(rycast_control::ErrorCode::NotFound, e),
            }
        }
        Command::FormSet { field, value } => match crate::launcher::form::set(s, &field, &value) {
            Ok(()) => Reply::done(format!("set {field}")),
            Err(e) => Reply::error(rycast_control::ErrorCode::NotFound, e),
        },
        Command::Panel => launcher::panel(s, tx),
        Command::QuickLook => launcher::quick_look(s, tx),
        Command::Launcher => launcher::report(s),
        Command::Search { query, limit } => launcher::search(s, &query, limit),
        Command::Calc { query, explain } => rycast_feature_calculator::report(s, &query, explain),
        Command::Actions { prefix } => launcher::actions(s, prefix.as_deref()),
        Command::Run { action, query, argument, arguments, context, then } => {
            let launch = crate::shell::actions::Launch { how: from, query, text: argument, arguments: arguments.unwrap_or_default(), context: context.map(|c| *c) };
            let depth = s.launcher.stack.len();
            let reply = launcher::run(s, &action, launch, tx);
            match (then, matches!(reply, Reply::Error { .. })) {
                (Some(then), false) => match crate::launcher::then::attach(s, depth, *then, tx) {
                    Ok(()) => reply,
                    Err(e) => Reply::error(ErrorCode::NotFound, e),
                },
                _ => reply,
            }
        }
        Command::HotkeysList => prefs::hotkeys(s),
        Command::HotkeysBind { action, chord } => prefs::bind(s, &action, &chord),
        Command::HotkeysUnbind { action } => prefs::unbind(s, &action),
        Command::HotkeysReset { action } => prefs::reset(s, &action),
        Command::AliasesList => prefs::aliases(s),
        Command::AliasesSet { action, alias } => prefs::set_alias(s, &action, &alias),
        Command::FavoritesList => prefs::favorites(s),
        Command::FavoritesAdd { action } => prefs::add_favorite(s, &action),
        Command::FavoritesRemove { action } => prefs::remove_favorite(s, &action),
        Command::FavoritesMove { action, position } => prefs::move_favorite(s, &action, position),
        Command::UsageReset { action } => prefs::reset_usage(s, action.as_deref()),
        Command::PluginsList => prefs::plugins(s),
        Command::PluginsReload => {
            crate::plugin_host::reload(s);
            Reply::done(format!("reloaded {} plugins", s.plugins.snapshots().len()))
        }
        Command::PluginsSave { id, files } => crate::plugin_host::authoring::save(s, &id, files),
        Command::PluginsFiles { id } => crate::plugin_host::authoring::files(s, &id),
        Command::PluginsUninstall { id } => crate::plugin_host::install::uninstall(s, &id),
        Command::PluginsDisable { id } => crate::plugin_host::install::set_enabled(s, &id, false),
        Command::PluginsEnable { id } => crate::plugin_host::install::set_enabled(s, &id, true),
        Command::PluginsLog { id } => crate::plugin_host::authoring::log(s, &id),
        Command::TasksList => Reply::Tasks { tasks: crate::plugin_host::tasks::rows(s) },
        Command::TasksRun { id, data } => match crate::plugin_host::tasks::run_now(s, &id, data) {
            Ok(()) => Reply::done(format!("running {id} (`rycast plugins log` shows what it logged)")),
            Err(e) => Reply::error(ErrorCode::NotFound, e),
        },
        Command::TasksSwitch { id, on } => match crate::plugin_host::tasks::switch(s, &id, on) {
            Ok(()) => Reply::done(format!("{id} is {}", if on { "on" } else { "off" })),
            Err(e) => Reply::error(ErrorCode::NotFound, e),
        },
        Command::PrefsList => prefs::prefs(s),
        Command::PrefsSet { plugin, id, value } => prefs::set_pref(s, &plugin, &id, value),
        Command::PermissionsList => prefs::permissions(s),
        Command::PermissionsSet { plugin, permission, grant } => prefs::set_permission(s, &plugin, &permission, grant, tx),
        Command::SettingsOpen { tab } => prefs::open_settings(s, tab.as_deref(), tx),
        Command::AppsRescan => {
            crate::catalog::apps::request(s);
            Reply::done("rescanning applications")
        }
        Command::Hyper { key, shift, quick_press, glyph } => crate::surfaces::hyper_key::control(s, key.as_deref(), shift, quick_press.as_deref(), glyph),
        Command::WindowReset => {
            crate::surfaces::window_position::reset(s, tx);
            Reply::done("the launcher opens at its default spot")
        }
        Command::WelcomeReset => {
            crate::surfaces::welcome::reset(s);
            Reply::done("the welcome card shows on the next summon")
        }
        Command::ThemeList => crate::theme::report(s),
        Command::ThemeSet { theme } => crate::theme::set_theme(s, &theme),
        Command::ThemeAppearance { mode } => match crate::theme::Mode::parse(&mode) {
            Some(m) => crate::theme::set_mode(s, m),
            None => Reply::error(ErrorCode::Invalid, format!("no appearance `{mode}` (system, light, dark)")),
        },
        Command::ThemeShow { theme } => crate::theme::show(s, theme.as_deref()),
        Command::ThemeChange { set } => crate::theme::change(s, &set),
        Command::ThemeReset { theme } => crate::theme::reset(s, theme.as_deref()),
        Command::ThemeCustomize { appearance } => {
            let a = match appearance.as_deref().map(str::to_lowercase).as_deref() {
                None => Ok(crate::theme::showing(s)),
                Some("dark") => Ok(rycast_ui::Appearance::Dark),
                Some("light") => Ok(rycast_ui::Appearance::Light),
                Some(other) => Err(Reply::error(ErrorCode::Invalid, format!("no appearance `{other}` (light, dark)"))),
            };
            match a.map(|a| crate::theme::customize(s, a)) {
                Ok(Ok(path)) => Reply::done(format!("editing {}", path.display())),
                Ok(Err(e)) => Reply::error(ErrorCode::Failed, e),
                Err(r) => r,
            }
        }
        Command::Quit => {
            tx.quit();
            Reply::done("quitting")
        }
        // Launch at login, the camera and headless questions are answered in `handle`.
        Command::Login { .. }
        | Command::AiAsk { .. }
        | Command::Preview { .. }
        | Command::DiagCapture { .. }
        | Command::CameraOpen
        | Command::CameraPhoto
        | Command::CameraCopy
        | Command::CameraSwitch { .. }
        | Command::CameraMirror
        | Command::CameraClose => Reply::error(rycast_control::ErrorCode::Failed, format!("`{}` is answered in `handle`", command.name())),
        command => match command.ai() {
            Ok(action) => crate::surfaces::quick_ai::act(s, action, rycast_feature_quick_ai::Via::Cli, tx),
            Err(other) => Reply::error(rycast_control::ErrorCode::Failed, format!("`{}` has no answer", other.name())),
        },
    }
}
