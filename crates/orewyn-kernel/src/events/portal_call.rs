//! What a portal event carries.

use orewyn_contracts::contracts::Handle;

/// Which portal a player travels through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortalKind {
    /// A Nether portal.
    Nether,
    /// An end portal.
    End,
}

/// What a portal event carries (`orewyn:player/portal`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortalTravel {
    /// Who travels.
    pub player: Handle,
    /// The portal that they are in.
    pub portal: PortalKind,
    /// The portal block that they stand in.
    pub block: [i32; 3],
    /// The linked world.
    pub to: String,
}
