//! Packed integer storage, as vanilla's `SimpleBitStorage`: values do not
//! cross a 64 bit word, so a word holds `64 / bits` values.

use crate::world::error::WorldError;
use crate::world::prelude::*;

/// A fixed number of unsigned values, each `bits` wide, packed into words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitStorage {
    bits: u8,
    size: usize,
    per_word: usize,
    /// `2^64 / per_word`, rounded up: see [`BitStorage::place`].
    inverse: u64,
    words: Vec<u64>,
}

impl BitStorage {
    /// Storage for `size` values of `bits` bits each, all zero. `bits` is 1 to 32.
    #[must_use]
    pub fn new(bits: u8, size: usize) -> Self {
        let bits = bits.clamp(1, 32);
        let per_word = 64 / usize::from(bits);
        Self {
            bits,
            size,
            per_word,
            inverse: inverse(per_word),
            words: vec![0; size.div_ceil(per_word)],
        }
    }

    /// Storage over words that were read from disk or the wire.
    ///
    /// # Errors
    ///
    /// Fails if `bits` is not 1 to 32 or the word count is wrong.
    pub fn from_words(bits: u8, size: usize, words: Vec<u64>) -> Result<Self, WorldError> {
        if !(1..=32).contains(&bits) {
            return Err(WorldError::Invalid(format!("{bits} bits per entry")));
        }
        let per_word = 64 / usize::from(bits);
        if words.len() != size.div_ceil(per_word) {
            return Err(WorldError::Invalid(format!(
                "{} words for {size} entries of {bits} bits",
                words.len()
            )));
        }
        Ok(Self {
            bits,
            size,
            per_word,
            inverse: inverse(per_word),
            words,
        })
    }

    /// Bits for each value.
    #[must_use]
    pub fn bits(&self) -> u8 {
        self.bits
    }

    /// The number of values.
    #[must_use]
    pub fn len(&self) -> usize {
        self.size
    }

    /// Whether there are no values.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// The packed words, as they go on the wire and to disk.
    #[must_use]
    pub fn words(&self) -> &[u64] {
        &self.words
    }

    /// Every value in order. This is faster than [`Self::get`] for each index, which divides.
    pub fn values(&self) -> impl Iterator<Item = u32> + '_ {
        let (bits, mask) = (u32::from(self.bits), self.mask());
        let in_word = move |word: u64| {
            (0..64 / bits).map(move |n| u32::try_from((word >> (n * bits)) & mask).unwrap_or(0))
        };
        self.words
            .iter()
            .flat_map(move |word| in_word(*word))
            .take(self.size)
    }

    fn mask(&self) -> u64 {
        (1u64 << self.bits) - 1
    }

    /// The word that holds the value at `index`, and the shift of the value in it.
    ///
    /// A division takes longer than the rest of a read. It is a multiplication by the inverse
    /// here, which is exact for an `index` below 2^32. A storage has far fewer values.
    #[expect(clippy::inline_always, reason = "every block read goes through here")]
    #[inline(always)]
    fn place(&self, index: usize) -> (usize, usize) {
        let product = u128::from(self.inverse) * index as u128;
        let word = usize::try_from(product >> 64).unwrap_or(usize::MAX);
        let value = index.wrapping_sub(word.wrapping_mul(self.per_word));
        (word, value * usize::from(self.bits))
    }

    /// The value at `index`, or 0 outside the storage.
    #[must_use]
    #[expect(clippy::inline_always, reason = "every block read goes through here")]
    #[inline(always)]
    pub fn get(&self, index: usize) -> u32 {
        if index >= self.size {
            return 0;
        }
        let (at, shift) = self.place(index);
        let word = self.words.get(at).copied().unwrap_or(0);
        // The mask has at most 32 bits, so the cut changes nothing and costs no check.
        u32::try_from((word >> shift) & self.mask() & u64::from(u32::MAX)).unwrap_or(0)
    }

    /// Stores `value` (cut to `bits` bits) at `index`. Outside the storage it does nothing.
    pub fn set(&mut self, index: usize, value: u32) {
        if index >= self.size {
            return;
        }
        let (at, shift) = self.place(index);
        let mask = self.mask();
        if let Some(word) = self.words.get_mut(at) {
            *word = (*word & !(mask << shift)) | ((u64::from(value) & mask) << shift);
        }
    }

    /// A storage of `values`, each cut to `bits` bits: the same as [`Self::set`] for every
    /// index of a new storage, a word at a time.
    #[must_use]
    pub fn packed(bits: u8, values: &[u32]) -> Self {
        let mut storage = Self::new(bits, values.len());
        let (width, mask) = (usize::from(storage.bits), storage.mask());
        for (word, chunk) in storage
            .words
            .iter_mut()
            .zip(values.chunks(storage.per_word))
        {
            for (i, value) in chunk.iter().enumerate() {
                *word |= (u64::from(*value) & mask) << (i * width);
            }
        }
        storage
    }
}

/// The [`BitStorage::inverse`] of a number of values in a word, which is 2 or more.
fn inverse(per_word: usize) -> u64 {
    u64::MAX / per_word as u64 + 1
}

/// Unpacks `out.len()` values of `bits` bits each from words packed as [`BitStorage`] packs
/// them. It reads a word at a time, so it is much faster than [`BitStorage::get`] for every index.
/// Values past the words stay as they are.
pub fn unpack(bits: u8, words: &[u64], out: &mut [u32]) {
    let bits = bits.clamp(1, 32);
    let mask = (1u64 << bits) - 1;
    for (values, &word) in out.chunks_mut(64 / usize::from(bits)).zip(words) {
        let mut word = word;
        for value in values {
            // The mask is at most 32 bits, so the value fits.
            *value = u32::try_from(word & mask).unwrap_or(0);
            word >>= bits;
        }
    }
}

/// Packs `values` as [`BitStorage`] does, `bits` bits each. Values are cut to `bits` bits.
#[must_use]
pub fn pack(bits: u8, values: &[u32]) -> Vec<u64> {
    let bits = bits.clamp(1, 32);
    let mask = (1u64 << bits) - 1;
    values
        .chunks(64 / usize::from(bits))
        .map(|chunk| {
            chunk
                .iter()
                .rev()
                .fold(0, |word, &v| (word << bits) | (u64::from(v) & mask))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn places_match_the_division_for_every_width() {
        for bits in 1..=32 {
            let storage = BitStorage::new(bits, 0);
            let per_word = 64 / usize::from(bits);
            for index in (0..70_000).chain([u32::MAX as usize]) {
                let shift = (index % per_word) * usize::from(bits);
                assert_eq!(storage.place(index), (index / per_word, shift));
            }
        }
    }

    proptest! {
        /// The bulk forms agree with reading and writing one value at a time.
        #[test]
        fn bulk_forms_match_single_values(bits in 1u8..=32, values in proptest::collection::vec(any::<u32>(), 0..300)) {
            let mut storage = BitStorage::new(bits, values.len());
            for (i, v) in values.iter().enumerate() {
                storage.set(i, *v);
            }
            let words = pack(bits, &values);
            prop_assert_eq!(&words, &storage.words().to_vec());
            let mut out = vec![0; values.len()];
            unpack(bits, &words, &mut out);
            for (i, v) in out.iter().enumerate() {
                prop_assert_eq!(*v, storage.get(i));
            }
        }
    }
}
