//! The boats between the chunk data and the running world.

use orewyn_shared::world::{Chunk, ChunkPos, SavedBoat};

use super::{Boat, HEIGHT, WIDTH};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::entities::Gravity;
use crate::kernel::vehicle::{Crew, ShownName, Vehicle, chunk_at};
use crate::model::item::{ContainerData, ItemData};

impl Vehicle for Boat {
    type Saved = SavedBoat;
    const FAMILY: &'static str = "boat";
    const SIZE: [f64; 2] = [WIDTH, HEIGHT];

    fn position(&self) -> [f64; 3] {
        self.position
    }

    fn crew(&mut self) -> &mut Crew {
        &mut self.crew
    }

    fn carried(&self) -> bool {
        self.crew.carried
    }

    fn nbt(&self) -> &[u8] {
        &self.nbt
    }

    fn nbt_mut(&mut self) -> &mut Vec<u8> {
        &mut self.nbt
    }

    fn saved(&self) -> SavedBoat {
        SavedBoat {
            kind: self.kind,
            position: self.position.into(),
            motion: self.velocity.into(),
            rotation: [self.yaw, self.pitch].into(),
            nbt: self.nbt.clone(),
            riders: self.crew.saved(),
            leash: self.tied,
        }
    }

    fn restored(saved: &SavedBoat) -> Self {
        let [yaw, pitch] = <[f32; 2]>::from(saved.rotation);
        Self {
            velocity: saved.motion.into(),
            pitch,
            nbt: saved.nbt.clone(),
            crew: Crew::loaded(&saved.riders),
            gravity: Gravity::stored(&saved.nbt),
            tied: saved.leash,
            ..Self::at(saved.kind, saved.position.into(), yaw)
        }
    }

    fn saved_position(saved: &SavedBoat) -> [f64; 3] {
        saved.position.into()
    }

    fn list(chunk: &mut Chunk) -> &mut Option<Vec<SavedBoat>> {
        &mut chunk.boats
    }
}

impl WorldChunks {
    /// Takes up the boats of a chunk that reached `full`.
    pub(crate) fn open_boats(&mut self, pos: ChunkPos) {
        if let Some(chunk) = self.full(pos)
            && let Some(boats) = &chunk.boats
        {
            self.boats.open(pos, boats);
            if boats.iter().any(|b| !b.riders.is_empty()) {
                self.arrived.boarding.insert(pos);
            }
        }
    }

    /// Keeps the new contents of a chest boat, so that the next save of its chunk has them.
    pub(crate) fn set_boat_contents(&mut self, id: u64, items: &ItemData, data: &ContainerData) {
        let Some(boat) = self.boats.get_mut(id) else {
            return;
        };
        boat.set_contents(items, data);
        let chunk = chunk_at(boat.position);
        self.touch(chunk);
    }
}

impl Boat {
    /// Takes what is saved of it after a plugin changed it. Its leash stays.
    pub(crate) fn load(&mut self, saved: &SavedBoat) {
        let [yaw, pitch] = <[f32; 2]>::from(saved.rotation);
        self.position = saved.position.into();
        self.velocity = saved.motion.into();
        (self.yaw, self.pitch) = (yaw, pitch);
        self.nbt.clone_from(&saved.nbt);
        self.gravity = Gravity::stored(&saved.nbt);
        self.name = ShownName::default();
    }
}
