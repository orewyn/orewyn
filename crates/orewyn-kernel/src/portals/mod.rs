//! Nether portals, end portals and end gateways: a fire lights a frame, a player who stays in a portal travels to the
//! linked world, and the Nether portal that leads back is found or built there
//! ([ADR-0228](../../../../docs/adr/ADR-0228-portals-travel-in-the-kernel.md)).

use std::collections::BTreeMap;

use crate::model::GameMode;
use orewyn_contracts::Part;
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::game_rules::{
    PLAYERS_NETHER_PORTAL_CREATIVE_DELAY, PLAYERS_NETHER_PORTAL_DEFAULT_DELAY,
};

use crate::kernel::chunks::{NETHER_PORTAL, WorldChunks};
use crate::kernel::events::wire::{GatewayTraveller, PortalKind as Kind};
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod arrive;
mod ask;
mod forcer;
pub(crate) use forcer::highest;
mod gateway;
pub(crate) mod light;
mod travel;

pub(crate) use gateway::{Gate, Opened, Traveller, exit_position};

/// The ticks outside a portal before a player that travelled can travel again.
const COOLDOWN: u32 = 10;
/// The half width and the height of a standing player.
pub(crate) const HALF_WIDTH: f64 = 0.3;
pub(crate) const HEIGHT: f64 = 1.8;

/// The worlds that the portals of one world lead to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Links {
    /// Where a Nether portal leads: the Nether of an overworld, and back.
    pub nether: Option<String>,
    /// Where an end portal leads: the End of an overworld, and back.
    pub end: Option<String>,
}

impl Links {
    /// The linked worlds.
    pub(crate) fn worlds(&self) -> impl Iterator<Item = &str> {
        [&self.nether, &self.end]
            .into_iter()
            .flatten()
            .map(String::as_str)
    }
}

#[derive(Debug, Default)]
struct Visit {
    /// Ticks spent in a portal; it runs down four times as fast outside.
    time: u32,
    cooldown: u32,
}

/// The players in portals and on their way through them.
#[derive(Debug, Default)]
pub(crate) struct Portals {
    visits: BTreeMap<EntityId, Visit>,
    travels: BTreeMap<EntityId, travel::Travel>,
    /// The travels that wait for plugins to decide.
    asked: Vec<ask::Asked>,
    /// The gateways without an exit that travellers wait at.
    unlinked: BTreeMap<(String, Pos), gateway::Waiting>,
    /// The gateways that plugins have still to hear of, and who entered each first.
    entries: Vec<((String, Pos), GatewayTraveller)>,
    /// The entities that came through a gateway, with the ticks that they still rest.
    rested: BTreeMap<EntityId, u32>,
}

impl Portals {
    pub(crate) fn forget(&mut self, player: EntityId) {
        self.visits.remove(&player);
        self.travels.remove(&player);
        for waiting in self.unlinked.values_mut() {
            waiting.forget(Traveller::Player(player));
        }
    }

    /// Keeps a player that a plugin put into a portal from travelling back: like one that
    /// came through it, it travels again only after it left.
    pub(crate) fn rest(&mut self, player: EntityId) {
        self.visits.entry(player).or_default().cooldown = COOLDOWN;
    }

    /// Keeps an entity that goes through a gateway from going back at once.
    fn rest_entity(&mut self, entity: EntityId) {
        self.rested.insert(entity, gateway::ENTITY_REST);
    }

    /// One tick of the rest of the entities; `inside` are those that are in a gateway, which
    /// start over.
    fn tick_rested(&mut self, inside: &[(EntityId, String, Pos)]) {
        for left in self.rested.values_mut() {
            *left = left.saturating_sub(1);
        }
        for (entity, ..) in inside {
            if let Some(left) = self.rested.get_mut(entity) {
                *left = gateway::ENTITY_REST;
            }
        }
        self.rested.retain(|_, left| *left > 0);
    }

    fn resting(&self, player: EntityId) -> bool {
        self.visits.get(&player).is_some_and(|v| v.cooldown > 0)
    }

    /// The chunks that travellers wait for, which are loaded as if a player stood there.
    pub(crate) fn awaited(&self) -> impl Iterator<Item = (&str, ChunkPos)> {
        // A gateway that waits for its exit stays loaded, so that the plugin can write it.
        let unlinked = self
            .unlinked
            .keys()
            .map(|(world, [x, _, z])| (world.as_str(), ChunkPos::of_block(*x, *z)));
        self.travels
            .values()
            .map(travel::Travel::awaited)
            .chain(unlinked)
    }
}

