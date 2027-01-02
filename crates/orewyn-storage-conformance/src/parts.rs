//! The parts of a chunk that a format may have no place for.

use orewyn_model::wire::{Decode as _, Nbt, NbtCompound, encode_to_vec};
use orewyn_shared::world::ticks::{SavedTick, TickPriority};
use orewyn_shared::world::{BlockPos, Chunk, SavedEntity, SectionLight, Status};

const UNKNOWN: &str = "conformance:unknown";

/// Something that a provider keeps, or states in [`Subject::cannot`](crate::Subject::cannot)
/// that its format cannot hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The light of the layers below and above the build height.
    EdgeLight,
    /// The scheduled ticks of blocks and fluids.
    ScheduledTicks,
    /// A chunk that is not generated to the end, at `features`.
    PartialChunks,
    /// The mobs, loose items and other entities of a chunk.
    Entities,
    /// What plugins store on a chunk.
    PluginData,
    /// Data of a chunk that Orewyn does not understand.
    UnknownData,
    /// The seed and the spawn point of the world.
    Seed,
}

impl Part {
    /// Every part.
    pub const ALL: [Self; 7] = [
        Self::EdgeLight,
        Self::ScheduledTicks,
        Self::PartialChunks,
        Self::Entities,
        Self::PluginData,
        Self::UnknownData,
        Self::Seed,
    ];

    /// Puts the part into `chunk`. The seed is not part of a chunk.
    pub(crate) fn put(self, chunk: &mut Chunk) {
        match self {
            Self::EdgeLight => {
                if let Some(below) = chunk.light.make_mut().block.first_mut() {
                    below.set(1, 15, 1, 7);
                }
            }
            Self::ScheduledTicks => {
                let tick = |name: &str| SavedTick {
                    pos: BlockPos {
                        x: chunk.pos.x * 16,
                        y: 3,
                        z: chunk.pos.z * 16,
                    },
                    name: name.to_owned(),
                    delay: 3,
                    priority: TickPriority::High,
                };
                chunk.ticks.make_mut().blocks = vec![tick("minecraft:sand")];
                chunk.ticks.make_mut().fluids = vec![tick("minecraft:water")];
            }
            // Not `noise` or `surface`: vanilla has no name for them, and Anvil has them made again.
            Self::PartialChunks => chunk.status = Status::Features,
            Self::Entities => chunk.entities = Some(vec![pig(chunk)].into()),
            Self::PluginData => {
                let data = NbtCompound::new().with("conformance:key", Nbt::Int(7));
                chunk.data.make_mut().insert(None, encode_to_vec(&data));
            }
            Self::UnknownData => {
                let data = NbtCompound::new().with(UNKNOWN, Nbt::String("kept".into()));
                chunk.opaque = encode_to_vec(&data).into();
            }
            Self::Seed => {}
        }
    }

    /// What `chunk` holds of the part, in a form that two chunks can be compared by.
    pub(crate) fn of(self, chunk: &Chunk) -> String {
        match self {
            Self::EdgeLight => {
                let below = chunk.light.block.first();
                let lit =
                    matches!(below, Some(SectionLight::Data(data)) if data.iter().any(|b| *b != 0));
                format!("{lit}")
            }
            Self::ScheduledTicks => format!("{:?}", chunk.ticks),
            Self::PartialChunks => format!("{:?}", chunk.status),
            Self::Entities => {
                let held = chunk.entities.iter().flatten();
                let held: Vec<_> = held.map(|e| (&e.kind, e.uuid, e.position)).collect();
                format!("{held:?}")
            }
            Self::PluginData => format!("{:?}", chunk.data),
            Self::UnknownData => {
                let data = NbtCompound::decode(&mut chunk.opaque.as_slice()).ok();
                format!("{:?}", data.as_ref().and_then(|d| d.get(UNKNOWN)))
            }
            Self::Seed => String::new(),
        }
    }
}

fn pig(chunk: &Chunk) -> SavedEntity {
    SavedEntity {
        kind: "pig".to_owned(),
        uuid: [7; 16],
        position: [
            f64::from(chunk.pos.x * 16) + 8.0,
            70.0,
            f64::from(chunk.pos.z * 16) + 8.0,
        ]
        .into(),
        ..SavedEntity::default()
    }
}
