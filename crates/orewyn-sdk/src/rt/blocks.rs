//! The export of `orewyn:block/behaviour`: the random ticks of one world, given to the
//! plugin one position at a time.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::guest::state::Single;
use orewyn_shared::world::packed;

use super::{SLOT, Slot};
use crate::BlockPos;
use crate::blocks::level::{Level, Sections};
use crate::commands::Level as LogLevel;
use crate::handles::WorldHandle;
use crate::world::host::log::log;
use crate::world::host::types::handles::WorldHandle as WitWorld;
use crate::world::orewyn::plugin::types as t;

static SECTIONS: Single<BTreeMap<WorldHandle, Sections>> = Single::new();

/// `random-ticks` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn random_ticks(world: WitWorld, seed: u64, ticks: &[u64]) -> Result<(), String> {
    let world = WorldHandle::from_wit(world);
    SLOT.with(Slot::default, |s| {
        let (inst, ctx) = s.parts()?;
        SECTIONS.with(BTreeMap::new, |worlds| {
            let mut level = Level::new(world, seed, worlds.entry(world).or_default());
            for &at in ticks {
                let [x, y, z] = packed::block_at(at);
                inst.random_tick(ctx, &mut level, BlockPos::new(x, y, z));
            }
        });
        flush(core::mem::take(&mut ctx.commands));
        Ok(())
    })
}

/// A block call returns no commands, so the log lines go out through the log import.
fn flush(commands: Vec<t::Command>) {
    for command in commands {
        match command {
            t::Command::Log(line) => {
                let _ = log::write(line.level, &line.message);
            }
            t::Command::Raise(_) => {
                let why = "a block hook raises no events; raise it in the next tick";
                let _ = log::write(LogLevel::Warn as u8, why);
            }
        }
    }
}
