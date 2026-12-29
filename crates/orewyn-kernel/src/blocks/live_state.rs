//! What a world keeps for the blocks that change it themselves.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::behaviour::{Pos, TorchToggles};

use super::held_back::HeldBack;
use super::pistons::PistonState;
use super::toucher::Toucher;
use crate::kernel::inventory::transfer::{Hoppers, Playing};
use crate::model::item::ItemData;

/// What a world keeps for its live blocks.
#[derive(Debug, Default)]
pub(crate) struct LiveState {
    /// Torch burnout, which vanilla counts for each world.
    pub(super) toggles: TorchToggles,
    /// The block ticks that are due in this tick and have not run yet.
    pub(crate) due: BTreeSet<Pos>,
    /// The entities in each block that entities matter to, as the last tick left them.
    pub(crate) touching: BTreeMap<Pos, Vec<Toucher>>,
    /// The blocks that sitting cats reached into at the last tick, which hold chests shut.
    pub(crate) cat_seats: BTreeSet<Pos>,
    /// The number of players who have each open container open, for trapped chests.
    pub(crate) openers: BTreeMap<Pos, u32>,
    /// The items and the format of block entities, for the signals of containers.
    pub(crate) items: Option<Arc<ItemData>>,
    pub(crate) hoppers: Hoppers,
    /// The jukeboxes that play.
    pub(crate) jukeboxes: BTreeMap<Pos, Playing>,
    /// The daylight detectors, which read the sky every 20 ticks.
    pub(crate) detectors: BTreeSet<Pos>,
    /// The places of the beehives and bee nests.
    pub(crate) hives: BTreeSet<Pos>,
    /// The places of the monster spawners, with the ticks that each has left once one has
    /// counted.
    pub(crate) spawners: BTreeMap<Pos, Option<crate::kernel::spawners::Counted>>,
    /// The end gateways, with their age and their cooldown.
    pub(crate) gateways: BTreeMap<Pos, crate::kernel::portals::Gate>,
    /// The end gateways that were placed since the last tick, which are taken up then.
    pub(crate) placed_gateways: Vec<Pos>,
    /// The beacons and conduits, with what they were at their last look.
    pub(crate) sources: BTreeMap<Pos, crate::kernel::beacons::Lit>,
    /// The dispensers, droppers and crafters whose tick ran.
    pub(crate) dispensing: Vec<Pos>,
    /// The structure blocks that heard of a neighbour, with whether a signal reaches them.
    pub(crate) signalled: Vec<(Pos, bool)>,
    /// The crafters that show their craft, with the ticks that they still do.
    pub(crate) crafting: BTreeMap<Pos, u8>,
    /// The time of day, as last set, for the blocks that follow it.
    pub(crate) day_time: u64,
    /// The game test that waits to start or runs.
    pub(crate) test_run: Option<crate::kernel::testing::TestRun>,
    /// Whether the environment of a test adds the `day` timeline.
    pub(crate) day_timeline: bool,
    /// The test blocks that power or are powered. `ponytail:` not saved with the block, so
    /// a restart forgets them. Upgrade path: the `powered` of the block entity.
    pub(crate) test_blocks: BTreeMap<Pos, crate::kernel::testing::TestSignal>,
    /// Block events and moving blocks.
    pub(crate) pistons: PistonState,
    pub(crate) held: HeldBack,
}
