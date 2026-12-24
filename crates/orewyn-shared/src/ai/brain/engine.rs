//! The brain of one mob and its tick.

use alloc::boxed::Box;
use alloc::vec::Vec;

use super::activity::Activity;
use super::behaviour::Pass;
use super::sensor::SensorSlot;
use super::{Control, Memories, Schedule, Sensor};
use crate::ai::AiRandom;

pub(crate) struct Slot<K, V, A, C: ?Sized> {
    pub(crate) priority: i32,
    pub(crate) activity: A,
    control: Control<K, V, C>,
}

impl<K, V, A, C: ?Sized> Slot<K, V, A, C> {
    pub(crate) fn new(priority: i32, activity: A, control: Control<K, V, C>) -> Self {
        Self {
            priority,
            activity,
            control,
        }
    }
}

/// Memories, sensors, activities, a schedule and behaviours.
pub struct Brain<K, V, A, C: ?Sized> {
    pub(crate) memories: Memories<K, V>,
    sensors: Vec<SensorSlot<K, V, C>>,
    /// By priority, and within one priority in the order they were added.
    pub(crate) behaviours: Vec<Slot<K, V, A, C>>,
    pub(crate) activities: Vec<Activity<K, A>>,
    pub(crate) core: Vec<A>,
    pub(crate) default: A,
    pub(crate) active: Vec<A>,
    pub(crate) schedule: Option<Schedule<A>>,
    pub(crate) last_schedule_update: i64,
}

impl<K: Ord + Copy, V, A: Copy + Eq, C: ?Sized> Brain<K, V, A, C> {
    /// A brain whose default activity is `default`, with nothing else.
    #[must_use]
    pub fn new(default: A) -> Self {
        Self {
            memories: Memories::default(),
            sensors: Vec::new(),
            behaviours: Vec::new(),
            activities: Vec::new(),
            core: Vec::new(),
            default,
            active: Vec::new(),
            schedule: None,
            last_schedule_update: -9999,
        }
    }

    /// The memories.
    #[must_use]
    pub const fn memories(&self) -> &Memories<K, V> {
        &self.memories
    }

    /// Adds a sensor and registers its memories. Its first run is spread over its rate, so
    /// that the sensors of many mobs do not all run in one tick.
    pub fn add_sensor(
        &mut self,
        sensor: impl Sensor<K, V, C> + 'static,
        random: &mut dyn AiRandom,
    ) {
        for key in sensor.memories() {
            self.memories.register(*key);
        }
        self.sensors.push(SensorSlot {
            until: i64::from(random.below(sensor.scan_rate())),
            sensor: Box::new(sensor),
        });
    }

    /// One tick: forgets outdated memories, runs the sensors that are due, starts what the
    /// active activities allow, and ticks or stops what runs.
    pub fn tick(&mut self, context: &mut C, random: &mut dyn AiRandom, game_time: i64) {
        self.memories.forget_outdated();
        for sensor in &mut self.sensors {
            sensor.tick(context, &mut self.memories);
        }
        let mut pass = Pass {
            context,
            memories: &mut self.memories,
            random,
            time: game_time,
        };
        for slot in &mut self.behaviours {
            if self.active.contains(&slot.activity) && !slot.control.is_running() {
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
            memories: &mut self.memories,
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
