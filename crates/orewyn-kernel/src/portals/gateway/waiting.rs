//! What entered a gateway that has no exit. Plugins hear of the gateway once
//! (`orewyn:world/gateway`), and what entered waits until the gateway has an exit, which a plugin
//! sets in the block entity
//! ([ADR-0702](../../../../../docs/adr/ADR-0702-a-plugin-gives-a-gateway-its-exit.md)).

use std::collections::BTreeSet;

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::events::chain::New;
use crate::kernel::events::wire::{Body, GatewayCall, GatewayTraveller};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;

/// The event of a traveller in a gateway without an exit.
const GATEWAY: &str = "orewyn:world/gateway";
/// The ticks that a traveller waits for an exit before the gateway forgets it.
const PATIENCE: u64 = 1200;
/// The most travellers that wait at one gateway.
const MOST: usize = 64;

/// What waits at a gateway.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Traveller {
    Player(EntityId),
    Entity(EntityId),
    /// The shot of an ender pearl, which is held at the gateway.
    Pearl(EntityId),
}

/// One gateway that waits for its exit.
#[derive(Debug)]
pub(crate) struct Waiting {
    since: u64,
    travellers: BTreeSet<Traveller>,
}

impl Waiting {
    /// Drops a traveller that left, died or changed worlds.
    pub(in crate::portals) fn forget(&mut self, who: Traveller) {
        self.travellers.remove(&who);
    }
}

impl State {
    /// Keeps `who` for the exit of the gateway at `pos`; `false` when no plugin can give one.
    pub(crate) fn wait_at_gateway(&mut self, world: &str, pos: Pos, who: Traveller) -> bool {
        if !self.watched(GATEWAY) {
            return false;
        }
        let since = self.tick;
        let key = (world.to_owned(), pos);
        if !self.portals.unlinked.contains_key(&key) {
            // What the event says is taken now: the traveller may be gone when it is raised.
            let Some(traveller) = self.gateway_traveller(who) else {
                return false;
            };
            self.portals.entries.push((key.clone(), traveller));
        }
        let waiting = self.portals.unlinked.entry(key).or_insert_with(|| Waiting {
            since,
            travellers: BTreeSet::new(),
        });
        if waiting.travellers.len() >= MOST {
            return false;
        }
        waiting.travellers.insert(who);
        true
    }

    /// The events of the gateways that the last tick found without an exit.
    pub(in crate::portals) fn gateway_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.portals.entries)
            .into_iter()
            .map(|((world, gateway), traveller)| New {
                event: GATEWAY.into(),
                body: Body::Gateway(GatewayCall { gateway, traveller }),
                world: self.world_names.share(&world),
                reply: None,
            })
            .collect()
    }

    fn gateway_traveller(&mut self, who: Traveller) -> Option<GatewayTraveller> {
        Some(match who {
            Traveller::Player(id) => GatewayTraveller::Player(self.handles.ensure(id)),
            Traveller::Entity(id) => {
                let entity = self.entities.all.get(&id)?;
                GatewayTraveller::Entity(crate::kernel::entities::event_entity(entity)?)
            }
            Traveller::Pearl(id) => {
                let owner = self.pearl_thrower(id);
                GatewayTraveller::EnderPearl(owner.map(|o| self.handles.ensure(o)))
            }
        })
    }

    /// Sends what waits at a gateway that got an exit, and gives up where none came.
    pub(super) fn tick_waiting_gateways(&mut self) {
        let all: Vec<(String, Pos)> = self.portals.unlinked.keys().cloned().collect();
        for key in all {
            let data = self.gateway_data(&key.0, key.1);
            let exit = data.and_then(|d| d.exit.map(|exit| (exit, d.exact)));
            let since = self.portals.unlinked.get(&key).map_or(0, |w| w.since);
            let late = self.tick.saturating_sub(since) >= PATIENCE;
            if data.is_some() && exit.is_none() && !late {
                continue;
            }
            let Some(waiting) = self.portals.unlinked.remove(&key) else {
                continue;
            };
            for who in waiting.travellers {
                self.leave_gateway(who, &key, exit);
            }
        }
    }

    /// Whether a traveller is still there: an entity may be gone by now.
    pub(in crate::portals) fn present(&self, id: EntityId) -> bool {
        self.members.contains_key(&id) || self.entities.all.contains_key(&id)
    }

    /// Whether nothing holds a traveller back: it is alive, rides nothing and is not on its
    /// way already.
    fn free_to_cross(&self, id: EntityId) -> bool {
        !self.portals.travels.contains_key(&id)
            && !self.deaths.is_dead(id)
            && self.entities.riding.vehicle_of(id).is_none()
    }

    /// Ends the wait of `who`, through the gateway when it has an exit now.
    fn leave_gateway(&mut self, who: Traveller, key: &(String, Pos), exit: Option<(Pos, bool)>) {
        let (world, pos) = key;
        match (who, exit) {
            (Traveller::Pearl(id), exit) => self.release_pearl(id, *pos, exit),
            (Traveller::Player(id), Some((exit, exact))) => {
                let here = self.members.get(&id) == Some(world);
                if here && self.free_to_cross(id) && self.game_mode(id) != GameMode::Spectator {
                    self.entered_gateway(id, *pos);
                    self.portals.rest(id);
                    self.cross(id, world.clone(), exit, exact);
                }
            }
            (Traveller::Entity(id), Some((exit, exact))) => {
                let here = self.entities.all.get(&id);
                let here = here.is_some_and(|e| e.world() == world && e.riders.is_empty());
                if here && self.free_to_cross(id) {
                    self.portals.rest_entity(id);
                    self.cross(id, world.clone(), exit, exact);
                }
            }
            (Traveller::Player(_) | Traveller::Entity(_), None) => {}
        }
    }
}
