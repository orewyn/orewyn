//! Loot-style conditions: `{"type": "minecraft:entity_properties", ...}`.

use serde_json::Value;

use super::Pred;
use super::compile::{Compiler, field};
use crate::vanilla::progress::Error;

impl Compiler<'_> {
    pub(crate) fn condition(&mut self, v: &Value) -> Result<Pred, Error> {
        if let Value::Array(all) = v {
            let parts = all.iter().map(|c| self.condition(c));
            return Ok(Pred::All(parts.collect::<Result<_, _>>()?));
        }
        let map = self.object(v)?;
        let kind = map
            .get("type")
            .or_else(|| map.get("condition"))
            .and_then(Value::as_str)
            .ok_or_else(|| self.error(format!("a condition without a type: {v}")))?;
        let kind = kind.strip_prefix("minecraft:").unwrap_or(kind).to_owned();
        let part = |name: &str| {
            map.get(name)
                .ok_or_else(|| self.error(format!("{kind} has no `{name}`")))
        };
        match kind.as_str() {
            "all_of" => self.terms(part("terms")?).map(Pred::All),
            "any_of" => self.terms(part("terms")?).map(Pred::Any),
            "inverted" => {
                let term = part("term")?;
                Ok(Pred::Not(Box::new(self.condition(term)?)))
            }
            // Only the entity the field names is known to orewyn.
            "entity_properties" if map.get("entity").and_then(Value::as_str) == Some("this") => map
                .get("predicate")
                .map_or(Ok(Pred::All(Vec::new())), |p| self.entity(p)),
            "location_check" => self.location_check(v),
            "match_tool" => {
                let tool = part("predicate")?;
                Ok(field(&["tool"], self.item(tool)?))
            }
            "match_block" => Ok(field(&["block"], self.block(v)?)),
            _ => Ok(self.unsupported(format!("condition.{kind}"), v)),
        }
    }

    fn terms(&mut self, v: &Value) -> Result<Vec<Pred>, Error> {
        v.as_array()
            .ok_or_else(|| self.error("`terms` is not a list"))?
            .iter()
            .map(|t| self.condition(t))
            .collect()
    }

    /// A location predicate, possibly at an offset from the block: the fact for
    /// an offset is the record field `x,y,z`.
    fn location_check(&mut self, v: &Value) -> Result<Pred, Error> {
        let predicate = match v.get("predicate") {
            Some(p) => self.location(p)?,
            None => Pred::All(Vec::new()),
        };
        let offset = ["offsetX", "offsetY", "offsetZ"]
            .map(|k| v.get(k).and_then(Value::as_i64).unwrap_or(0));
        if offset == [0, 0, 0] {
            return Ok(predicate);
        }
        let key = format!("{},{},{}", offset[0], offset[1], offset[2]);
        Ok(field(&[&key], predicate))
    }
}
