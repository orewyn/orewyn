//! The kernel's side of the event pipeline: calls into plugins and the
//! effects on live state. The state machine and the merge rules are in
//! [`crate::kernel::events`]; this module is the [`Driver`] that connects them to
//! the store, the slots and the edge.

mod apply;
mod call;
pub(crate) mod components;
mod decide;
mod defaults;
mod done;
pub(crate) mod jobs;
mod react;
mod refused;
mod unchecked;

use orewyn_contracts::EventDef;

use crate::kernel::events::Catalog;
use crate::kernel::events::chain::{Applied, Decide, Driver, Raise};
use crate::kernel::events::resolve::{Defaults, Resolution};
use crate::kernel::events::state::{Core, Work};
use crate::kernel::tick::State;

/// The driver of one tick: the kernel state, borrowed.
pub(crate) struct Kernel<'a> {
    pub st: &'a mut State,
    pub catalog: std::sync::Arc<Catalog>,
}

impl Driver for Kernel<'_> {
    fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    fn defaults(&mut self, core: &Core) -> Defaults {
        self.st.event_defaults(core)
    }

    fn decide(&mut self, number: usize, def: &EventDef, items: &[&Core]) -> Decide {
        self.st.decide(number, def, items)
    }

    fn apply(&mut self, def: &EventDef, core: &Core, res: &Resolution) -> Applied {
        self.st.apply_event(def, core, res)
    }

    fn react(
        &mut self,
        number: usize,
        def: &EventDef,
        items: &[(&Core, &Resolution)],
    ) -> Vec<Raise> {
        self.st.react(number, def, items)
    }

    fn done(&mut self, core: Core, work: &Work) {
        self.st.finish(core, work);
    }
}
