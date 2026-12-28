//! What a gateway event carries.

use super::damage_call::EventEntity;
use orewyn_contracts::contracts::Handle;

/// What entered a gateway.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GatewayTraveller {
    /// A player.
    Player(Handle),
    /// An entity that is no player and no ender pearl.
    Entity(EventEntity),
    /// An ender pearl, with its thrower if that player is here.
    EnderPearl(Option<Handle>),
}

/// What a gateway event carries (`orewyn:world/gateway`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayCall {
    /// The gateway block, which has no exit.
    pub gateway: [i32; 3],
    /// What entered it.
    pub traveller: GatewayTraveller,
}
