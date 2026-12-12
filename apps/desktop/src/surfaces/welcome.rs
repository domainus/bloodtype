//! Desktop adapter for `rycast-feature-welcome`: its kernel slot, the host impl (what the app
//! shows learned) and the saved tour.

use rycast_feature_welcome::{Lesson, Tour, WelcomeEvent, WelcomeHost, WelcomeState};
use rycast_kernel::{Feature, KernelBuilder, Slot};
use rycast_store::Doc;

use crate::App;
use crate::shell::core::core;

static WELCOME: Slot<WelcomeState> = Slot::new();

const TOUR: Doc<Tour> = Doc::new("welcome");

pub struct WelcomeFeature;

impl Feature<App> for WelcomeFeature {
    fn id(&self) -> &'static str {
        "welcome"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&WELCOME);
    }
}

impl WelcomeHost for App {
    fn welcome(&self) -> &WelcomeState {
        self.kernel.slots.get(&WELCOME)
    }

    fn welcome_mut(&mut self) -> &mut WelcomeState {
        self.kernel.slots.get_mut(&WELCOME)
    }

    fn shows_learned(&self, lesson: Lesson) -> bool {
        match lesson {
            Lesson::Actions => false,
            Lesson::Alias => core(self).catalog.aliases().iter().next().is_some(),
            // Any binding the user made beyond the summon hotkey.
            Lesson::Hotkey => self.kernel.hotkeys.overrides().iter().any(|(action, chord)| action != crate::shell::actions::SUMMON && chord.is_some()),
            Lesson::QuickAi => {
                use rycast_feature_quick_ai::QuickAiHost;
                !self.quick_ai().chats.is_empty()
            }
        }
    }

    fn save_tour(&mut self, tour: Tour) {
        core(self).store.write(&TOUR, &tour);
    }
}

/// Reads the saved tour (at startup).
pub fn load(s: &mut App) {
    let tour = core(s).store.read(&TOUR);
    s.welcome_mut().tour = tour;
}

/// The launcher was summoned: the card goes once every lesson is learned.
pub fn summoned(s: &mut App) {
    let all = rycast_feature_welcome::all_learned(s);
    rycast_feature_welcome::send(s, WelcomeEvent::Summoned { all });
}

/// The action panel opened.
pub fn opened_actions(s: &mut App) {
    rycast_feature_welcome::send(s, WelcomeEvent::OpenedActions);
}

/// `rycast welcome reset`: the card again, from its first lesson.
pub fn reset(s: &mut App) {
    rycast_feature_welcome::send(s, WelcomeEvent::Restart);
}
