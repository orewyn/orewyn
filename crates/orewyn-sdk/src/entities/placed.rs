//! The armour stands, item frames, paintings, end crystals, minecarts and boats of a world, whoever
//! placed them.

use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use orewyn_shared::world::PlacedEntity;

use super::many::answered;
use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::items::{Item, pack, unpack};
use crate::world::host::entities::{read, write};
use crate::{Rotation, Vec3};

/// Where an armour stand holds or wears an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StandSlot {
    /// The main hand.
    MainHand,
    /// The off hand.
    OffHand,
    /// The feet.
    Feet,
    /// The legs.
    Legs,
    /// The chest.
    Chest,
    /// The head.
    Head,
}

/// One placed entity, as the last tick left it.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// Its UUID, which names it.
    pub uuid: Uuid,
    /// Its type, without `minecraft:`, such as `armor_stand` or `chest_minecart`.
    pub kind: String,
    /// Where it is saved: the feet of a stand, a cart or a boat, the middle of what hangs.
    pub position: Vec3,
    /// Where it looks.
    pub rotation: Rotation,
    /// The eighths that the item of a frame is turned by.
    pub turn: u8,
    items: Vec<(u8, Item)>,
}

impl Placed {
    /// What a stand holds or wears in a slot.
    #[must_use]
    pub fn worn(&self, slot: StandSlot) -> Option<&Item> {
        let stands = self.kind == "armor_stand";
        stands.then(|| self.item(slot as u8)).flatten()
    }

    /// The item in a frame.
    #[must_use]
    pub fn framed(&self) -> Option<&Item> {
        let frames = matches!(self.kind.as_str(), "item_frame" | "glow_item_frame");
        frames.then(|| self.item(0)).flatten()
    }

    fn item(&self, slot: u8) -> Option<&Item> {
        self.items.iter().find(|(at, _)| *at == slot).map(|i| &i.1)
    }

    fn read(row: PlacedEntity) -> Result<Self, Error> {
        Ok(Self {
            uuid: Uuid(row.uuid),
            kind: row.kind,
            position: row.position.into(),
            rotation: row.rotation.into(),
            turn: row.turn,
            items: unpack(&row.items)?,
        })
    }
}

/// What the slots hold, as a host call takes it.
pub(super) fn pack_slots(slots: &[(StandSlot, Option<Item>)]) -> Result<Vec<u8>, Error> {
    let mut items = Vec::new();
    for (slot, item) in slots {
        pack(&mut items, *slot as u8, item.as_ref())?;
    }
    Ok(items)
}

impl Ctx {
    /// The placed entities within `radius` blocks of `center`, nearest first. These are armour
    /// stands, item frames, paintings, end crystals, minecarts and boats in loaded chunks, as
    /// the last tick left them. Needs `host:entities/read`.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn stands(ctx: &mut Ctx, world: WorldHandle) -> Result<usize, Error> {
    ///     let near = ctx.placed_entities(world, [0.5, 64.0, 0.5], 16.0)?;
    ///     Ok(near.iter().filter(|p| p.kind == "armor_stand").count())
    /// }
    /// # let _ = stands;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale, a value is not finite or the permission is missing.
    pub fn placed_entities(
        &mut self,
        world: WorldHandle,
        center: impl Into<Vec3>,
        radius: f64,
    ) -> Result<Vec<Placed>, Error> {
        let Vec3 { x, y, z } = center.into();
        let bytes = read::placed(world.to_wit(), x, y, z, radius)?;
        let rows: Vec<PlacedEntity> = answered(&bytes)?;
        rows.into_iter().map(Placed::read).collect()
    }

    /// Turns an armour stand to `rotation` at the end of the tick. Nothing happens when
    /// it is gone or `uuid` names something else. Needs `host:entities/write`.
    ///
    /// # Errors
    ///
    /// When the handle is stale, an angle is not finite or the permission is missing.
    pub fn turn_stand(
        &mut self,
        world: WorldHandle,
        uuid: Uuid,
        rotation: impl Into<Rotation>,
    ) -> Result<(), Error> {
        let Rotation { yaw, pitch } = rotation.into();
        Ok(write::turn_stand(
            world.to_wit(),
            &uuid.to_string(),
            yaw,
            pitch,
        )?)
    }

    /// Sets what an armour stand holds and wears at the end of the tick, also in slots that
    /// players are shut out of. `None` empties a slot, and slots that are not named keep what
    /// they have. Needs `host:entities/write`.
    ///
    /// ```
    /// use orewyn::Uuid;
    /// use orewyn::entities::StandSlot;
    /// use orewyn::prelude::*;
    ///
    /// fn crown(ctx: &mut Ctx, world: WorldHandle, stand: Uuid) -> Result<(), Error> {
    ///     let helmet = Item::new("golden_helmet");
    ///     ctx.dress_stand(world, stand, &[(StandSlot::Head, Some(helmet))])
    /// }
    /// # let _ = crown;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale, an item does not read or the permission is missing.
    pub fn dress_stand(
        &mut self,
        world: WorldHandle,
        uuid: Uuid,
        slots: &[(StandSlot, Option<Item>)],
    ) -> Result<(), Error> {
        let items = pack_slots(slots)?;
        Ok(write::dress_stand(
            world.to_wit(),
            &uuid.to_string(),
            &items,
        )?)
    }

    /// Puts an item into an item frame, or empties it, turned by `turn` eighths (0 to 7), at
    /// the end of the tick. The item that it held is not dropped. Needs `host:entities/write`.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the item does not read or is a stack of more than one.
    /// Also when `turn` is above 7 or the permission is missing.
    pub fn set_frame(
        &mut self,
        world: WorldHandle,
        uuid: Uuid,
        item: Option<&Item>,
        turn: u8,
    ) -> Result<(), Error> {
        let mut bytes = Vec::new();
        pack(&mut bytes, 0, item)?;
        Ok(write::set_frame(
            world.to_wit(),
            &uuid.to_string(),
            &bytes,
            turn,
        )?)
    }
}
