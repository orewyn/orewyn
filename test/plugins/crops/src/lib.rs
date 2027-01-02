//! The test plugin of claimed blocks: each random tick of wheat grows it by one stage, and the
//! crop says how many calls and ticks it saw once it is ripe. The other hooks each put a block
//! of their own above the block that they were called for. Steps, falls and what powder snow put out are logged, and a
//! fall of 6 blocks or more breaks the block. A brush is held on the block for two seconds,
//! which logs each step and the end, and wears by one after ten ticks. Flint takes the block
//! away, a hit plays a note and takes a dandelion away, and a claimed observer pulses as vanilla's does. With the weather ticks it marks the
//! ground of each column with what falls there.
#![no_std]

use orewyn::blocks::{
    BlockUse, Cause, Falls, HeldUse, ItemCost, Level, React, Reaction, Side, Strike, StrikeOutcome,
};
use orewyn::events::HitTarget;
use orewyn::prelude::*;

/// The stages of wheat.
const STAGES: u32 = 8;

#[orewyn::plugin(id = "test:crops")]
#[derive(Default)]
struct Crops {
    /// The state of wheat at stage 0, once asked for; the others follow it. The block states
    /// are not there yet when the plugin starts.
    seedling: Option<u32>,
    /// Who has stepped, so that each is said once.
    walkers: Vec<String>,
    /// The states of the observers of the clocks, once asked for.
    observers: Vec<BlockState>,
}

/// The facings of the observers of the clocks.
const FACINGS: [&str; 2] = ["south", "north"];

fn observer_state(facing: &str, powered: bool) -> String {
    format!("minecraft:observer[facing={facing},powered={powered}]")
}

/// The name of a player, or the type of a mob.
fn named(ctx: &Ctx, who: &HitTarget) -> String {
    match who {
        HitTarget::Player(player) => ctx.player_name(*player).unwrap_or_default(),
        HitTarget::Entity(mob) => mob.kind.clone(),
    }
}

/// Sets `block` above `at`.
fn mark(ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, block: &str) {
    let above = BlockPos::new(at.x, at.y + 1, at.z);
    let marked = ctx.block_state(block).and_then(|s| level.set(above, s));
    if let Err(e) = marked {
        ctx.warn(format!("could not mark with {block}: {e}"));
    }
}

/// The block above `at`.
fn up(at: BlockPos) -> BlockPos {
    BlockPos::new(at.x, at.y + 1, at.z)
}

/// The plugin while one of its changes is made.
struct Inside<'a> {
    crops: &'a mut Crops,
    ctx: &'a mut Ctx,
}

impl React for Inside<'_> {
    fn react(&mut self, level: &mut Level<'_>, reaction: Reaction) {
        let (crops, ctx) = (&mut *self.crops, &mut *self.ctx);
        match reaction {
            Reaction::NeighbourChanged { at, source } => crops.told(ctx, level, at, source),
            Reaction::ShapeChanged { at, side } => crops.shaped(ctx, level, at, side),
            Reaction::Placed { at, old } => crops.set_down(ctx, level, at, old),
            Reaction::Removed { at, old } => crops.gone(ctx, level, at, old),
            _ => {}
        }
    }
}

#[orewyn::handlers(id = "test:crops")]
impl Crops {
    #[orewyn::random_tick]
    fn grow(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
        if level.get(at) == ctx.block_state("minecraft:sponge").ok() {
            if let Err(e) = level.schedule(at, 2, 0) {
                ctx.warn(format!("could not schedule: {e}"));
            }
            return;
        }
        let leaves =
            ctx.block_state("minecraft:oak_leaves[distance=7,persistent=false,waterlogged=false]");
        if level.get(at) == leaves.ok() {
            Self::change(ctx, level, Cause::Decay, at, "minecraft:air");
            return;
        }
        if self.seedling.is_none() {
            self.seedling = ctx.block_state("minecraft:wheat[age=0]").ok().map(|s| s.0);
        }
        let (Some(BlockState(state)), Some(seedling)) = (level.get(at), self.seedling) else {
            return;
        };
        let Some(age) = state.checked_sub(seedling).filter(|&a| a < STAGES - 1) else {
            return;
        };
        if let Err(e) = level.set(at, BlockState(state + 1)) {
            ctx.warn(format!("crops could not grow: {e}"));
        } else if age + 2 == STAGES {
            ctx.info("crops ripened a wheat");
        }
    }

