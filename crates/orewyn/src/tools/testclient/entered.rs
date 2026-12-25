//! What a join or respawn packet says of the world.

use crate::protocol::generated::types::PlayerSpawnInfo;
use crate::tools::testclient::client::TestClient;

impl TestClient {
    pub(crate) fn entered(&mut self, spawn: &PlayerSpawnInfo) {
        self.view.enter(spawn.dimension_type.0);
        let died = spawn.last_death_location.as_ref();
        self.last_death = died.map(|at| {
            let pos = [at.pos.x(), at.pos.y(), at.pos.z()];
            (at.dimension.to_string(), pos)
        });
    }
}
