//! What plugins read and change of inventories and containers (`host:inventory`,
//! [ADR-0339](../../../../docs/adr/ADR-0339-plugins-change-inventories.md)).

use crate::kernel::item_flow::Cause;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::sync::Arc;

use crate::model::PlayerCommand;
use crate::model::item::{InventoryOp, ItemStack, SlotWrite};
use orewyn_shared::world::behaviour::Pos;

use super::{Inventory, Kind, OFF_HAND, WORN, Wanted, plugin_menu};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Whether plugins see and set a slot of the player's window: not the crafting grid and its
/// result.
fn carried(slot: usize) -> bool {
    (WORN.start..=OFF_HAND).contains(&slot)
}

/// What inventories and containers held before the first change of plugins in this tick. A
/// slot write is compared with it, so that a plugin's earlier calls do not stop its later
/// ones, and what a player did since the plugin read does.
#[derive(Debug, Default)]
pub(crate) struct Before {
    players: BTreeMap<EntityId, Vec<Option<ItemStack>>>,
    blocks: BTreeMap<(String, Pos), Vec<Option<ItemStack>>>,
}

/// What plugins read of one player.
fn row(
    player: EntityId,
    inventory: &Inventory,
) -> (EntityId, u8, impl Iterator<Item = (u8, &ItemStack)> + Clone) {
    let held = inventory
        .own
        .iter()
        .enumerate()
        .filter(|(i, _)| carried(*i))
        .filter_map(|(i, s)| Some((u8::try_from(i).ok()?, s.as_ref()?)));
    (player, inventory.selected, held)
}

impl State {
    /// Carries out what a plugin asked for, and shows the player.
    pub(crate) fn apply_inventory(
        &mut self,
        before: &mut Before,
        player: EntityId,
        op: InventoryOp,
    ) {
        if !self.clients.contains_key(&player) {
            return;
        }
        if !matches!(op, InventoryOp::Select(_)) {
            self.player_flow(player, None, Cause::Plugin);
        }
        let own = &mut self.inventories.players.entry(player).or_default().own;
        let old = before.players.entry(player).or_insert_with(|| own.clone());
        match op {
            InventoryOp::Set(writes) => {
                for write in writes {
                    let slot = usize::from(write.slot);
                    let unchanged = old.get(slot) == Some(&write.seen);
                    if let Some(s) = own.get_mut(slot).filter(|_| carried(slot) && unchanged) {
                        *s = write.stack;
                    }
                }
            }
            InventoryOp::Give(stacks, owned) => {
                for stack in stacks {
                    if !owned {
                        self.store_or_drop(player, stack);
                    } else if let Some(left) = self.store(player, stack) {
                        self.throw_owned_item(player, left);
                    }
                }
            }
            InventoryOp::Take { item, count } => {
                self.take_items(player, &Wanted::Item(item), count);
            }
            InventoryOp::Clear => {
                self.take_items(player, &Wanted::Any, u32::MAX);
                self.inventory(player).table.fill(None);
            }
            InventoryOp::Select(slot) => {
                let slot = slot.min(8);
                self.inventory(player).selected = slot;
                self.send_command(player, PlayerCommand::HeldSlot(slot));
            }
        }
        self.show_window(player);
    }

    /// Sets slots of the container at `pos`; `None` empties all of them.
    pub(crate) fn apply_container(
        &mut self,
        before: &mut Before,
        world: &str,
        pos: Pos,
        writes: Option<&[SlotWrite]>,
    ) {
        let Some((kind, at)) = self.container_at(world, pos) else {
            self.apply_composter(world, pos, writes);
            return;
        };
        let Some((_, size)) = kind.slots() else {
            return;
        };
        for (half, &block) in at.iter().enumerate() {
            let first = half * usize::from(size);
            // A structure container gets its loot before a plugin changes it, as before a
            // player does.
            self.unpack_loot(world, block, kind, None);
            let old = before
                .blocks
                .entry((world.to_owned(), block))
                .or_insert_with(|| self.container_slots(world, block, size));
            let mut changes: Vec<(usize, Option<ItemStack>)> = match writes {
                None => (0..old.len()).map(|i| (i, None)).collect(),
                Some(writes) => writes
                    .iter()
                    .filter_map(|write| {
                        let i = usize::from(write.slot).checked_sub(first)?;
                        (old.get(i) == Some(&write.seen)).then(|| (i, write.stack.clone()))
                    })
                    .collect(),
            };
            if changes.is_empty() {
                continue;
            }
            if kind.holds_one() {
                self.keep_one(world, block, &mut changes);
            }
            self.block_flow(world, block, None, Cause::Plugin);
            let data = self.read_container(world, block);
            let disc = data.items.first().map(|s| s.1.clone());
            let new_disc = kind == Kind::Jukebox && changes.iter().any(|c| c.0 == 0 && c.1 != disc);
            self.set_container_slots(world, block, kind, data, &changes);
            if new_disc {
                self.play_disc(world, block);
            }
            self.show_viewers(world, block, None);
        }
    }

    /// Cuts each stack to the one item that a place holds, and drops the rest there. The
    /// write of a block placed in the same tick could not be refused when it was asked.
    fn keep_one(&mut self, world: &str, pos: Pos, changes: &mut [(usize, Option<ItemStack>)]) {
        for (_, stack) in changes {
            let Some(many) = stack.as_ref().filter(|s| s.count > 1) else {
                continue;
            };
            if let Some(rest) = many.with_count(many.count - 1) {
                self.drop_from_block(world, pos, rest);
            }
            *stack = many.with_count(1);
        }
    }

    /// Lets plugins read what each player carries, as it is now.
    pub(crate) fn publish_inventories(&self) -> bool {
        let players = &self.inventories.players;
        let rows = players.iter().map(|(entity, i)| row(*entity, i));
        self.worlds.publish_carried(rows)
    }

    /// The same for those of `players`, and forgets those of them who left.
    pub(crate) fn publish_inventories_of(&self, players: &BTreeSet<EntityId>) {
        for &entity in players {
            match self.inventories.players.get(&entity) {
                Some(inventory) => {
                    let (entity, selected, held) = row(entity, inventory);
                    self.worlds.publish_carried_of(entity, selected, held);
                }
                None => self.worlds.forget_carried(entity),
            }
        }
    }

    /// The same for one player, after a change in the middle of a tick.
    pub(crate) fn publish_inventory(&self, player: EntityId) {
        if let Some(inventory) = self.inventories.players.get(&player) {
            let (entity, selected, held) = row(player, inventory);
            self.worlds.publish_carried_of(entity, selected, held);
            let menu = inventory.menu.as_ref().map(plugin_menu::PluginMenu::held);
            self.worlds.publish_menu(entity, menu);
        }
    }

    /// Lets plugins read the container at `pos` as it is now, not only from the next tick.
    pub(crate) fn publish_container(&self, world: &str, pos: Pos) {
        let chunk = orewyn_shared::world::ChunkPos::of_block(pos[0], pos[2]);
        let chunk = self.chunks.get(world).and_then(|c| c.full(chunk));
        self.worlds.publish_chunks(world, chunk, &[]);
    }

    /// Lets plugins name items, read containers and make maps.
    pub(crate) fn share_item_data(&self) {
        self.worlds
            .set_item_data(Arc::clone(&self.inventories.data));
        self.worlds.set_maps(self.inventories.maps.clone());
    }
}
