//! Entity types as the tracker knows them.

use super::table::TABLE;

/// An entity type: its ID in the `minecraft:entity_type` registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityKind(pub u16);

/// What vanilla fixes about the tracking of one entity type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KindInfo {
    /// The name without the `minecraft:` namespace.
    pub name: &'static str,
    /// The tracking range in chunks. A type with 0 is never shown.
    pub range: u16,
    /// Ticks between updates. 0 means no periodic update.
    pub interval: u32,
    /// Whether changes of velocity are sent.
    pub track_deltas: bool,
}

impl EntityKind {
    /// The kind with this name, given without `minecraft:`.
    #[must_use]
    pub fn by_name(name: &str) -> Option<Self> {
        let at = TABLE.iter().position(|k| k.name == name)?;
        u16::try_from(at).ok().map(Self)
    }

    /// The numbers of the kind, when the registry has it.
    #[must_use]
    pub fn info(self) -> Option<&'static KindInfo> {
        TABLE.get(usize::from(self.0))
    }

    /// Every vanilla kind, in registry order.
    pub fn all() -> impl Iterator<Item = (Self, &'static KindInfo)> {
        (0..).map(Self).zip(TABLE)
    }
}
