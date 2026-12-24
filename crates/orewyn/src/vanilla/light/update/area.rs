//! The chunks around the changes, read through, with a copy of each light section that is
//! written.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::{Chunk, ChunkPos, Dimension, LightSection, SectionLight};

use crate::vanilla::light::props::{LightProps, StateLight};

/// The chunks of one update. Light heights start one chunk section below the dimension and
/// end one above it.
pub struct Area<'a> {
    props: &'a LightProps,
    chunks: Vec<&'a Chunk>,
    index: BTreeMap<ChunkPos, usize>,
    /// The written light sections, by [`Area::slot`].
    written: Vec<Option<SectionLight>>,
    pub dimension: Dimension,
}

/// Where the light of one cell is: the chunk, the light section and the place in it.
struct At {
    chunk: usize,
    section: usize,
    xyz: [usize; 3],
}

impl<'a> Area<'a> {
    pub fn new(props: &'a LightProps, dimension: Dimension, chunks: &[&'a Chunk]) -> Self {
        let index = chunks.iter().enumerate().map(|(i, c)| (c.pos, i)).collect();
        Self {
            props,
            chunks: chunks.to_vec(),
            index,
            written: vec![None; chunks.len() * 2 * (dimension.sections() + 2)],
            dimension,
        }
    }

    /// The lowest height that has light.
    pub fn floor(&self) -> i32 {
        self.dimension.min_y - 16
    }

    /// The height above the highest one that has light.
    pub fn ceiling(&self) -> i32 {
        self.dimension.min_y + self.dimension.height + 16
    }

    /// Whether a position is in a chunk of the area, at a height that has light.
    pub fn holds(&self, pos: Pos) -> bool {
        self.at(pos).is_some()
    }

    fn at(&self, [x, y, z]: Pos) -> Option<At> {
        if y < self.floor() || y >= self.ceiling() {
            return None;
        }
        let chunk = *self.index.get(&ChunkPos::of_block(x, z))?;
        let up = usize::try_from(y - self.floor()).ok()?;
        let local = |v: i32| usize::try_from(v & 15).unwrap_or(0);
        Some(At {
            chunk,
            section: up / 16,
            xyz: [local(x), up % 16, local(z)],
        })
    }

    fn slot(&self, chunk: usize, sky: bool, section: usize) -> usize {
        (chunk * 2 + usize::from(sky)) * (self.dimension.sections() + 2) + section
    }

    /// The light section as the chunk has it.
    fn stored(&self, chunk: usize, sky: bool, section: usize) -> Option<&'a SectionLight> {
        let light = &self.chunks[chunk].light;
        let layer = if sky { &light.sky } else { &light.block };
        layer.get(section)
    }

    /// The level of a cell; `None` outside the area, which is a wall.
    pub fn light(&self, sky: bool, pos: Pos) -> Option<u8> {
        let at = self.at(pos)?;
        let written = self.written[self.slot(at.chunk, sky, at.section)].as_ref();
        let section = written.or_else(|| self.stored(at.chunk, sky, at.section))?;
        let [x, y, z] = at.xyz;
        Some(section.get(x, y, z).unwrap_or(0))
    }

    pub fn set_light(&mut self, sky: bool, pos: Pos, level: u8) {
        let Some(at) = self.at(pos) else {
            return;
        };
        let slot = self.slot(at.chunk, sky, at.section);
        let stored = self.stored(at.chunk, sky, at.section);
        let [x, y, z] = at.xyz;
        self.written[slot]
            .get_or_insert_with(|| stored.cloned().unwrap_or_default())
            .set(x, y, z, level);
    }

    /// What light needs to know about the block at a position; air where there is none.
    pub fn state(&self, [x, y, z]: Pos) -> &'a StateLight {
        let chunk = self.index.get(&ChunkPos::of_block(x, z));
        let block = chunk.and_then(|&i| self.chunks[i].block(x, y, z));
        let class = block.map_or_else(|| self.props.air(), |s| self.props.class(s));
        self.props.get(class)
    }

    /// The written sections that differ from what the chunks have.
    pub fn finish(mut self) -> Vec<LightSection> {
        let layers = self.dimension.sections() + 2;
        let written = std::mem::take(&mut self.written);
        let mut out = Vec::new();
        for (slot, light) in written.into_iter().enumerate() {
            let Some(light) = light.map(collapsed) else {
                continue;
            };
            let (layer, index) = (slot / layers, slot % layers);
            let (chunk, sky) = (layer / 2, layer % 2 == 1);
            let old = self.stored(chunk, sky, index).cloned();
            if old.map(collapsed).as_ref() != Some(&light) {
                out.push(LightSection {
                    chunk: self.chunks[chunk].pos,
                    sky,
                    index,
                    light,
                });
            }
        }
        out
    }
}

/// A section of one level as [`SectionLight::Uniform`].
fn collapsed(light: SectionLight) -> SectionLight {
    match &light {
        SectionLight::Data(data) => {
            let first = data.first().copied().unwrap_or(0);
            let same = first >> 4 == first & 15 && data.iter().all(|b| *b == first);
            if same {
                SectionLight::Uniform(first & 15)
            } else {
                light
            }
        }
        _ => light,
    }
}
