//! Doing what nothing cancelled, if it still can be done, and putting the client right where
//! something did.

use crate::kernel::item_flow::Cause;
use orewyn_contracts::logs::{self, Quote};
use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::{Intent, Waiting};
use crate::kernel::events::chain::Applied;
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::{BuildCall, Datum, drop_element};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::PlayerCommand;
use crate::model::item::ItemStack;

/// The most items of one kind that a plugin makes a broken block drop.
const MOST_DROPPED: u32 = 6_400;
/// The most stacks that one break drops, whatever the plugins add.
const MOST_STACKS: usize = 256;

impl State {
    pub(crate) fn apply_build(
        &mut self,
        world: &str,
        call: &BuildCall,
        res: &Resolution,
    ) -> Applied {
        let Some(waiting) = self.blocks.asked.held.remove(&call.ticket) else {
            return Applied::Refused("it is not waiting".to_owned());
        };
        let (player, updates) = (waiting.player, waiting.updates.clone());
        match self.build(world, waiting, res) {
            Ok(()) => Applied::Ok(Vec::new()),
            Err(why) => {
                self.undo_prediction(player, &updates);
                Applied::Refused(why)
            }
        }
    }

    /// A cancel, or a refusal: nothing happened, and the client is shown that.
    pub(crate) fn cancel_build(&mut self, call: &BuildCall) {
        let Some(waiting) = self.blocks.asked.held.remove(&call.ticket) else {
            return;
        };
        match waiting.intent {
            Intent::ItemOnBlock(item) => self.refuse_item_on_block(waiting.player, item.used()),
            _ => self.undo_prediction(waiting.player, &waiting.updates),
        }
    }

    fn undo_prediction(&mut self, player: EntityId, updates: &[(Pos, u32, u32)]) {
        let Some(chunks) = self.members.get(&player).and_then(|w| self.chunks.get(w)) else {
            return;
        };
        let blocks = updates
            .iter()
            .filter_map(|&(p, ..)| Some((p, chunks.state(p)?)))
            .collect();
        self.send_command(player, PlayerCommand::Blocks(blocks));
        self.show_window(player);
    }

    fn build(&mut self, world: &str, waiting: Waiting, res: &Resolution) -> Result<(), String> {
        let player = waiting.player;
        let here = self.members.get(&player).is_some_and(|w| w == world);
        if !here || self.deaths.is_dead(player) {
            return Err("the player left the world or died".to_owned());
        }
        let chunks = self.chunks.get(world).ok_or("the world is gone")?;
        let moved = |&(p, was, _): &(Pos, u32, u32)| chunks.state(p) != Some(was);
        if waiting.updates.iter().any(moved) {
            return Err("the block changed before the event was decided".to_owned());
        }
        match waiting.intent {
            Intent::ItemOnBlock(item) => {
                self.finish_item_on_block(player, waiting.sequence, *item, res)
            }
            Intent::Use(using) => {
                let held = self.inventory(player).hotbar(using.hotbar);
                // Another use of this tick may have worn it.
                let worn = |s: &ItemStack| (s.kind.id, Arc::clone(&s.components));
                if held.map(worn) != Some(worn(&using.held)) {
                    return Err("the item is gone".to_owned());
                }
                self.finish_use(player, *using)
            }
            Intent::Place(placing) => {
                let held = self.inventory(player).hotbar(placing.hotbar);
                // Its components go into the block, so it must be the very same item.
                if held.is_none_or(|s| !s.same_as(&placing.held)) {
                    return Err("the item is gone".to_owned());
                }
                self.place_blocks(player, &placing)
            }
            Intent::Break {
                pos,
                mined,
                slot,
                tool,
                loot,
                experience,
            } => {
                let now = self.inventory(player).hotbar(slot);
                // Another break of this tick may have worn it.
                let worn = |t: &ItemStack| (t.kind.id, Arc::clone(&t.components));
                if now.map(worn) != tool.as_ref().map(worn) {
                    return Err("the tool changed before the event was decided".to_owned());
                }
                let block = self.block_name_at(player, pos);
                // The drops are those of the event's result, not of the loot table.
                let destroys = mined.is_some_and(|m| m.harvests);
                self.break_block(player, pos, false, destroys)?;
                for stack in self.decided_drops(&loot, res, "drops") {
                    self.making(Cause::Mined, |st| st.drop_from_block(world, pos, stack));
                }
                if let Some(mined) = mined {
                    self.after_mining(player, block.as_deref(), mined, slot);
                }
                self.drop_experience(world, pos, decided_experience(experience, res));
                Ok(())
            }
        }
    }