    /// Marks the ground of each column with what the weather tick said falls on it. Obsidian
    /// makes the plugin fail.
    #[orewyn::weather_tick]
    fn weather(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, falls: Falls) {
        let below = BlockPos::new(at.x, at.y - 1, at.z);
        let ground = level.get(below);
        assert!(
            ground != ctx.block_state("minecraft:obsidian").ok(),
            "crops met obsidian"
        );
        let mark = match falls {
            Falls::Nothing => "minecraft:iron_block",
            Falls::Rain => "minecraft:diamond_block",
            Falls::Snow => "minecraft:gold_block",
        };
        let stone = ctx.block_state("minecraft:stone").ok();
        let marks = ["minecraft:iron_block", "minecraft:diamond_block", "minecraft:gold_block"];
        // Only the ground of the test is marked, and marked again when the weather changes.
        if ground == stone || marks.iter().any(|m| ground == ctx.block_state(m).ok()) {
            match ctx.block_state(mark).and_then(|s| level.set(below, s)) {
                Ok(()) => {}
                Err(e) => ctx.warn(format!("could not mark the weather: {e}")),
            }
        }
    }

    #[orewyn::scheduled_tick]
    fn due(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
        if let Some((facing, powered)) = self.observer(ctx, level, at) {
            self.pulse(ctx, level, at, facing, powered);
            return;
        }
        mark(ctx, level, at, "minecraft:gold_block");
    }

    #[orewyn::neighbour_changed]
    fn told(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, source: BlockState) {
        // Only stone is marked, so that the mark's own update is not.
        if ctx.block_state("minecraft:stone").ok() == Some(source) {
            mark(ctx, level, at, "minecraft:iron_block");
        }
    }

    #[orewyn::shape_changed]
    fn shaped(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, side: Side) {
        if let Some((_, powered)) = self.observer(ctx, level, at) {
            if !powered && let Err(e) = level.schedule(at, 2, 0) {
                ctx.warn(format!("could not schedule: {e}"));
            }
            return;
        }
        // The mark is above, so its own update is not marked again.
        let block = match side {
            Side::East => "minecraft:diamond_block",
            Side::West => "minecraft:obsidian",
            _ => return,
        };
        mark(ctx, level, at, block);
    }

    #[orewyn::placed]
    fn set_down(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, _old: BlockState) {
        if level.get(at) == ctx.block_state("minecraft:lodestone").ok() {
            ctx.info(format!("crops placed a lodestone at {}", at.y));
            if at.y == 71 {
                self.set_in_order(ctx, level, up(at), "minecraft:lodestone");
            }
            return;
        }
        if level.get(at) == ctx.block_state("minecraft:target").ok() {
            self.stack(ctx, level, at);
            return;
        }
        mark(ctx, level, at, "minecraft:emerald_block");
    }

    #[orewyn::removed]
    fn gone(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, old: BlockState) {
        if Some(old) == ctx.block_state("minecraft:lodestone").ok() {
            ctx.info(format!("crops removed a lodestone at {}", at.y));
            return;
        }
        mark(ctx, level, at, "minecraft:lapis_block");
    }

    #[orewyn::entity_inside]
    fn touched(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
        mark(ctx, level, at, "minecraft:redstone_block");
    }

    #[orewyn::stepped_on]
    fn walked(
        &mut self,
        ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        who: &HitTarget,
        _sneaking: bool,
    ) {
        let name = named(ctx, who);
        if !self.walkers.contains(&name) {
            ctx.info(format!("crops felt a step of {name}"));
            self.walkers.push(name);
        }
    }

    #[orewyn::doused]
    fn put_out(
        &mut self,
        ctx: &mut Ctx,
        _level: &mut Level<'_>,
        at: BlockPos,
        who: &HitTarget,
        may_interact: bool,
    ) {
        let name = named(ctx, who);
        let BlockPos { x, y, z } = at;
        ctx.info(format!(
            "crops put out {name} at {x} {y} {z}, may change it: {may_interact}"
        ));
    }

    #[orewyn::fallen_on]
    fn landed(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        who: &HitTarget,
        fallen: f64,
    ) {
        let name = named(ctx, who);
        ctx.info(format!("crops felt {name} fall {fallen:.0}"));
        if fallen > 5.5
            && let Err(e) = level.destroy(at)
        {
            ctx.warn(format!("could not break: {e}"));
        }
    }

    #[orewyn::block_event]
    fn happened(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, id: u8, _param: u8) {
        if id == 1 {
            mark(ctx, level, at, "minecraft:coal_block");
        }
    }

