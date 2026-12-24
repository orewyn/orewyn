//! Brains, as `Brain`, `Sensor`, `Behavior`, `GateBehavior` and `MemorySlot` of vanilla 26.4.1.
//!
//! A mob names its memories (`K`), the values they hold (`V`) and its activities (`A`), and
//! gives its context type `C` to its sensors and behaviours.

mod activity;
mod behaviour;
mod engine;
mod gate;
mod memory;
mod schedule;
mod sensor;

pub use activity::Mind;
pub use behaviour::{Behaviour, Control};
pub use engine::Brain;
pub use gate::{Gate, Order, Policy};
pub use memory::{Memories, MemoryStatus};
pub use schedule::Schedule;
pub use sensor::Sensor;
