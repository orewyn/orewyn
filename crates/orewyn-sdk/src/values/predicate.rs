//! An item predicate, as `clear` takes it: `#planks`, `diamond_sword[damage=3]` or
//! `*[custom_data~{kit:1b}]`.

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::world::tag::{Compound, Tag};

use super::split::namespaced;
use crate::items::Item;

/// Which items a predicate takes.
#[derive(Debug, Clone, PartialEq)]
enum Items {
    Any,
    One(String),
    /// The members of a tag.
    Among(Vec<String>),
}

/// One test of a component, or of the count.
#[derive(Debug, Clone, PartialEq)]
enum Test {
    /// The item has the component.
    Has(String),
    /// The component is this.
    Equals(String, Tag),
    /// The compound component holds at least this.
    Holds(String, Tag),
    /// The count or the damage is within these, both included.
    Count(i64, i64),
    Damage(i64, i64),
}

/// An item predicate, made by [`Ctx::parse_item_predicate`](crate::Ctx).
#[derive(Debug, Clone, PartialEq)]
pub struct ItemPredicate {
    items: Items,
    /// All groups must hold. A group holds when one of its alternatives holds, or when a negated
    /// alternative does not hold.
    tests: Vec<Vec<(bool, Test)>>,
}

/// Whether `held` has everything that `wanted` has.
fn holds(held: &Tag, wanted: &Tag) -> bool {
    match (held, wanted) {
        (Tag::Compound(held), Tag::Compound(wanted)) => wanted
            .iter()
            .all(|(k, v)| held.get(k).is_some_and(|h| holds(h, v))),
        (Tag::List(held), Tag::List(wanted)) => {
            wanted.iter().all(|v| held.iter().any(|h| holds(h, v)))
        }
        (held, wanted) => held == wanted,
    }
}

impl Test {
    fn holds(&self, item: &Item) -> bool {
        let within = |v: i64, low: i64, high: i64| v >= low && v <= high;
        match self {
            Self::Has(id) => id == "minecraft:damage" || item.get(id).is_some(),
            Self::Equals(id, value) => item.get(id) == Some(value),
            Self::Holds(id, value) => item.get(id).is_some_and(|held| holds(held, value)),
            Self::Count(low, high) => within(item.amount().into(), *low, *high),
            Self::Damage(low, high) => within(item.used_durability().into(), *low, *high),
        }
    }
}

impl ItemPredicate {
    /// Whether the item passes. Only the components that differ from the item's defaults
    /// are seen.
    #[must_use]
    pub fn matches(&self, item: &Item) -> bool {
        let named = match &self.items {
            Items::Any => true,
            Items::One(id) => item.is(id),
            Items::Among(ids) => ids.iter().any(|id| item.is(id)),
        };
        named
            && self
                .tests
                .iter()
                .all(|any| any.iter().any(|(not, t)| t.holds(item) != *not))
    }
}

/// `N` or `{min:a,max:b}`, either end left out.
fn range(value: &Tag) -> Option<(i64, i64)> {
    let whole = |v: &Tag| match v {
        Tag::Int(v) => Some(i64::from(*v)),
        _ => None,
    };
    match value {
        Tag::Compound(c) => {
            let end = |c: &Compound, key, or| c.get(key).map_or(Some(or), whole);
            Some((end(c, "min", i64::MIN)?, end(c, "max", i64::MAX)?))
        }
        one => whole(one).map(|v| (v, v)),
    }
}

/// The test of `name`, `name=value` or `name~value`, where `value` reads SNBT.
fn test(name: &str, mark: Option<(char, Tag)>) -> Option<Test> {
    Some(match (name, mark) {
        ("count", Some((_, value))) => {
            let (low, high) = range(&value)?;
            Test::Count(low, high)
        }
        ("minecraft:damage", Some(('=', value))) => {
            let (low, high) = range(&value)?;
            Test::Damage(low, high)
        }
        ("minecraft:damage", Some(('~', Tag::Compound(c)))) => {
            let (low, high) = range(c.get("damage").filter(|_| c.len() == 1)?)?;
            Test::Damage(low, high)
        }
        ("minecraft:custom_data", Some(('~', value))) => Test::Holds(name.into(), value),
        // `ponytail:` vanilla's other sub-predicates are refused. Upgrade path: a test each.
        ("count", None) | (_, Some(('~', _))) => return None,
        (_, Some((_, value))) => Test::Equals(name.into(), value),
        (_, None) => Test::Has(name.into()),
    })
}

mod parse {
    use alloc::vec::Vec;

    use super::{ItemPredicate, Items, Test, namespaced, test};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::values::split::{bracketed, split};

    impl Ctx {
        /// The predicate that `text` writes: an argument of the kind `item_predicate`. Of
        /// the sub-predicates after `~`, those of `count`, `damage` (its `damage` only) and
        /// `custom_data` are read. Needs `host:registry/read`.
        ///
        /// # Errors
        ///
        /// No such item or tag, the text does not read, or the permission is missing.
        pub fn parse_item_predicate(&mut self, text: &str) -> Result<ItemPredicate, Error> {
            let bad = || Error::new(alloc::format!("not an item predicate: {text}"));
            let (head, inside) = bracketed(text, '[', ']').ok_or_else(bad)?;
            let items = match head.strip_prefix('#') {
                _ if head == "*" => Items::Any,
                Some(tag) => Items::Among(self.item_tag(tag)?),
                None => {
                    self.item_properties(head)?;
                    Items::One(head.into())
                }
            };
            let mut tests = Vec::new();
            for all in split(inside.unwrap_or_default(), ',') {
                if all.trim().is_empty() {
                    continue;
                }
                let any = split(all, '|').into_iter();
                tests.push(
                    any.map(|one| self.item_test(one.trim())?.ok_or_else(bad))
                        .collect::<Result<_, _>>()?,
                );
            }
            Ok(ItemPredicate { items, tests })
        }

        fn item_test(&mut self, text: &str) -> Result<Option<(bool, Test)>, Error> {
            let (not, text) = text.strip_prefix('!').map_or((false, text), |t| (true, t));
            let at = text.find(['=', '~']);
            let (name, mark) = match at {
                None => (text, None),
                Some(at) => {
                    let mark = if text[at..].starts_with('~') {
                        '~'
                    } else {
                        '='
                    };
                    let value = self.parse_snbt(text[at + 1..].trim())?;
                    (&text[..at], Some((mark, value)))
                }
            };
            let name = match name.trim() {
                "count" => "count".into(),
                name => namespaced(name),
            };
            Ok(test(&name, mark).map(|t| (not, t)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(items: Items, tests: Vec<Vec<(bool, Test)>>) -> ItemPredicate {
        ItemPredicate { items, tests }
    }

    #[test]
    fn a_predicate_takes_what_passes_every_test() {
        let sword = Item::new("minecraft:diamond_sword").damage(3);
        let damage = test("minecraft:damage", Some(('=', Tag::Int(3))));
        let damaged = damage.map(|t| (false, t));
        let one = of(
            Items::One("diamond_sword".into()),
            alloc::vec![damaged.into_iter().collect()],
        );
        assert!(one.matches(&sword));
        assert!(!one.matches(&Item::new("diamond_sword")));
        let few = of(
            Items::Any,
            alloc::vec![alloc::vec![(true, Test::Count(2, 64))]],
        );
        assert!(few.matches(&sword));
        assert!(test("minecraft:enchantments", Some(('~', Tag::Int(1)))).is_none());
    }
}
