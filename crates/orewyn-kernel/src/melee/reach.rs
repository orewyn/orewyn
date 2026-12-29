//! What an attack reads of the two players: their boxes, the reach, water and armour.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::physics::Aabb;

use crate::model::item::ItemStack;
use crate::model::{EquipmentSlot, GameMode};

use crate::kernel::combat::{self, Changed, Equipment};
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use crate::kernel::inventory::enchantments::ARMOR;
use crate::kernel::movement::eye_height;

const WIDTH: f64 = 0.6;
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
        // Vanilla's sleeping box, which is narrower too.
        let (width, height, eye) = if stance.sleeping.is_some() {
            (0.2, 0.2, 0.2)
        } else {
            (WIDTH, self.player_height(player), eye_height(stance))
        };
        Some((at, Aabb::of_entity(at.block().into(), width, height), eye))
    }

    pub(super) fn in_reach(&self, attacker: EntityId, target: EntityId) -> bool {
        self.box_of(target)
            .is_some_and(|(_, hit, _)| self.attack_reaches(attacker, hit))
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
        let mut worn = self.protection(|slot| inventory.and_then(|i| i.shown(slot)));
        if let Some(changed) = self.player_changes(player) {
            changed.protect(&mut worn, 0.0);
        }
        worn
    }

    /// What plugins changed of the attributes of a player.
    pub(crate) fn player_changes(&self, player: EntityId) -> Option<Changed<'_>> {
        let inventory = self.inventories.players.get(&player)?;
        Some(Changed {
            bases: &inventory.bases,
            modifiers: &inventory.modifiers,
        })
    }

    /// What the armour of whoever wears `item_in` in each slot adds up to.
    pub(crate) fn protection<'a>(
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
