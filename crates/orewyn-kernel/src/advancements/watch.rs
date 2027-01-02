//! What no action reports, so that each tick looks for it: the changes of an
//! inventory, the blocks a player stands in and the dimension.

use orewyn_shared::world::behaviour::BlockView as _;

use super::item;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;
use crate::model::item::ItemStack;
use crate::model::{AdvancementCommand, Deed, DeedItem, Effect, PlayerCommand};

/// Ticks between two looks at where a player is, as vanilla.
const SECOND: u64 = 20;
const OVERWORLD: &str = "minecraft:overworld";
const NETHER: &str = "minecraft:the_nether";

/// One deed for each stack that is new in its slot, each with the whole inventory.
fn inventory_deeds(before: &[Option<ItemStack>], now: &[Option<ItemStack>]) -> Vec<Deed> {
    let changed: Vec<DeedItem> = now
        .iter()
        .enumerate()
        .filter(|(i, stack)| before.get(*i).is_none_or(|old| old != *stack))
        .filter_map(|(_, stack)| stack.as_ref().map(item))
        .collect();
    if changed.is_empty() {
        return Vec::new();
    }
    let items: Vec<DeedItem> = now.iter().flatten().map(item).collect();
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let full = |s: &&ItemStack| s.count >= s.kind.max_stack;
    let slots = [
        count(items.len()),
        count(now.iter().flatten().filter(full).count()),
        count(now.len() - items.len()),
    ];
    changed
        .into_iter()
        .map(|changed| Deed::Inventory {
            changed,
            items: items.clone(),
            slots,
        })
        .collect()
}

impl State {
    /// One tick of every player's advancements: the deeds that are watched for, then
    /// the changes of the screens.
    pub(crate) fn tick_advancements(&mut self) {
        let players: Vec<EntityId> = self.advancements.keys().copied().collect();
        for player in players {
            self.watch_dimension(player);
            self.watch_inventory(player);
            self.watch_blocks(player);
            self.watch_levitation(player);
            self.watch_riding(player);
            if self.tick.is_multiple_of(SECOND) {
                self.read_structures(player);
                self.deed(player, || Deed::Second);
            }
            let watched = self.advancements.get_mut(&player);
            if let Some(screen) = watched.and_then(|w| w.progress.lock().screen()) {
                self.send_command(
                    player,
                    PlayerCommand::Advancements(Box::new(AdvancementCommand::Screen(screen))),
                );
            }
        }
    }

    /// Told each tick that the player levitates, with where that started.
    fn watch_levitation(&mut self, player: EntityId) {
        let floats = self
            .living_of(player)
            .is_some_and(|l| l.has(Effect::Levitation));
        let at = self.activity.positions.get(&player).map(Position::block);
        let tick = self.tick;
        let Some(watched) = self.advancements.get_mut(&player) else {
            return;
        };
        let Some(at) = at.filter(|_| floats) else {
            watched.levitating = None;
            return;
        };
        let (since, start) = *watched.levitating.get_or_insert((tick, at));
        let ticks = u32::try_from(tick - since).unwrap_or(u32::MAX);
        self.deed(player, || Deed::Levitated { start, ticks });
    }

    fn watch_inventory(&mut self, player: EntityId) {
        let Some(inventory) = self.inventories.players.get(&player) else {
            return;
        };
        let Some(watched) = self.advancements.get_mut(&player) else {
            return;
        };
        if watched.slots[..] == inventory.own[..] {
            return;
        }
        let deeds = inventory_deeds(&watched.slots, &inventory.own);
        watched.slots.clone_from(&inventory.own);
        for deed in deeds {
            self.deed(player, || deed);
        }
    }

    /// The blocks at the feet and the head, told when they are new there.
    fn watch_blocks(&mut self, player: EntityId) {
        let Some(at) = self.activity.positions.get(&player).map(Position::block) else {
            return;
        };
        let [x, y, z] = block_of(at);
        let spots = [[x, y, z], [x, y.saturating_add(1), z]];
        let loaded = self.loaded(player);
        let now = spots.map(|p| loaded.near().and_then(|c| c.state(p)));
        let Some(watched) = self.advancements.get_mut(&player) else {
            return;
        };
        let before = std::mem::replace(&mut watched.inside, now);
        for (spot, state) in spots.into_iter().zip(now) {
            if state.is_some()
                && !before.contains(&state)
                && let Some(block) = self.deed_block(player, spot)
            {
                self.deed(player, || Deed::Entered(block));
            }
        }
    }

    fn watch_dimension(&mut self, player: EntityId) {
        let Some(at) = self.activity.positions.get(&player).map(Position::block) else {
            return;
        };
        // In the same dimension, what was kept is brought up to date without a copy of its
        // name.
        let chunks = self.members.get(&player).and_then(|w| self.chunks.get(w));
        let watched = self.advancements.get_mut(&player);
        if let (Some(chunks), Some(watched)) = (chunks, watched)
            && let Some(last) = &mut watched.last
            && last.dimension == chunks.dimension_type()
        {
            let block = block_of(at);
            (last.position, last.biome) = (at, chunks.biome(block));
            last.structures = chunks.structures_holding(block);
            return;
        }
        let Some(here) = self.whereabouts(player, at) else {
            return;
        };
        let Some(watched) = self.advancements.get_mut(&player) else {
            return;
        };
        let to = here.dimension.clone();
        let Some(last) = watched.last.replace(here) else {
            return;
        };
        let from = last.dimension.clone();
        if from == OVERWORLD && to == NETHER {
            // Where the player last stood in the overworld.
            watched.left_overworld = Some(last);
        }
        let start = (from == NETHER && to == OVERWORLD)
            .then(|| watched.left_overworld.take())
            .flatten();
        self.deed(player, || Deed::ChangedDimension { from, to });
        if let Some(start) = start {
            self.deed(player, || Deed::NetherTravel { start });
        }
    }
}
