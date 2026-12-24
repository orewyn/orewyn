//! Where each tracker input comes from, and what its spawn says it is.

use std::sync::Arc;

use crate::model::{EntityLook, Metadata, Npc, Stance};
use orewyn_shared::world::ChunkPos;
use uuid::Uuid;

use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Where an input comes from, for what a spawn says about it.
pub(super) enum Source {
    Player(Uuid, Stance),
    Npc(Uuid, Npc),
    Fall(Uuid, u32),
    Cart(Uuid, &'static str, Vec<Metadata>),
    Entity,
    /// A placed entity of the chunk at this position, by UUID.
    Placed(String, ChunkPos, [u8; 16]),
}

impl Source {
    pub(super) fn stance(&self) -> Option<Stance> {
        match self {
            Self::Player(_, stance) => Some(*stance),
            Self::Npc(_, npc) => Some(Stance {
                sneaking: npc.sneaking,
                ..Stance::default()
            }),
            Self::Fall(..) | Self::Cart(..) | Self::Entity | Self::Placed(..) => None,
        }
    }
}

impl State {
    /// The look of an input, for its spawn.
    pub(super) fn look(&self, id: EntityId, source: &Source) -> Option<(Uuid, EntityLook)> {
        let stance = source.stance().unwrap_or_default();
        Some(match source {
            Source::Player(uuid, _) => (*uuid, EntityLook::Player(stance)),
            Source::Npc(uuid, npc) => (*uuid, EntityLook::Npc(Arc::clone(&npc.look), stance)),
            Source::Fall(uuid, state) => {
                let kind = EntityKind::by_name("falling_block")?.0;
                let data = i32::try_from(*state).ok()?;
                let metadata = Vec::new();
                (
                    *uuid,
                    EntityLook::Object {
                        kind,
                        data,
                        metadata,
                    },
                )
            }
            Source::Cart(uuid, kind, metadata) => {
                let look = EntityLook::Object {
                    kind: EntityKind::by_name(kind.strip_prefix("minecraft:")?)?.0,
                    data: 0,
                    metadata: metadata.clone(),
                };
                (*uuid, look)
            }
            Source::Placed(world, chunk, uuid) => self.placed_look(world, *chunk, *uuid)?,
            Source::Entity => {
                let e = self.entities.all.get(&id)?;
                let look = EntityLook::Object {
                    kind: e.kind.0,
                    data: e.data,
                    metadata: e.metadata.clone(),
                };
                (e.uuid, look)
            }
        })
    }
}
