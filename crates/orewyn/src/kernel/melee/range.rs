//! How far an attack reaches, as vanilla's `handleAttack` checks it: the `attack_range` of
//! the held item, else `entity_interaction_range`, and a margin for the delay.

use std::collections::BTreeMap;

use orewyn_shared::world::physics::Aabb;

use crate::model::item::ItemReach;
use crate::model::{AttributeModifier, EquipmentSlot, GameMode, Operation};

use crate::kernel::combat::works_in;
use crate::kernel::inventory::enchantments::SLOTS;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What vanilla's server allows beyond what the client reaches.
const LENIENCE: f64 = 3.0;
/// `entity_interaction_range` of a player, what creative mode adds, and its most.
const RANGE: f64 = 3.0;
const CREATIVE_RANGE: f64 = 2.0;
const MOST_RANGE: f64 = 64.0;

impl State {
    /// Whether an attack of `player` reaches the box `hit`.
    pub(crate) fn attack_reaches(&self, player: EntityId, hit: Aabb) -> bool {
        let Some((from, _, eye)) = self.box_of(player) else {
            return false;
        };
        let eye = [from.x, from.y + eye, from.z];
        let away = (0..3)
            .map(|i| (eye[i] - eye[i].clamp(hit.min[i], hit.max[i])).powi(2))
            .sum::<f64>()
            .sqrt();
        let creative = self.mode_of(player) == GameMode::Creative;
        let held = self.item_reach(player, EquipmentSlot::MainHand);
        let (near, far) = match held.attack_range {
            Some(range) => {
                let (near, far) = if creative {
                    range.creative
                } else {
                    range.survival
                };
                (near - range.margin, far + range.margin)
            }
            None => (0.0, self.interaction_range(player, creative)),
        };
        (near - LENIENCE..=far + LENIENCE).contains(&away)
    }

    /// `entity_interaction_range` with the enchantments and items of a player.
    fn interaction_range(&self, player: EntityId, creative: bool) -> f64 {
        let mut range = self.attribute(player, "entity_interaction_range", RANGE);
        // As vanilla, a later modifier replaces one with the same ID.
        let mut by_id: BTreeMap<String, AttributeModifier> = BTreeMap::new();
        for (slot, name) in SLOTS {
            for (group, modifier) in self.item_reach(player, slot).modifiers {
                if works_in(&group, name) {
                    by_id.insert(modifier.id.clone(), modifier);
                }
            }
        }
        range.modifiers.extend(by_id.into_values());
        if creative {
            range.modifiers.push(AttributeModifier {
                id: "creative_mode_entity_range".to_owned(),
                amount: CREATIVE_RANGE,
                operation: Operation::AddValue,
            });
        }
        range.total().clamp(0.0, MOST_RANGE)
    }

    fn item_reach(&self, player: EntityId, slot: EquipmentSlot) -> ItemReach {
        let inventory = self.inventories.players.get(&player);
        let stack = inventory.and_then(|i| i.shown(slot));
        let format = self.inventories.data.format.as_ref();
        stack
            .filter(|s| !s.components.is_empty())
            .zip(format)
            .map(|(s, format)| format.reach(&s.components))
            .unwrap_or_default()
    }
}
