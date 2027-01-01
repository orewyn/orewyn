//! Reading and writing the light of cells, and what of it changed.

use std::sync::Arc;

use orewyn_shared::world::{LightSection, SectionLight};

use super::part::{Nibbles, UNIFORM, bytes, only_level};
use super::{Area, CHUNK, Cell, IN_SECTION};

impl<'a> Area<'a> {
    /// The place of the light section of a cell in [`Part::sections`].
    #[expect(
        clippy::inline_always,
        reason = "every step of an update goes through here"
    )]
    #[inline(always)]
    fn slot(&self, sky: bool, cell: Cell) -> usize {
        usize::from(sky) * self.layers + ((cell >> 12) & 0xFF)
    }

    /// A light section as the chunk has it.
    fn stored(&self, chunk: usize, slot: usize) -> Option<&'a SectionLight> {
        let light = &self.chunks[chunk].light;
        let layer = if slot < self.layers {
            &light.block
        } else {
            &light.sky
        };
        layer.get(slot % self.layers)
    }

    #[expect(
        clippy::inline_always,
        reason = "every step of an update goes through here"
    )]
    #[inline(always)]
    fn stored_bytes(&self, chunk: usize, slot: usize) -> Option<&'a Nibbles> {
        *self.part(chunk).sections[slot]
            .stored
            .get_or_init(|| self.stored(chunk, slot).map(bytes))
    }

    /// The level of a cell; `None` where there is no light, which is a wall.
    #[expect(
        clippy::inline_always,
        reason = "every step of an update goes through here"
    )]
    #[inline(always)]
    pub fn light(&self, sky: bool, cell: Cell) -> Option<u8> {
        let (chunk, slot) = (cell >> CHUNK, self.slot(sky, cell));
        let written = self.part(chunk).sections[slot].written.as_deref();
        let bytes = match written {
            Some(written) => written,
            None => self.stored_bytes(chunk, slot)?,
        };
        let n = cell & IN_SECTION;
        Some((bytes[n >> 1] >> ((n & 1) * 4)) & 15)
    }

    #[inline]
    pub fn set_light(&mut self, sky: bool, cell: Cell, level: u8) {
        let (chunk, slot) = (cell >> CHUNK, self.slot(sky, cell));
        if self.part(chunk).sections[slot].written.is_none() {
            let copy = self.stored_bytes(chunk, slot).unwrap_or(&UNIFORM[0]);
            self.touched.push((chunk, slot));
            self.write(chunk, slot, Box::new(*copy));
        }
        if let Some(written) = self.written(chunk, slot) {
            let n = cell & IN_SECTION;
            let shift = (n & 1) * 4;
            let byte = &mut written[n >> 1];
            *byte = (*byte & !(15 << shift)) | ((level & 15) << shift);
        }
    }

    fn write(&mut self, chunk: usize, slot: usize, bytes: Box<Nibbles>) {
        if let Some(part) = self.parts[chunk].get_mut() {
            part.sections[slot].written = Some(bytes);
        }
    }

    #[inline]
    fn written(&mut self, chunk: usize, slot: usize) -> Option<&mut Nibbles> {
        let part = self.parts[chunk].get_mut()?;
        part.sections[slot].written.as_deref_mut()
    }

    /// Whether the chunk section of `cell` is stored as one level, which is this one.
    pub fn is_all(&self, sky: bool, cell: Cell, level: u8) -> bool {
        let (chunk, slot) = (cell >> CHUNK, self.slot(sky, cell));
        self.part(chunk).sections[slot].written.is_none()
            && matches!(self.stored(chunk, slot), Some(SectionLight::Uniform(l)) if *l == level)
    }

    /// The written sections that differ from what the chunks have.
    pub fn finish(mut self) -> Vec<LightSection> {
        let mut out = Vec::new();
        // Block light before sky light in each chunk, each from the lowest section.
        self.touched.sort_unstable();
        for (chunk, slot) in std::mem::take(&mut self.touched) {
            let part = self.parts[chunk].get_mut();
            let Some(new) = part.and_then(|p| p.sections[slot].written.take()) else {
                continue;
            };
            let old = self.stored(chunk, slot);
            let lit = !matches!(old, None | Some(SectionLight::Unlit));
            if lit && old.map(bytes) == Some(&*new) {
                continue;
            }
            let light = only_level(&new)
                .map_or_else(|| SectionLight::Data(Arc::from(new)), SectionLight::Uniform);
            out.push(LightSection {
                chunk: self.chunks[chunk].pos,
                sky: slot >= self.layers,
                index: slot % self.layers,
                light,
            });
        }
        out
    }
}
