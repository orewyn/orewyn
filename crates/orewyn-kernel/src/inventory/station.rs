//! Working stations: opened by a plugin with no block, what their screens keep, and what
//! follows when a click takes from one.

use orewyn_shared::world::behaviour::{Effect, Pos};
use orewyn_shared::world::ticks::TickRandom;

use crate::model::item::ItemStack;
use crate::model::{Deed, Station};

use super::click::{Make, Slot};
use super::container::Kind;
use super::layout::{Layout, Open, SlotRef};
use super::vehicle::FIRST_WINDOW;
use crate::kernel::blocks::effects::Cue;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use orewyn_contracts::BlockHook;

/// The level event of a used grindstone: its sound and sparks.
const GROUND: i32 = 1042;
/// The sound of a banner from a loom.
const WOVEN: &str = "ui.loom.take_result";
/// Keeps the experience of a grindstone apart from other draws.
const SALT: u64 = 0x6772_696e;

impl State {
    /// Opens a working station for a plugin, with no block: what it holds goes back to the
    /// player when it closes, and no `container-open` or `container-close` is raised.
    pub(crate) fn open_station(&mut self, player: EntityId, station: Station) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        self.close_screen(player, false);
        let inventory = self.inventory(player);
        inventory.windows = (inventory.windows + 1) % 100;
        inventory.open = Some(Open {
            window: FIRST_WINDOW + inventory.windows,
            world,
            used: [0; 3],
            kind: match station {
                Station::Crafting => Kind::Crafting,
                Station::Stonecutter => Kind::Stonecutter,
                Station::Cartography => Kind::Cartography,
                Station::Smithing => Kind::Smithing,
                Station::EnderChest => Kind::Ender,
            },
            at: Vec::new(),
            vehicle: None,
            free: true,
            claimed: false,
            choice: None,
        });
        self.show_window(player);
    }

    /// Another item in a stonecutter loses the chosen recipe, as in vanilla. A loom keeps
    /// the chosen pattern while the new pattern item offers it too and nothing that it
    /// needs has left.
    pub(super) fn forget_choice(
        &mut self,
        player: EntityId,
        changed: &[(SlotRef, Option<ItemStack>)],
    ) {
        let data = std::sync::Arc::clone(&self.inventories.data);
        let inventory = self.inventory(player);
        let table = &inventory.table;
        let after = |slot: usize| {
            let new = changed.iter().find(|c| c.0 == SlotRef::Table(slot));
            new.map_or_else(
                || table.get(slot).and_then(Option::as_ref),
                |c| c.1.as_ref(),
            )
        };
        let Some(open) = &mut inventory.open else {
            return;
        };
        let id = |stack: Option<&ItemStack>| stack.map(|s| s.kind.id);
        let before = |slot: usize| table.get(slot).and_then(Option::as_ref);
        match (open.kind, &data.recipes.weaving) {
            (Kind::Stonecutter, _) if id(before(1)) != id(after(1)) => open.choice = None,
            (Kind::Loom, Some(_)) if after(1).is_none() || after(2).is_none() => {
                open.choice = None;
            }
            // A banner that takes no more layers loses the choice too.
            (Kind::Loom, Some(loom))
                if loom
                    .weave(&[after(1), after(2), after(3)], Some(0))
                    .is_none() =>
            {
                open.choice = None;
            }
            (Kind::Loom, Some(loom)) => {
                let old = loom.patterns(before(3));
                let chosen = open.choice.and_then(|c| old.get(usize::from(c)));
                let new = loom.patterns(after(3));
                let at = chosen.and_then(|c| new.iter().position(|p| p == c));
                open.choice = at.and_then(|at| u16::try_from(at).ok());
            }
            _ => {}
        }
    }

    /// A button of a stonecutter or a loom: the recipe or the pattern of that number.
    pub(super) fn choose(&mut self, player: EntityId, window: i32, button: i32) {
        let data = std::sync::Arc::clone(&self.inventories.data);
        let inventory = self.inventory(player);
        let table = &inventory.table;
        let slot = |at: usize| table.get(at).and_then(Option::as_ref);
        let Some(open) = inventory.open.as_mut().filter(|o| o.window == window) else {
            return;
        };
        let choices = match (open.kind, &data.recipes.weaving) {
            (Kind::Stonecutter, _) => slot(1).map_or(0, |i| data.recipes.cuts(i.kind.id).count()),
            (Kind::Loom, Some(loom)) if slot(1).is_some() && slot(2).is_some() => {
                loom.patterns(slot(3)).len()
            }
            _ => 0,
        };
        let choice = u16::try_from(button).ok();
        if let Some(choice) = choice.filter(|c| usize::from(*c) < choices) {
            open.choice = Some(choice);
            self.show_window(player);
        }
    }

    /// The pattern that the screen of a loom marks: -1 for none.
    pub(super) fn marked_pattern(&self, player: EntityId, open: &Open) -> i16 {
        let weaving = self.inventories.data.recipes.weaving.as_ref();
        let inventory = self.inventories.players.get(&player);
        let chosen = weaving.zip(inventory).and_then(|(loom, i)| {
            let slot = |at: usize| i.table.get(at).and_then(Option::as_ref);
            loom.weave(&[slot(1), slot(2), slot(3)], open.choice)?;
            // The only pattern of a pattern item is marked without a click.
            match loom.patterns(slot(3)) {
                [_] => Some(0),
                _ => open.choice,
            }
        });
        chosen.and_then(|c| i16::try_from(c).ok()).unwrap_or(-1)
    }

    /// Tells of the recipe of what a click took from a crafting grid or a smithing table,
    /// and lets a grindstone pay and a loom be heard. `answered` is the experience of the
    /// plugin of a claimed grindstone.
    pub(super) fn took(
        &mut self,
        player: EntityId,
        open: Option<&Open>,
        (taken, answered): (Option<&ItemStack>, Option<u32>),
        layout: &Layout,
        before: &[Slot],
    ) {
        let (Some(made), Some(grid)) = (taken, layout.grid.as_ref()) else {
            return;
        };
        let inputs: Vec<Option<&ItemStack>> = before
            .iter()
            .skip(grid.first)
            .take(grid.make.inputs())
            .map(|s| s.stack.as_ref())
            .collect();
        let block = open.filter(|o| !o.free);
        match grid.make {
            Make::Craft(_) => {
                let items: Vec<i32> = inputs.iter().flatten().map(|s| s.kind.id).collect();
                self.award_crafted(player, made.kind.id, &items);
            }
            // A plugin's result is of no recipe.
            Make::Smith if block.is_none_or(|o| self.works(o, BlockHook::Smith).is_none()) => {
                if let Some(recipe) = self.inventories.data.recipes.smithed_by(&inputs) {
                    self.deed(player, || Deed::Crafted(recipe.to_string()));
                }
            }
            Make::Grind => {
                if let Some(open) = block {
                    let points =
                        answered.unwrap_or_else(|| self.ground_experience(open.used, &inputs));
                    self.ground(&open.world, open.used, points);
                }
            }
            Make::Weave(_) => {
                if let Some(open) = block {
                    self.block_sound(&open.world, open.used, WOVEN, 1.0);
                }
            }
            Make::Smith | Make::Cut(_) | Make::Chart | Make::Anvil | Make::Trade => {}
        }
    }

    /// What vanilla pays for stripping `inputs` at the grindstone at `pos`.
    fn ground_experience(&self, pos: Pos, inputs: &[Option<&ItemStack>]) -> u32 {
        let grinding = self.inventories.data.recipes.grinding.as_ref();
        let least = grinding.map_or(0, |g| g.experience(inputs));
        if least == 0 {
            return 0;
        }
        let [x, y, z] = pos.map(|v| i64::from(v).cast_unsigned());
        let mut random = TickRandom::new(&[SALT, self.tick, x, y, z]);
        least + random.next_below(least)
    }

    /// The orbs and the sound of a used grindstone.
    fn ground(&mut self, world: &str, pos: Pos, points: u32) {
        if points > 0 {
            let middle = pos.map(|v| f64::from(v) + 0.5);
            self.award_experience(world, middle, points);
        }
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let effect = Effect::Level {
            event: GROUND,
            data: 0,
        };
        changed.cues.push(Cue::new(pos, effect));
    }
}
