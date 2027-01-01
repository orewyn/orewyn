//! One entry of the `[named-permissions]` table.

use serde::Deserialize;
use serde::de::{self, value::MapAccessDeserializer};

use crate::model::permission::PermissionLevel;

/// A named permission that a plugin declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedPermission {
    /// The operator level that has it by default, or
    /// [`NO_LEVEL`](crate::model::permission::NO_LEVEL).
    pub level: u8,
    /// One line about it, which a permission plugin can show.
    pub description: String,
}

impl NamedPermission {
    /// One with a level and no description.
    #[must_use]
    pub const fn of_level(level: u8) -> Self {
        Self {
            level,
            description: String::new(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    level: Option<PermissionLevel>,
    #[serde(default)]
    description: String,
}

impl<'de> Deserialize<'de> for NamedPermission {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_any(Visitor)
    }
}

/// Reads a level alone, or a table with `level` and `description`.
struct Visitor;

impl<'de> de::Visitor<'de> for Visitor {
    type Value = NamedPermission;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a level from 0 to 4, false, or a table with `level` and `description`")
    }

    fn visit_bool<E: de::Error>(self, level: bool) -> Result<Self::Value, E> {
        let level = PermissionLevel::deserialize(de::value::BoolDeserializer::new(level))?;
        Ok(NamedPermission::of_level(level.0))
    }

    fn visit_i64<E: de::Error>(self, level: i64) -> Result<Self::Value, E> {
        let level = PermissionLevel::deserialize(de::value::I64Deserializer::new(level))?;
        Ok(NamedPermission::of_level(level.0))
    }

    fn visit_u64<E: de::Error>(self, level: u64) -> Result<Self::Value, E> {
        self.visit_i64(i64::try_from(level).unwrap_or(i64::MAX))
    }

    fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        let table = Table::deserialize(MapAccessDeserializer::new(map))?;
        Ok(NamedPermission {
            level: table.level.unwrap_or(PermissionLevel::NONE).0,
            description: table.description,
        })
    }
}
