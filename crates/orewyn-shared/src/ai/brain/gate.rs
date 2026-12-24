//! A gate: behaviours that start and stop together (`GateBehavior`, `RunOne`).

use alloc::vec::Vec;

use super::behaviour::Pass;
use super::{Control, Memories, MemoryStatus};

/// The order a gate asks its behaviours in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// The order they were added.
    Ordered,
    /// A new random order at each start, where a higher weight tends to come first.
    Shuffled,
}

/// How many of its behaviours a gate starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// The first that can start.
    RunOne,
    /// Every one that can start.
    TryAll,
}

/// The most a behaviour may weigh, so that the weights of a gate add up.
const MAX_WEIGHT: u32 = 1 << 16;

/// Behaviours under one start condition. The gate runs while one of them runs.
pub struct Gate<K, V, A, C: ?Sized> {
    requires: Vec<(K, MemoryStatus)>,
    erase_on_exit: Vec<K>,
    order: Order,
    policy: Policy,
    children: Vec<(u32, Control<K, V, A, C>)>,
}

impl<K: Ord + Copy, V, A: Copy + Eq, C: ?Sized> Gate<K, V, A, C> {
    /// A gate with no behaviour and no condition.
    #[must_use]
    pub fn new(order: Order, policy: Policy) -> Self {
        Self {
            requires: Vec::new(),
            erase_on_exit: Vec::new(),
            order,
            policy,
            children: Vec::new(),
        }
    }

    /// Adds a condition on the memories.
    #[must_use]
    pub fn requiring(mut self, key: K, status: MemoryStatus) -> Self {
        self.requires.push((key, status));
        self
    }

    /// Erases a memory when the gate stops.
    #[must_use]
    pub fn erasing_on_exit(mut self, key: K) -> Self {
        self.erase_on_exit.push(key);
        self
    }

    /// Adds a behaviour. The weight matters for [`Order::Shuffled`]; it counts as 1 to 65,536.
    #[must_use]
    pub fn with(mut self, weight: u32, control: impl Into<Control<K, V, A, C>>) -> Self {
        self.children
            .push((weight.clamp(1, MAX_WEIGHT), control.into()));
        self
    }

    pub(crate) fn register(&self, memories: &mut Memories<K, V>) {
        for (key, _) in &self.requires {
            memories.register(*key);
        }
        for (_, child) in &self.children {
            child.register(memories);
        }
    }

    pub(crate) fn try_start(&mut self, pass: &mut Pass<'_, K, V, A, C>) -> bool {
        if !pass.mind.memories.meets(&self.requires) {
            return false;
        }
        if self.order == Order::Shuffled {
            self.shuffle(pass);
        }
        for (_, child) in &mut self.children {
            if !child.is_running() && child.try_start(pass) && self.policy == Policy::RunOne {
                break;
            }
        }
        true
    }

    /// Ticks the running behaviours; answers whether one still runs.
    pub(crate) fn tick(&mut self, pass: &mut Pass<'_, K, V, A, C>) -> bool {
        for (_, child) in &mut self.children {
            if child.is_running() {
                child.tick_or_stop(pass);
            }
        }
        self.children.iter().any(|(_, child)| child.is_running())
    }

    pub(crate) fn stop(&mut self, pass: &mut Pass<'_, K, V, A, C>) {
        for (_, child) in &mut self.children {
            if child.is_running() {
                child.stop(pass);
            }
        }
        for key in &self.erase_on_exit {
            pass.mind.memories.erase(*key);
        }
    }

    /// Draws the next behaviour with a chance of its weight among those left. This gives the
    /// same odds as vanilla's sort by `-random^(1/weight)`, with no floating point.
    fn shuffle(&mut self, pass: &mut Pass<'_, K, V, A, C>) {
        for at in 0..self.children.len() {
            let left = self.children[at..].iter().map(|(weight, _)| *weight);
            let total = left.fold(0, u32::saturating_add);
            let mut ticket = pass.random.below(total);
            let mut pick = at;
            while ticket >= self.children[pick].0 {
                ticket -= self.children[pick].0;
                pick += 1;
            }
            self.children[at..=pick].rotate_right(1);
        }
    }
}
