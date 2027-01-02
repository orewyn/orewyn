//! What harms a cart and when that breaks it: hits, projectiles, explosions, fire and lava.

use orewyn_shared::world::CartKind;
use orewyn_shared::world::behaviour::{BlockView as _, Pos};
use orewyn_shared::world::game_rules::ENTITY_DROPS;

use super::{Cart, HEIGHT, WIDTH, block_of, chunk_at};
use crate::kernel::blocks::write::Editor;
use crate::kernel::inventory::Holding;
use crate::kernel::tick::State;
use crate::kernel::vehicle::{Blow, Harm, hazards};
use crate::model::GameMode;
use crate::model::item::{CustomName, ItemStack};

impl Editor<'_> {
    fn harm_cart(&mut self, number: u64, cart: &mut Cart, harm: Harm, creative: bool) -> Blow {
        let blow = cart.wobble.hurt(harm.amount, creative);
        let tnt = cart.fuse().is_some();
        let lights = tnt && harm.ignites;
        if !lights && blow != Blow::Destroyed {
            return blow;
        }
        if tnt && (harm.ignites || cart.moves_hard()) {
            self.wreck_tnt_cart(number, cart, harm.by);
            return Blow::Stays;
        }
        Blow::Destroyed
    }

    /// Fire and lava that the cart stands in hurt it. One that this breaks is left for the
    /// end of the tick, which drops its item.
    // ponytail: a cart does not burn on after it has left the fire, and any lava block that it
    // reaches into counts, whatever its level. Upgrade path: the fire ticks of entities.
    pub(super) fn scorch(&mut self, number: u64, cart: &mut Cart) {
        let touched = hazards(self.chunks, cart.position, WIDTH, HEIGHT);
        let (fire, lava) = (touched.fire, touched.lava);
        for amount in [fire, if lava { 4.0 } else { 0.0 }] {
            if amount <= 0.0 {
                continue;
            }
            let harm = Harm {
                amount,
                ignites: true,
                ..Harm::default()
            };
            if matches!(self.harm_cart(number, cart, harm, false), Blow::Destroyed) {
                self.changed.wrecked.push(number);
                break;
            }
        }
        if lava {
            cart.cushion();
        }
    }
}

impl State {
    /// Harms the cart `number` of `world` between block ticks, and removes it if that breaks
    /// it.
    pub(crate) fn damage_cart(&mut self, world: &str, number: u64, harm: Harm) {
        let creative = harm
            .by
            .is_some_and(|by| self.mode_of(by) == GameMode::Creative);
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let Some(mut cart) = chunks.carts.take(number) else {
            return;
        };
        cart.velocity = std::array::from_fn(|a| cart.velocity[a] + harm.push[a]);
        chunks.touch(chunk_at(cart.position));
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let outcome = Editor::new(chunks, changed).harm_cart(number, &mut cart, harm, creative);
        // Back in its place: a broken cart still has its loot to fill and its items to drop.
        chunks.carts.put(number, cart);
        self.keep_cart_changes(world);
        match outcome {
            Blow::Stays => {}
            Blow::Discarded => self.remove_cart(world, number, false),
            Blow::Destroyed => self.remove_cart(world, number, true),
        }
    }

    /// Takes away a broken cart. What it held drops, and with `item` the cart itself, unless
    /// the world drops nothing from entities.
    pub(super) fn remove_cart(&mut self, world: &str, number: u64, item: bool) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let Some(cart) = chunks.carts.get(number) else {
            return;
        };
        let (at, chunk, id) = (
            block_of(cart.position),
            chunk_at(cart.position),
            // Vanilla gives no command block or spawner with a broken cart of one.
            match cart.kind {
                CartKind::Command | CartKind::Spawner => "minecraft:minecart",
                kind => kind.id(),
            },
        );
        let name = CustomName::of_entity(&cart.nbt);
        let drops = chunks.game_rules().bool(ENTITY_DROPS);
        if drops {
            self.drop_contents(world, number, at);
        }
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.carts.take(number);
            chunks.touch(chunk);
        }
        if drops && item {
            self.drop_cart(world, at, id, name.as_ref());
        }
    }

    /// What a cart held lies where it broke, also in creative.
    // ponytail: whole stacks, where vanilla splits them into heaps of 10 to 30. Upgrade path: the
    // random source of vanilla's drops.
    fn drop_contents(&mut self, world: &str, cart: u64, at: Pos) {
        self.unpack_vehicle_loot(world, Holding::Cart(cart), None);
        let held = self.chunks.get(world).and_then(|c| c.carts.get(cart));
        let held = held.filter(|c| c.holds().is_some());
        let data = held.map(|c| c.contents(&self.inventories.data));
        for (_, stack) in data.map(|d| d.items).unwrap_or_default() {
            self.drop_from_block(world, at, stack);
        }
    }

    fn drop_cart(&mut self, world: &str, at: Pos, item: &str, name: Option<&CustomName>) {
        let kind = self.inventories.data.table.get(item);
        if let Some(mut stack) = kind.and_then(|k| ItemStack::new(k, 1)) {
            if let Some(name) = name {
                stack = stack.with_custom_name(name);
            }
            self.made_flow(&stack, crate::kernel::item_flow::Cause::Loot);
            self.drop_from_block(world, at, stack);
        }
    }
}
