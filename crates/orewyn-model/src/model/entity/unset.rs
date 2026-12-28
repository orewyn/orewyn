//! The default that replaces a value of an entity that is gone.

use super::MetadataValue;

impl MetadataValue {
    /// What tells a client that a value of this kind is gone: its default. `None` if the
    /// default depends on the type of the entity.
    ///
    /// `ponytail:` a removed number, variant or villager stays as players saw it; upgrade
    /// path: the defaults of each type.
    #[must_use]
    pub fn unset(&self) -> Option<Self> {
        match self {
            Self::Byte(_) => Some(Self::Byte(0)),
            Self::Bool(_) => Some(Self::Bool(false)),
            Self::OptionalText(_) => Some(Self::NoText),
            _ => None,
        }
    }
}