/// The blocks that a standing player at `at` is in.
fn within(at: Position) -> impl Iterator<Item = Pos> {
    #[allow(clippy::cast_possible_truncation, reason = "positions are bounded")]
    let block = |v: f64| v.floor().clamp(-30_000_000.0, 30_000_000.0) as i32;
    let span = move |low: f64, high: f64| block(low + 1.0e-5)..=block(high - 1.0e-5);
    span(at.y, at.y + HEIGHT).flat_map(move |y| {
        span(at.z - HALF_WIDTH, at.z + HALF_WIDTH)
            .flat_map(move |z| span(at.x - HALF_WIDTH, at.x + HALF_WIDTH).map(move |x| [x, y, z]))
    })
}

/// The portal that a player at `at` touches, and the block of it.
fn touched(chunks: &WorldChunks, at: Position) -> Option<(Kind, Pos)> {
    within(at).find_map(|[x, y, z]| match chunks.block_name_at([x, y, z]) {
        Some(NETHER_PORTAL) => Some((Kind::Nether, [x, y, z])),
        // An end portal fills only a slab, from 6 to 12 sixteenths.
        Some("minecraft:end_portal")
            if at.y < f64::from(y) + 0.75 && at.y + HEIGHT > f64::from(y) + 0.375 =>
        {
            Some((Kind::End, [x, y, z]))
        }
        _ => None,
    })
}

impl State {
    /// The linked worlds of `world` for what the kernel does by itself: none with
    /// `vanilla:portals` off.
    pub(crate) fn portal_links(&self, world: &str) -> Option<&Links> {
        let on = self.cfg.parts.on(Part::Portals);
        self.chunks
            .get(world)
            .map(WorldChunks::links)
            .filter(|_| on)
    }

    /// Counts the ticks of the players in portals, sends the ones that waited long enough on
    /// their way, and moves the travellers whose destination is loaded.
    pub(crate) fn tick_portals(&mut self) {
        if self.chunks.is_empty() {
            return;
        }
        self.enter_gateways();
        let touching: Vec<(EntityId, Option<(Kind, Pos)>)> = self
            .members
            .iter()
            .filter(|(e, _)| !self.portals.travels.contains_key(e) && !self.cameras.contains_key(e))
            .filter(|(e, _)| !self.deaths.is_dead(**e))
            .filter_map(|(&e, world)| {
                let chunks = self.chunks.get(world)?;
                Some((e, touched(chunks, *self.activity.positions.get(&e)?)))
            })
            .filter(|(e, at)| at.is_some() || self.portals.visits.contains_key(e))
            .collect();
        for (player, at) in touching {
            if let Some((kind, block)) = self.stay(player, at) {
                self.ask(player, kind, block);
            }
        }
        self.arrive();
    }

    /// The ticks that a player stays in a Nether portal before it travels. Creative and
    /// spectator players have a delay of their own.
    fn portal_delay(&mut self, player: EntityId, immune: bool) -> u32 {
        let Some(world) = self.members.get(&player) else {
            return 0;
        };
        let rules = self.rules.of(&self.commands.rules, &self.cfg, world);
        let delay = rules.int(if immune {
            PLAYERS_NETHER_PORTAL_CREATIVE_DELAY
        } else {
            PLAYERS_NETHER_PORTAL_DEFAULT_DELAY
        });
        delay.unsigned_abs()
    }

    /// Counts one tick of a visit; the portal to travel through when it is time.
    fn stay(&mut self, player: EntityId, at: Option<(Kind, Pos)>) -> Option<(Kind, Pos)> {
        let immune = matches!(
            self.game_mode(player),
            GameMode::Creative | GameMode::Spectator
        );
        let delay = self.portal_delay(player, immune);
        let visit = self.portals.visits.entry(player).or_default();
        let mut leaves = None;
        if visit.cooldown > 0 {
            // A player that stays in the portal it arrived in does not go back.
            visit.cooldown = at.map_or(visit.cooldown - 1, |_| COOLDOWN);
        } else if let Some((kind, block)) = at {
            let delay = if kind == Kind::End { 0 } else { delay };
            if visit.time >= delay {
                visit.time = 0;
                visit.cooldown = COOLDOWN;
                leaves = Some((kind, block));
            } else {
                visit.time += 1;
            }
        } else {
            visit.time = visit.time.saturating_sub(4);
        }
        if at.is_none() && visit.time == 0 && visit.cooldown == 0 {
            self.portals.visits.remove(&player);
        }
        leaves
    }
}
