//! What plugins decide before a travel starts: `orewyn:player/portal`
//! ([ADR-0244](../../../../docs/adr/ADR-0244-plugins-decide-portal-travel.md)). A travel that no
//! plugin watches starts at once; a watched one waits for the next tick.

use orewyn_contracts::Part;
use orewyn_shared::world::Dimension;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::game_rules::ALLOW_ENTERING_NETHER_USING_PORTALS;

use super::Kind;
use crate::kernel::events::chain::{Applied, New};
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::{Body, Datum, PortalTravel};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The event of a travel through a portal.
const PORTAL: &str = "orewyn:player/portal";

/// A travel that waits for the plugins.
#[derive(Debug)]
pub struct Asked {
    player: EntityId,
    world: String,
    portal: Kind,
    block: Pos,
    to: String,
}

impl State {
    /// A player is ready to travel through the portal at `block`. A portal with no linked
    /// world leads nowhere; plugins hear of it with an empty `to`. With `vanilla:portals` off
    /// no portal travels, and plugins still hear of the linked world, and can run the travel
    /// ([ADR-3139](../../../../docs/adr/ADR-3139-portals-off-keeps-the-destination.md)).
    pub(super) fn ask(&mut self, player: EntityId, portal: Kind, block: Pos) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        let Some(links) = self
            .chunks
            .get(&world)
            .map(crate::kernel::chunks::WorldChunks::links)
        else {
            return;
        };
        let to = match portal {
            Kind::Nether => links.nether.clone(),
            Kind::End => links.end.clone(),
        };
        let to = to.filter(|to| self.chunks.contains_key(to));
        if to.as_deref().is_some_and(|to| self.barred(player, to)) {
            return;
        }
        if !self.watched(PORTAL) {
            if let Some(to) = to {
                self.travel(player, portal, block, &to);
            }
            return;
        }
        let to = to.unwrap_or_default();
        self.portals.asked.push(Asked {
            player,
            world,
            portal,
            block,
            to,
        });
    }

    /// Whether the rules of the player's world keep it out of the world `to`, which is a
    /// Nether that portals must not lead into.
    fn barred(&mut self, player: EntityId, to: &str) -> bool {
        let Some(world) = self.members.get(&player) else {
            return false;
        };
        let rules = self.rules.of(&self.commands.rules, &self.cfg, world);
        let dimension = self
            .chunks
            .get(to)
            .map(crate::kernel::chunks::WorldChunks::dimension);
        dimension == Some(Dimension::NETHER) && !rules.bool(ALLOW_ENTERING_NETHER_USING_PORTALS)
    }

    /// The events of the travels and gateways that the last tick held back.
    pub(crate) fn portal_events(&mut self) -> Vec<New> {
        let mut events = self.gateway_events();
        let portals = std::mem::take(&mut self.portals.asked)
            .into_iter()
            .map(|a| New {
                event: PORTAL.to_owned(),
                body: Body::Portal(PortalTravel {
                    player: self.handles.ensure(a.player),
                    portal: a.portal,
                    block: a.block,
                    to: a.to,
                }),
                world: a.world,
                reply: None,
            });
        events.extend(portals);
        events
    }

    /// Starts a travel that nothing cancelled, to the world that the plugins settled on.
    pub(crate) fn apply_portal(
        &mut self,
        world: &str,
        travel: &PortalTravel,
        res: &Resolution,
    ) -> Applied {
        let player = self
            .handles
            .resolve(travel.player)
            .filter(|p| self.members.get(p).is_some_and(|w| w == world));
        let Some(player) = player else {
            return Applied::Refused("the player left the world".to_owned());
        };
        let to = res
            .fields
            .iter()
            .find(|f| f.field == "to")
            .and_then(|f| match f.values.first() {
                Some(Datum::Str(to)) => Some(to.as_str()),
                _ => None,
            })
            .unwrap_or(&travel.to);
        // No link, and no plugin named a world: the portal leads nowhere.
        if to.is_empty() {
            return Applied::Ok(Vec::new());
        }
        if !self.chunks.contains_key(to) {
            return Applied::Failed("world".to_owned());
        }
        if self.barred(player, to) {
            return Applied::Refused("the game rules bar the Nether".to_owned());
        }
        self.travel(player, travel.portal, travel.block, to);
        Applied::Ok(Vec::new())
    }

    /// Starts the travel to the world `to`, unless `vanilla:portals` is off.
    fn travel(&mut self, player: EntityId, portal: Kind, block: Pos, to: &str) {
        if self.cfg.parts.on(Part::Portals) {
            self.depart(player, portal, block, to);
        }
    }
}
