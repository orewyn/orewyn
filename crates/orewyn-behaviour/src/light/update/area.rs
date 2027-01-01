//! The chunks around the changes, read through, with a copy of each light section that is
//! written.
//!
//! A [`Cell`] is the place of one block as one number, so that a step to a neighbour is
//! arithmetic, and the chunk beside a chunk is looked up once for the whole update.

use std::cell::OnceCell;

use orewyn_shared::world::{Chunk, ChunkPos, Dimension};

use crate::vanilla::light::props::{LightProps, StateLight};

mod cells;
mod light;
mod part;

use part::{Part, Section};

/// `chunk << 20 | up << 8 | z << 4 | x`, where `up` is the height above [`Area::floor`].
pub type Cell = usize;

const CHUNK: u32 = 20;
const X: usize = 0xF;
const Z: usize = 0xF0;
const LEVEL: usize = 256;
const IN_SECTION: usize = 0xFFF;

/// The chunk that is missing beside another one.
const NONE: usize = usize::MAX;

/// The chunks of one update. Light heights start one chunk section below the dimension and
/// end one above it.
pub struct Area<'a> {
    props: &'a LightProps,
    chunks: Vec<&'a Chunk>,
    /// Where each chunk is in `chunks`, by position.
    index: Vec<(ChunkPos, usize)>,
    /// What is known of each chunk, once the update reaches it.
    parts: Vec<OnceCell<Part<'a>>>,
    /// The sections that were written to, by chunk and place in its [`Part`].
    touched: Vec<(usize, usize)>,
    /// Whether a block section holds no block that gives light, by chunk and section, once
    /// asked.
    dark: Vec<Option<bool>>,
    /// Light sections of each layer.
    layers: usize,
    pub dimension: Dimension,
}

impl<'a> Area<'a> {
    pub fn new(props: &'a LightProps, dimension: Dimension, chunks: &[&'a Chunk]) -> Self {
        let mut index: Vec<_> = chunks.iter().enumerate().map(|(i, c)| (c.pos, i)).collect();
        index.sort_unstable();
        Self {
            props,
            chunks: chunks.to_vec(),
            index,
            parts: std::iter::repeat_with(OnceCell::new)
                .take(chunks.len())
                .collect(),
            touched: Vec::new(),
            dark: Vec::new(),
            layers: dimension.sections() + 2,
            dimension,
        }
    }

    fn find(&self, pos: ChunkPos) -> Option<usize> {
        let at = self.index.binary_search_by_key(&pos, |(p, _)| *p).ok()?;
        Some(self.index[at].1)
    }

    #[expect(
        clippy::inline_always,
        reason = "every step of an update goes through here"
    )]
    #[inline(always)]
    fn part(&self, chunk: usize) -> &Part<'a> {
        self.parts[chunk].get_or_init(|| self.found(chunk))
    }

    fn found(&self, chunk: usize) -> Part<'a> {
        let pos = self.chunks[chunk].pos;
        let beside = [(0, -1), (0, 1), (-1, 0), (1, 0)].map(|(dx, dz)| {
            let near = ChunkPos {
                x: pos.x.saturating_add(dx),
                z: pos.z.saturating_add(dz),
            };
            self.find(near).unwrap_or(NONE)
        });
        Part {
            beside,
            sections: std::iter::repeat_with(Section::default)
                .take(2 * self.layers)
                .collect(),
        }
    }

    /// The light that the block in a cell gives. A chunk section whose palette has no such
    /// block costs one look at the palette.
    #[expect(
        clippy::inline_always,
        reason = "every step of an update goes through here"
    )]
    #[inline(always)]
    pub fn emission(&mut self, cell: Cell) -> u8 {
        let section = ((cell >> 12) & 0xFF).wrapping_sub(1);
        let chunk = self.chunks[cell >> CHUNK];
        let Some(blocks) = chunk.sections.get(section).map(|s| &s.blocks) else {
            return 0;
        };
        let props = self.props;
        let at = (cell >> CHUNK) * self.layers + section;
        if self.dark.is_empty() {
            self.dark.resize(self.chunks.len() * self.layers, None);
        }
        let dark = *self.dark[at]
            .get_or_insert_with(|| !blocks.may_hold(|s| props.get(props.class(s)).emission > 0));
        if dark { 0 } else { self.state(cell).emission }
    }

    /// What light needs to know about the block in a cell; air above and below the dimension.
    #[expect(
        clippy::inline_always,
        reason = "every step of an update goes through here"
    )]
    #[inline(always)]
    pub fn state(&self, cell: Cell) -> &'a StateLight {
        let section = ((cell >> 12) & 0xFF).wrapping_sub(1);
        let class = match self.chunks[cell >> CHUNK].sections.get(section) {
            Some(s) => self.props.class(s.blocks.get(cell & IN_SECTION)),
            None => self.props.air(),
        };
        self.props.get(class)
    }

    /// As [`Area::state`], at a height of a column that may have no cell: air there.
    pub fn state_at(&self, column: Cell, y: i32) -> &'a StateLight {
        self.up(column, y)
            .map_or_else(|| self.props.get(self.props.air()), |c| self.state(c))
    }
}
