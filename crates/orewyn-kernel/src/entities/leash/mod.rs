//! Leashes, as in vanilla 26.4.1: a mob follows whoever holds it, a knot on a fence holds it in
//! place, and one pulled too far breaks. Only the fence of a knot is saved ([ADR-0394](../../../../../docs/adr/ADR-0394-leash-knots-come-with-leashing.md)).
//!
//! A plugin can also tie a leash to a mob or a boat, which then holds it, read every leash and
//! give one its own lengths ([ADR-4088](../../../../../docs/adr/ADR-4088-plugins-read-leashes-and-set-their-lengths.md)).
//!
//! `ponytail:` a taut leash pulls straight towards its holder, and no spring turns what it
//! pulls. Upgrade path: vanilla's elastic springs.

mod awaited;
mod change;
mod holder;
mod lengths;
mod plugin;
mod read;
mod tether;
mod tick;
mod use_leash;

pub(crate) use awaited::Awaited;
pub(crate) use change::{Leashing, Moved, Tie};
pub(crate) use lengths::Lengths;
pub use plugin::LeashAct;

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{NamedSound, SoundCategory};

const LEAD: &str = "minecraft:lead";
/// The box of a knot, which sits this high in its fence block.
const KNOT_WIDTH: f64 = 0.375;
const KNOT_HEIGHT: f64 = 0.5;
const KNOT_LIFT: f64 = 0.375;

impl State {
    /// What hangs on the leash of `holder`.
    fn led_by(&self, holder: EntityId) -> Vec<EntityId> {
        let all = self.leashed().into_iter();
        all.filter(|&(_, h)| h == holder)
            .map(|(id, _)| id)
            .collect()
    }

    /// Cuts the leash of `id` and those that it holds, as vanilla's shears do, with their
    /// snip at `pos` in the category of who cuts, else of the holder. Returns whether there
    /// were any.
    pub(crate) fn cut_leashes(
        &mut self,
        world: &str,
        pos: Pos,
        id: EntityId,
        by: Option<SoundCategory>,
    ) -> bool {
        let mut tied = self.led_by(id);
        let leashed = self.tether(id).is_some_and(|t| t.holder.is_some());
        tied.extend(leashed.then_some(id));
        for &mob in &tied {
            self.set_leash(mob, None);
            self.drop_lead(mob);
        }
        if !tied.is_empty() {
            let [x, y, z] = pos.map(f64::from);
            let at = [x + 0.5, y + 0.5, z + 0.5];
            let holder = if self.members.contains_key(&id) {
                SoundCategory::Player
            } else {
                SoundCategory::Neutral
            };
            let category = by.unwrap_or(holder);
            self.sound_near(world, at, "item.shears.snip", category, (1.0, 1.0));
        }
        !tied.is_empty()
    }

    /// The leashes that shears on `id` cut, as mob and holder.
    pub(crate) fn leashes_at(&self, id: EntityId) -> Vec<(EntityId, EntityId)> {
        let all = self.leashed().into_iter();
        all.filter(|&(mob, holder)| mob == id || holder == id)
            .collect()
    }

    /// Drops a lead where the mob is.
    pub(crate) fn drop_lead(&mut self, mob: EntityId) {
        let Some(t) = self.tether(mob) else {
            return;
        };
        let (world, at) = (
            t.world.into_owned(),
            crate::kernel::drops::block_of(t.position),
        );
        let kind = self.inventories.data.table.get(LEAD);
        if let Some(stack) = kind.and_then(|k| ItemStack::new(k, 1)) {
            self.made_flow(&stack, crate::kernel::item_flow::Cause::Loot);
            self.drop_from_block(&world, at, stack);
        }
    }

    /// The sound `item.lead.<what>` at `at`.
    fn lead_sound(&mut self, world: &str, at: [f64; 3], what: &str) {
        let sound = NamedSound {
            name: format!("minecraft:item.lead.{what}"),
            category: SoundCategory::Neutral,
            volume: 1.0,
            pitch: 1.0,
            seed: self.tick.cast_signed(),
        };
        self.play_named(world, at, &sound);
    }

    /// The knot on the fence block at `pos`.
    fn knot_at(&self, world: &str, pos: Pos) -> Option<EntityId> {
        let knots = self.entities.knots.iter();
        knots.copied().find(|id| {
            let knot = self.entities.all.get(id);
            knot.is_some_and(|k| {
                k.world() == world && crate::kernel::drops::block_of(k.position) == pos
            })
        })
    }

    /// Whether the block is a fence, which holds a knot.
    fn is_fence(&self, world: &str, pos: Pos) -> bool {
        let chunks = self.chunks.get(world);
        let name = chunks.and_then(|c| c.block_name_at(pos));
        let fences = self.commands.block_tags.get("minecraft:fences");
        name.zip(fences).is_some_and(|(name, f)| f.contains(name))
    }

    /// Whether the block of a knot is loaded and is no fence any more.
    fn fence_gone(&self, world: &str, pos: Pos) -> bool {
        let chunks = self.chunks.get(world);
        let loaded = chunks.is_some_and(|c| c.block_name_at(pos).is_some());
        loaded && !self.is_fence(world, pos)
    }

    /// Moves the leash of `old` to `new`, if that one can be led.
    pub(crate) fn hand_over_leash(&mut self, old: EntityId, new: EntityId) {
        if self.leashable(new).is_none() {
            return;
        }
        let held = self.entities.all.get_mut(&old).and_then(|e| e.leash.take());
        if let Some(e) = self.entities.all.get_mut(&new).filter(|_| held.is_some()) {
            e.leash = held;
            self.entities.leashes_changed.insert(new);
            if let Some(lengths) = self.entities.leash_lengths.remove(&old) {
                self.entities.leash_lengths.insert(new, lengths);
            }
        }
    }
}
