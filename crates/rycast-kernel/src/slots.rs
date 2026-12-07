//! [`StateSlots`]: typed per-window feature state, so features never add fields to the app.
//!
//! ```ignore
//! static CLIPBOARD: Slot<ClipboardState> = Slot::new();
//! builder.register_slot(&CLIPBOARD);           // in Feature::register
//! let state = app.kernel.slots.get(&CLIPBOARD); // anywhere after
//! ```

use std::any::Any;
use std::marker::PhantomData;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_INDEX: AtomicUsize = AtomicUsize::new(0);

/// A static, typed handle to one piece of feature state. Its dense index is assigned the first
/// time it is registered and is the same in every window.
pub struct Slot<T> {
    index: OnceLock<usize>,
    _type: PhantomData<fn() -> T>,
}

impl<T> Slot<T> {
    pub const fn new() -> Self {
        Self { index: OnceLock::new(), _type: PhantomData }
    }

    fn index(&self) -> usize {
        *self.index.get_or_init(|| NEXT_INDEX.fetch_add(1, Ordering::Relaxed))
    }
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Every registered slot's value for one window.
#[derive(Default)]
pub struct StateSlots {
    values: Vec<Option<Box<dyn Any>>>,
}

impl StateSlots {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn insert<T: 'static>(&mut self, slot: &'static Slot<T>, value: T) {
        let i = slot.index();
        if self.values.len() <= i {
            self.values.resize_with(i + 1, || None);
        }
        self.values[i] = Some(Box::new(value));
    }

    /// The slot's value. Panics if the slot was never registered: a wiring bug.
    pub fn get<T: 'static>(&self, slot: &'static Slot<T>) -> &T {
        self.values
            .get(slot.index())
            .and_then(|v| v.as_ref())
            .and_then(|v| v.downcast_ref())
            .unwrap_or_else(|| panic!("rycast-kernel: slot for {} not registered", std::any::type_name::<T>()))
    }

    /// The slot's value, mutably. Panics if the slot was never registered.
    pub fn get_mut<T: 'static>(&mut self, slot: &'static Slot<T>) -> &mut T {
        self.values
            .get_mut(slot.index())
            .and_then(|v| v.as_mut())
            .and_then(|v| v.downcast_mut())
            .unwrap_or_else(|| panic!("rycast-kernel: slot for {} not registered", std::any::type_name::<T>()))
    }
}
