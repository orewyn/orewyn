//! The vehicle of a player, as advancements look at it.

/// What a player sits on.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeedVehicle {
    /// Its type, with its namespace.
    pub kind: String,
    /// The types of who sits on it, the player among them.
    pub passengers: Vec<String>,
}
