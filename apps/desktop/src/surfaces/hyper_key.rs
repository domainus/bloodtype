//! Desktop adapter for `rycast-feature-hyper-key`: its kernel slot, the host impl (the worker
//! thread that starts and stops the key, the watch for its grants, the saved choice), `rycast
//! hyper`, and its card at the top of Settings → Hotkeys (Tinycast puts its own in Settings →
//! General, `Tinycast/Features/HotKeys/Settings/HyperKeySettingsSection.swift`; here it sits
//! with the hotkeys it is for).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use rune::{El, row};
use rycast_feature_hyper_key::{Choice, Event, HyperKeyHost, HyperKeyState, Status, send, status};
use rycast_kernel::{Feature, KernelBuilder, Slot};
use rycast_os::hyper::{Grant, Grants, HyperConfig, HyperHandle, HyperKey, QuickPress};
use rycast_store::Doc;
use rycast_ui::Palette;

use crate::App;
use crate::shell::core::{Msg, core};
use crate::surfaces::settings::ui;

static HYPER_KEY: Slot<HyperKeyState> = Slot::new();

const CHOICE: Doc<Choice> = Doc::new("hyper-key");

/// One job for the worker: drop `stop`, then start `start`.
type Job = (Option<Box<dyn HyperHandle>>, Option<HyperConfig>);

/// The worker's queue, made with the first job. Every start and stop runs on that one thread, in
/// order, so stopping one key never races starting the next.
static WORKER: std::sync::Mutex<Option<Sender<Job>>> = std::sync::Mutex::new(None);

/// Whether a thread is already watching for the grants (Accessibility and Input Monitoring).
static WATCHING: AtomicBool = AtomicBool::new(false);

pub struct HyperKeyFeature;

impl Feature<App> for HyperKeyFeature {
    fn id(&self) -> &'static str {
        "hyper-key"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&HYPER_KEY);
    }
}

impl HyperKeyHost for App {
    fn hyper_key(&self) -> &HyperKeyState {
        self.kernel.slots.get(&HYPER_KEY)
    }

    fn hyper_key_mut(&mut self) -> &mut HyperKeyState {
        self.kernel.slots.get_mut(&HYPER_KEY)
    }

    fn swap_hyper_key(&mut self, stop: Option<Box<dyn HyperHandle>>, start: Option<HyperConfig>) {
        let mut worker = WORKER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let tx = worker.get_or_insert_with(|| {
            let (tx, rx) = std::sync::mpsc::channel::<Job>();
            let (os, inbox) = (core(self).os.clone(), core(self).inbox.clone());
            let spawned = std::thread::Builder::new().name("rycast-hyper-key-worker".into()).spawn(move || {
                // A Caps Lock remap a crash left behind goes before anything starts.
                os.hyper.clear_leftovers();
                for (stop, start) in rx {
                    drop(stop);
                    if let Some(config) = start {
                        let result = os.hyper.start(config);
                        inbox.send(Msg::HyperKey(Event::Started { config, result }));
                    }
                }
            });
            if let Err(e) = spawned {
                eprintln!("rycast: can't start the Hyper Key's thread: {e}");
            }
            tx
        });
        tx.send((stop, start)).ok();
    }

