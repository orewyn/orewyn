//! The brain of one mob and its tick.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::ops::{Deref, DerefMut};

use super::behaviour::Pass;
use super::sensor::SensorSlot;
use super::{Control, MemoryStatus, Mind, Sensor};
use crate::ai::AiRandom;

struct Slot<K, V, A, C: ?Sized> {
    priority: i32,
    activity: A,
    control: Control<K, V, A, C>,
}

/// Memories, sensors, activities, a schedule and behaviours.
pub struct Brain<K, V, A, C: ?Sized> {
    mind: Mind<K, V, A>,
    sensors: Vec<SensorSlot<K, V, C>>,
    /// By priority, and within one priority in the order they were added.
    behaviours: Vec<Slot<K, V, A, C>>,
}

/// The activity methods of [`Mind`] work on a brain too.
impl<K, V, A, C: ?Sized> Deref for Brain<K, V, A, C> {
    type Target = Mind<K, V, A>;

    fn deref(&self) -> &Self::Target {
        &self.mind
    }
}

impl<K, V, A, C: ?Sized> DerefMut for Brain<K, V, A, C> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.mind
    }
}

impl<K: Ord + Copy, V, A: Copy + Eq, C: ?Sized> Brain<K, V, A, C> {
    /// A brain whose default activity is `default`, with nothing else.
    #[must_use]
    pub fn new(default: A) -> Self {
        Self {
            mind: Mind::new(default),
            sensors: Vec::new(),
            behaviours: Vec::new(),
        }
    }

    /// Declares an activity: what the memories must be to choose it, what it forgets when
    /// another one takes over, and its behaviours with their priorities.
    pub fn add_activity(
        &mut self,
        id: A,
        requires: &[(K, MemoryStatus)],
        erase_when_stopped: &[K],
        behaviours: impl IntoIterator<Item = (i32, Control<K, V, A, C>)>,
    ) {
        self.mind.declare(id, requires, erase_when_stopped);
        for (priority, control) in behaviours {
            control.register(&mut self.mind.memories);
            // After every behaviour of the same priority: lower numbers start first.
            let at = self.behaviours.partition_point(|b| b.priority <= priority);
            let slot = Slot {
                priority,
                activity: id,
                control,
            };
            self.behaviours.insert(at, slot);
        }
    }

    /// Adds a sensor and registers its memories. Its first run is spread over its rate, so
    /// that the sensors of many mobs do not all run in one tick.
    pub fn add_sensor(
        &mut self,
        sensor: impl Sensor<K, V, C> + 'static,
        random: &mut dyn AiRandom,
    ) {
        for key in sensor.memories() {
            self.mind.memories.register(*key);
        }
        self.sensors.push(SensorSlot {
            until: i64::from(random.below(sensor.scan_rate())),
            sensor: Box::new(sensor),
        });
    }

    /// One tick: forgets outdated memories, runs the sensors that are due, starts what the
    /// active activities allow, and ticks or stops what runs.
    pub fn tick(&mut self, context: &mut C, random: &mut dyn AiRandom, game_time: i64) {
        self.mind.memories.forget_outdated();
        for sensor in &mut self.sensors {
            sensor.tick(context, &mut self.mind.memories);
        }
        let mut pass = Pass {
            context,
            mind: &mut self.mind,
            random,
            time: game_time,
        };
        for slot in &mut self.behaviours {
            if pass.mind.is_active(slot.activity) && !slot.control.is_running() {
                slot.control.try_start(&mut pass);
            }
        }
        // What runs goes on even when its activity is no longer active.
        for slot in &mut self.behaviours {
            if slot.control.is_running() {
                slot.control.tick_or_stop(&mut pass);
            }
        }
    }

    /// Stops every running behaviour.
    pub fn stop_all(&mut self, context: &mut C, random: &mut dyn AiRandom, game_time: i64) {
        let mut pass = Pass {
            context,
            mind: &mut self.mind,
            random,
            time: game_time,
        };
        for slot in &mut self.behaviours {
            if slot.control.is_running() {
                slot.control.stop(&mut pass);
            }
        }
    }
}
