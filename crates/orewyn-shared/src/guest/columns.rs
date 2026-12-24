//! Typed slices over the columns of a query.
//!
//! The host sends each column as one `list<u8>`. This module reads rows
//! out of it without copying the bytes again.

use alloc::vec::Vec;

/// A column: `rows` rows of `size` bytes each, one after another.
#[derive(Debug, Clone, Copy)]
pub struct Column<'a> {
    data: &'a [u8],
    size: usize,
}

impl<'a> Column<'a> {
    /// A view of `data` as rows of `size` bytes. A trailing partial row is not a row.
    #[must_use]
    pub const fn new(data: &'a [u8], size: usize) -> Self {
        Self { data, size }
    }

    /// The number of rows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.data.len().checked_div(self.size).unwrap_or(0)
    }

    /// Whether there are no rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// One row.
    #[must_use]
    pub fn row(&self, at: usize) -> Option<&'a [u8]> {
        let start = at.checked_mul(self.size)?;
        self.data.get(start..start.checked_add(self.size)?)
    }

    /// Every row, in order.
    pub fn rows(&self) -> impl Iterator<Item = &'a [u8]> + use<'a> {
        let size = self.size.max(1);
        self.data.chunks_exact(size)
    }

    /// The whole column as bytes, for copying into a write column.
    #[must_use]
    pub const fn bytes(&self) -> &'a [u8] {
        self.data
    }
}

/// A host handle read out of a column of handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handle {
    /// The slot in the host's table.
    pub slot: u32,
    /// The generation of the slot.
    pub generation: u32,
}

/// Reads the handles out of the eight-byte rows of a handle column.
#[must_use]
pub fn handles(data: &[u8]) -> Vec<Handle> {
    data.as_chunks::<8>()
        .0
        .iter()
        .map(|c| {
            let word = |b: &[u8]| b.try_into().map_or(0, u32::from_le_bytes);
            Handle {
                slot: word(&c[..4]),
                generation: word(&c[4..]),
            }
        })
        .collect()
}

/// Reads a little-endian `u32` at `at` in a row.
#[must_use]
pub fn u32_at(row: &[u8], at: usize) -> Option<u32> {
    let b = row.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(b.try_into().ok()?))
}

/// Reads a little-endian `u64` at `at` in a row.
#[must_use]
pub fn u64_at(row: &[u8], at: usize) -> Option<u64> {
    let b = row.get(at..at.checked_add(8)?)?;
    Some(u64::from_le_bytes(b.try_into().ok()?))
}

/// The text of a zero-padded name field.
#[must_use]
pub fn padded_str(field: &[u8]) -> &str {
    let end = field.iter().position(|b| *b == 0).unwrap_or(field.len());
    core::str::from_utf8(&field[..end]).unwrap_or("")
}

/// What a plugin copy keeps between calls, so the host can send a column
/// only when it changed.
#[derive(Debug, Default)]
pub struct Cache {
    columns: Vec<(Vec<u8>, Vec<u8>)>,
    handles: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Cache {
    /// The bytes of a column: the new ones, or the last ones when `unchanged`.
    pub fn column(&mut self, key: &[u8], data: Vec<u8>, unchanged: bool) -> &[u8] {
        Self::slot(&mut self.columns, key, data, unchanged)
    }

    /// The handles of a query: the new ones, or the last ones when `unchanged`.
    pub fn handles(&mut self, key: &[u8], data: Vec<u8>, unchanged: bool) -> &[u8] {
        Self::slot(&mut self.handles, key, data, unchanged)
    }

    fn slot<'a>(
        list: &'a mut Vec<(Vec<u8>, Vec<u8>)>,
        key: &[u8],
        data: Vec<u8>,
        unchanged: bool,
    ) -> &'a [u8] {
        let at = list.iter().position(|(k, _)| k == key).unwrap_or_else(|| {
            list.push((key.to_vec(), Vec::new()));
            list.len() - 1
        });
        let entry = &mut list[at].1;
        if !unchanged {
            *entry = data;
        }
        entry
    }
}
