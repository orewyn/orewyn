//! The bytes of a container that another one does not share.

use alloc::sync::Arc;

use super::{Indirect, PalettedContainer, Repr};
use crate::world::bits::BitStorage;
use crate::world::chunk_memory::COUNTERS;

impl PalettedContainer {
    /// The bytes of the palette and the storage, unless `newer` shares them.
    pub(crate) fn bytes_apart(&self, newer: Option<&Self>) -> usize {
        match (&self.repr, newer.map(|n| &n.repr)) {
            (Repr::Indirect(own), Some(Repr::Indirect(new))) if Arc::ptr_eq(own, new) => 0,
            (Repr::Direct(own), Some(Repr::Direct(new))) if Arc::ptr_eq(own, new) => 0,
            (Repr::Single(_), _) => 0,
            (Repr::Indirect(own), _) => {
                let palette = own.palette.capacity() * size_of::<u32>();
                size_of::<Indirect>() + COUNTERS + palette + words(&own.storage)
            }
            (Repr::Direct(own), _) => size_of::<BitStorage>() + COUNTERS + words(own),
        }
    }
}

fn words(storage: &BitStorage) -> usize {
    size_of_val(storage.words())
}
