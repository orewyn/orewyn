//! What players do, told to their advancements
//! ([ADR-0285](../../../docs/adr/ADR-0285-the-kernel-reports-deeds.md)).

use std::sync::Arc;

use orewyn_shared::world::behaviour::BlockView as _;
use uuid::Uuid;

use crate::kernel::Shared;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::tick::world::Held;
use crate::kernel::vehicle::block_of;
use crate::model::item::ItemStack;
use crate::model::{BlockDeed, Deed, DeedBlock, DeedItem, Doer, PlayerAdvancements, Whereabouts};

mod here;
mod others;
mod rewards;
mod riding;
mod smoke;
mod strikes;
#[cfg(test)]
mod tests;
mod told;
mod watch;

/// The advancements of one player who is online, and what was last seen of them.
pub(crate) struct Watched {
    pub(super) progress: Shared<Box<dyn PlayerAdvancements>>,
    /// The player's own slots at the last tick, empty before the first.
    slots: Vec<Option<ItemStack>>,
    /// The blocks that the player stood in at the last tick.
    inside: [Option<u32>; 2],
    /// Where the player was at the last tick.
    last: Option<Whereabouts>,
    /// Where the player left the overworld for the nether.
    left_overworld: Option<Whereabouts>,
    /// Where and when the levitation of the player started.
    levitating: Option<(u64, [f64; 3])>,
    /// The vehicle and who sat on it at the last tick; `None` before the first.
    seats: Option<(Option<EntityId>, Vec<EntityId>)>,
    /// Where the vehicle took the player into lava.
    entered_lava: Option<Whereabouts>,
    /// The function rewards that the next tick raises.
    pub(crate) functions: Vec<String>,
}

pub(crate) fn item(stack: &ItemStack) -> DeedItem {
    DeedItem {
        name: stack.kind.name.clone(),
        count: stack.count,
        damage: stack.damage,
        components: Arc::clone(&stack.components),
    }
}

impl State {
    pub(crate) fn join_advancements(&mut self, player: EntityId, uuid: Uuid) {
        let store = self.player_settings.advancements.as_ref();
        if let Some(progress) = store.and_then(|s| s.join(uuid)) {
            let progress = Shared::new(progress);
            self.worlds
                .set_client(player, |row| row.advancements = Some(progress.clone()));
            let watched = Watched {
                progress,
                slots: Vec::new(),
                inside: [None; 2],
                last: None,
                left_overworld: None,
                levitating: None,
                seats: None,
                entered_lava: None,
                functions: Vec::new(),
            };
            self.advancements.insert(player, watched);
        }
    }

    pub(crate) fn save_advancements(&self, player: EntityId) -> Result<(), String> {
        let watched = self.advancements.get(&player);
        watched.map_or(Ok(()), |w| w.progress.lock().save())
    }

    /// Where `pos` of the player's world is.
    pub(crate) fn whereabouts(&self, player: EntityId, position: [f64; 3]) -> Option<Whereabouts> {
        self.whereabouts_in(self.members.get(&player)?, position)
    }

    /// Where `position` of the world `world` is.
    fn whereabouts_in(&self, world: &str, position: [f64; 3]) -> Option<Whereabouts> {
        let chunks = self.chunks.get(world)?;
        Some(Whereabouts {
            position,
            biome: chunks.biome(block_of(position)),
            dimension: chunks.dimension_type().to_owned(),
            structures: chunks.structures_holding(block_of(position)),
        })
    }

    fn doer(&mut self, player: EntityId) -> Option<Doer> {
        let at = self.activity.positions.get(&player)?.block();
        let at = self.whereabouts(player, at)?;
        let equipment = self.worn_by_player(player);
        let stepping_on = self.stepping_on(player);
        let vehicle = self.deed_vehicle(player);
        Some(Doer {
            at,
            equipment,
            stepping_on,
            vehicle,
        })
    }

    /// Tells the player's advancements of a deed, and pays what it completed. A player
    /// without advancements costs a few lookups. The part of a world does not hold those of
    /// a player elsewhere, so their deed waits until the step ends.
    pub(crate) fn deed(&mut self, player: EntityId, deed: impl FnOnce() -> Deed) {
        match self.world_without(player) {
            Some(world) => self.at_step_end(&world, Held::Deed(player, Box::new(deed()))),
            None => self.tell_deed(player, deed),
        }
    }

    /// [`Self::deed`] for a player whose tables are here.
    pub(crate) fn tell_deed(&mut self, player: EntityId, deed: impl FnOnce() -> Deed) {
        if !self.advancements.contains_key(&player) {
            return;
        }
        let Some(doer) = self.doer(player) else {
            return;
        };
        let Some(watched) = self.advancements.get_mut(&player) else {
            return;
        };
        let completed = watched.progress.lock().happen(&doer, &deed());
        for earned in completed {
            self.pay(player, earned);
        }
    }

    /// A block of the player's world was placed or used. `tool` is the stack that was
    /// held before the use, which may have spent it.
    pub(crate) fn block_deed(
        &mut self,
        player: EntityId,
        how: BlockDeed,
        pos: [i32; 3],
        tool: Option<&ItemStack>,
    ) {
        if !self.advancements.contains_key(&player) {
            return;
        }
        let centre = pos.map(|v| f64::from(v) + 0.5);
        let (Some(block), Some(at)) = (
            self.deed_block(player, pos),
            self.whereabouts(player, centre),
        ) else {
            return;
        };
        let tool = tool.map(item);
        let smokey = self.is_smokey(player, pos);
        self.deed(player, || Deed::Block {
            how,
            block,
            at,
            tool,
            smokey,
        });
    }

    /// The player is about to use up the food or drink in a slot.
    pub(crate) fn consume_deed(&mut self, player: EntityId, slot: usize) {
        if !self.advancements.contains_key(&player) {
            return;
        }
        let held = self.inventory(player).own.get(slot);
        if let Some(stack) = held.and_then(Option::as_ref).map(item) {
            self.deed(player, || Deed::ConsumedItem(stack));
        }
    }

    /// A use turned the held item into `item`, which may be a filled bucket.
    pub(crate) fn bucket_deed(&mut self, player: EntityId, item: String) {
        if item.ends_with("_bucket") {
            self.deed(player, || {
                Deed::FilledBucket(DeedItem {
                    name: item,
                    count: 1,
                    ..DeedItem::default()
                })
            });
        }
    }

    /// The block at `pos` took a click with the stack of a hotbar slot; `kept` when
    /// it left the item as it was.
    pub(crate) fn used_deed(&mut self, player: EntityId, pos: [i32; 3], hotbar: u8, kept: bool) {
        let how = if kept {
            BlockDeed::UsedWithoutItem
        } else {
            BlockDeed::ItemUsedOn
        };
        let tool = self.inventory(player).hotbar(hotbar).cloned();
        self.block_deed(player, how, pos, tool.as_ref());
    }

    pub(crate) fn deed_block(&self, player: EntityId, pos: [i32; 3]) -> Option<DeedBlock> {
        let chunks = self.chunks.get(self.members.get(&player)?)?;
        let state = chunks.state(pos)?;
        let registry = chunks.registry()?;
        Some(DeedBlock {
            name: registry.block_name(state)?.to_owned(),
            state: registry
                .state(state)?
                .pairs()
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect(),
        })
    }
}
