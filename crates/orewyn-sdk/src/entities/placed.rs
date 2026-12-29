//! The armour stands, item frames, paintings, end crystals, cushions, minecarts and boats of a
//! world, whoever placed them.

use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use orewyn_shared::world::PlacedEntity;

use super::many::answered;
use crate::Uuid;
use crate::ctx::Ctx;
use crate::display::DyeColor;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::items::{EquipmentSlot, Item, pack, unpack};
use crate::world::host::entities::{read, write};
use crate::{Rotation, Vec3};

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
    /// The colour of a cushion.
    pub color: Option<DyeColor>,
    items: Vec<(u8, Item)>,
}

impl Placed {
    /// What a stand holds or wears in a slot.
    #[must_use]
    pub fn worn(&self, slot: EquipmentSlot) -> Option<&Item> {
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
            color: row.color.and_then(DyeColor::from_number),
            items: unpack(&row.items)?,
        })
    }
}

/// What the slots hold, as a host call takes it.
pub(super) fn pack_slots(slots: &[(EquipmentSlot, Option<Item>)]) -> Result<Vec<u8>, Error> {
    let mut items = Vec::new();
    for (slot, item) in slots {
        pack(&mut items, *slot as u8, item.as_ref())?;
    }
    Ok(items)
}

impl Ctx {
    /// The placed entities within `radius` blocks of `center`, nearest first. These are armour
    /// stands, item frames, paintings, end crystals, cushions, minecarts and boats in loaded
    /// chunks, as the last tick left them. Needs `host:entities/read`.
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
        &self,
        world: WorldHandle,
        center: impl Into<Vec3>,
        radius: f64,
    ) -> Result<Vec<Placed>, Error> {
        let Vec3 { x, y, z } = center.into();
        let bytes = read::placed(world.to_wit(), x, y, z, radius)?;
        let rows: Vec<PlacedEntity> = answered(&bytes)?;
        rows.into_iter().map(Placed::read).collect()
    }

    /// Takes away an armour stand, item frame, painting, end crystal or cushion at the end of
    /// the tick, without drops, and its riders get off. Nothing happens when it is gone or
    /// `uuid` names something else, such as a cart. Needs `host:entities/write`.
    ///
    /// Place one with [`Ctx::restore_entities`].
    ///
    /// ```
    /// use orewyn::prelude::*;
    /// use orewyn::schematic::Entity;
    /// use orewyn::Uuid;
    ///
    /// fn cushion(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ///     // Network NBT: a compound with no name that holds the string `color`.
    ///     let red = b"\x0a\x08\x00\x05color\x00\x03red\x00".to_vec();
    ///     let entity = Entity {
    ///         pos: [0.5, 0.0, 0.5].into(),
    ///         id: "minecraft:cushion".into(),
    ///         data: red,
    ///     };
    ///     ctx.restore_entities(world, [0, 64, 0], &[entity])
    /// }
    ///
    /// fn take_up(ctx: &mut Ctx, world: WorldHandle, cushion: Uuid) -> Result<(), Error> {
    ///     ctx.remove_placed(world, cushion)
    /// }
    /// # let _ = (cushion, take_up);
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale or the permission is missing.
    pub fn remove_placed(&mut self, world: WorldHandle, uuid: Uuid) -> Result<(), Error> {
        Ok(write::remove_placed(world.to_wit(), &uuid.to_string())?)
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
    /// use orewyn::prelude::*;
    ///
    /// fn crown(ctx: &mut Ctx, world: WorldHandle, stand: Uuid) -> Result<(), Error> {
    ///     let helmet = Item::new("golden_helmet");
    ///     ctx.dress_stand(world, stand, &[(EquipmentSlot::Head, Some(helmet))])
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
        slots: &[(EquipmentSlot, Option<Item>)],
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
