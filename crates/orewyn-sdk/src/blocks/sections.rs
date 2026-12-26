//! The sections that [`Ctx::block`](crate::Ctx) has read in this call of the plugin, so that
//! reading block after block of one section costs one host call
//! (`host:blocks/read.section`).
//!
//! The copy is as good as a read: the host answers from the chunks as the phase began, and the
//! writes of a plugin apply after it.

use alloc::vec::Vec;

use super::BlockState;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::blocks::read;

/// The most sections that are kept: a path or a circuit goes back and forth over a few.
const KEPT: usize = 8;

/// The kept sections, of one call of the plugin.
#[derive(Debug)]
pub(crate) struct Sections {
    kept: Vec<Section>,
    /// The section of the last read, which the next one is mostly in.
    last: usize,
    /// The one that the next new section replaces, once all places are taken.
    oldest: usize,
}

#[derive(Debug)]
struct Section {
    world: WorldHandle,
    at: [i32; 3],
    /// The answer of the host: the version, then the states, which a section that cannot be
    /// read has none of.
    answer: Vec<u8>,
}

impl Section {
    fn holds(&self, world: WorldHandle, at: [i32; 3]) -> bool {
        self.at == at && self.world == world
    }
}

impl Sections {
    pub(crate) const fn new() -> Self {
        Self {
            kept: Vec::new(),
            last: 0,
            oldest: 0,
        }
    }

    /// Forgets everything: the call that read it is over.
    pub(crate) fn clear(&mut self) {
        self.kept.clear();
        self.last = 0;
        self.oldest = 0;
    }

    pub(super) fn block(
        &mut self,
        world: WorldHandle,
        [x, y, z]: [i32; 3],
    ) -> Result<Option<BlockState>, Error> {
        let at = [x >> 4, y >> 4, z >> 4];
        if !self.kept.get(self.last).is_some_and(|s| s.holds(world, at)) {
            self.last = match self.kept.iter().position(|s| s.holds(world, at)) {
                Some(i) => i,
                None => self.fetch(world, at)?,
            };
        }
        // In the order y, z, x.
        let index = (((y & 15) << 8) | ((z & 15) << 4) | (x & 15)).unsigned_abs() as usize;
        Ok(self
            .kept
            .get(self.last)
            .and_then(|s| s.answer.get(8..))
            .and_then(|states| states.as_chunks::<4>().0.get(index))
            .map(|state| BlockState(u32::from_le_bytes(*state))))
    }

    /// Reads a section into a place of its own and returns the place.
    fn fetch(&mut self, world: WorldHandle, at: [i32; 3]) -> Result<usize, Error> {
        let [x, y, z] = at;
        let answer = read::section(world.to_wit(), x, y, z, 0)?;
        let section = Section { world, at, answer };
        if self.kept.len() < KEPT {
            self.kept.push(section);
            return Ok(self.kept.len() - 1);
        }
        let place = self.oldest;
        self.oldest = (place + 1) % KEPT;
        if let Some(old) = self.kept.get_mut(place) {
            *old = section;
        }
        Ok(place)
    }
}
