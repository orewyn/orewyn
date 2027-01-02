//! Breaking blocks: at once in creative mode, after vanilla's break time in survival, which
//! the held tool shortens.
//!
//! `ponytail:` the break time is that of a player on the ground without effects. Upgrade
//! path: the effects of 0.5.0.

use crate::model::{Dig, DigStage};
use orewyn_shared::world::behaviour::{BlockView, Pos, Traits};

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
            self.may_break_in_creative(player)?;
            // The client of a creative player only starts.
            return match dig.stage {
                DigStage::Start => self.break_in_creative(player, dig.block),
                _ => Ok(()),
            };
        }
        let (tool_speed, correct) = self.mining(player, dig.block);
        let speed = per_tick(traits, tool_speed, correct).ok_or("this block cannot be broken")?;
        if dig.stage == DigStage::Start {
            self.attack_block(player, dig.block);
        }
        match dig.stage {
            // The plugin of a claimed block took it away when it was hit.
            DigStage::Start if speed >= 1.0 && self.breakable(player, dig.block).is_err() => Ok(()),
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

    /// Refuses a creative player who holds an item such as a sword, as vanilla does.
    ///
    /// `ponytail:` the `tool` of the item kind, as mining reads it. Upgrade path: the stack's
    /// own component.
    fn may_break_in_creative(&self, player: EntityId) -> Result<(), String> {
        let held = self.inventories.players.get(&player).and_then(|i| i.held());
        match held.and_then(|h| h.kind.tool.as_ref()) {
            Some(tool) if !tool.breaks_in_creative => {
                Err("this item breaks no block in creative mode".to_owned())
            }
            _ => Ok(()),
        }
    }

    /// Who digs what in survival mode, and how far it is: vanilla's stages 0 to 9.
    pub(crate) fn crack_stages(&self) -> impl Iterator<Item = (EntityId, Pos, u8)> + '_ {
        let digging = self.blocks.digging.iter();
        let doors = self.entities.doors.iter();
        let doors = doors.map(|(&mob, &(pos, stage))| (mob, pos, stage));
        let dug = digging.filter_map(|(&player, &(pos, since))| {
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
        });
        dug.chain(doors)
    }

    /// The mining speed of the held item against a block, and whether it is the right tool.
    pub(super) fn mining(&self, player: EntityId, pos: Pos) -> (f32, bool) {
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

    pub(super) fn breakable(&self, player: EntityId, pos: Pos) -> Result<Traits, String> {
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
}
