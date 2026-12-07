//! The launcher window: a borderless panel, hidden until the global shortcut summons it.

use rune::{
    Align, App as RuneApp, AppSpec, DisplayTarget, OverlayPlacement, ScreenEdge, WindowOptions, WindowSpec,
};
use rycast_ui::metrics;

use crate::App;
use crate::launcher::{Event, Phase, view};

/// The default summon chord. Raycast's default too; `cmd+space` belongs to Spotlight.
const SUMMON: &str = "alt+space";

pub fn run() {
    rune::run_windows(|_displays| {
        let spec = AppSpec::<App> {
            // `--snap out.png --scene open` renders the open panel headless (debug builds).
            scenes: &[
                ("open", |s| s.launcher.phase = Phase::Open { picked: 0 }),
                // The open panel after typing "hel": the hello plugin's command ranks first.
                ("search", |s| {
                    s.launcher.phase = Phase::Open { picked: 0 };
                    s.launcher.query.insert("hel");
                }),
                // The open panel with the second result picked (one Down arrow).
                ("pick", |s| s.launcher.phase = Phase::Open { picked: 1 }),
            ],
            // Plugins' timers and Promises run on the frame clock.
            setup: Some(|s, waker| s.plugins.set_waker(waker)),
            poll: Some(|s, now, tx| s.plugins.poll(now, tx)),
            ..AppSpec::new("Rycast", (metrics::PANEL.0, metrics::PANEL_OPEN_H), || App::new(None), view::view)
        };
        let app = RuneApp::new(spec).windowless();
        let me = app.handle();
        let app = app
            .init(move || App::new(Some(me)))
            .global_shortcut(SUMMON, |s, tx| view::dispatch(s, Event::Summon, tx))
            .on_focus(|s, focused, tx| {
                if !focused && matches!(s.launcher.phase, Phase::Open { .. }) {
                    view::dispatch(s, Event::Dismiss, tx);
                }
            });
        let options = if cfg!(target_os = "macos") {
            WindowOptions::launcher_panel()
        } else {
            WindowOptions { visible: false, borderless: true, transparent: true, resizable: false, ..Default::default() }.into()
        };
        vec![WindowSpec::from_app("launcher", app).configured_options(options)]
    });
}

/// Places the panel near the top of the primary display and shows it.
pub fn show(s: &App) {
    if let Some(me) = &s.me {
        me.place(DisplayTarget::Primary, OverlayPlacement::Edge { edge: ScreenEdge::Top, margin: 180.0, align: Align::Center, inset: 0.0 });
        me.show();
        me.focus();
    }
}
