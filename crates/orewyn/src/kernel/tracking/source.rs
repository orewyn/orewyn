//! Where each tracker input comes from, and what its spawn says it is.

use std::sync::Arc;

use crate::model::{EntityLook, Metadata, MetadataValue, Npc, Stance};
use orewyn_shared::world::ChunkPos;
use uuid::Uuid;

use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The index of a primed TNT's fuse in its synchronised data.
const FUSE_INDEX: u8 = 8;

/// Where an input comes from, for what a spawn says about it.
pub(super) enum Source {
    Player(Uuid, Stance),
    Npc(Uuid, Npc),
    Fall(Uuid, u32),
    /// A boat or a minecart.
    Vehicle(Uuid, &'static str, Vec<Metadata>),
    Tnt(Uuid, u16),
    Entity,
    /// A placed entity of the chunk at this position, by UUID.
    Placed(String, ChunkPos, [u8; 16]),
}

impl Source {
    /// The entity type and the source of a falling block, or of primed TNT when it has a fuse.
    pub(super) fn in_the_air(uuid: Uuid, state: u32, fuse: Option<u16>) -> (&'static str, Self) {
        match fuse {
            Some(fuse) => ("tnt", Self::Tnt(uuid, fuse)),
            None => ("falling_block", Self::Fall(uuid, state)),
        }
    }

    pub(super) fn stance(&self) -> Option<Stance> {
        match self {
            Self::Player(_, stance) => Some(*stance),
            Self::Npc(_, npc) => Some(Stance {
                sneaking: npc.sneaking,
                ..Stance::default()
            }),
            Self::Fall(..)
            | Self::Tnt(..)
            | Self::Vehicle(..)
            | Self::Entity
            | Self::Placed(..) => None,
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
            Source::Vehicle(uuid, kind, metadata) => {
                let look = EntityLook::Object {
                    kind: EntityKind::by_name(kind.strip_prefix("minecraft:")?)?.0,
                    data: 0,
                    metadata: metadata.clone(),
                };
                (*uuid, look)
            }
            Source::Placed(world, chunk, uuid) => self.placed_look(world, *chunk, *uuid)?,
            Source::Tnt(uuid, fuse) => {
                let kind = EntityKind::by_name("tnt")?.0;
                let fuse = MetadataValue::Int(i32::from(*fuse));
                (
                    *uuid,
                    EntityLook::Object {
                        kind,
                        data: 0,
                        metadata: vec![(FUSE_INDEX, fuse)],
                    },
                )
            }
            Source::Entity => {
                let e = self.entities.all.get(&id)?;
                let (kind, metadata) = (e.kind.0, e.metadata.clone());
                let look = match self.bobber_owner(id) {
                    Some(owner) => EntityLook::Owned {
                        kind,
                        owner,
                        metadata,
                    },
                    None => EntityLook::Object {
                        kind,
                        data: e.data,
                        metadata,
                    },
                };
                (e.uuid, look)
            }
        })
    }
}
