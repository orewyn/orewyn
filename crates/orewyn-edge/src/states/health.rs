//! Counts what one connection sends, by neutral kind
//! ([ADR-0485](../../../../docs/adr/ADR-0485-connection-health.md)).

use std::time::{Duration, Instant};

use crate::model::health::ConnectionHealth;
use crate::protocol::generated::play::Serverbound;

/// Why the edge dropped a packet and kept the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refused {
    /// A move from before the client took its new position.
    StaleMove,
    /// An answer that nothing asked for.
    UnaskedReply,
    /// A value that is not a finite number, or a position outside the world.
    Invalid,
}

/// Wakes that follow each other this closely are one burst: the first stopped at its
/// limit of packets, not because no more had arrived.
const SAME_BURST: Duration = Duration::from_millis(5);

/// What the last wake leaves for the next.
#[derive(Debug, Default)]
pub(super) struct Burst(Option<(u32, Instant)>);

impl Burst {
    /// The counts of a wake that starts at `now`.
    pub(super) fn wake(&mut self, now: Instant) -> ConnectionHealth {
        let carried = self.0.take();
        let burst = carried.filter(|(_, ended)| now.duration_since(*ended) < SAME_BURST);
        ConnectionHealth {
            burst: burst.map_or(0, |(n, _)| n),
            ..ConnectionHealth::default()
        }
    }

    /// The wake read as many packets as it may; more may wait.
    pub(super) fn cut(&mut self, read: &ConnectionHealth, now: Instant) {
        self.0 = Some((read.burst, now));
    }
}

/// Counts one packet of `bytes` bytes.
pub(super) fn count(into: &mut ConnectionHealth, packet: &Serverbound, bytes: usize) {
    use Serverbound as P;
    let kind = match packet {
        P::MovePlayerPos(_)
        | P::MovePlayerPosRot(_)
        | P::MovePlayerRot(_)
        | P::MovePlayerStatusOnly(_)
        | P::MoveVehicle(_) => &mut into.moves,
        P::Punch(_)
        | P::Attack(_)
        | P::Interact(_)
        | P::PlayerAction(_)
        | P::UseItem(_)
        | P::UseItemOn(_)
        | P::PlayerCommand(_)
        | P::PlayerInput(_)
        | P::SetCarriedItem(_) => &mut into.actions,
        P::ContainerClick(_)
        | P::ContainerButtonClick(_)
        | P::BundleItemSelected(_)
        | P::ContainerClose(_)
        | P::ContainerSlotStateChanged(_)
        | P::SetCreativeModeSlot(_)
        | P::PlaceRecipe(_)
        | P::RenameItem(_)
        | P::CustomClickAction(_) => &mut into.screens,
        P::Chat(_) | P::ChatCommand(_) | P::ChatCommandSigned(_) | P::CommandSuggestion(_) => {
            &mut into.chat
        }
        P::KeepAlive(_)
        | P::Pong(_)
        | P::AcceptTeleportation(_)
        | P::ChunkBatchReceived(_)
        | P::ResourcePack(_)
        | P::CookieResponse(_) => &mut into.replies,
        _ => &mut into.other,
    };
    *kind = kind.saturating_add(1);
    into.bytes = into
        .bytes
        .saturating_add(u32::try_from(bytes).unwrap_or(u32::MAX));
    into.burst = into.burst.saturating_add(1);
}

/// Counts a packet that was dropped.
pub(super) fn refused(into: &mut ConnectionHealth, why: Refused) {
    let count = match why {
        Refused::StaleMove => &mut into.stale_moves,
        Refused::UnaskedReply => &mut into.unasked_replies,
        Refused::Invalid => &mut into.invalid,
    };
    *count = count.saturating_add(1);
}
