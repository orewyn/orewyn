//! Breaking blocks: at once in creative mode, after vanilla's break time in survival, which
//! the held tool shortens.
//!
//! `ponytail:` the break time is that of a player on the ground without enchantments or
//! effects, out of water. Upgrade path: the enchantments and effects of 0.5.0.

use orewyn_model::{Dig, DigStage};
use orewyn_world::behaviour::{BlockView, Pos, Traits};

use super::write::Editor;
use crate::store::EntityId;
use crate::tick::State;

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
                DigStage::Start => self.break_block(player, dig.block),
                _ => Ok(()),
            };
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

    /// The mining speed of the held item against a block, and whether it is the right tool.
    fn mining(&mut self, player: EntityId, pos: Pos) -> (f32, bool) {
        let world = self.members.get(&player);
        let block = world.and_then(|w| {
            let chunks = self.chunks.get(w)?;
            chunks.registry()?.block_name(chunks.state(pos)?)
        });
        let held = self.inventories.players.get(&player).and_then(|i| i.held());
        match (held.and_then(|h| h.kind.tool.as_ref()), block) {
            (Some(tool), Some(block)) => tool.against(block),
            _ => (1.0, false),
        }
    }

    /// Breaks a block in survival mode, which costs the tool durability.
    fn break_with_tool(
        &mut self,
        player: EntityId,
        pos: Pos,
        traits: Traits,
    ) -> Result<(), String> {
        self.break_block(player, pos)?;
        if traits.hardness == 0.0 {
            return Ok(());
        }
        let inventory = self.inventory(player);
        let slot = 36 + usize::from(inventory.selected);
        let Some(Some(held)) = inventory.own.get_mut(slot) else {
            return Ok(());
        };
        let cost = held.kind.tool.as_ref().map_or(0, |t| t.damage_per_block);
        if cost == 0 || held.kind.max_damage == 0 {
            return Ok(());
        }
        held.damage = held.damage.saturating_add(cost);
        if held.damage >= held.kind.max_damage {
            inventory.own[slot] = None;
        }
        self.show_window(player);
        Ok(())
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

    /// What a broken container held goes to the player: there are no items on the ground yet.
    fn empty_container(&mut self, player: EntityId, world: &str, pos: Pos) {
        let Some((kind, _)) = self.container_at(world, pos) else {
            return;
        };
        if kind.entity().is_some() {
            for (_, stack) in self.read_container(world, pos).items {
                self.store_or_delete(player, stack);
            }
            self.show_window(player);
        }
    }

    fn break_block(&mut self, player: EntityId, pos: Pos) -> Result<(), String> {
        if let Some(world) = self.members.get(&player).cloned() {
            self.empty_container(player, &world, pos);
        }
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
