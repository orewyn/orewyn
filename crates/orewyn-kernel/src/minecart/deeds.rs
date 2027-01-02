//! What plugins do to minecarts.

use orewyn_shared::world::{CartKind, SavedCart};
use uuid::Uuid;

use crate::kernel::entities::Gravity;
use crate::kernel::minecart::{Cart, chunk_at};
use crate::kernel::nbt_data::NbtCall;
use crate::kernel::tick::State;
use crate::kernel::vehicle::{Fleet, ShownName, Vehicle};
use crate::model::Applied;

/// The keys of a cart that a change cannot touch: what and where it is, and its riders.
const FIXED: [&str; 6] = ["UUID", "Passengers", "id", "Pos", "Motion", "Rotation"];

/// The entity event that vanilla sends when a spawner draws its next delay.
const SPAWNER_RESTARTED: i8 = 1;

impl State {
    pub(crate) fn plugin_cart(
        &mut self,
        world: &str,
        at: [f64; 3],
        kind: CartKind,
        data: Option<&[u8]>,
    ) {
        let new = SavedCart {
            kind,
            position: at.into(),
            ..SavedCart::default()
        };
        let format = self.player_settings.items.format.as_ref();
        let said = data.zip(format);
        let new = said
            .and_then(|(data, format)| format.cart_with(&new, data))
            .unwrap_or(new);
        if let Some(chunks) = self.chunks.get_mut(world) {
            let uuid = Fleet::<Cart>::uuid(world, chunks.carts.add_saved(&new));
            chunks.touch(chunk_at(at));
            self.plugin_made(uuid);
        }
    }

    /// `host:nbt` on a cart: reads or changes its saved compound. `None` without a cart of
    /// this UUID. Which cart it is, and where, stay.
    pub(crate) fn cart_data_call(
        &mut self,
        uuid: Uuid,
        call: &NbtCall,
    ) -> Option<Result<Option<Vec<u8>>, String>> {
        let (world, number) = self.cart_with_uuid(uuid)?;
        Some(self.change_cart(&world, number, call))
    }

    fn cart_with_uuid(&self, uuid: Uuid) -> Option<(String, u64)> {
        self.chunks.iter().find_map(|(world, chunks)| {
            let mut all = chunks.carts.iter();
            let found = all.find(|&(n, _)| Fleet::<Cart>::uuid(world, n) == uuid);
            found.map(|(n, _)| (world.clone(), n))
        })
    }

    fn change_cart(
        &mut self,
        world: &str,
        number: u64,
        call: &NbtCall,
    ) -> Result<Option<Vec<u8>>, String> {
        let format = self.player_settings.items.format.clone();
        let format = format.ok_or("this instance has no vanilla data")?;
        let chunks = self.chunks.get_mut(world);
        let chunks = chunks.ok_or("the world of the cart is gone")?;
        let cart = chunks.carts.get_mut(number).ok_or("the cart is gone")?;
        let saved = cart.saved();
        let data = format
            .cart_data(&saved)
            .ok_or("the cart cannot be written")?;
        let new = match call.apply(&data, &FIXED)? {
            Applied::Answer(answer) => return Ok(Some(answer)),
            Applied::Unchanged => return Ok(None),
            Applied::Changed(new, _) => new,
        };
        let new = format
            .cart_of_data(&new)
            .ok_or("a cart cannot be read from it")?;
        cart.describe(new.kind, new.nbt);
        let at = chunk_at(cart.position);
        chunks.touch(at);
        Ok(None)
    }

    /// Tells those who see the spawner cart that its delay started again.
    pub(crate) fn restart_spawner(&mut self, world: &str, uuid: Uuid) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let named = |&(number, c): &(u64, &Cart)| {
            c.kind == CartKind::Spawner && Fleet::<Cart>::uuid(world, number) == uuid
        };
        let found = chunks.carts.iter().find(named).map(|(number, _)| number);
        if let Some(id) = found.and_then(|n| self.tracking.cart_id(world, n)) {
            self.tracking
                .status(world.to_owned(), id, SPAWNER_RESTARTED);
        }
    }

    pub(crate) fn push_cart(&mut self, world: &str, uuid: Uuid, velocity: [f64; 3]) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let named = |&(number, _): &(u64, &Cart)| Fleet::<Cart>::uuid(world, number) == uuid;
        let found = chunks.carts.iter().find(named).map(|(number, _)| number);
        if let Some(cart) = found.and_then(|number| chunks.carts.get_mut(number)) {
            cart.velocity = velocity;
        }
    }
}

impl Cart {
    /// Takes what a plugin wrote into its saved data.
    fn describe(&mut self, kind: CartKind, nbt: Vec<u8>) {
        self.kind = kind;
        self.gravity = Gravity::stored(&nbt);
        self.nbt = nbt;
        self.name = ShownName::default();
        self.redescribed = true;
    }
}
