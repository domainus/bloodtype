//! Runs an asynchronous service call the gate allowed. Anything that can block (a process, an
//! HTTP request, an accessibility round trip, the keychain) runs on a worker thread and settles
//! the plugin's Promise from there; the UI thread only reads what the call needs.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use rune::Tx;
use rune::credentials::Credentials;
use rycast_os::OsError;
use rycast_os::input::Quit;
use rycast_os::ax::{Align, Anchor, Placement, Rect, Screen, WindowInfo, WindowRef};
use rycast_os::net::{OAuthRequest, Request};
use rycast_plugin_runtime::{Call, Data};

use super::done::Done;
use rycast_plugin_spec::Method;

use crate::App;
use crate::shell::core::core;

type Job = Box<dyn FnOnce() -> Result<Data, String> + Send>;

/// The longest a plugin's `Process.Run` may ask to wait: ten minutes.
const MAX_PROCESS_SECS: f64 = 600.0;

/// Settles `done` with `job`'s result, on a worker thread.
fn work(done: Done, job: Job) {
    let spawned = rune::task::spawn("rycast-service", move || match job() {
        Ok(d) => done.complete(d),
        Err(e) => done.reject(e),
    });
    if let Err(e) = spawned {
        eprintln!("rycast: can't start a service worker: {e}");
    }
}

fn os_err(e: OsError) -> String {
    e.to_string()
}

