//! Sensors: what writes memories from the world, at its own rate.

use alloc::boxed::Box;

use super::Memories;

/// A source of memories. A sensor that needs the world reads what the host gathered for all mobs at
/// once. It does not ask the host for one mob.
pub trait Sensor<K, V, C: ?Sized> {
    /// The ticks between two runs.
    fn scan_rate(&self) -> u32 {
        20
    }
    /// The memories it writes, which the brain registers.
    fn memories(&self) -> &[K];
    /// Writes what it sees.
    fn sense(&mut self, context: &mut C, memories: &mut Memories<K, V>);
}

pub(crate) struct SensorSlot<K, V, C: ?Sized> {
    pub(crate) until: i64,
    pub(crate) sensor: Box<dyn Sensor<K, V, C>>,
}

impl<K, V, C: ?Sized> SensorSlot<K, V, C> {
    pub(crate) fn tick(&mut self, context: &mut C, memories: &mut Memories<K, V>) {
        self.until -= 1;
        if self.until <= 0 {
            self.until = i64::from(self.sensor.scan_rate());
            self.sensor.sense(context, memories);
        }
    }
}
