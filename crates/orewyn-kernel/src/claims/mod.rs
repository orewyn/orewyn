//! The hooks of vanilla blocks that plugins claim
//! ([ADR-0561](../../../../docs/adr/ADR-0561-plugins-give-blocks-their-behaviour.md)): which
//! plugin holds each block state, and the calls that give it its ticks.

mod actions;
mod asks;
mod build;
mod calls;
mod change;
mod choice;
mod composter;
mod container;
mod dispense;
mod douse;
mod entity_tick;
mod hold;
mod lend;
mod lent;
mod level;
mod lightning;
mod meal;
mod minecarts;
mod moves;
mod ordered;
mod run;
mod spawns;
mod station;
mod steps;
mod strike;
mod table;
mod take_back;
mod updates;
mod uses;
mod visit;
mod weather;

pub use asks::Answered;
pub use build::KeepOut;
pub use calls::ClaimedBlocks;
pub use choice::ContainerChoice;
pub use douse::Doused;
pub use hold::HeldCall;
pub(crate) use hold::{BlockHolding, HeldNote};
pub use lent::Lent;
pub use level::Level;
pub(crate) use minecarts::sound as sound_moves;
pub use minecarts::{CartState, ClaimedCart};
pub use moves::Travelling;
pub use ordered::Reaction;
pub use spawns::NaturalSpawn;
pub use station::{
    Answer, Brewed, Charted, CraftAnswer, Gift, Nearby, Offered, Question, Reforged, Reground,
    Smelted,
};
pub use steps::Footstep;
pub use strike::{Strike, StrikeOutcome};
pub(crate) use table::{Claimed, Claims, Start};
pub use updates::side_of;
pub use uses::ClickAt;
pub use weather::WeatherColumn;
