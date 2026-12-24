//! What an explosion does to minecarts.

use orewyn_shared::world::physics::Physics;

use super::Blast;
use super::entities::{EYES, impact};
use crate::kernel::minecart::{HEIGHT, Harm};
use crate::kernel::tick::State;

impl State {
    /// Pushes and harms the carts that the explosion reaches, which lights TNT carts.
    pub(super) fn hurt_carts(&mut self, world: &str, blast: Blast, physics: &dyn Physics) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let reached: Vec<(u64, Harm)> = chunks
            .carts
            .iter()
            .filter_map(|(number, cart)| {
                let (feet, eyes) = (cart.position, HEIGHT * EYES);
                let hit = impact(blast, chunks, physics, feet, eyes, cart.body())?;
                let harm = Harm {
                    amount: hit.damage,
                    ignites: true,
                    by: blast.owner,
                    push: hit.push,
                };
                Some((number, harm))
            })
            .collect();
        for (number, harm) in reached {
            self.damage_cart(world, number, harm);
        }
    }
}
