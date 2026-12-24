//! The two ways a mob chooses what to do, split as vanilla 26.4.1 splits them
//! ([AI design](https://github.com/orewyn/orewyn/blob/main/docs/design/ai.md)):
//!
//! - [`goals`]: goals with priorities and control flags, run by a [`goals::GoalSelector`].
//! - [`brain`]: memories, sensors, activities, schedules and behaviours, run by a [`brain::Brain`].
//!
//! Both are plain data and code, with no I/O: the native mobs of the instance and a plugin's
//! mobs compile the same engine. What a mob sees and does is its own context type `C`.
//! The engine names no mob.

pub mod brain;
pub mod goals;
mod random;

pub use random::AiRandom;
