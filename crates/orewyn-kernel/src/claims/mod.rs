//! The hooks of vanilla blocks that plugins claim
//! ([ADR-0561](../../../../docs/adr/ADR-0561-plugins-give-blocks-their-behaviour.md)): which
//! plugin holds each block state, and the calls that give it its ticks.

mod actions;
mod calls;
mod container;
mod entity_tick;
mod level;
mod run;
mod station;
mod table;

pub use calls::ClaimedBlocks;
pub use level::Level;
pub use station::{
    Answer, Brewed, Charted, Gift, Nearby, Offered, Question, Reforged, Reground, Smelted,
};
pub(crate) use table::{Claimed, Claims};
