//! Many entities of a plugin in one host call.

use alloc::vec::Vec;

use orewyn_shared::world::db;
use orewyn_shared::world::mobs::{EntityMove, EntityPlace};

use super::EntityState;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::entities::{read, write};
use crate::{Rotation, Vec3};

/// The values of an answer of the host.
pub(super) fn answered<T: db::Wire>(bytes: &[u8]) -> Result<T, Error> {
    db::decode(bytes).ok_or_else(|| Error::new("the entities are not readable"))
}

impl Ctx {
    /// Reads many of the plugin's entities in one host call: for each number, what
    /// [`Self::entity`] answers. Needs `host:entities/read`.
    ///
    /// # Errors
    ///
    /// When the handle is stale, the permission is missing or there are more numbers
    /// than the plugin can have entities.
    pub fn entity_states(
        &mut self,
        world: WorldHandle,
        numbers: &[u32],
    ) -> Result<Vec<Option<EntityState>>, Error> {
        let bytes = read::places(world.to_wit(), &db::encode(&numbers.to_vec()))?;
        let places: Vec<Option<EntityPlace>> = answered(&bytes)?;
        let states = places.into_iter().map(|p| {
            p.map(|p| EntityState {
                kind: p.kind,
                position: p.position.into(),
                rotation: p.rotation.into(),
            })
        });
        Ok(states.collect())
    }

    /// Puts many entities of this plugin at positions and rotations in one host call,
    /// each as [`Self::teleport_entity`] does. Needs `host:entities/write`.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn line_up(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ///     ctx.teleport_entities(world, &[(1, [0.5, 64.0, 0.5], [0.0, 0.0])])
    /// }
    /// # let _ = line_up;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale, a value is not finite (nothing moves) or an entity is
    /// not there (those before it move).
    pub fn teleport_entities(
        &mut self,
        world: WorldHandle,
        moves: &[(u32, impl Into<Vec3> + Copy, impl Into<Rotation> + Copy)],
    ) -> Result<(), Error> {
        let moves: Vec<EntityMove> = moves
            .iter()
            .map(|&(number, position, rotation)| EntityMove {
                number,
                position: position.into().into(),
                rotation: rotation.into().into(),
            })
            .collect();
        Ok(write::teleport_many(world.to_wit(), &db::encode(&moves))?)
    }

    /// For each number, what [`Self::entity_component`] answers, in one host call.
    /// Needs `host:entities/read`.
    ///
    /// # Errors
    ///
    /// As [`Self::entity_states`].
    pub fn entity_components(
        &mut self,
        world: WorldHandle,
        numbers: &[u32],
        component: &str,
    ) -> Result<Vec<Option<Vec<u8>>>, Error> {
        let numbers = db::encode(&numbers.to_vec());
        let bytes = read::components(world.to_wit(), &numbers, component)?;
        let data: Vec<Vec<u8>> = answered(&bytes)?;
        Ok(data
            .into_iter()
            .map(|d| (!d.is_empty()).then_some(d))
            .collect())
    }
}
