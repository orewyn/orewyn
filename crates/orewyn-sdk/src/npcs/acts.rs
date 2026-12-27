//! What an NPC holds, shows and does besides standing there.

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
    use alloc::vec::Vec;

    use super::{NpcAnimation, NpcSlot};
    use crate::Rotation;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::{PlayerHandle, WorldHandle};
    use crate::items::{Item, pack};
    use crate::world::host::npcs::write;

    impl Ctx {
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
            rotation: impl Into<Rotation>,
        ) -> Result<(), Error> {
            let Rotation { yaw, pitch } = rotation.into();
            Ok(write::turn(
                world.to_wit(),
                number,
                viewer.to_wit(),
                yaw,
                pitch,
            )?)
        }
    }
}