    #[orewyn::hold_use]
    fn holds(
        &mut self,
        ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _used: BlockUse,
        item: &str,
    ) -> u32 {
        if item != "minecraft:brush" {
            return 0;
        }
        ctx.info("crops holds a brush");
        40
    }

    #[orewyn::held_use]
    fn brushes(
        &mut self,
        ctx: &mut Ctx,
        _level: &mut Level<'_>,
        at: BlockPos,
        held: HeldUse,
        _item: &str,
    ) -> u32 {
        if held.ticks == 1 || held.ticks == 10 {
            let (x, y, z, face) = (at.x, at.y, at.z, held.face);
            ctx.info(format!(
                "crops brushes {x} {y} {z} side {face} tick {}",
                held.ticks
            ));
        }
        u32::from(held.ticks == 10)
    }

    #[orewyn::held_use_ended]
    fn let_go(
        &mut self,
        ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        held: HeldUse,
        item: &str,
    ) {
        ctx.info(format!("crops let go of {item} after {}", held.ticks > 0));
    }

    /// The facing and the power of the observer at `at`. Only the two facings of the
    /// clocks of the tests are known.
    fn observer(
        &mut self,
        ctx: &Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
    ) -> Option<(usize, bool)> {
        let state = level.get(at)?;
        if self.observers.is_empty() {
            let states = FACINGS
                .iter()
                .flat_map(|facing| [false, true].map(|powered| observer_state(facing, powered)));
            self.observers = states.filter_map(|s| ctx.block_state(&s).ok()).collect();
        }
        let n = self.observers.iter().position(|&o| o == state)?;
        Some((n / 2, n % 2 == 1))
    }

    /// Vanilla's observer: a pulse of 2 ticks, 2 ticks after the block in front changed.
    fn pulse(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        facing: usize,
        powered: bool,
    ) {
        // The clock of the ordering test says each turn.
        if at.y == 72 {
            ctx.info(format!("crops turns the observer {}", FACINGS[facing]));
        }
        let done = ctx
            .block_state(&observer_state(FACINGS[facing], !powered))
            .and_then(|s| {
                // The observer in front hears of it before this one schedules its tick.
                let mut inside = Inside { crops: self, ctx };
                level.in_order(&mut inside, |level| level.set_flagged(at, s, 2))
            })
            .and_then(|()| {
                if powered {
                    Ok(())
                } else {
                    level.schedule(at, 2, 0)
                }
            });
        if let Err(e) = done {
            ctx.warn(format!("a clock stopped: {e}"));
        }
    }

    /// Sets `block` at `at` and runs the hooks of the blocks of the plugin inside.
    fn set_in_order(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, block: &str) {
        let done = ctx.block_state(block).and_then(|s| {
            let mut inside = Inside { crops: self, ctx };
            level.in_order(&mut inside, |level| level.set(at, s))
        });
        match done {
            Ok(()) => ctx.info(format!("crops set {block} at {}", at.y)),
            Err(e) => ctx.warn(format!("could not set {block}: {e}")),
        }
    }

    /// A target builds two lodestones on itself, the second from the hook of the first, and
    /// takes the first away.
    fn stack(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
        self.set_in_order(ctx, level, up(at), "minecraft:lodestone");
        self.set_in_order(ctx, level, up(at), "minecraft:air");
    }

    /// Changes the block at `at` for `cause`.
    fn change(ctx: &mut Ctx, level: &mut Level<'_>, cause: Cause, at: BlockPos, to: &str) {
        let done = ctx
            .block_state(to)
            .and_then(|s| level.change(cause, at, &[(at, s)]));
        match done {
            Ok(applied) => ctx.info(format!("changed to {to} at once: {applied}")),
            Err(e) => ctx.warn(format!("could not change to {to}: {e}")),
        }
    }

    /// A claimed bell counts as rung, TNT is primed and every other block breaks.
    #[orewyn::struck]
    fn hit(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        strike: &Strike,
    ) -> StrikeOutcome {
        ctx.info(format!(
            "struck by {} on {}",
            strike.projectile, strike.face
        ));
        mark(ctx, level, at, "minecraft:lapis_block");
        let is = |block: &str| ctx.block_state(block).ok();
        let (amethyst, tnt) = (is("minecraft:amethyst_block"), is("minecraft:tnt"));
        match level.get(at) {
            state if state == amethyst => StrikeOutcome::Break,
            state if state == tnt => StrikeOutcome::Prime,
            _ => StrikeOutcome::Nothing,
        }
    }

