//! Who a tamed animal belongs to.

/// The owner of a tamed animal and what they told it, as vanilla's `Owner` and `Sitting`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tame {
    /// The UUID of the player who tamed it.
    pub owner: [u8; 16],
    /// It was told to sit.
    pub sitting: bool,
}
