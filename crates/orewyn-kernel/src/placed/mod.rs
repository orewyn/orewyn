//! What a player does by hand with an armour stand, an item frame or a painting: put an item on
//! it, turn it, take it or swap it, name a stand, and break what is placed; what a shot, a
//! blast or a lost support breaks of it ([ADR-2869](../../../../docs/adr/ADR-2869-hanging-entities-break-as-in-vanilla.md),
//! [ADR-2868](../../../../docs/adr/ADR-2868-armour-stands-break-and-fall.md)); and how stands
//! move.

mod apply;
mod broken;
mod change;
mod moving;
mod plugins;
mod stand;
mod swap;
mod unprompted;

use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{PlacedBody, SavedPlaced, Stand};

use crate::kernel::store::EntityId;
use crate::kernel::structure_blocks::{placed_box, placed_size};
use crate::kernel::tick::State;
use crate::model::item::{Equip, index_of};
use crate::model::{GameMode, Hand};

pub(crate) use change::{Change, PlacedChange};
pub(crate) use moving::{StandState, has_body};
pub use plugins::PlacedEdit;
pub(crate) use stand::breakable;
pub(crate) use unprompted::Unprompted;

const NAME_TAG: &str = "minecraft:name_tag";

impl State {
    /// The placed entity that `player` sees as `id` and can reach, and its world.
    fn reached(
        &self,
        player: EntityId,
        id: EntityId,
        attack: bool,
    ) -> Option<(String, SavedPlaced)> {
        let world = self.members.get(&player)?;
        if self.mode_of(player) == GameMode::Spectator {
            return None;
        }
        let uuid = self.placed_uuid(world, id)?;
        let placed = self.placed_by_uuid(world, uuid)?;
        let body = placed_box(&placed, self.hanging_size(&placed));
        let [x, z] = [
            f64::midpoint(body.min.x, body.max.x),
            f64::midpoint(body.min.z, body.max.z),
        ];
        let [width, height] = placed_size(&placed, self.hanging_size(&placed));
        let feet = [x, body.min.y, z];
        let hit = Aabb::of_entity(feet.into(), width, height);
        let near = if attack {
            self.attack_reaches(player, hit)
        } else {
            self.use_reaches(player, hit)
        };
        near.then(|| (world.clone(), placed))
    }

    pub(crate) fn placed_by_uuid(&self, world: &str, uuid: [u8; 16]) -> Option<SavedPlaced> {
        let chunks = self.chunks.get(world)?.placed_chunks();
        let mut chunks = chunks;
        chunks.find_map(|c| c.placed.iter().flatten().find(|p| p.uuid == uuid).cloned())
    }

    /// Returns whether `target` is a stand or a frame, which a use is then about.
    pub(crate) fn use_placed(
        &mut self,
        player: EntityId,
        target: EntityId,
        (hand, height): (Hand, f32),
        queued: Option<u8>,
    ) -> bool {
        let Some((world, placed)) = self.reached(player, target, false) else {
            return false;
        };
        let held = self.used_item(player, hand, queued);
        let hotbar = queued.unwrap_or_else(|| self.inventory(player).selected);
        let change = match &placed.body {
            PlacedBody::Frame(frame) if !frame.item.is_empty() => Some(Change::Turn),
            PlacedBody::Frame(_) => held.as_ref().map(|_| Change::Fill),
            PlacedBody::Stand(stand) if stand.flags & Stand::MARKER == 0 => {
                let slot = held.as_ref().map(|(slot, _)| *slot);
                self.stand_change(player, (&placed, stand), slot, height)
            }
            _ => return false,
        };
        if let Some(change) = change {
            let change = PlacedChange {
                world,
                uuid: placed.uuid,
                change,
                held: self.held_as(player, hand, hotbar),
            };
            self.change_placed(player, &change);
        }
        true
    }

    /// What the item in `slot` of the inventory, or the empty hand, does to a stand.
    fn stand_change(
        &mut self,
        player: EntityId,
        (placed, stand): (&SavedPlaced, &Stand),
        slot: Option<usize>,
        height: f32,
    ) -> Option<Change> {
        let stack = match slot {
            Some(slot) => Some(self.inventory(player).own.get(slot)?.as_ref()?),
            None => None,
        };
        if let Some(stack) = stack.filter(|s| s.kind.name == NAME_TAG) {
            return stack.custom_name().map(|_| Change::Name);
        }
        let worn_at = stack.map(|s| {
            let equip = s.kind.equip;
            equip.map_or(swap::MAIN_HAND, |e: Equip| index_of(e.into()))
        });
        let locks = stand::locks(placed, stand);
        swap::slot_of(stand, locks, worn_at, height).map(Change::Swap)
    }

    /// Returns whether `target` is a stand, a frame or a painting, which a swing then hits.
    pub(crate) fn attack_placed(&mut self, player: EntityId, target: EntityId) -> bool {
        let Some((world, placed)) = self.reached(player, target, true) else {
            return false;
        };
        let change = match &placed.body {
            PlacedBody::Frame(frame) if !frame.item.is_empty() => Change::Empty,
            PlacedBody::Frame(_) | PlacedBody::Painting { .. } => Change::Break,
            PlacedBody::Stand(_) => Change::Hit,
            _ => return false,
        };
        let change = PlacedChange {
            world,
            uuid: placed.uuid,
            change,
            held: self.held_as(player, Hand::Main, 0),
        };
        self.change_placed(player, &change);
        true
    }
}

/// The entity kind that clients know a placed entity by, without the namespace.
pub(crate) const fn kind(body: &PlacedBody) -> &'static str {
    match body {
        PlacedBody::Stand(_) => "armor_stand",
        PlacedBody::Frame(f) if f.glowing => "glow_item_frame",
        PlacedBody::Frame(_) => "item_frame",
        PlacedBody::Painting { .. } => "painting",
        PlacedBody::Crystal { .. } => "end_crystal",
        PlacedBody::Cushion { .. } => "cushion",
    }
}
