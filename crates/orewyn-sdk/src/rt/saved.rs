//! The hooks of the `stateful-world-plugin` world: save and restore.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::instance::State;
use super::{Instance, SLOT};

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
pub fn save() -> Result<Vec<u8>, String> {
    run(State::save)
}

/// `restore` of the lifecycle hooks.
///
/// # Errors
///
/// The plugin's own error.
pub fn restore(from_version: &str, state: Vec<u8>) -> Result<(), String> {
    run(|p, c| p.restore(c, from_version, state))
}
