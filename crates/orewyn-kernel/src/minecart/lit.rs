//! What happens to carts outside their own tick: a burning arrow on a TNT cart and what the
//! clients are told.

use crate::kernel::blocks::write::Editor;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The entity event that starts the fuse on the clients.
const LIT: i8 = 70;

impl State {
    /// Takes over the lit carts and explosions of a cart that was hit between block ticks,
    /// which the end of this tick would drop otherwise.
    pub(super) fn keep_cart_changes(&mut self, world: &str) {
        self.settle_carts();
        if let Some(changed) = self.blocks.changed.get_mut(world) {
            let blasts = std::mem::take(&mut changed.blasts);
            let queued = blasts.into_iter().map(|b| (world.to_owned(), b));
            self.blocks.blasts.extend(queued);
        }
    }

    /// Starts the fuse of the lit carts on the clients that see them, and removes the carts
    /// that fire broke.
    pub(crate) fn settle_carts(&mut self) {
        let mut wrecked = Vec::new();
        for (world, changed) in &mut self.blocks.changed {
            for number in std::mem::take(&mut changed.primed) {
                if let Some(id) = self.tracking.cart_id(world, number) {
                    self.tracking.status(world.clone(), id, LIT);
                }
            }
            let carts = std::mem::take(&mut changed.wrecked);
            wrecked.extend(carts.into_iter().map(|number| (world.clone(), number)));
        }
        for (world, number) in wrecked {
            self.remove_cart(&world, number, true);
        }
    }

    /// A burning arrow of `owner` hit the cart `number`: it explodes with the speed of the
    /// arrow.
    pub(crate) fn burning_arrow_hits_cart(
        &mut self,
        world: &str,
        number: u64,
        velocity: [f64; 3],
        damage: f32,
        owner: Option<EntityId>,
    ) {
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let Some(mut cart) = chunks.carts.take(number) else {
            return;
        };
        chunks.touch(super::chunk_at(cart.position));
        let mut editor = Editor::new(chunks, changed);
        cart.owner = owner.or(cart.owner);
        let speed_square = velocity.iter().map(|v| v * v).sum();
        if !editor.detonate(&cart, speed_square) {
            cart.wobble.hurt(damage, false);
            editor.wreck_tnt_cart(number, &mut cart, owner);
            editor.chunks.carts.put(number, cart);
        }
        self.keep_cart_changes(world);
    }

    /// The carts of `world` that clients know, with where they are.
    pub(crate) fn known_carts(&self, world: &str) -> Vec<(EntityId, [f64; 3])> {
        let carts = self.chunks.get(world).into_iter();
        carts
            .flat_map(|c| c.carts.iter())
            .filter_map(|(number, c)| Some((self.tracking.cart_id(world, number)?, c.position)))
            .collect()
    }

    /// Whether the cart `number` of `world` is a TNT cart.
    pub(crate) fn is_tnt_cart(&self, world: &str, number: u64) -> bool {
        let cart = self.chunks.get(world).and_then(|c| c.carts.get(number));
        cart.is_some_and(|c| c.fuse().is_some())
    }
}
