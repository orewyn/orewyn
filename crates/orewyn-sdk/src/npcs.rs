//! Player NPCs (`host:npcs/write`): spawns what [`orewyn_satchel::npc::Npc`] describes.

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::format;

    use orewyn_satchel::npc::Npc;

    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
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
    }
}
