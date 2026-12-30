//! The settings of a spawner as its block entity has them, read once for each content of it.

use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;

use super::Counted;
use crate::kernel::tick::State;
use crate::model::item::{SpawnerFormat, SpawnerSettings};

/// What the live state keeps of one spawner.
#[derive(Debug, Default)]
pub(crate) struct Spawner {
    /// `None` before its first tick.
    pub(super) counted: Option<Counted>,
    read: Option<Read>,
}

/// The settings that a block entity gave.
#[derive(Debug)]
struct Read {
    nbt: Vec<u8>,
    settings: Arc<SpawnerSettings>,
}

impl Spawner {
    /// The settings of the block entity `nbt`. It is read only when it is not the one of the
    /// last call: reading it in each tick costs much.
    fn settings(&mut self, format: &dyn SpawnerFormat, nbt: &[u8]) -> Arc<SpawnerSettings> {
        if let Some(read) = self.read.as_ref().filter(|r| r.nbt == nbt) {
            return Arc::clone(&read.settings);
        }
        let settings = Arc::new(format.spawner(nbt));
        self.read = Some(Read {
            nbt: nbt.to_vec(),
            settings: Arc::clone(&settings),
        });
        settings
    }
}

impl State {
    /// The settings of the spawner at `pos`; `None` without a block entity or a format.
    pub(super) fn spawner_settings(
        &mut self,
        world: &str,
        pos: Pos,
    ) -> Option<Arc<SpawnerSettings>> {
        let format = self.inventories.data.format.clone()?;
        let chunks = self.chunks.get_mut(world)?;
        let mut spawner = chunks.live.spawners.remove(&pos).unwrap_or_default();
        let settings = chunks
            .block_entity(pos)
            .map(|nbt| spawner.settings(format.as_ref(), nbt));
        chunks.live.spawners.insert(pos, spawner);
        settings
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::model::item::SpawnEntry;

    /// Takes the first byte as the delay, and counts its reads.
    #[derive(Default)]
    struct Format(Cell<u32>);

    impl SpawnerFormat for Format {
        fn spawner(&self, nbt: &[u8]) -> SpawnerSettings {
            self.0.set(self.0.get() + 1);
            SpawnerSettings {
                delay: nbt.first().copied().map_or(0, i32::from),
                min_delay: 0,
                max_delay: 0,
                count: 0,
                max_nearby: 0,
                player_range: 0,
                range: 0,
                next: None,
                potentials: Vec::new(),
            }
        }

        fn with_spawn(&self, nbt: &[u8], _: i32, _: Option<&SpawnEntry>) -> Vec<u8> {
            nbt.to_vec()
        }

        fn with_spawner_mob(&self, nbt: &[u8], _: &str) -> Vec<u8> {
            nbt.to_vec()
        }
    }

    #[test]
    fn a_block_entity_is_read_again_only_when_it_changed() {
        let format = Format::default();
        let mut spawner = Spawner::default();
        assert_eq!(spawner.settings(&format, &[3]).delay, 3);
        assert_eq!(spawner.settings(&format, &[3]).delay, 3);
        assert_eq!(format.0.get(), 1);
        assert_eq!(spawner.settings(&format, &[4]).delay, 4);
        assert_eq!(format.0.get(), 2);
    }
}
