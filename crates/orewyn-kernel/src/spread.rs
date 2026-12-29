//! Where the players without a point of their own appear around the world spawn: vanilla's
//! `PlayerSpawnFinder`, by the game rule `respawn_radius`
//! ([ADR-0450](../../../docs/adr/ADR-0450-a-configured-spawn-is-exact.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use orewyn_shared::world::HeightmapKind;
use orewyn_shared::world::behaviour::{BlockView as _, Pos};
use orewyn_shared::world::game_rules::RESPAWN_RADIUS;
use orewyn_shared::world::spawning::SpawnView as _;

use crate::model::GameMode;

use crate::kernel::chunks::{WorldChunks, chunk_of};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;
use crate::model::tickets::TicketKind;

mod split;
#[cfg(test)]
mod tests;

/// The most columns that one search tries, as vanilla.
const MAX_CANDIDATES: u32 = 1024;

/// How long a search waits for chunks to load.
const WAIT: u64 = 200;

/// The players that are being placed.
#[derive(Debug, Default)]
pub(crate) struct Spread {
    /// The new players that are not placed yet. The first look is in the next tick: the
    /// game mode of a join is set by then.
    joined: BTreeSet<EntityId>,
    /// The searches that wait for a chunk.
    searches: BTreeMap<EntityId, Search>,
}

#[derive(Debug, Clone, Copy)]
struct Search {
    offset: u32,
    next: u32,
    deadline: u64,
}

/// How far a search is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Found {
    /// A chunk that it has to read is loading.
    Waiting,
    /// The player appears at the spawn point itself.
    AtSpawn,
    At([f64; 3]),
}

/// How many columns a search of this radius tries.
fn candidates(radius: u32) -> u32 {
    let side = u64::from(radius) * 2 + 1;
    u32::try_from(side.saturating_mul(side)).map_or(MAX_CANDIDATES, |n| n.min(MAX_CANDIDATES))
}

/// The column, from the spawn point, that the search tries as number `index`: every column
/// once, in a scattered order that starts at `offset`.
fn column(radius: u32, offset: u32, index: u32) -> (i32, i32) {
    let count = u64::from(candidates(radius));
    let step = if count <= 16 { count - 1 } else { 17 };
    let at = (u64::from(offset) + step * u64::from(index)) % count;
    let side = u64::from(radius) * 2 + 1;
    let from_spawn = |v: u64| {
        i64::try_from(v).map_or(0, |v| {
            i32::try_from(v - i64::from(radius)).unwrap_or_default()
        })
    };
    (from_spawn(at % side), from_spawn(at / side))
}

/// The block that a player stands in at this column: above the first full block from the
/// top, unless a fluid is met first, and with room for its body.
fn standable(chunks: &WorldChunks, x: i32, z: i32) -> Option<Pos> {
    let top = chunks.surface(x, z, HeightmapKind::MotionBlocking)?;
    let traits = |p: Pos| chunks.state(p).and_then(|s| chunks.traits(s));
    let mut down = (chunks.min_y()..=top).rev();
    // ponytail: a full cube stands for a full top face, so no spawn on top slabs or stairs.
    // Upgrade path: the collision shapes of physics.
    let ground = down.find_map(|y| match traits([x, y, z]) {
        Some(t) if t.fluid => Some(None),
        Some(t) if t.full_cube => Some(Some(y)),
        _ => None,
    })??;
    let feet = ground + 1;
    let taken = |y: i32| traits([x, y, z]).is_some_and(|t| t.blocks_motion || t.fluid);
    (!taken(feet) && !taken(feet + 1)).then_some([x, feet, z])
}

impl State {
    /// Looks for the place of a player who is new, from the next tick on.
    pub(crate) fn spread_joined(&mut self, player: EntityId) {
        self.rest.spread.joined.insert(player);
    }

    pub(crate) fn forget_spread(&mut self, player: EntityId) {
        self.rest.spread.joined.remove(&player);
        self.rest.spread.searches.remove(&player);
    }

    /// One tick of the searches: a new player is moved to its place once it is found, and a
    /// dead one respawns.
    pub(crate) fn tick_spread(&mut self) {
        let spread = &self.rest.spread;
        let joined: Vec<EntityId> = spread.joined.iter().copied().collect();
        let waiting = spread.searches.keys();
        let respawns: Vec<EntityId> = waiting
            .filter(|p| !spread.joined.contains(p))
            .copied()
            .collect();
        for player in respawns {
            self.respawn(player);
        }
        for player in joined {
            self.place_joined(player);
        }
    }

