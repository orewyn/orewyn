//! What whoever holds and wears items, or has effects, has on its attributes, beyond what
//! plugins put there
//! ([ADR-2534](../../../../docs/adr/ADR-2534-plugins-read-the-full-value-of-every-attribute.md)).

use crate::model::item::ItemStack;
use crate::model::{AttributeKind, AttributeModifier, EquipmentSlot, GameMode, Operation};

use crate::kernel::combat::works_in;
use crate::kernel::effects::attribute_modifiers;
use crate::kernel::entities::Entity;
use crate::kernel::inventory::enchantments::SLOTS;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// A modifier and the attribute it is on, without `minecraft:`.
pub(crate) type Worn = (String, AttributeModifier);

impl State {
    /// What the `attribute_modifiers` of the items in the slots add.
    pub(crate) fn item_modifiers<'a>(
        &self,
        item_in: impl Fn(EquipmentSlot) -> Option<&'a ItemStack>,
    ) -> Vec<Worn> {
        let format = self.inventories.data.format.as_ref();
        let mut all = Vec::new();
        for (slot, name) in SLOTS {
            let Some(item) = item_in(slot) else {
                continue;
            };
            let set = format
                .filter(|_| !item.components.is_empty())
                .and_then(|f| f.attribute_modifiers(&item.components));
            let modifiers = set.as_deref().unwrap_or(&item.kind.modifiers);
            let here = modifiers.iter().filter(|m| works_in(&m.slot, name));
            all.extend(here.map(|m| (m.attribute.clone(), m.modifier.clone())));
        }
        all
    }

    /// What the enchantments of the items in the slots add. `soul` is soul speed at work.
    pub(crate) fn enchanted_modifiers<'a>(
        &self,
        item_in: impl Fn(EquipmentSlot) -> Option<&'a ItemStack>,
        soul: bool,
    ) -> Vec<Worn> {
        let Some(data) = &self.player_settings.combat else {
            return Vec::new();
        };
        let mut all = Vec::new();
        for (slot, group) in SLOTS {
            let enchantments = item_in(slot).map(|i| self.enchantments_of(i));
            for on in enchantments.unwrap_or_default() {
                all.extend(data.enchantments.modifiers(on, group));
                if soul && slot == EquipmentSlot::Feet {
                    all.extend(data.enchantments.soul_modifiers(on));
                }
            }
        }
        all
    }

    /// Everything on the attributes of a player: items, enchantments, effects, sprinting and
    /// the reach of creative mode.
    pub(crate) fn player_worn(&self, player: EntityId) -> Vec<(&'static str, AttributeModifier)> {
        let inventory = self.inventories.players.get(&player);
        let item_in = |slot| inventory.and_then(|i| i.shown(slot));
        let soul = inventory.is_some_and(|i| i.footing.soul);
        let mut all = self.item_modifiers(item_in);
        all.extend(self.enchanted_modifiers(item_in, soul));
        let mut all = known(all);
        let sprinting = self.bodies.get(&player).is_some_and(|b| b.stance.sprinting);
        if let Some(living) = self.living_of(player) {
            all.extend(attribute_modifiers(&living.effects, sprinting));
        }
        if self.mode_of(player) == GameMode::Creative {
            all.extend(creative_range());
        }
        all
    }

    /// Everything on the attributes of a mob: items, enchantments and effects.
    pub(crate) fn mob_worn(&self, e: &Entity) -> Vec<(&'static str, AttributeModifier)> {
        let gear = e.gear.as_deref();
        let item_in = |slot| gear.and_then(|g| g.get(slot));
        let mut all = self.item_modifiers(item_in);
        all.extend(self.enchanted_modifiers(item_in, false));
        let mut all = known(all);
        all.extend(attribute_modifiers(&e.wounds.effects, false));
        all
    }
}

/// Those on an attribute that the game has.
fn known(all: Vec<Worn>) -> Vec<(&'static str, AttributeModifier)> {
    let named = |(name, m): Worn| Some((AttributeKind::named(&name)?.name, m));
    all.into_iter().filter_map(named).collect()
}

/// What creative mode adds to how far a player reaches.
pub(crate) fn creative_range() -> [(&'static str, AttributeModifier); 2] {
    let add = |id: &str, amount| AttributeModifier {
        id: id.to_owned(),
        amount,
        operation: Operation::AddValue,
    };
    [
        (
            "block_interaction_range",
            add("creative_mode_block_range", 0.5),
        ),
        (
            "entity_interaction_range",
            add("creative_mode_entity_range", 2.0),
        ),
    ]
}
