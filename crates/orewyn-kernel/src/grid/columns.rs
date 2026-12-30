//! A set of whole columns of cells, and the entities in them.

use super::{CELL_BLOCKS, Cell, SpatialGrid, cell};
use crate::kernel::store::EntityId;
use crate::model::{SECTION_BLOCKS, Section};

/// Columns of cells, as runs along z: the x, and the first and last z of each, in order and
/// apart from each other.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Columns(Vec<(i32, i32, i32)>);

impl Columns {
    /// The columns of `runs`, which may come in any order and overlap.
    pub(crate) fn new(mut runs: Vec<(i32, i32, i32)>) -> Self {
        runs.sort_unstable();
        runs.dedup_by(|next, kept| {
            let joins = next.0 == kept.0 && next.1 <= kept.2.saturating_add(1);
            if joins {
                kept.2 = kept.2.max(next.2);
            }
            joins
        });
        Self(runs)
    }

    /// The columns of `sections`.
    pub(crate) fn of_sections<'a>(sections: impl IntoIterator<Item = &'a Section>) -> Self {
        #[expect(clippy::cast_possible_truncation, reason = "8 columns in a section")]
        const ACROSS: i32 = (SECTION_BLOCKS / CELL_BLOCKS) as i32;
        let runs = sections.into_iter().flat_map(|s| {
            let first = s.z.saturating_mul(ACROSS);
            let last = first.saturating_add(ACROSS - 1);
            let x = s.x.saturating_mul(ACROSS);
            (0..ACROSS).map(move |i| (x.saturating_add(i), first, last))
        });
        Self::new(runs.collect())
    }

    /// The columns within `chunks` of a column that holds one of `centres`.
    pub(crate) fn around(centres: impl Iterator<Item = ([f64; 3], u8)>) -> Self {
        let mut squares: Vec<(i32, i32, i32)> = centres
            .map(|(at, chunks)| {
                let [x, z, _] = cell(at);
                (x, z, i32::from(chunks))
            })
            .collect();
        // Players who stand together share their columns.
        squares.sort_unstable();
        squares.dedup();
        let runs = squares.iter().flat_map(|&(x, z, by)| {
            let (first, last) = (z.saturating_sub(by), z.saturating_add(by));
            (x.saturating_sub(by)..=x.saturating_add(by)).map(move |x| (x, first, last))
        });
        Self::new(runs.collect())
    }
}

impl SpatialGrid {
    /// Calls `visit` for each entity in one of `columns`, in no order that a caller may rely
    /// on.
    pub(crate) fn visit_columns(&self, columns: &Columns, mut visit: impl FnMut(EntityId)) {
        for &(x, first, last) in &columns.0 {
            let from: Cell = [x, first, i32::MIN];
            let to: Cell = [x, last, i32::MAX];
            let cells = self.cells.range(from..=to);
            cells.flat_map(|(_, c)| c).for_each(|&(id, _)| visit(id));
        }
    }
}
