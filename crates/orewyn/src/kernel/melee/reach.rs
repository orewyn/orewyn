//! What an attack reads of the two players: their boxes, the reach, water and armour.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::physics::Aabb;

use crate::model::item::ItemStack;
use crate::model::{EquipmentSlot, GameMode};

use crate::kernel::combat::{self, Equipment};
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use crate::kernel::inventory::enchantments::ARMOR;

const WIDTH: f64 = 0.6;
/// How far the eye may be from the box of the target: the range of 3 and vanilla's margin.
const REACH: f64 = 6.0;
const CREATIVE_REACH: f64 = 8.0;

impl State {
    pub(crate) fn mode_of(&self, player: EntityId) -> GameMode {
        self.worlds
            .client_of(player)
            .map(|c| c.mode)
            .unwrap_or_default()
    }

    /// The box of a player, by its pose.
    pub(crate) fn box_of(&self, player: EntityId) -> Option<(Position, Aabb, f64)> {
        let at = *self.activity.positions.get(&player)?;
        let stance = self
            .bodies
            .get(&player)
            .map(|b| b.stance)
            .unwrap_or_default();
        let (height, eye) = if stance.gliding {
            (0.6, 0.4)
        } else if stance.sneaking {
            (1.5, 1.27)
        } else {
            (1.8, 1.62)
        };
        Some((at, Aabb::of_entity(at.block(), WIDTH, height), eye))
    }

    pub(super) fn in_reach(&self, attacker: EntityId, target: EntityId, mode: GameMode) -> bool {
        let (Some((from, _, eye)), Some((_, hit, _))) =
            (self.box_of(attacker), self.box_of(target))
        else {
            return false;
        };
        let eye = [from.x, from.y + eye, from.z];
        let squared: f64 = (0..3)
            .map(|i| (eye[i] - eye[i].clamp(hit.min[i], hit.max[i])).powi(2))
            .sum();
        let reach = if mode == GameMode::Creative {
            CREATIVE_REACH
        } else {
            REACH
        };
        squared <= reach * reach
    }

    /// Whether the feet of a player are in water.
    pub(super) fn in_water(&self, player: EntityId) -> bool {
        let (Some(physics), Some(at)) = (
            self.physics_of(player),
            self.activity.positions.get(&player),
        ) else {
            return false;
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a floored position inside the world"
        )]
        let [x, y, z] = at.block().map(|v| v.floor() as i32);
        let chunk = self
            .members
            .get(&player)
            .and_then(|w| self.chunks.get(w))
            .and_then(|c| c.full(ChunkPos::of_block(x, z)));
        chunk
            .and_then(|c| c.block(x, y, z))
            .is_some_and(|s| physics.is_water(s))
    }

    /// What the armour of a player adds up to.
    pub(super) fn equipment_of(&self, player: EntityId) -> Equipment {
        let inventory = self.inventories.players.get(&player);
        self.protection(|slot| inventory.and_then(|i| i.shown(slot)))
    }

    /// What the armour of whoever wears `item_in` in each slot adds up to.
    pub(in crate::kernel) fn protection<'a>(
        &self,
        item_in: impl Fn(EquipmentSlot) -> Option<&'a ItemStack>,
    ) -> Equipment {
        let mut worn = Equipment::default();
        for slot in ARMOR {
            let Some(item) = item_in(slot) else {
                continue;
            };
            worn.enchantments.extend(self.enchantments_of(item));
            worn.helmet |= slot == EquipmentSlot::Head;
            if let Some(piece) = combat::armor(&item.kind.name) {
                worn.armor += f64::from(piece.armor);
                worn.toughness += f64::from(piece.toughness);
                worn.knockback_resistance += f64::from(piece.knockback_resistance);
            }
        }
        worn
    }
}
