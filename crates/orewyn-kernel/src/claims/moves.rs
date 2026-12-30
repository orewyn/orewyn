//! What a claim does to move blocks over ticks, as a piston does
//! ([ADR-0785](../../../../docs/adr/ADR-0785-plugins-move-blocks-over-ticks.md)).

use orewyn_shared::nbt;
use orewyn_shared::world::behaviour::{Moving, Pos};
use orewyn_shared::world::packed;

use super::level::Level;
use crate::kernel::blocks::pistons::Push;
use orewyn_contracts::BlockHook;
use orewyn_contracts::contracts::Handle;

/// The largest block entity that a plugin writes, and the most bytes of them in one call.
const MAX_ENTITY: usize = 1 << 20;
const MAX_ENTITIES: usize = 4 << 20;

/// The block of the entity that holds a moving block.
const MOVING: &str = "minecraft:moving_piston";

/// A moving block, and the block entity that travels with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Travelling {
    /// The block on its way.
    pub moving: Moving,
    /// The NBT of the block entity that goes with it.
    pub block_entity: Option<Vec<u8>>,
}

impl Level {
    /// The loaded state at `at`, and the call's world.
    fn at(&self, world: Handle, at: u64) -> Result<(Pos, u32), String> {
        self.check(world)?;
        Ok((packed::block_at(at).into(), self.state_at(at)?))
    }

    /// The block entity at `at`.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or a block that is not loaded.
    pub fn block_entity(&mut self, world: Handle, at: u64) -> Result<Option<Vec<u8>>, String> {
        let (pos, _) = self.at(world, at)?;
        Ok(self.chunks.block_entity(pos).map(<[u8]>::to_vec))
    }

    /// Sets the block entity at `at`.
    ///
    /// # Errors
    ///
    /// Another world than the call's, air, bytes that are no block entity, or too many bytes.
    pub fn set_block_entity(&mut self, world: Handle, at: u64, nbt: &[u8]) -> Result<(), String> {
        let (pos, state) = self.at(world, at)?;
        if state == self.chunks.air() {
            return Err("air has no block entity".to_owned());
        }
        self.count()?;
        let nbt = self.checked_entity(nbt)?;
        self.chunks.set_block_entity(pos, nbt);
        self.written.insert(pos);
        Ok(())
    }

    /// A moving block from a plugin. A progress outside 0 to 1 would move entities far.
    fn checked(&self, moving: &Moving, to: f32) -> Result<(), String> {
        self.known(moving.state)?;
        let way = 0.0..=1.0;
        if [moving.progress, moving.previous, to]
            .iter()
            .any(|p| !way.contains(p))
        {
            return Err("a progress is from 0 to 1".to_owned());
        }
        Ok(())
    }

    /// A block entity from a plugin, within the limits of the call.
    fn checked_entity(&mut self, nbt: &[u8]) -> Result<Vec<u8>, String> {
        let free = self.freed_bytes.min(nbt.len());
        self.freed_bytes -= free;
        self.written_bytes = self.written_bytes.saturating_add(nbt.len() - free);
        if nbt.len() > MAX_ENTITY || self.written_bytes > MAX_ENTITIES {
            return Err("the block entities are too large".to_owned());
        }
        let format = self
            .chunks
            .live
            .items
            .as_ref()
            .and_then(|i| i.format.clone());
        format
            .ok_or("this instance keeps no block entities")?
            .check(nbt)
    }

    /// Whether the piston at `at` may move as far as `to` for its block event `id`. While a
    /// plugin watches `orewyn:block/piston`, a first ask raises it and says no; a move that
    /// nothing cancels raises the block event again, and the same ask then says yes.
    ///
    /// # Errors
    ///
    /// Another world than the call's, a block whose block event no plugin claims, or too many
    /// asks.
    pub fn can_move(
        &mut self,
        world: Handle,
        at: u64,
        (id, param): (u8, u8),
        to: u64,
    ) -> Result<bool, String> {
        let (pos, state) = self.at(world, at)?;
        let claimed = &self.chunks.ticks.claimed;
        if claimed.owner(state, BlockHook::BlockEvent).is_none() {
            return Err("the block has no claimed block event".to_owned());
        }
        self.count()?;
        let event = (pos, self.chunks.block_of(state), id, param);
        let to = packed::block_at(to).into();
        Ok(self.chunks.claimed_can_move(event, state, to))
    }

    /// The moving block at `at`.
    ///
    /// # Errors
    ///
    /// Another world than the call's.
    pub fn moving(&mut self, world: Handle, at: u64) -> Result<Option<Travelling>, String> {
        self.check(world)?;
        let pos = packed::block_at(at).into();
        Ok(self.chunks.moving(pos).map(|moving| Travelling {
            moving,
            block_entity: self.chunks.carried(pos).map(|c| nbt::write_unnamed(&c)),
        }))
    }

    /// Sets what moves at `at`, which holds a moving piston.
    ///
    /// # Errors
    ///
    /// Another world than the call's, a block that is no moving piston, a state that does not
    /// exist, a block entity that is none, or too many writes.
    pub fn set_moving(
        &mut self,
        world: Handle,
        at: u64,
        travelling: &Travelling,
    ) -> Result<(), String> {
        let (pos, state) = self.at(world, at)?;
        let registry = self.chunks.registry();
        if registry.and_then(|r| r.block_name(state)) != Some(MOVING) {
            return Err(format!("the block is no {MOVING}"));
        }
        self.checked(&travelling.moving, travelling.moving.progress)?;
        self.count()?;
        // What travels already is not written again.
        let held = self.chunks.carried(pos);
        let same = held.as_ref().map(nbt::write_unnamed) == travelling.block_entity;
        let carried = travelling
            .block_entity
            .as_deref()
            .filter(|_| !same)
            .map(|nbt| {
                let checked = self.checked_entity(nbt)?;
                let compound = nbt::read_unnamed(&checked).map_err(|e| e.to_string())?;
                Ok::<_, String>(compound)
            });
        let carried = if same { held } else { carried.transpose()? };
        self.chunks.set_moving_with(pos, travelling.moving, carried);
        Ok(())
    }

    /// Removes the block entity of the moving block at `at`.
    ///
    /// # Errors
    ///
    /// Another world than the call's.
    pub fn remove_moving(&mut self, world: Handle, at: u64) -> Result<(), String> {
        self.check(world)?;
        let pos = packed::block_at(at).into();
        let carried = self.chunks.carried(pos);
        let freed = carried.map_or(0, |c| nbt::write_unnamed(&c).len());
        self.freed_bytes = self.freed_bytes.saturating_add(freed);
        self.chunks.remove_moving(pos);
        Ok(())
    }

    /// Pushes what the block meets on its way to `progress`, at the end of the tick.
    ///
    /// # Errors
    ///
    /// Another world than the call's, a state that does not exist, or too many writes.
    pub fn push_entities(
        &mut self,
        world: Handle,
        at: u64,
        moving: Moving,
        progress: f32,
    ) -> Result<(), String> {
        self.check(world)?;
        self.checked(&moving, progress)?;
        self.count()?;
        let pos = packed::block_at(at).into();
        self.changed.pushes.push(Push {
            pos,
            moving,
            progress,
        });
        Ok(())
    }
}
