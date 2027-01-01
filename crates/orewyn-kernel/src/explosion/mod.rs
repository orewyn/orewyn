//! Explosions: one service for everything that explodes, as vanilla's `ServerExplosion`
//! ([ADR-0271](../../../../docs/adr/ADR-0271-explosions.md)). An explosion finds its blocks, then
//! hurts and pushes what is near, then takes the blocks.

mod asked;
mod blocks;
mod carts;
mod crystals;
mod entities;
mod exposure;
mod hanging;
mod mobs;
mod rays;
mod resistance;
mod wind;

use std::sync::Arc;

use crate::kernel::blocks::Blocks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;
use rays::reach;

pub(crate) use asked::Blasted;
pub(crate) use blocks::taken;
pub(crate) use rays::TNT_RADIUS;
pub(crate) use wind::BREEZE_CHARGE;

/// The most explosions of one world in one tick; the rest wait for the next one.
const MAX_PER_TICK: usize = 128;

/// One explosion that is due.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Blast {
    pub center: [f64; 3],
    pub radius: f32,
    /// Whether the loot of its blocks decays.
    pub decay: bool,
    /// The player who caused it.
    pub owner: Option<EntityId>,
    /// The mob that explodes, which its own explosion spares, or the one whose shot does.
    pub mob: Option<EntityId>,
    /// The type of the entity that explodes, unless it is the mob.
    pub entity: Option<&'static str>,
    /// The explosion of a bed or an anchor: it sets fire and kills in its own words.
    pub respawn_point: bool,
    /// The explosion of a lit TNT minecart: it leaves rails and what they lie on.
    pub spares_rails: bool,
    /// What it does to blocks, other than what its kind says.
    pub to_blocks: ToBlocks,
}

/// What a plugin may ask of an explosion.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ToBlocks {
    /// Lights fire where it reaches, as the explosion of a bed does, without its death words.
    pub sets_fire: bool,
    /// Hurts and pushes, and takes no block.
    pub keeps_blocks: bool,
    /// Holds no block up to more than a blue wither skull does, but the wither immune ones.
    pub withers: bool,
}

impl Blocks {
    /// Queues an explosion of `world`.
    pub(crate) fn queue_blast(&mut self, world: &str, blast: Blast) {
        let queue = self.blasts.entry(world.to_owned());
        queue.or_default().push_back(blast);
    }
}

impl State {
    /// Runs the explosions that the blocks of this tick set off, one after the other.
    pub(crate) fn explode_due(&mut self) {
        self.settle_carts();
        for (world, c) in &mut self.blocks.changed {
            for blast in std::mem::take(&mut c.blasts) {
                let queue = self.blocks.blasts.entry(world.clone()).or_default();
                queue.push_back(blast);
            }
        }
        let mut due: Vec<(String, Blast)> = Vec::new();
        for (world, queue) in &mut self.blocks.blasts {
            let taken = queue.drain(..queue.len().min(MAX_PER_TICK));
            due.extend(taken.map(|b| (world.clone(), b)));
        }
        for (world, blast) in due {
            self.explode(&world, blast);
        }
    }

    pub(crate) fn explode(&mut self, world: &str, blast: Blast) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        debug_assert!(reach(blast.radius).is_finite());
        let tags = Arc::clone(&self.commands.block_tags);
        let immune = tags.get("minecraft:wither_immune");
        let softens = immune.filter(|_| blast.to_blocks.withers);
        let exploded = taken(
            chunks,
            blast.center,
            blast.radius,
            blast.spares_rails,
            softens,
        );
        let pushed = self.hurt_by(world, blast);
        self.show_explosion(world, blast, exploded.len(), &pushed);
        let from = block_of(blast.center);
        let fire = (blast.respawn_point || blast.to_blocks.sets_fire).then(|| exploded.clone());
        if !blast.to_blocks.keeps_blocks {
            self.blow_up(world, blast, exploded);
        }
        if let Some(positions) = fire {
            self.set_fire(world, from, &positions);
        }
    }
}
