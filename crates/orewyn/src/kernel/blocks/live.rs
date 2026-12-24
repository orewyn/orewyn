//! The running world as the [`BlockLevel`] of the blocks that change it themselves, such as
//! redstone ([ADR i0234](../../../../docs/adr/i0234-redstone-runs-inside-the-kernel-writer.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::behaviour::{
    BlockLevel, BlockView, Effect, Flags, LiveBlocks, Moving, Pos, Pressing, Side, TorchToggles,
    TouchBox,
};
use orewyn_shared::world::game_rules::GameRules;
use orewyn_shared::world::ticks::TickPriority;

use super::effects::Cue;
use super::neighbors::{Update, neighbours};
use super::pistons::PistonState;
use super::pistons::Push;
use super::toucher::Toucher;
use super::write::Editor;
use crate::kernel::inventory::transfer::Hoppers;
use crate::model::item::{ContainerData, ItemData};
use orewyn_shared::world::{BlockEntity, BlockPos};

/// What a world keeps for its live blocks.
#[derive(Debug, Default)]
pub(crate) struct LiveState {
    /// Torch burnout, which vanilla counts for each world.
    toggles: TorchToggles,
    /// The block ticks that are due in this tick and have not run yet.
    pub(crate) due: BTreeSet<Pos>,
    /// The entities in each block that entities matter to, as the last tick left them.
    pub(crate) touching: BTreeMap<Pos, Vec<Toucher>>,
    /// The number of players who have each open container open, for trapped chests.
    pub(crate) openers: BTreeMap<Pos, u32>,
    /// The items and the format of block entities, for the signals of containers.
    pub(crate) items: Option<Arc<ItemData>>,
    pub(crate) hoppers: Hoppers,
    /// The beacons and conduits, with what they were at their last look.
    pub(crate) sources: BTreeMap<Pos, crate::kernel::beacons::Lit>,
    /// The dispensers, droppers and crafters whose tick ran.
    pub(crate) dispensing: Vec<Pos>,
    /// The crafters that show their craft, with the ticks that they still do.
    pub(crate) crafting: BTreeMap<Pos, u8>,
    /// Block events and moving blocks.
    pub(crate) pistons: PistonState,
}

impl LiveState {
    /// Takes up what lives at `at`, where a block named `name` replaced another one. Returns
    /// the block entity that it has from the start, as vanilla's hoppers, beacons and
    /// conduits do: a loaded chunk finds them by it.
    pub(crate) fn takes_up(&mut self, at: BlockPos, name: Option<&str>) -> Option<BlockEntity> {
        let pos = [at.x, at.y, at.z];
        let hopper = name == Some("minecraft:hopper");
        if hopper {
            self.hoppers.add(pos);
        } else {
            self.hoppers.remove(pos);
        }
        let source = name.and_then(crate::kernel::beacons::entity_of);
        if source.is_some() {
            self.sources.entry(pos).or_default();
        }
        let entity = source.or_else(|| hopper.then_some("minecraft:hopper"))?;
        let format = self.items.as_ref().and_then(|d| d.format.clone())?;
        let nbt = format.write(&[], entity, &ContainerData::default());
        Some(BlockEntity { pos: at, nbt })
    }
}

impl Editor<'_> {
    /// Runs a hook of the live block of `state`, if it has any.
    pub(crate) fn live(&mut self, state: u32, hook: impl FnOnce(&dyn LiveBlocks, &mut Self)) {
        self.live_any(state, |live, level| {
            if live.acts(state) {
                hook(live, level);
            }
        });
    }

    /// Runs a hook of the live blocks of the provider of `state`, whether or not it acts.
    pub(crate) fn live_any(&mut self, state: u32, hook: impl FnOnce(&dyn LiveBlocks, &mut Self)) {
        let provider = self.chunks.behaviour(state).cloned();
        if let Some(live) = provider.as_deref().and_then(|p| p.live()) {
            hook(live, self);
        }
    }
}

impl BlockView for Editor<'_> {
    fn state(&self, pos: Pos) -> Option<u32> {
        self.chunks.state(pos)
    }

    fn light(&self, pos: Pos) -> Option<(u8, u8)> {
        self.chunks.light(pos)
    }

    fn sky_darken(&self) -> u8 {
        self.chunks.sky_darken()
    }

    fn dimension_type(&self) -> &str {
        self.chunks.dimension_type()
    }

    fn biome(&self, pos: Pos) -> Option<u32> {
        self.chunks.biome(pos)
    }

    fn game_rules(&self) -> GameRules {
        self.chunks.game_rules()
    }
}