    fn wait_for_access(&mut self, prompt: bool) {
        let (os, inbox) = (core(self).os.clone(), core(self).inbox.clone());
        if prompt && let Some(missing) = os.hyper.grants().missing() {
            os.hyper.ask(missing);
        }
        if WATCHING.swap(true, Ordering::SeqCst) {
            return;
        }
        // Tinycast retries once a second while it waits (`HyperKeyManager.healthCheck`).
        let spawned = std::thread::Builder::new().name("rycast-hyper-key-access".into()).spawn(move || {
            // Each change goes to Settings, so each permission's row turns to Granted on its own.
            let mut seen = None;
            loop {
                let now = os.hyper.grants();
                if seen != Some(now) {
                    seen = Some(now);
                    if now.all() {
                        WATCHING.store(false, Ordering::SeqCst);
                    }
                    inbox.send(Msg::HyperKey(Event::Grants(now)));
                }
                if now.all() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        });
        if spawned.is_err() {
            WATCHING.store(false, Ordering::SeqCst);
        }
    }

    fn save_hyper_key(&mut self, choice: Choice) {
        rycast_ui::set_hyper_glyph(choice.glyph_chord());
        core(self).store.write(&CHOICE, &choice);
    }
}

/// Reads the saved choice (at startup; headless runs stop here, so they never touch the keyboard).
pub fn load(s: &mut App) {
    let choice: Choice = core(s).store.read(&CHOICE);
    rycast_ui::set_hyper_glyph(choice.glyph_chord());
    s.hyper_key_mut().choice = choice;
}

/// Starts the saved Hyper key, if any (once the window exists, in the run that owns the CLI).
pub fn start(s: &mut App) {
    // Starts the worker even with no key chosen, so a remap a crash left behind is cleared.
    s.swap_hyper_key(None, None);
    let choice = s.hyper_key().choice;
    send(s, Event::Loaded(choice));
}

/// Scene `hyper-access`: Settings → Hotkeys with Left Control chosen, Accessibility granted and
/// Input Monitoring still missing (no keyboard touched).
pub fn scene_access(s: &mut App) {
    crate::launcher::scenes::settings(s, crate::surfaces::settings::Tab::Hotkeys);
    let st = s.hyper_key_mut();
    st.choice = st.choice.with_key(Some(HyperKey::LeftControl));
    if let Some(config) = st.choice.config() {
        st.phase = rycast_feature_hyper_key::Phase::NeedsAccess { config, grants: Grants { accessibility: true, input_monitoring: false } };
    }
}

/// `rycast hyper …`.
pub fn control(s: &mut App, key: Option<&str>, shift: Option<rycast_control::proto::Switch>, quick_press: Option<&str>, glyph: Option<rycast_control::proto::Switch>) -> rycast_control::Reply {
    rycast_feature_hyper_key::control(s, key, shift, quick_press, glyph)
}

/// The card at the top of Settings → Hotkeys.
pub fn card(s: &App, p: &Palette) -> El {
    let st = s.hyper_key();
    let c = st.choice;
    let key_title = c.key.map_or("None", HyperKey::title);
    // A native menu (an NSMenu on macOS), as macOS settings pick from a list. Where the platform
    // has none (Linux), a press steps to the next choice, as Settings' other pop-ups do.
    let picker = ui::popup("hyper-key", key_title, p).on_press_tx(|s: &mut App, tx: &mut rune::Tx| {
        let c = s.hyper_key().choice;
        if !rune::popup_menu_supported() {
            let next = match c.key {
                None => Some(HyperKey::ALL[0]),
                Some(k) => HyperKey::ALL.iter().position(|x| *x == k).and_then(|i| HyperKey::ALL.get(i + 1).copied()),
            };
            send(s, Event::Chose(c.with_key(next)));
            return;
        }
        let ids: Vec<(String, &str)> = std::iter::once(("none".to_owned(), "None")).chain(HyperKey::ALL.iter().map(|k| (k.to_string(), k.title()))).collect();
        let selected = c.key.map_or_else(|| "none".to_owned(), |k| k.to_string());
        tx.popup_menu(rune::PopupMenu::picker(ids, &selected), "hyper-key", |s: &mut App, picked, _| {
            let Some(picked) = picked else { return };
            let key = if picked == "none" { None } else { picked.parse::<HyperKey>().ok() };
            let c = s.hyper_key().choice.with_key(key);
            send(s, Event::Chose(c));
        });
    });
    let subtitle = match c.key {
        None => format!("Hold one key to press {} together. Hotkeys on that chord then take one finger.", c.glyphs()),
        Some(k) => format!("{} sends {}: bind any hotkey below while holding it.", k.title(), c.glyphs()),
    };
    let warn = p.orange;
    let note = match status(st) {
        Status::Off => None,
        Status::Starting => Some(("Starting…".to_owned(), p.secondary_text)),
        Status::Active => Some(("On".to_owned(), p.green)),
        Status::NeedsAccess(_) => Some(("Rycast requires the two permissions below. If they're already on, quit and reopen Rycast.".to_owned(), warn)),
        Status::Failed(why) => Some((why.to_owned(), p.danger)),
    };
    let mut rows = vec![ui::setting_noted("Hyper Key", Some(&subtitle), note.as_ref().map(|(n, ink)| (n.as_str(), *ink)), picker, p)];
    if let Status::NeedsAccess(grants) = status(st) {
        rows.push(permission(grants, Grant::Accessibility, p));
        rows.push(permission(grants, Grant::InputMonitoring, p));
    }
    if c.key.is_some_and(HyperKey::has_quick_press) {
        let quick = ui::popup("hyper-quick", c.quick_press.title(), p).on_press_tx(|s: &mut App, tx: &mut rune::Tx| {
            let mut c = s.hyper_key().choice;
            if !rune::popup_menu_supported() {
                let i = QuickPress::ALL.iter().position(|q| *q == c.quick_press).unwrap_or(0);
                c.quick_press = QuickPress::ALL[(i + 1) % QuickPress::ALL.len()];
                send(s, Event::Chose(c));
                return;
            }
            let ids = QuickPress::ALL.map(|q| (q.to_string(), q.title()));
            tx.popup_menu(rune::PopupMenu::picker(ids, &c.quick_press.to_string()), "hyper-quick", |s: &mut App, picked, _| {
                let Some(q) = picked.and_then(|q| q.parse::<QuickPress>().ok()) else { return };
                let mut c = s.hyper_key().choice;
                c.quick_press = q;
                send(s, Event::Chose(c));
            });
        });
        rows.push(ui::setting("Quick press", Some("What pressing it on its own does."), quick, p));
    }
    let shift = ui::switch("hyper-shift", c.include_shift, c.key.is_some(), p);
    let shift = if c.key.is_some() {
        shift.on_press(|s: &mut App| {
            let mut c = s.hyper_key().choice;
            c.include_shift = !c.include_shift;
            send(s, Event::Chose(c));
        })
    } else {
        shift
    };
    rows.push(ui::setting("Include Shift (⇧)", Some("Off: Hyper is ⌃⌥⌘, and Hyper with Shift is a chord of its own."), shift, p));
    let glyph = ui::switch("hyper-glyph", c.glyph, c.key.is_some(), p);
    let glyph = if c.key.is_some() {
        glyph.on_press(|s: &mut App| {
            let mut c = s.hyper_key().choice;
            c.glyph = !c.glyph;
            send(s, Event::Chose(c));
        })
    } else {
        glyph
    };
    // Raycast's own wording (Settings → Advanced → Hyper Key).
    rows.push(ui::setting(&format!("Replace occurrences of {} with {}", c.glyphs(), rycast_ui::HYPER), None, glyph, p));
    ui::section(None, rows, p)
}

/// One permission's row, each with its own status and button, as Hex lists them
/// (`Hex/Features/Settings/PermissionsSectionView.swift`: a title, then Grant or a green check)
/// with Hex's wording ("Input Monitoring is required so Hex can listen for your hotkey.").
fn permission(grants: Grants, grant: Grant, p: &Palette) -> El {
    let (key, title, why) = match grant {
        Grant::Accessibility => ("hyper-grant-accessibility", "Accessibility", "Accessibility is required so Rycast can turn the keys you press into Hyper."),
        Grant::InputMonitoring => ("hyper-grant-input-monitoring", "Input Monitoring", "Input Monitoring is required so Rycast can listen for your Hyper Key."),
    };
    let control = if grants.has(grant) {
        row().gap(6.0).center_y().child(rune::text("✓ Granted").font(rycast_ui::type_::body()).color(p.green))
    } else {
        // The OS's own prompt, then that permission's pane of System Settings.
        ui::push(key, "Grant", p).on_press(move |s: &mut App| core(s).os.hyper.ask(grant))
    };
    ui::setting(title, Some(why), control, p)
}
