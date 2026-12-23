//! Furnaces, blast furnaces and smokers, as vanilla's `AbstractFurnaceBlockEntity` ticks them.

use std::collections::BTreeMap;

use orewyn_model::item::{ContainerData, CookingKind, FurnaceTimes, ItemStack};
use orewyn_world::behaviour::{BlockView, Pos};

use super::click::split;
use super::container::Kind;
use crate::tick::State;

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
            let there = self.container_at(&world, pos).map(|c| c.0);
            let Some(mut furnace) = self
                .inventories
                .furnaces
                .active
                .remove(&(world.clone(), pos))
            else {
                continue;
            };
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
            let changed = self.burn(&mut furnace);
            let lit = furnace.times.lit > 0;
            let done = !lit && furnace.times.cooked == 0;
            let kind = Kind::Furnace(furnace.kind);
            if changed || done || burned != lit || self.tick.is_multiple_of(WRITE_EVERY) {
                self.write_container(&world, pos, kind, &furnace.data());
            }
            if burned != lit {
                self.light_furnace(&world, pos, lit);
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

    /// One tick of one furnace. Returns whether its items changed.
    fn burn(&self, f: &mut Active) -> bool {
        let data = &self.inventories.data;
        f.times.lit = f.times.lit.saturating_sub(1);
        let recipe = f.slots[INPUT]
            .as_ref()
            .and_then(|i| data.recipes.cooking.get(&(f.kind, i.kind.id)));
        let made = recipe
            .and_then(|r| ItemStack::new(data.table.by_id(r.result)?, 1))
            .filter(|made| match &f.slots[OUTPUT] {
                Some(out) => out.same_as(made) && out.count < out.kind.max_stack,
                None => true,
            });
        let Some(made) = made else {
            f.times.cooked = if f.times.lit > 0 {
                0
            } else {
                f.times.cooked.saturating_sub(2)
            };
            return false;
        };
        let mut changed = false;
        if f.times.lit == 0 {
            changed = self.refuel(f);
        }
        if f.times.lit == 0 {
            f.times.cooked = f.times.cooked.saturating_sub(2);
            return changed;
        }
        f.times.cooked = f.times.cooked.saturating_add(1);
        if f.times.cooked >= f.times.cook_total {
            f.times.cooked = 0;
            let count = f.slots[OUTPUT].as_ref().map_or(0, |o| o.count);
            f.slots[OUTPUT] = made.with_count(count + 1);
            // ponytail: players have no experience yet, so the furnace keeps counting what
            // it owes, as vanilla reads it. Upgrade path: pay it when the output is taken,
            // with the experience of players.
            if let Some(recipe) = recipe {
                let times = f.used.entry(recipe.recipe.to_string()).or_default();
                *times = times.saturating_add(1);
            }
            let _ = split(&mut f.slots[INPUT], 1);
            return true;
        }
        changed
    }

    fn refuel(&self, f: &mut Active) -> bool {
        let Some(fuel) = f.slots[FUEL].as_ref() else {
            return false;
        };
        // A blast furnace and a smoker cook twice as fast and burn fuel twice as fast.
        let per = if f.kind == CookingKind::Smelting {
            1
        } else {
            2
        };
        let time = u16::try_from(fuel.kind.fuel / per).unwrap_or(u16::MAX);
        if time == 0 {
            return false;
        }
        let left = fuel
            .kind
            .remainder
            .as_deref()
            .and_then(|r| self.inventories.data.table.get(r))
            .and_then(|k| ItemStack::new(k, 1));
        f.times.lit = time;
        f.times.lit_total = time;
        let _ = split(&mut f.slots[FUEL], 1);
        if f.slots[FUEL].is_none() {
            f.slots[FUEL] = left;
        }
        true
    }

    /// Sets the `lit` property of the block.
    fn light_furnace(&mut self, world: &str, pos: Pos, lit: bool) {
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
                .map(|(k, v)| match &**k {
                    "lit" => (&**k, if lit { "true" } else { "false" }),
                    _ => (&**k, &**v),
                })
                .collect();
            registry.state_id(name, &properties)
        });
        if let Some(next) = next {
            self.write_blocks(world, &[(pos, next)], true);
        }
    }

    /// Takes up the furnaces of chunks that were loaded.
    pub(crate) fn wake_loaded(&mut self, world: &str, chunks: &[orewyn_world::ChunkPos]) {
        let mut found: Vec<Pos> = Vec::new();
        if let Some(loaded) = self.chunks.get(world) {
            for chunk in chunks.iter().filter_map(|at| loaded.full(*at)) {
                found.extend(chunk.block_entities.keys().map(|p| [p.x, p.y, p.z]));
            }
        }
        let furnaces: BTreeMap<Pos, ContainerData> = found
            .into_iter()
            .filter(|p| {
                let kind = self.container_at(world, *p).map(|c| c.0);
                matches!(kind, Some(Kind::Furnace(_) | Kind::Campfire))
            })
            .map(|p| (p, self.read_container(world, p)))
            .collect();
        for (pos, data) in furnaces {
            if data.campfire.iter().any(|s| s.total > 0) {
                self.wake_campfire(world, pos, data);
            } else if data.furnace.lit > 0 || data.items.len() > 1 {
                self.wake_furnace(world, pos, &data);
            }
        }
    }
}
