//! What an explosion and a gust do to minecarts and boats.

use orewyn_shared::world::physics::{Aabb, Physics};

use super::Blast;
use super::entities::{EYES, Impact, impact};
use crate::kernel::boat;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::minecart::HEIGHT;
use crate::kernel::tick::State;
use crate::kernel::vehicle::{Harm, chunk_at};

/// The carts that the blast reaches, with what it does to each.
fn reached(chunks: &WorldChunks, blast: Blast, physics: &dyn Physics) -> Vec<(u64, Impact)> {
    let carts = chunks.carts.iter();
    carts
        .filter_map(|(number, cart)| {
            let (feet, eyes) = (cart.position, HEIGHT * EYES);
            let hit = impact(blast, chunks, physics, feet, eyes, cart.body())?;
            Some((number, hit))
        })
        .collect()
}

/// The boats that the blast reaches, with what it does to each.
fn reached_boats(chunks: &WorldChunks, blast: Blast, physics: &dyn Physics) -> Vec<(u64, Impact)> {
    let boats = chunks.boats.iter();
    boats
        .filter_map(|(number, b)| {
            let body = Aabb::of_entity(b.position, boat::WIDTH, boat::HEIGHT);
            let eyes = boat::HEIGHT * EYES;
            let hit = impact(blast, chunks, physics, b.position, eyes, body)?;
            Some((number, hit))
        })
        .collect()
}

impl State {
    /// Pushes and harms the boats that the explosion reaches.
    pub(super) fn hurt_boats(&mut self, world: &str, blast: Blast, physics: &dyn Physics) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        for (number, hit) in reached_boats(chunks, blast, physics) {
            let harm = Harm {
                amount: hit.damage,
                by: blast.owner,
                push: hit.push,
                ..Harm::default()
            };
            self.damage_boat(world, number, harm);
        }
    }

    /// Pushes and harms the carts that the explosion reaches, which lights TNT carts.
    pub(super) fn hurt_carts(&mut self, world: &str, blast: Blast, physics: &dyn Physics) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        for (number, hit) in reached(chunks, blast, physics) {
            let harm = Harm {
                amount: hit.damage,
                ignites: true,
                by: blast.owner,
                push: hit.push,
            };
            self.damage_cart(world, number, harm);
        }
    }

    /// Pushes the carts that a gust reaches `multiplier` times as hard as an explosion. It
    /// does not harm them, so they neither wobble nor break.
    pub(super) fn blow_carts(&mut self, world: &str, blast: Blast, multiplier: f64) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let Some(physics) = chunks.providers.physics.clone() else {
            return;
        };
        for (number, hit) in reached(chunks, blast, &*physics) {
            let Some(at) = chunks.carts.shove(number, hit.push.map(|v| v * multiplier)) else {
                continue;
            };
            chunks.touch(chunk_at(at));
        }
        for (number, hit) in reached_boats(chunks, blast, &*physics) {
            let Some(boat) = chunks.boats.get_mut(number) else {
                continue;
            };
            let push = hit.push.map(|v| v * multiplier);
            boat.velocity = std::array::from_fn(|a| boat.velocity[a] + push[a]);
            let at = chunk_at(boat.position);
            chunks.touch(at);
        }
    }
}
