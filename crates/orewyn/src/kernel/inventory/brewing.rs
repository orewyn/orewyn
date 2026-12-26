//! Brewing stands, as vanilla's `BrewingStandBlockEntity` ticks them.

use crate::kernel::item_flow::Cause;
use std::collections::BTreeMap;

use crate::kernel::store::EntityId;
use crate::model::item::{BrewingTimes, ContainerData, ItemStack, Timers};
use crate::model::{Deed, SoundCategory};
use crate::plugin::BlockHook;
use orewyn_shared::world::behaviour::Pos;

use super::claimed::{Brew, RETRY_TICKS};
use super::container::Kind;
use super::layout::Open;
use crate::kernel::tick::State;

mod step;

/// Ticks between two writes of the timers into the block entity.
const WRITE_EVERY: u64 = 20;
const BOTTLES: usize = 3;
const INGREDIENT: usize = 3;
const FUEL: usize = 4;
const SLOTS: usize = 5;
const PROPERTIES: [&str; BOTTLES] = ["has_bottle_0", "has_bottle_1", "has_bottle_2"];

/// A brewing stand with something to do.
#[derive(Debug, Clone)]
pub(crate) struct Stand {
    slots: [Option<ItemStack>; SLOTS],
    times: BrewingTimes,
    /// The item that the running brew was started with.
    brews: Option<i32>,
    /// What a plugin answered for the bottles and ingredient that it was asked about.
    asked: Option<([Option<ItemStack>; BOTTLES + 1], Option<Brew>)>,
    /// The tick at which a plugin whose call failed is asked again.
    retry: u64,
}

impl Stand {
    pub(crate) fn data(&self) -> ContainerData {
        let items = self.slots.iter().enumerate();
        ContainerData {
            items: items
                .filter_map(|(i, s)| Some((u8::try_from(i).ok()?, s.clone()?)))
                .collect(),
            brewing: self.times,
            ..ContainerData::default()
        }
    }

    fn bottles(&self) -> [bool; BOTTLES] {
        std::array::from_fn(|i| self.slots.get(i).is_some_and(Option::is_some))
    }
}

/// The stands that have something to do, so a tick costs what brews and not what exists.
#[derive(Debug, Default)]
pub(crate) struct Stands {
    active: BTreeMap<(String, Pos), Stand>,
}

impl Stands {
    /// The stand at `pos`, if one is active. As for a furnace, a caller checks that its
    /// block entity is still there.
    pub(crate) fn get(&self, world: &str, pos: Pos) -> Option<&Stand> {
        self.active.get(&(world.to_owned(), pos))
    }

    /// Stops keeping the stand at `pos`, so that its block entity is read again.
    pub(crate) fn forget(&mut self, world: &str, pos: Pos) {
        self.active.remove(&(world.to_owned(), pos));
    }
}

impl State {
    /// Tells of each potion that a click took out of a bottle slot, as vanilla's
    /// `PotionSlot`. `data` is the stand before `changes`. A potion that the cursor
    /// swapped for what it held was not taken, as in vanilla.
    pub(super) fn brewed_deeds(
        &mut self,
        player: EntityId,
        data: &ContainerData,
        changes: &[(usize, Option<ItemStack>)],
    ) {
        for (slot, left) in changes.iter().filter(|c| c.0 < BOTTLES) {
            let had = data.items.iter().find(|s| usize::from(s.0) == *slot);
            let Some((_, had)) = had.filter(|had| left.as_ref() != Some(&had.1)) else {
                continue;
            };
            if left.is_some() && self.inventory(player).cursor.as_ref() == Some(had) {
                continue;
            }
            let format = self.inventories.data.format.as_ref();
            let potion = format.and_then(|f| f.potion(&had.components).potion);
            if let Some(potion) = potion {
                self.deed(player, || Deed::BrewedPotion(potion));
            }
        }
    }

    /// The timers that an open screen shows.
    pub(super) fn screen_timers(&self, open: &Open) -> Option<Timers> {
        let read = || Some(self.read_container(&open.world, *open.at.first()?));
        match open.kind {
            Kind::Furnace(_) => Some(Timers::Furnace(read()?.furnace)),
            Kind::Brewing => Some(Timers::Brewing(read()?.brewing)),
            _ => None,
        }
    }

