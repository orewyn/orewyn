//! An item predicate as vanilla's commands write it, such as `#planks`,
//! `diamond_sword[damage=3]` or `*[enchantments~[{levels:{min:3}}]]`. It reads the item's
//! effective components: the defaults of the item with the changes of the stack
//! ([ADR-0799](../../../../../docs/adr/ADR-0799-the-instance-reads-and-matches-items.md)).

mod collection;
mod parse;
mod sets;
mod sub;
#[cfg(test)]
mod tests;
mod view;

use crate::wire::{Nbt, NbtCompound};

use super::ComponentRefusal;

pub use view::ItemView;

/// What a predicate needs to know of the instance's data. Names are full IDs.
pub trait PredicateData {
    /// Whether there is an entry of this name, such as of `enchantment` or `item`.
    fn exists(&self, registry: &str, name: &str) -> bool;

    /// The members of a tag; `None` where there is no such tag.
    fn tag(&self, registry: &str, tag: &str) -> Option<Vec<String>>;

    /// The default components of an item, in their stored form.
    fn defaults(&self, item: &str) -> Option<NbtCompound>;

    /// The stored form of a component's value, however a command wrote it.
    ///
    /// # Errors
    ///
    /// There is no such component, or the value is not one of it.
    fn component(&self, name: &str, value: &Nbt) -> Result<Nbt, ComponentRefusal>;

    /// The effects of a potion, each as a stored effect instance.
    fn potion_effects(&self, potion: &str) -> Vec<Nbt>;
}

/// One test of an item.
#[derive(Debug, Clone, PartialEq)]
enum Test {
    /// The item has the component.
    Has(String),
    /// The component is this, in its stored form.
    Is(String, Nbt),
    /// The count is within the range.
    Count(collection::Ints),
    /// Always passes: `count` without a value.
    Any,
    /// A sub-predicate after `~`.
    Sub(sub::Sub),
}

/// A predicate, ready to match.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemPredicate {
    /// The items it takes; `None` for any.
    items: Option<Vec<String>>,
    /// All groups must hold. A group holds when one of its alternatives holds, or when a
    /// negated alternative does not hold.
    tests: Vec<Vec<(bool, Test)>>,
}

impl ItemPredicate {
    /// The predicate that `text` writes.
    ///
    /// # Errors
    ///
    /// What is wrong with the text.
    pub fn parse(text: &str, data: &dyn PredicateData) -> Result<Self, String> {
        parse::predicate(text, data)
    }

    /// Whether the item passes.
    #[must_use]
    pub fn matches(&self, item: &ItemView, data: &dyn PredicateData) -> bool {
        self.items
            .as_ref()
            .is_none_or(|items| items.contains(&item.id))
            && self
                .tests
                .iter()
                .all(|any| any.iter().any(|(not, t)| t.holds(item, data) != *not))
    }
}

impl Test {
    fn holds(&self, item: &ItemView, data: &dyn PredicateData) -> bool {
        match self {
            Self::Has(name) => item.component(name).is_some(),
            Self::Is(name, want) => item.component(name).is_some_and(|c| view::same(c, want)),
            Self::Count(range) => range.holds(item.count),
            Self::Any => true,
            Self::Sub(sub) => sub.holds(item, data),
        }
    }
}
