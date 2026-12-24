use std::collections::BTreeSet;

use serde_json::{Map, Value};

use super::Pred;
use crate::vanilla::progress::trigger::{Field, Kind};
use crate::vanilla::progress::{Error, Id, TagKind, Tags};

/// Turns condition JSON into [`Pred`]s, noting what it cannot check.
pub(crate) struct Compiler<'a> {
    pub tags: &'a Tags,
    /// The advancement and criterion, for errors.
    pub context: &'a str,
    /// The unsupported parts met so far.
    pub unsupported: &'a mut BTreeSet<String>,
}

/// Wraps `pred` so that it applies to the fact at `path`.
pub(crate) fn field(path: &[&str], pred: Pred) -> Pred {
    path.iter()
        .rev()
        .fold(pred, |p, key| Pred::Field((*key).into(), Box::new(p)))
}

impl Compiler<'_> {
    pub(crate) fn error(&self, reason: impl Into<String>) -> Error {
        Error::invalid(self.context, reason)
    }

    pub(crate) fn unsupported(&mut self, part: String, raw: &Value) -> Pred {
        self.unsupported.insert(part.clone());
        Pred::Unsupported {
            part: part.into(),
            raw: raw.clone(),
        }
    }

    pub(crate) fn object<'v>(&self, v: &'v Value) -> Result<&'v Map<String, Value>, Error> {
        v.as_object()
            .ok_or_else(|| self.error(format!("expected an object, got {v}")))
    }

    fn list<'v>(&self, v: &'v Value) -> Result<&'v [Value], Error> {
        v.as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| self.error(format!("expected a list, got {v}")))
    }

    /// Compiles one condition field of a trigger.
    pub(crate) fn condition_field(&mut self, spec: &Field, v: &Value) -> Result<Pred, Error> {
        let pred = match spec.kind {
            Kind::Item => self.item(v)?,
            Kind::Inventory => Pred::Inventory(self.items(v)?),
            Kind::DistinctItems => Pred::Each {
                parts: self.items(v)?,
                distinct: true,
            },
            Kind::Condition => self.condition(v)?,
            Kind::DistinctConditions | Kind::Conditions => Pred::Each {
                parts: self
                    .list(v)?
                    .iter()
                    .map(|c| self.condition(c))
                    .collect::<Result<_, _>>()?,
                distinct: spec.kind == Kind::DistinctConditions,
            },
            Kind::Ids(kind) => Pred::Is(self.ids(v, kind)?),
            Kind::State => self.state(v)?,
            Kind::Range => self.range(v)?,
            Kind::Distance | Kind::Slots => self.ranges(v)?,
            Kind::Location => self.location(v)?,
            Kind::Damage => self.damage(v)?,
            Kind::DamageSource => self.damage_source(v)?,
            Kind::Effects => self.effects(v)?,
        };
        Ok(field(spec.fact, pred))
    }

    fn items(&mut self, v: &Value) -> Result<Vec<Pred>, Error> {
        self.list(v)?.iter().map(|i| self.item(i)).collect()
    }

    /// An item predicate: `items`, `count`; components are not modelled yet.
    pub(crate) fn item(&mut self, v: &Value) -> Result<Pred, Error> {
        let mut parts = Vec::new();
        for (key, value) in self.object(v)? {
            parts.push(match key.as_str() {
                "items" => field(&["id"], Pred::Is(self.ids(value, TagKind::Item)?)),
                "count" => field(&["count"], self.range(value)?),
                "predicates" | "components" => {
                    let names: Vec<String> = self.object(value)?.keys().cloned().collect();
                    let parts = names
                        .iter()
                        .map(|n| self.unsupported(format!("item.{key}.{n}"), &value[n]));
                    Pred::All(parts.collect())
                }
                _ => self.unsupported(format!("item.{key}"), value),
            });
        }
        Ok(Pred::All(parts))
    }

    /// One identifier, a `#tag`, or a list of them.
    pub(crate) fn ids(&mut self, v: &Value, kind: TagKind) -> Result<BTreeSet<Id>, Error> {
        let values = match v {
            Value::Array(list) => list.as_slice(),
            one => std::slice::from_ref(one),
        };
        let mut out = BTreeSet::new();
        for value in values {
            let text = value
                .as_str()
                .ok_or_else(|| self.error(format!("expected an identifier, got {value}")))?;
            match text.strip_prefix('#') {
                Some(tag) => match self.tags.get(kind, &Id::parse(tag)?) {
                    Some(members) => out.extend(members.iter().cloned()),
                    None => return Err(self.error(format!("unknown tag {text}"))),
                },
                None => {
                    out.insert(Id::parse(text)?);
                }
            }
        }
        Ok(out)
    }

    /// A number, or an object with `min` and `max`.
    pub(crate) fn range(&self, v: &Value) -> Result<Pred, Error> {
        let (min, max) = match v {
            Value::Object(map) => (
                map.get("min").and_then(Value::as_f64),
                map.get("max").and_then(Value::as_f64),
            ),
            _ => (v.as_f64(), v.as_f64()),
        };
        if min.is_none() && max.is_none() {
            return Err(self.error(format!("not a range: {v}")));
        }
        Ok(Pred::Range { min, max })
    }

    /// An object whose values are all ranges over fields of the same names.
    pub(crate) fn ranges(&mut self, v: &Value) -> Result<Pred, Error> {
        let parts = self
            .object(v)?
            .iter()
            .map(|(k, r)| Ok(field(&[k], self.range(r)?)));
        Ok(Pred::All(parts.collect::<Result<_, Error>>()?))
    }

    fn effects(&mut self, v: &Value) -> Result<Pred, Error> {
        let mut parts = Vec::new();
        for (effect, wanted) in self.object(v)? {
            let inner = self.ranges(wanted)?;
            let key = Id::parse(effect)?;
            parts.push(Pred::Key(key.as_str().into(), Box::new(inner)));
        }
        Ok(Pred::All(parts))
    }
}
