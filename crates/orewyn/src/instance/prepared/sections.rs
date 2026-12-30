//! The sections of the file. Only this module can make one, so the list is whole.

use std::marker::PhantomData;

use orewyn_shared::world::BlockRegistry;

use crate::model::item::ItemFiles;
use crate::vanilla::progress::catalogue::Files;

/// A section that holds a `T`.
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
    /// The files under `advancement/`, as compact JSON text.
    ADVANCEMENTS: Files = "advancements";
    /// What items, paintings and trades take from the vanilla files.
    ITEMS: ItemFiles = "items";
}
