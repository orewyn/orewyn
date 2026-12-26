//! Entities that a plugin spawns (`host:entities/read` and `write`).
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn follow(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
//!     if let Some(stand) = ctx.entity(world, 1)? {
//!         let [x, y, z] = stand.position;
//!         ctx.teleport_entity(world, 1, [x + 1.0, y, z], stand.rotation)?;
//!     }
//!     Ok(())
//! }
//! # let _ = follow;
//! ```

#[cfg(orewyn_worlds)]
pub use calls::EntityState;
#[cfg(orewyn_worlds)]
pub use choices::{Billboard, ItemContext, TextAlignment};
#[cfg(orewyn_worlds)]
pub use data::EntityData;

#[cfg(orewyn_worlds)]
mod choices;
#[cfg(orewyn_worlds)]
mod data;
#[cfg(orewyn_worlds)]
mod mob;
#[cfg(orewyn_worlds)]
mod transform;

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::borrow::ToOwned;
    use alloc::format;
    use alloc::string::String;
    use alloc::vec::Vec;

    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::{PlayerHandle, WorldHandle};
    use crate::world::host::entities::{read, write};

    /// One of the plugin's entities, as the last tick left it.
    #[derive(Debug, Clone, PartialEq)]
    pub struct EntityState {
        /// Its type, without `minecraft:`.
        pub kind: String,
        /// Where it is.
        pub position: [f64; 3],
        /// `[yaw, pitch]`.
        pub rotation: [f32; 2],
    }

    pub(super) fn pose([x, y, z]: [f64; 3], [yaw, pitch]: [f32; 2]) -> String {
        format!("{x} {y} {z} {yaw} {pitch}")
    }

    fn parse(text: &str) -> Option<EntityState> {
        let mut words = text.split(' ');
        let kind = words.next()?.to_owned();
        let position = [
            words.next()?.parse().ok()?,
            words.next()?.parse().ok()?,
            words.next()?.parse().ok()?,
        ];
        let rotation = [words.next()?.parse().ok()?, words.next()?.parse().ok()?];
        Some(EntityState {
            kind,
            position,
            rotation,
        })
    }

    impl Ctx {
        /// Spawns an entity in a world. Each plugin numbers its own entities in each
        /// world. `kind` is a vanilla entity type other than `player`; `rotation` is
        /// `[yaw, pitch]`. It appears at the end of the tick. Needs `host:entities/write`.
        ///
        /// ```
        /// use orewyn::prelude::*;
        ///
        /// fn stand(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
        ///     ctx.spawn_entity(world, 1, "armor_stand", [0.5, 64.0, 0.5], [0.0, 0.0])
        /// }
        /// # let _ = stand;
        /// ```
        ///
        /// # Errors
        ///
        /// When the handle is stale, the type is unknown or `player`, the position is
        /// not finite, the number is in use or the plugin has as many entities as the config
        /// key `plugin-limits.entities` allows (1024 unless the admin sets another).
        pub fn spawn_entity(
            &mut self,
            world: WorldHandle,
            number: u32,
            kind: &str,
            position: [f64; 3],
            rotation: [f32; 2],
        ) -> Result<(), Error> {
            let at = pose(position, rotation);
            Ok(write::spawn(world.to_wit(), number, kind, &at)?)
        }

        /// Puts an entity of this plugin at a position and rotation.
        ///
        /// # Errors
        ///
        /// When the handle is stale, there is no such entity or a value is not finite.
        pub fn teleport_entity(
            &mut self,
            world: WorldHandle,
            number: u32,
            position: [f64; 3],
            rotation: [f32; 2],
        ) -> Result<(), Error> {
            let at = pose(position, rotation);
            Ok(write::teleport(world.to_wit(), number, &at)?)
        }

        /// Removes an entity of this plugin. Does nothing when there is none.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn remove_entity(&mut self, world: WorldHandle, number: u32) -> Result<(), Error> {
            Ok(write::remove(world.to_wit(), number)?)
        }

        /// Hides the entity with this number from `viewer`, until this plugin shows
        /// it again or stops.
        ///
        /// # Errors
        ///
        /// When a handle is stale or the permission is missing.
        pub fn hide_entity(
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
        pub fn show_entity(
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
        pub fn hide_entity_from_all(
            &mut self,
            world: WorldHandle,
            number: u32,
        ) -> Result<(), Error> {
            Ok(write::hide_from_all(world.to_wit(), number)?)
        }

        /// Takes away all that this plugin hid of it.
        ///
        /// # Errors
        ///
        /// When a handle is stale or the permission is missing.
        pub fn show_entity_to_all(&mut self, world: WorldHandle, number: u32) -> Result<(), Error> {
            Ok(write::show_to_all(world.to_wit(), number)?)
        }

        /// Reads an entity of this plugin, as the last tick left it: one spawned in
        /// this call is not there yet. Needs `host:entities/read`.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn entity(
            &mut self,
            world: WorldHandle,
            number: u32,
        ) -> Result<Option<EntityState>, Error> {
            Ok(parse(&read::entity(world.to_wit(), number)?))
        }

        /// Sets a component that this plugin's manifest defines on one of its
        /// entities. Queries for the component then include the entity.
        ///
        /// # Errors
        ///
        /// When the handle is stale, there is no such entity, the manifest does not
        /// define the component or `data` does not have its size.
        pub fn attach_component(
            &mut self,
            world: WorldHandle,
            number: u32,
            component: &str,
            data: &[u8],
        ) -> Result<(), Error> {
            Ok(write::attach(world.to_wit(), number, component, data)?)
        }

        /// Takes a component off one of this plugin's entities.
        ///
        /// # Errors
        ///
        /// When the handle is stale, there is no such entity or the manifest does
        /// not define the component.
        pub fn detach_component(
            &mut self,
            world: WorldHandle,
            number: u32,
            component: &str,
        ) -> Result<(), Error> {
            Ok(write::detach(world.to_wit(), number, component)?)
        }

        /// The bytes of a component of one of this plugin's entities, as the last
        /// tick left them. `None` when the entity or the component is not there.
        /// Needs `host:entities/read`.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn entity_component(
            &mut self,
            world: WorldHandle,
            number: u32,
            component: &str,
        ) -> Result<Option<Vec<u8>>, Error> {
            let data = read::component(world.to_wit(), number, component)?;
            Ok((!data.is_empty()).then_some(data))
        }
    }
}
