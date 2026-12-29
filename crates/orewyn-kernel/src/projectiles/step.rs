//! The flights of one tick.

use crate::kernel::entities::{Role, dragon};
use std::sync::Arc;

use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::physics::{Aabb, BlockReader};

use super::impact::{Impacted, Met};
use super::{Hit, Shot, Struck, Thrown};
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Deed;
use crate::model::tickets::TicketKind;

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
        let mut flying = self.entities.all.with(Role::Shot);
        flying.retain(|id| {
            let e = self.entities.all.get(id);
            e.is_some_and(|e| self.simulates(e))
        });
        for id in flying {
            if !self.arrive_shot(id) {
                self.step_shot(id);
            }
        }
        self.keep_pearls();
        self.tick_clouds();
        self.tick_spins();
        self.tick_fishing();
    }

    /// Renews the ticket of the chunk of each ender pearl in the air, as vanilla does, so that
    /// it flies on with no player near. One whose chunk is still loading keeps its ticket too.
    fn keep_pearls(&mut self) {
        let shots = self.entities.all.with(Role::Shot);
        let pearls: Vec<(String, [f64; 3])> = shots
            .iter()
            .filter_map(|id| self.entities.all.get(id))
            .filter(|e| {
                e.shot
                    .as_ref()
                    .is_some_and(|s| s.kind == Thrown::EnderPearl)
            })
            .map(|e| (e.world().clone(), e.position))
            .collect();
        for (world, position) in pearls {
            self.keep_at(&world, TicketKind::EnderPearl, position);
        }
    }

    /// The thrown thing and its world, without gravity where vanilla's `NoGravity` says so.
    fn flying_shot(&self, id: EntityId) -> Option<(Box<Shot>, String)> {
        let entity = self.entities.all.get(&id)?;
        let mut shot = entity.shot.clone()?;
        // The clients are told of it too.
        if entity.no_gravity() {
            shot.flight.numbers.gravity = 0.0;
        }
        Some((shot, entity.world().clone()))
    }

    fn step_shot(&mut self, id: EntityId) {
        let Some((mut shot, world)) = self.flying_shot(id) else {
            return;
        };
        // It stands where it is until the plugins have decided on its hit.
        if shot.wait.waiting {
            return;
        }
        self.find_owner(id, &mut shot);
        shot.calm = shot.calm.saturating_sub(1);
        if shot.rocket.is_some() {
            return self.step_rocket(id, &world, shot);
        }
        // Who is not here is returned to once back, as in vanilla.
        if shot.returns() && shot.owner.is_some() {
            return self.step_return(id, &world, shot);
        }
        if shot.kind.driven() && self.left_world(id, &world, &shot) {
            return;
        }
        if shot.flight.stuck {
            return self.step_stuck(id, &world, shot);
        }
        if !self.steer_bullet(id, &world, &mut shot) {
            return;
        }
        let Some(chunks) = self.chunks.get(&world) else {
            return;
        };
        let Some(physics) = chunks.providers.physics.as_ref().map(Arc::clone) else {
            return;
        };
        let (targets, boxes) = self.can_hit(&world, &shot);
        let Some(chunks) = self.chunks.get(&world) else {
            return;
        };
        let before = shot.flight.position;
        // Water ends spit one tick after it got in, as vanilla's `isInWater` says so late.
        let doused = shot.kind == Thrown::LlamaSpit && shot.flight.wet;
        let hit = shot.flight.advance(&Blocks(chunks), &*physics, &boxes);
        let [_, y, _] = shot.flight.position;
        #[expect(clippy::cast_possible_truncation, reason = "a block coordinate")]
        let gone = !chunks.inside_height(y.floor() as i32) && y < -VOID;
        shot.left_owner |= !self.near_owner(&world, &shot);
        if self.through_gateway(id, &world, &mut shot, before) {
            return;
        }
        if let Some(hit) = hit {
            shot.wait.head = self.meets_head(hit, &targets, &boxes);
            let met = match hit {
                Hit::Entity(index) => targets.get(index).copied().map(Met::Entity),
                Hit::Block(struck) => Some(Met::Block(struck)),
            };
            if let Some(met) = met {
                let impacted = Impacted::Shot {
                    id,
                    world: world.clone(),
                    shot,
                    met,
                    before,
                };
                if let Some(impacted) = self.ask_impact(impacted) {
                    self.do_impact(impacted);
                }
                return;
            }
        }
        self.turn_bullet(id, &world, &mut shot);
        self.douse(id, &world, &mut shot, before);
        self.keep_or_end(id, shot, gone || doused);
    }

    /// Keeps a shot that flies on, and takes one away that ended without a hit.
    fn keep_or_end(&mut self, id: EntityId, shot: Box<Shot>, ended: bool) {
        if ended {
            self.remove_entity(id);
        } else {
            self.keep_shot(id, shot);
        }
    }

    /// Whether the box that a shot met is the head or the neck of an ender dragon.
    fn meets_head(&self, hit: Hit, targets: &[EntityId], boxes: &[Aabb]) -> bool {
        let Hit::Entity(index) = hit else {
            return false;
        };
        let target = targets.get(index);
        let parts = target.and_then(|t| dragon::parts(self.entities.all.get(t)?));
        let met = boxes.get(index);
        parts
            .zip(met)
            .is_some_and(|(parts, met)| parts[..dragon::BARE].contains(met))
    }

    /// The entities that a shot can hit on its way, and their boxes. A spent arrow hits none.
    fn can_hit(&mut self, world: &str, shot: &Shot) -> (Vec<EntityId>, Vec<Aabb>) {
        if shot.arrow.as_ref().is_some_and(|a| a.spent) {
            return Default::default();
        }
        self.in_the_way(world, shot).into_iter().unzip()
    }

    /// What the block that a shot hit does, and counts for who shot it.
    pub(super) fn hit_block(&mut self, world: &str, id: EntityId, struck: Struck, shot: &Shot) {
        self.shatter_pot(world, struck.block);
        if shot.arrow.as_ref().is_some_and(|a| a.enchanted.channeling) {
            self.channel_block(world, struck, shot.owner);
        }
        if shot.arrow.as_ref().is_some_and(|a| a.enchanted.burning) {
            self.light_campfire(world, struck.block);
        }
        self.answer_hit(world, id, struck, shot);
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let target = Editor::new(chunks, changed).struck(struck, shot.flight.is_arrow());
        if shot.arrow.is_none() && shot.potion.as_ref().is_some_and(|p| p.is_water()) {
            self.douse_fires(world, struck, shot.flight.velocity);
        }
        if let Some((owner, strength)) = shot.owner.zip(target) {
            self.interacted(owner, "target_hit");
            self.deed(owner, || Deed::HitTarget {
                strength,
                projectile: format!("minecraft:{}", shot.kind.entity()),
                at: struck.point,
            });
        }
    }

    /// Writes what a shot became into its entity.
    pub(super) fn keep_shot(&mut self, id: EntityId, mut shot: Box<Shot>) {
        if let Some(e) = self.entities.all.get_mut(&id) {
            // A death that the hit caused wrote to the entity after `shot` was taken.
            let kept = e.shot.as_mut().and_then(|s| s.arrow.as_mut());
            if let Some((arrow, kept)) = shot.arrow.as_mut().zip(kept) {
                arrow.killed = std::mem::take(&mut kept.killed);
            }
            e.position = shot.flight.position;
            e.velocity = shot.flight.velocity;
            // What stands still points as it came.
            if !shot.flight.stuck {
                e.rotation = facing(shot.flight.velocity);
            }
            e.shot = Some(shot);
        }
    }
}
