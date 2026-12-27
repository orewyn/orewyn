//! Carries out what plugins cause. An explosion, a bolt, bone meal and a tree go the way of
//! their vanilla causes, so they raise the same events.

use orewyn_shared::world::behaviour::{BlockView, Effect, Growing, Pos};
use orewyn_shared::world::ticks::TickRandom;

use super::effects::Cue;
use super::react::Reactor;
use super::write::Editor;
use crate::kernel::entities::EntityDeed;
use crate::kernel::explosion::{Blast, ToBlocks};
use crate::kernel::lightning::Cause;
use crate::kernel::structure_blocks::Stamp;
use crate::kernel::tick::State;
use crate::kernel::worlds::Op;

/// What a plugin causes.
#[derive(Debug, Clone)]
pub enum Deed {
    /// An explosion.
    Explode {
        /// Its centre.
        at: [f64; 3],
        /// Its strength in hundredths; TNT has 400.
        power: u32,
        /// Whether it lights fire.
        fire: bool,
        /// Whether it takes blocks.
        breaks: bool,
    },
    /// A bolt of lightning.
    Lightning {
        /// Where it strikes.
        at: [f64; 3],
        /// Only seen and heard.
        harmless: bool,
    },
    /// A block that breaks into its drops.
    Break([i32; 3]),
    /// One dose of bone meal.
    BoneMeal([i32; 3]),
    /// The tree of a sapling, at once.
    GrowTree([i32; 3]),
    /// A vanilla level event: a sound or particles.
    LevelEvent {
        /// The block where it happens.
        pos: [i32; 3],
        /// The number that the client knows it by.
        event: i32,
        /// What the event takes.
        data: i32,
    },
    /// Something of `host:entities/write` that the core runs.
    Entity(EntityDeed),
}

/// Keeps the rolls of a plugin's growth apart from the other random numbers.
const SALT: u64 = u64::from_le_bytes(*b"plugrows");

impl State {
    /// Applies the requests of `host:blocks/write`.
    pub(crate) fn blocks_asked(&mut self, op: Op) {
        match op {
            Op::SetBlocks(world, blocks, updates) => self.write_blocks(&world, &blocks, updates),
            Op::SetBiomes(world, biomes) => self.write_biomes(&world, &biomes),
            Op::SetBlockEntities(world, entities) => self.write_block_entities(&world, entities),
            Op::Cause(world, deed) => self.cause(&world, deed),
            Op::RestoreEntities {
                world,
                at,
                entities,
                ..
            } => {
                let as_saved = Stamp::default();
                self.stamp_entities(&world, at, &entities, &as_saved, true);
            }
            Op::RemoveRestored(world, mark) => self.remove_restored(&world, &mark),
            _ => {}
        }
    }

    /// Does `deed` in a world. Nothing happens where no chunk is loaded.
    pub(crate) fn cause(&mut self, world: &str, deed: Deed) {
        match deed {
            Deed::Explode {
                at,
                power,
                fire,
                breaks,
            } if self.has_block(world, at) => {
                let blast = Blast {
                    center: at,
                    #[allow(clippy::cast_precision_loss, reason = "at most 1600")]
                    radius: power as f32 / 100.0,
                    decay: false,
                    owner: None,
                    mob: None,
                    entity: None,
                    respawn_point: false,
                    spares_rails: false,
                    to_blocks: ToBlocks {
                        sets_fire: fire,
                        keeps_blocks: !breaks,
                    },
                };
                self.blocks.blasts.push_back((world.to_owned(), blast));
            }
            Deed::Lightning { at, harmless } if self.has_block(world, at) => {
                self.lightning_strikes(world, at, Cause::Plugin { harmless });
            }
            Deed::Explode { .. } | Deed::Lightning { .. } => {}
            Deed::Break(pos) => self.break_into_drops(world, pos),
            Deed::BoneMeal(pos) => self.grow_now(world, pos, Growing::BoneMeal),
            Deed::GrowTree(pos) => self.grow_now(world, pos, Growing::Tree),
            Deed::LevelEvent { pos, event, data } => {
                self.level_event(world, pos, event, data);
            }
            Deed::Entity(deed) => self.entity_deed(world, deed),
        }
    }

    fn level_event(&mut self, world: &str, pos: Pos, event: i32, data: i32) {
        let loaded = self.chunks.get(world).and_then(|c| c.state(pos));
        if loaded.is_some() {
            let changed = self.blocks.changed.entry(world.to_owned()).or_default();
            let effect = Effect::Level { event, data };
            changed.cues.push(Cue::new(pos, effect));
        }
    }

    fn has_block(&self, world: &str, at: [f64; 3]) -> bool {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let pos = at.map(|v| v.floor() as i32);
        let chunks = self.chunks.get(world);
        chunks.is_some_and(|c| c.state(pos).is_some())
    }

    fn break_into_drops(&mut self, world: &str, pos: Pos) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        if chunks.state(pos).is_none_or(|s| s == chunks.air()) {
            return;
        }
        self.empty_container(world, pos, false);
        if let Some(chunks) = self.chunks.get_mut(world) {
            let changed = self.blocks.changed.entry(world.to_owned()).or_default();
            Editor::new(chunks, changed).destroy(pos);
        }
    }

    fn grow_now(&mut self, world: &str, pos: Pos, how: Growing) {
        let watched = self.watched_changes();
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let [x, y, z] = pos.map(|v| u64::from(v.cast_unsigned()));
        let seed = chunks.seed().cast_unsigned();
        let mut random = TickRandom::new(&[seed, SALT, self.tick, x, y, z]);
        let done = chunks
            .providers
            .blocks
            .iter()
            .find_map(|b| b.grow_now(chunks, pos, how, &mut random));
        let Some(reaction) = done else {
            return;
        };
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        Reactor {
            editor: Editor::new(chunks, changed),
            world,
            actor: None,
            watched,
            deferred: &mut self.blocks.deferred,
        }
        .react(reaction);
    }
}
