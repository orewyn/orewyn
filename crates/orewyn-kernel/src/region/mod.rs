//! Which parts of the worlds are active: the footprints of players and tickets, and the
//! circuits that reach into them
//! ([ADR-0572](../../../../docs/adr/ADR-0572-the-kernel-keeps-active-sections-not-regions.md)).

mod activity;
mod footprint;
mod position;

pub(crate) use activity::Activity;
pub(crate) use footprint::corners;
pub use footprint::footprint;
pub(crate) use position::Position;
