//! The way of one player or entity through an end gateway: the exit is loaded first, as if a
//! player stood there, then the traveller is moved.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::tickets::TicketKind;

/// The ticks that a destination may take to load before the travel is given up.
const PATIENCE: u64 = 1200;
/// The chunks around the awaited one that must be loaded.
const RADIUS: i32 = 2;

#[derive(Debug)]
pub(super) struct Travel {
    /// The world of the gateway, which the traveller stays in.
    to: String,
    exit: Pos,
    /// Whether the traveller comes out at the exit exactly.
    exact: bool,
    since: u64,
}

impl Travel {
    /// The way through an end gateway.
    pub(super) const fn through_gateway(world: String, exit: Pos, exact: bool, since: u64) -> Self {
        Self {
            to: world,
            exit,
            exact,
            since,
        }
    }

    pub(super) fn awaited(&self) -> (&str, ChunkPos) {
        (&self.to, ChunkPos::of_block(self.exit[0], self.exit[2]))
    }
}

impl State {
    /// Moves every traveller whose destination is loaded.
    pub(super) fn arrive(&mut self) {
        let waiting: Vec<EntityId> = self.portals.travels.keys().copied().collect();
        for player in waiting {
            let Some(travel) = self.portals.travels.remove(&player) else {
                continue;
            };
            if !self.present(player) {
                continue;
            }
            let (world, chunk) = travel.awaited();
            let place = self
                .chunks
                .get(world)
                .filter(|c| c.all_full(chunk, RADIUS))
                .map(|c| super::exit_position(c, travel.exit, travel.exact));
            match place {
                Some(position) if self.entities.all.contains_key(&player) => {
                    self.keep_at(&travel.to, TicketKind::Portal, position);
                    self.land_entity(player, position);
                }
                Some(position) => {
                    let look = self
                        .activity
                        .positions
                        .get(&player)
                        .map_or([0.0, 0.0], |p| [p.yaw, p.pitch]);
                    self.keep_at(&travel.to, TicketKind::Portal, position);
                    self.move_to(player, &travel.to, position, look);
                    self.portals.visits.entry(player).or_default().cooldown = super::COOLDOWN;
                }
                None if self.tick.saturating_sub(travel.since) < PATIENCE => {
                    self.portals.travels.insert(player, travel);
                }
                None => {
                    tracing::warn!(
                        minecraft.world.id = %travel.to,
                        "a portal destination did not load"
                    );
                }
            }
        }
    }
}
