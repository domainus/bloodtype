//! Desktop adapter for `rycast-feature-calculator`: its kernel slot and host impl, and the
//! answer row worked out again when the plugins' sets change.

use rycast_feature_calculator::{CalcState, CalculatorHost};
use rycast_kernel::{Feature, KernelBuilder, Slot};
use rycast_plugin_runtime::Snapshot;

use crate::App;

pub static CALC: Slot<CalcState> = Slot::new();

/// Why each of `plugin`'s calculator sets was rejected, as `set: reason`.
pub fn rejected(s: &App, plugin: &str) -> Vec<String> {
    rycast_feature_calculator::rejected(s, plugin)
}

pub struct CalcFeature;

impl Feature<App> for CalcFeature {
    fn id(&self) -> &'static str {
        "calc"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&CALC);
    }
}

impl CalculatorHost for App {
    fn calculator(&self) -> &CalcState {
        self.kernel.slots.get(&CALC)
    }

    fn calculator_mut(&mut self) -> &mut CalcState {
        self.kernel.slots.get_mut(&CALC)
    }
}

/// The plugins changed: rebuilds the grammar from their sets, and the answer row for root
/// search's query with it.
pub fn sync(s: &mut App, snaps: &[Snapshot]) {
    if rycast_feature_calculator::sync(s, snaps) && s.launcher.stack.is_empty() {
        let query = s.launcher.query.text.clone();
        rycast_feature_calculator::typed(s, &query);
    }
}
