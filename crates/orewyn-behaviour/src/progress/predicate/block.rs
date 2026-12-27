//! Block, location, distance and damage predicates.

use serde_json::Value;

use super::Pred;
use super::compile::{Compiler, field};
use crate::vanilla::progress::{Error, TagKind};

impl Compiler<'_> {
    /// `blocks` and `state` against a record with `id` and `state`.
    pub(crate) fn block(&mut self, v: &Value) -> Result<Pred, Error> {
        let mut parts = Vec::new();
        for (key, value) in self.object(v)? {
            parts.push(match key.as_str() {
                "type" | "condition" => continue,
                "blocks" => field(&["id"], Pred::Is(self.ids(value, TagKind::Block)?)),
                "state" => field(&["state"], self.state(value)?),
                _ => self.unsupported(format!("block.{key}"), value),
            });
        }
        Ok(Pred::All(parts))
    }

    pub(crate) fn state(&mut self, v: &Value) -> Result<Pred, Error> {
        let mut parts = Vec::new();
        for (property, value) in self.object(v)? {
            parts.push(match value.as_str() {
                Some(text) => field(&[property], Pred::Text(text.into())),
                None => self.unsupported(format!("state.range.{property}"), value),
            });
        }
        Ok(Pred::All(parts))
    }

    pub(crate) fn location(&mut self, v: &Value) -> Result<Pred, Error> {
        let mut parts = Vec::new();
        for (key, value) in self.object(v)? {
            parts.push(match key.as_str() {
                "position" => field(&["position"], self.ranges(value)?),
                "biomes" => field(&["biome"], Pred::Is(self.ids(value, TagKind::Biome)?)),
                "structures" => field(
                    &["structures"],
                    Pred::Holds(self.ids(value, TagKind::None)?),
                ),
                "dimension" => field(&["dimension"], Pred::Is(self.ids(value, TagKind::None)?)),
                "block" => field(&["block"], self.block(value)?),
                "smokey" => match value.as_bool() {
                    Some(b) => field(&["smokey"], Pred::Bool(b)),
                    None => return Err(self.error("`smokey` is not a boolean")),
                },
                _ => self.unsupported(format!("location.{key}"), value),
            });
        }
        Ok(Pred::All(parts))
    }

    pub(crate) fn damage(&mut self, v: &Value) -> Result<Pred, Error> {
        let mut parts = Vec::new();
        for (key, value) in self.object(v)? {
            parts.push(match key.as_str() {
                "dealt" | "taken" => field(&[key], self.range(value)?),
                "blocked" => match value.as_bool() {
                    Some(b) => field(&[key], Pred::Bool(b)),
                    None => return Err(self.error("`blocked` is not a boolean")),
                },
                "source_entity" => field(&[key], self.entity(value)?),
                "type" => field(&[key], self.damage_source(value)?),
                _ => self.unsupported(format!("damage.{key}"), value),
            });
        }
        Ok(Pred::All(parts))
    }

    /// Tags of the damage type (`id`) and the entities behind it.
    pub(crate) fn damage_source(&mut self, v: &Value) -> Result<Pred, Error> {
        let mut parts = Vec::new();
        for (key, value) in self.object(v)? {
            match key.as_str() {
                "tags" => {
                    let tags = value
                        .as_array()
                        .ok_or_else(|| self.error("`tags` is not a list"))?;
                    for tag in tags {
                        parts.push(self.damage_tag(tag)?);
                    }
                }
                "direct_entity" | "source_entity" => {
                    parts.push(field(&[key], self.entity(value)?));
                }
                _ => parts.push(self.unsupported(format!("damage_source.{key}"), value)),
            }
        }
        Ok(Pred::All(parts))
    }

    fn damage_tag(&mut self, v: &Value) -> Result<Pred, Error> {
        let (Some(id), Some(expected)) = (
            v.get("id").and_then(Value::as_str),
            v.get("expected").and_then(Value::as_bool),
        ) else {
            return Err(self.error(format!("not a damage tag test: {v}")));
        };
        let tag = Value::from(format!("#{}", id.trim_start_matches('#')));
        let is = field(&["id"], Pred::Is(self.ids(&tag, TagKind::DamageType)?));
        Ok(if expected {
            is
        } else {
            Pred::Not(Box::new(is))
        })
    }
}
