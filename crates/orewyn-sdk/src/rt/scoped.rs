//! The hooks of the `scoped-plugin` world: region merge and split, and save and restore.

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

/// `merge-out` of the region hooks.
///
/// # Errors
///
/// The plugin's own error.
pub fn merge_out() -> Result<Vec<u8>, String> {
    run(Instance::merge_out)
}

/// `merge-in` of the region hooks.
///
/// # Errors
///
/// The plugin's own error.
pub fn merge_in(source: u64, state: &[u8]) -> Result<(), String> {
    run(|p, c| p.merge_in(c, source, state))
}

/// `split-out` of the region hooks.
///
/// # Errors
///
/// The plugin's own error.
pub fn split_out(target: u64, sections: &[u8]) -> Result<Vec<u8>, String> {
    let list: Vec<(i32, i32)> = sections
        .as_chunks::<8>()
        .0
        .iter()
        .map(|c| {
            let word = |b: &[u8]| b.try_into().map_or(0, i32::from_le_bytes);
            (word(&c[..4]), word(&c[4..]))
        })
        .collect();
    run(|p, c| p.split_out(c, target, &list))
}

/// `split-in` of the region hooks.
///
/// # Errors
///
/// The plugin's own error.
pub fn split_in(source: u64, state: &[u8]) -> Result<(), String> {
    run(|p, c| p.split_in(c, source, state))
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
