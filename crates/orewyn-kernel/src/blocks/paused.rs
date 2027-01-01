//! A change of a claim that stops at each hook of the plugin that makes it, so that the plugin
//! runs the hook where vanilla's block would, inside the change
//! ([ADR-3572](../../../../docs/adr/ADR-3572-a-plugin-runs-its-own-hooks-inside-a-set.md)).

use std::collections::VecDeque;

use orewyn_shared::world::behaviour::{BlockView, Flags, Pos};
use orewyn_shared::world::packed;

use super::neighbors::Update;
use super::write::Editor;
use crate::kernel::claims::Start;
use orewyn_contracts::BlockHook;

/// The updates that one change of a block sends, in vanilla's order.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Stage {
    Neighbours,
    Output,
    Shapes,
}

/// A change of one block whose updates wait.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Spreading {
    pub(crate) pos: Pos,
    pub(crate) old: u32,
    pub(crate) state: u32,
    pub(crate) flags: Flags,
    pub(crate) from: Stage,
    /// Whether the change is made while a chain runs, which then takes its updates.
    pub(crate) nested: bool,
}

#[derive(Debug)]
enum Waiting {
    Hook(Start),
    Spread(Spreading),
}

/// What one change of the plugin still has to do.
#[derive(Debug, Default)]
pub(crate) struct Frame {
    /// The number of the plugin whose hooks stop the change; 0 stops at none.
    pub(crate) owner: u16,
    waiting: VecDeque<Waiting>,
    /// What runs when the chain of neighbour updates has ended.
    after: VecDeque<Spreading>,
    /// Whether this change runs the chain, rather than one that it is part of.
    drives: bool,
}

impl Frame {
    /// A change that stops at the hooks of the plugin of the number `owner`.
    pub(crate) fn new(owner: u16) -> Self {
        Self {
            owner,
            ..Self::default()
        }
    }
}

impl Editor<'_> {
    /// Notes a hook, if a plugin claims it. One of the plugin whose change runs stops it.
    pub(super) fn claim(&mut self, state: u32, hook: BlockHook, pos: Pos, data: u64) -> bool {
        let claimed = &mut self.chunks.ticks.claimed;
        let owner = claimed.owner(state, hook);
        match (&mut self.paused, owner) {
            (Some(frame), Some(owner)) if frame.owner == owner => {
                frame.waiting.push_back(Waiting::Hook(Start {
                    owner,
                    hook,
                    at: packed::block(pos.into()),
                    data: Some(data),
                }));
                true
            }
            _ => claimed.note(state, hook, pos, Some(data)),
        }
    }

    /// Whether something waits that has to run before anything else.
    fn waits(&self) -> bool {
        self.paused.as_ref().is_some_and(|f| !f.waiting.is_empty())
    }

    /// Runs the chain of neighbour updates until it ends or stops at a hook.
    pub(super) fn run_chain(&mut self) {
        if let Some(frame) = &mut self.paused {
            frame.drives = true;
        }
        loop {
            if self.waits() {
                return;
            }
            let Some(next) = self.next_update() else {
                break;
            };
            self.update(next);
        }
        if let Some(frame) = &mut self.paused {
            frame.drives = false;
        }
        let dropped = self.queue.finish();
        if dropped > 0 {
            tracing::error!(
                minecraft.operation.dropped = dropped,
                "a chain of neighbour updates was cut"
            );
        }
    }

    /// The next update of the chain that can do something. Those of inert blocks that no
    /// plugin claims are passed over here and read through one view, so that a run of them
    /// around a change searches the chunk map once.
    fn next_update(&mut self) -> Option<Update> {
        let claimed = &self.chunks.ticks.claimed;
        let near = self.chunks.near();
        loop {
            let next = self.queue.take()?;
            let (pos, hook) = match next {
                Update::Neighbour { pos, .. } => (pos, BlockHook::NeighbourChange),
                Update::Shape { pos, .. } => (pos, BlockHook::Shape),
            };
            let passed = near.state(pos).is_some_and(|state| {
                self.chunks.is_inert(state) && claimed.owner(state, hook).is_none()
            });
            if !passed {
                return Some(next);
            }
        }
    }

    /// Keeps the updates of a change for later while a hook or the chain is before them.
    pub(super) fn later(&mut self, spread: Spreading) -> bool {
        let stopped = !spread.nested && self.queue.is_running();
        let waits = self.waits();
        let Some(frame) = &mut self.paused else {
            return false;
        };
        if stopped {
            frame.after.push_back(spread);
        } else if waits {
            frame.waiting.push_back(Waiting::Spread(spread));
        }
        stopped || waits
    }

    /// Goes on with the change until the next hook that stops it, or its end.
    pub(crate) fn proceed(&mut self) -> Option<Start> {
        loop {
            let frame = self.paused.as_mut()?;
            match frame.waiting.pop_front() {
                Some(Waiting::Hook(start)) => return Some(start),
                Some(Waiting::Spread(spread)) => self.spread(spread),
                None if frame.drives => self.run_chain(),
                None => {
                    let spread = frame.after.pop_front()?;
                    self.spread(spread);
                }
            }
        }
    }
}
