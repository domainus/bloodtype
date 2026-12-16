//! The launcher window: a borderless panel, hidden until a hotkey summons it. Global hotkeys
//! come from the kernel's registry (`shell::hotkeys`), registered once the window exists.

use rune::{
    App as RuneApp, AppSpec, Cx, El, WindowOptions, WindowSpec,
};
use rycast_ui::metrics;

use crate::App;
use crate::launcher::{Event, Phase, view};

/// Headless scenes (`--snap out.png --scene <name>`, debug builds): ways to look at the app.
type Scene = (&'static str, fn(&mut App));

const SCENES: &[Scene] = &[
    ("open", |s| s.launcher.phase = Phase::Open { picked: 0 }),
    // Typing "term": apps and commands ranked together, with icons.
    ("search", |s| {
        s.launcher.phase = Phase::Open { picked: 0 };
        s.launcher.query.insert("term");
    }),
    // The calculator's answer as root search's first row.
    ("calc", |s| {
        s.launcher.phase = Phase::Open { picked: 0 };
        s.launcher.query.insert("(3 + 4) * 12.5 km / 2 h");
        rycast_feature_calculator::typed(s, "(3 + 4) * 12.5 km / 2 h");
    }),
    // The second result picked (one Down arrow).
    ("pick", |s| s.launcher.phase = Phase::Open { picked: 1 }),
    // The action panel (⌘K) over the first result.
    ("actions", |s| {
        s.launcher.query.insert("term");
        s.launcher.phase = Phase::Actions { row: 0, picked: 0, menu: crate::launcher::Menu::Top };
    }),
    // Clipboard History's action panel: built-in actions in sections.
    ("history-actions", crate::launcher::scenes::history_actions),
    // Quick Look on a file row.
    ("quicklook", crate::launcher::scenes::quick_look),
    // The host's alias form for the first app.
    ("alias", crate::launcher::scenes::alias),
    // The quicklinks plugin's list view.
    ("view", crate::launcher::scenes::plugin_view),
    // A plugin form with every kind of field.
    ("form", crate::launcher::scenes::form),
    // A detail view with metadata.
    ("detail", crate::launcher::scenes::detail),
    // A plugin asking for a permission.
    ("permission", crate::launcher::scenes::permission),
    // Settings → Hotkeys, drawn inside the launcher's window.
    ("settings", |s| crate::launcher::scenes::settings(s, crate::surfaces::settings::Tab::Hotkeys)),
    // Settings → Hotkeys with the Hyper Key waiting for Input Monitoring (Accessibility granted).
    ("hyper-access", crate::surfaces::hyper_key::scene_access),
    ("general", crate::launcher::scenes::general),
    ("appearance", crate::launcher::scenes::appearance),
    ("extensions", |s| crate::launcher::scenes::settings(s, crate::surfaces::settings::Tab::Extensions)),
    ("hotkey-search", crate::launcher::scenes::hotkey_search),
    ("hotkey-record", crate::launcher::scenes::hotkey_record),
    // My Schedule over a sample day of meetings (no calendar needed).
    ("schedule", crate::launcher::scenes::schedule),
    // My Schedule's "meeting starting" banner, drawn in the launcher's place.
    ("banner", crate::shell::banner::scene),
    // Open Camera, filming a test card (no camera needed).
    ("camera", crate::launcher::scenes::camera),
    // Open Camera as a check before joining a meeting: ↵ joins.
    ("camera-then", crate::launcher::scenes::camera_then),
    // Quick AI mid-answer: a tool row and OpenCode asking permission (no service needed).
    ("ai", crate::surfaces::quick_ai::scene),
    // Quick AI with files: a question sent with pictures and a PDF, more waiting in the tray.
    ("ai-files", crate::surfaces::quick_ai::scene_files),
    // A Quick AI answer drawing ```ui outlines: a settings mockup and a status board.
    ("ai-ui", crate::surfaces::quick_ai::scene_ui),
    // Root search for a question: the "Ask AI" row at the bottom.
    ("ask", |s| {
        s.launcher.phase = Phase::Open { picked: 0 };
        s.launcher.query.insert("how do I bind a hotkey");
    }),
    // What `rycast preview` asks a headless run to draw (`control::preview`).
    ("preview", crate::control::preview::scene),
];

/// The scene called `name`: `rycast preview` draws any of them.
pub fn scene(name: &str) -> Option<fn(&mut App)> {
    SCENES.iter().find(|(n, _)| *n == name).map(|(_, f)| *f)
}

pub fn scene_names() -> impl Iterator<Item = &'static str> {
    SCENES.iter().map(|(n, _)| *n)
}

