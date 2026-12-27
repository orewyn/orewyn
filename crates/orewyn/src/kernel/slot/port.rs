//! Every call that the kernel makes to a plugin, as a message with an answer
//! ([ADR-0590](../../../../../docs/adr/ADR-0590-plugin-threads-come-before-held-acts.md),
//! [ADR-0661](../../../../../docs/adr/ADR-0661-a-call-to-a-plugin-is-a-message.md)).

use crate::kernel::claims::{Answer as StationAnswer, Level, Question};
use crate::kernel::plugin::{PluginFault, TickInput, TickOutput, TrapSignal};
use crate::kernel::reload::{Code, Prepared};
use crate::plugin::BlockHook;
use crate::plugin::contracts::{ContractError, Handle};

/// A call to a plugin.
pub(crate) enum PluginCall {
    /// The tick: events, messages, decisions and the apply hook.
    Tick(Box<TickInput>),
    /// A command of the plugin that runs inside another command.
    NestedCommand(Box<TickInput>),
    /// A block hook, a use of a claimed block or a station question. The call holds the
    /// blocks of one world, and its answer gives them back.
    Claimed {
        level: Option<Box<Level>>,
        seed: u64,
        ask: Ask,
    },
    /// What the mobs of a world do next.
    Think {
        world: Handle,
        batch: Vec<u8>,
    },
    /// What the mobs of a plugin are.
    Types {
        world: Handle,
    },
    /// Where the mobs of a plugin spawn.
    Spawns {
        world: Handle,
    },
    /// Whether the plugin has a tick system.
    Ticks,
    TakeTraps,
    ReportTraps(TrapSignal),
    Revive,
    Memory,
    Stop,
    /// Starts or ends a pause.
    Pause(bool),
    Save,
    PeriodicSave,
    Prepare {
        code: Code,
        from: String,
        state: Vec<u8>,
    },
    Migrate {
        prepared: Prepared,
        component: String,
        from: u32,
        rows: u32,
        bytes: Vec<u8>,
    },
    Commit(Prepared),
    Restore {
        from: String,
        state: Vec<u8>,
    },
}

/// What a claimed block asks of its plugin.
pub(crate) enum Ask {
    Hook {
        hook: BlockHook,
        starts: Vec<u64>,
    },
    Use {
        at: u64,
        player: Handle,
        hand: (u8, bool),
        item: String,
    },
    Station {
        at: u64,
        question: Question,
    },
}

/// What a plugin answers to an [`Ask`].
pub(crate) enum Done {
    Hook,
    Use(bool),
    Station(StationAnswer),
}

/// The answer to a [`PluginCall`].
pub(crate) enum PluginAnswer {
    Tick(Result<TickOutput, PluginFault>),
    Claimed {
        level: Option<Box<Level>>,
        done: Result<Done, PluginFault>,
    },
    Mobs(Result<Vec<u8>, ContractError>),
    Ticks(bool),
    /// The new traps, and why the plugin trapped first when there are some.
    Traps(u32, Option<String>),
    Revived(bool),
    Memory(u64),
    Saved(Result<Option<Vec<u8>>, PluginFault>),
    Prepared(Result<Prepared, String>),
    Migrated {
        prepared: Prepared,
        rows: Result<Vec<u8>, String>,
    },
    Restored(Result<(), String>),
    /// The call has nothing to say.
    Done,
}

impl PluginCall {
    /// Whether the tick needs the answer at once: a call in step
    /// ([ADR-0590](../../../../../docs/adr/ADR-0590-plugin-threads-come-before-held-acts.md)).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "#1993 stops waiting for the other calls")
    )]
    pub(crate) fn in_step(&self) -> bool {
        match self {
            Self::Tick(input) => !input.decide.is_empty() || input.apply.is_some(),
            Self::Claimed { ask, .. } => !matches!(ask, Ask::Hook { .. }),
            Self::NestedCommand(_)
            | Self::Types { .. }
            | Self::Spawns { .. }
            | Self::Ticks
            | Self::TakeTraps
            | Self::Revive
            | Self::Save
            | Self::Prepare { .. }
            | Self::Migrate { .. }
            | Self::Commit(_)
            | Self::Restore { .. } => true,
            Self::Think { .. }
            | Self::ReportTraps(_)
            | Self::Memory
            | Self::Stop
            | Self::Pause(_)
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
        let claimed = PluginCall::Claimed {
            level: None,
            seed: 0,
            ask: hook,
        };
        assert!(!claimed.in_step());
    }
}