    /// The stacks of the set field `field`, such as `drops`: an element that the loot gave
    /// keeps its stacks with their components, one that a plugin added becomes plain stacks.
    pub(crate) fn decided_drops(
        &self,
        loot: &[ItemStack],
        res: &Resolution,
        field: &str,
    ) -> Vec<ItemStack> {
        // Without a decision the loot stands. A set that the decisions emptied has no
        // field, only its winners.
        if !res.winners.contains_key(field) {
            return loot.to_vec();
        }
        let fields = res.fields.iter().filter(|f| f.field == field);
        let elements = fields.flat_map(|f| &f.values).filter_map(|v| match v {
            Datum::Str(s) => Some(s),
            _ => None,
        });
        // Whose limit a refused element counts against: the plugins that decided the field.
        let adders = adders(res, field);
        let mut out = Vec::new();
        for element in elements {
            let Some((item, count)) = element.split_once(' ') else {
                if let Some(drop) = logs::quote(&adders, Quote::Refusal, element) {
                    tracing::warn!(minecraft.item.drop = %drop, "a drop is not `<item> <count>`");
                }
                continue;
            };
            let rolled = loot.iter().filter(|s| s.kind.name == item);
            let total: u32 = rolled.clone().map(|s| u32::from(s.count)).sum();
            if total > 0 && drop_element(item, total) == *element {
                out.extend(rolled.cloned());
            } else if let Ok(count) = count.parse() {
                out.extend(self.plain_stacks(&adders, item, count));
            } else if let Some(drop) = logs::quote(&adders, Quote::Refusal, element) {
                tracing::warn!(minecraft.item.drop = %drop, "a drop has no count");
            }
        }
        out.truncate(MOST_STACKS);
        out
    }

    fn plain_stacks(&self, by: &str, item: &str, count: u32) -> Vec<ItemStack> {
        let data = &self.inventories.data;
        let stack = data
            .format
            .as_ref()
            .and_then(|f| f.loot_stack(&data.table, item, 1, "{}"));
        let Some(stack) = stack else {
            if let Some(item) = logs::quote(by, Quote::Refusal, item) {
                tracing::warn!(minecraft.item.id = %item, "a plugin drops an item that there is not");
            }
            return Vec::new();
        };
        let mut left = count.min(MOST_DROPPED);
        let mut out = Vec::new();
        while left > 0 {
            let mut next = stack.clone();
            next.count = u8::try_from(left.min(u32::from(stack.kind.max_stack)))
                .unwrap_or(1)
                .max(1);
            left = left.saturating_sub(u32::from(next.count));
            out.push(next);
        }
        out
    }
}

/// The `experience` field: what the block gives, unless a plugin decided otherwise.
pub(crate) fn decided_experience(gives: u32, res: &Resolution) -> u32 {
    if !res.winners.contains_key("experience") {
        return gives;
    }
    let field = res.fields.iter().find(|f| f.field == "experience");
    match field.and_then(|f| f.values.first()) {
        Some(Datum::Int(points)) => u32::try_from(*points).unwrap_or_default(),
        _ => gives,
    }
}

/// The plugins whose decisions gave the field, joined by commas.
fn adders(res: &Resolution, field: &str) -> String {
    let decided = res.records.iter().filter(|r| r.field == field);
    let plugins: BTreeSet<String> = decided.map(|r| r.origin.plugin.to_string()).collect();
    plugins.into_iter().collect::<Vec<_>>().join(",")
}
