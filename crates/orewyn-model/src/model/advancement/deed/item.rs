//! A stack in a deed.

/// A stack as advancements look at it.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeedItem {
    /// `minecraft:stick`.
    pub name: String,
    /// How many.
    pub count: u8,
    /// The `damage` component.
    pub damage: u32,
    /// Every other changed component, as a network NBT compound; empty for none.
    pub components: std::sync::Arc<[u8]>,
}
