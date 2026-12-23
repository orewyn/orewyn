//! The `orewyn:lifecycle` hooks of a copy: save, restore and migrate, called
//! with typed values so that large state moves as bytes
//! ([ADR 0077](../../docs/adr/0077-the-lifecycle-contract-and-state-entries.md)).

use orewyn_kernel::reload::{StateEntry, StateKey};
use wasmtime::component::{ComponentType, Lift, Lower};

/// The interface of the migration hook.
pub const MIGRATE: &str = "orewyn:lifecycle/migrate@0.1.0";

/// The interface of the state hooks.
pub const STATE: &str = "orewyn:lifecycle/state@0.1.0";

#[derive(ComponentType, Lift, Lower, Clone)]
#[component(record)]
pub struct WitSection {
    #[component(name = "world")]
    pub world: String,
    #[component(name = "x")]
    pub x: i32,
    #[component(name = "z")]
    pub z: i32,
}

#[derive(ComponentType, Lift, Lower, Clone)]
#[component(variant)]
pub enum WitKey {
    #[component(name = "instance")]
    Instance,
    #[component(name = "world")]
    World(String),
    #[component(name = "section")]
    Section(WitSection),
}

#[derive(ComponentType, Lift, Lower, Clone)]
#[component(record)]
pub struct WitEntry {
    #[component(name = "key")]
    pub key: WitKey,
    #[component(name = "bytes")]
    pub bytes: Vec<u8>,
}

impl From<WitEntry> for StateEntry {
    fn from(e: WitEntry) -> Self {
        Self {
            key: match e.key {
                WitKey::Instance => StateKey::Instance,
                WitKey::World(w) => StateKey::World(w),
                WitKey::Section(s) => StateKey::Section {
                    world: s.world,
                    x: s.x,
                    z: s.z,
                },
            },
            bytes: e.bytes,
        }
    }
}

impl From<&StateEntry> for WitEntry {
    fn from(e: &StateEntry) -> Self {
        Self {
            key: match &e.key {
                StateKey::Instance => WitKey::Instance,
                StateKey::World(w) => WitKey::World(w.clone()),
                StateKey::Section { world, x, z } => WitKey::Section(WitSection {
                    world: world.clone(),
                    x: *x,
                    z: *z,
                }),
            },
            bytes: e.bytes.clone(),
        }
    }
}

/// The bytes in a list of entries.
pub fn size_of(entries: &[StateEntry]) -> usize {
    entries.iter().map(|e| e.bytes.len()).sum()
}
