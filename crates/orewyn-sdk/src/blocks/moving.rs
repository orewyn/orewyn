//! Blocks that a claim moves over several ticks, as a piston does.

use alloc::vec::Vec;

use orewyn_shared::world::packed;

use super::BlockState;
use super::level::{Level, words_of};
use crate::BlockPos;
use crate::error::Error;
use crate::world::host::blocks::level as host;

/// A side of a block, as vanilla numbers them.
// closed: a block has six sides
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Down.
    Down,
    /// Up.
    Up,
    /// North.
    North,
    /// South.
    South,
    /// West.
    West,
    /// East.
    East,
}

impl Side {
    const ALL: [Self; 6] = [
        Self::Down,
        Self::Up,
        Self::North,
        Self::South,
        Self::West,
        Self::East,
    ];
}

/// A block on its way: what a `minecraft:moving_piston` holds. Clients draw it sliding.
#[derive(Debug, Clone, PartialEq)]
pub struct Moving {
    /// The block state that moves.
    pub state: BlockState,
    /// The side towards which the piston faces.
    pub facing: Side,
    /// Whether the piston extends.
    pub extending: bool,
    /// Whether this is the head or the base of the piston itself.
    pub source: bool,
    /// How far it has come, 0 to 1. A client draws from this.
    pub progress: f32,
    /// How far it had come a tick before, which saved worlds hold.
    pub previous: f32,
    /// The game time of its last move.
    pub ticked: u64,
    /// The NBT of a block entity that travels with the block, such as that of a chest. Read it
    /// with [`Level::block_entity`] before the block leaves, and write it back with
    /// [`Level::set_block_entity`] when the block arrives.
    pub block_entity: Option<Vec<u8>>,
}

impl Moving {
    /// A block that starts to move.
    #[must_use]
    pub const fn new(state: BlockState, facing: Side, extending: bool) -> Self {
        Self {
            state,
            facing,
            extending,
            source: false,
            progress: 0.0,
            previous: 0.0,
            ticked: 0,
            block_entity: None,
        }
    }

    fn to_wit(&self) -> host::Moving {
        host::Moving {
            state: self.state.0,
            facing: self.facing as u8,
            extending: self.extending,
            source: self.source,
            progress: self.progress,
            previous: self.previous,
            ticked: self.ticked,
            block_entity: self.block_entity.clone(),
        }
    }

    fn from_wit(wit: host::Moving) -> Self {
        let facing = Side::ALL.get(usize::from(wit.facing)).copied();
        Self {
            state: BlockState(wit.state),
            facing: facing.unwrap_or(Side::Down),
            extending: wit.extending,
            source: wit.source,
            progress: wit.progress,
            previous: wit.previous,
            ticked: wit.ticked,
            block_entity: wit.block_entity,
        }
    }
}

pub(super) fn word(at: BlockPos) -> u64 {
    packed::block(words_of(at))
}

impl Level<'_> {
    /// The NBT of the block entity at `at`, as it is now.
    ///
    /// # Errors
    ///
    /// Where no chunk is loaded.
    pub fn block_entity(&mut self, at: BlockPos) -> Result<Option<Vec<u8>>, Error> {
        Ok(host::block_entity(self.world.to_wit(), word(at))?)
    }

    /// Sets the block entity of the block at `at` now.
    ///
    /// # Errors
    ///
    /// Air, bytes that are no block entity, or more than 4 MiB in one call.
    pub fn set_block_entity(&mut self, at: BlockPos, nbt: &[u8]) -> Result<(), Error> {
        host::set_block_entity(self.world.to_wit(), word(at), nbt)?;
        Ok(())
    }

    /// The moving block at `at`.
    ///
    /// # Errors
    ///
    /// Another world than the call's.
    pub fn moving(&mut self, at: BlockPos) -> Result<Option<Moving>, Error> {
        let found = host::get_moving(self.world.to_wit(), word(at))?;
        Ok(found.map(Moving::from_wit))
    }

    /// Sets what moves at `at`, which holds a `minecraft:moving_piston` block that the plugin
    /// set. `#[orewyn::moving_tick]` of the plugin runs in each tick while it claims
    /// `moving-tick` of that block.
    ///
    /// # Errors
    ///
    /// Another block at `at`, or a block entity that is none.
    pub fn set_moving(&mut self, at: BlockPos, moving: &Moving) -> Result<(), Error> {
        host::set_moving(self.world.to_wit(), word(at), &moving.to_wit())?;
        Ok(())
    }

    /// Removes the block entity of the moving block at `at`.
    ///
    /// # Errors
    ///
    /// Another world than the call's.
    pub fn remove_moving(&mut self, at: BlockPos) -> Result<(), Error> {
        host::remove_moving(self.world.to_wit(), word(at))?;
        Ok(())
    }

    /// Pushes what the moving block meets on its way from its progress to `progress`, at the
    /// end of the tick. Mobs, loose items and experience orbs move here. Clients move their players.
    ///
    /// # Errors
    ///
    /// A state that does not exist, or more than 32,768 writes in one call.
    pub fn push_entities(
        &mut self,
        at: BlockPos,
        moving: &Moving,
        progress: f32,
    ) -> Result<(), Error> {
        host::push_entities(self.world.to_wit(), word(at), &moving.to_wit(), progress)?;
        Ok(())
    }
}
