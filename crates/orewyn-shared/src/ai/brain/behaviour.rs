//! Behaviours and how one runs: start conditions, a duration, and stop.

use alloc::boxed::Box;

use super::{Gate, Memories, MemoryStatus};
use crate::ai::AiRandom;

/// One thing a mob with a brain does. `C` is what it sees and changes.
pub trait Behaviour<K, V, C: ?Sized> {
    /// What the memories must be for the behaviour to start. Read when the behaviour is added.
    fn requires(&self) -> &[(K, MemoryStatus)] {
        &[]
    }
    /// The least and the most ticks it runs before it times out.
    fn duration(&self) -> (u32, u32) {
        (60, 60)
    }
    /// What must hold besides the memories for it to start.
    fn can_start(&mut self, _context: &mut C, _memories: &Memories<K, V>) -> bool {
        true
    }
    /// Called when it starts.
    fn start(&mut self, _context: &mut C, _memories: &mut Memories<K, V>) {}
    /// Whether it goes on. A behaviour that answers no runs for the one tick it started in.
    fn can_continue(&mut self, _context: &mut C, _memories: &Memories<K, V>) -> bool {
        false
    }
    /// Called while it runs.
    fn tick(&mut self, _context: &mut C, _memories: &mut Memories<K, V>) {}
    /// Called when it stops.
    fn stop(&mut self, _context: &mut C, _memories: &mut Memories<K, V>) {}
}

/// What one tick of a brain hands to its behaviours.
pub(crate) struct Pass<'a, K, V, C: ?Sized> {
    pub(crate) context: &'a mut C,
    pub(crate) memories: &'a mut Memories<K, V>,
    pub(crate) random: &'a mut dyn AiRandom,
    pub(crate) time: i64,
}

enum Kind<K, V, C: ?Sized> {
    Single {
        behaviour: Box<dyn Behaviour<K, V, C>>,
        end: i64,
    },
    Gate(Gate<K, V, C>),
}

/// A behaviour or a gate of behaviours, with its state.
pub struct Control<K, V, C: ?Sized> {
    kind: Kind<K, V, C>,
    running: bool,
}

impl<K: Ord + Copy, V, C: ?Sized> Control<K, V, C> {
    /// A single behaviour.
    pub fn new(behaviour: impl Behaviour<K, V, C> + 'static) -> Self {
        Self {
            kind: Kind::Single {
                behaviour: Box::new(behaviour),
                end: 0,
            },
            running: false,
        }
    }

    /// Whether it runs.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.running
    }

    pub(crate) fn register(&self, memories: &mut Memories<K, V>) {
        match &self.kind {
            Kind::Single { behaviour, .. } => {
                for (key, _) in behaviour.requires() {
                    memories.register(*key);
                }
            }
            Kind::Gate(gate) => gate.register(memories),
        }
    }

    pub(crate) fn try_start(&mut self, pass: &mut Pass<'_, K, V, C>) -> bool {
        match &mut self.kind {
            Kind::Single { behaviour, end } => {
                if !pass.memories.meets(behaviour.requires())
                    || !behaviour.can_start(pass.context, pass.memories)
                {
                    return false;
                }
                self.running = true;
                let (least, most) = behaviour.duration();
                let extra = pass.random.below((most + 1).saturating_sub(least));
                *end = pass.time + i64::from(least + extra);
                behaviour.start(pass.context, pass.memories);
            }
            Kind::Gate(gate) => {
                if !gate.try_start(pass) {
                    return false;
                }
                self.running = true;
            }
        }
        true
    }

    pub(crate) fn tick_or_stop(&mut self, pass: &mut Pass<'_, K, V, C>) {
        match &mut self.kind {
            Kind::Single { behaviour, end } => {
                if pass.time <= *end && behaviour.can_continue(pass.context, pass.memories) {
                    behaviour.tick(pass.context, pass.memories);
                } else {
                    self.stop(pass);
                }
            }
            Kind::Gate(gate) => {
                if !gate.tick(pass) {
                    self.stop(pass);
                }
            }
        }
    }

    pub(crate) fn stop(&mut self, pass: &mut Pass<'_, K, V, C>) {
        self.running = false;
        match &mut self.kind {
            Kind::Single { behaviour, .. } => behaviour.stop(pass.context, pass.memories),
            Kind::Gate(gate) => gate.stop(pass),
        }
    }
}

impl<K, V, C: ?Sized> From<Gate<K, V, C>> for Control<K, V, C> {
    fn from(gate: Gate<K, V, C>) -> Self {
        Self {
            kind: Kind::Gate(gate),
            running: false,
        }
    }
}
