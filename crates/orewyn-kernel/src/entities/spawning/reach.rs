//! The chunks that may spawn mobs, and the lists that the cycle keeps from one tick to the
//! next, so that a tick in which nothing moves allocates nothing.

use std::collections::BTreeMap;

use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::spawning::Counted;
use orewyn_shared::world::{ChunkPos, Vec3};

use super::{REACH, chunk_of};
use crate::kernel::entities::Natural;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Section;

/// What [`State::tick_spawning`] fills in every tick. Each list keeps its room.
#[derive(Default)]
pub(crate) struct Scratch {
    /// The feet of the players of each world who are no spectator.
    pub(super) players: BTreeMap<String, Vec<[f64; 3]>>,
    pub(super) lists: Lists,
    pub(super) despawn: Despawn,
}

/// The lists of the cycle of one world.
#[derive(Default)]
pub(super) struct Lists {
    /// The chunks within reach of the players of each world.
    pub(super) reach: BTreeMap<String, Reach>,
    pub(super) chunks: Vec<ChunkPos>,
    pub(super) mobs: Vec<Counted<'static>>,
    pub(super) bodies: Vec<Aabb>,
    pub(super) feet: Vec<Vec3>,
}

/// The mobs that a tick despawns, and those whose age it counts.
#[derive(Default)]
pub(super) struct Despawn {
    pub(super) gone: Vec<EntityId>,
    pub(super) kept: Vec<(EntityId, Natural)>,
}

/// The chunks whose middle is within reach of a player, which only their feet decide.
#[derive(Default)]
pub(super) struct Reach {
    players: Vec<[f64; 3]>,
    /// In the order of x, then z, each once.
    chunks: Vec<ChunkPos>,
}

impl Reach {
    /// The chunks in reach of `players`, worked out again only when one of them moved.
    fn of(&mut self, players: &[[f64; 3]]) -> &[ChunkPos] {
        if self.players != players {
            self.players.clear();
            self.players.extend_from_slice(players);
            self.chunks.clear();
            for &player in players {
                let at = chunk_of(player);
                for x in at.x - REACH..=at.x + REACH {
                    for z in at.z - REACH..=at.z + REACH {
                        let middle = [(x << 4) + 8, (z << 4) + 8].map(f64::from);
                        let [dx, dz] = [middle[0] - player[0], middle[1] - player[2]];
                        if dx * dx + dz * dz < 128.0 * 128.0 {
                            self.chunks.push(ChunkPos { x, z });
                        }
                    }
                }
            }
            self.chunks.sort_unstable_by_key(|c| (c.x, c.z));
            self.chunks.dedup();
        }
        &self.chunks
    }
}

impl State {
    /// Puts the simulated chunks near a player into `out`.
    pub(super) fn spawn_chunks(
        &self,
        world: &str,
        players: &[[f64; 3]],
        reach: &mut BTreeMap<String, Reach>,
        out: &mut Vec<ChunkPos>,
    ) {
        out.clear();
        let (Some(chunks), Some(footprint)) =
            (self.chunks.get(world), self.activity.footprint(world))
        else {
            return;
        };
        if !reach.contains_key(world) {
            reach.insert(world.to_owned(), Reach::default());
        }
        let Some(reach) = reach.get_mut(world) else {
            return;
        };
        out.extend(reach.of(players).iter().copied().filter(|&pos| {
            let (x, z) = (f64::from(pos.x << 4), f64::from(pos.z << 4));
            chunks.full_entry(pos).is_some() && footprint.contains(&Section::of_block(x, z))
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reach_is_each_chunk_near_a_player_once_in_order_and_follows_moves() {
        let mut reach = Reach::default();
        let one = reach.of(&[[0.5, 64.0, 0.5]]).to_vec();
        assert!(one.is_sorted_by_key(|c| (c.x, c.z)));
        assert!(one.contains(&ChunkPos { x: 7, z: 0 }));
        assert!(!one.contains(&ChunkPos { x: 8, z: 0 }));
        // A second player at the same place adds no chunk twice.
        assert_eq!(reach.of(&[[0.5, 64.0, 0.5]; 2]), one);
        let moved = reach.of(&[[160.5, 64.0, 0.5]]);
        assert!(moved.contains(&ChunkPos { x: 10, z: 0 }));
        assert!(!moved.contains(&ChunkPos { x: 0, z: 0 }));
    }
}
