//! What an explosion does to frames, paintings and armour stands: it breaks those it reaches,
//! unless it leaves blocks alone or what exploded is under water, as vanilla's
//! `BlockAttachedEntity` and `ArmorStand`.

use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::physics::Physics;
use orewyn_shared::world::{PlacedBody, SavedPlaced};

use super::Blast;
use super::entities::impact;
use crate::kernel::events::wire::BreakCause;
use crate::kernel::placed::{Change, Unprompted, breakable};
use crate::kernel::structure_blocks::placed_box;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;

impl State {
    /// Takes away the end crystals, stands, frames and paintings that the explosion reaches.
    pub(super) fn break_placed(&mut self, world: &str, blast: Blast, physics: &dyn Physics) {
        self.break_crystals(world, blast, physics);
        self.break_hung(world, blast, physics);
    }

    fn break_hung(&mut self, world: &str, blast: Blast, physics: &dyn Physics) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        // A bed and a respawn anchor are blocks, which water does not put out.
        let thing = blast.entity.is_some() || blast.mob.is_some();
        let wet = || {
            let state = chunks.state(block_of(blast.center));
            state.is_some_and(|s| physics.is_water(s))
        };
        if blast.to_blocks.keeps_blocks || (thing && wet()) {
            return;
        }
        let reached: Vec<SavedPlaced> = chunks
            .placed_chunks()
            .flat_map(|c| c.placed.clone().unwrap_or_default())
            .filter(|p| {
                let body = || placed_box(p, self.hanging_size(p));
                let stand = matches!(&p.body, PlacedBody::Stand(s) if breakable(p, s, false));
                (p.hangs().is_some() || stand)
                    && impact(blast, chunks, physics, p.position.into(), 0.0, body()).is_some()
            })
            .collect();
        for placed in reached {
            let mob = blast.mob.is_some();
            if self.may_harm_hanging(world, &placed, blast.owner, mob) {
                let burst = Unprompted {
                    uuid: placed.uuid,
                    change: Change::Destroy,
                    cause: BreakCause::Explosion,
                    mob,
                };
                self.harm_hanging(world, &placed, blast.owner, burst);
            }
        }
    }
}
