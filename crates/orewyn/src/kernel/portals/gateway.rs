//! End gateways that have an exit: they carry players, entities and ender pearls within their
//! world, show
//! their beam and cool down, as vanilla's `TheEndGatewayBlockEntity` does
//! ([ADR-0677](../../../../docs/adr/ADR-0677-the-core-carries-through-end-gateways.md)). A gateway
//! with no exit leads nowhere until a plugin gives it one (module `waiting`).

use orewyn_shared::world::behaviour::{BlockView, Effect, Pos};

mod entities;
mod waiting;

pub(crate) use waiting::{Traveller, Waiting};

use crate::kernel::blocks::effects::Cue;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GatewayData;
use crate::model::{Deed, GameMode};

const END_GATEWAY: &str = "minecraft:end_gateway";
/// The ticks outside a gateway before an entity that went through one can go again (vanilla's
/// portal cooldown of an entity).
pub(super) const ENTITY_REST: u32 = 300;
/// The ticks that a gateway rests after something entered it.
const COOLDOWN: u32 = 40;
/// The age up to which a client draws the beam of a new gateway.
const SPAWN_TIME: i64 = 200;
/// Every so many ticks a gateway shows its beam again.
const ATTENTION: i64 = 2400;
/// How far around its exit a gateway looks for the block to set a traveller on.
const SEARCH: i32 = 5;

/// What a gateway does with what enters it.
pub(crate) enum Opened {
    /// It is no gateway, or it rests.
    Shut,
    /// It has no exit.
    Unlinked,
    /// It leads to this block; `true` when a traveller comes out at it exactly.
    Exit(Pos, bool),
}

/// What the instance keeps of a loaded gateway.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Gate {
    age: i64,
    cooldown: u32,
}

