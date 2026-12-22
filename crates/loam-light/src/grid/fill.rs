//! Writing the masks of a chunk section into the grid.

use loam_world::{ChunkSection, WireView, unpack};

use super::{Emitter, Grid, WIDTH, flag, origin};
use crate::grid::rows::Cells;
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
        match section.blocks.wire() {
            WireView::Single(v) => {
                let classes = [class(&v)];
                if !self.fill_alike(&classes, layer, slot) {
                    self.fill_cells(&classes, &Cells::Indices(&[0; 4096]), layer, slot);
                }
            }
            WireView::Indirect {
                bits,
                palette,
                words,
            } => {
                let classes: Vec<u16> = palette.iter().map(class).collect();
                if self.fill_alike(&classes, layer, slot) {
                    return;
                }
                if let (4, Ok(words)) = (bits, words.try_into()) {
                    self.fill_cells(&classes, &Cells::Nibbles(words), layer, slot);
                } else {
                    let mut indices = [0u32; 4096];
                    unpack(bits, words, &mut indices);
                    self.fill_cells(&classes, &Cells::Indices(&indices), layer, slot);
                }
            }
            WireView::Direct { bits, words } => {
                let mut indices = [0u32; 4096];
                unpack(bits, words, &mut indices);
                let classes: Vec<u16> = indices.iter().map(class).collect();
                let own: [u32; 4096] = std::array::from_fn(|i| u32::try_from(i).unwrap_or(0));
                self.fill_cells(&classes, &Cells::Indices(&own), layer, slot);
            }
        }
    }

    /// Fills a chunk section without reading its blocks, when every class that it may hold
    /// gives the same masks and no light: air, or stone with its ores.
    fn fill_alike(&mut self, classes: &[u16], layer: usize, slot: usize) -> bool {
        let props = self.props;
        let Some(&first) = classes.first() else {
            return false;
        };
        let flags = props.flags(first);
        let alike = classes
            .iter()
            .all(|&c| props.flags(c) == flags && props.get(c).emission == 0);
        if alike {
            self.fill_uniform(flags, layer, slot);
        }
        alike
    }

    /// Writes the masks and emitters of a chunk section whose blocks are indices into
    /// `classes`.
    fn fill_cells(&mut self, classes: &[u16], cells: &Cells<'_>, layer: usize, slot: usize) {
        let props = self.props;
        let (bit, z0) = origin(slot);
        let at = |r: usize| (layer * 16 + 1 + r / 16) * WIDTH + z0 + r % 16;
        for (r, lanes) in cells.lane_rows(props, classes).into_iter().enumerate() {
            let lane = |n: u32| ((lanes >> (16 * n)) & 0xFFFF) << bit;
            let row = at(r);
            self.plain[row] |= lane(0);
            self.odd[row] |= lane(1);
            self.shaped[row] |= lane(2);
            self.clear[row] |= lane(3);
        }
        for (i, class) in classes.iter().enumerate() {
            let level = props.get(*class).emission;
            if level == 0 {
                continue;
            }
            cells.for_each(i, |r, x| {
                if let Ok(cell) = u32::try_from(at(r) * 64 + bit + x)
                    && reaches_middle(z0 + r % 16, bit + x, level)
                {
                    self.emitters.push(Emitter { cell, level });
                }
            });
        }
    }
}

/// Whether light of `level` in the column `(z, x)` of the grid can arrive in the middle chunk:
/// it loses at least one level for each step there.
fn reaches_middle(z: usize, x: usize, level: u8) -> bool {
    let away = |v: usize| 17usize.saturating_sub(v) + v.saturating_sub(32);
    away(x) + away(z) < usize::from(level)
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