    /// Takes up a stand whose slots changed, or whose chunk was loaded. The next tick does
    /// what is to do with it.
    pub(crate) fn wake_stand(&mut self, world: &str, pos: Pos, data: &ContainerData) {
        if !matches!(self.container_at(world, pos), Some((Kind::Brewing, _))) {
            return;
        }
        let mut slots: [Option<ItemStack>; SLOTS] = Default::default();
        for (at, stack) in &data.items {
            if let Some(slot) = slots.get_mut(usize::from(*at)) {
                *slot = Some(stack.clone());
            }
        }
        let key = (world.to_owned(), pos);
        // A brew keeps the ingredient that it began with; a loaded one, the one it has.
        let old = self.inventories.stands.active.get(&key);
        let asked = old.and_then(|s| s.asked.clone());
        let brews = match old {
            Some(old) => old.brews,
            None => slots[INGREDIENT].as_ref().map(|s| s.kind.id),
        };
        let stand = Stand {
            slots,
            times: data.brewing,
            brews,
            asked,
            retry: 0,
        };
        self.write_container(world, pos, Kind::Brewing, &stand.data());
        self.inventories.stands.active.insert(key, stand);
    }

    /// Advances every active stand by a tick.
    pub(crate) fn tick_stands(&mut self) {
        let keys: Vec<(String, Pos)> = self.inventories.stands.active.keys().cloned().collect();
        for key in keys {
            let (world, pos) = (&key.0, key.1);
            let Some(mut stand) = self.inventories.stands.active.remove(&key) else {
                continue;
            };
            // Before the block is looked at: a plugin that is asked may change it.
            let claimed = self.brewing(world, pos, &mut stand);
            let kind = self.container_at(world, pos).map(|c| c.0);
            // The block is gone or was replaced, or its chunk is gone: what was written
            // stays.
            let written = self
                .chunks
                .get(world)
                .is_some_and(|c| c.block_entity(pos).is_some());
            if !written || kind != Some(Kind::Brewing) {
                continue;
            }
            let data = &self.inventories.data;
            let (made, time) = claimed.unwrap_or_else(|| step::recipes(&stand, data));
            let done = step::step(&mut stand, data, made, time);
            // A new fuel or a new brew is kept at once; the countdown now and then.
            if done.changed || self.tick.is_multiple_of(WRITE_EVERY) {
                self.write_container(world, pos, Kind::Brewing, &stand.data());
            }
            for stack in done.dropped {
                self.drop_from_block(world, pos, stack);
            }
            if done.brewed {
                self.block_flow(world, pos, None, Cause::Crafted);
                let at = pos.map(|c| f64::from(c) + 0.5);
                let name = "minecraft:block.brewing_stand.brew";
                self.sound_near(world, at, name, SoundCategory::Block, (1.0, 1.0));
            }
            let bottles = stand.bottles();
            let flags: Vec<(&str, bool)> = PROPERTIES.into_iter().zip(bottles).collect();
            self.set_flags(world, pos, &flags);
            // After a change, the next tick may have more to do, such as a new brew with
            // the ingredient that was swapped in.
            if stand.times.brew_time > 0 || done.changed || stand.retry > self.tick {
                self.inventories.stands.active.insert(key.clone(), stand);
            }
            self.show_viewers(world, pos, None);
        }
    }

    /// What the plugin that claims the stand at `pos` answers for its slots, or `None` for a
    /// stand that brews by the recipes.
    fn brewing(&mut self, world: &str, pos: Pos, stand: &mut Stand) -> Option<Brew> {
        let owner = self.station(world, pos, BlockHook::Brew)?;
        let slots = std::array::from_fn(|i| stand.slots[i].clone());
        if !stand.asked.as_ref().is_some_and(|a| a.0 == slots) && stand.retry <= self.tick {
            match self.claimed_brew(world, pos, owner, &slots) {
                Ok(answer) => stand.asked = Some((slots, answer)),
                // Without an ingredient there is nothing to ask again.
                Err(_) if slots[INGREDIENT].is_some() => stand.retry = self.tick + RETRY_TICKS,
                Err(_) => {}
            }
        }
        // An answer of nothing still keeps the recipes out of a claimed stand.
        let answer = stand.asked.as_ref().and_then(|a| a.1.clone());
        Some(answer.unwrap_or_default())
    }
}
