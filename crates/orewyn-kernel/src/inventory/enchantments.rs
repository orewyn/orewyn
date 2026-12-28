//! The enchantments on what a player holds and wears, and what they change outside a
//! fight: the attributes that its client predicts with, the wear and repair of items and
//! the curses.

use crate::model::{SETTABLE, Settable};
use std::collections::BTreeMap;

use orewyn_shared::world::ticks::TickRandom;

use crate::model::item::ItemStack;
use crate::model::{AttributeState, CombatCommand, EffectCommand, EquipmentSlot, PlayerCommand};

use crate::kernel::combat::{self, Enchantment};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What the boots remember of where their wearer was.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Footing {
    /// Soul speed is at work.
    pub soul: bool,
    /// The block in which frost walker last froze water.
    pub frozen_at: Option<[i32; 3]>,
}

/// The slots that armour is worn in.
pub(crate) const ARMOR: [EquipmentSlot; 4] = [
    EquipmentSlot::Head,
    EquipmentSlot::Chest,
    EquipmentSlot::Legs,
    EquipmentSlot::Feet,
];

/// The slots whose enchantments work, with vanilla's names.
pub(crate) const SLOTS: [(EquipmentSlot, &str); 6] = [
    (EquipmentSlot::MainHand, "mainhand"),
    (EquipmentSlot::OffHand, "offhand"),
    (EquipmentSlot::Head, "head"),
    (EquipmentSlot::Chest, "chest"),
    (EquipmentSlot::Legs, "legs"),
    (EquipmentSlot::Feet, "feet"),
];

/// The attributes that enchantments change, that the client needs to know and
/// that no plugin sets.
const UNSETTABLE: [Settable; 2] = [
    unsettable("mining_efficiency", 0.0),
    unsettable("submerged_mining_speed", 0.2),
];

const fn unsettable(name: &'static str, base: f64) -> Settable {
    Settable {
        name,
        base,
        range: (base, base),
    }
}

impl State {
    /// The enchantments of a stack that the kernel reads.
    pub(crate) fn enchantments_of(&self, stack: &ItemStack) -> Vec<Enchantment> {
        if stack.components.is_empty() {
            return Vec::new();
        }
        let Some(format) = &self.inventories.data.format else {
            return Vec::new();
        };
        let all = format.enchantments(&stack.components).into_iter();
        all.filter_map(|(id, level)| Enchantment::named(&id, level))
            .collect()
    }

    /// The enchantments of the item in one slot.
    pub(crate) fn enchantments_in(
        &self,
        player: EntityId,
        slot: EquipmentSlot,
    ) -> Vec<Enchantment> {
        let inventory = self.inventories.players.get(&player);
        let item = inventory.and_then(|i| i.shown(slot));
        item.map(|i| self.enchantments_of(i)).unwrap_or_default()
    }

    /// One attribute of a player with what plugins and its items add to it.
    pub(crate) fn attribute(&self, player: EntityId, name: &str, base: f64) -> AttributeState {
        let inventory = self.inventories.players.get(&player);
        let added = inventory.map_or(&[][..], |i| i.modifiers.of(name));
        let mut value = AttributeState {
            attribute: name.to_owned(),
            base,
            modifiers: added.to_vec(),
        };
        let Some(data) = &self.player_settings.combat else {
            return value;
        };
        let soul = inventory.is_some_and(|i| i.footing.soul);
        for (slot, group) in SLOTS {
            for on in self.enchantments_in(player, slot) {
                let mut changes = data.enchantments.modifiers(on, group);
                if soul && slot == EquipmentSlot::Feet {
                    changes.extend(data.enchantments.soul_modifiers(on));
                }
                let changes = changes.into_iter().filter(|c| c.0 == name);
                value.modifiers.extend(changes.map(|c| c.1));
            }
        }
        value
    }

