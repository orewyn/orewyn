//! Entity predicates, as maps of `minecraft:...` sub-predicates.

use serde_json::Value;

use super::Pred;
use super::compile::{Compiler, field};
use crate::vanilla::progress::{Error, TagKind};

impl Compiler<'_> {
    pub(crate) fn entity(&mut self, v: &Value) -> Result<Pred, Error> {
        let mut parts = Vec::new();
        for (key, value) in self.object(v)? {
            let name = key.strip_prefix("minecraft:").unwrap_or(key);
            parts.push(match name {
                "entity_type" => field(&["type"], Pred::Is(self.ids(value, TagKind::EntityType)?)),
                "location" => field(&["location"], self.location(value)?),
                "stepping_on" => field(&["stepping_on"], self.location(value)?),
                "distance" => field(&["distance"], self.ranges(value)?),
                "vehicle" | "passenger" => field(&[name], self.entity(value)?),
                "flags" => field(&[name], self.flags(value)?),
                "equipment" => field(&[name], self.equipment(value)?),
                "components" => field(&[name], self.components(value)?),
                "type_specific/lightning" => self.lightning(value)?,
                "type_specific/player" => self.player(value)?,
                _ => self.unsupported(format!("entity.{name}"), value),
            });
        }
        Ok(Pred::All(parts))
    }

    fn flags(&mut self, v: &Value) -> Result<Pred, Error> {
        let mut parts = Vec::new();
        for (flag, value) in self.object(v)? {
            let want = value
                .as_bool()
                .ok_or_else(|| self.error(format!("flag {flag} is not a boolean")))?;
            parts.push(field(&[flag], Pred::Bool(want)));
        }
        Ok(Pred::All(parts))
    }

    fn equipment(&mut self, v: &Value) -> Result<Pred, Error> {
        let mut parts = Vec::new();
        for (slot, item) in self.object(v)? {
            parts.push(field(&[slot], self.item(item)?));
        }
        Ok(Pred::All(parts))
    }

    /// Entity components with a plain value, such as a mob's variant.
    fn components(&mut self, v: &Value) -> Result<Pred, Error> {
        let mut parts = Vec::new();
        for (name, value) in self.object(v)? {
            parts.push(match value.as_str() {
                Some(text) => field(&[name], Pred::Text(text.into())),
                None => self.unsupported(format!("entity.components.{name}"), value),
            });
        }
        Ok(Pred::All(parts))
    }

    fn lightning(&mut self, v: &Value) -> Result<Pred, Error> {
        let mut parts = Vec::new();
        for (key, value) in self.object(v)? {
            parts.push(match key.as_str() {
                "blocks_set_on_fire" => field(&[key], self.range(value)?),
                _ => self.unsupported(format!("entity.lightning.{key}"), value),
            });
        }
        Ok(Pred::All(parts))
    }

    fn player(&mut self, v: &Value) -> Result<Pred, Error> {
        let mut parts = Vec::new();
        for (key, value) in self.object(v)? {
            parts.push(match key.as_str() {
                "looking_at" => field(&[key], self.entity(value)?),
                _ => self.unsupported(format!("entity.player.{key}"), value),
            });
        }
        Ok(Pred::All(parts))
    }
}
