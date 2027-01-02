//! Entity predicates, as maps of `minecraft:...` sub-predicates.

use serde_json::Value;

use super::Pred;
use super::compile::{Compiler, field};
use crate::vanilla::progress::{Error, TagKind};

impl Compiler<'_> {
    pub(crate) fn entity(&mut self, v: &Value) -> Result<Pred, Error> {
        self.members(v, |c, key, value| {
            let name = key.strip_prefix("minecraft:").unwrap_or(key);
            Ok(match name {
                "entity_type" => field(&["type"], Pred::Is(c.ids(value, TagKind::EntityType)?)),
                "location" => field(&["location"], c.location(value)?),
                "stepping_on" => field(&["stepping_on"], c.location(value)?),
                "distance" => field(&["distance"], c.ranges(value)?),
                "vehicle" => field(&[name], c.entity(value)?),
                // Holds when one of those who sit there is as asked, as vanilla.
                "passenger" => field(
                    &[name],
                    Pred::Each {
                        parts: vec![c.entity(value)?],
                        distinct: false,
                    },
                ),
                "flags" => field(&[name], c.flags(value)?),
                "equipment" => field(&[name], c.equipment(value)?),
                "components" => field(&[name], c.components(value)?),
                "type_specific/lightning" => c.lightning(value)?,
                "type_specific/player" => c.player(value)?,
                _ => c.unsupported(format!("entity.{name}"), value),
            })
        })
    }

    fn flags(&mut self, v: &Value) -> Result<Pred, Error> {
        self.members(v, |c, flag, value| {
            let want = value
                .as_bool()
                .ok_or_else(|| c.error(format!("flag {flag} is not a boolean")))?;
            Ok(field(&[flag], Pred::Bool(want)))
        })
    }

    fn equipment(&mut self, v: &Value) -> Result<Pred, Error> {
        self.members(v, |c, slot, item| Ok(field(&[slot], c.item(item)?)))
    }

    /// Entity components with a plain value, such as a mob's variant.
    fn components(&mut self, v: &Value) -> Result<Pred, Error> {
        self.members(v, |c, name, value| {
            Ok(match value.as_str() {
                Some(text) => field(&[name], Pred::Text(text.into())),
                None => c.unsupported(format!("entity.components.{name}"), value),
            })
        })
    }

    fn lightning(&mut self, v: &Value) -> Result<Pred, Error> {
        self.members(v, |c, key, value| {
            Ok(match key {
                "blocks_set_on_fire" => field(&[key], c.range(value)?),
                _ => c.unsupported(format!("entity.lightning.{key}"), value),
            })
        })
    }

    fn player(&mut self, v: &Value) -> Result<Pred, Error> {
        self.members(v, |c, key, value| {
            Ok(match key {
                "looking_at" => field(&[key], c.entity(value)?),
                _ => c.unsupported(format!("entity.player.{key}"), value),
            })
        })
    }
}
