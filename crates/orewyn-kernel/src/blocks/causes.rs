//! Carries out what plugins cause. An explosion, a bolt, bone meal and a tree go the way of
//! their vanilla causes, so they raise the same events.

use orewyn_shared::world::behaviour::{BlockView, Effect, Growing, Pos};
use orewyn_shared::world::ticks::{TickPriority, TickRandom};

use super::effects::Cue;
use super::react::Reactor;
use super::write::Editor;
use crate::kernel::entities::EntityDeed;
use crate::kernel::explosion::{Blast, ToBlocks};
use crate::kernel::lightning::Cause;
use crate::kernel::structure_blocks::Stamp;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;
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
    /// Ticks of blocks and fluids that a plugin schedules, with the tick of blocks that the
    /// plugin read, which their delays count from.
    Schedule(Option<i64>, Vec<AskedTick>),
}

/// One tick that a plugin schedules, for the block or the fluid that is then at the position.
#[derive(Debug, Clone, Copy)]
pub struct AskedTick {
    /// Where.
    pub pos: Pos,
    /// Ticks until it is due, counted as [`Deed::Schedule`] says.
    pub delay: u32,
    /// Its priority.
    pub priority: TickPriority,
    /// Whether it is a tick of the fluid, not of the block.
    pub fluid: bool,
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
                        withers: false,
                    },
                };
                self.blocks.blasts.push_back((world.to_owned(), blast));
            }
            Deed::Lightning { at, harmless } if self.has_block(world, at) => {
                self.lightning_strikes(world, at, Cause::Plugin { harmless });
            }
            Deed::Explode { .. } | Deed::Lightning { .. } => {}
            Deed::Break(pos) => self.break_into_drops(world, pos),
            Deed::BoneMeal(pos) => {
                if self.meal_claimed(world, pos).is_none() {
                    self.grow_now(world, pos, Growing::BoneMeal);
                }
            }
            Deed::GrowTree(pos) => self.grow_now(world, pos, Growing::Tree),
            Deed::LevelEvent { pos, event, data } => {
                self.level_event(world, pos, event, data);
            }
            Deed::Entity(deed) => self.entity_deed(world, deed),
            Deed::Schedule(read_at, ticks) => self.schedule_asked(world, read_at, &ticks),
        }
    }

    /// A tick is due as long after `read_at` as its delay says, however long the write took.
    /// So a tick that is copied is due with the one that it is a copy of.
    fn schedule_asked(&mut self, world: &str, read_at: Option<i64>, ticks: &[AskedTick]) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let now = chunks.now();
        let late = now.saturating_sub(read_at.unwrap_or(now)).max(0);
        for t in ticks {
            let delay = i64::from(t.delay).saturating_sub(late).max(0);
            let delay = u32::try_from(delay).unwrap_or(u32::MAX);
            if t.fluid {
                chunks.schedule_fluid_tick(t.pos, delay, t.priority);
            } else {
                chunks.schedule_tick(t.pos, delay, t.priority);
            }
        }
    }

    pub(crate) fn level_event(&mut self, world: &str, pos: Pos, event: i32, data: i32) {
        let loaded = self.chunks.get(world).and_then(|c| c.state(pos));
        if loaded.is_some() {
            let changed = self.blocks.changed.entry(world.to_owned()).or_default();
            let effect = Effect::Level { event, data };
            changed.cues.push(Cue::new(pos, effect));
        }
    }

    fn has_block(&self, world: &str, at: [f64; 3]) -> bool {
        let chunks = self.chunks.get(world);
        chunks.is_some_and(|c| c.state(block_of(at)).is_some())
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
