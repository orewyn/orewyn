//! Reading JSON strictly: every key of an object must be used, so nothing in the
//! data is ignored without notice.

use serde_json::{Map, Value};

use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::{Id, id};

/// An object being read; [`finish`](Fields::finish) rejects the keys nobody took.
pub(crate) struct Fields<'a> {
    map: &'a Map<String, Value>,
    used: Vec<&'a str>,
    pub(crate) at: &'a str,
}

impl<'a> Fields<'a> {
    pub(crate) fn new(value: &'a Value, at: &'a str) -> Result<Self, LootError> {
        let map = value
            .as_object()
            .ok_or_else(|| LootError::invalid(at, format!("expected an object, got {value}")))?;
        Ok(Self {
            map,
            used: Vec::new(),
            at,
        })
    }

    pub(crate) fn take(&mut self, key: &str) -> Option<&'a Value> {
        let (key, value) = self.map.get_key_value(key)?;
        self.used.push(key);
        Some(value)
    }

    pub(crate) fn req(&mut self, key: &str) -> Result<&'a Value, LootError> {
        self.take(key)
            .ok_or_else(|| LootError::invalid(self.at, format!("missing key `{key}`")))
    }

    pub(crate) fn id(&mut self, key: &str) -> Result<Id, LootError> {
        let value = self.req(key)?;
        string(value, self.at).map(id)
    }

    pub(crate) fn flag(&mut self, key: &str, default: bool) -> Result<bool, LootError> {
        Ok(self.optional_flag(key)?.unwrap_or(default))
    }

    pub(crate) fn optional_flag(&mut self, key: &str) -> Result<Option<bool>, LootError> {
        match self.take(key) {
            None => Ok(None),
            // NBT has no boolean: a written value has a 0 or a 1.
            Some(v) => v
                .as_bool()
                .or_else(|| v.as_u64().filter(|n| *n < 2).map(|n| n == 1))
                .map(Some)
                .ok_or_else(|| LootError::invalid(self.at, format!("`{key}` is not a boolean"))),
        }
    }

    pub(crate) fn int(&mut self, key: &str, default: i32) -> Result<i32, LootError> {
        match self.take(key) {
            None => Ok(default),
            Some(v) => int(v, self.at),
        }
    }

    pub(crate) fn finish(self) -> Result<(), LootError> {
        match self.map.keys().find(|k| !self.used.contains(&k.as_str())) {
            Some(key) => Err(LootError::unsupported(self.at, "key", key)),
            None => Ok(()),
        }
    }
}

pub(crate) fn string<'a>(value: &'a Value, at: &str) -> Result<&'a str, LootError> {
    value
        .as_str()
        .ok_or_else(|| LootError::invalid(at, format!("expected a string, got {value}")))
}

pub(crate) fn array<'a>(value: &'a Value, at: &str) -> Result<&'a [Value], LootError> {
    value
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| LootError::invalid(at, format!("expected an array, got {value}")))
}

/// A whole number; vanilla's codecs also accept `2.0`.
pub(crate) fn int(value: &Value, at: &str) -> Result<i32, LootError> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java's intValue truncates, and the cast saturates"
    )]
    let number = value
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .or_else(|| value.as_f64().map(|f| f as i32));
    number.ok_or_else(|| LootError::invalid(at, format!("expected a number, got {value}")))
}

pub(crate) fn float(value: &Value, at: &str) -> Result<f32, LootError> {
    #[expect(clippy::cast_possible_truncation, reason = "vanilla reads a float")]
    let number = value.as_f64().map(|f| f as f32);
    number.ok_or_else(|| LootError::invalid(at, format!("expected a number, got {value}")))
}