    /// A struck block is marked.
    #[orewyn::lightning_struck]
    fn shocked(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> bool {
        mark(ctx, level, at, "minecraft:lapis_block");
        true
    }

    #[orewyn::bone_meal]
    fn fed(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> bool {
        mark(ctx, level, at, "minecraft:waxed_copper_block");
        true
    }

    #[orewyn::grow_tree]
    fn felled(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> bool {
        mark(ctx, level, at, "minecraft:oxidized_copper");
        true
    }

    #[orewyn::grew]
    fn grew(&mut self, ctx: &mut Ctx, reply: &Answer<bool>) {
        ctx.info(format!("grew: {:?}", reply.result));
    }

    /// Glowstone does not grow.
    #[orewyn::on("orewyn:block/grow")]
    fn refuse(&mut self, ctx: &mut Ctx, event: &BlockGrow) -> Decisions<BlockGrow> {
        if ctx.block_state("minecraft:glowstone").ok() == Some(event.state) {
            return Decisions::new().cancel();
        }
        Decisions::new()
    }

    /// A hit plays a note, counts `play_noteblock` and takes a dandelion away.
    #[orewyn::hit_block]
    fn struck_by_hand(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        player: PlayerHandle,
    ) {
        let name = ctx.player_name(player).unwrap_or_default();
        let there = level.get(at);
        let is = |ctx: &mut Ctx, block| there == ctx.block_state(block).ok();
        let flower = is(ctx, "minecraft:dandelion");
        let air = is(ctx, "minecraft:air");
        ctx.info(format!("crops felt a hit of {name}, on air: {air}"));
        let centre = [at.x, at.y, at.z].map(|v| f64::from(v) + 0.5);
        let note = Sound::new("block.note_block.harp").category(SoundCategory::Record);
        let done = ctx
            .play_sound_at(level.world(), &note, centre)
            .and_then(|()| {
                ctx.add_statistic(player, StatKind::Custom, "minecraft:play_noteblock", 1)
            })
            .and_then(|()| match flower {
                true => ctx
                    .block_state("minecraft:air")
                    .and_then(|air| level.set(at, air)),
                false => Ok(()),
            });
        if let Err(e) = done {
            ctx.warn(format!("could not answer the hit: {e}"));
        }
    }

    /// Honeycomb raises a block event, a stick breaks the block. Shears wear, a bone is
    /// used up on the upper half only, and a water bucket is emptied.
    #[orewyn::use_block]
    fn used(
        &mut self,
        ctx: &mut Ctx,
        level: &mut Level<'_>,
        at: BlockPos,
        used: BlockUse,
        item: &str,
    ) -> Option<ItemCost> {
        let cost = match item {
            "minecraft:shears" => Some(ItemCost::Damage(1)),
            "minecraft:bone" if used.cursor[1] > 0.5 => Some(ItemCost::UseOne),
            "minecraft:water_bucket" => Some(ItemCost::Becomes("minecraft:bucket".into())),
            _ => None,
        };
        if cost.is_some() {
            return cost;
        }
        let done = match item {
            "minecraft:honeycomb" => level
                .effect(at, 3003, 0)
                .and_then(|()| level.event(at, 1, used.face)),
            "minecraft:stick" => level.destroy(at),
            "minecraft:flint" => ctx
                .block_state("minecraft:air")
                .and_then(|air| level.set(at, air)),
            "minecraft:feather" => {
                let beside = BlockPos::new(at.x + 1, at.y, at.z);
                Self::change(ctx, level, Cause::Grow, beside, "minecraft:glowstone");
                Ok(())
            }
            "minecraft:paper" => {
                let above = BlockPos::new(at.x, at.y + 1, at.z);
                Self::change(ctx, level, Cause::Grow, above, "minecraft:sea_lantern");
                Ok(())
            }
            "minecraft:brick" => {
                let above = BlockPos::new(at.x, at.y + 1, at.z);
                Self::change(ctx, level, Cause::Form, above, "minecraft:bricks");
                Ok(())
            }
            "minecraft:emerald" => ctx.bone_meal(level.world(), [at.x, at.y, at.z]).map(|_| ()),
            "minecraft:apple" => ctx.grow_tree(level.world(), [at.x, at.y, at.z]).map(|_| ()),
            _ => return None,
        };
        if let Err(e) = done {
            ctx.warn(format!("could not use: {e}"));
        }
        Some(ItemCost::Keep)
    }
}
