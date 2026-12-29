//! Every call that the kernel makes to a plugin, as a message with an answer
//! ([ADR-0590](../../../../docs/adr/ADR-0590-plugin-threads-come-before-held-acts.md),
//! [ADR-0661](../../../../docs/adr/ADR-0661-a-call-to-a-plugin-is-a-message.md)).

use crate::kernel::claims::{Answer as StationAnswer, Lent, Question};
use crate::kernel::claims::{Footstep, HeldCall};
use crate::kernel::plugin::{PluginFault, TickInput, TickOutput, TrapSignal};
use crate::kernel::reload::{Code, Prepared};
use orewyn_contracts::BlockHook;
use orewyn_contracts::contracts::{ContractError, Handle};
use orewyn_shared::world::behaviour::Held;

/// A call to a plugin.
pub enum PluginCall {
    /// The tick: events, messages, decisions and the apply hook.
    Tick(Box<TickInput>),
    /// A command of the plugin that runs inside another command.
    NestedCommand(Box<TickInput>),
    /// A block hook, a use of a claimed block or a station question. The call holds the
    /// blocks of one world, lent for the length of the call.
    Claimed {
        /// The blocks of the world.
        level: Lent,
        /// The seed of the random numbers of the call.
        seed: u64,
        /// What the blocks ask.
        ask: Ask,
    },
    /// What the mobs of a world do next.
    Think {
        /// The world of the mobs.
        world: Handle,
        /// The mobs, as the bytes of the contract.
        batch: Vec<u8>,
    },
    /// What the mobs of a plugin are.
    Types {
        /// The world that the answer is for.
        world: Handle,
    },
    /// Where the mobs of a plugin spawn.
    Spawns {
        /// The world that the answer is for.
        world: Handle,
    },
    /// Whether the plugin has a tick system.
    Ticks,
    /// The traps since the last time, and then none.
    TakeTraps,
    /// Where to report a trap.
    ReportTraps(TrapSignal),
    /// Starts the plugin again after a trap.
    Revive,
    /// How much memory the plugin holds.
    Memory,
    /// Stops the plugin.
    Stop,
    /// Starts or ends a pause.
    Pause(bool),
    /// The state of the plugin, for a reload.
    Save,
    /// The save that runs on the save interval.
    PeriodicSave,
    /// Builds the new code and gives it the saved state.
    Prepare {
        /// The new code.
        code: Code,
        /// The version that saved the state.
        from: String,
        /// The saved state.
        state: Vec<u8>,
    },
    /// Migrates the rows of one component to the new code.
    Migrate {
        /// The new code.
        prepared: Prepared,
        /// The component.
        component: String,
        /// The schema version of the rows.
        from: u32,
        /// How many rows there are.
        rows: u32,
        /// The rows.
        bytes: Vec<u8>,
    },
    /// Replaces the running code with the new one.
    Commit(Prepared),
    /// Gives saved state back to the running code.
    Restore {
        /// The version that saved the state.
        from: String,
        /// The saved state.
        state: Vec<u8>,
    },
}

/// What a claimed block asks of its plugin.
pub enum Ask {
    /// A block hook of the plugin.
    Hook {
        /// The hook.
        hook: BlockHook,
        /// Where the hook runs.
        starts: Vec<u64>,
    },
    /// Players and mobs on claimed blocks.
    Steps {
        /// `step-on` or `fall-on`.
        hook: BlockHook,
        /// Who is on which block.
        steps: Vec<Footstep>,
    },
    /// A player uses a claimed block.
    Use {
        /// Where the block is.
        at: u64,
        /// The player.
        player: Handle,
        /// The slot of the hand, and whether it is the off hand.
        hand: (u8, bool),
        /// The item in the hand.
        item: String,
    },
    /// A dispenser uses an item on a claimed block.
    Dispense {
        /// Where the block is.
        at: u64,
        /// The way the dispenser faces.
        facing: u8,
        /// The item that it gives out.
        item: String,
    },
    /// A click on a block of a `held-use` claim.
    Hold(HeldCall),
    /// The holds that go on.
    Held(Vec<HeldCall>),
    /// The holds that ended.
    HeldEnds(Vec<HeldCall>),
    /// Bone meal reaches a claimed block.
    BoneMeal {
        /// Where the block is.
        at: u64,
    },
    /// A question of a station.
    Station {
        /// Where the block is.
        at: u64,
        /// The question.
        question: Question,
    },
}

