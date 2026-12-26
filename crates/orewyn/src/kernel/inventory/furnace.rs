//! Furnaces, blast furnaces and smokers, as vanilla's `AbstractFurnaceBlockEntity` ticks them.

use crate::kernel::item_flow::Cause;
use std::collections::BTreeMap;

use crate::model::item::{ContainerData, Cooking, CookingKind, FurnaceTimes, ItemStack};
use crate::plugin::BlockHook;
use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::container::Kind;
use crate::kernel::tick::State;

mod burn;

/// Ticks between two writes of the timers into the block entity.
const WRITE_EVERY: u64 = 20;
const INPUT: usize = 0;
const FUEL: usize = 1;
const OUTPUT: usize = 2;

/// A furnace that burns or cooks.
#[derive(Debug, Clone)]
pub(crate) struct Active {
    kind: CookingKind,
    slots: [Option<ItemStack>; 3],
    times: FurnaceTimes,
    used: BTreeMap<String, u32>,
    /// What a plugin answered for the input that it was asked about.
    asked: Option<(ItemStack, Option<Cooking>)>,
}

impl Active {
    pub(crate) fn data(&self) -> ContainerData {
        let items = self.slots.iter().enumerate();
        ContainerData {
            items: items
                .filter_map(|(i, s)| Some((u8::try_from(i).ok()?, s.clone()?)))
                .collect(),
            furnace: self.times,
            recipes_used: self.used.clone(),
            disabled: 0,
            ..ContainerData::default()
        }
    }
}

/// The furnaces that have something to do, so a tick costs what burns and not what exists.
#[derive(Debug, Default)]
pub(crate) struct Furnaces {
    active: BTreeMap<(String, Pos), Active>,
}

impl Furnaces {
    /// The furnace at `pos`, if one is active. A caller checks that its block entity is
    /// still there: a furnace that was broken and replaced has none.
    pub(crate) fn get(&self, world: &str, pos: Pos) -> Option<&Active> {
        self.active.get(&(world.to_owned(), pos))
    }

    /// Stops keeping the furnace at `pos`, so that its block entity is read again.
    pub(crate) fn forget(&mut self, world: &str, pos: Pos) {
        self.active.remove(&(world.to_owned(), pos));
    }
}

impl State {
    /// Names what a burn made and used, for the flow of items.
    fn smelted(
        &mut self,
        world: &str,
        pos: Pos,
        had: &[Option<ItemStack>],
        has: &[Option<ItemStack>],
    ) {
        for (was, is) in had.iter().zip(has) {
            let count = |s: &Option<ItemStack>| s.as_ref().map_or(0, |s| s.count);
            if count(was) != count(is)
                && let Some(stack) = is.as_ref().or(was.as_ref())
            {
                self.block_flow(world, pos, Some(&stack.kind.name), Cause::Smelted);
            }
        }
    }

    /// Takes up a furnace whose slots a player changed, or whose chunk was loaded.
    pub(crate) fn wake_furnace(&mut self, world: &str, pos: Pos, data: &ContainerData) {
        let Some((Kind::Furnace(kind), _)) = self.container_at(world, pos) else {
            return;
        };
        let mut slots: [Option<ItemStack>; 3] = [None, None, None];
        for (at, stack) in &data.items {
            if let Some(slot) = slots.get_mut(usize::from(*at)) {
                *slot = Some(stack.clone());
            }
        }
        let mut times = data.furnace;
        // A new input starts to cook from the beginning, with its own time.
        let old = self.read_container(world, pos);
        let input = |d: &ContainerData| d.items.iter().find(|i| i.0 == 0).map(|i| i.1.kind.id);
        let time = input(data)
            .and_then(|i| self.inventories.data.recipes.cooking.get(&(kind, i)))
            .map_or(0, |c| c.time);
        if input(data) != input(&old) || times.cook_total == 0 {
            times.cooked = 0;
            times.cook_total = time;
        }
        let idle = times.lit == 0 && (slots[INPUT].is_none() || slots[FUEL].is_none());
        let key = (world.to_owned(), pos);
        let used = data.recipes_used.clone();
        let data = Active {
            kind,
            slots,
            times,
            used,
            asked: None,
        };
        self.write_container(world, pos, Kind::Furnace(kind), &data.data());
        if idle && times.cooked == 0 {
            self.inventories.furnaces.active.remove(&key);
        } else {
            self.inventories.furnaces.active.insert(key, data);
        }
    }