    /// Tells each player whose items changed an attribute what it is now.
    pub(crate) fn sync_attributes(&mut self) {
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            let now: BTreeMap<&str, AttributeState> = SETTABLE
                .iter()
                .chain(&UNSETTABLE)
                .map(|a| {
                    let base = self.attribute_base(player, a.name, a.base);
                    (a.name, self.attribute(player, a.name, base))
                })
                .collect();
            let inventory = self.inventory(player);
            let (told, bases) = (&inventory.attributes, &inventory.bases);
            let changed: Vec<AttributeState> = now
                .into_values()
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

    /// The points of `cost` that wear a tool, of which Unbreaking spares some.
    pub(crate) fn unspared(&self, player: EntityId, stack: &ItemStack, cost: u32) -> u32 {
        let Some(data) = &self.player_settings.combat else {
            return cost;
        };
        let all = self.enchantments_of(stack).into_iter();
        let armor = combat::armor(&stack.kind.name).is_some();
        let spare: f32 = all
            .map(|on| data.enchantments.spare_chance(on, armor))
            .sum();
        let mut random = TickRandom::new(&[self.tick, player.0, u64::from(stack.damage)]);
        let worn = (0..cost).filter(|_| unit(&mut random) >= spare).count();
        u32::try_from(worn).unwrap_or(u32::MAX)
    }

    /// Spends experience points on the damaged held and worn items that have Mending,
    /// one at random after another. Returns the points that are left.
    pub(crate) fn mend(&mut self, player: EntityId, mut points: u32) -> u32 {
        let Some(data) = self.player_settings.combat.clone() else {
            return points;
        };
        for round in 0..SLOTS.len() {
            let mendable: Vec<(EquipmentSlot, f32)> = SLOTS
                .iter()
                .filter_map(|&(slot, _)| {
                    let inventory = self.inventories.players.get(&player)?;
                    let item = inventory.shown(slot).filter(|i| i.damage > 0)?;
                    let factor = self
                        .enchantments_of(item)
                        .into_iter()
                        .find_map(|on| data.enchantments.repair_per_point(on))?;
                    Some((slot, factor))
                })
                .collect();
            let seed = [self.tick, player.0, u64::try_from(round).unwrap_or(0)];
            let random = TickRandom::new(&seed).next_u64();
            let count = u64::try_from(mendable.len()).unwrap_or(0);
            let Some(&(slot, factor)) = random
                .checked_rem(count)
                .and_then(|at| mendable.get(usize::try_from(at).ok()?))
            else {
                break;
            };
            points = self.repair(player, slot, factor, points);
            if points == 0 {
                break;
            }
        }
        points
    }

    /// Repairs the item in one slot with up to `points`. Returns what is left of them.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Java float arithmetic on small numbers"
    )]
    fn repair(&mut self, player: EntityId, slot: EquipmentSlot, factor: f32, points: u32) -> u32 {
        let inventory = self.inventory(player);
        let Some(item) = inventory.shown_mut(slot) else {
            return points;
        };
        let can = (points as f32 * factor) as u32;
        if can == 0 {
            return points;
        }
        let repaired = can.min(item.damage);
        item.damage -= repaired;
        self.show_window(player);
        points - (u64::from(repaired) * u64::from(points) / u64::from(can)) as u32
    }

    /// Whether a stack may not be taken out of the slot that wears it.
    pub(crate) fn binds(&self, stack: &ItemStack) -> bool {
        let data = self.player_settings.combat.as_ref();
        data.is_some_and(|d| {
            let all = self.enchantments_of(stack);
            all.into_iter().any(|on| d.enchantments.binds(on))
        })
    }

    /// Whether a stack is gone when its owner dies.
    pub(crate) fn vanishes(&self, stack: &ItemStack) -> bool {
        let data = self.player_settings.combat.as_ref();
        data.is_some_and(|d| {
            let all = self.enchantments_of(stack);
            all.into_iter().any(|on| d.enchantments.vanishes(on))
        })
    }
}

/// A float in `0..1`.
#[expect(clippy::cast_precision_loss, reason = "24 bits fit a float")]
fn unit(random: &mut TickRandom) -> f32 {
    (random.next_u64() >> 40) as f32 / (1_u32 << 24) as f32
}
