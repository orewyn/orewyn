//! `orewyn:player/portal`: a player is about to travel. A cancel keeps the player in the portal's
//! world. The event comes again after the player steps out of the portal and back in.

use super::decl::{CANCEL, TEXT, event, value};
use alloc::string::String;

use super::decisions::{FieldDef, decide_fn};
use super::{Decisions, Raised, Value};
use crate::BlockPos;
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// Which portal a player travels through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PortalKind {
    /// A Nether portal.
    Nether,
    /// An end portal.
    End,
}

/// `orewyn:player/portal`: a player is about to travel. A cancel keeps the player in the portal's
/// world. The event comes again after the player steps out of the portal and back in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerPortal {
    /// The player.
    pub player: PlayerHandle,
    /// The portal that they are in.
    pub portal: PortalKind,
    /// The portal block that they stand in.
    pub block: BlockPos,
    /// The ID of the linked world, where they go unless a plugin sets another. Empty when
    /// no world is linked. With `vanilla:portals` off it is still named, and no travel is
    /// done, so that a plugin can run it.
    pub to: String,
}

/// `orewyn:player/portal`: a player is about to travel. A cancel keeps the player in the portal's
/// world. The event comes again after the player steps out of the portal and back in.
pub const PORTAL_FIELDS: &[FieldDef] = &[CANCEL, value("to", TEXT)];

event! {
    PlayerPortal => "orewyn:player/portal", PORTAL_FIELDS;
}

impl Decisions<PlayerPortal> {
    decide_fn!(
        /// Sends the player to another world, by its ID. If no such world has chunks and no
        /// other decision names one that has, the travel is refused.
        set_target, PORTAL_FIELDS, "to", into Set(impl Into<String>) => Value::Str);
    decide_fn!(
        /// Sets the target world at override rank.
        override_target, PORTAL_FIELDS, "to", into Override(impl Into<String>) => Value::Str);
}

/// The typed event of a travel.
pub(super) fn portal(t: pe::PortalTravel) -> Raised {
    Raised::PlayerPortal(PlayerPortal {
        player: PlayerHandle::from_wit(t.player),
        portal: match t.portal {
            pe::PortalKind::Nether => PortalKind::Nether,
            pe::PortalKind::End => PortalKind::End,
        },
        block: [t.block.x, t.block.y, t.block.z].into(),
        to: t.to,
    })
}
