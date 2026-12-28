//! The byte form of a struct whose fields have one: each field in the order given.

macro_rules! records {
    ($($t:ident { $($field:ident),* })*) => {$(
        impl $crate::world::db::Wire for $t {
            fn put(&self, out: &mut alloc::vec::Vec<u8>) {
                $($crate::world::db::Wire::put(&self.$field, out);)*
            }
            fn take(input: &mut &[u8]) -> Option<Self> {
                Some(Self { $($field: $crate::world::db::Wire::take(input)?),* })
            }
        }
    )*};
}
pub(crate) use records;