fn map(fields: impl IntoIterator<Item = (&'static str, Data)>) -> Data {
    Data::Map(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn arg_str(call: &Call, i: usize) -> String {
    call.args.get(i).and_then(Data::as_str).unwrap_or_default().to_owned()
}

fn arg_num(call: &Call, i: usize) -> f64 {
    call.args.get(i).and_then(Data::as_f64).unwrap_or_default()
}

fn rect(d: &Data) -> Rect {
    let f = |k: &str| d.get(k).as_f64().unwrap_or_default();
    Rect { x: f("x"), y: f("y"), w: f("w"), h: f("h") }
}

fn frame(r: Rect) -> Data {
    map([("x", Data::Number(r.x)), ("y", Data::Number(r.y)), ("w", Data::Number(r.w)), ("h", Data::Number(r.h))])
}

fn window(w: WindowInfo) -> Data {
    map([
        ("pid", Data::Integer(w.pid.into())),
        ("index", Data::Integer(w.index as i64)),
        ("id", w.id.map_or(Data::Nil, |id| Data::Integer(id.into()))),
        ("app", Data::String(w.app)),
        ("title", Data::String(w.title)),
        ("frame", frame(w.frame)),
        ("minimized", Data::Bool(w.minimized)),
        ("fullscreen", Data::Bool(w.fullscreen)),
    ])
}

/// A `WindowRef` (any `WindowInfo` will do).
fn window_ref(d: &Data) -> WindowRef {
    let n = |k: &str| d.get(k).as_f64();
    WindowRef { pid: n("pid").unwrap_or_default() as i32, index: n("index").unwrap_or_default() as usize, id: n("id").map(|id| id as u32) }
}

/// `Windows.Move`'s frame and `MoveOptions`, parsed once here.
fn placement(frame: &Data, options: &Data) -> Placement {
    let (x, y) = match options.get("anchor").as_str().unwrap_or("topLeft") {
        "top" => (Align::Center, Align::Start),
        "topRight" => (Align::End, Align::Start),
        "left" => (Align::Start, Align::Center),
        "center" => (Align::Center, Align::Center),
        "right" => (Align::End, Align::Center),
        "bottomLeft" => (Align::Start, Align::End),
        "bottom" => (Align::Center, Align::End),
        "bottomRight" => (Align::End, Align::End),
        _ => (Align::Start, Align::Start),
    };
    let within = options.get("within");
    Placement {
        frame: rect(frame),
        anchor: Anchor { x, y },
        resize: options.get("resize").as_bool().unwrap_or(true),
        within: matches!(within, Data::Map(_)).then(|| rect(within)),
    }
}

fn screen(s: Screen) -> Data {
    map([("id", Data::Integer(s.id.into())), ("frame", frame(s.frame)), ("visible", frame(s.visible))])
}

/// The keychain entry for a plugin's secret: `rycast/<plugin>/<kind>/<name>`. Each plugin sees
/// only its own entries.
fn secret_key(plugin: &str, kind: &str, name: &str) -> String {
    format!("rycast/{plugin}/{kind}/{name}")
}

fn read_secret(key: &str) -> Result<Data, String> {
    match Credentials::system().read(key).map_err(|e| e.to_string())? {
        Some(c) => Ok(Data::String(String::from_utf8_lossy(c.secret()).into_owned())),
        None => Ok(Data::Nil),
    }
}

/// Runs one allowed call.
pub fn run(s: &mut App, call: Call, done: Done, tx: &mut Tx) {
    let c = core(s);
    let os = c.os.clone();
    let previous = c.previous_app.clone().map(|(pid, _)| pid);
    let plugin = call.plugin.clone();
    let job: Job = match call.method {
        Method::PreferencesGetSecret => {
            let key = secret_key(&plugin, "pref", &arg_str(&call, 0));
            Box::new(move || read_secret(&key))
        }
        Method::OpenUrl => {
            let url = arg_str(&call, 0);
            match crate::shell::opens::url(tx, &url) {
                Ok(()) => return done.complete(Data::Nil),
                // Rune opens only web and mail links; an app's own scheme (System Settings'
                // `x-apple.systempreferences:`, Calendar's `ical:`, `zoommtg:`) goes to the OS.
                Err(rune::OpenUrlError::UnsupportedScheme(_)) => Box::new(move || crate::shell::opens::external(&url).map(|()| Data::Nil).map_err(os_err)),
                Err(e) => return done.reject(format!("can't open {url}: {e:?}")),
            }
        }
        Method::OpenWith => {
            let target = expand_home(&arg_str(&call, 0));
            let Some(app) = app_path(s, &arg_str(&call, 1)) else { return done.reject(format!("no installed app is called {}", arg_str(&call, 1))) };
            Box::new(move || os.apps.open_with(&app, &target).map(|()| Data::Nil).map_err(os_err))
        }
        Method::NotifyShow => {
            let (title, body) = (arg_str(&call, 0), arg_str(&call, 1));
            if let Some(shared) = &super::state(s).shared {
                let text = if body.is_empty() { title.clone() } else { format!("{title}: {body}") };
                shared.borrow_mut().note(&plugin, rycast_control::proto::LogKind::Notification, text);
            }
            // One id per notification, so a plugin's notifications stack rather than replace.
            let id = format!("{plugin}.{}", rycast_platform::wall_ms());
            Box::new(move || crate::shell::notify::post(&id, &title, &body).map(|()| Data::Nil).map_err(os_err))
        }
        Method::OpenPath => {
            let path = expand_home(&arg_str(&call, 0));
            // Checked first, so a moved file names itself instead of opening nothing (Tinycast's
            // `QuicklinkLauncher.open` does the same).
            if !std::path::Path::new(&path).exists() {
                return done.reject(format!("nothing exists at {path}"));
            }
            match crate::shell::opens::path(tx, std::path::Path::new(&path)) {
                Ok(()) => return done.complete(Data::Nil),
                Err(e) => return done.reject(format!("can't open {path}: {e:?}")),
            }
        }
        Method::ClipboardWriteText => {
            let text = arg_str(&call, 0);
            Box::new(move || os.clipboard.write_text(&text).map(|()| Data::Nil).map_err(os_err))
        }
        Method::ClipboardReadText => Box::new(move || {
            let c = os.clipboard.read().map_err(os_err)?;
            Ok(Data::String(c.readable_text().unwrap_or_default()))
        }),
        Method::PasteText => {
            // Close the panel and hand focus back first, so ⌘V lands in the user's app.
            crate::launcher::view::dispatch(s, crate::launcher::Event::Dismiss, tx);
            let text = arg_str(&call, 0);
            if !crate::shell::can_paste(s, &text) {
                return done.complete(Data::Nil);
            }
            let cursor = call.args.get(1).map_or(0, |o| o.get("cursor").as_f64().map_or(0, |c| c.max(0.0) as usize));
            Box::new(move || {
                if let Some(pid) = previous {
                    os.input.activate(pid).ok();
                    std::thread::sleep(Duration::from_millis(120));
                }
                os.clipboard.write_text(&text).map_err(os_err)?;
                os.input.paste().and_then(|()| super::engines::caret_back(&*os.input, cursor)).map(|()| Data::Nil).map_err(os_err)
            })
        }
        Method::HttpFetch => {
            let init = call.args.get(1).cloned().unwrap_or_default();
            let req = Request {
                method: init.get("method").as_str().unwrap_or("GET").to_owned(),
                url: arg_str(&call, 0),
                headers: match init.get("headers") {
                    Data::Map(m) => m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_owned())).collect(),
                    _ => Vec::new(),
                },
                body: init.get("body").as_str().map(|b| b.as_bytes().to_vec()),
                timeout: None,
            };
            Box::new(move || {
                let res = rycast_os::net::fetch(&req).map_err(os_err)?;
                let headers = res.headers.into_iter().map(|(k, v)| (k, Data::String(v))).collect::<BTreeMap<_, _>>();
                Ok(map([
                    ("status", Data::Integer(res.status.into())),
                    ("headers", Data::Map(headers)),
                    ("body", Data::String(String::from_utf8_lossy(&res.body).into_owned())),
                ]))
            })
        }
        Method::OAuthSignIn => {
            let spec = call.args.first().cloned().unwrap_or_default();
            let text = |k: &str| spec.get(k).as_str().unwrap_or_default().to_owned();
            let provider = text("provider");
            let req = OAuthRequest {
                authorize_url: text("authorizeUrl"),
                token_url: text("tokenUrl"),
                client_id: text("clientId"),
                scopes: match spec.get("scopes") {
                    Data::List(l) => l.iter().filter_map(|d| d.as_str().map(str::to_owned)).collect(),
                    _ => Vec::new(),
                },
                extra: Vec::new(),
            };
            let key = secret_key(&plugin, "oauth", &provider);
            Box::new(move || {
                // A stored token is reused; the plugin signs out to force a new sign-in.
                if let Data::String(saved) = read_secret(&key)?
                    && let Ok(json) = serde_json::from_str::<serde_json::Value>(&saved)
                {
                    return Ok(Data::from_json(&json));
                }
                let body = rycast_os::net::sign_in(&req, crate::shell::opens::external).map_err(os_err)?;
                Credentials::system().write(&key, &provider, body.as_bytes()).map_err(|e| e.to_string())?;
                let json: serde_json::Value = serde_json::from_str(&body).map_err(|e| format!("token response: {e}"))?;
                Ok(Data::from_json(&json))
            })
        }
        Method::OAuthSignOut => {
            let key = secret_key(&plugin, "oauth", &arg_str(&call, 0));
            Box::new(move || Credentials::system().delete(&key).map(|_| Data::Nil).map_err(|e| e.to_string()))
        }
        Method::SecretsGet => {
            let key = secret_key(&plugin, "secret", &arg_str(&call, 0));
            Box::new(move || read_secret(&key))
        }
        Method::SecretsSet => {
            let (name, value) = (arg_str(&call, 0), arg_str(&call, 1));
            let key = secret_key(&plugin, "secret", &name);
            Box::new(move || Credentials::system().write(&key, &name, value.as_bytes()).map(|()| Data::Nil).map_err(|e| e.to_string()))
        }
        Method::SecretsDelete => {
            let key = secret_key(&plugin, "secret", &arg_str(&call, 0));
            Box::new(move || Credentials::system().delete(&key).map(|_| Data::Nil).map_err(|e| e.to_string()))
        }
        // Where the OS has no such switch (Linux), there is nothing to grant.
        Method::AccessibilityGranted => Box::new(move || Ok(Data::Bool(!cfg!(target_os = "macos") || os.ax.trusted(false)))),
        Method::AccessibilityRequest => Box::new(move || os.ax.open_settings().map(|()| Data::Nil).map_err(os_err)),
        Method::WindowsList => {
            let all = call.args.first().and_then(Data::as_bool).unwrap_or(false);
            let pid = if all { None } else { previous };
            Box::new(move || Ok(Data::List(os.ax.windows(pid).map_err(os_err)?.into_iter().map(window).collect())))
        }
        Method::WindowsFocused => {
            // A named app (a layout placing the apps it opened), else the app in front now (a
            // hotkey fires over it), unless that is Rycast itself: then the app it opened over
            // (Tinycast's `WindowTarget`).
            let named = call.args.first().and_then(Data::as_f64).map(|pid| pid as i32);
            Box::new(move || {
                let own = std::process::id() as i32;
                let target = named.or_else(|| os.input.frontmost().map(|(pid, _)| pid).filter(|&pid| pid != own).or(previous));
                let Some(pid) = target else { return Ok(Data::Nil) };
                Ok(os.ax.focused_window(pid).map_err(os_err)?.map_or(Data::Nil, window))
            })
        }
        Method::WindowsFocus => {
            let target = window_ref(call.args.first().unwrap_or(&Data::Nil));
            Box::new(move || os.ax.focus(target).map(|()| Data::Nil).map_err(os_err))
        }
        Method::WindowsMove => {
            let target = window_ref(call.args.first().unwrap_or(&Data::Nil));
            let how = placement(call.args.get(1).unwrap_or(&Data::Nil), call.args.get(2).unwrap_or(&Data::Nil));
            Box::new(move || os.ax.place(target, how).map(frame).map_err(os_err))
        }
        Method::WindowsSetFullscreen => {
            let target = window_ref(call.args.first().unwrap_or(&Data::Nil));
            let on = call.args.get(1).and_then(Data::as_bool).unwrap_or(false);
            Box::new(move || os.ax.set_fullscreen(target, on).map(|()| Data::Nil).map_err(os_err))
        }
        Method::WindowsScreens => Box::new(move || Ok(Data::List(os.ax.screens().map_err(os_err)?.into_iter().map(screen).collect()))),
        Method::MenusList => {
            let Some(pid) = previous else { return done.reject("no app was frontmost when Rycast opened") };
            Box::new(move || {
                let items = os.ax.menus(pid).map_err(os_err)?;
                Ok(Data::List(
                    items
                        .into_iter()
                        .map(|m| {
                            map([
                                ("path", Data::List(m.path.into_iter().map(Data::String).collect())),
                                ("enabled", Data::Bool(m.enabled)),
                                ("shortcut", m.shortcut.map_or(Data::Nil, |k| Data::List(k.keycaps().into_iter().map(Data::String).collect()))),
                            ])
                        })
                        .collect(),
                ))
            })
        }
        Method::MenusPress => {
            let Some(pid) = previous else { return done.reject("no app was frontmost when Rycast opened") };
            let path: Vec<String> = match call.args.first() {
                Some(Data::List(l)) => l.iter().filter_map(|d| d.as_str().map(str::to_owned)).collect(),
                _ => Vec::new(),
            };
            crate::launcher::view::dispatch(s, crate::launcher::Event::Dismiss, tx);
            Box::new(move || os.ax.press_menu(pid, &path).map(|()| Data::Nil).map_err(os_err))
        }
        Method::AppsRunning => Box::new(move || {
            Ok(Data::List(
                os.input
                    .running()
                    .into_iter()
                    .map(|(pid, name, path)| {
                        map([
                            ("pid", Data::Integer(pid.into())),
                            ("name", Data::String(name)),
                            ("path", path.map_or(Data::Nil, |p| Data::String(p.display().to_string()))),
                        ])
                    })
                    .collect(),
            ))
        }),
        Method::AppsQuit => {
            let pid = arg_num(&call, 0) as i32;
            // The contract's `force` flag, read once.
            let how = if call.args.get(1).and_then(Data::as_bool).unwrap_or(false) { Quit::Force } else { Quit::Ask };
            Box::new(move || os.input.quit(pid, how).map(|()| Data::Nil).map_err(os_err))
        }
        Method::FilesSearch => {
            let query = arg_str(&call, 0);
            let limit = call.args.get(1).and_then(Data::as_f64).map_or(50, |n| n.clamp(1.0, 500.0) as usize);
            let scope = rycast_feature_file_search::settings(s).scope;
            let home = os.env.home.clone();
            let stale = rycast_feature_file_search::service_ticket();
            Box::new(move || {
                let hits = rycast_feature_file_search::search(&query, &scope, home.as_deref(), limit, &stale)?;
                Ok(Data::List(
                    hits.into_iter()
                        .map(|h| {
                            map([
                                ("path", Data::String(h.path.display().to_string())),
                                ("name", Data::String(h.name)),
                                ("folder", Data::Bool(h.entry == rycast_os::files::Entry::Folder)),
                                ("where", Data::String(h.place)),
                            ])
                        })
                        .collect(),
                ))
            })
        }
        Method::FilesReveal => {
            let path = PathBuf::from(arg_str(&call, 0));
            Box::new(move || os.apps.reveal(&path).map(|()| Data::Nil).map_err(os_err))
        }
        Method::FilesTrash => {
            let paths: Vec<PathBuf> = match call.args.first() {
                Some(Data::List(l)) => l.iter().filter_map(Data::as_str).map(|p| PathBuf::from(expand_home(p))).collect(),
                Some(d) => d.as_str().map(|p| PathBuf::from(expand_home(p))).into_iter().collect(),
                None => Vec::new(),
            };
            Box::new(move || {
                let env = rycast_platform::Env::resolve();
                for path in &paths {
                    rycast_os::trash::trash(path, &env).map_err(os_err)?;
                }
                Ok(Data::Nil)
            })
        }
        Method::SelectionGet => Box::new(move || os.ax.selected_text().map(Data::String).map_err(os_err)),
        Method::SystemRun => {
            let action = match rycast_os::system::SystemAction::parse(&arg_str(&call, 0)) {
                Ok(a) => a,
                Err(e) => return done.reject(os_err(e)),
            };
            Box::new(move || rycast_os::system::run(action).map(Data::String).map_err(os_err))
        }
        Method::ProcessRun => {
            let program = arg_str(&call, 0);
            let args: Vec<String> = match call.args.get(1) {
                Some(Data::List(l)) => l.iter().filter_map(|d| d.as_str().map(str::to_owned)).collect(),
                _ => Vec::new(),
            };
            let opts = call.args.get(2).cloned().unwrap_or_default();
            let mut env: Vec<(String, String)> = match opts.get("env") {
                Data::Map(m) => m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned()))).collect(),
                _ => Vec::new(),
            };
            let timeout = opts.get("timeout").as_f64().map_or(rycast_os::process::DEFAULT_TIMEOUT, |t| Duration::from_secs_f64(t.clamp(0.1, MAX_PROCESS_SECS)));
            let options = rycast_os::process::Options {
                stdin: opts.get("stdin").as_str().map(|t| t.as_bytes().to_vec()),
                cwd: opts.get("cwd").as_str().map(|d| PathBuf::from(expand_home(d))),
                env: Vec::new(),
                timeout,
            };
            Box::new(move || {
                // The login shell's PATH, so `cargo` or `brew` are found from an app started by
                // the Dock; a PATH the plugin gives wins.
                if !env.iter().any(|(k, _)| k == "PATH")
                    && let Some(path) = rycast_os::process::login_path()
                {
                    env.push(("PATH".to_owned(), path.to_owned()));
                }
                let out = rycast_os::process::run_with(&program, &args, &rycast_os::process::Options { env, ..options }).map_err(os_err)?;
                Ok(map([
                    ("status", Data::Integer(out.status.into())),
                    ("stdout", Data::String(String::from_utf8_lossy(&out.stdout).into_owned())),
                    ("stderr", Data::String(out.stderr)),
                ]))
            })
        }
        Method::LogInfo
        | Method::LogWarn
        | Method::StoreGet
        | Method::StoreSet
        | Method::StoreDelete
        | Method::StoreKeys
        | Method::PreferencesGet
        | Method::ToastHide
        | Method::HUDShow
        | Method::EnvironmentGet => return done.reject(format!("{} is synchronous", call.method)),
        Method::ToastShow => {
            let arg = call.args.first().cloned().unwrap_or_default();
            match super::toast::Toast::from_call(&plugin, &arg, done) {
                Ok(t) => {
                    if let Some(shared) = &super::state(s).shared {
                        shared.borrow_mut().note(&plugin, rycast_control::proto::LogKind::Toast, t.title.clone());
                    }
                    super::toast_event(s, super::toast::Event::Show(t));
                }
                Err((done, e)) => done.reject(e),
            }
            return;
        }
        Method::AlertConfirm => return super::alert::confirm(s, call, done, tx),
        Method::AppsFrontmost => {
            let Some((pid, name)) = core(s).previous_app.clone() else { return done.complete(Data::Nil) };
            // The bundle id is the catalog key of the app by that name (`app:<bundle id>`).
            let listed = core(s).catalog.items().find(|i| i.kind == rycast_catalog::Kind::App && i.title == name).map(|i| (i.key.clone(), i.target.clone()));
            let bundle = listed.as_ref().and_then(|(key, _)| key.strip_prefix("app:")).filter(|id| !id.starts_with('/')).map(str::to_owned);
            let known = listed.and_then(|(_, target)| target);
            Box::new(move || {
                let path = known.or_else(|| os.input.running().into_iter().find(|(p, _, _)| *p == pid).and_then(|(_, _, path)| path));
                Ok(map([
                    ("pid", Data::Integer(pid.into())),
                    ("name", Data::String(name)),
                    ("path", path.map_or(Data::Nil, |p| Data::String(p.display().to_string()))),
                    ("bundleId", bundle.map_or(Data::Nil, Data::String)),
                ]))
            })
        }
        Method::SelectionFiles => {
            // Raycast's `getSelectedFinderItems` reads Finder only while it is frontmost: a
            // selection in a Finder window behind other apps isn't what the user means.
            let finder = core(s).previous_app.as_ref().is_some_and(|(_, name)| name == "Finder");
            if !finder {
                return done.reject("Finder wasn't the frontmost app when Rycast opened");
            }
            Box::new(move || Ok(Data::List(rycast_os::files::finder_selection().map_err(os_err)?.into_iter().map(|p| Data::String(p.display().to_string())).collect())))
        }
        Method::BloodTypeRun => return super::rycast::run(s, call, done, tx),
        Method::BannerShow => {
            let arg = call.args.first().cloned().unwrap_or_default();
            match crate::shell::banner::Spec::from_call(&plugin, &arg) {
                Ok(spec) => crate::shell::banner::handle(s, crate::shell::banner::Event::Show(spec, done), tx),
                Err(e) => done.reject(e),
            }
            return;
        }
        Method::BannerHide => {
            crate::shell::banner::handle(s, crate::shell::banner::Event::Hide { plugin, id: arg_str(&call, 0) }, tx);
            return done.complete(Data::Nil);
        }
        Method::CalendarAccess | Method::CalendarRequestAccess | Method::CalendarCalendars | Method::CalendarEvents | Method::CalendarAttendees => {
            super::calendar::job(&os, &core(s).inbox, &call)
        }
        Method::MCPCall => rycast_feature_quick_ai::bridge::job(s, &call),
    };
    work(done, job);
}

/// An installed app by its path, or by its name as the launcher lists it (any case).
pub fn app_path(s: &App, app: &str) -> Option<PathBuf> {
    let p = PathBuf::from(expand_home(app));
    if p.is_absolute() && p.exists() {
        return Some(p);
    }
    let wanted = app.trim().trim_end_matches(".app").to_lowercase();
    core(s).catalog.items().filter(|i| i.kind == rycast_catalog::Kind::App).find(|i| i.title.to_lowercase() == wanted).and_then(|i| i.target.clone())
}

/// `~` and `~/…` as the user's home folder; any other path unchanged.
pub fn expand_home(path: &str) -> String {
    let home = || rycast_platform::Env::resolve().home;
    match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => home().map_or_else(|| path.to_owned(), |h| format!("{}{rest}", h.display())),
        _ => path.to_owned(),
    }
}