impl BlockLevel for Editor<'_> {
    fn set(&mut self, pos: Pos, state: u32, flags: Flags) {
        self.hear(pos, state, self.actor);
        self.change(pos, state, flags);
    }

    fn prime_tnt(&mut self, pos: Pos) -> bool {
        self.prime(pos)
    }

    fn destroy(&mut self, pos: Pos) {
        let Some(state) = self.chunks.state(pos) else {
            return;
        };
        self.broke(pos, state);
        self.changed.broken.push((pos, state));
        let air = self.left_behind(state, self.chunks.air());
        self.change(pos, air, Flags::ALL);
    }

    fn update_neighbours(&mut self, pos: Pos, block: u32, except: Option<Side>) {
        let skip = except.map(|side| side.from(pos));
        self.queue_all(
            neighbours(pos, block)
                .filter(|u| !matches!(u, Update::Neighbour { pos, .. } if Some(*pos) == skip)),
        );
    }

    fn notify(&mut self, pos: Pos, block: u32) {
        // The source position is only read by blocks that are not live, and none asks.
        self.queue_all([Update::Neighbour {
            pos,
            source: pos,
            block,
        }]);
    }

    fn shape_update(&mut self, pos: Pos, side: Side) {
        self.queue_all([Update::Shape { pos, side }]);
    }

    fn schedule_tick(&mut self, pos: Pos, block: u32, delay: u32, priority: TickPriority) {
        if let Some(name) = self.chunks.block_name_at_index(block) {
            self.chunks.schedule_tick_of(pos, name, delay, priority);
        }
    }

    fn will_tick(&self, pos: Pos) -> bool {
        self.chunks.live.due.contains(&pos)
    }

    fn has_tick(&self, pos: Pos, block: u32) -> bool {
        let name = self.chunks.block_name_at_index(block);
        name.is_some_and(|name| self.chunks.has_tick_of(pos, &name))
    }

    fn game_time(&self) -> u64 {
        self.chunks.now().cast_unsigned()
    }

    fn torch_toggles(&mut self) -> &mut TorchToggles {
        &mut self.chunks.live.toggles
    }

    fn container_signal(&self, pos: Pos) -> Option<u8> {
        self.chunks.container_signal(pos)
    }

    fn entities_on(&self, pos: Pos, area: TouchBox, kind: Pressing) -> u32 {
        let there = self.chunks.live.touching.get(&pos).into_iter().flatten();
        let count = match kind {
            Pressing::Arrows => there.filter(|t| t.arrow && t.reaches(pos, area)).count(),
            Pressing::All => there.filter(|t| t.reaches(pos, area)).count(),
            Pressing::Living => there.filter(|t| t.living && t.reaches(pos, area)).count(),
            Pressing::Minecarts => there.filter(|t| t.minecart && t.reaches(pos, area)).count(),
        };
        u32::try_from(count).unwrap_or(u32::MAX)
    }

    fn openers(&self, pos: Pos) -> u32 {
        self.chunks.live.openers.get(&pos).copied().unwrap_or(0)
    }

    fn comparator_output(&self, pos: Pos) -> u8 {
        self.chunks.comparator_output(pos)
    }

    fn set_comparator_output(&mut self, pos: Pos, output: u8) {
        self.chunks.set_comparator_output(pos, output);
    }

    fn shaped(&mut self, pos: Pos, state: u32) -> u32 {
        self.shaped_or_air(pos, state)
    }

    fn dried(&self, state: u32) -> u32 {
        self.chunks
            .registry()
            .map_or(state, |registry| registry.dried(state))
    }

    fn height(&self) -> (i32, i32) {
        self.chunks.layers()
    }

    fn dispense(&mut self, pos: Pos) {
        self.chunks.live.dispensing.push(pos);
    }

    fn block_event(&mut self, pos: Pos, block: u32, id: u8, param: u8) {
        self.chunks.live.pistons.queue((pos, block, id, param));
    }

    fn in_tick(&self) -> bool {
        self.chunks.live.pistons.in_tick
    }

    fn moving(&self, pos: Pos) -> Option<Moving> {
        self.chunks.moving(pos)
    }

    fn set_moving(&mut self, pos: Pos, moving: Moving) {
        self.chunks.set_moving(pos, moving);
    }

    fn remove_moving(&mut self, pos: Pos) {
        self.chunks.remove_moving(pos);
    }

    fn push_entities(&mut self, pos: Pos, moving: &Moving, progress: f32) {
        self.changed.pushes.push(Push {
            pos,
            moving: *moving,
            progress,
        });
    }

    fn drop_resources(&mut self, pos: Pos, state: u32) {
        self.changed.broken.push((pos, state));
    }

    fn play(&mut self, pos: Pos, effect: Effect) {
        self.changed.cues.push(Cue::new(pos, effect));
    }
}
