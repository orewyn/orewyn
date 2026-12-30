//! What an explosion does to blocks: the rays, the event, the loot and the TNT that it lights.

use std::collections::BTreeSet;

use orewyn_random::{LegacyRandom, RandomSource as _};
use orewyn_shared::world::behaviour::{BlockView as _, Flags, Pos};
use orewyn_shared::world::ticks::Cause;

use super::Blast;
use super::rays::{Met, exploded};
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::events::wire::BlockChange;
use crate::kernel::minecart::rail;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;

/// The fuse of TNT that an explosion lit: from an eighth to three eighths of the usual one.
const SHORT_FUSE: (u16, i32) = (10, 20);
/// The most that a block resists a blue wither skull.
const WITHERED: f32 = 0.8;

/// The positions that an explosion takes in the world as it is now, air included.
pub(crate) fn taken(
    chunks: &mut WorldChunks,
    center: [f64; 3],
    radius: f32,
    spares_rails: bool,
    softens: Option<&BTreeSet<String>>,
) -> Vec<Pos> {
    let mut random = std::mem::replace(&mut chunks.blasts, LegacyRandom::new(0));
    // A rail, or what a rail lies on.
    let mut spared = Vec::new();
    let mut found = exploded(
        center,
        radius,
        || random.next_float(),
        |pos| {
            if !chunks.inside_height(pos[1]) {
                return Met::Outside;
            }
            let resistance = chunks
                .state(pos)
                .and_then(|s| chunks.behaviour(s)?.blast_resistance(s));
            let rails = spares_rails
                && resistance.is_some()
                && [pos, [pos[0], pos[1].saturating_add(1), pos[2]]]
                    .into_iter()
                    .any(|p| rail::is_rail(chunks, p));
            if rails {
                spared.push(pos);
                return Met::Block(0.0);
            }
            let soft = softens.filter(|immune| {
                let name = chunks.block_name_at(pos);
                name.is_some_and(|name| !immune.contains(name))
            });
            let resistance = resistance.map(|r| soft.map_or(r, |_| r.min(WITHERED)));
            resistance.map_or(Met::Air, Met::Block)
        },
    );
    chunks.blasts = random;
    found.retain(|pos| !spared.contains(pos));
    found
}

/// Vanilla takes the blocks in a random order.
fn shuffled(chunks: &mut WorldChunks, mut blocks: Vec<Pos>) -> Vec<Pos> {
    for last in (1..blocks.len()).rev() {
        let bound = i32::try_from(last + 1).unwrap_or(i32::MAX);
        let other = usize::try_from(chunks.blasts.next_int_bounded(bound)).unwrap_or(0);
        blocks.swap(last, other);
    }
    blocks
}

impl State {
    /// Takes the blocks of an explosion, or raises `orewyn:block/explode` for each when a
    /// plugin watches it.
    pub(super) fn blow_up(&mut self, world: &str, blast: Blast, blocks: Vec<Pos>) {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "radii are small whole numbers"
        )]
        let cause = Cause::Explosion(blast.decay.then_some(blast.radius as u8));
        let watched = self.watched_changes().watches(cause);
        let from = block_of(blast.center);
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        for pos in shuffled(chunks, blocks) {
            let Some(chunks) = self.chunks.get_mut(world) else {
                return;
            };
            let air = chunks.air();
            let Some(was) = chunks.state(pos).filter(|&s| s != air) else {
                continue;
            };
            if watched {
                let change = BlockChange {
                    from,
                    blocks: vec![(pos, air)],
                    was,
                    cause,
                    owner: blast.owner,
                };
                self.defer_change(world, change);
            } else {
                self.blow_block(world, pos, cause, blast.owner);
            }
        }
    }

    /// Vanilla's fire of an explosion: in a third of the places that it took and that have
    /// something solid under them.
    ///
    /// A plugin that watches `orewyn:block/ignite` decides each flame, so that what keeps fire
    /// from spreading into a claim keeps this out too.
    ///
    /// `ponytail:` while a plugin watches `orewyn:block/explode` the blocks go a tick later, so
    /// only what was air already burns. Upgrade path: light it as the blocks are taken.
    pub(super) fn set_fire(&mut self, world: &str, from: Pos, positions: &[Pos]) {
        let watched = self.watched_changes().watches(Cause::Ignite);
        for &pos in positions {
            let Some(chunks) = self.chunks.get_mut(world) else {
                return;
            };
            if chunks.blasts.next_int_bounded(3) != 0 {
                continue;
            }
            let lit = chunks
                .providers
                .blocks
                .iter()
                .find_map(|b| b.explosion_fire(&chunks.near(), pos));
            let (Some(fire), Some(was)) = (lit, chunks.state(pos)) else {
                continue;
            };
            if watched {
                let change = BlockChange {
                    from,
                    blocks: vec![(pos, fire)],
                    was,
                    cause: Cause::Ignite,
                    owner: None,
                };
                self.defer_change(world, change);
            } else {
                let changed = self.blocks.changed.entry(world.to_owned()).or_default();
                Editor::new(chunks, changed).change(pos, fire, Flags::ALL);
            }
        }
    }

    /// Takes one block: its loot drops, or TNT is primed with a short fuse.
    pub(crate) fn blow_block(
        &mut self,
        world: &str,
        pos: Pos,
        cause: Cause,
        owner: Option<EntityId>,
    ) {
        let Cause::Explosion(radius) = cause else {
            return;
        };
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let air = chunks.air();
        let Some(state) = chunks.state(pos).filter(|&s| s != air) else {
            return;
        };
        let explosive = chunks
            .behaviour(state)
            .is_some_and(|b| b.is_explosive(state));
        if !explosive {
            self.empty_container(world, pos, false);
        }
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let (short, spread) = SHORT_FUSE;
        let fuse = short + u16::try_from(chunks.blasts.next_int_bounded(spread)).unwrap_or(0);
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let mut editor = Editor::new(chunks, changed);
        if explosive {
            editor.spawn_tnt(pos, fuse, owner);
        }
        editor.change(pos, air, Flags::ALL);
        if !explosive {
            self.drop_block(world, pos, state, None, radius.map(f32::from));
            // As vanilla, only an explosion that a player set off gives experience.
            if let Some(owner) = owner.filter(|o| self.inventories.players.contains_key(o)) {
                let points = self.block_experience(world, pos, state, Some((owner, false)));
                self.drop_experience(world, pos, points);
            }
        }
    }
}
