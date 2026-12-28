//! Publishes the loose items and minecarts that plugins read in the next tick.

use std::collections::BTreeMap;

use crate::kernel::minecart::Cart;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Fleet;
use crate::kernel::worlds::{SeenCart, SeenItem};

impl State {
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
