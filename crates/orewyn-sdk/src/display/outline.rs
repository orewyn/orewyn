//! Glowing outlines for chosen viewers, of players (`host:display/write`), NPCs
//! (`host:npcs/write`) and entities (`host:entities/write`).

#[cfg(orewyn_worlds)]
mod calls {
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::{PlayerHandle, WorldHandle};
    use crate::world::host::display::write as display;
    use crate::world::host::entities::write as entities;
    use crate::world::host::npcs::write as npcs;

    impl Ctx {
        /// Gives `player` a glowing outline for `viewer`, in one of the 16 chat colours, such
        /// as `red`, until this plugin ends it or stops. The client takes the colour from
        /// the same place as the colour of the name, which changes with it; the team, the
        /// prefix and the glowing effect stay. Needs `host:display/write`.
        ///
        /// ```
        /// use orewyn::prelude::*;
        ///
        /// fn mark(ctx: &mut Ctx, seeker: PlayerHandle, hider: PlayerHandle) -> Result<(), Error> {
        ///     ctx.outline_player(seeker, hider, "red")
        /// }
        /// # let _ = mark;
        /// ```
        ///
        /// # Errors
        ///
        /// When a handle is stale, there is no such colour, the permission is missing, or
        /// the viewer is the one outlined.
        pub fn outline_player(
            &mut self,
            viewer: PlayerHandle,
            player: PlayerHandle,
            color: &str,
        ) -> Result<(), Error> {
            Ok(display::outline_player(
                viewer.to_wit(),
                player.to_wit(),
                color,
            )?)
        }

        /// Ends the outline of `player` for `viewer`, also one given to everyone.
        ///
        /// # Errors
        ///
        /// When a handle is stale, there is no such colour, the permission is missing, or
        /// the viewer is the one outlined.
        pub fn clear_player_outline(
            &mut self,
            viewer: PlayerHandle,
            player: PlayerHandle,
        ) -> Result<(), Error> {
            Ok(display::clear_player_outline(
                viewer.to_wit(),
                player.to_wit(),
            )?)
        }

        /// Outlines `player` for everyone, also those who join later.
        ///
        /// # Errors
        ///
        /// When a handle is stale, there is no such colour, the permission is missing, or
        /// the viewer is the one outlined.
        pub fn outline_player_for_all(
            &mut self,
            player: PlayerHandle,
            color: &str,
        ) -> Result<(), Error> {
            Ok(display::outline_player_for_all(player.to_wit(), color)?)
        }

        /// Ends all outlines that this plugin gave `player`.
        ///
        /// # Errors
        ///
        /// When a handle is stale, there is no such colour, the permission is missing, or
        /// the viewer is the one outlined.
        pub fn clear_player_outline_for_all(&mut self, player: PlayerHandle) -> Result<(), Error> {
            Ok(display::clear_player_outline_for_all(player.to_wit())?)
        }

        /// Outlines the NPC with this number for `viewer`, as
        /// [`Self::outline_player`] does a player. Needs `host:npcs/write`.
        ///
        /// # Errors
        ///
        /// When a handle is stale, there is no such colour, the permission is missing, or
        /// the viewer is the one outlined.
        pub fn outline_npc(
            &mut self,
            world: WorldHandle,
            number: u32,
            viewer: PlayerHandle,
            color: &str,
        ) -> Result<(), Error> {
            Ok(npcs::outline(
                world.to_wit(),
                number,
                viewer.to_wit(),
                color,
            )?)
        }

        /// Ends the outline of the NPC for `viewer`.
        ///
        /// # Errors
        ///
        /// When a handle is stale, there is no such colour, the permission is missing, or
        /// the viewer is the one outlined.
        pub fn clear_npc_outline(
            &mut self,
            world: WorldHandle,
            number: u32,
            viewer: PlayerHandle,
        ) -> Result<(), Error> {
            Ok(npcs::clear_outline(
                world.to_wit(),
                number,
                viewer.to_wit(),
            )?)
        }

        /// Outlines the NPC for everyone.
        ///
        /// # Errors
        ///
        /// When a handle is stale, there is no such colour, the permission is missing, or
        /// the viewer is the one outlined.
        pub fn outline_npc_for_all(
            &mut self,
            world: WorldHandle,
            number: u32,
            color: &str,
        ) -> Result<(), Error> {
            Ok(npcs::outline_for_all(world.to_wit(), number, color)?)
        }

        /// Ends all outlines that this plugin gave the NPC.
        ///
        /// # Errors
        ///
        /// When a handle is stale, there is no such colour, the permission is missing, or
        /// the viewer is the one outlined.
        pub fn clear_npc_outline_for_all(
            &mut self,
            world: WorldHandle,
            number: u32,
        ) -> Result<(), Error> {
            Ok(npcs::clear_outline_for_all(world.to_wit(), number)?)
        }

        /// Outlines the entity with this number for `viewer`, as
        /// [`Self::outline_player`] does a player. Needs `host:entities/write`.
        ///
        /// # Errors
        ///
        /// When a handle is stale, there is no such colour, the permission is missing, or
        /// the viewer is the one outlined.
        pub fn outline_entity(
            &mut self,
            world: WorldHandle,
            number: u32,
            viewer: PlayerHandle,
            color: &str,
        ) -> Result<(), Error> {
            Ok(entities::outline(
                world.to_wit(),
                number,
                viewer.to_wit(),
                color,
            )?)
        }

        /// Ends the outline of the entity for `viewer`.
        ///
        /// # Errors
        ///
        /// When a handle is stale, there is no such colour, the permission is missing, or
        /// the viewer is the one outlined.
        pub fn clear_entity_outline(
            &mut self,
            world: WorldHandle,
            number: u32,
            viewer: PlayerHandle,
        ) -> Result<(), Error> {
            Ok(entities::clear_outline(
                world.to_wit(),
                number,
                viewer.to_wit(),
            )?)
        }

        /// Outlines the entity for everyone.
        ///
        /// # Errors
        ///
        /// When a handle is stale, there is no such colour, the permission is missing, or
        /// the viewer is the one outlined.
        pub fn outline_entity_for_all(
            &mut self,
            world: WorldHandle,
            number: u32,
            color: &str,
        ) -> Result<(), Error> {
            Ok(entities::outline_for_all(world.to_wit(), number, color)?)
        }

        /// Ends all outlines that this plugin gave the entity.
        ///
        /// # Errors
        ///
        /// When a handle is stale, there is no such colour, the permission is missing, or
        /// the viewer is the one outlined.
        pub fn clear_entity_outline_for_all(
            &mut self,
            world: WorldHandle,
            number: u32,
        ) -> Result<(), Error> {
            Ok(entities::clear_outline_for_all(world.to_wit(), number)?)
        }
    }
}
