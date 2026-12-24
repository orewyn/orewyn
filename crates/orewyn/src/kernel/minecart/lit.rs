//! What happens to TNT carts outside their own tick: a burning arrow, a player's hit and what
//! the clients are told.

use crate::kernel::blocks::write::Editor;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The entity event that starts the fuse on the clients.
const LIT: i8 = 70;

impl State {
    /// Takes over the lit carts and explosions of a cart that was hit between block ticks,
    /// which the end of this tick would drop otherwise.
    pub(super) fn keep_cart_changes(&mut self, world: &str) {
        self.show_lit_carts();
        if let Some(changed) = self.blocks.changed.get_mut(world) {
            let blasts = std::mem::take(&mut changed.blasts);
            let queued = blasts.into_iter().map(|b| (world.to_owned(), b));
            self.blocks.blasts.extend(queued);
        }
    }

    /// Starts the fuse of the lit carts on the clients that see them.
    pub(crate) fn show_lit_carts(&mut self) {
        for (world, changed) in &mut self.blocks.changed {
            for number in std::mem::take(&mut changed.primed) {
                if let Some(id) = self.tracking.cart_id(world, number) {
                    self.tracking.status(world.clone(), id, LIT);
                }
            }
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
            cart.hurt(damage);
            editor.wreck_tnt_cart(number, &mut cart, owner);
            editor.chunks.carts.put(number, cart);
        }
        self.keep_cart_changes(world);
    }

    /// The TNT carts of `world` that clients know, with where they are.
    pub(crate) fn tnt_carts(&self, world: &str) -> Vec<(EntityId, u64, [f64; 3])> {
        let carts = self.chunks.get(world).into_iter();
        carts
            .flat_map(|c| c.carts.iter())
            .filter(|(_, c)| c.fuse().is_some())
            .filter_map(|(number, c)| {
                Some((self.tracking.cart_id(world, number)?, number, c.position))
            })
            .collect()
    }
}
