//! Breaking blocks: at once in creative mode, after vanilla's break time in survival.
//!
//! `ponytail:` the break time is that of the empty hand on the ground. Tools, effects and water
//! come with the inventory (0.2.2); a client with a faster tool is refused until then.

use loam_model::{Dig, DigStage};
use loam_world::behaviour::{BlockView, Pos, Traits};

use super::write::Editor;
use crate::store::EntityId;
use crate::tick::State;

/// The share of the block that vanilla's instance wants done when the client says it broke it.
const ENOUGH: f64 = 0.7;

/// The share of the block that one tick of digging with the empty hand breaks, or `None` for a
/// block that cannot be broken.
fn per_tick(t: Traits) -> Option<f64> {
    if t.hardness < 0.0 {
        return None;
    }
    if t.hardness == 0.0 {
        return Some(1.0);
    }
    let slow = if t.needs_tool { 100.0 } else { 30.0 };
    Some(1.0 / f64::from(t.hardness) / slow)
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
                DigStage::Start => self.break_block(player, dig.block),
                _ => Ok(()),
            };
        }
        let speed = per_tick(traits).ok_or("this block cannot be broken")?;
        match dig.stage {
            DigStage::Start if speed >= 1.0 => self.break_block(player, dig.block),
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
                self.break_block(player, dig.block)
            }
        }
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

    fn break_block(&mut self, player: EntityId, pos: Pos) -> Result<(), String> {
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let chunks = self
            .chunks
            .get_mut(world)
            .ok_or("this world has no blocks")?;
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor { chunks, changed };
        let state = editor.chunks.state(pos).ok_or("the chunk is not loaded")?;
        let air = editor.chunks.air();
        let left = editor.left_behind(state, air);
        editor.set(pos, left, true);
        Ok(())
    }
}
