//! How far a player reaches an entity, as vanilla checks it: `entity_interaction_range` and a
//! margin for the delay. For an attack, the `attack_range` of the held item replaces the range.

use std::collections::BTreeMap;

use orewyn_shared::world::physics::Aabb;

use crate::model::item::ItemReach;
use crate::model::{AttributeModifier, EquipmentSlot, GameMode};

use crate::kernel::inventory::worn::creative_range;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What vanilla's server allows beyond what the client reaches, for an attack or a use.
const LENIENCE: f64 = 3.0;
/// The same for the screen of an entity, which stays open a block farther.
const SCREEN_LENIENCE: f64 = 4.0;
/// `entity_interaction_range` of a player and its most.
const RANGE: f64 = 3.0;
const MOST_RANGE: f64 = 64.0;

impl State {
    /// Whether an attack of `player` reaches the box `hit`.
    pub(crate) fn attack_reaches(&self, player: EntityId, hit: Aabb) -> bool {
        let Some(away) = self.eyes_to(player, hit) else {
            return false;
        };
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

    /// Whether `player` can use the entity with the box `hit`.
    pub(crate) fn use_reaches(&self, player: EntityId, hit: Aabb) -> bool {
        self.within_range(player, hit, LENIENCE)
    }

    /// Whether `player` is near enough to keep the screen of the entity with the box `hit`.
    pub(crate) fn screen_reaches(&self, player: EntityId, hit: Aabb) -> bool {
        self.within_range(player, hit, SCREEN_LENIENCE)
    }

    fn within_range(&self, player: EntityId, hit: Aabb, margin: f64) -> bool {
        let creative = self.mode_of(player) == GameMode::Creative;
        self.eyes_to(player, hit)
            .is_some_and(|away| away < self.interaction_range(player, creative) + margin)
    }

    /// How far the eyes of a player are from the box `hit`.
    fn eyes_to(&self, player: EntityId, hit: Aabb) -> Option<f64> {
        let (from, _, eye) = self.box_of(player)?;
        let eye = [from.x, from.y + eye, from.z];
        let [low, high] = [hit.min, hit.max].map(<[f64; 3]>::from);
        let squared: f64 = (0..3)
            .map(|i| (eye[i] - eye[i].clamp(low[i], high[i])).powi(2))
            .sum();
        Some(squared.sqrt())
    }

    /// `entity_interaction_range` with the enchantments and items of a player.
    fn interaction_range(&self, player: EntityId, creative: bool) -> f64 {
        let mut range = self.attribute(player, "entity_interaction_range", RANGE);
        let inventory = self.inventories.players.get(&player);
        // As vanilla, a later modifier replaces one with the same ID.
        let mut by_id: BTreeMap<String, AttributeModifier> = BTreeMap::new();
        for (name, modifier) in self.item_modifiers(|s| inventory.and_then(|i| i.shown(s))) {
            if name == "entity_interaction_range" {
                by_id.insert(modifier.id.clone(), modifier);
            }
        }
        range.modifiers.extend(by_id.into_values());
        if creative {
            let added = creative_range().into_iter();
            let added = added.filter(|a| a.0 == "entity_interaction_range");
            range.modifiers.extend(added.map(|a| a.1));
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
