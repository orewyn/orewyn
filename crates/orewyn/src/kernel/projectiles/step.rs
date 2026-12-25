//! The flights of one tick.

use std::sync::Arc;

use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::physics::{Aabb, BlockReader};

use super::{Hit, Shot, Struck, Thrown};
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::entities::Entity;
use crate::kernel::minecart::{HEIGHT, WIDTH};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;
use crate::model::statistics::StatType;
use crate::model::tickets::TicketKind;

/// The width and height of a player, standing and sneaking.
const PLAYER: f64 = 0.6;
const STANDING: f64 = 1.8;
const SNEAKING: f64 = 1.5;
/// How far below the world a thing is gone.
const VOID: f64 = 64.0;

pub(crate) struct Blocks<'a>(pub(crate) &'a WorldChunks);

impl BlockReader for Blocks<'_> {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.0.state([x, y, z])
    }
}

/// The yaw and pitch of a thing that flies with `velocity`.
#[expect(clippy::cast_possible_truncation, reason = "an angle in degrees")]
pub(super) fn facing([x, y, z]: [f64; 3]) -> [f32; 2] {
    let flat = x.hypot(z);
    [
        libm::atan2(x, z).to_degrees() as f32,
        libm::atan2(y, flat).to_degrees() as f32,
    ]
}

impl State {
    /// Moves every thrown thing that a player keeps active, and does what its hit does.
    pub(crate) fn tick_projectiles(&mut self) {
        let flying: Vec<EntityId> = self
            .entities
            .all
            .iter()
            .filter(|(_, e)| e.shot.is_some() && self.simulates(e))
            .map(|(&id, _)| id)
            .collect();
        for id in flying {
            self.step_shot(id);
        }
        self.keep_pearls();
        self.tick_clouds();
        self.tick_spins();
        self.tick_fishing();
    }

    /// Renews the ticket of the chunk of each ender pearl in the air, as vanilla does, so that
    /// it flies on with no player near. One whose chunk is still loading keeps its ticket too.
    fn keep_pearls(&mut self) {
        let pearls: Vec<(String, [f64; 3])> = self
            .entities
            .all
            .values()
            .filter(|e| {
                e.shot
                    .as_ref()
                    .is_some_and(|s| s.kind == Thrown::EnderPearl)
            })
            .map(|e| (e.world.clone(), e.position))
            .collect();
        for (world, position) in pearls {
            self.keep_at(&world, TicketKind::EnderPearl, position);
        }
    }

    fn step_shot(&mut self, id: EntityId) {
        let Some(entity) = self.entities.all.get(&id) else {
            return;
        };
        let Some(mut shot) = entity.shot.clone() else {
            return;
        };
        let world = entity.world.clone();
        self.find_owner(id, &mut shot);
        if shot.rocket.is_some() {
            return self.step_rocket(id, &world, shot);
        }
        // Who is not here is returned to once back, as in vanilla.
        if shot.returns() && shot.owner.is_some() {
            return self.step_return(id, &world, shot);
        }
        let driven = matches!(shot.kind, Thrown::WindCharge | Thrown::SmallFireball);
        if driven && self.left_world(id, &world, &shot) {
            return;
        }
        if shot.flight.stuck {
            return self.step_stuck(id, &world, shot);
        }
        let Some(chunks) = self.chunks.get(&world) else {
            return;
        };
        let Some(physics) = chunks.providers.physics.as_ref().map(Arc::clone) else {
            return;
        };
        let spent = shot.arrow.as_ref().is_some_and(|a| a.spent);
        let in_the_way = if spent {
            Vec::new()
        } else {
            self.in_the_way(&world, &shot)
        };
        let (targets, boxes): (Vec<EntityId>, Vec<Aabb>) = in_the_way.into_iter().unzip();
        let Some(chunks) = self.chunks.get(&world) else {
            return;
        };
        let before = shot.flight.position;
        let hit = shot.flight.advance(&Blocks(chunks), &*physics, &boxes);
        let [_, y, _] = shot.flight.position;
        #[expect(clippy::cast_possible_truncation, reason = "a block coordinate")]
        let gone = !chunks.inside_height(y.floor() as i32) && y < -VOID;
        shot.left_owner |= !self.near_owner(&world, &shot);
        if let Some(hit) = hit {
            let target = match hit {
                Hit::Entity(index) => targets.get(index).copied(),
                Hit::Block(struck) => {
                    self.hit_block(&world, struck, &shot);
                    None
                }
            };
            match (shot.arrow.is_some(), target) {
                (false, _) if shot.kind == Thrown::WindCharge => {
                    return self.wind_charge_hit(id, &shot, hit, target);
                }
                (false, _) if shot.kind == Thrown::SmallFireball => {
                    return self.fireball_hit(id, &shot, hit, target);
                }
                (false, _) if shot.kind == Thrown::ExperienceBottle => {
                    return self.break_bottle(id, &shot, hit);
                }
                (false, _) => return self.hit(id, &shot, before, target),
                (true, Some(target)) => return self.arrow_hit(id, shot, target),
                (true, None) => self.arrow_stuck(&world, &mut shot),
            }
        }
        self.douse(id, &world, &mut shot, before);
        if gone {
            self.remove_entity(id);
            return;
        }
        self.keep_shot(id, shot);
    }

