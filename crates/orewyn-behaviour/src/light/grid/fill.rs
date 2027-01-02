//! Writing the masks of a chunk section into the grid, and finding the blocks that give light.

use orewyn_shared::world::{ChunkSection, WireView, unpack};

use super::air::only_air;
use super::{Emitter, Grid, WIDTH, flag, origin};
use crate::vanilla::light::grid::rows::Cells;
use crate::vanilla::light::props::LightProps;
use crate::vanilla::light::reach::reaches_middle;

impl Grid<'_> {
    /// Notes the columns of a chunk.
    pub(super) fn place_chunk(&mut self, slot: usize) {
        if self.chunks[slot].is_none() {
            return;
        }
        let (bit, z0) = origin(slot);
        for z in z0..z0 + 16 {
            self.present[z] |= 0xFFFF << bit;
        }
    }

    /// Writes the masks of one layer of a chunk.
    pub(super) fn fill_layer(&mut self, slot: usize, layer: usize) {
        let Some(chunk) = self.chunks[slot] else {
            return;
        };
        let props = self.props;
        let (bit, z0) = origin(slot);
        let section = layer.checked_sub(1).and_then(|s| chunk.sections.get(s));
        if section.is_none_or(|s| only_air(props, s)) {
            for z in z0..z0 + 16 {
                self.only_air[layer * WIDTH + z] |= 0xFFFF << bit;
            }
        }
        let Some(section) = section else {
            return self.fill_uniform(props.flags(props.air()), layer, slot);
        };
        if let Some(flags) = alike(props, section) {
            return self.fill_uniform(flags, layer, slot);
        }
        let found = with_cells(props, section, |classes, cells| {
            let flags: Vec<u8> = classes.iter().map(|c| props.flags(*c)).collect();
            cells.masks(&flags)
        });
        self.written |= found.used;
        let masks = [
            &mut self.plain,
            &mut self.odd,
            &mut self.shaped,
            &mut self.clear,
        ];
        for (n, (mask, rows)) in masks.into_iter().zip(&found.rows).enumerate() {
            // Few chunk sections have a block of every kind.
            if found.used >> n & 1 == 0 {
                continue;
            }
            for (y, rows) in rows.as_chunks::<16>().0.iter().enumerate() {
                let start = (layer * 16 + 1 + y) * WIDTH + z0;
                // Arrays of a fixed length, so that the loop is vectorised without checks.
                if let Some(target) = mask[start..].first_chunk_mut::<16>() {
                    for (row, found) in target.iter_mut().zip(rows) {
                        *row |= u64::from(*found) << bit;
                    }
                }
            }
        }
    }

    fn fill_uniform(&mut self, flags: u8, layer: usize, slot: usize) {
        let (bit, z0) = origin(slot);
        let columns = 0xFFFF_u64 << bit;
        self.written |= flags;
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
                if let Some(target) = mask[y * WIDTH + z0..].first_chunk_mut::<16>() {
                    for row in target {
                        *row |= columns;
                    }
                }
            }
        }
    }

    /// The blocks that give light and are near enough to the middle chunk for it to arrive.
    pub fn emitters(&self) -> Vec<Emitter> {
        let mut found = Vec::new();
        for (slot, chunk) in self.chunks.iter().enumerate() {
            let (bit, z0) = origin(slot);
            let sections = chunk.iter().flat_map(|c| c.sections.iter());
            // A chunk section above the grid holds only air.
            for (s, section) in sections.enumerate().take(self.layers.saturating_sub(1)) {
                for_each_emitter(self.props, section, |r, x, level| {
                    let row = (s * 16 + 17 + r / 16) * WIDTH + z0 + r % 16;
                    if let Ok(cell) = u32::try_from(row * 64 + bit + x)
                        && reaches_middle(z0 + r % 16, bit + x, level)
                    {
                        found.push(Emitter { cell, level });
                    }
                });
            }
        }
        found
    }
}

/// The flags of a chunk section whose blocks all give the same masks, known from its palette
/// alone: air, or stone with its ores.
fn alike(props: &LightProps, section: &ChunkSection) -> Option<u8> {
    let flags = |state: u32| props.flags(props.class(state));
    match section.blocks.wire() {
        WireView::Single(v) => Some(flags(v)),
        WireView::Indirect { palette, .. } => {
            let first = flags(*palette.first()?);
            palette.iter().all(|v| flags(*v) == first).then_some(first)
        }
        WireView::Direct { .. } => None,
    }
}

/// Calls `f` with the classes of a chunk section and its blocks as indices into them.
fn with_cells<R>(
    props: &LightProps,
    section: &ChunkSection,
    f: impl FnOnce(&[u16], &Cells<'_>) -> R,
) -> R {
    let class = |state: &u32| props.class(*state);
    match section.blocks.wire() {
        WireView::Single(v) => f(&[class(&v)], &Cells::Indices(&[0; 4096])),
        WireView::Indirect {
            bits,
            palette,
            words,
        } => {
            let classes: Vec<u16> = palette.iter().map(class).collect();
            if let (4, Ok(words)) = (bits, words.try_into()) {
                f(&classes, &Cells::Nibbles(words))
            } else {
                let mut indices = [0u32; 4096];
                unpack(bits, words, &mut indices);
                f(&classes, &Cells::Indices(&indices))
            }
        }
        WireView::Direct { bits, words } => {
            let mut indices = [0u32; 4096];
            unpack(bits, words, &mut indices);
            let classes: Vec<u16> = indices.iter().map(class).collect();
            let own: [u32; 4096] = std::array::from_fn(|i| u32::try_from(i).unwrap_or(0));
            f(&classes, &Cells::Indices(&own))
        }
    }
}

/// Calls `f` with the row, the `x` and the level of each block of a chunk section that gives
/// light. A section whose palette gives none costs nothing.
fn for_each_emitter(
    props: &LightProps,
    section: &ChunkSection,
    mut f: impl FnMut(usize, usize, u8),
) {
    let level = |state: u32| props.get(props.class(state)).emission;
    match section.blocks.wire() {
        WireView::Single(v) if level(v) == 0 => {}
        WireView::Indirect { palette, .. } if palette.iter().all(|v| level(*v) == 0) => {}
        WireView::Direct { bits, words } => {
            let mut states = [0u32; 4096];
            unpack(bits, words, &mut states);
            for (i, state) in states.into_iter().enumerate() {
                match level(state) {
                    0 => {}
                    level => f(i / 16, i % 16, level),
                }
            }
        }
        WireView::Single(_) | WireView::Indirect { .. } => {
            with_cells(props, section, |classes, cells| {
                for (i, class) in classes.iter().enumerate() {
                    let level = props.get(*class).emission;
                    if level > 0 {
                        cells.for_each(i, |r, x| f(r, x, level));
                    }
                }
            });
        }
    }
}
