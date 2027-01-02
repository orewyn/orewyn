//! The one place that turns a message into a method of a plugin. It runs on a thread of the
//! plugins, in the order of the inbox.

use super::port::{Ask, Done, PluginAnswer, PluginCall};
use crate::kernel::claims::Lent;
use crate::kernel::claims::sound_moves;
use crate::kernel::plugin::{PluginFault, PluginInstance};
use orewyn_contracts::contracts::generated::orewyn_mobs_api::MobsApi;

/// Runs a call on the instance of a plugin.
pub(crate) fn deliver(instance: &mut dyn PluginInstance, call: PluginCall) -> PluginAnswer {
    match call {
        PluginCall::Tick(input) | PluginCall::NestedCommand(input) => {
            PluginAnswer::Tick(instance.tick(*input))
        }
        PluginCall::Claimed { level, seed, ask } => PluginAnswer::Claimed {
            done: claimed(instance, &level, seed, ask),
        },
        // The mobs are a contract of the plugin: see `deliver_mobs`.
        PluginCall::Think { .. } | PluginCall::Types { .. } | PluginCall::Spawns { .. } => {
            PluginAnswer::Done
        }
        PluginCall::Ticks => PluginAnswer::Ticks(instance.ticks()),
        PluginCall::TakeTraps => {
            let n = instance.take_traps();
            let why = (n > 0).then(|| instance.first_trap()).flatten();
            PluginAnswer::Traps(n, why)
        }
        PluginCall::ReportTraps(signal) => {
            instance.report_traps(&signal);
            PluginAnswer::Done
        }
        PluginCall::Revive => PluginAnswer::Revived(instance.revive()),
        PluginCall::Memory => PluginAnswer::Memory(instance.memory_bytes()),
        PluginCall::Stop => {
            instance.disabled();
            PluginAnswer::Done
        }
        PluginCall::Pause(paused) => {
            instance.pause(paused);
            PluginAnswer::Done
        }
        PluginCall::Save => PluginAnswer::Saved(instance.save_state()),
        PluginCall::PeriodicSave => {
            instance.periodic_save();
            PluginAnswer::Done
        }
        PluginCall::Prepare { code, from, state } => {
            PluginAnswer::Prepared(instance.prepare(&code, &from, state))
        }
        PluginCall::Migrate {
            mut prepared,
            component,
            from,
            rows,
            bytes,
        } => {
            let rows = instance.migrate(&mut prepared, &component, from, rows, &bytes);
            PluginAnswer::Migrated { prepared, rows }
        }
        PluginCall::Commit(prepared) => {
            instance.commit(prepared);
            PluginAnswer::Done
        }
        PluginCall::Restore { from, state } => {
            PluginAnswer::Restored(instance.restore_state(&from, state))
        }
    }
}

fn claimed(
    instance: &mut dyn PluginInstance,
    level: &Lent,
    seed: u64,
    ask: Ask,
) -> Result<Done, PluginFault> {
    let Some(plugin) = instance.claimed() else {
        return Err(PluginFault::Failed("no behaviour".to_owned()));
    };
    match ask {
        Ask::Answered(answered) => plugin.answered(level, seed, &answered).map(|()| Done::Hook),
        Ask::Hook { hook, starts } => plugin
            .block_hook(level, hook, seed, &starts)
            .map(|()| Done::Hook),
        Ask::Steps { hook, steps } => plugin
            .block_steps(level, hook, seed, &steps)
            .map(|()| Done::Hook),
        Ask::Weather(columns) => plugin
            .weather_ticks(level, seed, &columns)
            .map(|()| Done::Hook),
        Ask::Minecarts(carts) => plugin
            .minecart_ticks(level, seed, &carts)
            .and_then(|moves| {
                let refused = || PluginFault::Failed("the moves are not sound".to_owned());
                sound_moves(carts.len(), moves).ok_or_else(refused)
            })
            .map(Done::Moves),
        Ask::Douses(doused) => plugin
            .block_douses(level, seed, &doused)
            .map(|()| Done::Hook),
        Ask::Use {
            at,
            player,
            click,
            item,
        } => plugin
            .block_use(level, seed, at, player, click, &item)
            .map(Done::Used),
        Ask::Dispense { at, facing, item } => plugin
            .block_dispense(level, seed, at, facing, &item)
            .map(Done::Dispense),
        Ask::Compost { at, item } => plugin
            .block_compost(level, seed, at, &item)
            .map(Done::Taken),
        Ask::Hold(used) => plugin.hold_use(level, seed, &used).map(Done::Hold),
        Ask::Held(uses) => plugin.held_steps(level, seed, &uses).map(Done::Wear),
        Ask::HeldEnds(uses) => plugin.held_ends(level, seed, &uses).map(|()| Done::Hook),
        Ask::Strike(strike) => plugin.block_strike(level, seed, &strike).map(Done::Strike),
        Ask::Grow { hook, at } => plugin.grow(level, hook, seed, at).map(Done::Taken),
        Ask::Build {
            at, head, player, ..
        } => plugin
            .block_build(level, seed, at, head, player)
            .map(Done::Taken),
        Ask::Station { at, question } => plugin
            .station(level, seed, at, &question)
            .map(Done::Station),
    }
}

/// Runs a call on the mobs of a plugin, the provider of `orewyn:mobs/api`.
pub fn deliver_mobs(api: &dyn MobsApi, call: PluginCall) -> PluginAnswer {
    match call {
        PluginCall::Think { world, batch } => PluginAnswer::Mobs(api.think(world, batch)),
        PluginCall::Types { world } => PluginAnswer::Mobs(api.types(world)),
        PluginCall::Spawns { world } => PluginAnswer::Mobs(api.spawns(world)),
        _ => PluginAnswer::Done,
    }
}
