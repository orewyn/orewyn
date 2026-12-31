//! Publishes the mobs, loose items and minecarts that plugins read by point in the next tick.

use std::collections::BTreeMap;

use crate::kernel::entities::living_size;
use crate::kernel::minecart::Cart;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Fleet;
use crate::kernel::worlds::{SeenCart, SeenItem, SeenMob};
use crate::model::item::{Gear, ItemStack};

impl State {
    pub(super) fn publish_mobs(&self) {
        if !self.worlds.wants::<SeenMob>() {
            return;
        }
        // ponytail: copies every mob each tick while a plugin imports `mobs`; keep the map
        // as they change, as `publish_views` does, once a profile shows it.
        let mut worlds: BTreeMap<String, Vec<SeenMob>> = BTreeMap::new();
        for (_, entity) in self.entities.all.iter() {
            let Some(info) = entity.kind.info() else {
                continue;
            };
            // `living_size` knows no player.
            let mob = living_size(info.name).is_some() && info.name != "armor_stand";
            if !mob || entity.wounds.is_doomed() {
                continue;
            }
            let seen = SeenMob {
                uuid: entity.uuid.as_u128(),
                kind: info.name,
                position: entity.position,
                worn: worn(entity.gear.as_deref()),
            };
            let world = entity.world().clone();
            worlds.entry(world).or_default().push(seen);
        }
        self.worlds.publish(worlds);
    }

    pub(super) fn publish_loose(&self) {
        if !self.worlds.wants::<SeenItem>() {
            return;
        }
        // ponytail: copies every loose item each tick while a plugin imports `items`; keep the
        // map as they change once a profile shows it.
        let mut worlds: BTreeMap<String, Vec<SeenItem>> = BTreeMap::new();
        for (_, entity) in self.entities.all.iter() {
            let Some(stack) = entity.loose.as_ref().and_then(|l| l.item()) else {
                continue;
            };
            let seen = SeenItem {
                uuid: entity.uuid.as_u128(),
                position: entity.position,
                stack: stack.clone(),
            };
            let world = entity.world().clone();
            worlds.entry(world).or_default().push(seen);
        }
        self.worlds.publish(worlds);
    }

    pub(super) fn publish_carts(&self) {
        if !self.worlds.wants::<SeenCart>() {
            return;
        }
        let worlds = self.chunks.iter().map(|(world, chunks)| {
            let carts = chunks.carts.iter().map(|(number, cart)| SeenCart {
                uuid: Fleet::<Cart>::uuid(world, number),
                kind: cart.kind.id().trim_start_matches("minecraft:"),
                position: cart.position,
                velocity: cart.velocity,
            });
            (world.clone(), carts.collect::<Vec<_>>())
        });
        self.worlds.publish(worlds.collect());
    }
}

/// What is in the slots of `gear` that hold something, by their numbers.
fn worn(gear: Option<&Gear>) -> Vec<(u8, ItemStack)> {
    let slots = gear.into_iter().flat_map(|g| (0_u8..).zip(&g.items));
    slots
        .filter_map(|(slot, stack)| Some((slot, stack.clone()?)))
        .collect()
}
