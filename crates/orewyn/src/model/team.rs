//! The colours of teams and outlines.

/// The 16 chat colours that a team can have, in vanilla's order.
pub const TEAM_COLORS: [&str; 16] = [
    "black",
    "dark_blue",
    "dark_green",
    "dark_aqua",
    "dark_red",
    "dark_purple",
    "gold",
    "gray",
    "dark_gray",
    "blue",
    "green",
    "aqua",
    "red",
    "light_purple",
    "yellow",
    "white",
];

/// The place of a colour in [`TEAM_COLORS`].
#[must_use]
pub fn team_color_index(name: &str) -> Option<u8> {
    let found = TEAM_COLORS.iter().position(|c| *c == name)?;
    u8::try_from(found).ok()
}

/// The glowing outline of one entity for one client.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Outline {
    /// What a team names the entity by: a player's name, or another entity's UUID.
    pub name: String,
    /// A place in [`TEAM_COLORS`].
    pub color: u8,
}
