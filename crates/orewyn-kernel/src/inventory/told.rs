//! The attributes of a player as its client is told of them: what plugins set and what its
//! enchantments add.

use std::collections::BTreeMap;

use crate::model::item::ItemStack;
use crate::model::{ATTRIBUTES, AttributeKind, AttributeModifier, AttributeState, Modifiers};
use crate::model::{CombatCommand, EffectCommand, PlayerCommand};

use crate::kernel::inventory::enchantments::SLOTS;
use crate::kernel::inventory::worn::Worn;
use crate::kernel::inventory::{Inventories, Inventory};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// An attribute with what plugins added and what `enchanted` has on it.
fn state_of(
    name: &str,
    base: f64,
    added: &[AttributeModifier],
    enchanted: &[Worn],
) -> AttributeState {
    let mut modifiers = added.to_vec();
    let on = enchanted.iter().filter(|c| c.0 == name);
    modifiers.extend(on.map(|c| c.1.clone()));
    AttributeState {
        attribute: name.to_owned(),
        base,
        modifiers,
    }
}

/// What the attributes that a client was told were made from. While it holds, a tick
/// has nothing to tell and makes nothing.
#[derive(Debug)]
pub(crate) struct Sources {
    items: Vec<Option<ItemStack>>,
    soul: bool,
    bases: BTreeMap<&'static str, f64>,
    modifiers: Modifiers,
}

impl Inventory {
    fn sources(&self) -> Sources {
        let items = SLOTS.iter().map(|(slot, _)| self.shown(*slot).cloned());
        Sources {
            items: items.collect(),
            soul: self.footing.soul,
            bases: self.bases.clone(),
            modifiers: self.modifiers.clone(),
        }
    }

    fn told_is_current(&self) -> bool {
        self.told_from.as_ref().is_some_and(|from| {
            let items = SLOTS.iter().map(|(slot, _)| self.shown(*slot));
            from.soul == self.footing.soul
                && from.bases == self.bases
                && from.modifiers == self.modifiers
                && items.eq(from.items.iter().map(Option::as_ref))
        })
    }

    /// Forgets what the client was told: the next tick tells it anew.
    pub(crate) fn forget_told_attributes(&mut self) {
        self.attributes.clear();
        self.told_from = None;
    }
}

impl Inventories {
    /// Looks at the attributes of every player again in the next tick, as after a change of
    /// the data that items and enchantments are read with.
    pub(crate) fn check_attributes_again(&mut self) {
        self.players.values_mut().for_each(|i| i.told_from = None);
    }
}

impl State {
    /// One attribute of a player with what plugins and its enchantments add to it.
    pub(crate) fn attribute(&self, player: EntityId, name: &str, base: f64) -> AttributeState {
        state_of(
            name,
            base,
            self.plugin_modifiers(player, name),
            &self.enchanted(player),
        )
    }

    /// The modifiers that plugins added to an attribute of a player.
    fn plugin_modifiers(&self, player: EntityId, name: &str) -> &[AttributeModifier] {
        let inventory = self.inventories.players.get(&player);
        inventory.map_or(&[][..], |i| i.modifiers.of(name))
    }

    /// What the enchantments of a player add to its attributes.
    fn enchanted(&self, player: EntityId) -> Vec<Worn> {
        let inventory = self.inventories.players.get(&player);
        let soul = inventory.is_some_and(|i| i.footing.soul);
        self.enchanted_modifiers(|slot| inventory.and_then(|i| i.shown(slot)), soul)
    }

    /// Tells each player whose items changed an attribute what it is now. Vanilla tells of
    /// what items add too; an attribute that plugins changed has it here, as the update
    /// replaces all that the client has.
    pub(crate) fn sync_attributes(&mut self) {
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            if self.inventory(player).told_is_current() {
                continue;
            }
            let now = self.told_attributes(player);
            let inventory = self.inventory(player);
            inventory.told_from = Some(inventory.sources());
            let (told, bases) = (&inventory.attributes, &inventory.bases);
            let changed: Vec<AttributeState> = now
                .into_iter()
                .filter(
                    |value| match told.iter().find(|t| t.attribute == value.attribute) {
                        Some(told) => told != value,
                        None => {
                            bases.contains_key(value.attribute.as_str())
                                || !value.modifiers.is_empty()
                        }
                    },
                )
                .collect();
            if changed.is_empty() {
                continue;
            }
            let told = &mut self.inventory(player).attributes;
            told.retain(|t| changed.iter().all(|c| c.attribute != t.attribute));
            told.extend(changed.iter().cloned());
            // An update replaces all modifiers, also those of the effects.
            let changed = changed
                .into_iter()
                .map(|items| self.with_effects(player, items))
                .collect();
            let command = CombatCommand::Effects(EffectCommand::Attributes(changed));
            self.send_command(player, PlayerCommand::Combat(command));
        }
    }

    /// Every attribute that clients are told of, without the effects.
    fn told_attributes(&self, player: EntityId) -> Vec<AttributeState> {
        let enchanted = self.enchanted(player);
        let inventory = self.inventories.players.get(&player);
        let items = self.item_modifiers(|slot| inventory.and_then(|i| i.shown(slot)));
        let synced = ATTRIBUTES.iter().filter(|a| a.synced);
        synced
            .map(|a| self.told_state(player, a, &enchanted, &items))
            .collect()
    }

    /// What a client is told of one attribute, without the effects.
    pub(crate) fn told_attribute(&self, player: EntityId, a: &AttributeKind) -> AttributeState {
        let inventory = self.inventories.players.get(&player);
        let items = self.item_modifiers(|slot| inventory.and_then(|i| i.shown(slot)));
        self.told_state(player, a, &self.enchanted(player), &items)
    }

    fn told_state(
        &self,
        player: EntityId,
        a: &AttributeKind,
        enchanted: &[Worn],
        items: &[Worn],
    ) -> AttributeState {
        let base = self.attribute_base(player, a.name, a.base);
        let added = self.plugin_modifiers(player, a.name);
        let mut state = state_of(a.name, base, added, enchanted);
        let inventory = self.inventories.players.get(&player);
        let set = inventory.is_some_and(|i| i.bases.contains_key(a.name));
        if set || !added.is_empty() {
            let of_items = items.iter().filter(|m| m.0 == a.name);
            state.modifiers.extend(of_items.map(|m| m.1.clone()));
        }
        state
    }
}
