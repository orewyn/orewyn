//! What plugins read of the players' inventories, brought up to date by the kernel.

use crate::model::MenuId;
use crate::model::item::{Carried, ItemStack};

use super::Snapshot;
use crate::kernel::store::EntityId;
use crate::kernel::worlds::Worlds;
use crate::kernel::worlds::table::Writer;

/// Whether the published row says what the player holds. The stacks are compared by what
/// makes them differ, so a tick without a change copies nothing.
fn same<'a>(row: &Carried, selected: u8, now: impl Iterator<Item = (u8, &'a ItemStack)>) -> bool {
    let old = row.slots.iter().map(|(slot, s)| (*slot, s));
    row.selected == selected
        && old
            .map(|(i, s)| (i, s.kind.id, s.count, s.damage, &s.components))
            .eq(now.map(|(i, s)| (i, s.kind.id, s.count, s.damage, &s.components)))
}

/// Replaces the row of a player, if it changed, and says whether it did.
fn update<'a>(
    carried: &mut Writer<'_, Snapshot>,
    entity: EntityId,
    selected: u8,
    held: impl Iterator<Item = (u8, &'a ItemStack)> + Clone,
) -> bool {
    if carried
        .get(&entity)
        .is_some_and(|row| same(row, selected, held.clone()))
    {
        return false;
    }
    let slots = held.map(|(i, s)| (i, s.clone())).collect();
    carried.insert(entity, Carried { slots, selected });
    true
}

impl Worlds {
    /// Brings what plugins read of inventories up to date, and forgets players who left.
    /// Returns whether anything changed.
    pub(crate) fn publish_carried<'a, I>(
        &self,
        players: impl Iterator<Item = (EntityId, u8, I)> + Clone,
    ) -> bool
    where
        I: Iterator<Item = (u8, &'a ItemStack)> + Clone,
    {
        let Ok(mut carried) = self.carried.write() else {
            return false;
        };
        let (mut here, mut changed) = (0, false);
        for (entity, selected, held) in players.clone() {
            here += 1;
            changed |= update(&mut carried, entity, selected, held);
        }
        // Every player above has a row now, so a longer table holds some who left.
        if carried.len() == here {
            return changed;
        }
        let mut left: std::collections::BTreeSet<EntityId> = carried.keys().copied().collect();
        for (entity, ..) in players {
            left.remove(&entity);
        }
        for gone in left {
            carried.remove(&gone);
            self.publish_menu(gone, None);
        }
        true
    }

    /// Forgets the rows of one player who left.
    pub(crate) fn forget_carried(&self, entity: EntityId) {
        if let Ok(mut carried) = self.carried.write()
            && carried.remove(&entity).is_some()
        {
            self.publish_menu(entity, None);
        }
    }

    /// What a player's open plugin menu holds, or that it has none open.
    pub(crate) fn publish_menu(
        &self,
        entity: EntityId,
        menu: Option<(MenuId, Vec<(u8, ItemStack)>)>,
    ) {
        let Ok(mut menus) = self.menus.write() else {
            return;
        };
        match menu {
            Some(menu) if menus.get(&entity) != Some(&menu) => {
                menus.insert(entity, menu);
            }
            None if menus.contains_key(&entity) => {
                menus.remove(&entity);
            }
            _ => {}
        }
    }

    /// The same for one player.
    pub(crate) fn publish_carried_of<'a>(
        &self,
        entity: EntityId,
        selected: u8,
        held: impl Iterator<Item = (u8, &'a ItemStack)> + Clone,
    ) {
        if let Ok(mut carried) = self.carried.write() {
            update(&mut carried, entity, selected, held);
        }
    }
}
