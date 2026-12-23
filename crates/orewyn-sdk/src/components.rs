//! Components: typed slices over the columns of a query, and write columns.
//!
//! A component row is plain data of a fixed size. The host sends each
//! column as bytes, and [`Rows`] reads them in place: no copy, one decode
//! for each row that the plugin looks at.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! let bytes = [1u8, 0, 0, 0, 2, 0, 0, 0];
//! let rows = Rows::<u32>::new(&bytes);
//! assert_eq!(rows.len(), 2);
//! assert_eq!(rows.get(1), Some(2));
//! ```

use alloc::vec::Vec;
use core::marker::PhantomData;

/// A fixed-size row of a component. Numbers are little-endian.
pub trait Row: Sized {
    /// The size of a row, in bytes. It must equal `size` in the manifest.
    const SIZE: usize;

    /// Reads a row from exactly [`Row::SIZE`] bytes.
    fn decode(bytes: &[u8]) -> Self;

    /// Writes the row into exactly [`Row::SIZE`] bytes.
    fn encode(&self, out: &mut [u8]);
}

macro_rules! number_rows {
    ($($t:ty),*) => {$(
        impl Row for $t {
            const SIZE: usize = core::mem::size_of::<$t>();

            fn decode(bytes: &[u8]) -> Self {
                bytes.try_into().map_or_else(|_| <$t>::default(), <$t>::from_le_bytes)
            }

            fn encode(&self, out: &mut [u8]) {
                out.copy_from_slice(&self.to_le_bytes());
            }
        }
    )*};
}
number_rows!(u8, u16, u32, u64, i8, i16, i32, i64, f32, f64);

/// Rows of raw bytes, such as the 32-byte `host:player/profile`.
impl<const N: usize> Row for [u8; N] {
    const SIZE: usize = N;

    fn decode(bytes: &[u8]) -> Self {
        let mut row = [0u8; N];
        row.copy_from_slice(bytes);
        row
    }

    fn encode(&self, out: &mut [u8]) {
        out.copy_from_slice(self);
    }
}

/// The text of a zero-padded name field.
#[must_use]
pub fn padded_str(field: &[u8]) -> &str {
    let end = field.iter().position(|b| *b == 0).unwrap_or(field.len());
    core::str::from_utf8(&field[..end]).unwrap_or("")
}

/// A typed view of one column. It borrows the bytes of the query.
#[derive(Debug, Clone, Copy)]
pub struct Rows<'a, T> {
    bytes: &'a [u8],
    row: PhantomData<fn() -> T>,
}

impl<'a, T: Row> Rows<'a, T> {
    /// A view of `bytes` as rows of `T`. A trailing partial row is not a row.
    #[must_use]
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            row: PhantomData,
        }
    }

    /// The number of rows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.bytes.len().checked_div(T::SIZE).unwrap_or(0)
    }

    /// Whether there are no rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// One row, decoded.
    #[must_use]
    pub fn get(&self, at: usize) -> Option<T> {
        let start = at.checked_mul(T::SIZE)?;
        self.bytes
            .get(start..start.checked_add(T::SIZE)?)
            .map(T::decode)
    }

    /// Every row, in entity-ID order.
    pub fn iter(&self) -> impl Iterator<Item = T> + use<'a, T> {
        self.bytes.chunks_exact(T::SIZE.max(1)).map(T::decode)
    }
}

/// Encodes `values` as the bytes of a write column.
#[must_use]
pub fn encode_rows<T: Row>(values: &[T]) -> Vec<u8> {
    let mut out = alloc::vec![0u8; values.len() * T::SIZE];
    for (value, slot) in values.iter().zip(out.chunks_exact_mut(T::SIZE.max(1))) {
        value.encode(slot);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn rows_round_trip(values in proptest::collection::vec(any::<u32>(), 0..64)) {
            let bytes = encode_rows(&values);
            let rows = Rows::<u32>::new(&bytes);
            prop_assert_eq!(rows.len(), values.len());
            prop_assert_eq!(rows.iter().collect::<Vec<_>>(), values);
        }
    }
}
