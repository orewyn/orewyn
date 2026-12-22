//! The vanilla predicates that loot conditions hold, limited to the keys the
//! vanilla tables use. Any other key is a load error.

mod entity;
mod item;
mod location;

pub(crate) use entity::{Damage, EntityPredicate};
pub(crate) use item::ItemPredicate;
pub(crate) use location::{BlockPredicate, LocationPredicate};
