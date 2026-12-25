//! What harms a cart and when that breaks it (`VehicleEntity.hurtServer`,
//! `MinecartTNT.destroy`): hits, projectiles, explosions, fire and lava.

use orewyn_shared::world::behaviour::{BlockView as _, Pos};
use orewyn_shared::world::game_rules::ENTITY_DROPS;

use super::{Cart, HEIGHT, WIDTH, block_of, chunk_at};
use crate::kernel::blocks::write::Editor;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;
use crate::model::item::ItemStack;

/// The damage above which a cart breaks.
const BREAKS_AT: f32 = 40.0;
/// What a cart is inside of by less than this, it only touches.
const TOUCH: f64 = 1.0e-5;

/// One harm to a cart.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Harm {
    pub amount: f32,
    /// Fire or an explosion: it lights a TNT cart at the first touch.
    pub ignites: bool,
    /// Who did it; a player in creative takes the cart away without its item.
    pub by: Option<EntityId>,
    /// The speed that it adds.
    pub push: [f64; 3],
}

impl Harm {
    /// A blow or a projectile of `by`.
    pub(crate) fn hit(amount: f32, by: Option<EntityId>) -> Self {
        Self {
            amount,
            by,
            ..Self::default()
        }
    }
}

/// What is left of a harmed cart.
enum Outcome {
    Stays,
    /// Gone, with what it held but without its item.
    Discarded,
    /// Broken into its item.
    Destroyed,
}

impl Editor<'_> {
    fn harm_cart(&mut self, number: u64, cart: &mut Cart, harm: Harm, creative: bool) -> Outcome {
        cart.hurt(harm.amount);
        let tnt = cart.fuse().is_some();
        let lights = tnt && harm.ignites;
        if !lights && !creative && cart.damage <= BREAKS_AT {
            return Outcome::Stays;
        }
        if creative && !lights {
            return Outcome::Discarded;
        }
        if tnt && (harm.ignites || cart.moves_hard()) {
            self.wreck_tnt_cart(number, cart, harm.by);
            return Outcome::Stays;
        }
        Outcome::Destroyed
    }

    /// Fire and lava that the cart stands in hurt it. One that this breaks is left for the
    /// end of the tick, which drops its item.
    // ponytail: a cart does not burn on after it has left the fire, and any lava block that it
    // reaches into counts, whatever its level. Upgrade path: the fire ticks of entities.
    pub(super) fn scorch(&mut self, number: u64, cart: &mut Cart) {
        let [x, y, z] = cart.position;
        let half = WIDTH / 2.0;
        let low = block_of([x - half + TOUCH, y + TOUCH, z - half + TOUCH]);
        let high = block_of([x + half - TOUCH, y + HEIGHT - TOUCH, z + half - TOUCH]);
        let (mut fire, mut lava) = (0.0_f32, false);
        for bx in low[0]..=high[0] {
            for by in low[1]..=high[1] {
                for bz in low[2]..=high[2] {
                    let state = self.chunks.state([bx, by, bz]);
                    let name = state.and_then(|s| self.chunks.registry()?.block_name(s));
                    match name {
                        Some("minecraft:fire") => fire = fire.max(1.0),
                        Some("minecraft:soul_fire") => fire = fire.max(2.0),
                        Some("minecraft:lava") => lava = true,
                        _ => {}
                    }
                }
            }
        }
        for amount in [fire, if lava { 4.0 } else { 0.0 }] {
            if amount <= 0.0 {
                continue;
            }
            let harm = Harm {
                amount,
                ignites: true,
                ..Harm::default()
            };
            if matches!(
                self.harm_cart(number, cart, harm, false),
                Outcome::Destroyed
            ) {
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
            Outcome::Stays => {}
            Outcome::Discarded => self.remove_cart(world, number, false),
            Outcome::Destroyed => self.remove_cart(world, number, true),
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
            cart.kind.id(),
        );
        let drops = chunks.game_rules().bool(ENTITY_DROPS);
        if drops {
            self.drop_contents(world, number, at);
        }
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.carts.take(number);
            chunks.touch(chunk);
        }
        if drops && item {
            self.drop_cart(world, at, id);
        }
    }

    /// `Containers.dropContents`: what a cart held lies where it broke, also in creative.
    // ponytail: whole stacks, where vanilla splits them into heaps of 10 to 30. Upgrade path:
    // the random source of vanilla's drops.
    fn drop_contents(&mut self, world: &str, cart: u64, at: Pos) {
        self.unpack_cart_loot(world, cart);
        let held = self.chunks.get(world).and_then(|c| c.carts.get(cart));
        let held = held.filter(|c| c.holds().is_some());
        let data = held.map(|c| c.contents(&self.inventories.data));
        for (_, stack) in data.map(|d| d.items).unwrap_or_default() {
            self.drop_from_block(world, at, stack);
        }
    }

    fn drop_cart(&mut self, world: &str, at: Pos, item: &str) {
        let kind = self.inventories.data.table.get(item);
        if let Some(stack) = kind.and_then(|k| ItemStack::new(k, 1)) {
            self.made_flow(&stack, crate::kernel::item_flow::Cause::Loot);
            self.drop_from_block(world, at, stack);
        }
    }
}
