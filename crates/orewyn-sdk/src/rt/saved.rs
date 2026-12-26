//! The hooks of the `stateful-world-plugin` world: save and restore.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{Instance, SLOT};
use crate::hooks::{StateEntry, StateKey};
use crate::world::exports::orewyn::lifecycle::state as wit;

fn run<R>(
    f: impl FnOnce(&mut dyn Instance, &mut crate::ctx::Ctx) -> Result<R, crate::error::Error>,
) -> Result<R, String> {
    SLOT.with(super::Slot::default, |s| {
        let (inst, ctx) = s.parts()?;
        f(inst, ctx).map_err(|e| e.to_string())
    })
}

/// `save` of the lifecycle hooks.
///
/// # Errors
///
/// The plugin's own error.
pub fn save() -> Result<Vec<wit::Entry>, String> {
    let entries = run(Instance::save)?;
    Ok(entries
        .into_iter()
        .map(|e| wit::Entry {
            key: match e.key {
                StateKey::Instance => wit::ScopeKey::Instance,
                StateKey::World(w) => wit::ScopeKey::World(w),
                StateKey::Section { world, x, z } => {
                    wit::ScopeKey::Section(wit::WorldSection { world, x, z })
                }
            },
            bytes: e.bytes,
        })
        .collect())
}

/// `restore` of the lifecycle hooks.
///
/// # Errors
///
/// The plugin's own error.
pub fn restore(from_version: &str, entries: Vec<wit::Entry>) -> Result<(), String> {
    let entries = entries
        .into_iter()
        .map(|e| StateEntry {
            key: match e.key {
                wit::ScopeKey::Instance => StateKey::Instance,
                wit::ScopeKey::World(w) => StateKey::World(w),
                wit::ScopeKey::Section(s) => StateKey::Section {
                    world: s.world,
                    x: s.x,
                    z: s.z,
                },
            },
            bytes: e.bytes,
        })
        .collect();
    run(|p, c| p.restore(c, from_version, entries))
}
