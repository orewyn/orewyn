//! Item predicates. An item is a record with `id`, `count` and `components`, its stored
//! components by full name.

use serde_json::Value;

use super::compile::{Compiler, field};
use super::{ComponentTest, Pred};
use crate::vanilla::progress::{Error, TagKind};

impl Compiler<'_> {
    /// An item predicate: `items`, `count`, `components` and `predicates`.
    pub(crate) fn item(&mut self, v: &Value) -> Result<Pred, Error> {
        self.members(v, |c, key, value| {
            Ok(match key {
                "items" => field(&["id"], Pred::Is(c.ids(value, TagKind::Item)?)),
                "count" => field(&["count"], c.range(value)?),
                "components" => c.members(value, |c, name, want| Ok(c.exact(name, want)))?,
                "predicates" => c.members(value, Self::sub_predicate)?,
                _ => c.unsupported(format!("item.{key}"), value),
            })
        })
    }

    /// The component is exactly this. Only the components whose stored form is the one
    /// that a predicate writes are read.
    fn exact(&mut self, name: &str, want: &Value) -> Pred {
        match name {
            "minecraft:damage" | "minecraft:item_name" | "minecraft:banner_patterns" => {
                component(name, Pred::Component(ComponentTest::Equals(want.clone())))
            }
            _ => self.unsupported(format!("item.components.{name}"), want),
        }
    }

    fn sub_predicate(&mut self, name: &str, value: &Value) -> Result<Pred, Error> {
        match name {
            "minecraft:enchantments" => {
                let wanted = value
                    .as_array()
                    .ok_or_else(|| self.error("`enchantments` is not a list"))?;
                let parts = wanted
                    .iter()
                    .map(|w| Ok(component(name, self.enchanted(w)?)));
                Ok(Pred::All(parts.collect::<Result<_, Error>>()?))
            }
            // Which songs it may be is not read.
            "minecraft:jukebox_playable" if self.object(value)?.is_empty() => {
                Ok(component(name, Pred::All(Vec::new())))
            }
            _ => Ok(self.unsupported(format!("item.predicates.{name}"), value)),
        }
    }

    fn enchanted(&mut self, v: &Value) -> Result<Pred, Error> {
        let ids = self.object(v)?.get("enchantments");
        let ids = ids
            .map(|ids| self.ids(ids, TagKind::Enchantment))
            .transpose()?;
        let (min, max) = match v.get("levels").map(|l| self.range(l)).transpose()? {
            Some(Pred::Range { min, max }) => (min, max),
            _ => (None, None),
        };
        Ok(Pred::Component(ComponentTest::Enchanted { ids, min, max }))
    }
}

/// The item has the component of this name and it passes `test`.
fn component(name: &str, test: Pred) -> Pred {
    field(&["components"], Pred::Key(name.into(), Box::new(test)))
}
