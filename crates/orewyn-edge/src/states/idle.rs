//! When a player was last active, for `player-idle-timeout`, with vanilla's
//! idea of an action: moving counts and turning the head does not.

use std::time::{Duration, Instant};

use tokio::time::Interval;

use crate::protocol::generated::play::Serverbound;

/// The smallest step, squared, that counts as a move, as vanilla.
const LEAST_MOVE: f64 = 1e-5;

/// The last action of one player.
pub(super) struct Idle {
    /// When to look at the limit again.
    pub(super) check: Interval,
    since: Instant,
    position: Option<[f64; 3]>,
}

impl Idle {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            check: tokio::time::interval(Duration::from_secs(1)),
            since: now,
            position: None,
        }
    }

    /// Notes a packet that the client sent.
    pub(super) fn saw(&mut self, packet: &Serverbound, now: Instant) {
        use Serverbound as P;
        let acted = match packet {
            // Where a teleport put the player is no move of theirs.
            P::AcceptTeleportation(t) => {
                self.position = Some([t.x, t.y, t.z]);
                false
            }
            P::MovePlayerPos(p) => self.moved([p.x, p.y, p.z]),
            P::MovePlayerPosRot(p) => self.moved([p.x, p.y, p.z]),
            P::MoveVehicle(p) => {
                let to = &p.moving_to.position;
                self.moved([to.x, to.y, to.z])
            }
            P::PlayerInput(_)
            | P::PlayerAction(_)
            | P::PlayerCommand(_)
            | P::Chat(_)
            | P::ChatCommand(_)
            | P::ChatCommandSigned(_)
            | P::UseItem(_)
            | P::UseItemOn(_)
            | P::SetCarriedItem(_)
            | P::Punch(_)
            | P::Attack(_)
            | P::Interact(_)
            | P::SpectatorAction(_)
            | P::ClientCommand(_)
            | P::ContainerClick(_)
            | P::ContainerButtonClick(_)
            | P::BundleItemSelected(_)
            | P::PlaceRecipe(_)
            | P::SignUpdate(_)
            | P::SetCommandBlock(_)
            | P::SetCommandMinecart(_) => true,
            _ => false,
        };
        if acted {
            self.since = now;
        }
    }

    /// Whether `to` is a step away from the last position. The first one is
    /// where the player is, not a move.
    fn moved(&mut self, to: [f64; 3]) -> bool {
        let from = self.position.replace(to);
        from.is_some_and(|from| {
            let square = from.iter().zip(to).map(|(a, b)| (b - a) * (b - a));
            square.sum::<f64>() > LEAST_MOVE
        })
    }

    /// Whether `minutes` passed with no action; 0 minutes is no limit.
    pub(super) fn timed_out(&self, minutes: u32, now: Instant) -> bool {
        let limit = Duration::from_secs(u64::from(minutes) * 60);
        minutes > 0 && now.duration_since(self.since) > limit
    }
}
