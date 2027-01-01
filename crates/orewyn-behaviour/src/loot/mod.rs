//! The vanilla loot table engine ([loot](../../../docs/design/loot.md)).
//!
//! [`LootTables::load`] reads every table of `data/vanilla/<version>/`, and a
//! [`Roller`] turns one table, a [`LootContext`] and a random source into item
//! stacks in the order the Java server produces them. The crate knows nothing
//! about plugins, the kernel or the protocol.

mod book;
mod budget;
mod compute;
mod condition;
mod context;
mod data;
mod edit;
mod entry;
mod environment;
mod error;
mod experience;
mod files;
mod fill;
mod function;
mod item;
mod json;
mod named;
mod number;
mod parse;
mod predicate;
mod random;
mod roll;
mod tables;

pub use book::Book;
pub use context::{BlockState, Entity, LootContext, LootWorld};
pub use data::{Items, LootData};
pub use entry::LootTable;
pub use error::LootError;
pub use files::LootFiles;
pub use fill::fill;
pub use item::{Components, Id, ItemStack, id};
pub use random::{LootRandom, RandomSequences};
pub use roll::Roller;
pub use tables::LootTables;

#[cfg(test)]
mod tests;
