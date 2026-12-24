//! Lists without a count prefix, and lists that share one presence mask.

use crate::protocol::codec::{Decode, Encode, read_len, reserve_for, write_len};
use crate::protocol::error::{DecodeError, DecodeResult};

/// Keyed items until an end byte, such as entity data: each item is a key
/// byte that is never `END`, then a value; the byte `END` closes the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Terminated<T, const END: u8, const MAX: usize>(Vec<(u8, T)>);

impl<T, const END: u8, const MAX: usize> Terminated<T, END, MAX> {
    /// The empty list.
    #[must_use]
    pub const fn empty() -> Self {
        Self(Vec::new())
    }

    /// A list of `items`, or `None` if there are more than `MAX` or a key
    /// is `END`.
    #[must_use]
    pub fn new(items: Vec<(u8, T)>) -> Option<Self> {
        (items.len() <= MAX && items.iter().all(|(k, _)| *k != END)).then_some(Self(items))
    }

    /// The keyed items.
    #[must_use]
    pub fn items(&self) -> &[(u8, T)] {
        &self.0
    }
}

impl<T: Encode, const END: u8, const MAX: usize> Encode for Terminated<T, END, MAX> {
    fn encode(&self, out: &mut Vec<u8>) {
        for (key, value) in &self.0 {
            key.encode(out);
            value.encode(out);
        }
        out.push(END);
    }
}

impl<T: Decode, const END: u8, const MAX: usize> Decode for Terminated<T, END, MAX> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let mut items = Vec::new();
        loop {
            let key = u8::decode(input)?;
            if key == END {
                return Ok(Self(items));
            }
            if items.len() == MAX {
                return Err(DecodeError::too_long(
                    "terminated list",
                    MAX.saturating_add(1),
                    MAX,
                ));
            }
            items.push((key, T::decode(input)?));
        }
    }
}

/// Keyed items where the key byte's high bit says another item follows,
/// such as equipment. Keys are 7 bits; there is at least one item.
#[derive(Debug, Clone, PartialEq)]
pub struct Chained<T, const MAX: usize>(Vec<(u8, T)>);

/// The bit of a [`Chained`] key byte that says another item follows.
const MORE: u8 = 0x80;

impl<T, const MAX: usize> Chained<T, MAX> {
    /// A list of `items`, or `None` if it is empty, holds more than `MAX`
    /// or has a key over 127.
    #[must_use]
    pub fn new(items: Vec<(u8, T)>) -> Option<Self> {
        let ok =
            !items.is_empty() && items.len() <= MAX && items.iter().all(|(k, _)| k & MORE == 0);
        ok.then_some(Self(items))
    }

    /// The keyed items.
    #[must_use]
    pub fn items(&self) -> &[(u8, T)] {
        &self.0
    }
}

impl<T: Encode, const MAX: usize> Encode for Chained<T, MAX> {
    fn encode(&self, out: &mut Vec<u8>) {
        let last = self.0.len().saturating_sub(1);
        for (i, (key, value)) in self.0.iter().enumerate() {
            let more = if i == last { 0 } else { MORE };
            (key | more).encode(out);
            value.encode(out);
        }
    }
}

impl<T: Decode, const MAX: usize> Decode for Chained<T, MAX> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let mut items = Vec::new();
        loop {
            if items.len() == MAX {
                return Err(DecodeError::too_long(
                    "chained list",
                    MAX.saturating_add(1),
                    MAX,
                ));
            }
            let key = u8::decode(input)?;
            items.push((key & !MORE, T::decode(input)?));
            if key & MORE == 0 {
                return Ok(Self(items));
            }
        }
    }
}

/// A struct whose presence mask can be sent once for a whole list.
/// The generator implements it for structs that start with `flags`.
pub trait Masked: Sized {
    /// The presence mask of this value.
    fn mask(&self) -> u8;
    /// Writes the fields after the mask.
    fn encode_body(&self, out: &mut Vec<u8>);
    /// Reads the fields after a mask.
    ///
    /// # Errors
    ///
    /// Fails if the fields are not valid.
    fn decode_body(mask: u8, input: &mut &[u8]) -> DecodeResult<Self>;
}

/// A mask byte, a VarInt count, then items that all have that mask, such
/// as the player info entries.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskedVec<T, const MAX: usize> {
    mask: u8,
    items: Vec<T>,
}

impl<T: Masked, const MAX: usize> MaskedVec<T, MAX> {
    /// A list with `mask`, or `None` if an item has another mask or there
    /// are more than `MAX`.
    #[must_use]
    pub fn new(mask: u8, items: Vec<T>) -> Option<Self> {
        (items.len() <= MAX && items.iter().all(|i| i.mask() == mask))
            .then_some(Self { mask, items })
    }

    /// The shared mask.
    #[must_use]
    pub const fn mask(&self) -> u8 {
        self.mask
    }

    /// The items.
    #[must_use]
    pub fn items(&self) -> &[T] {
        &self.items
    }
}

impl<T: Masked, const MAX: usize> Encode for MaskedVec<T, MAX> {
    fn encode(&self, out: &mut Vec<u8>) {
        self.mask.encode(out);
        write_len(out, self.items.len());
        for item in &self.items {
            item.encode_body(out);
        }
    }
}

impl<T: Masked, const MAX: usize> Decode for MaskedVec<T, MAX> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let mask = u8::decode(input)?;
        let len = read_len(input, MAX, 1, "masked list")?;
        let mut items = Vec::with_capacity(reserve_for(len, input.len()));
        for _ in 0..len {
            items.push(T::decode_body(mask, input)?);
        }
        Ok(Self { mask, items })
    }
}
