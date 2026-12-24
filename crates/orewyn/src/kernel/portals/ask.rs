//! What plugins decide before a travel starts: `orewyn:player/portal`
//! ([ADR 0674](../../../../docs/adr/0674-plugins-decide-portal-travel.md)). A travel that no
//! plugin watches starts at once; a watched one waits for the next tick.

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
pub(super) struct Asked {
    player: EntityId,
    world: String,
    portal: Kind,
    block: Pos,
    to: String,
}

impl State {
    /// A player is ready to travel through the portal at `block`. A world with no linked
    /// world leads nowhere, and plugins hear nothing of it.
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
        let Some(to) = to.filter(|to| self.chunks.contains_key(to)) else {
            return;
        };
        if self.barred(player, &to) {
            return;
        }
        if !self.watched(PORTAL) {
            return self.depart(player, portal, block, &to);
        }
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

    /// The events of the travels that the last tick held back.
    pub(crate) fn portal_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.portals.asked)
            .into_iter()
            .map(|a| {
                let [x, _, z] = a.block;
                New {
                    event: PORTAL.to_owned(),
                    region: self.parts.region_at(&a.world, x, z),
                    body: Body::Portal(PortalTravel {
                        player: self.handles.ensure(a.player),
                        portal: a.portal,
                        block: a.block,
                        to: a.to,
                    }),
                    world: a.world,
                    reply: None,
                }
            })
            .collect()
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
        if !self.chunks.contains_key(to) {
            return Applied::Failed("world".to_owned());
        }
        if self.barred(player, to) {
            return Applied::Refused("the game rules bar the Nether".to_owned());
        }
        self.depart(player, travel.portal, travel.block, to);
        Applied::Ok(Vec::new())
    }
}
