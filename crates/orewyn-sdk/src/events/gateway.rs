//! `orewyn:world/gateway`: something is in an end gateway that has no exit.

use super::{Event, EventEntity, Raised};
use crate::BlockPos;
use crate::handles::PlayerHandle;
use crate::world::orewyn::plugin::types as t;

/// What is in a gateway.
// closed: what is no player and no pearl is an entity.
#[derive(Debug, Clone, PartialEq)]
pub enum GatewayTraveller {
    /// A player.
    Player(PlayerHandle),
    /// An entity that is not a player and not an ender pearl.
    Entity(EventEntity),
    /// An ender pearl, with the player who threw it when that player is here.
    EnderPearl(Option<PlayerHandle>),
}

/// `orewyn:world/gateway`: something is in an end gateway that has no exit. The traveller
/// waits for 60 seconds. It goes through when the gateway gets an exit, which
/// `Ctx::set_gateway_exit` gives it. The event comes one time for each wait of a gateway, and
/// `gateway` is the block of the gateway. A cancel is not possible: react to the event.
#[derive(Debug, Clone, PartialEq)]
pub struct GatewayEntry {
    /// The block of the gateway.
    pub gateway: BlockPos,
    /// What entered it first.
    pub traveller: GatewayTraveller,
}

impl Event for GatewayEntry {
    const NAME: &'static str = "orewyn:world/gateway";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::GatewayEntry(g) => Some(g),
            _ => None,
        }
    }
}

/// The typed event of an entry.
pub(super) fn gateway(g: t::GatewayEntry) -> Raised {
    Raised::GatewayEntry(GatewayEntry {
        gateway: [g.gateway.x, g.gateway.y, g.gateway.z].into(),
        traveller: match g.traveller {
            t::GatewayTraveller::Player(p) => GatewayTraveller::Player(PlayerHandle::from_wit(p)),
            t::GatewayTraveller::Entity(e) => {
                GatewayTraveller::Entity(super::world_events::event_entity(e))
            }
            t::GatewayTraveller::EnderPearl(p) => {
                GatewayTraveller::EnderPearl(p.map(PlayerHandle::from_wit))
            }
        },
    })
}