    /// What the block that a shot hit does, and counts for who shot it.
    pub(super) fn hit_block(&mut self, world: &str, struck: Struck, shot: &Shot) {
        self.shatter_pot(world, struck.block);
        if shot.arrow.as_ref().is_some_and(|a| a.enchanted.channeling) {
            self.channel_block(world, struck, shot.owner);
        }
        if shot.arrow.as_ref().is_some_and(|a| a.enchanted.burning) {
            self.light_campfire(world, struck.block);
        }
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let target = Editor::new(chunks, changed).struck(struck, shot.flight.is_arrow());
        if shot.arrow.is_none() && shot.potion.as_ref().is_some_and(|p| p.is_water()) {
            self.douse_fires(world, struck, shot.flight.velocity);
        }
        if let Some(owner) = shot.owner.filter(|_| target) {
            self.count(owner, StatType::Custom, "minecraft:target_hit", 1);
        }
    }

    /// Writes what a shot became into its entity.
    pub(super) fn keep_shot(&mut self, id: EntityId, shot: Box<Shot>) {
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.position = shot.flight.position;
            e.velocity = shot.flight.velocity;
            // What stands still points as it came.
            if !shot.flight.stuck {
                e.rotation = facing(shot.flight.velocity);
            }
            e.shot = Some(shot);
        }
    }

    /// The box of a player that a thing can hit.
    pub(crate) fn player_box(&self, world: &str, player: EntityId) -> Option<Aabb> {
        let there = self.members.get(&player).is_some_and(|w| w == world);
        let mode = self.worlds.client_of(player).map(|c| c.mode);
        let sneaking = self.bodies.get(&player).is_some_and(|b| b.stance.sneaking);
        let at = self.parts.positions.get(&player)?.block();
        let height = if sneaking { SNEAKING } else { STANDING };
        (there && mode != Some(GameMode::Spectator) && !self.deaths.is_dead(player))
            .then(|| Aabb::of_entity(at, PLAYER, height))
    }

    /// Whether the thrower is still in the way that the thing is about to fly.
    pub(super) fn near_owner(&self, world: &str, shot: &Shot) -> bool {
        let owner = shot.owner.and_then(|o| self.player_box(world, o));
        let way = shot
            .flight
            .body()
            .expanded(shot.flight.velocity)
            .shrunk(-1.0);
        owner.is_some_and(|owner| way.intersects(&owner))
    }

    /// The players, mobs and carts that a thing can hit, with their boxes.
    pub(super) fn in_the_way(&mut self, world: &str, shot: &Shot) -> Vec<(EntityId, Aabb)> {
        // As in vanilla, arrows and tridents fly past whom their owner may not hurt.
        let past = shot.arrow.is_some() && self.pvp_forbids(shot.owner, world);
        let players = self.players.values().filter_map(|&p| {
            let own = shot.owner == Some(p) && !shot.left_owner;
            if past || own || shot.has_passed(p) {
                return None;
            }
            Some((p, self.player_box(world, p)?))
        });
        let mobs = self.entities.all.iter().filter_map(|(&id, e)| {
            let body = mob_box(e)?;
            (e.world == world && !shot.has_passed(id)).then_some((id, body))
        });
        let carts = self
            .known_carts(world)
            .into_iter()
            .filter(|&(id, _)| !shot.has_passed(id))
            .map(|(id, at)| (id, Aabb::of_entity(at, WIDTH, HEIGHT)));
        players.chain(mobs).chain(carts).collect()
    }
}

fn mob_box(e: &Entity) -> Option<Aabb> {
    // Nothing meets a body that falls over.
    if e.wounds.is_dying() {
        return None;
    }
    let build = e.living.as_ref()?.build;
    let [height, ..] = build.heights;
    Some(Aabb::of_entity(
        e.position,
        f64::from(build.width),
        f64::from(height),
    ))
}
