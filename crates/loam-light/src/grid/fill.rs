//! Writing the masks of a chunk section into the grid.

use loam_world::{ChunkSection, WireView, unpack};

use super::{Emitter, Grid, WIDTH, flag, origin};
use crate::props::LightProps;

impl Grid<'_> {
    pub(super) fn fill_chunk(&mut self, slot: usize) {
        let Some(chunk) = self.chunks[slot] else {
            return;
        };
        let (bit, z0) = origin(slot);
        let columns = 0xFFFF_u64 << bit;
        for z in z0..z0 + 16 {
            self.present[z] |= columns;
        }
        for layer in 0..self.layers {
            let section = layer.checked_sub(1).and_then(|s| chunk.sections.get(s));
            let air = section.is_none_or(|s| only_air(self.props, s));
            if air {
                for z in z0..z0 + 16 {
                    self.only_air[layer * WIDTH + z] |= columns;
                }
            }
            match section {
                Some(s) => self.fill_section(s, layer, slot),
                None => self.fill_uniform(self.props.flags(self.props.air()), layer, slot),
            }
        }
    }

    fn fill_uniform(&mut self, flags: u8, layer: usize, slot: usize) {
        let (bit, z0) = origin(slot);
        let columns = 0xFFFF_u64 << bit;
        for (mask, flag) in [
            (&mut self.plain, flag::PLAIN),
            (&mut self.odd, flag::ODD),
            (&mut self.shaped, flag::SHAPED),
            (&mut self.clear, flag::CLEAR),
        ] {
            if flags & flag == 0 {
                continue;
            }
            for y in layer * 16 + 1..layer * 16 + 17 {
                for z in z0..z0 + 16 {
                    mask[y * WIDTH + z] |= columns;
                }
            }
        }
    }

    fn fill_section(&mut self, section: &ChunkSection, layer: usize, slot: usize) {
        let props = self.props;
        let class = |state: &u32| props.class(*state);
        let mut indices = [0u32; 4096];
        let classes: Vec<u16> = match section.blocks.wire() {
            WireView::Single(v) => {
                let c = class(&v);
                if props.get(c).emission == 0 {
                    return self.fill_uniform(props.flags(c), layer, slot);
                }
                vec![c]
            }
            WireView::Indirect {
                bits,
                palette,
                words,
            } => {
                unpack(bits, words, &mut indices);
                palette.iter().map(class).collect()
            }
            WireView::Direct { bits, words } => {
                unpack(bits, words, &mut indices);
                let classes = indices.iter().map(class).collect();
                indices = std::array::from_fn(|i| u32::try_from(i).unwrap_or(0));
                classes
            }
        };
        self.fill_cells(&classes, &indices, layer, slot);
    }

    /// Writes the masks of a chunk section whose block `i` has class `classes[indices[i]]`.
    fn fill_cells(&mut self, classes: &[u16], indices: &[u32; 4096], layer: usize, slot: usize) {
        let props = self.props;
        // Four masks of 16 bits in one word, so that a block costs one shift and one or.
        let lanes: Vec<u64> = classes
            .iter()
            .map(|c| {
                let flags = u64::from(props.flags(*c));
                (flags & 1) | (flags & 2) << 15 | (flags & 4) << 30 | (flags & 8) << 45
            })
            .collect();
        let (bit, z0) = origin(slot);
        let lights = classes.iter().any(|c| props.get(*c).emission > 0);
        for (r, row) in indices.chunks_exact(16).enumerate() {
            let at = (layer * 16 + 1 + r / 16) * WIDTH + z0 + r % 16;
            let mut acc = 0u64;
            for (x, &i) in row.iter().enumerate() {
                acc |= lanes.get(i as usize).copied().unwrap_or(0) << x;
            }
            let lane = |n: u32| ((acc >> (16 * n)) & 0xFFFF) << bit;
            self.plain[at] |= lane(0);
            self.odd[at] |= lane(1);
            self.shaped[at] |= lane(2);
            self.clear[at] |= lane(3);
            if !lights {
                continue;
            }
            for (x, &i) in row.iter().enumerate() {
                let level = classes
                    .get(i as usize)
                    .map_or(0, |c| props.get(*c).emission);
                if let Ok(cell) = u32::try_from(at * 64 + bit + x)
                    && level > 0
                {
                    self.emitters.push(Emitter { cell, level });
                }
            }
        }
    }
}

/// Whether every block of the chunk section is air.
pub(super) fn only_air(props: &LightProps, section: &ChunkSection) -> bool {
    let air = |state: u32| props.get(props.class(state)).air;
    match section.blocks.wire() {
        WireView::Single(v) => air(v),
        WireView::Indirect { palette, .. } if palette.iter().all(|v| air(*v)) => true,
        WireView::Indirect { .. } | WireView::Direct { .. } => {
            (0..4096).all(|i| air(section.blocks.get(i)))
        }
    }
}
