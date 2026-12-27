//! What the block entity of an end gateway holds.

use orewyn_shared::world::behaviour::Pos;

/// The data of one end gateway.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GatewayData {
    /// The ticks that it has existed; a client draws the beam of a new one.
    pub age: i64,
    /// The block that it leads to.
    pub exit: Option<Pos>,
    /// What enters comes out at `exit` itself, not on the highest block near it.
    pub exact: bool,
}

/// Reading and writing what an end gateway holds.
pub trait GatewayFormat {
    /// What the block entity of a gateway holds.
    fn gateway(&self, nbt: &[u8]) -> GatewayData;

    /// The block entity with a new age.
    fn with_age(&self, nbt: &[u8], age: i64) -> Vec<u8>;
}
