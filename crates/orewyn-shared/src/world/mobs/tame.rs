//! Who a tamed animal belongs to.

/// The types that vanilla builds as a horse. Their `Tame` is a flag of their own, they sync no
/// owner, they do not sit, and their foals are wild.
const HORSE_KIN: [&str; 9] = [
    "camel",
    "camel_husk",
    "donkey",
    "horse",
    "llama",
    "mule",
    "skeleton_horse",
    "trader_llama",
    "zombie_horse",
];

/// Whether a mob of the type `kind`, without `minecraft:`, is built as a horse.
#[must_use]
pub fn is_horse_kin(kind: &str) -> bool {
    HORSE_KIN.contains(&kind)
}

/// The owner of a tamed animal and what they told it, as vanilla's `Owner` and `Sitting`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tame {
    /// The UUID of the player who tamed it.
    pub owner: [u8; 16],
    /// It was told to sit.
    pub sitting: bool,
}
