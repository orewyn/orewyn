//! Breaking blocks: at once in creative mode, after vanilla's break time in survival, which
//! the held tool shortens.
//!
//! `ponytail:` the break time is that of a player on the ground without effects. Upgrade
//! path: the effects of 0.5.0.

use crate::model::{Dig, DigStage};
use orewyn_shared::world::behaviour::{BREAK, BlockView, Effect, Pos, Traits};

use super::asked::{BREAK_BLOCK, Mined};
use super::effects::Cue;
use super::write::Editor;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The share of the block that vanilla's instance wants done when the client says it broke it.
const ENOUGH: f64 = 0.7;

/// The share of the block that one tick of digging breaks, or `None` for a block that cannot be
/// broken. `speed` is the mining speed of the held item, `correct` whether it harvests.
fn per_tick(t: Traits, speed: f32, correct: bool) -> Option<f64> {
    if t.hardness < 0.0 {
        return None;
    }
    if t.hardness == 0.0 {
        return Some(1.0);
    }
    let slow = if t.needs_tool && !correct {
        100.0
    } else {
        30.0
    };
    Some(f64::from(speed) / f64::from(t.hardness) / slow)
}

impl State {
    pub(super) fn dig(&mut self, player: EntityId, dig: &Dig) -> Result<(), String> {
        if dig.stage == DigStage::Abort {
            self.blocks.digging.remove(&player);
            return Ok(());
        }
        let creative = self.may_build(player, dig.block)?;
        let traits = self.breakable(player, dig.block)?;
        if creative {
            // The client of a creative player only starts.
            return match dig.stage {
                DigStage::Start => self.break_in_creative(player, dig.block),
                _ => Ok(()),
            };
        }
        if dig.stage == DigStage::Start {
            self.attack_block(player, dig.block);
        }
        let (tool_speed, correct) = self.mining(player, dig.block);
        let speed = per_tick(traits, tool_speed, correct).ok_or("this block cannot be broken")?;
        match dig.stage {
            DigStage::Start if speed >= 1.0 => self.break_with_tool(player, dig.block, traits),
            DigStage::Start => {
                self.blocks.digging.insert(player, (dig.block, self.tick));
                Ok(())
            }
            _ => {
                let Some((at, since)) = self.blocks.digging.remove(&player) else {
                    return Err("no dig was started".to_owned());
                };
                #[allow(
                    clippy::cast_precision_loss,
                    reason = "a dig is far shorter than 2^52 ticks"
                )]
                let ticks = (self.tick - since + 1) as f64;
                if at != dig.block || speed * ticks < ENOUGH {
                    return Err("the block broke too early".to_owned());
                }
                self.break_with_tool(player, dig.block, traits)
            }
        }
    }

    /// Who digs what in survival mode, and how far it is: vanilla's stages 0 to 9.
    pub(crate) fn crack_stages(&self) -> impl Iterator<Item = (EntityId, Pos, u8)> + '_ {
        let digging = self.blocks.digging.iter();
        digging.filter_map(|(&player, &(pos, since))| {
            let traits = self.breakable(player, pos).ok()?;
            let (tool_speed, correct) = self.mining(player, pos);
            let speed = per_tick(traits, tool_speed, correct)?;
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a positive share of a block, held to 9"
            )]
            let stage = (speed * (self.tick - since + 1) as f64 * 10.0).min(9.0) as u8;
            Some((player, pos, stage))
        })
    }

    /// The mining speed of the held item against a block, and whether it is the right tool.
    fn mining(&self, player: EntityId, pos: Pos) -> (f32, bool) {
        let world = self.members.get(&player);
        let block = world.and_then(|w| {
            let chunks = self.chunks.get(w)?;
            chunks.registry()?.block_name(chunks.state(pos)?)
        });
        let held = self.inventories.players.get(&player).and_then(|i| i.held());
        let (speed, correct) = match (held.and_then(|h| h.kind.tool.as_ref()), block) {
            (Some(tool), Some(block)) => tool.against(block),
            _ => (1.0, false),
        };
        (self.boosted(player, speed), correct)
    }

    /// The speed with what the player's items add: Efficiency to a tool that is fit for
    /// the block, and under water the part that Aqua Affinity gives back.
    #[expect(clippy::cast_possible_truncation, reason = "a mining speed is small")]
    fn boosted(&self, player: EntityId, speed: f32) -> f32 {
        let mut speed = f64::from(speed);
        if speed > 1.0 {
            let efficiency = self.attribute(player, "mining_efficiency", 0.0);
            speed += efficiency.total();
        }
        if self.eyes_in_water(player) {
            let submerged = self.attribute(player, "submerged_mining_speed", 0.2);
            speed *= submerged.total();
        }
        speed as f32
    }

    fn break_in_creative(&mut self, player: EntityId, pos: Pos) -> Result<(), String> {
        if self.watched(BREAK_BLOCK) {
            return self.hold_break(player, pos, None);
        }
        self.break_block(player, pos, false)
    }

    /// Breaks a block in survival mode, at once unless a plugin decides on it.
    fn break_with_tool(
        &mut self,
        player: EntityId,
        pos: Pos,
        traits: Traits,
    ) -> Result<(), String> {
        // Vanilla decides the drops with the tool as it was before the block wore it.
        let harvests = !traits.needs_tool || self.mining(player, pos).1;
        let mined = Mined {
            harvests,
            hardness: traits.hardness,
        };
        if self.watched(BREAK_BLOCK) {
            return self.hold_break(player, pos, Some(mined));
        }
        let block = self.block_name_at(player, pos);
        self.break_block(player, pos, harvests)?;
        let selected = self.inventory(player).selected;
        self.after_mining(player, block.as_deref(), mined, selected);
        Ok(())
    }

    /// What breaking a block costs a survival player: statistics, food and the tool's
    /// durability.
    pub(super) fn after_mining(
        &mut self,
        player: EntityId,
        block: Option<&str>,
        mined: Mined,
        slot: u8,
    ) {
        self.count_mining(player, block, mined.harvests);
        if mined.harvests {
            self.exhaust(player, 0.005);
        }
        if mined.hardness == 0.0 {
            return;
        }
        let held = self.inventory(player).own.get(36 + usize::from(slot));
        let held = held.and_then(Option::as_ref);
        let cost = held
            .and_then(|h| h.kind.tool.as_ref())
            .map_or(0, |t| t.damage_per_block);
        if cost == 0 || held.is_none_or(|h| h.kind.max_damage == 0) {
            return;
        }
        self.wear_held(player, slot, cost);
        self.show_window(player);
    }

    fn breakable(&self, player: EntityId, pos: Pos) -> Result<Traits, String> {
        let chunks = self
            .members
            .get(&player)
            .and_then(|w| self.chunks.get(w))
            .ok_or("this world has no blocks")?;
        let state = chunks.state(pos).ok_or("the chunk is not loaded")?;
        if state == chunks.air() || chunks.is_water(state) {
            return Err("there is no block".to_owned());
        }
        chunks
            .traits(state)
            .ok_or_else(|| "no behaviour is loaded for this block".to_owned())
    }

    /// Breaks a block for a player. `harvests` is whether it drops loot: never in creative.
    pub(super) fn break_block(
        &mut self,
        player: EntityId,
        pos: Pos,
        harvests: bool,
    ) -> Result<(), String> {
        self.may_use_game_master(player, &[], Some(pos))?;
        let creative = self.game_mode(player) == crate::model::GameMode::Creative;
        if let Some(world) = self.members.get(&player).cloned() {
            self.crack_pot(player, &world, pos);
            self.empty_container(&world, pos, creative);
        }
        let held = self.inventories.players.get(&player).and_then(|i| i.held());
        let sheared = held.is_some_and(|h| h.kind.name == "minecraft:shears");
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let chunks = self
            .chunks
            .get_mut(world)
            .ok_or("this world has no blocks")?;
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor::new(chunks, changed);
        let state = editor.chunks.state(pos).ok_or("the chunk is not loaded")?;
        let air = editor.chunks.air();
        let left = editor.left_behind(state, air);
        editor.live(state, |live, level| {
            live.will_destroy(level, pos, sheared, !creative);
        });
        let before = editor.changed.cues.len();
        let broken_before = editor.changed.broken.len();
        editor.set(pos, left, true);
        // The other half of a door or a bed breaks with it; the digger's client has both.
        let block = |s: u32| editor.chunks.registry().and_then(|r| r.block_name(s));
        let broken = block(state);
        for cue in editor.changed.cues.iter_mut().skip(before) {
            if let Effect::Level { event: BREAK, data } = cue.effect
                && u32::try_from(data).ok().and_then(block) == broken
            {
                cue.except = Some(player);
            }
        }
        // Without a harvest the other half drops nothing either.
        if !harvests {
            let others = editor.changed.broken.split_off(broken_before);
            let others = others.into_iter().filter(|(_, s)| block(*s) != broken);
            let others: Vec<_> = others.collect();
            editor.changed.broken.extend(others);
        }
        // The digger's client has broken the block itself.
        if let Some(effect) = Effect::broken(state) {
            let cue = Cue::new(pos, effect).except(Some(player));
            editor.changed.cues.push(cue);
        }
        if harvests {
            let world = world.clone();
            self.drop_block(&world, pos, state, Some(player), None);
        }
        Ok(())
    }
}
