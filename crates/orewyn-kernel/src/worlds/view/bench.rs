//! What `benches/views.rs` measures: a publication when nothing changed.

use crate::kernel::handles::SharedHandles;
use crate::kernel::store::EntityId;
use crate::kernel::worlds::{WorldLimits, Worlds};

/// Worlds with players whose progress a plugin reads, published once.
#[derive(Debug)]
pub struct IdleView(Worlds);

impl IdleView {
    /// `players` players in one world.
    #[must_use]
    pub fn new(players: u32) -> Self {
        let limits = WorldLimits {
            max_worlds: 1,
            entities: 1,
        };
        let worlds = Worlds::new(SharedHandles::new(), "w".to_owned(), limits);
        worlds.add_world("w", (0.0, 0.0, 0.0), [0.0; 2], true);
        for player in 0..players {
            worlds.place(EntityId(player.into()), "w");
        }
        worlds.want_progress();
        worlds.publish_view();
        Self(worlds)
    }

    /// What the kernel does after an intake that changed nothing that plugins read.
    pub fn publish(&self) {
        self.0.publish_view();
    }
}
