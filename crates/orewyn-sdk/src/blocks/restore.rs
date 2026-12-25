//! Placing the entities of a [schematic](crate::schematic).

use alloc::collections::VecDeque;
use alloc::vec::Vec;

use orewyn_shared::schematic::Entity;

use super::build::Job;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::entities::write;

/// The entities of one tick: half of what the host takes, so that the plugin's own fit.
const ENTITIES_A_TICK: usize = 2048;
/// The bytes of entities of one tick, half of what the host takes.
const BYTES_A_TICK: usize = 2 << 20;

/// The host call that places one part.
type Send = fn(WorldHandle, [i32; 3], &[u8]) -> Result<(), Error>;

/// The entities that a build still has to place.
#[derive(Debug)]
pub(super) struct Restore {
    at: [i32; 3],
    /// For each tick, how many entities and their bytes as the host takes them.
    parts: VecDeque<(usize, Vec<u8>)>,
    // A pointer, so that a plugin that only builds blocks does not import `host:entities`.
    send: Send,
}

fn send(world: WorldHandle, [x, y, z]: [i32; 3], part: &[u8]) -> Result<(), Error> {
    Ok(write::restore(world.to_wit(), x, y, z, part)?)
}

/// One entity as the host takes it.
fn entry(e: &Entity, out: &mut Vec<u8>) {
    out.extend(e.pos.iter().flat_map(|v| v.to_le_bytes()));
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
            (self.send)(world, self.at, part)?;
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
    /// and stored values. An entity in a chunk that is not loaded, a falling block, primed TNT
    /// and a loose item or orb are left out. Needs `host:entities/write`.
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
        at: [i32; 3],
        entities: &[Entity],
    ) -> Result<(), Error> {
        if entities.is_empty() {
            return Ok(());
        }
        let restore = Restore {
            at,
            parts: parts(entities),
            send,
        };
        self.queue(Job::restoring(world, restore))
    }
}