    /// Advances every active furnace and campfire by a tick.
    pub(crate) fn tick_furnaces(&mut self) {
        self.tick_campfires();
        let keys: Vec<(String, Pos)> = self.inventories.furnaces.active.keys().cloned().collect();
        for (world, pos) in keys {
            let Some(mut furnace) = self
                .inventories
                .furnaces
                .active
                .remove(&(world.clone(), pos))
            else {
                continue;
            };
            // Before the block is looked at: a plugin that is asked may change it.
            let recipe = self.cooking(&world, pos, &mut furnace);
            let there = self.container_at(&world, pos).map(|c| c.0);
            // The block is gone or was replaced, or its chunk is gone: what was written
            // stays.
            let written = self
                .chunks
                .get(&world)
                .is_some_and(|c| c.block_entity(pos).is_some());
            if !written || there != Some(Kind::Furnace(furnace.kind)) {
                continue;
            }
            let burned = furnace.times.lit > 0;
            let had = self.flowing().then(|| furnace.slots.clone());
            let changed = self.burn(&mut furnace, recipe);
            if let Some(had) = had {
                self.smelted(&world, pos, &had, &furnace.slots);
            }
            let lit = furnace.times.lit > 0;
            let done = !lit && furnace.times.cooked == 0;
            let kind = Kind::Furnace(furnace.kind);
            if changed || done || burned != lit || self.tick.is_multiple_of(WRITE_EVERY) {
                self.write_container(&world, pos, kind, &furnace.data());
            }
            if burned != lit {
                self.set_flags(&world, pos, &[("lit", lit)]);
            }
            if !done {
                self.inventories
                    .furnaces
                    .active
                    .insert((world.clone(), pos), furnace);
            }
            self.show_viewers(&world, pos, None);
        }
    }

    /// What the input of a furnace cooks into: the answer of the plugin that claims the
    /// block, or else the recipe.
    fn cooking(&mut self, world: &str, pos: Pos, furnace: &mut Active) -> Option<Cooking> {
        let input = furnace.slots[INPUT].clone()?;
        let Some(owner) = self.station(world, pos, BlockHook::Smelt) else {
            let recipes = &self.inventories.data.recipes;
            return recipes.cooking.get(&(furnace.kind, input.kind.id)).cloned();
        };
        if !furnace.asked.as_ref().is_some_and(|a| a.0.same_as(&input)) {
            let answer = self.claimed_cooking(world, pos, owner, &input);
            if let Some(cooking) = &answer {
                furnace.times.cook_total = cooking.time;
            }
            furnace.asked = Some((input, answer));
        }
        furnace.asked.as_ref()?.1.clone()
    }

    /// Sets boolean properties of the block, such as `lit`.
    pub(super) fn set_flags(&mut self, world: &str, pos: Pos, flags: &[(&str, bool)]) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let state = chunks.state(pos);
        let next = state.and_then(|s| {
            let registry = chunks.registry()?;
            let name = registry.block_name(s)?;
            let properties: Vec<(&str, &str)> = registry
                .state(s)?
                .properties
                .iter()
                .map(|(k, v)| {
                    let flag = flags.iter().find(|f| f.0 == &**k);
                    let value = flag.map(|f| if f.1 { "true" } else { "false" });
                    (&**k, value.unwrap_or(&**v))
                })
                .collect();
            registry.state_id(name, &properties)
        });
        if let Some(next) = next.filter(|next| Some(*next) != state) {
            self.write_blocks(world, &[(pos, next)], true);
        }
    }

    /// Takes up the furnaces, brewing stands, hoppers, crafters and detectors of chunks that were loaded.
    pub(crate) fn wake_loaded(&mut self, world: &str, chunks: &[orewyn_shared::world::ChunkPos]) {
        let mut found: Vec<Pos> = Vec::new();
        if let Some(loaded) = self.chunks.get(world) {
            for chunk in chunks.iter().filter_map(|at| loaded.full(*at)) {
                found.extend(chunk.block_entities.keys().map(|p| [p.x, p.y, p.z]));
            }
        }
        for &pos in &found {
            self.wake_transfer(world, pos);
            self.wake_source(world, pos);
            self.wake_hive(world, pos);
            self.wake_spawner(world, pos);
            self.wake_detector(world, pos);
        }
        let furnaces: BTreeMap<Pos, ContainerData> = found
            .into_iter()
            .filter(|p| {
                let kind = self.container_at(world, *p).map(|c| c.0);
                matches!(
                    kind,
                    Some(Kind::Furnace(_) | Kind::Campfire | Kind::Brewing)
                )
            })
            .map(|p| (p, self.read_container(world, p)))
            .collect();
        for (pos, data) in furnaces {
            if matches!(self.container_at(world, pos), Some((Kind::Brewing, _))) {
                if !data.items.is_empty() {
                    self.wake_stand(world, pos, &data);
                }
            } else if data.campfire.iter().any(|s| s.total > 0) {
                self.wake_campfire(world, pos, data);
            } else if data.furnace.lit > 0 || data.items.len() > 1 {
                self.wake_furnace(world, pos, &data);
            }
        }
    }
}
