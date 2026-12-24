//! The falling blocks, primed TNT and minecarts in the scene, which live with their chunks and get their
//! entity IDs here.

use std::collections::BTreeMap;

use super::scene::{Scene, input, turned};
use super::source::Source;
use crate::kernel::entity_tracking::Flags;
use crate::kernel::falling::Fallers;
use crate::kernel::minecart::Carts;
use crate::kernel::tick::State;

impl State {
    pub(super) fn add_falls(&mut self, scenes: &mut BTreeMap<String, Scene>) {
        let mut kept = BTreeMap::new();
        for (world, chunks) in &self.chunks {
            for (number, f) in chunks.falls.iter() {
                let key = (world.clone(), number);
                let id = self.tracking.falls.get(&key).copied();
                let id = id.unwrap_or_else(|| self.store.reserve());
                kept.insert(key, id);
                let uuid = Fallers::uuid(world, number);
                let (kind, source) = Source::in_the_air(uuid, f.state, f.fuse);
                let mut i = input(id, kind, f.position);
                i.velocity = f.velocity;
                scenes.entry(world.clone()).or_default().add(i, source);
            }
        }
        self.tracking.falls = kept;
    }

    pub(super) fn add_carts(&mut self, scenes: &mut BTreeMap<String, Scene>) {
        let mut kept = BTreeMap::new();
        for (world, chunks) in &self.chunks {
            for (number, c) in chunks.carts.iter() {
                let key = (world.clone(), number);
                let id = self.tracking.carts.get(&key).copied();
                let id = id.unwrap_or_else(|| self.store.reserve());
                kept.insert(key, id);
                let mut i = turned(
                    input(id, c.kind.id().trim_start_matches("minecraft:"), c.position),
                    c.yaw,
                    c.pitch,
                );
                i.velocity = c.velocity;
                if c.on_ground {
                    i.flags = i.flags | Flags::ON_GROUND;
                }
                if c.changed {
                    i.flags = i.flags | Flags::METADATA;
                }
                let source = Source::Cart(Carts::uuid(world, number), c.kind.id(), c.metadata());
                scenes.entry(world.clone()).or_default().add(i, source);
            }
        }
        self.tracking.carts = kept;
    }
}
