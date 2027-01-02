//! Where each tracker input comes from, and what its spawn says it is.

use std::sync::Arc;

use crate::model::{AppearanceFormat, EntityLook, Metadata, MetadataValue, Npc, Stance};
use orewyn_shared::world::ChunkPos;
use uuid::Uuid;

use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::falling::{Faller, Fallers};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The index of a primed TNT's fuse in its synchronised data.
const FUSE_INDEX: u8 = 8;

/// Where an input comes from, for what a spawn says about it.
pub(super) enum Source {
    Player(Uuid, Stance),
    Npc(Uuid, Npc),
    /// A boat or a minecart.
    Vehicle(Uuid, &'static str, Vec<Metadata>),
    /// A falling block or primed TNT of a world, by number.
    InAir(String, u64),
    Entity,
    /// A placed entity of the chunk at this position, by UUID.
    Placed(String, ChunkPos, [u8; 16]),
}

impl Source {
    /// The entity type and the source of a falling block, or of primed TNT when it has a fuse.
    pub(super) fn in_the_air(world: &str, id: u64, faller: &Faller) -> (&'static str, Self) {
        (kind_of(faller), Self::InAir(world.to_owned(), id))
    }

    pub(super) fn stance(&self) -> Option<Stance> {
        match self {
            Self::Player(_, stance) => Some(*stance),
            Self::Npc(_, npc) => Some(Stance {
                sneaking: npc.sneaking,
                ..Stance::default()
            }),
            Self::InAir(..) | Self::Vehicle(..) | Self::Entity | Self::Placed(..) => None,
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
            Source::InAir(world, number) => self.air_look(world, *number)?,
            Source::Vehicle(uuid, kind, metadata) => {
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

fn kind_of(faller: &Faller) -> &'static str {
    match faller.fuse {
        Some(_) => "tnt",
        None => "falling_block",
    }
}

/// What the data of a block in the air says of its looks, such as a name or no gravity.
pub(crate) fn air_metadata(
    faller: &Faller,
    format: Option<&dyn AppearanceFormat>,
) -> Vec<Metadata> {
    match format.filter(|_| !faller.nbt.is_empty()) {
        Some(format) => format.appearance(kind_of(faller), &faller.nbt),
        None => faller.gravity.told().into_iter().collect(),
    }
}

impl State {
    fn air_look(&self, world: &str, number: u64) -> Option<(Uuid, EntityLook)> {
        let faller = self.chunks.get(world)?.falls.get(number)?;
        let format = self.player_settings.items.format.as_deref();
        let format = format.map(|f| -> &dyn AppearanceFormat { f });
        let mut metadata = air_metadata(faller, format);
        let data = match faller.fuse {
            Some(fuse) => {
                metadata.insert(0, (FUSE_INDEX, MetadataValue::Int(i32::from(fuse))));
                0
            }
            None => i32::try_from(faller.state).ok()?,
        };
        let look = EntityLook::Object {
            kind: EntityKind::by_name(kind_of(faller))?.0,
            data,
            metadata,
        };
        Some((Fallers::uuid(world, number), look))
    }
}
