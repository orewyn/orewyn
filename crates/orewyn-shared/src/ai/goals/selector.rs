//! The priority selector.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::marker::PhantomData;

use super::{Flag, Flags, Goal};

/// A goal of one selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct GoalId(u32);

/// Whether a mob chooses its goals in this tick, or only ticks the running ones that ask for
/// every tick. `age` is the mob's own tick count; the entity ID spreads mobs over both ticks.
#[must_use]
pub const fn is_full_tick(age: u32, entity_id: u32) -> bool {
    age <= 1 || age.wrapping_add(entity_id).is_multiple_of(2)
}

struct Slot<C: ?Sized, G: ?Sized> {
    id: GoalId,
    priority: i32,
    flags: Flags,
    running: bool,
    goal: Box<G>,
    context: PhantomData<fn(&mut C)>,
}

impl<C: ?Sized, G: Goal<C> + ?Sized> Slot<C, G> {
    fn start(&mut self, context: &mut C) {
        if !self.running {
            self.running = true;
            self.goal.start(context);
        }
    }

    fn stop(&mut self, context: &mut C) {
        if self.running {
            self.running = false;
            self.goal.stop(context);
        }
    }
}

/// The goals of one mob. A lower priority number wins. `G` is how the goals are boxed:
/// name `dyn Goal<C> + Send` for a selector that another thread may own.
pub struct GoalSelector<C: ?Sized, G: ?Sized = dyn Goal<C>> {
    slots: Vec<Slot<C, G>>,
    /// The goal that holds each flag, by [`Flag::index`].
    locked: [Option<GoalId>; 4],
    disabled: Flags,
    next: u32,
}

impl<C: ?Sized, G: ?Sized> Default for GoalSelector<C, G> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            locked: [None; 4],
            disabled: Flags::default(),
            next: 0,
        }
    }
}

impl<C: ?Sized> GoalSelector<C> {
    /// Adds a goal. Goals of one priority are asked in the order they were added.
    pub fn add(&mut self, priority: i32, goal: impl Goal<C> + 'static) -> GoalId {
        self.add_boxed(priority, Box::new(goal))
    }
}

impl<C: ?Sized, G: Goal<C> + ?Sized> GoalSelector<C, G> {
    /// [`GoalSelector::add`] for a selector that names how its goals are boxed.
    pub fn add_boxed(&mut self, priority: i32, goal: Box<G>) -> GoalId {
        let id = GoalId(self.next);
        self.next += 1;
        self.slots.push(Slot {
            id,
            priority,
            flags: goal.flags(),
            running: false,
            goal,
            context: PhantomData,
        });
        id
    }

    /// Stops and removes a goal.
    pub fn remove(&mut self, id: GoalId, context: &mut C) {
        if let Some(at) = self.slots.iter().position(|slot| slot.id == id) {
            self.slots[at].stop(context);
            self.slots.remove(at);
        }
    }

    /// Whether the goal is running.
    #[must_use]
    pub fn is_running(&self, id: GoalId) -> bool {
        self.slots.iter().any(|slot| slot.id == id && slot.running)
    }

    /// The running goals, in the order they were added.
    pub fn running(&self) -> impl Iterator<Item = GoalId> + '_ {
        self.slots
            .iter()
            .filter(|slot| slot.running)
            .map(|slot| slot.id)
    }

    /// Disables or enables every goal that holds `flag`.
    pub fn set_flag_enabled(&mut self, flag: Flag, enabled: bool) {
        self.disabled = self.disabled.with(flag, !enabled);
    }

    /// A full tick: stops the goals that are done, starts the ones that can take their flags,
    /// and ticks every running goal.
    pub fn tick(&mut self, context: &mut C) {
        for slot in &mut self.slots {
            if slot.running
                && (slot.flags.intersects(self.disabled) || !slot.goal.can_continue(context))
            {
                slot.stop(context);
            }
        }
        for held in &mut self.locked {
            let running = self.slots.iter().any(|s| Some(s.id) == *held && s.running);
            if !running {
                *held = None;
            }
        }
        for at in 0..self.slots.len() {
            let slot = &self.slots[at];
            if slot.running || slot.flags.intersects(self.disabled) || !self.can_replace(at) {
                continue;
            }
            if !self.slots[at].goal.can_use(context) {
                continue;
            }
            let (id, flags) = (self.slots[at].id, self.slots[at].flags);
            for flag in flags.iter() {
                let held = self.locked[flag.index()];
                if let Some(holder) = self.slots.iter_mut().find(|s| Some(s.id) == held) {
                    holder.stop(context);
                }
                self.locked[flag.index()] = Some(id);
            }
            self.slots[at].start(context);
        }
        self.tick_running(context, true);
    }

    /// Ticks the running goals: all of them, or only those that ask for every tick.
    pub fn tick_running(&mut self, context: &mut C, all: bool) {
        for slot in &mut self.slots {
            if slot.running && (all || slot.goal.every_tick()) {
                slot.goal.tick(context);
            }
        }
    }

    /// Whether the goal at `at` may take every flag it wants.
    fn can_replace(&self, at: usize) -> bool {
        let slot = &self.slots[at];
        slot.flags.iter().all(|flag| {
            let held = self.locked[flag.index()];
            match self.slots.iter().find(|s| Some(s.id) == held) {
                Some(holder) => holder.goal.is_interruptable() && slot.priority < holder.priority,
                // Vanilla's empty holder has the highest priority number there is.
                None => slot.priority < i32::MAX,
            }
        })
    }
}
