//! `orewyn:block-behaviour/api`: how blocks are placed, react to their neighbours and break.
//!
//! The contract is shared and routed by block. The kernel owns the changes. A provider reads the
//! world through [`BlockView`] and returns states. The first-party one is
//! `orewyn::vanilla::blocks`.

mod building;
mod effects;
mod fall;
mod growing;
mod level;
mod lightning;
mod placement;
mod provider;
mod shot;
mod side;
mod snapshot;
mod traits;
mod turn;
mod use_item;
mod view;
mod weather;

pub use building::Builds;
pub use effects::{
    BONE_MEAL, BREAK, END_PORTAL, Effect, FIZZ, JUKEBOX_PLAY, JUKEBOX_STOP, Lid, Signals, Sound,
    Vary,
};
pub use fall::{Fall, Landing};
pub use growing::Growing;
pub use level::{
    BlockLevel, Click, DETECTOR, Flags, LiveBlocks, Moving, Pistons, Pressing, PushReaction,
    Pushing, TorchToggles, TouchBox,
};
pub use lightning::Lightning;
pub use placement::{Placed, Placement};
pub use provider::BlockBehaviour;
pub use shot::{HitBy, TakesHits};
pub use side::Side;
pub use snapshot::Snapshot;
pub use traits::Traits;
pub use turn::{Built, DataPacks, JigsawStart, Stamps, StructureMirror, StructureRotation};
pub use use_item::{BlockUse, DispenseAnswer, Dispensed, Held, ItemEdit, ItemFacts, ItemUse, Used};
pub use view::BlockView;
pub use weather::{Falls, Weathers};

/// A block position `[x, y, z]`.
pub type Pos = [i32; 3];