    fn place_joined(&mut self, player: EntityId) {
        let world = self.members.get(&player).cloned();
        // Whoever moved or killed the player in the meantime, such as a plugin, has the
        // last word. A respawn looks for its own place.
        let Some(world) =
            world.filter(|w| !self.deaths.is_dead(player) && self.stands_on_spawn(player, w))
        else {
            self.forget_spread(player);
            return;
        };
        if let Found::At(position) = self.spread_spot(player, &world) {
            let row = self.worlds.row(&world);
            let rotation = row.map_or([0.0; 2], |r| r.rotation);
            self.apply_client(player, ClientOp::Teleport { position, rotation });
        }
    }

    fn stands_on_spawn(&self, player: EntityId, world: &str) -> bool {
        let spawn = self.worlds.row(world).map(|r| r.spawn);
        let at = self.activity.positions.get(&player);
        spawn.zip(at).is_some_and(|((x, _, z), p)| {
            (p.x - x).abs() < f64::EPSILON && (p.z - z).abs() < f64::EPSILON
        })
    }

    /// Where `player` appears around the spawn point of `world`. A search that is not
    /// `Waiting` is over.
    pub(crate) fn spread_spot(&mut self, player: EntityId, world: &str) -> Found {
        let found = self.search(player, world);
        if found != Found::Waiting {
            self.forget_spread(player);
        }
        found
    }

    fn search(&mut self, player: EntityId, world: &str) -> Found {
        let radius = self.spread_radius(player, world);
        let (Some((radius, [sx, sz])), Some(chunks)) = (radius, self.chunks.get(world)) else {
            return Found::AtSpawn;
        };
        let started = self.rest.spread.searches.get(&player).copied();
        let mut search = started.unwrap_or_else(|| {
            // The same from the same tick and player, so a replay finds the same place.
            let mut hasher = DefaultHasher::new();
            (self.tick, player).hash(&mut hasher);
            let offset = hasher.finish() % u64::from(candidates(radius));
            Search {
                offset: u32::try_from(offset).unwrap_or_default(),
                next: 0,
                deadline: self.tick + WAIT,
            }
        });
        while search.next < candidates(radius) {
            let (dx, dz) = column(radius, search.offset, search.next);
            let (x, z) = (sx.saturating_add(dx), sz.saturating_add(dz));
            let [bx, bz] = [x, z].map(f64::from);
            if chunks.full(chunk_of(bx, bz)).is_none() {
                if self.tick >= search.deadline {
                    return Found::AtSpawn;
                }
                self.rest.spread.searches.insert(player, search);
                self.keep_at(world, TicketKind::Portal, [bx, 0.0, bz]);
                return Found::Waiting;
            }
            if let Some([x, y, z]) = standable(chunks, x, z) {
                let [x, y, z] = [x, y, z].map(f64::from);
                return Found::At([x + 0.5, y, z + 0.5]);
            }
            search.next += 1;
        }
        Found::AtSpawn
    }

    /// The radius of the spread and the block of the spawn point, or `None` for a player
    /// who appears at the spawn point itself.
    fn spread_radius(&mut self, player: EntityId, world: &str) -> Option<(u32, [i32; 2])> {
        if self.player_settings.pinned_spawns.contains(world)
            || !matches!(
                self.game_mode(player),
                GameMode::Survival | GameMode::Creative
            )
        {
            return None;
        }
        // ponytail: none under a ceiling or without sky light, where vanilla starts from the
        // generator's height. Upgrade path: ask the generator for it.
        if !self.chunks.get(world)?.dimension().sky_light {
            return None;
        }
        let rules = self.rules.of(&self.commands.rules, &self.cfg, world);
        let radius = u32::try_from(rules.int(RESPAWN_RADIUS))
            .ok()
            .filter(|r| *r > 0)?;
        let (x, _, z) = self.worlds.row(world)?.spawn;
        let edge = self.border_of(world).bounds().distance(x, z).floor();
        let radius = if edge < f64::from(radius) {
            // At least one block, also at or beyond the border.
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "between 1 and the radius"
            )]
            {
                edge.max(1.0) as u32
            }
        } else {
            radius
        };
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a saved spawn is in the i32 range"
        )]
        let block = [x, z].map(|v| v.floor() as i32);
        Some((radius, block))
    }
}
