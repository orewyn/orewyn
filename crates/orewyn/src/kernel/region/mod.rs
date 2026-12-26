//! Which parts of the worlds are active: the footprints of players and tickets, and the
//! circuits that reach into them
//! ([ADR i1583](../../../docs/adr/i1583-the-kernel-keeps-active-sections-not-regions.md)).

mod activity;
mod footprint;
mod position;

pub(crate) use activity::Activity;
pub(crate) use footprint::corners;
pub use footprint::footprint;
pub(crate) use position::Position;