fn draw(s: &App, cx: &mut Cx<App>) -> El {
    if let Some(card) = crate::shell::banner::headless(s, cx.system_dark()) {
        return card;
    }
    if crate::surfaces::settings::previewing(s) { crate::surfaces::settings::view::view(s, cx) } else { view::view(s, cx) }
}

/// When the process started, for the launch marks.
static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Notes the process's start: `lib::run`'s first step.
pub fn started() {
    STARTED.get_or_init(std::time::Instant::now);
}

/// After each drawn frame: the first one says when it came (`perf/rycast.bench.ts`'s `frame`
/// milestone, the end of a launch the way a person sees it, after anomalyco/opencode
/// packages/desktop's `frame.first.presented` launch mark).
fn drawn() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let ms = STARTED.get().map_or(0.0, |t| t.elapsed().as_secs_f64() * 1e3);
        eprintln!("rycast: first frame drawn {ms:.1} ms after start");
    });
}

pub fn run() {
    crate::shell::fonts::register();
    rune::run_windows(|_displays| {
        let spec = AppSpec::<App> {
            scenes: SCENES,
            setup: Some(crate::shell::core::setup),
            // Inbox messages, plugin timers and Promises, background tasks and hotkey
            // registration all run on the frame clock.
            poll: Some(crate::shell::core::poll),
            families: crate::theme::launch_fonts(),
            ..AppSpec::new("Rycast", (metrics::PANEL.0, metrics::PANEL_OPEN_H), || App::new(None), draw)
        };
        // A `--settle` snapshot (`rycast preview`) waits for a plugin view's `render` to answer.
        // A theme's effects draw through Rycast's compositor (`shell::fx`).
        let mut app = RuneApp::new(spec).windowless().settle_ready(rycast_control::proto::PREVIEW_SETTLE, crate::control::preview::ready).compositor(crate::shell::fx::Effects::default());
        // `HUD.Show`'s pill: hidden until a plugin shows one.
        let hud = app.overlay(crate::shell::hud::spec(), crate::shell::hud::HudView::default());
        // `Banner.Show`'s card: hidden until a plugin shows one.
        let banner = app.overlay(crate::shell::banner::spec(), crate::shell::banner::BannerView::default());
        // The dotted guides a drag of the launcher snaps to: hidden until a drag.
        let guides = app.overlay(crate::surfaces::window_position::spec(), Default::default());
        let me = app.handle();
        // The camera's view and a detail have no text field: their keys come from the window. So does ⇥ for Quick
        // AI, which focus traversal would otherwise take.
        let app = app
            .init(move || {
                let mut a = App::new(Some(me));
                crate::shell::hud::install(&mut a, hud.clone());
                crate::shell::banner::install(&mut a, banner.clone());
                crate::surfaces::window_position::install(&mut a, guides.clone());
                a
            }).on_frame_drawn(|rt| {
                drawn();
                crate::shell::diag::drawn(rt);
            }).on_key_capture(|s, ev, tx| {
                crate::launcher::quick::key(s, tx);
                crate::launcher::arguments::tab(s, ev, tx) || crate::surfaces::quick_ai::keys::tab(s, ev, tx) || crate::surfaces::camera::keys(s, ev, tx) || crate::launcher::view::window_keys(s, ev, tx)
            })
            // ⌘ held alone shows ⌘1 to ⌘9 on the rows.
            .on_modifiers(crate::launcher::quick::mods)
            .on_focus(|s, focused, tx| {
            // macOS's camera prompt takes focus while the camera starts, and a form's open panel
            // while it shows: the panel waits for them.
            if !focused && matches!(s.launcher.phase, Phase::Open { .. } | Phase::Actions { .. } | Phase::Dropdown { .. } | Phase::Arguments { .. }) && !crate::surfaces::camera::starting(s) && !crate::launcher::form::picking(s) {
                view::dispatch(s, Event::Dismiss, tx);
            }
        });
        let options = if cfg!(target_os = "macos") {
            WindowOptions::launcher_panel()
        } else {
            WindowOptions::default().visible(false).borderless(true).transparent(true).resizable(false)
        };
        vec![WindowSpec::from_app("launcher", app).options(options)]
    });
}

/// Places the panel where it opens on the primary display (`surfaces::window_position`) and shows it.
pub fn show(s: &App) {
    if let Some(me) = &s.me {
        crate::surfaces::window_position::place_for_show(s);
        me.show();
        me.focus();
    }
}
