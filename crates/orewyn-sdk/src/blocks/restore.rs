//! Placing the entities of a [schematic](crate::schematic).

use alloc::collections::VecDeque;
use alloc::vec::Vec;

use orewyn_shared::schematic::Entity;

use super::build::Job;
use crate::BlockPos;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::entities::write;

/// The entities of one tick: half of what the host takes, so that the plugin's own fit.
const ENTITIES_A_TICK: usize = 2048;
/// The bytes of entities of one tick, half of what the host takes.
const BYTES_A_TICK: usize = 2 << 20;

/// The host call that places one part, with the tag of the entities.
type Send = fn(WorldHandle, BlockPos, &[u8], Option<u32>) -> Result<(), Error>;

/// The entities that a build still has to place.
#[derive(Debug)]
pub(super) struct Restore {
    at: BlockPos,
    tag: Option<u32>,
    /// For each tick, how many entities and their bytes as the host takes them.
    parts: VecDeque<(usize, Vec<u8>)>,
    // A pointer, so that a plugin that only builds blocks does not import `host:entities`.
    send: Send,
}

fn send(
    world: WorldHandle,
    BlockPos { x, y, z }: BlockPos,
    part: &[u8],
    tag: Option<u32>,
) -> Result<(), Error> {
    Ok(match tag {
        Some(tag) => write::restore_tagged(world.to_wit(), x, y, z, part, tag),
        None => write::restore(world.to_wit(), x, y, z, part),
    }?)
}

/// One entity as the host takes it.
fn entry(e: &Entity, out: &mut Vec<u8>) {
    out.extend(<[f64; 3]>::from(e.pos).iter().flat_map(|v| v.to_le_bytes()));
    out.extend(u16::try_from(e.id.len()).unwrap_or(u16::MAX).to_le_bytes());
    out.extend(e.id.as_bytes());
    out.extend(
        u32::try_from(e.data.len())
            .unwrap_or(u32::MAX)
            .to_le_bytes(),
    );
    out.extend(&e.data);
}

fn parts(entities: &[Entity]) -> VecDeque<(usize, Vec<u8>)> {
    let mut parts: VecDeque<(usize, Vec<u8>)> = VecDeque::new();
    for e in entities {
        let mut bytes = Vec::new();
        entry(e, &mut bytes);
        match parts.back_mut() {
            Some((count, part))
                if *count < ENTITIES_A_TICK && part.len() + bytes.len() <= BYTES_A_TICK =>
            {
                *count += 1;
                part.append(&mut bytes);
            }
            _ => parts.push_back((1, bytes)),
        }
    }
    parts
}

impl Restore {
    /// Places the next part.
    pub(super) fn step(&mut self, world: WorldHandle) -> Result<(), Error> {
        if let Some((_, part)) = self.parts.front() {
            (self.send)(world, self.at, part, self.tag)?;
            self.parts.pop_front();
        }
        Ok(())
    }

    pub(super) fn left(&self) -> usize {
        self.parts.iter().map(|(count, _)| count).sum()
    }
}

impl Ctx {
    /// Places the entities of a [schematic](crate::schematic) as new ones, with `at` as the
    /// schematic's origin, behind the builds that wait, so build the blocks first. They are
    /// placed as vanilla would load them, without the plugin that spawned them, its components
    /// and stored values. An entity in a chunk that is not loaded is left out.
    ///
    /// Falling blocks, primed TNT, loose items and experience orbs are placed too, with what
    /// vanilla saves for them. The call fails where one of them cannot be read. Needs
    /// `host:entities/write`, and `host:blocks/write` for falling blocks and TNT.
    ///
    /// ```
    /// use orewyn::prelude::*;
    /// use orewyn::schematic::Schematic;
    ///
    /// fn paste(ctx: &mut Ctx, world: WorldHandle, house: &Schematic) -> Result<(), Error> {
    ///     // Its blocks and block entities go first, with `ctx.build`.
    ///     ctx.restore_entities(world, [0, 64, 0], &house.entities)
    /// }
    /// # let _ = paste;
    /// ```
    ///
    /// # Errors
    ///
    /// As [`Ctx::build`].
    pub fn restore_entities(
        &mut self,
        world: WorldHandle,
        at: impl Into<BlockPos>,
        entities: &[Entity],
    ) -> Result<(), Error> {
        let at: BlockPos = at.into();
        self.queue_restore(world, at, entities, None)
    }

    /// As [`Ctx::restore_entities`], and notes on each entity that this plugin placed it with
    /// `tag`, so that [`Ctx::remove_restored_entities`] takes it away, as an undo does. The
    /// note is saved with the entity.
    ///
    /// ```
    /// use orewyn::prelude::*;
    /// use orewyn::schematic::Schematic;
    ///
    /// fn paste(ctx: &mut Ctx, world: WorldHandle, house: &Schematic) -> Result<(), Error> {
    ///     ctx.restore_entities_tagged(world, [0, 64, 0], &house.entities, 1)
    /// }
    ///
    /// fn undo(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ///     ctx.remove_restored_entities(world, 1)
    /// }
    /// # let _ = (paste, undo);
    /// ```
    ///
    /// # Errors
    ///
    /// As [`Ctx::build`].
    pub fn restore_entities_tagged(
        &mut self,
        world: WorldHandle,
        at: impl Into<BlockPos>,
        entities: &[Entity],
        tag: u32,
    ) -> Result<(), Error> {
        let at: BlockPos = at.into();
        self.queue_restore(world, at, entities, Some(tag))
    }

    /// Removes, at the end of the tick, the entities of a world that this plugin placed with
    /// `tag`, without drops. Entities in chunks that are not loaded stay, and so do those of
    /// a build that has still to place them: see [`Ctx::building`]. Needs
    /// `host:entities/write`.
    ///
    /// # Errors
    ///
    /// A handle that is no world.
    pub fn remove_restored_entities(&mut self, world: WorldHandle, tag: u32) -> Result<(), Error> {
        Ok(write::remove_restored(world.to_wit(), tag)?)
    }

    fn queue_restore(
        &mut self,
        world: WorldHandle,
        at: BlockPos,
        entities: &[Entity],
        tag: Option<u32>,
    ) -> Result<(), Error> {
        if entities.is_empty() {
            return Ok(());
        }
        let restore = Restore {
            at,
            tag,
            parts: parts(entities),
            send,
        };
        self.queue(Job::restoring(world, restore))
    }
}
