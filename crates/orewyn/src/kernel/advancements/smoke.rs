//! Whether the smoke of a campfire reaches a block, as vanilla's `isSmokeyPos`.

use orewyn_shared::world::behaviour::{BlockView as _, Pos};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How far above a lit campfire its smoke reaches.
const REACH: i32 = 5;

/// The sides of the post in the middle of a block that smoke rises through.
const POST: std::ops::Range<f64> = 0.375..0.625;

impl State {
    /// Whether a lit campfire is up to five blocks under `pos`. The first block that
    /// stands in the way of the smoke lets it pass only from the block right under it.
    pub(super) fn is_smokey(&self, player: EntityId, pos: Pos) -> bool {
        let Some(chunks) = self.members.get(&player).and_then(|w| self.chunks.get(w)) else {
            return false;
        };
        let Some(registry) = chunks.registry() else {
            return false;
        };
        let lit = |[x, y, z]: Pos, down: i32| {
            let state = chunks.state([x, y - down, z]);
            state.is_some_and(|state| {
                let name = registry.block_name(state);
                name.is_some_and(|n| n.ends_with("campfire"))
                    && registry
                        .state(state)
                        .is_some_and(|s| s.pairs().any(|p| p == ("lit", "true")))
            })
        };
        let in_the_way = |[x, y, z]: Pos, down: i32| {
            let physics = chunks.providers.physics.as_deref();
            let state = chunks.state([x, y - down, z]);
            state.zip(physics).is_some_and(|(state, physics)| {
                let across = |min: f64, max: f64| min < POST.end && max > POST.start;
                physics
                    .boxes(state)
                    .iter()
                    .any(|b| across(b.min[0], b.max[0]) && across(b.min[2], b.max[2]))
            })
        };
        for down in 1..=REACH {
            if lit(pos, down) {
                return true;
            }
            if in_the_way(pos, down) {
                return lit(pos, down + 1);
            }
        }
        false
    }
}
