//! A bucket, flint and steel or a fire charge: `orewyn:player/use-bucket` and `ignite`
//! ([ADR-0426](../../../../../docs/adr/ADR-0426-bucket-and-ignite-events.md)).

use orewyn_shared::world::behaviour::{BlockView, Held, Pos};
use orewyn_shared::world::ticks::Reaction;

use super::Intent;
use crate::kernel::events::wire::BuildAct;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::BlockDeed;
use crate::model::item::ItemStack;
use crate::model::statistics::StatType;

pub(in crate::kernel::blocks) const USE_BUCKET: &str = "orewyn:player/use-bucket";
pub(crate) const IGNITE: &str = "orewyn:player/ignite";

/// How the player came to use the item.
#[derive(Debug, Clone, Copy)]
pub(in crate::kernel::blocks) enum Source {
    /// The item's own use, on the clicked block or in the air.
    Item(Option<Pos>),
    /// A click on a block that takes the item, such as a cauldron.
    Block(Pos),
}

/// A use of an item that nothing has refused yet.
#[derive(Debug)]
pub(in crate::kernel::blocks) struct Using {
    pub hotbar: u8,
    pub creative: bool,
    /// The item as it was.
    pub held: ItemStack,
    pub source: Source,
    pub reaction: Reaction,
    /// What is in the hand afterwards.
    pub left: Held,
}

/// The event that a use of `item` raises.
fn event_of(item: &str) -> Option<&'static str> {
    match item {
        "minecraft:fire_charge" | "minecraft:flint_and_steel" => Some(IGNITE),
        _ => item.ends_with("bucket").then_some(USE_BUCKET),
    }
}

impl State {
    /// Does the use now, or holds it back while a plugin watches its event.
    pub(in crate::kernel::blocks) fn use_or_hold(
        &mut self,
        player: EntityId,
        using: Using,
    ) -> Result<(), String> {
        let item = using.held.kind.name.clone();
        let event = event_of(&item).filter(|e| self.watched(e));
        let updates = event.map(|_| self.changing(player, &using.reaction));
        // A click that leaves the item alone, on a door say, is not a use of it.
        let takes = !matches!(using.left, Held::Keep);
        match (event, updates) {
            (Some(event), Some(updates)) if takes && !updates.is_empty() => {
                let act = if event == IGNITE {
                    BuildAct::Ignite { item }
                } else {
                    BuildAct::Bucket { item }
                };
                self.hold_build(player, updates, act, Intent::Use(Box::new(using)))
            }
            _ => self.finish_use(player, using),
        }
    }

    /// Each block that the reaction changes, TNT that it primes too.
    fn changing(&self, player: EntityId, reaction: &Reaction) -> Vec<(Pos, u32, u32)> {
        let Some(chunks) = self.members.get(&player).and_then(|w| self.chunks.get(w)) else {
            return Vec::new();
        };
        let set = reaction.blocks.iter().copied();
        let primed = reaction.primes.iter().map(|&p| (p, chunks.air()));
        set.chain(primed)
            .filter_map(|(at, to)| Some((at, chunks.state(at)?, to)))
            .collect()
    }

    /// Changes the world and takes what the use costs.
    pub(super) fn finish_use(&mut self, player: EntityId, using: Using) -> Result<(), String> {
        let Using {
            hotbar,
            creative,
            held,
            source,
            mut reaction,
            left,
        } = using;
        reaction.release_with(&held.components);
        let item = held.kind.name.as_str();
        let (spills, gives) = (reaction.spills.clone(), reaction.gives.clone());
        let eats = reaction.eats;
        if let Source::Item(Some(block)) = source {
            self.transforming(player, hotbar, block, &reaction);
        }
        self.react_now(player, reaction)?;
        self.hand_out(player, spills, gives, eats);
        match source {
            Source::Item(clicked) => {
                self.count(player, StatType::Used, item, 1);
                if let Some(block) = clicked {
                    self.block_deed(player, BlockDeed::ItemUsedOn, block, Some(&held));
                    self.block_deed(player, BlockDeed::Used, block, Some(&held));
                }
            }
            Source::Block(block) => {
                self.count_potted(player, block, &left);
                self.count_cauldron(player, block, Some(item), &left);
                let kept = matches!(left, Held::Keep);
                self.used_deed(player, block, hotbar, kept);
                self.block_deed(player, BlockDeed::Used, block, Some(&held));
                // Vanilla counts the use of an item that the block took or wore.
                if !kept {
                    self.count(player, StatType::Used, item, 1);
                }
            }
        }
        if !creative {
            self.spend(player, hotbar, left);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bucket_and_a_lighter_raise_their_own_event() {
        assert_eq!(event_of("minecraft:lava_bucket"), Some(USE_BUCKET));
        assert_eq!(event_of("minecraft:fire_charge"), Some(IGNITE));
        assert_eq!(event_of("minecraft:stone"), None);
    }
}