/// What a plugin answers to an [`Ask`].
pub enum Done {
    /// The hook ran.
    Hook,
    /// Whether the plugin took the use or the bone meal.
    Taken(bool),
    /// What the dispenser pays, if the plugin used the item.
    Dispense(Option<Held>),
    /// The answer of the station.
    Station(StationAnswer),
    /// The ticks that the plugin holds the item for.
    Hold(u32),
    /// The durability that each hold costs.
    Wear(Vec<u32>),
}

/// The answer to a [`PluginCall`].
pub enum PluginAnswer {
    /// What the tick did.
    Tick(Result<TickOutput, PluginFault>),
    /// What a claimed block got.
    Claimed {
        /// What the plugin said.
        done: Result<Done, PluginFault>,
    },
    /// The bytes that a provider of mobs answered.
    Mobs(Result<Vec<u8>, ContractError>),
    /// Whether the plugin has a tick system.
    Ticks(bool),
    /// The new traps, and why the plugin trapped first when there are some.
    Traps(u32, Option<String>),
    /// Whether the plugin runs again.
    Revived(bool),
    /// The bytes of memory that the plugin holds.
    Memory(u64),
    /// The saved state, if the plugin keeps one.
    Saved(Result<Option<Vec<u8>>, PluginFault>),
    /// The new code, or why it cannot run.
    Prepared(Result<Prepared, String>),
    /// The rows of one component after their migration.
    Migrated {
        /// The new code.
        prepared: Prepared,
        /// The rows, or why they did not migrate.
        rows: Result<Vec<u8>, String>,
    },
    /// Whether the state is back.
    Restored(Result<(), String>),
    /// The call has nothing to say.
    Done,
}

impl PluginCall {
    /// Whether the tick needs the answer at once: a call in step, which it waits for at most
    /// `hard-deadline-ms`
    /// ([ADR-0590](../../../../docs/adr/ADR-0590-plugin-threads-come-before-held-acts.md)).
    /// Until #1993 it waits for every other call however long it takes.
    pub(crate) fn in_step(&self) -> bool {
        match self {
            Self::Tick(input) => !input.decide.is_empty() || input.apply.is_some(),
            Self::Claimed { ask, .. } => !matches!(
                ask,
                Ask::Hook { .. } | Ask::Steps { .. } | Ask::Held(_) | Ask::HeldEnds(_)
            ),
            Self::NestedCommand(_)
            | Self::Types { .. }
            | Self::Spawns { .. }
            | Self::Ticks
            | Self::TakeTraps
            | Self::Revive
            | Self::Prepare { .. }
            | Self::Migrate { .. }
            | Self::Commit(_)
            | Self::Restore { .. } => true,
            Self::Think { .. }
            | Self::ReportTraps(_)
            | Self::Memory
            | Self::Stop
            | Self::Pause(_)
            | Self::Save
            | Self::PeriodicSave => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tick_waits_for_a_decision_and_not_for_a_message() {
        let tick = |input| PluginCall::Tick(Box::new(input));
        assert!(!tick(TickInput::default()).in_step());
        let decide = TickInput {
            decide: vec![crate::kernel::events::wire::Batch {
                event: "t:e".to_owned(),
                items: Vec::new(),
            }],
            ..TickInput::default()
        };
        assert!(tick(decide).in_step());
        assert!(PluginCall::NestedCommand(Box::default()).in_step());
        let hook = Ask::Hook {
            hook: BlockHook::Use,
            starts: Vec::new(),
        };
        assert!(!PluginCall::Save.in_step());
        let claimed = PluginCall::Claimed {
            level: Lent::default(),
            seed: 0,
            ask: hook,
        };
        assert!(!claimed.in_step());
    }
}
