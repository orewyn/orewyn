//! Writing NBT payloads: a list keeps the type of its items, also when it is empty.

use alloc::vec::Vec;

use super::{Nbt, NbtCompound, write_string};

crate::writer! {
    Nbt { ByteArray, IntArray, LongArray }
    pub(super) fn id;
    fn payload;
    fn entries(compound: &NbtCompound) = compound.iter();
    string = write_string;
    list(list) = (list.element, &list.items);
}

impl Nbt {
    /// Writes the tag without its type and name.
    pub fn write_payload(&self, out: &mut Vec<u8>) {
        payload(self, out);
    }
}

impl NbtCompound {
    /// Writes the entries and the end tag, without the type and name of the compound.
    pub fn write_payload(&self, out: &mut Vec<u8>) {
        entries(self, out);
    }
}
