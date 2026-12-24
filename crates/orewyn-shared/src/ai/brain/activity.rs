//! Activities: which behaviours may start, and what an activity asks and forgets.

use alloc::vec::Vec;

use super::{Brain, Control, Memories, MemoryStatus, Schedule};

/// The ticks that must pass between two looks at the schedule.
const SCHEDULE_DELAY: i64 = 20;

pub(crate) struct Activity<K, A> {
    pub(crate) id: A,
    requires: Vec<(K, MemoryStatus)>,
    erase_when_stopped: Vec<K>,
}

impl<K: Ord + Copy, V, A: Copy + Eq, C: ?Sized> Brain<K, V, A, C> {
    /// Declares an activity: what the memories must be to choose it, what it forgets when
    /// another one takes over, and its behaviours with their priorities.
    pub fn add_activity(
        &mut self,
        id: A,
        requires: &[(K, MemoryStatus)],
        erase_when_stopped: &[K],
        behaviours: impl IntoIterator<Item = (i32, Control<K, V, C>)>,
    ) {
        let activity = Activity {
            id,
            requires: requires.to_vec(),
            erase_when_stopped: erase_when_stopped.to_vec(),
        };
        match self.activities.iter_mut().find(|other| other.id == id) {
            Some(old) => *old = activity,
            None => self.activities.push(activity),
        }
        for (priority, control) in behaviours {
            control.register(&mut self.memories);
            // After every behaviour of the same priority: lower numbers start first.
            let at = self.behaviours.partition_point(|b| b.priority <= priority);
            self.behaviours
                .insert(at, super::engine::Slot::new(priority, id, control));
        }
    }

    /// Sets the activities that stay active with any other one.
    pub fn set_core_activities(&mut self, core: &[A]) {
        self.core = core.to_vec();
    }

    /// Sets the activity used when a wanted one cannot be chosen.
    pub fn set_default_activity(&mut self, activity: A) {
        self.default = activity;
    }

    /// Sets the schedule that [`Brain::update_from_schedule`] reads.
    pub fn set_schedule(&mut self, schedule: Schedule<A>) {
        self.schedule = Some(schedule);
    }

    /// Whether the activity is active: a core one, or the chosen one.
    #[must_use]
    pub fn is_active(&self, activity: A) -> bool {
        self.active.contains(&activity)
    }

    /// The active activity that is not a core one.
    #[must_use]
    pub fn active_non_core(&self) -> Option<A> {
        self.active.iter().copied().find(|a| !self.core.contains(a))
    }

    /// Chooses the default activity.
    pub fn use_default_activity(&mut self) {
        self.activate(self.default);
    }

    /// Chooses `activity` if its memories allow it, else the default one.
    pub fn set_active_activity_if_possible(&mut self, activity: A) {
        if self.requirements_met(activity) {
            self.activate(activity);
        } else {
            self.use_default_activity();
        }
    }

    /// Chooses the first of `activities` that its memories allow; keeps the current one if
    /// none does.
    pub fn set_active_activity_to_first_valid(&mut self, activities: &[A]) {
        let valid = activities.iter().find(|a| self.requirements_met(**a));
        if let Some(activity) = valid.copied() {
            self.activate(activity);
        }
    }

    /// Follows the schedule, at most once in 20 ticks of `game_time`. With no schedule the
    /// wanted activity is the default one.
    pub fn update_from_schedule(&mut self, game_time: i64, day_time: i64) {
        if game_time - self.last_schedule_update <= SCHEDULE_DELAY {
            return;
        }
        self.last_schedule_update = game_time;
        let scheduled = self.schedule.as_ref().and_then(|s| s.at(day_time));
        let wanted = scheduled.unwrap_or(self.default);
        if !self.is_active(wanted) {
            self.set_active_activity_if_possible(wanted);
        }
    }

    /// The memories, to read and write.
    pub fn memories_mut(&mut self) -> &mut Memories<K, V> {
        &mut self.memories
    }

    fn requirements_met(&self, id: A) -> bool {
        let activity = self.activities.iter().find(|a| a.id == id);
        activity.is_some_and(|a| self.memories.meets(&a.requires))
    }

    fn activate(&mut self, activity: A) {
        if self.is_active(activity) {
            return;
        }
        for old in self
            .activities
            .iter()
            .filter(|a| self.active.contains(&a.id))
        {
            for key in &old.erase_when_stopped {
                self.memories.erase(*key);
            }
        }
        self.active.clear();
        self.active.extend_from_slice(&self.core);
        if !self.active.contains(&activity) {
            self.active.push(activity);
        }
    }
}
