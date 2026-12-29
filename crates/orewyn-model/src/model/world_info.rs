//! A world as the edge sees it.

/// A world as the edge needs it: the dimension name and the spawn point.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorldInfo {
    /// The world ID, `namespace:name`. It is the dimension name that the client sees.
    pub id: String,
    /// Where a player appears.
    pub spawn: (f64, f64, f64),
    /// Where a player looks there: yaw and pitch in degrees.
    #[serde(default)]
    pub rotation: [f32; 2],
}
