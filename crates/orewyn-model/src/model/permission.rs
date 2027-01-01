//! The operator level that a named permission needs.

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

/// The level of a permission that has none: no operator level reaches it.
pub const NO_LEVEL: u8 = 5;

/// The greatest operator level.
const MAX_LEVEL: i64 = 4;

/// The level that a manifest or the config gives a permission: an operator level from 0 to
/// 4, or `false` for none ([`NO_LEVEL`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionLevel(pub u8);

impl PermissionLevel {
    /// No operator level.
    pub const NONE: Self = Self(NO_LEVEL);
}

impl<'de> Deserialize<'de> for PermissionLevel {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_any(Visitor)
    }
}

impl Serialize for PermissionLevel {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            NO_LEVEL => to.serialize_bool(false),
            level => to.serialize_u8(level),
        }
    }
}

struct Visitor;

impl de::Visitor<'_> for Visitor {
    type Value = PermissionLevel;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a level is 0 to 4, or false")
    }

    fn visit_bool<E: de::Error>(self, level: bool) -> Result<Self::Value, E> {
        if level {
            return Err(E::invalid_value(de::Unexpected::Bool(level), &self));
        }
        Ok(PermissionLevel::NONE)
    }

    fn visit_i64<E: de::Error>(self, level: i64) -> Result<Self::Value, E> {
        u8::try_from(level)
            .ok()
            .filter(|_| level <= MAX_LEVEL)
            .map(PermissionLevel)
            .ok_or_else(|| E::invalid_value(de::Unexpected::Signed(level), &self))
    }

    fn visit_u64<E: de::Error>(self, level: u64) -> Result<Self::Value, E> {
        self.visit_i64(i64::try_from(level).unwrap_or(i64::MAX))
    }
}
