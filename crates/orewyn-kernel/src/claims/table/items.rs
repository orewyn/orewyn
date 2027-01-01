//! Which plugins claim an item, a vehicle or the crafting grids of an item.

use orewyn_contracts::{BlockHook, ItemClaim};

use super::{Claimant, Claims};

impl Claims {
    /// How a plugin has an item eaten or drunk. The last one wins, as for blocks.
    pub(crate) fn item(&self, name: &str) -> Option<ItemClaim> {
        let mut claimants = self.claimants.iter().rev();
        claimants.find_map(|c| c.items.get(name).copied())
    }

    /// The numbers of the plugins that answer a crafting grid of the items `names`, the one
    /// to ask first in front: the last one wins, as for blocks.
    pub(crate) fn crafting(&self, names: &[&str]) -> Vec<u16> {
        let wants = |c: &Claimant| names.iter().any(|n| c.crafting.contains(*n));
        let owners = (1..).zip(&self.claimants).filter(|(_, c)| wants(c));
        let mut owners: Vec<u16> = owners.map(|(at, _)| at).collect();
        owners.reverse();
        owners
    }

    /// The number of the plugin that claims the `loot` hook of a vehicle type, such as
    /// `minecraft:chest_minecart`. The last one wins, as for blocks.
    pub(crate) fn vehicle_loot(&self, kind: &str) -> Option<u16> {
        let claimed = |c: &&Claimant| {
            c.blocks
                .get(kind)
                .is_some_and(|h| h.contains(&BlockHook::Loot))
        };
        let at = self.claimants.iter().rposition(|c| claimed(&c))?;
        u16::try_from(at + 1).ok()
    }
}
