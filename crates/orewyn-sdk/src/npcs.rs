//! Player NPCs (`host:npcs/write`): spawns what [`satchel::npc::Npc`] describes, and
//! dresses and animates it. A click on one is the event
//! [`PlayerNpcClick`](crate::events::PlayerNpcClick).

/// A place where an NPC holds or wears an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NpcSlot {
    /// The hand it holds things in.
    MainHand,
    /// The other hand.
    OffHand,
    /// Boots.
    Feet,
    /// Leggings.
    Legs,
    /// A chestplate or an elytra.
    Chest,
    /// A helmet or any block or item worn on the head.
    Head,
}

/// What an NPC does once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NpcAnimation {
    /// Swings its main arm.
    Swing,
    /// Swings its other arm.
    SwingOffHand,
    /// Flashes red.
    Hurt,
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::format;
    use alloc::vec::Vec;

    use satchel::npc::Npc;

    use super::{NpcAnimation, NpcSlot};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::{PlayerHandle, WorldHandle};
    use crate::items::{Item, pack};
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

        /// Dresses the NPC: it holds and wears these and nothing else. Does nothing
        /// when there is no NPC with the number, as the calls below.
        ///
        /// ```
        /// use orewyn::prelude::*;
        ///
        /// fn arm(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
        ///     let worn = [
        ///         (NpcSlot::MainHand, Item::new("iron_sword")),
        ///         (NpcSlot::Head, Item::new("iron_helmet")),
        ///     ];
        ///     ctx.equip_npc(world, 1, &worn)
        /// }
        /// # let _ = arm;
        /// ```
        ///
        /// # Errors
        ///
        /// When the handle is stale, a slot is given twice or an item does not exist.
        pub fn equip_npc(
            &mut self,
            world: WorldHandle,
            number: u32,
            items: &[(NpcSlot, Item)],
        ) -> Result<(), Error> {
            let mut packed = Vec::new();
            for (slot, item) in items {
                pack(&mut packed, *slot as u8, Some(item))?;
            }
            Ok(write::equip(world.to_wit(), number, &packed)?)
        }

        /// Shows or hides the name above the NPC's head. A client hides names by
        /// name: whoever has the same name loses its tag too.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn show_npc_name(
            &mut self,
            world: WorldHandle,
            number: u32,
            shown: bool,
        ) -> Result<(), Error> {
            Ok(write::name_shown(world.to_wit(), number, shown)?)
        }

        /// Lets each viewer see the NPC in the viewer's own skin.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn npc_viewer_skin(
            &mut self,
            world: WorldHandle,
            number: u32,
            on: bool,
        ) -> Result<(), Error> {
            Ok(write::viewer_skin(world.to_wit(), number, on)?)
        }

        /// Plays an animation of the NPC for those who see it.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn animate_npc(
            &mut self,
            world: WorldHandle,
            number: u32,
            animation: NpcAnimation,
        ) -> Result<(), Error> {
            let name = match animation {
                NpcAnimation::Swing => "swing",
                NpcAnimation::SwingOffHand => "swing-off-hand",
                NpcAnimation::Hurt => "hurt",
            };
            Ok(write::animate(world.to_wit(), number, name)?)
        }

        /// Turns the NPC to `yaw` and `pitch` for `viewer` alone, until it moves or
        /// the viewer gets it again.
        ///
        /// # Errors
        ///
        /// When a handle is stale or an angle is not finite.
        pub fn turn_npc(
            &mut self,
            world: WorldHandle,
            number: u32,
            viewer: PlayerHandle,
            (yaw, pitch): (f32, f32),
        ) -> Result<(), Error> {
            let angles = format!("{yaw} {pitch}");
            Ok(write::turn(
                world.to_wit(),
                number,
                viewer.to_wit(),
                &angles,
            )?)
        }
    }
}