/// Where a traveller through a gateway with this exit comes out.
pub(crate) fn exit_position(chunks: &WorldChunks, exit: Pos, exact: bool) -> [f64; 3] {
    let [x, y, z] = if exact { exit } else { landing(chunks, exit) };
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

/// The block above the highest full block near `exit`, bedrock and the column of the exit
/// itself aside.
fn landing(chunks: &WorldChunks, [x, y, z]: Pos) -> Pos {
    let dimension = chunks.dimension();
    let top = dimension
        .min_y
        .saturating_add(dimension.height)
        .saturating_sub(1);
    let full = |pos: Pos| {
        chunks
            .state(pos)
            .and_then(|s| chunks.traits(s))
            .is_some_and(|t| t.full_cube)
            && chunks.block_name_at(pos) != Some("minecraft:bedrock")
    };
    let mut tallest: Option<Pos> = None;
    for dx in -SEARCH..=SEARCH {
        for dz in -SEARCH..=SEARCH {
            if (dx, dz) == (0, 0) {
                continue;
            }
            let above = tallest.map_or(dimension.min_y, |t| t[1]);
            let column = (above.saturating_add(1)..=top).rev();
            let mut found = column.map(|y| [x.saturating_add(dx), y, z.saturating_add(dz)]);
            tallest = found.find(|p| full(*p)).or(tallest);
        }
    }
    let [x, y, z] = tallest.unwrap_or_else(|| [x, y.saturating_add(2), z]);
    [x, y.saturating_add(1), z]
}

impl State {
    /// Takes up the gateway at `pos` of a loaded chunk.
    pub(crate) fn wake_gateway(&mut self, world: &str, pos: Pos) {
        let Some(data) = self.gateway_data(world, pos) else {
            return;
        };
        if let Some(chunks) = self.chunks.get_mut(world) {
            let gate = Gate {
                age: data.age,
                cooldown: 0,
            };
            chunks.live.gateways.entry(pos).or_insert(gate);
        }
    }

    fn gateway_data(&self, world: &str, pos: Pos) -> Option<GatewayData> {
        let chunks = self.chunks.get(world)?;
        if chunks.block_name_at(pos) != Some(END_GATEWAY) {
            return None;
        }
        let format = self.container_format(world)?;
        // A gateway that a command placed may have no block entity, which is one without an exit.
        Some(chunks.block_entity(pos).map_or_else(Default::default, |nbt| format.gateway(nbt)))
    }

    /// One tick of every gateway that a player keeps active.
    pub(crate) fn tick_gateways(&mut self) {
        let placed: Vec<(String, Pos)> = self
            .chunks
            .iter_mut()
            .flat_map(|(world, c)| {
                let placed = std::mem::take(&mut c.live.placed_gateways);
                placed.into_iter().map(|pos| (world.clone(), pos))
            })
            .collect();
        for (world, pos) in placed {
            self.wake_gateway(&world, pos);
        }
        let all: Vec<(String, Pos)> = self
            .chunks
            .iter()
            .flat_map(|(world, c)| c.live.gateways.keys().map(|&pos| (world.clone(), pos)))
            .collect();
        for (world, pos) in all {
            let [x, _, z] = pos;
            let Some(chunks) = self.chunks.get_mut(&world) else {
                continue;
            };
            if chunks.block_name_at(pos) != Some(END_GATEWAY) {
                chunks.live.gateways.remove(&pos);
                continue;
            }
            if !self.activity.in_footprint(&world, x, z) {
                continue;
            }
            let Some(gate) = chunks.live.gateways.get_mut(&pos) else {
                continue;
            };
            gate.age = gate.age.saturating_add(1);
            if gate.cooldown > 0 {
                gate.cooldown -= 1;
            } else if gate.age % ATTENTION == 0 {
                self.flash(&world, pos);
                continue;
            }
            if gate.age == SPAWN_TIME {
                self.save_age(&world, pos);
            }
        }
    }

    /// Writes the age of a gateway into its block entity, so that it is saved.
    fn save_age(&mut self, world: &str, pos: Pos) {
        let format = self.container_format(world);
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let gate = chunks.live.gateways.get(&pos).copied();
        if let Some(((gate, format), old)) = gate.zip(format).zip(chunks.block_entity(pos)) {
            let new = format.with_age(old, gate.age);
            chunks.set_block_entity(pos, new);
        }
    }

    /// Starts the cooldown of a gateway, which the clients see as a beam.
    fn flash(&mut self, world: &str, pos: Pos) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let block = chunks.state(pos);
        let (Some(gate), Some(block)) = (chunks.live.gateways.get_mut(&pos), block) else {
            return;
        };
        gate.cooldown = COOLDOWN;
        let effect = Effect::Block {
            action: 1,
            param: 0,
            block,
        };
        self.play(world, vec![Cue::new(pos, effect)]);
        self.save_age(world, pos);
    }

    /// Something entered the gateway at `pos`: it cools down, and says where it leads.
    pub(crate) fn open_gateway(&mut self, world: &str, pos: Pos) -> Opened {
        let Some(data) = self.gateway_data(world, pos) else {
            return Opened::Shut;
        };
        self.wake_gateway(world, pos);
        let gate = self
            .chunks
            .get(world)
            .and_then(|c| c.live.gateways.get(&pos));
        if gate.is_none_or(|gate| gate.cooldown > 0) {
            return Opened::Shut;
        }
        self.flash(world, pos);
        data.exit
            .map_or(Opened::Unlinked, |exit| Opened::Exit(exit, data.exact))
    }

    /// Counts the entry of a player, or of the owner of a pearl, for its advancements.
    pub(crate) fn entered_gateway(&mut self, player: EntityId, pos: Pos) {
        if let Some(block) = self.deed_block(player, pos) {
            self.deed(player, || Deed::Entered(block));
        }
    }

    /// Sends the players that stand in an open gateway on their way through it.
    pub(super) fn enter_gateways(&mut self) {
        let inside: Vec<(EntityId, String, Pos)> = self
            .members
            .iter()
            .filter(|(e, _)| !self.portals.travels.contains_key(e) && !self.cameras.contains_key(e))
            .filter(|(e, _)| {
                !self.deaths.is_dead(**e) && self.entities.riding.vehicle_of(**e).is_none()
            })
            .filter_map(|(&e, world)| {
                let chunks = self.chunks.get(world)?;
                let at = *self.activity.positions.get(&e)?;
                let mut blocks = super::within(at);
                let pos = blocks.find(|p| chunks.block_name_at(*p) == Some(END_GATEWAY))?;
                Some((e, world.clone(), pos))
            })
            .collect();
        for (player, world, pos) in inside {
            if self.game_mode(player) == GameMode::Spectator {
                continue;
            }
            let opened = self.open_gateway(&world, pos);
            // One that just travelled stays until it has been out of every portal.
            if self.portals.resting(player) {
                self.portals.rest(player);
                continue;
            }
            match opened {
                Opened::Exit(exit, exact) => {
                    self.entered_gateway(player, pos);
                    self.portals.rest(player);
                    self.cross(player, world, exit, exact);
                }
                Opened::Unlinked => {
                    self.wait_at_gateway(&world, pos, Traveller::Player(player));
                }
                Opened::Shut => {}
            }
        }
        self.enter_entities();
        self.tick_waiting_gateways();
    }
}
