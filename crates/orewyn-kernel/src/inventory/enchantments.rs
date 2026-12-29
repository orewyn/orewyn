//! The enchantments on what a player holds and wears, and what they change outside a
//! fight: the attributes that its client predicts with, the wear and repair of items and
//! the curses.

use orewyn_shared::world::ticks::TickRandom;

use crate::model::EquipmentSlot;
use crate::model::item::ItemStack;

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
        let data = self.player_settings.combat.as_ref();
        all.filter_map(|(id, level)| match data {
            Some(data) => data.enchantments.named(&id, level),
            None => Enchantment::named(&id, level),
        })
        .collect()
    }

    /// The enchantments of the item in one slot that work there.
    pub(crate) fn enchantments_in(
        &self,
        player: EntityId,
        slot: EquipmentSlot,
    ) -> Vec<Enchantment> {
        let inventory = self.inventories.players.get(&player);
        let item = inventory.and_then(|i| i.shown(slot));
        let mut all = item.map(|i| self.enchantments_of(i)).unwrap_or_default();
        let name = SLOTS
            .iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, name)| *name);
        if let (Some(data), Some(name)) = (&self.player_settings.combat, name) {
            all.retain(|&on| data.enchantments.works_on(on, name));
        }
        all
    }

    /// The ticks that `on` takes from the wait for a bite, and the luck that it adds.
    pub(crate) fn fishing_gifts(&self, on: &[Enchantment]) -> (i32, i32) {
        let Some(data) = &self.player_settings.combat else {
            return (0, 0);
        };
        let lure: f32 = on.iter().map(|&e| data.enchantments.lure_seconds(e)).sum();
        let luck: f32 = on.iter().map(|&e| data.enchantments.fishing_luck(e)).sum();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a level is at most 255, so both are small"
        )]
        let gifts = ((lure * 20.0) as i32, luck as i32);
        gifts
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
