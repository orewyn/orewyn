//! The loose items and minecarts of a world, whoever made them.

use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use orewyn_shared::world::{CartRow, LooseItemRow, db};

use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::items::{Item, unpack};
use crate::world::host::entities::{read, write};
use crate::{BlockPos, Vec3};

/// One loose item, as the last tick left it. It names the item in the calls that take from it.
#[derive(Debug, Clone, PartialEq)]
pub struct LooseItem {
    id: Uuid,
    /// Where it lies.
    pub position: Vec3,
    /// Its stack.
    pub item: Item,
}

/// One minecart, as the last tick left it. It names the cart in the calls that move it.
#[derive(Debug, Clone, PartialEq)]
pub struct Minecart {
    id: Uuid,
    /// Its type, without `minecraft:`, such as `chest_minecart`.
    pub kind: String,
    /// Its feet.
    pub position: Vec3,
    /// In blocks per tick.
    pub velocity: Vec3,
}

impl Minecart {
    /// Its UUID, which names it where a call takes one, such as
    /// [`DataTarget::Entity`](crate::nbt_data::DataTarget::Entity).
    #[must_use]
    pub const fn id(&self) -> Uuid {
        self.id
    }
}

pub(super) fn rows<T: db::Wire>(bytes: &[u8]) -> Result<Vec<T>, Error> {
    db::decode(bytes).ok_or_else(|| Error::new("the instance sent a list that does not read"))
}

fn loose_item(row: &LooseItemRow) -> Result<LooseItem, Error> {
    let (_, item) = unpack(&row.item)?
        .pop()
        .ok_or_else(|| Error::new("a loose item has no stack"))?;
    Ok(LooseItem {
        id: Uuid(row.uuid),
        position: row.position,
        item,
    })
}

impl Ctx {
    /// The loose items within `radius` blocks of `center`, nearest first, as the last tick
    /// left them. Needs `host:entities/read`.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn tidy(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ///     for loose in ctx.loose_items(world, [0.5, 64.0, 0.5], 2.0)? {
    ///         ctx.move_item_into(world, &loose, [0, 63, 0])?;
    ///     }
    ///     Ok(())
    /// }
    /// # let _ = tidy;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale, a value is not finite or the permission is missing.
    pub fn loose_items(
        &self,
        world: WorldHandle,
        center: impl Into<Vec3>,
        radius: f64,
    ) -> Result<Vec<LooseItem>, Error> {
        let Vec3 { x, y, z } = center.into();
        let bytes = read::items(world.to_wit(), x, y, z, radius)?;
        rows(&bytes)?.iter().map(loose_item).collect()
    }

    /// The minecarts within `radius` blocks of `center`, nearest first, as the last tick left
    /// them. Needs `host:entities/read`.
    ///
    /// # Errors
    ///
    /// When the handle is stale, a value is not finite or the permission is missing.
    pub fn minecarts(
        &self,
        world: WorldHandle,
        center: impl Into<Vec3>,
        radius: f64,
    ) -> Result<Vec<Minecart>, Error> {
        let Vec3 { x, y, z } = center.into();
        let bytes = read::carts(world.to_wit(), x, y, z, radius)?;
        let rows: Vec<CartRow> = rows(&bytes)?;
        let cart = |row: CartRow| Minecart {
            id: Uuid(row.uuid),
            kind: row.kind,
            position: row.position,
            velocity: row.velocity,
        };
        Ok(rows.into_iter().map(cart).collect())
    }

    /// Tells those who see a spawner minecart that its delay started again, as vanilla does.
    /// The mob in its cage then spins from the start. It applies at the end of the tick, and
    /// does nothing for another cart. Needs `host:entities/write`.
    ///
    /// # Errors
    ///
    /// As [`Ctx::take_item`].
    pub fn restart_spawner(&mut self, world: WorldHandle, cart: &Minecart) -> Result<(), Error> {
        let id = cart.id.to_string();
        Ok(write::restart_spawner(world.to_wit(), &id)?)
    }

    /// Takes up to `count` items from a loose item at the end of the tick. Whether someone
    /// else took them first is not reported, so use [`Ctx::move_item_into`] to keep them.
    /// Needs `host:entities/write`.
    ///
    /// # Errors
    ///
    /// When the handle is stale, the permission is missing or the plugin asked for too much
    /// in this tick.
    pub fn take_item(
        &mut self,
        world: WorldHandle,
        loose: &LooseItem,
        count: u8,
    ) -> Result<(), Error> {
        Ok(write::take_item(
            world.to_wit(),
            &loose.id.to_string(),
            count,
        )?)
    }

    /// Moves what fits of a loose item into the container at `block` at the end of the tick,
    /// as a hopper does. What does not fit stays lying. Needs `host:entities/write`.
    ///
    /// # Errors
    ///
    /// As [`Ctx::take_item`].
    pub fn move_item_into(
        &mut self,
        world: WorldHandle,
        loose: &LooseItem,
        block: impl Into<BlockPos>,
    ) -> Result<(), Error> {
        let BlockPos { x, y, z } = block.into();
        let id = loose.id.to_string();
        Ok(write::move_item_into(world.to_wit(), &id, x, y, z)?)
    }

    /// Gives a minecart a velocity in blocks per tick at the end of the tick, each from -3.9
    /// to 3.9. On a rail it goes on along the rail. Needs `host:entities/write`.
    ///
    /// # Errors
    ///
    /// As [`Ctx::take_item`], and when a value is out of range.
    pub fn push_cart(
        &mut self,
        world: WorldHandle,
        cart: &Minecart,
        velocity: impl Into<Vec3>,
    ) -> Result<(), Error> {
        let Vec3 { x, y, z } = velocity.into();
        Ok(write::push_cart(
            world.to_wit(),
            &cart.id.to_string(),
            x,
            y,
            z,
        )?)
    }
}
