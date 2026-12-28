//! Leashes, as in vanilla 26.4.1: a mob follows whoever holds it, a knot on a fence holds it in
//! place, and one pulled too far breaks. Only the fence of a knot is saved ([ADR-0394](../../../../../docs/adr/ADR-0394-leash-knots-come-with-leashing.md)).
//!
//! `ponytail:` a taut leash pulls straight towards its holder, where vanilla's springs also turn
//! the mob; the four leashes with which some entities of 26.4.1 hang are not built. Upgrade path:
//! vanilla's elastic springs.

mod change;
mod tether;
mod tick;
mod use_leash;

pub(crate) use change::{Leashing, Moved, Tie};

use orewyn_shared::world::behaviour::Pos;

use super::sizes::living_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{NamedSound, SoundCategory};

const LEAD: &str = "minecraft:lead";
/// A leash longer than this breaks.
const SNAP: f64 = 12.0;
/// A leash longer than this, less the widths of both ends, pulls.
const ELASTIC: f64 = 6.0;
/// The box of a knot, which sits this high in its fence block.
const KNOT_WIDTH: f64 = 0.375;
const KNOT_HEIGHT: f64 = 0.5;
const KNOT_LIFT: f64 = 0.375;
/// The box of a player, standing.
const PLAYER_WIDTH: f64 = 0.6;
const PLAYER_HEIGHT: f64 = 1.8;

/// Where the holder of a leash is.
#[derive(Debug, Clone, Copy)]
struct End {
    feet: [f64; 3],
    width: f64,
    height: f64,
}

impl State {
    /// The feet of the holder, if it can still hold a leash in `world`.
    pub(crate) fn holder_feet(&self, holder: EntityId, world: &str) -> Option<[f64; 3]> {
        self.holder(holder, world).map(|end| end.feet)
    }

    fn holder(&self, holder: EntityId, world: &str) -> Option<End> {
        if self.entities.knots.contains(&holder) {
            let knot = self.entities.all.get(&holder)?;
            return (knot.world() == world).then_some(End {
                feet: knot.position,
                width: KNOT_WIDTH,
                height: KNOT_HEIGHT,
            });
        }
        let here = self.members.get(&holder).is_some_and(|w| w == world);
        if !here || self.deaths.is_dead(holder) {
            return None;
        }
        let at = self.activity.positions.get(&holder)?;
        Some(End {
            feet: [at.x, at.y, at.z],
            width: PLAYER_WIDTH,
            height: PLAYER_HEIGHT,
        })
    }

    /// The distance between the middles of the boxes of a leashed thing and a holder.
    fn leash_length(&self, mob: EntityId, holder: EntityId) -> Option<f64> {
        let mob = self.tether(mob)?;
        let end = self.holder(holder, &mob.world)?;
        let mut from = mob.position;
        let mut to = end.feet;
        from[1] += mob.height / 2.0;
        to[1] += end.height / 2.0;
        Some(
            (0..3)
                .map(|i| (to[i] - from[i]).powi(2))
                .sum::<f64>()
                .sqrt(),
        )
    }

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
        }
    }

    /// The width and height of what can be led: a boat, or one of the vanilla mobs that
    /// act.
    fn leashable(&self, mob: EntityId) -> Option<(f64, f64)> {
        let Some(e) = self.entities.all.get(&mob) else {
            return self.tether(mob).map(|boat| (boat.width, boat.height));
        };
        if !e.has_body() || e.wounds.is_dying() {
            return None;
        }
        let kind = e.kind.info()?.name;
        // A plugin's mob with a body is led whatever it looks like.
        let mobs = self.chunks.get(e.world())?.providers.mobs.as_ref();
        let leashes = e.body.is_some() || mobs.is_some_and(|m| m.leashes(kind));
        let (width, height, _) = living_size(kind).filter(|_| leashes)?;
        let scale = if e.life.is_baby() { 0.5 } else { 1.0 };
        Some((f64::from(width) * scale, f64::from(height) * scale))
    }
}
