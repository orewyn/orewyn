//! What an explosion and a gust do to minecarts.

use orewyn_shared::world::physics::Physics;

use super::Blast;
use super::entities::{EYES, Impact, impact};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::minecart::{HEIGHT, Harm, chunk_at};
use crate::kernel::tick::State;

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

impl State {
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
    }
}
