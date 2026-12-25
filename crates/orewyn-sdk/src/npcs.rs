//! Player NPCs (`host:npcs/write`): spawns what [`satchel::npc::Npc`] describes, and
//! dresses and animates it. A hit or a use of one is the event
//! [`PlayerAttack`](crate::events::PlayerAttack) or
//! [`PlayerInteractEntity`](crate::events::PlayerInteractEntity).
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn arm(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
//!     ctx.equip_npc(world, 1, &[(NpcSlot::MainHand, Item::new("iron_sword"))])
//! }
//! # let _ = arm;
//! ```

mod acts;
mod form;
mod pose;
pub use acts::{NpcAnimation, NpcSlot};
pub use form::NpcForm;
pub use pose::NpcPose;

#[cfg(orewyn_worlds)]
impl NpcForm {
    /// The bytes that `host:npcs/write.look` takes.
    fn to_bytes(&self) -> Result<alloc::vec::Vec<u8>, crate::error::Error> {
        let mut values = self.values.clone();
        if let Some(data) = &self.display {
            values.extend(data.compound()?);
        }
        Ok(orewyn_shared::world::tag::binary::write(&values))
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::format;

    use satchel::npc::Npc;

    use super::NpcForm;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::{PlayerHandle, WorldHandle};
    use crate::world::host::npcs::write;

    impl Ctx {
        /// Spawns a player NPC in a world, or changes the one with this number there. Each
        /// plugin numbers its own NPCs in each world. Needs `host:npcs/write`.
        ///
        /// ```
        /// use orewyn::satchel::geom::Vec3;
        /// use orewyn::satchel::npc::Npc;
        /// use orewyn::prelude::*;
        ///
        /// fn guide(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
        ///     ctx.spawn_npc(world, 1, &Npc::new("Guide", Vec3::new(0.5, 64.0, 0.5)))
        /// }
        /// # let _ = guide;
        /// ```
        ///
        /// # Errors
        ///
        /// When the handle is stale, the name does not have 1 to 16 characters, the skin is
        /// not base64 or too long, the position is not finite or the plugin has 256 NPCs.
        pub fn spawn_npc(
            &mut self,
            world: WorldHandle,
            number: u32,
            npc: &Npc,
        ) -> Result<(), Error> {
            let p = npc.position;
            let sneaking = if npc.sneaking { " sneaking" } else { "" };
            let pose = format!(
                "{} {} {} {} {}{sneaking}",
                p.x, p.y, p.z, npc.yaw, npc.pitch
            );
            let skin = npc
                .skin
                .as_ref()
                .map_or_else(Default::default, |s| format!("{} {}", s.value, s.signature));
            Ok(write::spawn(
                world.to_wit(),
                number,
                &npc.name,
                &pose,
                &skin,
                npc.skin_parts,
            )?)
        }

        /// Makes the NPC with this number another kind of entity, or changes how it
        /// looks. It replaces the look of an earlier call, is kept when the NPC is
        /// spawned again, and does nothing when there is no such NPC. An NPC that
        /// is no player ignores the skin and shows its name as a custom name.
        ///
        /// ```
        /// use orewyn::npcs::NpcForm;
        /// use orewyn::satchel::geom::Vec3;
        /// use orewyn::satchel::npc::Npc;
        /// use orewyn::prelude::*;
        ///
        /// fn shopkeeper(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
        ///     ctx.spawn_npc(world, 1, &Npc::new("Shop", Vec3::new(0.5, 64.0, 0.5)))?;
        ///     ctx.npc_look(world, 1, &NpcForm::new("villager").profession("farmer"))
        /// }
        /// # let _ = shopkeeper;
        /// ```
        ///
        /// # Errors
        ///
        /// When the handle is stale, the kind is unknown or it does not have one of
        /// the values.
        pub fn npc_look(
            &mut self,
            world: WorldHandle,
            number: u32,
            form: &NpcForm,
        ) -> Result<(), Error> {
            let data = form.to_bytes()?;
            Ok(write::look(world.to_wit(), number, &form.kind, &data)?)
        }

        /// Removes the NPC with this number from a world. Does nothing when there is none.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn remove_npc(&mut self, world: WorldHandle, number: u32) -> Result<(), Error> {
            Ok(write::remove(world.to_wit(), number)?)
        }

        /// Hides the NPC with this number from `viewer`, until this plugin shows
        /// it again or stops.
        ///
        /// # Errors
        ///
        /// When a handle is stale or the permission is missing.
        pub fn hide_npc(
            &mut self,
            world: WorldHandle,
            number: u32,
            viewer: PlayerHandle,
        ) -> Result<(), Error> {
            Ok(write::hide(world.to_wit(), number, viewer.to_wit())?)
        }

        /// Shows it to `viewer` again, also one hidden from everyone.
        ///
        /// # Errors
        ///
        /// When a handle is stale or the permission is missing.
        pub fn show_npc(
            &mut self,
            world: WorldHandle,
            number: u32,
            viewer: PlayerHandle,
        ) -> Result<(), Error> {
            Ok(write::show(world.to_wit(), number, viewer.to_wit())?)
        }

        /// Hides it from everyone, also those who join later.
        ///
        /// # Errors
        ///
        /// When a handle is stale or the permission is missing.
        pub fn hide_npc_from_all(&mut self, world: WorldHandle, number: u32) -> Result<(), Error> {
            Ok(write::hide_from_all(world.to_wit(), number)?)
        }

        /// Takes away all that this plugin hid of it.
        ///
        /// # Errors
        ///
        /// When a handle is stale or the permission is missing.
        pub fn show_npc_to_all(&mut self, world: WorldHandle, number: u32) -> Result<(), Error> {
            Ok(write::show_to_all(world.to_wit(), number)?)
        }
    }
}
