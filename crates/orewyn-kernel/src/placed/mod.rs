//! What a player does by hand with an armour stand, an item frame or a painting: put an item on it,
//! turn it or take it, and break what hangs; and what a shot, a blast or a lost support breaks of it
//! ([ADR-2869](../../../../docs/adr/ADR-2869-hanging-entities-break-as-in-vanilla.md)).
//!
//! `ponytail:` a stand gives up its pieces from the head down, not by the height of the
//! click, does not swap a piece for another, and is not broken. Upgrade path: the place of
//! the click from the interact packet, and the health of a stand.

mod apply;
mod broken;
mod change;
mod plugins;
mod unprompted;

use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{PlacedBody, SavedPlaced, Stand};

use crate::kernel::store::EntityId;
use crate::kernel::structure_blocks::{placed_box, placed_size};
use crate::kernel::tick::State;
use crate::model::item::{Equip, index_of};
use crate::model::{GameMode, Hand};

pub(crate) use change::{Change, PlacedChange};
pub use plugins::PlacedEdit;
pub(crate) use unprompted::Unprompted;

/// The slot of the main hand in [`Stand::equipment`], and the order in which a stand is
/// undressed.
const MAIN_HAND: usize = 0;
const UNDRESS: [usize; 6] = [5, 4, 3, 2, 0, 1];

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
        let [x, _, z] = [0, 1, 2].map(|a| f64::midpoint(body.min[a], body.max[a]));
        let [width, height] = placed_size(&placed, self.hanging_size(&placed));
        let feet = [x, body.min[1], z];
        let hit = Aabb::of_entity(feet, width, height);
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
        hand: Hand,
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
                self.stand_change(player, stand, held.as_ref().map(|(slot, _)| *slot))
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
        stand: &Stand,
        slot: Option<usize>,
    ) -> Option<Change> {
        let filled = |at: usize| stand.equipment.get(at).is_some_and(|s| !s.is_empty());
        let Some(slot) = slot else {
            return UNDRESS
                .into_iter()
                .find(|&at| filled(at))
                .map(Change::Undress);
        };
        let stack = self.inventory(player).own.get(slot)?.as_ref()?;
        let equip = stack.kind.equip;
        let at = equip.map_or(MAIN_HAND, |e| index_of(e.into()));
        // A hand is shut on a stand without arms.
        let hand = matches!(equip, None | Some(Equip::OffHand));
        let shut = hand && stand.flags & Stand::ARMS == 0;
        (!shut && !filled(at)).then_some(Change::Dress(at))
    }

    /// Returns whether `target` is a frame or a painting, which a swing then hits.
    pub(crate) fn attack_placed(&mut self, player: EntityId, target: EntityId) -> bool {
        let Some((world, placed)) = self.reached(player, target, true) else {
            return false;
        };
        let change = match &placed.body {
            PlacedBody::Frame(frame) if !frame.item.is_empty() => Change::Empty,
            PlacedBody::Frame(_) | PlacedBody::Painting { .. } => Change::Break,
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
