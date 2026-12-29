//! The sections of the file. Only this module can make one, so the list is whole.

use std::marker::PhantomData;

use orewyn_shared::world::BlockRegistry;

/// A section that holds a `T`.
#[derive(Clone, Copy)]
pub(crate) struct Section<T> {
    pub(super) name: &'static str,
    table: PhantomData<fn() -> T>,
}

macro_rules! sections {
    ($($(#[$doc:meta])* $id:ident: $table:ty = $name:literal;)+) => {
        $($(#[$doc])* pub(crate) const $id: Section<$table> = Section {
            name: $name,
            table: PhantomData,
        };)+

        /// The type of each section.
        #[cfg(test)]
        pub(super) fn types() -> Vec<&'static str> {
            vec![$(std::any::type_name::<$table>()),+]
        }
    };
}

sections! {
    /// The block states of `reports/blocks.json`.
    BLOCKS: BlockRegistry = "blocks";
}
