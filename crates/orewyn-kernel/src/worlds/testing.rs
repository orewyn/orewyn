//! What plugins learn about the tests of data packs before they run one
//! (`host:tests/run`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

use super::Worlds;
use super::table::Table;
use crate::kernel::testing::{definition_in, loaded_with};
use crate::model::{GameTests, full_id};

/// Why a test environment function cannot run or stop tests.
pub(crate) const IN_ENVIRONMENT: &str = "A test environment function cannot run or stop tests";

#[derive(Debug, Default)]
pub(super) struct Tests {
    defined: Table<Option<Arc<dyn GameTests>>>,
    /// Whether the function of a test environment runs. The plugins that hear its
    /// commands are called while it does.
    in_environment: AtomicBool,
}

impl Worlds {
    /// Takes the tests of the data packs.
    pub(crate) fn set_game_tests(&self, tests: Option<Arc<dyn GameTests>>) {
        self.tests.defined.set(tests);
    }

    pub(crate) fn set_in_test_environment(&self, on: bool) {
        self.tests.in_environment.store(on, Ordering::Release);
    }

    /// Whether the function of a test environment runs now.
    #[must_use]
    pub fn in_test_environment(&self) -> bool {
        self.tests.in_environment.load(Ordering::Acquire)
    }

    /// Why a run of `test` at the block at `at` would not start now.
    ///
    /// # Errors
    ///
    /// That reason, or a stale world handle.
    pub fn check_test(&self, world: Handle, at: Pos, test: &str) -> Result<(), String> {
        let world = self.known_world(world)?;
        if self.in_test_environment() {
            return Err(IN_ENVIRONMENT.to_owned());
        }
        let id = full_id(test);
        let tests = self.tests.defined.share();
        let found = definition_in((*tests).as_deref(), &id)
            .ok_or_else(|| format!("Test {id} could not be found"))?;
        let structure = found
            .structure
            .as_ref()
            .ok_or_else(|| format!("Test structure {} could not be found", found.structure_id))?;
        let Ok(chunks) = self.chunks.read() else {
            return Err(super::lock_err());
        };
        let chunks = chunks.get(&world);
        let loaded =
            |[x, _, z]: Pos| chunks.is_some_and(|c| c.contains_key(&ChunkPos::of_block(x, z)));
        if loaded_with(at, found.rotation.size(structure.size), loaded) {
            Ok(())
        } else {
            Err("That position is not loaded".to_owned())
        }
    }
}
