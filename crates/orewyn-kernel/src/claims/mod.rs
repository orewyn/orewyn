//! The hooks of vanilla blocks that plugins claim
//! ([ADR-0561](../../../../docs/adr/ADR-0561-plugins-give-blocks-their-behaviour.md)): which
//! plugin holds each block state, and the calls that give it its ticks.

mod actions;
mod calls;
mod level;
mod run;
mod station;
mod steps;
mod table;

pub use calls::ClaimedBlocks;
pub use level::Level;
pub use station::{
    Answer, Brewed, Charted, Gift, Nearby, Offered, Question, Reforged, Reground, Smelted,
};
pub use steps::Footstep;
pub(crate) use table::{Claimed, Claims};
