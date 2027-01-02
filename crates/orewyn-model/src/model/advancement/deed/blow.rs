//! A blow, as advancements look at it.

/// What a blow that hurt or killed was made of.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeedBlow {
    /// The damage type, such as `minecraft:arrow`.
    pub kind: String,
    /// The type of the entity behind it, if any.
    pub source: Option<String>,
    /// The type of the entity that struck: an arrow, or the attacker itself.
    pub direct: Option<String>,
}
